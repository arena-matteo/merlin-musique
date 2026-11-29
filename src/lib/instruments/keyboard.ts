/**
 * Piano keyboard layout (2–4 octaves) and computer-keyboard mapping, shared by the
 * Keyboard component, ear exercises and the Phase 4 notebook (CR-02 MIDI input).
 */

const BLACK_PCS = new Set([1, 3, 6, 8, 10]);

export function isBlack(midi: number): boolean {
  return BLACK_PCS.has(((midi % 12) + 12) % 12);
}

export interface KeyRect {
  midi: number;
  black: boolean;
  /** left edge and width in white-key units */
  x: number;
  width: number;
}

/** Black keys are 0.6 white keys wide, offset by their position in the octave. */
const BLACK_OFFSET: Record<number, number> = { 1: 0.65, 3: 1.75, 6: 3.6, 8: 4.7, 10: 5.8 };
const WHITE_INDEX: Record<number, number> = { 0: 0, 2: 1, 4: 2, 5: 3, 7: 4, 9: 5, 11: 6 };

/**
 * Keys from `low` (a C, e.g. 48 = C3) over `octaves` octaves plus the closing C.
 * White keys first, then black keys (draw order).
 */
export function keyboardLayout(low: number, octaves: number): KeyRect[] {
  if (((low % 12) + 12) % 12 !== 0) throw new Error('keyboard must start on a C');
  if (octaves < 2 || octaves > 4) throw new Error('2–4 octaves');
  const keys: KeyRect[] = [];
  for (let m = low; m <= low + octaves * 12; m++) {
    const oct = Math.floor((m - low) / 12);
    const pc = (m - low) % 12;
    if (isBlack(m)) keys.push({ midi: m, black: true, x: oct * 7 + BLACK_OFFSET[pc]!, width: 0.6 });
    else keys.push({ midi: m, black: false, x: oct * 7 + WHITE_INDEX[pc]!, width: 1 });
  }
  return [...keys.filter((k) => !k.black), ...keys.filter((k) => k.black)];
}

export function whiteKeyCount(octaves: number): number {
  return octaves * 7 + 1;
}

/** Key under a point (white-key units; y as a 0–1 fraction of the height, black keys cover 0–0.62). */
export function keyAt(layout: KeyRect[], x: number, y: number): number | null {
  if (y <= 0.62) {
    const b = layout.find((k) => k.black && x >= k.x && x < k.x + k.width);
    if (b) return b.midi;
  }
  return layout.find((k) => !k.black && x >= k.x && x < k.x + k.width)?.midi ?? null;
}

/**
 * Computer keyboard → semitone above the base C (two rows, like most DAWs):
 * A W S E D F T G Y H U J K O L P ;
 */
export const COMPUTER_KEYS: Record<string, number> = {
  a: 0, w: 1, s: 2, e: 3, d: 4, f: 5, t: 6, g: 7, y: 8, h: 9, u: 10, j: 11,
  k: 12, o: 13, l: 14, p: 15, ';': 16,
};

export function computerKeyToMidi(key: string, baseC: number): number | null {
  const s = COMPUTER_KEYS[key.toLowerCase()];
  return s === undefined ? null : baseC + s;
}

/** Arrow-key navigation over the keys in pitch order (accessibility). */
export function stepKey(midi: number, dir: 1 | -1, low: number, high: number, whiteOnly = false): number {
  let m = midi + dir;
  while (whiteOnly && m >= low && m <= high && isBlack(m)) m += dir;
  return Math.min(high, Math.max(low, m));
}
