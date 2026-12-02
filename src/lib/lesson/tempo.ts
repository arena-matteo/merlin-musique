/**
 * Lesson tempo across items (owner addendum k, 2026-12-02). The toolbar BPM of an item counts its
 * pulse: a quarter, or an 8th in x/8 meters (7/8, 5/8). The tempo the learner picks
 * is kept in quarter notes, so slowing a 5/4 riff also slows the next 5/8 riff by
 * the same amount instead of halving its speed.
 */
import type { Material } from '../exercises/types';

/** x/8 meters ("7-8-223", "5-8-32"): the pulse is an 8th. */
export function eighthPulse(m: Material): boolean {
  return /^\d+-8(-\d+)?$/.test(m.meter ?? '');
}

/** Item BPM → quarter-note BPM. */
export function quarterBpm(m: Material, bpm: number): number {
  return eighthPulse(m) ? bpm / 2 : bpm;
}

/** Quarter-note BPM → the item's own BPM (its pulse). */
export function pulseBpm(m: Material, quarter: number): number {
  return Math.round(eighthPulse(m) ? quarter * 2 : quarter);
}
