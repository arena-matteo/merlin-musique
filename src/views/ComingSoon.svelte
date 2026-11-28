<script lang="ts">
  import { app } from '../lib/app.svelte';
  import ViewIcon from '../lib/shell/ViewIcon.svelte';
  import type { ViewId } from '../lib/shell/views';

  let { view }: { view: ViewId } = $props();
</script>

<div class="soon">
  <ViewIcon {view} size={40} />
  <h2>{app.t('comingSoon.title')}</h2>
  <p class="muted">{app.t('comingSoon.body')}</p>
</div>

<style>
  .soon {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--s-3);
    text-align: center;
    padding: var(--s-5);
    color: var(--c-text-muted);
  }
  h2 {
    color: var(--c-text);
  }
</style>
