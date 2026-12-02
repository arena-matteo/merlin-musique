//! Source-independent ear answers (owner addendum h, plan r6 AC14).
//!
//! The learner can answer a melody or harmony item on the on-screen keyboard or
//! fretboard, on a MIDI instrument, by singing, or by playing an instrument into the
//! microphone (a monophonic pitch track segmented into notes, `audio::note_track`).
//! Whatever the source, the UI sends what was played as MIDI notes grouped in answer
//! slots (`UserAnswer::Played`); this module turns them into the answer the item asks
//! for (an interval, a degree, a chord quality, a list of degrees, names or chords)
//! and scores that exactly like a typed answer. Played notes carry no spelling, so a
//! right sound is never marked as a spelling error.
//!
//! Chords from the microphone must be played one note at a time (arpeggio): polyphonic
//! recognition is D-27 (Phase 4).

use super::content::{Data, Exercise};
use super::score::{Score, ScoreContext, score};
use super::{Answer, GenError, Item, Question, UserAnswer, gen_err};
use crate::theory::{Chord, Degree, Note, PitchClass, spell_pc};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// One played note: MIDI number (sounding pitch) and, when known, timing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayedNote {
    pub midi: i32,
    #[serde(default)]
    pub start_ms: f64,
    #[serde(default)]
    pub dur_ms: f64,
}

/// Where the notes came from (logged; scoring does not depend on it).
pub const SOURCES: [&str; 4] = ["screen", "midi", "voice", "instrument"];

/// Notes starting within this window form one chord (MIDI and on-screen input).
pub const CHORD_WINDOW_MS: f64 = 60.0;

/// Group a stream of notes into slots: notes whose starts fall within `window_ms` of
/// the slot's first note make one slot (a chord); later notes start a new slot.
pub fn group_slots(notes: &[PlayedNote], window_ms: f64) -> Vec<Vec<PlayedNote>> {
    let mut sorted = notes.to_vec();
    sorted.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
    let mut out: Vec<Vec<PlayedNote>> = Vec::new();
    for n in sorted {
        match out.last_mut() {
            Some(slot) if n.start_ms - slot[0].start_ms <= window_ms => slot.push(n),
            _ => out.push(vec![n]),
        }
    }
    out
}

fn key_of(item: &Item) -> Result<PitchClass, GenError> {
    let k = item
        .material
        .key
        .as_deref()
        .ok_or_else(|| GenError("item without a key".into()))?;
    Ok(PitchClass::parse(k)?)
}

fn prefer_flats(tonic: PitchClass) -> bool {
    tonic.alter < 0 || tonic.name() == "F"
}

/// Pitch classes of a slot, lowest note first.
fn pcs(slot: &[PlayedNote]) -> (Vec<i32>, Option<i32>) {
    let mut s: Vec<i32> = slot.iter().map(|n| n.midi.rem_euclid(12)).collect();
    s.sort_unstable();
    s.dedup();
    let bass = slot.iter().map(|n| n.midi).min().map(|m| m.rem_euclid(12));
    (s, bass)
}

/// Chords (root, quality) whose tones match the played pitch classes: all tones, or
/// all but the 5th and/or the root (common on keys and guitar). Readings on
/// `prefer_root` (the item's chord root) come first — a rootless Cm7b5 (Eb Gb Bb) is
/// also an Eb minor triad — then exact matches before incomplete ones.
pub fn recognise(data: &Data, played: &[i32], prefer_root: Option<i32>) -> Vec<(i32, String)> {
    let mut found: Vec<(bool, u8, i32, String)> = Vec::new();
    for (qid, q) in &data.qualities {
        let ivs: Vec<i32> = q
            .intervals
            .iter()
            .filter_map(|i| data.intervals.get(i).map(|d| d.semitones.rem_euclid(12)))
            .collect();
        // the 9th may go too when an 11th or 13th is on top (quartal m11, guitar 13)
        let upper = q
            .intervals
            .iter()
            .any(|i| data.intervals.get(i).is_some_and(|d| d.number >= 11));
        let omittable = |i: i32| i == 0 || i == 7 || (upper && i == 2);
        for root in 0..12 {
            let tones: Vec<i32> = ivs.iter().map(|i| (root + i).rem_euclid(12)).collect();
            if played.iter().any(|p| !tones.contains(p)) {
                continue;
            }
            let missing: Vec<i32> = ivs
                .iter()
                .filter(|i| !played.contains(&(root + **i).rem_euclid(12)))
                .copied()
                .collect();
            // only the root, the perfect 5th (and the 9th under an 11th/13th) may be left out
            if missing.iter().any(|i| !omittable(*i)) {
                continue;
            }
            found.push((
                prefer_root != Some(root),
                missing.len() as u8,
                root,
                qid.clone(),
            ));
        }
    }
    found.sort();
    found.into_iter().map(|(_, _, r, q)| (r, q)).collect()
}

/// The interval id (pitch.json `intervals`) for `semis`, preferring the item's options.
fn interval_id(data: &Data, item: &Item, semis: i32) -> String {
    let options: Vec<String> = match &item.question {
        Question::Choice { options } => options.iter().map(|o| o.id.clone()).collect(),
        _ => Vec::new(),
    };
    let fits = |id: &String| data.intervals.get(id).is_some_and(|d| d.semitones == semis);
    if let Some(id) = options.iter().find(|id| fits(id)) {
        return id.clone();
    }
    // a compound interval the item does not offer still has a name
    data.intervals
        .iter()
        .find(|(_, d)| d.semitones == semis)
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| format!("{semis}st"))
}

/// The option ids of a choice item.
fn option_ids(item: &Item) -> Vec<String> {
    match &item.question {
        Question::Choice { options } => options.iter().map(|o| o.id.clone()).collect(),
        _ => Vec::new(),
    }
}

fn first_slot(slots: &[Vec<PlayedNote>]) -> Result<&Vec<PlayedNote>, GenError> {
    slots
        .iter()
        .find(|s| !s.is_empty())
        .ok_or_else(|| GenError("nothing was played".into()))
}

/// Turn played notes into the answer the item asks for.
pub fn interpret(
    item: &Item,
    data: &Data,
    slots: &[Vec<PlayedNote>],
) -> Result<UserAnswer, GenError> {
    interpret_with(item, data, slots, &[])
}

/// As `interpret`, with typed tokens for some slots of a notes item (the learner
/// mixed the palette or a chord name with playing).
pub fn interpret_with(
    item: &Item,
    data: &Data,
    slots: &[Vec<PlayedNote>],
    tokens: &[Option<String>],
) -> Result<UserAnswer, GenError> {
    match &item.answer {
        Answer::Choice { id: expected } => choice(item, data, slots, expected),
        Answer::Notes {
            notes,
            strict_octave,
        } => {
            let input = match &item.question {
                Question::Notes { input, .. } => input.clone(),
                _ => "names".into(),
            };
            let mut out = Vec::new();
            let n = slots.len().max(tokens.len());
            let empty = Vec::new();
            for i in 0..n {
                if let Some(Some(t)) = tokens.get(i) {
                    out.push(t.clone());
                    continue;
                }
                let slot = slots.get(i).unwrap_or(&empty);
                let exp = notes.get(i).map(String::as_str);
                out.push(match input.as_str() {
                    "numerals" | "symbols" => chord_token(item, data, slot, i, exp)?,
                    _ => note_token(item, slot, exp, &input, *strict_octave)?,
                });
            }
            Ok(UserAnswer::Notes { notes: out })
        }
        Answer::Positions { .. } => {
            let n = first_slot(slots)?[0];
            Ok(UserAnswer::Position {
                midi: Some(n.midi),
                string: None,
                fret: None,
            })
        }
        Answer::Pitch { .. } => {
            let notes: Vec<&PlayedNote> = slots.iter().flatten().collect();
            Ok(UserAnswer::Pitch {
                freqs: notes
                    .iter()
                    .map(|n| 440.0 * 2f64.powf((n.midi as f64 - 69.0) / 12.0))
                    .collect(),
                held_seconds: notes
                    .iter()
                    .map(|n| n.dur_ms / 1000.0)
                    .fold(f64::INFINITY, f64::min)
                    .min(60.0),
            })
        }
        other => gen_err(format!(
            "{} items cannot be answered by playing ({other:?})",
            item.kind
        )),
    }
}

fn choice(
    item: &Item,
    data: &Data,
    slots: &[Vec<PlayedNote>],
    expected: &str,
) -> Result<UserAnswer, GenError> {
    let slot = first_slot(slots)?;
    let id = match item.kind.as_str() {
        "interval_identify" => {
            // the first two notes in time (a harmonic dyad: low and high)
            let mut s = slot.clone();
            s.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms).then(a.midi.cmp(&b.midi)));
            let Some(a) = s.first() else {
                return gen_err("nothing was played");
            };
            // the first other note; the same note twice is a unison
            let b = s
                .iter()
                .find(|n| n.midi != a.midi)
                .or(s.get(1))
                .unwrap_or(a);
            interval_id(data, item, (b.midi - a.midi).abs())
        }
        "scale_degree_identify" => {
            let tonic = key_of(item)?;
            let semis = (slot[0].midi - tonic.pc()).rem_euclid(12);
            let options = option_ids(item);
            let same = |d: &String| {
                Degree::parse(d).is_ok_and(|d| d.interval().semitones.rem_euclid(12) == semis)
            };
            options
                .iter()
                .find(|d| same(d))
                .cloned()
                .unwrap_or_else(|| {
                    Degree::of(spell_pc(slot[0].midi, prefer_flats(tonic)), tonic).name()
                })
        }
        "chord_quality_identify" | "chord_extension_identify" | "chord_inversion_identify" => {
            let (played, bass) = pcs(slot);
            let root = item
                .material
                .chords
                .first()
                .and_then(|c| PitchClass::parse(&c.root).ok())
                .map(|p| p.pc());
            let options = option_ids(item);
            let found = recognise(data, &played, root);
            let symbol_answer =
                options.iter().any(|o| o == expected) && !data.qualities.contains_key(expected);
            if item.kind == "chord_inversion_identify" {
                // inversion = the chord tone in the bass (0 root, 1 third, 2 fifth, 3 seventh)
                let Some((r, q)) = found.first() else {
                    return Ok(UserAnswer::Choice { id: "?".into() });
                };
                let ivs = &data.qualities[q].intervals;
                let inv = ivs
                    .iter()
                    .position(|i| {
                        data.intervals
                            .get(i)
                            .is_some_and(|d| Some((r + d.semitones).rem_euclid(12)) == bass)
                    })
                    .unwrap_or(0);
                inv.to_string()
            } else if symbol_answer {
                // options are symbols on the item's root: the root must be right too
                let Some(c) = item.material.chords.first() else {
                    return gen_err("chord item without a chord");
                };
                let root_pc = PitchClass::parse(&c.root)?;
                found
                    .iter()
                    .find(|(r, _)| *r == root_pc.pc())
                    .and_then(|(_, q)| {
                        let qd = data.qualities.get(q)?;
                        let ch = Chord::build(root_pc, q, &qd.intervals, None).ok()?;
                        Some(ch.symbol(&qd.suffix))
                    })
                    .filter(|s| options.contains(s))
                    .unwrap_or_else(|| "?".into())
            } else {
                // a quality among the options, on any root (the item's root first)
                found
                    .iter()
                    .map(|(_, q)| q.clone())
                    .find(|q| options.contains(q))
                    .or_else(|| found.first().map(|(_, q)| q.clone()))
                    .unwrap_or_else(|| "?".into())
            }
        }
        k => return gen_err(format!("{k} items cannot be answered by playing")),
    };
    Ok(UserAnswer::Choice { id })
}

/// A played note as a degree or a name, spelled like the expected token when it sounds
/// the same (played notes carry no spelling).
fn note_token(
    item: &Item,
    slot: &[PlayedNote],
    expected: Option<&str>,
    input: &str,
    strict: bool,
) -> Result<String, GenError> {
    let Some(n) = slot.iter().min_by(|a, b| a.start_ms.total_cmp(&b.start_ms)) else {
        return Ok("—".into());
    };
    let tonic = key_of(item)?;
    if input == "degrees" {
        let semis = (n.midi - tonic.pc()).rem_euclid(12);
        if let Some(e) = expected
            && Degree::parse(e).is_ok_and(|d| d.interval().semitones.rem_euclid(12) == semis)
        {
            return Ok(e.to_string());
        }
        return Ok(Degree::of(spell_pc(n.midi, prefer_flats(tonic)), tonic).name());
    }
    // names, with the octave when the item is strict
    if let Some(e) = expected {
        let same = match (Note::parse(e), PitchClass::parse(e)) {
            (Ok(x), _) if strict => x.midi() == n.midi,
            (Ok(x), _) => x.pc.pc() == n.midi.rem_euclid(12),
            (_, Ok(p)) => p.pc() == n.midi.rem_euclid(12),
            _ => false,
        };
        if same {
            return Ok(e.to_string());
        }
    }
    let pc = spell_pc(n.midi, prefer_flats(tonic));
    Ok(if strict {
        let mut note = Note::place(pc, n.midi);
        while note.midi() < n.midi {
            note.octave += 1;
        }
        while note.midi() > n.midi {
            note.octave -= 1;
        }
        note.name()
    } else {
        pc.name()
    })
}

/// A played chord as the expected numeral or symbol when it is that chord (same tones,
/// the slash bass in the bass), else the chord it was ("?" when none).
fn chord_token(
    item: &Item,
    data: &Data,
    slot: &[PlayedNote],
    i: usize,
    expected: Option<&str>,
) -> Result<String, GenError> {
    let (played, bass) = pcs(slot);
    if played.is_empty() {
        return Ok("—".into());
    }
    let target = item.material.chords.get(i);
    if let (Some(e), Some(c)) = (expected, target) {
        let root = PitchClass::parse(&c.root)?.pc();
        let want_bass = match &c.bass {
            Some(b) => Some(PitchClass::parse(b)?.pc()),
            None => None,
        };
        let found = recognise(data, &played, Some(root));
        let same_chord = found.iter().any(|(r, q)| *r == root && *q == c.quality);
        let bass_ok = want_bass.is_none_or(|b| bass == Some(b));
        if same_chord && bass_ok {
            return Ok(e.to_string());
        }
    }
    let tonic = key_of(item)?;
    Ok(recognise(data, &played, None)
        .first()
        .and_then(|(r, q)| {
            let qd = data.qualities.get(q)?;
            let root = spell_pc(*r, prefer_flats(tonic));
            let ch = Chord::build(root, q, &qd.intervals, None).ok()?;
            Some(ch.symbol(&qd.suffix))
        })
        .unwrap_or_else(|| "?".into()))
}

/// Score any answer: played notes are interpreted first, then scored like a typed
/// answer; the details say what was played and how it was read.
pub fn score_any(
    item: &Item,
    ex: &Exercise,
    answer: &UserAnswer,
    data: &Data,
    ctx: &ScoreContext,
) -> Result<Score, GenError> {
    let UserAnswer::Played {
        source,
        slots,
        tokens,
    } = answer
    else {
        return score(item, ex, answer, ctx);
    };
    if !SOURCES.contains(&source.as_str()) {
        return gen_err(format!("unknown answer source {source}"));
    }
    let read = interpret_with(item, data, slots, tokens)?;
    let mut s = score(item, ex, &read, ctx)?;
    // a played note has no spelling of its own: never a spelling remark
    s.feedback.retain(|f| f.code != "ear.spelling");
    let played: Vec<Vec<i32>> = slots
        .iter()
        .map(|sl| sl.iter().map(|n| n.midi).collect())
        .collect();
    if let serde_json::Value::Object(d) = &mut s.details {
        d.insert("source".into(), json!(source));
        d.insert("played".into(), json!(played));
        d.insert(
            "read".into(),
            serde_json::to_value(&read).unwrap_or_default(),
        );
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::super::content::{Content, repo_content_dir};
    use super::super::{generate, item_count};
    use super::*;
    use std::sync::OnceLock;

    fn content() -> &'static Content {
        static C: OnceLock<Content> = OnceLock::new();
        C.get_or_init(|| Content::load(&repo_content_dir()).expect("bundled content loads"))
    }

    fn items(kind: &str, salts: u64) -> Vec<(Item, &'static Exercise)> {
        let c = content();
        let mut out = Vec::new();
        for (_, lesson) in c.lessons() {
            for ex in &lesson.exercises {
                if ex.kind != kind {
                    continue;
                }
                for salt in 0..salts {
                    for i in 0..item_count(ex) {
                        out.push((generate(c, lesson, ex, i, salt).unwrap(), ex));
                    }
                }
            }
        }
        assert!(!out.is_empty(), "no {kind} items");
        out
    }

    fn note(midi: i32, start_ms: f64) -> PlayedNote {
        PlayedNote {
            midi,
            start_ms,
            dur_ms: 400.0,
        }
    }

    /// What the material plays, as the learner would play it back: melody notes one per
    /// slot, chords as one slot each (MIDI) or arpeggiated (microphone).
    fn play_back(item: &Item) -> Vec<Vec<PlayedNote>> {
        let m = &item.material;
        match item.kind.as_str() {
            "interval_identify" => vec![
                m.notes
                    .iter()
                    .take(2)
                    .enumerate()
                    .map(|(i, n)| note(n.midi, i as f64 * 300.0))
                    .collect(),
            ],
            "scale_degree_identify" => vec![vec![note(m.notes[0].midi, 0.0)]],
            "chord_quality_identify"
            | "chord_extension_identify"
            | "chord_inversion_identify"
            | "progression_dictation" => m
                .chords
                .iter()
                .map(|c| {
                    let mut ch: Vec<PlayedNote> =
                        c.voicing_midi.iter().map(|v| note(*v, 0.0)).collect();
                    // a slash chord: the learner plays its bass under the voicing
                    if let Some(b) = &c.bass {
                        let low = c.voicing_midi.iter().min().copied().unwrap_or(48);
                        let pc = PitchClass::parse(b).unwrap().pc();
                        let below = low - 12 + (pc - low).rem_euclid(12);
                        ch.push(note(below.min(low - 1), 0.0));
                    }
                    ch
                })
                .collect(),
            _ => m
                .notes
                .iter()
                .filter(|n| n.voice == "bass" || item.kind == "melodic_dictation")
                .enumerate()
                .map(|(i, n)| vec![note(n.midi, i as f64 * 250.0)])
                .collect(),
        }
    }

    fn check_kind(kind: &str) {
        let data = &content().data;
        for (item, ex) in items(kind, 4) {
            for source in ["screen", "midi", "voice", "instrument"] {
                let answer = UserAnswer::Played {
                    tokens: vec![],
                    source: source.into(),
                    slots: play_back(&item),
                };
                let s = score_any(&item, ex, &answer, data, &ScoreContext::default())
                    .unwrap_or_else(|e| panic!("{}: {e}", item.id));
                assert!(
                    s.correct,
                    "{} from {source}: {:?} read as {:?}",
                    item.id, item.answer, s.details["read"]
                );
                assert!(s.feedback.is_empty(), "{}: {:?}", item.id, s.feedback);
            }
        }
    }

    #[test]
    fn exercises_answer_input_intervals_and_degrees_from_any_source() {
        check_kind("interval_identify");
        check_kind("scale_degree_identify");
    }

    #[test]
    fn exercises_answer_input_chords_from_any_source() {
        check_kind("chord_quality_identify");
        check_kind("chord_extension_identify");
        check_kind("chord_inversion_identify");
        check_kind("progression_dictation");
    }

    #[test]
    fn exercises_answer_input_lines_from_any_source() {
        check_kind("melodic_dictation");
        check_kind("bassline_dictation");
    }

    #[test]
    fn exercises_answer_input_same_score_as_typed_answers() {
        // a wrong played answer scores exactly like the same answer typed
        let data = &content().data;
        for (item, ex) in items("bassline_dictation", 2) {
            let mut slots = play_back(&item);
            slots[1][0].midi += 2;
            let played = UserAnswer::Played {
                tokens: vec![],
                source: "instrument".into(),
                slots: slots.clone(),
            };
            let read = interpret(&item, data, &slots).unwrap();
            let a = score_any(&item, ex, &played, data, &ScoreContext::default()).unwrap();
            let b = score(&item, ex, &read, &ScoreContext::default()).unwrap();
            assert_eq!(
                (a.correct, a.accuracy),
                (b.correct, b.accuracy),
                "{}",
                item.id
            );
            assert!(!a.correct);
        }
    }

    #[test]
    fn exercises_answer_input_mixes_typed_and_played_slots() {
        let data = &content().data;
        let (item, ex) = items("bassline_dictation", 1).into_iter().next().unwrap();
        let Answer::Notes { notes, .. } = &item.answer else {
            panic!()
        };
        let mut slots = play_back(&item);
        // the first note typed on the degree palette, the rest played
        let mut tokens = vec![None; slots.len()];
        tokens[0] = Some(notes[0].clone());
        slots[0].clear();
        let a = UserAnswer::Played {
            source: "midi".into(),
            slots,
            tokens,
        };
        assert!(
            score_any(&item, ex, &a, data, &ScoreContext::default())
                .unwrap()
                .correct
        );
    }

    #[test]
    fn exercises_answer_input_reads_what_was_played() {
        let data = &content().data;
        // C E G Bb on any root reads as dom7; without the 5th too
        let dom7 = recognise(data, &[0, 4, 7, 10], Some(0));
        assert_eq!(dom7.first(), Some(&(0, "dom7".to_string())));
        let no5 = recognise(data, &[0, 4, 10], Some(0));
        assert_eq!(no5.first(), Some(&(0, "dom7".to_string())));
        // rootless E G Bb D over C reads as C9 when C is the item's root
        assert!(recognise(data, &[4, 7, 10, 2], Some(0)).contains(&(0, "dom9".to_string())));
        // MIDI chords: notes within 60 ms are one slot
        let g = group_slots(
            &[
                note(60, 0.0),
                note(64, 20.0),
                note(67, 45.0),
                note(62, 500.0),
            ],
            CHORD_WINDOW_MS,
        );
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].len(), 3);
        // an interval played from another root is still that interval
        let (item, ex) = items("interval_identify", 1).into_iter().next().unwrap();
        let Answer::Choice { id } = &item.answer else {
            panic!()
        };
        let semis = data.intervals[id].semitones;
        let slots = vec![vec![note(50, 0.0), note(50 + semis, 300.0)]];
        assert!(
            score_any(
                &item,
                ex,
                &UserAnswer::Played {
                    tokens: vec![],
                    source: "midi".into(),
                    slots
                },
                data,
                &ScoreContext::default()
            )
            .unwrap()
            .correct
        );
        // unknown sources and unplayable items are refused
        assert!(
            score_any(
                &item,
                ex,
                &UserAnswer::Played {
                    tokens: vec![],
                    source: "telepathy".into(),
                    slots: vec![]
                },
                data,
                &ScoreContext::default()
            )
            .is_err()
        );
        let (vi, vex) = items("voicing_identify", 1).into_iter().next().unwrap();
        assert!(
            score_any(
                &vi,
                vex,
                &UserAnswer::Played {
                    tokens: vec![],
                    source: "midi".into(),
                    slots: vec![vec![note(60, 0.0)]]
                },
                data,
                &ScoreContext::default()
            )
            .is_err()
        );
    }
}
