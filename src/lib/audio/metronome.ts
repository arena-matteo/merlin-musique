/** Metronome model shared with the Rust sequencer (`SeqParams`, camelCase JSON). */

export const MAX_GROUPS = 16;
export type BeatState = 'accent' | 'normal' | 'mute';
export type Subdivision = 'none' | 'eighth' | 'sixteenth' | 'triplet';
export type ClickKind = 'tick' | 'wood' | 'beep';
export type GrooveStyle = 'funk' | 'backbeat' | 'half_time' | 'shuffle';
export type SoundSet = { kind: 'click'; style: ClickKind } | { kind: 'groove'; style: GrooveStyle };
export type MuteMode =
  | { mode: 'off' }
  | { mode: 'periodic'; play: number; mute: number }
  | { mode: 'random'; percent: number };

export interface Trainer {
  enabled: boolean;
  stepBpm: number;
  everyBars: number;
  targetBpm: number;
}

export interface SeqParams {
  bpm: number;
  numerator: number;
  denominator: number;
  groups: number[];
  nGroups: number;
  beats: BeatState[];
  subdivision: Subdivision;
  swing: number;
  sound: SoundSet;
  only2And4: boolean;
  mute: MuteMode;
  trainer: Trainer;
  seed: number;
}

export interface MetronomePreset {
  name: string;
  params: SeqParams;
  volume: number;
}

/** Mirrors `sequencer::default_grouping`. */
export function defaultGrouping(numerator: number, denominator: number): number[] {
  if (denominator !== 8) return Array(numerator).fill(1);
  if (numerator % 3 === 0) return Array(numerator / 3).fill(3);
  if (numerator < 2) return [numerator];
  return [...Array((numerator - 3) / 2).fill(2), 3];
}

function pad<T>(xs: T[], fill: T): T[] {
  return [...xs, ...Array(Math.max(0, MAX_GROUPS - xs.length)).fill(fill)].slice(0, MAX_GROUPS);
}

export function grouping(p: SeqParams): number[] {
  return p.groups.slice(0, p.nGroups);
}

export function withGrouping(p: SeqParams, g: number[]): SeqParams {
  const beats = g.map((_, i) => (i === 0 ? 'accent' : 'normal') as BeatState);
  return { ...p, groups: pad(g, 0), nGroups: g.length, beats: pad(beats, 'normal') };
}

export function withMeter(p: SeqParams, numerator: number, denominator: number, g?: number[]): SeqParams {
  const next = withGrouping({ ...p, numerator, denominator }, g ?? defaultGrouping(numerator, denominator));
  // drum loops are 4/4 only (validated in Rust too)
  if (next.sound.kind === 'groove' && (numerator !== 4 || denominator !== 4)) {
    next.sound = { kind: 'click', style: 'tick' };
  }
  return next;
}

export function defaultParams(): SeqParams {
  return withMeter(
    {
      bpm: 100,
      numerator: 4,
      denominator: 4,
      groups: [],
      nGroups: 0,
      beats: [],
      subdivision: 'none',
      swing: 0.5,
      sound: { kind: 'click', style: 'tick' },
      only2And4: false,
      mute: { mode: 'off' },
      trainer: { enabled: false, stepBpm: 2, everyBars: 4, targetBpm: 140 },
      seed: 0x5eed1234,
    },
    4,
    4,
  );
}

/** Meter presets offered in the selector (SPEC §3.4). */
export const METERS: Array<{ id: string; numerator: number; denominator: number; groups?: number[]; kind: 'simple' | 'compound' | 'irregular' }> = [
  { id: '2/4', numerator: 2, denominator: 4, kind: 'simple' },
  { id: '3/4', numerator: 3, denominator: 4, kind: 'simple' },
  { id: '4/4', numerator: 4, denominator: 4, kind: 'simple' },
  { id: '6/8', numerator: 6, denominator: 8, kind: 'compound' },
  { id: '9/8', numerator: 9, denominator: 8, kind: 'compound' },
  { id: '12/8', numerator: 12, denominator: 8, kind: 'compound' },
  { id: '5/8', numerator: 5, denominator: 8, kind: 'irregular' },
  { id: '7/8', numerator: 7, denominator: 8, kind: 'irregular' },
  { id: '9/8 2+2+2+3', numerator: 9, denominator: 8, groups: [2, 2, 2, 3], kind: 'irregular' },
  { id: '11/8', numerator: 11, denominator: 8, kind: 'irregular' },
  { id: '5/4', numerator: 5, denominator: 4, kind: 'irregular' },
  { id: '7/4', numerator: 7, denominator: 4, kind: 'irregular' },
];

export function meterLabel(p: SeqParams): string {
  const g = grouping(p);
  const base = `${p.numerator}/${p.denominator}`;
  return p.denominator === 8 && g.some((x) => x !== 3) ? `${base} (${g.join('+')})` : base;
}

/** Cycle a beat's state on click: normal → accent → mute → normal. */
export function cycleBeat(s: BeatState): BeatState {
  return s === 'normal' ? 'accent' : s === 'accent' ? 'mute' : 'normal';
}

/**
 * Change the size of group `i` (x/8 meters: 2 ↔ 3) keeping the numerator by
 * adjusting the neighbour; returns null if impossible.
 */
export function toggleGroupSize(g: number[], i: number): number[] | null {
  const next = [...g];
  const cur = next[i]!;
  const want = cur === 2 ? 3 : 2;
  const delta = want - cur;
  next[i] = want;
  // compensate on the following groups, then on the previous ones
  const order = [...next.keys()].filter((j) => j !== i);
  order.sort((a, b) => (a > i ? a - i : 100 + i - a) - (b > i ? b - i : 100 + i - b));
  for (const j of order) {
    const v = next[j]! - delta;
    if (v === 2 || v === 3) {
      next[j] = v;
      return next;
    }
  }
  return null;
}

/** Divisions of the grouping that sum to n using 2s and 3s, or null. */
export function isValidGrouping(g: number[], numerator: number, denominator: number): boolean {
  if (g.length === 0 || g.length > MAX_GROUPS) return false;
  if (g.reduce((a, b) => a + b, 0) !== numerator) return false;
  return denominator === 8 ? g.every((x) => x === 2 || x === 3) : g.every((x) => x === 1);
}

// ---------------------------------------------------------------- tap tempo

export const TAP_RESET_MS = 2000;
export const TAP_WINDOW = 4;

/** Tap tempo: average of the last 4 intervals; resets after 2 s without taps. */
export class TapTempo {
  private taps: number[] = [];

  tap(now: number): number | null {
    const last = this.taps[this.taps.length - 1];
    if (last !== undefined && now - last > TAP_RESET_MS) this.taps = [];
    this.taps.push(now);
    if (this.taps.length > TAP_WINDOW + 1) this.taps.shift();
    if (this.taps.length < 2) return null;
    const span = this.taps[this.taps.length - 1]! - this.taps[0]!;
    const bpm = (60_000 * (this.taps.length - 1)) / span;
    return Math.min(300, Math.max(30, Math.round(bpm)));
  }

  count(): number {
    return this.taps.length;
  }
}
