import { describe, expect, it } from 'vitest';
import { Stability, TUNINGS, chromatic, findTuning, needle, perString, stringTargets, tuningsFor } from './tuner';

describe('tunings (S52–S54)', () => {
  it('all required tunings exist with the right string count', () => {
    const ids = TUNINGS.map((t) => t.id);
    for (const id of [
      'guitar-standard', 'guitar-eb', 'guitar-d', 'guitar-drop-d', 'guitar-drop-c',
      'guitar-open-g', 'guitar-open-d', 'guitar-dadgad',
      'bass4-standard', 'bass4-drop-d', 'bass4-eb', 'bass5-standard',
    ]) expect(ids).toContain(id);
    for (const t of TUNINGS) expect(t.notes).toHaveLength(t.strings);
  });

  it('open strings have the expected frequencies at A4 = 440', () => {
    const hz = (id: string) => stringTargets(findTuning(id)!, 440).map((s) => Math.round(s.freq * 100) / 100);
    expect(hz('guitar-standard')).toEqual([82.41, 110, 146.83, 196, 246.94, 329.63]);
    expect(hz('guitar-drop-c')[0]).toBe(65.41);
    expect(hz('bass4-standard')).toEqual([41.2, 55, 73.42, 98]);
    expect(hz('bass5-standard')[0]).toBe(30.87);
  });

  it('strings ascend within every tuning except re-entrant ones (none here)', () => {
    for (const t of TUNINGS) {
      const m = stringTargets(t, 440).map((s) => s.midi);
      expect([...m].sort((a, b) => a - b), t.id).toEqual(m);
    }
  });

  it('filters by instrument and string count', () => {
    expect(tuningsFor('guitar', 6)).toHaveLength(8);
    expect(tuningsFor('bass', 4).map((t) => t.id)).toEqual(['bass4-standard', 'bass4-drop-d', 'bass4-eb']);
    expect(tuningsFor('bass', 5).map((t) => t.id)).toEqual(['bass5-standard']);
  });
});

describe('readings', () => {
  it('chromatic mode follows A4 and naming', () => {
    const r = chromatic(441, 440, 'solfege');
    expect(r.name).toBe('La4');
    expect(r.cents).toBeCloseTo(3.93, 2);
    expect(chromatic(432, 432, 'letters')).toMatchObject({ name: 'A4', cents: 0 });
    expect(chromatic(77.78, 440, 'letters').name).toBe('D♯2');
  });

  it('string mode picks the nearest string or the selected one', () => {
    const targets = stringTargets(findTuning('guitar-standard')!, 440);
    const auto = perString(108, targets, null, 'letters');
    expect(auto.stringIndex).toBe(1);
    expect(auto.cents).toBeLessThan(-30);
    const forced = perString(108, targets, 0, 'letters');
    expect(forced.name).toBe('E2');
    expect(forced.cents).toBeCloseTo(468.2, 0);
  });

  it('needle clamps to ±50 cents', () => {
    expect(needle(25)).toBe(0.5);
    expect(needle(-80)).toBe(-1);
  });

  it('stability counts steady readings on the same note', () => {
    const s = new Stability();
    s.push(1, 69);
    s.push(2, 69);
    expect(s.push(0, 69)).toBe(2);
    expect(s.push(10, 69)).toBe(0);
    expect(s.push(10, 70)).toBe(0);
  });
});
