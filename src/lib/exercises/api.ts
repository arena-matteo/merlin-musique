/** Calls into the Rust exercise runtime; every call is logged (D-16). */
import { invoke } from "@tauri-apps/api/core";
import { track } from "../log";
import type { MicRhythmProfile } from "../app.svelte";
import type {
  Calibration,
  Item,
  LessonProgress,
  LessonView,
  Localized,
  ModuleOutline,
  PhraseInfo,
  PhraseOptions,
  Score,
  UserAnswer,
} from "./types";

export async function moduleOutline(module: string): Promise<ModuleOutline> {
  return invoke<ModuleOutline>("module_outline", { module });
}

export async function feedbackMessages(): Promise<Record<string, Localized>> {
  return invoke<Record<string, Localized>>("feedback_messages");
}

export async function loadLesson(
  lessonId: string,
  via: string,
): Promise<LessonView> {
  track("lesson.open_request", { lessonId, via });
  return invoke<LessonView>("lesson_load", { lessonId });
}

/** `variant` > 0: another item for the same step (guided practice); `help` 0–3 (addendum l). */
export async function nextItem(
  lesson: LessonView,
  exerciseId: string,
  index: number,
  opts: { variant?: number; help?: number } = {},
): Promise<Item> {
  return invoke<Item>("item_next", {
    lessonId: lesson.id,
    exerciseId,
    index,
    salt: lesson.salt,
    variant: opts.variant ?? 0,
    help: opts.help ?? 0,
  });
}

/** Play options of an item from its own root: candidates, or the contrast after a mistake. */
export async function itemListen(itemId: string, options: string[], why: 'candidates' | 'contrast'): Promise<PhraseInfo> {
  return invoke<PhraseInfo>("item_listen", { itemId, options, why });
}

/** Play and score an item at another tempo (toolbar BPM during a lesson); returns the updated item. */
export async function itemTempo(itemId: string, bpm: number): Promise<Item> {
  return invoke<Item>("item_tempo", { itemId, bpm });
}

export async function answerItem(
  item: Item,
  answer: UserAnswer,
  elapsedMs: number,
  help = 0,
): Promise<Score> {
  const score = await invoke<Score>("item_answer", {
    itemId: item.id,
    answer,
    elapsedMs: Math.round(elapsedMs),
    help,
  });
  track("exercise.answer_shown", {
    itemId: item.id,
    kind: item.kind,
    correct: score.correct,
    accuracy: score.accuracy,
    elapsedMs: Math.round(elapsedMs),
  });
  return score;
}

export async function completeLesson(
  lessonId: string,
  accuracy: number,
  passed: boolean,
): Promise<LessonProgress> {
  return invoke<LessonProgress>("lesson_complete", {
    lessonId,
    accuracy,
    passed,
  });
}

export async function playPhrase(
  itemId: string,
  options: PhraseOptions = {},
): Promise<PhraseInfo> {
  return invoke<PhraseInfo>("phrase_play", { itemId, options });
}

export async function stopPhrase(): Promise<void> {
  await invoke("phrase_stop");
}

export async function calibrationPlay(
  bpm: number,
  clicks: number,
): Promise<PhraseInfo> {
  return invoke<PhraseInfo>("calibration_play", { bpm, clicks });
}

export async function latencyCalibrate(
  source: "midi" | "mic" | "tap",
  clicksMs: number[],
  tapsMs: number[],
): Promise<Calibration> {
  return invoke<Calibration>("latency_calibrate", { source, clicksMs, tapsMs });
}

export async function clockNow(): Promise<number> {
  return invoke<number>("clock_now");
}

export async function midiList(): Promise<string[]> {
  return invoke<string[]>("midi_list");
}

export async function midiOpen(port: string | null): Promise<string> {
  return invoke<string>("midi_open", { port });
}

export async function midiClose(): Promise<void> {
  await invoke("midi_close");
}

// ---- microphone hits (S7b) -------------------------------------------------------------

export interface MicMeasurement {
  bandsHz: number[];
  noiseDb: number[];
  hitsDb: number[][];
  hitPeaksDb: number[];
}

export interface MicSuggestion {
  lowHz: number;
  highHz: number;
  minDb: number;
  marginDb: number;
  /** false: the hits barely stand out of the room noise, the suggestion must not be applied */
  usable: boolean;
}

export async function micRhythmOpen(): Promise<MicRhythmProfile> {
  return invoke<MicRhythmProfile>("mic_rhythm_open");
}

export async function micRhythmClose(): Promise<void> {
  await invoke("mic_rhythm_close");
}

/** `noiseDb`: the room noise per band, so hits are found band by band above it. */
export async function micMeasure(
  kind: "noise" | "hits",
  ms: number,
  noiseDb?: number[],
): Promise<MicMeasurement> {
  return invoke<MicMeasurement>("mic_measure", {
    kind,
    ms,
    noiseDb: noiseDb ?? null,
  });
}

export async function micSuggest(
  noiseDb: number[],
  hitsDb: number[][],
): Promise<MicSuggestion> {
  return invoke<MicSuggestion>("mic_suggest", { noiseDb, hitsDb });
}

// ---- ear (S9) -------------------------------------------------------------------------------

export interface RangePreset {
  lowMidi: number;
  highMidi: number;
}

/** Track the notes sung or played into the microphone (`range`: voice | guitar | bass | keys). */
export async function answerInputOpen(range: string): Promise<RangePreset> {
  return invoke<RangePreset>('answer_input_open', { range });
}

export async function answerInputClose(): Promise<void> {
  await invoke('answer_input_close');
}

/** Skip a singing item (D-06): neither right nor wrong. */
export async function skipItem(itemId: string, reason: string): Promise<void> {
  await invoke('item_skip', { itemId, reason });
}
