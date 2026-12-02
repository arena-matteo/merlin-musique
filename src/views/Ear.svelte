<!--
  Orecchio (S9): ear lessons with the shared lesson player. Answers come from the
  screen, MIDI, the voice or an instrument into the microphone (inspector); singing
  items listen to the voice. The toolbar BPM is the exercise tempo (fix f, addendum k).
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import { app } from '../lib/app.svelte';
  import { track } from '../lib/log';
  import * as api from '../lib/exercises/api';
  import type { AnswerSource, ExerciseView, Item, ModuleOutline, Score, UserAnswer } from '../lib/exercises/types';
  import { player } from '../lib/lesson/player.svelte';
  import LessonPlayer from '../lib/lesson/LessonPlayer.svelte';
  import ConceptCard from '../lib/lesson/ConceptCard.svelte';
  import { eighthPulse, pulseBpm, quarterBpm } from '../lib/lesson/tempo';
  import { rhythmIO } from '../lib/rhythm/rhythmIO.svelte';
  import { transport } from '../lib/audio/transport.svelte';
  import { earInput } from '../lib/ear/earInput.svelte';
  import { showMidi } from '../lib/ear/answers';
  import Button from '../lib/ui/Button.svelte';
  import Banner from '../lib/ui/Banner.svelte';
  import Select from '../lib/ui/Select.svelte';
  import LessonList from './rhythm/LessonList.svelte';
  import EarChoice from './ear/EarChoice.svelte';
  import NotesAnswer from './ear/NotesAnswer.svelte';
  import SingExercise from './ear/SingExercise.svelte';
  import Contrast from './ear/Contrast.svelte';
  import { afterAnswer, levelOf } from '../lib/ear/guided';

  let outline = $state<ModuleOutline | null>(null);
  let error = $state<string | null>(null);
  const SOURCES: AnswerSource[] = ['screen', 'midi', 'voice', 'instrument'];
  const INSTRUMENTS = ['guitar', 'bass', 'keys'] as const;

  async function loadOutline() {
    try {
      outline = await api.moduleOutline('ear');
      error = null;
    } catch (e) {
      error = typeof e === 'object' && e && 'detail' in e ? String((e as { detail: unknown }).detail) : String(e);
      track('ear.outline_error', { error }, 'error');
    }
  }

  // the microphone listens for notes while the voice / an instrument is the answer source
  $effect(() => {
    const src = app.settings.ear.answerSource;
    const range = src === 'voice' ? 'voice' : src === 'instrument' ? app.settings.ear.instrument : null;
    if (range) earInput.acquire('view', range);
    else earInput.release('view');
  });

  async function setSource(v: string) {
    track('ear.source_change', { from: app.settings.ear.answerSource, to: v });
    await app.updateSettings((s) => (s.ear.answerSource = v as AnswerSource));
  }

  async function setInstrument(v: string) {
    track('ear.instrument_change', { from: app.settings.ear.instrument, to: v });
    await app.updateSettings((s) => (s.ear.instrument = v as (typeof INSTRUMENTS)[number]));
  }

  // guided practice (addendum l): the help level of an exercise group, moved after every answer
  function helpFor(ex: ExerciseView): number | null {
    return ex.helpGroup ? levelOf(app.settings.ear.help, ex.helpGroup).level : null;
  }

  async function onScored(item: Item, ex: ExerciseView, score: Score, help: number) {
    const group = ex.helpGroup;
    if (!group) return;
    const before = levelOf(app.settings.ear.help, group);
    const after = afterAnswer(before, score.correct);
    await app.updateSettings((s) => (s.ear.help = { ...s.ear.help, [group]: after }));
    track('ear.help', { itemId: item.id, group, given: help, correct: score.correct, practice: !!score.practice, from: before.level, to: after.level, streak: after.streak });
  }

  onMount(() => {
    player.helpFor = helpFor;
    player.onScored = onScored;
    void loadOutline();
    void earInput.init();
    void rhythmIO.init().then(() => {
      const last = app.settings.midi.inputDevice;
      if (!rhythmIO.midiPort && last && rhythmIO.midiPorts.includes(last)) rhythmIO.midiPort = last;
    });
    app.inspector = inspector;
    return () => {
      if (app.inspector === inspector) app.inspector = null;
      void rhythmIO.stop();
      earInput.release('view');
      if (player.phase !== 'idle') player.close('view_close');
      if (player.helpFor === helpFor) player.helpFor = null;
      if (player.onScored === onScored) player.onScored = null;
    };
  });

  function open(lessonId: string) {
    void player.open(lessonId, 'list');
  }

  function close() {
    void rhythmIO.stop();
    player.close('back');
    void loadOutline();
  }

  // the toolbar BPM is the exercise's tempo while an item with a tempo is on screen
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
        void rhythmIO.stop().then(() => player.setTempo(pulseBpm(material, v), via));
      },
    };
    return () => {
      transport.override = null;
    };
  });
</script>

{#snippet inspector()}
  <div class="insp">
    <h3>{app.t('ear.sourceTitle')}</h3>
    <Select
      logId="ear.source"
      label={app.t('ear.sourceTitle')}
      value={app.settings.ear.answerSource}
      options={SOURCES.map((s) => ({ value: s, label: app.t(`ear.sources.${s}`) }))}
      onchange={setSource}
    />
    <p class="muted small">{app.t(`ear.sourceHelp.${app.settings.ear.answerSource}`)}</p>
    {#if app.settings.ear.answerSource === 'instrument'}
      <Select
        logId="ear.instrument"
        label={app.t('ear.instrumentTitle')}
        value={app.settings.ear.instrument}
        options={INSTRUMENTS.map((i) => ({ value: i, label: app.t(`ear.instruments.${i}`) }))}
        onchange={setInstrument}
      />
      <p class="muted small">{app.t('ear.chordsOnMic')}</p>
    {/if}
    {#if earInput.range}
      <p class="small">{app.t('ear.micOn', { device: earInput.device ?? app.settings.audio.inputDevice ?? app.t('mic.defaultDevice') })}</p>
    {/if}
    {#if earInput.error}
      <p class="small warn">{app.t('mic.openError', { error: earInput.error.detail })}</p>
    {/if}
    {#if earInput.lastNote}
      <p class="small mono">{app.t('ear.lastNote', { note: showMidi(earInput.lastNote.midi, undefined, app.settings.noteNaming), source: app.t(`ear.sources.${earInput.lastNote.source}`) })}</p>
    {/if}

    <h3>{app.t('rhythm.midiTitle')}</h3>
    <div class="row">
      <Select
        logId="ear.midi_port"
        label={app.t('rhythm.midiTitle')}
        value={rhythmIO.midiPort ?? ''}
        options={[{ value: '', label: app.t('rhythm.midiNone') }, ...rhythmIO.midiPorts.map((p) => ({ value: p, label: p }))]}
        onchange={(v) => rhythmIO.selectMidi(v === '' ? null : v, 'ear_inspector')}
      />
      <Button logId="ear.midi_refresh" size="sm" variant="ghost" ariaLabel={app.t('rhythm.midiRefresh')} onclick={() => rhythmIO.refreshMidi()}>
        <RefreshCw size={13} aria-hidden="true" />
      </Button>
    </div>
    <p class="muted small">{app.t('ear.midiHelp')}</p>
    <h3>{app.t('ear.shortcutsTitle')}</h3>
    <p class="muted small">{app.t('ear.shortcuts')}</p>
  </div>
{/snippet}

{#snippet itemView(item: Item, answer: (a: UserAnswer) => void)}
  {#if item.kind === 'concept_card'}
    <ConceptCard {item} exercise={player.exercise} onanswer={answer} />
  {:else if item.question.type === 'pitch'}
    <SingExercise {item} onanswer={answer} />
  {:else if item.question.type === 'notes'}
    <NotesAnswer {item} onanswer={answer} />
  {:else if item.question.type === 'choice'}
    <EarChoice {item} onanswer={answer} help={player.help} guided={player.exercise?.helpGroup !== undefined} />
  {:else}
    <ConceptCard {item} exercise={player.exercise} onanswer={answer} />
  {/if}
{/snippet}

{#snippet contrast(item: Item, score: Score, given: UserAnswer | null)}
  <Contrast {item} {score} answer={given} />
{/snippet}

{#if player.phase !== 'idle'}
  <LessonPlayer {itemView} feedbackExtra={contrast} onclose={close} />
{:else}
  <div class="page">
    <h2>{app.t('ear.title')}</h2>
    <p class="muted">{app.t('ear.intro')}</p>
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
  .small {
    font-size: var(--fs-sm);
  }
  .warn {
    color: var(--c-danger);
  }
</style>
