//! Realtime synthesized voices (click and dry drums), STYLE_GUIDE §4.
//!
//! Every voice is a small `Copy` state machine: triggering and rendering
//! never allocate, so they are safe inside the audio callback.

use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Sound {
    ClickTick,
    ClickWood,
    ClickBeep,
    Kick,
    Snare,
    HatClosed,
    HatOpen,
    Clap,
    Rim,
    /// Sustained reference sine with soft harmonics (tuner reference tone).
    Tone,
}

pub const ALL_SOUNDS: [Sound; 10] = [
    Sound::ClickTick,
    Sound::ClickWood,
    Sound::ClickBeep,
    Sound::Kick,
    Sound::Snare,
    Sound::HatClosed,
    Sound::HatOpen,
    Sound::Clap,
    Sound::Rim,
    Sound::Tone,
];

#[derive(Debug, Clone, Copy)]
pub struct Voice {
    pub sound: Sound,
    /// Linear gain 0…1 (velocity).
    pub gain: f32,
    /// Accent raises click pitch (STYLE_GUIDE: 1.5 kHz, accent 2.5 kHz).
    pub accent: bool,
    /// Frequency for `Tone`.
    pub freq: f32,
    /// Samples until a held `Tone` starts releasing; `u32::MAX` = hold.
    pub hold: u32,
    t: u32,
    phase: f32,
    phase2: f32,
    noise: u32,
    hp_prev_in: f32,
    hp_prev_out: f32,
    bp_low: f32,
    bp_band: f32,
    release: f32,
    active: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            sound: Sound::ClickTick,
            gain: 0.0,
            accent: false,
            freq: 440.0,
            hold: 0,
            t: 0,
            phase: 0.0,
            phase2: 0.0,
            noise: 0x9E37_79B9,
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            bp_low: 0.0,
            bp_band: 0.0,
            release: 1.0,
            active: false,
        }
    }
}

#[inline]
fn env(t: f32, tau: f32) -> f32 {
    (-t / tau).exp()
}

impl Voice {
    pub fn trigger(sound: Sound, gain: f32, accent: bool, seed: u32) -> Self {
        Self {
            sound,
            gain: gain.clamp(0.0, 1.0),
            accent,
            noise: seed | 1,
            active: true,
            hold: u32::MAX,
            ..Self::default()
        }
    }

    pub fn tone(freq: f32, gain: f32, hold_samples: u32) -> Self {
        Self {
            sound: Sound::Tone,
            freq,
            gain: gain.clamp(0.0, 1.0),
            hold: hold_samples,
            active: true,
            ..Self::default()
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Start the release of a held voice (used to stop a reference tone).
    pub fn release_now(&mut self) {
        self.hold = self.t;
    }

    #[inline]
    fn white(&mut self) -> f32 {
        // xorshift32
        let mut x = self.noise;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    #[inline]
    fn highpass(&mut self, x: f32, a: f32) -> f32 {
        let y = a * (self.hp_prev_out + x - self.hp_prev_in);
        self.hp_prev_in = x;
        self.hp_prev_out = y;
        y
    }

    /// State-variable band-pass.
    #[inline]
    fn bandpass(&mut self, x: f32, f: f32, q: f32) -> f32 {
        let high = x - self.bp_low - q * self.bp_band;
        self.bp_band += f * high;
        self.bp_low += f * self.bp_band;
        self.bp_band
    }

    #[inline]
    fn osc(&mut self, freq: f32, sr: f32) -> f32 {
        self.phase = (self.phase + freq / sr).fract();
        (self.phase * TAU).sin()
    }

    /// Render one sample; marks the voice inactive when it has decayed.
    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let ts = self.t as f32 / sr;
        let (y, done) = match self.sound {
            Sound::ClickTick => {
                let f = if self.accent { 2500.0 } else { 1500.0 };
                let e = env(ts, 0.012);
                (self.osc(f, sr) * e, ts > 0.08)
            }
            Sound::ClickWood => {
                let f = if self.accent { 1900.0 } else { 1250.0 };
                let n = self.white();
                let body = self.osc(f, sr) * env(ts, 0.018);
                let knock = self.bandpass(n, 0.35, 0.4) * env(ts, 0.006);
                (0.8 * body + 0.5 * knock, ts > 0.1)
            }
            Sound::ClickBeep => {
                let f = if self.accent { 1760.0 } else { 880.0 };
                let gate = if ts < 0.04 {
                    1.0
                } else {
                    env(ts - 0.04, 0.004)
                };
                let attack = (ts / 0.002).min(1.0);
                (0.7 * self.osc(f, sr) * gate * attack, ts > 0.07)
            }
            Sound::Kick => {
                // sine with pitch envelope 110 → 50 Hz (≈120 ms) plus a short click
                let f = 50.0 + 60.0 * env(ts, 0.035);
                let body = self.osc(f, sr) * env(ts, 0.12);
                let n = self.white();
                let click = self.highpass(n, 0.6) * env(ts, 0.002) * 0.35;
                (body + click, ts > 0.45)
            }
            Sound::Snare => {
                let n = self.white();
                let noise = self.bandpass(n, 0.45, 0.6) * env(ts, 0.055) * 1.3;
                self.phase2 = (self.phase2 + 200.0 / sr).fract();
                let tone = (self.phase2 * TAU).sin() * env(ts, 0.03) * 0.6;
                (noise + tone, ts > 0.3)
            }
            Sound::HatClosed | Sound::HatOpen => {
                let tau = if self.sound == Sound::HatOpen {
                    0.08
                } else {
                    0.012
                };
                let n = self.white();
                let metal = {
                    // two detuned squares for a metallic edge
                    self.phase = (self.phase + 3_850.0 / sr).fract();
                    self.phase2 = (self.phase2 + 5_330.0 / sr).fract();
                    let a = if self.phase < 0.5 { 1.0 } else { -1.0 };
                    let b = if self.phase2 < 0.5 { 1.0 } else { -1.0 };
                    0.15 * (a + b)
                };
                let y = self.highpass(n + metal, 0.92) * env(ts, tau);
                let max = if self.sound == Sound::HatOpen {
                    0.25
                } else {
                    0.08
                };
                (y * 0.8, ts > max)
            }
            Sound::Clap => {
                // three short bursts then a slightly longer tail, no room
                let bursts = [0.0f32, 0.010, 0.021];
                let mut e = 0.0;
                for b in bursts {
                    if ts >= b {
                        e += env(ts - b, 0.004);
                    }
                }
                if ts >= 0.03 {
                    e += 0.8 * env(ts - 0.03, 0.03);
                }
                let n = self.white();
                (self.bandpass(n, 0.35, 0.5) * e * 1.2, ts > 0.22)
            }
            Sound::Rim => {
                let n = self.white();
                let tone = self.osc(1700.0, sr) * env(ts, 0.008);
                (
                    tone * 0.7 + self.highpass(n, 0.7) * env(ts, 0.004) * 0.4,
                    ts > 0.05,
                )
            }
            Sound::Tone => {
                let s1 = self.osc(self.freq, sr);
                self.phase2 = (self.phase2 + 2.0 * self.freq / sr).fract();
                let s2 = (self.phase2 * TAU).sin();
                let attack = (ts / 0.02).min(1.0);
                if self.t >= self.hold {
                    self.release *= (-1.0 / (0.05 * sr)).exp();
                }
                (
                    (0.85 * s1 + 0.15 * s2) * attack * self.release * 0.6,
                    self.release < 1e-4,
                )
            }
        };
        self.t = self.t.saturating_add(1);
        if done {
            self.active = false;
        }
        y * self.gain
    }
}

/// Fixed-size voice pool. When full, the oldest voice is stolen.
pub struct VoicePool<const N: usize> {
    voices: [Voice; N],
    age: [u64; N],
    counter: u64,
    seed: u32,
}

impl<const N: usize> Default for VoicePool<N> {
    fn default() -> Self {
        Self {
            voices: [Voice::default(); N],
            age: [0; N],
            counter: 0,
            seed: 0x1234_5678,
        }
    }
}

impl<const N: usize> VoicePool<N> {
    pub fn play(&mut self, sound: Sound, gain: f32, accent: bool) {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let v = Voice::trigger(sound, gain, accent, self.seed);
        self.insert(v);
    }

    pub fn insert(&mut self, v: Voice) -> usize {
        self.counter += 1;
        let slot = self
            .voices
            .iter()
            .position(|v| !v.is_active())
            .unwrap_or_else(|| (0..N).min_by_key(|&i| self.age[i]).unwrap_or(0));
        self.voices[slot] = v;
        self.age[slot] = self.counter;
        slot
    }

    pub fn voice_mut(&mut self, slot: usize) -> Option<&mut Voice> {
        self.voices.get_mut(slot)
    }

    /// Release every held `Tone`.
    pub fn release_tones(&mut self) {
        for v in self.voices.iter_mut() {
            if v.is_active() && v.sound == Sound::Tone {
                v.release_now();
            }
        }
    }

    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        let mut s = 0.0;
        for v in self.voices.iter_mut() {
            if v.is_active() {
                s += v.next(sr);
            }
        }
        s
    }

    pub fn active(&self) -> usize {
        self.voices.iter().filter(|v| v.is_active()).count()
    }

    pub fn silence(&mut self) {
        for v in self.voices.iter_mut() {
            v.active = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn render(sound: Sound, accent: bool) -> Vec<f32> {
        let mut v = Voice::trigger(sound, 1.0, accent, 7);
        let mut out = Vec::new();
        while v.is_active() && out.len() < SR as usize {
            out.push(v.next(SR));
        }
        out
    }

    #[test]
    fn every_percussive_voice_is_finite_bounded_and_decays() {
        for s in ALL_SOUNDS.into_iter().filter(|s| *s != Sound::Tone) {
            let y = render(s, false);
            assert!(!y.is_empty(), "{s:?} produced nothing");
            assert!(
                y.len() < (SR * 0.5) as usize,
                "{s:?} rings too long: {}",
                y.len()
            );
            assert!(y.iter().all(|x| x.is_finite()), "{s:?} non-finite");
            let peak = y.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.05 && peak <= 2.0, "{s:?} peak {peak}");
        }
    }

    #[test]
    fn hats_obey_style_guide_lengths() {
        assert!(render(Sound::HatOpen, false).len() as f32 / SR <= 0.25 + 1e-3);
        assert!(render(Sound::HatClosed, false).len() < render(Sound::HatOpen, false).len());
    }

    #[test]
    fn accent_click_is_higher_pitched() {
        // count zero crossings in the first 10 ms
        let zc = |y: &[f32]| {
            y.windows(2)
                .take(480)
                .filter(|w| w[0].signum() != w[1].signum())
                .count()
        };
        assert!(zc(&render(Sound::ClickTick, true)) > zc(&render(Sound::ClickTick, false)));
    }

    #[test]
    fn tone_holds_then_releases() {
        let mut v = Voice::tone(440.0, 1.0, (SR * 0.1) as u32);
        let mut n = 0;
        while v.is_active() && n < SR as usize {
            v.next(SR);
            n += 1;
        }
        assert!(n > (SR * 0.1) as usize && n < (SR * 0.6) as usize, "{n}");
    }

    #[test]
    fn pool_steals_oldest_when_full() {
        let mut p: VoicePool<2> = VoicePool::default();
        p.play(Sound::Kick, 1.0, false);
        p.play(Sound::Snare, 1.0, false);
        p.play(Sound::HatClosed, 1.0, false);
        assert_eq!(p.active(), 2);
        assert!(p.voices.iter().all(|v| v.sound != Sound::Kick));
    }
}
