import { describe, expect, it } from 'vitest';
import type { Item } from '../exercises/types';
import { findOneInfo, helpOf, nextHelp, realCountShown, realPulse, scoredFrom, tapVerdict, type FindOneInfo } from './findOne';

const f44: FindOneInfo = { firstOne: 2, listenOnes: 2, pulses: 4 };

describe('find the one help', () => {
  it('starts with the most help on a new meter and clamps saved levels', () => {
    expect(helpOf({}, '7-8-223')).toEqual({ level: 3, streak: 0 });
    expect(helpOf({ '4-4': { level: 9, streak: 1 } }, '4-4')).toEqual({ level: 3, streak: 1 });
    expect(helpOf(undefined, undefined).level).toBe(3);
  });

  it('fades after two passes in a row and comes back after two misses', () => {
    let h = { level: 3, streak: 0 };
    h = nextHelp(h, true);
    expect(h).toEqual({ level: 3, streak: 1 });
    h = nextHelp(h, true);
    expect(h).toEqual({ level: 2, streak: 0 });
    // a miss breaks the run of passes
    h = nextHelp(nextHelp(h, true), false);
    expect(h).toEqual({ level: 2, streak: -1 });
    h = nextHelp(h, false);
    expect(h).toEqual({ level: 3, streak: 0 });
    expect(nextHelp(nextHelp({ level: 3, streak: 0 }, false), false).level).toBe(3);
    expect(nextHelp(nextHelp({ level: 0, streak: 0 }, true), true).level).toBe(0);
  });
});

describe('find the one count and taps', () => {
  it('reads the item', () => {
    const item = { kind: 'find_the_one', material: { meter: '7-8-223', extra: { firstOne: 3, listenOnes: 2 } } } as unknown as Item;
    expect(findOneInfo(item)).toEqual({ firstOne: 3, listenOnes: 2, pulses: 7 });
    expect(findOneInfo({ ...item, kind: 'read_and_tap' } as Item)).toBeNull();
    expect(scoredFrom({ firstOne: 3, listenOnes: 2, pulses: 7 })).toBe(17);
  });

  it('counts from the real one: "3 4 1" when the loop starts on beat 3', () => {
    expect(realPulse(0, f44).pulse).toBe(2);
    expect(realPulse(1, f44).pulse).toBe(3);
    expect(realPulse(2, f44).pulse).toBe(0);
    expect(realPulse(1.95, f44).pulse).toBe(0); // lit a little early
  });

  it('shows the real count less at each level', () => {
    expect(realCountShown(3, 6.5, f44)).toBe(true);
    expect(realCountShown(3, 7.5, f44)).toBe(false);
    expect(realCountShown(2, 2.5, f44)).toBe(true);
    expect(realCountShown(2, 3.5, f44)).toBe(false);
    expect(realCountShown(1, 0, f44)).toBe(false);
    expect(realCountShown(3, 0, { ...f44, listenOnes: 0 })).toBe(false);
  });

  it('says on which beat a tap fell and how far the one is', () => {
    const ms = 600;
    expect(tapVerdict(10, f44, ms)).toEqual({ beat: 1, toOne: 0, offsetMs: 0, practice: false });
    // one beat late: on 2, the one is 3 beats on
    expect(tapVerdict(11.05, f44, ms)).toMatchObject({ beat: 2, toOne: 3, offsetMs: 30 });
    // on 3 in the listening bars: practice
    expect(tapVerdict(4, f44, ms)).toMatchObject({ beat: 3, toOne: 2, practice: true });
    // latency removed before rounding
    expect(tapVerdict(10.1, f44, ms, 0.1)).toMatchObject({ beat: 1, offsetMs: 0 });
  });
});
