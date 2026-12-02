//! Exercise runtime (Phase 3 S2): loads bundled content, resolves generator
//! parameters, generates items with a seeded RNG and scores answers.
//!
//! An item carries what to play or show (`material`), what to ask (`question`) and
//! an answer key that stays in Rust until the user answers (`item_answer`). Items
//! are deterministic: lesson id + exercise id + index + salt → the same item on
//! every OS. Rhythm (S6) and ear (S8) refine their generators and scoring on top of
//! this registry.

pub mod answer_input;
pub mod bass;
pub mod composition;
pub mod content;
pub mod ear;
pub mod harmony;
pub mod help;
pub mod metronome;
pub mod pitch;
pub mod rhythm;
pub mod rng;
pub mod runtime;
pub mod score;
pub mod session;
pub mod singing;
pub mod tuner;

use crate::theory::{Note, PitchClass, TheoryError};
use content::{Content, Data, Exercise, GeneratorDef, Lesson, Localized, Pass, Unit};
use rng::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize)]
#[error("{0}")]
pub struct GenError(pub String);

impl From<TheoryError> for GenError {
    fn from(e: TheoryError) -> Self {
        GenError(e.to_string())
    }
}

pub fn gen_err<T>(msg: impl Into<String>) -> Result<T, GenError> {
    Err(GenError(msg.into()))
}

// ---- item model ----------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub lesson_id: String,
    pub exercise_id: String,
    pub index: u32,
    pub seed: u64,
    /// Exercise type (`content/schema/exercise.schema.json`).
    pub kind: String,
    /// Review key for the spaced-repetition queue, e.g. "interval:m3".
    pub skill: Option<String>,
    pub question: Question,
    pub material: Material,
    /// Kept in Rust until the item is answered.
    #[serde(skip)]
    pub answer: Answer,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Opt {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<Localized>,
    /// Language-neutral label (note names, symbols, numbers).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Opt {
    pub fn text(id: impl Into<String>) -> Self {
        let id = id.into();
        Self {
            text: Some(id.clone()),
            id,
            label: None,
        }
    }
    pub fn labelled(id: impl Into<String>, label: Option<Localized>) -> Self {
        let id = id.into();
        match label {
            Some(l) if !l.is_empty() => Self {
                id,
                label: Some(l),
                text: None,
            },
            _ => Self::text(id),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Question {
    /// Concept card / example: nothing to answer.
    Info,
    Choice {
        options: Vec<Opt>,
    },
    /// Enter `count` notes as scale degrees ("degrees") or names ("names").
    #[serde(rename_all = "camelCase")]
    Notes {
        count: usize,
        input: String,
        rhythm_given: bool,
    },
    /// Mark the attacks on a step grid.
    #[serde(rename_all = "camelCase")]
    Slots {
        steps: usize,
        steps_per_beat: u32,
        bars: u32,
    },
    /// Tap along; `target` says what to tap (rhythm, quarters, backbeat, one…).
    Taps {
        target: String,
        expected: usize,
    },
    Number {
        min: f64,
        max: f64,
        unit: String,
    },
    /// Play a pitch on the instrument (microphone).
    #[serde(rename_all = "camelCase")]
    Pitch {
        targets: Vec<PitchTarget>,
        max_cents: f64,
        hold_seconds: f64,
    },
    /// Find the written note on an instrument (piano key or string/fret).
    #[serde(rename_all = "camelCase")]
    Position {
        instrument: String,
        max_fret: u32,
    },
    /// Write in the notebook; checked against rules (Phase 4 player).
    Compose {
        brief: String,
        checks: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PitchTarget {
    pub name: String,
    pub midi: i32,
    pub freq: f32,
    /// String number (1 = highest) when tuning an instrument.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub string: Option<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Answer {
    #[default]
    None,
    Choice {
        id: String,
    },
    /// Degrees ("b3") or spelled names ("Eb"); octave-aware names when strict.
    #[serde(rename_all = "camelCase")]
    Notes {
        notes: Vec<String>,
        strict_octave: bool,
    },
    Slots {
        slots: Vec<u32>,
    },
    /// Expected onsets in ms from the first scored downbeat (after count-in);
    /// `beat_ms` sizes the timing windows (SPEC §6.3).
    #[serde(rename_all = "camelCase")]
    Taps {
        onsets_ms: Vec<f64>,
        beat_ms: f64,
        /// onsets that move with the laid-back / pushed feel (backbeats, C-41 / D-08)
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        feel_shift: Vec<bool>,
        /// muted stretches (ms) where drift and steadiness are judged (hold time)
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        muted_ms: Vec<(f64, f64)>,
    },
    Number {
        value: f64,
        tolerance: f64,
    },
    #[serde(rename_all = "camelCase")]
    Pitch {
        midi: Vec<i32>,
        max_cents: f64,
    },
    /// Valid places for a written note: (string 1 = highest, fret) or piano MIDI key.
    Positions {
        midi: i32,
        frets: Vec<(u32, u32)>,
    },
    Rules {
        checks: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct NoteEvent {
    /// Beats from the start of the material (count-in excluded).
    pub start: f64,
    pub dur: f64,
    pub midi: i32,
    /// Spelled name with octave ("Eb3").
    pub name: String,
    /// bass | ep | guitar | sine | piano
    pub voice: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChordEvent {
    pub start: f64,
    pub dur: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numeral: Option<String>,
    pub symbol: String,
    pub root: String,
    pub quality: String,
    /// Spelled chord tones (no octave), root first.
    pub tones: Vec<String>,
    /// Sounding voicing, spelled with octave, low to high.
    pub voicing: Vec<String>,
    pub voicing_midi: Vec<i32>,
    /// Slash bass ("G" in F/G): the note the bass line plays on the change.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bass: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swing: Option<f64>,
    /// Backing groove pattern id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groove: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bars: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count_in_bars: Option<u32>,
    /// Key tonic ("Eb") and scale id when the material is tonal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<NoteEvent>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chords: Vec<ChordEvent>,
    /// Rhythm cells per beat (rhythm exercises), or slot strings per bar.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rhythm: Vec<String>,
    /// Generator-specific details (context, instrument, schedule, staff…).
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub extra: Map<String, Value>,
}

impl Material {
    pub fn set(&mut self, k: &str, v: impl Into<Value>) {
        self.extra.insert(k.to_string(), v.into());
    }
}

impl Answer {
    pub fn taps(onsets_ms: Vec<f64>, beat_ms: f64) -> Self {
        Answer::Taps {
            onsets_ms,
            beat_ms,
            feel_shift: Vec::new(),
            muted_ms: Vec::new(),
        }
    }
}

/// What a generator returns; the registry adds ids, seed and kind.
#[derive(Debug, Clone, Default)]
pub struct Generated {
    pub skill: Option<String>,
    pub question: Option<Question>,
    pub answer: Answer,
    pub material: Material,
}

// ---- parameters ------------------------------------------------------------------

/// Exercise params merged with the generator's declared defaults and checked
/// against the declared enums and data tables.
pub struct Params<'a> {
    pub reference: &'a str,
    def: &'a GeneratorDef,
    given: &'a Map<String, Value>,
    data: &'a Data,
}

impl<'a> Params<'a> {
    pub fn new(
        reference: &'a str,
        def: &'a GeneratorDef,
        given: &'a Map<String, Value>,
        data: &'a Data,
    ) -> Result<Self, GenError> {
        let p = Self {
            reference,
            def,
            given,
            data,
        };
        for (k, v) in given {
            let Some(d) = def.params.get(k) else {
                return gen_err(format!("{reference}: unknown param {k}"));
            };
            let values: Vec<&Value> = match v {
                Value::Array(a) => a.iter().collect(),
                other => vec![other],
            };
            for x in values {
                if let Some(allowed) = &d.allowed
                    && !allowed.contains(x)
                {
                    return gen_err(format!("{reference}: {k}={x} not in {allowed:?}"));
                }
                if let (Some(r), Some(s)) = (&d.data_ref, x.as_str())
                    && let Some(ids) = data.ids.get(r)
                    && !ids.iter().any(|i| i == s)
                {
                    return gen_err(format!("{reference}: {k}={s} not in {r}"));
                }
                if let Some(n) = x.as_f64()
                    && (d.min.is_some_and(|m| n < m) || d.max.is_some_and(|m| n > m))
                {
                    return gen_err(format!("{reference}: {k}={n} out of range"));
                }
            }
        }
        Ok(p)
    }

    fn value(&self, name: &str) -> Option<Value> {
        self.given
            .get(name)
            .cloned()
            .or_else(|| self.def.params.get(name).and_then(|d| d.default.clone()))
    }

    pub fn has(&self, name: &str) -> bool {
        self.given.contains_key(name)
    }

    pub fn opt_str(&self, name: &str) -> Option<String> {
        self.value(name)
            .and_then(|v| v.as_str().map(str::to_string))
    }

    pub fn str(&self, name: &str) -> Result<String, GenError> {
        self.opt_str(name)
            .ok_or_else(|| GenError(format!("{}: missing param {name}", self.reference)))
    }

    pub fn str_or(&self, name: &str, fallback: &str) -> String {
        self.opt_str(name).unwrap_or_else(|| fallback.to_string())
    }

    /// Array param; when absent and without default: every allowed value
    /// (the enum, or every id of the data table).
    pub fn strs(&self, name: &str) -> Vec<String> {
        if let Some(Value::Array(a)) = self.value(name) {
            return a
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
        }
        let Some(d) = self.def.params.get(name) else {
            return Vec::new();
        };
        if let Some(allowed) = &d.allowed {
            return allowed
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
        }
        d.data_ref
            .as_ref()
            .and_then(|r| self.data.ids.get(r))
            .cloned()
            .unwrap_or_default()
    }

    pub fn ints(&self, name: &str) -> Vec<i64> {
        match self.value(name) {
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_i64).collect(),
            _ => Vec::new(),
        }
    }

    pub fn opt_int(&self, name: &str) -> Option<i64> {
        self.value(name).and_then(|v| v.as_i64())
    }

    pub fn int_or(&self, name: &str, fallback: i64) -> i64 {
        self.opt_int(name).unwrap_or(fallback)
    }

    pub fn num_or(&self, name: &str, fallback: f64) -> f64 {
        self.value(name)
            .and_then(|v| v.as_f64())
            .unwrap_or(fallback)
    }

    pub fn bool_or(&self, name: &str, fallback: bool) -> bool {
        self.value(name)
            .and_then(|v| v.as_bool())
            .unwrap_or(fallback)
    }
}

/// Everything a generator needs.
pub struct Ctx<'a> {
    pub content: &'a Content,
    pub exercise: &'a Exercise,
    pub params: Params<'a>,
    pub rng: Rng,
    pub index: u32,
}

impl Ctx<'_> {
    pub fn data(&self) -> &Data {
        &self.content.data
    }

    pub fn kind(&self) -> &str {
        &self.exercise.kind
    }

    /// Random key from the `keys` param (all keys if absent): (tonic, prefer flats).
    pub fn key(&mut self, param: &str) -> Result<(PitchClass, bool, String), GenError> {
        let mut keys = self.params.strs(param);
        if keys.is_empty() {
            // generators without a `keys` param use every key
            keys = self.content.data.keys.keys().cloned().collect();
        }
        let id = self
            .rng
            .pick(&keys)
            .cloned()
            .ok_or_else(|| GenError("no keys".into()))?;
        let k = self
            .content
            .data
            .keys
            .get(&id)
            .ok_or_else(|| GenError(format!("unknown key {id}")))?;
        Ok((PitchClass::parse(&k.tonic)?, k.prefer == "flats", id))
    }

    pub fn bpm(&mut self, min_name: &str, max_name: &str, fallback: (i64, i64)) -> f64 {
        let lo = self.params.int_or(min_name, fallback.0);
        let hi = self.params.int_or(max_name, fallback.1).max(lo);
        self.rng.range(lo, hi) as f64
    }
}

pub fn note_event(n: Note, start: f64, dur: f64, voice: &str) -> NoteEvent {
    NoteEvent {
        start,
        dur,
        midi: n.midi(),
        name: n.name(),
        voice: voice.to_string(),
    }
}

// ---- registry ---------------------------------------------------------------------

type GenFn = fn(&mut Ctx) -> Result<Generated, GenError>;

/// Every generator ref used by content 0.2.0.
pub fn registry(reference: &str) -> Option<GenFn> {
    Some(match reference {
        "pitch.interval" => pitch::interval,
        "pitch.interval_compare" => pitch::interval_compare,
        "pitch.scale_degree" => pitch::scale_degree,
        "pitch.riff" => pitch::riff,
        "pitch.sing_note" => singing::sing_note,
        "pitch.sing_interval" => singing::sing_interval,
        "pitch.sing_scale_degree" => singing::sing_scale_degree,
        "bass.line" => bass::line,
        "bass.dictation" => bass::dictation,
        "harmony.chord" => harmony::chord,
        "harmony.voicing" => harmony::voicing,
        "harmony.progression" => harmony::progression,
        "groove.loop" => rhythm::groove_loop,
        "rhythm.cells" => rhythm::cells,
        "rhythm.listen_repeat" => rhythm::listen_repeat,
        "rhythm.dictation" => rhythm::dictation,
        "rhythm.find_the_one" => rhythm::find_the_one,
        "rhythm.identify_feel" => rhythm::identify_feel,
        "rhythm.identify_meter" => rhythm::identify_meter,
        "rhythm.hold_time" => rhythm::hold_time,
        "metronome.click_2_4" => metronome::click_2_4,
        "metronome.muted_bars" => metronome::muted_bars,
        "metronome.trainer" => metronome::trainer,
        "metronome.subdivision_switch" => metronome::subdivision_switch,
        "metronome.tempo_estimate" => metronome::tempo_estimate,
        "tuner.tune" => tuner::tune,
        "tuner.identify_string" => tuner::identify_string,
        "tuner.sharp_or_flat" => tuner::sharp_or_flat,
        "tuner.match_reference" => tuner::match_reference,
        "composition.example" => composition::example,
        "composition.staff_note" => composition::staff_note,
        "composition.instrument_map" => composition::instrument_map,
        "composition.key_signature" => composition::key_signature,
        "composition.rhythm_notate" => composition::rhythm_notate,
        "composition.compose" => composition::compose,
        _ => return None,
    })
}

/// Number of items an exercise asks (concept cards show one).
pub fn item_count(ex: &Exercise) -> u32 {
    if ex.kind == "concept_card" {
        1
    } else {
        ex.items.unwrap_or(1)
    }
}

/// Generate item `index` of an exercise. `salt` varies items between attempts.
pub fn generate(
    content: &Content,
    lesson: &Lesson,
    ex: &Exercise,
    index: u32,
    salt: u64,
) -> Result<Item, GenError> {
    let seed = rng::Rng::seed_from(&[&lesson.id, &ex.id, &index.to_string()], salt);
    let id = format!("{}/{}/{}/{seed:016x}", lesson.id, ex.id, index);
    let base = |g: Generated| Item {
        id: id.clone(),
        lesson_id: lesson.id.clone(),
        exercise_id: ex.id.clone(),
        index,
        seed,
        kind: ex.kind.clone(),
        skill: g.skill,
        question: g.question.unwrap_or(Question::Info),
        material: g.material,
        answer: g.answer,
    };
    if ex.kind == "multiple_choice" {
        return Ok(base(multiple_choice(ex, seed)?));
    }
    let Some(call) = &ex.generator else {
        return gen_err(format!("{}/{}: no generator", lesson.id, ex.id));
    };
    let def = content
        .generators
        .get(&call.reference)
        .ok_or_else(|| GenError(format!("unknown generator {}", call.reference)))?;
    let f = registry(&call.reference)
        .ok_or_else(|| GenError(format!("generator {} not implemented", call.reference)))?;
    let params = Params::new(&call.reference, def, &call.params, &content.data)?;
    let mut ctx = Ctx {
        content,
        exercise: ex,
        params,
        rng: Rng::new(seed),
        index,
    };
    let mut g = f(&mut ctx).map_err(|e| GenError(format!("{}/{}: {}", lesson.id, ex.id, e.0)))?;
    if ex.kind == "concept_card" {
        // a concept card only shows and plays its example
        g.question = Some(Question::Info);
        g.answer = Answer::None;
    }
    Ok(base(g))
}

/// `multiple_choice`: options from the exercise, shuffled with the item seed.
fn multiple_choice(ex: &Exercise, seed: u64) -> Result<Generated, GenError> {
    let choices = ex
        .choices
        .as_ref()
        .ok_or_else(|| GenError(format!("{}: multiple_choice without choices", ex.id)))?;
    let correct = choices
        .iter()
        .find(|c| c.correct)
        .ok_or_else(|| GenError(format!("{}: no correct choice", ex.id)))?;
    let mut options: Vec<Opt> = choices
        .iter()
        .map(|c| Opt::labelled(c.id.clone(), Some(c.label.clone())))
        .collect();
    Rng::new(seed).shuffle(&mut options);
    Ok(Generated {
        skill: None,
        question: Some(Question::Choice { options }),
        answer: Answer::Choice {
            id: correct.id.clone(),
        },
        material: Material::default(),
    })
}

// ---- lesson view (sent to the UI) -------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExerciseView {
    pub id: String,
    pub kind: String,
    pub prompt: Localized,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Localized>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<Localized>,
    pub items: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pass: Option<Pass>,
    pub feedback: Vec<String>,
    /// guided practice (addendum l): exercises with the same kind, options and modes
    /// share one help level ("interval_identify:P5,P8@asc,desc"); None = no guided help
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help_group: Option<String>,
}

/// Exercise kinds with guided, fading help (addendum l).
pub const GUIDED: [&str; 6] = [
    "interval_identify",
    "interval_compare",
    "scale_degree_identify",
    "chord_quality_identify",
    "chord_extension_identify",
    "chord_inversion_identify",
];

/// The help group of an exercise: its kind, the sorted option values and modes.
pub fn help_group(e: &Exercise) -> Option<String> {
    if !GUIDED.contains(&e.kind.as_str()) {
        return None;
    }
    let params = &e.generator.as_ref()?.params;
    let list = |k: &str| -> Vec<String> {
        let mut v: Vec<String> = match params.get(k) {
            Some(Value::Array(a)) => a
                .iter()
                .map(|x| {
                    x.as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| x.to_string())
                })
                .collect(),
            Some(Value::String(s)) => vec![s.clone()],
            _ => Vec::new(),
        };
        v.sort();
        v
    };
    let options = ["set", "degrees", "qualities", "inversions"]
        .iter()
        .map(|k| list(k))
        .find(|v| !v.is_empty())
        .unwrap_or_default();
    let mut key = format!("{}:{}", e.kind, options.join(","));
    let scale = list("scale");
    if !scale.is_empty() {
        key.push_str(&format!("/{}", scale.join(",")));
    }
    let modes = list("modes");
    if !modes.is_empty() {
        key.push_str(&format!("@{}", modes.join(",")));
    }
    Some(key)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonView {
    pub id: String,
    pub module: String,
    pub unit: String,
    pub level: String,
    pub title: Localized,
    pub goal: Localized,
    pub minutes: u32,
    pub checkpoint: bool,
    pub exercises: Vec<ExerciseView>,
    /// Salt for this attempt's items (new every time the lesson is opened).
    pub salt: String,
}

pub fn lesson_view(unit: &Unit, lesson: &Lesson, salt: u64) -> LessonView {
    LessonView {
        id: lesson.id.clone(),
        module: unit.module.clone(),
        unit: unit.id.clone(),
        level: unit.level.clone(),
        title: lesson.title.clone(),
        goal: lesson.goal.clone(),
        minutes: lesson.minutes,
        checkpoint: lesson.checkpoint,
        exercises: lesson
            .exercises
            .iter()
            .map(|e| ExerciseView {
                id: e.id.clone(),
                kind: e.kind.clone(),
                prompt: e.prompt.clone(),
                body: e.body.clone(),
                explanation: e.explanation.clone(),
                items: item_count(e),
                pass: e.pass.clone(),
                feedback: e.feedback.clone(),
                help_group: help_group(e),
            })
            .collect(),
        salt: format!("{salt:016x}"),
    }
}

/// Answer sent by the UI.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UserAnswer {
    Choice {
        id: String,
    },
    Notes {
        notes: Vec<String>,
    },
    Slots {
        slots: Vec<u32>,
    },
    /// Tap times in ms relative to the first scored downbeat on the playback clock;
    /// the calibrated latency of `source` ("key", "mouse", "touch", "midi") is removed in Rust.
    #[serde(rename_all = "camelCase")]
    Taps {
        times_ms: Vec<f64>,
        #[serde(default)]
        source: Option<String>,
    },
    Number {
        value: f64,
    },
    /// Measured pitch per target (Hz) and how long it was held in tune (s).
    #[serde(rename_all = "camelCase")]
    Pitch {
        freqs: Vec<f64>,
        held_seconds: f64,
    },
    /// Piano key (MIDI) or string/fret.
    Position {
        midi: Option<i32>,
        string: Option<u32>,
        fret: Option<u32>,
    },
    /// The learner skipped / acknowledged (concept cards, compose tasks).
    Done,
    /// Notes played on screen, on MIDI, sung or played into the microphone, grouped in
    /// answer slots (a note or a chord each); `answer_input` reads them as the answer
    /// the item asks for (S8, AC14). `source`: screen | midi | voice | instrument.
    Played {
        source: String,
        slots: Vec<Vec<answer_input::PlayedNote>>,
        /// a slot answered with a typed token (degree palette, chord name) instead
        #[serde(default)]
        tokens: Vec<Option<String>>,
    },
}

#[cfg(test)]
mod tests;
