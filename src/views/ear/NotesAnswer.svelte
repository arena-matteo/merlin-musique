<!--
  Dictation items (melodic, bass line, progression): one box per note or chord. Fill
  them with the palette (degrees, note names), by typing chord names or numerals, or by
  playing on the on-screen keyboard / fretboard, MIDI, the voice or an instrument into
  the microphone. Chords from the microphone are played one note at a time, then
  "Accordo successivo". The core reads played notes (S8), so spelling never counts
  against a right sound.
-->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { app } from '../../lib/app.svelte';
  import { track } from '../../lib/log';
  import type { AnswerSource, Item, UserAnswer } from '../../lib/exercises/types';
  import { earInput } from '../../lib/ear/earInput.svelte';
  import {
    DEGREE_PALETTE,
    addNote,
    buildAnswer,
    chordInput,
    emptySlots,
    filled,
    namePalette,
    showMidi,
    showToken,
    typeToken,
    type Slot,
  } from '../../lib/ear/answers';
  import Button from '../../lib/ui/Button.svelte';
  import Keyboard from '../../lib/instruments/Keyboard.svelte';
  import Fretboard from '../../lib/instruments/Fretboard.svelte';
  import EarControls from './EarControls.svelte';
  import { findTuning } from '../../lib/audio/tuner';

  interface Props {
    item: Item;
    onanswer: (a: UserAnswer) => void;
  }

  let { item, onanswer }: Props = $props();

  const q = $derived(item.question.type === 'notes' ? item.question : { count: 1, input: 'degrees', rhythmGiven: false });
  const chords = $derived(chordInput(q.input));
  const naming = $derived(app.settings.noteNaming);
  const key = $derived(item.material.key);
  // svelte-ignore state_referenced_locally
  let slots = $state<Slot[]>(emptySlots(item.question.type === 'notes' ? item.question.count : 1));
  let current = $state(0);
  let source = $state<AnswerSource>('screen');
  let typed = $state('');
  let instrument = $state<'keys' | 'fretboard'>(app.settings.ear.instrument === 'keys' ? 'keys' : 'fretboard');
  const complete = $derived(slots.every(filled));

  const off = earInput.onNote((n, src) => {
    ({ slots, current } = addNote(slots, current, n, chords, src));
    source = src;
  });
  onDestroy(off);

  function type(token: string) {
    ({ slots, current } = typeToken(slots, current, token));
  }

  function typeChord() {
    const t = typed.trim();
    if (!t) return;
    type(t);
    typed = '';
  }

  function clearCurrent() {
    slots[current] = { token: null, notes: [] };
  }

  function nextChord() {
    current = Math.min(current + 1, slots.length - 1);
  }

  function submit() {
    if (!complete) return;
    const a = buildAnswer(slots, source);
    track('ear.answer_notes', { itemId: item.id, source, input: q.input, played: a.type === 'played' });
    onanswer(a);
  }

  function label(s: Slot): string {
    if (s.token !== null) return showToken(s.token, naming);
    return s.notes.map((n) => showMidi(n.midi, key, naming)).join(' ');
  }
</script>

<div class="notes-answer">
  <EarControls {item} />

  <ol class="slots" aria-label={app.t('ear.answerBoxes')}>
    {#each slots as s, i (i)}
      <li>
        <button type="button" class="slot" class:current={i === current} class:filled={filled(s)} onclick={() => (current = i)}>
          <span class="n muted">{i + 1}</span>
          <span class="mono">{filled(s) ? label(s) : '—'}</span>
        </button>
      </li>
    {/each}
  </ol>

  {#if q.input === 'degrees'}
    <div class="palette" role="group" aria-label={app.t('ear.degrees')}>
      {#each DEGREE_PALETTE as d (d)}
        <Button logId="ear.degree" size="sm" onclick={() => type(d)}>{showToken(d, naming)}</Button>
      {/each}
    </div>
  {:else if q.input === 'names'}
    <div class="palette" role="group" aria-label={app.t('ear.names')}>
      {#each namePalette(key) as n (n)}
        <Button logId="ear.name" size="sm" onclick={() => type(n)}>{showToken(n, naming)}</Button>
      {/each}
    </div>
  {:else if chords}
    <form
      class="row"
      onsubmit={(e) => {
        e.preventDefault();
        typeChord();
      }}
    >
      <input class="chord" bind:value={typed} placeholder={app.t(q.input === 'numerals' ? 'ear.numeralPlaceholder' : 'ear.symbolPlaceholder')} aria-label={app.t('ear.typeChord')} />
      <Button logId="ear.type_chord" size="sm" onclick={typeChord}>{app.t('ear.enter')}</Button>
      <Button logId="ear.next_chord" size="sm" variant="ghost" onclick={nextChord}>{app.t('ear.nextChord')}</Button>
    </form>
  {/if}

  <div class="row">
    <span class="muted small">{app.t(chords ? 'ear.playChordsHint' : 'ear.playNotesHint')}</span>
    <Button logId="ear.instrument_keys" size="sm" variant="ghost" pressed={instrument === 'keys'} onclick={() => (instrument = 'keys')}>{app.t('ear.keyboard')}</Button>
    <Button logId="ear.instrument_fretboard" size="sm" variant="ghost" pressed={instrument === 'fretboard'} onclick={() => (instrument = 'fretboard')}>{app.t('ear.fretboard')}</Button>
  </div>
  {#if instrument === 'keys'}
    <Keyboard low={36} octaves={3} logId="ear.keyboard" onnote={(m, on) => on && earInput.screen(m)} />
  {:else}
    <Fretboard
      tuningId={app.settings.instrument.tuningId}
      tuningNotes={findTuning(app.settings.instrument.tuningId)?.notes}
      logId="ear.fretboard" onposition={(_p, m, on) => on && earInput.screen(m)} />
  {/if}

  <div class="row">
    <Button logId="ear.clear_slot" variant="ghost" onclick={clearCurrent}>{app.t('ear.clear')}</Button>
    <Button logId="ear.submit_notes" variant="primary" disabled={!complete} onclick={submit}>{app.t('ear.check')}</Button>
  </div>
</div>

<style>
  .notes-answer {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  .slots {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .slot {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 64px;
    padding: var(--s-2) var(--s-3);
    border: 1px solid var(--c-border);
    border-radius: var(--r-md);
    background: var(--c-surface2);
    color: var(--c-text);
    cursor: pointer;
  }
  .slot.current {
    border-color: var(--c-accent);
    box-shadow: 0 0 0 2px var(--c-accent);
  }
  .slot.filled .mono {
    font-weight: 600;
  }
  .n {
    font-size: var(--fs-xs);
  }
  .palette {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    flex-wrap: wrap;
  }
  .chord {
    font: inherit;
    padding: var(--s-2);
    border: 1px solid var(--c-border);
    border-radius: var(--r-sm);
    background: var(--c-surface);
    color: var(--c-text);
    min-width: 200px;
  }
  .small {
    font-size: var(--fs-sm);
  }
</style>
