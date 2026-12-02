<!--
  Ear controls (SPEC §3.2): replay (R), slow 0.75× / 0.5× (S), arpeggiate (A), reference
  root (F), dry / groove (D). Keys work while no text field has the focus. Every use
  is logged (ear.control).
-->
<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Headphones from '@lucide/svelte/icons/headphones';
  import Square from '@lucide/svelte/icons/square';
  import { app } from '../../lib/app.svelte';
  import { track } from '../../lib/log';
  import type { Item } from '../../lib/exercises/types';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';
  import Button from '../../lib/ui/Button.svelte';

  interface Props {
    item: Item;
    /** play once when the item appears */
    autoplay?: boolean;
    /** guided practice, help 2–3: start without the groove and slower */
    eased?: boolean;
  }

  let { item, autoplay = true, eased = false }: Props = $props();

  const hasChords = $derived((item.material.chords?.length ?? 0) > 0);
  const hasGroove = $derived(Boolean(item.material.groove));
  // svelte-ignore state_referenced_locally
  let slow = $state(eased ? 0.75 : 1);
  let arpeggiate = $state(false);
  // svelte-ignore state_referenced_locally
  let dry = $state(eased);
  let playing = $state(false);
  let plays = $state(0);

  async function play(via: string, referenceRoot = false) {
    if (playing) {
      await rhythmIO.stop();
      playing = false;
      if (via === 'button') return;
    }
    playing = true;
    plays += 1;
    track('ear.play', { itemId: item.id, via, plays, slow, arpeggiate, dry, referenceRoot });
    try {
      const p = await rhythmIO.play({ itemId: item.id, options: { slow, arpeggiate, dry, referenceRoot } });
      await p.ended;
    } catch (e) {
      track('exercise.play_error', { itemId: item.id, error: JSON.stringify(e) }, 'error');
    }
    playing = false;
  }

  function control(what: 'replay' | 'slow' | 'arpeggiate' | 'root' | 'dry', via: string) {
    if (what === 'slow') slow = slow === 1 ? 0.75 : slow === 0.75 ? 0.5 : 1;
    if (what === 'arpeggiate') arpeggiate = !arpeggiate;
    if (what === 'dry') dry = !dry;
    track('ear.control', { itemId: item.id, control: what, via, slow, arpeggiate, dry });
    void play(via === 'key' ? 'key' : 'control', what === 'root');
  }

  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    if (e.repeat || e.ctrlKey || e.metaKey || e.altKey) return;
    if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable)) return;
    const map: Record<string, 'replay' | 'slow' | 'arpeggiate' | 'root' | 'dry'> = { r: 'replay', s: 'slow', a: 'arpeggiate', f: 'root', d: 'dry' };
    const what = map[e.key.toLowerCase()];
    if (!what || (what === 'arpeggiate' && !hasChords) || (what === 'dry' && !hasGroove)) return;
    e.preventDefault();
    control(what, 'key');
  }

  onMount(() => {
    window.addEventListener('keydown', onKey);
    if (autoplay) void play('auto');
  });
  onDestroy(() => {
    window.removeEventListener('keydown', onKey);
    void rhythmIO.stop();
  });
</script>

<div class="controls" role="group" aria-label={app.t('ear.controls')}>
  <Button logId="ear.replay" onclick={() => play('button')} pressed={playing}>
    {#if playing}<Square size={14} aria-hidden="true" />{app.t('lesson.stop')}{:else}<Headphones size={15} aria-hidden="true" />{plays === 0
        ? app.t('rhythm.listen')
        : app.t('ear.replay')}{/if}
    <kbd>R</kbd>
  </Button>
  <Button logId="ear.slow" size="sm" variant="ghost" pressed={slow < 1} onclick={() => control('slow', 'button')}>
    {slow === 1 ? app.t('ear.slow') : app.t('ear.slowAt', { x: slow })}<kbd>S</kbd>
  </Button>
  {#if hasChords}
    <Button logId="ear.arpeggiate" size="sm" variant="ghost" pressed={arpeggiate} onclick={() => control('arpeggiate', 'button')}>
      {app.t('ear.arpeggiate')}<kbd>A</kbd>
    </Button>
  {/if}
  <Button logId="ear.root" size="sm" variant="ghost" onclick={() => control('root', 'button')}>
    {app.t('ear.root')}<kbd>F</kbd>
  </Button>
  {#if hasGroove}
    <Button logId="ear.dry" size="sm" variant="ghost" pressed={dry} onclick={() => control('dry', 'button')}>
      {dry ? app.t('ear.dry') : app.t('ear.groove')}<kbd>D</kbd>
    </Button>
  {/if}
</div>

<style>
  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    align-items: center;
  }
  kbd {
    font-family: var(--font-mono);
    font-size: var(--fs-xs);
    padding: 0 4px;
    margin-left: var(--s-1);
    border: 1px solid var(--c-border);
    border-radius: var(--r-sm);
    color: var(--c-text-muted);
  }
</style>
