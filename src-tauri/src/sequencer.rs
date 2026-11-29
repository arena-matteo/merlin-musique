//! Metronome / groove machine sequencer (SPEC §3.4), driven by the sample clock.
//!
//! Timing model (ARCHITECTURE §4): within a *segment* (constant tempo) the onset
//! of step `(k, sub)` is `seg_start + (k + frac(sub)) · samples_per_unit`,
//! computed from `k` — never accumulated — so there is no drift. A tempo change
//! opens a new segment at the next unit boundary (user edits) or bar boundary
//! (tempo trainer).
//!
//! The unit is the note value of the time-signature denominator (quarter in
//! x/4, eighth in x/8); BPM counts units. Beats ("pulses") are the groups of
//! the grouping: 7/8 = 2+2+3 has three beats.
//!
//! `render` never allocates: it is called inside the audio callback.

use crate::audio::synth::Sound;
use serde::{Deserialize, Serialize};

pub const MAX_GROUPS: usize = 16;
pub const BPM_MIN: f64 = 30.0;
pub const BPM_MAX: f64 = 300.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeatState {
    Accent,
    Normal,
    Mute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Subdivision {
    None,
    Eighth,
    Sixteenth,
    Triplet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClickKind {
    Tick,
    Wood,
    Beep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrooveStyle {
    Funk,
    Backbeat,
    HalfTime,
    Shuffle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "style", rename_all = "snake_case")]
pub enum SoundSet {
    Click(ClickKind),
    Groove(GrooveStyle),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum MuteMode {
    Off,
    /// Play `play` bars, then mute `mute` bars, repeating.
    Periodic {
        play: u8,
        mute: u8,
    },
    /// Each bar after the first is muted with this probability (percent).
    Random {
        percent: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trainer {
    pub enabled: bool,
    pub step_bpm: u16,
    pub every_bars: u16,
    pub target_bpm: u16,
}

impl Default for Trainer {
    fn default() -> Self {
        Self {
            enabled: false,
            step_bpm: 2,
            every_bars: 4,
            target_bpm: 140,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeqParams {
    pub bpm: f64,
    pub numerator: u8,
    pub denominator: u8,
    /// Grouping of units into beats; `groups[..n_groups]` must sum to `numerator`.
    pub groups: [u8; MAX_GROUPS],
    pub n_groups: u8,
    /// Per-beat state, indexed like `groups`.
    pub beats: [BeatState; MAX_GROUPS],
    pub subdivision: Subdivision,
    /// Long/short ratio of swung pairs: 0.5 straight … 0.75 hard swing.
    pub swing: f32,
    pub sound: SoundSet,
    pub only_2_and_4: bool,
    pub mute: MuteMode,
    pub trainer: Trainer,
    pub seed: u32,
}

impl Default for SeqParams {
    fn default() -> Self {
        Self::with_meter(100.0, 4, 4)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "snake_case")]
pub enum ParamError {
    #[error("BPM must be between 30 and 300")]
    Bpm,
    #[error("unsupported time signature")]
    Meter,
    #[error("grouping must sum to the numerator, using groups of 1 (x/4) or 2-3 (x/8)")]
    Grouping,
    #[error("swing must be between 50 and 75 %")]
    Swing,
    #[error("drum loops need 4/4")]
    GrooveMeter,
    #[error("invalid mode settings")]
    Mode,
}

/// Default grouping: one unit per beat in x/2 and x/4; in x/8 compound meters
/// use 3s, irregular ones use 2s ending with a 3 (5/8 = 2+3, 7/8 = 2+2+3).
pub fn default_grouping(numerator: u8, denominator: u8) -> Vec<u8> {
    if denominator != 8 {
        return vec![1; numerator as usize];
    }
    if numerator.is_multiple_of(3) {
        return vec![3; (numerator / 3) as usize];
    }
    if numerator < 2 {
        return vec![numerator];
    }
    let mut g = vec![2; ((numerator - 3) / 2) as usize];
    g.push(3);
    g
}

impl SeqParams {
    pub fn with_meter(bpm: f64, numerator: u8, denominator: u8) -> Self {
        let mut p = Self {
            bpm,
            numerator,
            denominator,
            groups: [0; MAX_GROUPS],
            n_groups: 0,
            beats: [BeatState::Normal; MAX_GROUPS],
            subdivision: Subdivision::None,
            swing: 0.5,
            sound: SoundSet::Click(ClickKind::Tick),
            only_2_and_4: false,
            mute: MuteMode::Off,
            trainer: Trainer::default(),
            seed: 0x5EED_1234,
        };
        p.set_grouping(&default_grouping(numerator, denominator));
        p
    }

    pub fn set_grouping(&mut self, g: &[u8]) {
        let n = g.len().min(MAX_GROUPS);
        self.groups = [0; MAX_GROUPS];
        self.groups[..n].copy_from_slice(&g[..n]);
        self.n_groups = n as u8;
        for (i, b) in self.beats.iter_mut().enumerate() {
            *b = if i == 0 {
                BeatState::Accent
            } else {
                BeatState::Normal
            };
        }
    }

    pub fn grouping(&self) -> &[u8] {
        &self.groups[..self.n_groups as usize]
    }

    pub fn validate(&self) -> Result<(), ParamError> {
        if !(BPM_MIN..=BPM_MAX).contains(&self.bpm) || !self.bpm.is_finite() {
            return Err(ParamError::Bpm);
        }
        if !matches!(self.denominator, 2 | 4 | 8) || !(1..=16).contains(&self.numerator) {
            return Err(ParamError::Meter);
        }
        let g = self.grouping();
        let sum: u32 = g.iter().map(|&x| x as u32).sum();
        let sizes_ok = if self.denominator == 8 {
            g.iter().all(|&x| x == 2 || x == 3)
        } else {
            g.iter().all(|&x| x == 1)
        };
        if g.is_empty() || sum != self.numerator as u32 || !sizes_ok {
            return Err(ParamError::Grouping);
        }
        if !(0.5..=0.75).contains(&self.swing) {
            return Err(ParamError::Swing);
        }
        if matches!(self.sound, SoundSet::Groove(_)) && (self.numerator, self.denominator) != (4, 4)
        {
            return Err(ParamError::GrooveMeter);
        }
        match self.mute {
            MuteMode::Periodic { play, mute } if play == 0 || mute == 0 => {
                return Err(ParamError::Mode);
            }
            MuteMode::Random { percent } if percent > 90 => return Err(ParamError::Mode),
            _ => {}
        }
        let t = self.trainer;
        if t.enabled
            && (t.every_bars == 0
                || t.step_bpm == 0
                || !(BPM_MIN..=BPM_MAX).contains(&(t.target_bpm as f64)))
        {
            return Err(ParamError::Mode);
        }
        Ok(())
    }

    /// Steps per unit for the chosen subdivision and denominator.
    pub fn divisions(&self) -> u8 {
        match self.sound {
            SoundSet::Groove(GrooveStyle::Shuffle) => 3,
            SoundSet::Groove(_) => 4,
            SoundSet::Click(_) => match (self.subdivision, self.denominator) {
                (Subdivision::None, _) => 1,
                (Subdivision::Eighth, 2) => 4,
                (Subdivision::Sixteenth, 2) => 8,
                (Subdivision::Triplet, 2) => 6,
                (Subdivision::Eighth, 4) => 2,
                (Subdivision::Sixteenth, 4) => 4,
                (Subdivision::Triplet, 4) => 3,
                // in x/8 the unit already is an eighth
                (Subdivision::Sixteenth, _) => 2,
                (_, _) => 1,
            },
        }
    }

    fn timing_differs(&self, o: &SeqParams) -> bool {
        self.numerator != o.numerator
            || self.denominator != o.denominator
            || self.grouping() != o.grouping()
            || self.sound != o.sound
    }
}

/// Position of step `sub` inside a unit, in units (0 ≤ frac < 1).
pub fn step_fraction(sub: u8, div: u8, swing: f32) -> f64 {
    let (sub, div) = (sub as f64, div as f64);
    let swing = swing as f64;
    if div >= 2.0 && (div as u32).is_multiple_of(2) {
        let pairs = div / 2.0;
        let pair = (sub / 2.0).floor();
        let odd = (sub as u32) % 2 == 1;
        (pair + if odd { swing } else { 0.0 }) / pairs
    } else {
        sub / div
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SeqEvent {
    Hit {
        at: u64,
        sound: Sound,
        gain: f32,
        accent: bool,
    },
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
        /// true: tempo-trainer step; false: a requested BPM change took effect
        trainer: bool,
    },
}

// ---------------------------------------------------------------- grooves

#[derive(Clone, Copy)]
struct Layer {
    sound: Sound,
    /// velocity per step; 0 = rest
    steps: [f32; 16],
}

const fn layer(sound: Sound, steps: [f32; 16]) -> Layer {
    Layer { sound, steps }
}

const O: f32 = 0.0;
/// Ghost velocity: ≤ 35 % of the backbeat (C-04).
const G: f32 = 0.3;

// 16th grid, 4/4. Snare on 2 and 4 (C-01) except half-time (C-02); kick on 1 (C-03);
// hats on a steady grid, ≤ 1 open hat per bar (C-05); ≤ 4 layers (C-06).
const FUNK: [Layer; 4] = [
    layer(
        Sound::Kick,
        [1.0, O, O, O, O, O, 0.8, O, O, O, 0.9, O, O, O, O, O],
    ),
    layer(
        Sound::Snare,
        [O, O, O, O, 1.0, O, O, G, O, G, O, O, 1.0, O, O, G],
    ),
    layer(
        Sound::HatClosed,
        [
            0.6, 0.3, 0.45, 0.3, 0.6, 0.3, 0.45, 0.3, 0.6, 0.3, 0.45, 0.3, 0.6, 0.3, O, 0.3,
        ],
    ),
    layer(
        Sound::HatOpen,
        [O, O, O, O, O, O, O, O, O, O, O, O, O, O, 0.45, O],
    ),
];
const BACKBEAT: [Layer; 3] = [
    layer(
        Sound::Kick,
        [1.0, O, O, O, O, O, O, O, 0.9, O, 0.7, O, O, O, O, O],
    ),
    layer(
        Sound::Snare,
        [O, O, O, O, 1.0, O, O, O, O, O, O, O, 1.0, O, O, O],
    ),
    layer(
        Sound::HatClosed,
        [
            0.6, O, 0.4, O, 0.6, O, 0.4, O, 0.6, O, 0.4, O, 0.6, O, 0.4, O,
        ],
    ),
];
const HALF_TIME: [Layer; 3] = [
    layer(
        Sound::Kick,
        [1.0, O, O, O, O, O, O, O, O, O, O, 0.85, O, O, O, O],
    ),
    layer(
        Sound::Snare,
        [O, O, O, O, O, G, O, O, 1.0, O, O, O, O, G, O, O],
    ),
    layer(
        Sound::HatClosed,
        [
            0.6, O, 0.4, O, 0.6, O, 0.4, O, 0.6, O, 0.4, O, 0.6, O, 0.4, O,
        ],
    ),
];
// 12-step triplet grid (steps 12..15 unused); middle triplet omitted on hats (C-05).
const SHUFFLE: [Layer; 3] = [
    layer(
        Sound::Kick,
        [1.0, O, O, O, O, O, 0.9, O, 0.6, O, O, O, O, O, O, O],
    ),
    layer(
        Sound::Snare,
        [O, O, O, 1.0, O, G, O, O, O, 1.0, O, O, O, O, O, O],
    ),
    layer(
        Sound::HatClosed,
        [
            0.6, O, 0.35, 0.6, O, 0.35, 0.6, O, 0.35, 0.6, O, 0.35, O, O, O, O,
        ],
    ),
];

fn groove_layers(style: GrooveStyle) -> &'static [Layer] {
    match style {
        GrooveStyle::Funk => &FUNK,
        GrooveStyle::Backbeat => &BACKBEAT,
        GrooveStyle::HalfTime => &HALF_TIME,
        GrooveStyle::Shuffle => &SHUFFLE,
    }
}

/// Velocity of `sound` at `step` for a groove (test/inspection helper).
pub fn groove_velocity(style: GrooveStyle, sound: Sound, step: usize) -> f32 {
    groove_layers(style)
        .iter()
        .filter(|l| l.sound == sound)
        .map(|l| l.steps[step])
        .fold(0.0, f32::max)
}

pub fn groove_steps(style: GrooveStyle) -> usize {
    if style == GrooveStyle::Shuffle {
        12
    } else {
        16
    }
}

// ---------------------------------------------------------------- sequencer

pub struct Sequencer {
    p: SeqParams,
    pending: Option<SeqParams>,
    sr: f64,
    spu: f64,
    seg_start: f64,
    /// unit index since the segment start
    k: u64,
    sub: u8,
    unit_in_bar: u8,
    bar: u64,
    bar_muted: bool,
    bars_since_step: u16,
    rng: u32,
    running: bool,
}

impl Sequencer {
    pub fn new(p: SeqParams, sample_rate: u32) -> Self {
        let sr = sample_rate as f64;
        Self {
            p,
            pending: None,
            sr,
            spu: sr * 60.0 / p.bpm,
            seg_start: 0.0,
            k: 0,
            sub: 0,
            unit_in_bar: 0,
            bar: 0,
            bar_muted: false,
            bars_since_step: 0,
            rng: p.seed | 1,
            running: false,
        }
    }

    pub fn params(&self) -> &SeqParams {
        &self.p
    }

    pub fn bpm(&self) -> f64 {
        self.p.bpm
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn start(&mut self, at_sample: u64) {
        if let Some(p) = self.pending.take() {
            self.p = p;
        }
        self.spu = self.sr * 60.0 / self.p.bpm;
        self.seg_start = at_sample as f64;
        self.k = 0;
        self.sub = 0;
        self.unit_in_bar = 0;
        self.bar = 0;
        self.bars_since_step = 0;
        self.rng = self.p.seed | 1;
        self.bar_muted = false;
        self.running = true;
    }

    pub fn stop(&mut self) {
        self.running = false;
    }

    /// Queue new parameters: timing-related changes at the next bar, others at the next unit.
    pub fn set_params(&mut self, p: SeqParams) {
        self.pending = Some(p);
    }

    fn onset(&self, k: u64, sub: u8) -> f64 {
        let div = self.p.divisions();
        self.seg_start + (k as f64 + step_fraction(sub, div, self.p.swing)) * self.spu
    }

    fn new_segment_at_current_unit(&mut self, bpm: f64) {
        self.seg_start = self.onset(self.k, 0);
        self.k = 0;
        self.p.bpm = bpm;
        self.spu = self.sr * 60.0 / bpm;
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    /// Beat index and whether `unit` starts it.
    fn beat_of_unit(&self, unit: u8) -> (u8, bool) {
        let mut acc = 0u8;
        for (i, &g) in self.p.grouping().iter().enumerate() {
            if unit < acc + g {
                return (i as u8, unit == acc);
            }
            acc += g;
        }
        (0, false)
    }

    /// Called at the start of every unit (sub == 0) before emitting it.
    fn on_unit_start(&mut self, emit: &mut impl FnMut(SeqEvent)) {
        let bar_start = self.unit_in_bar == 0;
        if let Some(p) = self.pending {
            let apply = !self.p.timing_differs(&p) || bar_start;
            if apply {
                self.pending = None;
                let bpm_changed = (p.bpm - self.p.bpm).abs() > 1e-9;
                // keep the trainer's current tempo if only other fields changed
                self.new_segment_at_current_unit(if bpm_changed { p.bpm } else { self.p.bpm });
                let bpm = self.p.bpm;
                self.p = SeqParams { bpm, ..p };
                if bpm_changed {
                    self.bars_since_step = 0;
                    emit(SeqEvent::Tempo {
                        at: self.seg_start.round() as u64,
                        bpm,
                        trainer: false,
                    });
                }
            }
        }
        if bar_start {
            if self.bar > 0 && self.p.trainer.enabled {
                self.bars_since_step += 1;
                let t = self.p.trainer;
                if self.bars_since_step >= t.every_bars && self.p.bpm < t.target_bpm as f64 {
                    self.bars_since_step = 0;
                    let bpm = (self.p.bpm + t.step_bpm as f64).min(t.target_bpm as f64);
                    self.new_segment_at_current_unit(bpm);
                    emit(SeqEvent::Tempo {
                        at: self.seg_start.round() as u64,
                        bpm,
                        trainer: true,
                    });
                }
            }
            self.bar_muted = match self.p.mute {
                MuteMode::Off => false,
                MuteMode::Periodic { play, mute } => {
                    (self.bar % (play as u64 + mute as u64)) >= play as u64
                }
                MuteMode::Random { percent } => {
                    let r = self.next_rand() % 100;
                    self.bar > 0 && r < percent as u32
                }
            };
        }
    }

    /// Emit every event with `from ≤ at < to`, in time order. Never allocates.
    pub fn render(&mut self, from: u64, to: u64, emit: &mut impl FnMut(SeqEvent)) {
        if !self.running {
            return;
        }
        loop {
            if self.sub == 0 {
                // unit start: pending changes may move the onset, so evaluate first
                let at = self.onset(self.k, 0);
                if at >= to as f64 - 0.5 {
                    return;
                }
                self.on_unit_start(emit);
            }
            let at_f = self.onset(self.k, self.sub);
            let at = (at_f.round() as u64).max(from);
            if at >= to {
                return;
            }
            self.emit_step(at, emit);
            let div = self.p.divisions();
            self.sub += 1;
            if self.sub >= div {
                self.sub = 0;
                self.k += 1;
                self.unit_in_bar += 1;
                if self.unit_in_bar >= self.p.numerator {
                    self.unit_in_bar = 0;
                    self.bar += 1;
                }
            }
        }
    }

    fn emit_step(&mut self, at: u64, emit: &mut impl FnMut(SeqEvent)) {
        let (beat, beat_start) = self.beat_of_unit(self.unit_in_bar);
        let muted = self.bar_muted;
        if self.sub == 0 && beat_start {
            emit(SeqEvent::Beat {
                at,
                bar: self.bar,
                beat,
                beats: self.p.n_groups,
                accent: self.p.beats[beat as usize] == BeatState::Accent,
                muted,
            });
        }
        if muted {
            return;
        }
        match self.p.sound {
            SoundSet::Groove(style) => {
                let step =
                    self.unit_in_bar as usize * self.p.divisions() as usize + self.sub as usize;
                if step >= 16 {
                    return;
                }
                for l in groove_layers(style) {
                    let v = l.steps[step];
                    if v > 0.0 {
                        emit(SeqEvent::Hit {
                            at,
                            sound: l.sound,
                            gain: v,
                            accent: false,
                        });
                    }
                }
            }
            SoundSet::Click(kind) => {
                let sound = match kind {
                    ClickKind::Tick => Sound::ClickTick,
                    ClickKind::Wood => Sound::ClickWood,
                    ClickKind::Beep => Sound::ClickBeep,
                };
                if self.p.only_2_and_4 {
                    if self.sub == 0 && beat_start && beat % 2 == 1 {
                        emit(SeqEvent::Hit {
                            at,
                            sound,
                            gain: 0.85,
                            accent: false,
                        });
                    }
                    return;
                }
                let hit = if self.sub == 0 && beat_start {
                    match self.p.beats[beat as usize] {
                        BeatState::Accent => Some((1.0, true)),
                        BeatState::Normal => Some((0.75, false)),
                        BeatState::Mute => None,
                    }
                } else if self.sub == 0 {
                    // unit inside a beat (x/8 groupings)
                    (self.p.beats[beat as usize] != BeatState::Mute).then_some((0.5, false))
                } else {
                    (self.p.beats[beat as usize] != BeatState::Mute).then_some((0.35, false))
                };
                if let Some((gain, accent)) = hit {
                    emit(SeqEvent::Hit {
                        at,
                        sound,
                        gain,
                        accent,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 48_000;

    fn collect(p: SeqParams, seconds: f64, block: u64) -> Vec<SeqEvent> {
        let mut s = Sequencer::new(p, SR);
        s.start(0);
        let end = (seconds * SR as f64) as u64;
        let mut out = Vec::new();
        let mut t = 0;
        while t < end {
            let to = (t + block).min(end);
            s.render(t, to, &mut |e| out.push(e));
            t = to;
        }
        out
    }

    fn beats(ev: &[SeqEvent]) -> Vec<(u64, u64, u8, bool)> {
        ev.iter()
            .filter_map(|e| match *e {
                SeqEvent::Beat {
                    at,
                    bar,
                    beat,
                    muted,
                    ..
                } => Some((at, bar, beat, muted)),
                _ => None,
            })
            .collect()
    }

    fn hits(ev: &[SeqEvent]) -> Vec<(u64, Sound, f32)> {
        ev.iter()
            .filter_map(|e| match *e {
                SeqEvent::Hit {
                    at, sound, gain, ..
                } => Some((at, sound, gain)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn drift_is_zero_over_ten_minutes_at_120() {
        // AC2: drift < 5 ms over 10 min at 120 BPM; odd block sizes like a real device
        let p = SeqParams::with_meter(120.0, 4, 4);
        let ev = collect(p, 600.0, 509);
        let b = beats(&ev);
        assert_eq!(b.len(), 1200);
        let spb = SR as f64 * 60.0 / 120.0;
        let max_dev_ms = b
            .iter()
            .enumerate()
            .map(|(n, (at, ..))| ((*at as f64 - n as f64 * spb).abs() / SR as f64) * 1000.0)
            .fold(0.0, f64::max);
        assert!(max_dev_ms < 0.011, "max deviation {max_dev_ms} ms");
    }

    #[test]
    fn non_integer_samples_per_beat_do_not_accumulate() {
        // 44.1 kHz at 117 BPM: 22615.38… samples per beat
        let p = SeqParams::with_meter(117.0, 4, 4);
        let mut s = Sequencer::new(p, 44_100);
        s.start(0);
        let mut b = Vec::new();
        s.render(0, 44_100 * 600, &mut |e| {
            if let SeqEvent::Beat { at, .. } = e {
                b.push(at)
            }
        });
        let spb = 44_100.0 * 60.0 / 117.0;
        for (n, at) in b.iter().enumerate() {
            assert!((*at as f64 - n as f64 * spb).abs() <= 0.5, "beat {n}");
        }
    }

    #[test]
    fn block_size_does_not_change_events() {
        let mut p = SeqParams::with_meter(96.0, 7, 8);
        p.subdivision = Subdivision::Sixteenth;
        p.swing = 0.62;
        assert_eq!(collect(p, 20.0, 64), collect(p, 20.0, 4096));
    }

    #[test]
    fn seven_eight_grouping_and_accents() {
        let mut p = SeqParams::with_meter(200.0, 7, 8);
        assert_eq!(p.grouping(), &[2, 2, 3]);
        p.validate().unwrap();
        p.set_grouping(&[3, 2, 2]);
        p.validate().unwrap();
        let ev = collect(p, 60.0 / 200.0 * 7.0, 512); // one bar
        let b = beats(&ev);
        let spu = 48_000.0 * 60.0 / 200.0;
        let starts: Vec<u64> = b.iter().map(|x| x.0).collect();
        assert_eq!(starts, vec![0, (3.0 * spu) as u64, (5.0 * spu) as u64]);
        let h = hits(&ev);
        assert_eq!(h.len(), 7, "one click per eighth");
        assert_eq!(h[0].2, 1.0, "downbeat accented");
    }

    #[test]
    fn grouping_validation() {
        let mut p = SeqParams::with_meter(120.0, 7, 8);
        p.set_grouping(&[2, 2, 2]);
        assert_eq!(p.validate(), Err(ParamError::Grouping));
        p.set_grouping(&[4, 3]);
        assert_eq!(p.validate(), Err(ParamError::Grouping));
        assert_eq!(default_grouping(5, 8), vec![2, 3]);
        assert_eq!(default_grouping(11, 8), vec![2, 2, 2, 2, 3]);
        assert_eq!(default_grouping(12, 8), vec![3, 3, 3, 3]);
        assert_eq!(default_grouping(3, 4), vec![1, 1, 1]);
    }

    #[test]
    fn swing_moves_only_offbeats() {
        let mut p = SeqParams::with_meter(120.0, 4, 4);
        p.subdivision = Subdivision::Eighth;
        p.swing = 2.0 / 3.0;
        let h = hits(&collect(p, 2.0, 256));
        let spb = 24_000.0;
        assert_eq!(h[0].0, 0);
        assert_eq!(h[1].0, (spb * 2.0 / 3.0_f64).round() as u64);
        assert_eq!(h[2].0, spb as u64);
        assert!((step_fraction(1, 4, 0.5) - 0.25).abs() < 1e-12);
        assert!((step_fraction(3, 4, 0.75) - 0.875).abs() < 1e-12);
    }

    #[test]
    fn per_beat_mute_and_accent() {
        let mut p = SeqParams::with_meter(120.0, 4, 4);
        p.beats[2] = BeatState::Mute;
        p.beats[3] = BeatState::Accent;
        let h = hits(&collect(p, 2.0, 512));
        assert_eq!(h.len(), 3);
        assert_eq!(h[2].2, 1.0);
    }

    #[test]
    fn only_two_and_four() {
        let mut p = SeqParams::with_meter(120.0, 4, 4);
        p.only_2_and_4 = true;
        p.subdivision = Subdivision::Sixteenth;
        let h = hits(&collect(p, 4.0, 512)); // two bars
        let at: Vec<u64> = h.iter().map(|x| x.0).collect();
        assert_eq!(at, vec![24_000, 72_000, 120_000, 168_000]);
    }

    #[test]
    fn periodic_muted_bars_keep_beat_events() {
        let mut p = SeqParams::with_meter(120.0, 4, 4);
        p.mute = MuteMode::Periodic { play: 2, mute: 1 };
        let ev = collect(p, 12.0, 512); // 6 bars
        let muted_bars: Vec<u64> = beats(&ev)
            .iter()
            .filter(|b| b.3 && b.2 == 0)
            .map(|b| b.1)
            .collect();
        assert_eq!(muted_bars, vec![2, 5]);
        assert_eq!(beats(&ev).len(), 24);
        assert_eq!(hits(&ev).len(), 16);
    }

    #[test]
    fn random_muted_bars_are_deterministic_and_never_first() {
        let mut p = SeqParams::with_meter(120.0, 4, 4);
        p.mute = MuteMode::Random { percent: 50 };
        let a = collect(p, 80.0, 333);
        assert_eq!(a, collect(p, 80.0, 1024));
        let b = beats(&a);
        assert!(!b[0].3);
        let muted = b.iter().filter(|x| x.2 == 0 && x.3).count();
        assert!((10..=30).contains(&muted), "{muted} of 40 bars muted");
    }

    #[test]
    fn tempo_trainer_steps_at_bar_boundaries() {
        let mut p = SeqParams::with_meter(100.0, 4, 4);
        p.trainer = Trainer {
            enabled: true,
            step_bpm: 5,
            every_bars: 2,
            target_bpm: 110,
        };
        let ev = collect(p, 30.0, 512);
        let tempos: Vec<f64> = ev
            .iter()
            .filter_map(|e| {
                if let SeqEvent::Tempo { bpm, .. } = e {
                    Some(*bpm)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(tempos, vec![105.0, 110.0]);
        assert!(
            ev.iter()
                .all(|e| !matches!(e, SeqEvent::Tempo { trainer: false, .. }))
        );
        // tempo changes coincide with a downbeat
        for e in &ev {
            if let SeqEvent::Tempo { at, .. } = e {
                assert!(beats(&ev).iter().any(|b| b.0 == *at && b.2 == 0));
            }
        }
    }

    #[test]
    fn bpm_change_applies_at_next_unit_without_gap() {
        let p = SeqParams::with_meter(120.0, 4, 4);
        let mut s = Sequencer::new(p, SR);
        s.start(0);
        let mut b = Vec::new();
        s.render(0, 30_000, &mut |e| {
            if let SeqEvent::Beat { at, .. } = e {
                b.push(at)
            }
        });
        s.set_params(SeqParams { bpm: 60.0, ..p });
        let mut tempos = Vec::new();
        s.render(30_000, 200_000, &mut |e| match e {
            SeqEvent::Beat { at, .. } => b.push(at),
            SeqEvent::Tempo { bpm, trainer, .. } => tempos.push((bpm, trainer)),
            _ => {}
        });
        assert_eq!(b, vec![0, 24_000, 48_000, 96_000, 144_000, 192_000]);
        // the change is acknowledged once, and not as a trainer step
        assert_eq!(tempos, vec![(60.0, false)]);
    }

    #[test]
    fn meter_change_waits_for_the_bar() {
        let p = SeqParams::with_meter(120.0, 4, 4);
        let mut s = Sequencer::new(p, SR);
        s.start(0);
        let mut b = Vec::new();
        s.render(0, 30_000, &mut |e| {
            if let SeqEvent::Beat { at, beats, .. } = e {
                b.push((at, beats))
            }
        });
        s.set_params(SeqParams::with_meter(120.0, 3, 4));
        s.render(30_000, 24_000 * 8, &mut |e| {
            if let SeqEvent::Beat { at, beats, .. } = e {
                b.push((at, beats))
            }
        });
        assert_eq!(b[3], (72_000, 4), "rest of the 4/4 bar is kept");
        assert_eq!(b[4], (96_000, 3), "3/4 starts on the next bar");
    }

    #[test]
    fn grooves_follow_style_guide_constraints() {
        use GrooveStyle::*;
        for style in [Funk, Backbeat, HalfTime, Shuffle] {
            let n = groove_steps(style);
            let per_beat = n / 4;
            let snare = |s: usize| groove_velocity(style, Sound::Snare, s);
            let backbeat = |s: usize| snare(s) >= 0.99;
            // C-03 kick on the one
            assert!(
                groove_velocity(style, Sound::Kick, 0) >= 0.99,
                "{style:?} C-03"
            );
            if style == HalfTime {
                // C-02 snare on beat 3 only
                assert!(backbeat(2 * per_beat) && !backbeat(per_beat) && !backbeat(3 * per_beat));
            } else {
                // C-01 snare on 2 and 4
                assert!(
                    backbeat(per_beat) && backbeat(3 * per_beat),
                    "{style:?} C-01"
                );
            }
            // C-04 ghosts ≤ 35 % of backbeat, never on a backbeat slot, ≤ 6 per bar
            let ghosts: Vec<usize> = (0..n)
                .filter(|&s| snare(s) > 0.0 && snare(s) < 0.99)
                .collect();
            assert!(ghosts.len() <= 6);
            for s in &ghosts {
                assert!(snare(*s) <= 0.35);
                assert!(s % per_beat != 0 || ![1, 3].contains(&(s / per_beat)));
            }
            // C-05 at most one open hat; shuffle omits the middle triplet on hats
            let open = (0..n)
                .filter(|&s| groove_velocity(style, Sound::HatOpen, s) > 0.0)
                .count();
            assert!(open <= 1);
            if style == Shuffle {
                for beat in 0..4 {
                    assert_eq!(groove_velocity(style, Sound::HatClosed, beat * 3 + 1), 0.0);
                }
            }
            // C-06 at most 4 layers
            assert!(groove_layers(style).len() <= 4);
        }
    }

    #[test]
    fn grooves_require_four_four() {
        let mut p = SeqParams::with_meter(100.0, 3, 4);
        p.sound = SoundSet::Groove(GrooveStyle::Funk);
        assert_eq!(p.validate(), Err(ParamError::GrooveMeter));
    }

    #[test]
    fn render_does_nothing_when_stopped() {
        let mut s = Sequencer::new(SeqParams::default(), SR);
        let mut n = 0;
        s.render(0, 100_000, &mut |_| n += 1);
        assert_eq!(n, 0);
    }
}

#[cfg(test)]
mod json_contract {
    use super::*;

    /// Shape produced by `src/lib/audio/metronome.ts` (`defaultParams` + edits).
    #[test]
    fn ui_json_deserializes() {
        let json = r#"{
            "bpm": 96, "numerator": 7, "denominator": 8,
            "groups": [2,2,3,0,0,0,0,0,0,0,0,0,0,0,0,0], "nGroups": 3,
            "beats": ["accent","normal","mute","normal","normal","normal","normal","normal",
                      "normal","normal","normal","normal","normal","normal","normal","normal"],
            "subdivision": "sixteenth", "swing": 0.58,
            "sound": {"kind": "click", "style": "wood"},
            "only2And4": false,
            "mute": {"mode": "periodic", "play": 3, "mute": 1},
            "trainer": {"enabled": true, "stepBpm": 2, "everyBars": 4, "targetBpm": 120},
            "seed": 1592594996
        }"#;
        let p: SeqParams = serde_json::from_str(json).expect("UI JSON must match SeqParams");
        p.validate().unwrap();
        assert_eq!(p.grouping(), &[2, 2, 3]);
        assert_eq!(p.sound, SoundSet::Click(ClickKind::Wood));
        assert_eq!(p.mute, MuteMode::Periodic { play: 3, mute: 1 });
        let groove: SoundSet =
            serde_json::from_str(r#"{"kind":"groove","style":"half_time"}"#).unwrap();
        assert_eq!(groove, SoundSet::Groove(GrooveStyle::HalfTime));
        // round trip keeps the UI field names
        let back = serde_json::to_value(p).unwrap();
        assert!(back.get("only2And4").is_some() && back.get("nGroups").is_some());
    }
}
