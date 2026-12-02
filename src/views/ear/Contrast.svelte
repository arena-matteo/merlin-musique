<!--
  After a wrong answer (addendum l, always on): the given option, then the right one,
  from the same root — "this is what you chose, this is what it was".
-->
<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { app } from '../../lib/app.svelte';
  import { track } from '../../lib/log';
  import * as api from '../../lib/exercises/api';
  import { optionLabel, type Item, type Score, type UserAnswer } from '../../lib/exercises/types';
  import { LISTENABLE } from '../../lib/ear/guided';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';
  import Button from '../../lib/ui/Button.svelte';

  interface Props {
    item: Item;
    score: Score;
    answer: UserAnswer | null;
  }

  let { item, score, answer }: Props = $props();

  const options = $derived(item.question.type === 'choice' ? item.question.options : []);
  const expected = $derived(score.expected.type === 'choice' ? String(score.expected['id']) : null);
  const given = $derived.by(() => {
    if (answer?.type === 'choice') return answer.id;
    const read = score.details['read'] as UserAnswer | undefined;
    return read?.type === 'choice' ? read.id : null;
  });
  const usable = $derived(
    !score.correct && LISTENABLE.includes(item.kind) && expected !== null && given !== null && given !== expected && options.some((o) => o.id === given),
  );
  const label = (id: string) => {
    const o = options.find((x) => x.id === id);
    return o ? optionLabel(o, app.settings.language) : id;
  };
  let playing = $state(false);

  async function play(via: string) {
    if (!usable || playing) return;
    await rhythmIO.stop();
    playing = true;
    track('ear.contrast', { itemId: item.id, given, expected, via });
    try {
      const info = await api.itemListen(item.id, [given!, expected!], 'contrast');
      await new Promise((r) => setTimeout(r, info.leadInMs + info.lengthMs));
    } catch (e) {
      track('ear.contrast_error', { itemId: item.id, error: JSON.stringify(e) }, 'warn');
    }
    playing = false;
  }

  onMount(() => void play('auto'));
  onDestroy(() => void api.stopPhrase().catch(() => {}));
</script>

{#if usable}
  <div class="contrast">
    <p class="small">{app.t('ear.contrast', { given: label(given!), expected: label(expected!) })}</p>
    <Button logId="ear.contrast_again" size="sm" variant="ghost" pressed={playing} onclick={() => play('button')}>{app.t('ear.contrastAgain')}</Button>
  </div>
{/if}

<style>
  .contrast {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    flex-wrap: wrap;
    margin-top: var(--s-3);
  }
  .small {
    font-size: var(--fs-sm);
    margin: 0;
  }
</style>
