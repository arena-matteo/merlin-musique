/** Tunings and tuner maths (SPEC §3.3; pitches from S52, S53, S54). */
import { midiToHz, noteName, parseNote, spellMidi, toMidi, type NoteNaming, type SpelledNote } from '../theory/notes';

export interface Tuning {
  id: string;
  instrument: 'guitar' | 'bass';
  strings: number;
  /** Lowest string first, spelled as on a lead sheet. */
  notes: string[];
  label: { it: string; en: string };
}

export const TUNINGS: Tuning[] = [
  { id: 'guitar-standard', instrument: 'guitar', strings: 6, notes: ['E2', 'A2', 'D3', 'G3', 'B3', 'E4'], label: { it: 'Standard', en: 'Standard' } },
  { id: 'guitar-eb', instrument: 'guitar', strings: 6, notes: ['Eb2', 'Ab2', 'Db3', 'Gb3', 'Bb3', 'Eb4'], label: { it: 'Mi♭ standard', en: 'E♭ standard' } },
  { id: 'guitar-d', instrument: 'guitar', strings: 6, notes: ['D2', 'G2', 'C3', 'F3', 'A3', 'D4'], label: { it: 'Re standard', en: 'D standard' } },
  { id: 'guitar-drop-d', instrument: 'guitar', strings: 6, notes: ['D2', 'A2', 'D3', 'G3', 'B3', 'E4'], label: { it: 'Drop D', en: 'Drop D' } },
  { id: 'guitar-drop-c', instrument: 'guitar', strings: 6, notes: ['C2', 'G2', 'C3', 'F3', 'A3', 'D4'], label: { it: 'Drop C', en: 'Drop C' } },
  { id: 'guitar-open-g', instrument: 'guitar', strings: 6, notes: ['D2', 'G2', 'D3', 'G3', 'B3', 'D4'], label: { it: 'Open G', en: 'Open G' } },
  { id: 'guitar-open-d', instrument: 'guitar', strings: 6, notes: ['D2', 'A2', 'D3', 'F#3', 'A3', 'D4'], label: { it: 'Open D', en: 'Open D' } },
  { id: 'guitar-dadgad', instrument: 'guitar', strings: 6, notes: ['D2', 'A2', 'D3', 'G3', 'A3', 'D4'], label: { it: 'DADGAD', en: 'DADGAD' } },
  { id: 'bass4-standard', instrument: 'bass', strings: 4, notes: ['E1', 'A1', 'D2', 'G2'], label: { it: '4 corde standard', en: '4-string standard' } },
  { id: 'bass4-drop-d', instrument: 'bass', strings: 4, notes: ['D1', 'A1', 'D2', 'G2'], label: { it: '4 corde Drop D', en: '4-string Drop D' } },
  { id: 'bass4-eb', instrument: 'bass', strings: 4, notes: ['Eb1', 'Ab1', 'Db2', 'Gb2'], label: { it: '4 corde Mi♭ standard', en: '4-string E♭ standard' } },
  { id: 'bass5-standard', instrument: 'bass', strings: 5, notes: ['B0', 'E1', 'A1', 'D2', 'G2'], label: { it: '5 corde standard (Si basso)', en: '5-string standard (low B)' } },
];

export function tuningsFor(instrument: 'guitar' | 'bass', strings: number): Tuning[] {
  return TUNINGS.filter((t) => t.instrument === instrument && (instrument === 'guitar' || t.strings === strings));
}

export function findTuning(id: string): Tuning | undefined {
  return TUNINGS.find((t) => t.id === id);
}

export interface StringTarget {
  index: number;
  note: SpelledNote;
  midi: number;
  freq: number;
}

export function stringTargets(t: Tuning, a4: number): StringTarget[] {
  return t.notes.map((n, index) => {
    const note = parseNote(n)!;
    const midi = toMidi(note);
    return { index, note, midi, freq: midiToHz(midi, a4) };
  });
}

export function centsBetween(freq: number, ref: number): number {
  return 1200 * Math.log2(freq / ref);
}

export interface Reading {
  /** Display name in the chosen naming, with octave. */
  name: string;
  midi: number;
  target: number;
  cents: number;
  stringIndex: number | null;
}

/** Chromatic mode: nearest equal-tempered note for the given A4. */
export function chromatic(freq: number, a4: number, naming: NoteNaming): Reading {
  const midi = Math.round(69 + 12 * Math.log2(freq / a4));
  const target = midiToHz(midi, a4);
  return { name: noteName(spellMidi(midi), naming, true), midi, target, cents: centsBetween(freq, target), stringIndex: null };
}

/** String mode: the selected string, or the nearest one in cents when `selected` is null. */
export function perString(freq: number, targets: StringTarget[], selected: number | null, naming: NoteNaming): Reading {
  const t =
    selected !== null && targets[selected]
      ? targets[selected]
      : targets.reduce((best, s) =>
          Math.abs(centsBetween(freq, s.freq)) < Math.abs(centsBetween(freq, best.freq)) ? s : best,
        );
  return {
    name: noteName(t.note, naming, true),
    midi: t.midi,
    target: t.freq,
    cents: centsBetween(freq, t.freq),
    stringIndex: t.index,
  };
}

export const IN_TUNE_CENTS = 5;
export const NEEDLE_RANGE = 50;

/** Needle position −1…1, clamped. */
export function needle(cents: number): number {
  return Math.max(-1, Math.min(1, cents / NEEDLE_RANGE));
}

/** Counts consecutive readings within ±3 cents of each other (stability indicator). */
export class Stability {
  private last: number | null = null;
  streak = 0;

  push(cents: number, midi: number): number {
    const key = midi * 1000 + cents;
    if (this.last !== null && Math.floor(this.last / 1000) === midi && Math.abs(key - this.last) <= 3) this.streak++;
    else this.streak = 0;
    this.last = key;
    return this.streak;
  }

  reset(): void {
    this.last = null;
    this.streak = 0;
  }
}
