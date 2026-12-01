import { describe, expect, it } from 'vitest';
import type { Material } from '../exercises/types';
import { pulseSixteenths, rhythmGrid, rhythmStaff, RHYTHM_PITCH, writtenBeats } from './notation';

const mat = (extra: Record<string, unknown>): Material => ({ bars: 1, extra });
const notes = (m: Material) => rhythmStaff(m)!.measures.map((b) => b.notes.map((n) => [n.start, n.dur]));

describe('rhythmStaff', () => {
  it('writes cells on a quarter pulse', () => {
    const m = mat({ meterSignature: '4/4', meterGrouping: [4], barPulses: [4], cellSlots: ['x...', 'x.x.', '..x.', 'xxxx'] });
    expect(notes(m)).toEqual([[[0, 4], [4, 2], [6, 2], [10, 2], [12, 1], [13, 1], [14, 1], [15, 1]]]);
    expect(rhythmStaff(m)!.measures[0]!.notes[0]!.keys).toEqual([RHYTHM_PITCH]);
    expect(rhythmStaff(m)!.grouping).toBeUndefined();
  });

  it('extends the note before a tied beat', () => {
    // "...x" on beat 1 tied into "x..." on beat 2: one note of 1 + 4 sixteenths
    const m = mat({ meterSignature: '4/4', barPulses: [4], cellSlots: ['x..x', 'x...', 'x...', '....'], tiedBeats: [1] });
    expect(notes(m)).toEqual([[[0, 3], [3, 5], [8, 4]]]);
  });

  it('writes odd meters on an eighth pulse with their groups', () => {
    const m = mat({ meterSignature: '7/8', meterGrouping: [2, 2, 3], barPulses: [7], cellSlots: ['x.', 'xx', 'x.', 'x.', '.x', 'x.', 'x.'] });
    const s = rhythmStaff(m)!;
    expect(s.timeSig).toBe('7/8');
    expect(s.grouping).toEqual([2, 2, 3]);
    expect(s.measures[0]!.notes.map((n) => n.start)).toEqual([0, 2, 3, 4, 6, 9, 10, 12]);
    expect(pulseSixteenths('6/8')).toBe(2);
  });

  it('writes triplets under a bracket, rests included', () => {
    const s = rhythmStaff(mat({ meterSignature: '4/4', barPulses: [4], cellSlots: ['xxx', 'x.x', '..x', 'x..'] }))!;
    const n = s.measures[0]!.notes;
    const t = (i: number) => n[i]!.tuplet;
    // beat 1: three 8ths, beat 2: quarter + 8th (shuffle), beat 3: quarter rest + 8th, beat 4: plain quarter
    expect(n.map((x) => (x.keys.length ? 'n' : 'r') + (x.tuplet?.written ?? x.dur))).toEqual(['n2', 'n2', 'n2', 'n4', 'n2', 'r4', 'n2', 'n4']);
    expect([t(0)?.group, t(2)?.group, t(3)?.group, t(5)?.group]).toEqual([0, 0, 1, 2]);
    expect(t(7)).toBeUndefined();
    expect(n[1]!.start).toBeCloseTo(4 / 3);
    expect(n[4]!.start).toBeCloseTo(4 + 8 / 3);
    expect(n[7]!.start).toBe(12);
  });

  it('splits bars and gives up on changing meters', () => {
    const two = mat({ meterSignature: '2/4', barPulses: [2, 2], cellSlots: ['x...', 'x...', 'x.x.', 'x...'] });
    expect(notes(two)).toHaveLength(2);
    expect(rhythmStaff(mat({ meterSignature: '4/4|3/4', barPulses: [4, 3], cellSlots: Array(7).fill('x...') }))).toBeNull();
    expect(rhythmStaff(mat({}))).toBeNull();
  });
});

describe('rhythmGrid', () => {
  it('places onsets in bars and beats', () => {
    const m = mat({ onsetsBeats: [0, 1.5, 2.333, 4, 6.75], barPulses: [4, 3] });
    expect(rhythmGrid(m)).toEqual([[[0], [0.5], [0.333], []], [[0], [], [0.75]]]);
  });
});

describe('writtenBeats (swing playhead)', () => {
  it('leaves straight time alone', () => {
    expect(writtenBeats(1.37, 'straight', undefined)).toBeCloseTo(1.37);
    expect(writtenBeats(1.37, 'swing8', undefined)).toBeCloseTo(1.37);
  });
  it('puts the swung offbeat (2/3 of the beat) on the written "&"', () => {
    expect(writtenBeats(2 + 2 / 3, 'swing8', 200 / 3)).toBeCloseTo(2.5);
    expect(writtenBeats(2, 'swing8', 66.7)).toBeCloseTo(2);
    expect(writtenBeats(2 + 1 / 3, 'shuffle', 200 / 3)).toBeCloseTo(2.25);
  });
  it('swings 16ths inside each half beat', () => {
    expect(writtenBeats(0.5 + 1 / 3, 'swing16', 200 / 3)).toBeCloseTo(0.75);
  });
});
