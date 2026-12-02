/**
 * Rhythm taps (Phase 3 S7): every tap lives on the core clock (`clock_now`, ms).
 * MIDI note-ons are already timestamped there by Rust; keyboard and pointer taps
 * carry the webview's `event.timeStamp` (performance.now() base) and are moved to
 * the core clock with an offset measured by round trips. Pure helpers, tested in
 * `taps.test.ts`.
 */

export type TapSource = 'key' | 'pointer' | 'midi' | 'mic';

export interface Tap {
  /** core clock, ms */
  t: number;
  source: TapSource;
  /** MIDI velocity (pads, keys) */
  velocity?: number;
  /** microphone hits: peak level in the band (dBFS) */
  db?: number;
}

/**
 * Note-ons closer than this are one tap: chords on a keyboard (spread up to ~40 ms),
 * flams and double triggers on drum pads. The fastest figures of the lessons
 * (16th-note triplets at 140 BPM) are still > 70 ms apart.
 */
export const MERGE_MS = 35;

/** Merge near-simultaneous taps into the first one. */
export function mergeTaps(taps: readonly Tap[], windowMs = MERGE_MS): { taps: Tap[]; merged: number } {
  const sorted = [...taps].sort((a, b) => a.t - b.t);
  const out: Tap[] = [];
  let merged = 0;
  for (const tap of sorted) {
    const last = out[out.length - 1];
    if (last && tap.t - last.t < windowMs) {
      merged += 1;
      continue;
    }
    out.push(tap);
  }
  return { taps: out, merged };
}

/** One `clock_now` round trip: webview time before, core time, webview time after. */
export interface ClockSample {
  before: number;
  core: number;
  after: number;
}

/** core − webview offset (ms) from the round trip with the shortest delay. */
export function clockOffset(samples: readonly ClockSample[]): number {
  if (samples.length === 0) throw new Error('no clock samples');
  const best = samples.reduce((a, b) => (b.after - b.before < a.after - a.before ? b : a));
  return best.core - (best.before + best.after) / 2;
}

/** Which calibrated latency the core applies: MIDI, microphone or keyboard/mouse (majority). */
export function answerSource(taps: readonly Tap[]): 'midi' | 'mic' | 'tap' {
  const midi = taps.filter((t) => t.source === 'midi').length;
  const mic = taps.filter((t) => t.source === 'mic').length;
  if (midi * 2 > taps.length) return 'midi';
  if (mic * 2 > taps.length) return 'mic';
  return 'tap';
}

/** Tap times in ms from beat 1 of the material (count-in excluded). */
export function answerTimes(taps: readonly Tap[], beat1: number): number[] {
  return taps.map((t) => Math.round((t.t - beat1) * 10) / 10);
}

export type Grade = 'perfect' | 'good' | 'ok' | 'miss';

/** Grade of one onset from its offset (null = missed) and the windows [perfect, good, ok]. */
export function grade(offset: number | null, windows: readonly [number, number, number]): Grade {
  if (offset === null) return 'miss';
  const a = Math.abs(offset);
  if (a <= windows[0]) return 'perfect';
  if (a <= windows[1]) return 'good';
  if (a <= windows[2]) return 'ok';
  return 'miss';
}

/** Direction of an offset: early (−), late (+) or on the beat (inside the perfect window). */
export function direction(offset: number | null, perfectMs: number): 'early' | 'late' | 'on' | 'miss' {
  if (offset === null) return 'miss';
  if (Math.abs(offset) <= perfectMs) return 'on';
  return offset < 0 ? 'early' : 'late';
}

/** "+12 ms", "−8 ms", "0 ms" (typographic minus). */
export function formatOffset(ms: number): string {
  const r = Math.round(ms);
  if (r === 0) return '0 ms';
  return `${r > 0 ? '+' : '−'}${Math.abs(r)} ms`;
}

/** Click times on the core clock of a calibration phrase. */
export function clickTimes(beat1: number, beatMs: number, clicks: number): number[] {
  return Array.from({ length: clicks }, (_, k) => beat1 + k * beatMs);
}
