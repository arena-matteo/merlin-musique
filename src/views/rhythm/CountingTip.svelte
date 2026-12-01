<script lang="ts">
  import { onMount } from 'svelte';
  import Mic from '@lucide/svelte/icons/mic';
  import { app } from '../../lib/app.svelte';
  import { track } from '../../lib/log';
  import type { Item } from '../../lib/exercises/types';
  import type { MessageKey } from '../../lib/i18n';
  import { countingTip, countWords, followPos, fromOne, shapesFor, tokenAt } from '../../lib/rhythm/counting';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';
  import { findOneInfo, helpOf, realCountShown, realPulse } from '../../lib/rhythm/findOne';

  interface Props {
    item: Item;
  }

  let { item }: Props = $props();

  const style = $derived(app.settings.counting.style);
  /** syllables of the chosen style named in the texts («ta ki ta» instead of «1 trip let») */
  const words = $derived(countWords(style));
  const tip = $derived(countingTip(item, style));

  /** the bars being played: the count-along's own bars, or the item's */
  const barPulses = $derived.by(() => {
    if (tip && rhythmIO.playing && rhythmIO.playing.countBars > 0) return shapesFor(tip, rhythmIO.playing.countBars);
    const bp = item.material.extra?.['barPulses'];
    if (Array.isArray(bp) && bp.length > 0) return bp as number[];
    const per = tip?.bars?.[0]?.length ?? 4;
    return Array.from({ length: Math.max(1, item.material.bars ?? 1) }, () => per);
  });

  const leadBeats = $derived(rhythmIO.playing ? Math.round(rhythmIO.playing.info.leadInMs / rhythmIO.playing.info.beatMs) : 0);
  const countingAlong = $derived((rhythmIO.playing?.countBars ?? 0) > 0);
  const inCountIn = $derived(rhythmIO.playing !== null && rhythmIO.beat >= 0 && rhythmIO.beat < leadBeats);
  // find the one with help (owner addendum e): the line follows the real "1" in the listening bars
  const findOne = $derived(findOneInfo(item));
  const helpLevel = $derived(helpOf(app.settings.counting.findOneHelp, item.material.meter).level);
  const realCount = $derived(findOne !== null && rhythmIO.playing !== null && !countingAlong && realCountShown(helpLevel, rhythmIO.pos, findOne));
  const live = $derived(countingAlong || inCountIn || realCount);
  /** count-along or groove listening in a tap exercise: the exercise has not started yet */
  const practice = $derived(
    countingAlong || (rhythmIO.playing !== null && !rhythmIO.armed && ['read_and_tap', 'listen_and_repeat', 'hold_time', 'find_the_one'].includes(item.kind)),
  );
  /** the learner's "1" in phrase beats: last tap (find the one) or last mark (identify meter) */
  let marked = $state<number | null>(null);
  let lastLength = $state<number | null>(null);
  const tapOne = $derived.by(() => {
    const p = rhythmIO.playing;
    const last = rhythmIO.taps[rhythmIO.taps.length - 1];
    if (!p || !last || p.countBars > 0) return null;
    return (last.t - p.start) / p.info.beatMs;
  });
  // a new phrase forgets the old marks
  $effect(() => {
    void rhythmIO.playing;
    marked = null;
    lastLength = null;
  });

  const pos = $derived.by(() => {
    if (!tip?.bars || !rhythmIO.playing) return null;
    // the count-along has its own accented 1: follow it in every mode
    if (tip.mode === 'playback' || countingAlong) return followPos(rhythmIO.pos, leadBeats, barPulses, tip.bars.length);
    if (tip.mode === 'taps' && realCount && findOne) return { bar: 0, ...realPulse(rhythmIO.pos, findOne) };
    if (tip.mode === 'taps') {
      const f = fromOne(rhythmIO.pos, tapOne, tip.bars[0]!.length);
      return f ? { bar: 0, pulse: f.pulse, frac: f.frac } : null;
    }
    return null;
  });

  /** identify meter: pulses since the learner's mark */
  const counter = $derived(tip?.mode === 'counter' && rhythmIO.playing ? fromOne(rhythmIO.pos, marked, 1_000_000) : null);
  const counterCells = $derived(Array.from({ length: Math.min(16, Math.max(8, (counter?.count ?? 0) + 1)) }, (_, i) => i + 1));

  function markOne() {
    if (!rhythmIO.playing || rhythmIO.pos < 0) return;
    const now = rhythmIO.pos;
    if (marked !== null) lastLength = Math.round(now - marked);
    marked = now;
    track('counting.mark_one', { itemId: item.id, pulsesSinceLast: lastLength });
  }

  let open = $state(true);
  let logged = true;

  onMount(() => {
    if (!tip) return;
    track('counting.tip_shown', { itemId: item.id, kind: tip.kind, style, sub: tip.sub, groups: tip.groups, swing: tip.swing });
  });
</script>

{#if tip}
  <details class="tip" class:live bind:open ontoggle={() => {
      // the browser also fires toggle when the box first renders open: log only real changes
      if (open !== logged) track('counting.tip_toggle', { itemId: item.id, open });
      logged = open;
    }}>
    <summary><Mic size={14} aria-hidden="true" />{app.t('counting.title')}</summary>

    {#if live}
      {#if practice}
        <p class="practice">{app.t('counting.practiceOnly')}</p>
      {/if}
      <p class="say">{practice ? app.t('counting.sayAlongFirst') : app.t('counting.sayAlong')}</p>
    {/if}

    {#if tip.mode === 'taps' && rhythmIO.playing && !countingAlong && !realCount && tapOne === null}
      <p class="say">{app.t('counting.tapToStart')}</p>
    {/if}

    {#if tip.mode === 'counter'}
      <div class="counter">
        <button type="button" class="mark" disabled={!rhythmIO.playing} onclick={markOne}>{app.t('counting.markOne')}</button>
        <div class="cells mono" aria-live="off">
          {#each counterCells as n (n)}
            <span class="cell" class:now={counter !== null && counter.count + 1 === n}>{n}</span>
          {/each}
        </div>
      </div>
      <p class="muted small">
        {#if !rhythmIO.playing}{app.t('counting.counterIdle')}{:else if marked === null}{app.t('counting.counterHint')}{:else if lastLength !== null}{app.t(
            'counting.lastLength',
            { n: lastLength },
          )}{:else}{app.t('counting.counterAgain')}{/if}
      </p>
    {/if}

    {#if tip.bars}
      <div class="bars mono" class:big={live} aria-label={app.t('counting.count')}>
        {#each tip.bars as bar, b (b)}
          <span class="bar">
            {#each bar as pulse, i (i)}
              {@const here = pos?.bar === b && pos.pulse === i}
              {@const at = here && pos ? tokenAt(pos.frac, pulse.tokens.length) : -1}
              <span class="pulse" class:group={pulse.groupStart} class:here>
                {#each pulse.tokens as t, k (k)}<span class="tok" class:first={k === 0} class:silent={t.startsWith('(')} class:now={k === at}
                    >{t}</span
                  >{/each}
              </span>
            {/each}
          </span>
        {/each}
      </div>
      <p class="muted small">{app.t('counting.styleNote', { style: app.t(`settings.countingStyles.${style}` as MessageKey) })}</p>
    {/if}

    <p>{app.t(`counting.tips.${tip.kind}` as MessageKey, words)}</p>
    {#if tip.kind === 'find_the_one' || tip.kind === 'identify_meter'}
      <ol class="steps">
        {#each [1, 2, 3, 4] as n (n)}
          <li>{app.t(`counting.steps.${tip.kind}.s${n}` as MessageKey, words)}</li>
        {/each}
      </ol>
    {/if}
    {#if tip.swing === 'eighths'}<p>{app.t('counting.swing', words)}</p>{/if}
    {#if tip.swing === 'sixteenths'}<p>{app.t('counting.swing16', words)}</p>{/if}
    {#if tip.groups}<p>{app.t('counting.groups', { groups: tip.groups.join('+') })}</p>{/if}
    {#if tip.changing}<p>{app.t('counting.changing')}</p>{/if}
  </details>
{/if}

<style>
  .tip {
    border: 1px solid var(--c-border);
    border-radius: var(--r-md);
    background: var(--c-surface2);
    padding: var(--s-2) var(--s-3);
    font-size: var(--fs-sm);
  }
  .tip.live {
    border-color: var(--c-accent);
  }
  summary {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    cursor: pointer;
    font-weight: 600;
  }
  .tip[open] summary {
    margin-bottom: var(--s-2);
  }
  .tip p {
    margin: var(--s-1) 0 0;
  }
  .steps {
    margin: var(--s-1) 0 0;
    padding-left: 1.4em;
  }
  .steps li {
    margin-top: 2px;
  }
  .counter {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    flex-wrap: wrap;
  }
  .mark {
    font: inherit;
    font-weight: 600;
    padding: var(--s-1) var(--s-3);
    border-radius: var(--r-md);
    border: 1px solid var(--c-accent);
    background: var(--c-surface);
    color: var(--c-text);
    cursor: pointer;
  }
  .mark:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .cells {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    font-size: var(--fs-lg);
  }
  .cell {
    min-width: 1.6em;
    text-align: center;
    border-radius: 4px;
    color: var(--c-text-muted);
  }
  .cell:first-child {
    font-weight: 700;
    color: var(--c-text);
  }
  .cell.now {
    background: var(--c-accent);
    color: var(--c-on-accent);
  }
  .practice {
    display: inline-block;
    padding: 1px var(--s-2);
    border-radius: var(--r-pill);
    border: 1px solid var(--c-teal);
    color: var(--c-teal);
    font-size: var(--fs-xs);
    font-weight: 600;
  }
  .say {
    font-weight: 600;
    color: var(--c-accent-text);
  }
  .small {
    font-size: var(--fs-xs);
  }
  .bars {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2) var(--s-3);
    font-size: var(--fs-md, 1rem);
    transition: font-size 120ms ease-out;
  }
  .bars.big {
    font-size: var(--fs-xl, 1.4rem);
  }
  :global(.reduced-motion) .bars {
    transition: none;
  }
  .bar {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 2px;
    padding-right: var(--s-3);
    border-right: 1px solid var(--c-border);
  }
  .bar:last-child {
    border-right: none;
  }
  .pulse {
    display: inline-flex;
    gap: 2px;
    padding: 1px 3px;
    border-radius: var(--r-sm, 4px);
  }
  .pulse.here {
    background: var(--c-surface3, var(--c-surface));
  }
  .tok {
    padding: 0 3px;
    border-radius: 3px;
    color: var(--c-text-muted);
  }
  .tok.first {
    color: var(--c-text);
    font-weight: 600;
  }
  .pulse.group .tok.first {
    text-decoration: underline;
  }
  .tok.silent {
    opacity: 0.55;
  }
  .tok.now {
    background: var(--c-accent);
    color: var(--c-on-accent);
  }
</style>
