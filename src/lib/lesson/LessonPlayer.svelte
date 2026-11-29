<script lang="ts">
  import type { Snippet } from 'svelte';
  import ArrowLeft from '@lucide/svelte/icons/arrow-left';
  import { app } from '../app.svelte';
  import { localized, type Item, type UserAnswer } from '../exercises/types';
  import Button from '../ui/Button.svelte';
  import Banner from '../ui/Banner.svelte';
  import { player } from './player.svelte';
  import FeedbackPanel from './FeedbackPanel.svelte';
  import Summary from './Summary.svelte';

  interface Props {
    /** the module's view of one item; call `answer` once */
    itemView: Snippet<[Item, (a: UserAnswer) => void]>;
    /** shown instead of the item when set (e.g. first-run calibration) */
    gate?: Snippet<[Item]> | null;
    onclose: () => void;
  }

  let { itemView, gate = null, onclose }: Props = $props();
  const lang = $derived(app.settings.language);
  let lastAnswer = $state<UserAnswer | null>(null);

  function answer(a: UserAnswer) {
    lastAnswer = a;
    void player.submit(a);
  }
</script>

<div class="player">
  <header>
    <Button logId="lesson.back" variant="ghost" size="sm" onclick={onclose}>
      <ArrowLeft size={14} aria-hidden="true" />{app.t('lesson.back')}
    </Button>
    {#if player.lesson}
      <h2>{localized(player.lesson.title, lang)}</h2>
    {/if}
  </header>

  {#if player.lesson && player.steps.length > 0}
    <div
      class="progress"
      role="progressbar"
      aria-label={app.t('lesson.progressLabel')}
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={Math.round(player.progress * 100)}
    >
      <div class="fill" style="width: {player.progress * 100}%"></div>
    </div>
    {#if player.phase === 'item' || player.phase === 'feedback'}
      <p class="muted small">{app.t('lesson.progress', { n: player.index + 1, total: player.steps.length })}</p>
    {/if}
  {/if}

  {#if player.phase === 'loading'}
    <p class="muted">{app.t('lesson.loading')}</p>
  {:else if player.phase === 'error'}
    <Banner tone="error" title={app.t('lesson.error', { error: player.error ?? '' })}>
      {#snippet actions()}
        <Button logId="lesson.error_retry" size="sm" onclick={() => player.retry()}>{app.t('lesson.retry')}</Button>
      {/snippet}
    </Banner>
  {:else if player.phase === 'summary' && player.lesson && player.summary}
    <Summary lesson={player.lesson} summary={player.summary} saved={player.saved} onretry={() => player.retry()} {onclose} />
  {:else if player.item && player.exercise}
    <section class="item">
      <h3 class="prompt">{localized(player.exercise.prompt, lang)}</h3>
      {#if gate}
        {@render gate(player.item)}
      {:else if player.phase === 'item'}
        {#key player.item.id}
          {@render itemView(player.item, answer)}
        {/key}
      {:else if player.phase === 'feedback' && player.score}
        <FeedbackPanel
          item={player.item}
          exercise={player.exercise}
          score={player.score}
          answer={lastAnswer}
          messages={player.messages}
          oncontinue={() => player.next('button')}
        />
      {/if}
    </section>
  {:else if player.lesson && player.steps.length === 0}
    <p class="muted">{app.t('lesson.noItems')}</p>
  {/if}
</div>

<style>
  .player {
    max-width: 880px;
    margin: 0 auto;
    padding: var(--s-5);
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--s-3);
  }
  h2 {
    font-size: var(--fs-lg);
  }
  .progress {
    height: 6px;
    border-radius: var(--r-pill);
    background: var(--c-surface3);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--c-accent);
    transition: width 200ms ease-out;
  }
  :global(.reduced-motion) .fill {
    transition: none;
  }
  .item {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  .prompt {
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  .small {
    font-size: var(--fs-sm);
  }
</style>
