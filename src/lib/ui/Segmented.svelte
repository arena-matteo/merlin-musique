<script lang="ts" generics="T extends string | number">
  import { track } from '../log';

  interface Props {
    logId: string;
    label: string;
    options: Array<{ value: T; label: string }>;
    value: T;
    onchange: (v: T) => void;
  }

  let { logId, label, options, value, onchange }: Props = $props();

  function select(v: T) {
    if (v === value) return;
    track('ui.change', { id: logId, from: value, to: v });
    onchange(v);
  }

  function onkeydown(e: KeyboardEvent) {
    const i = options.findIndex((o) => o.value === value);
    let j = i;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') j = (i + 1) % options.length;
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') j = (i - 1 + options.length) % options.length;
    else return;
    e.preventDefault();
    select(options[j]!.value);
    const group = e.currentTarget as HTMLElement;
    queueMicrotask(() => group.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
  }
</script>

<div class="seg" role="radiogroup" aria-label={label} tabindex="-1" {onkeydown}>
  {#each options as o (o.value)}
    <button
      type="button"
      role="radio"
      aria-checked={o.value === value}
      tabindex={o.value === value ? 0 : -1}
      onclick={() => select(o.value)}>{o.label}</button
    >
  {/each}
</div>

<style>
  .seg {
    display: inline-flex;
    padding: 2px;
    gap: 2px;
    background: var(--c-surface3);
    border-radius: var(--r-pill);
    border: 1px solid var(--c-control-border);
  }
  button {
    border: 0;
    background: transparent;
    padding: 0 var(--s-3);
    height: 26px;
    border-radius: var(--r-pill);
    cursor: pointer;
    font-size: var(--fs-sm);
  }
  button[aria-checked='true'] {
    background: var(--c-surface);
    box-shadow: 0 1px 2px var(--c-shadow);
    font-weight: 600;
  }
</style>
