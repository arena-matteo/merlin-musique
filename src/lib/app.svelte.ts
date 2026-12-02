/**
 * App-wide reactive state: settings (persisted by the Rust core), tabs and panels.
 * Every user action goes through `track()` (D-16).
 */
import { invoke } from '@tauri-apps/api/core';
import type { Snippet } from 'svelte';
import { translate, type Language, type MessageKey } from './i18n';
import { setLogView, track } from './log';
import { setTheme } from './design-system/tokens';
import * as T from './shell/tabs';
import { isMacPlatform } from './shell/shortcuts';
import type { ViewId } from './shell/views';

export interface MsRange {
  min: number;
  max: number;
}

export interface Settings {
  schema: number;
  language: Language;
  theme: 'system' | 'light' | 'dark';
  noteNaming: 'solfege' | 'letters';
  instrument: { type: 'guitar' | 'bass'; strings: number; tuningId: string };
  audio: {
    outputDevice: string | null;
    inputDevice: string | null;
    /** Chosen input rate per device name (CR-01); absent = Automatica (massima). */
    inputRates: Record<string, number>;
    bufferFrames: number;
    outputLatencyMs: number;
    inputLatencyMs: number;
    /** Tap latency measured by the calibration (Phase 3 S7). */
    inputLatencyCalibrated: boolean;
  };
  midi: { inputDevice: string | null; noteFilter: number[] | null; latencyMs: number; latencyCalibrated: boolean };
  feel: { laidBackMs: MsRange; pushedMs: MsRange };
  /** how rhythm exercises say the time, and the count-along before tap exercises (S7) */
  counting: {
    style: CountingStyle;
    countAlong: boolean;
    showNotes: boolean;
    /** find the one: fading help per meter id (owner addendum 2026-11-30e) */
    findOneHelp: Record<string, FindOneHelp>;
  };
  /** the microphone as an exercise input (S7b: rhythm hits) */
  mic: { rhythmEnabled: boolean; rhythm: Record<string, MicRhythmProfile> };
  /** ear answers (S9): where they come from, which instrument plays into the microphone */
  ear: {
    answerSource: 'screen' | 'midi' | 'voice' | 'instrument';
    instrument: 'guitar' | 'bass' | 'keys';
    /** guided practice: help level per exercise group (addendum l) */
    help: Record<string, FindOneHelp>;
  };
  a4Hz: number;
  dailyGoalXp: number;
  reducedMotion: boolean;
  logLevel: 'error' | 'warn' | 'info' | 'debug';
}

export type CountingStyle = 'numbers' | 'takadimi' | 'konnakol' | 'wordsIt' | 'wordsEn';

export type MicPreset = 'snare' | 'drums' | 'mutedGuitar' | 'bassGhost' | 'claps' | 'custom';

/** Hit settings of one input device (key "" = the system default input). */
export interface MicRhythmProfile {
  preset: MicPreset;
  lowHz: number;
  highHz: number;
  /** a sound counts as a hit from this level up (dBFS, in the band) */
  minDb: number;
  noiseDb: number | null;
  levelCalibrated: boolean;
  latencyMs: number;
  latencyCalibrated: boolean;
}

/** Trigger band and minimum level per preset; mirrors `MicPreset::defaults` in storage.rs. */
export const MIC_PRESETS: Record<MicPreset, { lowHz: number; highHz: number; minDb: number }> = {
  snare: { lowHz: 150, highHz: 8000, minDb: -40 },
  drums: { lowHz: 40, highHz: 8000, minDb: -40 },
  mutedGuitar: { lowHz: 800, highHz: 6000, minDb: -42 },
  bassGhost: { lowHz: 50, highHz: 1200, minDb: -42 },
  claps: { lowHz: 700, highHz: 8000, minDb: -40 },
  custom: { lowHz: 100, highHz: 8000, minDb: -42 },
};

export function micProfileOf(preset: MicPreset): MicRhythmProfile {
  return { preset, ...MIC_PRESETS[preset], noiseDb: null, levelCalibrated: false, latencyMs: 0, latencyCalibrated: false };
}

/** The hit profile of the selected input device (preset defaults if never set up). */
export function micProfile(s: Settings): MicRhythmProfile {
  return s.mic.rhythm[s.audio.inputDevice ?? ''] ?? micProfileOf('snare');
}

/** 3 = most help … 0 = none; streak: passed (> 0) or failed (< 0) items in a row */
export interface FindOneHelp {
  level: number;
  streak: number;
}

export interface AppInfo {
  version: string;
  os: string;
  arch: string;
  dataDir: string;
  portable: boolean;
  logsDir: string;
  session: string;
}

export const DEFAULT_FEEL = { laidBackMs: { min: 10, max: 30 }, pushedMs: { min: -25, max: -10 } };

export const DEFAULT_SETTINGS: Settings = {
  schema: 1,
  language: 'it',
  theme: 'system',
  noteNaming: 'solfege',
  instrument: { type: 'guitar', strings: 6, tuningId: 'guitar-standard' },
  audio: { outputDevice: null, inputDevice: null, inputRates: {}, bufferFrames: 512, outputLatencyMs: 0, inputLatencyMs: 0, inputLatencyCalibrated: false },
  midi: { inputDevice: null, noteFilter: null, latencyMs: 0, latencyCalibrated: false },
  feel: structuredClone(DEFAULT_FEEL),
  counting: { style: 'numbers', countAlong: true, showNotes: true, findOneHelp: {} },
  mic: { rhythmEnabled: false, rhythm: {} },
  ear: { answerSource: 'screen', instrument: 'guitar', help: {} },
  a4Hz: 440,
  dailyGoalXp: 20,
  reducedMotion: false,
  logLevel: 'info',
};

/** Below this width the inspector collapses; below the second the sidebar shows icons only. */
export const INSPECTOR_BREAKPOINT = 1100;
export const SIDEBAR_ICON_BREAKPOINT = 1000;

class AppStore {
  settings = $state<Settings>(structuredClone(DEFAULT_SETTINGS));
  info = $state<AppInfo | null>(null);
  tabs = $state<T.TabsState>(T.initialTabs());
  sidebarOpen = $state(true);
  inspectorOpen = $state(true);
  width = $state(1280);
  inspector = $state<Snippet | null>(null);
  readonly mac = typeof navigator !== 'undefined' && isMacPlatform();

  activeView = $derived(T.activeTab(this.tabs).view);
  /** User preference for wide windows; narrow windows start collapsed. */
  private inspectorWide = true;
  inspectorOverlay = $derived(this.width < INSPECTOR_BREAKPOINT);
  sidebarCompact = $derived(!this.sidebarOpen || this.width < SIDEBAR_ICON_BREAKPOINT);

  t = (key: MessageKey, params?: Record<string, string | number>): string =>
    translate(this.settings.language, key, params);

  async load(): Promise<void> {
    try {
      const [s, info] = await Promise.all([invoke<Settings>('get_settings'), invoke<AppInfo>('get_app_info')]);
      this.settings = s;
      this.info = info;
    } catch (e) {
      track('settings.load_error', { error: String(e) }, 'error');
    }
    this.applyVisualSettings();
    setLogView(this.activeView);
  }

  private applyVisualSettings(): void {
    setTheme(this.settings.theme);
    document.documentElement.lang = this.settings.language;
    document.documentElement.classList.toggle('reduced-motion', this.settings.reducedMotion);
  }

  /** Persist a change; the core logs every changed field as `settings.change`. */
  async updateSettings(mutate: (s: Settings) => void): Promise<void> {
    const next = $state.snapshot(this.settings) as Settings;
    mutate(next);
    const previous = this.settings;
    this.settings = next;
    this.applyVisualSettings();
    try {
      this.settings = await invoke<Settings>('update_settings', { settings: next });
      this.applyVisualSettings();
    } catch (e) {
      this.settings = previous;
      this.applyVisualSettings();
      track('settings.save_error', { error: String(e) }, 'error');
    }
  }

  // ---- tabs & navigation -------------------------------------------------

  private setTabs(next: T.TabsState, event: string, data: Record<string, unknown> = {}): void {
    const before = this.activeView;
    this.tabs = next;
    setLogView(this.activeView);
    track(event, { ...data, view: this.activeView, tabs: next.tabs.length });
    if (before !== this.activeView) this.inspector = null;
  }

  navigate(view: ViewId, via: 'sidebar' | 'shortcut' | 'link'): void {
    if (view === this.activeView) return;
    this.setTabs(T.navigate(this.tabs, view), 'nav.view_open', { from: this.activeView, via });
  }

  newTab(via: 'button' | 'shortcut', view: ViewId = 'home'): void {
    this.setTabs(T.openTab(this.tabs, view), 'nav.tab_open', { via });
  }

  closeTab(id: number, via: 'button' | 'shortcut' | 'middle_click'): void {
    this.setTabs(T.closeTab(this.tabs, id), 'nav.tab_close', { closed: id, via });
  }

  activateTab(id: number, via: 'click' | 'keyboard'): void {
    if (id === this.tabs.active) return;
    this.setTabs(T.activateTab(this.tabs, id), 'nav.tab_switch', { via });
  }

  cycleTab(dir: 1 | -1): void {
    this.setTabs(T.cycleTab(this.tabs, dir), 'nav.tab_switch', { via: 'shortcut', dir });
  }

  moveTab(from: number, to: number, via: 'drag' | 'keyboard'): void {
    this.setTabs(T.moveTab(this.tabs, from, to), 'nav.tab_move', { from, to, via });
  }

  toggleSidebar(via: 'button' | 'shortcut'): void {
    this.sidebarOpen = !this.sidebarOpen;
    track('ui.sidebar_toggle', { open: this.sidebarOpen, via });
  }

  toggleInspector(via: 'button' | 'shortcut'): void {
    this.inspectorOpen = !this.inspectorOpen;
    if (!this.inspectorOverlay) this.inspectorWide = this.inspectorOpen;
    track('ui.inspector_toggle', { open: this.inspectorOpen, overlay: this.inspectorOverlay, via });
  }

  closeInspectorOverlay(): void {
    if (this.inspectorOverlay && this.inspectorOpen) {
      this.inspectorOpen = false;
      track('ui.inspector_toggle', { open: false, overlay: true, via: 'escape' });
    }
  }

  /** Collapse the inspector below the breakpoint, restore the preference above it. */
  setWidth(w: number): void {
    const wasNarrow = this.width < INSPECTOR_BREAKPOINT;
    const isNarrow = w < INSPECTOR_BREAKPOINT;
    this.width = w;
    if (isNarrow && !wasNarrow) this.inspectorOpen = false;
    if (!isNarrow && wasNarrow) this.inspectorOpen = this.inspectorWide;
  }
}

export const app = new AppStore();
