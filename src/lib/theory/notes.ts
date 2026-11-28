/**
 * Note naming (SPEC §3.6, STYLE_GUIDE §2): fixed-do Do-Re-Mi (default) or C-D-E.
 * Chord symbols are always lead-sheet (Dm7, G13, F♯m7♭5) regardless of naming.
 */

export type NoteNaming = 'solfege' | 'letters';
export type Letter = 'C' | 'D' | 'E' | 'F' | 'G' | 'A' | 'B';

const SOLFEGE: Record<Letter, string> = { C: 'Do', D: 'Re', E: 'Mi', F: 'Fa', G: 'Sol', A: 'La', B: 'Si' };

export interface SpelledNote {
  letter: Letter;
  /** -2 … +2 (double flat … double sharp) */
  accidental: number;
  octave?: number;
}

const SHARP_SPELLING: Array<[Letter, number]> = [
  ['C', 0], ['C', 1], ['D', 0], ['D', 1], ['E', 0], ['F', 0],
  ['F', 1], ['G', 0], ['G', 1], ['A', 0], ['A', 1], ['B', 0],
];
const FLAT_SPELLING: Array<[Letter, number]> = [
  ['C', 0], ['D', -1], ['D', 0], ['E', -1], ['E', 0], ['F', 0],
  ['G', -1], ['G', 0], ['A', -1], ['A', 0], ['B', -1], ['B', 0],
];

export function accidentalSymbol(a: number): string {
  return a > 0 ? (a === 2 ? '𝄪' : '♯'.repeat(a)) : a < 0 ? (a === -2 ? '𝄫' : '♭'.repeat(-a)) : '';
}

/** Spell a MIDI note number (60 = C4). Tuner display uses sharps. */
export function spellMidi(midi: number, prefer: 'sharp' | 'flat' = 'sharp'): SpelledNote {
  const pc = ((midi % 12) + 12) % 12;
  const [letter, accidental] = (prefer === 'sharp' ? SHARP_SPELLING : FLAT_SPELLING)[pc]!;
  return { letter, accidental, octave: Math.floor(midi / 12) - 1 };
}

export function noteName(n: SpelledNote, naming: NoteNaming, withOctave = false): string {
  const base = naming === 'solfege' ? SOLFEGE[n.letter] : n.letter;
  const oct = withOctave && n.octave !== undefined ? String(n.octave) : '';
  return `${base}${accidentalSymbol(n.accidental)}${oct}`;
}

/** Parse "Eb", "F#", "Bbb", "C##" (ASCII or Unicode accidentals) with optional octave. */
export function parseNote(s: string): SpelledNote | null {
  const m = /^([A-Ga-g])((?:#|♯|b|♭|x|𝄪|𝄫)*)(-?\d+)?$/u.exec(s.trim());
  if (!m) return null;
  const letter = m[1]!.toUpperCase() as Letter;
  let accidental = 0;
  for (const ch of m[2] ?? '') {
    if (ch === '#' || ch === '♯') accidental += 1;
    else if (ch === 'x' || ch === '𝄪') accidental += 2;
    else if (ch === 'b' || ch === '♭') accidental -= 1;
    else if (ch === '𝄫') accidental -= 2;
  }
  return { letter, accidental, octave: m[3] !== undefined ? Number(m[3]) : undefined };
}

const LETTER_PC: Record<Letter, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };

export function toMidi(n: SpelledNote): number {
  return ((n.octave ?? 4) + 1) * 12 + LETTER_PC[n.letter] + n.accidental;
}

export function midiToHz(midi: number, a4 = 440): number {
  return a4 * 2 ** ((midi - 69) / 12);
}

/**
 * Lead-sheet chord symbol: normalises ASCII accidentals to ♯/♭ in the root,
 * the extensions and the slash bass ("F#m7b5" → "F♯m7♭5", "C/E" stays).
 */
export function chordSymbol(symbol: string): string {
  const [head, bass] = symbol.split('/');
  // root accidental first, then any alteration written directly before a degree number
  const fix = (s: string) =>
    s
      .replace(/^([A-G])#/, '$1♯')
      .replace(/^([A-G])b/, '$1♭')
      .replace(/b(?=\d)/g, '♭')
      .replace(/#(?=\d)/g, '♯');
  return bass ? `${fix(head!)}/${fix(bass)}` : fix(head!);
}
