<!--
  Piano keyboard, 2–4 octaves. `activeNotes` (MIDI) lights the held keys (MIDI input,
  CR-02, or playback); `marked` shows targets/answers. Keyboard access: Tab into the
  keyboard, arrows move, Enter/Space play; with `computerKeys`, A W S E D F … play
  notes from `low` while focused. Props are documented in docs/COMPONENTS.md.
-->
<script lang="ts">
  import { app } from '../app.svelte';
  import { track } from '../log';
  import { noteName, spellMidi } from '../theory/notes';
  import { computerKeyToMidi, keyboardLayout, stepKey, whiteKeyCount } from './keyboard';
  import { label as t } from './labels';

  interface Props {
    low?: number;
    octaves?: 2 | 3 | 4;
    activeNotes?: number[];
    marked?: number[];
    showNames?: 'none' | 'c' | 'all';
    computerKeys?: boolean;
    logId?: string;
    onnote?: (midi: number, on: boolean) => void;
  }

  let {
    low = 48,
    octaves = 2,
    activeNotes = [],
    marked = [],
    showNames = 'c',
    computerKeys = false,
    logId = 'keyboard',
    onnote,
  }: Props = $props();

  const layout = $derived(keyboardLayout(low, octaves));
  const whites = $derived(whiteKeyCount(octaves));
  const high = $derived(low + octaves * 12);
  let focusMidi = $state(60);
  let held = new Set<number>();
  let el = $state<HTMLDivElement>();

  $effect(() => {
    if (focusMidi < low || focusMidi > high) focusMidi = low;
  });

  const lang = $derived(app.settings.language);
  const naming = $derived(app.settings.noteNaming);
  const nameOf = (m: number) => noteName(spellMidi(m), naming, true);

  function press(m: number, on: boolean, via: string) {
    if (on) held.add(m);
    else held.delete(m);
    if (on) track('keyboard.note', { id: logId, midi: m, via });
    onnote?.(m, on);
  }

  function focusKey(m: number) {
    focusMidi = m;
    queueMicrotask(() => el?.querySelector<HTMLElement>(`[data-midi="${m}"]`)?.focus());
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowRight' || e.key === 'ArrowUp') focusKey(stepKey(focusMidi, 1, low, high));
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') focusKey(stepKey(focusMidi, -1, low, high));
    else if (e.key === 'Home') focusKey(low);
    else if (e.key === 'End') focusKey(high);
    else if ((e.key === 'Enter' || e.key === ' ') && !e.repeat) press(focusMidi, true, 'key');
    else if (computerKeys && !e.repeat && !e.metaKey && !e.ctrlKey) {
      const m = computerKeyToMidi(e.key, low);
      if (m === null || m > high) return;
      press(m, true, 'computer-key');
    } else return;
    e.preventDefault();
  }

  function onkeyup(e: KeyboardEvent) {
    if (e.key === 'Enter' || e.key === ' ') press(focusMidi, false, 'key');
    else if (computerKeys) {
      const m = computerKeyToMidi(e.key, low);
      if (m !== null && held.has(m)) press(m, false, 'computer-key');
    }
  }

  const active = $derived(new Set(activeNotes));
  const marks = $derived(new Set(marked));
</script>

<div class="kb" role="toolbar" aria-orientation="horizontal" aria-label={t(lang, 'keyboard')} bind:this={el} {onkeydown} {onkeyup} tabindex="-1">
  {#each layout as k (k.midi)}
    <button
      type="button"
      class="key"
      class:black={k.black}
      class:active={active.has(k.midi)}
      class:marked={marks.has(k.midi)}
      data-midi={k.midi}
      tabindex={k.midi === focusMidi ? 0 : -1}
      aria-label={nameOf(k.midi)}
      aria-pressed={active.has(k.midi)}
      style:left="{(k.x / whites) * 100}%"
      style:width="{(k.width / whites) * 100}%"
      onpointerdown={(e) => {
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        focusMidi = k.midi;
        press(k.midi, true, 'pointer');
      }}
      onpointerup={() => press(k.midi, false, 'pointer')}
      onpointercancel={() => press(k.midi, false, 'pointer')}
    >
      {#if !k.black && (showNames === 'all' || (showNames === 'c' && k.midi % 12 === 0))}
        <span class="name">{nameOf(k.midi)}</span>
      {/if}
    </button>
  {/each}
</div>

<style>
  .kb {
    position: relative;
    height: 140px;
    width: 100%;
    user-select: none;
    touch-action: none;
  }
  .key {
    position: absolute;
    top: 0;
    height: 100%;
    padding: 0;
    border: 1px solid var(--c-control-border);
    border-radius: 0 0 6px 6px;
    background: var(--c-surface);
    display: flex;
    align-items: flex-end;
    justify-content: center;
    z-index: 1;
  }
  .key.black {
    height: 62%;
    background: var(--c-text);
    border-color: var(--c-text);
    z-index: 2;
  }
  .key.marked {
    box-shadow: inset 0 -6px 0 var(--c-teal);
  }
  .key.active {
    background: var(--c-accent);
    border-color: var(--c-accent);
  }
  .key:focus-visible {
    outline: 3px solid var(--c-focus);
    outline-offset: -3px;
    z-index: 3;
  }
  .name {
    font-size: var(--fs-sm);
    color: var(--c-text-muted);
    padding-bottom: 6px;
  }
  .key.active .name {
    color: var(--c-on-accent);
  }
  @media (prefers-reduced-motion: no-preference) {
    .key {
      transition: background-color 60ms linear;
    }
  }
</style>
