import { describe, expect, it } from 'vitest';
import type { LessonView } from '../exercises/types';
import { progress, steps, summarize, type ItemResult } from './flow';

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
    { id: 'tap', kind: 'read_and_tap', prompt: { it: 'y' }, items: 3, pass: { minAccuracy: 0.8 }, feedback: [] },
    { id: 'feel', kind: 'identify_feel', prompt: { it: 'z' }, items: 2, feedback: [] },
  ],
};

const r = (exerciseId: string, kind: string, correct: boolean, accuracy: number): ItemResult => ({ exerciseId, kind, correct, accuracy });

describe('lesson flow', () => {
  it('lists one step per item, concept cards once', () => {
    expect(steps(lesson)).toEqual([
      { exercise: 0, item: 0 },
      { exercise: 1, item: 0 },
      { exercise: 1, item: 1 },
      { exercise: 1, item: 2 },
      { exercise: 2, item: 0 },
      { exercise: 2, item: 1 },
    ]);
    expect(progress(6, 3)).toBe(0.5);
    expect(progress(0, 0)).toBe(1);
  });

  it('passes when every scored exercise reaches its minimum', () => {
    const ok = summarize(lesson, [
      r('intro', 'concept_card', true, 1),
      r('tap', 'read_and_tap', true, 1),
      r('tap', 'read_and_tap', true, 0.9),
      r('tap', 'read_and_tap', false, 0.7),
      r('feel', 'identify_feel', true, 1),
      r('feel', 'identify_feel', true, 1),
    ]);
    expect(ok.passed).toBe(true);
    expect(ok.exercises[0]!.passed).toBeNull();
    expect(ok.exercises[1]!.accuracy).toBeCloseTo(0.8667, 3);
    expect(ok.exercises[1]!.correct).toBe(2);
    // the concept card does not count in the lesson accuracy
    expect(ok.accuracy).toBeCloseTo((1 + 0.9 + 0.7 + 1 + 1) / 5, 6);
  });

  it('fails on a weak exercise or a missing item', () => {
    const weak = summarize(lesson, [
      r('tap', 'read_and_tap', false, 0.5),
      r('tap', 'read_and_tap', false, 0.6),
      r('tap', 'read_and_tap', true, 1),
      r('feel', 'identify_feel', true, 1),
      r('feel', 'identify_feel', true, 1),
    ]);
    expect(weak.passed).toBe(false);
    expect(weak.exercises[1]!.passed).toBe(false);
    expect(weak.exercises[2]!.minAccuracy).toBe(0.8);
    const partial = summarize(lesson, [r('feel', 'identify_feel', true, 1)]);
    expect(partial.passed).toBe(false);
  });

  it('a skipped singing exercise neither passes nor blocks the lesson', () => {
    const lesson = {
      id: 'l',
      exercises: [
        { id: 'sing', kind: 'sing_note', items: 2, pass: { minAccuracy: 0.67 }, prompt: {}, feedback: [] },
        { id: 'ivl', kind: 'interval_identify', items: 1, pass: { minAccuracy: 0.8 }, prompt: {}, feedback: [] },
      ],
    } as unknown as Parameters<typeof summarize>[0];
    const s = summarize(lesson, [
      { exerciseId: 'sing', kind: 'sing_note', correct: false, accuracy: 0, skipped: true },
      { exerciseId: 'sing', kind: 'sing_note', correct: false, accuracy: 0, skipped: true },
      { exerciseId: 'ivl', kind: 'interval_identify', correct: true, accuracy: 1 },
    ]);
    expect(s.exercises[0]!.passed).toBeNull();
    expect(s.exercises[0]!.skipped).toBe(2);
    expect(s.accuracy).toBe(1);
    expect(s.passed).toBe(true);
  });
});
