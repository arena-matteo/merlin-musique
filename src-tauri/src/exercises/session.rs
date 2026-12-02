//! A lesson attempt as the UI drives it (Phase 3 S7): load, items, answers,
//! completion, with their activity-log events (D-16, SPEC §9). The Tauri commands
//! are thin wrappers, so the scripted runs of `npm run test:content-playable --
//! --check-log` go through exactly this code and read the real log file.
//!
//! Events: `lesson.load`, `exercise.start` (item 0 handed out), `exercise.item`,
//! `exercise.answer`, `exercise.end` (all items answered), `lesson.complete`.

use super::content::Localized;
use super::runtime::Runtime;
use super::score::{Score, ScoreContext};
use super::{GenError, Item, LessonView, UserAnswer};
use crate::logging::{Logger, Source};
use crate::storage::{self, DataDir, learner::Learner};
use serde::Serialize;
use serde_json::json;
use std::sync::Mutex;

pub struct Lessons<'a> {
    pub rt: &'a Runtime,
    pub learner: &'a Mutex<Learner>,
    pub logger: &'a Logger,
    pub data: &'a DataDir,
}

/// One lesson in the module outline, with the learner's best result.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonEntry {
    pub id: String,
    pub title: Localized,
    pub goal: Localized,
    pub minutes: u32,
    pub checkpoint: bool,
    pub exercises: usize,
    pub best_accuracy: Option<f64>,
    pub passed: bool,
    pub attempts: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitEntry {
    pub id: String,
    pub title: Localized,
    pub description: Localized,
    pub lessons: Vec<LessonEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelEntry {
    pub id: String,
    pub title: Localized,
    pub description: Localized,
    pub units: Vec<UnitEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleOutline {
    pub id: String,
    pub title: Localized,
    pub description: Localized,
    pub levels: Vec<LevelEntry>,
}

impl Lessons<'_> {
    fn err(&self, what: &str, e: GenError) -> GenError {
        self.logger.error(
            Source::Core,
            "exercise.error",
            json!({"action": what, "detail": e.0}),
        );
        e
    }

    /// Levels, units and lessons of a module with the learner's progress.
    /// (Unlocking and XP come with the progression system, S10.)
    pub fn outline(&self, module: &str) -> Result<ModuleOutline, GenError> {
        let c = self
            .rt
            .content()
            .map_err(|e| self.err("module_outline", e))?;
        let m = c.modules.iter().find(|m| m.id == module).ok_or_else(|| {
            self.err(
                "module_outline",
                GenError(format!("unknown module {module}")),
            )
        })?;
        let progress = self
            .learner
            .lock()
            .map(|l| l.progress.lessons.clone())
            .unwrap_or_default();
        let levels = m
            .levels
            .iter()
            .map(|lv| LevelEntry {
                id: lv.id.clone(),
                title: lv.title.clone(),
                description: lv.description.clone(),
                units: lv
                    .units
                    .iter()
                    .filter_map(|u| c.units.get(u))
                    .map(|u| UnitEntry {
                        id: u.id.clone(),
                        title: u.title.clone(),
                        description: u.description.clone(),
                        lessons: u
                            .lessons
                            .iter()
                            .map(|l| {
                                let p = progress.get(&l.id);
                                LessonEntry {
                                    id: l.id.clone(),
                                    title: l.title.clone(),
                                    goal: l.goal.clone(),
                                    minutes: l.minutes,
                                    checkpoint: l.checkpoint,
                                    exercises: l.exercises.len(),
                                    best_accuracy: p.map(|p| p.best_accuracy),
                                    passed: p.is_some_and(|p| p.passed),
                                    attempts: p.map(|p| p.attempts).unwrap_or(0),
                                }
                            })
                            .collect(),
                    })
                    .collect(),
            })
            .collect();
        Ok(ModuleOutline {
            id: m.id.clone(),
            title: m.title.clone(),
            description: m.description.clone(),
            levels,
        })
    }

    /// Open a lesson with a fresh salt, so every attempt gets new items.
    pub fn load(&self, lesson_id: &str, salt: u64) -> Result<LessonView, GenError> {
        let view = self
            .rt
            .lesson(lesson_id, salt)
            .map_err(|e| self.err("lesson_load", e))?;
        self.logger.info(
            Source::Core,
            "lesson.load",
            json!({"lessonId": view.id, "module": view.module, "exercises": view.exercises.len(), "salt": view.salt}),
        );
        Ok(view)
    }

    pub fn next(
        &self,
        lesson_id: &str,
        exercise_id: &str,
        index: u32,
        salt: u64,
    ) -> Result<Item, GenError> {
        self.next_with(lesson_id, exercise_id, index, salt, 0, 0)
    }

    /// As `next`, with guided-practice variants and the help level (addendum l).
    pub fn next_with(
        &self,
        lesson_id: &str,
        exercise_id: &str,
        index: u32,
        salt: u64,
        variant: u32,
        help: u8,
    ) -> Result<Item, GenError> {
        let item = self
            .rt
            .next_with(lesson_id, exercise_id, index, salt, variant, help)
            .map_err(|e| self.err("item_next", e))?;
        if index == 0 && variant == 0 {
            let items = self.rt.items_of(lesson_id, exercise_id).unwrap_or(1);
            self.rt.begin_exercise(lesson_id, exercise_id, salt, items);
            self.logger.info(
                Source::Core,
                "exercise.start",
                json!({"lessonId": lesson_id, "exerciseId": exercise_id, "kind": item.kind,
                       "items": items, "salt": format!("{salt:x}")}),
            );
        }
        self.logger.info(
            Source::Core,
            "exercise.item",
            json!({"itemId": item.id, "kind": item.kind, "skill": item.skill, "index": index,
                   "variant": variant, "help": help}),
        );
        Ok(item)
    }

    /// Score an answer, append it to attempts.jsonl and reschedule the item's skill
    /// (FSRS). `elapsed_ms` (time to answer) feeds the Hard/Easy ratings; concept
    /// cards are not reviewed.
    pub fn answer(
        &self,
        item_id: &str,
        answer: &UserAnswer,
        elapsed_ms: Option<f64>,
        ctx: &ScoreContext,
    ) -> Result<Score, GenError> {
        self.answer_with(item_id, answer, elapsed_ms, ctx, 0)
    }

    /// As `answer`, with the help level the item was shown at (addendum l): with help
    /// 2–3 the answer is practice — feedback only, not counted, not reviewed.
    pub fn answer_with(
        &self,
        item_id: &str,
        answer: &UserAnswer,
        elapsed_ms: Option<f64>,
        ctx: &ScoreContext,
        help: u8,
    ) -> Result<Score, GenError> {
        let practice = help >= 2;
        let (item, score, end) = self
            .rt
            .answer_with(item_id, answer, ctx, practice)
            .map_err(|e| self.err("item_answer", e))?;
        if practice {
            self.logger.info(
                Source::Core,
                "exercise.practice",
                json!({"lessonId": item.lesson_id, "exerciseId": item.exercise_id, "index": item.index,
                       "itemId": item.id, "kind": item.kind, "help": help, "correct": score.correct,
                       "accuracy": score.accuracy, "elapsedMs": elapsed_ms, "answer": answer,
                       "expected": score.expected,
                       "feedback": score.feedback.iter().map(|f| &f.code).collect::<Vec<_>>()}),
            );
            return Ok(score);
        }
        let now = time::OffsetDateTime::now_utc();
        let reviewed = item.kind != "concept_card";
        let rating = reviewed.then(|| {
            crate::review::rating_for(
                score.correct,
                score.accuracy,
                elapsed_ms,
                score.timing.as_deref(),
            )
        });
        let mut card = None;
        if let (Some(skill), Some(r)) = (&item.skill, rating)
            && let Ok(mut l) = self.learner.lock()
        {
            card = Some(l.review.record(skill, r, now));
            if let Err(e) = l.save_review(self.data) {
                self.logger.error(
                    Source::Storage,
                    "review.save_error",
                    json!({"error": e.to_string()}),
                );
            }
        }
        if reviewed {
            let attempt = storage::learner::Attempt {
                ts: crate::review::fmt(now),
                session: self.logger.session().to_string(),
                lesson_id: item.lesson_id.clone(),
                exercise_id: item.exercise_id.clone(),
                item_key: item.skill.clone().unwrap_or_else(|| item.id.clone()),
                correct: score.correct,
                offsets_ms: score
                    .details
                    .get("offsetsMs")
                    .and_then(|v| serde_json::from_value(v.clone()).ok()),
                answer: serde_json::to_value(answer).unwrap_or_default(),
                expected: serde_json::to_value(&score.expected).unwrap_or_default(),
                rating,
            };
            if let Err(e) = storage::learner::append_attempt(self.data, &attempt) {
                self.logger.error(
                    Source::Storage,
                    "attempts.save_error",
                    json!({"error": e.to_string()}),
                );
            }
        }
        self.logger.info(
            Source::Core,
            "exercise.answer",
            json!({"lessonId": item.lesson_id, "exerciseId": item.exercise_id, "index": item.index,
                   "itemId": item.id, "kind": item.kind, "skill": item.skill,
                   "correct": score.correct, "accuracy": score.accuracy, "timing": score.timing,
                   "elapsedMs": elapsed_ms, "rating": rating, "help": help,
                   "due": card.as_ref().map(|c| c.due.clone()),
                   "answer": answer, "expected": score.expected,
                   "feedback": score.feedback.iter().map(|f| &f.code).collect::<Vec<_>>()}),
        );
        if let Some(end) = end {
            let pass = self.rt.content().ok().and_then(|c| {
                c.lesson(&item.lesson_id)
                    .and_then(|(_, l)| l.exercises.iter().find(|e| e.id == item.exercise_id))
                    .and_then(|e| e.pass.as_ref().map(|p| p.min_accuracy))
            });
            self.logger.info(
                Source::Core,
                "exercise.end",
                json!({"lessonId": item.lesson_id, "exerciseId": item.exercise_id, "kind": item.kind,
                       "items": end.items, "correct": end.correct, "accuracy": end.accuracy,
                       "skipped": end.skipped,
                       "passed": end.skipped == end.items || pass.is_none_or(|min| end.accuracy >= min)}),
            );
        }
        Ok(score)
    }

    /// Skip a singing item (D-06): logged, not scored, not reviewed.
    pub fn skip(&self, item_id: &str, reason: &str) -> Result<(), GenError> {
        let (item, end) = self
            .rt
            .skip(item_id)
            .map_err(|e| self.err("item_skip", e))?;
        self.logger.info(
            Source::Core,
            "exercise.skip",
            json!({"lessonId": item.lesson_id, "exerciseId": item.exercise_id, "index": item.index,
                   "itemId": item.id, "kind": item.kind, "reason": reason}),
        );
        if let Some(end) = end {
            self.logger.info(
                Source::Core,
                "exercise.end",
                json!({"lessonId": item.lesson_id, "exerciseId": item.exercise_id, "kind": item.kind,
                       "items": end.items, "correct": end.correct, "accuracy": end.accuracy,
                       "skipped": end.skipped, "passed": true}),
            );
        }
        Ok(())
    }

    /// Record the end of a lesson attempt in progress.json (best result kept).
    pub fn complete(
        &self,
        lesson_id: &str,
        accuracy: f64,
        passed: bool,
    ) -> Result<storage::learner::LessonProgress, String> {
        let mut l = self.learner.lock().map_err(|e| e.to_string())?;
        if let Ok(c) = self.rt.content() {
            l.progress.content_version = c.manifest.content_version.clone();
        }
        l.progress
            .record_lesson(lesson_id, accuracy, passed, time::OffsetDateTime::now_utc());
        l.save_progress(self.data).map_err(|e| {
            self.logger.error(
                Source::Storage,
                "progress.save_error",
                json!({"error": e.to_string()}),
            );
            e.to_string()
        })?;
        let p = l.progress.lessons[lesson_id].clone();
        self.logger.info(
            Source::Storage,
            "lesson.complete",
            json!({"lessonId": lesson_id, "accuracy": accuracy, "passed": passed,
                   "best": p.best_accuracy, "attempts": p.attempts}),
        );
        Ok(p)
    }
}
