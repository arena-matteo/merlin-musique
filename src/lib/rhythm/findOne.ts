/**
 * Find the one: listening bars, fading help and live feedback (owner addendum
 * 2026-11-30e, choices A + C + E). Pure helpers, tested in `findOne.test.ts`.
 *
 * The item tells where the ones are (`firstOne` beats from the playback start,
 * `listenOnes` ones before the scored part). Help levels per meter:
 * 3 = clicks on every beat + the count follows the real "1" in all listening bars,
 * 2 = a click on each listening "1" + the count follows the real "1" up to the first one,
 * 1 = one click on the first "1", 0 = no help.
 */
import type { FindOneHelp } from '../app.svelte';
import type { Item } from '../exercises/types';

export const MAX_HELP = 3;
/** passed (or failed) items in a row that move the help one level */
export const STREAK = 2;

export interface FindOneInfo {
  /** beats from the playback start to the first "1" */
  firstOne: number;
  /** ones in the listening bars (not scored) */
  listenOnes: number;
  /** pulses per bar */
  pulses: number;
}

export function findOneInfo(item: Item): FindOneInfo | null {
  if (item.kind !== 'find_the_one') return null;
  const x = item.material.extra ?? {};
  const firstOne = x['firstOne'];
  if (typeof firstOne !== 'number') return null;
  const listenOnes = typeof x['listenOnes'] === 'number' ? x['listenOnes'] : 0;
  const n = Number(/^(\d+)-/.exec(item.material.meter ?? '')?.[1]);
  return { firstOne, listenOnes, pulses: Number.isFinite(n) && n > 0 ? n : 4 };
}

/** the saved help of a meter; a new meter starts with the most help */
export function helpOf(all: Record<string, FindOneHelp> | undefined, meter: string | undefined): FindOneHelp {
  const h = meter ? all?.[meter] : undefined;
  return h ? { level: Math.max(0, Math.min(MAX_HELP, h.level)), streak: h.streak } : { level: MAX_HELP, streak: 0 };
}

/** STREAK passed items in a row → one level less help; STREAK failed in a row → one level more */
export function nextHelp(h: FindOneHelp, passed: boolean): FindOneHelp {
  const streak = passed ? Math.max(0, h.streak) + 1 : Math.min(0, h.streak) - 1;
  if (streak >= STREAK) return { level: Math.max(0, h.level - 1), streak: 0 };
  if (streak <= -STREAK) return { level: Math.min(MAX_HELP, h.level + 1), streak: 0 };
  return { level: h.level, streak };
}

/** beat where the scored part starts (the first scored "1") */
export const scoredFrom = (f: FindOneInfo) => f.firstOne + f.listenOnes * f.pulses;

/** the real "1" is shown on the count line at this phrase position (beats) */
export function realCountShown(level: number, pos: number, f: FindOneInfo): boolean {
  if (pos < 0 || f.listenOnes === 0) return false;
  // up to the last listening one, with a beat to see where it lands
  if (level >= 3) return pos < f.firstOne + (f.listenOnes - 1) * f.pulses + 1;
  if (level === 2) return pos < f.firstOne + 1;
  return false;
}

/** pulse of the bar (0 = the one) at a phrase position; lit 0.1 beat early like the count line */
export function realPulse(pos: number, f: FindOneInfo): { pulse: number; frac: number } {
  const since = pos - f.firstOne + 0.1;
  const count = Math.floor(since);
  return { pulse: ((count % f.pulses) + f.pulses) % f.pulses, frac: since - count };
}

export interface TapVerdict {
  /** beat of the bar the tap is closest to, 1-based (1 = the one) */
  beat: number;
  /** beats from that beat forward to the next one (0 on the one) */
  toOne: number;
  /** ms from the nearest beat (latency removed): < 0 early, > 0 late */
  offsetMs: number;
  /** in the listening bars: practice, not scored */
  practice: boolean;
}

/** where a tap fell: `tapBeat` in phrase beats, `latencyBeats` the calibrated latency */
export function tapVerdict(tapBeat: number, f: FindOneInfo, beatMs: number, latencyBeats = 0): TapVerdict {
  const t = tapBeat - latencyBeats;
  const nearest = Math.round(t - f.firstOne);
  const beat = ((nearest % f.pulses) + f.pulses) % f.pulses;
  return {
    beat: beat + 1,
    toOne: beat === 0 ? 0 : f.pulses - beat,
    offsetMs: Math.round((t - f.firstOne - nearest) * beatMs),
    practice: t < scoredFrom(f) - 0.5,
  };
}
