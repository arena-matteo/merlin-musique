import { describe, expect, it } from 'vitest';
import { afterAnswer, candidateListens, degreeOf, eased, firstNote, intervalFrom, isPractice, levelOf, searchShows } from './guided';

describe('guided ear practice', () => {
  it('a new group starts at the most help and fades with 2 right in a row', () => {
    let h = levelOf({}, 'interval_identify:P5,P8@asc,desc');
    expect(h.level).toBe(3);
    for (const ok of [true, true, true, true]) h = afterAnswer(h, ok);
    expect(h.level).toBe(1);
    // 2 wrong bring a level back
    h = afterAnswer(afterAnswer(h, false), false);
    expect(h.level).toBe(2);
  });

  it('levels 2–3 are eased practice, 1 lets the options be heard once, 0 not at all', () => {
    expect([3, 2, 1, 0].map(isPractice)).toEqual([true, true, false, false]);
    expect([3, 2, 1, 0].map(eased)).toEqual([true, true, false, false]);
    expect([3, 2, 1, 0].map(candidateListens)).toEqual([Infinity, Infinity, 1, 0]);
  });
});


describe('search on the instrument', () => {
  it('names the interval from the exercise note, octaves and direction included', () => {
    expect(intervalFrom(40, 47)).toEqual({ id: 'P5', octaves: 0, below: false });
    expect(intervalFrom(40, 52)).toEqual({ id: 'P8', octaves: 0, below: false });
    expect(intervalFrom(40, 59)).toEqual({ id: 'P5', octaves: 1, below: false });
    expect(intervalFrom(52, 40)).toEqual({ id: 'P8', octaves: 0, below: true });
    expect(intervalFrom(45, 45).id).toBe('P1');
  });

  it('degrees in the key and the first note of an item', () => {
    expect(degreeOf(43, 4)).toBe('b3'); // G in E
    expect(firstNote([{ start: 0.5, midi: 52 }, { start: 0, midi: 47 }])).toBe(47);
    expect([3, 2, 1, 0].map(searchShows)).toEqual(['names', 'names', 'notes', 'none']);
  });
});
