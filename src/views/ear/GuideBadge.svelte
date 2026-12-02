<!--
  Guided practice level (addendum l): three dots for the help left, and whether the
  answer counts (help 2–3 is practice).
-->
<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { MAX_HELP, isPractice } from '../../lib/ear/guided';

  interface Props {
    help: number;
    /** the exercise has guided help */
    guided: boolean;
  }

  let { help, guided }: Props = $props();
</script>

{#if guided}
  <p class="badge small" aria-live="polite">
    <span class="dots" aria-label={app.t('ear.helpLevel', { n: help })}>
      {#each Array.from({ length: MAX_HELP }, (_, i) => i) as i (i)}<span class="dot" class:on={i < help}></span>{/each}
    </span>
    {isPractice(help) ? app.t('ear.practice') : help === 1 ? app.t('ear.helpLittle') : app.t('ear.helpNone')}
  </p>
{/if}

<style>
  .badge {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    margin: 0;
    color: var(--c-text-muted);
  }
  .dots {
    display: inline-flex;
    gap: 3px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    border: 1px solid var(--c-accent);
  }
  .dot.on {
    background: var(--c-accent);
  }
  .small {
    font-size: var(--fs-sm);
  }
</style>
