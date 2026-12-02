/**
 * Rhythm input/output for the lesson player (Phase 3 S7): plays an item's phrase,
 * knows when beat 1 sounds on the core clock, and records taps from the computer
 * keyboard, the pointer (tap pad), MIDI (keys, drum pads) and the microphone (S7b:
 * hits detected in Rust, already on the core clock). Logged per SPEC §9.
 */
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { track } from '../log';
import * as api from '../exercises/api';
import type { PhraseInfo, PhraseOptions, UiMidiEvent } from '../exercises/types';
import type { MicRhythmProfile } from '../app.svelte';

type MicEvent =
  | { type: 'hit'; tMs: number; db: number }
  | { type: 'band'; db: number; thresholdDb: number; floorDb: number }
  | { type: 'opened'; device: string; sampleRate: number }
  | { type: 'closed' }
  | { type: 'error'; code: string; detail: string }
  | { type: string };
import { clockOffset, mergeTaps, type ClockSample, type Tap, type TapSource } from './taps';

type PhraseEvent =
  | { type: 'phrase_started'; id: number; dueMs: number; startMonoMs: number }
  | { type: 'phrase_ended'; id: number; completed: boolean };

export interface Playing {
  info: PhraseInfo;
  /** core clock ms of the phrase's first sample */
  start: number;
  /** core clock ms of beat 1 of the material (after the count-in) */
  beat1: number;
  /** resolves when the phrase is over (or stopped) */
  ended: Promise<boolean>;
  /** bars of a count-along (clicks only, no count-in), 0 otherwise */
  countBars: number;
}

/** Keys that never count as taps. */
const NOT_TAPS = new Set(['Escape', 'Tab', 'Enter', 'Shift', 'Control', 'Alt', 'Meta', 'CapsLock']);

class RhythmIO {
  /** core − webview clock offset (ms) */
  offset = 0;
  armed = $state(false);
  taps = $state<Tap[]>([]);
  /** increments on every tap (visual flash) */
  flash = $state(0);
  lastSource = $state<TapSource | null>(null);
  /** phrase position: beat index from the phrase start (count-in included), -1 = idle */
  beat = $state(-1);
  /** fractional beats from the phrase start (every frame while playing), -1 = idle */
  pos = $state(-1);
  /** raw: compared by identity when the phrase ends */
  playing = $state.raw<Playing | null>(null);
  midiPorts = $state<string[]>([]);
  midiPort = $state<string | null>(null);
  midiError = $state<string | null>(null);
  /** MIDI notes held now */
  midiActive = $state<number[]>([]);
  /** microphone hits (S7b): the profile in use while listening, null = off */
  mic = $state<MicRhythmProfile | null>(null);
  micDevice = $state<string | null>(null);
  micError = $state<string | null>(null);
  /** band meter: level now, level that makes a hit, noise floor (dBFS) */
  micBand = $state<{ db: number; thresholdDb: number; floorDb: number } | null>(null);
  /** last hit heard (shown even when not recording) */
  micHit = $state<{ t: number; db: number; n: number } | null>(null);

  /** screens that use keys as taps (exercise, calibration): Space never starts the metronome there */
  private keyScreens = 0;
  private started = new Map<number, number>();
  private waiters = new Map<number, (start: number) => void>();
  private enders = new Map<number, (completed: boolean) => void>();
  private unlisten: UnlistenFn[] = [];
  private raf = 0;
  private ready: Promise<void> | null = null;

  init(): Promise<void> {
    this.ready ??= this.setup();
    return this.ready;
  }

  private async setup(): Promise<void> {
    window.addEventListener('keydown', this.onKey, { capture: true });
    try {
      this.unlisten.push(await listen<PhraseEvent>('audio', (e) => this.onAudio(e.payload)));
      this.unlisten.push(await listen<UiMidiEvent>('midi', (e) => this.onMidi(e.payload)));
      this.unlisten.push(await listen<MicEvent>('tuner', (e) => this.onMic(e.payload)));
    } catch (e) {
      track('rhythm.listen_error', { error: String(e) }, 'error');
    }
    await this.refreshMidi();
  }

  dispose(): void {
    window.removeEventListener('keydown', this.onKey, { capture: true });
    for (const u of this.unlisten) u();
    this.unlisten = [];
    cancelAnimationFrame(this.raf);
    this.ready = null;
  }

  // ---- clock ----------------------------------------------------------------------------

  async syncClock(): Promise<void> {
    const samples: ClockSample[] = [];
    for (let i = 0; i < 5; i++) {
      const before = performance.now();
      const core = await api.clockNow();
      samples.push({ before, core, after: performance.now() });
    }
    this.offset = clockOffset(samples);
  }

  now(): number {
    return performance.now() + this.offset;
  }

  // ---- playback ---------------------------------------------------------------------------

  private onAudio(e: PhraseEvent): void {
    if (e.type === 'phrase_started') {
      const w = this.waiters.get(e.id);
      if (w) {
        this.waiters.delete(e.id);
        w(e.startMonoMs);
      } else {
        this.started.set(e.id, e.startMonoMs);
      }
    } else if (e.type === 'phrase_ended') {
      this.enders.get(e.id)?.(e.completed);
      this.enders.delete(e.id);
    }
  }

  private startOf(id: number, timeoutMs: number): Promise<number> {
    const known = this.started.get(id);
    if (known !== undefined) {
      this.started.delete(id);
      return Promise.resolve(known);
    }
    return new Promise((resolve, reject) => {
      const t = setTimeout(() => {
        this.waiters.delete(id);
        reject(new Error('phrase did not start'));
      }, timeoutMs);
      this.waiters.set(id, (s) => {
        clearTimeout(t);
        resolve(s);
      });
    });
  }

  /** Play an item (or the calibration clicks) and wait until its start time is known. */
  async play(what: { itemId: string; options?: PhraseOptions } | { calibration: { bpm: number; clicks: number } }): Promise<Playing> {
    await this.init();
    await this.stop();
    this.cancelled = null;
    await this.syncClock();
    const info = 'itemId' in what ? await api.playPhrase(what.itemId, what.options) : await api.calibrationPlay(what.calibration.bpm, what.calibration.clicks);
    const ended = new Promise<boolean>((resolve) => {
      this.enders.set(info.id, resolve);
      // safety net if the end event is lost
      setTimeout(() => resolve(false), info.lengthMs + 3000);
    });
    const start = await this.startOf(info.id, 3000);
    const countBars = 'itemId' in what ? (what.options?.countBars ?? 0) : 0;
    const p: Playing = { info, start, beat1: start + info.leadInMs, ended, countBars };
    this.playing = p;
    track('rhythm.play', {
      ...('itemId' in what ? { itemId: what.itemId, rhythm: what.options?.rhythm ?? false, countBars } : { calibration: true }),
      phraseId: info.id,
      leadInMs: Math.round(info.leadInMs),
      lengthMs: Math.round(info.lengthMs),
      clockOffsetMs: Math.round(this.offset),
    });
    void ended.then(() => {
      if (this.playing === p) {
        this.playing = null;
        this.beat = -1;
        this.pos = -1;
      }
    });
    this.tick();
    return p;
  }

  /** why the current take was stopped on purpose (it must not be scored), null = not cancelled */
  cancelled: string | null = null;

  /** Stop what is playing and mark the take as not to be scored (e.g. the tempo changed). */
  async cancelTake(reason: string): Promise<void> {
    if (this.playing) this.cancelled = reason;
    await this.stop();
  }

  async stop(): Promise<void> {
    if (!this.playing) return;
    this.playing = null;
    this.beat = -1;
    this.pos = -1;
    try {
      await api.stopPhrase();
    } catch (e) {
      track('rhythm.stop_error', { error: JSON.stringify(e) }, 'warn');
    }
  }

  private tick = (): void => {
    cancelAnimationFrame(this.raf);
    const p = this.playing;
    if (!p) return;
    const pos = (this.now() - p.start) / p.info.beatMs;
    this.pos = pos < 0 ? -1 : pos;
    const b = Math.floor(pos);
    this.beat = b < 0 ? -1 : b;
    this.raf = requestAnimationFrame(this.tick);
  };

  // ---- taps -------------------------------------------------------------------------------

  /** Start recording taps (clears the previous ones). */
  arm(): void {
    this.taps = [];
    this.armed = true;
  }

  /** Stop recording; near-simultaneous taps are merged (chords, flams, double triggers). */
  disarm(): { taps: Tap[]; merged: number; raw: number } {
    this.armed = false;
    const raw = this.taps.length;
    return { ...mergeTaps(this.taps), raw };
  }

  private add(tap: Tap): void {
    if (!this.armed) return;
    this.taps.push(tap);
    this.flash += 1;
    this.lastSource = tap.source;
  }

  /** Pointer tap on the pad (`event.timeStamp`, webview clock). */
  tapPointer(timeStamp: number): void {
    this.add({ t: timeStamp + this.offset, source: 'pointer' });
  }

  /** A tap screen is open; returns the release function (use in onMount). */
  holdKeys(): () => void {
    this.keyScreens += 1;
    return () => {
      this.keyScreens = Math.max(0, this.keyScreens - 1);
    };
  }

  private onKey = (e: KeyboardEvent): void => {
    if (!this.armed) {
      // between takes, Space on a tap screen must not toggle the global transport
      const t = e.target as HTMLElement | null;
      const control = t && (t.tagName === 'BUTTON' || t.tagName === 'INPUT' || t.tagName === 'SELECT' || t.isContentEditable);
      if (this.keyScreens > 0 && e.key === ' ' && !control) {
        e.preventDefault();
        e.stopPropagation();
      }
      return;
    }
    if (e.repeat || NOT_TAPS.has(e.key) || e.ctrlKey || e.metaKey || e.altKey) return;
    // while recording, keys are taps: no transport toggle, no shortcuts
    e.preventDefault();
    e.stopPropagation();
    this.add({ t: e.timeStamp + this.offset, source: 'key' });
  };

  // ---- microphone (S7b) -----------------------------------------------------------------

  private onMic(e: MicEvent): void {
    if (!this.mic) return;
    if (e.type === 'hit' && 'tMs' in e) {
      this.micHit = { t: e.tMs, db: e.db, n: (this.micHit?.n ?? 0) + 1 };
      this.add({ t: e.tMs, source: 'mic', db: e.db });
    } else if (e.type === 'band' && 'thresholdDb' in e) {
      this.micBand = { db: e.db, thresholdDb: e.thresholdDb, floorDb: e.floorDb };
    } else if (e.type === 'opened' && 'device' in e) {
      this.micDevice = e.device;
    } else if (e.type === 'error' && 'detail' in e) {
      this.micError = e.detail;
    }
  }

  /** Listen for hits on the selected input (rhythm view, calibration). */
  async openMic(via: string): Promise<boolean> {
    await this.init();
    try {
      this.mic = await api.micRhythmOpen();
      this.micError = null;
      track('mic.listen', { via, preset: this.mic.preset, minDb: this.mic.minDb, lowHz: this.mic.lowHz, highHz: this.mic.highHz });
      return true;
    } catch (e) {
      this.mic = null;
      this.micError = typeof e === 'object' && e && 'detail' in e ? String((e as { detail: unknown }).detail) : String(e);
      track('mic.listen_error', { via, error: this.micError }, 'warn');
      return false;
    }
  }

  async closeMic(via: string): Promise<void> {
    if (!this.mic) return;
    this.mic = null;
    this.micBand = null;
    this.micHit = null;
    track('mic.stop', { via });
    try {
      await api.micRhythmClose();
    } catch (e) {
      track('mic.stop_error', { error: String(e) }, 'warn');
    }
  }

  /** The profile changed in the settings: the core applies it; keep the copy in sync. */
  setMicProfile(p: MicRhythmProfile): void {
    if (this.mic) this.mic = p;
  }

  // ---- MIDI -------------------------------------------------------------------------------

  private onMidi(e: UiMidiEvent): void {
    if (e.kind === 'event') {
      this.midiActive = e.active;
      if (e.event.type === 'note_on') this.add({ t: e.event.tMs, source: 'midi', velocity: e.event.velocity });
    } else if (e.kind === 'opened') {
      this.midiPort = e.port;
      this.midiError = null;
    } else if (e.kind === 'closed') {
      this.midiPort = null;
      this.midiActive = [];
    } else if (e.kind === 'error') {
      this.midiError = e.detail;
    }
  }

  async refreshMidi(): Promise<void> {
    try {
      this.midiPorts = await api.midiList();
      this.midiError = null;
    } catch (e) {
      this.midiPorts = [];
      this.midiError = typeof e === 'object' && e && 'detail' in e ? String((e as { detail: unknown }).detail) : String(e);
    }
  }

  async selectMidi(port: string | null, via: string): Promise<void> {
    track('midi.select', { port, via });
    try {
      if (port === null) {
        await api.midiClose();
        this.midiPort = null;
      } else {
        this.midiPort = await api.midiOpen(port);
      }
      this.midiError = null;
    } catch (e) {
      this.midiError = typeof e === 'object' && e && 'detail' in e ? String((e as { detail: unknown }).detail) : String(e);
      track('midi.select_error', { port, error: this.midiError }, 'warn');
    }
  }
}

export const rhythmIO = new RhythmIO();
