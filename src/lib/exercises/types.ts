/**
 * Exercise runtime types (Phase 3 S2), mirroring `src-tauri/src/exercises`.
 * Items never carry their answer key: it stays in Rust until `item_answer`.
 */
export type Localized = Partial<Record<'it' | 'en', string>>;

export interface Pass {
  minAccuracy: number;
  timingWindow?: 'perfect' | 'good' | 'ok';
  maxMeanOffsetMs?: number;
  maxSdMs?: number;
  maxCents?: number;
  holdSeconds?: number;
}

export interface ExerciseView {
  id: string;
  kind: string;
  prompt: Localized;
  body?: Localized;
  explanation?: Localized;
  items: number;
  pass?: Pass;
  feedback: string[];
  /** guided practice group (addendum l): same kind, options and modes share one help level */
  helpGroup?: string;
}

export interface LessonView {
  id: string;
  module: string;
  unit: string;
  level: string;
  title: Localized;
  goal: Localized;
  minutes: number;
  checkpoint: boolean;
  exercises: ExerciseView[];
  /** Hex salt of this attempt; pass it back to `item_next`. */
  salt: string;
}

export interface Opt {
  id: string;
  label?: Localized;
  /** Language-neutral label (note names, symbols, numbers). */
  text?: string;
}

export interface PitchTarget {
  name: string;
  midi: number;
  freq: number;
  string?: number;
}

export type Question =
  | { type: 'info' }
  | { type: 'choice'; options: Opt[] }
  | { type: 'notes'; count: number; input: string; rhythmGiven: boolean }
  | { type: 'slots'; steps: number; stepsPerBeat: number; bars: number }
  | { type: 'taps'; target: string; expected: number }
  | { type: 'number'; min: number; max: number; unit: string }
  | { type: 'pitch'; targets: PitchTarget[]; maxCents: number; holdSeconds: number }
  | { type: 'position'; instrument: string; maxFret: number }
  | { type: 'compose'; brief: string; checks: string[] };

export interface NoteEvent {
  start: number;
  dur: number;
  midi: number;
  /** Spelled English name with octave ("Eb3"); format with the user's note naming. */
  name: string;
  voice: string;
}

export interface ChordEvent {
  start: number;
  dur: number;
  numeral?: string;
  symbol: string;
  root: string;
  quality: string;
  tones: string[];
  voicing: string[];
  voicingMidi: number[];
  /** slash bass ("G" in F/G) */
  bass?: string;
}

export interface Material {
  bpm?: number;
  meter?: string;
  feel?: string;
  swing?: number;
  groove?: string;
  bars?: number;
  countInBars?: number;
  key?: string;
  scale?: string;
  notes?: NoteEvent[];
  chords?: ChordEvent[];
  rhythm?: string[];
  extra?: Record<string, unknown>;
}

export interface Item {
  id: string;
  lessonId: string;
  exerciseId: string;
  index: number;
  seed: number;
  kind: string;
  skill: string | null;
  question: Question;
  material: Material;
}

export type UserAnswer =
  | { type: 'choice'; id: string }
  | { type: 'notes'; notes: string[] }
  | { type: 'slots'; slots: number[] }
  /** ms from beat 1 of the material; the core removes the calibrated latency of `source` */
  | { type: 'taps'; timesMs: number[]; source?: 'midi' | 'mic' | 'tap' }
  | { type: 'number'; value: number }
  | { type: 'pitch'; freqs: number[]; heldSeconds: number }
  | { type: 'position'; midi: number | null; string: number | null; fret: number | null }
  | { type: 'done' }
  /** notes played on screen, on MIDI, sung or played into the microphone (S8/S9): one
   *  slot per answer token (a note or a chord); `tokens[i]` = typed instead */
  | { type: 'played'; source: AnswerSource; slots: PlayedNote[][]; tokens?: (string | null)[] };

export type AnswerSource = 'screen' | 'midi' | 'voice' | 'instrument';

export interface PlayedNote {
  midi: number;
  startMs: number;
  durMs: number;
}

export interface Feedback {
  code: string;
  params: Record<string, unknown>;
}

export interface Score {
  correct: boolean;
  accuracy: number;
  /** The answer key, revealed after answering. */
  expected: { type: string } & Record<string, unknown>;
  feedback: Feedback[];
  details: Record<string, unknown>;
  /** practice answer (help 2–3): feedback only, it does not count */
  practice?: boolean;
}

/** Text in the user's language, falling back to Italian, then any language. */
export function localized(text: Localized | undefined, lang: 'it' | 'en'): string {
  if (!text) return '';
  return text[lang] ?? text.it ?? Object.values(text)[0] ?? '';
}

/** Label of a choice option. */
export function optionLabel(o: Opt, lang: 'it' | 'en'): string {
  return o.label ? localized(o.label, lang) : (o.text ?? o.id);
}

// ---- lesson outline, playback, MIDI (Phase 3 S7) ------------------------------------------

export interface LessonEntry {
  id: string;
  title: Localized;
  goal: Localized;
  minutes: number;
  checkpoint: boolean;
  exercises: number;
  bestAccuracy: number | null;
  passed: boolean;
  attempts: number;
}

export interface UnitEntry {
  id: string;
  title: Localized;
  description: Localized;
  lessons: LessonEntry[];
}

export interface LevelEntry {
  id: string;
  title: Localized;
  description: Localized;
  units: UnitEntry[];
}

export interface ModuleOutline {
  id: string;
  title: Localized;
  description: Localized;
  levels: LevelEntry[];
}

export interface LessonProgress {
  bestAccuracy: number;
  passed: boolean;
  attempts: number;
  lastAt: string | null;
}

export interface PhraseOptions {
  slow?: number;
  dry?: boolean;
  arpeggiate?: boolean;
  referenceRoot?: boolean;
  loops?: number;
  /** play the item's rhythm on a woodblock */
  rhythm?: boolean;
  /** count-along: only clicks for this many bars of the item's meter */
  countBars?: number;
  /** find the one: help clicks in the listening bars, 3 (most) … 0 (none) */
  hint?: number;
}

export interface PhraseInfo {
  id: number;
  beatMs: number;
  /** count-in (and reference root) before beat 1 */
  leadInMs: number;
  lengthMs: number;
}

export interface Calibration {
  latencyMs: number;
  spreadMs: number;
  matched: number;
}

export type MidiEvent =
  | { type: 'note_on'; note: number; velocity: number; channel: number; tMs: number }
  | { type: 'note_off'; note: number; velocity: number; channel: number; tMs: number }
  | { type: 'sustain'; on: boolean; channel: number; tMs: number }
  | { type: 'control_change'; controller: number; value: number; channel: number; tMs: number };

export type UiMidiEvent =
  | { kind: 'event'; event: MidiEvent; active: number[] }
  | { kind: 'opened'; port: string }
  | { kind: 'closed' }
  | { kind: 'error'; detail: string };

/** Fill `{placeholders}` of a feedback message. */
export function fillMessage(text: string, params: Record<string, unknown>): string {
  return text.replace(/\{(\w+)\}/g, (m, k: string) => (k in params ? String(params[k]) : m));
}
