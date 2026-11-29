<script lang="ts">
  import { onDestroy } from 'svelte';
  import Headphones from '@lucide/svelte/icons/headphones';
  import Square from '@lucide/svelte/icons/square';
  import { app } from '../app.svelte';
  import { track } from '../log';
  import { optionLabel, type Item, type UserAnswer } from '../exercises/types';
  import { rhythmIO } from '../rhythm/rhythmIO.svelte';
  import Button from '../ui/Button.svelte';

  interface Props {
    item: Item;
    onanswer: (a: UserAnswer) => void;
  }

  let { item, onanswer }: Props = $props();

  const options = $derived(item.question.type === 'choice' ? item.question.options : []);
  /** items with sound (groove, phrase) have something to listen to */
  const audible = $derived(Boolean(item.material.groove || item.material.notes?.length || item.material.chords?.length));
  let listens = $state(0);
  let playing = $state(false);

  async function listen() {
    if (playing) {
      await rhythmIO.stop();
      playing = false;
      return;
    }
    playing = true;
    listens += 1;
    track('exercise.listen', { itemId: item.id, listens });
    try {
      const p = await rhythmIO.play({ itemId: item.id });
      await p.ended;
    } catch (e) {
      track('exercise.play_error', { itemId: item.id, error: JSON.stringify(e) }, 'error');
    }
    playing = false;
  }

  // the first listen starts by itself
  $effect(() => {
    if (audible && listens === 0) void listen();
  });

  onDestroy(() => void rhythmIO.stop());
</script>

<div class="choice">
  {#if audible}
    <div>
      <Button logId="exercise.listen" onclick={listen} pressed={playing}>
        {#if playing}<Square size={14} aria-hidden="true" />{app.t('lesson.stop')}{:else}<Headphones
            size={15}
            aria-hidden="true"
          />{listens === 0 ? app.t('rhythm.listen') : app.t('rhythm.again')}{/if}
      </Button>
    </div>
  {/if}
  <div class="options" role="group" aria-label={app.t('rhythm.choose')}>
    {#each options as o (o.id)}
      <Button logId="exercise.choice" size="lg" onclick={() => onanswer({ type: 'choice', id: o.id })}>
        {optionLabel(o, app.settings.language)}
      </Button>
    {/each}
  </div>
</div>

<style>
  .choice {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  .options {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: var(--s-3);
  }
</style>
