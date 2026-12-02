use super::content::{Content, repo_content_dir};
use super::score::score;
use super::*;
use crate::theory::{Degree, Interval, Note, PitchClass};
use std::sync::OnceLock;

const CTX: score::ScoreContext = score::ScoreContext {
    tap_latency_ms: 0.0,
    midi_latency_ms: 0.0,
    mic_latency_ms: 0.0,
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
    assert_eq!(
        lessons.len(),
        114,
        "content 0.2.0 has 114 lessons (ear-l7 odd meters, addendum j)"
    );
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
    let check_log = std::env::var("CONTENT_PLAYABLE_LOG").as_deref() == Ok("1");
    // --module rhythm,ear: only these modules (empty = all)
    let modules: Vec<String> = std::env::var("CONTENT_PLAYABLE_MODULES")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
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
    let selected: Vec<_> = c
        .lessons()
        .filter(|(u, _)| modules.is_empty() || modules.contains(&u.module))
        .collect();
    let log_runs = if check_log {
        scripted_log_runs(&selected)
    } else {
        Default::default()
    };
    for (unit, lesson) in selected.iter().copied() {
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
        let mut entry =
            serde_json::json!({"id": lesson.id, "module": unit.module, "exercises": exercises});
        if check_log {
            let problems = log_runs.get(&lesson.id).cloned().unwrap_or_default();
            errors.extend(problems.iter().map(|p| format!("{}: log: {p}", lesson.id)));
            entry["log"] = serde_json::json!({"ok": problems.is_empty(), "problems": problems});
        }
        lessons.push(entry);
    }
    let report = serde_json::json!({
        "contentVersion": c.manifest.content_version,
        "mode": if score_items { "score" } else { "load" },
        "modules": modules,
        "checkLog": check_log,
        "salts": salts,
        "lessons": lessons,
        "errors": errors,
    });
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
}

/// Run every selected lesson through `session::Lessons` (as the UI does: load, items,
/// perfect answers, completion) on a temporary data folder, then check the activity
/// log it wrote: lesson.load, exercise.start / answer / end with their fields and
/// lesson.complete. Composition: load and items only (player in Phase 4).
/// Returns lesson id → problems.
fn scripted_log_runs(
    lessons: &[(&content::Unit, &content::Lesson)],
) -> std::collections::BTreeMap<String, Vec<String>> {
    use crate::logging::Logger;
    use crate::storage::{DataDir, LogLevel, learner::Learner};
    use serde_json::Value;
    use std::collections::BTreeMap;

    let tmp = tempfile::tempdir().expect("temp dir");
    let data = DataDir {
        path: tmp.path().to_path_buf(),
        portable: false,
    };
    std::fs::create_dir_all(data.logs()).expect("logs dir");
    let logger = Logger::start(data.logs(), LogLevel::Debug);
    let learner = std::sync::Mutex::new(Learner::load(&data).expect("learner").0);
    let rt = runtime::Runtime::load(&repo_content_dir());
    let s = session::Lessons {
        rt: &rt,
        learner: &learner,
        logger: &logger,
        data: &data,
    };
    let mut problems: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (unit, lesson) in lessons {
        let p = problems.entry(lesson.id.clone()).or_default();
        let view = match s.load(&lesson.id, 0x5eed) {
            Ok(v) => v,
            Err(e) => {
                p.push(format!("load: {e}"));
                continue;
            }
        };
        let salt = u64::from_str_radix(&view.salt, 16).unwrap_or(0x5eed);
        let (mut sum, mut n) = (0.0, 0.0);
        for ex in &lesson.exercises {
            for i in 0..item_count(ex) {
                let item = match s.next(&lesson.id, &ex.id, i, salt) {
                    Ok(it) => it,
                    Err(e) => {
                        p.push(format!("{}/{i}: {e}", ex.id));
                        continue;
                    }
                };
                if unit.module == "composition" {
                    continue;
                }
                match s.answer(&item.id, &perfect_answer(&item), Some(1500.0), &CTX) {
                    Ok(sc) => {
                        sum += sc.accuracy;
                        n += 1.0;
                    }
                    Err(e) => p.push(format!("{}/{i} answer: {e}", ex.id)),
                }
            }
        }
        if unit.module != "composition" {
            let acc = if n > 0.0 { sum / n } else { 1.0 };
            if let Err(e) = s.complete(&lesson.id, acc, true) {
                p.push(format!("complete: {e}"));
            }
        }
    }
    logger.flush();

    // read the log back
    let mut events: Vec<(String, Value)> = Vec::new();
    for f in std::fs::read_dir(data.logs()).expect("logs").flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        if !(name.starts_with("activity-") && name.ends_with(".jsonl")) {
            continue;
        }
        for line in std::fs::read_to_string(f.path())
            .unwrap_or_default()
            .lines()
        {
            if let Ok(v) = serde_json::from_str::<Value>(line) {
                let ev = v["event"].as_str().unwrap_or("").to_string();
                events.push((ev, v["data"].clone()));
            }
        }
    }
    let of = |lesson: &str, ev: &str| -> Vec<&Value> {
        events
            .iter()
            .filter(|(e, d)| e == ev && d["lessonId"] == lesson)
            .map(|(_, d)| d)
            .collect()
    };
    let has = |d: &Value, keys: &[&str]| -> Vec<String> {
        keys.iter()
            .filter(|k| d.get(**k).is_none_or(Value::is_null))
            .map(|k| k.to_string())
            .collect()
    };
    for (unit, lesson) in lessons {
        let p = problems.entry(lesson.id.clone()).or_default();
        let id = lesson.id.as_str();
        if of(id, "lesson.load").is_empty() {
            p.push("no lesson.load".into());
        }
        let composition = unit.module == "composition";
        for ex in &lesson.exercises {
            let items = item_count(ex) as usize;
            let mine = |ev: &str| -> Vec<&Value> {
                of(id, ev)
                    .into_iter()
                    .filter(|d| d["exerciseId"] == ex.id.as_str())
                    .collect()
            };
            match mine("exercise.start").as_slice() {
                [d] => {
                    let missing = has(d, &["kind", "items", "salt"]);
                    if !missing.is_empty() {
                        p.push(format!("{} exercise.start without {missing:?}", ex.id));
                    }
                }
                other => p.push(format!("{}: {} exercise.start events", ex.id, other.len())),
            }
            if composition {
                continue;
            }
            let answers = mine("exercise.answer");
            if answers.len() != items {
                p.push(format!(
                    "{}: {} exercise.answer events for {items} items",
                    ex.id,
                    answers.len()
                ));
            }
            for d in &answers {
                let missing = has(
                    d,
                    &[
                        "itemId", "kind", "correct", "accuracy", "answer", "expected",
                    ],
                );
                if !missing.is_empty() {
                    p.push(format!("{} exercise.answer without {missing:?}", ex.id));
                }
            }
            match mine("exercise.end").as_slice() {
                [d] => {
                    let missing = has(d, &["kind", "items", "correct", "accuracy", "passed"]);
                    if !missing.is_empty() {
                        p.push(format!("{} exercise.end without {missing:?}", ex.id));
                    } else if d["correct"].as_u64() != Some(items as u64) || d["passed"] != true {
                        p.push(format!("{} exercise.end of a perfect run: {d}", ex.id));
                    }
                }
                other => p.push(format!("{}: {} exercise.end events", ex.id, other.len())),
            }
        }
        if !composition {
            match of(id, "lesson.complete").as_slice() {
                [d] if has(d, &["accuracy", "passed", "best", "attempts"]).is_empty() => {}
                [d] => p.push(format!("lesson.complete fields: {d}")),
                other => p.push(format!("{} lesson.complete events", other.len())),
            }
        }
    }
    logger.shutdown();
    problems
}

#[test]
fn exercises_find_the_one_listens_first_and_ignores_practice_taps() {
    for (item, ex) in items_for("rhythm.find_the_one", 6) {
        let Answer::Taps {
            onsets_ms, beat_ms, ..
        } = item.answer.clone()
        else {
            panic!()
        };
        let x = &item.material.extra;
        let first = x["firstOne"].as_f64().unwrap();
        let listen = x["listenOnes"].as_u64().unwrap() as u32;
        let from = x["scoreFromMs"].as_f64().unwrap();
        assert_eq!(listen, 2, "{}: default listenBars", item.id);
        assert_eq!(item.material.bars, Some(listen + 4));
        // 4 scored ones, after the listening ones
        assert_eq!(onsets_ms.len(), 4);
        let pulses = (onsets_ms[1] - onsets_ms[0]) / beat_ms;
        assert!(((onsets_ms[0] / beat_ms) - (first + listen as f64 * pulses)).abs() < 1e-6);
        assert!(from < onsets_ms[0] && from > onsets_ms[0] - beat_ms);
        // taps on the listening ones (practice) are not extra taps
        let practice: Vec<f64> = (0..listen)
            .map(|k| (first + k as f64 * pulses) * beat_ms)
            .chain(onsets_ms.iter().copied())
            .collect();
        let s = score(
            &item,
            ex,
            &UserAnswer::Taps {
                times_ms: practice,
                source: None,
            },
            &CTX,
        )
        .unwrap();
        assert!(s.correct && s.accuracy == 1.0, "{}: {s:?}", item.id);
    }
}

#[test]
fn exercises_find_the_one_judges_the_beat_not_the_precision() {
    // owner log 2026-11-30: right ones, 71 and 56 ms early, were scored as misses (33 %)
    let (mut item, ex) = items_for("rhythm.find_the_one", 1)
        .into_iter()
        .next()
        .unwrap();
    let beat_ms = 674.157_303_370_786_5;
    let onsets: Vec<f64> = [9.0, 13.0, 17.0, 21.0]
        .iter()
        .map(|b| b * beat_ms)
        .collect();
    item.answer = Answer::taps(onsets.clone(), beat_ms);
    item.material
        .set("scoreFromMs", 9.0 * beat_ms - beat_ms / 2.0);
    item.material.set("tapWindowMs", beat_ms / 4.0);
    let taps = |times_ms: Vec<f64>| {
        score(
            &item,
            ex,
            &UserAnswer::Taps {
                times_ms,
                source: None,
            },
            &CTX,
        )
        .unwrap()
    };
    let s = taps(vec![3401.9, 6062.9, 8732.9, 11389.9, 14101.9]);
    assert!(s.correct && s.accuracy == 1.0, "{s:?}");
    // a tap on beat 2 instead of the one: "the one was 674 ms away"
    let s = taps(vec![onsets[0], onsets[1], onsets[2], onsets[3] + beat_ms]);
    assert!(!s.correct);
    assert_eq!(s.feedback[0].code, "rhythm.one_wrong");
    assert_eq!(s.feedback[0].params["ms"], 674.0);
    let s = taps(vec![onsets[0], onsets[1]]);
    assert_eq!(s.feedback[0].code, "rhythm.missed_one");
}

#[test]
fn exercises_retempo_keeps_playback_and_scoring_in_step() {
    // owner request 2026-12-01: the toolbar BPM slows the exercise down; taps at the new tempo must score
    let (mut item, ex) = items_for("rhythm.cells", 1).into_iter().next().unwrap();
    let old = item.material.bpm.unwrap();
    let Answer::Taps {
        onsets_ms: before, ..
    } = item.answer.clone()
    else {
        panic!("taps item expected");
    };
    super::runtime::retempo(&mut item, old, old / 2.0);
    assert_eq!(item.material.bpm, Some(old / 2.0));
    let Answer::Taps {
        onsets_ms, beat_ms, ..
    } = &item.answer
    else {
        unreachable!()
    };
    assert!((beat_ms - 120_000.0 / old).abs() < 1e-6);
    for (a, b) in before.iter().zip(onsets_ms) {
        assert!((a * 2.0 - b).abs() < 1e-6);
    }
    let s = score(&item, ex, &perfect_answer(&item), &CTX).unwrap();
    assert!(s.correct && s.accuracy == 1.0, "{s:?}");
    // the old-tempo answer no longer fits
    let s = score(
        &item,
        ex,
        &UserAnswer::Taps {
            times_ms: before,
            source: None,
        },
        &CTX,
    )
    .unwrap();
    assert!(!s.correct);
}
