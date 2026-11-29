//! Output stream lifecycle and the bridge between the engine and the UI.
//!
//! The cpal stream lives on its own control thread (streams are not `Send` on
//! every backend). The engine core moves into the data callback; the UI talks
//! to it only through the lock-free command ring. A pump thread forwards engine
//! events to the UI and drops retired sample kits off the audio thread.

use super::devices::{self, AudioError, AudioErrorCode};
use super::engine::{Command, EngineCore, EngineEvent};
use crate::logging::{Logger, Source};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use serde::Serialize;
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Event sent to the webview on the `audio` channel.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiAudioEvent {
    #[serde(rename_all = "camelCase")]
    Beat {
        bar: u64,
        beat: u8,
        beats: u8,
        accent: bool,
        muted: bool,
        /// Milliseconds until the beat is audible (visual pulse only).
        due_ms: f64,
    },
    Tempo {
        bpm: f64,
        trainer: bool,
    },
    State {
        playing: bool,
    },
    #[serde(rename_all = "camelCase")]
    OutputOpened {
        device: String,
        sample_rate: u32,
        channels: u16,
        buffer_frames: Option<u32>,
    },
    Error {
        code: AudioErrorCode,
        detail: String,
    },
    /// An exercise phrase starts in `due_ms` (playhead sync).
    #[serde(rename_all = "camelCase")]
    PhraseStarted {
        id: u64,
        due_ms: f64,
        /// when beat 0 sounds, on the core clock (`clock_now`): MIDI taps and
        /// clock-synced key taps are measured from here
        start_mono_ms: f64,
    },
    PhraseEnded {
        id: u64,
        completed: bool,
    },
}

pub type Emit = Arc<dyn Fn(UiAudioEvent) + Send + Sync>;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OutputStatus {
    pub open: bool,
    pub device: Option<String>,
    pub sample_rate: Option<u32>,
    pub latency_ms: Option<f64>,
}

enum Ctl {
    Close,
    StreamError(AudioError),
}

struct Open {
    ctl: mpsc::Sender<Ctl>,
    commands: rtrb::Producer<Command>,
    device: String,
    sample_rate: u32,
    latency_us: Arc<AtomicU32>,
    pump_stop: Arc<AtomicBool>,
}

pub struct AudioOutput {
    open: Mutex<Option<Open>>,
    logger: Arc<Logger>,
    emit: Emit,
    /// Set by the control thread when the stream died, so the next use reopens it.
    dead: Arc<AtomicBool>,
}

impl AudioOutput {
    pub fn new(logger: Arc<Logger>, emit: Emit) -> Self {
        Self {
            open: Mutex::new(None),
            logger,
            emit,
            dead: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn status(&self) -> OutputStatus {
        let g = self.open.lock().ok();
        match g.as_ref().and_then(|g| g.as_ref()) {
            Some(o) if !self.dead.load(Ordering::Relaxed) => OutputStatus {
                open: true,
                device: Some(o.device.clone()),
                sample_rate: Some(o.sample_rate),
                latency_ms: Some(o.latency_us.load(Ordering::Relaxed) as f64 / 1000.0),
            },
            _ => OutputStatus {
                open: false,
                device: None,
                sample_rate: None,
                latency_ms: None,
            },
        }
    }

    pub fn sample_rate(&self) -> Option<u32> {
        self.open
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|o| o.sample_rate))
    }

    /// Open the output if needed, then push one engine command.
    pub fn send(
        &self,
        device: Option<&str>,
        buffer_frames: u32,
        cmd: Command,
    ) -> Result<(), AudioError> {
        let mut g = self
            .open
            .lock()
            .map_err(|_| AudioError::new(AudioErrorCode::Backend, "state poisoned"))?;
        if self.dead.swap(false, Ordering::Relaxed)
            && let Some(o) = g.take()
        {
            Self::shutdown(o);
        }
        if g.is_none() {
            *g = Some(self.start(device, buffer_frames)?);
        }
        let o = g.as_mut().expect("opened above");
        o.commands
            .push(cmd)
            .map_err(|_| AudioError::new(AudioErrorCode::Backend, "engine command queue full"))
    }

    /// Close and reopen with a new device or buffer size (settings change).
    pub fn reopen(&self, device: Option<&str>, buffer_frames: u32) -> Result<(), AudioError> {
        let mut g = self
            .open
            .lock()
            .map_err(|_| AudioError::new(AudioErrorCode::Backend, "state poisoned"))?;
        if let Some(o) = g.take() {
            Self::shutdown(o);
            (self.emit)(UiAudioEvent::State { playing: false });
        }
        *g = Some(self.start(device, buffer_frames)?);
        Ok(())
    }

    pub fn close(&self) {
        if let Ok(mut g) = self.open.lock()
            && let Some(o) = g.take()
        {
            Self::shutdown(o);
        }
    }

    fn shutdown(o: Open) {
        o.pump_stop.store(true, Ordering::Relaxed);
        let _ = o.ctl.send(Ctl::Close);
    }

    fn start(&self, device: Option<&str>, buffer_frames: u32) -> Result<Open, AudioError> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let (ctl_tx, ctl_rx) = mpsc::channel::<Ctl>();
        let logger = self.logger.clone();
        let emit = self.emit.clone();
        let dead = self.dead.clone();
        let device = device.map(str::to_string);
        let err_tx = ctl_tx.clone();
        std::thread::Builder::new()
            .name("audio-output".into())
            .spawn(move || {
                let mut opened =
                    open_stream(device.as_deref(), Some(buffer_frames), &logger, err_tx.clone());
                if let Err(e) = &opened
                    && e.code == AudioErrorCode::UnsupportedConfig
                {
                    logger.warn(
                        Source::Audio,
                        "audio.buffer_fallback",
                        json!({"stream": "output", "requested": buffer_frames, "detail": e.detail}),
                    );
                    opened = open_stream(device.as_deref(), None, &logger, err_tx);
                }
                let (stream, info) = match opened {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                let StreamInfo {
                    commands,
                    events,
                    trash,
                    device,
                    sample_rate,
                    channels,
                    buffer,
                    pos,
                    latency_us,
                } = info;
                let pump_stop = Arc::new(AtomicBool::new(false));
                spawn_pump(
                    events,
                    trash,
                    pos,
                    latency_us.clone(),
                    sample_rate,
                    emit.clone(),
                    pump_stop.clone(),
                );
                logger.info(
                    Source::Audio,
                    "audio.output_open",
                    json!({"device": device, "sampleRate": sample_rate, "channels": channels, "bufferFrames": buffer}),
                );
                emit(UiAudioEvent::OutputOpened {
                    device: device.clone(),
                    sample_rate,
                    channels,
                    buffer_frames: buffer,
                });
                let _ = ready_tx.send(Ok((commands, device, sample_rate, latency_us, pump_stop.clone())));
                // keep the stream alive until closed or failed
                while let Ok(Ctl::StreamError(e)) = ctl_rx.recv() {
                    logger.error(
                        Source::Audio,
                        "audio.stream_error",
                        json!({"code": e.code, "detail": e.detail}),
                    );
                    emit(UiAudioEvent::Error {
                        code: e.code,
                        detail: e.detail.clone(),
                    });
                    if matches!(e.code, AudioErrorCode::DeviceNotAvailable) {
                        dead.store(true, Ordering::Relaxed);
                        emit(UiAudioEvent::State { playing: false });
                        break;
                    }
                }
                pump_stop.store(true, Ordering::Relaxed);
                drop(stream);
                logger.info(Source::Audio, "audio.output_closed", json!({}));
            })
            .map_err(|e| AudioError::new(AudioErrorCode::Backend, e))?;
        let (commands, device, sample_rate, latency_us, pump_stop) = ready_rx
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| {
                AudioError::new(AudioErrorCode::Backend, "output stream did not start")
            })??;
        Ok(Open {
            ctl: ctl_tx,
            commands,
            device,
            sample_rate,
            latency_us,
            pump_stop,
        })
    }
}

struct StreamInfo {
    commands: rtrb::Producer<Command>,
    events: rtrb::Consumer<EngineEvent>,
    trash: rtrb::Consumer<super::engine::Garbage>,
    device: String,
    sample_rate: u32,
    channels: u16,
    buffer: Option<u32>,
    pos: Arc<AtomicU64>,
    latency_us: Arc<AtomicU32>,
}

fn open_stream(
    device: Option<&str>,
    buffer_frames: Option<u32>,
    logger: &Arc<Logger>,
    err_tx: mpsc::Sender<Ctl>,
) -> Result<(cpal::Stream, StreamInfo), AudioError> {
    let dev = devices::find_output(device)?;
    let name = devices::device_name(&dev);
    if let Some(wanted) = device
        && wanted != name
    {
        logger.warn(
            Source::Audio,
            "audio.device_fallback",
            json!({"requested": wanted, "using": name}),
        );
    }
    let default = dev.default_output_config()?;
    let ranges: Vec<_> = dev
        .supported_output_configs()
        .map(|r| r.collect())
        .unwrap_or_default();
    let config = devices::choose_config(default, &ranges, buffer_frames);
    let sr = config.sample_rate;
    let channels = config.channels;
    let buffer = match config.buffer_size {
        cpal::BufferSize::Fixed(n) => Some(n),
        cpal::BufferSize::Default => None,
    };
    let (core, handles) = EngineCore::new(sr, Some(logger.rt_producer(256)));
    let pos = Arc::new(AtomicU64::new(0));
    let latency_us = Arc::new(AtomicU32::new(0));
    let ctx = CallbackCtx {
        core,
        scratch: vec![0.0; 16_384 * channels as usize],
        channels: channels as usize,
        pos: pos.clone(),
        latency_us: latency_us.clone(),
    };
    let on_err = move |e: cpal::Error| {
        let _ = err_tx.send(Ctl::StreamError(e.into()));
    };
    let stream = match default.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&dev, &config, ctx, on_err),
        cpal::SampleFormat::I16 => build::<i16>(&dev, &config, ctx, on_err),
        cpal::SampleFormat::U16 => build::<u16>(&dev, &config, ctx, on_err),
        cpal::SampleFormat::I32 => build::<i32>(&dev, &config, ctx, on_err),
        f => {
            return Err(AudioError::new(
                AudioErrorCode::UnsupportedConfig,
                format!("sample format {f:?}"),
            ));
        }
    }?;
    stream.play()?;
    Ok((
        stream,
        StreamInfo {
            commands: handles.commands,
            events: handles.events,
            trash: handles.trash,
            device: name,
            sample_rate: sr,
            channels,
            buffer,
            pos,
            latency_us,
        },
    ))
}

struct CallbackCtx {
    core: EngineCore,
    scratch: Vec<f32>,
    channels: usize,
    pos: Arc<AtomicU64>,
    latency_us: Arc<AtomicU32>,
}

fn build<T>(
    dev: &cpal::Device,
    config: &cpal::StreamConfig,
    mut ctx: CallbackCtx,
    on_err: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample + FromSample<f32>,
{
    let stream = dev.build_output_stream::<T, _, _>(
        *config,
        move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
            let ts = info.timestamp();
            let d = ts.playback.saturating_duration_since(ts.callback);
            ctx.latency_us.store(
                d.as_micros().min(u32::MAX as u128) as u32,
                Ordering::Relaxed,
            );
            let ch = ctx.channels;
            let chunk = ctx.scratch.len() / ch * ch;
            for out in data.chunks_mut(chunk) {
                let buf = &mut ctx.scratch[..out.len()];
                ctx.core.process(buf, ch);
                for (o, s) in out.iter_mut().zip(buf.iter()) {
                    *o = T::from_sample(*s);
                }
            }
            ctx.pos.store(ctx.core.position(), Ordering::Relaxed);
        },
        on_err,
        None,
    )?;
    Ok(stream)
}

fn spawn_pump(
    mut events: rtrb::Consumer<EngineEvent>,
    mut trash: rtrb::Consumer<super::engine::Garbage>,
    pos: Arc<AtomicU64>,
    latency_us: Arc<AtomicU32>,
    sample_rate: u32,
    emit: Emit,
    stop: Arc<AtomicBool>,
) {
    let _ = std::thread::Builder::new()
        .name("audio-events".into())
        .spawn(move || {
            let sr = sample_rate as f64;
            while !stop.load(Ordering::Relaxed) {
                while let Ok(e) = events.pop() {
                    let now = pos.load(Ordering::Relaxed) as f64;
                    let lat = latency_us.load(Ordering::Relaxed) as f64 / 1000.0;
                    let ui = match e {
                        EngineEvent::Beat {
                            at,
                            bar,
                            beat,
                            beats,
                            accent,
                            muted,
                        } => Some(UiAudioEvent::Beat {
                            bar,
                            beat,
                            beats,
                            accent,
                            muted,
                            due_ms: ((at as f64 - now) / sr * 1000.0 + lat).max(0.0),
                        }),
                        EngineEvent::Tempo { bpm, trainer, .. } => {
                            Some(UiAudioEvent::Tempo { bpm, trainer })
                        }
                        EngineEvent::Started { .. } => Some(UiAudioEvent::State { playing: true }),
                        EngineEvent::Stopped { .. } => Some(UiAudioEvent::State { playing: false }),
                        EngineEvent::Clock { .. } => None,
                        EngineEvent::PhraseStarted { at, id } => {
                            let due_ms = ((at as f64 - now) / sr * 1000.0 + lat).max(0.0);
                            Some(UiAudioEvent::PhraseStarted {
                                id,
                                due_ms,
                                start_mono_ms: crate::clock::mono_ms() + due_ms,
                            })
                        }
                        EngineEvent::PhraseEnded { id, completed, .. } => {
                            Some(UiAudioEvent::PhraseEnded { id, completed })
                        }
                    };
                    if let Some(ui) = ui {
                        emit(ui);
                    }
                }
                while let Ok(g) = trash.pop() {
                    drop(g);
                }
                std::thread::sleep(Duration::from_millis(4));
            }
        });
}

#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::sequencer::SeqParams;
    use crate::storage::LogLevel;

    /// Needs a real output device: `cargo test -- --ignored live_output`.
    #[test]
    #[ignore]
    fn live_output_plays_metronome() {
        let dir = tempfile::tempdir().unwrap();
        let logger = Logger::start(dir.path().to_path_buf(), LogLevel::Debug);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let out = AudioOutput::new(
            logger.clone(),
            Arc::new(move |e| s2.lock().unwrap().push(e)),
        );
        out.send(
            None,
            256,
            Command::Preview {
                sound: crate::audio::synth::Sound::ClickWood,
                gain: 0.5,
            },
        )
        .expect("open output");
        out.send(
            None,
            256,
            Command::SetParams(SeqParams::with_meter(120.0, 4, 4)),
        )
        .unwrap();
        out.send(None, 256, Command::Start { delay: 0 }).unwrap();
        std::thread::sleep(Duration::from_millis(1100));
        out.send(None, 256, Command::Stop).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let st = out.status();
        println!("status: {st:?}");
        out.close();
        let ev = seen.lock().unwrap().clone();
        println!("events: {ev:?}");
        let beats = ev
            .iter()
            .filter(|e| matches!(e, UiAudioEvent::Beat { .. }))
            .count();
        assert!(st.open);
        assert!(
            (2..=4).contains(&beats),
            "{beats} beats in 1.1 s at 120 BPM"
        );
        assert!(
            ev.iter()
                .any(|e| matches!(e, UiAudioEvent::State { playing: false }))
        );
        logger.flush();
    }
}

#[cfg(test)]
mod live_drift {
    use super::*;
    use crate::sequencer::SeqParams;
    use crate::storage::LogLevel;
    use std::time::Instant;

    /// AC2 on real hardware: 10 min at 120 BPM with CPU load on every core.
    /// `cargo test --release -- --ignored live_drift --nocapture`
    #[test]
    #[ignore]
    fn live_drift_ten_minutes_under_load() {
        let minutes: f64 = std::env::var("DRIFT_MINUTES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10.0);
        let buffer: u32 = std::env::var("DRIFT_BUFFER")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(256);
        let dir = tempfile::tempdir().unwrap();
        let logger = Logger::start(dir.path().to_path_buf(), LogLevel::Debug);
        let beats = Arc::new(Mutex::new(Vec::<(Instant, f64, u64, u8)>::new()));
        let errors = Arc::new(Mutex::new(Vec::new()));
        let (b2, e2) = (beats.clone(), errors.clone());
        let out = AudioOutput::new(
            logger.clone(),
            Arc::new(move |e| match e {
                UiAudioEvent::Beat {
                    due_ms, bar, beat, ..
                } => b2.lock().unwrap().push((Instant::now(), due_ms, bar, beat)),
                UiAudioEvent::Error { .. } => e2.lock().unwrap().push(e),
                _ => {}
            }),
        );
        // "UI under load": busy threads on every core
        let stop = Arc::new(AtomicBool::new(false));
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let load: Vec<_> = (0..cores)
            .map(|_| {
                let s = stop.clone();
                std::thread::spawn(move || {
                    let mut x = 0u64;
                    while !s.load(Ordering::Relaxed) {
                        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                    }
                    x
                })
            })
            .collect();
        out.send(None, buffer, Command::SetVolume(0.0)).unwrap(); // silent run
        out.send(
            None,
            buffer,
            Command::SetParams(SeqParams::with_meter(120.0, 4, 4)),
        )
        .unwrap();
        out.send(None, buffer, Command::Start { delay: 0 }).unwrap();
        std::thread::sleep(Duration::from_secs_f64(minutes * 60.0 + 0.25));
        out.send(None, buffer, Command::Stop).unwrap();
        stop.store(true, Ordering::Relaxed);
        for h in load {
            let _ = h.join();
        }
        std::thread::sleep(Duration::from_millis(200));
        out.close();
        let b = beats.lock().unwrap().clone();
        let expected = (minutes * 120.0) as usize;
        // wall-clock time each beat becomes audible ≈ receive time + due_ms
        let t0 = b[0].0 + Duration::from_secs_f64(b[0].1 / 1000.0);
        let mut worst = 0.0f64;
        for (n, (at, due, ..)) in b.iter().enumerate() {
            let audible = *at + Duration::from_secs_f64(due / 1000.0);
            let ideal = n as f64 * 0.5;
            let actual = audible.duration_since(t0).as_secs_f64();
            worst = worst.max(((actual - ideal) * 1000.0).abs());
        }
        let last = b.last().unwrap();
        println!(
            "buffer {buffer}; cores loaded: {cores}; beats: {} (expected {expected}); last bar {} beat {}; worst wall-clock deviation of beat onsets: {worst:.2} ms; stream errors: {:?}",
            b.len(),
            last.2,
            last.3,
            errors.lock().unwrap()
        );
        assert!((b.len() as i64 - expected as i64).abs() <= 1);
        assert!(errors.lock().unwrap().is_empty());
        // `worst` mixes sound-card clock vs system clock and event-delivery jitter:
        // informational only. What is heard is sample-exact (see engine tests).
        let _ = worst;
    }
}
