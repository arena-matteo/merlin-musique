//! `tuner.*` generators: guided tuning, string identification, sharp-or-flat and
//! pitch matching. Strings are numbered from the highest (1) to the lowest.

use super::pitch::loc;
use super::{Answer, Ctx, GenError, Generated, Material, Opt, PitchTarget, Question, note_event};
use crate::theory::Note;

fn tuning(ctx: &Ctx) -> Result<(String, Vec<Note>), GenError> {
    let id = ctx.params.str_or("tuning", "gtr-standard");
    let t = ctx
        .data()
        .tunings
        .get(&id)
        .ok_or_else(|| GenError(format!("unknown tuning {id}")))?;
    let strings = t
        .strings
        .iter()
        .map(|s| Note::parse(s))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((id, strings))
}

fn targets(strings: &[Note], a4: f32) -> Vec<PitchTarget> {
    let n = strings.len() as u32;
    strings
        .iter()
        .enumerate()
        .map(|(i, s)| PitchTarget {
            name: s.name(),
            midi: s.midi(),
            freq: (s.freq(a4) * 100.0).round() / 100.0,
            string: Some(n - i as u32),
        })
        .collect()
}

fn pass_cents(ctx: &Ctx) -> (f64, f64) {
    let p = ctx.exercise.pass.as_ref();
    (
        p.and_then(|p| p.max_cents).unwrap_or(5.0),
        p.and_then(|p| p.hold_seconds).unwrap_or(1.0),
    )
}

pub fn tune(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let (id, strings) = tuning(ctx)?;
    let a4 = ctx.params.int_or("a4", 440) as f32;
    let (max_cents, hold) = pass_cents(ctx);
    let t = targets(&strings, a4);
    let mut m = Material::default();
    m.set("tuning", id.as_str());
    m.set("a4", a4 as f64);
    m.set("autoAdvance", ctx.params.bool_or("autoAdvance", true));
    Ok(Generated {
        skill: Some(format!("tune:{id}")),
        answer: Answer::Pitch {
            midi: t.iter().map(|x| x.midi).collect(),
            max_cents,
        },
        question: Some(Question::Pitch {
            targets: t,
            max_cents,
            hold_seconds: hold,
        }),
        material: m,
    })
}

pub fn identify_string(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let (id, strings) = tuning(ctx)?;
    let n = strings.len();
    let i = ctx.rng.below(n);
    let number = (n - i).to_string();
    let timbre = ctx.params.str_or("timbre", "guitar");
    let mut m = Material {
        notes: vec![note_event(strings[i], 0.0, 2.0, &timbre)],
        ..Default::default()
    };
    m.set("tuning", id.as_str());
    let options = strings
        .iter()
        .enumerate()
        .rev()
        .map(|(k, s)| Opt::text(format!("{} · {}", n - k, s.name())).with_id(&(n - k).to_string()))
        .collect();
    Ok(Generated {
        skill: Some(format!("string:{id}:{number}")),
        question: Some(Question::Choice { options }),
        answer: Answer::Choice { id: number },
        material: m,
    })
}

pub fn sharp_or_flat(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let lo = ctx.params.int_or("centsMin", 10) as f64;
    let hi = (ctx.params.int_or("centsMax", 40) as f64).max(lo);
    // descending staircase over the exercise; S8 makes it adaptive (2-down / 1-up)
    let items = ctx.exercise.items.unwrap_or(1).max(2) as f64;
    let cents = (hi - (hi - lo) * ctx.index as f64 / (items - 1.0))
        .max(lo)
        .round();
    let sharp = ctx.rng.chance(0.5);
    let (low, high) = if ctx.params.str_or("register", "mid") == "bass" {
        (33, 45)
    } else {
        (55, 67)
    };
    let midi = ctx.rng.range(low, high) as i32;
    let flats = ctx.rng.chance(0.5);
    let note = Note::place(crate::theory::spell_pc(midi, flats), midi);
    let timbre = ctx.params.str_or("timbre", "ep");
    let mut m = Material {
        notes: vec![
            note_event(note, 0.0, 1.5, &timbre),
            note_event(note, 2.0, 1.5, &timbre),
        ],
        ..Default::default()
    };
    m.set("detuneCents", if sharp { cents } else { -cents });
    m.set("detunedIndex", 1);
    let answer = if sharp { "sharp" } else { "flat" };
    Ok(Generated {
        skill: Some(format!("sharp-flat:{}", cents as i64)),
        question: Some(Question::Choice {
            options: vec![
                Opt::labelled("sharp", Some(loc("Crescente (più alto)", "Sharp (higher)"))),
                Opt::labelled("flat", Some(loc("Calante (più basso)", "Flat (lower)"))),
            ],
        }),
        answer: Answer::Choice { id: answer.into() },
        material: m,
    })
}

pub fn match_reference(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let (id, strings) = tuning(ctx)?;
    let a4 = ctx.params.int_or("a4", 440) as f32;
    let (max_cents, hold) = pass_cents(ctx);
    let i = ctx.rng.below(strings.len());
    let all = targets(&strings, a4);
    let target = all[i].clone();
    let mut m = Material {
        notes: vec![note_event(strings[i], 0.0, 2.0, "sine")],
        ..Default::default()
    };
    m.set("tuning", id.as_str());
    m.set("a4", a4 as f64);
    Ok(Generated {
        skill: Some(format!("match:{id}:{}", target.name)),
        answer: Answer::Pitch {
            midi: vec![target.midi],
            max_cents,
        },
        question: Some(Question::Pitch {
            targets: vec![target],
            max_cents,
            hold_seconds: hold,
        }),
        material: m,
    })
}
