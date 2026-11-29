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

pub fn score(item: &Item, ex: &Exercise, answer: &UserAnswer) -> Result<Score, GenError> {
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
                let (ok, other_spelling) = if Degree::parse(e).is_ok() {
                    (same_degree(e, g), false)
                } else {
                    same_note(e, g, *strict_octave)
                };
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
        (Answer::Taps { onsets_ms, beat_ms }, UserAnswer::Taps { times_ms }) => {
            let (perfect, good, ok) = windows(*beat_ms);
            let limit = match pass.and_then(|p| p.timing_window.as_deref()) {
                Some("perfect") => perfect,
                Some("good") => good,
                _ => ok,
            };
            let mut used = vec![false; times_ms.len()];
            let mut offsets = Vec::new();
            let mut hits = 0usize;
            for &t in onsets_ms {
                let best = times_ms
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
                    }
                    _ => offsets.push(None),
                }
            }
            let extra = used.iter().filter(|u| !**u).count();
            let acc = hits as f64 / (onsets_ms.len() + extra).max(1) as f64;
            let measured: Vec<f64> = offsets.iter().flatten().copied().collect();
            let mean = if measured.is_empty() {
                0.0
            } else {
                measured.iter().sum::<f64>() / measured.len() as f64
            };
            let mut fb = Vec::new();
            if measured.len() >= 4 && mean.abs() > 15.0 {
                let mut f = Feedback::new(if mean < 0.0 {
                    "rhythm.rushing"
                } else {
                    "rhythm.dragging"
                });
                f.params.insert("ms".into(), json!(mean.abs().round()));
                fb.push(f);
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
                             "hits": hits, "extra": extra, "windowMs": limit});
            let min = pass.map_or(0.8, |p| p.min_accuracy);
            (acc >= min, acc, fb)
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
            let need = pass.and_then(|p| p.hold_seconds).unwrap_or(1.0);
            let cents: Vec<f64> = midi
                .iter()
                .zip(freqs)
                .map(|(m, f)| {
                    let target = a4 * 2f64.powf((*m as f64 - 69.0) / 12.0);
                    (1200.0 * (f / target).log2() * 10.0).round() / 10.0
                })
                .collect();
            let in_tune = cents.iter().filter(|c| c.abs() <= *max_cents).count();
            let ok = freqs.len() == midi.len() && in_tune == midi.len() && *held_seconds >= need;
            details = json!({"cents": cents, "heldSeconds": held_seconds});
            let mut fb = Vec::new();
            if let Some(c) = cents.iter().find(|c| c.abs() > *max_cents) {
                let mut f = Feedback::new(if *c > 0.0 {
                    "tuner.too_sharp"
                } else {
                    "tuner.too_flat"
                });
                f.params.insert("cents".into(), json!(c.abs().round()));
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
    })
}

#[cfg(test)]
mod tests {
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
