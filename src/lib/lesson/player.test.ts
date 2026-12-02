import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Item, LessonView, Score } from '../exercises/types';

const tracked: Array<[string, Record<string, unknown> | undefined]> = [];
vi.mock('../log', () => ({ track: (e: string, d?: Record<string, unknown>) => tracked.push([e, d]) }));

const lesson: LessonView = {
  id: 'rhythm-l1-u1-l1',
  module: 'rhythm',
  unit: 'rhythm-l1-u1',
  level: 'rhythm-l1',
  title: { it: 'Il pulse' },
  goal: { it: 'Battere' },
  minutes: 3,
  checkpoint: false,
  salt: 'abc',
  exercises: [
    { id: 'intro', kind: 'concept_card', prompt: { it: 'x' }, items: 0, feedback: [] },
    { id: 'tap', kind: 'read_and_tap', prompt: { it: 'y' }, items: 2, pass: { minAccuracy: 0.8 }, feedback: [] },
  ],
};

const item = (exerciseId: string, index: number): Item => ({
  id: `${lesson.id}/${exerciseId}/${index}/0`,
  lessonId: lesson.id,
  exerciseId,
  index,
  seed: 0,
  kind: exerciseId === 'intro' ? 'concept_card' : 'read_and_tap',
  skill: null,
  question: exerciseId === 'intro' ? { type: 'info' } : { type: 'taps', target: 'rhythm', expected: 4 },
  material: {},
});

const score = (accuracy: number): Score => ({
  correct: accuracy >= 0.8,
  accuracy,
  expected: { type: 'taps' },
  feedback: [],
  details: {},
});

const api = {
  feedbackMessages: vi.fn(async () => ({ 'rhythm.early': { it: 'In anticipo di {ms} ms' } })),
  loadLesson: vi.fn(async () => lesson),
  nextItem: vi.fn(async (_l: LessonView, ex: string, i: number) => item(ex, i)),
  answerItem: vi.fn(async (it: Item) => (it.kind === 'concept_card' ? score(1) : score(0.9))),
  completeLesson: vi.fn(async (_id: string, accuracy: number, passed: boolean) => ({ bestAccuracy: accuracy, passed, attempts: 1, lastAt: null })),
};
vi.mock('../exercises/api', () => api);

const { player } = await import('./player.svelte');

describe('lesson player', () => {
  beforeEach(() => {
    tracked.length = 0;
    vi.clearAllMocks();
  });

  it('runs a lesson: concept card straight on, feedback per item, summary saved', async () => {
    await player.open(lesson.id, 'list');
    expect(player.phase).toBe('item');
    expect(player.steps).toHaveLength(3);
    expect(player.item?.kind).toBe('concept_card');

    await player.submit({ type: 'done' });
    // no feedback screen after a concept card
    expect(player.phase).toBe('item');
    expect(player.item?.exerciseId).toBe('tap');
    expect(player.index).toBe(1);

    await player.submit({ type: 'taps', timesMs: [0, 500, 1000, 1500], source: 'tap' });
    expect(player.phase).toBe('feedback');
    expect(player.score?.accuracy).toBe(0.9);
    await player.next('button');
    await player.submit({ type: 'taps', timesMs: [0, 500, 1000, 1500], source: 'midi' });
    await player.next('button');

    expect(player.phase).toBe('summary');
    expect(player.summary?.passed).toBe(true);
    expect(api.completeLesson).toHaveBeenCalledWith(lesson.id, 0.9, true);
    expect(player.saved?.attempts).toBe(1);
    const events = tracked.map(([e]) => e);
    expect(events).toContain('lesson.start');
    expect(events.filter((e) => e === 'exercise.item_shown')).toHaveLength(3);
    expect(events).toContain('lesson.summary_shown');
  });

  it('logs quitting mid-lesson and shows errors', async () => {
    await player.open(lesson.id, 'list');
    player.close('back');
    expect(player.phase).toBe('idle');
    expect(tracked.find(([e]) => e === 'lesson.quit')?.[1]).toMatchObject({ lessonId: lesson.id, step: 1, of: 3 });

    api.loadLesson.mockRejectedValueOnce({ code: 'exercise_error', detail: 'unknown lesson x' });
    await player.open('x', 'list');
    expect(player.phase).toBe('error');
    expect(player.error).toBe('unknown lesson x');
  });
});
