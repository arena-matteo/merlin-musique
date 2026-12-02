//! `harmony.*` generators: single chords, named voicings and progressions.
//! Chords are spelled from their numeral and quality (C-23); S8 adds C-20…C-24
//! style checks and the ear feedback.

use super::content::{ChordRef, VoicingDef};
use super::ear::BarShape;
use super::{
    Answer, ChordEvent, Ctx, GenError, Generated, Material, Opt, Question, bass, gen_err, pitch,
};
use crate::theory::{Chord, Degree, Note, Numeral, PitchClass, spell_pc};

/// Chord of `quality` (harmony.json id) on `root`, optional slash bass.
pub fn chord_on(
    ctx: &Ctx,
    root: PitchClass,
    quality: &str,
    bass: Option<PitchClass>,
) -> Result<Chord, GenError> {
    let q = ctx
        .data()
        .qualities
        .get(quality)
        .ok_or_else(|| GenError(format!("unknown quality {quality}")))?;
    Ok(Chord::build(root, quality, &q.intervals, bass)?)
}

/// Chord for a progression entry in the key of `tonic`; slash bass is a key degree.
pub fn chord_from_ref(ctx: &Ctx, tonic: PitchClass, r: &ChordRef) -> Result<Chord, GenError> {
    let n = Numeral::parse(r.numeral())?;
    let root = n.root(tonic);
    let bass = r
        .bass()
        .map(|d| Degree::parse(d).map(|d| d.in_key(tonic)))
        .transpose()?;
    chord_on(ctx, root, n.quality()?, bass)
}

pub fn symbol(ctx: &Ctx, chord: &Chord) -> String {
    let suffix = ctx
        .data()
        .qualities
        .get(&chord.quality)
        .map(|q| q.suffix.as_str())
        .unwrap_or("");
    chord.symbol(suffix)
}

/// Semitone offsets of the chord tones (close position, root first).
fn close_offsets(ctx: &Ctx, quality: &str) -> Vec<i32> {
    ctx.data()
        .qualities
        .get(quality)
        .map(|q| {
            q.intervals
                .iter()
                .filter_map(|i| ctx.data().intervals.get(i).map(|d| d.semitones))
                .collect()
        })
        .unwrap_or_default()
}

/// Spell sounding MIDI notes against the chord (chord tones first, then key preference).
pub fn spell_voicing(chord: &Chord, midi: &[i32], prefer_flats: bool) -> Vec<Note> {
    midi.iter()
        .map(|m| {
            let pc = chord
                .spell(*m)
                .unwrap_or_else(|| spell_pc(*m, prefer_flats));
            // octave follows the letter: B#3 sounds as C4
            let mut n = Note::place(pc, *m);
            while n.midi() < *m {
                n.octave += 1;
            }
            while n.midi() > *m {
                n.octave -= 1;
            }
            n
        })
        .collect()
}

/// Chord event with a close voicing whose root is at or above `low`.
pub fn chord_event(ctx: &Ctx, chord: &Chord, numeral: Option<&str>, low: i32) -> ChordEvent {
    let root = Note::at_or_above(chord.root, low).midi();
    let midi: Vec<i32> = close_offsets(ctx, &chord.quality)
        .iter()
        .map(|o| root + o)
        .collect();
    event_with(ctx, chord, numeral, &midi)
}

pub fn event_with(ctx: &Ctx, chord: &Chord, numeral: Option<&str>, midi: &[i32]) -> ChordEvent {
    let flats = chord.root.alter < 0;
    ChordEvent {
        start: 0.0,
        dur: 4.0,
        numeral: numeral.map(str::to_string),
        symbol: symbol(ctx, chord),
        root: chord.root.name(),
        quality: chord.quality.clone(),
        tones: chord.tones.iter().map(|t| t.name()).collect(),
        voicing: spell_voicing(chord, midi, flats)
            .iter()
            .map(|n| n.name())
            .collect(),
        voicing_midi: midi.to_vec(),
        bass: chord.bass.filter(|b| *b != chord.root).map(|b| b.name()),
    }
}

fn voicing_midi(root_midi: i32, v: &VoicingDef, inversion: usize) -> Vec<i32> {
    let mut m: Vec<i32> = v.offsets.iter().map(|o| root_midi + o).collect();
    for _ in 0..inversion.min(m.len().saturating_sub(1)) {
        // rotate the lowest tone up an octave
        m.sort_unstable();
        let low = m.remove(0);
        m.push(low + 12);
    }
    m.sort_unstable();
    m
}

fn voicings_for<'a>(
    ctx: &'a Ctx,
    quality: &str,
    instrument: &str,
) -> Vec<(&'a String, &'a VoicingDef)> {
    ctx.data()
        .voicings
        .iter()
        .filter(|(_, v)| {
            v.quality == quality && (v.instrument == "any" || v.instrument == instrument)
        })
        .collect()
}

fn accidentals(c: &Chord) -> i32 {
    c.tones.iter().map(|t| t.alter.abs() as i32).sum()
}

/// C-23 for chords on their own: when one of `qualities` on `root` needs a double
/// accidental, the enharmonic root with fewer accidentals in total spells them
/// (Ebm7b5 → D#m7b5). Symbol answers pass every option's quality, so all options share
/// one root.
pub fn simpler_root(
    ctx: &Ctx,
    root: PitchClass,
    qualities: &[String],
) -> Result<PitchClass, GenError> {
    let cost = |r: PitchClass| -> Result<(bool, i32), GenError> {
        let mut doubles = false;
        let mut total = 0;
        for q in qualities {
            let c = chord_on(ctx, r, q, None)?;
            doubles |= c.tones.iter().any(|t| t.alter.abs() > 1);
            total += accidentals(&c);
        }
        Ok((doubles, total))
    };
    let (doubles, total) = cost(root)?;
    if !doubles {
        return Ok(root);
    }
    let mut best = (total, root);
    for letter in [(root.letter + 6) % 7, (root.letter + 1) % 7] {
        let alt = root.enharmonic_with_letter(letter);
        if alt.alter.abs() > 1 {
            continue;
        }
        let (_, t) = cost(alt)?;
        if t < best.0 {
            best = (t, alt);
        }
    }
    Ok(best.1)
}

pub fn chord(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let qualities = ctx.params.strs("qualities");
    let quality = ctx
        .rng
        .pick(&qualities)
        .cloned()
        .ok_or_else(|| GenError("no qualities".into()))?;
    let mut inversions = ctx.params.ints("inversions");
    if inversions.is_empty() {
        inversions.push(0);
    }
    let answer_kind = ctx.params.str_or("answer", "quality");
    let inst = pitch::instrument(ctx, "instrument", "ep");
    let (tonic, _, key) = ctx.key("keys")?;
    let spelled_with = if answer_kind == "symbol" {
        qualities.clone()
    } else {
        vec![quality.clone()]
    };
    let tonic = simpler_root(ctx, tonic, &spelled_with)?;
    let key = if tonic.name() == key {
        key
    } else {
        tonic.name()
    };
    let chord = chord_on(ctx, tonic, &quality, None)?;
    let tones = chord.tones.len();
    let inversion = *ctx.rng.pick(&inversions).unwrap_or(&0) as usize % tones.max(1);
    let root_midi = Note::at_or_above(tonic, 48).midi();
    let pool: Vec<VoicingDef> = voicings_for(ctx, &quality, &inst)
        .into_iter()
        .filter(|(_, v)| inversion == 0 || v.invertible)
        .map(|(_, v)| v.clone())
        .collect();
    let midi = match ctx.rng.pick(&pool) {
        Some(v) => voicing_midi(root_midi, v, inversion),
        None => {
            let v = VoicingDef {
                quality: quality.clone(),
                instrument: "any".into(),
                offsets: close_offsets(ctx, &quality),
                invertible: true,
                label: Default::default(),
            };
            voicing_midi(root_midi, &v, inversion)
        }
    };
    let mut ev = event_with(ctx, &chord, None, &midi);
    ev.dur = 4.0;
    let mut m = Material {
        key: Some(key),
        groove: (ctx.params.str_or("context", "dry") == "groove")
            .then(|| ctx.params.opt_str("groove"))
            .flatten(),
        bpm: Some(ctx.rng.range(84, 100) as f64),
        chords: vec![ev],
        ..Default::default()
    };
    m.set("playback", ctx.params.str_or("playback", "block"));
    m.set("instrument", inst.as_str());
    m.set("inversion", inversion as u64);
    let (question, answer, skill) = match answer_kind.as_str() {
        "inversion" => (
            Question::Choice {
                options: inversions
                    .iter()
                    .map(|i| Opt::text(i.to_string()))
                    .collect(),
            },
            Answer::Choice {
                id: inversion.to_string(),
            },
            format!("inversion:{quality}:{inversion}"),
        ),
        "symbol" => {
            let mut options = Vec::new();
            for q in &qualities {
                options.push(Opt::text(symbol(ctx, &chord_on(ctx, tonic, q, None)?)));
            }
            (
                Question::Choice { options },
                Answer::Choice {
                    id: symbol(ctx, &chord),
                },
                format!("chord:{quality}"),
            )
        }
        // quality and extension both name the chord type
        _ => (
            Question::Choice {
                options: qualities.iter().map(Opt::text).collect(),
            },
            Answer::Choice {
                id: quality.clone(),
            },
            format!("chord:{quality}"),
        ),
    };
    Ok(Generated {
        skill: Some(skill),
        question: Some(question),
        answer,
        material: m,
    })
}

pub fn voicing(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let ids = ctx.params.strs("voicings");
    let id = ctx
        .rng
        .pick(&ids)
        .cloned()
        .ok_or_else(|| GenError("no voicings".into()))?;
    let v = ctx
        .data()
        .voicings
        .get(&id)
        .cloned()
        .ok_or_else(|| GenError(format!("unknown voicing {id}")))?;
    let (tonic, _, key) = ctx.key("keys")?;
    let chord = chord_on(ctx, tonic, &v.quality, None)?;
    let mut root_midi =
        Note::at_or_above(tonic, if v.instrument == "guitar" { 40 } else { 48 }).midi();
    let mut midi = voicing_midi(root_midi, &v, 0);
    // C-21: a third or less at the bottom must sit at C3 or above (a 5th may go lower)
    while midi.len() >= 2 && midi[0] < 48 && midi[1] - midi[0] < 7 {
        root_midi += 12;
        midi = voicing_midi(root_midi, &v, 0);
    }
    let mut m = Material {
        key: Some(key),
        groove: (ctx.params.str_or("context", "groove") == "groove")
            .then(|| "funk-sparse".to_string()),
        bpm: Some(ctx.rng.range(84, 100) as f64),
        chords: vec![event_with(ctx, &chord, None, &midi)],
        ..Default::default()
    };
    m.set("instrument", v.instrument.as_str());
    let options = ids
        .iter()
        .map(|i| {
            Opt::labelled(
                i.clone(),
                ctx.data().voicings.get(i).map(|v| v.label.clone()),
            )
        })
        .collect();
    Ok(Generated {
        skill: Some(format!("voicing:{id}")),
        question: Some(Question::Choice { options }),
        answer: Answer::Choice { id },
        material: m,
    })
}

/// Close voicing of `chord` nearest to the previous one (each voice moves little).
fn voice_led(ctx: &Ctx, chord: &Chord, prev: Option<&[i32]>) -> Vec<i32> {
    let offsets = close_offsets(ctx, &chord.quality);
    let center = prev
        .map(|p| p.iter().sum::<i32>() / p.len().max(1) as i32)
        .unwrap_or(62);
    let mut best: Vec<i32> = Vec::new();
    let mut best_cost = i32::MAX;
    for base_oct in 2..=5 {
        let root = Note::new(chord.root, base_oct).midi();
        for inv in 0..offsets.len() {
            let mut m: Vec<i32> = offsets.iter().map(|o| root + o).collect();
            for _ in 0..inv {
                m.sort_unstable();
                let low = m.remove(0);
                m.push(low + 12);
            }
            m.sort_unstable();
            // keep comping between G3 and A5 (C-21: no muddy low close voicings)
            if m[0] < 55 || *m.last().unwrap_or(&0) > 81 {
                continue;
            }
            let cost = match prev {
                Some(p) => m
                    .iter()
                    .map(|x| p.iter().map(|y| (x - y).abs()).min().unwrap_or(0))
                    .sum(),
                None => (m.iter().sum::<i32>() / m.len() as i32 - center).abs(),
            };
            if cost < best_cost {
                best_cost = cost;
                best = m;
            }
        }
    }
    if best.is_empty() {
        let root = Note::at_or_above(chord.root, 55).midi();
        best = offsets.iter().map(|o| root + o).collect();
    }
    best
}

/// Chords of a progression with durations and voice-led voicings (4/4).
pub fn progression_chords(
    ctx: &Ctx,
    id: &str,
    tonic: PitchClass,
) -> Result<Vec<ChordEvent>, GenError> {
    progression_chords_in(ctx, id, tonic, BarShape::FOUR_FOUR)
}

/// Chords of a progression in bars of `shape` (D-15: a bar of 7/8 lasts 7 pulses).
pub fn progression_chords_in(
    ctx: &Ctx,
    id: &str,
    tonic: PitchClass,
    shape: BarShape,
) -> Result<Vec<ChordEvent>, GenError> {
    let p = ctx
        .data()
        .progressions
        .get(id)
        .ok_or_else(|| GenError(format!("unknown progression {id}")))?;
    if p.chords.len() != p.bars.len() {
        return gen_err(format!("progression {id}: chords/bars mismatch"));
    }
    let mut at = 0.0;
    let mut prev: Option<Vec<i32>> = None;
    let mut out = Vec::new();
    for (r, bars) in p.chords.iter().zip(&p.bars) {
        let chord = chord_from_ref(ctx, tonic, r)?;
        let midi = voice_led(ctx, &chord, prev.as_deref());
        let mut ev = event_with(ctx, &chord, Some(r.numeral()), &midi);
        if let Some(b) = r.bass() {
            ev.numeral = Some(format!("{}/{}", r.numeral(), b));
        }
        ev.start = at;
        ev.dur = bars * shape.beats;
        at += ev.dur;
        prev = Some(midi);
        out.push(ev);
    }
    Ok(out)
}

pub fn progression(ctx: &mut Ctx) -> Result<Generated, GenError> {
    let ids = ctx.params.strs("progressions");
    let id = ctx
        .rng
        .pick(&ids)
        .cloned()
        .ok_or_else(|| GenError("no progressions".into()))?;
    let (tonic, _, key) = ctx.key("keys")?;
    let groove = ctx.params.opt_str("groove");
    let (meter, shape) = bass::groove_shape(ctx, groove.as_deref());
    let chords = progression_chords_in(ctx, &id, tonic, shape)?;
    let template = ctx.params.str_or("bassTemplate", "root-pump");
    let bass_notes =
        bass::render_with_scale(ctx, &chords, &[template], tonic, "bass4", None, shape)?;
    let total: f64 = chords.iter().map(|c| c.dur).sum();
    let mut m = Material {
        key: Some(key),
        groove,
        meter,
        bpm: Some(shape.pulse_bpm(ctx.bpm("bpmMin", "bpmMax", (84, 100)))),
        bars: Some((total / shape.beats).ceil() as u32),
        notes: bass_notes,
        chords: chords.clone(),
        ..Default::default()
    };
    m.set("comping", ctx.params.str_or("comping", "ep"));
    m.set("loops", 2);
    let answer_kind = ctx.params.str_or("answer", "choice");
    let (question, answer) = match answer_kind.as_str() {
        "numerals" | "symbols" => {
            let seq: Vec<String> = chords
                .iter()
                .map(|c| {
                    if answer_kind == "numerals" {
                        c.numeral.clone().unwrap_or_default()
                    } else {
                        c.symbol.clone()
                    }
                })
                .collect();
            (
                Question::Notes {
                    count: seq.len(),
                    input: answer_kind.clone(),
                    rhythm_given: true,
                },
                Answer::Notes {
                    notes: seq,
                    strict_octave: false,
                },
            )
        }
        _ => (
            Question::Choice {
                options: ids.iter().map(Opt::text).collect(),
            },
            Answer::Choice { id: id.clone() },
        ),
    };
    Ok(Generated {
        skill: Some(format!("progression:{id}")),
        question: Some(question),
        answer,
        material: m,
    })
}
