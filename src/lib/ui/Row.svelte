<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    label: string;
    help?: string;
    forId?: string;
    children: Snippet;
  }

  let { label, help, forId, children }: Props = $props();
</script>

<div class="row">
  <div class="text">
    {#if forId}<label for={forId}>{label}</label>{:else}<span class="label">{label}</span>{/if}
    {#if help}<p class="help muted">{help}</p>{/if}
  </div>
  <div class="control">{@render children()}</div>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-5);
    padding: var(--s-3) 0;
    border-bottom: 1px solid var(--c-border);
  }
  .row:last-child {
    border-bottom: 0;
  }
  .text {
    min-width: 0;
    max-width: 52ch;
  }
  label,
  .label {
    font-weight: 500;
  }
  .help {
    font-size: var(--fs-sm);
    margin-top: 2px;
  }
  .control {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    flex-shrink: 0;
  }
</style>
