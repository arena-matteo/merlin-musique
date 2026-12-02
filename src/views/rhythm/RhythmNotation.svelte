<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import type { Material } from '../../lib/exercises/types';
  import Staff from '../../lib/notation/Staff.svelte';
  import { countWords } from '../../lib/rhythm/counting';
  import { pulseSixteenths, rhythmGrid, rhythmStaff, writtenBeats } from '../../lib/rhythm/notation';

  interface Props {
    material: Material;
    /** beat of the material being played (count-in excluded), -1 = none */
    beat?: number;
    /** fractional position in material beats (count-in excluded) for a smooth staff playhead; -1 = none */
    pos?: number;
    /** show the rhythm (false = only the empty beat grid, e.g. listen and repeat) */
    showRhythm?: boolean;
  }

  let { material, beat = -1, pos = -1, showRhythm = true }: Props = $props();

  const staff = $derived(showRhythm ? rhythmStaff(material) : null);
  const grid = $derived(rhythmGrid(material));
  /** swung 8ths/16ths are written straight: say how they are played */
  const swingNote = $derived(
    !showRhythm
      ? null
      : material.feel === 'swing8' || material.feel === 'swing'
        ? app.t('rhythm.swingNote', countWords(app.settings.counting.style))
        : material.feel === 'swing16'
          ? app.t('rhythm.swing16Note')
          : null,
  );
  const muted = $derived(new Set((material.extra?.['mutedBars'] as number[] | undefined) ?? []));

  /** position → bar and 16th inside the bar, for the staff playhead (moves with the notes, swing included) */
  const playhead = $derived.by(() => {
    const at = pos >= 0 ? pos : beat;
    if (!staff || at < 0) return null;
    const p16 = pulseSixteenths(staff.timeSig);
    let left = writtenBeats(at, material.feel, material.swing);
    for (let bar = 0; bar < grid.length; bar++) {
      const n = grid[bar]!.length;
      if (left < n) return { bar, at: left * p16 };
      left -= n;
    }
    return null;
  });

  function beatIndex(bar: number, b: number): number {
    let at = 0;
    for (let i = 0; i < bar; i++) at += grid[i]!.length;
    return at + b;
  }
</script>

{#if swingNote}
  <p class="swing muted">{swingNote}</p>
{/if}
{#if staff}
  <Staff
    layout="treble"
    timeSig={staff.timeSig}
    grouping={staff.grouping}
    measures={staff.measures}
    {playhead}
    label={app.t('rhythm.notationGrid')}
  />
{:else}
  <div class="grid" role="img" aria-label={app.t('rhythm.notationGrid')}>
    {#each grid as bar, bi (bi)}
      <div class="bar" class:muted={muted.has(bi)}>
        {#each bar as hits, b (b)}
          <div class="beat" class:now={beatIndex(bi, b) === beat}>
            <span class="num">{b + 1}</span>
            {#if showRhythm}
              {#each hits as f (f)}
                <span class="hit" style="left: {f * 100}%"></span>
              {/each}
            {/if}
          </div>
        {/each}
      </div>
    {/each}
  </div>
{/if}

<style>
  .swing {
    font-size: var(--fs-sm);
    margin: 0 0 var(--s-1);
  }
  .grid {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-3);
  }
  .bar {
    display: flex;
    border: 1px solid var(--c-border);
    border-radius: var(--r-sm);
    background: var(--c-surface2);
  }
  .bar.muted {
    border-style: dashed;
    background: transparent;
  }
  .beat {
    position: relative;
    width: 64px;
    height: 40px;
    border-right: 1px solid var(--c-border);
  }
  .beat:last-child {
    border-right: none;
  }
  .beat.now {
    background: var(--c-surface3);
  }
  .num {
    position: absolute;
    top: 2px;
    left: 4px;
    font-size: var(--fs-xs);
    color: var(--c-text-muted);
  }
  .hit {
    position: absolute;
    bottom: 8px;
    width: 10px;
    height: 10px;
    margin-left: 2px;
    border-radius: 50%;
    background: var(--c-text);
  }
</style>
