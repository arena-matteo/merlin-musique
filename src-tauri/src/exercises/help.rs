//! Guided ear practice (owner addendum l, 2026-12-02): help that fades as the learner
//! answers well. The core part builds what the aids play:
//! - "listen to the candidates from here": an option (interval, degree, chord quality,
//!   inversion) played from the item's own root;
//! - the contrast after a wrong answer: the given option, then the right one, from the
//!   same root.
//!
//! Help levels, practice items (help 2–3 do not count) and the facilitated listening
//! live in the view; `Runtime::next` makes practice variants and keeps intervals in the
//! middle register while the help is high.

use super::content::Data;
use super::{Answer, ChordEvent, GenError, Item, Material, NoteEvent, gen_err};
use crate::theory::{Chord, Note, PitchClass};
use serde_json::Value;

/// Item kinds whose options can be played as candidates.
pub const LISTENABLE: [&str; 5] = [
    "interval_identify",
    "scale_degree_identify",
    "chord_quality_identify",
    "chord_extension_identify",
    "chord_inversion_identify",
];

/// Beats between two candidates.
const GAP: f64 = 1.0;

fn mode_of(item: &Item) -> String {
    item.material
        .extra
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("asc")
        .to_string()
}

fn voice_of(item: &Item) -> String {
    item.material
        .notes
        .first()
        .map(|n| n.voice.clone())
        .unwrap_or_else(|| "ep".into())
}

fn ev(n: Note, start: f64, dur: f64, voice: &str) -> NoteEvent {
    super::note_event(n, start, dur, voice)
}

/// Two notes `semis` apart from `root`, as the item plays them (asc, desc, harmonic).
fn interval_notes(
    root: Note,
    upper: Note,
    mode: &str,
    voice: &str,
    at: f64,
) -> (Vec<NoteEvent>, f64) {
    match mode {
        "harmonic" => (
            vec![ev(root, at, 2.0, voice), ev(upper, at, 2.0, voice)],
            2.0,
        ),
        "desc" => (
            vec![ev(upper, at, 1.0, voice), ev(root, at + 1.0, 1.0, voice)],
            2.0,
        ),
        _ => (
            vec![ev(root, at, 1.0, voice), ev(upper, at + 1.0, 1.0, voice)],
            2.0,
        ),
    }
}

fn chord_from(
    data: &Data,
    root: PitchClass,
    quality: &str,
    root_midi: i32,
    inversion: usize,
    at: f64,
) -> Result<ChordEvent, GenError> {
    let q = data
        .qualities
        .get(quality)
        .ok_or_else(|| GenError(format!("unknown quality {quality}")))?;
    let chord = Chord::build(root, quality, &q.intervals, None)?;
    let mut midi: Vec<i32> = q
        .intervals
        .iter()
        .filter_map(|i| data.intervals.get(i).map(|d| root_midi + d.semitones))
        .collect();
    for _ in 0..inversion.min(midi.len().saturating_sub(1)) {
        midi.sort_unstable();
        let low = midi.remove(0);
        midi.push(low + 12);
    }
    midi.sort_unstable();
    let flats = root.alter < 0;
    let voicing = super::harmony::spell_voicing(&chord, &midi, flats)
        .iter()
        .map(Note::name)
        .collect();
    Ok(ChordEvent {
        start: at,
        dur: 2.0,
        numeral: None,
        symbol: chord.symbol(&q.suffix),
        root: root.name(),
        quality: quality.to_string(),
        tones: chord.tones.iter().map(PitchClass::name).collect(),
        voicing,
        voicing_midi: midi,
        bass: None,
    })
}

/// One option of `item` as sound from the item's root, starting at beat `at`.
/// Returns the events and their length in beats.
fn candidate(
    item: &Item,
    data: &Data,
    option: &str,
    at: f64,
) -> Result<(Vec<NoteEvent>, Vec<ChordEvent>, f64), GenError> {
    let m = &item.material;
    match item.kind.as_str() {
        "interval_identify" => {
            let d = data
                .intervals
                .get(option)
                .ok_or_else(|| GenError(format!("unknown interval {option}")))?;
            let low = m
                .notes
                .iter()
                .min_by_key(|n| n.midi)
                .ok_or_else(|| GenError("interval item without notes".into()))?;
            let root = Note::parse(&low.name)?;
            let upper = root.transpose(crate::theory::Interval::new(d.number, d.semitones), true);
            let (notes, len) = interval_notes(root, upper, &mode_of(item), &voice_of(item), at);
            Ok((notes, vec![], len))
        }
        "scale_degree_identify" => {
            let deg = crate::theory::Degree::parse(option)?;
            let tonic = PitchClass::parse(m.key.as_deref().unwrap_or("C"))?;
            let target = Note::at_or_above(tonic, 48).transpose(deg.interval(), true);
            let mut chords = Vec::new();
            if let Some(c) = m.chords.first() {
                chords.push(ChordEvent {
                    start: at,
                    dur: 2.0,
                    ..c.clone()
                });
            }
            Ok((vec![ev(target, at + 1.0, 1.0, "ep")], chords, 2.0))
        }
        "chord_quality_identify" | "chord_extension_identify" | "chord_inversion_identify" => {
            let c = m
                .chords
                .first()
                .ok_or_else(|| GenError("chord item without a chord".into()))?;
            let root = PitchClass::parse(&c.root)?;
            let root_midi = Note::at_or_above(root, 48).midi();
            let (quality, inversion) = if item.kind == "chord_inversion_identify" {
                (
                    c.quality.clone(),
                    option
                        .parse::<usize>()
                        .map_err(|_| GenError(format!("bad inversion {option}")))?,
                )
            } else if data.qualities.contains_key(option) {
                (option.to_string(), 0)
            } else {
                return gen_err(format!("option {option} is not a chord quality"));
            };
            Ok((
                vec![],
                vec![chord_from(data, root, &quality, root_midi, inversion, at)?],
                2.0,
            ))
        }
        k => gen_err(format!("{k} options cannot be played")),
    }
}

/// The material that plays `options` one after the other from the item's root
/// (dry, at the item's tempo). Used for "listen to the candidates" and the contrast.
pub fn listen_material(item: &Item, data: &Data, options: &[String]) -> Result<Material, GenError> {
    if options.is_empty() {
        return gen_err("no options to play");
    }
    let mut m = Material {
        bpm: item.material.bpm.or(Some(90.0)),
        key: item.material.key.clone(),
        ..Default::default()
    };
    for k in ["instrument", "playback"] {
        if let Some(v) = item.material.extra.get(k) {
            m.extra.insert(k.into(), v.clone());
        }
    }
    let mut at = 0.0;
    for o in options {
        let (notes, chords, len) = candidate(item, data, o, at)?;
        m.notes.extend(notes);
        m.chords.extend(chords);
        at += len + GAP;
    }
    Ok(m)
}

/// The right option of a choice item (for the contrast after a wrong answer).
pub fn expected_option(item: &Item) -> Option<&str> {
    match &item.answer {
        Answer::Choice { id } => Some(id),
        _ => None,
    }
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

    fn items(kind: &str) -> Vec<Item> {
        let c = content();
        let mut out = Vec::new();
        for (_, lesson) in c.lessons() {
            for ex in &lesson.exercises {
                if ex.kind == kind {
                    for i in 0..item_count(ex) {
                        out.push(generate(c, lesson, ex, i, 3).unwrap());
                    }
                }
            }
        }
        out
    }

    fn options(it: &Item) -> Vec<String> {
        match &it.question {
            super::super::Question::Choice { options } => {
                options.iter().map(|o| o.id.clone()).collect()
            }
            _ => vec![],
        }
    }

    #[test]
    fn exercises_help_candidates_start_from_the_item_root() {
        let data = &content().data;
        for it in items("interval_identify") {
            let root = it.material.notes.iter().map(|n| n.midi).min().unwrap();
            for o in options(&it) {
                let m = listen_material(&it, data, std::slice::from_ref(&o)).unwrap();
                let lo = m.notes.iter().map(|n| n.midi).min().unwrap();
                let hi = m.notes.iter().map(|n| n.midi).max().unwrap();
                assert_eq!(lo, root, "{} {o}", it.id);
                assert_eq!(hi - lo, data.intervals[&o].semitones, "{} {o}", it.id);
            }
            // the item's own answer sounds like the item
            let Answer::Choice { id } = &it.answer else {
                panic!()
            };
            let m = listen_material(&it, data, std::slice::from_ref(id)).unwrap();
            let mut a: Vec<i32> = m.notes.iter().map(|n| n.midi).collect();
            let mut b: Vec<i32> = it.material.notes.iter().map(|n| n.midi).collect();
            a.sort_unstable();
            b.sort_unstable();
            assert_eq!(a, b, "{}", it.id);
        }
    }

    #[test]
    fn exercises_help_contrast_plays_both_options_in_turn() {
        let data = &content().data;
        for kind in [
            "scale_degree_identify",
            "chord_quality_identify",
            "chord_extension_identify",
            "chord_inversion_identify",
        ] {
            for it in items(kind) {
                let opts = options(&it);
                let pair = vec![opts[0].clone(), opts[opts.len() - 1].clone()];
                let m =
                    listen_material(&it, data, &pair).unwrap_or_else(|e| panic!("{}: {e}", it.id));
                let starts: Vec<f64> = m
                    .notes
                    .iter()
                    .map(|n| n.start)
                    .chain(m.chords.iter().map(|c| c.start))
                    .collect();
                assert!(
                    starts.iter().any(|s| *s >= 3.0),
                    "{}: second candidate missing",
                    it.id
                );
            }
        }
        // a chord quality candidate is that quality on the item's root
        let it = &items("chord_quality_identify")[0];
        let m = listen_material(it, data, &["min".into()]).unwrap();
        assert_eq!(m.chords[0].root, it.material.chords[0].root);
        assert_eq!(m.chords[0].quality, "min");
    }
}
