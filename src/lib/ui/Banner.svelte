<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    tone?: 'info' | 'warn' | 'error';
    title: string;
    children?: Snippet;
    actions?: Snippet;
  }

  let { tone = 'info', title, children, actions }: Props = $props();
</script>

<div class="banner {tone}" role={tone === 'error' ? 'alert' : 'status'}>
  <div class="body">
    <strong>{title}</strong>
    {#if children}<div class="text">{@render children()}</div>{/if}
  </div>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</div>

<style>
  .banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-4);
    padding: var(--s-3) var(--s-4);
    border-radius: var(--r-md);
    border: 1px solid var(--c-border);
    border-left-width: 4px;
    background: var(--c-surface);
  }
  .info {
    border-left-color: var(--c-teal);
  }
  .warn {
    border-left-color: var(--c-accent);
  }
  .error {
    border-left-color: var(--c-danger);
  }
  .text {
    color: var(--c-text-muted);
    margin-top: 2px;
  }
  .actions {
    display: flex;
    gap: var(--s-2);
    flex-shrink: 0;
  }
</style>
