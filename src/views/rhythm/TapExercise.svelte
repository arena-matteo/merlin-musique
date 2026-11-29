<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Play from '@lucide/svelte/icons/play';
  import Headphones from '@lucide/svelte/icons/headphones';
  import Mic from '@lucide/svelte/icons/mic';
  import Music from '@lucide/svelte/icons/music';
  import Eye from '@lucide/svelte/icons/eye';
  import EyeOff from '@lucide/svelte/icons/eye-off';
  import { app } from '../../lib/app.svelte';
  import { track } from '../../lib/log';
  import type { Item, UserAnswer } from '../../lib/exercises/types';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';
  import { answerSource, answerTimes } from '../../lib/rhythm/taps';
  import { countingTip } from '../../lib/rhythm/counting';
  import Button from '../../lib/ui/Button.svelte';
  import Banner from '../../lib/ui/Banner.svelte';
  import RhythmNotation from './RhythmNotation.svelte';
  import TapPad from './TapPad.svelte';

  interface Props {
    item: Item;
    onanswer: (a: UserAnswer) => void;
  }

  let { item, onanswer }: Props = $props();

  type Mode = 'ready' | 'counting' | 'grooving' | 'listening' | 'tapping' | 'sending';
  let mode = $state<Mode>('ready');
  let error = $state<string | null>(null);
  let leadBeats = $state(0);
  let listens = $state(0);
  /** count-alongs done on this item (the learner says the count with clicks only) */
  let counts = $state(0);
  let grooves = $state(0);
  /** the item has a backing groove to listen to on its own */
  const hasGroove = $derived(Boolean(item.material.groove));
  let startButton = $state<HTMLDivElement | null>(null);

  // the count-along runs first when it is on in the settings and the item has a count line
  const countTip = $derived(countingTip(item, app.settings.counting.style));
  const countAlong = $derived(app.settings.counting.countAlong && countTip?.bars != null && countTip.mode !== 'counter');
  const countBars = $derived(Math.max(2, countTip?.bars?.length ?? 1));

  const listenFirst = $derived(item.kind === 'listen_and_repeat');
  /** the notes can be shown or hidden (eye icon, saved in the settings) */
  const notesToggle = $derived(item.kind === 'read_and_tap' || item.kind === 'listen_and_repeat');
  const showNotation = $derived(notesToggle && app.settings.counting.showNotes);
  const showGrid = $derived(item.kind === 'hold_time' || notesToggle);

  function toggleNotes() {
    const show = !app.settings.counting.showNotes;
    void app.updateSettings((s) => (s.counting.showNotes = show));
    track('rhythm.notes_toggle', { itemId: item.id, kind: item.kind, show });
  }
  const mutedBars = $derived(new Set((item.material.extra?.['mutedBars'] as number[] | undefined) ?? []));
  const barPulses = $derived((item.material.extra?.['barPulses'] as number[] | undefined) ?? []);

  /** beat of the material now (count-in excluded) */
  const beat = $derived(rhythmIO.playing && rhythmIO.beat >= 0 ? rhythmIO.beat - leadBeats : -1);
  const inCountIn = $derived(rhythmIO.playing !== null && rhythmIO.beat >= 0 && rhythmIO.beat < leadBeats);
  /** the real exercise's count-in: beats left before beat 1 (not shown in the count-along) */
  const countdown = $derived(mode === 'tapping' && inCountIn ? leadBeats - rhythmIO.beat : null);
  const nowMuted = $derived.by(() => {
    if (beat < 0) return false;
    let left = beat;
    for (let b = 0; b < barPulses.length; b++) {
      if (left < barPulses[b]!) return mutedBars.has(b);
      left -= barPulses[b]!;
    }
    return false;
  });

  const status = $derived(
    mode === 'counting'
      ? app.t('counting.sayNow')
      : mode === 'grooving'
        ? app.t('rhythm.grooveListening')
      : mode === 'listening'
      ? app.t('rhythm.listen')
      : mode === 'tapping'
        ? inCountIn || beat < 0
          ? app.t('rhythm.countIn')
          : nowMuted
            ? app.t('rhythm.holdTime')
            : app.t('rhythm.tapping')
        : listenFirst && listens === 0
          ? app.t('rhythm.listen')
          : app.t('rhythm.start'),
  );

  function errText(e: unknown): string {
    return typeof e === 'object' && e && 'detail' in e ? String((e as { detail: unknown }).detail) : String(e);
  }

  async function listen() {
    error = null;
    mode = 'listening';
    try {
      const p = await rhythmIO.play({ itemId: item.id, options: { rhythm: true } });
      leadBeats = Math.round(p.info.leadInMs / p.info.beatMs);
      listens += 1;
      track('rhythm.listen', { itemId: item.id, listens });
      await p.ended;
    } catch (e) {
      error = errText(e);
      track('rhythm.play_error', { itemId: item.id, error: error }, 'error');
    }
    if (mode === 'listening') mode = 'ready';
  }

  /** the groove alone (count-in included, no taps, no rhythm on the woodblock) */
  async function listenGroove() {
    error = null;
    mode = 'grooving';
    try {
      const p = await rhythmIO.play({ itemId: item.id });
      leadBeats = Math.round(p.info.leadInMs / p.info.beatMs);
      grooves += 1;
      track('rhythm.groove_listen', { itemId: item.id, kind: item.kind, listens: grooves });
      await p.ended;
    } catch (e) {
      error = errText(e);
      track('rhythm.play_error', { itemId: item.id, error, groove: true }, 'error');
    }
    if (mode === 'grooving') mode = 'ready';
  }

  async function countAlongNow(via: 'button') {
    error = null;
    mode = 'counting';
    track('counting.along_start', { itemId: item.id, via, bars: countBars, style: app.settings.counting.style });
    try {
      const p = await rhythmIO.play({ itemId: item.id, options: { countBars } });
      const completed = await p.ended;
      counts += 1;
      track('counting.along_end', { itemId: item.id, completed, counts });
    } catch (e) {
      error = errText(e);
      track('rhythm.play_error', { itemId: item.id, error, countAlong: true }, 'error');
    }
    if (mode === 'counting') {
      mode = 'ready';
      // Enter (or Space on the focused button) starts the exercise
      requestAnimationFrame(() => startButton?.querySelector<HTMLButtonElement>('button.primary')?.focus());
    }
  }

  async function go() {
    error = null;
    mode = 'tapping';
    // keys are taps from now on: nothing focused may react to them
    (document.activeElement as HTMLElement | null)?.blur();
    rhythmIO.arm();
    try {
      const p = await rhythmIO.play({ itemId: item.id });
      leadBeats = Math.round(p.info.leadInMs / p.info.beatMs);
      const completed = await p.ended;
      if (mode !== 'tapping') return;
      // a moment for the last tap after the final beat
      await new Promise((r) => setTimeout(r, 200));
      const { taps, merged, raw } = rhythmIO.disarm();
      mode = 'sending';
      const sources = { key: 0, pointer: 0, midi: 0 };
      for (const t of taps) sources[t.source] += 1;
      track('rhythm.taps', {
        itemId: item.id,
        kind: item.kind,
        taps: taps.length,
        raw,
        merged,
        sources,
        completed,
        velocities: taps.filter((t) => t.velocity !== undefined).map((t) => t.velocity),
      });
      onanswer({ type: 'taps', timesMs: answerTimes(taps, p.beat1), source: answerSource(taps) });
    } catch (e) {
      rhythmIO.disarm();
      error = errText(e);
      mode = 'ready';
      track('rhythm.play_error', { itemId: item.id, error }, 'error');
    }
  }

  onMount(() => {
    // nothing starts by itself: the learner reads first, then picks count, groove or start
    return rhythmIO.holdKeys();
  });

  onDestroy(() => {
    if (rhythmIO.armed) rhythmIO.disarm();
    void rhythmIO.stop();
  });
</script>

<div class="tap-ex">
  {#if error}
    <Banner tone="error" title={app.t('audioErrors.backend')}><span class="mono small">{error}</span></Banner>
  {/if}

  {#if showNotation || showGrid}
    <div class="notation">
      {#if notesToggle}
        <div class="notes-toggle">
          <Button logId="rhythm.notes_toggle" size="sm" variant="ghost" onclick={toggleNotes}>
            {#if showNotation}<EyeOff size={14} aria-hidden="true" />{app.t('rhythm.hideNotes')}{:else}<Eye
                size={14}
                aria-hidden="true"
              />{app.t('rhythm.showNotes')}{/if}
          </Button>
        </div>
      {/if}
      <RhythmNotation material={item.material} {beat} showRhythm={showNotation} />
    </div>
  {/if}

  {#if countdown !== null}
    <div class="countdown" role="timer" aria-live="assertive">
      <span class="label">{app.t('counting.startsIn')}</span>
      {#key countdown}<span class="n mono">{countdown}</span>{/key}
    </div>
  {/if}

  <TapPad {status} muted={nowMuted} />

  <div class="actions" bind:this={startButton}>
    {#if countAlong}
      <Button logId="counting.along_again" disabled={mode !== 'ready'} onclick={() => countAlongNow('button')}>
        <Mic size={15} aria-hidden="true" />{counts === 0 ? app.t('counting.along') : app.t('counting.alongAgain')}
      </Button>
    {/if}
    {#if hasGroove}
      <Button logId="rhythm.groove_listen" disabled={mode !== 'ready'} onclick={listenGroove}>
        <Music size={15} aria-hidden="true" />{grooves === 0 ? app.t('rhythm.grooveListen') : app.t('rhythm.grooveAgain')}
      </Button>
    {/if}
    {#if listenFirst}
      <Button logId="rhythm.listen" disabled={mode !== 'ready'} onclick={listen}>
        <Headphones size={15} aria-hidden="true" />{listens === 0 ? app.t('rhythm.listen') : app.t('rhythm.again')}
      </Button>
    {/if}
    <Button
      logId="rhythm.start"
      variant="primary"
      disabled={mode !== 'ready' || (listenFirst && listens === 0)}
      onclick={go}
    >
      <Play size={15} aria-hidden="true" />{listenFirst ? app.t('rhythm.yourTurn') : app.t('rhythm.start')}
    </Button>
  </div>
</div>

<style>
  .tap-ex {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  .notation {
    overflow-x: auto;
  }
  .notes-toggle {
    display: flex;
    justify-content: flex-end;
  }
  .countdown {
    display: flex;
    align-items: baseline;
    justify-content: center;
    gap: var(--s-3);
    color: var(--c-accent-text);
  }
  .countdown .label {
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  .countdown .n {
    font-size: var(--fs-display);
    font-weight: 700;
    line-height: 1;
    animation: pop 180ms ease-out;
  }
  @keyframes pop {
    from {
      transform: scale(1.35);
      opacity: 0.4;
    }
  }
  :global(.reduced-motion) .countdown .n {
    animation: none;
  }
  .actions {
    display: flex;
    gap: var(--s-3);
  }
  .small {
    font-size: var(--fs-xs);
  }
</style>
