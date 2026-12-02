<!--
  Guitar / bass fretboard, frets 0–12, highest string on top (like TAB). Notes are
  sounding pitch (the staff writes guitar and bass an octave up, C-52).
  `activeNotes` (MIDI) lights every position of the held notes; `activePositions`
  pins exact string/fret pairs (CR-03 guitar input). Arrow keys move, Enter/Space play.
  Props are documented in docs/COMPONENTS.md.
-->
<script lang="ts">
  import { app } from '../app.svelte';
  import { track } from '../log';
  import { noteName, spellMidi } from '../theory/notes';
  import { type Position, MAX_FRET, markerDots, midiAt, positionsOf, tuning } from './fretboard';
  import { label as t } from './labels';

  interface Props {
    tuningId?: string;
    /** open strings (low → high) when `tuningId` is a tuner id, to find the same tuning */
    tuningNotes?: string[];
    frets?: number;
    activeNotes?: number[];
    activePositions?: Position[];
    marked?: Position[];
    showNames?: boolean;
    logId?: string;
    onposition?: (p: Position, midi: number, on: boolean) => void;
  }

  let {
    tuningId = 'gtr-standard',
    tuningNotes,
    frets = MAX_FRET,
    activeNotes = [],
    activePositions = [],
    marked = [],
    showNames = false,
    logId = 'fretboard',
    onposition,
  }: Props = $props();

  const tun = $derived(tuning(tuningId, tuningNotes));
  const strings = $derived(Array.from({ length: tun.strings.length }, (_, i) => i + 1));
  const fretList = $derived(Array.from({ length: Math.min(frets, MAX_FRET) + 1 }, (_, i) => i));
  const lang = $derived(app.settings.language);
  const naming = $derived(app.settings.noteNaming);
  let focus = $state<Position>({ string: 1, fret: 0 });
  let el = $state<HTMLDivElement>();

  const key = (p: Position) => `${p.string}:${p.fret}`;
  const lit = $derived(new Set(activeNotes.flatMap((m) => positionsOf(tun, m, frets)).map(key)));
  const pinned = $derived(new Set(activePositions.map(key)));
  const marks = $derived(new Set(marked.map(key)));

  function aria(p: Position): string {
    const n = noteName(spellMidi(midiAt(tun, p)), naming, true);
    const where = p.fret === 0 ? t(lang, 'open') : t(lang, 'fret', p.fret);
    return `${t(lang, 'string', p.string)}, ${where}: ${n}`;
  }

  function play(p: Position, on: boolean, via: string) {
    const midi = midiAt(tun, p);
    if (on) track('fretboard.position', { id: logId, string: p.string, fret: p.fret, midi, via });
    onposition?.(p, midi, on);
  }

  function move(ds: number, df: number) {
    const s = Math.min(strings.length, Math.max(1, focus.string + ds));
    const f = Math.min(fretList.length - 1, Math.max(0, focus.fret + df));
    focus = { string: s, fret: f };
    queueMicrotask(() => el?.querySelector<HTMLElement>(`[data-pos="${key(focus)}"]`)?.focus());
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowRight') move(0, 1);
    else if (e.key === 'ArrowLeft') move(0, -1);
    else if (e.key === 'ArrowUp') move(-1, 0);
    else if (e.key === 'ArrowDown') move(1, 0);
    else if ((e.key === 'Enter' || e.key === ' ') && !e.repeat) play(focus, true, 'key');
    else return;
    e.preventDefault();
  }
</script>

<div
  class="fb"
  role="grid"
  aria-label="{t(lang, 'fretboard')} · {tun.label[lang]}"
  bind:this={el}
  {onkeydown}
  onkeyup={(e) => (e.key === 'Enter' || e.key === ' ') && play(focus, false, 'key')}
  tabindex="-1"
  style:--frets={fretList.length}
>
  {#each strings as s (s)}
    <div class="string" role="row">
      {#each fretList as f (f)}
        {@const p = { string: s, fret: f }}
        <button
          type="button"
          role="gridcell"
          class="pos"
          class:nut={f === 0}
          class:lit={lit.has(key(p))}
          class:pinned={pinned.has(key(p))}
          class:marked={marks.has(key(p))}
          data-pos={key(p)}
          tabindex={focus.string === s && focus.fret === f ? 0 : -1}
          aria-label={aria(p)}
          aria-selected={pinned.has(key(p)) || lit.has(key(p))}
          onpointerdown={() => {
            focus = p;
            play(p, true, 'pointer');
          }}
          onpointerup={() => play(p, false, 'pointer')}
        >
          {#if lit.has(key(p)) || pinned.has(key(p)) || marks.has(key(p))}
            <span class="dot">{showNames ? noteName(spellMidi(midiAt(tun, p)), naming) : ''}</span>
          {/if}
        </button>
      {/each}
    </div>
  {/each}
  <div class="markers" aria-hidden="true">
    {#each fretList as f (f)}
      <span>{markerDots(f) === 2 ? '••' : markerDots(f) === 1 ? '•' : ''}</span>
    {/each}
  </div>
</div>

<style>
  .fb {
    display: grid;
    gap: 0;
    width: 100%;
    user-select: none;
  }
  .string,
  .markers {
    display: grid;
    grid-template-columns: 0.7fr repeat(calc(var(--frets) - 1), 1fr);
  }
  .pos {
    position: relative;
    height: 26px;
    padding: 0;
    border: 0;
    border-right: 2px solid var(--c-control-border);
    background: linear-gradient(var(--c-text-muted), var(--c-text-muted)) center / 100% 1px no-repeat;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .pos.nut {
    border-right: 5px solid var(--c-text);
    background: transparent;
  }
  .dot {
    min-width: 18px;
    height: 18px;
    border-radius: 9px;
    font-size: 11px;
    line-height: 18px;
    padding: 0 3px;
    background: var(--c-surface3);
    color: var(--c-text);
    border: 1px solid var(--c-control-border);
  }
  .lit .dot {
    background: var(--c-accent);
    color: var(--c-on-accent);
    border-color: var(--c-accent);
    opacity: 0.75;
  }
  .pinned .dot {
    background: var(--c-accent);
    color: var(--c-on-accent);
    border-color: var(--c-accent);
    opacity: 1;
  }
  .marked .dot {
    border: 2px solid var(--c-teal);
  }
  .pos:focus-visible {
    outline: 3px solid var(--c-focus);
    outline-offset: -3px;
  }
  .markers span {
    text-align: center;
    color: var(--c-text-muted);
    font-size: 12px;
    height: 14px;
  }
</style>
