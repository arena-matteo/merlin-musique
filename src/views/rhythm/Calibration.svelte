<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Play from '@lucide/svelte/icons/play';
  import { app } from '../../lib/app.svelte';
  import { track } from '../../lib/log';
  import * as api from '../../lib/exercises/api';
  import type { Calibration } from '../../lib/exercises/types';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';
  import { answerSource, clickTimes } from '../../lib/rhythm/taps';
  import Button from '../../lib/ui/Button.svelte';
  import Banner from '../../lib/ui/Banner.svelte';
  import TapPad from './TapPad.svelte';

  interface Props {
    /** where it was opened: first run before a tap exercise, or the inspector */
    via: 'first_run' | 'inspector' | 'mic';
    onfinish: (calibrated: boolean) => void;
  }

  let { via, onfinish }: Props = $props();

  const BPM = 90;
  const CLICKS = 16;

  let mode = $state<'intro' | 'running' | 'result'>('intro');
  let result = $state<{ source: 'midi' | 'mic' | 'tap'; cal: Calibration } | null>(null);
  let refused = $state<string | null>(null);

  onMount(() => track('calibration.open', { via }));

  function errText(e: unknown): string {
    return typeof e === 'object' && e && 'detail' in e ? String((e as { detail: unknown }).detail) : String(e);
  }

  async function run() {
    refused = null;
    result = null;
    mode = 'running';
    (document.activeElement as HTMLElement | null)?.blur();
    rhythmIO.arm();
    track('calibration.start', { via, bpm: BPM, clicks: CLICKS });
    try {
      const p = await rhythmIO.play({ calibration: { bpm: BPM, clicks: CLICKS } });
      await p.ended;
      await new Promise((r) => setTimeout(r, 200));
      const { taps, merged } = rhythmIO.disarm();
      const source = answerSource(taps);
      const clicks = clickTimes(p.beat1, p.info.beatMs, CLICKS);
      try {
        const cal = await api.latencyCalibrate(
          source,
          clicks,
          taps.map((t) => t.t),
        );
        result = { source, cal };
        track('calibration.result', { via, source, latencyMs: cal.latencyMs, spreadMs: cal.spreadMs, matched: cal.matched, merged });
        await app.load(); // the core saved the latency and the "calibrated" flag
      } catch (e) {
        refused = errText(e);
        track('calibration.refused', { via, source, taps: taps.length, reason: refused }, 'warn');
      }
    } catch (e) {
      rhythmIO.disarm();
      refused = errText(e);
      track('calibration.error', { via, error: refused }, 'error');
    }
    mode = 'result';
  }

  function skip() {
    track('calibration.skip', { via, mode });
    void rhythmIO.stop();
    onfinish(false);
  }

  onMount(() => rhythmIO.holdKeys());

  onDestroy(() => {
    if (rhythmIO.armed) rhythmIO.disarm();
    void rhythmIO.stop();
  });
</script>

<section class="cal">
  <h3>{app.t('calibration.title')}</h3>
  <p>{app.t('calibration.intro')}</p>
  <p class="muted">{app.t('calibration.how')}</p>

  {#if mode !== 'intro'}
    <TapPad status={mode === 'running' ? app.t('calibration.listening') : app.t('calibration.title')} />
  {/if}

  {#if result}
    <Banner tone="info"
      title={app.t('calibration.done', {
        ms: Math.round(result.cal.latencyMs),
        spread: Math.round(result.cal.spreadMs),
        n: result.cal.matched,
      })}
    />
  {:else if refused}
    <Banner tone="warn" title={app.t('calibration.refused', { reason: refused })} />
  {/if}

  <div class="actions">
    {#if mode === 'intro'}
      <Button logId="calibration.start" variant="primary" onclick={run}><Play size={15} aria-hidden="true" />{app.t('calibration.start')}</Button>
      <Button logId="calibration.skip" variant="ghost" onclick={skip}>{app.t('calibration.skip')}</Button>
    {:else if mode === 'result'}
      <Button logId="calibration.again" onclick={run}>{app.t('calibration.again')}</Button>
      {#if result}
        <Button logId="calibration.continue" variant="primary" onclick={() => onfinish(true)}>{app.t('calibration.continue')}</Button>
      {:else}
        <Button logId="calibration.skip" variant="ghost" onclick={skip}>{app.t('calibration.skip')}</Button>
      {/if}
    {/if}
  </div>
</section>

<style>
  .cal {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
    max-width: 640px;
  }
  .actions {
    display: flex;
    gap: var(--s-3);
  }
</style>
