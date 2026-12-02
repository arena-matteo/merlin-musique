/**
 * VexFlow rendering for Staff.svelte: single or grand staff (brace), key and time
 * signatures, accidentals per bar, beams by beat/group and ties (C-50), highlight,
 * playhead and a live chord preview of `activeNotes` (CR-02/CR-03).
 */
import VF from 'vexflow/bravura';
import type { SpelledNote } from '../theory/notes';
import { chordSymbol, spellMidi } from '../theory/notes';
import {
  type Clef,
  type InstrumentWriting,
  type Meter,
  type StaffLayout,
  barAccidentals,
  barSixteenths,
  beamGroups,
  grandStaffClef,
  keySignature,
  noteFrom,
  splitForBeats,
  toWritten,
  vexDuration,
  vexKey,
  writableParts,
} from './staff';

/** A note or chord (sounding pitch; written pitch is derived from `writing`). */
export interface StaffNote {
  /** Spelled names with octave ("Eb4"); empty = rest */
  keys: string[];
  /** start in 16ths from the bar start */
  start: number;
  /** length in 16ths */
  dur: number;
  highlight?: boolean;
  /**
   * Triplet member: notes (and rests, `keys: []`) with the same `group` share one
   * "3" bracket. `start`/`dur` stay real time (an 8th triplet lasts 4/3 of a 16th);
   * `written` is the drawn value in 16ths (2 = 8th, 4 = quarter).
   */
  tuplet?: { group: number; written: number };
}

export interface Measure {
  notes: StaffNote[];
}

export interface StaffModel {
  layout: StaffLayout;
  /** "C", "Eb", "F#m" … */
  keySig: string;
  /** "4/4", "7/8" … */
  timeSig: string;
  grouping?: number[];
  measures: Measure[];
  writing?: InstrumentWriting;
  /** MIDI notes to preview as a chord after the last bar */
  activeNotes?: number[];
  /** lead-sheet chord symbols: bar, 16th inside the bar, symbol ("Dm7") */
  chords?: Array<{ bar: number; at: number; symbol: string }>;
  /** playhead position: bar index and 16th inside the bar */
  playhead?: { bar: number; at: number } | null;
  /** grand-staff split (MIDI), default C4 */
  splitMidi?: number;
  width: number;
  /** colours from the design system */
  colors: { text: string; accent: string; muted: string };
}

export interface StaveGeometry {
  clef: Clef;
  bar: number;
  x: number;
  width: number;
  /** y of the top line and px between lines */
  top: number;
  spacing: number;
  noteStartX: number;
  /** where each note of the bar was drawn: 16th inside the bar → x of the notehead centre */
  anchors?: Array<{ at: number; x: number }>;
}

export interface RenderResult {
  height: number;
  staves: StaveGeometry[];
}

const STAVE_GAP = 100;
const MARGIN = 10;

interface Part extends StaffNote {
  tieToNext?: boolean;
  rest?: boolean;
}

/** Notes of one staff in one bar, gaps filled with rests, split per C-50. */
function staffNotes(m: Measure, clef: Clef, model: StaffModel, meter: Meter): Part[] {
  const writing = model.writing ?? 'concert';
  const pick = (k: string) => {
    const n = toWritten(noteFrom(k), writing);
    return model.layout !== 'grand' || grandStaffClef(n, model.splitMidi) === clef;
  };
  // triplet rests are kept: they are part of their bracket
  const own = m.notes
    .map((n) => ({ ...n, keys: n.keys.filter(pick) }))
    .filter((n) => n.keys.length > 0 || n.tuplet)
    .map((n) => (n.keys.length === 0 ? { ...n, rest: true } : n))
    .sort((a, b) => a.start - b.start);
  const bar = barSixteenths(meter);
  const EPS = 1e-6; // triplet times are thirds of a 16th
  const filled: Part[] = [];
  let at = 0;
  for (const n of own) {
    if (n.start > at + EPS) filled.push({ keys: [], start: at, dur: n.start - at, rest: true });
    if (n.start < at - EPS) continue; // overlapping onsets on one staff: keep the first
    filled.push(n);
    at = n.start + n.dur;
  }
  if (at < bar - EPS) filled.push({ keys: [], start: at, dur: bar - at, rest: true });
  // split at beat 3 / group boundaries, then into writable durations (triplets are drawn as given)
  const out: Part[] = [];
  const plain = filled.filter((p) => !p.tuplet);
  const split = [...splitForBeats(plain, meter), ...filled.filter((p) => p.tuplet)].sort((a, b) => a.start - b.start);
  for (const p of split) {
    if (p.tuplet) {
      out.push(p);
      continue;
    }
    const parts = writableParts(p.dur);
    let s = p.start;
    parts.forEach((d, i) => {
      out.push({ ...p, start: s, dur: d, tieToNext: !p.rest && (i < parts.length - 1 || !!p.tieToNext) });
      s += d;
    });
  }
  return out;
}

function makeNote(p: Part, clef: Clef, model: StaffModel, acc: Array<string | null>): InstanceType<typeof VF.StaveNote> {
  const writing = model.writing ?? 'concert';
  const dur = vexDuration(p.tuplet?.written ?? p.dur) ?? 'q';
  const dotted = dur.endsWith('d');
  const base = dotted ? dur.slice(0, -1) : dur;
  // whole rests hang from the 4th line, other rests sit on the middle line
  const whole = p.dur === 16;
  const restKey = clef === 'treble' ? (whole ? 'd/5' : 'b/4') : whole ? 'f/3' : 'd/3';
  const keys = p.rest ? [restKey] : p.keys.map((k) => vexKey(toWritten(noteFrom(k), writing)));
  const note = new VF.StaveNote({ keys, duration: p.rest ? `${base}r` : base, clef, autoStem: true, dots: dotted ? 1 : 0 });
  if (dotted) VF.Dot.buildAndAttach([note], { all: true });
  acc.forEach((a, i) => {
    if (a) note.addModifier(new VF.Accidental(a), i);
  });
  const color = p.highlight ? model.colors.accent : model.colors.text;
  note.setStyle({ fillStyle: color, strokeStyle: color });
  return note;
}

interface BarData {
  index: number;
  rows: Array<{ clef: Clef; notes: InstanceType<typeof VF.StaveNote>[]; parts: Part[]; tuplets: InstanceType<typeof VF.Tuplet>[] }>;
  minWidth: number;
}

/**
 * Notes of every staff of a bar plus the width they need. Formatting shifts the
 * modifiers of a note, so the width is measured on a throwaway copy and the notes
 * that get drawn are formatted only once.
 */
function buildBar(b: number, model: StaffModel, meter: Meter, clefs: Clef[], previewBar: boolean): BarData {
  const probe = notesOfBar(b, model, meter, clefs, previewBar).map((r) => voiceOf(r.notes, meter));
  const f = new VF.Formatter();
  probe.forEach((v) => f.joinVoices([v]));
  const minWidth = f.preCalculateMinTotalWidth(probe);
  return { index: b, rows: notesOfBar(b, model, meter, clefs, previewBar), minWidth };
}

function notesOfBar(b: number, model: StaffModel, meter: Meter, clefs: Clef[], previewBar: boolean): BarData['rows'] {
  const key = keySignature(model.keySig);
  return clefs.map((clef) => {
    let parts: Part[];
    if (previewBar) {
      const keys = (model.activeNotes ?? [])
        .slice()
        .sort((p, q) => p - q)
        .map((m) => name(spellMidi(m, key.count < 0 ? 'flat' : 'sharp')));
      parts = staffNotes({ notes: [{ keys, start: 0, dur: barSixteenths(meter), highlight: true }] }, clef, model, meter);
    } else {
      parts = staffNotes(model.measures[b]!, clef, model, meter);
    }
    // accidentals per chord tone, against the key and earlier notes of the bar
    const written = parts.flatMap((p) => (p.rest ? [] : p.keys.map((k) => toWritten(noteFrom(k), model.writing ?? 'concert'))));
    const accs = barAccidentals(written, key);
    let k = 0;
    const notes = parts.map((p) => makeNote(p, clef, model, p.rest ? [] : p.keys.map(() => accs[k++] ?? null)));
    // "3" brackets: created before the voice so the notes' ticks become 2/3
    const groups = new Map<number, InstanceType<typeof VF.StaveNote>[]>();
    parts.forEach((p, j) => {
      if (p.tuplet) groups.set(p.tuplet.group, [...(groups.get(p.tuplet.group) ?? []), notes[j]!]);
    });
    const tuplets = [...groups.values()].map((g) => new VF.Tuplet(g, { numNotes: 3, notesOccupied: 2, bracketed: true, ratioed: false }));
    return { clef, notes, parts, tuplets };
  });
}

function voiceOf(notes: InstanceType<typeof VF.StaveNote>[], meter: Meter): InstanceType<typeof VF.Voice> {
  const v = new VF.Voice({ numBeats: meter.num, beatValue: meter.den });
  v.setMode(VF.Voice.Mode.SOFT);
  v.addTickables(notes);
  return v;
}

/** Width of clef + key signature (+ time signature on the first system). */
function headWidth(keyCount: number, withTime: boolean): number {
  return 38 + Math.abs(keyCount) * 10 + (withTime ? 28 : 0);
}

export function renderStaff(el: HTMLElement, model: StaffModel): RenderResult {
  el.innerHTML = '';
  const meter: Meter = { ...parseSig(model.timeSig), grouping: model.grouping };
  const clefs: Clef[] = model.layout === 'grand' ? ['treble', 'bass'] : [model.layout];
  const key = keySignature(model.keySig);
  const preview = (model.activeNotes ?? []).length > 0;
  const total = model.measures.length + (preview ? 1 : 0);
  const usable = Math.max(200, model.width - 2 * MARGIN);
  const bars = Array.from({ length: total }, (_, b) => buildBar(b, model, meter, clefs, preview && b === total - 1));
  // bar width = content + padding; bars wrap onto new systems when the line is full
  const need = (bar: BarData) => Math.max(120, bar.minWidth * 1.6 + 40);
  const systems: BarData[][] = [[]];
  let used = headWidth(key.count, true);
  for (const bar of bars) {
    const line = systems[systems.length - 1]!;
    if (line.length > 0 && used + need(bar) > usable) {
      systems.push([bar]);
      used = headWidth(key.count, false) + need(bar);
    } else {
      line.push(bar);
      used += need(bar);
    }
  }
  const chordRow = (model.chords ?? []).length > 0 ? 22 : 0;
  const systemHeight = clefs.length * STAVE_GAP + chordRow + 20;
  const height = MARGIN + systems.length * systemHeight;
  const renderer = new VF.Renderer(el as HTMLDivElement, VF.Renderer.Backends.SVG);
  renderer.resize(model.width, height);
  const ctx = renderer.getContext();
  ctx.setFillStyle(model.colors.text);
  ctx.setStrokeStyle(model.colors.text);
  const staves: StaveGeometry[] = [];
  systems.forEach((line, si) => {
    const firstSystem = si === 0;
    const head = headWidth(key.count, firstSystem);
    const needs = line.map(need);
    const sum = needs.reduce((a, b) => a + b, 0);
    // justify full systems; a short last system grows at most 2.2× its natural width
    const full = (usable - head) / sum;
    const stretch = si < systems.length - 1 ? full : Math.min(full, 2.2);
    const top = MARGIN + si * systemHeight + chordRow;
    let x = MARGIN;
    const firstStaves: Array<InstanceType<typeof VF.Stave>> = [];
    const lastStaves: Array<InstanceType<typeof VF.Stave>> = [];
    line.forEach((bar, bi) => {
      const w = needs[bi]! * stretch + (bi === 0 ? head : 0);
      const drawn = bar.rows.map((row, ci) => {
        const stave = new VF.Stave(x, top + ci * STAVE_GAP, w);
        if (bi === 0) {
          stave.addClef(row.clef).addKeySignature(model.keySig);
          if (firstSystem) stave.addTimeSignature(model.timeSig);
        }
        stave.setStyle({ fillStyle: model.colors.text, strokeStyle: model.colors.text });
        stave.setContext(ctx).draw();
        if (bi === 0) firstStaves.push(stave);
        if (bi === line.length - 1) lastStaves.push(stave);
        const geom: StaveGeometry = {
          clef: row.clef,
          bar: bar.index,
          x,
          width: w,
          top: stave.getYForLine(0),
          spacing: stave.getSpacingBetweenLines(),
          noteStartX: stave.getNoteStartX(),
        };
        staves.push(geom);
        return { stave, row, voice: voiceOf(row.notes, meter), geom };
      });
      drawn.forEach((d) => d.voice.setStave(d.stave));
      const voices = drawn.map((d) => d.voice);
      // one formatter per bar aligns the staves in time; each voice is joined on its
      // own (joining them together would treat them as voices of one staff and hide rests)
      const fmt = new VF.Formatter();
      voices.forEach((v) => fmt.joinVoices([v]));
      fmt.formatToStave(voices, drawn[0]!.stave, { context: ctx });
      for (const { stave, row, voice, geom } of drawn) {
        // a triplet quarter (written 4) is not beamed; thirds of a 16th get a hair of slack
        const beams = beamGroups(
          row.parts.map((p, j) => ({ ...p, j, dur: p.tuplet ? (p.tuplet.written >= 4 ? 4 : p.dur - 1e-6) : p.dur })),
          meter,
        ).map((g) => new VF.Beam(g.map((p) => row.notes[p.j]!)));
        voice.draw(ctx, stave);
        // the formatter does not space notes linearly: keep the real positions for the playhead
        geom.anchors = row.parts.map((p, j) => {
          const n = row.notes[j]!;
          return { at: p.start, x: (n.getNoteHeadBeginX() + n.getNoteHeadEndX()) / 2 };
        });
        beams.forEach((bm) => bm.setContext(ctx).draw());
        row.tuplets.forEach((t) => t.setContext(ctx).draw());
        row.parts.forEach((p, j) => {
          if (p.tieToNext && row.notes[j + 1] && !row.parts[j + 1]!.rest) {
            new VF.StaveTie({ firstNote: row.notes[j], lastNote: row.notes[j + 1], firstIndexes: [0], lastIndexes: [0] })
              .setContext(ctx)
              .draw();
          }
        });
      }
      x += w;
    });
    if (clefs.length === 2 && firstStaves.length === 2) {
      new VF.StaveConnector(firstStaves[0]!, firstStaves[1]!).setType('brace').setContext(ctx).draw();
      new VF.StaveConnector(firstStaves[0]!, firstStaves[1]!).setType('singleLeft').setContext(ctx).draw();
      new VF.StaveConnector(lastStaves[0]!, lastStaves[1]!).setType('singleRight').setContext(ctx).draw();
    }
  });
  drawChords(el, model, staves, meter);
  if (model.playhead) drawPlayhead(el, model, staves, meter);
  return { height, staves };
}

/**
 * x of a 16th position inside a bar: on a drawn note it is the note's own x;
 * between notes (and without notes) it is interpolated.
 */
export function xAt(g: StaveGeometry, at: number, meter: Meter): number {
  const end = { at: barSixteenths(meter), x: g.x + g.width - 10 };
  const pts = [...(g.anchors ?? [])].filter((a) => a.at < end.at).sort((a, b) => a.at - b.at);
  if (pts.length === 0 || pts[0]!.at > 0) pts.unshift({ at: 0, x: g.noteStartX });
  pts.push(end);
  for (let i = 0; i < pts.length - 1; i++) {
    const a = pts[i]!;
    const b = pts[i + 1]!;
    if (at >= a.at && at <= b.at) return b.at === a.at ? a.x : a.x + ((b.x - a.x) * (at - a.at)) / (b.at - a.at);
  }
  return at < 0 ? pts[0]!.x : end.x;
}

function drawChords(el: HTMLElement, model: StaffModel, staves: StaveGeometry[], meter: Meter): void {
  const svg = el.querySelector('svg');
  if (!svg) return;
  for (const c of model.chords ?? []) {
    const g = staves.find((s) => s.bar === c.bar);
    if (!g) continue;
    const t = document.createElementNS('http://www.w3.org/2000/svg', 'text');
    t.setAttribute('x', String(xAt(g, c.at, meter)));
    t.setAttribute('y', String(g.top - 26));
    t.setAttribute('fill', model.colors.text);
    t.setAttribute('stroke', 'none');
    t.setAttribute('style', 'font-weight: 600; font-size: 14px');
    t.setAttribute('class', 'chord-symbol');
    t.textContent = chordSymbol(c.symbol);
    svg.appendChild(t);
  }
}

function parseSig(sig: string): { num: number; den: number } {
  const [num, den] = sig.split('/').map(Number);
  return { num: num || 4, den: den || 4 };
}

function name(n: SpelledNote): string {
  const acc = n.accidental > 0 ? '#'.repeat(n.accidental) : 'b'.repeat(-n.accidental);
  return `${n.letter}${acc}${n.octave}`;
}

/** Where the playhead goes: x of the position and the vertical span of the bar's staves (SVG px). */
export function playheadBox(
  staves: StaveGeometry[],
  ph: { bar: number; at: number },
  meter: Meter,
): { x: number; top: number; height: number } | null {
  const s = staves.filter((g) => g.bar === ph.bar);
  if (s.length === 0) return null;
  const top = s[0]!.top - 10;
  const bottom = s[s.length - 1]!.top + 4 * s[s.length - 1]!.spacing + 10;
  return { x: xAt(s[0]!, ph.at, meter), top, height: bottom - top };
}

function drawPlayhead(el: HTMLElement, model: StaffModel, staves: StaveGeometry[], meter: Meter): void {
  const box = playheadBox(staves, model.playhead!, meter);
  const svg = el.querySelector('svg');
  if (!box || !svg) return;
  const line = document.createElementNS('http://www.w3.org/2000/svg', 'rect');
  line.setAttribute('x', String(box.x - 1));
  line.setAttribute('y', String(box.top));
  line.setAttribute('width', '2');
  line.setAttribute('height', String(box.height));
  line.setAttribute('fill', model.colors.accent);
  line.setAttribute('class', 'playhead');
  svg.appendChild(line);
}

/** Which staff a click at (x, y) in SVG coordinates falls on. */
export function staveAt(staves: StaveGeometry[], x: number, y: number): StaveGeometry | null {
  let best: StaveGeometry | null = null;
  let bestD = Infinity;
  for (const s of staves) {
    if (x < s.x || x > s.x + s.width) continue;
    const mid = s.top + 2 * s.spacing;
    const d = Math.abs(y - mid);
    if (d < bestD && d < 6 * s.spacing) {
      bestD = d;
      best = s;
    }
  }
  return best;
}
