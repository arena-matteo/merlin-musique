//! `composition.*` generators (EV-01). In Phase 3 composition lessons load and
//! generate items; the notebook player and the C-53 rule checker come in Phase 4.
//! Guitar and bass are written an octave above their sound (C-52).

use super::content::KeySignatureDef;
use super::{
    Answer, Ctx, GenError, Generated, Material, Opt, Question, gen_err, harmony, note_event, rhythm,
};
use crate::theory::{Degree, Interval, Note, PitchClass, spell_pc};
use serde_json::json;

const SHARP_ORDER: [&str; 7] = ["F#", "C#", "G#", "D#", "A#", "E#", "B#"];
const FLAT_ORDER: [&str; 7] = ["Bb", "Eb", "Ab", "Db", "Gb", "Cb", "Fb"];
const MAJOR: [&str; 7] = ["1", "2", "3", "4", "5", "6", "7"];

fn key_sig<'a>(ctx: &'a Ctx, id: &str) -> Result<&'a KeySignatureDef, GenError> {
    ctx.data()
        .key_signatures
        .get(id)
        .ok_or_else(|| GenError(format!("unknown key signature {id}")))
}

fn range(ctx: &Ctx, id: &str) -> Result<(i32, i32, String), GenError> {
    let r = ctx
        .data()
        .ranges
        .get(id)
        .ok_or_else(|| GenError(format!("unknown range {id}")))?;
    Ok((
        Note::parse(&r.low)?.midi(),
        Note::parse(&r.high)?.midi(),
        r.clef.clone(),
    ))
}

/// Every note between `low` and `high` spelled in the key: diatonic notes, plus
/// chromatic ones (sharps in sharp keys, flats in flat keys) when `accidentals`.
fn notes_in(tonic: PitchClass, flats: bool, low: i32, high: i32, accidentals: bool) -> Vec<Note> {
    let scale: Vec<PitchClass> = MAJOR
        .iter()
        .filter_map(|d| Degree::parse(d).ok().map(|d| d.in_key(tonic)))
        .collect();
    (low..=high)
        .filter_map(|m| {
            let pc = scale
                .iter()
                .find(|p| p.pc() == m.rem_euclid(12))
                .copied()
                .or_else(|| accidentals.then(|| spell_pc(m, flats)))?;
            let mut n = Note::place(pc, m);
            while n.midi() < m {
                n.octave += 1;
            }
            while n.midi() > m {
                n.octave -= 1;
            }
            Some(n)
        })
        .collect()
}

fn key_param(ctx: &Ctx) -> Result<(String, PitchClass, bool), GenError> {
    let id = ctx.params.str_or("key", "C");
    let sig = key_sig(ctx, &id)?;
    Ok((id.clone(), PitchClass::parse(&id)?, sig.flats > 0))
}

fn staff_clef(clef: &str, midi: i32) -> &'static str {
    match clef {
        "bass" => "bass",
        "grand" if midi < 60 => "bass",
        _ => "treble",
    }
}

pub fn example(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let clef = ctx.params.str_or("clef", "treble");
    let (key, tonic, flats) = key_param(ctx)?;
    let range_id = ctx.params.opt_str("range").unwrap_or_else(|| {
        if clef == "bass" {
            "bass-staff".into()
        } else {
            "treble-staff".into()
        }
    });
    let (low, high, _) = range(ctx, &range_id)?;
    // a short scale-wise example from the key tonic inside the range
    let notes = notes_in(tonic, flats, low, high, false);
    let start = notes.iter().position(|n| n.pc == tonic).unwrap_or(0);
    let shown: Vec<Note> = notes.iter().skip(start).take(5).copied().collect();
    let mut m = Material {
        key: Some(key.clone()),
        meter: Some(ctx.params.str_or("meter", "4-4")),
        notes: shown
            .iter()
            .enumerate()
            .map(|(i, n)| note_event(*n, i as f64, 1.0, "piano"))
            .collect(),
        ..Default::default()
    };
    m.set("clef", clef.as_str());
    m.set("view", ctx.params.str_or("view", "staff"));
    m.set("topic", ctx.params.str_or("topic", "clefs"));
    m.set("range", range_id.as_str());
    m.set("keyAccidentals", json!(key_sig(ctx, &key)?.accidentals));
    Ok(Generated {
        material: m,
        ..Default::default()
    })
}

pub fn staff_note(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let clef = ctx.params.str_or("clef", "treble");
    let range_id = ctx.params.str("range")?;
    let (low, high, _) = range(ctx, &range_id)?;
    let (key, tonic, flats) = key_param(ctx)?;
    let accidentals = ctx.params.bool_or("accidentals", false);
    let pool = notes_in(tonic, flats, low, high, accidentals);
    let note = *ctx
        .rng
        .pick(&pool)
        .ok_or_else(|| GenError(format!("no notes in range {range_id}")))?;
    let by_ear = ctx.params.bool_or("byEar", false);
    let mut m = Material {
        key: Some(key),
        ..Default::default()
    };
    m.set("clef", clef.as_str());
    m.set("staff", staff_clef(&clef, note.midi()));
    m.set("range", range_id.as_str());
    if let Some(t) = ctx.params.opt_int("timeLimitS") {
        m.set("timeLimitS", t);
    }
    let skill = Some(format!(
        "staff-note:{}:{}",
        staff_clef(&clef, note.midi()),
        note.name()
    ));
    if ctx.kind() == "note_place" {
        // the name (or the sound) is given; the learner writes it on the staff
        if by_ear {
            m.notes = vec![note_event(note, 0.0, 2.0, "piano")];
        } else {
            m.set("given", note.name());
        }
        return Ok(Generated {
            skill,
            question: Some(Question::Notes {
                count: 1,
                input: "staff".into(),
                rhythm_given: true,
            }),
            answer: Answer::Notes {
                notes: vec![note.name()],
                strict_octave: true,
            },
            material: m,
        });
    }
    m.set("shown", note.name());
    // options: the seven letters spelled in the key; the shown note keeps its accidental
    let scale: Vec<PitchClass> = MAJOR
        .iter()
        .filter_map(|d| Degree::parse(d).ok().map(|d| d.in_key(tonic)))
        .collect();
    let mut letters: Vec<PitchClass> = (0..7u8)
        .map(|l| {
            if l == note.pc.letter {
                note.pc
            } else {
                scale
                    .iter()
                    .find(|p| p.letter == l)
                    .copied()
                    .unwrap_or(PitchClass::new(l, 0))
            }
        })
        .collect();
    letters.sort_by_key(|p| p.letter);
    Ok(Generated {
        skill,
        question: Some(Question::Choice {
            options: letters.iter().map(|p| Opt::text(p.name())).collect(),
        }),
        answer: Answer::Choice { id: note.pc.name() },
        material: m,
    })
}

pub fn instrument_map(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let inst = ctx.params.str_or("instrument", "piano");
    let idef = ctx
        .data()
        .instruments
        .get(&inst)
        .cloned()
        .ok_or_else(|| GenError(format!("unknown instrument {inst}")))?;
    let range_id = ctx.params.str("range")?;
    let (low, high, _) = range(ctx, &range_id)?;
    let (key, tonic, flats) = key_param(ctx)?;
    let max_fret = ctx.params.int_or("maxFret", 12) as u32;
    let strings: Vec<Note> = match ctx.params.opt_str("tuning").or(idef.default_tuning.clone()) {
        Some(t) if inst != "piano" => ctx
            .data()
            .tunings
            .get(&t)
            .ok_or_else(|| GenError(format!("unknown tuning {t}")))?
            .strings
            .iter()
            .map(|s| Note::parse(s))
            .collect::<Result<_, _>>()?,
        _ => Vec::new(),
    };
    let positions = |sounding: i32| -> Vec<(u32, u32)> {
        let n = strings.len() as u32;
        strings
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let f = sounding - s.midi();
                (0..=max_fret as i32)
                    .contains(&f)
                    .then_some((n - i as u32, f as u32))
            })
            .collect()
    };
    // written notes of the range (C-52: guitar/bass sound an octave lower)
    let accidentals = ctx.params.bool_or("accidentals", false);
    let pool: Vec<Note> = notes_in(tonic, flats, low, high, accidentals)
        .into_iter()
        .filter(|w| inst == "piano" || !positions(w.midi() - idef.written_offset).is_empty())
        .collect();
    let written = *ctx
        .rng
        .pick(&pool)
        .ok_or_else(|| GenError(format!("no playable notes in {range_id} for {inst}")))?;
    let sounding = written.midi() - idef.written_offset;
    let frets = positions(sounding);
    let mut m = Material {
        key: Some(key),
        ..Default::default()
    };
    m.set("instrument", inst.as_str());
    m.set("clef", idef.clef.as_str());
    m.set("writtenOffset", idef.written_offset);
    m.set("range", range_id.as_str());
    let skill = Some(format!("{}:{inst}:{}", ctx.kind(), written.name()));
    if ctx.kind() == "instrument_to_staff" {
        // a key or a fret is highlighted; the learner writes the note
        match frets.first() {
            Some((s, f)) if inst != "piano" => m.set("highlight", json!({"string": s, "fret": f})),
            _ => m.set("highlight", json!({"midi": sounding})),
        }
        return Ok(Generated {
            skill,
            question: Some(Question::Notes {
                count: 1,
                input: "staff".into(),
                rhythm_given: true,
            }),
            answer: Answer::Notes {
                notes: vec![written.name()],
                strict_octave: true,
            },
            material: m,
        });
    }
    m.set("shown", written.name());
    Ok(Generated {
        skill,
        question: Some(Question::Position {
            instrument: inst,
            max_fret,
        }),
        answer: Answer::Positions {
            midi: sounding,
            frets,
        },
        material: m,
    })
}

pub fn key_signature(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let keys = ctx.params.strs("keys");
    let id = ctx
        .rng
        .pick(&keys)
        .cloned()
        .ok_or_else(|| GenError("no keys".into()))?;
    let ask = ctx.params.str_or("ask", "key");
    let mut m = Material::default();
    m.set("clef", ctx.params.str_or("clef", "treble"));
    m.set("ask", ask.as_str());
    let count_id = |s: &KeySignatureDef| {
        if s.sharps > 0 {
            format!("{}#", s.sharps)
        } else if s.flats > 0 {
            format!("{}b", s.flats)
        } else {
            "0".to_string()
        }
    };
    let (question, answer, skill) = match ask.as_str() {
        "count" => {
            m.set("keyName", id.as_str());
            let mut opts: Vec<String> = Vec::new();
            for k in &keys {
                let c = count_id(key_sig(ctx, k)?);
                if !opts.contains(&c) {
                    opts.push(c);
                }
            }
            (
                Question::Choice {
                    options: opts.iter().map(Opt::text).collect(),
                },
                Answer::Choice {
                    id: count_id(key_sig(ctx, &id)?),
                },
                format!("key-count:{id}"),
            )
        }
        "next-accidental" => {
            let sig = key_sig(ctx, &id)?;
            m.set("signature", json!(sig.accidentals));
            let (order, n) = if sig.flats > 0 {
                (FLAT_ORDER, sig.flats)
            } else {
                (SHARP_ORDER, sig.sharps)
            };
            let next = order
                .get(n as usize)
                .ok_or_else(|| GenError(format!("{id}: signature already full")))?;
            (
                Question::Choice {
                    options: order.iter().map(|s| Opt::text(*s)).collect(),
                },
                Answer::Choice {
                    id: next.to_string(),
                },
                format!("key-next:{id}"),
            )
        }
        "modal-parent" => {
            let modes = ctx.params.strs("modes");
            let mode = ctx
                .rng
                .pick(&modes)
                .cloned()
                .unwrap_or_else(|| "dorian".into());
            let root = PitchClass::parse(&id)?;
            // Dorian is built on degree 2 of its parent major, Mixolydian on degree 5
            let parent = match mode.as_str() {
                "dorian" => root.transpose(Interval::new(2, 2), false),
                "mixolydian" => root.transpose(Interval::new(5, 7), false),
                other => return gen_err(format!("modal-parent: unsupported mode {other}")),
            }
            .name();
            key_sig(ctx, &parent)?;
            m.set("root", id.as_str());
            m.set("mode", mode.as_str());
            let mut opts = vec![parent.clone()];
            let mut others: Vec<String> = ctx
                .data()
                .key_signatures
                .keys()
                .filter(|k| **k != parent)
                .cloned()
                .collect();
            ctx.rng.shuffle(&mut others);
            opts.extend(others.into_iter().take(3));
            ctx.rng.shuffle(&mut opts);
            (
                Question::Choice {
                    options: opts.iter().map(Opt::text).collect(),
                },
                Answer::Choice { id: parent },
                format!("modal-parent:{mode}:{id}"),
            )
        }
        _ => {
            m.set("signature", json!(key_sig(ctx, &id)?.accidentals));
            (
                Question::Choice {
                    options: keys.iter().map(Opt::text).collect(),
                },
                Answer::Choice { id: id.clone() },
                format!("key-signature:{id}"),
            )
        }
    };
    Ok(Generated {
        skill: Some(skill),
        question: Some(question),
        answer,
        material: m,
    })
}

pub fn rhythm_notate(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let pool = ctx.params.strs("pool");
    let bars = ctx.params.int_or("bars", 1) as u32;
    let meter_id = ctx.params.str_or("meter", "4-4");
    let pulses = rhythm::bar_pulses(rhythm::meter(ctx, &meter_id)?, bars);
    let tie = ctx.params.bool_or("allowTies", false);
    let r = rhythm::build_cells(ctx, &pool, &[], &pulses, tie, "straight", 0.5)?;
    let bpm = ctx.bpm("bpmMin", "bpmMax", (80, 96));
    let mut m = Material {
        bpm: Some(bpm),
        meter: Some(meter_id),
        groove: ctx.params.opt_str("backing"),
        bars: Some(bars),
        rhythm: r.cells.clone(),
        ..Default::default()
    };
    m.set("plays", 3);
    m.set("tiedBeats", r.tied.clone());
    Ok(Generated {
        skill: r
            .cells
            .iter()
            .find(|c| *c != "q")
            .map(|c| format!("notate:{c}")),
        question: Some(Question::Slots {
            steps: (r.beats * r.slots_per_beat) as usize,
            steps_per_beat: r.slots_per_beat,
            bars,
        }),
        answer: Answer::Slots { slots: r.slots },
        material: m,
    })
}

pub fn compose(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let brief_id = ctx.params.str("brief")?;
    let brief = ctx
        .data()
        .briefs
        .get(&brief_id)
        .cloned()
        .ok_or_else(|| GenError(format!("unknown brief {brief_id}")))?;
    let key_id = ctx.params.str_or("key", "E");
    let k = ctx
        .data()
        .keys
        .get(&key_id)
        .ok_or_else(|| GenError(format!("unknown key {key_id}")))?;
    let tonic = PitchClass::parse(&k.tonic)?;
    let chords = harmony::progression_chords(ctx, &brief.progression, tonic)?;
    let mut m = Material {
        key: Some(key_id),
        scale: Some(brief.scale.clone()),
        bpm: Some(ctx.params.int_or("bpm", 96) as f64),
        groove: ctx.params.opt_str("backing"),
        bars: Some(brief.bars),
        chords,
        ..Default::default()
    };
    m.set("task", brief.task.as_str());
    m.set("hints", ctx.params.bool_or("hints", true));
    if let Some(t) = &brief.template {
        m.set("template", t.as_str());
    }
    Ok(Generated {
        skill: Some(format!("compose:{brief_id}")),
        question: Some(Question::Compose {
            brief: brief_id,
            checks: brief.checks.clone(),
        }),
        answer: Answer::Rules {
            checks: brief.checks,
        },
        material: m,
    })
}
