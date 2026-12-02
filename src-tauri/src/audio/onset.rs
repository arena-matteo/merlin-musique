//! Hit (onset) detection for rhythm exercises played into the microphone
//! (owner addendum h, plan r6 S7b; docs/research/11-mic-onsets.md).
//!
//! * The signal is band-passed (two 12 dB/oct high-pass + two low-pass biquads,
//!   RBJ cookbook [S136]) to the band of the instrument, so a muted guitar strum or
//!   a snare triggers and the hum, the room or the low end of the bass do not.
//! * Envelope follower with a fast attack and a slower release; a hit is the moment
//!   the envelope rises above a threshold: the higher of the minimum level (dBFS,
//!   chosen by the learner) and the tracked noise floor + `rise_db` [S135] (docs/SOURCES.md).
//! * After a hit the detector waits `refractory_ms` and until the envelope falls
//!   `rearm_db` below the hit's peak (one hit per attack, ringing does not retrigger).
//! * The peak level of each hit (within 15 ms) is reported, so the UI can show how
//!   loud it was against the minimum level.

use std::f32::consts::PI;

/// Octave-band centres used to suggest the trigger band during calibration.
pub const BAND_CENTRES: [f32; 9] = [
    63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// dBFS of an amplitude (floor −120).
pub fn db(x: f32) -> f32 {
    20.0 * x.max(1e-6).log10()
}

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    /// RBJ cookbook low-pass / high-pass / band-pass (constant 0 dB peak) [S136].
    fn new(kind: Kind, sr: f32, f0: f32, q: f32) -> Self {
        let f0 = f0.clamp(10.0, sr * 0.45);
        let w0 = 2.0 * PI * f0 / sr;
        let (s, c) = w0.sin_cos();
        let alpha = s / (2.0 * q);
        let (b0, b1, b2) = match kind {
            Kind::Low => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0),
            Kind::High => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0),
            Kind::Band => (alpha, 0.0, -alpha),
        };
        let a0 = 1.0 + alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: -2.0 * c / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        // transposed direct form II
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Low,
    High,
    Band,
}

/// Band-pass made of 2 high-pass and 2 low-pass Butterworth sections (24 dB/oct each side).
#[derive(Debug, Clone)]
pub struct BandPass {
    stages: Vec<Biquad>,
}

impl BandPass {
    pub fn new(sr: f32, low_hz: f32, high_hz: f32) -> Self {
        let q = std::f32::consts::FRAC_1_SQRT_2;
        let mut stages = Vec::new();
        if low_hz > 20.0 {
            stages.push(Biquad::new(Kind::High, sr, low_hz, q));
            stages.push(Biquad::new(Kind::High, sr, low_hz, q));
        }
        if high_hz < sr * 0.45 {
            stages.push(Biquad::new(Kind::Low, sr, high_hz, q));
            stages.push(Biquad::new(Kind::Low, sr, high_hz, q));
        }
        Self { stages }
    }

    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        self.stages.iter_mut().fold(x, |v, s| s.run(v))
    }
}

/// Trigger settings of one microphone (settings `mic.rhythm[device]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnsetConfig {
    pub low_hz: f32,
    pub high_hz: f32,
    /// a hit must reach this level in the band (dBFS)
    pub min_db: f32,
    /// and rise this much above the tracked noise floor
    pub rise_db: f32,
    pub refractory_ms: f32,
    /// re-arm once the envelope has fallen this much below the hit's peak
    pub rearm_db: f32,
    /// a new hit rises at least this much above the lowest level since re-arming
    pub attack_db: f32,
}

impl Default for OnsetConfig {
    fn default() -> Self {
        Self {
            low_hz: 150.0,
            high_hz: 8000.0,
            min_db: -45.0,
            rise_db: 10.0,
            refractory_ms: 50.0,
            rearm_db: 8.0,
            attack_db: 3.0,
        }
    }
}

/// One detected hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Onset {
    /// sample index (from the detector's first sample) where the hit's attack began
    pub at: u64,
    /// peak of the band envelope within 15 ms of the crossing (dBFS)
    pub peak_db: f32,
}

pub struct OnsetDetector {
    sr: f32,
    cfg: OnsetConfig,
    bp: BandPass,
    env: f32,
    attack: f32,
    release: f32,
    /// noise floor (linear), follows the envelope slowly while no hit is ringing
    floor: f32,
    floor_k: f32,
    n: u64,
    last_hit: Option<u64>,
    armed: bool,
    /// lowest envelope since the detector re-armed: a hit must rise `rearm_db` above it
    valley: f32,
    /// last sample still near the valley: where the attack began (the hit's time)
    low_at: u64,
    /// hit being measured: crossing sample, samples left in the peak window, peak
    pending: Option<(u64, u32, f32)>,
    hit_peak: f32,
    /// highest envelope since the last meter read (UI meter)
    meter_peak: f32,
}

const PEAK_WINDOW_MS: f32 = 15.0;

impl OnsetDetector {
    pub fn new(sr: u32, cfg: OnsetConfig) -> Self {
        let sr = sr as f32;
        let coef = |ms: f32| (-1.0 / (ms * 0.001 * sr)).exp();
        Self {
            sr,
            cfg,
            bp: BandPass::new(sr, cfg.low_hz, cfg.high_hz),
            env: 0.0,
            attack: coef(0.5),
            release: coef(20.0),
            floor: 10f32.powf(-70.0 / 20.0),
            floor_k: coef(500.0),
            n: 0,
            last_hit: None,
            armed: true,
            valley: 0.0,
            low_at: 0,
            pending: None,
            hit_peak: 0.0,
            meter_peak: 0.0,
        }
    }

    pub fn config(&self) -> OnsetConfig {
        self.cfg
    }

    /// Level that makes a hit now (dBFS).
    pub fn threshold_db(&self) -> f32 {
        self.cfg.min_db.max(db(self.floor) + self.cfg.rise_db)
    }

    pub fn floor_db(&self) -> f32 {
        db(self.floor)
    }

    /// Peak of the band envelope since the last call (UI meter), dBFS.
    pub fn take_meter_db(&mut self) -> f32 {
        let p = self.meter_peak;
        self.meter_peak = 0.0;
        db(p)
    }

    /// Feed one sample; returns a hit once its peak window is over (15 ms after the crossing).
    pub fn push(&mut self, x: f32) -> Option<Onset> {
        let y = self.bp.run(x).abs();
        let k = if y > self.env {
            self.attack
        } else {
            self.release
        };
        self.env = k * self.env + (1.0 - k) * y;
        let e = self.env;
        self.meter_peak = self.meter_peak.max(e);
        let n = self.n;
        self.n += 1;

        let mut out = None;
        if let Some((at, left, peak)) = self.pending.as_mut() {
            *peak = peak.max(e);
            *left = left.saturating_sub(1);
            if *left == 0 {
                out = Some(Onset {
                    at: *at,
                    peak_db: db(*peak),
                });
                self.hit_peak = *peak;
                self.pending = None;
            }
        }

        let thr = 10f32.powf(self.threshold_db() / 20.0);
        let refractory = (self.cfg.refractory_ms * 0.001 * self.sr) as u64;
        let since = self.last_hit.map_or(u64::MAX, |h| n - h);
        if !self.armed && self.pending.is_none() && since > refractory {
            // one hit per attack: wait until the ringing has decayed
            let rearm = self.hit_peak * 10f32.powf(-self.cfg.rearm_db / 20.0);
            if e < rearm.max(thr) {
                self.armed = true;
                self.valley = e;
            }
        }
        if self.armed {
            self.valley = self.valley.min(e);
            // near the valley (under a ringing tail) or near the noise floor (from silence)
            if e <= (self.valley * 1.19).max(self.floor * 2.0) {
                self.low_at = n;
            }
        }
        // a hit is a new attack: above the threshold and rising from the last valley
        let rise = 10f32.powf(self.cfg.attack_db / 20.0);
        if self.armed && e >= thr && e >= self.valley * rise {
            self.armed = false;
            self.last_hit = Some(n);
            // the hit starts where the rise began (within 10 ms), not where it crossed the threshold
            let start = (self.low_at + 1)
                .max(n.saturating_sub((0.010 * self.sr) as u64))
                .min(n);
            self.pending = Some((start, (PEAK_WINDOW_MS * 0.001 * self.sr) as u32, e));
        }
        // the floor follows the envelope only in the gaps (200 ms after the last hit),
        // not along the tails of the hits
        let quiet = (0.2 * self.sr) as u64;
        if self.armed && e < thr && self.last_hit.is_none_or(|h| n - h > quiet) {
            self.floor = self.floor_k * self.floor + (1.0 - self.floor_k) * e;
        }
        out
    }
}

/// Peak envelope per octave band (calibration: what the hits and the room sound like).
pub struct BandMeter {
    bands: Vec<(Biquad, f32)>,
    k: f32,
}

impl BandMeter {
    pub fn new(sr: u32) -> Self {
        let sr = sr as f32;
        let bands = BAND_CENTRES
            .iter()
            .filter(|c| **c < sr * 0.45)
            .map(|c| {
                (
                    Biquad::new(Kind::Band, sr, *c, std::f32::consts::SQRT_2),
                    0.0,
                )
            })
            .collect();
        Self {
            bands,
            k: (-1.0 / (0.010 * sr)).exp(),
        }
    }

    /// Feed one sample; returns the band envelopes (linear).
    pub fn push(&mut self, x: f32) {
        for (f, env) in &mut self.bands {
            let y = f.run(x).abs();
            *env = if y > *env {
                y
            } else {
                self.k * *env + (1.0 - self.k) * y
            };
        }
    }

    pub fn levels_db(&self) -> Vec<f32> {
        self.bands.iter().map(|(_, e)| db(*e)).collect()
    }

    /// The band envelopes (linear), lowest band first.
    pub fn envelopes(&self) -> impl Iterator<Item = f32> + '_ {
        self.bands.iter().map(|(_, e)| *e)
    }

    pub fn len(&self) -> usize {
        self.bands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bands.is_empty()
    }
}

/// Calibration hit finder: a hit is any octave band rising `RISE_DB` above that band's
/// own room noise. A loud rumble in the low bands (traffic, building work, hum) does not
/// hide a muted strum whose energy sits at 1–5 kHz, as one broadband threshold would.
pub struct HitFinder {
    /// per band: trigger level (linear), armed, peak since it fired
    on: Vec<f32>,
    armed: Vec<bool>,
    peak: Vec<f32>,
    since: u64,
    min_gap: u64,
}

impl HitFinder {
    pub const RISE_DB: f32 = 10.0;
    /// a band re-arms once it falls this far below its peak (or below the trigger level)
    const REARM_DB: f32 = 8.0;

    /// `noise_db`: the room noise per band (dBFS), as measured; missing bands count as −70.
    pub fn new(sr: u32, bands: usize, noise_db: &[f32]) -> Self {
        let on = (0..bands)
            .map(|b| amp(noise_db.get(b).copied().unwrap_or(-70.0).max(-90.0) + Self::RISE_DB))
            .collect();
        Self {
            on,
            armed: vec![true; bands],
            peak: vec![0.0; bands],
            since: u64::MAX / 2,
            min_gap: (0.060 * sr as f32) as u64,
        }
    }

    /// One step with the band envelopes (linear); true when a hit starts.
    pub fn push(&mut self, env: impl Iterator<Item = f32>) -> bool {
        self.since = self.since.saturating_add(1);
        let rearm = amp(-Self::REARM_DB);
        let mut fired = false;
        for (b, e) in env.enumerate().take(self.on.len()) {
            if self.armed[b] {
                if e > self.on[b] {
                    self.armed[b] = false;
                    self.peak[b] = e;
                    fired = true;
                }
            } else {
                self.peak[b] = self.peak[b].max(e);
                if e < self.on[b].max(self.peak[b] * rearm) {
                    self.armed[b] = true;
                }
            }
        }
        if fired && self.since >= self.min_gap {
            self.since = 0;
            return true;
        }
        false
    }
}

fn amp(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// What calibration measured: room noise and hits, per octave band (dBFS).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub low_hz: f32,
    pub high_hz: f32,
    pub min_db: f32,
    /// hit minus noise in the chosen band (dB): below 12 the microphone hears the hits badly
    pub margin_db: f32,
    /// false when the weakest hit is less than `MIN_MARGIN_DB` above the noise: no level
    /// separates hits from noise, so the suggestion must not be applied
    pub usable: bool,
}

/// Below this hit-over-noise margin (dB) no minimum level separates hits from the room.
pub const MIN_MARGIN_DB: f32 = 6.0;

/// Suggest the trigger band and the minimum level from the room noise and the hits
/// (both: per band, dBFS). The band is the run of octave bands, around the one where the
/// hits stand out most, that stand out within 6 dB of it; the minimum level sits between
/// the loudest noise and the weakest hit in that band (40 % of the way, at least 6 dB above the noise).
pub fn suggest(noise: &[f32], hits: &[Vec<f32>]) -> Option<Suggestion> {
    let bands = noise.len().min(hits.iter().map(Vec::len).min()?);
    if bands == 0 || hits.is_empty() {
        return None;
    }
    // per band: the weakest hit (a band must work for every hit)
    let weakest: Vec<f32> = (0..bands)
        .map(|b| hits.iter().map(|h| h[b]).fold(f32::INFINITY, f32::min))
        .collect();
    let ratio: Vec<f32> = (0..bands).map(|b| weakest[b] - noise[b]).collect();
    let best = (0..bands).max_by(|a, b| ratio[*a].total_cmp(&ratio[*b]))?;
    let ok = |b: usize| ratio[b] >= ratio[best] - 6.0;
    let mut lo = best;
    while lo > 0 && ok(lo - 1) {
        lo -= 1;
    }
    let mut hi = best;
    while hi + 1 < bands && ok(hi + 1) {
        hi += 1;
    }
    let noise_top = noise[lo..=hi]
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    // each hit's level in the band is its loudest octave there; the weakest hit sets the bar
    let hit_low = hits
        .iter()
        .map(|h| h[lo..=hi].iter().copied().fold(f32::NEG_INFINITY, f32::max))
        .fold(f32::INFINITY, f32::min);
    let margin = hit_low - noise_top;
    // between noise and the weakest hit, never closer than 3 dB to the noise (when the
    // margin is that thin the suggestion is flagged unusable anyway)
    let min_db = (noise_top + (0.4 * margin).max(6.0))
        .min(hit_low - 3.0)
        .max(noise_top + 3.0);
    Some(Suggestion {
        low_hz: (BAND_CENTRES[lo] / std::f32::consts::SQRT_2).max(40.0),
        high_hz: (BAND_CENTRES[hi] * std::f32::consts::SQRT_2).min(16000.0),
        min_db: (min_db * 10.0).round() / 10.0,
        margin_db: (margin * 10.0).round() / 10.0,
        usable: margin >= MIN_MARGIN_DB,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 48_000;

    /// tiny deterministic noise (no rand crate)
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        }
    }

    fn amp(db: f32) -> f32 {
        10f32.powf(db / 20.0)
    }

    /// background noise at `noise_db` plus hits: (start sample, kind, peak dB)
    fn signal(len: usize, noise_db: f32, hits: &[(usize, &str, f32)], seed: u64) -> Vec<f32> {
        let mut r = Lcg(seed);
        let mut x: Vec<f32> = (0..len).map(|_| r.next() * amp(noise_db) * 1.7).collect();
        let sr = SR as f32;
        for &(at, kind, peak) in hits {
            let a = amp(peak);
            for i in 0..(0.25 * sr) as usize {
                let t = i as f32 / sr;
                let v = match kind {
                    // snare: noise burst with a 180 Hz body, decays in ~60 ms
                    "snare" => {
                        (r.next() * 0.8 + 0.4 * (2.0 * PI * 180.0 * t).sin()) * (-t / 0.06).exp()
                    }
                    // muted strum ("chuck"): short broadband click, 1–5 kHz heavy, ~25 ms
                    "chuck" => {
                        let n = r.next();
                        (n * 0.9 + 0.3 * (2.0 * PI * 2500.0 * t).sin()) * (-t / 0.025).exp()
                    }
                    // bass ghost note: thump at 90 Hz + a little click, ~40 ms
                    "ghost" => {
                        (0.9 * (2.0 * PI * 90.0 * t).sin() + 0.2 * r.next() * (-t / 0.004).exp())
                            * (-t / 0.04).exp()
                    }
                    // 60 Hz hum burst (must never trigger a snare/guitar band)
                    "hum" => (2.0 * PI * 60.0 * t).sin(),
                    _ => 0.0,
                };
                if at + i < len {
                    x[at + i] += v * a;
                }
            }
        }
        x
    }

    fn detect(x: &[f32], cfg: OnsetConfig) -> Vec<Onset> {
        let mut d = OnsetDetector::new(SR, cfg);
        x.iter().filter_map(|s| d.push(*s)).collect()
    }

    /// 16ths at 120 BPM (125 ms apart) after a 1 s settle, with accents and ghost-level hits
    fn grid(kind: &'static str, n: usize, loud: f32, soft: f32) -> Vec<(usize, &'static str, f32)> {
        let step = (0.125 * SR as f32) as usize;
        (0..n)
            .map(|k| {
                (
                    SR as usize + k * step,
                    kind,
                    if k % 4 == 0 { loud } else { soft },
                )
            })
            .collect()
    }

    fn check(kind: &'static str, cfg: OnsetConfig, noise_db: f32, loud: f32, soft: f32) {
        let hits = grid(kind, 32, loud, soft);
        let x = signal(SR as usize * 6, noise_db, &hits, 7);
        let found = detect(&x, cfg);
        assert_eq!(
            found.len(),
            hits.len(),
            "{kind}: {} of {} hits",
            found.len(),
            hits.len()
        );
        for (h, o) in hits.iter().zip(&found) {
            let err_ms = (o.at as f32 - h.0 as f32) / SR as f32 * 1000.0;
            assert!(
                (0.0..=5.0).contains(&err_ms),
                "{kind}: hit at {} found {err_ms:.2} ms off",
                h.0
            );
        }
    }

    #[test]
    fn onset_snare_and_muted_strum_are_found_within_5_ms() {
        let snare = OnsetConfig {
            low_hz: 150.0,
            high_hz: 8000.0,
            min_db: -40.0,
            ..Default::default()
        };
        check("snare", snare, -60.0, -10.0, -22.0);
        let guitar = OnsetConfig {
            low_hz: 800.0,
            high_hz: 6000.0,
            min_db: -42.0,
            ..Default::default()
        };
        check("chuck", guitar, -60.0, -14.0, -30.0);
    }

    #[test]
    fn onset_bass_ghost_notes_in_their_band() {
        let bass = OnsetConfig {
            low_hz: 50.0,
            high_hz: 1200.0,
            min_db: -42.0,
            ..Default::default()
        };
        check("ghost", bass, -60.0, -12.0, -26.0);
    }

    #[test]
    fn onset_ignores_sounds_below_the_minimum_level_and_outside_the_band() {
        let cfg = OnsetConfig {
            low_hz: 800.0,
            high_hz: 6000.0,
            min_db: -30.0,
            ..Default::default()
        };
        // muted strums too soft for the chosen minimum
        let soft = signal(SR as usize * 4, -60.0, &grid("chuck", 16, -40.0, -40.0), 3);
        assert!(detect(&soft, cfg).is_empty());
        // loud 60 Hz hum bursts: outside a guitar band
        let hum = signal(SR as usize * 4, -60.0, &grid("hum", 16, -6.0, -6.0), 5);
        assert!(detect(&hum, cfg).is_empty(), "{:?}", detect(&hum, cfg));
        // steady room noise above the minimum level: the floor tracker keeps it quiet
        let room = signal(SR as usize * 4, -28.0, &[], 9);
        let loud_min = OnsetConfig {
            min_db: -50.0,
            ..cfg
        };
        let false_hits = detect(&room, loud_min)
            .iter()
            .filter(|o| o.at > SR as u64)
            .count();
        assert_eq!(false_hits, 0);
    }

    #[test]
    fn onset_reports_the_peak_level() {
        let cfg = OnsetConfig {
            min_db: -45.0,
            ..Default::default()
        };
        let x = signal(SR as usize * 2, -70.0, &[(SR as usize, "snare", -12.0)], 1);
        let o = detect(&x, cfg);
        assert_eq!(o.len(), 1);
        assert!((-24.0..=-6.0).contains(&o[0].peak_db), "{}", o[0].peak_db);
    }

    #[test]
    fn onset_suggests_band_and_minimum_level() {
        // octave bands 63 … 16k: room noise loud in the lows, hits strong at 1–4 kHz
        let noise = vec![
            -40.0, -45.0, -55.0, -62.0, -66.0, -68.0, -70.0, -72.0, -75.0,
        ];
        let hit = |d: f32| {
            vec![
                -38.0,
                -40.0,
                -36.0,
                -30.0,
                -20.0 + d,
                -16.0 + d,
                -18.0 + d,
                -34.0,
                -50.0,
            ]
        };
        let s = suggest(&noise, &[hit(0.0), hit(-4.0), hit(-2.0)]).unwrap();
        assert!((700.0..=710.0).contains(&s.low_hz), "{s:?}");
        assert!((5600.0..=5700.0).contains(&s.high_hz), "{s:?}");
        // weakest hit in band −20 dB, loudest noise −66 dB: 40 % of 46 dB above the noise
        assert!((s.min_db - (-66.0 + 18.4)).abs() < 0.2, "{s:?}");
        assert!(s.margin_db > 40.0);
        assert!(suggest(&noise, &[]).is_none());
        assert!(s.usable);
        // hits that barely clear the noise: flagged, and the level never sits below the noise
        let weak = suggest(
            &noise,
            &[vec![
                -38.0, -43.0, -53.0, -60.0, -63.0, -65.0, -67.0, -70.0, -73.0,
            ]],
        )
        .unwrap();
        assert!(!weak.usable, "{weak:?}");
        assert!(weak.min_db > -66.0, "{weak:?}");
    }

    /// Calibration in a noisy room (building work, hum): loud rumble in the low bands must
    /// not hide muted strums whose energy is at 1–5 kHz. Noise is measured as calibration
    /// does (90th percentile of each band), then every hit must be found once.
    #[test]
    fn onset_calibration_finds_hits_over_low_rumble() {
        let sr = SR as f32;
        let len = SR as usize * 8;
        let mut r = Lcg(11);
        // rumble: 50 Hz + 110 Hz at −38 dBFS with slow wobble, plus white noise at −62 dBFS
        let room: Vec<f32> = (0..len)
            .map(|i| {
                let t = i as f32 / sr;
                let wob = 1.0 + 0.3 * (2.0 * PI * 0.7 * t).sin();
                amp(-38.0)
                    * wob
                    * (0.7 * (2.0 * PI * 50.0 * t).sin() + 0.5 * (2.0 * PI * 110.0 * t).sin())
                    + amp(-62.0) * r.next() * 1.7
            })
            .collect();
        // 2 s of room only, then 12 strums 0.4 s apart, soft ones well below the rumble peak
        let hits: Vec<(usize, &str, f32)> = (0..12)
            .map(|k| {
                (
                    2 * SR as usize + k * (0.4 * sr) as usize,
                    "chuck",
                    if k % 3 == 0 { -36.0 } else { -46.0 },
                )
            })
            .collect();
        let strums = signal(len, -200.0, &hits, 5);
        let x: Vec<f32> = room.iter().zip(&strums).map(|(a, b)| a + b).collect();

        let mut meter = BandMeter::new(SR);
        let mut levels: Vec<Vec<f32>> = Vec::new();
        for (i, v) in x[..2 * SR as usize].iter().enumerate() {
            meter.push(*v);
            if i % (SR as usize / 100) == 0 && i > SR as usize / 2 {
                levels.push(meter.levels_db());
            }
        }
        let noise: Vec<f32> = (0..meter.len())
            .map(|b| {
                let mut v: Vec<f32> = levels.iter().map(|l| l[b]).collect();
                v.sort_by(|a, c| a.total_cmp(c));
                v[v.len() * 9 / 10]
            })
            .collect();

        let mut finder = HitFinder::new(SR, meter.len(), &noise);
        let mut found = Vec::new();
        for (i, v) in x.iter().enumerate().skip(2 * SR as usize) {
            meter.push(*v);
            if finder.push(meter.envelopes()) {
                found.push(i);
            }
        }
        assert_eq!(found.len(), hits.len(), "found at {found:?}");
        for (h, f) in hits.iter().zip(&found) {
            let ms = (*f as f32 - h.0 as f32) / sr * 1000.0;
            assert!(
                (0.0..=10.0).contains(&ms),
                "hit at {} found {ms:.1} ms off",
                h.0
            );
        }
    }
}
