//! Session state behind the Tauri commands: the loaded content and the items
//! handed to the UI (their answer keys stay here until answered).

use super::content::{Content, ContentError};
use super::score::{Score, score};
use super::{GenError, Item, LessonView, UserAnswer, generate, item_count, lesson_view};
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::Mutex;

/// Items kept for answering; older ones are dropped first.
const MAX_ITEMS: usize = 512;

pub struct Runtime {
    content: Result<Content, String>,
    items: Mutex<(BTreeMap<String, Item>, VecDeque<String>)>,
}

impl Runtime {
    pub fn load(dir: &Path) -> Self {
        Self {
            content: Content::load(dir).map_err(|e: ContentError| e.to_string()),
            items: Mutex::new((BTreeMap::new(), VecDeque::new())),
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
        if map.insert(item.id.clone(), item.clone()).is_none() {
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
            .cloned()
            .ok_or_else(|| GenError(format!("unknown or expired item {item_id}")))
    }

    pub fn answer(
        &self,
        item_id: &str,
        answer: &UserAnswer,
        ctx: &super::score::ScoreContext,
    ) -> Result<(Item, Score), GenError> {
        let item = {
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
        let s = score(&item, ex, answer, ctx)?;
        Ok((item, s))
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
        let (_, s) = rt
            .answer(&item.id, &UserAnswer::Choice { id }, &Default::default())
            .unwrap();
        assert!(s.correct);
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
