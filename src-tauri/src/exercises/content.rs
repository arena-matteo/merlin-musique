//! Typed view of the bundled content (`content/`, schema 1.x): manifest, modules,
//! units, lessons and the generator data tables. Unknown schema majors are refused.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Content schema major this build understands.
pub const SCHEMA_MAJOR: u64 = 1;

pub type Localized = BTreeMap<String, String>;

#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error("content file {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("content file {path}: {source}")]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("content schema {found} is not supported (this build reads {SCHEMA_MAJOR}.x)")]
    Schema { found: String },
    #[error("content: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub schema_version: String,
    pub content_version: String,
    pub languages: Vec<String>,
    pub default_language: String,
    pub modules: Vec<ModuleRef>,
    pub generators: Vec<String>,
    pub feedback: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModuleRef {
    pub id: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Module {
    pub id: String,
    pub title: Localized,
    pub description: Localized,
    pub levels: Vec<Level>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub id: String,
    pub order: u32,
    pub title: Localized,
    pub description: Localized,
    pub prerequisites: Vec<String>,
    pub units: Vec<String>,
    pub checkpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    pub id: String,
    pub module: String,
    pub level: String,
    pub title: Localized,
    #[serde(default)]
    pub description: Localized,
    #[serde(default)]
    pub prerequisites: Vec<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    pub lessons: Vec<Lesson>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lesson {
    pub id: String,
    pub order: u32,
    pub title: Localized,
    pub goal: Localized,
    pub minutes: u32,
    #[serde(default)]
    pub checkpoint: bool,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub prerequisites: Vec<String>,
    pub exercises: Vec<Exercise>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Exercise {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub prompt: Localized,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Localized>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<GeneratorCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<Choice>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<Pass>,
    #[serde(default)]
    pub feedback: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explanation: Option<Localized>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratorCall {
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(default)]
    pub params: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub label: Localized,
    pub correct: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pass {
    pub min_accuracy: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing_window: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_mean_offset_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_sd_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_cents: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_seconds: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GeneratorFile {
    pub namespace: String,
    pub generators: Vec<GeneratorDef>,
    #[serde(default)]
    pub data: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GeneratorDef {
    pub id: String,
    #[serde(default)]
    pub constraints: Vec<String>,
    #[serde(default)]
    pub params: BTreeMap<String, ParamDef>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamDef {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, rename = "enum")]
    pub allowed: Option<Vec<Value>>,
    #[serde(default)]
    pub data_ref: Option<String>,
    #[serde(default)]
    pub default: Option<Value>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
}

// ---- data tables -------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct IntervalDef {
    pub number: i32,
    pub quality: String,
    pub semitones: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScaleDef {
    pub degrees: Vec<String>,
    #[serde(default)]
    pub label: Localized,
}

#[derive(Debug, Clone, Deserialize)]
pub struct KeyDef {
    pub tonic: String,
    pub prefer: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QualityDef {
    pub suffix: String,
    pub intervals: Vec<String>,
    pub family: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VoicingDef {
    pub quality: String,
    pub instrument: String,
    pub offsets: Vec<i32>,
    #[serde(default)]
    pub invertible: bool,
    #[serde(default)]
    pub label: Localized,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ChordRef {
    Numeral(String),
    Slash { rn: String, bass: String },
}

impl ChordRef {
    pub fn numeral(&self) -> &str {
        match self {
            ChordRef::Numeral(n) => n,
            ChordRef::Slash { rn, .. } => rn,
        }
    }
    pub fn bass(&self) -> Option<&str> {
        match self {
            ChordRef::Numeral(_) => None,
            ChordRef::Slash { bass, .. } => Some(bass),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProgressionDef {
    pub family: String,
    pub mode: String,
    pub level: u32,
    pub chords: Vec<ChordRef>,
    pub bars: Vec<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CellDef {
    pub grid: String,
    pub slots: String,
    pub count: String,
    pub level: u32,
    #[serde(default)]
    pub label: Localized,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MeterDef {
    pub signature: String,
    pub grouping: Vec<u32>,
    pub pulse: String,
    #[serde(rename = "type")]
    pub kind: String,
}

impl MeterDef {
    /// Pulses per bar (quarters, or eighths for x/8 meters).
    pub fn pulses(&self) -> u32 {
        self.grouping.iter().sum()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PatternDef {
    pub style: String,
    pub meter: String,
    pub grid: String,
    pub lanes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TemplateDef {
    #[serde(default)]
    pub tags: Vec<String>,
    pub level: u32,
    pub steps: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TuningDef {
    pub instrument: String,
    pub strings: Vec<String>,
    #[serde(default)]
    pub label: Localized,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClefDef {
    pub lines: Vec<String>,
    pub spaces: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RangeDef {
    pub clef: String,
    pub low: String,
    pub high: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentDef {
    pub clef: String,
    pub written_offset: i32,
    pub low: String,
    pub high: String,
    #[serde(default)]
    pub default_tuning: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeySignatureDef {
    pub sharps: u32,
    pub flats: u32,
    pub accidentals: Vec<String>,
    pub relative_minor: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BriefDef {
    pub task: String,
    pub progression: String,
    pub scale: String,
    pub bars: u32,
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub checks: Vec<String>,
}

/// All data tables, keyed by "<namespace>:<table>" names used in `dataRef`.
#[derive(Debug, Clone, Default)]
pub struct Data {
    pub intervals: BTreeMap<String, IntervalDef>,
    pub scales: BTreeMap<String, ScaleDef>,
    pub keys: BTreeMap<String, KeyDef>,
    pub qualities: BTreeMap<String, QualityDef>,
    pub voicings: BTreeMap<String, VoicingDef>,
    pub progressions: BTreeMap<String, ProgressionDef>,
    pub cells: BTreeMap<String, CellDef>,
    pub meters: BTreeMap<String, MeterDef>,
    pub patterns: BTreeMap<String, PatternDef>,
    pub templates: BTreeMap<String, TemplateDef>,
    pub tunings: BTreeMap<String, TuningDef>,
    pub clefs: BTreeMap<String, ClefDef>,
    pub ranges: BTreeMap<String, RangeDef>,
    pub instruments: BTreeMap<String, InstrumentDef>,
    pub key_signatures: BTreeMap<String, KeySignatureDef>,
    pub briefs: BTreeMap<String, BriefDef>,
    /// Raw tables, for `dataRef` checks: "pitch:intervals" → ids.
    pub ids: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct Content {
    pub manifest: Manifest,
    pub modules: Vec<Module>,
    pub units: BTreeMap<String, Unit>,
    /// lesson id → (unit id, index in the unit)
    pub lesson_index: BTreeMap<String, (String, usize)>,
    /// "namespace.id" → definition
    pub generators: BTreeMap<String, GeneratorDef>,
    pub data: Data,
    pub feedback: BTreeMap<String, Localized>,
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, ContentError> {
    let text = std::fs::read_to_string(path).map_err(|source| ContentError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| ContentError::Json {
        path: path.to_path_buf(),
        source,
    })
}

fn table<T: serde::de::DeserializeOwned>(
    files: &BTreeMap<String, GeneratorFile>,
    ns: &str,
    name: &str,
    ids: &mut BTreeMap<String, Vec<String>>,
) -> Result<BTreeMap<String, T>, ContentError> {
    let Some(raw) = files.get(ns).and_then(|f| f.data.get(name)) else {
        return Ok(BTreeMap::new());
    };
    let parsed: BTreeMap<String, T> = serde_json::from_value(raw.clone())
        .map_err(|e| ContentError::Invalid(format!("{ns}:{name}: {e}")))?;
    ids.insert(format!("{ns}:{name}"), parsed.keys().cloned().collect());
    Ok(parsed)
}

impl Content {
    /// Load `dir/manifest.json` and everything it references.
    pub fn load(dir: &Path) -> Result<Self, ContentError> {
        let manifest: Manifest = read(&dir.join("manifest.json"))?;
        let major = manifest
            .schema_version
            .split('.')
            .next()
            .and_then(|m| m.parse::<u64>().ok());
        if major != Some(SCHEMA_MAJOR) {
            return Err(ContentError::Schema {
                found: manifest.schema_version.clone(),
            });
        }
        let mut modules = Vec::new();
        let mut units = BTreeMap::new();
        let mut lesson_index = BTreeMap::new();
        for m in &manifest.modules {
            let path = dir.join(&m.path);
            let module: Module = read(&path)?;
            let base = path.parent().unwrap_or(dir).join("units");
            for level in &module.levels {
                for uid in &level.units {
                    let unit: Unit = read(&base.join(format!("{uid}.json")))?;
                    for (i, l) in unit.lessons.iter().enumerate() {
                        if lesson_index
                            .insert(l.id.clone(), (unit.id.clone(), i))
                            .is_some()
                        {
                            return Err(ContentError::Invalid(format!(
                                "duplicate lesson {}",
                                l.id
                            )));
                        }
                    }
                    units.insert(unit.id.clone(), unit);
                }
            }
            modules.push(module);
        }
        let mut files = BTreeMap::new();
        let mut generators = BTreeMap::new();
        for g in &manifest.generators {
            let file: GeneratorFile = read(&dir.join(g))?;
            for def in &file.generators {
                generators.insert(format!("{}.{}", file.namespace, def.id), def.clone());
            }
            files.insert(file.namespace.clone(), file);
        }
        let mut ids = BTreeMap::new();
        let data = Data {
            intervals: table(&files, "pitch", "intervals", &mut ids)?,
            scales: table(&files, "pitch", "scales", &mut ids)?,
            keys: table(&files, "pitch", "keys", &mut ids)?,
            qualities: table(&files, "harmony", "qualities", &mut ids)?,
            voicings: table(&files, "harmony", "voicings", &mut ids)?,
            progressions: table(&files, "harmony", "progressions", &mut ids)?,
            cells: table(&files, "rhythm", "cells", &mut ids)?,
            meters: table(&files, "rhythm", "meters", &mut ids)?,
            patterns: table(&files, "groove", "patterns", &mut ids)?,
            templates: table(&files, "bass", "templates", &mut ids)?,
            tunings: table(&files, "tuner", "tunings", &mut ids)?,
            clefs: table(&files, "composition", "clefs", &mut ids)?,
            ranges: table(&files, "composition", "ranges", &mut ids)?,
            instruments: table(&files, "composition", "instruments", &mut ids)?,
            key_signatures: table(&files, "composition", "keySignatures", &mut ids)?,
            briefs: table(&files, "composition", "briefs", &mut ids)?,
            ids,
        };
        #[derive(Deserialize)]
        struct FeedbackFile {
            messages: BTreeMap<String, Value>,
        }
        let fb: FeedbackFile = read(&dir.join(&manifest.feedback))?;
        let feedback = fb
            .messages
            .into_iter()
            .map(|(k, v)| {
                let loc: Localized = v
                    .as_object()
                    .map(|o| {
                        o.iter()
                            .filter_map(|(l, t)| t.as_str().map(|t| (l.clone(), t.to_string())))
                            .collect()
                    })
                    .unwrap_or_default();
                (k, loc)
            })
            .collect();
        Ok(Self {
            manifest,
            modules,
            units,
            lesson_index,
            generators,
            data,
            feedback,
        })
    }

    pub fn lesson(&self, id: &str) -> Option<(&Unit, &Lesson)> {
        let (uid, i) = self.lesson_index.get(id)?;
        let unit = self.units.get(uid)?;
        Some((unit, unit.lessons.get(*i)?))
    }

    /// Lessons in path order (module → level → unit → lesson).
    pub fn lessons(&self) -> impl Iterator<Item = (&Unit, &Lesson)> {
        self.modules.iter().flat_map(move |m| {
            m.levels.iter().flat_map(move |l| {
                l.units
                    .iter()
                    .filter_map(move |u| self.units.get(u))
                    .flat_map(|u| u.lessons.iter().map(move |les| (u, les)))
            })
        })
    }
}

/// The repository's `content/` folder (tests and dev builds).
pub fn repo_content_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../content")
}
