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

export function tuning(id: string): Tuning {
  const t = TUNINGS.find((x) => x.id === id);
  if (!t) throw new Error(`unknown tuning ${id}`);
  return t;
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
