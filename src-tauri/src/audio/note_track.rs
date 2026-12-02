//! Monophonic note tracking (S8, owner addendum h): pitch frames from the microphone
//! (voice or an instrument) → notes for ear answers (`exercises::answer_input`).
//!
//! A note is a pitch in the range of the chosen instrument whose frames stay within
//! ±`max_cents` of their centre for at least `min_ms`, with the centre within
//! ±`max_cents` of a semitone: a vibrato up to ±35 cents is one note, a scoop into the
//! pitch is allowed, a slide is no note. A frame joins the note while it is within half
//! a semitone of the note's median. Short excursions (an octave
//! error, a scrape, a breath) do not split it; a new stable pitch does (legato); a
//! dropout longer than `release_ms` ends it; the same pitch played again is a new note
//! when the level jumps by `reattack_db` after a dip.

use serde::Serialize;

/// MIDI range of an input preset (inclusive).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RangePreset {
    pub low_midi: i32,
    pub high_midi: i32,
}

/// Range presets: voice E2–C6, guitar E2–E6, bass E1–G4 (5-string B0), keys A0–C8.
pub fn range_preset(id: &str) -> Option<RangePreset> {
    let (low_midi, high_midi) = match id {
        "voice" => (40, 84),
        "guitar" => (40, 88),
        "bass" => (23, 67),
        "keys" => (21, 108),
        _ => return None,
    };
    Some(RangePreset {
        low_midi,
        high_midi,
    })
}

pub const RANGE_PRESETS: [&str; 4] = ["voice", "guitar", "bass", "keys"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackConfig {
    pub range: RangePreset,
    /// a frame belongs to a note within this many cents of the note's centre
    pub max_cents: f32,
    /// shortest note (ms)
    pub min_ms: f64,
    /// frames less periodic than this are unvoiced
    pub min_clarity: f32,
    /// a dropout longer than this ends the note (ms)
    pub release_ms: f64,
    /// level jump (dB) over the dip since the attack that starts the same pitch again
    pub reattack_db: f32,
    pub a4: f32,
    /// frames quieter than this (dBFS) are not notes: an instrument through the
    /// microphone reuses its rhythm profile's minimum level (S7b); None = any level
    pub min_db: Option<f32>,
}

impl TrackConfig {
    pub fn new(range: RangePreset) -> Self {
        Self {
            range,
            max_cents: 35.0,
            min_ms: 80.0,
            min_clarity: 0.8,
            release_ms: 40.0,
            reattack_db: 9.0,
            a4: 440.0,
            min_db: None,
        }
    }
}

/// One pitch frame: time (core clock ms), detected frequency, clarity, level (dBFS).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub t_ms: f64,
    pub freq: Option<f32>,
    pub clarity: f32,
    pub level_db: f32,
}

/// A finished note: MIDI number, start and length (ms), mean deviation in cents.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedNote {
    pub midi: i32,
    pub start_ms: f64,
    pub dur_ms: f64,
    pub cents: f32,
}

#[derive(Debug, Clone)]
struct Cand {
    start: f64,
    last_ok: f64,
    /// frame pitches (fractional MIDI) with their times
    pitches: Vec<(f64, f32)>,
    /// lowest level since the attack (for re-attacks)
    valley: f32,
}

impl Cand {
    fn new(t: f64, m: f32, level: f32) -> Self {
        Self {
            start: t,
            last_ok: t,
            pitches: vec![(t, m)],
            valley: level,
        }
    }

    /// Running centre: the median of the frames so far.
    fn centre(&self) -> f32 {
        let mut v: Vec<f32> = self.pitches.iter().map(|p| p.1).collect();
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    }

    fn add(&mut self, t: f64, m: f32, level: f32) {
        self.last_ok = t;
        self.pitches.push((t, m));
        self.valley = self.valley.min(level);
    }
}

pub struct NoteTracker {
    cfg: TrackConfig,
    cur: Option<Cand>,
    /// a different stable pitch taking over (legato), or a glitch
    next: Option<Cand>,
    /// typical frame spacing (ms), added to the last frame's time for the length
    hop: f64,
    last_t: Option<f64>,
}

impl NoteTracker {
    pub fn new(cfg: TrackConfig) -> Self {
        Self {
            cfg,
            cur: None,
            next: None,
            hop: 10.0,
            last_t: None,
        }
    }

    pub fn config(&self) -> TrackConfig {
        self.cfg
    }

    fn midi_of(&self, f: f32) -> f32 {
        69.0 + 12.0 * (f / self.cfg.a4).log2()
    }

    /// The note a candidate makes: its frames within ±max_cents of their median must
    /// last `min_ms` (a scoop or a slide around them is allowed), and the median must
    /// be within ±max_cents of a semitone. It starts at the attack.
    fn close(&self, c: &Cand, until: f64) -> Option<TrackedNote> {
        let tol = self.cfg.max_cents / 100.0;
        let frames: Vec<&(f64, f32)> = c.pitches.iter().filter(|p| p.0 <= until + 1e-9).collect();
        if frames.is_empty() {
            return None;
        }
        let mut v: Vec<f32> = frames.iter().map(|p| p.1).collect();
        v.sort_by(f32::total_cmp);
        // centre: the mean of the frames within half a semitone of the median (a scoop
        // or a glitch does not pull it, a vibrato averages out)
        let median = v[v.len() / 2];
        let near: Vec<f32> = v
            .iter()
            .copied()
            .filter(|m| (m - median).abs() < 0.5)
            .collect();
        let centre = near.iter().sum::<f32>() / near.len() as f32;
        let stable: Vec<f32> = v
            .iter()
            .copied()
            .filter(|m| (m - centre).abs() <= tol + 1e-4)
            .collect();
        let midi = centre.round() as i32;
        if (stable.len() as f64) * self.hop + 1e-9 < self.cfg.min_ms
            || (centre - midi as f32).abs() > tol
        {
            return None;
        }
        let mean = stable.iter().sum::<f32>() / stable.len() as f32;
        let last = frames.last().map(|p| p.0).unwrap_or(c.start);
        Some(TrackedNote {
            midi,
            start_ms: c.start,
            dur_ms: last - c.start + self.hop,
            cents: ((mean - midi as f32) * 1000.0).round() / 10.0,
        })
    }

    /// A frame belongs to the note while it is within half a semitone of its centre.
    fn fits(c: &Cand, m: f32) -> bool {
        (m - c.centre()).abs() < 0.5
    }

    /// Feed one frame; returns a note when one ends.
    pub fn push(&mut self, f: Frame) -> Option<TrackedNote> {
        if let Some(last) = self.last_t {
            let dt = f.t_ms - last;
            if dt > 0.0 && dt < 100.0 {
                self.hop = 0.8 * self.hop + 0.2 * dt;
            }
        }
        self.last_t = Some(f.t_ms);
        let r = self.cfg.range;
        let pitch = f
            .freq
            .filter(|_| f.clarity >= self.cfg.min_clarity)
            .filter(|_| self.cfg.min_db.is_none_or(|m| f.level_db >= m))
            .map(|hz| self.midi_of(hz))
            .filter(|m| {
                let k = m.round() as i32;
                k >= r.low_midi && k <= r.high_midi
            });
        let Some(m) = pitch else {
            // unvoiced: a dropout longer than the release ends the note
            self.next = None;
            let c = self.cur.as_mut()?;
            if f.t_ms - c.last_ok > self.cfg.release_ms {
                let c = self.cur.take()?;
                return self.close(&c, c.last_ok);
            }
            c.valley = c.valley.min(f.level_db);
            return None;
        };
        let Some(mut c) = self.cur.take() else {
            self.cur = Some(Cand::new(f.t_ms, m, f.level_db));
            return None;
        };
        if Self::fits(&c, m) {
            self.next = None;
            // the same note again after a dip: a new attack
            if f.level_db > c.valley + self.cfg.reattack_db && f.t_ms - c.start >= self.cfg.min_ms {
                let out = self.close(&c, c.last_ok);
                self.cur = Some(Cand::new(f.t_ms, m, f.level_db));
                return out;
            }
            c.add(f.t_ms, m, f.level_db);
            self.cur = Some(c);
            return None;
        }
        // another pitch: a glitch, or the next note (legato)
        let mut n = match self.next.take() {
            Some(n) if Self::fits(&n, m) => n,
            _ => Cand::new(f.t_ms, m, f.level_db),
        };
        if n.start != f.t_ms {
            n.add(f.t_ms, m, f.level_db);
        }
        let stable = f.t_ms - n.start + self.hop >= self.cfg.min_ms;
        if stable || f.t_ms - c.last_ok > self.cfg.release_ms {
            // the old note ends where the new one starts
            let out = self.close(&c, (n.start - self.hop).min(c.last_ok));
            self.cur = Some(n);
            return out;
        }
        self.next = Some(n);
        self.cur = Some(c);
        None
    }

    /// End the note in progress (the answer is complete or the input stops).
    pub fn finish(&mut self) -> Option<TrackedNote> {
        self.next = None;
        let c = self.cur.take()?;
        self.close(&c, c.last_ok)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOP: f64 = 10.0;

    fn hz(midi: f32) -> f32 {
        440.0 * 2f32.powf((midi - 69.0) / 12.0)
    }

    /// Frames every 10 ms from `segments`: (ms, Some(midi with cents) or None, level dB).
    fn frames(segments: &[(f64, Option<f32>, f32)]) -> Vec<Frame> {
        let mut t = 0.0;
        let mut out = Vec::new();
        for (ms, m, level) in segments {
            let end = t + ms;
            while t < end - 1e-9 {
                out.push(Frame {
                    t_ms: t,
                    freq: m.map(hz),
                    clarity: if m.is_some() { 0.95 } else { 0.2 },
                    level_db: *level,
                });
                t += HOP;
            }
        }
        out
    }

    fn track(cfg: TrackConfig, fr: &[Frame]) -> Vec<TrackedNote> {
        let mut t = NoteTracker::new(cfg);
        let mut out: Vec<TrackedNote> = fr.iter().filter_map(|f| t.push(*f)).collect();
        out.extend(t.finish());
        out
    }

    fn guitar() -> TrackConfig {
        TrackConfig::new(range_preset("guitar").unwrap())
    }

    #[test]
    fn note_track_segments_held_notes_legato_and_rests() {
        // E2 200 ms · rest · G2 with ±20-cent vibrato 150 ms · legato C3 200 ms ·
        // A2 60 ms (too short) · rest
        let mut seg = vec![(200.0, Some(40.0), -20.0), (100.0, None, -70.0)];
        for k in 0..15 {
            seg.push((
                10.0,
                Some(43.0 + if k % 2 == 0 { 0.2 } else { -0.2 }),
                -22.0,
            ));
        }
        seg.extend([
            (200.0, Some(48.0), -22.0),
            (100.0, None, -70.0),
            (60.0, Some(45.0), -20.0),
            (100.0, None, -70.0),
        ]);
        let notes = track(guitar(), &frames(&seg));
        let midis: Vec<i32> = notes.iter().map(|n| n.midi).collect();
        assert_eq!(midis, [40, 43, 48], "{notes:?}");
        assert!(
            (notes[0].start_ms - 0.0).abs() <= HOP && (notes[0].dur_ms - 200.0).abs() <= 2.0 * HOP
        );
        assert!((notes[1].start_ms - 300.0).abs() <= HOP, "{notes:?}");
        assert!((notes[1].dur_ms - 150.0).abs() <= 2.0 * HOP, "{notes:?}");
        assert!((notes[2].start_ms - 450.0).abs() <= HOP, "{notes:?}");
        assert!(notes[1].cents.abs() < 5.0, "{notes:?}");
    }

    #[test]
    fn note_track_ignores_glitches_out_of_range_and_slides() {
        // an octave error for 2 frames inside a note does not split it
        let seg = [
            (100.0, Some(52.0), -20.0),
            (20.0, Some(64.0), -20.0),
            (100.0, Some(52.0), -20.0),
        ];
        let notes = track(guitar(), &frames(&seg));
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!((notes[0].dur_ms - 220.0).abs() <= 2.0 * HOP);
        // a sung note that scoops up into the pitch is one note, starting at the scoop
        let seg = [
            (10.0, Some(47.4), -24.0),
            (10.0, Some(47.6), -22.0),
            (10.0, Some(47.8), -21.0),
            (150.0, Some(48.05), -20.0),
        ];
        let voice = TrackConfig::new(range_preset("voice").unwrap());
        let notes = track(voice, &frames(&seg));
        assert_eq!(
            notes.iter().map(|n| n.midi).collect::<Vec<_>>(),
            [48],
            "{notes:?}"
        );
        assert_eq!(notes[0].start_ms, 0.0);
        assert!((2.0..=6.0).contains(&notes[0].cents), "{notes:?}");
        // a bass note below the voice range is not a sung note
        let voice = TrackConfig::new(range_preset("voice").unwrap());
        assert!(track(voice, &frames(&[(300.0, Some(33.0), -20.0)])).is_empty());
        // a slide over a whole tone in 170 ms never holds ±35 cents for 80 ms
        let glide: Vec<(f64, Option<f32>, f32)> = (0..17)
            .map(|k| (10.0, Some(50.0 + k as f32 * 0.12), -20.0))
            .collect();
        assert!(track(guitar(), &frames(&glide)).is_empty());
        // below the instrument's minimum level: not a note
        let mut quiet = guitar();
        quiet.min_db = Some(-30.0);
        assert!(track(quiet, &frames(&[(300.0, Some(52.0), -40.0)])).is_empty());
        assert_eq!(
            track(quiet, &frames(&[(300.0, Some(52.0), -20.0)])).len(),
            1
        );
        // unclear frames (breath, noise) are not notes
        let mut fr = frames(&[(300.0, Some(55.0), -30.0)]);
        fr.iter_mut().for_each(|f| f.clarity = 0.5);
        assert!(track(guitar(), &fr).is_empty());
    }

    #[test]
    fn note_track_repeated_note_needs_a_new_attack() {
        // the same pitch twice: a dip of 15 dB then the level comes back
        let seg = [
            (150.0, Some(45.0), -18.0),
            (30.0, Some(45.0), -36.0),
            (150.0, Some(45.0), -18.0),
        ];
        let notes = track(guitar(), &frames(&seg));
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!((notes[1].start_ms - 180.0).abs() <= HOP);
        // a short pitch dropout (< release) at the same level is not a new note
        let seg = [
            (150.0, Some(45.0), -18.0),
            (30.0, None, -19.0),
            (150.0, Some(45.0), -19.0),
        ];
        assert_eq!(track(guitar(), &frames(&seg)).len(), 1);
    }

    #[test]
    fn note_track_presets_cover_the_instruments() {
        for id in RANGE_PRESETS {
            let r = range_preset(id).unwrap();
            assert!(r.low_midi < r.high_midi);
        }
        // bass: low B of a 5-string (B0 = 23) up to G4
        assert_eq!(range_preset("bass").unwrap().low_midi, 23);
        assert!(range_preset("kazoo").is_none());
    }
}
