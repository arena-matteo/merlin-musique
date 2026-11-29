//! Microphone capture for the tuner (no webview getUserMedia).
//!
//! cpal input callback → mono downmix → lock-free ring → analysis thread
//! (pitch detection every hop, median smoothing) → UI events on `tuner`.
//! A "no signal" warning after 3 s of silence covers the macOS case where a
//! denied microphone silently delivers zeros [S75].

use super::devices::{self, AudioError, AudioErrorCode};
use crate::dsp::pitch::{Detector, SILENCE_RMS};
use crate::logging::{Logger, Source};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use serde::Serialize;
use serde_json::json;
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

    pub fn start(&self, device: Option<&str>) -> Result<(), AudioError> {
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
        let stop2 = stop.clone();
        std::thread::Builder::new()
            .name("audio-input".into())
            .spawn(move || {
                let (err_tx, err_rx) = mpsc::channel::<AudioError>();
                let mut opened = open_input(device.as_deref(), Some(INPUT_BUFFER), err_tx.clone());
                if let Err(e) = &opened
                    && e.code == AudioErrorCode::UnsupportedConfig
                {
                    logger.warn(
                        Source::Audio,
                        "audio.buffer_fallback",
                        json!({"stream": "input", "requested": INPUT_BUFFER, "detail": e.detail}),
                    );
                    opened = open_input(device.as_deref(), None, err_tx);
                }
                let (stream, consumer, name, sr) = match opened {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                logger.info(
                    Source::Audio,
                    "tuner.input_open",
                    json!({"device": name, "sampleRate": sr}),
                );
                emit(UiTunerEvent::Opened {
                    device: name.clone(),
                    sample_rate: sr,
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

type Opened = (cpal::Stream, rtrb::Consumer<f32>, String, u32);

/// Preferred capture buffer; devices that refuse it fall back to their default.
const INPUT_BUFFER: u32 = 512;

fn open_input(
    device: Option<&str>,
    buffer_frames: Option<u32>,
    err_tx: mpsc::Sender<AudioError>,
) -> Result<Opened, AudioError> {
    let dev = devices::find_input(device)?;
    let name = devices::device_name(&dev);
    let default = dev.default_input_config()?;
    let ranges: Vec<_> = dev
        .supported_input_configs()
        .map(|r| r.collect())
        .unwrap_or_default();
    let config = devices::choose_config(default, &ranges, buffer_frames);
    let sr = config.sample_rate;
    let (producer, consumer) = rtrb::RingBuffer::new(sr as usize); // 1 s of headroom
    let on_err = move |e: cpal::Error| {
        let _ = err_tx.send(e.into());
    };
    let stream = match default.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&dev, &config, producer, on_err),
        cpal::SampleFormat::I16 => build::<i16>(&dev, &config, producer, on_err),
        cpal::SampleFormat::U16 => build::<u16>(&dev, &config, producer, on_err),
        cpal::SampleFormat::I32 => build::<i32>(&dev, &config, producer, on_err),
        f => {
            return Err(AudioError::new(
                AudioErrorCode::UnsupportedConfig,
                format!("sample format {f:?}"),
            ));
        }
    }?;
    stream.play()?;
    Ok((stream, consumer, name, sr))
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
                    chunk.push(s);
                    if chunk.len() >= hist.len() {
                        break;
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
        input.start(device.as_deref()).expect("open input");
        std::thread::sleep(Duration::from_millis(1500));
        input.stop();
        std::thread::sleep(Duration::from_millis(300));
        let ev = seen.lock().unwrap().clone();
        println!("first: {:?}", ev.first());
        println!("events: {}", ev.len());
        println!("last: {:?}", ev.last());
        assert!(matches!(ev.first(), Some(UiTunerEvent::Opened { .. })));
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
        input.start(None).unwrap();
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
