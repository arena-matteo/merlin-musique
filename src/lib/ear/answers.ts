/**
 * Ear answers (S9): the slots a learner fills by typing (degree or name palette, chord
 * names) or by playing (on-screen keyboard/fretboard, MIDI, voice, instrument into the
 * microphone), and the answer sent to the core. Played notes go as MIDI numbers: the
 * core reads them as degrees, names or chords (`exercises::answer_input`), so a right
 * sound is never a spelling mistake. Pure logic, tested in `answers.test.ts`.
 */
import type { AnswerSource, PlayedNote, UserAnswer } from '../exercises/types';
import { noteName, parseNote, spellMidi, type NoteNaming } from '../theory/notes';

export interface Slot {
  /** typed token ("b3", "Eb", "Gm7", "ii7") */
  token: string | null;
  /** played notes (one, or a chord) */
  notes: PlayedNote[];
}

export const emptySlots = (n: number): Slot[] => Array.from({ length: n }, () => ({ token: null, notes: [] }));

export const filled = (s: Slot): boolean => s.token !== null || s.notes.length > 0;

/** Notes starting within this window are one chord (MIDI, on screen), as in the core. */
export const CHORD_WINDOW_MS = 60;

/** Degrees offered on the palette (within one octave). */
export const DEGREE_PALETTE = ['1', 'b2', '2', 'b3', '3', '4', '#4', 'b5', '5', 'b6', '6', 'b7', '7'];

/** Keys spelled with flats (STYLE_GUIDE key preference). */
export function flatKey(key: string | undefined): boolean {
  return !!key && (key.includes('b') || key === 'F');
}

/** The 12 note names (English letters, as the core expects) spelled for `key`. */
export function namePalette(key: string | undefined): string[] {
  const prefer = flatKey(key) ? 'flat' : 'sharp';
  return Array.from({ length: 12 }, (_, pc) => {
    const n = spellMidi(60 + pc, prefer);
    return `${n.letter}${n.accidental > 0 ? '#' : n.accidental < 0 ? 'b' : ''}`;
  });
}

/** A token as shown (note names follow the naming setting; degrees and chords as they are). */
export function showToken(token: string, naming: NoteNaming): string {
  const n = /^[A-G](#|b)?$/.test(token) ? parseNote(token) : null;
  return n ? noteName(n, naming) : token.replace(/b(?=\d)/g, '♭').replace(/#(?=\d)/g, '♯');
}

/** A played note as shown: its name in the key's spelling, with the octave. */
export function showMidi(midi: number, key: string | undefined, naming: NoteNaming): string {
  return noteName(spellMidi(midi, flatKey(key) ? 'flat' : 'sharp'), naming, true);
}

/** Inputs whose slots hold chords (progression dictation). */
export const chordInput = (input: string): boolean => input === 'numerals' || input === 'symbols';

/**
 * Add a played note. Single-note inputs fill the current slot and move on; chord
 * inputs keep adding to the current slot while the notes come together (within the
 * chord window of its first note, MIDI and on screen) or, from the microphone, until
 * the learner moves on (arpeggio).
 */
export function addNote(
  slots: Slot[],
  current: number,
  note: PlayedNote,
  chords: boolean,
  source: AnswerSource,
): { slots: Slot[]; current: number } {
  const out = slots.map((s) => ({ token: s.token, notes: [...s.notes] }));
  let i = Math.min(current, out.length - 1);
  if (i < 0) return { slots: out, current };
  if (!chords) {
    out[i] = { token: null, notes: [note] };
    return { slots: out, current: Math.min(i + 1, out.length - 1) };
  }
  const slot = out[i]!;
  const blockChord = source === 'midi' || source === 'screen';
  // a new chord from MIDI / the screen starts once the window of the slot's first note is over
  if (blockChord && slot.notes.length > 0 && note.startMs - slot.notes[0]!.startMs > CHORD_WINDOW_MS && i + 1 < out.length) {
    i += 1;
    out[i] = { token: null, notes: [] };
  }
  out[i] = { token: null, notes: [...out[i]!.notes.filter((n) => n.midi !== note.midi), note] };
  return { slots: out, current: i };
}

/** Type a token into the current slot and move on. */
export function typeToken(slots: Slot[], current: number, token: string): { slots: Slot[]; current: number } {
  const out = slots.map((s) => ({ token: s.token, notes: [...s.notes] }));
  if (current < 0 || current >= out.length) return { slots: out, current };
  out[current] = { token, notes: [] };
  return { slots: out, current: Math.min(current + 1, out.length - 1) };
}

/** The answer for the core: typed tokens only → notes; anything played → played (+ tokens). */
export function buildAnswer(slots: Slot[], source: AnswerSource): UserAnswer {
  if (slots.every((s) => s.notes.length === 0)) return { type: 'notes', notes: slots.map((s) => s.token ?? '') };
  return {
    type: 'played',
    source,
    slots: slots.map((s) => (s.token === null ? s.notes : [])),
    tokens: slots.map((s) => s.token),
  };
}

// ---- singing (D-06) --------------------------------------------------------------------------

/** Cents from the target, folded to the nearest octave (every voice sings in its range). */
export function centsAnyOctave(freq: number, targetMidi: number, a4 = 440): number {
  const target = a4 * Math.pow(2, (targetMidi - 69) / 12);
  const c = 1200 * Math.log2(freq / target);
  return ((((c + 600) % 1200) + 1200) % 1200) - 600;
}

/**
 * Hold detection for singing: in tune (|cents| ≤ max) continuously for `holdMs`.
 * Readings arrive ~30 times a second; a gap longer than `gapMs` (a breath, a lost
 * reading) or an out-of-tune reading restarts the hold.
 */
export class Hold {
  private since: number | null = null;
  private last = 0;
  private freqs: number[] = [];

  constructor(
    private maxCents: number,
    private holdMs: number,
    private gapMs = 150,
  ) {}

  /** Feed a reading (null = no pitch); returns the held time (ms) so far. */
  push(t: number, freq: number | null, cents: number | null): number {
    const inTune = freq !== null && cents !== null && Math.abs(cents) <= this.maxCents;
    if (!inTune || (this.since !== null && t - this.last > this.gapMs)) {
      this.since = null;
      this.freqs = [];
    }
    if (inTune) {
      this.since ??= t;
      this.freqs.push(freq);
      this.last = t;
    }
    return this.held(t);
  }

  held(t: number): number {
    return this.since === null ? 0 : t - this.since;
  }

  done(t: number): boolean {
    return this.held(t) >= this.holdMs;
  }

  /** Median frequency of the hold (what is sent for scoring). */
  freq(): number | null {
    if (this.freqs.length === 0) return null;
    const s = [...this.freqs].sort((a, b) => a - b);
    return s[Math.floor(s.length / 2)]!;
  }
}
