<script lang="ts">
  import type { Snippet } from 'svelte';
  import { track } from '../log';

  interface Props {
    /** Stable id for the activity log (D-16). */
    logId: string;
    variant?: 'primary' | 'secondary' | 'ghost';
    size?: 'sm' | 'md' | 'lg';
    disabled?: boolean;
    title?: string;
    ariaLabel?: string;
    pressed?: boolean;
    onclick?: (e: MouseEvent) => void;
    children: Snippet;
  }

  let {
    logId,
    variant = 'secondary',
    size = 'md',
    disabled = false,
    title,
    ariaLabel,
    pressed,
    onclick,
    children,
  }: Props = $props();

  function handle(e: MouseEvent) {
    track('ui.click', { id: logId });
    onclick?.(e);
  }
</script>

<button
  type="button"
  class="btn {variant} {size}"
  {disabled}
  {title}
  aria-label={ariaLabel}
  aria-pressed={pressed}
  onclick={handle}
>
  {@render children()}
</button>

<style>
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--s-2);
    border-radius: var(--r-pill);
    border: 1px solid transparent;
    cursor: pointer;
    white-space: nowrap;
    transition:
      background 120ms,
      border-color 120ms;
  }
  .sm {
    height: 26px;
    padding: 0 var(--s-3);
    font-size: var(--fs-sm);
  }
  .md {
    height: 32px;
    padding: 0 var(--s-4);
  }
  .lg {
    height: 44px;
    padding: 0 var(--s-5);
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  .primary {
    background: var(--c-accent);
    color: var(--c-on-accent);
    font-weight: 600;
  }
  .primary:hover:not(:disabled) {
    filter: brightness(1.06);
  }
  .secondary {
    background: var(--c-surface);
    border-color: var(--c-control-border);
  }
  .secondary:hover:not(:disabled),
  .ghost:hover:not(:disabled) {
    background: var(--c-surface3);
  }
  .ghost {
    background: transparent;
  }
  [aria-pressed='true'] {
    background: var(--c-surface3);
    border-color: var(--c-control-border);
  }
  .btn:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
