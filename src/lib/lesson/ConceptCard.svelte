<script lang="ts">
  import { onDestroy } from 'svelte';
  import Headphones from '@lucide/svelte/icons/headphones';
  import Square from '@lucide/svelte/icons/square';
  import { app } from '../app.svelte';
  import { track } from '../log';
  import { localized, type ExerciseView, type Item, type UserAnswer } from '../exercises/types';
  import { rhythmIO } from '../rhythm/rhythmIO.svelte';
  import { restyleCounts } from '../rhythm/counting';
  import Button from '../ui/Button.svelte';

  interface Props {
    item: Item;
    exercise: ExerciseView | null;
    onanswer: (a: UserAnswer) => void;
  }

  let { item, exercise, onanswer }: Props = $props();
  // count lines in the text follow the counting style («1 trip let» → «ta ki ta» in Konnakol)
  const body = $derived(restyleCounts(localized(exercise?.body, app.settings.language), app.settings.counting.style));
  const audible = $derived(Boolean(item.material.groove || item.material.notes?.length || item.material.chords?.length));
  let playing = $state(false);

  async function listen() {
    if (playing) {
      await rhythmIO.stop();
      playing = false;
      return;
    }
    playing = true;
    track('concept.listen', { itemId: item.id });
    try {
      const p = await rhythmIO.play({ itemId: item.id });
      await p.ended;
    } catch (e) {
      track('concept.play_error', { itemId: item.id, error: JSON.stringify(e) }, 'error');
    }
    playing = false;
  }

  onDestroy(() => void rhythmIO.stop());
</script>

<div class="card">
  {#if body}<p class="body">{body}</p>{/if}
  <div class="actions">
    {#if audible}
      <Button logId="concept.listen" onclick={listen} pressed={playing}>
        {#if playing}<Square size={14} aria-hidden="true" />{app.t('lesson.stop')}{:else}<Headphones
            size={15}
            aria-hidden="true"
          />{app.t('lesson.conceptListen')}{/if}
      </Button>
    {/if}
    <Button
      logId="concept.continue"
      variant="primary"
      onclick={() => {
        void rhythmIO.stop();
        onanswer({ type: 'done' });
      }}>{app.t('lesson.continue')}</Button
    >
  </div>
</div>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  .body {
    font-size: var(--fs-lg);
    line-height: 1.5;
    max-width: 60ch;
  }
  .actions {
    display: flex;
    gap: var(--s-3);
  }
</style>
