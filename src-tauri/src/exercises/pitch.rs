//! `pitch.*` generators: intervals, interval comparison, scale degrees and riffs.
//! S8 adds the full style constraints (C-30…C-32) and the ear feedback.

use super::content::Localized;
use super::{
    Answer, ChordEvent, Ctx, GenError, Generated, Material, Opt, Question, gen_err, harmony,
    note_event,
};
use crate::theory::{Degree, Interval, Note, PitchClass};

pub fn loc(it: &str, en: &str) -> Localized {
    [
        ("it".to_string(), it.to_string()),
        ("en".to_string(), en.to_string()),
    ]
    .into_iter()
    .collect()
}

/// Lowest-note register per instrument for riffs (MIDI, inclusive): bass E1–E3,
/// ep C3–C5, guitar E2–E4. Intervals use register bands instead (`register_band`).
pub fn register(instrument: &str) -> (i32, i32) {
    match instrument {
        "bass" => (28, 52),
        "guitar" => (40, 64),
        _ => (48, 72),
    }
}

/// "mixed" picks one of the three timbres per item.
pub fn instrument(ctx: &mut Ctx, param: &str, fallback: &str) -> String {
    let i = ctx.params.str_or(param, fallback);
    if i == "mixed" {
        ctx.rng
            .pick(&["bass", "ep", "guitar"])
            .copied()
            .unwrap_or("ep")
            .to_string()
    } else {
        i
    }
}

pub fn interval_def(ctx: &Ctx, id: &str) -> Result<Interval, GenError> {
    let d = ctx
        .data()
        .intervals
        .get(id)
        .ok_or_else(|| GenError(format!("unknown interval {id}")))?;
    Ok(Interval::new(d.number, d.semitones))
}

/// Register bands for the lower note of an interval (owner, 2026-12-02: recognise
/// intervals in every register, practising in fixed ranges): low E1–E2, mid F2–G3,
/// high G#3–G4 (each at least an octave wide, so every tonic fits). Harmonic intervals
/// (both notes together) use E2–Eb3 as their low band: lower, the two
/// notes blur into one.
pub const REGISTERS: [&str; 3] = ["low", "mid", "high"];

pub fn register_band(band: &str, harmonic: bool) -> (i32, i32) {
    match band {
        "low" if harmonic => (40, 51),
        "low" => (28, 40),
        "high" => (56, 67),
        _ => (41, 55),
    }
}

/// Lower note: the key tonic in a register band picked per item from the `registers`
/// param (all three by default), so the same interval is heard low, in the middle and
/// high. The top note stays at or below G5.
fn lower_note(ctx: &mut Ctx, tonic: PitchClass, semis: i32, harmonic: bool) -> (Note, String) {
    let mut bands = ctx.params.strs("registers");
    bands.retain(|b| REGISTERS.contains(&b.as_str()));
    if bands.is_empty() {
        bands = REGISTERS.iter().map(|b| b.to_string()).collect();
    }
    let band = ctx
        .rng
        .pick(&bands)
        .cloned()
        .unwrap_or_else(|| "mid".into());
    let (low, high) = register_band(&band, harmonic);
    let high = high.min(79 - semis).max(low);
    let top = high;
    let mut candidates = Vec::new();
    let mut n = Note::at_or_above(tonic, low);
    while n.midi() <= top {
        candidates.push(n);
        n.octave += 1;
    }
    if candidates.is_empty() {
        // no tonic inside a narrow band: the nearest one below its top
        let mut n = Note::at_or_above(tonic, low);
        while n.midi() > top && n.midi() - 12 >= 28 {
            n.octave -= 1;
        }
        candidates.push(n);
    }
    (*ctx.rng.pick(&candidates).unwrap_or(&candidates[0]), band)
}

fn context_material(ctx: &mut Ctx, m: &mut Material, root: Note, inst: &str) {
    let context = ctx.params.str_or("context", "groove");
    m.set("context", context.as_str());
    m.set("instrument", inst);
    m.set("root", root.name());
    if context == "groove" {
        m.groove = ctx.params.opt_str("groove");
        m.bpm = Some(ctx.rng.range(84, 100) as f64);
    }
    if context == "drone" {
        m.groove = Some("click-quarters".into());
    }
}

/// Two notes as harmonic dyad, or melodic with an 'ee' / 'de-s' rhythm.
fn dyad(ctx: &mut Ctx, a: Note, b: Note, mode: &str, inst: &str, at: f64) -> Vec<super::NoteEvent> {
    match mode {
        "harmonic" => vec![note_event(a, at, 2.0, inst), note_event(b, at, 2.0, inst)],
        _ => {
            let second = *ctx.rng.pick(&[0.5, 0.75]).unwrap_or(&0.5);
            let (first, then) = if mode == "desc" { (b, a) } else { (a, b) };
            vec![
                note_event(first, at, second, inst),
                note_event(then, at + second, 1.0, inst),
            ]
        }
    }
}

pub fn interval(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let set = ctx.params.strs("set");
    let id = ctx
        .rng
        .pick(&set)
        .cloned()
        .ok_or_else(|| GenError("empty interval set".into()))?;
    let iv = interval_def(ctx, &id)?;
    let modes = ctx.params.strs("modes");
    let mode = ctx
        .rng
        .pick(&modes)
        .cloned()
        .unwrap_or_else(|| "asc".into());
    let inst = instrument(ctx, "instrument", "bass");
    let (tonic, _, key) = ctx.key("keys")?;
    let (lower, band) = lower_note(ctx, tonic, iv.semitones, mode == "harmonic");
    let upper = lower.transpose(iv, true);
    let mut m = Material {
        key: Some(key),
        ..Default::default()
    };
    context_material(ctx, &mut m, lower, &inst);
    m.notes = dyad(ctx, lower, upper, &mode, &inst, 0.0);
    m.set("mode", mode.as_str());
    m.set("interval", id.as_str());
    m.set("register", band.as_str());
    if ctx.params.str_or("answer", "names") == "names-and-notes" {
        m.set("noteNames", vec![lower.name(), upper.name()]);
    }
    Ok(Generated {
        skill: Some(format!("interval:{id}")),
        question: Some(Question::Choice {
            options: set.iter().map(Opt::text).collect(),
        }),
        answer: Answer::Choice { id },
        material: m,
    })
}

pub fn interval_compare(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let mut set: Vec<(String, Interval)> = ctx
        .params
        .strs("set")
        .into_iter()
        .map(|id| interval_def(ctx, &id).map(|iv| (id, iv)))
        .collect::<Result<_, _>>()?;
    if set.len() < 2 {
        return gen_err("interval_compare needs at least two intervals");
    }
    set.sort_by_key(|(_, iv)| iv.semitones);
    // neighbours in the set train fine discrimination; 1 in 5 items is "same"
    let i = ctx.rng.below(set.len() - 1);
    let (a, b) = if ctx.rng.chance(0.2) {
        (set[i].clone(), set[i].clone())
    } else if ctx.rng.chance(0.5) {
        (set[i].clone(), set[i + 1].clone())
    } else {
        (set[i + 1].clone(), set[i].clone())
    };
    let answer = match a.1.semitones.cmp(&b.1.semitones) {
        std::cmp::Ordering::Greater => "first",
        std::cmp::Ordering::Less => "second",
        std::cmp::Ordering::Equal => "same",
    };
    let modes = ctx.params.strs("modes");
    let mode = ctx
        .rng
        .pick(&modes)
        .cloned()
        .unwrap_or_else(|| "asc".into());
    let inst = "bass".to_string();
    let (tonic, _, key) = ctx.key("keys")?;
    let widest = a.1.semitones.max(b.1.semitones);
    let (root, band) = lower_note(ctx, tonic, widest, mode == "harmonic");
    let mut m = Material {
        key: Some(key),
        ..Default::default()
    };
    context_material(ctx, &mut m, root, &inst);
    let mut notes = dyad(ctx, root, root.transpose(a.1, true), &mode, &inst, 0.0);
    notes.extend(dyad(
        ctx,
        root,
        root.transpose(b.1, true),
        &mode,
        &inst,
        4.0,
    ));
    m.notes = notes;
    m.set("intervals", vec![a.0.clone(), b.0.clone()]);
    m.set("register", band.as_str());
    m.set("mode", mode.as_str());
    Ok(Generated {
        skill: Some(format!("interval-compare:{}-{}", a.0, b.0)),
        question: Some(Question::Choice {
            options: vec![
                Opt::labelled(
                    "first",
                    Some(loc("Il primo è più ampio", "The first is wider")),
                ),
                Opt::labelled(
                    "second",
                    Some(loc("Il secondo è più ampio", "The second is wider")),
                ),
                Opt::labelled("same", Some(loc("Sono uguali", "They are the same"))),
            ],
        }),
        answer: Answer::Choice { id: answer.into() },
        material: m,
    })
}

/// Vamp chord quality that establishes a scale's tonic.
pub fn tonic_quality(scale: &str) -> &'static str {
    match scale {
        "mixolydian" => "dom7",
        "major" | "major-penta" => "maj7",
        _ => "m7",
    }
}

pub fn scale_degree(ctx: &mut Ctx) -> Result<Generated, GenError> {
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
        return gen_err(format!("degree {d} not in scale {scale}"));
    }
    let deg_id = ctx
        .rng
        .pick(&degrees)
        .cloned()
        .unwrap_or_else(|| "1".into());
    let deg = Degree::parse(&deg_id)?;
    let (tonic, _, key) = ctx.key("keys")?;
    let tonic_note = Note::at_or_above(tonic, 48);
    let target = tonic_note.transpose(deg.interval(), true);
    let quality = tonic_quality(&scale);
    let chord = harmony::chord_on(ctx, tonic, quality, None)?;
    let groove = ctx.params.opt_str("groove");
    let (meter, shape) = super::bass::groove_shape(ctx, groove.as_deref());
    let mut m = Material {
        key: Some(key),
        scale: Some(scale.clone()),
        groove,
        meter,
        bpm: Some(shape.pulse_bpm(ctx.rng.range(84, 100) as f64)),
        bars: Some(3),
        ..Default::default()
    };
    m.set("context", ctx.params.str_or("context", "groove"));
    m.chords = vec![ChordEvent {
        start: 0.0,
        dur: 3.0 * shape.beats,
        ..harmony::chord_event(ctx, &chord, None, 48)
    }];
    // target on a strong 16th of bar 3 (its downbeat or the next 8th)
    let at = 2.0 * shape.beats + *ctx.rng.pick(&[0.0, 0.5]).unwrap_or(&0.0);
    m.notes = vec![note_event(target, at, 1.0, "ep")];
    Ok(Generated {
        skill: Some(format!("degree:{scale}:{deg_id}")),
        question: Some(Question::Choice {
            options: degrees.iter().map(Opt::text).collect(),
        }),
        answer: Answer::Choice { id: deg_id },
        material: m,
    })
}

/// Scale tones over two octaves from `low`, as (note, degree name).
pub fn scale_tones(
    tonic: PitchClass,
    degrees: &[String],
    low: i32,
) -> Result<Vec<(Note, String)>, GenError> {
    let base = Note::at_or_above(tonic, low);
    let mut out = Vec::new();
    for oct in 0..2 {
        for d in degrees {
            let deg = Degree::parse(d)?;
            let mut n = base.transpose(deg.interval(), true);
            n.octave += oct;
            out.push((n, d.clone()));
        }
    }
    out.sort_by_key(|(n, _)| n.midi());
    Ok(out)
}

/// Chord tones of the tonic vamp that a riff may end on (C-31).
fn is_chord_tone(degree: &str) -> bool {
    matches!(degree, "1" | "b3" | "3" | "5" | "b7")
}

fn riff_line(
    ctx: &mut Ctx,
    tones: &[(Note, String)],
    n: usize,
    max_leap: i32,
    avoid_last: Option<i32>,
) -> Vec<(Note, String)> {
    // start on a chord tone in the lower octave
    let starts: Vec<usize> = (0..tones.len() / 2)
        .filter(|i| is_chord_tone(&tones[*i].1))
        .collect();
    let mut idx = *ctx.rng.pick(&starts).unwrap_or(&0);
    let mut line = vec![tones[idx].clone()];
    for k in 1..n {
        let last = k == n - 1;
        let mut cands: Vec<(usize, f64)> = Vec::new();
        for (j, (note, deg)) in tones.iter().enumerate() {
            if j == idx {
                continue;
            }
            let leap = (note.midi() - tones[idx].0.midi()).abs();
            if leap > max_leap {
                continue;
            }
            if last && (!is_chord_tone(deg) || Some(note.midi()) == avoid_last) {
                continue;
            }
            let steps = (j as i32 - idx as i32).abs();
            // step 0.6, third 0.25, larger 0.15
            let w = match steps {
                1 => 0.6,
                2 => 0.25,
                _ => 0.15,
            };
            cands.push((j, w));
        }
        if cands.is_empty() {
            // fall back to the nearest chord tone
            cands = tones
                .iter()
                .enumerate()
                .filter(|(j, (_, d))| *j != idx && is_chord_tone(d))
                .map(|(j, _)| (j, 1.0))
                .collect();
        }
        let weights: Vec<f64> = cands.iter().map(|c| c.1).collect();
        idx = cands[ctx.rng.weighted(&weights)].0;
        line.push(tones[idx].clone());
    }
    line
}

/// Onsets (16th slots in one bar of `steps`) for `n` notes, starting on 1.
fn riff_rhythm(ctx: &mut Ctx, n: usize, steps: u32) -> Vec<u32> {
    let mut slots = vec![0u32];
    let pool: Vec<u32> = (1..steps).collect();
    let n = n.min(steps as usize);
    while slots.len() < n {
        // eighths are twice as likely as off-16ths
        let weights: Vec<f64> = pool
            .iter()
            .map(|s| {
                if slots.contains(s) {
                    0.0
                } else if s % 2 == 0 {
                    2.0
                } else {
                    1.0
                }
            })
            .collect();
        slots.push(pool[ctx.rng.weighted(&weights)]);
    }
    slots.sort_unstable();
    slots
}

pub fn riff(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let scale = ctx.params.str("scale")?;
    let degrees = ctx
        .data()
        .scales
        .get(&scale)
        .ok_or_else(|| GenError(format!("unknown scale {scale}")))?
        .degrees
        .clone();
    let lo = ctx.params.int_or("lengthMin", 3).max(2) as usize;
    let hi = (ctx.params.int_or("lengthMax", 5).max(lo as i64)) as usize;
    let n = ctx.rng.range(lo as i64, hi as i64) as usize;
    let max_leap = ctx.params.int_or("maxLeap", 7) as i32;
    let inst = ctx.params.str_or("instrument", "bass");
    let (tonic, _, key) = ctx.key("keys")?;
    let (low, _) = register(&inst);
    let tones = scale_tones(tonic, &degrees, low)?;
    let call_response = ctx.params.bool_or("callResponse", false);
    let groove = ctx.params.opt_str("groove");
    let (meter, shape) = super::bass::groove_shape(ctx, groove.as_deref());
    let steps = shape.steps() as u32;
    let rhythm = riff_rhythm(ctx, n, steps);
    let mut line = riff_line(ctx, &tones, n, max_leap, None);
    let bars = if call_response { 2 } else { 1 };
    if call_response {
        // bar 2: same rhythm, new contour and another final note (C-32)
        let last = line.last().map(|(n, _)| n.midi());
        line.extend(riff_line(ctx, &tones, n, max_leap, last));
    }
    let mut notes = Vec::new();
    let step = shape.step_beats();
    for (k, (note, _)) in line.iter().enumerate() {
        let bar = (k / n) as f64;
        let slot = rhythm[k % n];
        let next = rhythm.get(k % n + 1).copied().unwrap_or(steps);
        let start = bar * shape.beats + slot as f64 * step;
        // riff notes are short (at most an 8th) so the phrase breathes (C-31: a rest)
        let len = (next - slot).min(2);
        notes.push(note_event(*note, start, len as f64 * step * 0.9, &inst));
    }
    let answer_kind = ctx.params.str_or("answer", "degrees");
    let expected: Vec<String> = line
        .iter()
        .map(|(note, d)| {
            if answer_kind == "names" {
                note.pc.name()
            } else {
                d.clone()
            }
        })
        .collect();
    let quality = tonic_quality(&scale);
    let chord = harmony::chord_on(ctx, tonic, quality, None)?;
    let mut m = Material {
        key: Some(key),
        scale: Some(scale.clone()),
        groove,
        meter,
        bpm: Some(shape.pulse_bpm(ctx.rng.range(80, 96) as f64)),
        bars: Some(bars),
        notes,
        ..Default::default()
    };
    m.chords = vec![ChordEvent {
        start: 0.0,
        dur: shape.beats * bars as f64,
        ..harmony::chord_event(ctx, &chord, None, 48)
    }];
    m.rhythm = rhythm.iter().map(|s| s.to_string()).collect();
    m.set("instrument", inst.as_str());
    m.set("callResponse", call_response);
    Ok(Generated {
        skill: Some(format!("riff:{scale}")),
        question: Some(Question::Notes {
            count: expected.len(),
            input: answer_kind,
            rhythm_given: ctx.params.bool_or("rhythmGiven", false),
        }),
        answer: Answer::Notes {
            notes: expected,
            strict_octave: false,
        },
        material: m,
    })
}
