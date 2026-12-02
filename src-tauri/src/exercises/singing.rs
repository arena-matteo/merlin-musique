//! Singing items (D-06, S9): sing back a note, the top of an interval or a scale
//! degree into the microphone. The pitch comes from the tuner analysis (`dsp::pitch`);
//! the item is right when the sung pitch is within ±`max_cents` (default 35) of the
//! target, in any octave (every voice sings in its own register), held for
//! `hold_seconds` (default 0.3 s). Singing items can be skipped in the view ("Non posso
//! cantare ora") without counting as wrong.

use super::pitch::interval_def;
use super::{
    Answer, ChordEvent, Ctx, GenError, Generated, Material, PitchTarget, Question, harmony,
    note_event,
};
use crate::theory::{Degree, Note};

/// Reference notes sit between C3 and G4 (playback); sung answers count in any octave.
const LOW: i32 = 48;
const HIGH: i32 = 67;

fn pass_of(ctx: &Ctx) -> (f64, f64) {
    let p = ctx.exercise.pass.as_ref();
    (
        p.and_then(|p| p.max_cents).unwrap_or(35.0),
        p.and_then(|p| p.hold_seconds).unwrap_or(0.3),
    )
}

fn target(n: Note) -> PitchTarget {
    PitchTarget {
        name: n.name(),
        midi: n.midi(),
        freq: (n.freq(440.0) * 100.0).round() / 100.0,
        string: None,
    }
}

fn sung(ctx: &Ctx, mut m: Material, t: Note, skill: String) -> Generated {
    let (max_cents, hold) = pass_of(ctx);
    m.set("singing", true);
    m.set("anyOctave", true);
    m.set("holdSeconds", hold);
    m.set("target", t.name());
    Generated {
        skill: Some(skill),
        question: Some(Question::Pitch {
            targets: vec![target(t)],
            max_cents,
            hold_seconds: hold,
        }),
        answer: Answer::Pitch {
            midi: vec![t.midi()],
            max_cents,
        },
        material: m,
    }
}

/// Hear a note, sing it back.
pub fn sing_note(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let (tonic, _, key) = ctx.key("keys")?;
    let mut n = Note::at_or_above(tonic, LOW);
    if ctx.rng.chance(0.5) && n.midi() + 12 <= HIGH {
        n.octave += 1;
    }
    let mut m = Material {
        key: Some(key),
        bpm: Some(90.0),
        notes: vec![note_event(n, 0.0, 2.0, "ep")],
        ..Default::default()
    };
    m.set("context", "dry");
    Ok(sung(ctx, m, n, format!("sing:note:{}", n.pc.name())))
}

/// Hear the lower note, sing the upper one.
pub fn sing_interval(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let set = ctx.params.strs("set");
    let id = ctx
        .rng
        .pick(&set)
        .cloned()
        .ok_or_else(|| GenError("empty interval set".into()))?;
    let iv = interval_def(ctx, &id)?;
    let (tonic, _, key) = ctx.key("keys")?;
    let mut root = Note::at_or_above(tonic, LOW);
    while root.midi() + iv.semitones > HIGH && root.midi() - 12 >= 40 {
        root.octave -= 1;
    }
    let top = root.transpose(iv, true);
    let mut m = Material {
        key: Some(key),
        bpm: Some(90.0),
        notes: vec![note_event(root, 0.0, 2.0, "ep")],
        ..Default::default()
    };
    m.set("context", "dry");
    m.set("interval", id.as_str());
    m.set("root", root.name());
    Ok(sung(ctx, m, top, format!("sing:interval:{id}")))
}

/// Hear the key (a tonic vamp), sing a degree of the scale.
pub fn sing_scale_degree(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let scale = ctx.params.str("scale")?;
    let sdef = ctx
        .data()
        .scales
        .get(&scale)
        .ok_or_else(|| GenError(format!("unknown scale {scale}")))?
        .clone();
    let mut degrees = ctx.params.strs("degrees");
    if degrees.is_empty() {
        degrees = sdef.degrees.clone();
    }
    if let Some(d) = degrees.iter().find(|d| !sdef.degrees.contains(d)) {
        return Err(GenError(format!("degree {d} not in scale {scale}")));
    }
    let deg_id = ctx
        .rng
        .pick(&degrees)
        .cloned()
        .unwrap_or_else(|| "1".into());
    let deg = Degree::parse(&deg_id)?;
    let (tonic, _, key) = ctx.key("keys")?;
    let t = Note::at_or_above(tonic, LOW).transpose(deg.interval(), true);
    let chord = harmony::chord_on(ctx, tonic, super::pitch::tonic_quality(&scale), None)?;
    let groove = ctx.params.opt_str("groove");
    let (meter, shape) = super::bass::groove_shape(ctx, groove.as_deref());
    let mut m = Material {
        key: Some(key),
        scale: Some(scale.clone()),
        groove,
        meter,
        bpm: Some(shape.pulse_bpm(ctx.rng.range(84, 100) as f64)),
        bars: Some(2),
        ..Default::default()
    };
    m.chords = vec![ChordEvent {
        start: 0.0,
        dur: 2.0 * shape.beats,
        ..harmony::chord_event(ctx, &chord, None, 48)
    }];
    m.set("context", ctx.params.str_or("context", "groove"));
    m.set("degree", deg_id.as_str());
    Ok(sung(ctx, m, t, format!("sing:degree:{scale}:{deg_id}")))
}

#[cfg(test)]
mod tests {
    use super::super::content::{Content, Exercise, repo_content_dir};
    use super::super::score::{ScoreContext, score};
    use super::super::{Item, UserAnswer, generate, item_count};
    use super::*;
    use std::sync::OnceLock;

    fn content() -> &'static Content {
        static C: OnceLock<Content> = OnceLock::new();
        C.get_or_init(|| Content::load(&repo_content_dir()).expect("bundled content loads"))
    }

    fn singing_items() -> Vec<(Item, &'static Exercise)> {
        let c = content();
        let mut out = Vec::new();
        for (_, lesson) in c.lessons() {
            for ex in &lesson.exercises {
                if !ex.kind.starts_with("sing_") {
                    continue;
                }
                for salt in 0..6 {
                    for i in 0..item_count(ex) {
                        out.push((generate(c, lesson, ex, i, salt).unwrap(), ex));
                    }
                }
            }
        }
        out
    }

    fn hz(midi: f64) -> f64 {
        440.0 * 2f64.powf((midi - 69.0) / 12.0)
    }

    fn sing(item: &Item, ex: &Exercise, midi: f64, held: f64) -> super::super::score::Score {
        let a = UserAnswer::Pitch {
            freqs: vec![hz(midi)],
            held_seconds: held,
        };
        score(item, ex, &a, &ScoreContext::default()).unwrap()
    }

    #[test]
    fn exercises_singing_items_in_every_kind() {
        let items = singing_items();
        for kind in ["sing_note", "sing_interval", "sing_scale_degree"] {
            assert!(
                items.iter().any(|(i, _)| i.kind == kind),
                "no {kind} item in the content"
            );
        }
        for (it, _) in &items {
            let Answer::Pitch { midi, max_cents } = &it.answer else {
                panic!("{}", it.id)
            };
            assert_eq!(*max_cents, 35.0);
            assert!(
                (LOW - 12..=HIGH + 12).contains(&midi[0]),
                "{}: {midi:?}",
                it.id
            );
            assert_eq!(it.material.extra["singing"], true);
        }
    }

    #[test]
    fn exercises_singing_any_octave_within_35_cents_held() {
        for (it, ex) in singing_items() {
            let Answer::Pitch { midi, .. } = &it.answer else {
                panic!()
            };
            let m = midi[0] as f64;
            // in tune, an octave up or down (another voice), 20 cents off: right
            for sung_midi in [m, m + 12.0, m - 12.0, m + 0.2, m - 12.2] {
                let s = sing(&it, ex, sung_midi, 0.4);
                assert!(s.correct, "{} sung {sung_midi}: {:?}", it.id, s.details);
            }
            // 50 cents sharp: wrong, with the "too sharp" tip
            let s = sing(&it, ex, m + 0.5, 0.4);
            assert!(!s.correct);
            assert_eq!(s.feedback[0].code, "sing.too_sharp");
            // a semitone off is another note
            assert!(!sing(&it, ex, m - 1.0, 0.4).correct);
            // in tune but not held long enough
            let s = sing(&it, ex, m, 0.1);
            assert!(!s.correct);
            assert_eq!(s.feedback[0].code, "sing.not_held");
        }
    }

    #[test]
    fn exercises_singing_interval_target_is_spelled_from_the_root() {
        let c = content();
        let (_, lesson) = c
            .lessons()
            .into_iter()
            .find(|(_, l)| l.exercises.iter().any(|e| e.kind == "sing_interval"))
            .unwrap();
        let ex = lesson
            .exercises
            .iter()
            .find(|e| e.kind == "sing_interval")
            .unwrap();
        let mut ex2: Exercise = ex.clone();
        let g = ex2.generator.as_mut().unwrap();
        g.params.insert("set".into(), serde_json::json!(["m3"]));
        g.params.insert("keys".into(), serde_json::json!(["Eb"]));
        let it = generate(c, lesson, &ex2, 0, 1).unwrap();
        // a minor third above Eb is Gb, not F#
        assert_eq!(&it.material.extra["target"].as_str().unwrap()[..2], "Gb");
    }
}
