<!--
  Lead-sheet row: chord symbols (Dm7, G13, F♯m7♭5) in boxes sized by duration, for
  progression exercises and the notebook header. `current` highlights the chord being
  played. Inside a Staff, symbols are drawn by the staff itself (prop `chords`).
-->
<script lang="ts">
  import { chordSymbol } from '../theory/notes';

  interface Props {
    /** symbol and length in beats */
    chords: Array<{ symbol: string; beats: number; numeral?: string }>;
    current?: number | null;
    showNumerals?: boolean;
    label: string;
  }

  let { chords, current = null, showNumerals = false, label }: Props = $props();
</script>

<ol class="row" aria-label={label}>
  {#each chords as c, i (i)}
    <li class:current={i === current} style:flex-grow={c.beats} aria-current={i === current ? 'step' : undefined}>
      <span class="sym">{chordSymbol(c.symbol)}</span>
      {#if showNumerals && c.numeral}<span class="num">{c.numeral}</span>{/if}
    </li>
  {/each}
</ol>

<style>
  .row {
    display: flex;
    gap: 2px;
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    flex-basis: 0;
    min-width: 3.5em;
    padding: var(--s-2) var(--s-3);
    border-left: 2px solid var(--c-border);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  li.current {
    border-left-color: var(--c-accent);
    background: var(--c-surface2);
  }
  .sym {
    font-weight: 600;
    font-size: var(--fs-lg, 1.1rem);
  }
  .num {
    color: var(--c-text-muted);
    font-size: var(--fs-sm);
  }
</style>
