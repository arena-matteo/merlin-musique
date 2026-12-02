/**
 * Global transport shown in the unified toolbar. It drives the metronome
 * engine; the binding to the Rust engine is installed by the metronome store.
 */
import { track } from '../log';

export interface TransportBackend {
  play(): Promise<void>;
  stop(): Promise<void>;
  setBpm(bpm: number): Promise<void>;
  setVolume(v: number): Promise<void>;
}

/** A view that owns the toolbar BPM for a while (a lesson item plays at its own tempo). */
export interface TempoOverride {
  /** the exercise tempo, always in quarter notes (♩) — owner, 2026-12-02 */
  bpm: number;
  /** x/8 meters: the 8th pulse the exercise plays at (shown as "♪ = …") */
  eighthBpm?: number;
  /** highest quarter-note tempo the exercise accepts */
  max?: number;
  set(bpm: number, via: string): void;
}

export const BPM_MIN = 30;
export const BPM_MAX = 300;

class Transport {
  playing = $state(false);
  bpm = $state(100);
  meter = $state('4/4');
  volume = $state(0.8);
  /** 0…1 peak of the selected input (tuner), updated by the input store. */
  inputLevel = $state(0);
  backend: TransportBackend | null = null;
  /** while set, the toolbar BPM shows and changes this tempo instead of the metronome's */
  override = $state<TempoOverride | null>(null);

  async toggle(via: string): Promise<void> {
    if (this.playing) await this.stop(via);
    else await this.play(via);
  }

  async play(via: string): Promise<void> {
    if (this.playing) return;
    track('transport.play', { via, bpm: this.bpm, meter: this.meter });
    try {
      await this.backend?.play();
      this.playing = true;
    } catch (e) {
      // the metronome store shows the actionable banner; here we only log
      track('transport.error', { action: 'play', error: JSON.stringify(e) }, 'error');
    }
  }

  async stop(via: string): Promise<void> {
    if (!this.playing) return;
    track('transport.stop', { via });
    this.playing = false;
    try {
      await this.backend?.stop();
    } catch (e) {
      track('transport.error', { action: 'stop', error: String(e) }, 'error');
    }
  }

  async setBpm(bpm: number, via: string): Promise<void> {
    const v = Math.min(BPM_MAX, Math.max(BPM_MIN, Math.round(bpm)));
    if (v === this.bpm) return;
    track('metronome.bpm_change', { from: this.bpm, to: v, via });
    this.bpm = v;
    await this.backend?.setBpm(v);
  }

  async setVolume(v: number, via: string): Promise<void> {
    const c = Math.min(1, Math.max(0, v));
    track('transport.volume_change', { from: Math.round(this.volume * 100), to: Math.round(c * 100), via });
    this.volume = c;
    await this.backend?.setVolume(c);
  }
}

export const transport = new Transport();
