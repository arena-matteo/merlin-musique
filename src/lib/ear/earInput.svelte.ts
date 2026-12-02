/**
 * Ear answer input (S9): notes from MIDI and from the microphone (voice, or an
 * instrument: notes tracked in Rust, `audio::note_track`), and the live pitch for
 * singing. The microphone is opened while someone needs it (the Ear view for the
 * voice/instrument source, a singing item) and closed when nobody does. Logged (D-16).
 */
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { app } from '../app.svelte';
import { track } from '../log';
import * as api from '../exercises/api';
import type { AnswerSource, PlayedNote, UiMidiEvent } from '../exercises/types';

type TunerEvent =
  | { type: 'note'; midi: number; startMs: number; durMs: number; cents: number }
  | { type: 'pitch'; freq: number; clarity: number; level: number }
  | { type: 'level'; level: number }
  | { type: 'no_signal' }
  | { type: 'opened'; device: string; sampleRate: number }
  | { type: 'error'; code: string; detail: string }
  | { type: string };

export type NoteListener = (note: PlayedNote, source: AnswerSource) => void;

class EarInput {
  /** microphone open for notes: the range in use, null = closed */
  range = $state<string | null>(null);
  device = $state<string | null>(null);
  error = $state<{ code: string; detail: string } | null>(null);
  noSignal = $state(false);
  /** live pitch (singing): Hz and the time it arrived (performance.now) */
  pitch = $state<{ freq: number; clarity: number; level: number; t: number } | null>(null);
  level = $state(0);
  /** last note heard from any source (shown in the view) */
  lastNote = $state<{ midi: number; source: AnswerSource } | null>(null);

  private listeners = new Set<NoteListener>();
  private holders = new Map<string, string>();
  private unlisten: UnlistenFn[] = [];
  private ready: Promise<void> | null = null;
  private applying = Promise.resolve();

  get source(): AnswerSource {
    return app.settings.ear.answerSource;
  }

  init(): Promise<void> {
    this.ready ??= this.setup();
    return this.ready;
  }

  private async setup(): Promise<void> {
    try {
      this.unlisten.push(await listen<UiMidiEvent>('midi', (e) => this.onMidi(e.payload)));
      this.unlisten.push(await listen<TunerEvent>('tuner', (e) => this.onTuner(e.payload)));
    } catch (e) {
      track('ear.listen_error', { error: String(e) }, 'error');
    }
  }

  /** Subscribe to answer notes; returns the unsubscribe function. */
  onNote(fn: NoteListener): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  /** A note from the on-screen keyboard or fretboard. */
  screen(midi: number): void {
    this.emit({ midi, startMs: performance.now(), durMs: 0 }, 'screen');
  }

  private emit(n: PlayedNote, source: AnswerSource): void {
    this.lastNote = { midi: n.midi, source };
    track('ear.note_in', { source, midi: n.midi });
    for (const l of this.listeners) l(n, source);
  }

  private onMidi(e: UiMidiEvent): void {
    if (e.kind !== 'event' || e.event.type !== 'note_on') return;
    // a MIDI instrument answers whatever source is chosen: it is never ambiguous
    this.emit({ midi: e.event.note, startMs: e.event.tMs, durMs: 0 }, 'midi');
  }

  private onTuner(e: TunerEvent): void {
    if (this.range === null) return;
    if (e.type === 'note' && 'midi' in e) {
      this.emit({ midi: e.midi, startMs: e.startMs, durMs: e.durMs }, this.range === 'voice' ? 'voice' : 'instrument');
    } else if (e.type === 'pitch' && 'freq' in e) {
      this.pitch = { freq: e.freq, clarity: e.clarity, level: e.level, t: performance.now() };
      this.level = e.level;
      this.noSignal = false;
    } else if (e.type === 'level' && 'level' in e) {
      this.pitch = null;
      this.level = e.level;
    } else if (e.type === 'no_signal') {
      this.noSignal = true;
    } else if (e.type === 'opened' && 'device' in e) {
      this.device = e.device;
    } else if (e.type === 'error' && 'detail' in e) {
      this.error = { code: e.code, detail: e.detail };
    }
  }

  /** `who` needs the microphone with this range (voice | guitar | bass | keys). */
  acquire(who: string, range: string): void {
    this.holders.set(who, range);
    this.apply(who);
  }

  release(who: string): void {
    if (!this.holders.delete(who)) return;
    this.apply(who);
  }

  /** Open / switch / close the microphone, one change at a time. */
  private apply(via: string): void {
    this.applying = this.applying.then(async () => {
      await this.init();
      const wanted = [...this.holders.values()].at(-1) ?? null;
      if (wanted === this.range) return;
      try {
        if (wanted === null) {
          await api.answerInputClose();
          track('ear.mic_close', { via });
          this.range = null;
          this.pitch = null;
        } else {
          await api.answerInputOpen(wanted);
          this.range = wanted;
          this.error = null;
          this.noSignal = false;
          track('ear.mic_open', { via, range: wanted });
        }
      } catch (e) {
        const detail = typeof e === 'object' && e && 'detail' in e ? String((e as { detail: unknown }).detail) : String(e);
        const code = typeof e === 'object' && e && 'code' in e ? String((e as { code: unknown }).code) : 'backend';
        this.error = { code, detail };
        this.range = null;
        track('ear.mic_error', { via, range: wanted, error: detail }, 'warn');
      }
    });
  }
}

export const earInput = new EarInput();
