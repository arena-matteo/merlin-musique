/**
 * How to say the time for a rhythm item (docs/research/10-counting-aloud.md).
 * Everything is derived from the item: the finest subdivision that has a note,
 * the meter's groups, the feel and the exercise kind. Nothing that is the answer
 * is read: "find the one" counts from the learner's own taps, "identify meter"
 * counts pulses from where the learner marks the one, "identify feel" never reads
 * the feel.
 */
import type { Item } from '../exercises/types';
import type { CountingStyle } from '../app.svelte';

/** syllables per pulse: beat only, 2, 3 (triplet) or 4 */
export type Sub = 1 | 2 | 3 | 4;

export type TipKind = 'read_and_tap' | 'listen_and_repeat' | 'groove_dictation' | 'hold_time' | 'find_the_one' | 'identify_feel' | 'identify_meter';

export const COUNTING_STYLES: readonly CountingStyle[] = ['numbers', 'takadimi', 'konnakol', 'wordsIt', 'wordsEn'];

export interface Pulse {
  /** what to say on this pulse, one entry per subdivision ("1", "e", "&", "a") */
  tokens: string[];
  /** first pulse of a group (odd and compound meters) */
  groupStart: boolean;
}

export interface CountingTip {
  kind: TipKind;
  style: CountingStyle;
  sub: Sub | null;
  /** one bar per distinct bar of the phrase (changing meters show the cycle) */
  bars: Pulse[][] | null;
  /** meter groups when they are not all equal ("2+2+3") */
  groups: number[] | null;
  /** swing8 / shuffle → triplet count with a silent middle; swing16 → long-short 16ths */
  swing: 'eighths' | 'sixteenths' | null;
  changing: boolean;
  /**
   * How the lit syllable moves:
   * - playback: with the phrase (count-in included)
   * - taps: from the learner's last tap, taken as "1" (find the one)
   * - counter: pulses counted from where the learner marks the one (identify meter)
   */
  mode: 'playback' | 'taps' | 'counter';
}

const TIP_KINDS: readonly TipKind[] = [
  'read_and_tap',
  'listen_and_repeat',
  'groove_dictation',
  'hold_time',
  'find_the_one',
  'identify_feel',
  'identify_meter',
];

/** after the beat number: the same names as the feedback slots ("2 e", "3 &", "4 a") */
const NUMBER_TAIL: Record<Sub, string[]> = {
  1: [],
  2: ['&'],
  3: ['trip', 'let'],
  4: ['e', '&', 'a'],
};
/** one beat, by subdivision [S125] */
const TAKADIMI: Record<Sub, string[]> = {
  1: ['ta'],
  2: ['ta', 'di'],
  3: ['ta', 'ki', 'da'],
  4: ['ta', 'ka', 'di', 'mi'],
};
/** a group of n [S127] */
const KONNAKOL: Record<number, string[]> = {
  1: ['ta'],
  2: ['ta', 'ka'],
  3: ['ta', 'ki', 'ta'],
  4: ['ta', 'ka', 'di', 'mi'],
  5: ['ta', 'di', 'ki', 'na', 'tom'],
};
/** words whose syllables match the subdivision [S129, S130] */
const WORDS: Record<'wordsIt' | 'wordsEn', Record<Sub, string[]>> = {
  wordsIt: {
    1: ['pan'],
    2: ['pét', 'to'],
    3: ['dón', 'do', 'la'],
    4: ['gió', 'ca', 'me', 'lo'],
  },
  wordsEn: {
    1: ['pear'],
    2: ['ap', 'ple'],
    3: ['pine', 'ap', 'ple'],
    4: ['wa', 'ter', 'mel', 'on'],
  },
};

const konnakolGroup = (n: number) => KONNAKOL[n] ?? Array.from({ length: n }, (_, i) => (i === 0 ? 'ta' : 'ka'));
const silent = (t: string) => `(${t})`;

const onsetSlots = (cell: string) => [...cell].flatMap((c, i) => (c === 'x' || c === '>' ? [i] : []));

/** finest subdivision with a note: a cell has 4 slots per quarter, 3 per triplet beat, 2 per x/8 pulse */
export function subdivisionOf(cellSlots: string[]): Sub {
  let has2 = false;
  let has3 = false;
  let has4 = false;
  for (const cell of cellSlots) {
    const on = onsetSlots(cell);
    if (cell.length === 3) has3 ||= on.some((i) => i !== 0);
    else if (cell.length === 4) {
      has4 ||= on.some((i) => i % 2 === 1);
      has2 ||= on.includes(2);
    } else if (cell.length === 2) has2 ||= on.includes(1);
  }
  return has4 ? 4 : has3 ? 3 : has2 ? 2 : 1;
}

/** groups of a meter id: "7-8-223" → [2,2,3], "6-8" → [3,3], "5-4" → [3,2], "4-4" → [4] */
export function groupsOfMeter(meter: string | undefined, pulses: number): number[] {
  const m = /^(\d+)-(\d+)(?:-(\d+))?$/.exec(meter ?? '');
  if (m?.[3]) return [...m[3]].map(Number);
  if (m && m[2] === '8' && pulses % 3 === 0 && pulses > 3) return Array.from({ length: pulses / 3 }, () => 3);
  if (meter === '5-4') return [3, 2];
  return [pulses];
}

/**
 * One bar of pulses in a counting style. `swing`: a swung 8th pair, said as a
 * triplet whose middle syllable stays silent.
 */
export function barOf(style: CountingStyle, pulses: number, groups: number[], sub: Sub, swing = false): Pulse[] {
  const groupOf: Array<{ size: number; at: number }> = [];
  for (const g of groups) for (let k = 0; k < g; k++) groupOf.push({ size: g, at: k });
  const uneven = groups.length > 1;
  return Array.from({ length: pulses }, (_, i) => {
    const g = groupOf[i] ?? { size: pulses, at: i };
    let tokens: string[];
    switch (style) {
      case 'takadimi':
        tokens = [...TAKADIMI[sub]];
        break;
      case 'konnakol':
        // beats only: the group (or the bar) is one konnakol word; else one word per beat
        tokens = sub === 1 ? [konnakolGroup(g.size)[g.at] ?? 'ta'] : [...konnakolGroup(sub)];
        break;
      case 'wordsIt':
      case 'wordsEn':
        tokens = [...WORDS[style][sub]];
        break;
      default:
        tokens = [String(i + 1), ...NUMBER_TAIL[sub]];
    }
    if (swing && tokens.length === 3) tokens[1] = silent(tokens[1]!);
    return { tokens, groupStart: uneven && g.at === 0 };
  });
}

/**
 * One x/8 bar where each group of 8ths is a beat (owner addendum g): the syllables of
 * each 8th, so that "&" is always an 8th and "e"/"a" always 16ths.
 * Numbers: a group of 2 is "N &", of 3 "N & N+1", the next group goes on counting;
 * 16ths add "e" after a number and "a" after "&" (3+2 → "1 e & a 2 e | 3 e & a").
 * Takadimi: a group of 2 or 3 is one beat ("ta di", "ta ki da"; 16ths "ta ka di mi",
 * "ta va ki di da ma") [S125]. Konnakol: the group word ("ta ki ta"); 16ths "ta ka di mi"
 * per two 8ths, "ta ka" for one [S127]. Words: "pét-to", "dón-do-la"; 16ths "gió-ca-me-lo"
 * per two 8ths, "pét-to" for one [S130].
 */
export function eighthsBar(style: CountingStyle, pulses: number, groups: number[], sixteenths: boolean): Pulse[] {
  const gs = groups.length > 0 && groups.reduce((a, b) => a + b, 0) === pulses ? groups : [pulses];
  const out: Pulse[] = [];
  let k = 1;
  for (const g of gs) {
    groupSyllables(style, g, sixteenths, k).forEach((tokens, i) => out.push({ tokens, groupStart: gs.length > 1 && i === 0 }));
    k += Math.ceil(g / 2);
  }
  return out;
}

/** a group of n 8ths as beats of 2 and 3 (5 → 2+3, 4 → 2+2) */
const beatUnits = (n: number): number[] => (n <= 3 ? [n] : n === 5 ? [2, 3] : [2, ...beatUnits(n - 2)]);

/** syllables per 8th of one group of n 8ths, first number k */
function groupSyllables(style: CountingStyle, n: number, sixteenths: boolean, k: number): string[][] {
  const each = (f: (i: number) => string[]) => Array.from({ length: n }, (_, i) => f(i));
  // 16ths in pairs of 8ths: the four syllables of a beat in 16ths, the last odd 8th gets two
  const pairs = (four: string[], two: string[]) => each((i) => (i === n - 1 && i % 2 === 0 ? two : i % 2 === 0 ? four.slice(0, 2) : four.slice(2)));
  const units = (by: Record<number, string[]>) => beatUnits(n).flatMap((u) => (by[u] ?? by[1]!).map((t) => [t]));
  switch (style) {
    case 'takadimi':
      return sixteenths
        ? beatUnits(n).flatMap((u) => (u === 3 ? [['ta', 'va'], ['ki', 'di'], ['da', 'ma']] : u === 2 ? [['ta', 'ka'], ['di', 'mi']] : [['ta', 'ka']]))
        : units({ 1: ['ta'], 2: ['ta', 'di'], 3: ['ta', 'ki', 'da'] });
    case 'konnakol':
      return sixteenths ? pairs(['ta', 'ka', 'di', 'mi'], ['ta', 'ka']) : konnakolGroup(n).map((t) => [t]);
    case 'wordsIt':
      return sixteenths ? pairs(WORDS.wordsIt[4], WORDS.wordsIt[2]) : units({ 1: WORDS.wordsIt[1], 2: WORDS.wordsIt[2], 3: WORDS.wordsIt[3] });
    case 'wordsEn':
      return sixteenths ? pairs(WORDS.wordsEn[4], WORDS.wordsEn[2]) : units({ 1: WORDS.wordsEn[1], 2: WORDS.wordsEn[2], 3: WORDS.wordsEn[3] });
    default:
      return each((i) => {
        const num = String(k + Math.floor(i / 2));
        if (i % 2 === 1) return sixteenths ? ['&', 'a'] : ['&'];
        return sixteenths ? [num, 'e'] : [num];
      });
  }
}

/** x/8 meter from the item ("5/8", "7-8-223") */
const isEighthsMeter = (item: Item): boolean => {
  const sig = item.material.extra?.['meterSignature'];
  if (typeof sig === 'string') return sig.endsWith('/8') && !sig.includes('|');
  return /^\d+-8(?:-\d+)?$/.test(item.material.meter ?? '');
};

const nums = (v: unknown): number[] => (Array.isArray(v) ? v.filter((x): x is number => typeof x === 'number') : []);

/** pulses of a bar from a meter id: "7-8-223" → 7, "5-4" → 5, "4-4" → 4 */
export function pulsesOfMeter(meter: string | undefined): number {
  const n = Number(/^(\d+)-/.exec(meter ?? '')?.[1]);
  return Number.isFinite(n) && n > 0 ? n : 4;
}

const optionIds = (item: Item) => (item.question.type === 'choice' ? item.question.options.map((o) => o.id) : []);

export function countingTip(item: Item, style: CountingStyle = 'numbers'): CountingTip | null {
  const kind = TIP_KINDS.find((k) => k === item.kind);
  if (!kind) return null;
  const base = { kind, style, groups: null, swing: null, changing: false } as const;

  // the meter is the answer: a pulse counter that starts where the learner hears the one
  if (kind === 'identify_meter') return { ...base, sub: 1, bars: null, mode: 'counter' };

  // the feel is the answer: one 4/4 bar said in triplets (straight vs swing/shuffle),
  // in 16ths for swung-16th grooves, in beats for laid-back / pushed
  if (kind === 'identify_feel') {
    const opts = optionIds(item);
    const sub: Sub = (item.material.groove ?? '').includes('16')
      ? 4
      : opts.some((o) => o === 'laidback' || o === 'pushed') && !opts.includes('swing')
        ? 1
        : 3;
    return { ...base, sub, bars: [barOf(style, 4, [4], sub)], mode: 'playback' };
  }

  // the meter is given (the groove's); where the one is, is the answer: count from the learner's taps
  if (kind === 'find_the_one') {
    const n = pulsesOfMeter(item.material.meter);
    const groups = groupsOfMeter(item.material.meter, n);
    return { ...base, sub: 1, bars: [barOf(style, n, groups, 1)], groups: groups.length > 1 ? groups : null, mode: 'taps' };
  }

  const extra = item.material.extra ?? {};
  const feel = item.material.feel ?? 'straight';
  const barPulses = nums(extra['barPulses']);
  const changing = (item.material.meter ?? '').includes('+');

  let sub: Sub;
  if (kind === 'groove_dictation') {
    const per = item.question.type === 'slots' ? item.question.stepsPerBeat : 4;
    sub = per === 3 ? 3 : per === 2 ? 2 : per === 1 ? 1 : 4;
  } else if (kind === 'hold_time') sub = 1;
  else sub = subdivisionOf(Array.isArray(extra['cellSlots']) ? (extra['cellSlots'] as string[]) : []);

  const swing8 = feel === 'swing8' || feel === 'swing' || feel === 'shuffle';
  const swing = swing8 ? 'eighths' : feel === 'swing16' ? 'sixteenths' : null;
  // a swung pair is said as a triplet with a silent middle
  const swungPair = swing === 'eighths' && sub === 2;
  const countSub: Sub = swungPair ? 3 : sub;

  // distinct bars: one bar, or one cycle of a changing meter
  const first = barPulses[0] ?? (nums(extra['meterGrouping']).reduce((a, b) => a + b, 0) || 4);
  const cycle = changing ? Math.max(1, nums(extra['meterGrouping']).length || 2) : 1;
  const shapes = changing && barPulses.length > 0 ? barPulses.slice(0, cycle) : [first];
  const meterGroups = changing ? null : nums(extra['meterGrouping']);
  const groups = meterGroups && meterGroups.length > 1 ? meterGroups : groupsOfMeter(item.material.meter, shapes[0]!);
  // x/8 (owner addendum g): each group is a beat, so a split 8th reads as 16ths
  const eighths = !changing && (countSub === 1 || countSub === 2) && isEighthsMeter(item);
  const bars = shapes.map((p) => (eighths ? eighthsBar(style, p, groups, countSub === 2) : barOf(style, p, changing ? [p] : groups, countSub, swungPair)));
  const uneven = !changing && groups.length > 1;

  return {
    kind,
    style,
    sub: countSub,
    bars,
    groups: uneven ? groups : null,
    swing,
    changing,
    mode: 'playback',
  };
}

/** bar shapes in play order for `n` bars of a tip (the count-along phrase) */
export function shapesFor(tip: CountingTip, n: number): number[] {
  const shapes = tip.bars?.map((b) => b.length) ?? [4];
  return Array.from({ length: Math.max(1, n) }, (_, i) => shapes[i % shapes.length]!);
}

/**
 * Where we are in the count line, from the phrase position in beats (fractional,
 * count-in included): bar shape, pulse and the fraction of the pulse gone by.
 * The count-in counts like the first bar.
 */
export function followPos(pos: number, leadBeats: number, barPulses: number[], shapes: number): { bar: number; pulse: number; frac: number } | null {
  if (pos < 0) return null;
  const p0 = barPulses[0] ?? 4;
  const beat = Math.floor(pos);
  const frac = pos - beat;
  let left = beat - leadBeats;
  if (left < 0) return { bar: 0, pulse: ((left % p0) + p0) % p0, frac };
  for (let b = 0; b < barPulses.length; b++) {
    if (left < barPulses[b]!) return { bar: b % Math.max(1, shapes), pulse: left, frac };
    left -= barPulses[b]!;
  }
  return null;
}

/**
 * Count from the learner's "1" (a tap or a mark, in phrase beats): pulse in the
 * bar, fraction of the pulse, pulses since the one. A pulse lights 0.1 beat early
 * so the eye leads the voice.
 */
export function fromOne(pos: number, one: number | null, pulses: number): { pulse: number; frac: number; count: number } | null {
  if (one === null || pos < 0 || pos < one - 0.1) return null;
  const since = pos - one + 0.1;
  const count = Math.floor(since);
  return { pulse: ((count % pulses) + pulses) % pulses, frac: since - count, count };
}

/** the syllable to say now: index into a pulse's tokens */
export const tokenAt = (frac: number, tokens: number) => Math.min(tokens - 1, Math.max(0, Math.floor(frac * tokens)));

/**
 * The syllables of the counting style for texts that name them (owner request
 * 2026-12-01): a triplet "1 trip let" is "ta ki da" in Takadimi, "ta ki ta" in
 * Konnakol… Keys are the i18n placeholders of the counting texts.
 */
export function countWords(style: CountingStyle): Record<string, string> {
  const beat = (sub: Sub) => barOf(style, 1, [1], sub)[0]!.tokens;
  const t2 = beat(2);
  const t3 = beat(3);
  const t4 = beat(4);
  // groups of 2 and 3 pulses said as one word (odd meters)
  const group = (n: 2 | 3) => (style === 'numbers' ? Array.from({ length: n }, (_, i) => i + 1) : style === 'konnakol' ? konnakolGroup(n) : beat(n)).join('-');
  return {
    trip3: t3.join(' '),
    swing3: `${t3[0]} (${t3[1]}) ${t3[2]}`,
    t3a: t3[0]!,
    t3b: t3[1]!,
    t3c: t3[2]!,
    and2: t2[1]!,
    s16: t4.join(' '),
    s16a: t4[0]!,
    s16b: t4[1]!,
    s16c: t4[2]!,
    s16d: t4[3]!,
    g2: group(2),
    g3: group(3),
  };
}

/** count lines written in numbers in the content ("1 trip let", «1 e & a») → the chosen style */
const NUMBER_LINES: Array<[string, string]> = [
  ['1 (trip) let', 'swing3'],
  ['1 trip let', 'trip3'],
  ['1 e & a', 's16'],
];

export function restyleCounts(text: string, style: CountingStyle): string {
  if (style === 'numbers') return text;
  const w = countWords(style);
  let out = text;
  for (const [line, key] of NUMBER_LINES) {
    for (const [open, close] of [
      ['"', '"'],
      ['«', '»'],
      ['“', '”'],
    ]) {
      out = out.split(`${open}${line}${close}`).join(`${open}${w[key]}${close}`);
    }
  }
  return out;
}
