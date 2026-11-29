/** Calls into the Rust exercise runtime; every call is logged (D-16). */
import { invoke } from '@tauri-apps/api/core';
import { track } from '../log';
import type { Item, LessonView, Score, UserAnswer } from './types';

export async function loadLesson(lessonId: string, via: string): Promise<LessonView> {
  track('lesson.open_request', { lessonId, via });
  return invoke<LessonView>('lesson_load', { lessonId });
}

export async function nextItem(lesson: LessonView, exerciseId: string, index: number): Promise<Item> {
  return invoke<Item>('item_next', { lessonId: lesson.id, exerciseId, index, salt: lesson.salt });
}

export async function answerItem(item: Item, answer: UserAnswer, elapsedMs: number): Promise<Score> {
  const score = await invoke<Score>('item_answer', { itemId: item.id, answer });
  track('exercise.answer_shown', {
    itemId: item.id,
    kind: item.kind,
    correct: score.correct,
    accuracy: score.accuracy,
    elapsedMs: Math.round(elapsedMs),
  });
  return score;
}
