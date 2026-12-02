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
    /// item index → (correct, accuracy); None = skipped (singing, D-06)
    answers: BTreeMap<u32, Option<(bool, f64)>>,
}

/// An exercise whose items have all been answered.
#[derive(Debug, Clone, PartialEq)]
pub struct ExerciseEnd {
    pub items: u32,
    pub correct: u32,
    /// over the answered items
    pub accuracy: f64,
    pub skipped: u32,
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
        self.next_with(lesson_id, exercise_id, index, salt, 0, 0)
    }

    /// As `next`, for guided practice (owner addendum l): `variant` > 0 makes another
    /// item for the same step (a practice item that does not count), and a `help` level
    /// of 2–3 keeps intervals in the middle register (facilitated listening).
    pub fn next_with(
        &self,
        lesson_id: &str,
        exercise_id: &str,
        index: u32,
        salt: u64,
        variant: u32,
        help: u8,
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
        let gen_salt = if variant == 0 {
            salt
        } else {
            salt ^ (variant as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        };
        let eased: super::content::Exercise;
        let ex = if help >= 2
            && ex.generator.as_ref().is_some_and(|g| {
                g.reference == "pitch.interval" || g.reference == "pitch.interval_compare"
            }) {
            let mut e = ex.clone();
            if let Some(g) = e.generator.as_mut() {
                g.params
                    .insert("registers".into(), serde_json::json!(["mid"]));
            }
            eased = e;
            &eased
        } else {
            ex
        };
        let mut item = generate(c, lesson, ex, index, gen_salt)?;
        if variant > 0 || help > 0 {
            item.material.set("help", help as u64);
            item.material.set("variant", variant as u64);
        }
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
    fn record(&self, item: &Item, salt: u64, result: Option<(bool, f64)>) -> Option<ExerciseEnd> {
        let items = self.items_of(&item.lesson_id, &item.exercise_id).ok()?;
        let mut t = self.tallies.lock().ok()?;
        let key = tally_key(&item.lesson_id, &item.exercise_id, salt);
        let tally = t.entry(key.clone()).or_insert_with(|| Tally {
            items,
            ..Default::default()
        });
        tally.answers.insert(item.index, result);
        if (tally.answers.len() as u32) < tally.items {
            return None;
        }
        let tally = t.remove(&key)?;
        let answered: Vec<(bool, f64)> = tally.answers.values().flatten().copied().collect();
        let n = answered.len().max(1) as f64;
        Some(ExerciseEnd {
            items: tally.items,
            correct: answered.iter().filter(|(c, _)| *c).count() as u32,
            accuracy: answered.iter().map(|(_, a)| a).sum::<f64>() / n,
            skipped: tally.items.saturating_sub(answered.len() as u32),
        })
    }

    /// Score an answer. The third value is set when it completes its exercise.
    pub fn answer(
        &self,
        item_id: &str,
        answer: &UserAnswer,
        ctx: &super::score::ScoreContext,
    ) -> Result<(Item, Score, Option<ExerciseEnd>), GenError> {
        self.answer_with(item_id, answer, ctx, false)
    }

    /// Score an answer; a `practice` answer (help 2–3, addendum l) is scored for the
    /// feedback but does not count towards its exercise.
    pub fn answer_with(
        &self,
        item_id: &str,
        answer: &UserAnswer,
        ctx: &super::score::ScoreContext,
        practice: bool,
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
        let mut s = super::answer_input::score_any(&item, ex, answer, &c.data, ctx)?;
        s.practice = practice;
        let end = if practice {
            None
        } else {
            self.record(&item, salt, Some((s.correct, s.accuracy)))
        };
        Ok((item, s, end))
    }

    /// Skip a singing item ("Non posso cantare ora", D-06): neither right nor wrong.
    pub fn skip(&self, item_id: &str) -> Result<(Item, Option<ExerciseEnd>), GenError> {
        let (item, salt) = {
            let g = self
                .items
                .lock()
                .map_err(|_| GenError("state poisoned".into()))?;
            g.0.get(item_id)
                .cloned()
                .ok_or_else(|| GenError(format!("unknown or expired item {item_id}")))?
        };
        if item.material.extra.get("singing").and_then(|v| v.as_bool()) != Some(true) {
            return gen_err(format!("{} items cannot be skipped", item.kind));
        }
        let end = self.record(&item, salt, None);
        Ok((item, end))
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
    fn exercises_help_practice_items_do_not_count() {
        let rt = Runtime::load(&repo_content_dir());
        let view = rt.lesson("ear-l1-u1-l2", 5).unwrap();
        let ex = view
            .exercises
            .iter()
            .find(|e| e.kind == "interval_identify")
            .unwrap();
        rt.begin_exercise(&view.id, &ex.id, 5, ex.items);
        // practice variants of step 0 at help 3: other items, middle register, not counted
        let first = rt.next(&view.id, &ex.id, 0, 5).unwrap();
        for v in 1..=4 {
            let p = rt.next_with(&view.id, &ex.id, 0, 5, v, 3).unwrap();
            assert_ne!(p.id, first.id);
            assert_eq!(p.material.extra["register"], "mid");
            let crate::exercises::Answer::Choice { id } = p.answer.clone() else {
                panic!()
            };
            let (_, s, end) = rt
                .answer_with(&p.id, &UserAnswer::Choice { id }, &Default::default(), true)
                .unwrap();
            assert!(s.correct && s.practice);
            assert_eq!(end, None);
        }
        // the counted answers still end the exercise after `items` of them
        let mut end = None;
        for i in 0..ex.items {
            let it = rt.next(&view.id, &ex.id, i, 5).unwrap();
            let crate::exercises::Answer::Choice { id } = it.answer.clone() else {
                panic!()
            };
            end = rt
                .answer(&it.id, &UserAnswer::Choice { id }, &Default::default())
                .unwrap()
                .2;
        }
        assert_eq!(end.map(|e| e.correct), Some(ex.items));
    }

    #[test]
    fn exercises_singing_skip_is_neither_right_nor_wrong() {
        let rt = Runtime::load(&repo_content_dir());
        let view = rt.lesson("ear-l1-u1-l2", 7).unwrap();
        let ex = view
            .exercises
            .iter()
            .find(|e| e.kind == "sing_note")
            .unwrap();
        rt.begin_exercise(&view.id, &ex.id, 7, ex.items);
        let mut end = None;
        for i in 0..ex.items {
            let item = rt.next(&view.id, &ex.id, i, 7).unwrap();
            let (_, e) = rt.skip(&item.id).unwrap();
            end = e;
        }
        let end = end.expect("all items skipped ends the exercise");
        assert_eq!((end.skipped, end.correct), (ex.items, 0));
    }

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
        // only singing items can be skipped
        let other = rt.next(&view.id, &ex.id, 1, 3).unwrap();
        assert!(rt.skip(&other.id).is_err());
        assert!(broken.lesson("ear-l2-u1-l1", 0).is_err());
    }
}
