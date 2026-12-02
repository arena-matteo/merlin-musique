//! Microphone capture for the tuner (no webview getUserMedia).
//!
//! cpal input callback → mono downmix → lock-free ring → analysis thread
//! (pitch detection every hop, median smoothing) → UI events on `tuner`.
//! A "no signal" warning after 3 s of silence covers the macOS case where a
//! denied microphone silently delivers zeros [S75].
//!
//! Rhythm with the microphone (S7b): when a hit configuration is set (`MicShared`),
//! the same thread runs the onset detector on the raw samples and emits `hit`
//! events on the core clock, plus a band meter; calibration measures the room
//! noise and the hits per octave band.

use super::devices::{self, AudioError, AudioErrorCode};
use super::note_track::{Frame, NoteTracker, TrackConfig};
use super::onset::{self, BandMeter, HitFinder, OnsetConfig, OnsetDetector};
use crate::dsp::pitch::{Decimator, Detector, SILENCE_RMS};
use crate::logging::{Logger, Source};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const NO_SIGNAL_AFTER: Duration = Duration::from_secs(3);
const EMIT_INTERVAL: Duration = Duration::from_millis(33);
/// Pitch frames for note tracking (S8): 80 ms notes need several frames.
const TRACK_INTERVAL: Duration = Duration::from_millis(10);
const LOG_INTERVAL: Duration = Duration::from_millis(500);
const MEDIAN_LEN: usize = 5;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiTunerEvent {
    #[serde(rename_all = "camelCase")]
    Opened {
        device: String,
        sample_rate: u32,
        format: String,
    },
    /// The chosen rate was refused: the input fell back to "Automatica" (CR-01 rule 4).
    #[serde(rename_all = "camelCase")]
    RateFallback {
        device: String,
        requested: u32,
        sample_rate: u32,
    },
    /// Smoothed pitch plus the input peak level (0…1).
    #[serde(rename_all = "camelCase")]
    Pitch {
        freq: f32,
        clarity: f32,
        level: f32,
    },
    /// Signal present but not periodic, or silence: level only.
    Level {
        level: f32,
    },
    NoSignal,
    /// A hit picked up by the microphone (S7b): core clock ms, peak level in the band.
    #[serde(rename_all = "camelCase")]
    Hit {
        t_ms: f64,
        db: f32,
    },
    /// Hit meter (S7b): band level now, the level that makes a hit, the noise floor (dBFS).
    #[serde(rename_all = "camelCase")]
    Band {
        db: f32,
        threshold_db: f32,
        floor_db: f32,
    },
    /// A note sung or played into the microphone (S8 answer input): MIDI number, start
    /// (core clock ms), length (ms), mean deviation from the tempered pitch (cents).
    #[serde(rename_all = "camelCase")]
    Note {
        midi: i32,
        start_ms: f64,
        dur_ms: f64,
        cents: f32,
    },
    Closed,
    Error {
        code: AudioErrorCode,
        detail: String,
    },
}

pub type TunerEmit = Arc<dyn Fn(UiTunerEvent) + Send + Sync>;

/// Median of the recent estimates, ignoring outliers more than 50 cents away
/// from the latest one (note changes reset quickly).
pub struct Smoother {
    hist: [f32; MEDIAN_LEN],
    n: usize,
}

impl Default for Smoother {
    fn default() -> Self {
        Self {
            hist: [0.0; MEDIAN_LEN],
            n: 0,
        }
    }
}

impl Smoother {
    pub fn push(&mut self, f: f32) -> f32 {
        let last = if self.n > 0 {
            self.hist[(self.n - 1) % MEDIAN_LEN]
        } else {
            f
        };
        if (1200.0 * (f / last).log2()).abs() > 50.0 {
            self.n = 0; // a new note: start over
        }
        self.hist[self.n % MEDIAN_LEN] = f;
        self.n += 1;
        let k = self.n.min(MEDIAN_LEN);
        let mut v = [0.0f32; MEDIAN_LEN];
        v[..k].copy_from_slice(&self.hist[..k]);
        let s = &mut v[..k];
        s.sort_by(|a, b| a.total_cmp(b));
        s[k / 2]
    }

    pub fn reset(&mut self) {
        self.n = 0;
    }
}

/// Calibration measurement: room noise or hits, per octave band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MeasureKind {
    Noise,
    Hits,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    /// octave-band centres (Hz) of the levels below
    pub bands_hz: Vec<f32>,
    /// noise: 90th percentile of each band over the window (dBFS)
    pub noise_db: Vec<f32>,
    /// hits: each hit's peak per band within 30 ms of its start (dBFS)
    pub hits_db: Vec<Vec<f32>>,
    /// hits: each hit's broadband peak (dBFS)
    pub hit_peaks_db: Vec<f32>,
}

/// Hit detection settings shared with the analysis thread (S7b).
#[derive(Default)]
pub struct MicShared {
    onset: Mutex<Option<OnsetConfig>>,
    /// bumped on every change: the thread rebuilds its detector
    version: AtomicU64,
    measure: Mutex<Option<MeasureRequest>>,
    /// note tracking for ear answers (S8): range preset and tolerances
    notes: Mutex<Option<TrackConfig>>,
    notes_version: AtomicU64,
}

/// kind, length (ms), room noise per band for the hit finder, reply channel
type MeasureRequest = (MeasureKind, f64, Vec<f32>, mpsc::Sender<Measurement>);

struct InputOpen {
    stop: Arc<AtomicBool>,
    ctl: mpsc::Sender<()>,
}

pub struct AudioInput {
    open: Mutex<Option<InputOpen>>,
    logger: Arc<Logger>,
    emit: TunerEmit,
    mic: Arc<MicShared>,
}

impl AudioInput {
    pub fn new(logger: Arc<Logger>, emit: TunerEmit) -> Self {
        Self {
            open: Mutex::new(None),
            logger,
            emit,
            mic: Arc::new(MicShared::default()),
        }
    }

    /// Turn hit detection on (Some) or off (None); applies to the running input at once.
    pub fn set_onset(&self, cfg: Option<OnsetConfig>) {
        if let Ok(mut g) = self.mic.onset.lock() {
            *g = cfg;
        }
        self.mic.version.fetch_add(1, Ordering::Relaxed);
    }

    pub fn onset(&self) -> Option<OnsetConfig> {
        self.mic.onset.lock().ok().and_then(|g| *g)
    }

    /// Turn note tracking for ear answers on (Some) or off (None) on the running input.
    pub fn set_note_track(&self, cfg: Option<TrackConfig>) {
        if let Ok(mut g) = self.mic.notes.lock() {
            *g = cfg;
        }
        self.mic.notes_version.fetch_add(1, Ordering::Relaxed);
    }

    pub fn note_track(&self) -> Option<TrackConfig> {
        self.mic.notes.lock().ok().and_then(|g| *g)
    }

    /// Measure the room noise or the hits for `ms` (calibration); blocks until done.
    /// `noise_db`: the room noise per band (from a noise measurement), so that a hit is
    /// found in whichever band it stands out of the noise; empty = a quiet room.
    pub fn measure(
        &self,
        kind: MeasureKind,
        ms: f64,
        noise_db: Vec<f32>,
    ) -> Result<Measurement, AudioError> {
        if !self.is_open() {
            return Err(AudioError::new(
                AudioErrorCode::DeviceNotAvailable,
                "the input is not open",
            ));
        }
        let (tx, rx) = mpsc::channel();
        if let Ok(mut g) = self.mic.measure.lock() {
            *g = Some((kind, ms, noise_db, tx));
        }
        rx.recv_timeout(Duration::from_millis(ms as u64 + 3000))
            .map_err(|_| AudioError::new(AudioErrorCode::Backend, "the measurement did not finish"))
    }

    pub fn is_open(&self) -> bool {
        self.open.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    /// Open the input. `rates` maps device names to a chosen rate (`settings.audio.inputRates`);
    /// a device without an entry opens at "Automatica (massima)".
    pub fn start(
        &self,
        device: Option<&str>,
        rates: &BTreeMap<String, u32>,
    ) -> Result<(), AudioError> {
        let mut g = self
            .open
            .lock()
            .map_err(|_| AudioError::new(AudioErrorCode::Backend, "state poisoned"))?;
        if let Some(o) = g.take() {
            o.stop.store(true, Ordering::Relaxed);
            let _ = o.ctl.send(());
        }
        let (ready_tx, ready_rx) = mpsc::channel();
        let (ctl_tx, ctl_rx) = mpsc::channel::<()>();
        let stop = Arc::new(AtomicBool::new(false));
        let logger = self.logger.clone();
        let emit = self.emit.clone();
        let device = device.map(str::to_string);
        let rates = rates.clone();
        let stop2 = stop.clone();
        let mic = self.mic.clone();
        std::thread::Builder::new()
            .name("audio-input".into())
            .spawn(move || {
                let (err_tx, err_rx) = mpsc::channel::<AudioError>();
                let opened = open_with_fallbacks(device.as_deref(), &rates, &logger, &emit, err_tx);
                let Opened { stream, consumer, anchors, name, sample_rate: sr, format, choice } = match opened {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                logger.info(
                    Source::Audio,
                    "tuner.input_open",
                    json!({"device": name, "sampleRate": sr, "format": format, "rateChoice": choice}),
                );
                emit(UiTunerEvent::Opened {
                    device: name.clone(),
                    sample_rate: sr,
                    format,
                });
                let _ = ready_tx.send(Ok(()));
                let analysis = spawn_analysis(
                    Streams { samples: consumer, anchors },
                    sr,
                    logger.clone(),
                    emit.clone(),
                    stop2.clone(),
                    mic,
                );
                // wait for close or a stream error
                loop {
                    if let Ok(e) = err_rx.try_recv() {
                        logger.error(
                            Source::Audio,
                            "tuner.stream_error",
                            json!({"code": e.code, "detail": e.detail}),
                        );
                        emit(UiTunerEvent::Error {
                            code: e.code,
                            detail: e.detail,
                        });
                        if matches!(e.code, AudioErrorCode::DeviceNotAvailable) {
                            break;
                        }
                    }
                    match ctl_rx.recv_timeout(Duration::from_millis(100)) {
                        Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                }
                stop2.store(true, Ordering::Relaxed);
                let _ = analysis.map(|h| h.join());
                drop(stream);
                logger.info(Source::Audio, "tuner.input_closed", json!({}));
                emit(UiTunerEvent::Closed);
            })
            .map_err(|e| AudioError::new(AudioErrorCode::Backend, e))?;
        ready_rx
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| {
                AudioError::new(AudioErrorCode::Backend, "input stream did not start")
            })??;
        *g = Some(InputOpen { stop, ctl: ctl_tx });
        Ok(())
    }

    pub fn stop(&self) {
        if let Ok(mut g) = self.open.lock()
            && let Some(o) = g.take()
        {
            o.stop.store(true, Ordering::Relaxed);
            let _ = o.ctl.send(());
        }
    }
}

struct Opened {
    stream: cpal::Stream,
    consumer: rtrb::Consumer<f32>,
    /// (frames captured so far, core clock ms) at each callback: sample times for hits
    anchors: rtrb::Consumer<(u64, f64)>,
    name: String,
    sample_rate: u32,
    format: String,
    /// "auto" or "manual" (activity log)
    choice: &'static str,
}

/// Preferred capture buffer; devices that refuse it fall back to their default.
const INPUT_BUFFER: u32 = 512;

/// Open at the chosen rate (or Automatica), retrying with the device buffer if the
/// 512-frame request is refused, then with Automatica if the chosen rate is refused.
fn open_with_fallbacks(
    device: Option<&str>,
    rates: &BTreeMap<String, u32>,
    logger: &Logger,
    emit: &TunerEmit,
    err_tx: mpsc::Sender<AudioError>,
) -> Result<Opened, AudioError> {
    // Right after another stream closes, some USB devices are briefly busy or report
    // nothing (PipeWire probing them): query again for up to ~2 s before giving up.
    let mut attempt = 0;
    let (name, entries, configs) = loop {
        let (name, entries) = devices::input_entries(device)?;
        let configs: Vec<devices::EntryConfigs> = entries.iter().map(entry_configs).collect();
        if configs.iter().any(|c| !c.ranges.is_empty()) || attempt >= ENUM_RETRIES {
            break (name, entries, configs);
        }
        attempt += 1;
        std::thread::sleep(ENUM_RETRY_DELAY);
    };
    if attempt > 0 {
        logger.info(
            Source::Audio,
            "audio.input_query_retry",
            json!({"device": name, "attempts": attempt}),
        );
    }
    if configs.iter().all(|c| c.ranges.is_empty()) {
        // report what the OS said (e.g. busy: another app holds the device)
        return Err(configs
            .iter()
            .find_map(|c| c.error.clone())
            .unwrap_or_else(|| {
                AudioError::new(
                    AudioErrorCode::DeviceNotAvailable,
                    "the device reports no input configuration",
                )
            }));
    }
    let all: Vec<_> = configs
        .iter()
        .flat_map(|c| c.ranges.iter().copied())
        .collect();
    let device_default = configs
        .iter()
        .find_map(|c| c.default.as_ref().map(|d| d.sample_rate()));
    let auto = devices::rate_set(&all, device_default)
        .default_rate
        .or(device_default)
        .unwrap_or(48_000);
    let manual = rates.get(&name).copied().filter(|r| *r != auto);
    let try_rate = |rate: u32| -> Result<Opened, AudioError> {
        let open = |buffer| open_at(&entries, &configs, &name, rate, buffer, err_tx.clone());
        match open(Some(INPUT_BUFFER)) {
            Err(e) if e.code == AudioErrorCode::UnsupportedConfig => {
                logger.warn(
                    Source::Audio,
                    "audio.buffer_fallback",
                    json!({"stream": "input", "requested": INPUT_BUFFER, "sampleRate": rate, "detail": e.detail}),
                );
                open(None)
            }
            r => r,
        }
    };
    if let Some(rate) = manual {
        match try_rate(rate) {
            Ok(mut o) => {
                o.choice = "manual";
                return Ok(o);
            }
            Err(e) => {
                logger.warn(
                    Source::Audio,
                    "audio.input_rate_fallback",
                    json!({"device": name, "requested": rate, "fallback": auto, "code": e.code, "detail": e.detail}),
                );
                emit(UiTunerEvent::RateFallback {
                    device: name.clone(),
                    requested: rate,
                    sample_rate: auto,
                });
            }
        }
    }
    try_rate(auto)
}

const ENUM_RETRIES: u32 = 12;
const ENUM_RETRY_DELAY: Duration = Duration::from_millis(150);

/// Ranges and default config of one entry; a missing default is derived from the
/// first range, so an entry is never dropped only because that query failed.
fn entry_configs(d: &cpal::Device) -> devices::EntryConfigs {
    let (ranges, error) = match d.supported_input_configs() {
        Ok(r) => (r.collect::<Vec<_>>(), None),
        Err(e) => (Vec::new(), Some(AudioError::from(e))),
    };
    let default = d.default_input_config().ok().or_else(|| {
        ranges.first().and_then(|r| {
            r.try_with_sample_rate(48_000u32.clamp(r.min_sample_rate(), r.max_sample_rate()))
        })
    });
    devices::EntryConfigs {
        default,
        ranges,
        error,
    }
}

fn open_at(
    entries: &[cpal::Device],
    configs: &[devices::EntryConfigs],
    name: &str,
    rate: u32,
    buffer_frames: Option<u32>,
    err_tx: mpsc::Sender<AudioError>,
) -> Result<Opened, AudioError> {
    let (i, config, format) = devices::choose_input_config(configs, rate, buffer_frames)
        .ok_or_else(|| {
            AudioError::new(
                AudioErrorCode::UnsupportedConfig,
                format!("{rate} Hz is not supported"),
            )
        })?;
    let dev = &entries[i];
    let sr = config.sample_rate;
    let (producer, consumer) = rtrb::RingBuffer::new(sr as usize); // 1 s of headroom
    let (anchor_tx, anchors) = rtrb::RingBuffer::new(1024);
    let on_err = move |e: cpal::Error| {
        let _ = err_tx.send(e.into());
    };
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(dev, &config, producer, anchor_tx, on_err),
        cpal::SampleFormat::I16 => build::<i16>(dev, &config, producer, anchor_tx, on_err),
        cpal::SampleFormat::U16 => build::<u16>(dev, &config, producer, anchor_tx, on_err),
        cpal::SampleFormat::I32 => build::<i32>(dev, &config, producer, anchor_tx, on_err),
        f => {
            return Err(AudioError::new(
                AudioErrorCode::UnsupportedConfig,
                format!("sample format {f:?}"),
            ));
        }
    }?;
    stream.play()?;
    Ok(Opened {
        stream,
        consumer,
        anchors,
        name: name.to_string(),
        sample_rate: sr,
        format: format!("{format}"),
        choice: "auto",
    })
}

fn build<T>(
    dev: &cpal::Device,
    config: &cpal::StreamConfig,
    mut producer: rtrb::Producer<f32>,
    mut anchor_tx: rtrb::Producer<(u64, f64)>,
    on_err: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = config.channels.max(1) as usize;
    let mut frames: u64 = 0;
    let stream = dev.build_input_stream::<T, _, _>(
        *config,
        move |data: &[T], _info: &cpal::InputCallbackInfo| {
            for frame in data.chunks(ch) {
                let s: f32 = frame.iter().map(|x| x.to_sample::<f32>()).sum::<f32>() / ch as f32;
                // ring full → the analysis is behind: count the frame anyway so times stay right
                let _ = producer.push(s);
                frames += 1;
            }
            // the last frame of this buffer was captured about now (core clock)
            let _ = anchor_tx.push((frames, crate::clock::mono_ms()));
        },
        on_err,
        None,
    )?;
    Ok(stream)
}

struct Streams {
    samples: rtrb::Consumer<f32>,
    anchors: rtrb::Consumer<(u64, f64)>,
}

/// Sample count → core clock. Each callback says "frames so far, now"; the callback can
/// only run late, never early, so the smallest offset over the last ~64 callbacks is the
/// capture time (wake-up jitter removed).
pub struct ClockFit {
    sr: f64,
    offsets: std::collections::VecDeque<f64>,
}

impl ClockFit {
    pub fn new(sr: u32) -> Self {
        Self {
            sr: sr as f64,
            offsets: std::collections::VecDeque::with_capacity(64),
        }
    }

    pub fn anchor(&mut self, frames: u64, t_ms: f64) {
        if self.offsets.len() == 64 {
            self.offsets.pop_front();
        }
        self.offsets
            .push_back(t_ms - frames as f64 * 1000.0 / self.sr);
    }

    /// Core clock ms of the `count`-th captured frame (1-based).
    pub fn time(&self, count: u64) -> Option<f64> {
        let off = self.offsets.iter().copied().fold(f64::INFINITY, f64::min);
        off.is_finite()
            .then(|| off + count as f64 * 1000.0 / self.sr)
    }
}

/// Microphone hits and calibration measurements on the raw samples (S7b).
struct MicPath {
    sr: u32,
    version: u64,
    det: Option<OnsetDetector>,
    /// frame count before the detector's first sample
    base: u64,
    clock: ClockFit,
    /// frames popped so far
    n: u64,
    measure: Option<Measuring>,
}

struct Measuring {
    kind: MeasureKind,
    left: u64,
    meter: BandMeter,
    reply: mpsc::Sender<Measurement>,
    noise: Vec<Vec<f32>>,
    /// finds the hits to measure, band by band above the room noise
    finder: HitFinder,
    /// hits being measured: samples left in the 30 ms window, peak per band, broadband peak
    open: Vec<(u64, Vec<f32>, f32)>,
    hits: Vec<Vec<f32>>,
    peaks: Vec<f32>,
    every: u64,
}

impl MicPath {
    fn new(sr: u32) -> Self {
        Self {
            sr,
            version: u64::MAX,
            det: None,
            base: 0,
            clock: ClockFit::new(sr),
            n: 0,
            measure: None,
        }
    }

    fn sync(&mut self, shared: &MicShared) {
        let g = shared.version.load(Ordering::Relaxed);
        if g != self.version {
            self.version = g;
            let cfg = shared.onset.lock().ok().and_then(|c| *c);
            self.det = cfg.map(|c| OnsetDetector::new(self.sr, c));
            self.base = self.n;
        }
        if let Some((kind, ms, noise_db, reply)) =
            shared.measure.lock().ok().and_then(|mut m| m.take())
        {
            let samples = (ms * 0.001 * self.sr as f64) as u64;
            let meter = BandMeter::new(self.sr);
            let finder = HitFinder::new(self.sr, meter.len(), &noise_db);
            self.measure = Some(Measuring {
                kind,
                left: samples,
                meter,
                reply,
                noise: Vec::new(),
                finder,
                open: Vec::new(),
                hits: Vec::new(),
                peaks: Vec::new(),
                every: (self.sr / 100).max(1) as u64,
            });
        }
    }

    /// One raw sample; returns a hit (core clock ms, peak dB) when one completes.
    fn push(&mut self, x: f32) -> Option<(f64, f32)> {
        self.n += 1;
        if let Some(m) = self.measure.as_mut() {
            m.meter.push(x);
            let levels = || m.meter.levels_db();
            match m.kind {
                MeasureKind::Noise => {
                    if self.n.is_multiple_of(m.every) {
                        let l = levels();
                        m.noise.push(l);
                    }
                }
                MeasureKind::Hits => {
                    let found = m.finder.push(m.meter.envelopes());
                    let e = onset::db(x.abs());
                    if !m.open.is_empty() {
                        for (left, peak, broad) in &mut m.open {
                            for (p, v) in peak.iter_mut().zip(m.meter.envelopes()) {
                                *p = p.max(onset::db(v));
                            }
                            *broad = broad.max(e);
                            *left = left.saturating_sub(1);
                        }
                    }
                    let (done, open): (Vec<_>, Vec<_>) =
                        m.open.drain(..).partition(|(left, ..)| *left == 0);
                    m.open = open;
                    for (_, peak, broad) in done {
                        m.hits.push(peak);
                        m.peaks.push(broad);
                    }
                    if found {
                        m.open
                            .push(((0.030 * self.sr as f32) as u64, m.meter.levels_db(), e));
                    }
                }
            }
            m.left = m.left.saturating_sub(1);
            if m.left == 0 {
                let m = self.measure.take().expect("measuring");
                let bands_hz: Vec<f32> = onset::BAND_CENTRES
                    .iter()
                    .copied()
                    .take(m.meter.levels_db().len())
                    .collect();
                let noise_db = if m.kind == MeasureKind::Noise {
                    (0..bands_hz.len())
                        .map(|b| {
                            let mut v: Vec<f32> = m.noise.iter().map(|l| l[b]).collect();
                            v.sort_by(|a, c| a.total_cmp(c));
                            v.get(v.len() * 9 / 10).copied().unwrap_or(-120.0)
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let _ = m.reply.send(Measurement {
                    bands_hz,
                    noise_db,
                    hits_db: m.hits,
                    hit_peaks_db: m.peaks,
                });
            }
        }
        let det = self.det.as_mut()?;
        let hit = det.push(x)?;
        let count = self.base + hit.at + 1;
        self.clock.time(count).map(|t| (t, hit.peak_db))
    }
}

fn spawn_analysis(
    streams: Streams,
    sr: u32,
    logger: Arc<Logger>,
    emit: TunerEmit,
    stop: Arc<AtomicBool>,
    shared: Arc<MicShared>,
) -> Option<std::thread::JoinHandle<()>> {
    let Streams {
        samples: mut consumer,
        mut anchors,
    } = streams;
    std::thread::Builder::new()
        .name("tuner-analysis".into())
        .spawn(move || {
            let mut mic = MicPath::new(sr);
            let mut last_band = Instant::now();
            // > 48 kHz input is decimated before detection (CR-01 rule 6)
            let mut dec = Decimator::for_rate(sr);
            let sr = dec.out_rate();
            let mut det = Detector::new(sr);
            let len = det.history();
            let mut hist = vec![0.0f32; len];
            let mut filled = 0usize;
            let mut smoother = Smoother::default();
            let started = Instant::now();
            let mut heard_signal = false;
            let mut warned = false;
            let mut last_emit = Instant::now().checked_sub(EMIT_INTERVAL).unwrap_or_else(Instant::now);
            let mut last_log = Instant::now().checked_sub(LOG_INTERVAL).unwrap_or_else(Instant::now);
            let mut chunk = Vec::with_capacity(sr as usize / 10);
            // note tracking (S8): pitch frames every TRACK_INTERVAL, centred on the window
            let mut tracker: Option<NoteTracker> = None;
            let mut notes_version = u64::MAX;
            let mut last_track = Instant::now();
            let half_window_ms = len as f64 / sr as f64 * 500.0;
            while !stop.load(Ordering::Relaxed) {
                chunk.clear();
                mic.sync(&shared);
                let v = shared.notes_version.load(Ordering::Relaxed);
                if v != notes_version {
                    notes_version = v;
                    if let Some(n) = tracker.as_mut().and_then(NoteTracker::finish) {
                        emit(UiTunerEvent::Note { midi: n.midi, start_ms: n.start_ms, dur_ms: n.dur_ms, cents: n.cents });
                    }
                    tracker = shared.notes.lock().ok().and_then(|c| *c).map(NoteTracker::new);
                }
                while let Ok((frames, t)) = anchors.pop() {
                    mic.clock.anchor(frames, t);
                }
                while let Ok(s) = consumer.pop() {
                    if let Some((t_ms, db)) = mic.push(s) {
                        emit(UiTunerEvent::Hit { t_ms, db });
                    }
                    if let Some(y) = dec.push(s) {
                        chunk.push(y);
                        if chunk.len() >= hist.len() {
                            break;
                        }
                    }
                }
                if let Some(d) = mic.det.as_mut()
                    && last_band.elapsed() >= EMIT_INTERVAL
                {
                    last_band = Instant::now();
                    emit(UiTunerEvent::Band {
                        db: (d.take_meter_db() * 10.0).round() / 10.0,
                        threshold_db: (d.threshold_db() * 10.0).round() / 10.0,
                        floor_db: (d.floor_db() * 10.0).round() / 10.0,
                    });
                }
                if chunk.is_empty() {
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                }
                // slide history
                let n = chunk.len().min(len);
                hist.copy_within(n.., 0);
                hist[len - n..].copy_from_slice(&chunk[chunk.len() - n..]);
                filled = (filled + n).min(len);
                if let Some(t) = tracker.as_mut()
                    && last_track.elapsed() >= TRACK_INTERVAL
                    && let Some(now) = mic.clock.time(mic.n)
                {
                    last_track = Instant::now();
                    let recent = &hist[len - (sr as usize / 50).min(len)..];
                    let peak = recent.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                    let p = det.detect(&hist[len - filled..]);
                    let frame = Frame {
                        t_ms: now - half_window_ms,
                        freq: p.map(|p| p.freq),
                        clarity: p.map(|p| p.clarity).unwrap_or(0.0),
                        level_db: onset::db(peak),
                    };
                    if let Some(n) = t.push(frame) {
                        emit(UiTunerEvent::Note { midi: n.midi, start_ms: n.start_ms, dur_ms: n.dur_ms, cents: n.cents });
                    }
                }
                if last_emit.elapsed() < EMIT_INTERVAL {
                    continue;
                }
                last_emit = Instant::now();
                let recent = &hist[len - (sr as usize / 50).min(len)..];
                let level = recent.iter().fold(0.0f32, |m, v| m.max(v.abs())).min(1.0);
                let rms = (recent.iter().map(|v| v * v).sum::<f32>() / recent.len() as f32).sqrt();
                if rms > SILENCE_RMS {
                    heard_signal = true;
                }
                if !heard_signal && !warned && started.elapsed() > NO_SIGNAL_AFTER {
                    warned = true;
                    logger.warn(Source::Audio, "tuner.no_signal", json!({"afterMs": NO_SIGNAL_AFTER.as_millis()}));
                    emit(UiTunerEvent::NoSignal);
                }
                let pitch = det.detect(&hist[len - filled..]);
                match pitch {
                    Some(p) => {
                        let f = smoother.push(p.freq);
                        emit(UiTunerEvent::Pitch {
                            freq: f,
                            clarity: p.clarity,
                            level,
                        });
                        if last_log.elapsed() >= LOG_INTERVAL {
                            last_log = Instant::now();
                            logger.info(
                                Source::Audio,
                                "tuner.reading",
                                json!({"freq": (f * 100.0).round() / 100.0, "clarity": (p.clarity * 100.0).round() / 100.0, "level": (level * 100.0).round() / 100.0}),
                            );
                        }
                    }
                    None => {
                        smoother.reset();
                        emit(UiTunerEvent::Level { level });
                    }
                }
            }
        })
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoother_rejects_spikes_and_follows_note_changes() {
        let mut s = Smoother::default();
        for f in [110.0, 110.2, 109.9, 110.1] {
            s.push(f);
        }
        // a one-off 3-cent outlier is absorbed by the median
        assert!((s.push(110.2) - 110.1).abs() < 0.11);
        // a new note (> 50 cents away) resets immediately
        assert_eq!(s.push(146.83), 146.83);
    }

    #[test]
    fn onset_clock_fit_ignores_late_callbacks() {
        // 512-frame callbacks at 48 kHz; the first frame was captured at t = 1000 ms
        let mut c = ClockFit::new(48_000);
        let mut late = [0.0, 3.0, 0.4, 7.5, 1.0, 0.0, 2.2, 0.1];
        for (k, j) in late.iter_mut().enumerate() {
            let frames = 512 * (k as u64 + 1);
            c.anchor(frames, 1000.0 + (frames - 1) as f64 / 48.0 + *j);
        }
        // frame 1 at 1000 ms, frame 48 001 one second later
        assert!((c.time(1).unwrap() - 1000.0).abs() < 0.05);
        assert!((c.time(48_001).unwrap() - 2000.0).abs() < 0.05);
    }

    #[test]
    fn onset_mic_path_times_hits_on_the_core_clock() {
        let sr = 48_000u32;
        let shared = MicShared::default();
        *shared.onset.lock().unwrap() = Some(OnsetConfig {
            min_db: -40.0,
            ..Default::default()
        });
        shared.version.store(1, Ordering::Relaxed);
        let mut p = MicPath::new(sr);
        p.sync(&shared);
        // a snare-like burst at frame 30 000 (0.625 s); stream starts at core time 5000 ms
        let mut hits = Vec::new();
        for i in 0..60_000u64 {
            if i % 512 == 0 {
                p.clock.anchor(i + 512, 5000.0 + (i + 511) as f64 / 48.0);
            }
            let x = if (30_000..33_000).contains(&i) {
                let t = (i - 30_000) as f32 / sr as f32;
                0.3 * (2.0 * std::f32::consts::PI * 1800.0 * t).sin() * (-t / 0.02).exp()
            } else {
                0.0
            };
            if let Some(h) = p.push(x) {
                hits.push(h);
            }
        }
        assert_eq!(hits.len(), 1, "{hits:?}");
        let expected = 5000.0 + 30_000.0 / 48.0;
        assert!(
            (hits[0].0 - expected).abs() < 2.0,
            "{} vs {expected}",
            hits[0].0
        );
    }

    /// Needs a microphone: `cargo test -- --ignored live_input`.
    /// `INPUT_DEVICE="<name>"` picks a device (e.g. one that refuses a 512-frame buffer).
    #[test]
    #[ignore]
    fn live_input_opens_and_reports_level() {
        let dir = tempfile::tempdir().unwrap();
        let logger = Logger::start(dir.path().to_path_buf(), crate::storage::LogLevel::Debug);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let input = AudioInput::new(
            logger.clone(),
            Arc::new(move |e| s2.lock().unwrap().push(e)),
        );
        let device = std::env::var("INPUT_DEVICE").ok();
        // INPUT_RATE=<Hz> chooses a rate for that device (refused → falls back to Automatica)
        let mut rates = BTreeMap::new();
        if let (Some(d), Some(r)) = (
            device.clone(),
            std::env::var("INPUT_RATE")
                .ok()
                .and_then(|r| r.parse().ok()),
        ) {
            rates.insert(d, r);
        }
        input.start(device.as_deref(), &rates).expect("open input");
        std::thread::sleep(Duration::from_millis(1500));
        input.stop();
        std::thread::sleep(Duration::from_millis(300));
        let ev = seen.lock().unwrap().clone();
        println!("first: {:?}", ev.first());
        println!("events: {}", ev.len());
        println!("last: {:?}", ev.last());
        let opened = ev
            .iter()
            .find_map(|e| match e {
                UiTunerEvent::Opened { sample_rate, .. } => Some(*sample_rate),
                _ => None,
            })
            .expect("opened event");
        println!("opened at {opened} Hz");
        // EXPECT_RATE=<Hz> checks the rate actually opened (e.g. Yeti → 48000)
        if let Some(want) = std::env::var("EXPECT_RATE")
            .ok()
            .and_then(|r| r.parse::<u32>().ok())
        {
            assert_eq!(opened, want, "input opened at {opened} Hz, expected {want}");
        }
        assert!(
            ev.iter()
                .filter(|e| matches!(e, UiTunerEvent::Level { .. } | UiTunerEvent::Pitch { .. }))
                .count()
                > 10
        );
        assert!(matches!(ev.last(), Some(UiTunerEvent::Closed)));
        logger.flush();
        let log: String = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter_map(|f| std::fs::read_to_string(f.path()).ok())
            .collect();
        for line in log
            .lines()
            .filter(|l| l.contains("buffer_fallback") || l.contains("input_open"))
        {
            println!("log: {line}");
        }
    }
}

#[cfg(test)]
mod every_device {
    use super::*;

    /// Opens every input device the OS lists, at Automatica and at every offered rate,
    /// and checks that the stream runs at the rate the drop-down promised. Generic: no
    /// device names. Needs audio hardware: `cargo test -- --ignored live_input_every --nocapture`.
    #[test]
    #[ignore]
    fn live_input_every_device_every_rate() {
        let list = devices::list_devices();
        assert!(!list.inputs.is_empty(), "no input device on this machine");
        let dir = tempfile::tempdir().unwrap();
        let logger = Logger::start(dir.path().to_path_buf(), crate::storage::LogLevel::Debug);
        let mut failures = Vec::new();
        let mut checked = 0;
        println!("host {}", list.host);
        // INPUT_ONLY=<substring> limits the run to matching devices
        let only = std::env::var("INPUT_ONLY").ok();
        for d in list
            .inputs
            .iter()
            .filter(|d| only.as_deref().is_none_or(|o| d.name.contains(o)))
        {
            let mut choices: Vec<Option<u32>> = vec![None];
            choices.extend(d.sample_rates.iter().map(|r| Some(*r)));
            for choice in choices {
                let seen = Arc::new(Mutex::new(Vec::new()));
                let s2 = seen.clone();
                let input = AudioInput::new(
                    logger.clone(),
                    Arc::new(move |e| s2.lock().unwrap().push(e)),
                );
                let mut rates = BTreeMap::new();
                if let Some(r) = choice {
                    rates.insert(d.name.clone(), r);
                }
                let want = choice.or(d.default_rate);
                let res = input.start(Some(&d.name), &rates);
                std::thread::sleep(Duration::from_millis(400));
                input.stop();
                std::thread::sleep(Duration::from_millis(150));
                let ev = seen.lock().unwrap().clone();
                let opened = ev.iter().find_map(|e| match e {
                    UiTunerEvent::Opened {
                        sample_rate,
                        format,
                        ..
                    } => Some((*sample_rate, format.clone())),
                    _ => None,
                });
                let fell_back = ev
                    .iter()
                    .any(|e| matches!(e, UiTunerEvent::RateFallback { .. }));
                let data = ev
                    .iter()
                    .filter(|e| {
                        matches!(e, UiTunerEvent::Level { .. } | UiTunerEvent::Pitch { .. })
                    })
                    .count();
                let label = choice.map_or("auto".to_string(), |r| r.to_string());
                println!(
                    "{:<45} {:>7} → {:?} fallback={fell_back} events={data} {}",
                    d.name,
                    label,
                    opened,
                    res.as_ref()
                        .err()
                        .map(|e| e.to_string())
                        .unwrap_or_default()
                );
                checked += 1;
                match (&res, opened) {
                    // busy devices (another app holds them) are reported, not failed
                    (Err(e), _) if e.code == AudioErrorCode::DeviceBusy => {}
                    (Err(e), _) => failures.push(format!("{} @ {label}: {e}", d.name)),
                    (Ok(()), Some((sr, _))) if Some(sr) == want && data > 0 => {}
                    (Ok(()), Some((sr, _))) if fell_back && Some(sr) == d.default_rate => failures
                        .push(format!(
                            "{} @ {label}: offered but refused (fell back to {sr})",
                            d.name
                        )),
                    (Ok(()), o) => failures.push(format!(
                        "{} @ {label}: opened {o:?}, expected {want:?}, {data} analysis events",
                        d.name
                    )),
                }
            }
        }
        println!("checked {checked} device/rate combinations");
        assert!(failures.is_empty(), "failures:\n{}", failures.join("\n"));
    }
}

#[cfg(test)]
mod loopback {
    use super::*;
    use crate::audio::engine::Command;
    use crate::audio::output::AudioOutput;

    /// Acoustic loopback (speakers → microphone): `cargo test -- --ignored live_loopback --nocapture`.
    #[test]
    #[ignore]
    fn live_loopback_reads_reference_tone() {
        let dir = tempfile::tempdir().unwrap();
        let logger = Logger::start(dir.path().to_path_buf(), crate::storage::LogLevel::Debug);
        let out = AudioOutput::new(logger.clone(), Arc::new(|_| {}));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let input = AudioInput::new(logger, Arc::new(move |e| s2.lock().unwrap().push(e)));
        input.start(None, &BTreeMap::new()).unwrap();
        out.send(None, 256, Command::SetVolume(0.9)).unwrap();
        out.send(
            None,
            256,
            Command::Tone {
                freq: 220.0,
                gain: 0.9,
                hold: 48_000 * 2,
            },
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(2300));
        input.stop();
        out.close();
        let ev = seen.lock().unwrap().clone();
        let freqs: Vec<f32> = ev
            .iter()
            .filter_map(|e| {
                if let UiTunerEvent::Pitch { freq, .. } = e {
                    Some(*freq)
                } else {
                    None
                }
            })
            .collect();
        let max_level = ev
            .iter()
            .filter_map(|e| match e {
                UiTunerEvent::Pitch { level, .. } | UiTunerEvent::Level { level } => Some(*level),
                _ => None,
            })
            .fold(0.0f32, f32::max);
        println!("pitch readings: {} max level {max_level:.3}", freqs.len());
        println!(
            "readings: {:?}",
            freqs
                .iter()
                .map(|f| (f * 10.0).round() / 10.0)
                .collect::<Vec<_>>()
        );
        let near = freqs
            .iter()
            .filter(|f| (1200.0 * (**f / 220.0).log2()).abs() < 10.0)
            .count();
        assert!(
            near >= 5,
            "expected several readings near 220 Hz, got {near}"
        );
    }
}
