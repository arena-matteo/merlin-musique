/** Calls into the Rust exercise runtime; every call is logged (D-16). */
import { invoke } from '@tauri-apps/api/core';
import { track } from '../log';
import type {
  Calibration,
  Item,
  LessonProgress,
  LessonView,
  Localized,
  ModuleOutline,
  PhraseInfo,
  PhraseOptions,
  Score,
  UserAnswer,
} from './types';

export async function moduleOutline(module: string): Promise<ModuleOutline> {
  return invoke<ModuleOutline>('module_outline', { module });
}

export async function feedbackMessages(): Promise<Record<string, Localized>> {
  return invoke<Record<string, Localized>>('feedback_messages');
}

export async function loadLesson(lessonId: string, via: string): Promise<LessonView> {
  track('lesson.open_request', { lessonId, via });
  return invoke<LessonView>('lesson_load', { lessonId });
}

export async function nextItem(lesson: LessonView, exerciseId: string, index: number): Promise<Item> {
  return invoke<Item>('item_next', { lessonId: lesson.id, exerciseId, index, salt: lesson.salt });
}

/** Play and score an item at another tempo (toolbar BPM during a lesson); returns the updated item. */
export async function itemTempo(itemId: string, bpm: number): Promise<Item> {
  return invoke<Item>('item_tempo', { itemId, bpm });
}

export async function answerItem(item: Item, answer: UserAnswer, elapsedMs: number): Promise<Score> {
  const score = await invoke<Score>('item_answer', { itemId: item.id, answer, elapsedMs: Math.round(elapsedMs) });
  track('exercise.answer_shown', {
    itemId: item.id,
    kind: item.kind,
    correct: score.correct,
    accuracy: score.accuracy,
    elapsedMs: Math.round(elapsedMs),
  });
  return score;
}

export async function completeLesson(lessonId: string, accuracy: number, passed: boolean): Promise<LessonProgress> {
  return invoke<LessonProgress>('lesson_complete', { lessonId, accuracy, passed });
}

export async function playPhrase(itemId: string, options: PhraseOptions = {}): Promise<PhraseInfo> {
  return invoke<PhraseInfo>('phrase_play', { itemId, options });
}

export async function stopPhrase(): Promise<void> {
  await invoke('phrase_stop');
}

export async function calibrationPlay(bpm: number, clicks: number): Promise<PhraseInfo> {
  return invoke<PhraseInfo>('calibration_play', { bpm, clicks });
}

export async function latencyCalibrate(source: 'midi' | 'tap', clicksMs: number[], tapsMs: number[]): Promise<Calibration> {
  return invoke<Calibration>('latency_calibrate', { source, clicksMs, tapsMs });
}

export async function clockNow(): Promise<number> {
  return invoke<number>('clock_now');
}

export async function midiList(): Promise<string[]> {
  return invoke<string[]>('midi_list');
}

export async function midiOpen(port: string | null): Promise<string> {
  return invoke<string>('midi_open', { port });
}

export async function midiClose(): Promise<void> {
  await invoke('midi_close');
}
