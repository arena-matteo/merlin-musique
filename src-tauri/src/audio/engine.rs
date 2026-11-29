//! Output engine (ARCHITECTURE §4).
//!
//! `EngineCore` is the code that runs inside the audio callback. It is pure
//! (no cpal), so it can be rendered offline in tests. It receives commands
//! through a lock-free `rtrb` ring, renders the sequencer and the voice pool
//! sample-accurately, and publishes events (beats, tempo, stop) through another
//! ring. Nothing in `process` allocates or locks.

use super::samples::{SampleKit, SampleVoices};
use super::synth::{Sound, Voice, VoicePool};
use crate::logging::{RtLog, RtLogProducer, Source};
use crate::sequencer::{SeqEvent, SeqParams, Sequencer};
use crate::storage::LogLevel;
use std::sync::Arc;

pub const MAX_VOICES: usize = 48;
const MAX_HITS_PER_BLOCK: usize = 256;
pub const COMMAND_CAPACITY: usize = 256;
pub const EVENT_CAPACITY: usize = 1024;

pub enum Command {
    /// Start the metronome `delay` samples after the next block start.
    Start {
        delay: u32,
    },
    Stop,
    SetParams(SeqParams),
    SetVolume(f32),
    /// Play a single sound now (UI preview, tap feedback).
    Preview {
        sound: Sound,
        gain: f32,
    },
    /// Start a reference tone; `hold` in samples (`u32::MAX` = until `StopTone`).
    Tone {
        freq: f32,
        gain: f32,
        hold: u32,
    },
    StopTone,
    /// Use samples for these sounds (D-09); `None` = synthesized only.
    SetKit(Option<Arc<SampleKit>>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EngineEvent {
    /// `at` is the stream sample position of the beat onset.
    Beat {
        at: u64,
        bar: u64,
        beat: u8,
        beats: u8,
        accent: bool,
        muted: bool,
    },
    Tempo {
        at: u64,
        bpm: f64,
        trainer: bool,
    },
    Started {
        at: u64,
    },
    Stopped {
        at: u64,
    },
    /// Rendered up to this sample position (sent once per block for UI clock mapping).
    Clock {
        rendered: u64,
    },
}

pub struct EngineCore {
    sr: u32,
    commands: rtrb::Consumer<Command>,
    events: rtrb::Producer<EngineEvent>,
    /// Old sample kits go back to a normal thread to be dropped (no free in the callback).
    trash: rtrb::Producer<Arc<SampleKit>>,
    seq: Sequencer,
    voices: VoicePool<MAX_VOICES>,
    samples: SampleVoices,
    kit: Option<Arc<SampleKit>>,
    pos: u64,
    volume: f32,
    gain: f32,
    pending_start: Option<u64>,
    hits: [(u64, Sound, f32, bool); MAX_HITS_PER_BLOCK],
    rt_log: Option<RtLogProducer>,
    clock_every: u32,
    blocks: u32,
}

pub struct EngineHandles {
    pub commands: rtrb::Producer<Command>,
    pub events: rtrb::Consumer<EngineEvent>,
    pub trash: rtrb::Consumer<Arc<SampleKit>>,
}

impl EngineCore {
    pub fn new(sample_rate: u32, rt_log: Option<RtLogProducer>) -> (Self, EngineHandles) {
        let (cp, cc) = rtrb::RingBuffer::new(COMMAND_CAPACITY);
        let (ep, ec) = rtrb::RingBuffer::new(EVENT_CAPACITY);
        let (tp, tc) = rtrb::RingBuffer::new(8);
        let core = Self {
            sr: sample_rate,
            commands: cc,
            events: ep,
            trash: tp,
            seq: Sequencer::new(SeqParams::default(), sample_rate),
            voices: VoicePool::default(),
            samples: SampleVoices::default(),
            kit: None,
            pos: 0,
            volume: 0.8,
            gain: 0.8,
            pending_start: None,
            hits: [(0, Sound::ClickTick, 0.0, false); MAX_HITS_PER_BLOCK],
            rt_log,
            clock_every: (sample_rate / 256 / 30).max(1), // ≈30 clock events/s at 256 frames
            blocks: 0,
        };
        (
            core,
            EngineHandles {
                commands: cp,
                events: ec,
                trash: tc,
            },
        )
    }

    pub fn sample_rate(&self) -> u32 {
        self.sr
    }

    pub fn position(&self) -> u64 {
        self.pos
    }

    fn rt(&mut self, level: LogLevel, event: &'static str, a: f64, b: f64) {
        if let Some(l) = self.rt_log.as_mut() {
            l.push(RtLog {
                level,
                source: Source::Audio,
                event,
                a,
                b,
            });
        }
    }

    fn send(&mut self, e: EngineEvent) {
        if self.events.push(e).is_err() {
            self.rt(LogLevel::Warn, "audio.event_overflow", 0.0, 0.0);
        }
    }

    fn handle_commands(&mut self) {
        while let Ok(cmd) = self.commands.pop() {
            match cmd {
                Command::Start { delay } => self.pending_start = Some(self.pos + delay as u64),
                Command::Stop => {
                    self.pending_start = None;
                    if self.seq.is_running() {
                        self.seq.stop();
                        let at = self.pos;
                        self.send(EngineEvent::Stopped { at });
                    }
                }
                Command::SetParams(p) => self.seq.set_params(p),
                Command::SetVolume(v) => self.volume = v.clamp(0.0, 1.0),
                Command::Preview { sound, gain } => self.play(sound, gain, false),
                Command::Tone { freq, gain, hold } => {
                    self.voices.release_tones();
                    self.voices.insert(Voice::tone(freq, gain, hold));
                }
                Command::StopTone => self.voices.release_tones(),
                Command::SetKit(kit) => {
                    self.samples.silence();
                    if let Some(old) = std::mem::replace(&mut self.kit, kit)
                        && let Err(rtrb::PushError::Full(old)) = self.trash.push(old)
                    {
                        // trash ring full: keep the old kit alive rather than free it here
                        std::mem::forget(old);
                    }
                }
            }
        }
    }

    fn play(&mut self, sound: Sound, gain: f32, accent: bool) {
        if let Some(kit) = self.kit.as_ref()
            && let Some(idx) = kit.index_of(sound)
        {
            self.samples.play(idx, gain);
            return;
        }
        self.voices.play(sound, gain, accent);
    }

    /// Fill an interleaved buffer of `frames · channels` samples.
    pub fn process(&mut self, out: &mut [f32], channels: usize) {
        let channels = channels.max(1);
        let frames = out.len() / channels;
        let start = self.pos;
        let end = start + frames as u64;
        self.handle_commands();

        if let Some(at) = self.pending_start
            && at < end
        {
            self.pending_start = None;
            let at = at.max(start);
            self.seq.start(at);
            self.send(EngineEvent::Started { at });
        }

        // collect scheduled hits for this block
        let mut n = 0usize;
        let mut overflow = false;
        let mut beat_events = [None; 32];
        let mut nb = 0usize;
        {
            let hits = &mut self.hits;
            self.seq.render(start, end, &mut |e| match e {
                SeqEvent::Hit {
                    at,
                    sound,
                    gain,
                    accent,
                } => {
                    if n < MAX_HITS_PER_BLOCK {
                        hits[n] = (at, sound, gain, accent);
                        n += 1;
                    } else {
                        overflow = true;
                    }
                }
                SeqEvent::Beat {
                    at,
                    bar,
                    beat,
                    beats,
                    accent,
                    muted,
                } => {
                    if nb < beat_events.len() {
                        beat_events[nb] = Some(EngineEvent::Beat {
                            at,
                            bar,
                            beat,
                            beats,
                            accent,
                            muted,
                        });
                        nb += 1;
                    }
                }
                SeqEvent::Tempo { at, bpm, trainer } => {
                    if nb < beat_events.len() {
                        beat_events[nb] = Some(EngineEvent::Tempo { at, bpm, trainer });
                        nb += 1;
                    }
                }
            });
        }
        for e in beat_events.iter().take(nb).flatten() {
            self.send(*e);
        }
        if overflow {
            self.rt(LogLevel::Warn, "audio.hit_overflow", n as f64, 0.0);
        }

        let sr = self.sr as f32;
        let mut h = 0usize;
        // one-pole smoothing of the master volume (≈5 ms) to avoid zipper noise
        let k = 1.0 - (-1.0 / (0.005 * sr)).exp();
        for f in 0..frames {
            let t = start + f as u64;
            while h < n && self.hits[h].0 <= t {
                let (_, sound, gain, accent) = self.hits[h];
                self.play(sound, gain, accent);
                h += 1;
            }
            self.gain += k * (self.volume - self.gain);
            let kit = self.kit.as_deref();
            let s = (self.voices.next(sr) + self.samples.next(kit)) * self.gain;
            // soft clip keeps peaks below 0 dBFS without hard distortion
            let y = s.clamp(-1.5, 1.5);
            let y = y - y * y * y / 6.75;
            for c in 0..channels {
                out[f * channels + c] = y;
            }
        }
        self.pos = end;
        self.blocks = self.blocks.wrapping_add(1);
        if self.blocks.is_multiple_of(self.clock_every) {
            self.send(EngineEvent::Clock { rendered: end });
        }
    }
}

#[cfg(test)]
pub(crate) mod alloc_counter {
    //! Counts heap allocations made by the current thread while enabled.
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    pub struct Counting;

    thread_local! {
        static ENABLED: Cell<bool> = const { Cell::new(false) };
        static COUNT: Cell<usize> = const { Cell::new(0) };
    }

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if ENABLED.with(|e| e.get()) {
                COUNT.with(|c| c.set(c.get() + 1));
            }
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            if ENABLED.with(|e| e.get()) {
                COUNT.with(|c| c.set(c.get() + 1));
            }
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            if ENABLED.with(|e| e.get()) {
                COUNT.with(|c| c.set(c.get() + 1));
            }
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }

    #[global_allocator]
    static GLOBAL: Counting = Counting;

    /// Run `f` and return how many allocations/frees it made on this thread.
    pub fn count<R>(f: impl FnOnce() -> R) -> (R, usize) {
        COUNT.with(|c| c.set(0));
        ENABLED.with(|e| e.set(true));
        let r = f();
        ENABLED.with(|e| e.set(false));
        (r, COUNT.with(|c| c.get()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequencer::{GrooveStyle, SoundSet, Subdivision};

    const SR: u32 = 48_000;

    fn engine() -> (EngineCore, EngineHandles) {
        EngineCore::new(SR, None)
    }

    /// Render `seconds` offline in blocks of `block` frames (stereo).
    fn render(core: &mut EngineCore, seconds: f64, block: usize) -> Vec<f32> {
        let total = (seconds * SR as f64) as usize;
        let mut mono = Vec::with_capacity(total);
        let mut buf = vec![0.0f32; block * 2];
        while mono.len() < total {
            let frames = block.min(total - mono.len());
            core.process(&mut buf[..frames * 2], 2);
            mono.extend(buf[..frames * 2].chunks(2).map(|c| c[0]));
        }
        mono
    }

    /// Sample indices where the signal rises above `thr` after ≥ `gap` silent samples.
    fn onsets(y: &[f32], thr: f32, gap: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut quiet = gap;
        for (i, &s) in y.iter().enumerate() {
            if s.abs() > thr {
                if quiet >= gap {
                    out.push(i);
                }
                quiet = 0;
            } else {
                quiet += 1;
            }
        }
        out
    }

    #[test]
    fn scheduled_onsets_land_on_exact_samples() {
        let (mut core, mut h) = engine();
        h.commands
            .push(Command::SetParams(SeqParams::with_meter(120.0, 4, 4)))
            .ok();
        h.commands.push(Command::Start { delay: 0 }).ok();
        let y = render(&mut core, 4.0, 300);
        let on = onsets(&y, 1e-4, 2000);
        assert_eq!(
            on,
            vec![0, 24_000, 48_000, 72_000, 96_000, 120_000, 144_000, 168_000]
        );
    }

    #[test]
    fn audio_drift_ten_minutes_at_120_bpm() {
        // AC2 end-to-end: detect clicks in the rendered audio itself
        let (mut core, mut h) = engine();
        h.commands
            .push(Command::SetParams(SeqParams::with_meter(120.0, 4, 4)))
            .ok();
        h.commands.push(Command::Start { delay: 0 }).ok();
        let y = render(&mut core, 600.0, 509);
        let on = onsets(&y, 1e-4, 2000);
        assert_eq!(on.len(), 1200);
        let max_ms = on
            .iter()
            .enumerate()
            .map(|(n, &s)| (s as f64 - n as f64 * 24_000.0).abs() / SR as f64 * 1000.0)
            .fold(0.0, f64::max);
        assert!(max_ms < 5.0, "max drift {max_ms} ms");
        assert!(max_ms < 0.05, "expected sample accuracy, got {max_ms} ms");
    }

    #[test]
    fn process_does_not_allocate() {
        let (mut core, mut h) = engine();
        let mut p = SeqParams::with_meter(180.0, 4, 4);
        p.sound = SoundSet::Groove(GrooveStyle::Funk);
        h.commands.push(Command::SetParams(p)).ok();
        h.commands.push(Command::Start { delay: 0 }).ok();
        let mut buf = vec![0.0f32; 256 * 2];
        // warm-up block outside the counter
        core.process(&mut buf, 2);
        let mut p2 = p;
        p2.bpm = 120.0;
        p2.subdivision = Subdivision::Sixteenth;
        h.commands.push(Command::SetParams(p2)).ok();
        h.commands
            .push(Command::Preview {
                sound: Sound::Clap,
                gain: 0.5,
            })
            .ok();
        h.commands
            .push(Command::Tone {
                freq: 110.0,
                gain: 0.5,
                hold: 4800,
            })
            .ok();
        let ((), allocs) = alloc_counter::count(|| {
            for _ in 0..2_000 {
                core.process(&mut buf, 2);
            }
        });
        assert_eq!(allocs, 0, "audio callback allocated {allocs} times");
    }

    #[test]
    fn output_is_bounded_and_finite_with_dense_groove() {
        let (mut core, mut h) = engine();
        let mut p = SeqParams::with_meter(300.0, 4, 4);
        p.sound = SoundSet::Groove(GrooveStyle::Funk);
        h.commands.push(Command::SetParams(p)).ok();
        h.commands.push(Command::SetVolume(1.0)).ok();
        h.commands.push(Command::Start { delay: 0 }).ok();
        let y = render(&mut core, 10.0, 512);
        assert!(y.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(y.iter().any(|s| s.abs() > 0.1));
    }

    #[test]
    fn beat_events_carry_sample_positions_and_stop_is_reported() {
        let (mut core, mut h) = engine();
        h.commands
            .push(Command::SetParams(SeqParams::with_meter(120.0, 3, 4)))
            .ok();
        h.commands.push(Command::Start { delay: 100 }).ok();
        render(&mut core, 1.6, 256);
        h.commands.push(Command::Stop).ok();
        render(&mut core, 0.1, 256);
        let mut beats = Vec::new();
        let mut started = None;
        let mut stopped = false;
        while let Ok(e) = h.events.pop() {
            match e {
                EngineEvent::Beat {
                    at, beat, beats: n, ..
                } => beats.push((at, beat, n)),
                EngineEvent::Started { at } => started = Some(at),
                EngineEvent::Stopped { .. } => stopped = true,
                _ => {}
            }
        }
        assert_eq!(started, Some(100));
        assert_eq!(
            beats,
            vec![(100, 0, 3), (24_100, 1, 3), (48_100, 2, 3), (72_100, 0, 3)]
        );
        assert!(stopped);
    }

    #[test]
    fn volume_scales_output() {
        let peak = |v: f32| {
            let (mut core, mut h) = engine();
            h.commands.push(Command::SetVolume(v)).ok();
            render(&mut core, 0.05, 256); // let the smoothing settle
            h.commands
                .push(Command::Preview {
                    sound: Sound::ClickBeep,
                    gain: 1.0,
                })
                .ok();
            render(&mut core, 0.05, 256)
                .iter()
                .fold(0.0f32, |m, s| m.max(s.abs()))
        };
        assert!(peak(0.0) < 1e-3);
        assert!(peak(0.25) < peak(1.0));
    }
}
