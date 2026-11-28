<script lang="ts">
  import { app } from '../app.svelte';
</script>

<aside class="inspector" class:overlay={app.inspectorOverlay} aria-label={app.t('inspector.title')}>
  <h2 class="head">{app.t('inspector.title')}</h2>
  <div class="body">
    {#if app.inspector}
      {@render app.inspector()}
    {:else}
      <p class="muted">{app.t('inspector.empty')}</p>
    {/if}
  </div>
</aside>

<style>
  .inspector {
    width: 280px;
    flex-shrink: 0;
    background: var(--c-surface2);
    border-left: 1px solid var(--c-border);
    overflow-y: auto;
  }
  .inspector.overlay {
    position: absolute;
    right: 0;
    top: 0;
    bottom: 0;
    z-index: 10;
    box-shadow: -8px 0 24px var(--c-shadow);
  }
  .head {
    font-size: var(--fs-sm);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--c-text-muted);
    padding: var(--s-4) var(--s-4) var(--s-2);
  }
  .body {
    padding: 0 var(--s-4) var(--s-4);
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
</style>
