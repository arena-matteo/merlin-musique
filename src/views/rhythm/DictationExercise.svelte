<script lang="ts">
  import { onDestroy } from 'svelte';
  import Headphones from '@lucide/svelte/icons/headphones';
  import Square from '@lucide/svelte/icons/square';
  import { app } from '../../lib/app.svelte';
  import { track } from '../../lib/log';
  import type { Item, UserAnswer } from '../../lib/exercises/types';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';
  import Button from '../../lib/ui/Button.svelte';

  interface Props {
    item: Item;
    onanswer: (a: UserAnswer) => void;
  }

  let { item, onanswer }: Props = $props();

  const q = $derived(item.question.type === 'slots' ? item.question : { steps: 16, stepsPerBeat: 4, bars: 1 });
  const perBar = $derived(Math.max(1, Math.round(q.steps / Math.max(1, q.bars))));
  let on = $state<Set<number>>(new Set());
  let playing = $state(false);
  let listens = $state(0);
  let leadBeats = $state(0);

  /** step being played now */
  const now = $derived.by(() => {
    if (!rhythmIO.playing || rhythmIO.pos < leadBeats) return -1;
    return Math.floor((rhythmIO.pos - leadBeats) * q.stepsPerBeat) % q.steps;
  });

  async function listen() {
    if (playing) {
      await rhythmIO.stop();
      playing = false;
      return;
    }
    playing = true;
    listens += 1;
    track('rhythm.dictation_listen', { itemId: item.id, listens });
    try {
      const p = await rhythmIO.play({ itemId: item.id });
      leadBeats = Math.round(p.info.leadInMs / p.info.beatMs);
      await p.ended;
    } catch (e) {
      track('rhythm.play_error', { itemId: item.id, error: JSON.stringify(e) }, 'error');
    }
    playing = false;
  }

  function toggle(step: number) {
    const next = new Set(on);
    if (next.has(step)) next.delete(step);
    else next.add(step);
    on = next;
    track('rhythm.dictation_toggle', { itemId: item.id, step, on: next.has(step) });
  }

  function check() {
    void rhythmIO.stop();
    onanswer({ type: 'slots', slots: [...on].sort((a, b) => a - b) });
  }

  onDestroy(() => void rhythmIO.stop());
</script>

<div class="dict">
  <p class="muted">{app.t('rhythm.dictationHelp')}</p>
  <div>
    <Button logId="rhythm.dictation_listen" onclick={listen} pressed={playing}>
      {#if playing}<Square size={14} aria-hidden="true" />{app.t('lesson.stop')}{:else}<Headphones
          size={15}
          aria-hidden="true"
        />{listens === 0 ? app.t('rhythm.listen') : app.t('rhythm.again')}{/if}
    </Button>
  </div>
  <div class="bars" role="group" aria-label={app.t('rhythm.dictationGrid')}>
    {#each Array.from({ length: q.bars }, (_, b) => b) as bar (bar)}
      <div class="bar" style="grid-template-columns: repeat({perBar}, 1fr)">
        {#each Array.from({ length: perBar }, (_, s) => bar * perBar + s) as step (step)}
          <button
            type="button"
            class="cell"
            class:on={on.has(step)}
            class:beat={step % q.stepsPerBeat === 0}
            class:now={step === now}
            aria-pressed={on.has(step)}
            aria-label={app.t('rhythm.step', { bar: bar + 1, step: (step % perBar) + 1 })}
            onclick={() => toggle(step)}
          >
            {#if step % q.stepsPerBeat === 0}<span>{(step % perBar) / q.stepsPerBeat + 1}</span>{/if}
          </button>
        {/each}
      </div>
    {/each}
  </div>
  <div>
    <Button logId="rhythm.dictation_check" variant="primary" onclick={check}>{app.t('lesson.check')}</Button>
  </div>
</div>

<style>
  .dict {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  .bars {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .bar {
    display: grid;
    gap: 3px;
  }
  .cell {
    height: 40px;
    border: 1px solid var(--c-control-border);
    border-radius: var(--r-sm);
    background: var(--c-surface);
    color: var(--c-text-muted);
    font: inherit;
    font-size: var(--fs-xs);
    cursor: pointer;
  }
  .cell.beat {
    background: var(--c-surface2);
  }
  .cell.on {
    background: var(--c-accent);
    color: var(--c-on-accent);
    border-color: var(--c-accent);
  }
  .cell.now {
    outline: 2px solid var(--c-teal);
  }
  .cell:focus-visible {
    outline: 2px solid var(--c-focus);
  }
</style>
