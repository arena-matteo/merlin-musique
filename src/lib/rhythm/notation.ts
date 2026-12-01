/**
 * Rhythm items → staff measures (Phase 3 S7). A cell is one pulse ("x.x." = two
 * eighths on a quarter pulse); each attack lasts until the next attack in the same
 * cell or the cell's end. Anticipations tied into the next beat ("tiedBeats")
 * lengthen the note before them inside the bar. Rhythms are written on one pitch
 * (B4, the middle line).
 *
 * Triplet cells (3 slots on a quarter pulse) are written as 8th triplets under a
 * "3" bracket, rests included; a cell with only its first slot is a plain quarter.
 * Changing meters (one time signature per staff) use the beat grid (`rhythmGrid`).
 */
import type { Material } from '../exercises/types';
import type { Measure, StaffNote } from '../notation/render';

export const RHYTHM_PITCH = 'B4';

export interface RhythmStaff {
  timeSig: string;
  grouping?: number[];
  measures: Measure[];
}

function extra<T>(m: Material, key: string): T | undefined {
  return m.extra?.[key] as T | undefined;
}

/** Sixteenths in one pulse of a time signature ("7/8" → 2, "4/4" → 4). */
export function pulseSixteenths(sig: string): number {
  const den = Number(sig.split('/')[1]);
  return den === 8 ? 2 : den === 2 ? 8 : 4;
}

export function rhythmStaff(m: Material): RhythmStaff | null {
  const sig = extra<string>(m, 'meterSignature');
  const cells = extra<string[]>(m, 'cellSlots');
  const pulses = extra<number[]>(m, 'barPulses');
  if (!sig || sig.includes('|') || !cells?.length || !pulses?.length) return null;
  const p16 = pulseSixteenths(sig);
  const triplet = (c: string) => c.length === 3 && p16 === 4;
  if (cells.some((c) => c.length === 0 || (p16 % c.length !== 0 && !triplet(c)))) return null;
  const tied = new Set(extra<number[]>(m, 'tiedBeats') ?? []);
  const grouping = extra<number[]>(m, 'meterGrouping');
  const measures: Measure[] = [];
  let beat = 0;
  let group = 0;
  for (const n of pulses) {
    const notes: StaffNote[] = [];
    for (let b = 0; b < n; b++, beat++) {
      const slots = cells[beat] ?? '';
      if (triplet(slots) && [...slots].some((c, i) => i > 0 && (c === 'x' || c === '>'))) {
        notes.push(...tripletBeat(slots, b * p16, group++));
        continue;
      }
      const step = p16 / slots.length;
      const attacks = [...slots].map((c, i) => (c === 'x' || c === '>' ? i : -1)).filter((i) => i >= 0);
      attacks.forEach((slot, k) => {
        const next = attacks[k + 1] ?? slots.length;
        const start = b * p16 + slot * step;
        const dur = (next - slot) * step;
        const prev = notes[notes.length - 1];
        // tied anticipation: the beat's first attack extends the note ending on it
        if (k === 0 && slot === 0 && tied.has(beat) && prev && prev.start + prev.dur === start) {
          prev.dur += dur;
          return;
        }
        notes.push({ keys: [RHYTHM_PITCH], start, dur });
      });
    }
    measures.push({ notes });
  }
  return { timeSig: sig, grouping: grouping && grouping.length > 1 ? grouping : undefined, measures };
}

/**
 * One quarter beat of 8th triplets: each run (a rest before the first attack, then
 * each attack to the next) is drawn as 8ths × its length (1 → 8th, 2 → quarter).
 */
function tripletBeat(slots: string, at: number, group: number): StaffNote[] {
  const third = 4 / 3;
  const attacks = [...slots].map((c, i) => (c === 'x' || c === '>' ? i : -1)).filter((i) => i >= 0);
  const out: StaffNote[] = [];
  const first = attacks[0] ?? 3;
  if (first > 0) out.push({ keys: [], start: at, dur: first * third, tuplet: { group, written: first * 2 } });
  attacks.forEach((slot, k) => {
    const len = (attacks[k + 1] ?? 3) - slot;
    out.push({ keys: [RHYTHM_PITCH], start: at + slot * third, dur: len * third, tuplet: { group, written: len * 2 } });
  });
  return out;
}

/** Beat grid: per bar, per pulse, the attack fractions (0…1) — works for every cell. */
export function rhythmGrid(m: Material): number[][][] {
  const onsets = extra<number[]>(m, 'onsetsBeats') ?? [];
  const pulses = extra<number[]>(m, 'barPulses') ?? Array<number>(m.bars ?? 1).fill(4);
  const bars: number[][][] = [];
  let at = 0;
  for (const n of pulses) {
    const bar: number[][] = Array.from({ length: n }, () => []);
    for (const o of onsets) {
      if (o >= at - 1e-9 && o < at + n - 1e-9) {
        const beat = Math.floor(o - at + 1e-9);
        bar[beat]!.push(Math.round((o - at - beat) * 1000) / 1000);
      }
    }
    bars.push(bar);
    at += n;
  }
  return bars;
}

/**
 * Played position (beats) → written position (beats) for the staff playhead.
 * Swung 8ths/16ths are written straight but played long-short: the second note of a
 * pair is written halfway but sounds at the swing ratio (2/3 for a triplet swing), so
 * the playhead reaches it when it sounds.
 */
export function writtenBeats(pos: number, feel: string | undefined, swingPct: number | undefined): number {
  const unit = feel === 'swing8' || feel === 'swing' || feel === 'shuffle' ? 1 : feel === 'swing16' ? 0.5 : 0;
  if (unit === 0 || pos < 0 || swingPct === undefined || swingPct <= 50) return pos;
  const r = Math.min(0.8, swingPct / 100);
  const k = Math.floor(pos / unit);
  const f = pos / unit - k;
  const w = f < r ? (0.5 * f) / r : 0.5 + (0.5 * (f - r)) / (1 - r);
  return (k + w) * unit;
}
