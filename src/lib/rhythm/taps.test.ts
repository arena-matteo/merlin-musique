import { describe, expect, it } from 'vitest';
import {
  answerSource,
  answerTimes,
  clickTimes,
  clockOffset,
  direction,
  formatOffset,
  grade,
  mergeTaps,
  MERGE_MS,
  type Tap,
} from './taps';

const tap = (t: number, source: Tap['source'] = 'midi'): Tap => ({ t, source });

describe('mergeTaps', () => {
  it('merges a keyboard chord and a pad flam into one tap each', () => {
    // a chord spread over 38 ms on a USB keyboard, then a pad flam (6 ms), then a single hit
    const taps = [tap(1000), tap(1020), tap(1034), tap(1500), tap(1506), tap(2000)];
    const r = mergeTaps(taps);
    expect(r.taps.map((t) => t.t)).toEqual([1000, 1500, 2000]);
    expect(r.merged).toBe(3);
  });

  it('keeps fast but real figures (16th triplets at 140 BPM, ~71 ms)', () => {
    const taps = [0, 71, 143, 214].map((t) => tap(t));
    expect(mergeTaps(taps).taps).toHaveLength(4);
    expect(MERGE_MS).toBeLessThan(71);
  });

  it('sorts taps from different sources', () => {
    const r = mergeTaps([tap(300, 'key'), tap(100, 'midi'), tap(200, 'pointer')]);
    expect(r.taps.map((t) => t.source)).toEqual(['midi', 'pointer', 'key']);
  });
});

describe('clock', () => {
  it('uses the round trip with the shortest delay', () => {
    const off = clockOffset([
      { before: 100, core: 5150, after: 140 }, // 40 ms trip
      { before: 200, core: 5202, after: 204 }, // 4 ms trip → offset 5000
    ]);
    expect(off).toBe(5000);
    expect(() => clockOffset([])).toThrow();
  });

  it('measures taps from beat 1', () => {
    expect(answerTimes([tap(10_512.34), tap(11_000)], 10_500)).toEqual([12.3, 500]);
  });

  it('click times of a calibration phrase', () => {
    expect(clickTimes(1000, 600, 3)).toEqual([1000, 1600, 2200]);
  });
});

describe('answer source', () => {
  it('follows the majority of taps', () => {
    expect(answerSource([tap(0, 'midi'), tap(1, 'midi'), tap(2, 'key')])).toBe('midi');
    expect(answerSource([tap(0, 'midi'), tap(1, 'key')])).toBe('tap');
    // microphone hits (S7b) have their own latency
    expect(answerSource([tap(0, 'mic'), tap(1, 'mic'), tap(2, 'key')])).toBe('mic');
    expect(answerSource([])).toBe('tap');
  });
});

describe('feedback', () => {
  const w: [number, number, number] = [15, 34, 51];
  it('grades offsets with the windows', () => {
    expect(grade(-10, w)).toBe('perfect');
    expect(grade(30, w)).toBe('good');
    expect(grade(-50, w)).toBe('ok');
    expect(grade(80, w)).toBe('miss');
    expect(grade(null, w)).toBe('miss');
  });

  it('tells early, late and on the beat', () => {
    expect(direction(-25, 15)).toBe('early');
    expect(direction(25, 15)).toBe('late');
    expect(direction(5, 15)).toBe('on');
    expect(direction(null, 15)).toBe('miss');
  });

  it('formats offsets with a sign', () => {
    expect(formatOffset(12.4)).toBe('+12 ms');
    expect(formatOffset(-8)).toBe('−8 ms');
    expect(formatOffset(0.2)).toBe('0 ms');
  });
});
