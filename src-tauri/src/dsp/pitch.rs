//! Pitch detection: McLeod Pitch Method (NSDF) with a YIN CMNDF octave check
//! for low notes (D-11, ARCHITECTURE §5).
//!
//! * NSDF n(τ) = 2·r(τ) / m(τ), with the autocorrelation r computed by FFT
//!   (zero-padded, O(W log W)) and m(τ) = Σ x_j² + x_{j+τ}² updated incrementally.
//! * Peak picking: the first "key maximum" ≥ K · global maximum, refined by
//!   parabolic interpolation.
//! * Below 120 Hz a YIN cumulative-mean-normalised difference check prefers
//!   the doubled period when the detected one is a harmonic (weak fundamental
//!   on low bass strings).

use rustfft::{Fft, FftPlanner, num_complex::Complex};
use std::sync::Arc;

pub const MIN_FREQ: f32 = 25.0;
pub const MAX_FREQ: f32 = 1_400.0;
/// McLeod's K constant for key-maximum selection.
const K: f32 = 0.9;
const CLARITY_MIN: f32 = 0.6;
const YIN_THRESHOLD: f32 = 0.15;
/// A lag where the signal is this periodic (CMNDF below it) is the period, not a harmonic:
/// the octave check never doubles it. Weak fundamentals leave ≥ 0.05 at the half period.
const YIN_MIN_APERIODICITY: f32 = 0.02;
/// RMS below this (≈ −60 dBFS) is treated as silence.
pub const SILENCE_RMS: f32 = 0.001;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pitch {
    pub freq: f32,
    /// NSDF peak height, 0…1 (how periodic the frame is).
    pub clarity: f32,
    pub rms: f32,
}

pub struct PitchDetector {
    sr: f32,
    size: usize,
    fft: Arc<dyn Fft<f32>>,
    ifft: Arc<dyn Fft<f32>>,
    buf: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    nsdf: Vec<f32>,
    diff: Vec<f32>,
}

impl PitchDetector {
    /// `size` = analysis window in samples (4096 normal, 8192 for < 60 Hz).
    pub fn new(sample_rate: u32, size: usize) -> Self {
        let mut planner = FftPlanner::new();
        let n = size * 2;
        let fft = planner.plan_fft_forward(n);
        let ifft = planner.plan_fft_inverse(n);
        let scratch_len = fft
            .get_inplace_scratch_len()
            .max(ifft.get_inplace_scratch_len());
        Self {
            sr: sample_rate as f32,
            size,
            fft,
            ifft,
            buf: vec![Complex::new(0.0, 0.0); n],
            scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            nsdf: vec![0.0; size],
            diff: vec![0.0; size],
        }
    }

    pub fn window(&self) -> usize {
        self.size
    }

    /// Longest period searched for the fundamental.
    fn max_lag(&self) -> usize {
        ((self.sr / MIN_FREQ) as usize).min(self.size / 2)
    }

    /// NSDF is computed up to here so multiples of the period can refine it.
    fn nsdf_len(&self) -> usize {
        self.size / 2
    }

    fn min_lag(&self) -> usize {
        ((self.sr / MAX_FREQ) as usize).max(2)
    }

    /// Analyse the last `window()` samples of `x` (shorter input → None).
    pub fn detect(&mut self, x: &[f32]) -> Option<Pitch> {
        if x.len() < self.size {
            return None;
        }
        let x = &x[x.len() - self.size..];
        let mean = x.iter().sum::<f32>() / self.size as f32;
        let rms =
            (x.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / self.size as f32).sqrt();
        if rms < SILENCE_RMS {
            return None;
        }
        // autocorrelation via FFT
        for (b, &v) in self.buf.iter_mut().zip(x.iter()) {
            *b = Complex::new(v - mean, 0.0);
        }
        for b in self.buf[self.size..].iter_mut() {
            *b = Complex::new(0.0, 0.0);
        }
        self.fft
            .process_with_scratch(&mut self.buf, &mut self.scratch);
        for b in self.buf.iter_mut() {
            *b = Complex::new(b.norm_sqr(), 0.0);
        }
        self.ifft
            .process_with_scratch(&mut self.buf, &mut self.scratch);
        let scale = 1.0 / self.buf.len() as f32;

        let max_lag = self.max_lag();
        let nsdf_len = self.nsdf_len();
        // m(τ) = Σ_{j<W-τ} x_j² + x_{j+τ}², starting from 2·r(0)
        let mut m = 2.0 * self.buf[0].re * scale;
        let at = |j: usize| x[j] - mean;
        for tau in 0..nsdf_len {
            let r = self.buf[tau].re * scale;
            if tau > 0 {
                let a = at(tau - 1);
                let b = at(self.size - tau);
                m -= a * a + b * b;
            }
            self.nsdf[tau] = if m > 1e-12 { 2.0 * r / m } else { 0.0 };
            // YIN difference d(τ) = m(τ) − 2 r(τ)
            self.diff[tau] = (m - 2.0 * r).max(0.0);
        }

        // key maxima between positive-going and negative-going zero crossings
        let min_lag = self.min_lag();
        let mut keys: [(usize, f32); 64] = [(0, 0.0); 64];
        let mut nk = 0;
        let mut tau = 1;
        while tau < max_lag && self.nsdf[tau] > 0.0 {
            tau += 1; // skip the zero-lag lobe
        }
        while tau < max_lag - 1 && nk < keys.len() {
            if self.nsdf[tau] > 0.0 {
                let mut best = tau;
                while tau < max_lag - 1 && self.nsdf[tau] > 0.0 {
                    if self.nsdf[tau] > self.nsdf[best] {
                        best = tau;
                    }
                    tau += 1;
                }
                if best >= min_lag && best > 0 && best < max_lag - 1 {
                    keys[nk] = (best, self.nsdf[best]);
                    nk += 1;
                }
            }
            tau += 1;
        }
        if nk == 0 {
            return None;
        }
        let global = keys[..nk].iter().map(|k| k.1).fold(0.0, f32::max);
        let (mut lag, _) = *keys[..nk].iter().find(|k| k.1 >= K * global)?;

        // octave guard for low notes (YIN CMNDF)
        if self.sr / lag as f32 <= 120.0 {
            lag = self.yin_octave_check(lag, max_lag);
        }

        let (t, clarity) = parabolic(&self.nsdf, lag);
        if clarity < CLARITY_MIN {
            return None;
        }
        let t = self.refine_with_multiples(t, nsdf_len);
        Some(Pitch {
            freq: self.sr / t,
            clarity: clarity.min(1.0),
            rms,
        })
    }

    /// Least-squares period through the origin using the peaks at n·τ
    /// (absolute peak error is similar for each n, so the estimate improves ≈ n-fold).
    fn refine_with_multiples(&self, t1: f32, len: usize) -> f32 {
        let (mut num, mut den) = (t1 as f64, 1.0f64);
        let mut period = t1 as f64;
        let mut n = 2.0f64;
        loop {
            // predict from the current best estimate, so the search window stays centred
            let guess = (n * period).round() as usize;
            if guess + 4 >= len {
                break;
            }
            let lo = guess.saturating_sub(3).max(1);
            let hi = guess + 3;
            let peak = (lo..=hi)
                .max_by(|&a, &b| self.nsdf[a].total_cmp(&self.nsdf[b]))
                .unwrap_or(guess);
            if self.nsdf[peak] < 0.8 || peak == lo || peak == hi {
                break; // not clearly periodic that far: stop refining
            }
            let (tn, _) = parabolic(&self.nsdf, peak);
            num += n * tn as f64;
            den += n * n;
            period = num / den;
            n += 1.0;
        }
        period as f32
    }

    fn cmndf(&self, tau: usize) -> f32 {
        let sum: f32 = self.diff[1..=tau].iter().sum();
        if sum <= 0.0 {
            1.0
        } else {
            self.diff[tau] * tau as f32 / sum
        }
    }

    /// CMNDF at the sub-sample minimum near `tau`. At low sample rates the true
    /// period falls far from an integer lag and d(τ) at the integer lag is inflated
    /// by the upper harmonics, so the octave check compares interpolated minima.
    fn cmndf_min(&self, tau: usize, max_lag: usize) -> f32 {
        let lo = tau.saturating_sub(2).max(2);
        let hi = (tau + 2).min(max_lag.saturating_sub(2));
        if lo > hi {
            return self.cmndf(tau);
        }
        let t = (lo..=hi)
            .min_by(|&a, &b| self.diff[a].total_cmp(&self.diff[b]))
            .unwrap_or(tau);
        let (a, b, c) = (self.diff[t - 1], self.diff[t], self.diff[t + 1]);
        let den = a - 2.0 * b + c;
        let d_min = if den > 1e-12 {
            (b - (a - c) * (a - c) / (8.0 * den)).max(0.0)
        } else {
            b
        };
        let sum: f32 = self.diff[1..=t].iter().sum();
        if sum <= 0.0 {
            1.0
        } else {
            d_min * t as f32 / sum
        }
    }

    /// If the period twice as long is clearly more periodic, the detected lag was a harmonic.
    fn yin_octave_check(&self, lag: usize, max_lag: usize) -> usize {
        let double = lag * 2;
        if double + 1 >= max_lag {
            return lag;
        }
        // local minimum of d' around 2τ
        let (best2, _) = (double.saturating_sub(2)..=double + 2)
            .filter(|&t| t < max_lag)
            .map(|t| (t, self.cmndf(t)))
            .fold((double, f32::MAX), |a, b| if b.1 < a.1 { b } else { a });
        let c1 = self.cmndf_min(lag, max_lag);
        let c2 = self.cmndf_min(best2, max_lag);
        if c1 > YIN_MIN_APERIODICITY
            && c2 < YIN_THRESHOLD
            && c2 < 0.5 * c1
            && self.nsdf[best2] > 0.95 * self.nsdf[lag]
        {
            best2
        } else {
            lag
        }
    }
}

/// Window cascade: 4096 samples for normal notes, 8192 below 150 Hz and
/// 16384 below 60 Hz (more periods → sub-cent accuracy on low bass strings).
pub struct Detector {
    small: PitchDetector,
    medium: PitchDetector,
    large: PitchDetector,
}

pub const LOW_SWITCH_HZ: f32 = 150.0;
pub const VERY_LOW_SWITCH_HZ: f32 = 60.0;

impl Detector {
    pub fn new(sample_rate: u32) -> Self {
        // keep the window durations constant across sample rates (values for 48 kHz)
        let scale = |n: usize| (n as f64 * sample_rate as f64 / 48_000.0).round() as usize;
        Self {
            small: PitchDetector::new(sample_rate, scale(4096)),
            medium: PitchDetector::new(sample_rate, scale(8192)),
            large: PitchDetector::new(sample_rate, scale(16384)),
        }
    }

    /// Samples of history the caller should keep.
    pub fn history(&self) -> usize {
        self.large.window()
    }

    /// Analyse the most recent samples of `x` (oldest first).
    pub fn detect(&mut self, x: &[f32]) -> Option<Pitch> {
        let mut p = self.small.detect(x);
        let low = p.map(|p| p.freq < LOW_SWITCH_HZ).unwrap_or(true);
        if low && x.len() >= self.medium.window() {
            p = self.medium.detect(x).or(p);
            let very_low = p.map(|p| p.freq < VERY_LOW_SWITCH_HZ).unwrap_or(false);
            if very_low && x.len() >= self.large.window() {
                p = self.large.detect(x).or(p);
            }
        }
        p
    }
}

/// Highest rate the detector analyses; faster inputs are decimated (CR-01 rule 6).
pub const ANALYSIS_MAX_RATE: u32 = 48_000;

/// Integer-factor decimator (windowed-sinc low-pass FIR + downsampling) that brings
/// 88.2–192 kHz input to ≤ 48 kHz. At very high rates the NSDF peaks are so flat that
/// f32 interpolation loses precision, and the FFTs would cost 4× more CPU.
pub struct Decimator {
    factor: usize,
    taps: Vec<f32>,
    ring: Vec<f32>,
    pos: usize,
    phase: usize,
    out_rate: u32,
}

impl Decimator {
    pub fn for_rate(sample_rate: u32) -> Self {
        let factor = sample_rate.div_ceil(ANALYSIS_MAX_RATE).max(1) as usize;
        let out_rate = sample_rate / factor as u32;
        let taps = if factor == 1 {
            vec![1.0]
        } else {
            // Blackman-windowed sinc, cutoff 0.35 · output rate (≥ 15 kHz at 44.1 kHz)
            let n = 24 * factor + 1;
            let fc = 0.35 / factor as f64;
            let mid = (n - 1) as f64 / 2.0;
            let mut t: Vec<f64> = (0..n)
                .map(|i| {
                    let x = i as f64 - mid;
                    let sinc = if x == 0.0 {
                        2.0 * fc
                    } else {
                        (std::f64::consts::TAU * fc * x).sin() / (std::f64::consts::PI * x)
                    };
                    let w = 0.42 - 0.5 * (std::f64::consts::TAU * i as f64 / (n - 1) as f64).cos()
                        + 0.08 * (2.0 * std::f64::consts::TAU * i as f64 / (n - 1) as f64).cos();
                    sinc * w
                })
                .collect();
            let sum: f64 = t.iter().sum();
            t.iter_mut().for_each(|v| *v /= sum); // unity gain at DC
            t.into_iter().map(|v| v as f32).collect()
        };
        Self {
            factor,
            ring: vec![0.0; taps.len()],
            taps,
            pos: 0,
            phase: 0,
            out_rate,
        }
    }

    /// Rate of the decimated signal (= input rate when no decimation is needed).
    pub fn out_rate(&self) -> u32 {
        self.out_rate
    }

    pub fn factor(&self) -> usize {
        self.factor
    }

    /// Feed one input sample; returns an output sample every `factor` inputs.
    pub fn push(&mut self, x: f32) -> Option<f32> {
        if self.factor == 1 {
            return Some(x);
        }
        let n = self.ring.len();
        self.ring[self.pos] = x;
        self.pos = (self.pos + 1) % n;
        self.phase += 1;
        if self.phase < self.factor {
            return None;
        }
        self.phase = 0;
        // oldest sample is at `pos`
        let mut acc = 0.0f32;
        for (k, t) in self.taps.iter().enumerate() {
            acc += t * self.ring[(self.pos + k) % n];
        }
        Some(acc)
    }
}

/// Parabolic interpolation of the peak at `i`: (fractional lag, interpolated height).
fn parabolic(y: &[f32], i: usize) -> (f32, f32) {
    let (a, b, c) = (y[i - 1], y[i], y[i + 1]);
    let den = a - 2.0 * b + c;
    if den.abs() < 1e-12 {
        return (i as f32, b);
    }
    let d = 0.5 * (a - c) / den;
    (i as f32 + d, b - 0.25 * (a - c) * d)
}

/// MIDI note (fractional) for a frequency with the given A4.
pub fn freq_to_midi(freq: f32, a4: f32) -> f32 {
    69.0 + 12.0 * (freq / a4).log2()
}

pub fn midi_to_freq(midi: f32, a4: f32) -> f32 {
    a4 * 2f32.powf((midi - 69.0) / 12.0)
}

/// Cents between two frequencies: 1200·log2(f / ref) [S56].
pub fn cents(freq: f32, reference: f32) -> f32 {
    1200.0 * (freq / reference).log2()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const SR: u32 = 48_000;

    #[derive(Clone, Copy, Debug)]
    enum Wave {
        Sine,
        /// band-limited saw (harmonics 1/n up to 8 kHz)
        Saw,
        /// plucked string: decaying harmonics with a weak fundamental
        Plucked,
    }

    fn noise(seed: &mut u32) -> f64 {
        let mut x = *seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        *seed = x;
        (x as f64 / u32::MAX as f64) * 2.0 - 1.0
    }

    /// Signal at `f`, normalised to peak ≈ 0.5, plus white noise at −30 dB.
    fn tone(f: f64, wave: Wave, n: usize, seed: u32) -> Vec<f32> {
        tone_at(SR, f, wave, n, seed)
    }

    /// Harmonics stop at 8 kHz or 0.45 · rate, so low rates are not aliased.
    fn tone_at(rate: u32, f: f64, wave: Wave, n: usize, seed: u32) -> Vec<f32> {
        let sr = rate as f64;
        let top = 8_000.0f64.min(0.45 * sr);
        let mut s = seed | 1;
        let harmonics: Vec<(f64, f64)> = match wave {
            Wave::Sine => vec![(1.0, 1.0)],
            Wave::Saw => (1..=40)
                .map(|k| k as f64)
                .take_while(|k| k * f < top)
                .map(|k| (k, 1.0 / k))
                .collect(),
            Wave::Plucked => (1..=12)
                .map(|k| k as f64)
                .take_while(|k| k * f < top)
                .map(|k| (k, if k == 1.0 { 0.35 } else { 1.0 / (k - 0.5) }))
                .collect(),
        };
        let mut y: Vec<f64> = (0..n)
            .map(|i| {
                let t = i as f64 / sr;
                let decay = if matches!(wave, Wave::Plucked) {
                    (-t * 1.5).exp()
                } else {
                    1.0
                };
                harmonics
                    .iter()
                    .enumerate()
                    .map(|(j, (k, a))| a * (TAU * k * f * t + j as f64 * 0.7).sin())
                    .sum::<f64>()
                    * decay
            })
            .collect();
        let peak = y.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let rms_signal = (y.iter().map(|v| v * v).sum::<f64>() / n as f64).sqrt() * 0.5 / peak;
        let noise_amp = rms_signal * 10f64.powf(-30.0 / 20.0) * 3f64.sqrt(); // uniform noise rms = a/√3
        for v in y.iter_mut() {
            *v = *v * 0.5 / peak + noise_amp * noise(&mut s);
        }
        y.into_iter().map(|v| v as f32).collect()
    }

    fn detect(f: f64, wave: Wave) -> Option<Pitch> {
        let mut d = Detector::new(SR);
        let n = d.history();
        d.detect(&tone(f, wave, n, (f * 1000.0) as u32))
    }

    /// AC1: |error| ≤ 1 cent for sines and harmonic tones, 30 Hz – 1 kHz in 1/3-semitone steps.
    #[test]
    fn accuracy_within_one_cent_30hz_to_1khz() {
        let mut worst = (0.0f32, 0.0f64, Wave::Sine);
        let mut checked = 0;
        for wave in [Wave::Sine, Wave::Saw, Wave::Plucked] {
            let mut f = 30.0f64;
            while f <= 1000.0 {
                let p = detect(f, wave).unwrap_or_else(|| panic!("no pitch at {f:.2} Hz {wave:?}"));
                let err = cents(p.freq, f as f32).abs();
                if err > worst.0 {
                    worst = (err, f, wave);
                }
                checked += 1;
                f *= 2f64.powf(1.0 / 36.0);
            }
        }
        println!(
            "checked {checked} tones, worst {:.3} cents at {:.2} Hz {:?}",
            worst.0, worst.1, worst.2
        );
        assert!(
            worst.0 <= 1.0,
            "worst error {:.3} cents at {:.2} Hz ({:?})",
            worst.0,
            worst.1,
            worst.2
        );
    }

    /// CR-01 rule 6: AC1 still holds at every input rate the app offers in the test set.
    #[test]
    fn pitch_rates_within_one_cent_at_16_to_192_khz() {
        for rate in [16_000u32, 44_100, 48_000, 96_000, 192_000] {
            // same path as the analysis thread: decimate to ≤ 48 kHz, then detect
            let ar = Decimator::for_rate(rate).out_rate();
            let mut d = Detector::new(ar);
            let n = d.history();
            let factor = rate as usize / ar as usize;
            let mut worst = (0.0f32, 0.0f64, Wave::Sine);
            for wave in [Wave::Sine, Wave::Saw, Wave::Plucked] {
                let mut f = 30.0f64;
                while f <= 1000.0 {
                    let raw = tone_at(rate, f, wave, (n + 64) * factor, (f * 1000.0) as u32 ^ rate);
                    let mut dec = Decimator::for_rate(rate);
                    let x: Vec<f32> = raw.iter().filter_map(|&v| dec.push(v)).collect();
                    let p = d
                        .detect(&x)
                        .unwrap_or_else(|| panic!("no pitch at {f:.2} Hz {wave:?} @ {rate} Hz"));
                    let err = cents(p.freq, f as f32).abs();
                    if err > worst.0 {
                        worst = (err, f, wave);
                    }
                    f *= 2f64.powf(1.0 / 12.0);
                }
            }
            println!(
                "{rate} Hz: worst {:.3} cents at {:.2} Hz {:?} (history {n})",
                worst.0, worst.1, worst.2
            );
            assert!(
                worst.0 <= 1.0,
                "{rate} Hz: worst error {:.3} cents at {:.2} Hz ({:?})",
                worst.0,
                worst.1,
                worst.2
            );
        }
    }

    #[test]
    fn pitch_rates_decimator_factors_and_gain() {
        for (rate, factor, out) in [
            (16_000, 1, 16_000),
            (48_000, 1, 48_000),
            (88_200, 2, 44_100),
            (96_000, 2, 48_000),
            (176_400, 4, 44_100),
            (192_000, 4, 48_000),
        ] {
            let d = Decimator::for_rate(rate);
            assert_eq!((d.factor(), d.out_rate()), (factor, out), "{rate}");
        }
        // pass band kept (1 kHz), content above the new Nyquist removed (30 kHz)
        let rate = 192_000;
        let level = |f: f64| {
            let mut d = Decimator::for_rate(rate);
            let y: Vec<f32> = (0..rate as usize / 10)
                .map(|i| (TAU * f * i as f64 / rate as f64).sin() as f32)
                .filter_map(|v| d.push(v))
                .skip(200)
                .collect();
            y.iter().fold(0.0f32, |m, v| m.max(v.abs()))
        };
        assert!((level(1_000.0) - 1.0).abs() < 0.01);
        assert!(level(30_000.0) < 0.01);
    }

    #[test]
    fn open_strings_of_every_tuning_are_read_correctly() {
        // lowest notes in the app: 5-string low B (B0 ≈ 30.87 Hz), Drop C C2, Drop D D1 on bass
        for (name, f) in [
            ("B0", 30.868),
            ("D1", 36.708),
            ("E1", 41.203),
            ("C2", 65.406),
            ("E2", 82.407),
            ("E4", 329.63),
        ] {
            let p = detect(f, Wave::Plucked).unwrap();
            assert!(
                cents(p.freq, f as f32).abs() <= 1.0,
                "{name}: {} Hz",
                p.freq
            );
        }
    }

    #[test]
    fn weak_fundamental_does_not_jump_an_octave() {
        // bass low E with the fundamental 14 dB below the 2nd harmonic
        let f = 41.203;
        let n = 8192;
        let y: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f64 / SR as f64;
                (0.2 * (TAU * f * t).sin()
                    + 1.0 * (TAU * 2.0 * f * t).sin()
                    + 0.5 * (TAU * 3.0 * f * t).sin()) as f32
                    * 0.3
            })
            .collect();
        let p = PitchDetector::new(SR, n).detect(&y).unwrap();
        assert!(cents(p.freq, f as f32).abs() < 5.0, "read {} Hz", p.freq);
    }

    #[test]
    fn silence_and_noise_give_no_pitch() {
        let mut d = PitchDetector::new(SR, 4096);
        assert!(d.detect(&vec![0.0; 4096]).is_none());
        let mut s = 7u32;
        let white: Vec<f32> = (0..4096).map(|_| (noise(&mut s) * 0.3) as f32).collect();
        assert!(
            d.detect(&white).is_none(),
            "white noise must not produce a pitch"
        );
        assert!(d.detect(&[0.1; 100]).is_none(), "short input");
    }

    #[test]
    fn reference_range_430_to_450() {
        assert!((midi_to_freq(69.0, 432.0) - 432.0).abs() < 1e-3);
        assert!((freq_to_midi(440.0, 440.0) - 69.0).abs() < 1e-5);
        assert!((cents(441.0, 440.0) - 3.93).abs() < 0.01);
    }
}
