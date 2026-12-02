import { describe, expect, it } from 'vitest';
import { computerKeyToMidi, isBlack, keyAt, keyboardLayout, stepKey, whiteKeyCount } from './keyboard';
import { TUNINGS, markerDots, midiAt, openStrings, positionsOf, soundingMidi, tuning, writtenMidi } from './fretboard';

describe('keyboard mapping', () => {
  it('lays out 2–4 octaves from a C', () => {
    const k = keyboardLayout(48, 2);
    expect(k).toHaveLength(25);
    expect(k.filter((x) => !x.black)).toHaveLength(whiteKeyCount(2));
    expect(k.filter((x) => x.black)).toHaveLength(10);
    expect(keyboardLayout(36, 4)).toHaveLength(49);
    expect(() => keyboardLayout(50, 2)).toThrow();
    expect(() => keyboardLayout(48, 5)).toThrow();
    // white keys are contiguous, black keys sit between their neighbours
    const whites = k.filter((x) => !x.black).map((x) => x.x);
    expect(whites).toEqual(whites.map((_, i) => i));
    const cs = k.find((x) => x.midi === 49)!;
    expect(cs.x > 0 && cs.x + cs.width < 2).toBe(true);
  });

  it('knows black keys and hit-tests them over the white ones', () => {
    expect([60, 61, 62, 63, 64, 65, 66].map(isBlack)).toEqual([false, true, false, true, false, false, true]);
    const k = keyboardLayout(60, 2);
    expect(keyAt(k, 0.9, 0.3)).toBe(61); // upper part: C#
    expect(keyAt(k, 0.9, 0.8)).toBe(60); // lower part: C
    expect(keyAt(k, 14.5, 0.9)).toBe(84); // closing C
    expect(keyAt(k, 20, 0.5)).toBeNull();
  });

  it('maps the computer keyboard and arrow navigation', () => {
    expect(computerKeyToMidi('a', 60)).toBe(60);
    expect(computerKeyToMidi('W', 60)).toBe(61);
    expect(computerKeyToMidi('k', 60)).toBe(72);
    expect(computerKeyToMidi('z', 60)).toBeNull();
    expect(stepKey(64, 1, 60, 72)).toBe(65);
    expect(stepKey(64, 1, 60, 72, true)).toBe(65);
    expect(stepKey(65, 1, 60, 72, true)).toBe(67);
    expect(stepKey(72, 1, 60, 72)).toBe(72);
  });
});

describe('fretboard positions (C-52)', () => {
  it('reads every tuning from content', () => {
    expect(TUNINGS.map((t) => t.id)).toContain('gtr-standard');
    expect(openStrings(tuning('gtr-standard'))).toEqual([40, 45, 50, 55, 59, 64]);
    expect(openStrings(tuning('bass4-standard'))).toEqual([28, 33, 38, 43]);
    expect(openStrings(tuning('bass5-standard'))[0]).toBe(23);
    expect(openStrings(tuning('gtr-open-d'))).toEqual([38, 45, 50, 54, 57, 62]);
    for (const t of TUNINGS) expect(openStrings(t).every((m, i, a) => i === 0 || m > a[i - 1]! - 12)).toBe(true);
  });

  it('finds all positions within frets 0–12, highest string first', () => {
    const g = tuning('gtr-standard');
    // E4 sounds on: 1st open, 2nd fret 5, 3rd fret 9, 4th fret 14 (out of range)
    expect(positionsOf(g, 64)).toEqual([{ string: 1, fret: 0 }, { string: 2, fret: 5 }, { string: 3, fret: 9 }]);
    expect(positionsOf(g, 40)).toEqual([{ string: 6, fret: 0 }]);
    expect(positionsOf(g, 39)).toEqual([]);
    expect(positionsOf(g, 64, 5)).toHaveLength(2);
    for (let m = 40; m <= 76; m++) {
      for (const p of positionsOf(g, m)) {
        expect(p.fret).toBeGreaterThanOrEqual(0);
        expect(p.fret).toBeLessThanOrEqual(12);
        expect(midiAt(g, p)).toBe(m);
      }
    }
    const b = tuning('bass4-standard');
    expect(positionsOf(b, 33)).toEqual([{ string: 3, fret: 0 }, { string: 4, fret: 5 }]);
  });

  it('writes guitar and bass an octave above their sound', () => {
    // open low E of a guitar sounds E2 and is written E3 (below the 3rd ledger line)
    expect(writtenMidi(40)).toBe(52);
    expect(soundingMidi(52)).toBe(40);
    expect([3, 5, 7, 9, 12, 4].map(markerDots)).toEqual([1, 1, 1, 1, 2, 0]);
  });

  it('a tuner tuning id finds the fretboard tuning by its strings, an unknown id falls back', () => {
    expect(tuning('guitar-standard', ['E2', 'A2', 'D3', 'G3', 'B3', 'E4']).id).toBe('gtr-standard');
    expect(tuning('guitar-whatever').instrument).toBe('guitar');
    expect(tuning('bass4-standard').id).toBe('bass4-standard');
    expect(tuning('bass-unknown').instrument).toBe('bass');
  });
});
