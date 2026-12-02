//! `bass.*` generators: bass lines from templates over a progression (C-10…C-13).
//! Template tokens per 16th: a degree of the chord ("1", "b3", "5", "8"…), "."
//! rest, "-" hold the previous note, "x" dead note, "ca" chromatic approach.

use super::ear::BarShape;
use super::{
    Answer, ChordEvent, Ctx, GenError, Generated, Material, NoteEvent, Question, gen_err, harmony,
};
use crate::theory::{Degree, Interval, Note, PitchClass};

/// Lowest root per instrument: E1 on a 4-string, B0 on a 5-string; notes stay ≤ G3 (C-12).
fn register(instrument: &str) -> (i32, i32) {
    if instrument == "bass5" {
        (23, 55)
    } else {
        (28, 55)
    }
}

fn scale_pcs(
    ctx: &Ctx,
    scale: Option<&str>,
    tonic: PitchClass,
) -> Result<Option<Vec<PitchClass>>, GenError> {
    let Some(scale) = scale else { return Ok(None) };
    let def = ctx
        .data()
        .scales
        .get(scale)
        .ok_or_else(|| GenError(format!("unknown scale {scale}")))?;
    Ok(Some(
        def.degrees
            .iter()
            .map(|d| Degree::parse(d).map(|d| d.in_key(tonic)))
            .collect::<Result<_, _>>()?,
    ))
}

/// Nearest scale tone to `midi` (ties go down), spelled from the scale.
fn nearest_in_scale(scale: &[PitchClass], midi: i32) -> (PitchClass, i32) {
    let mut best = (scale[0], midi);
    let mut best_d = i32::MAX;
    for pc in scale {
        for cand in [
            midi - 6,
            midi - 5,
            midi - 4,
            midi - 3,
            midi - 2,
            midi - 1,
            midi,
            midi + 1,
            midi + 2,
            midi + 3,
            midi + 4,
            midi + 5,
            midi + 6,
        ] {
            if cand.rem_euclid(12) == pc.pc() {
                let d = (cand - midi).abs() * 2 + i32::from(cand > midi);
                if d < best_d {
                    best_d = d;
                    best = (*pc, cand);
                }
            }
        }
    }
    best
}

fn place(pc: PitchClass, midi: i32) -> Note {
    let mut n = Note::place(pc, midi);
    while n.midi() < midi {
        n.octave += 1;
    }
    while n.midi() > midi {
        n.octave -= 1;
    }
    n
}

/// Render the bass under `chords` with one template (picked per item from `templates`).
/// Templates are one 4/4 bar of 16ths; in other meters (D-15) the bar takes the first
/// steps of the template (7/8: 14 16ths) or adds rests after it (5/4: 20).
/// The material loops, so the last bar leads into the first chord again.
pub fn render_with_scale(
    ctx: &mut Ctx,
    chords: &[ChordEvent],
    templates: &[String],
    tonic: PitchClass,
    instrument: &str,
    scale: Option<&str>,
    shape: BarShape,
) -> Result<Vec<NoteEvent>, GenError> {
    let tid = ctx
        .rng
        .pick(templates)
        .cloned()
        .ok_or_else(|| GenError("no bass templates".into()))?;
    let steps: Vec<String> = ctx
        .data()
        .templates
        .get(&tid)
        .ok_or_else(|| GenError(format!("unknown bass template {tid}")))?
        .steps
        .split_whitespace()
        .map(str::to_string)
        .collect();
    if steps.len() != 16 {
        return gen_err(format!(
            "bass template {tid}: {} steps, expected 16",
            steps.len()
        ));
    }
    let scale = scale_pcs(ctx, scale, tonic)?;
    let (low, high) = register(instrument);
    let mut out: Vec<NoteEvent> = Vec::new();
    let total = chords.iter().map(|c| c.dur).sum::<f64>();
    let total_bars = (total / shape.beats - 1e-9).ceil().max(1.0) as usize;
    let n_steps = shape.steps();
    let step = shape.step_beats();
    let bar_steps: Vec<String> = (0..n_steps)
        .map(|k| steps.get(k).cloned().unwrap_or_else(|| ".".into()))
        .collect();
    let last = n_steps - 1;
    let chord_at = |beat: f64| {
        // past the end the loop starts again on the first chord
        let beat = if beat >= total - 1e-9 {
            beat - total
        } else {
            beat
        };
        chords
            .iter()
            .find(|c| beat >= c.start - 1e-9 && beat < c.start + c.dur - 1e-9)
            .or_else(|| chords.last())
    };
    // the note the bass plays for a chord: its slash bass, else its root (C-10)
    let bass_pc = |c: &ChordEvent| PitchClass::parse(c.bass.as_deref().unwrap_or(&c.root));
    for bar in 0..total_bars {
        let bar_start = bar as f64 * shape.beats;
        for (slot, tok) in bar_steps.iter().enumerate() {
            let at = bar_start + slot as f64 * step;
            let Some(ch) = chord_at(at) else { continue };
            let root_pc = bass_pc(ch)?;
            let root = Note::at_or_above(root_pc, low);
            let change = (at - ch.start).abs() < 1e-9;
            let tok = tok.trim_end_matches('-');
            let tied_in = slot == 0
                && bar > 0
                && bar_steps[last] != "."
                && bar_steps[last] != "-"
                && tok.is_empty();
            let tok = match tok {
                // C-10: the root on beat 1 of every chord change
                "." if change => "1",
                "" if change && !tied_in => "1",
                t => t,
            };
            match tok {
                "." => {}
                "" => {
                    // "-": hold the previous note one more 16th
                    if let Some(prev) = out.last_mut() {
                        prev.dur += step;
                    }
                }
                "x" => {
                    let midi = out.last().map(|n| n.midi).unwrap_or(root.midi());
                    out.push(NoteEvent {
                        start: at,
                        dur: step,
                        midi,
                        name: "x".into(),
                        voice: "bass-dead".into(),
                    });
                }
                "ca" => {
                    // chromatic approach from below into the next bar's bass note
                    let next = chord_at(bar_start + shape.beats).unwrap_or(ch);
                    let target_pc = bass_pc(next)?;
                    let target = Note::at_or_above(target_pc, low);
                    let n = target.transpose(Interval::new(2, 1), false);
                    let n = if n.midi() < low {
                        target.transpose(Interval::new(2, 1), true)
                    } else {
                        n
                    };
                    out.push(super::note_event(n, at, step, "bass"));
                }
                deg => {
                    let d = Degree::parse(deg)?;
                    let mut n = root.transpose(d.interval(), true);
                    if let Some(sc) = &scale
                        && !sc.iter().any(|p| p.pc() == n.pc.pc())
                        && d.number != 1
                    {
                        let (pc, midi) = nearest_in_scale(sc, n.midi());
                        n = place(pc, midi);
                    }
                    while n.midi() > high {
                        n.octave -= 1;
                    }
                    while n.midi() < low {
                        n.octave += 1;
                    }
                    out.push(super::note_event(n, at, step, "bass"));
                }
            }
        }
    }
    Ok(out)
}

pub fn render(
    ctx: &mut Ctx,
    chords: &[ChordEvent],
    templates: &[String],
    tonic: PitchClass,
    instrument: &str,
) -> Result<Vec<NoteEvent>, GenError> {
    render_with_scale(
        ctx,
        chords,
        templates,
        tonic,
        instrument,
        None,
        BarShape::FOUR_FOUR,
    )
}

/// The groove of an item and its bar shape (meter of the groove pattern, D-15).
pub fn groove_shape(ctx: &Ctx, groove: Option<&str>) -> (Option<String>, BarShape) {
    let meter = groove
        .and_then(|g| ctx.data().patterns.get(g))
        .map(|p| p.meter.clone());
    let shape = BarShape::of_meter(ctx.data(), meter.as_deref());
    (meter, shape)
}

fn line_material(ctx: &mut Ctx) -> Result<(Material, PitchClass), GenError> {
    let templates = ctx.params.strs("templates");
    let scale = ctx.params.opt_str("scale");
    let (tonic, _, key) = ctx.key("keys")?;
    let progression = ctx.params.str_or("progression", "vamp-i7");
    let groove = ctx
        .params
        .opt_str("groove")
        .or_else(|| Some("funk-sparse".into()));
    let (meter, shape) = groove_shape(ctx, groove.as_deref());
    let chords = harmony::progression_chords_in(ctx, &progression, tonic, shape)?;
    let instrument = ctx.params.str_or("instrument", "bass4");
    let notes = render_with_scale(
        ctx,
        &chords,
        &templates,
        tonic,
        &instrument,
        scale.as_deref(),
        shape,
    )?;
    let total: f64 = chords.iter().map(|c| c.dur).sum();
    let mut m = Material {
        key: Some(key),
        scale,
        groove,
        meter,
        bpm: Some(shape.pulse_bpm(ctx.bpm("bpmMin", "bpmMax", (80, 96)))),
        bars: Some((total / shape.beats).ceil() as u32),
        notes,
        chords,
        ..Default::default()
    };
    m.set("instrument", instrument.as_str());
    m.set("progression", progression.as_str());
    Ok((m, tonic))
}

pub fn line(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let (m, _) = line_material(ctx)?;
    Ok(Generated {
        skill: None,
        question: Some(Question::Info),
        answer: Answer::None,
        material: m,
    })
}

pub fn dictation(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let (mut m, tonic) = line_material(ctx)?;
    let answer_kind = ctx.params.str_or("answer", "degrees");
    let strict = ctx.params.bool_or("strictOctave", false);
    let mut expected = Vec::new();
    for n in m.notes.iter().filter(|n| n.voice == "bass") {
        let note = Note::parse(&n.name)?;
        expected.push(match answer_kind.as_str() {
            "names" if strict => note.name(),
            "names" => note.pc.name(),
            _ => Degree::of(note.pc, tonic).name(),
        });
    }
    m.set("plays", 3);
    Ok(Generated {
        skill: m
            .extra
            .get("progression")
            .and_then(|p| p.as_str())
            .map(|p| format!("bassline:{p}")),
        question: Some(Question::Notes {
            count: expected.len(),
            input: answer_kind,
            rhythm_given: ctx.params.bool_or("rhythmGiven", false),
        }),
        answer: Answer::Notes {
            notes: expected,
            strict_octave: strict,
        },
        material: m,
    })
}
