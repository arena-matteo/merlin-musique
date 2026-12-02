/**
 * Staff logic shared by the Staff component (EV-01, D-19) and the Phase 4 notebook:
 * staff positions and ledger lines, grand-staff split, key signatures, accidental
 * display, beaming groups and ties (C-50), durations and VexFlow keys.
 * Pure functions: rendering lives in Staff.svelte.
 */
import { type Letter, type SpelledNote, parseNote, toMidi } from '../theory/notes';

export type Clef = 'treble' | 'bass';
export type StaffLayout = Clef | 'grand';

const LETTERS: Letter[] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];

/** Diatonic index: letters counted from C0 (C4 = 28). */
export function diatonic(n: SpelledNote): number {
  return (n.octave ?? 4) * 7 + LETTERS.indexOf(n.letter);
}

/** Bottom line of each clef: E4 (treble), G2 (bass). */
const BOTTOM_LINE: Record<Clef, number> = { treble: 4 * 7 + 2, bass: 2 * 7 + 4 };

/**
 * Staff position in half-spaces from the bottom line: 0 = bottom line, 1 = first
 * space, 8 = top line; negative below, > 8 above (C-51).
 */
export function staffPosition(n: SpelledNote, clef: Clef): number {
  return diatonic(n) - BOTTOM_LINE[clef];
}

export function onLine(pos: number): boolean {
  return pos % 2 === 0;
}

/** Ledger lines needed for a position (count; positive above, negative below). */
export function ledgerLines(pos: number): number {
  if (pos < 0) return -Math.floor(-pos / 2) || 0;
  if (pos > 8) return Math.floor((pos - 8) / 2);
  return 0;
}

/** Inverse of staffPosition: the natural note at a position. */
export function noteAtPosition(pos: number, clef: Clef): SpelledNote {
  const d = BOTTOM_LINE[clef] + pos;
  return { letter: LETTERS[((d % 7) + 7) % 7]!, accidental: 0, octave: Math.floor(d / 7) };
}

/** Grand staff: notes at or above the split (default C4, C-51) go to the treble staff. */
export function grandStaffClef(n: SpelledNote, splitMidi = 60): Clef {
  return toMidi(n) >= splitMidi ? 'treble' : 'bass';
}

// ---- key signatures ------------------------------------------------------------------

export const SHARP_ORDER: Letter[] = ['F', 'C', 'G', 'D', 'A', 'E', 'B'];
export const FLAT_ORDER: Letter[] = ['B', 'E', 'A', 'D', 'G', 'C', 'F'];

const MAJOR_KEYS: Record<string, number> = {
  C: 0, G: 1, D: 2, A: 3, E: 4, B: 5, 'F#': 6, 'C#': 7,
  F: -1, Bb: -2, Eb: -3, Ab: -4, Db: -5, Gb: -6, Cb: -7,
};
const MINOR_KEYS: Record<string, number> = {
  A: 0, E: 1, B: 2, 'F#': 3, 'C#': 4, 'G#': 5, 'D#': 6, 'A#': 7,
  D: -1, G: -2, C: -3, F: -4, Bb: -5, Eb: -6, Ab: -7,
};

export interface KeySignature {
  /** > 0 sharps, < 0 flats */
  count: number;
  /** Altered letters in signature order */
  letters: Letter[];
  /** Letter → alteration from the signature */
  alter: Partial<Record<Letter, number>>;
}

/** "Eb", "F#", "Am", "C#m" (minor with trailing m). */
export function keySignature(key: string): KeySignature {
  const minor = /m$/.test(key) && key !== 'm';
  const tonic = minor ? key.slice(0, -1) : key;
  const count = (minor ? MINOR_KEYS : MAJOR_KEYS)[tonic];
  if (count === undefined) throw new Error(`unknown key ${key}`);
  const letters = (count >= 0 ? SHARP_ORDER : FLAT_ORDER).slice(0, Math.abs(count));
  const alter: Partial<Record<Letter, number>> = {};
  for (const l of letters) alter[l] = count > 0 ? 1 : -1;
  return { count, letters, alter };
}

/**
 * Accidentals to print for a bar (standard practice): an accidental is shown when
 * the note differs from the key signature or from an earlier accidental on the same
 * letter and octave in the bar; a return to the signature shows a natural.
 * Returns per note: null (none), or the accidental to draw ('#', 'b', 'n', '##', 'bb').
 */
export function barAccidentals(notes: Array<SpelledNote | null>, key: KeySignature): Array<string | null> {
  const state = new Map<string, number>();
  return notes.map((n) => {
    if (!n) return null;
    const slot = `${n.letter}${n.octave ?? 4}`;
    const current = state.get(slot) ?? key.alter[n.letter] ?? 0;
    if (n.accidental === current) return null;
    state.set(slot, n.accidental);
    if (n.accidental === 0) return 'n';
    return n.accidental > 0 ? '#'.repeat(n.accidental) : 'b'.repeat(-n.accidental);
  });
}

// ---- meters, beaming and ties (C-50) ---------------------------------------------------

export interface Meter {
  num: number;
  den: number;
  /** pulse grouping, e.g. [2, 2, 3] for 7/8 (2+2+3); optional for simple meters */
  grouping?: number[];
}

/** "4/4", "6/8", "7/8" with grouping from the content meter table. */
export function parseMeter(sig: string, grouping?: number[]): Meter {
  const [num, den] = sig.split('/').map(Number);
  if (!num || !den) throw new Error(`bad time signature ${sig}`);
  return { num, den, grouping };
}

/** Bar length in 16ths. */
export function barSixteenths(m: Meter): number {
  return (m.num * 16) / m.den;
}

/**
 * Beam group boundaries in 16ths from the bar start (C-50): the beat in simple
 * meters (half bar in 2/2), the dotted quarter in compound meters, the 2/3 groups
 * in odd meters.
 */
export function beamBoundaries(m: Meter): number[] {
  const bar = barSixteenths(m);
  const unit = 16 / m.den;
  let groups: number[];
  if (m.den === 8 && m.grouping && m.grouping.length > 0) groups = m.grouping.map((g) => g * unit);
  else if (m.den === 8 && m.num % 3 === 0 && m.num > 3) groups = Array(m.num / 3).fill(3 * unit);
  else if (m.den === 2 && m.num === 2) groups = [8, 8];
  else groups = Array(m.num).fill(unit);
  const out: number[] = [];
  let at = 0;
  for (const g of groups) {
    out.push(at);
    at += g;
  }
  if (at !== bar) throw new Error(`grouping does not fill the bar (${at} of ${bar})`);
  return out;
}

export interface Rhythmic {
  /** start in 16ths from the bar start */
  start: number;
  /** length in 16ths */
  dur: number;
  rest?: boolean;
}

/** Beamable notes (shorter than a quarter, not rests) grouped inside each beam group. */
export function beamGroups<T extends Rhythmic>(notes: T[], m: Meter): T[][] {
  const bounds = [...beamBoundaries(m), barSixteenths(m)];
  const groups: T[][] = [];
  for (let g = 0; g < bounds.length - 1; g++) {
    const lo = bounds[g]!;
    const hi = bounds[g + 1]!;
    let run: T[] = [];
    for (const n of notes) {
      const inside = n.start >= lo && n.start + n.dur <= hi;
      if (inside && !n.rest && n.dur < 4) run.push(n);
      else if (n.start >= lo && n.start < hi) {
        if (run.length > 1) groups.push(run);
        run = [];
      }
    }
    if (run.length > 1) groups.push(run);
  }
  return groups;
}

/**
 * Split notes so that none hides beat 3 of a 4/4 bar (C-50) and none crosses a beam
 * group in other meters, unless it starts on the group start and fills whole groups.
 * Split parts are tied (`tieToNext`).
 */
export function splitForBeats<T extends Rhythmic>(notes: T[], m: Meter): Array<T & { tieToNext?: boolean }> {
  const bar = barSixteenths(m);
  const fourFour = m.num === 4 && m.den === 4;
  const bounds = fourFour ? [0, 8] : beamBoundaries(m);
  const out: Array<T & { tieToNext?: boolean }> = [];
  for (const n of notes) {
    let start = n.start;
    let left = Math.min(n.dur, bar - n.start);
    while (left > 0) {
      const next = bounds.find((b) => b > start && b < start + left);
      const aligned = bounds.includes(start);
      if (next === undefined || aligned) {
        out.push({ ...n, start, dur: left });
        break;
      }
      const first = next - start;
      out.push({ ...n, start, dur: first, tieToNext: !n.rest });
      start = next;
      left -= first;
    }
  }
  return out;
}

const VEX_DUR: Record<number, string> = { 1: '16', 2: '8', 3: '8d', 4: 'q', 6: 'qd', 8: 'h', 12: 'hd', 16: 'w' };

/** VexFlow duration for a length in 16ths, or null if it needs a tie. */
export function vexDuration(sixteenths: number): string | null {
  return VEX_DUR[sixteenths] ?? null;
}

/** Decompose a length into tied writable durations (largest first): 5 → [4, 1]. */
export function writableParts(sixteenths: number): number[] {
  const sizes = [16, 12, 8, 6, 4, 3, 2, 1];
  const out: number[] = [];
  let left = sixteenths;
  while (left > 0) {
    const s = sizes.find((x) => x <= left)!;
    out.push(s);
    left -= s;
  }
  return out;
}

// ---- VexFlow keys and written pitch (C-52) -------------------------------------------------

/** "C#4" → "c#/4" for VexFlow (accidental drawn separately). */
export function vexKey(n: SpelledNote): string {
  const acc = n.accidental > 0 ? '#'.repeat(n.accidental) : 'b'.repeat(-n.accidental);
  return `${n.letter.toLowerCase()}${acc}/${n.octave ?? 4}`;
}

export function noteFrom(name: string): SpelledNote {
  const n = parseNote(name);
  if (!n) throw new Error(`bad note ${name}`);
  return n;
}

/** Guitar and bass are written an octave above their sound (C-52). */
export type InstrumentWriting = 'concert' | 'guitar' | 'bass';

export function writtenOctaveOffset(i: InstrumentWriting): number {
  return i === 'concert' ? 0 : 1;
}

export function toWritten(sounding: SpelledNote, i: InstrumentWriting): SpelledNote {
  return { ...sounding, octave: (sounding.octave ?? 4) + writtenOctaveOffset(i) };
}

export function toSounding(written: SpelledNote, i: InstrumentWriting): SpelledNote {
  return { ...written, octave: (written.octave ?? 4) - writtenOctaveOffset(i) };
}

// ---- hit testing --------------------------------------------------------------------

/**
 * Note under a click: `y` in px from the top line, `spacing` = px between lines.
 * Snaps to the nearest line or space and applies the key signature.
 */
export function pitchAtY(y: number, spacing: number, clef: Clef, key?: KeySignature): SpelledNote {
  const pos = 8 - Math.round((y / spacing) * 2);
  const n = noteAtPosition(pos, clef);
  return { ...n, accidental: key?.alter[n.letter] ?? 0 };
}
