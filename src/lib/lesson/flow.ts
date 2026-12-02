/**
 * Lesson flow (Phase 3 S7): one item per screen, in exercise order. Pure logic,
 * tested in `flow.test.ts`; the player store (`player.svelte.ts`) drives it.
 */
import type { ExerciseView, LessonView } from '../exercises/types';

export interface Step {
  exercise: number;
  item: number;
}

export interface ItemResult {
  exerciseId: string;
  kind: string;
  correct: boolean;
  accuracy: number;
  /** skipped singing item (D-06): neither right nor wrong */
  skipped?: boolean;
}

export interface ExerciseSummary {
  id: string;
  kind: string;
  items: number;
  correct: number;
  accuracy: number;
  /** null for concept cards (nothing to pass) */
  passed: boolean | null;
  minAccuracy: number;
  skipped: number;
}

export interface LessonSummary {
  exercises: ExerciseSummary[];
  /** mean accuracy over the scored items */
  accuracy: number;
  passed: boolean;
}

/** Items of an exercise as the core counts them (concept cards: 1). */
export function itemsOf(ex: ExerciseView): number {
  return ex.kind === 'concept_card' ? 1 : Math.max(1, ex.items);
}

export function steps(lesson: LessonView): Step[] {
  return lesson.exercises.flatMap((ex, e) => Array.from({ length: itemsOf(ex) }, (_, i) => ({ exercise: e, item: i })));
}

/** Progress 0…1 after `done` items. */
export function progress(total: number, done: number): number {
  return total === 0 ? 1 : Math.min(1, Math.max(0, done / total));
}

export const DEFAULT_MIN_ACCURACY = 0.8;

export function summarize(lesson: LessonView, results: readonly ItemResult[]): LessonSummary {
  const exercises = lesson.exercises.map((ex): ExerciseSummary => {
    const all = results.filter((r) => r.exerciseId === ex.id);
    const mine = all.filter((r) => !r.skipped);
    const skipped = all.length - mine.length;
    const scored = ex.kind !== 'concept_card';
    const accuracy = mine.length ? mine.reduce((a, r) => a + r.accuracy, 0) / mine.length : 0;
    const minAccuracy = ex.pass?.minAccuracy ?? DEFAULT_MIN_ACCURACY;
    // a skipped singing exercise does not block the lesson
    const passed = !scored ? null : all.length < itemsOf(ex) ? false : mine.length === 0 ? null : accuracy >= minAccuracy;
    return {
      id: ex.id,
      kind: ex.kind,
      items: mine.length,
      correct: mine.filter((r) => r.correct).length,
      accuracy,
      passed,
      minAccuracy,
      skipped,
    };
  });
  const scored = results.filter((r) => r.kind !== 'concept_card' && !r.skipped);
  const accuracy = scored.length ? scored.reduce((a, r) => a + r.accuracy, 0) / scored.length : 1;
  return {
    exercises,
    accuracy,
    passed: exercises.every((e) => e.passed !== false),
  };
}
