<script lang="ts">
  import { track } from '../log';

  interface Props {
    logId: string;
    label: string;
    options: Array<{ value: string; label: string }>;
    value: string;
    onchange: (v: string) => void;
    id?: string;
  }

  let { logId, label, options, value, onchange, id }: Props = $props();

  function change(e: Event) {
    const v = (e.currentTarget as HTMLSelectElement).value;
    track('ui.change', { id: logId, from: value, to: v });
    onchange(v);
  }
</script>

<select {id} aria-label={label} {value} onchange={change}>
  {#each options as o (o.value)}
    <option value={o.value}>{o.label}</option>
  {/each}
</select>

<style>
  select {
    height: 30px;
    min-width: 180px;
    max-width: 320px;
    padding: 0 var(--s-3);
    border-radius: var(--r-sm);
    border: 1px solid var(--c-control-border);
    background: var(--c-surface);
  }
</style>
