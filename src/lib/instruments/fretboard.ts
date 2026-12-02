/**
 * Fretboard logic for guitar and bass: tunings from content/generators/tuner.json,
 * positions 0–12, string numbering (1 = highest) and the written-octave rule (C-52).
 */
import tunerData from '../../../content/generators/tuner.json';
import { noteFrom } from '../notation/staff';
import { toMidi } from '../theory/notes';

export interface Tuning {
  id: string;
  instrument: 'guitar' | 'bass';
  /** open strings low → high, spelled ("E2") */
  strings: string[];
  label: { it: string; en: string };
}

export const MAX_FRET = 12;
export const FRET_MARKERS = [3, 5, 7, 9, 12];

export const TUNINGS: Tuning[] = Object.entries(
  tunerData.data.tunings as Record<string, Omit<Tuning, 'id'>>,
).map(([id, t]) => ({ id, ...t }));

/**
 * A tuning by id. The tuner's settings use their own ids ("guitar-standard",
 * `src/lib/audio/tuner.ts`) while the fretboard uses the content's ("gtr-standard"):
 * an id that is not a content tuning is matched by its open strings (`notes`) or by its
 * instrument, and never throws (owner test 2026-12-02: an unknown id blanked the view).
 */
export function tuning(id: string, notes?: string[]): Tuning {
  const t = TUNINGS.find((x) => x.id === id);
  if (t) return t;
  if (notes) {
    const same = TUNINGS.find((x) => x.strings.length === notes.length && x.strings.every((n, i) => n === notes[i]));
    if (same) return same;
  }
  const bass = /bass/.test(id);
  return TUNINGS.find((x) => x.instrument === (bass ? 'bass' : 'guitar'))!;
}

/** Open-string MIDI notes, low → high. */
export function openStrings(t: Tuning): number[] {
  return t.strings.map((s) => toMidi(noteFrom(s)));
}

export interface Position {
  /** 1 = highest string */
  string: number;
  fret: number;
}

/** String number (1 = highest) for an index in the low → high array. */
export function stringNumber(t: Tuning, index: number): number {
  return t.strings.length - index;
}

/** Sounding MIDI note at a position. */
export function midiAt(t: Tuning, p: Position): number {
  const open = openStrings(t);
  return open[open.length - p.string]! + p.fret;
}

/** Every position (frets 0…maxFret) that sounds `midi`, highest string first. */
export function positionsOf(t: Tuning, midi: number, maxFret = MAX_FRET): Position[] {
  const open = openStrings(t);
  const out: Position[] = [];
  open.forEach((o, i) => {
    const fret = midi - o;
    if (fret >= 0 && fret <= maxFret) out.push({ string: stringNumber(t, i), fret });
  });
  return out.sort((a, b) => a.string - b.string);
}

/** Written (staff) MIDI for a sounding note on guitar/bass: one octave up (C-52). */
export function writtenMidi(soundingMidi: number): number {
  return soundingMidi + 12;
}

export function soundingMidi(writtenMidiNote: number): number {
  return writtenMidiNote - 12;
}

/** Fret-marker dots: single dots, double at 12. */
export function markerDots(fret: number): number {
  return fret === 12 ? 2 : FRET_MARKERS.includes(fret) ? 1 : 0;
}
