<script lang="ts">
  import { track } from '../log';

  interface Props {
    logId: string;
    label: string;
    value: number;
    min: number;
    max: number;
    step?: number;
    width?: string;
    onchange: (v: number) => void;
    id?: string;
  }

  let { logId, label, value, min, max, step = 1, width = '72px', onchange, id }: Props = $props();

  function commit(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    let v = Number(el.value);
    if (!Number.isFinite(v)) v = value;
    v = Math.min(max, Math.max(min, Math.round(v / step) * step));
    el.value = String(v);
    if (v !== value) {
      track('ui.change', { id: logId, from: value, to: v });
      onchange(v);
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') (e.currentTarget as HTMLInputElement).blur();
  }
</script>

<input
  {id}
  class="mono"
  type="number"
  aria-label={label}
  {min}
  {max}
  {step}
  {value}
  style:width
  onchange={commit}
  {onkeydown}
/>

<style>
  input {
    height: 30px;
    padding: 0 var(--s-2);
    border-radius: var(--r-sm);
    border: 1px solid var(--c-control-border);
    background: var(--c-surface);
    text-align: right;
    user-select: text;
  }
</style>
