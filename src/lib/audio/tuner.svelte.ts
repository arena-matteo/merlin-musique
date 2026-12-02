/**
 * Tuner store: starts/stops microphone analysis in Rust, turns pitch events
 * into readings for the chosen mode and logs what matters (D-16).
 */
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { app } from '../app.svelte';
import { track } from '../log';
import { transport } from './transport.svelte';
import type { AudioErrorInfo } from './metronome.svelte';
import {
  IN_TUNE_CENTS,
  Stability,
  chromatic,
  findTuning,
  perString,
  stringTargets,
  tuningsFor,
  type Reading,
  type Tuning,
} from './tuner';

type TunerEvent =
  | { type: 'opened'; device: string; sampleRate: number; format: string }
  | { type: 'rate_fallback'; device: string; requested: number; sampleRate: number }
  | { type: 'pitch'; freq: number; clarity: number; level: number }
  | { type: 'level'; level: number }
  | { type: 'no_signal' }
  // rhythm with the microphone (S7b): handled by rhythmIO
  | { type: 'hit'; tMs: number; db: number }
  | { type: 'band'; db: number; thresholdDb: number; floorDb: number }
  | { type: 'closed' }
  | { type: 'error'; code: AudioErrorInfo['code']; detail: string };

export type TunerMode = 'chromatic' | 'string';

/** Readings in the green zone this long count as "in tune" for the log. */
const STABLE_STREAK = 10;

class TunerStore {
  running = $state(false);
  mode = $state<TunerMode>('string');
  /** null = auto-detect the string */
  selectedString = $state<number | null>(null);
  freq = $state<number | null>(null);
  clarity = $state(0);
  level = $state(0);
  streak = $state(0);
  noSignal = $state(false);
  error = $state<AudioErrorInfo | null>(null);
  input = $state<{ device: string; sampleRate: number; format: string } | null>(null);
  /** Chosen rate refused by the device (CR-01 rule 4): shown until the next start. */
  rateFallback = $state<{ device: string; requested: number; sampleRate: number } | null>(null);
  toneFreq = $state<number | null>(null);

  private stability = new Stability();
  private unlisten: UnlistenFn | null = null;
  private loggedInTune = '';
  private toneTimer: ReturnType<typeof setTimeout> | null = null;

  tuning = $derived<Tuning>(
    findTuning(app.settings.instrument.tuningId) ??
      tuningsFor(app.settings.instrument.type, app.settings.instrument.strings)[0]!,
  );
  targets = $derived(stringTargets(this.tuning, app.settings.a4Hz));

  reading = $derived<Reading | null>(
    this.freq === null
      ? null
      : this.mode === 'chromatic'
        ? chromatic(this.freq, app.settings.a4Hz, app.settings.noteNaming)
        : perString(this.freq, this.targets, this.selectedString, app.settings.noteNaming),
  );

  async start(via: string): Promise<void> {
    if (this.running) return;
    if (!this.unlisten) this.unlisten = await listen<TunerEvent>('tuner', (e) => this.onEvent(e.payload));
    track('tuner.start_request', { via, mode: this.mode, tuning: this.tuning.id });
    this.noSignal = false;
    this.rateFallback = null;
    try {
      await invoke('tuner_start');
      this.running = true;
      this.error = null;
    } catch (e) {
      const info = (e as AudioErrorInfo)?.code ? (e as AudioErrorInfo) : { code: 'backend' as const, detail: String(e) };
      this.error = info;
      track('tuner.error', { code: info.code, detail: info.detail }, 'error');
    }
  }

  async stop(via: string): Promise<void> {
    if (this.running) track('tuner.stop_request', { via });
    this.running = false;
    this.freq = null;
    this.level = 0;
    transport.inputLevel = 0;
    await invoke('tuner_stop').catch(() => {});
    await this.stopTone('tuner_stop');
  }

  private onEvent(e: TunerEvent): void {
    switch (e.type) {
      case 'opened':
        this.input = { device: e.device, sampleRate: e.sampleRate, format: e.format };
        break;
      case 'rate_fallback':
        this.rateFallback = { device: e.device, requested: e.requested, sampleRate: e.sampleRate };
        track('tuner.rate_fallback_shown', { device: e.device, requested: e.requested, sampleRate: e.sampleRate }, 'warn');
        break;
      case 'pitch': {
        this.freq = e.freq;
        this.clarity = e.clarity;
        this.level = e.level;
        transport.inputLevel = e.level;
        this.noSignal = false;
        const r = this.reading;
        if (r) {
          this.streak = this.stability.push(Math.round(r.cents), r.midi);
          const key = `${r.name}:${r.stringIndex ?? '-'}`;
          if (Math.abs(r.cents) <= IN_TUNE_CENTS && this.streak >= STABLE_STREAK && this.loggedInTune !== key) {
            this.loggedInTune = key;
            track('tuner.in_tune', { note: r.name, string: r.stringIndex, cents: Math.round(r.cents * 10) / 10, freq: e.freq });
          }
        }
        break;
      }
      case 'level':
        this.level = e.level;
        transport.inputLevel = e.level;
        this.freq = null;
        this.stability.reset();
        this.streak = 0;
        break;
      case 'no_signal':
        this.noSignal = true;
        track('tuner.no_signal_shown', {}, 'warn');
        break;
      case 'closed':
        this.running = false;
        this.freq = null;
        break;
      case 'error':
        this.error = { code: e.code, detail: e.detail };
        this.running = false;
        track('tuner.error', { code: e.code, detail: e.detail }, 'error');
        break;
    }
  }

  setMode(m: TunerMode): void {
    this.mode = m;
    this.stability.reset();
    this.loggedInTune = '';
  }

  selectString(i: number | null, via: string): void {
    track('tuner.string_select', { from: this.selectedString, to: i, via });
    this.selectedString = i;
    this.stability.reset();
  }

  /** Reference tone for a string; `seconds` = null holds until stopped. */
  async playTone(freq: number, seconds: number | null, label: string): Promise<void> {
    track('tuner.reference_tone', { note: label, freq: Math.round(freq * 100) / 100, seconds });
    try {
      await invoke('tuner_reference_tone', { freq, seconds });
      this.toneFreq = freq;
      if (this.toneTimer) clearTimeout(this.toneTimer);
      if (seconds !== null) this.toneTimer = setTimeout(() => (this.toneFreq = null), seconds * 1000);
    } catch (e) {
      const info = (e as AudioErrorInfo)?.code ? (e as AudioErrorInfo) : { code: 'backend' as const, detail: String(e) };
      this.error = info;
      track('tuner.error', { action: 'tone', code: info.code, detail: info.detail }, 'error');
    }
  }

  async stopTone(via: string): Promise<void> {
    if (this.toneFreq === null) return;
    track('tuner.reference_tone_stop', { via });
    this.toneFreq = null;
    await invoke('tuner_stop_tone').catch(() => {});
  }
}

export const tuner = new TunerStore();
