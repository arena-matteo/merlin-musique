//! Pitched voices of the sound palette (STYLE_GUIDE §4): round electric bass
//! (2-op FM + low-pass), electric piano (FM tine) and muted guitar (Karplus-Strong).
//!
//! Like the drum voices, every voice is a fixed-size state machine: triggering and
//! rendering never allocate. The Karplus-Strong delay line is an inline array sized
//! for the lowest guitar/bass notes at up to 96 kHz.

use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Instrument {
    /// Round electric bass, flatwound-like.
    Bass,
    /// Palm-muted bass (short decay).
    BassMuted,
    /// Electric piano (tine).
    Ep,
    /// Muted guitar "chank".
    Guitar,
}

impl Instrument {
    pub const ALL: [Instrument; 4] = ALL_INSTRUMENTS;
}

pub const ALL_INSTRUMENTS: [Instrument; 4] = [
    Instrument::Bass,
    Instrument::BassMuted,
    Instrument::Ep,
    Instrument::Guitar,
];

/// Playable range in MIDI notes (bass E1–G3 plus B0 for 5 strings, EP C2–C7, guitar E2–E6).
pub fn range(i: Instrument) -> (i32, i32) {
    match i {
        Instrument::Bass | Instrument::BassMuted => (23, 55),
        Instrument::Ep => (36, 96),
        Instrument::Guitar => (40, 88),
    }
}

/// Karplus-Strong delay line (power of two): ≥ sr / 23 Hz at 96 kHz.
const KS_LEN: usize = 4096;
const KS_MASK: usize = KS_LEN - 1;

#[derive(Clone)]
pub struct PitchedVoice {
    pub instrument: Instrument,
    pub midi: i32,
    freq: f32,
    gain: f32,
    /// Samples until release starts (`u32::MAX` = until `release_now`).
    hold: u32,
    t: u32,
    ph_c: f32,
    ph_m: f32,
    ph_t: f32,
    lp: f32,
    hp_in: f32,
    hp_out: f32,
    release: f32,
    active: bool,
    noise: u32,
    ks: [f32; KS_LEN],
    ks_w: usize,
    ks_period: f32,
    ks_damp: f32,
}

impl Default for PitchedVoice {
    fn default() -> Self {
        Self {
            instrument: Instrument::Ep,
            midi: 60,
            freq: 261.63,
            gain: 0.0,
            hold: 0,
            t: 0,
            ph_c: 0.0,
            ph_m: 0.0,
            ph_t: 0.0,
            lp: 0.0,
            hp_in: 0.0,
            hp_out: 0.0,
            release: 1.0,
            active: false,
            noise: 0x2545_F491,
            ks: [0.0; KS_LEN],
            ks_w: 0,
            ks_period: 0.0,
            ks_damp: 0.99,
        }
    }
}

#[inline]
fn env(t: f32, tau: f32) -> f32 {
    (-t / tau).exp()
}

pub fn midi_freq(midi: i32, a4: f32) -> f32 {
    a4 * 2f32.powf((midi - 69) as f32 / 12.0)
}

impl PitchedVoice {
    /// Start a note in place (no allocation: the delay line is reused).
    pub fn start(
        &mut self,
        instrument: Instrument,
        midi: i32,
        gain: f32,
        hold: u32,
        sr: f32,
        seed: u32,
    ) {
        self.instrument = instrument;
        self.midi = midi;
        self.freq = midi_freq(midi, 440.0);
        self.gain = gain.clamp(0.0, 1.0);
        self.hold = hold;
        self.t = 0;
        self.ph_c = 0.0;
        self.ph_m = 0.0;
        self.ph_t = 0.0;
        self.lp = 0.0;
        self.hp_in = 0.0;
        self.hp_out = 0.0;
        self.release = 1.0;
        self.active = true;
        self.noise = seed | 1;
        if instrument == Instrument::Guitar {
            // excite the string over one period: a pluck shape (triangle peaking at
            // 1/5 of the string, a clear fundamental) plus a little low-passed noise;
            // a pure noise burst can be nearly periodic at half the period and sound
            // an octave up
            self.ks_period = (sr / self.freq).clamp(2.0, (KS_LEN - 2) as f32);
            // loss per trip round the loop for a 0.6 s T60 at any pitch
            self.ks_damp = 10f32.powf(-3.0 / (self.freq * 0.6));
            self.ks.fill(0.0);
            let n = self.ks_period.ceil() as usize + 1;
            let p = self.ks_period;
            let mut prev = 0.0;
            let mut mean = 0.0;
            for i in 0..n {
                let x = i as f32 / p;
                let tri = if x < 0.2 {
                    x / 0.2
                } else {
                    (1.0 - x).max(0.0) / 0.8
                };
                let w = self.white();
                prev = 0.55 * prev + 0.45 * w;
                let v = 0.8 * tri + 0.25 * prev;
                self.ks[i & KS_MASK] = v;
                mean += v;
            }
            // no DC in the loop
            mean /= n as f32;
            for i in 0..n {
                self.ks[i & KS_MASK] -= mean;
            }
            self.ks_w = n & KS_MASK;
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn release_now(&mut self) {
        self.hold = self.t;
    }

    #[inline]
    fn white(&mut self) -> f32 {
        let mut x = self.noise;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// Sample `k` (fractional) samples ago from the delay line.
    #[inline]
    fn tap(&self, k: f32) -> f32 {
        let i = k.floor();
        let f = k - i;
        let a = self.ks[(self.ks_w + KS_LEN * 2 - i as usize) & KS_MASK];
        let b = self.ks[(self.ks_w + KS_LEN * 2 - i as usize - 1) & KS_MASK];
        a + (b - a) * f
    }

    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let ts = self.t as f32 / sr;
        let attack = (ts / 0.003).min(1.0);
        let (y, tau_release, done_after) = match self.instrument {
            Instrument::Bass | Instrument::BassMuted => {
                let muted = self.instrument == Instrument::BassMuted;
                // 2-op FM, ratio 1: a bright pluck that rounds off quickly
                let index = self.gain * (1.4 * env(ts, 0.07) + 0.25);
                self.ph_m = (self.ph_m + self.freq / sr).fract();
                self.ph_c = (self.ph_c + self.freq / sr).fract();
                let fm = (TAU * self.ph_c + index * (TAU * self.ph_m).sin()).sin();
                // one-pole low-pass ≈ 1.2 kHz (flatwound roundness), high-pass 40 Hz
                let a = 1.0 - (-TAU * 1_200.0 / sr).exp();
                self.lp += a * (fm - self.lp);
                let r = (-TAU * 40.0 / sr).exp();
                let hp = r * (self.hp_out + self.lp - self.hp_in);
                self.hp_in = self.lp;
                self.hp_out = hp;
                let decay = if muted { env(ts, 0.16) } else { env(ts, 0.9) };
                (
                    0.85 * hp * decay * attack,
                    0.06,
                    if muted { 0.9 } else { 4.0 },
                )
            }
            Instrument::Ep => {
                // FM tine: ratio-1 body whose index grows with velocity (bark),
                // plus a short 14th-harmonic tine at the attack
                let bark = 0.5 + 2.2 * self.gain * self.gain;
                let index = 0.35 + bark * env(ts, 0.22);
                self.ph_m = (self.ph_m + self.freq / sr).fract();
                self.ph_c = (self.ph_c + self.freq / sr).fract();
                self.ph_t = (self.ph_t + 14.0 * self.freq / sr).fract();
                let body = (TAU * self.ph_c + index * 0.5 * (TAU * self.ph_m).sin()).sin();
                let tine = (TAU * self.ph_t).sin() * env(ts, 0.03) * 0.25;
                let decay = env(ts, 1.6);
                (0.6 * (body + tine) * decay * attack, 0.12, 6.0)
            }
            Instrument::Guitar => {
                // Karplus-Strong: average of the taps half a sample either side of
                // the period keeps the loop delay exactly one period (in tune)
                let p = self.ks_period;
                let fb = 0.5 * (self.tap(p - 0.5) + self.tap(p + 0.5));
                let y = fb * self.ks_damp;
                self.ks[self.ks_w] = y;
                self.ks_w = (self.ks_w + 1) & KS_MASK;
                // palm-muted: extra low-pass and a quick gate, plus the pick scratch
                let a = 1.0 - (-TAU * 2_800.0 / sr).exp();
                self.lp += a * (y - self.lp);
                let n = self.white();
                let scratch = n * env(ts, 0.004) * 0.25;
                (
                    1.1 * (self.lp * env(ts, 0.22) + scratch) * attack,
                    0.04,
                    1.2,
                )
            }
        };
        if self.t >= self.hold {
            self.release *= (-1.0 / (tau_release * sr)).exp();
        }
        self.t = self.t.saturating_add(1);
        if self.release < 1e-4 || ts > done_after {
            self.active = false;
        }
        y * self.gain * self.release
    }
}

/// Fixed pool of pitched voices; the oldest voice is stolen when full.
pub struct PitchedPool<const N: usize> {
    voices: Box<[PitchedVoice; N]>,
    age: [u64; N],
    counter: u64,
    seed: u32,
}

impl<const N: usize> Default for PitchedPool<N> {
    fn default() -> Self {
        // built on the heap once (the delay lines are large), never resized
        let voices: Box<[PitchedVoice; N]> = vec![PitchedVoice::default(); N]
            .into_boxed_slice()
            .try_into()
            .unwrap_or_else(|_| unreachable!("length is N"));
        Self {
            voices,
            age: [0; N],
            counter: 0,
            seed: 0x0BAD_5EED,
        }
    }
}

impl<const N: usize> PitchedPool<N> {
    pub fn play(&mut self, instrument: Instrument, midi: i32, gain: f32, hold: u32, sr: f32) {
        self.counter += 1;
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let slot = self
            .voices
            .iter()
            .position(|v| !v.is_active())
            .unwrap_or_else(|| (0..N).min_by_key(|&i| self.age[i]).unwrap_or(0));
        self.voices[slot].start(instrument, midi, gain, hold, sr, self.seed);
        self.age[slot] = self.counter;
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

    pub fn release_all(&mut self) {
        for v in self.voices.iter_mut() {
            if v.is_active() {
                v.release_now();
            }
        }
    }

    pub fn silence(&mut self) {
        for v in self.voices.iter_mut() {
            v.active = false;
        }
    }

    pub fn active(&self) -> usize {
        self.voices.iter().filter(|v| v.is_active()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::engine::alloc_counter;
    use crate::dsp::pitch::{Detector, cents};

    const SR: f32 = 48_000.0;

    fn render(i: Instrument, midi: i32, gain: f32, seconds: f32) -> Vec<f32> {
        let mut v = PitchedVoice::default();
        v.start(i, midi, gain, u32::MAX, SR, 99);
        (0..(SR * seconds) as usize).map(|_| v.next(SR)).collect()
    }

    /// AC12: every voice within ±5 cents of its target over its range.
    #[test]
    fn synth_palette_voices_are_in_tune_over_their_range() {
        let mut worst = (0.0f32, Instrument::Ep, 0);
        let mut det = Detector::new(SR as u32);
        let n = det.history();
        for inst in ALL_INSTRUMENTS {
            let (lo, hi) = range(inst);
            let mut midi = lo;
            while midi <= hi {
                // skip the attack: analyse from 40 ms
                let y = render(inst, midi, 0.8, 0.04 + n as f32 / SR + 0.01);
                let start = (0.04 * SR) as usize;
                // the tuner detector stops at 1.4 kHz: for higher notes read the same
                // samples as if at half the rate (the note appears an octave lower)
                let target = midi_freq(midi, 440.0);
                // the detector reads the end of its input: above 150 Hz the 4096-sample
                // window right after the attack is enough (short muted notes decay)
                let end = if target >= 150.0 {
                    start + 4096
                } else {
                    start + n
                };
                let freq = if target > 1_300.0 {
                    let mut half = Detector::new(SR as u32 / 2);
                    2.0 * half
                        .detect(&y[..end])
                        .unwrap_or_else(|| panic!("{inst:?} midi {midi}: no pitch"))
                        .freq
                } else {
                    det.detect(&y[..end])
                        .unwrap_or_else(|| panic!("{inst:?} midi {midi}: no pitch"))
                        .freq
                };
                let err = cents(freq, target).abs();
                if err > worst.0 {
                    worst = (err, inst, midi);
                }
                assert!(
                    err <= 5.0,
                    "{inst:?} midi {midi}: {err:.2} cents ({freq} Hz)"
                );
                midi += 2;
            }
        }
        println!("worst {:.2} cents: {:?} midi {}", worst.0, worst.1, worst.2);
    }

    #[test]
    fn synth_palette_is_finite_unclipped_and_decays() {
        for inst in ALL_INSTRUMENTS {
            let (lo, hi) = range(inst);
            for midi in [lo, (lo + hi) / 2, hi] {
                for gain in [0.3, 1.0] {
                    let y = render(inst, midi, gain, 7.0);
                    assert!(y.iter().all(|x| x.is_finite()), "{inst:?} {midi}: NaN");
                    let peak = y.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                    assert!(peak <= 1.0, "{inst:?} {midi} gain {gain}: peak {peak}");
                    assert!(peak > 0.02, "{inst:?} {midi}: silent");
                    // the voice ends by itself
                    assert!(
                        y[y.len() - 100..].iter().all(|x| *x == 0.0),
                        "{inst:?} {midi}: still ringing"
                    );
                }
            }
        }
        // muted bass and guitar are short, the round bass sustains
        let len = |i| {
            render(i, 40, 1.0, 5.0)
                .iter()
                .rposition(|x| x.abs() > 1e-3)
                .unwrap_or(0)
        };
        assert!(len(Instrument::BassMuted) * 3 < len(Instrument::Bass));
        assert!(len(Instrument::Guitar) < len(Instrument::Ep));
    }

    #[test]
    fn synth_palette_ep_barks_with_velocity() {
        // more upper-harmonic energy at high velocity: count zero crossings in 50 ms
        let zc = |g| {
            let y = render(Instrument::Ep, 57, g, 0.06);
            y.windows(2)
                .filter(|w| w[0].signum() != w[1].signum())
                .count()
        };
        assert!(zc(1.0) > zc(0.2), "{} vs {}", zc(1.0), zc(0.2));
    }

    #[test]
    fn synth_palette_release_and_pool_do_not_allocate() {
        let mut pool: PitchedPool<4> = PitchedPool::default();
        let ((), allocs) = alloc_counter::count(|| {
            for k in 0..6 {
                pool.play(ALL_INSTRUMENTS[k % 4], 40 + k as i32 * 5, 0.8, 4_800, SR);
                for _ in 0..2_000 {
                    std::hint::black_box(pool.next(SR));
                }
            }
            pool.release_all();
            for _ in 0..96_000 {
                std::hint::black_box(pool.next(SR));
            }
        });
        assert_eq!(allocs, 0, "pitched voices allocated in the render path");
        assert_eq!(pool.active(), 0, "released notes end");
    }
}
