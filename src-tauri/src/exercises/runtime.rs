//! Session state behind the Tauri commands: the loaded content and the items
//! handed to the UI (their answer keys stay here until answered).

use super::content::{Content, ContentError};
use super::score::Score;
use super::{
    Answer, GenError, Item, LessonView, UserAnswer, gen_err, generate, item_count, lesson_view,
};
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::Mutex;

/// Items kept for answering; older ones are dropped first.
const MAX_ITEMS: usize = 512;

pub struct Runtime {
    content: Result<Content, String>,
    items: Mutex<(ItemMap, VecDeque<String>)>,
    /// open exercises: answers so far, for `exercise.end`
    tallies: Mutex<BTreeMap<String, Tally>>,
}

/// item id → (item, salt of the lesson attempt)
type ItemMap = BTreeMap<String, (Item, u64)>;

/// Answers of one exercise in one lesson attempt.
#[derive(Debug, Default)]
struct Tally {
    items: u32,
    /// item index → (correct, accuracy)
    answers: BTreeMap<u32, (bool, f64)>,
}

/// An exercise whose items have all been answered.
#[derive(Debug, Clone, PartialEq)]
pub struct ExerciseEnd {
    pub items: u32,
    pub correct: u32,
    pub accuracy: f64,
}

fn tally_key(lesson_id: &str, exercise_id: &str, salt: u64) -> String {
    format!("{lesson_id}/{exercise_id}/{salt:x}")
}

impl Runtime {
    pub fn load(dir: &Path) -> Self {
        Self {
            content: Content::load(dir).map_err(|e: ContentError| e.to_string()),
            items: Mutex::new((BTreeMap::new(), VecDeque::new())),
            tallies: Mutex::new(BTreeMap::new()),
        }
    }

    pub fn content(&self) -> Result<&Content, GenError> {
        self.content.as_ref().map_err(|e| GenError(e.clone()))
    }

    pub fn lesson(&self, id: &str, salt: u64) -> Result<LessonView, GenError> {
        let c = self.content()?;
        let (unit, lesson) = c
            .lesson(id)
            .ok_or_else(|| GenError(format!("unknown lesson {id}")))?;
        Ok(lesson_view(unit, lesson, salt))
    }

    pub fn next(
        &self,
        lesson_id: &str,
        exercise_id: &str,
        index: u32,
        salt: u64,
    ) -> Result<Item, GenError> {
        let c = self.content()?;
        let (_, lesson) = c
            .lesson(lesson_id)
            .ok_or_else(|| GenError(format!("unknown lesson {lesson_id}")))?;
        let ex = lesson
            .exercises
            .iter()
            .find(|e| e.id == exercise_id)
            .ok_or_else(|| GenError(format!("unknown exercise {lesson_id}/{exercise_id}")))?;
        if index >= item_count(ex) {
            return Err(GenError(format!(
                "{lesson_id}/{exercise_id}: no item {index}"
            )));
        }
        let item = generate(c, lesson, ex, index, salt)?;
        let mut g = self
            .items
            .lock()
            .map_err(|_| GenError("state poisoned".into()))?;
        let (map, order) = &mut *g;
        if map.insert(item.id.clone(), (item.clone(), salt)).is_none() {
            order.push_back(item.id.clone());
        }
        while order.len() > MAX_ITEMS {
            if let Some(old) = order.pop_front() {
                map.remove(&old);
            }
        }
        Ok(item)
    }

    /// An item handed out earlier in this session.
    pub fn item(&self, item_id: &str) -> Result<Item, GenError> {
        let g = self
            .items
            .lock()
            .map_err(|_| GenError("state poisoned".into()))?;
        g.0.get(item_id)
            .map(|(i, _)| i.clone())
            .ok_or_else(|| GenError(format!("unknown or expired item {item_id}")))
    }

    /// Change the tempo of an item handed out earlier (the learner slows it down or
    /// speeds it up): material bpm, expected onsets, beat length, muted stretches and the
    /// ms fields of the material are rescaled, so playback and scoring stay in step.
    /// Returns the updated item and its previous bpm.
    pub fn set_tempo(&self, item_id: &str, bpm: f64) -> Result<(Item, f64), GenError> {
        if !(bpm.is_finite() && (20.0..=320.0).contains(&bpm)) {
            return gen_err(format!("tempo out of range: {bpm}"));
        }
        let mut g = self
            .items
            .lock()
            .map_err(|_| GenError("state poisoned".into()))?;
        let (item, _) =
            g.0.get_mut(item_id)
                .ok_or_else(|| GenError(format!("unknown or expired item {item_id}")))?;
        let Some(old) = item.material.bpm else {
            return gen_err(format!("item {item_id} has no tempo"));
        };
        retempo(item, old, bpm);
        Ok((item.clone(), old))
    }

    /// Number of items of an exercise.
    pub fn items_of(&self, lesson_id: &str, exercise_id: &str) -> Result<u32, GenError> {
        let c = self.content()?;
        c.lesson(lesson_id)
            .and_then(|(_, l)| l.exercises.iter().find(|e| e.id == exercise_id))
            .map(item_count)
            .ok_or_else(|| GenError(format!("unknown exercise {lesson_id}/{exercise_id}")))
    }

    /// Start (or restart) the tally of an exercise attempt.
    pub fn begin_exercise(&self, lesson_id: &str, exercise_id: &str, salt: u64, items: u32) {
        if let Ok(mut t) = self.tallies.lock() {
            // attempts left open (lesson quit) are dropped first
            if t.len() > 64 {
                t.clear();
            }
            t.insert(
                tally_key(lesson_id, exercise_id, salt),
                Tally {
                    items,
                    ..Default::default()
                },
            );
        }
    }

    /// Record an answer; returns the summary once every item has been answered.
    fn record(&self, item: &Item, salt: u64, correct: bool, accuracy: f64) -> Option<ExerciseEnd> {
        let items = self.items_of(&item.lesson_id, &item.exercise_id).ok()?;
        let mut t = self.tallies.lock().ok()?;
        let key = tally_key(&item.lesson_id, &item.exercise_id, salt);
        let tally = t.entry(key.clone()).or_insert_with(|| Tally {
            items,
            ..Default::default()
        });
        tally.answers.insert(item.index, (correct, accuracy));
        if (tally.answers.len() as u32) < tally.items {
            return None;
        }
        let tally = t.remove(&key)?;
        let n = tally.answers.len().max(1) as f64;
        Some(ExerciseEnd {
            items: tally.items,
            correct: tally.answers.values().filter(|(c, _)| *c).count() as u32,
            accuracy: tally.answers.values().map(|(_, a)| a).sum::<f64>() / n,
        })
    }

    /// Score an answer. The third value is set when it completes its exercise.
    pub fn answer(
        &self,
        item_id: &str,
        answer: &UserAnswer,
        ctx: &super::score::ScoreContext,
    ) -> Result<(Item, Score, Option<ExerciseEnd>), GenError> {
        let (item, salt) = {
            let g = self
                .items
                .lock()
                .map_err(|_| GenError("state poisoned".into()))?;
            g.0.get(item_id)
                .cloned()
                .ok_or_else(|| GenError(format!("unknown or expired item {item_id}")))?
        };
        let c = self.content()?;
        let (_, lesson) = c
            .lesson(&item.lesson_id)
            .ok_or_else(|| GenError("lesson gone".into()))?;
        let ex = lesson
            .exercises
            .iter()
            .find(|e| e.id == item.exercise_id)
            .ok_or_else(|| GenError("exercise gone".into()))?;
        let s = super::answer_input::score_any(&item, ex, answer, &c.data, ctx)?;
        let end = self.record(&item, salt, s.correct, s.accuracy);
        Ok((item, s, end))
    }
}

/// Rescale an item from `old` to `new` bpm (see `Runtime::set_tempo`).
pub fn retempo(item: &mut Item, old: f64, new: f64) {
    let k = old / new;
    item.material.bpm = Some(new);
    for key in ["scoreFromMs", "tapWindowMs"] {
        if let Some(v) = item.material.extra.get(key).and_then(|v| v.as_f64()) {
            item.material.set(key, v * k);
        }
    }
    if let Answer::Taps {
        onsets_ms,
        beat_ms,
        muted_ms,
        ..
    } = &mut item.answer
    {
        onsets_ms.iter_mut().for_each(|o| *o *= k);
        *beat_ms *= k;
        muted_ms.iter_mut().for_each(|(a, b)| {
            *a *= k;
            *b *= k;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercises::content::repo_content_dir;

    #[test]
    fn exercises_runtime_hands_out_items_and_scores_them() {
        let rt = Runtime::load(&repo_content_dir());
        let view = rt.lesson("ear-l2-u1-l1", 3).unwrap();
        assert_eq!(view.module, "ear");
        let ex = &view.exercises[1];
        let item = rt.next(&view.id, &ex.id, 0, 3).unwrap();
        // the key is not serialized for the UI
        let json = serde_json::to_value(&item).unwrap();
        assert!(json.get("answer").is_none());
        let crate::exercises::Answer::Choice { id } = item.answer.clone() else {
            panic!()
        };
        let (_, s, end) = rt
            .answer(&item.id, &UserAnswer::Choice { id }, &Default::default())
            .unwrap();
        assert!(s.correct);
        // the exercise has more items: not over yet
        assert_eq!(end, None);
        assert!(
            rt.answer("nope", &UserAnswer::Done, &Default::default())
                .is_err()
        );
        assert!(rt.next(&view.id, &ex.id, 99, 3).is_err());
        assert!(rt.lesson("missing", 0).is_err());
        let broken = Runtime::load(Path::new("/nonexistent"));
        assert!(broken.lesson("ear-l2-u1-l1", 0).is_err());
    }
}
