//! Ear engine (Phase 3 S8): the style constraints every generated ear item must
//! respect (STYLE_GUIDE C-10…C-32, D-15 odd meters) and the feedback a wrong
//! answer gets (`content/feedback/feedback.json`, codes `ear.*`).
//!
//! The checks are pure functions over an item's material, so the tests can run them
//! on every item the bundled content generates (and free practice can reuse them).

use super::content::Data;
use super::score::Feedback;
use super::{Answer, ChordEvent, Item, Material, NoteEvent, UserAnswer};
use crate::theory::{Degree, Interval, Note, PitchClass};
use serde_json::Value;

/// One broken rule: the constraint id and what broke it.
#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    pub rule: &'static str,
    pub detail: String,
}

fn v(rule: &'static str, detail: impl Into<String>) -> Violation {
    Violation {
        rule,
        detail: detail.into(),
    }
}

const EPS: f64 = 1e-6;

// ---- bar shape (D-15) ----------------------------------------------------------------

/// Length of one bar in beats (the material's pulses) and grid steps per beat
/// (16ths: 4 per quarter, 2 per 8th pulse).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarShape {
    pub beats: f64,
    pub steps_per_beat: u32,
}

impl BarShape {
    pub const FOUR_FOUR: BarShape = BarShape {
        beats: 4.0,
        steps_per_beat: 4,
    };

    /// From a meter id ("4-4", "7-8-223", "5-4").
    pub fn of_meter(data: &Data, meter: Option<&str>) -> Self {
        let Some(def) = meter.and_then(|m| data.meters.get(m)) else {
            return Self::FOUR_FOUR;
        };
        let eighths = def.signature.ends_with("/8");
        Self {
            beats: def.pulses() as f64,
            steps_per_beat: if eighths { 2 } else { 4 },
        }
    }

    /// The bar shape of a groove pattern (4/4 when there is no groove).
    pub fn of_groove(data: &Data, groove: Option<&str>) -> Self {
        let meter = groove
            .and_then(|g| data.patterns.get(g))
            .map(|p| p.meter.as_str());
        Self::of_meter(data, meter)
    }

    pub fn steps(&self) -> usize {
        (self.beats * self.steps_per_beat as f64).round() as usize
    }

    pub fn step_beats(&self) -> f64 {
        1.0 / self.steps_per_beat as f64
    }

    /// Ear tempos are chosen as quarter-note BPM; in x/8 meters the beat is the 8th,
    /// so the material's BPM (which counts the pulse) is twice as fast.
    pub fn pulse_bpm(&self, quarter_bpm: f64) -> f64 {
        quarter_bpm * 4.0 / self.steps_per_beat as f64
    }
}

// ---- helpers -----------------------------------------------------------------------------

fn tonic_of(m: &Material) -> Option<PitchClass> {
    m.key.as_deref().and_then(|k| PitchClass::parse(k).ok())
}

fn scale_pcs(data: &Data, scale: &str, tonic: PitchClass) -> Option<Vec<i32>> {
    data.scales.get(scale).map(|s| {
        s.degrees
            .iter()
            .filter_map(|d| Degree::parse(d).ok())
            .map(|d| d.in_key(tonic).pc())
            .collect()
    })
}

fn chord_at(chords: &[ChordEvent], beat: f64) -> Option<&ChordEvent> {
    chords
        .iter()
        .find(|c| beat >= c.start - EPS && beat < c.start + c.dur - EPS)
}

fn chord_pcs(c: &ChordEvent) -> Vec<i32> {
    c.tones
        .iter()
        .chain(c.bass.iter())
        .filter_map(|t| PitchClass::parse(t).ok())
        .map(|p| p.pc())
        .collect()
}

/// The note the bass must play on a chord change: the slash bass, else the root.
fn chord_bass_pc(c: &ChordEvent) -> Option<i32> {
    c.bass
        .as_deref()
        .unwrap_or(&c.root)
        .parse::<String>()
        .ok()
        .and_then(|s| PitchClass::parse(&s).ok())
        .map(|p| p.pc())
}

fn bar_shape_of(m: &Material, data: &Data) -> BarShape {
    BarShape::of_meter(data, m.meter.as_deref())
}

fn bass_notes(m: &Material) -> Vec<&NoteEvent> {
    m.notes
        .iter()
        .filter(|n| n.voice == "bass" || n.voice == "bass-dead")
        .collect()
}

// ---- C-10 … C-14: bass lines -------------------------------------------------------------

/// Bass line checks: C-10 root on each chord change (or one 16th early when the line
/// anticipates), C-11 space, C-12 range and leaps, C-13 non-chord tones.
pub fn check_bass(m: &Material, data: &Data) -> Vec<Violation> {
    let mut out = Vec::new();
    let notes = bass_notes(m);
    if notes.is_empty() || m.chords.is_empty() {
        return out;
    }
    let shape = bar_shape_of(m, data);
    let step = shape.step_beats();
    let five = m.extra.get("instrument").and_then(Value::as_str) == Some("bass5");
    let (low, high) = if five { (23, 55) } else { (28, 55) };
    let pitched: Vec<&&NoteEvent> = notes.iter().filter(|n| n.voice == "bass").collect();

    // C-10
    for c in &m.chords {
        let Some(want) = chord_bass_pc(c) else {
            continue;
        };
        let on = |n: &&&NoteEvent| {
            ((n.start - c.start).abs() < EPS || (c.start - n.start - step).abs() < EPS)
                && n.midi.rem_euclid(12) == want
        };
        // a note held across the change also counts when it is the right note
        let held = |n: &&&NoteEvent| {
            n.start < c.start - EPS
                && n.start + n.dur > c.start + EPS
                && n.midi.rem_euclid(12) == want
        };
        if !pitched.iter().any(|n| on(n) || held(n)) {
            out.push(v(
                "C-10",
                format!(
                    "no {} in the bass at beat {}",
                    c.bass.as_deref().unwrap_or(&c.root),
                    c.start
                ),
            ));
        }
    }

    // C-11: per bar, at least 35 % of the 16th slots silent
    let total: f64 = m.chords.iter().map(|c| c.start + c.dur).fold(0.0, f64::max);
    let bars = (total / shape.beats).round().max(1.0) as usize;
    let steps = shape.steps();
    for bar in 0..bars {
        let start = bar as f64 * shape.beats;
        let mut sounding = vec![false; steps];
        for n in &notes {
            for (s, slot) in sounding.iter_mut().enumerate() {
                let t = start + s as f64 * step;
                if t >= n.start - EPS && t < n.start + n.dur.max(step) - EPS {
                    *slot = true;
                }
            }
        }
        let silent = sounding.iter().filter(|s| !**s).count() as f64 / steps as f64;
        if silent < 0.35 - EPS {
            out.push(v(
                "C-11",
                format!("bar {}: {:.0} % silent", bar + 1, silent * 100.0),
            ));
        }
    }

    // C-12
    for n in &pitched {
        if n.midi < low || n.midi > high {
            out.push(v("C-12", format!("{} out of range", n.name)));
        }
    }
    for w in pitched.windows(2) {
        if (w[1].midi - w[0].midi).abs() > 19 {
            out.push(v("C-12", format!("leap {} → {}", w[0].name, w[1].name)));
        }
    }

    // C-13: a non-chord tone is a step of the mode or a chromatic approach (a half step
    // from the next note, on a weak 16th)
    let tonic = tonic_of(m);
    let mode = m.scale.clone().or_else(|| {
        m.extra
            .get("progression")
            .and_then(Value::as_str)
            .and_then(|p| data.progressions.get(p))
            .map(|p| p.mode.clone())
    });
    let mode_pcs = match (tonic, mode.as_deref()) {
        (Some(t), Some(s)) => scale_pcs(data, s, t),
        _ => None,
    };
    for (i, n) in pitched.iter().enumerate() {
        let Some(c) = chord_at(&m.chords, n.start) else {
            continue;
        };
        let pc = n.midi.rem_euclid(12);
        if chord_pcs(c).contains(&pc) {
            continue;
        }
        // the material loops: after the last note comes the first one again
        let next = pitched.get(i + 1).or_else(|| pitched.first());
        let weak = ((n.start / step).round() as i64) % shape.steps_per_beat as i64 != 0;
        let approach = next.is_some_and(|x| (x.midi - n.midi).abs() == 1) && weak;
        let in_mode = mode_pcs.as_ref().is_some_and(|s| s.contains(&pc));
        let prev = i.checked_sub(1).and_then(|j| pitched.get(j));
        let stepwise = prev.is_some_and(|p| (p.midi - n.midi).abs() <= 2)
            || next.is_some_and(|x| (x.midi - n.midi).abs() <= 2);
        // scale tones of the mode used as colour over a vamp (6 in Dorian, 4 in a
        // pentatonic riff) are part of the mode vocabulary (C-13 a)
        if !(approach || in_mode && (stepwise || mode.is_some())) {
            out.push(v(
                "C-13",
                format!(
                    "{} at beat {} is not in the mode nor an approach",
                    n.name, n.start
                ),
            ));
        }
    }
    out
}

// ---- C-20 … C-24: harmony -----------------------------------------------------------------

/// Chord checks: C-21 no muddy close voicings below C3, C-22 voice leading between
/// adjacent chords of a progression, C-23 spelling of tones and voicing notes.
pub fn check_harmony(m: &Material, data: &Data) -> Vec<Violation> {
    let mut out = Vec::new();
    for c in &m.chords {
        let mut vm = c.voicing_midi.clone();
        vm.sort_unstable();
        // C-21
        if vm.len() >= 3 && vm[0] < 48 && vm[1] - vm[0] < 7 {
            out.push(v(
                "C-21",
                format!("{}: close voicing low in the bass register", c.symbol),
            ));
        }
        // C-23: tones spelled by interval number from the root
        out.extend(check_chord_spelling(c, data));
    }
    // C-22 only for progressions (several chords one after another)
    if m.chords.len() > 1 {
        for w in m.chords.windows(2) {
            let (a, b) = (&w[0].voicing_midi, &w[1].voicing_midi);
            for x in b {
                let nearest = a.iter().map(|y| (x - y).abs()).min().unwrap_or(0);
                if nearest > 4 {
                    out.push(v(
                        "C-22",
                        format!(
                            "{} → {}: a voice moves {nearest} semitones",
                            w[0].symbol, w[1].symbol
                        ),
                    ));
                    break;
                }
            }
        }
        let tops: Vec<i32> = m
            .chords
            .iter()
            .filter_map(|c| c.voicing_midi.iter().max().copied())
            .collect();
        let span = tops.iter().max().unwrap_or(&0) - tops.iter().min().unwrap_or(&0);
        if span > 7 {
            out.push(v("C-22", format!("top voice spans {span} semitones")));
        }
    }
    out
}

/// C-23 for one chord: each tone's letter is its interval number above the root
/// (the 3rd of D# is F##, never G), and every voicing note is one of the chord's
/// spelled tones (or its slash bass).
pub fn check_chord_spelling(c: &ChordEvent, data: &Data) -> Vec<Violation> {
    let mut out = Vec::new();
    let Ok(root) = PitchClass::parse(&c.root) else {
        return vec![v("C-23", format!("bad root {}", c.root))];
    };
    let tones: Vec<PitchClass> = c
        .tones
        .iter()
        .filter_map(|t| PitchClass::parse(t).ok())
        .collect();
    if tones.first() != Some(&root) {
        out.push(v(
            "C-23",
            format!("{}: tones do not start on the root", c.symbol),
        ));
    }
    if let Some(q) = data.qualities.get(&c.quality) {
        for (t, iv) in tones.iter().zip(&q.intervals) {
            let Ok(iv) = Interval::parse(iv) else {
                continue;
            };
            let letters = (t.letter as i32 - root.letter as i32).rem_euclid(7);
            let semis = (t.pc() - root.pc()).rem_euclid(12);
            if letters != (iv.number - 1) % 7 || semis != iv.semitones.rem_euclid(12) {
                out.push(v(
                    "C-23",
                    format!(
                        "{}: {} is not the {} of {}",
                        c.symbol,
                        t.name(),
                        iv.name(),
                        root.name()
                    ),
                ));
            }
        }
    }
    let allowed: Vec<String> = c.tones.iter().chain(c.bass.iter()).cloned().collect();
    for n in &c.voicing {
        let Ok(note) = Note::parse(n) else {
            out.push(v("C-23", format!("{}: bad voicing note {n}", c.symbol)));
            continue;
        };
        if !allowed.contains(&note.pc.name()) {
            out.push(v(
                "C-23",
                format!("{}: voicing note {n} is not a chord tone", c.symbol),
            ));
        }
    }
    out
}

/// C-23 for two notes a given interval apart: the letters are the interval number apart.
pub fn check_interval_spelling(lower: &Note, upper: &Note, iv: Interval) -> Option<Violation> {
    let letters = (upper.diatonic() - lower.diatonic()).abs() + 1;
    let semis = (upper.midi() - lower.midi()).abs();
    (letters != iv.number || semis != iv.semitones).then(|| {
        v(
            "C-23",
            format!("{} – {} is not a {}", lower.name(), upper.name(), iv.name()),
        )
    })
}

/// C-24 on the voicing table: a dominant 11 or 13 voicing with the major 3rd leaves out
/// the natural 11.
pub fn check_voicing_table(data: &Data) -> Vec<Violation> {
    let mut out = Vec::new();
    for (id, vd) in &data.voicings {
        let pcs: Vec<i32> = vd.offsets.iter().map(|o| o.rem_euclid(12)).collect();
        if matches!(vd.quality.as_str(), "dom11" | "dom13") && pcs.contains(&4) && pcs.contains(&5)
        {
            out.push(v(
                "C-24",
                format!("voicing {id} has the 3rd and the natural 11"),
            ));
        }
    }
    out
}

// ---- C-30 … C-32: riffs -------------------------------------------------------------------

/// Riff checks: C-30 one scale vocabulary, C-31 length, final chord tone and a rest,
/// C-32 call and response share the rhythm and differ in contour or final note.
pub fn check_riff(m: &Material, data: &Data) -> Vec<Violation> {
    let mut out = Vec::new();
    let (Some(tonic), Some(scale)) = (tonic_of(m), m.scale.as_deref()) else {
        return vec![v("C-30", "riff without key or scale")];
    };
    let Some(pcs) = scale_pcs(data, scale, tonic) else {
        return vec![v("C-30", format!("unknown scale {scale}"))];
    };
    for n in &m.notes {
        if !pcs.contains(&n.midi.rem_euclid(12)) {
            out.push(v("C-30", format!("{} is not in {scale}", n.name)));
        }
    }
    let shape = bar_shape_of(m, data);
    let bars = m.bars.unwrap_or(1);
    if !(1..=2).contains(&bars) {
        out.push(v("C-31", format!("{bars} bars")));
    }
    let call_response = m.extra.get("callResponse").and_then(Value::as_bool) == Some(true);
    let phrases: Vec<Vec<&NoteEvent>> = if call_response {
        (0..2)
            .map(|b| {
                m.notes
                    .iter()
                    .filter(|n| ((n.start / shape.beats).floor() as u32) == b)
                    .collect()
            })
            .collect()
    } else {
        vec![m.notes.iter().collect()]
    };
    let chord_tones: Vec<i32> = m.chords.first().map(chord_pcs).unwrap_or_default();
    for (k, p) in phrases.iter().enumerate() {
        let Some(last) = p.last() else {
            out.push(v("C-31", format!("phrase {} is empty", k + 1)));
            continue;
        };
        if !chord_tones.contains(&last.midi.rem_euclid(12)) {
            out.push(v(
                "C-31",
                format!("phrase {} ends on {}, not a chord tone", k + 1, last.name),
            ));
        }
        // a rest: some grid step of the phrase's bar where nothing sounds
        let start = k as f64 * shape.beats;
        let step = shape.step_beats();
        let rest = (0..shape.steps()).any(|s| {
            let t = start + s as f64 * step;
            !p.iter()
                .any(|n| t >= n.start - EPS && t < n.start + n.dur - EPS)
        });
        if !rest {
            out.push(v("C-31", format!("phrase {} has no rest", k + 1)));
        }
    }
    if call_response && phrases.len() == 2 {
        let rhythm = |p: &Vec<&NoteEvent>, k: usize| -> Vec<i64> {
            p.iter()
                .map(|n| ((n.start - k as f64 * shape.beats) * 16.0).round() as i64)
                .collect()
        };
        if rhythm(&phrases[0], 0) != rhythm(&phrases[1], 1) {
            out.push(v("C-32", "call and response rhythms differ"));
        }
        let contour = |p: &Vec<&NoteEvent>| -> Vec<i32> {
            p.windows(2)
                .map(|w| (w[1].midi - w[0].midi).signum())
                .collect()
        };
        let same_end = phrases[0].last().map(|n| n.midi) == phrases[1].last().map(|n| n.midi);
        if contour(&phrases[0]) == contour(&phrases[1]) && same_end {
            out.push(v(
                "C-32",
                "response repeats the call's contour and final note",
            ));
        }
    }
    out
}

/// Every check that applies to an item's material.
pub fn check_item(item: &Item, data: &Data) -> Vec<Violation> {
    let m = &item.material;
    let mut out = Vec::new();
    match item.kind.as_str() {
        "melodic_dictation" => out.extend(check_riff(m, data)),
        "bassline_dictation" | "progression_identify" | "progression_dictation" => {
            out.extend(check_bass(m, data));
            out.extend(check_harmony(m, data));
        }
        "chord_quality_identify"
        | "chord_inversion_identify"
        | "chord_extension_identify"
        | "voicing_identify" => out.extend(check_harmony(m, data)),
        "interval_identify" => {
            if let (Some(a), Some(b)) = (m.notes.first(), m.notes.get(1))
                && let (Ok(x), Ok(y)) = (Note::parse(&a.name), Note::parse(&b.name))
                && let Some(id) = m.extra.get("interval").and_then(Value::as_str)
                && let Some(d) = data.intervals.get(id)
            {
                let (lo, hi) = if x.midi() <= y.midi() { (x, y) } else { (y, x) };
                out.extend(check_interval_spelling(
                    &lo,
                    &hi,
                    Interval::new(d.number, d.semitones),
                ));
            }
        }
        _ => {}
    }
    // concept cards play a riff (pitch.riff), a bass line (bass.line) or a progression
    if item.kind == "concept_card" {
        if m.extra.contains_key("callResponse") {
            out.extend(check_riff(m, data));
        } else if bass_notes(m).len() > 1 {
            out.extend(check_bass(m, data));
            out.extend(check_harmony(m, data));
        }
    }
    out
}

// ---- feedback for wrong answers -----------------------------------------------------------

fn fb(code: &str, params: &[(&str, Value)]) -> Feedback {
    Feedback {
        code: code.into(),
        params: params
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    }
}

fn label_of(item: &Item, id: &str) -> String {
    if let super::Question::Choice { options } = &item.question
        && let Some(o) = options.iter().find(|o| o.id == id)
    {
        if let Some(t) = &o.text {
            return t.clone();
        }
        if let Some(l) = &o.label
            && let Some(t) = l.get("it").or_else(|| l.values().next())
        {
            return t.clone();
        }
    }
    id.to_string()
}

/// Ear feedback for a wrong answer, most specific first (empty when none applies or
/// the answer is right). Codes are in `content/feedback/feedback.json`.
pub fn feedback(item: &Item, given: &UserAnswer) -> Vec<Feedback> {
    let mut out = Vec::new();
    match (&item.answer, given) {
        (Answer::Choice { id }, UserAnswer::Choice { id: g }) if id != g => {
            let pair = |a: &str, b: &str| (id == a && g == b) || (id == b && g == a);
            let expected = label_of(item, id);
            let given_l = label_of(item, g);
            let eg = [
                ("expected", Value::from(expected.clone())),
                ("given", Value::from(given_l.clone())),
            ];
            match item.kind.as_str() {
                "interval_identify" => {
                    out.push(fb("ear.interval_confused", &eg));
                    if pair("m3", "M3") {
                        out.push(fb("ear.third_quality", &[]));
                    } else if pair("P4", "P5") {
                        out.push(fb("ear.fourth_fifth", &[]));
                    } else if pair("m7", "M7") {
                        out.push(fb("ear.seventh_quality", &[]));
                    } else if ["A4", "d5"].contains(&id.as_str())
                        || ["A4", "d5"].contains(&g.as_str())
                    {
                        out.push(fb("ear.tritone", &[]));
                    }
                }
                "scale_degree_identify" => {
                    out.push(fb(
                        "ear.degree_confused",
                        &[("expected", Value::from(expected))],
                    ));
                }
                "chord_quality_identify" | "chord_extension_identify" => {
                    out.push(fb("ear.quality_confused", &eg));
                    let sevenths = ["maj7", "dom7", "m7"];
                    if id.contains("sus") || g.contains("sus") {
                        out.push(fb("ear.sus", &[]));
                    } else if sevenths.contains(&id.as_str()) && sevenths.contains(&g.as_str()) {
                        out.push(fb("ear.seventh_type", &[]));
                    } else if item.kind == "chord_extension_identify" {
                        out.push(fb("ear.extension", &[]));
                    }
                }
                "chord_inversion_identify" => out.push(fb("ear.inversion", &[])),
                "progression_identify" => {
                    out.push(fb("ear.progression_confused", &eg));
                    if id.contains("borrowed") {
                        out.push(fb("ear.borrowed", &[]));
                    } else if item
                        .material
                        .chords
                        .iter()
                        .any(|c| c.numeral.as_deref().is_some_and(|n| n.starts_with("V7")))
                    {
                        out.push(fb("ear.dominant_pull", &[]));
                    }
                }
                _ => {}
            }
        }
        (Answer::Notes { notes, .. }, UserAnswer::Notes { notes: g }) => {
            let first_wrong = notes.iter().enumerate().find(|(i, e)| {
                g.get(*i)
                    .is_none_or(|x| !super::score::same_answer(e, x, false).0)
            });
            if let Some((i, e)) = first_wrong {
                let given_s = g.get(i).cloned().unwrap_or_else(|| "—".into());
                match item.kind.as_str() {
                    "progression_dictation" => out.push(fb(
                        "ear.progression_confused",
                        &[
                            ("expected", Value::from(e.clone())),
                            ("given", Value::from(given_s)),
                        ],
                    )),
                    _ => {
                        out.push(fb(
                            "ear.bass_note_wrong",
                            &[
                                ("index", Value::from(i + 1)),
                                ("expected", Value::from(e.clone())),
                                ("given", Value::from(given_s)),
                            ],
                        ));
                        if is_approach(item, i) {
                            out.push(fb("ear.chromatic_approach", &[]));
                        }
                    }
                }
            }
        }
        _ => {}
    }
    out
}

/// The expected note `i` of a line is a chromatic approach: a half step from the next
/// note and not a chord tone.
fn is_approach(item: &Item, i: usize) -> bool {
    let notes: Vec<&NoteEvent> = item
        .material
        .notes
        .iter()
        .filter(|n| n.voice == "bass" || item.kind == "melodic_dictation")
        .collect();
    let (Some(n), Some(next)) = (notes.get(i), notes.get(i + 1)) else {
        return false;
    };
    let in_chord = chord_at(&item.material.chords, n.start)
        .is_some_and(|c| chord_pcs(c).contains(&n.midi.rem_euclid(12)));
    (next.midi - n.midi).abs() == 1 && !in_chord
}

#[cfg(test)]
mod tests {
    use super::super::content::{Content, repo_content_dir};
    use super::super::{generate, item_count, score};
    use super::*;
    use std::sync::OnceLock;

    fn content() -> &'static Content {
        static C: OnceLock<Content> = OnceLock::new();
        C.get_or_init(|| Content::load(&repo_content_dir()).expect("bundled content loads"))
    }

    /// Every item of every ear lesson (concept cards included), `salts` attempts each.
    fn ear_items(salts: u64) -> Vec<Item> {
        let c = content();
        let mut out = Vec::new();
        for (_, lesson) in c.lessons() {
            if !lesson.id.starts_with("ear-") {
                continue;
            }
            for ex in &lesson.exercises {
                for salt in 0..salts {
                    for i in 0..item_count(ex) {
                        out.push(generate(c, lesson, ex, i, salt).expect("generates"));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn style_constraints_hold_for_every_ear_item() {
        let data = &content().data;
        let items = ear_items(12);
        assert!(items.len() > 500, "{} items", items.len());
        let mut bad: Vec<String> = Vec::new();
        for it in &items {
            for x in check_item(it, data) {
                bad.push(format!("{} [{}] {}: {}", it.id, it.kind, x.rule, x.detail));
            }
        }
        bad.sort();
        bad.dedup();
        assert!(
            bad.is_empty(),
            "{} violations:\n{}",
            bad.len(),
            bad.join("\n")
        );
    }

    #[test]
    fn ear_intervals_vary_over_register_bands() {
        // owner test 2026-12-02: practise intervals in every register band
        let mut bands: std::collections::BTreeMap<String, usize> = Default::default();
        for it in ear_items(8) {
            if !matches!(it.kind.as_str(), "interval_identify" | "interval_compare") {
                continue;
            }
            let low = it.material.notes.iter().map(|n| n.midi).min().unwrap();
            let high = it.material.notes.iter().map(|n| n.midi).max().unwrap();
            assert!(low >= 28 && high <= 79, "{}: {low}–{high}", it.id);
            if it.material.extra.get("mode").and_then(Value::as_str) == Some("harmonic") {
                assert!(low >= 40, "{}: harmonic interval from {low}", it.id);
            }
            let band = it.material.extra["register"].as_str().unwrap().to_string();
            *bands.entry(band).or_insert(0) += 1;
        }
        // the same exercise is heard low, in the middle and high, about as often
        assert_eq!(bands.len(), 3, "{bands:?}");
        let n: usize = bands.values().sum();
        assert!(bands.values().all(|c| *c * 5 >= n), "{bands:?}");
    }

    #[test]
    fn style_constraints_voicing_table_c24() {
        assert_eq!(check_voicing_table(&content().data), vec![]);
    }

    #[test]
    fn style_constraints_checks_catch_broken_material() {
        let data = &content().data;
        let chord = ChordEvent {
            start: 0.0,
            dur: 4.0,
            numeral: Some("i7".into()),
            symbol: "Em7".into(),
            root: "E".into(),
            quality: "m7".into(),
            tones: vec!["E".into(), "G".into(), "B".into(), "D".into()],
            voicing: vec!["E2".into(), "G2".into(), "B2".into(), "D3".into()],
            voicing_midi: vec![40, 43, 47, 50],
            bass: None,
        };
        let note = |start: f64, dur: f64, name: &str| {
            let n = Note::parse(name).unwrap();
            NoteEvent {
                start,
                dur,
                midi: n.midi(),
                name: n.name(),
                voice: "bass".into(),
            }
        };
        let m = Material {
            key: Some("E".into()),
            scale: Some("dorian".into()),
            chords: vec![chord.clone()],
            // starts on G (C-10), fills every 16th (C-11), leaps 2 octaves (C-12), F is
            // neither in E Dorian nor an approach (C-13)
            notes: (0..16)
                .map(|k| {
                    let name = match k {
                        0 => "G1",
                        5 => "F3",
                        6 => "E1",
                        _ => "B1",
                    };
                    note(k as f64 * 0.25, 0.25, name)
                })
                .collect(),
            ..Default::default()
        };
        let rules: Vec<&str> = check_bass(&m, data).iter().map(|x| x.rule).collect();
        for r in ["C-10", "C-11", "C-12", "C-13"] {
            assert!(rules.contains(&r), "{r} not caught: {rules:?}");
        }
        // C-21: a close Em7 in the bass register
        assert!(
            check_harmony(
                &Material {
                    chords: vec![chord.clone()],
                    ..Default::default()
                },
                data
            )
            .iter()
            .any(|x| x.rule == "C-21")
        );
        // C-23: the 7th of Em7 spelled C## instead of D
        let mut wrong = chord.clone();
        wrong.tones = vec!["E".into(), "G".into(), "B".into(), "C##".into()];
        assert!(
            check_chord_spelling(&wrong, data)
                .iter()
                .any(|x| x.rule == "C-23")
        );
        assert!(check_chord_spelling(&chord, data).is_empty());
        let c4 = Note::parse("C4").unwrap();
        assert!(
            check_interval_spelling(&c4, &Note::parse("Eb4").unwrap(), Interval::new(3, 3))
                .is_none()
        );
        assert!(
            check_interval_spelling(&c4, &Note::parse("D#4").unwrap(), Interval::new(3, 3))
                .is_some()
        );
    }

    #[test]
    fn style_constraints_hold_in_odd_meters_d15() {
        // the ear generators follow the groove's meter (free practice, advanced items)
        let c = content();
        let data = &c.data;
        let mut checked = 0;
        for groove in ["odd-7-8-223", "odd-5-4", "backbeat-3-4", "odd-5-8-32"] {
            for (_, lesson) in c.lessons() {
                for ex in &lesson.exercises {
                    let Some(g) = &ex.generator else { continue };
                    // generators whose content declares a `groove` param (bass.dictation does not yet)
                    if ![
                        "bass.line",
                        "harmony.progression",
                        "pitch.riff",
                        "pitch.scale_degree",
                    ]
                    .contains(&g.reference.as_str())
                    {
                        continue;
                    }
                    let mut ex2 = ex.clone();
                    let gen2 = ex2.generator.as_mut().unwrap();
                    gen2.params.insert("groove".into(), Value::from(groove));
                    for i in 0..item_count(&ex2) {
                        let it = generate(c, lesson, &ex2, i, 3).expect("generates");
                        let shape = BarShape::of_groove(data, Some(groove));
                        // x/8: the BPM counts 8ths, so an 8th pulse runs at 160–200
                        let bpm = it.material.bpm.unwrap_or(0.0);
                        let quarter = bpm * shape.steps_per_beat as f64 / 4.0;
                        assert!((60.0..=130.0).contains(&quarter), "{groove}: {bpm} BPM");
                        assert_eq!(
                            it.material.meter.as_deref(),
                            data.patterns.get(groove).map(|p| p.meter.as_str())
                        );
                        // every chord starts on a barline of the groove's meter
                        for ch in &it.material.chords {
                            let bars = ch.start / shape.beats;
                            assert!(
                                (bars - bars.round()).abs() < 1e-6,
                                "{groove}: chord at beat {}",
                                ch.start
                            );
                        }
                        let bad = check_item(&it, data);
                        assert!(bad.is_empty(), "{groove} {}: {bad:?}", it.id);
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 20, "{checked}");
    }

    fn first_of(kind: &str) -> Item {
        ear_items(1)
            .into_iter()
            .find(|i| i.kind == kind)
            .unwrap_or_else(|| panic!("no {kind} item"))
    }

    #[test]
    fn ear_feedback_names_the_confusion() {
        let mut it = first_of("interval_identify");
        it.answer = Answer::Choice { id: "M3".into() };
        it.question = super::super::Question::Choice {
            options: ["m3", "M3", "P4"]
                .iter()
                .map(|s| super::super::Opt::text(*s))
                .collect(),
        };
        let f = feedback(&it, &UserAnswer::Choice { id: "m3".into() });
        let codes: Vec<&str> = f.iter().map(|x| x.code.as_str()).collect();
        assert_eq!(codes, ["ear.interval_confused", "ear.third_quality"]);
        assert_eq!(f[0].params["expected"], "M3");
        assert_eq!(f[0].params["given"], "m3");
        assert!(feedback(&it, &UserAnswer::Choice { id: "M3".into() }).is_empty());

        let mut q = first_of("chord_quality_identify");
        q.answer = Answer::Choice { id: "dom7".into() };
        let codes: Vec<String> = feedback(&q, &UserAnswer::Choice { id: "maj7".into() })
            .into_iter()
            .map(|x| x.code)
            .collect();
        assert_eq!(codes, ["ear.quality_confused", "ear.seventh_type"]);
    }

    #[test]
    fn ear_feedback_points_at_the_first_wrong_note() {
        let it = first_of("bassline_dictation");
        let Answer::Notes { notes, .. } = &it.answer else {
            panic!()
        };
        let mut given = notes.clone();
        let k = given.len() / 2;
        given[k] = if given[k] == "5" {
            "4".into()
        } else {
            "5".into()
        };
        let f = feedback(
            &it,
            &UserAnswer::Notes {
                notes: given.clone(),
            },
        );
        assert_eq!(f[0].code, "ear.bass_note_wrong");
        assert_eq!(f[0].params["index"], k as u64 + 1);
        // and the scorer uses it
        let (_, lesson) = content().lesson(&it.lesson_id).unwrap();
        let ex = lesson
            .exercises
            .iter()
            .find(|e| e.id == it.exercise_id)
            .unwrap();
        let s = score::score(
            &it,
            ex,
            &UserAnswer::Notes { notes: given },
            &Default::default(),
        )
        .unwrap();
        assert!(!s.correct);
        assert_eq!(s.feedback[0].code, "ear.bass_note_wrong");
    }

    #[test]
    fn ear_answers_are_spelled_by_interval_and_key() {
        // C-23 on every chord and interval item over all keys of the content
        let data = &content().data;
        for it in ear_items(6) {
            for c in &it.material.chords {
                let bad = check_chord_spelling(c, data);
                assert!(bad.is_empty(), "{}: {bad:?}", it.id);
            }
            // a lone chord with a double accidental only when its enharmonic is no simpler
            if it.kind.starts_with("chord_")
                && let Some(c) = it.material.chords.first()
            {
                let acc =
                    |tones: &[PitchClass]| tones.iter().map(|t| t.alter.abs() as i32).sum::<i32>();
                let tones: Vec<PitchClass> = c
                    .tones
                    .iter()
                    .map(|t| PitchClass::parse(t).unwrap())
                    .collect();
                if tones.iter().any(|t| t.alter.abs() > 1) {
                    let root = PitchClass::parse(&c.root).unwrap();
                    let q = &data.qualities[&c.quality];
                    for letter in [(root.letter + 6) % 7, (root.letter + 1) % 7] {
                        let alt = root.enharmonic_with_letter(letter);
                        if alt.alter.abs() > 1 {
                            continue;
                        }
                        let ch = crate::theory::Chord::build(alt, &c.quality, &q.intervals, None)
                            .unwrap();
                        assert!(
                            acc(&ch.tones) >= acc(&tones),
                            "{}: {} is simpler than {}",
                            it.id,
                            alt.name(),
                            c.symbol
                        );
                    }
                }
            }
            if it.kind == "interval_identify" {
                assert!(check_item(&it, data).is_empty(), "{}", it.id);
            }
        }
    }
}
