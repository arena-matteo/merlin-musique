/**
 * Metronome / groove machine store: owns the parameters, drives the Rust
 * engine through the global transport, and turns engine events into the
 * visual pulse. Every change is logged (D-16).
 */
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { track } from '../log';
import { transport } from './transport.svelte';
import {
  TapTempo,
  defaultParams,
  grouping,
  meterLabel,
  withGrouping,
  withMeter,
  type MetronomePreset,
  type SeqParams,
} from './metronome';

export type AudioErrorCode =
  | 'no_output_device'
  | 'no_input_device'
  | 'device_not_available'
  | 'device_busy'
  | 'permission_denied'
  | 'unsupported_config'
  | 'backend';

export interface AudioErrorInfo {
  code: AudioErrorCode;
  detail: string;
}

type AudioEvent =
  | { type: 'beat'; bar: number; beat: number; beats: number; accent: boolean; muted: boolean; dueMs: number }
  | { type: 'tempo'; bpm: number; trainer: boolean }
  | { type: 'state'; playing: boolean }
  | { type: 'output_opened'; device: string; sampleRate: number; channels: number; bufferFrames: number | null }
  | { type: 'error'; code: AudioErrorCode; detail: string };

function isAudioError(e: unknown): e is AudioErrorInfo {
  return typeof e === 'object' && e !== null && 'code' in e && 'detail' in e;
}

class MetronomeStore {
  params = $state<SeqParams>(defaultParams());
  /** Beat currently lit (-1 = none), with bar and muted flag for the pulse. */
  pulse = $state({ beat: -1, bar: 0, accent: false, muted: false, seq: 0 });
  error = $state<AudioErrorInfo | null>(null);
  output = $state<{ device: string; sampleRate: number } | null>(null);
  presets = $state<MetronomePreset[]>([]);
  private tapper = new TapTempo();
  private started = false;
  private pushTimer: ReturnType<typeof setTimeout> | null = null;

  /** Install the transport backend and the engine event listener (once). */
  async init(): Promise<void> {
    if (this.started) return;
    this.started = true;
    transport.backend = {
      play: () => this.start(),
      stop: () => this.stop(),
      setBpm: (bpm) => this.update({ bpm }, 'bpm', 'toolbar'),
      setVolume: async (v) => {
        await invoke('audio_set_volume', { volume: v }).catch((e) => this.fail(e, 'set_volume'));
      },
    };
    this.syncTransport();
    await listen<AudioEvent>('audio', (e) => this.onEvent(e.payload));
    await this.loadPresets();
  }

  private syncTransport(): void {
    transport.bpm = Math.round(this.params.bpm);
    transport.meter = meterLabel(this.params);
  }

  private onEvent(e: AudioEvent): void {
    switch (e.type) {
      case 'beat': {
        const show = () => {
          this.pulse = { beat: e.beat, bar: e.bar, accent: e.accent, muted: e.muted, seq: this.pulse.seq + 1 };
        };
        if (e.dueMs > 1) setTimeout(show, e.dueMs);
        else show();
        break;
      }
      case 'tempo':
        // the engine also confirms requested BPM changes (trainer: false);
        // only real trainer steps are logged, and a confirmation never
        // overwrites a newer value the user has set meanwhile
        if (e.trainer) {
          track('metronome.trainer_step', { bpm: e.bpm });
          this.params = { ...this.params, bpm: e.bpm };
          this.syncTransport();
        }
        break;
      case 'state':
        transport.playing = e.playing;
        if (!e.playing) this.pulse = { ...this.pulse, beat: -1 };
        break;
      case 'output_opened':
        this.output = { device: e.device, sampleRate: e.sampleRate };
        this.error = null;
        break;
      case 'error':
        this.error = { code: e.code, detail: e.detail };
        track('audio.error_shown', { code: e.code }, 'warn');
        break;
    }
  }

  /** Show the actionable banner and log; callers decide whether to rethrow. */
  private fail(e: unknown, action: string): void {
    const info: AudioErrorInfo = isAudioError(e) ? e : { code: 'backend', detail: String(e) };
    this.error = info;
    track('metronome.error', { action, code: info.code, detail: info.detail }, 'error');
  }

  private async start(): Promise<void> {
    try {
      await invoke('metronome_start', { params: $state.snapshot(this.params) });
      await invoke('audio_set_volume', { volume: transport.volume });
      this.error = null;
    } catch (e) {
      this.fail(e, 'start');
      throw e; // transport stays stopped
    }
  }

  private async stop(): Promise<void> {
    await invoke('metronome_stop').catch((e) => this.fail(e, 'stop'));
  }

  /** Apply a change, log it, and push to the engine if playing (debounced 60 ms). */
  async update(patch: Partial<SeqParams>, field: string, via: string): Promise<void> {
    const before = $state.snapshot(this.params) as SeqParams;
    const next = { ...before, ...patch };
    if (field !== 'bpm') {
      track('metronome.param_change', { field, from: summarize(before, field), to: summarize(next, field), via });
    }
    this.params = next;
    this.syncTransport();
    this.schedulePush();
  }

  setMeter(numerator: number, denominator: number, groups: number[] | undefined, via: string): void {
    const before = meterLabel(this.params);
    this.params = withMeter(this.params, numerator, denominator, groups);
    track('metronome.param_change', { field: 'meter', from: before, to: meterLabel(this.params), via });
    this.syncTransport();
    this.schedulePush();
  }

  setGrouping(g: number[], via: string): void {
    const before = grouping(this.params).join('+');
    this.params = withGrouping(this.params, g);
    track('metronome.param_change', { field: 'grouping', from: before, to: g.join('+'), via });
    this.syncTransport();
    this.schedulePush();
  }

  private schedulePush(): void {
    if (!transport.playing) return;
    if (this.pushTimer) clearTimeout(this.pushTimer);
    this.pushTimer = setTimeout(() => {
      this.pushTimer = null;
      invoke('metronome_set_params', { params: $state.snapshot(this.params) }).catch((e) =>
        this.fail(e, 'set_params'),
      );
    }, 60);
  }

  tap(via: string): void {
    const bpm = this.tapper.tap(performance.now());
    track('metronome.tap', { taps: this.tapper.count(), bpm, via });
    if (bpm !== null) void transport.setBpm(bpm, 'tap');
  }

  preview(sound: string): void {
    void invoke('audio_preview', { sound, gain: transport.volume }).catch((e) => this.fail(e, 'preview'));
  }

  // ---- presets

  async loadPresets(): Promise<void> {
    try {
      const p = await invoke<{ metronome: MetronomePreset[] }>('list_presets');
      this.presets = p.metronome;
    } catch (e) {
      track('preset.load_error', { error: String(e) }, 'error');
    }
  }

  async savePreset(name: string): Promise<boolean> {
    try {
      const p = await invoke<{ metronome: MetronomePreset[] }>('save_preset', {
        preset: { name, params: $state.snapshot(this.params), volume: transport.volume },
      });
      this.presets = p.metronome;
      return true;
    } catch (e) {
      track('preset.save_error', { error: JSON.stringify(e) }, 'error');
      return false;
    }
  }

  applyPreset(p: MetronomePreset): void {
    track('preset.load', { name: p.name });
    this.params = structuredClone(p.params);
    transport.volume = p.volume;
    this.syncTransport();
    this.schedulePush();
    void invoke('audio_set_volume', { volume: p.volume }).catch(() => {});
  }

  async deletePreset(name: string): Promise<void> {
    try {
      const p = await invoke<{ metronome: MetronomePreset[] }>('delete_preset', { name });
      this.presets = p.metronome;
    } catch (e) {
      track('preset.delete_error', { error: String(e) }, 'error');
    }
  }
}

/** Compact value for the log: nested objects stay JSON-friendly. */
function summarize(p: SeqParams, field: string): unknown {
  const v = (p as unknown as Record<string, unknown>)[field];
  return Array.isArray(v) ? v.slice(0, p.nGroups) : v;
}

export const metronome = new MetronomeStore();
