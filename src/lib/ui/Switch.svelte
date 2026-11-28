<script lang="ts">
  import { track } from '../log';

  interface Props {
    logId: string;
    label: string;
    checked: boolean;
    onchange: (v: boolean) => void;
  }

  let { logId, label, checked, onchange }: Props = $props();

  function toggle() {
    track('ui.change', { id: logId, from: checked, to: !checked });
    onchange(!checked);
  }
</script>

<button type="button" role="switch" aria-checked={checked} aria-label={label} onclick={toggle}>
  <span class="knob"></span>
</button>

<style>
  button {
    position: relative;
    width: 40px;
    height: 22px;
    border-radius: var(--r-pill);
    border: 1px solid var(--c-control-border);
    background: var(--c-surface3);
    cursor: pointer;
    padding: 0;
    transition: background 120ms;
  }
  button[aria-checked='true'] {
    background: var(--c-accent);
    border-color: var(--c-accent);
  }
  .knob {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--c-surface);
    box-shadow: 0 1px 2px var(--c-shadow);
    transition: transform 120ms;
  }
  button[aria-checked='true'] .knob {
    transform: translateX(18px);
  }
</style>
