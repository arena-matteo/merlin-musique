<script lang="ts">
  import { onMount } from 'svelte';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import { app, MIC_PRESETS, micProfile, type MicPreset } from '../lib/app.svelte';
  import { track } from '../lib/log';
  import * as api from '../lib/exercises/api';
  import type { Item, ModuleOutline, UserAnswer } from '../lib/exercises/types';
  import { player } from '../lib/lesson/player.svelte';
  import LessonPlayer from '../lib/lesson/LessonPlayer.svelte';
  import ChoiceExercise from '../lib/lesson/ChoiceExercise.svelte';
  import ConceptCard from '../lib/lesson/ConceptCard.svelte';
  import { rhythmIO } from '../lib/rhythm/rhythmIO.svelte';
  import { transport } from '../lib/audio/transport.svelte';
  import Button from '../lib/ui/Button.svelte';
  import Banner from '../lib/ui/Banner.svelte';
  import Select from '../lib/ui/Select.svelte';
  import LessonList from './rhythm/LessonList.svelte';
  import TapExercise from './rhythm/TapExercise.svelte';
  import DictationExercise from './rhythm/DictationExercise.svelte';
  import Calibration from './rhythm/Calibration.svelte';
  import CountingTip from './rhythm/CountingTip.svelte';
  import MicCalibration from './rhythm/MicCalibration.svelte';
  import MicMeter from './rhythm/MicMeter.svelte';
  import Switch from '../lib/ui/Switch.svelte';
  import { eighthPulse, pulseBpm, quarterBpm } from '../lib/lesson/tempo';

  let outline = $state<ModuleOutline | null>(null);
  let error = $state<string | null>(null);
  /** calibration opened from the inspector */
  let calibrating = $state(false);
  /** microphone calibration (S7b) */
  let micCalibrating = $state(false);
  const micPresets: MicPreset[] = ['snare', 'drums', 'mutedGuitar', 'bassGhost', 'claps', 'custom'];
  const mic = $derived(micProfile(app.settings));

  // hits from the microphone (S7b): listen while the view is open and the option is on
  $effect(() => {
    if (app.settings.mic.rhythmEnabled) void rhythmIO.openMic('view');
    else if (!micCalibrating) void rhythmIO.closeMic('setting_off');
  });

  async function setMicPreset(v: string) {
    const preset = v as MicPreset;
    const key = app.settings.audio.inputDevice ?? '';
    const p = { ...mic, preset, ...MIC_PRESETS[preset], levelCalibrated: false };
    await app.updateSettings((s) => {
      s.mic.rhythm = { ...s.mic.rhythm, [key]: p };
    });
    rhythmIO.setMicProfile(p);
  }

  async function loadOutline() {
    try {
      outline = await api.moduleOutline('rhythm');
      error = null;
    } catch (e) {
      error = typeof e === 'object' && e && 'detail' in e ? String((e as { detail: unknown }).detail) : String(e);
      track('rhythm.outline_error', { error }, 'error');
    }
  }

  onMount(() => {
    void loadOutline();
    void rhythmIO.init().then(() => {
      // the core reopens the last MIDI input at start; show it as selected if present
      const last = app.settings.midi.inputDevice;
      if (!rhythmIO.midiPort && last && rhythmIO.midiPorts.includes(last)) rhythmIO.midiPort = last;
    });
    app.inspector = inspector;
    return () => {
      if (app.inspector === inspector) app.inspector = null;
      void rhythmIO.stop();
      void rhythmIO.closeMic('view_close');
      if (player.phase !== 'idle') player.close('view_close');
    };
  });

  function open(lessonId: string) {
    calibrating = false;
    micCalibrating = false;
    void player.open(lessonId, 'list');
  }

  function close() {
    void rhythmIO.stop();
    player.close('back');
    void loadOutline();
  }

  // the toolbar BPM is the exercise's tempo while an item with a tempo is on screen;
  // a change stops what is playing (a take in progress is not scored) and replays at the new tempo
  $effect(() => {
    const bpm = player.item?.material.bpm;
    if (player.phase !== 'item' || bpm === undefined) {
      transport.override = null;
      return;
    }
    // the toolbar shows and takes quarter notes; x/8 items play their 8th pulse (owner, 2026-12-02)
    const material = player.item!.material;
    const eighth = eighthPulse(material);
    transport.override = {
      bpm: Math.round(quarterBpm(material, bpm)),
      eighthBpm: eighth ? Math.round(bpm) : undefined,
      // the core plays at most 320 pulses a minute
      max: eighth ? 160 : undefined,
      set: (v, via) => {
        void rhythmIO.cancelTake('tempo').then(() => player.setTempo(pulseBpm(material, v), via));
      },
    };
    return () => {
      transport.override = null;
    };
  });

  // lessons and calibration use keys as taps: Space never toggles the metronome here
  $effect(() => {
    if (player.phase !== 'idle' || calibrating) return rhythmIO.holdKeys();
  });

  /** first-run calibration before the first tap exercise (skippable per session) */
  const needsCalibration = (item: Item) =>
    item.question.type === 'taps' &&
    !player.calibrationSkipped &&
    !app.settings.audio.inputLatencyCalibrated &&
    !app.settings.midi.latencyCalibrated &&
    !(app.settings.mic.rhythmEnabled && micProfile(app.settings).latencyCalibrated);
</script>

{#snippet inspector()}
  <div class="insp">
    <h3>{app.t('rhythm.midiTitle')}</h3>
    <div class="row">
      <Select
        logId="rhythm.midi_port"
        label={app.t('rhythm.midiTitle')}
        value={rhythmIO.midiPort ?? ''}
        options={[{ value: '', label: app.t('rhythm.midiNone') }, ...rhythmIO.midiPorts.map((p) => ({ value: p, label: p }))]}
        onchange={(v) => rhythmIO.selectMidi(v === '' ? null : v, 'inspector')}
      />
      <Button logId="rhythm.midi_refresh" size="sm" variant="ghost" ariaLabel={app.t('rhythm.midiRefresh')} onclick={() => rhythmIO.refreshMidi()}>
        <RefreshCw size={13} aria-hidden="true" />
      </Button>
    </div>
    {#if rhythmIO.midiError}
      <p class="small warn">{app.t('rhythm.midiError', { error: rhythmIO.midiError })}</p>
    {/if}
    <p class="muted small">{app.t('rhythm.midiHelp')}</p>

    <h3>{app.t('rhythm.latencyTitle')}</h3>
    <p class="small">
      {app.t('rhythm.latencyTap', {
        ms: app.settings.audio.inputLatencyCalibrated ? Math.round(app.settings.audio.inputLatencyMs) : app.t('rhythm.latencyNotCalibrated'),
      })}
    </p>
    <p class="small">
      {app.t('rhythm.latencyMidi', {
        ms: app.settings.midi.latencyCalibrated ? Math.round(app.settings.midi.latencyMs) : app.t('rhythm.latencyNotCalibrated'),
      })}
    </p>
    <Button logId="rhythm.calibrate" size="sm" disabled={player.phase === 'item' && rhythmIO.armed} onclick={() => (calibrating = true)}>
      {app.t('rhythm.calibrate')}
    </Button>

    <h3>{app.t('mic.title')}</h3>
    <div class="row between">
      <span class="small">{app.t('mic.enable')}</span>
      <Switch
        logId="mic.rhythm_enabled"
        label={app.t('mic.enable')}
        checked={app.settings.mic.rhythmEnabled}
        onchange={(v) => app.updateSettings((s) => (s.mic.rhythmEnabled = v))}
      />
    </div>
    <p class="muted small">{app.t('mic.device', { device: rhythmIO.micDevice ?? app.settings.audio.inputDevice ?? app.t('mic.defaultDevice') })}</p>
    {#if app.settings.mic.rhythmEnabled}
      <Select
        logId="mic.preset_inspector"
        label={app.t('mic.preset')}
        value={mic.preset}
        options={micPresets.map((p) => ({ value: p, label: app.t(`mic.presets.${p}`) }))}
        onchange={setMicPreset}
      />
      <MicMeter />
      <p class="small">
        {app.t('mic.latency', { ms: mic.latencyCalibrated ? Math.round(mic.latencyMs) : app.t('rhythm.latencyNotCalibrated') })}
        {#if !mic.levelCalibrated}· {app.t('mic.levelNotCalibrated')}{/if}
      </p>
    {/if}
    {#if rhythmIO.micError}
      <p class="small warn">{app.t('mic.openError', { error: rhythmIO.micError })}</p>
    {/if}
    <Button
      logId="mic.calibrate"
      size="sm"
      disabled={player.phase === 'item' && rhythmIO.armed}
      onclick={() => {
        calibrating = false;
        micCalibrating = true;
      }}
    >
      {app.t('mic.calibrate')}
    </Button>
  </div>
{/snippet}

{#snippet itemView(item: Item, answer: (a: UserAnswer) => void)}
  {#if item.kind !== 'concept_card'}
    <CountingTip {item} />
  {/if}
  {#if item.kind === 'concept_card'}
    <ConceptCard {item} exercise={player.exercise} onanswer={answer} />
  {:else if item.question.type === 'taps'}
    <TapExercise {item} onanswer={answer} />
  {:else if item.question.type === 'slots'}
    <DictationExercise {item} onanswer={answer} />
  {:else if item.question.type === 'choice'}
    <ChoiceExercise {item} onanswer={answer} />
  {:else}
    <ConceptCard {item} exercise={player.exercise} onanswer={answer} />
  {/if}
{/snippet}

{#snippet calibrationGate(_item: Item)}
  <Calibration
    via="first_run"
    onfinish={(ok) => {
      if (!ok) player.calibrationSkipped = true;
    }}
  />
{/snippet}

{#if micCalibrating}
  <div class="page">
    <MicCalibration onfinish={() => (micCalibrating = false)} />
  </div>
{:else if calibrating}
  <div class="page">
    <Calibration via="inspector" onfinish={() => (calibrating = false)} />
  </div>
{:else if player.phase !== 'idle'}
  <LessonPlayer
    {itemView}
    gate={player.item && player.phase === 'item' && needsCalibration(player.item) ? calibrationGate : null}
    onclose={close}
  />
{:else}
  <div class="page">
    <h2>{app.t('rhythm.title')}</h2>
    <p class="muted">{app.t('rhythm.intro')}</p>
    {#if error}
      <Banner tone="error" title={app.t('errors.generic')}><span class="mono small">{error}</span></Banner>
    {:else if outline}
      <LessonList {outline} onopen={open} />
    {:else}
      <p class="muted">{app.t('lesson.loading')}</p>
    {/if}
  </div>
{/if}

<style>
  .page {
    max-width: 960px;
    margin: 0 auto;
    padding: var(--s-6) var(--s-5);
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  h2 {
    font-size: var(--fs-xxl);
  }
  .insp {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .insp h3 {
    font-size: var(--fs-sm);
    font-weight: 600;
    margin-top: var(--s-3);
  }
  .row {
    display: flex;
    align-items: flex-end;
    gap: var(--s-2);
  }
  .row.between {
    justify-content: space-between;
    align-items: center;
  }
  .small {
    font-size: var(--fs-sm);
  }
  .warn {
    color: var(--c-danger);
  }
</style>
