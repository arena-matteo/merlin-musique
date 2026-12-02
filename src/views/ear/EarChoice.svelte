<!--
  Ear choice items (interval, degree, chord quality / inversion / extension, voicing,
  progression): click an option, or — for intervals, degrees and chords — play the
  answer on MIDI, the on-screen keyboard, the voice or an instrument into the
  microphone (S8 answer model: the core reads the notes).
-->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { app } from '../../lib/app.svelte';
  import { track } from '../../lib/log';
  import { optionLabel, type AnswerSource, type Item, type PlayedNote, type UserAnswer } from '../../lib/exercises/types';
  import { earInput } from '../../lib/ear/earInput.svelte';
  import { CHORD_WINDOW_MS, showMidi } from '../../lib/ear/answers';
  import Button from '../../lib/ui/Button.svelte';
  import Keyboard from '../../lib/instruments/Keyboard.svelte';
  import EarControls from './EarControls.svelte';
  import GuideBadge from './GuideBadge.svelte';
  import SearchPanel from './SearchPanel.svelte';
  import * as api from '../../lib/exercises/api';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';
  import { LISTENABLE, candidateListens, eased } from '../../lib/ear/guided';

  interface Props {
    item: Item;
    onanswer: (a: UserAnswer) => void;
    /** guided practice level (addendum l): 3–2 practice, 1 one listen, 0 none */
    help?: number;
    /** the exercise has guided help */
    guided?: boolean;
  }

  let { item, onanswer, help = 0, guided = false }: Props = $props();
  const listenable = $derived(LISTENABLE.includes(item.kind));
  // svelte-ignore state_referenced_locally
  let listensLeft = $state(candidateListens(help));
  let hearing = $state<string | null>(null);

  /** play one option from the item's root */
  async function hear(id: string) {
    if (listensLeft <= 0 || hearing) return;
    await rhythmIO.stop();
    listensLeft -= 1;
    hearing = id;
    track('ear.candidate', { itemId: item.id, option: id, help, left: Number.isFinite(listensLeft) ? listensLeft : 'any' });
    try {
      const info = await api.itemListen(item.id, [id], 'candidates');
      await new Promise((r) => setTimeout(r, info.leadInMs + info.lengthMs));
    } catch (e) {
      track('ear.candidate_error', { itemId: item.id, error: JSON.stringify(e) }, 'warn');
    }
    hearing = null;
  }

  const PLAYABLE = ['interval_identify', 'scale_degree_identify', 'chord_quality_identify', 'chord_extension_identify', 'chord_inversion_identify'];
  const playable = $derived(PLAYABLE.includes(item.kind));
  const options = $derived(item.question.type === 'choice' ? item.question.options : []);
  const naming = $derived(app.settings.noteNaming);
  /** register band of an interval item (low / mid / high) */
  const band = $derived.by(() => {
    const r = item.material.extra?.['register'];
    return r === 'low' || r === 'mid' || r === 'high' ? r : null;
  });
  const isChord = $derived(item.kind.startsWith('chord_'));
  let notes = $state<PlayedNote[]>([]);
  let source = $state<AnswerSource>('screen');
  let showKeys = $state(false);

  const off = earInput.onNote((n, src) => {
    if (!playable) return;
    // a new attempt starts when a note comes long after the last one (MIDI / screen chords)
    const last = notes.at(-1);
    if (isChord && last && src !== 'voice' && src !== 'instrument' && n.startMs - notes[0]!.startMs > Math.max(CHORD_WINDOW_MS, 1500)) notes = [];
    if (!isChord && item.kind === 'scale_degree_identify') notes = [];
    if (item.kind === 'interval_identify' && notes.length >= 2) notes = [];
    notes = [...notes, n];
    source = src;
  });
  onDestroy(off);

  function submitPlayed() {
    if (notes.length === 0) return;
    track('ear.answer_played', { itemId: item.id, source, notes: notes.map((n) => n.midi) });
    onanswer({ type: 'played', source, slots: [notes] });
  }

  function choose(id: string) {
    onanswer({ type: 'choice', id });
  }
</script>

<div class="ear-choice">
  <GuideBadge {help} {guided} />
  <EarControls {item} eased={eased(help)} />
  {#if band}
    <p class="muted small">{app.t('ear.register', { band: app.t(`ear.registers.${band}`) })}</p>
  {/if}
  {#if listenable && listensLeft > 0}
    <div class="candidates" role="group" aria-label={app.t('ear.candidates')}>
      <span class="muted small">{Number.isFinite(listensLeft) ? app.t('ear.candidatesOnce') : app.t('ear.candidatesAny')}</span>
      {#each options as o (o.id)}
        <Button logId="ear.candidate" size="sm" variant="ghost" pressed={hearing === o.id} disabled={hearing !== null} onclick={() => hear(o.id)}>
          {app.t('ear.hear', { option: optionLabel(o, app.settings.language) })}
        </Button>
      {/each}
    </div>
  {/if}
  {#if guided}<SearchPanel {item} {help} />{/if}
  <div class="options" role="group" aria-label={app.t('rhythm.choose')}>
    {#each options as o (o.id)}
      <Button logId="exercise.choice" size="lg" onclick={() => choose(o.id)}>
        {optionLabel(o, app.settings.language)}
      </Button>
    {/each}
  </div>

  {#if playable}
    <section class="play" aria-label={app.t('ear.playAnswer')}>
      <div class="row">
        <span class="muted small">{app.t(isChord ? 'ear.playChordHint' : item.kind === 'interval_identify' ? 'ear.playIntervalHint' : 'ear.playDegreeHint')}</span>
        <Button logId="ear.show_keys" size="sm" variant="ghost" pressed={showKeys} onclick={() => (showKeys = !showKeys)}>{app.t('ear.screenKeyboard')}</Button>
      </div>
      {#if showKeys}
        <Keyboard low={48} octaves={2} logId="ear.keyboard" onnote={(m, on) => on && earInput.screen(m)} />
      {/if}
      {#if notes.length > 0}
        <div class="row">
          <span class="mono">{notes.map((n) => showMidi(n.midi, item.material.key, naming)).join(' · ')}</span>
          <Button logId="ear.send_played" variant="primary" size="sm" onclick={submitPlayed}>{app.t('ear.send')}</Button>
          <Button logId="ear.clear_played" variant="ghost" size="sm" onclick={() => (notes = [])}>{app.t('ear.clear')}</Button>
        </div>
      {/if}
    </section>
  {/if}
</div>

<style>
  .ear-choice {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  .options {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: var(--s-3);
  }
  .candidates {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    align-items: center;
  }
  .play {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--s-3);
    border: 1px dashed var(--c-border);
    border-radius: var(--r-md);
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    flex-wrap: wrap;
  }
  .small {
    font-size: var(--fs-sm);
  }
</style>
