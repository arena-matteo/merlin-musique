//! Learner files (SPEC §7): profile.json, progress.json, review.json and
//! attempts.jsonl in the data folder. JSON files are written atomically and carry
//! `schema` for migrations; a corrupt file is kept aside as `<name>.corrupt` and
//! replaced by defaults, so progress is never silently overwritten by a bad read.

use super::{DataDir, StorageError, read_json, write_json};
use crate::review::{self, Card, Fsrs, Rating};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use time::OffsetDateTime;

pub const PROFILE_FILE: &str = "profile.json";
pub const PROGRESS_FILE: &str = "progress.json";
pub const REVIEW_FILE: &str = "review.json";
pub const ATTEMPTS_FILE: &str = "attempts.jsonl";
pub const PROFILE_SCHEMA: u32 = 1;
pub const PROGRESS_SCHEMA: u32 = 1;
pub const REVIEW_SCHEMA: u32 = 2;
/// Daily review session size (research/05).
pub const REVIEW_SESSION_MAX: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Streak {
    pub current: u32,
    pub best: u32,
    /// "YYYY-MM-DD" (local day)
    pub last_day: Option<String>,
    pub freezes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub schema: u32,
    pub created_at: String,
    pub xp_total: u64,
    pub streak: Streak,
    /// "YYYY-MM-DD" → XP earned that day
    pub daily: BTreeMap<String, u32>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            schema: PROFILE_SCHEMA,
            created_at: review::fmt(OffsetDateTime::now_utc()),
            xp_total: 0,
            streak: Streak::default(),
            daily: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LessonProgress {
    pub best_accuracy: f64,
    pub passed: bool,
    pub attempts: u32,
    pub last_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UnitState {
    Locked,
    Unlocked,
    Done,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Progress {
    pub schema: u32,
    /// Content version the progress was last written with; lessons are matched by
    /// stable id, so a content update keeps the learner's results.
    pub content_version: String,
    pub lessons: BTreeMap<String, LessonProgress>,
    pub units: BTreeMap<String, UnitState>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            schema: PROGRESS_SCHEMA,
            content_version: String::new(),
            lessons: BTreeMap::new(),
            units: BTreeMap::new(),
        }
    }
}

impl Progress {
    /// Record a finished lesson attempt; the best accuracy and "passed" never go back.
    pub fn record_lesson(
        &mut self,
        lesson_id: &str,
        accuracy: f64,
        passed: bool,
        now: OffsetDateTime,
    ) {
        let p = self.lessons.entry(lesson_id.to_string()).or_default();
        p.attempts += 1;
        p.best_accuracy = p.best_accuracy.max((accuracy * 1000.0).round() / 1000.0);
        p.passed |= passed;
        p.last_at = Some(review::fmt(now));
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReviewFile {
    pub schema: u32,
    pub scheduler: String,
    /// FSRS weights (empty = defaults).
    pub params: Vec<f64>,
    pub desired_retention: f64,
    pub items: BTreeMap<String, Card>,
}

impl Default for ReviewFile {
    fn default() -> Self {
        Self {
            schema: REVIEW_SCHEMA,
            scheduler: "fsrs".into(),
            params: review::DEFAULT_W.to_vec(),
            desired_retention: review::DESIRED_RETENTION,
            items: BTreeMap::new(),
        }
    }
}

impl ReviewFile {
    pub fn fsrs(&self) -> Fsrs {
        Fsrs::from_params(&self.params, self.desired_retention)
    }

    /// Schedule `key` after an answer rated `rating`.
    pub fn record(&mut self, key: &str, rating: Rating, now: OffsetDateTime) -> Card {
        let fsrs = self.fsrs();
        let card = self
            .items
            .entry(key.to_string())
            .or_insert_with(|| Card::new(now));
        fsrs.review(card, rating, now);
        card.clone()
    }
}

/// One line of attempts.jsonl.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    pub ts: String,
    pub session: String,
    pub lesson_id: String,
    pub exercise_id: String,
    pub item_key: String,
    pub correct: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offsets_ms: Option<Vec<Option<f64>>>,
    pub answer: Value,
    pub expected: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<Rating>,
}

// ---- load / save ---------------------------------------------------------------------

fn migrate(name: &str, mut raw: Value) -> Value {
    let schema = raw.get("schema").and_then(Value::as_u64).unwrap_or(0);
    if let Some(obj) = raw.as_object_mut() {
        match name {
            // review schema 1 (pre-release Leitner draft): keep the item keys as new FSRS cards
            REVIEW_FILE if schema < 2 => {
                let now = review::fmt(OffsetDateTime::now_utc());
                let keys: Vec<String> = obj
                    .get("items")
                    .and_then(Value::as_object)
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                let items: serde_json::Map<String, Value> = keys
                    .into_iter()
                    .map(|k| {
                        (
                            k,
                            serde_json::json!({"stability": 0.0, "difficulty": 0.0, "due": now,
                            "lastReview": null, "reps": 0, "lapses": 0, "state": "new"}),
                        )
                    })
                    .collect();
                obj.insert("items".into(), Value::Object(items));
                obj.insert("schema".into(), REVIEW_SCHEMA.into());
                obj.insert("scheduler".into(), "fsrs".into());
                obj.remove("boxes");
            }
            _ if schema == 0 => {
                obj.insert("schema".into(), 1.into());
            }
            _ => {}
        }
    }
    raw
}

/// Load a JSON learner file: missing → defaults; unreadable or newer schema →
/// kept aside as `.corrupt` (or `.newer`) and replaced by defaults, with a warning.
fn load<T: Default + serde::de::DeserializeOwned>(
    dir: &DataDir,
    name: &str,
    max_schema: u32,
) -> Result<(T, Option<String>), StorageError> {
    let path = dir.file(name);
    let set_aside = |suffix: &str, why: String| -> Result<(T, Option<String>), StorageError> {
        let aside = dir.file(&format!("{name}.{suffix}"));
        let _ = fs::rename(&path, &aside);
        Ok((
            T::default(),
            Some(format!("{name}: {why}; kept as {}", aside.display())),
        ))
    };
    let raw = match read_json::<Value>(&path) {
        Ok(None) => return Ok((T::default(), None)),
        Ok(Some(v)) => v,
        Err(StorageError::Json { source, .. }) => return set_aside("corrupt", source.to_string()),
        Err(e) => return Err(e),
    };
    if raw.get("schema").and_then(Value::as_u64).unwrap_or(0) > max_schema as u64 {
        return set_aside("newer", "written by a newer version".into());
    }
    match serde_json::from_value::<T>(migrate(name, raw)) {
        Ok(v) => Ok((v, None)),
        Err(e) => set_aside("corrupt", e.to_string()),
    }
}

/// Everything the app keeps about the learner, loaded once at start.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Learner {
    pub profile: Profile,
    pub progress: Progress,
    pub review: ReviewFile,
}

impl Learner {
    pub fn load(dir: &DataDir) -> Result<(Self, Vec<String>), StorageError> {
        let mut warnings = Vec::new();
        let (profile, w) = load::<Profile>(dir, PROFILE_FILE, PROFILE_SCHEMA)?;
        warnings.extend(w);
        let (progress, w) = load::<Progress>(dir, PROGRESS_FILE, PROGRESS_SCHEMA)?;
        warnings.extend(w);
        let (review, w) = load::<ReviewFile>(dir, REVIEW_FILE, REVIEW_SCHEMA)?;
        warnings.extend(w);
        Ok((
            Self {
                profile,
                progress,
                review,
            },
            warnings,
        ))
    }

    pub fn save_profile(&self, dir: &DataDir) -> Result<(), StorageError> {
        write_json(&dir.file(PROFILE_FILE), &self.profile)
    }
    pub fn save_progress(&self, dir: &DataDir) -> Result<(), StorageError> {
        write_json(&dir.file(PROGRESS_FILE), &self.progress)
    }
    pub fn save_review(&self, dir: &DataDir) -> Result<(), StorageError> {
        write_json(&dir.file(REVIEW_FILE), &self.review)
    }
    pub fn save_all(&self, dir: &DataDir) -> Result<(), StorageError> {
        self.save_profile(dir)?;
        self.save_progress(dir)?;
        self.save_review(dir)
    }
}

/// Append one attempt line (flushed to disk before returning).
pub fn append_attempt(dir: &DataDir, a: &Attempt) -> Result<(), StorageError> {
    let path = dir.file(ATTEMPTS_FILE);
    let mut line = serde_json::to_vec(a).map_err(|source| StorageError::Json {
        path: path.clone(),
        source,
    })?;
    line.push(b'\n');
    let io = |e| StorageError::Io {
        path: path.clone(),
        source: e,
    };
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(io)?;
    f.write_all(&line).map_err(io)?;
    f.sync_data().map_err(io)
}

/// Read attempts; a torn last line (crash during append) is skipped.
pub fn read_attempts(dir: &DataDir) -> Result<Vec<Attempt>, StorageError> {
    let path = dir.file(ATTEMPTS_FILE);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(StorageError::Io { path, source: e }),
    }
}

/// Review queue: due cards (most overdue, least retrievable first) plus items with
/// ≥ 2 errors in the last 3 sessions; at most `limit` keys (research/05).
pub fn review_queue(
    review: &ReviewFile,
    attempts: &[Attempt],
    now: OffsetDateTime,
    limit: usize,
) -> Vec<String> {
    let fsrs = review.fsrs();
    let mut due: Vec<(&String, f64)> = review
        .items
        .iter()
        .filter(|(_, c)| c.state != review::CardState::New && c.due_at() <= now)
        .map(|(k, c)| {
            let elapsed = c
                .last_review
                .as_deref()
                .and_then(review::parse)
                .map(|t| (now - t).as_seconds_f64() / 86_400.0)
                .unwrap_or(0.0);
            (k, fsrs.retrievability(elapsed, c.stability))
        })
        .collect();
    due.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(b.0)));
    // last 3 sessions, by first appearance from the end
    let mut sessions: Vec<&str> = Vec::new();
    for a in attempts.iter().rev() {
        if !sessions.contains(&a.session.as_str()) {
            if sessions.len() == 3 {
                break;
            }
            sessions.push(&a.session);
        }
    }
    let mut errors: BTreeMap<&str, u32> = BTreeMap::new();
    for a in attempts
        .iter()
        .filter(|a| !a.correct && sessions.contains(&a.session.as_str()))
    {
        *errors.entry(&a.item_key).or_default() += 1;
    }
    let mut out: Vec<String> = Vec::new();
    let mut seen = BTreeSet::new();
    for k in due
        .iter()
        .map(|(k, _)| k.as_str())
        .chain(errors.iter().filter(|(_, n)| **n >= 2).map(|(k, _)| *k))
    {
        if out.len() >= limit {
            break;
        }
        if seen.insert(k.to_string()) {
            out.push(k.to_string());
        }
    }
    out
}
