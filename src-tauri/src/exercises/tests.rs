use super::content::{Content, repo_content_dir};
use super::score::score;
use super::*;
use crate::theory::{Degree, Interval, Note, PitchClass};
use std::sync::OnceLock;

const CTX: score::ScoreContext = score::ScoreContext {
    tap_latency_ms: 0.0,
    midi_latency_ms: 0.0,
    laid_back_ms: 20.0,
    pushed_ms: -17.5,
};

fn content() -> &'static Content {
    static C: OnceLock<Content> = OnceLock::new();
    C.get_or_init(|| Content::load(&repo_content_dir()).expect("bundled content loads"))
}

/// The answer a perfect learner gives for an item.
pub fn perfect_answer(item: &Item) -> UserAnswer {
    match &item.answer {
        Answer::None | Answer::Rules { .. } => UserAnswer::Done,
        Answer::Choice { id } => UserAnswer::Choice { id: id.clone() },
        Answer::Notes { notes, .. } => UserAnswer::Notes {
            notes: notes.clone(),
        },
        Answer::Slots { slots } => UserAnswer::Slots {
            slots: slots.clone(),
        },
        Answer::Taps { onsets_ms, .. } => UserAnswer::Taps {
            times_ms: onsets_ms.clone(),
            source: None,
        },
        Answer::Number { value, .. } => UserAnswer::Number { value: *value },
        Answer::Pitch { midi, .. } => UserAnswer::Pitch {
            freqs: midi
                .iter()
                .map(|m| 440.0 * 2f64.powf((*m as f64 - 69.0) / 12.0))
                .collect(),
            held_seconds: 5.0,
        },
        Answer::Positions { midi, frets } => match frets.first() {
            Some((s, f)) => UserAnswer::Position {
                midi: None,
                string: Some(*s),
                fret: Some(*f),
            },
            None => UserAnswer::Position {
                midi: Some(*midi),
                string: None,
                fret: None,
            },
        },
    }
}

fn items_of(lesson_id: &str, ex_id: &str, salts: u64) -> Vec<Item> {
    let (_, lesson) = content().lesson(lesson_id).expect("lesson");
    let ex = lesson
        .exercises
        .iter()
        .find(|e| e.id == ex_id)
        .expect("exercise");
    (0..salts)
        .flat_map(|salt| {
            (0..item_count(ex)).map(move |i| generate(content(), lesson, ex, i, salt).unwrap())
        })
        .collect()
}

/// All items of every exercise whose generator is `reference`.
fn items_for(reference: &str, salts: u64) -> Vec<(Item, &'static content::Exercise)> {
    items_matching(reference, salts, false)
}

fn items_matching(
    reference: &str,
    salts: u64,
    concepts: bool,
) -> Vec<(Item, &'static content::Exercise)> {
    let c = content();
    let mut out = Vec::new();
    for (_, lesson) in c.lessons() {
        for ex in &lesson.exercises {
            if (concepts || ex.kind != "concept_card")
                && ex.generator.as_ref().map(|g| g.reference.as_str()) == Some(reference)
            {
                for salt in 0..salts {
                    for i in 0..item_count(ex) {
                        out.push((generate(c, lesson, ex, i, salt).unwrap(), ex));
                    }
                }
            }
        }
    }
    assert!(!out.is_empty(), "no exercises use {reference}");
    out
}

#[test]
fn exercises_load_every_lesson_and_score_a_perfect_answer() {
    let c = content();
    assert_eq!(c.manifest.content_version, "0.2.0");
    let lessons: Vec<_> = c.lessons().collect();
    assert_eq!(lessons.len(), 111, "content 0.2.0 has 111 lessons");
    let mut generated = 0;
    for (unit, lesson) in lessons {
        let view = lesson_view(unit, lesson, 7);
        assert_eq!(view.exercises.len(), lesson.exercises.len());
        for ex in &lesson.exercises {
            for salt in 0..6 {
                for i in 0..item_count(ex) {
                    let item = generate(c, lesson, ex, i, salt)
                        .unwrap_or_else(|e| panic!("{}/{} item {i}: {e}", lesson.id, ex.id));
                    // deterministic: same inputs, same item
                    assert_eq!(item, generate(c, lesson, ex, i, salt).unwrap());
                    let s = score(&item, ex, &perfect_answer(&item), &CTX)
                        .unwrap_or_else(|e| panic!("{}: {e}", item.id));
                    assert!(s.correct, "{}: perfect answer scored {s:?}", item.id);
                    assert!(serde_json::to_string(&item).is_ok());
                    generated += 1;
                }
            }
        }
    }
    println!("generated and scored {generated} items");
}

#[test]
fn exercises_user_answers_use_the_ui_field_names() {
    let a: UserAnswer = serde_json::from_str(r#"{"type":"taps","timesMs":[0.5, 250]}"#).unwrap();
    assert_eq!(
        a,
        UserAnswer::Taps {
            times_ms: vec![0.5, 250.0],
            source: None
        }
    );
    let a: UserAnswer =
        serde_json::from_str(r#"{"type":"pitch","freqs":[110],"heldSeconds":1.2}"#).unwrap();
    assert_eq!(
        a,
        UserAnswer::Pitch {
            freqs: vec![110.0],
            held_seconds: 1.2
        }
    );
    let a: UserAnswer =
        serde_json::from_str(r#"{"type":"position","midi":null,"string":6,"fret":3}"#).unwrap();
    assert_eq!(
        a,
        UserAnswer::Position {
            midi: None,
            string: Some(6),
            fret: Some(3)
        }
    );
    assert_eq!(
        serde_json::from_str::<UserAnswer>(r#"{"type":"done"}"#).unwrap(),
        UserAnswer::Done
    );
    let key = serde_json::to_value(Answer::taps(vec![1.0], 500.0)).unwrap();
    assert_eq!(
        key,
        serde_json::json!({"type": "taps", "onsetsMs": [1.0], "beatMs": 500.0})
    );
}

#[test]
fn exercises_reject_unknown_schema_and_params() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("manifest.json"),
        r#"{"schemaVersion":"2.0.0","contentVersion":"9.0.0","languages":["it"],"defaultLanguage":"it","modules":[],"generators":[],"feedback":"f.json"}"#,
    )
    .unwrap();
    assert!(matches!(
        Content::load(dir.path()),
        Err(content::ContentError::Schema { .. })
    ));
    let c = content();
    let def = &c.generators["pitch.interval"];
    let bad: serde_json::Map<_, _> = serde_json::json!({"set": ["M5"]})
        .as_object()
        .unwrap()
        .clone();
    assert!(Params::new("pitch.interval", def, &bad, &c.data).is_err());
    let unknown: serde_json::Map<_, _> = serde_json::json!({"colour": "red"})
        .as_object()
        .unwrap()
        .clone();
    assert!(Params::new("pitch.interval", def, &unknown, &c.data).is_err());
}

#[test]
fn exercises_wrong_choice_is_not_correct() {
    for (item, ex) in items_for("pitch.interval", 2) {
        let Question::Choice { options } = &item.question else {
            panic!()
        };
        let Answer::Choice { id } = &item.answer else {
            panic!()
        };
        if let Some(other) = options.iter().find(|o| &o.id != id) {
            let s = score(
                &item,
                ex,
                &UserAnswer::Choice {
                    id: other.id.clone(),
                },
                &CTX,
            )
            .unwrap();
            assert!(!s.correct && s.accuracy == 0.0);
        }
    }
}

#[test]
fn exercises_pitch_intervals_are_sized_and_spelled() {
    let c = content();
    for (item, _) in items_for("pitch.interval", 4) {
        let Answer::Choice { id } = &item.answer else {
            panic!()
        };
        let d = &c.data.intervals[id];
        let notes: Vec<Note> = item
            .material
            .notes
            .iter()
            .map(|n| Note::parse(&n.name).unwrap())
            .collect();
        let (lo, hi) = if notes[0].midi() <= notes[1].midi() {
            (notes[0], notes[1])
        } else {
            (notes[1], notes[0])
        };
        assert_eq!(
            hi.midi() - lo.midi(),
            d.semitones,
            "{}: {lo} → {hi}",
            item.id
        );
        assert_eq!(
            hi.diatonic() - lo.diatonic(),
            d.number - 1,
            "{}: letters of {lo}-{hi} for {id}",
            item.id
        );
        for n in &item.material.notes {
            assert_eq!(Note::parse(&n.name).unwrap().midi(), n.midi);
        }
    }
}

#[test]
fn exercises_scale_degrees_and_riffs_stay_in_the_scale() {
    let c = content();
    for (item, _) in items_for("pitch.scale_degree", 4) {
        let Answer::Choice { id } = &item.answer else {
            panic!()
        };
        let tonic = PitchClass::parse(item.material.key.as_ref().unwrap()).unwrap();
        let target = Note::parse(&item.material.notes[0].name).unwrap();
        assert_eq!(Degree::of(target.pc, tonic).name(), *id, "{}", item.id);
    }
    for (item, _) in items_for("pitch.riff", 6) {
        let scale = &c.data.scales[item.material.scale.as_ref().unwrap()];
        let tonic = PitchClass::parse(item.material.key.as_ref().unwrap()).unwrap();
        let Answer::Notes { notes, .. } = &item.answer else {
            panic!()
        };
        assert_eq!(notes.len(), item.material.notes.len());
        for n in &item.material.notes {
            let d = Degree::of(Note::parse(&n.name).unwrap().pc, tonic).name();
            assert!(
                scale.degrees.contains(&d),
                "{}: {} ({d}) not in scale",
                item.id,
                n.name
            );
        }
        // ends on a chord tone of the tonic vamp (C-31)
        let last = Note::parse(&item.material.notes.last().unwrap().name).unwrap();
        let d = Degree::of(last.pc, tonic).name();
        assert!(
            ["1", "b3", "3", "5", "b7"].contains(&d.as_str()),
            "{}: ends on {d}",
            item.id
        );
    }
}

#[test]
fn exercises_chords_voicings_and_progressions_are_spelled_by_function() {
    let c = content();
    for reference in ["harmony.chord", "harmony.voicing", "harmony.progression"] {
        for (item, _) in items_for(reference, 4) {
            for ch in &item.material.chords {
                let q = &c.data.qualities[&ch.quality];
                let root = PitchClass::parse(&ch.root).unwrap();
                let expected: Vec<String> = q
                    .intervals
                    .iter()
                    .map(|i| root.transpose(Interval::parse(i).unwrap(), true).name())
                    .collect();
                assert_eq!(ch.tones, expected, "{}: {}", item.id, ch.symbol);
                for (name, midi) in ch.voicing.iter().zip(&ch.voicing_midi) {
                    let n = Note::parse(name).unwrap();
                    assert_eq!(n.midi(), *midi, "{}: {name}", item.id);
                    assert!(
                        ch.tones.contains(&n.pc.name()),
                        "{}: {name} not a tone of {}",
                        item.id,
                        ch.symbol
                    );
                }
            }
        }
    }
    // ii–V–I in C and the backdoor progression in Eb, spelled as on a lead sheet
    let ctx_content = content();
    let lesson = ctx_content
        .lessons()
        .map(|(_, l)| l)
        .find(|l| {
            l.exercises.iter().any(|e| {
                e.generator
                    .as_ref()
                    .is_some_and(|g| g.reference == "harmony.progression")
            })
        })
        .unwrap();
    let ex = lesson
        .exercises
        .iter()
        .find(|e| {
            e.generator
                .as_ref()
                .is_some_and(|g| g.reference == "harmony.progression")
        })
        .unwrap();
    let call = ex.generator.as_ref().unwrap();
    let params = Params::new(
        &call.reference,
        &c.generators[&call.reference],
        &call.params,
        &c.data,
    )
    .unwrap();
    let ctx = Ctx {
        content: c,
        exercise: ex,
        params,
        rng: rng::Rng::new(1),
        index: 0,
    };
    let syms = |id: &str, key: &str| {
        harmony::progression_chords(&ctx, id, PitchClass::parse(key).unwrap())
            .unwrap()
            .iter()
            .map(|e| e.symbol.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(syms("ii-V-I", "C"), ["Dm7", "G7", "Cmaj7"]);
    assert_eq!(syms("backdoor", "Eb"), ["Abm7", "Db7", "Ebmaj7"]);
    assert_eq!(syms("secdom-V-of-ii", "F"), ["Fmaj7", "D7", "Gm7", "C7"]);
    assert_eq!(
        syms("gospel-passing-dim", "C"),
        ["Cmaj7", "C#dim7", "Dm7", "G7"]
    );
    assert_eq!(syms("vamp-IVoverV-I", "D"), ["G/A", "Dmaj7"]);
    assert_eq!(syms("ii-V-i-minor", "A"), ["Bm7b5", "E7", "Am7"]);
}

#[test]
fn exercises_bass_lines_put_the_root_on_each_chord_change() {
    for reference in ["bass.line", "bass.dictation"] {
        for (item, _) in items_matching(reference, 6, true) {
            for ch in &item.material.chords {
                let first = item.material.notes.iter().find(|n| {
                    (n.start - ch.start).abs() < 1e-9
                        || (n.start < ch.start && n.start + n.dur > ch.start)
                });
                let n = first.unwrap_or_else(|| {
                    panic!("{}: nothing on the change at {}", item.id, ch.start)
                });
                assert_eq!(
                    Note::parse(&n.name).unwrap().pc.pc(),
                    PitchClass::parse(&ch.root).unwrap().pc(),
                    "{}: {} under {}",
                    item.id,
                    n.name,
                    ch.symbol
                );
            }
            for n in item.material.notes.iter().filter(|n| n.voice == "bass") {
                assert!(
                    (23..=55).contains(&n.midi),
                    "{}: {} out of bass register",
                    item.id,
                    n.name
                );
            }
        }
    }
}

#[test]
fn exercises_rhythm_onsets_match_cells_and_tempo() {
    for (item, _) in items_for("rhythm.cells", 4) {
        let Answer::Taps {
            onsets_ms, beat_ms, ..
        } = &item.answer
        else {
            panic!()
        };
        let bpm = item.material.bpm.unwrap();
        assert!((beat_ms - 60_000.0 / bpm).abs() < 1e-9);
        assert!(
            onsets_ms.windows(2).all(|w| w[1] > w[0]),
            "{}: onsets ascend",
            item.id
        );
        let pulses: u32 = item.material.extra["barPulses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u32)
            .sum();
        assert_eq!(
            item.material.rhythm.len() as u32,
            pulses,
            "{}: one cell per pulse",
            item.id
        );
        assert!(
            onsets_ms
                .iter()
                .all(|t| *t >= 0.0 && *t < pulses as f64 * beat_ms)
        );
        // no more than 2 identical cells in a row
        // (a one-cell pool such as ["q"] cannot avoid repeats)
        let pool_size = item
            .material
            .extra
            .get("poolSize")
            .and_then(|v| v.as_u64())
            .unwrap_or(2);
        if pool_size > 1 {
            assert!(
                item.material
                    .rhythm
                    .windows(3)
                    .all(|w| !(w[0] == w[1] && w[1] == w[2])),
                "{}: {:?}",
                item.id,
                item.material.rhythm
            );
        }
    }
    // "4-4+3-4" alternates 4 and 3 beats
    let item = &items_of("rhythm-l5-u2-l2", "tap", 1)[0];
    assert_eq!(item.material.extra["barPulses"], serde_json::json!([4, 3]));
    let hold = &items_of("rhythm-l5-u2-l2", "hold", 1)[0];
    assert_eq!(
        hold.material.extra["barPulses"],
        serde_json::json!([4, 3, 4, 3, 4, 3, 4, 3])
    );
}

#[test]
fn exercises_taps_scoring_uses_spec_windows() {
    let (item, ex) = items_for("rhythm.cells", 1).into_iter().next().unwrap();
    let Answer::Taps {
        onsets_ms, beat_ms, ..
    } = item.answer.clone()
    else {
        panic!()
    };
    let (_, good, ok) = score::windows(beat_ms);
    let limit = if ex.pass.as_ref().and_then(|p| p.timing_window.as_deref()) == Some("good") {
        good
    } else {
        ok
    };
    let late: Vec<f64> = onsets_ms.iter().map(|t| t + limit * 0.9).collect();
    assert!(
        score(
            &item,
            ex,
            &UserAnswer::Taps {
                times_ms: late,
                source: None
            },
            &CTX
        )
        .unwrap()
        .correct
    );
    let too_late: Vec<f64> = onsets_ms.iter().map(|t| t + limit * 1.5).collect();
    let s = score(
        &item,
        ex,
        &UserAnswer::Taps {
            times_ms: too_late,
            source: None,
        },
        &CTX,
    )
    .unwrap();
    assert!(!s.correct && s.accuracy == 0.0);
    // consistently 20 ms early → rushing feedback once there are enough taps
    let early: Vec<f64> = onsets_ms.iter().map(|t| t - 20.0).collect();
    let s = score(
        &item,
        ex,
        &UserAnswer::Taps {
            times_ms: early,
            source: None,
        },
        &CTX,
    )
    .unwrap();
    if onsets_ms.len() >= 4 && limit > 20.0 {
        assert!(
            s.feedback.iter().any(|f| f.code == "rhythm.rushing"),
            "{s:?}"
        );
    }
}

#[test]
fn exercises_tuner_and_composition_keys_are_consistent() {
    for (item, _) in items_for("tuner.tune", 1) {
        let Question::Pitch { targets, .. } = &item.question else {
            panic!()
        };
        assert_eq!(
            targets.first().unwrap().string,
            Some(targets.len() as u32),
            "lowest string first, numbered highest"
        );
        assert!(
            (targets
                .iter()
                .find(|t| t.name == "A2")
                .map(|t| t.freq)
                .unwrap_or(110.0)
                - 110.0)
                .abs()
                < 0.01
        );
    }
    for (item, _) in items_for("composition.instrument_map", 4) {
        if let Answer::Positions { midi, frets } = &item.answer {
            let written = Note::parse(item.material.extra["shown"].as_str().unwrap()).unwrap();
            let offset = item.material.extra["writtenOffset"].as_i64().unwrap() as i32;
            assert_eq!(
                written.midi() - offset,
                *midi,
                "{}: C-52 written octave",
                item.id
            );
            if item.material.extra["instrument"] != "piano" {
                assert!(!frets.is_empty(), "{}: playable", item.id);
            }
        }
    }
    for (item, _) in items_for("composition.key_signature", 6) {
        if item.material.extra["ask"] == "modal-parent" {
            let Answer::Choice { id } = &item.answer else {
                panic!()
            };
            let root = item.material.extra["root"].as_str().unwrap();
            let expected = match (item.material.extra["mode"].as_str().unwrap(), root) {
                ("dorian", "D") => "C",
                ("dorian", "A") => "G",
                ("mixolydian", "D") => "G",
                ("mixolydian", "F") => "Bb",
                _ => continue,
            };
            assert_eq!(id, expected, "{}", item.id);
        }
    }
}

/// Report for `npm run test:content-playable` (tools/content-playable.mjs).
/// CONTENT_PLAYABLE_OUT=<file> CONTENT_PLAYABLE_MODE=load|score
#[test]
#[ignore]
fn content_playable_report() {
    let out = std::env::var("CONTENT_PLAYABLE_OUT").expect("CONTENT_PLAYABLE_OUT");
    let score_items = std::env::var("CONTENT_PLAYABLE_MODE").as_deref() != Ok("load");
    let salts: u64 = std::env::var("CONTENT_PLAYABLE_SALTS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);
    let mut lessons = Vec::new();
    let mut errors = Vec::new();
    let c = match Content::load(&repo_content_dir()) {
        Ok(c) => c,
        Err(e) => {
            std::fs::write(
                &out,
                serde_json::json!({"errors": [e.to_string()], "lessons": []}).to_string(),
            )
            .unwrap();
            return;
        }
    };
    for (unit, lesson) in c.lessons() {
        let mut exercises = Vec::new();
        for ex in &lesson.exercises {
            let (mut generated, mut scored, mut ok) = (0, 0, true);
            for salt in 0..salts {
                for i in 0..item_count(ex) {
                    match generate(&c, lesson, ex, i, salt) {
                        Ok(item) => {
                            generated += 1;
                            // composition: load + generate only in Phase 3 (player in Phase 4)
                            if score_items && unit.module != "composition" {
                                match score(&item, ex, &perfect_answer(&item), &CTX) {
                                    Ok(s) if s.correct => scored += 1,
                                    Ok(s) => {
                                        ok = false;
                                        errors.push(format!(
                                            "{}: scripted answer scored {}",
                                            item.id, s.accuracy
                                        ));
                                    }
                                    Err(e) => {
                                        ok = false;
                                        errors.push(format!("{}: {e}", item.id));
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            ok = false;
                            errors.push(format!("{}/{} item {i}: {e}", lesson.id, ex.id));
                        }
                    }
                }
            }
            exercises.push(serde_json::json!({"id": ex.id, "kind": ex.kind, "generated": generated, "scored": scored, "ok": ok}));
        }
        lessons.push(
            serde_json::json!({"id": lesson.id, "module": unit.module, "exercises": exercises}),
        );
    }
    let report = serde_json::json!({
        "contentVersion": c.manifest.content_version,
        "mode": if score_items { "score" } else { "load" },
        "salts": salts,
        "lessons": lessons,
        "errors": errors,
    });
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
}
