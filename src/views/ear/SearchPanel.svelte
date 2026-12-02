<!--
  "Cerca sullo strumento" (owner, 2026-12-02): while answering, play on your instrument
  (microphone), on MIDI or on the on-screen keyboard to search; the panel says what you
  played compared with the exercise — interval from its first note, or degree in the
  key — at help 3–2, only the notes at help 1, nothing at 0. It is not the answer.
-->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { app } from '../../lib/app.svelte';
  import type { Item } from '../../lib/exercises/types';
  import { earInput } from '../../lib/ear/earInput.svelte';
  import { showMidi } from '../../lib/ear/answers';
  import { degreeOf, firstNote, intervalFrom, searchShows } from '../../lib/ear/guided';
  import { parseNote } from '../../lib/theory/notes';

  interface Props {
    item: Item;
    help: number;
  }

  let { item, help }: Props = $props();

  const shows = $derived(searchShows(help));
  const naming = $derived(app.settings.noteNaming);
  const key = $derived(item.material.key);
  const isInterval = $derived(item.kind === 'interval_identify' || item.kind === 'interval_compare');
  const ref = $derived(isInterval ? firstNote(item.material.notes) : null);
  const tonicPc = $derived.by(() => {
    const n = key ? parseNote(key) : null;
    if (!n) return null;
    const pc: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
    return (pc[n.letter]! + n.accidental + 12) % 12;
  });
  let played = $state<number[]>([]);

  const off = earInput.onNote((n) => {
    played = [...played.slice(-5), n.midi];
  });
  onDestroy(off);

  function label(midi: number): string {
    if (shows !== 'names') return '';
    if (ref !== null) {
      const f = intervalFrom(ref, midi);
      let s = app.t(`ear.ivl.${f.id as 'P5'}`);
      if (f.octaves > 0) s += ' ' + app.t('ear.plusOctaves', { n: f.octaves });
      if (f.below) s += ' ' + app.t('ear.below');
      return s;
    }
    if (item.kind === 'scale_degree_identify' && tonicPc !== null) return app.t('ear.degreeIs', { degree: degreeOf(midi, tonicPc).replace('b', '♭').replace('#', '♯') });
    return '';
  }
</script>

{#if shows !== 'none'}
  <section class="search" aria-label={app.t('ear.search')}>
    <p class="small"><strong>{app.t('ear.search')}</strong> · <span class="muted">{app.t('ear.searchHint')}</span></p>
    {#if shows === 'names' && ref !== null}
      <p class="small muted">{app.t('ear.searchRef', { note: showMidi(ref, key, naming) })}</p>
    {/if}
    {#if played.length > 0}
      <ol class="found" aria-live="polite">
        {#each played as m, i (i)}
          <li class:last={i === played.length - 1}>
            <span class="mono">{showMidi(m, key, naming)}</span>
            {#if label(m)}<span class="what">{label(m)}</span>{/if}
          </li>
        {/each}
      </ol>
    {/if}
  </section>
{/if}

<style>
  .search {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding: var(--s-3);
    border-radius: var(--r-md);
    background: var(--c-surface2);
    border: 1px solid var(--c-border);
  }
  .found {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .found li {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: var(--s-1) var(--s-2);
    border: 1px solid var(--c-border);
    border-radius: var(--r-sm);
    opacity: 0.7;
  }
  .found li.last {
    opacity: 1;
    border-color: var(--c-accent);
  }
  .what {
    font-size: var(--fs-xs);
    color: var(--c-accent-text);
  }
  .small {
    font-size: var(--fs-sm);
    margin: 0;
  }
</style>
