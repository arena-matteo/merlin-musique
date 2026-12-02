//! Scoring of a user answer against an item's key. Timing windows follow SPEC §6.3;
//! S6 adds calibrated latency per tap source, S8 the ear-specific feedback.

use super::content::Exercise;
use super::{Answer, GenError, Item, UserAnswer, gen_err};
use crate::theory::{Degree, Note, PitchClass};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    pub correct: bool,
    /// 0…1 (partial credit for notes, slots and taps).
    pub accuracy: f64,
    pub expected: Answer,
    /// Feedback codes (content/feedback/feedback.json) with their placeholders.
    pub feedback: Vec<Feedback>,
    pub details: Value,
    /// Timing grade of tap items: "perfect" | "good" | "ok" (all hits within that window).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timing: Option<String>,
    /// a practice answer with help 2–3 (addendum l): feedback only, it does not count
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub practice: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Feedback {
    pub code: String,
    pub params: serde_json::Map<String, Value>,
}

impl Feedback {
    fn new(code: &str) -> Self {
        Self {
            code: code.into(),
            params: Default::default(),
        }
    }
}

/// Pulses per bar of an item (`barPulses`), default 4/4.
fn bar_pulses_of(m: &super::Material) -> Vec<u32> {
    m.extra
        .get("barPulses")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}

/// Groups of 8ths of an x/8 meter ("5/8" 3+2 → [3, 2]); None for other meters.
fn eighth_groups(m: &super::Material) -> Option<Vec<u32>> {
    let sig = m.extra.get("meterSignature").and_then(|v| v.as_str())?;
    if !sig.ends_with("/8") || sig.contains('|') {
        return None;
    }
    let g: Vec<u32> = m
        .extra
        .get("meterGrouping")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    Some(g)
}

/// Names of the 8ths of an x/8 bar when each group is a beat (owner addendum g):
/// a group of 2 is "N &", a group of 3 "N & N+1", the next group goes on counting.
/// Returns (number, on "&") per 8th.
pub fn eighth_names(groups: &[u32], pulses: u32) -> Vec<(u32, bool)> {
    let groups: Vec<u32> = if groups.iter().sum::<u32>() == pulses && !groups.is_empty() {
        groups.to_vec()
    } else {
        vec![pulses]
    };
    let mut out = Vec::new();
    let mut k = 1;
    for g in groups {
        for i in 0..g {
            out.push((k + i / 2, i % 2 == 1));
        }
        k += g.div_ceil(2);
    }
    out
}

/// Counting name of a time in an x/8 meter: 8ths "1", "1 &"; 16ths "1 e", "1 a".
fn slot_name_eighths(ms: f64, eighth_ms: f64, bar_pulses: &[u32], groups: &[u32]) -> String {
    let q = ((ms / eighth_ms).max(0.0) * 2.0).round() / 2.0;
    let (mut e, half) = (q.floor() as u32, q - q.floor() > 0.25);
    let fallback = groups.iter().sum::<u32>().max(1);
    let mut n = fallback;
    for &p in bar_pulses.iter().chain(std::iter::repeat(&fallback)) {
        n = p.max(1);
        if e < n {
            break;
        }
        e -= n;
    }
    let (num, and) = eighth_names(groups, n)[e as usize];
    match (and, half) {
        (false, false) => num.to_string(),
        (false, true) => format!("{num} e"),
        (true, false) => format!("{num} &"),
        (true, true) => format!("{num} a"),
    }
}

/// Counting name of a tap time for an item: x/8 meters by groups, others by beats.
fn slot_name_of(ms: f64, beat_ms: f64, m: &super::Material) -> String {
    let pulses = bar_pulses_of(m);
    match eighth_groups(m) {
        Some(g) => slot_name_eighths(ms, beat_ms, &pulses, &g),
        None => slot_name(ms, beat_ms, &pulses),
    }
}

/// Counting name of a time: beat in its bar plus "e", "&", "a" for 16ths
/// ("1", "2 e", "3 &", "4 a"); other subdivisions round to the nearest of those.
pub fn slot_name(ms: f64, beat_ms: f64, bar_pulses: &[u32]) -> String {
    let beats = (ms / beat_ms).max(0.0);
    let q = (beats * 4.0).round() / 4.0;
    let (mut beat, frac) = (q.floor(), q - q.floor());
    for &n in bar_pulses.iter().chain(std::iter::repeat(&4)) {
        if beat < n as f64 || n == 0 {
            break;
        }
        beat -= n as f64;
    }
    let n = beat as u32 + 1;
    match (frac * 4.0).round() as u32 {
        1 => format!("{n} e"),
        2 => format!("{n} &"),
        3 => format!("{n} a"),
        _ => n.to_string(),
    }
}

/// SPEC §6.3 windows in ms for a beat of `beat_ms` (a 16th is beat/4).
pub fn windows(beat_ms: f64) -> (f64, f64, f64) {
    let s16 = beat_ms / 4.0;
    (
        20f64.min(0.10 * s16),
        45f64.min(0.22 * s16),
        70f64.min(0.33 * s16),
    )
}

fn same_degree(a: &str, b: &str) -> bool {
    match (Degree::parse(a), Degree::parse(b)) {
        // 8 = 1 an octave up: compare within the octave
        (Ok(x), Ok(y)) => {
            x.interval().semitones.rem_euclid(12) == y.interval().semitones.rem_euclid(12)
        }
        _ => a == b,
    }
}

/// Note names: with an octave → same MIDI note when `strict`, else same pitch class.
fn same_note(expected: &str, given: &str, strict: bool) -> (bool, bool) {
    let pc_of = |s: &str| {
        Note::parse(s)
            .map(|n| (n.pc, Some(n.midi())))
            .or_else(|_| PitchClass::parse(s).map(|p| (p, None)))
    };
    match (pc_of(expected), pc_of(given)) {
        (Ok((pe, me)), Ok((pg, mg))) => {
            let sound = if strict {
                me.is_some() && me == mg
            } else {
                pe.pc() == pg.pc()
            };
            // second flag: right sound but another spelling (e.g. D# for Eb)
            (sound, sound && pe != pg)
        }
        _ => (expected == given, false),
    }
}

/// One expected answer token against a given one: degrees by sound within the octave,
/// note names by pitch class (or MIDI note when `strict`). Second flag: right sound,
/// other spelling.
pub fn same_answer(expected: &str, given: &str, strict: bool) -> (bool, bool) {
    if Degree::parse(expected).is_ok() {
        (same_degree(expected, given), false)
    } else {
        same_note(expected, given, strict)
    }
}

/// What scoring needs from the settings: calibrated latencies and feel offsets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScoreContext {
    /// keyboard / mouse / touch taps (webview)
    pub tap_latency_ms: f64,
    /// MIDI note-on taps (timestamped in Rust)
    pub midi_latency_ms: f64,
    /// hits picked up by the microphone (S7b), for the selected input device
    pub mic_latency_ms: f64,
    /// laid-back and pushed offsets (D-08): midpoints of the user's ranges
    pub laid_back_ms: f64,
    pub pushed_ms: f64,
}

impl Default for ScoreContext {
    fn default() -> Self {
        Self {
            tap_latency_ms: 0.0,
            midi_latency_ms: 0.0,
            mic_latency_ms: 0.0,
            laid_back_ms: 20.0,
            pushed_ms: -17.5,
        }
    }
}

impl ScoreContext {
    pub fn from_settings(s: &crate::storage::Settings) -> Self {
        let mid = |r: crate::storage::MsRange| ((r.min + r.max) / 2.0) as f64;
        Self {
            tap_latency_ms: s.audio.input_latency_ms as f64,
            midi_latency_ms: s.midi.latency_ms as f64,
            mic_latency_ms: s.mic.profile(s.audio.input_device.as_deref()).latency_ms as f64,
            laid_back_ms: mid(s.feel.laid_back_ms),
            pushed_ms: mid(s.feel.pushed_ms),
        }
    }

    pub fn latency_ms(&self, source: Option<&str>) -> f64 {
        match source {
            Some("midi") => self.midi_latency_ms,
            Some("mic") => self.mic_latency_ms,
            _ => self.tap_latency_ms,
        }
    }

    pub fn feel_offset_ms(&self, feel: Option<&str>) -> f64 {
        match feel {
            Some("laidback") => self.laid_back_ms,
            Some("pushed") => self.pushed_ms,
            _ => 0.0,
        }
    }
}

pub fn score(
    item: &Item,
    ex: &Exercise,
    answer: &UserAnswer,
    ctx: &ScoreContext,
) -> Result<Score, GenError> {
    let pass = ex.pass.as_ref();
    let wrong_feedback = || {
        ex.feedback
            .iter()
            .take(1)
            .map(|c| Feedback::new(c))
            .collect::<Vec<_>>()
    };
    let expected = item.answer.clone();
    let mut details = json!({});
    let mut timing = None;
    let (correct, accuracy, mut feedback) = match (&item.answer, answer) {
        (Answer::None, UserAnswer::Done) => (true, 1.0, vec![]),
        (Answer::Rules { checks }, UserAnswer::Done) => {
            // the rule checker comes with the Phase 4 notebook (C-53)
            details = json!({"checked": false, "checks": checks});
            (true, 1.0, vec![])
        }
        (Answer::Choice { id }, UserAnswer::Choice { id: given }) => {
            let ok = id == given;
            (ok, if ok { 1.0 } else { 0.0 }, vec![])
        }
        (
            Answer::Notes {
                notes,
                strict_octave,
            },
            UserAnswer::Notes { notes: given },
        ) => {
            let mut right = 0usize;
            let mut respelled = Vec::new();
            for (i, e) in notes.iter().enumerate() {
                let Some(g) = given.get(i) else { break };
                let (ok, other_spelling) = same_answer(e, g, *strict_octave);
                if ok {
                    right += 1;
                }
                if other_spelling {
                    respelled.push(json!({"index": i, "expected": e, "given": g}));
                }
            }
            let total = notes.len().max(given.len()).max(1);
            let acc = right as f64 / total as f64;
            let fb = respelled
                .first()
                .map(|r| {
                    let mut f = Feedback::new("ear.spelling");
                    f.params.insert("expected".into(), r["expected"].clone());
                    vec![f]
                })
                .unwrap_or_default();
            details = json!({"right": right, "total": notes.len(), "respelled": respelled});
            (right == notes.len() && given.len() == notes.len(), acc, fb)
        }
        (Answer::Slots { slots }, UserAnswer::Slots { slots: given }) => {
            let hits = given.iter().filter(|s| slots.contains(s)).count();
            let extra = given.len() - hits;
            let missed = slots.len() - hits;
            let acc = hits as f64 / (slots.len() + extra).max(1) as f64;
            details = json!({"hits": hits, "missed": missed, "extra": extra});
            (missed == 0 && extra == 0, acc, vec![])
        }
        (
            Answer::Taps {
                onsets_ms,
                beat_ms,
                feel_shift,
                muted_ms,
            },
            UserAnswer::Taps { times_ms, source },
        ) => {
            let (perfect, good, ok) = windows(*beat_ms);
            let limit = match pass.and_then(|p| p.timing_window.as_deref()) {
                Some("perfect") => perfect,
                Some("good") => good,
                _ => ok,
            };
            // `tapWindowMs` (find the one): the item widens the window to what it tests
            let tap_window = item
                .material
                .extra
                .get("tapWindowMs")
                .and_then(|v| v.as_f64());
            let limit = tap_window.map_or(limit, |w| w.max(limit));
            // calibrated latency of the tap source (SPEC §6.3)
            let latency = ctx.latency_ms(source.as_deref());
            // `scoreFromMs` (find the one): taps before it are practice, not extra taps
            let from = item
                .material
                .extra
                .get("scoreFromMs")
                .and_then(|v| v.as_f64())
                .unwrap_or(f64::NEG_INFINITY);
            let taps: Vec<f64> = times_ms
                .iter()
                .map(|t| t - latency)
                .filter(|t| *t >= from)
                .collect();
            // laid-back / pushed: backbeat targets move by the user's feel offset (D-08)
            let shift = ctx.feel_offset_ms(item.material.feel.as_deref());
            let mut used = vec![false; taps.len()];
            let mut offsets = Vec::new();
            let mut in_muted = Vec::new();
            let mut hits = 0usize;
            for (k, &onset) in onsets_ms.iter().enumerate() {
                let t = onset
                    + if feel_shift.get(k).copied().unwrap_or(false) {
                        shift
                    } else {
                        0.0
                    };
                let best = taps
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !used[*i])
                    .map(|(i, x)| (i, x - t))
                    .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
                match best {
                    Some((i, d)) if d.abs() <= limit => {
                        used[i] = true;
                        hits += 1;
                        offsets.push(Some((d * 10.0).round() / 10.0));
                        if muted_ms.iter().any(|(a, b)| onset >= *a && onset < *b) {
                            in_muted.push(d);
                        }
                    }
                    _ => offsets.push(None),
                }
            }
            let extra = used.iter().filter(|u| !**u).count();
            let acc = hits as f64 / (onsets_ms.len() + extra).max(1) as f64;
            let measured: Vec<f64> = offsets.iter().flatten().copied().collect();
            let mean_sd = |v: &[f64]| {
                if v.is_empty() {
                    return (0.0, 0.0);
                }
                let m = v.iter().sum::<f64>() / v.len() as f64;
                let var = v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64;
                (m, var.sqrt())
            };
            let (mean, sd) = mean_sd(&measured);
            // hold time / muted bars: drift and steadiness are judged where the music stops
            let (drift, steady) = if muted_ms.is_empty() {
                (mean, sd)
            } else {
                mean_sd(&in_muted)
            };
            let mut fb = Vec::new();
            let mut ms = |code: &str, v: f64| {
                let mut f = Feedback::new(code);
                f.params.insert("ms".into(), json!(v.abs().round()));
                fb.push(f);
            };
            let max_mean = pass.and_then(|p| p.max_mean_offset_ms);
            let max_sd = pass.and_then(|p| p.max_sd_ms);
            let drift_ok = max_mean.is_none_or(|m| drift.abs() <= m);
            let steady_ok = max_sd.is_none_or(|m| steady <= m);
            if !muted_ms.is_empty() && !drift_ok {
                ms("rhythm.drift", drift);
            } else if measured.len() >= 4 && mean.abs() > 15.0 {
                ms(
                    if mean < 0.0 {
                        "rhythm.rushing"
                    } else {
                        "rhythm.dragging"
                    },
                    mean,
                );
            }
            if !steady_ok {
                ms("rhythm.unsteady", steady);
            }
            // where: the first extra tap, else the first missed note ("2 e", "3 &")
            if tap_window.is_some() {
                // find the one: the one comes first; how far the first wrong tap was from its nearest one, else a missed one
                if let Some(i) = used.iter().position(|u| !*u) {
                    let d = onsets_ms
                        .iter()
                        .map(|o| o - taps[i])
                        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                        .unwrap_or(0.0);
                    let mut f = Feedback::new("rhythm.one_wrong");
                    f.params.insert("ms".into(), json!(d.abs().round()));
                    fb.insert(0, f);
                } else if hits < onsets_ms.len() {
                    fb.insert(0, Feedback::new("rhythm.missed_one"));
                }
            }
            if fb.is_empty() {
                if let Some(i) = used.iter().position(|u| !*u) {
                    let mut f = Feedback::new("rhythm.extra_tap");
                    f.params.insert(
                        "slot".into(),
                        json!(slot_name_of(taps[i], *beat_ms, &item.material)),
                    );
                    fb.push(f);
                } else if let Some(k) = offsets.iter().position(Option::is_none) {
                    let mut f = Feedback::new("rhythm.missed_note");
                    f.params.insert(
                        "slot".into(),
                        json!(slot_name_of(onsets_ms[k], *beat_ms, &item.material)),
                    );
                    fb.push(f);
                }
            }
            let worst = measured.iter().fold(0.0f64, |m, d| m.max(d.abs()));
            if !measured.is_empty() {
                timing = Some(
                    if worst <= perfect {
                        "perfect"
                    } else if worst <= good {
                        "good"
                    } else {
                        "ok"
                    }
                    .to_string(),
                );
            }
            details = json!({"offsetsMs": offsets, "meanMs": (mean * 10.0).round() / 10.0,
                             "sdMs": (sd * 10.0).round() / 10.0,
                             "driftMs": (drift * 10.0).round() / 10.0, "steadyMs": (steady * 10.0).round() / 10.0,
                             "hits": hits, "extra": extra, "windowMs": limit,
                             "windowsMs": [perfect, good, ok],
                             "latencyMs": latency, "feelShiftMs": shift});
            let min = pass.map_or(0.8, |p| p.min_accuracy);
            (acc >= min && drift_ok && steady_ok, acc, fb)
        }
        (Answer::Number { value, tolerance }, UserAnswer::Number { value: given }) => {
            let ok = (value - given).abs() <= *tolerance;
            details = json!({"diff": given - value});
            (ok, if ok { 1.0 } else { 0.0 }, vec![])
        }
        (
            Answer::Pitch { midi, max_cents },
            UserAnswer::Pitch {
                freqs,
                held_seconds,
            },
        ) => {
            let a4 = item
                .material
                .extra
                .get("a4")
                .and_then(Value::as_f64)
                .unwrap_or(440.0);
            let need = pass
                .and_then(|p| p.hold_seconds)
                .or_else(|| {
                    item.material
                        .extra
                        .get("holdSeconds")
                        .and_then(Value::as_f64)
                })
                .unwrap_or(1.0);
            // singing (D-06): every voice sings in its own octave
            let any_octave = item
                .material
                .extra
                .get("anyOctave")
                .and_then(Value::as_bool)
                == Some(true);
            let cents: Vec<f64> = midi
                .iter()
                .zip(freqs)
                .map(|(m, f)| {
                    let target = a4 * 2f64.powf((*m as f64 - 69.0) / 12.0);
                    let mut c = 1200.0 * (f / target).log2();
                    if any_octave {
                        c = (c + 600.0).rem_euclid(1200.0) - 600.0;
                    }
                    (c * 10.0).round() / 10.0
                })
                .collect();
            let in_tune = cents.iter().filter(|c| c.abs() <= *max_cents).count();
            let ok = freqs.len() == midi.len() && in_tune == midi.len() && *held_seconds >= need;
            details = json!({"cents": cents, "heldSeconds": held_seconds});
            let mut fb = Vec::new();
            let singing = item.material.extra.get("singing").and_then(Value::as_bool) == Some(true);
            if let Some(c) = cents.iter().find(|c| c.abs() > *max_cents) {
                let mut f = Feedback::new(match (singing, *c > 0.0) {
                    (true, true) => "sing.too_sharp",
                    (true, false) => "sing.too_flat",
                    (false, true) => "tuner.too_sharp",
                    (false, false) => "tuner.too_flat",
                });
                f.params.insert("cents".into(), json!(c.abs().round()));
                fb.push(f);
            } else if singing && *held_seconds < need {
                let mut f = Feedback::new("sing.not_held");
                f.params.insert("seconds".into(), json!(need));
                fb.push(f);
            }
            (ok, in_tune as f64 / midi.len().max(1) as f64, fb)
        }
        (
            Answer::Positions { midi, frets },
            UserAnswer::Position {
                midi: m,
                string,
                fret,
            },
        ) => {
            let ok = match (m, string, fret) {
                (Some(k), _, _) => k == midi,
                (None, Some(s), Some(f)) => frets.contains(&(*s, *f)),
                _ => false,
            };
            (ok, if ok { 1.0 } else { 0.0 }, vec![])
        }
        (exp, given) => return gen_err(format!("answer {given:?} does not fit item key {exp:?}")),
    };
    if !correct {
        // S8: the ear feedback names the confusion; then the generic exercise codes
        let mut ear = super::ear::feedback(item, answer);
        if !ear.is_empty() {
            ear.append(&mut feedback);
            feedback = ear;
        }
    }
    if !correct && feedback.is_empty() {
        feedback = wrong_feedback();
    }
    Ok(Score {
        correct,
        accuracy: (accuracy * 1000.0).round() / 1000.0,
        expected,
        feedback,
        details,
        timing,
        practice: false,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn rhythm_slot_names_count_beats_and_sixteenths() {
        use super::slot_name;
        // 500 ms beats, 4/4
        assert_eq!(slot_name(0.0, 500.0, &[4, 4]), "1");
        assert_eq!(slot_name(625.0, 500.0, &[4, 4]), "2 e");
        assert_eq!(slot_name(1250.0, 500.0, &[4, 4]), "3 &");
        assert_eq!(slot_name(1875.0, 500.0, &[4, 4]), "4 a");
        // bar 2 starts again from 1; 7/8 bars of 7 pulses
        assert_eq!(slot_name(2000.0, 500.0, &[4, 4]), "1");
        assert_eq!(slot_name(3500.0, 500.0, &[7, 7]), "1");
        assert_eq!(slot_name(3000.0, 500.0, &[7, 7]), "7");
        // x/8 (owner addendum g): each group is a beat; "&" is always an 8th, "e"/"a" 16ths
        assert_eq!(
            eighth_names(&[3, 2], 5),
            vec![(1, false), (1, true), (2, false), (3, false), (3, true)]
        );
        let g = [2, 2, 3];
        assert_eq!(slot_name_eighths(0.0, 250.0, &[7], &g), "1");
        assert_eq!(slot_name_eighths(125.0, 250.0, &[7], &g), "1 e");
        assert_eq!(slot_name_eighths(375.0, 250.0, &[7], &g), "1 a");
        assert_eq!(slot_name_eighths(500.0, 250.0, &[7], &g), "2");
        assert_eq!(slot_name_eighths(1500.0, 250.0, &[7], &g), "4");
        assert_eq!(slot_name_eighths(1625.0, 250.0, &[7], &g), "4 e");
        assert_eq!(slot_name_eighths(1750.0, 250.0, &[7, 7], &g), "1");
        // a triplet rounds to the nearest 16th
        assert_eq!(slot_name(500.0 / 3.0, 500.0, &[]), "1 e");
    }

    use super::*;

    #[test]
    fn timing_windows_follow_spec() {
        // 120 BPM: beat 500 ms, 16th 125 ms → 12.5 / 27.5 / 41.25 ms
        let (p, g, o) = windows(500.0);
        assert!((p - 12.5).abs() < 1e-9 && (g - 27.5).abs() < 1e-9 && (o - 41.25).abs() < 1e-9);
        // 60 BPM: 16th 250 ms → capped at 20 / 45 / 70
        assert_eq!(windows(1000.0), (20.0, 45.0, 70.0));
    }

    #[test]
    fn notes_accept_enharmonics_but_report_the_spelling() {
        assert_eq!(same_note("Eb", "D#", false), (true, true));
        assert_eq!(same_note("Eb", "Eb", false), (true, false));
        assert_eq!(same_note("Eb3", "Eb4", true), (false, false));
        assert_eq!(same_note("Eb3", "Eb4", false), (true, false));
        assert!(same_degree("8", "1") && same_degree("b3", "#2") && !same_degree("3", "b3"));
    }
}
