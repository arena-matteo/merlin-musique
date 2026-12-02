/**
 * Guided ear practice (owner addendum l, 2026-12-02; owner's choices): help that fades
 * as the learner answers well — 2 right in a row → one level less, 2 wrong → one more
 * (the "find the one" rule), kept per exercise group (same kind, options and modes).
 *
 * 3 and 2: practice — the answer does not count, the same step comes again; the item
 *          is played without the groove, slower, intervals in the middle register;
 *          the options can be heard from the item's root as often as wanted.
 * 1:       counts; groove and every register; one listen to the options per item.
 * 0:       counts; no help.
 * Always:  after a wrong answer, the given and the right option from the same root.
 * Pure helpers, tested in `guided.test.ts`.
 */
import type { FindOneHelp } from '../app.svelte';
import { helpOf, nextHelp } from '../rhythm/findOne';

export { MAX_HELP } from '../rhythm/findOne';

/** Saved level of a group; a new group starts with the most help. */
export function levelOf(all: Record<string, FindOneHelp> | undefined, group: string | undefined): FindOneHelp {
  return helpOf(all, group);
}

/** The level after an answer (practice answers move it too). */
export const afterAnswer = (h: FindOneHelp, correct: boolean): FindOneHelp => nextHelp(h, correct);

/** Levels 2–3 are practice: the answer does not count (owner: "Con aiuti non contano"). */
export const isPractice = (level: number): boolean => level >= 2;

/** Facilitated listening: no groove, slower (0.75×). */
export const eased = (level: number): boolean => level >= 2;

/** How many times the options can be heard from the item's root (Infinity = any). */
export function candidateListens(level: number): number {
  return level >= 2 ? Infinity : level === 1 ? 1 : 0;
}

/** Kinds whose options can be played from the item's root (`exercises::help`). */
export const LISTENABLE = ['interval_identify', 'scale_degree_identify', 'chord_quality_identify', 'chord_extension_identify', 'chord_inversion_identify'];

// ---- "Cerca sullo strumento" (owner, 2026-12-02): what the learner plays to search -------

/** Interval ids within an octave, by semitones (the tritone as A4). */
const IVL = ['P1', 'm2', 'M2', 'm3', 'M3', 'P4', 'A4', 'P5', 'm6', 'M6', 'm7', 'M7'];
/** Degrees within an octave, by semitones from the tonic. */
const DEG = ['1', 'b2', '2', 'b3', '3', '4', '#4', '5', 'b6', '6', 'b7', '7'];

export interface Found {
  /** interval id from the reference ("P5", "P8"), or null when the same note */
  id: string;
  /** whole octaves on top of the interval (compound intervals) */
  octaves: number;
  /** the played note is below the reference */
  below: boolean;
}

/** The interval from the reference note to a played note. */
export function intervalFrom(ref: number, midi: number): Found {
  const d = midi - ref;
  const a = Math.abs(d);
  if (a > 0 && a % 12 === 0) return { id: 'P8', octaves: a / 12 - 1, below: d < 0 };
  return { id: IVL[a % 12]!, octaves: Math.floor(a / 12), below: d < 0 };
}

/** The degree of a played note in the key of `tonicPc` (0 = C). */
export function degreeOf(midi: number, tonicPc: number): string {
  return DEG[(((midi - tonicPc) % 12) + 12) % 12]!;
}

/** The first note the item plays (its reference for intervals). */
export function firstNote(notes: { start: number; midi: number }[] | undefined): number | null {
  if (!notes || notes.length === 0) return null;
  const first = Math.min(...notes.map((n) => n.start));
  return Math.min(...notes.filter((n) => n.start === first).map((n) => n.midi));
}

/** What the search panel shows at a help level: interval/degree names, notes only, nothing. */
export function searchShows(level: number): 'names' | 'notes' | 'none' {
  return level >= 2 ? 'names' : level === 1 ? 'notes' : 'none';
}
