//! Microphone capture for the tuner (no webview getUserMedia).
//!
//! cpal input callback → mono downmix → lock-free ring → analysis thread
//! (pitch detection every hop, median smoothing) → UI events on `tuner`.
//! A "no signal" warning after 3 s of silence covers the macOS case where a
//! denied microphone silently delivers zeros [S75].

use super::devices::{self, AudioError, AudioErrorCode};
use crate::dsp::pitch::{Decimator, Detector, SILENCE_RMS};
use crate::logging::{Logger, Source};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const NO_SIGNAL_AFTER: Duration = Duration::from_secs(3);
const EMIT_INTERVAL: Duration = Duration::from_millis(33);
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

struct InputOpen {
    stop: Arc<AtomicBool>,
    ctl: mpsc::Sender<()>,
}

pub struct AudioInput {
    open: Mutex<Option<InputOpen>>,
    logger: Arc<Logger>,
    emit: TunerEmit,
}

impl AudioInput {
    pub fn new(logger: Arc<Logger>, emit: TunerEmit) -> Self {
        Self {
            open: Mutex::new(None),
            logger,
            emit,
        }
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
        std::thread::Builder::new()
            .name("audio-input".into())
            .spawn(move || {
                let (err_tx, err_rx) = mpsc::channel::<AudioError>();
                let opened = open_with_fallbacks(device.as_deref(), &rates, &logger, &emit, err_tx);
                let Opened { stream, consumer, name, sample_rate: sr, format, choice } = match opened {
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
                let analysis =
                    spawn_analysis(consumer, sr, logger.clone(), emit.clone(), stop2.clone());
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
    let on_err = move |e: cpal::Error| {
        let _ = err_tx.send(e.into());
    };
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(dev, &config, producer, on_err),
        cpal::SampleFormat::I16 => build::<i16>(dev, &config, producer, on_err),
        cpal::SampleFormat::U16 => build::<u16>(dev, &config, producer, on_err),
        cpal::SampleFormat::I32 => build::<i32>(dev, &config, producer, on_err),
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
    on_err: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = config.channels.max(1) as usize;
    let stream = dev.build_input_stream::<T, _, _>(
        *config,
        move |data: &[T], _info: &cpal::InputCallbackInfo| {
            for frame in data.chunks(ch) {
                let s: f32 = frame.iter().map(|x| x.to_sample::<f32>()).sum::<f32>() / ch as f32;
                let _ = producer.push(s); // ring full → drop (analysis is behind)
            }
        },
        on_err,
        None,
    )?;
    Ok(stream)
}

fn spawn_analysis(
    mut consumer: rtrb::Consumer<f32>,
    sr: u32,
    logger: Arc<Logger>,
    emit: TunerEmit,
    stop: Arc<AtomicBool>,
) -> Option<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("tuner-analysis".into())
        .spawn(move || {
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
            while !stop.load(Ordering::Relaxed) {
                chunk.clear();
                while let Ok(s) = consumer.pop() {
                    if let Some(y) = dec.push(s) {
                        chunk.push(y);
                        if chunk.len() >= hist.len() {
                            break;
                        }
                    }
                }
                if chunk.is_empty() {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
                // slide history
                let n = chunk.len().min(len);
                hist.copy_within(n.., 0);
                hist[len - n..].copy_from_slice(&chunk[chunk.len() - n..]);
                filled = (filled + n).min(len);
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
