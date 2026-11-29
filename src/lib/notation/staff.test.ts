import { describe, expect, it } from 'vitest';
import {
  barAccidentals,
  beamBoundaries,
  beamGroups,
  grandStaffClef,
  keySignature,
  ledgerLines,
  noteAtPosition,
  noteFrom,
  parseMeter,
  pitchAtY,
  splitForBeats,
  staffPosition,
  toSounding,
  toWritten,
  vexDuration,
  vexKey,
  writableParts,
} from './staff';

const n = noteFrom;

describe('staff positions (C-51)', () => {
  it('places lines and spaces of both clefs', () => {
    // treble lines E G B D F, spaces F A C E
    expect(['E4', 'G4', 'B4', 'D5', 'F5'].map((x) => staffPosition(n(x), 'treble'))).toEqual([0, 2, 4, 6, 8]);
    expect(['F4', 'A4', 'C5', 'E5'].map((x) => staffPosition(n(x), 'treble'))).toEqual([1, 3, 5, 7]);
    // bass lines G B D F A, spaces A C E G
    expect(['G2', 'B2', 'D3', 'F3', 'A3'].map((x) => staffPosition(n(x), 'bass'))).toEqual([0, 2, 4, 6, 8]);
    expect(['A2', 'C3', 'E3', 'G3'].map((x) => staffPosition(n(x), 'bass'))).toEqual([1, 3, 5, 7]);
    // accidentals do not move the note head
    expect(staffPosition(n('F#4'), 'treble')).toBe(staffPosition(n('F4'), 'treble'));
  });

  it('counts ledger lines for middle C and the range limits', () => {
    expect(ledgerLines(staffPosition(n('C4'), 'treble'))).toBe(-1);
    expect(ledgerLines(staffPosition(n('C4'), 'bass'))).toBe(1);
    expect(ledgerLines(staffPosition(n('A3'), 'treble'))).toBe(-2); // C-51 treble low limit
    expect(ledgerLines(staffPosition(n('C6'), 'treble'))).toBe(2);
    expect(ledgerLines(staffPosition(n('A5'), 'treble'))).toBe(1);
    expect(ledgerLines(staffPosition(n('E2'), 'bass'))).toBe(-1);
    expect(ledgerLines(staffPosition(n('C2'), 'bass'))).toBe(-2);
    expect(ledgerLines(staffPosition(n('D4'), 'treble'))).toBe(0); // space below the staff
    expect(noteAtPosition(-2, 'treble')).toEqual({ letter: 'C', accidental: 0, octave: 4 });
  });

  it('splits the grand staff at C4 by default', () => {
    expect(grandStaffClef(n('C4'))).toBe('treble');
    expect(grandStaffClef(n('B3'))).toBe('bass');
    expect(grandStaffClef(n('Cb4'))).toBe('bass'); // sounds as B3
    expect(grandStaffClef(n('E4'), 65)).toBe('bass');
  });

  it('hit-tests a click to the nearest line or space', () => {
    const sp = 10; // px between lines; y from the top line
    expect(pitchAtY(0, sp, 'treble')).toMatchObject({ letter: 'F', octave: 5 });
    expect(pitchAtY(40, sp, 'treble')).toMatchObject({ letter: 'E', octave: 4 });
    expect(pitchAtY(42, sp, 'treble')).toMatchObject({ letter: 'E', octave: 4 });
    expect(pitchAtY(43, sp, 'treble')).toMatchObject({ letter: 'D', octave: 4 }); // 2 px from D4, 3 px from E4
    expect(pitchAtY(50, sp, 'treble')).toMatchObject({ letter: 'C', octave: 4 }); // first ledger line below
    expect(pitchAtY(60, sp, 'treble')).toMatchObject({ letter: 'A', octave: 3 });
    // with a key signature the click gives the key's spelling
    expect(pitchAtY(0, sp, 'treble', keySignature('G'))).toMatchObject({ letter: 'F', accidental: 1 });
    expect(pitchAtY(20, sp, 'bass', keySignature('Bb'))).toMatchObject({ letter: 'D', accidental: 0, octave: 3 });
  });
});

describe('key signatures', () => {
  it('follows the order of sharps and flats', () => {
    expect(keySignature('C').letters).toEqual([]);
    expect(keySignature('A').letters).toEqual(['F', 'C', 'G']);
    expect(keySignature('F#').letters).toEqual(['F', 'C', 'G', 'D', 'A', 'E']);
    expect(keySignature('Eb').letters).toEqual(['B', 'E', 'A']);
    expect(keySignature('Gb').count).toBe(-6);
    expect(keySignature('Em').count).toBe(1);
    expect(keySignature('Gm').letters).toEqual(['B', 'E']);
    expect(() => keySignature('H')).toThrow();
  });

  it('prints accidentals against the signature and earlier notes in the bar', () => {
    const k = keySignature('D'); // F#, C#
    const bar = ['F#4', 'F4', 'F4', 'F#4', 'C#5', 'C5', 'G#4', 'G#4', 'F#5'].map(n);
    expect(barAccidentals(bar, k)).toEqual([null, 'n', null, '#', null, 'n', '#', null, null]);
    expect(barAccidentals([n('Bb3'), null, n('B3')], keySignature('F'))).toEqual([null, null, 'n']);
    expect(barAccidentals([n('F##4'), n('Ebb4')], keySignature('C'))).toEqual(['##', 'bb']);
  });
});

describe('beaming and ties (C-50)', () => {
  it('groups by beat, dotted quarter and odd-meter groups', () => {
    expect(beamBoundaries(parseMeter('4/4'))).toEqual([0, 4, 8, 12]);
    expect(beamBoundaries(parseMeter('3/4'))).toEqual([0, 4, 8]);
    expect(beamBoundaries(parseMeter('2/2'))).toEqual([0, 8]);
    expect(beamBoundaries(parseMeter('6/8'))).toEqual([0, 6]);
    expect(beamBoundaries(parseMeter('12/8'))).toEqual([0, 6, 12, 18]);
    expect(beamBoundaries(parseMeter('7/8', [2, 2, 3]))).toEqual([0, 4, 8]);
    expect(beamBoundaries(parseMeter('7/8', [3, 2, 2]))).toEqual([0, 6, 10]);
    expect(beamBoundaries(parseMeter('5/8', [3, 2]))).toEqual([0, 6]);
    expect(() => beamBoundaries(parseMeter('7/8', [3, 3]))).toThrow();
  });

  it('never beams across a beat', () => {
    // 4/4: eight eighths → four beamed pairs
    const eighths = Array.from({ length: 8 }, (_, i) => ({ start: i * 2, dur: 2 }));
    expect(beamGroups(eighths, parseMeter('4/4')).map((g) => g.map((x) => x.start))).toEqual([[0, 2], [4, 6], [8, 10], [12, 14]]);
    // 6/8: two groups of three
    const six = Array.from({ length: 6 }, (_, i) => ({ start: i * 2, dur: 2 }));
    expect(beamGroups(six, parseMeter('6/8')).map((g) => g.length)).toEqual([3, 3]);
    // 7/8 (2+2+3)
    const seven = Array.from({ length: 7 }, (_, i) => ({ start: i * 2, dur: 2 }));
    expect(beamGroups(seven, parseMeter('7/8', [2, 2, 3])).map((g) => g.length)).toEqual([2, 2, 3]);
    // a rest or a quarter breaks the group
    const mixed = [{ start: 0, dur: 1 }, { start: 1, dur: 1, rest: true }, { start: 2, dur: 2 }, { start: 4, dur: 4 }];
    expect(beamGroups(mixed, parseMeter('4/4'))).toEqual([]);
  });

  it('ties notes that would hide beat 3 in 4/4', () => {
    const m = parseMeter('4/4');
    // quarter on the "and" of 2 → eighth tied to eighth on beat 3
    expect(splitForBeats([{ start: 6, dur: 4 }], m).map((x) => [x.start, x.dur, !!x.tieToNext])).toEqual([[6, 2, true], [8, 2, false]]);
    // half note on beat 2 → quarter tied to quarter
    expect(splitForBeats([{ start: 4, dur: 8 }], m).map((x) => [x.start, x.dur])).toEqual([[4, 4], [8, 4]]);
    // half on beat 1, dotted half on 1, whole note: written as they are
    expect(splitForBeats([{ start: 0, dur: 8 }], m)).toHaveLength(1);
    expect(splitForBeats([{ start: 0, dur: 12 }], m)).toHaveLength(1);
    expect(splitForBeats([{ start: 0, dur: 16 }], m)).toHaveLength(1);
    // a syncopated quarter inside beats 1–2 is fine
    expect(splitForBeats([{ start: 2, dur: 4 }], m)).toHaveLength(1);
    // rests are split but not tied
    expect(splitForBeats([{ start: 6, dur: 4, rest: true }], m).every((x) => !x.tieToNext)).toBe(true);
    // 7/8 (2+2+3): a quarter crossing the first group is tied
    expect(splitForBeats([{ start: 2, dur: 4 }], parseMeter('7/8', [2, 2, 3])).map((x) => x.dur)).toEqual([2, 2]);
  });

  it('maps durations and decomposes odd lengths', () => {
    expect([1, 2, 3, 4, 6, 8, 12, 16].map(vexDuration)).toEqual(['16', '8', '8d', 'q', 'qd', 'h', 'hd', 'w']);
    expect(vexDuration(5)).toBeNull();
    expect(writableParts(5)).toEqual([4, 1]);
    expect(writableParts(7)).toEqual([6, 1]);
    expect(writableParts(10)).toEqual([8, 2]);
  });
});

describe('written pitch (C-52)', () => {
  it('writes guitar and bass an octave above their sound', () => {
    expect(toWritten(n('E2'), 'guitar')).toMatchObject({ letter: 'E', octave: 3 });
    expect(toWritten(n('E1'), 'bass')).toMatchObject({ letter: 'E', octave: 2 });
    expect(toWritten(n('C4'), 'concert')).toMatchObject({ octave: 4 });
    expect(toSounding(n('E3'), 'guitar')).toMatchObject({ octave: 2 });
    expect(vexKey(n('C#4'))).toBe('c#/4');
    expect(vexKey(n('Bbb2'))).toBe('bbb/2');
  });
});
