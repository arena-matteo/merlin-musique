<!--
  Singing items (D-06): listen, then sing into the microphone. The needle shows how far
  the voice is from the target (any octave); in tune (±35 cents) for 300 ms answers by
  itself. "Non posso cantare ora" skips the item without counting it as wrong.
  Microphone errors use the tuner's banners.
-->
<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';
  import Mic from '@lucide/svelte/icons/mic';
  import { app } from '../../lib/app.svelte';
  import { track } from '../../lib/log';
  import type { Item, UserAnswer } from '../../lib/exercises/types';
  import type { AudioErrorInfo } from '../../lib/audio/metronome.svelte';
  import AudioErrorBanner from '../../lib/audio/AudioErrorBanner.svelte';
  import { earInput } from '../../lib/ear/earInput.svelte';
  import { Hold, centsAnyOctave, showToken } from '../../lib/ear/answers';
  import { player } from '../../lib/lesson/player.svelte';
  import Button from '../../lib/ui/Button.svelte';
  import Banner from '../../lib/ui/Banner.svelte';
  import EarControls from './EarControls.svelte';

  interface Props {
    item: Item;
    onanswer: (a: UserAnswer) => void;
  }

  let { item, onanswer }: Props = $props();

  const q = $derived(item.question.type === 'pitch' ? item.question : null);
  const target = $derived(q?.targets[0]?.midi ?? 60);
  const maxCents = $derived(q?.maxCents ?? 35);
  const holdMs = $derived((q?.holdSeconds ?? 0.3) * 1000);
  const extra = $derived(item.material.extra ?? {});
  const what = $derived(
    item.kind === 'sing_interval'
      ? app.t('ear.singInterval', { interval: String(extra['interval'] ?? '') })
      : item.kind === 'sing_scale_degree'
        ? app.t('ear.singDegree', { degree: showToken(String(extra['degree'] ?? ''), app.settings.noteNaming) })
        : app.t('ear.singNote'),
  );
  // svelte-ignore state_referenced_locally
  const hold = new Hold(maxCents, holdMs);
  let cents = $state<number | null>(null);
  let held = $state(0);
  let best = $state<number | null>(null);
  let sent = false;
  const WHO = 'sing';

  /** the reference is playing (or just stopped): the microphone hears the speakers, not the voice */
  let playedUntil = 0;
  const QUIET_AFTER_MS = 500;
  $effect(() => {
    if (rhythmIO.playing !== null) playedUntil = Infinity;
    else if (playedUntil === Infinity) playedUntil = performance.now() + QUIET_AFTER_MS;
  });

  // every pitch reading: needle, hold, and the answer once held long enough
  $effect(() => {
    const p = earInput.pitch;
    untrack(() => reading(p));
  });

  function reading(p: typeof earInput.pitch) {
    const now = p?.t ?? performance.now();
    const listening = now > playedUntil;
    const c = listening && p && p.clarity >= 0.8 ? centsAnyOctave(p.freq, target, app.settings.a4Hz) : null;
    cents = c;
    if (c !== null && (best === null || Math.abs(c) < Math.abs(best))) best = c;
    held = hold.push(now, c === null ? null : p!.freq, c);
    if (!sent && hold.done(now)) {
      sent = true;
      const f = hold.freq()!;
      track('sing.held', { itemId: item.id, freq: Math.round(f * 100) / 100, heldMs: Math.round(held) });
      onanswer({ type: 'pitch', freqs: [f], heldSeconds: held / 1000 });
    }
  }

  /** Give up on holding: score what was sung closest (shows how far off it was). */
  function giveUp() {
    if (sent || best === null) return;
    sent = true;
    const f = app.settings.a4Hz * Math.pow(2, (target - 69 + best / 100) / 12);
    track('sing.give_up', { itemId: item.id, bestCents: Math.round(best) });
    onanswer({ type: 'pitch', freqs: [f], heldSeconds: held / 1000 });
  }

  onMount(() => {
    earInput.acquire(WHO, 'voice');
    track('sing.start', { itemId: item.id, kind: item.kind, target, maxCents, holdMs });
  });
  onDestroy(() => earInput.release(WHO));

  const needle = $derived(cents === null ? null : Math.max(-50, Math.min(50, cents)));
  const inTune = $derived(cents !== null && Math.abs(cents) <= maxCents);
  const errorInfo = $derived(earInput.error as AudioErrorInfo | null);
</script>

<div class="sing">
  <EarControls {item} />
  <p class="what"><Mic size={16} aria-hidden="true" />{what}</p>

  {#if errorInfo}
    <AudioErrorBanner error={errorInfo} onretry={() => earInput.acquire(WHO, 'voice')} />
  {:else if earInput.noSignal}
    <Banner tone="warn" title={app.t('ear.noSignal')}><span class="small">{app.t('ear.noSignalHelp')}</span></Banner>
  {/if}

  <div class="meter" aria-label={app.t('ear.singMeter')} role="meter" aria-valuemin="-50" aria-valuemax="50" aria-valuenow={needle ?? 0}>
    <div class="zone" style:left="{50 - maxCents}%" style:width="{2 * maxCents}%"></div>
    <div class="mid"></div>
    {#if needle !== null}
      <div class="needle" class:ok={inTune} style:left="{50 + needle}%"></div>
    {/if}
  </div>
  <p class="small mono status" aria-live="polite">
    {#if cents === null}
      {app.t('ear.singListening')}
    {:else}
      {app.t(cents > 0 ? 'ear.sharp' : 'ear.flat', { cents: Math.abs(Math.round(cents)) })}
      {#if inTune}· {app.t('ear.holding', { ms: Math.round(held) })}{/if}
    {/if}
  </p>
  <div class="hold"><div class="fill" style:width="{Math.min(100, (held / holdMs) * 100)}%"></div></div>

  <div class="row">
    <Button logId="sing.give_up" variant="ghost" disabled={best === null} onclick={giveUp}>{app.t('ear.singDone')}</Button>
    <Button logId="sing.skip" variant="ghost" onclick={() => player.skip('cannot_sing')}>{app.t('ear.cannotSing')}</Button>
  </div>
</div>

<style>
  .sing {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  .what {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    font-size: var(--fs-lg);
  }
  .meter {
    position: relative;
    height: 36px;
    border-radius: var(--r-md);
    background: var(--c-surface3);
    border: 1px solid var(--c-border);
    overflow: hidden;
  }
  .zone {
    position: absolute;
    top: 0;
    bottom: 0;
    background: color-mix(in srgb, var(--c-success) 25%, transparent);
  }
  .mid {
    position: absolute;
    left: 50%;
    top: 0;
    bottom: 0;
    width: 1px;
    background: var(--c-border);
  }
  .needle {
    position: absolute;
    top: 2px;
    bottom: 2px;
    width: 4px;
    margin-left: -2px;
    border-radius: 2px;
    background: var(--c-danger);
    transition: left 60ms linear;
  }
  .needle.ok {
    background: var(--c-success);
  }
  :global(.reduced-motion) .needle {
    transition: none;
  }
  .hold {
    height: 6px;
    border-radius: var(--r-pill);
    background: var(--c-surface3);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--c-success);
  }
  .row {
    display: flex;
    gap: var(--s-2);
    flex-wrap: wrap;
  }
  .small {
    font-size: var(--fs-sm);
  }
  .status {
    margin: 0;
  }
</style>
