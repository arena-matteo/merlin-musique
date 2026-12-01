<!--
  Staff (EV-01, D-19): treble, bass or grand staff rendered with VexFlow (Bravura).
  Notes are given in sounding pitch; `writing` = guitar/bass writes them an octave up (C-52).
  `activeNotes` previews held MIDI notes as a chord after the last bar (CR-02/CR-03).
  `onpitch` makes the staff clickable: the note under the pointer (key signature applied).
  Props are documented in docs/COMPONENTS.md.
-->
<script lang="ts">
  import { track } from '../log';
  import { type Measure, type RenderResult, playheadBox, renderStaff, staveAt } from './render';
  import { type Clef, type InstrumentWriting, type StaffLayout, keySignature, pitchAtY } from './staff';
  import type { SpelledNote } from '../theory/notes';

  interface Props {
    layout?: StaffLayout;
    keySig?: string;
    timeSig?: string;
    grouping?: number[];
    measures?: Measure[];
    writing?: InstrumentWriting;
    activeNotes?: number[];
    playhead?: { bar: number; at: number } | null;
    /** chord symbols per bar (lead-sheet, e.g. "Dm7") */
    chords?: Array<{ bar: number; at: number; symbol: string }>;
    splitMidi?: number;
    label: string;
    logId?: string;
    onpitch?: (note: SpelledNote, clef: Clef, bar: number) => void;
  }

  let {
    layout = 'grand',
    keySig = 'C',
    timeSig = '4/4',
    grouping,
    measures = [{ notes: [] }],
    writing = 'concert',
    activeNotes = [],
    playhead = null,
    chords = [],
    splitMidi = 60,
    label,
    logId = 'staff',
    onpitch,
  }: Props = $props();

  let host = $state<HTMLDivElement>();
  let width = $state(600);
  let result = $state<RenderResult | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    if (!host) return;
    const ro = new ResizeObserver((e) => (width = Math.max(240, Math.floor(e[0]!.contentRect.width))));
    ro.observe(host);
    return () => ro.disconnect();
  });

  // VexFlow measures Bravura glyphs as text: draw only once the fonts are loaded,
  // otherwise note heads, stems and accidentals are placed with fallback metrics
  let fontsReady = $state(false);
  $effect(() => {
    if (typeof document === 'undefined' || !document.fonts) {
      fontsReady = true;
      return;
    }
    Promise.all([document.fonts.load('30px Bravura'), document.fonts.load('14px Academico')])
      .catch(() => {})
      .finally(() => (fontsReady = true));
  });

  $effect(() => {
    if (!host || !fontsReady) return;
    const css = getComputedStyle(host);
    const v = (n: string, f: string) => css.getPropertyValue(n).trim() || f;
    try {
      result = renderStaff(host, {
        layout,
        keySig,
        timeSig,
        grouping,
        measures,
        writing,
        activeNotes,
        // the playhead is an overlay moved every frame, not part of the drawing
        playhead: null,
        chords,
        splitMidi,
        width,
        colors: { text: v('--c-text', '#1d1c1a'), accent: v('--c-accent', '#b45309'), muted: v('--c-text-muted', '#57544e') },
      });
      error = null;
    } catch (e) {
      error = String(e);
      track('staff.render_error', { id: logId, error }, 'error');
    }
  });

  /** playhead overlay: moved without redrawing the staff (smooth at 60 fps) */
  const head = $derived.by(() => {
    if (!playhead || !result) return null;
    const [num, den] = timeSig.split('/').map(Number);
    return playheadBox(result.staves, playhead, { num: num || 4, den: den || 4, grouping });
  });

  function click(e: MouseEvent) {
    if (!onpitch || !result || !host) return;
    const svg = host.querySelector('svg');
    if (!svg) return;
    const r = svg.getBoundingClientRect();
    const g = staveAt(result.staves, e.clientX - r.left, e.clientY - r.top);
    if (!g) return;
    const note = pitchAtY(e.clientY - r.top - g.top, g.spacing, g.clef, keySignature(keySig));
    track('staff.pitch_click', { id: logId, clef: g.clef, bar: g.bar, note: `${note.letter}${note.accidental}${note.octave}` });
    onpitch(note, g.clef, g.bar);
  }

</script>

<figure class="staff" aria-label={label}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="host" bind:this={host} onclick={click} class:clickable={!!onpitch}></div>
  {#if head}
    <div class="playhead" aria-hidden="true" style:transform="translateX({head.x - 1}px)" style:top="{head.top}px" style:height="{head.height}px"></div>
  {/if}
  {#if error}<p class="err">{error}</p>{/if}
</figure>

<style>
  .staff {
    margin: 0;
    color: var(--c-text);
    position: relative;
  }
  .host {
    width: 100%;
    overflow: hidden;
  }
  .playhead {
    position: absolute;
    left: 0;
    width: 2px;
    background: var(--c-accent);
    pointer-events: none;
    will-change: transform;
  }
  .host.clickable {
    cursor: crosshair;
  }
  .host :global(svg) {
    display: block;
  }
  .host :global(.chord-symbol) {
    font-family: var(--font);
  }
  .err {
    color: var(--c-danger);
    font-size: var(--fs-sm);
  }
</style>
