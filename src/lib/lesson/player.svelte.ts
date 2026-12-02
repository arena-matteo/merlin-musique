/**
 * Lesson player (Phase 3 S7): one item per screen, immediate feedback, summary.
 * The core logs lesson.load / exercise.* / lesson.complete; the UI adds the
 * screens the learner saw and the choices they made (D-16).
 */
import { track } from '../log';
import * as api from '../exercises/api';
import type { Item, LessonProgress, LessonView, Localized, Score, UserAnswer } from '../exercises/types';
import { progress, steps, summarize, type ItemResult, type LessonSummary, type Step } from './flow';
import { pulseBpm, quarterBpm } from './tempo';

export type Phase = 'idle' | 'loading' | 'item' | 'feedback' | 'summary' | 'error';

class LessonPlayer {
  phase = $state<Phase>('idle');
  lesson = $state<LessonView | null>(null);
  steps = $state<Step[]>([]);
  index = $state(0);
  item = $state<Item | null>(null);
  score = $state<Score | null>(null);
  results = $state<ItemResult[]>([]);
  summary = $state<LessonSummary | null>(null);
  saved = $state<LessonProgress | null>(null);
  error = $state<string | null>(null);
  busy = $state(false);
  /** feedback texts of the content (code → it/en) */
  messages = $state<Record<string, Localized>>({});
  /** the learner skipped the first-run calibration in this session */
  calibrationSkipped = $state(false);
  /** tempo chosen by the learner for this lesson attempt, in quarter notes (the toolbar
   *  shows each item's own pulse: 8ths in x/8); null = each item's own */
  tempo = $state<number | null>(null);
  private shownAt = 0;

  progress = $derived(progress(this.steps.length, this.index + (this.phase === 'feedback' || this.phase === 'summary' ? 1 : 0)));
  exercise = $derived(this.lesson && this.steps[this.index] ? this.lesson.exercises[this.steps[this.index]!.exercise] ?? null : null);

  async open(lessonId: string, via: string): Promise<void> {
    this.phase = 'loading';
    this.error = null;
    this.results = [];
    this.summary = null;
    this.saved = null;
    this.score = null;
    this.item = null;
    this.tempo = null;
    try {
      if (Object.keys(this.messages).length === 0) this.messages = await api.feedbackMessages();
      const lesson = await api.loadLesson(lessonId, via);
      this.lesson = lesson;
      this.steps = steps(lesson);
      this.index = 0;
      track('lesson.start', { lessonId, items: this.steps.length, exercises: lesson.exercises.length, via });
      await this.loadItem();
    } catch (e) {
      this.fail('open', e);
    }
  }

  private fail(action: string, e: unknown): void {
    this.error = typeof e === 'object' && e && 'detail' in e ? String((e as { detail: unknown }).detail) : String(e);
    this.phase = 'error';
    track('lesson.error', { action, lessonId: this.lesson?.id, error: this.error }, 'error');
  }

  private async loadItem(): Promise<void> {
    const lesson = this.lesson;
    const step = this.steps[this.index];
    if (!lesson || !step) return;
    this.busy = true;
    try {
      const ex = lesson.exercises[step.exercise]!;
      let item = await api.nextItem(lesson, ex.id, step.item);
      // the learner's tempo carries over to the next items of the lesson, in the item's pulse
      if (this.tempo !== null && item.material.bpm !== undefined) {
        const bpm = pulseBpm(item.material, this.tempo);
        if (Math.round(item.material.bpm) !== bpm) item = await api.itemTempo(item.id, bpm);
      }
      this.item = item;
      this.score = null;
      this.phase = 'item';
      this.shownAt = performance.now();
      track('exercise.item_shown', {
        lessonId: lesson.id,
        exerciseId: ex.id,
        kind: ex.kind,
        index: step.item,
        step: this.index + 1,
        of: this.steps.length,
        itemId: this.item.id,
      });
    } catch (e) {
      this.fail('item_next', e);
    } finally {
      this.busy = false;
    }
  }

  /** Play the current item (and the next ones) at `bpm`. */
  async setTempo(bpm: number, via: string): Promise<void> {
    const item = this.item;
    if (!item || item.material.bpm === undefined || this.phase !== 'item') return;
    const from = item.material.bpm;
    this.tempo = quarterBpm(item.material, bpm);
    track('lesson.tempo', { itemId: item.id, from: Math.round(from), to: bpm, via });
    try {
      const updated = await api.itemTempo(item.id, bpm);
      if (this.item?.id === updated.id) this.item = updated;
    } catch (e) {
      track('lesson.tempo_error', { itemId: item.id, error: JSON.stringify(e) }, 'warn');
    }
  }

  async submit(answer: UserAnswer): Promise<Score | null> {
    const item = this.item;
    if (!item || this.phase !== 'item' || this.busy) return null;
    this.busy = true;
    try {
      const score = await api.answerItem(item, answer, performance.now() - this.shownAt);
      this.score = score;
      this.results = [...this.results, { exerciseId: item.exerciseId, kind: item.kind, correct: score.correct, accuracy: score.accuracy }];
      this.phase = 'feedback';
      // a concept card has nothing to correct: straight on
      if (item.kind === 'concept_card') {
        this.busy = false;
        await this.next('concept_card');
      }
      return score;
    } catch (e) {
      this.fail('item_answer', e);
      return null;
    } finally {
      this.busy = false;
    }
  }

  async next(via: string): Promise<void> {
    if (this.phase !== 'feedback' || this.busy) return;
    track('exercise.continue', { lessonId: this.lesson?.id, step: this.index + 1, via });
    if (this.index + 1 < this.steps.length) {
      this.index += 1;
      await this.loadItem();
    } else {
      await this.finish();
    }
  }

  private async finish(): Promise<void> {
    const lesson = this.lesson;
    if (!lesson) return;
    const summary = summarize(lesson, this.results);
    this.summary = summary;
    this.phase = 'summary';
    track('lesson.summary_shown', {
      lessonId: lesson.id,
      accuracy: Math.round(summary.accuracy * 1000) / 1000,
      passed: summary.passed,
      exercises: summary.exercises.map((e) => ({ id: e.id, accuracy: Math.round(e.accuracy * 1000) / 1000, passed: e.passed })),
    });
    try {
      this.saved = await api.completeLesson(lesson.id, summary.accuracy, summary.passed);
    } catch (e) {
      track('lesson.save_error', { lessonId: lesson.id, error: JSON.stringify(e) }, 'error');
    }
  }

  async retry(): Promise<void> {
    if (!this.lesson) return;
    track('lesson.retry', { lessonId: this.lesson.id, from: this.phase });
    await this.open(this.lesson.id, 'retry');
  }

  /** Leave the lesson (back to the list). */
  close(via: string): void {
    if (this.lesson && this.phase !== 'summary' && this.phase !== 'idle') {
      track('lesson.quit', { lessonId: this.lesson.id, step: this.index + 1, of: this.steps.length, via });
    }
    this.phase = 'idle';
    this.lesson = null;
    this.item = null;
    this.score = null;
  }
}

export const player = new LessonPlayer();
