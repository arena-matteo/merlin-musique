<!--
  Microphone calibration for rhythm exercises (owner addendum h, S7b):
  1. silence → room noise per octave band;
  2. a few hits → trigger band and minimum level suggested from noise and hits;
  3. adjust and try (live meter, band and minimum level editable);
  4. click check: the microphone must not hear the app's own click (headphones);
  5. latency: play along the clicks (the same routine as keyboard and MIDI).
  Every step is logged (D-16); the core logs the measurements.
-->
<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { app, MIC_PRESETS, micProfile, type MicPreset, type MicRhythmProfile } from '../../lib/app.svelte';
  import { track } from '../../lib/log';
  import * as api from '../../lib/exercises/api';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';
  import Button from '../../lib/ui/Button.svelte';
  import Banner from '../../lib/ui/Banner.svelte';
  import NumberField from '../../lib/ui/NumberField.svelte';
  import Select from '../../lib/ui/Select.svelte';
  import Calibration from './Calibration.svelte';
  import MicMeter from './MicMeter.svelte';

  interface Props {
    onfinish: () => void;
  }

  let { onfinish }: Props = $props();

  type Step = 'intro' | 'noise' | 'hits' | 'adjust' | 'bleed' | 'latency';
  const NOISE_MS = 3000;
  const HITS_MS = 7000;
  const PRESETS: MicPreset[] = ['snare', 'drums', 'mutedGuitar', 'bassGhost', 'claps', 'custom'];

  let step = $state<Step>('intro');
  let busy = $state(false);
  let error = $state<string | null>(null);
  let note = $state<string | null>(null);
  let noise = $state<api.MicMeasurement | null>(null);
  let margin = $state<number | null>(null);
  let bleedHits = $state<number | null>(null);
  /** hits heard in the last measurement that was applied */
  let heard = $state<number | null>(null);
  /** loudest hit (dBFS) when the hits reach the microphone quietly */
  let quiet = $state<number | null>(null);
  /** below this broadband peak (dBFS) the hits are quiet: suggest more gain or a closer mic */
  const QUIET_DB = -30;
  /** seconds left in a timed measurement */
  let left = $state(0);
  let timer = 0;

  const profile = $derived(micProfile(app.settings));
  const key = $derived(app.settings.audio.inputDevice ?? '');

  function errText(e: unknown): string {
    return typeof e === 'object' && e && 'detail' in e ? String((e as { detail: unknown }).detail) : String(e);
  }

  async function save(p: MicRhythmProfile, why: string) {
    const k = key;
    await app.updateSettings((s) => {
      s.mic.rhythm = { ...s.mic.rhythm, [k]: p };
    });
    rhythmIO.setMicProfile(p);
    track('mic.profile_saved', { why, preset: p.preset, lowHz: p.lowHz, highHz: p.highHz, minDb: p.minDb });
  }

  function countdown(ms: number) {
    clearInterval(timer);
    left = Math.ceil(ms / 1000);
    timer = window.setInterval(() => (left = Math.max(0, left - 1)), 1000);
  }

  async function choosePreset(v: string) {
    const preset = v as MicPreset;
    await save({ ...profile, preset, ...MIC_PRESETS[preset], levelCalibrated: false }, 'preset');
  }

  async function measureNoise() {
    error = null;
    busy = true;
    step = 'noise';
    countdown(NOISE_MS);
    track('mic.calibrate_noise', { device: key });
    try {
      noise = await api.micMeasure('noise', NOISE_MS);
      note = null;
      step = 'hits';
    } catch (e) {
      error = errText(e);
      step = 'intro';
    }
    busy = false;
  }

  async function measureHits() {
    if (!noise) return;
    error = null;
    note = null;
    busy = true;
    countdown(HITS_MS);
    track('mic.calibrate_hits', { device: key, preset: profile.preset });
    try {
      const m = await api.micMeasure('hits', HITS_MS, noise.noiseDb);
      const peak = m.hitPeaksDb.length ? Math.max(...m.hitPeaksDb) : null;
      quiet = peak !== null && peak < QUIET_DB ? Math.round(peak) : null;
      if (m.hitsDb.length < 4) {
        note = app.t('mic.fewHits', { n: m.hitsDb.length });
        track('mic.calibrate_few_hits', { hits: m.hitsDb.length }, 'warn');
      } else {
        const s = await api.micSuggest(noise.noiseDb, m.hitsDb);
        if (!s.usable) {
          note = app.t('mic.tooNoisy', { n: m.hitsDb.length, db: Math.round(s.marginDb) });
          track('mic.calibrate_too_noisy', { hits: m.hitsDb.length, marginDb: s.marginDb }, 'warn');
          busy = false;
          return;
        }
        heard = m.hitsDb.length;
        margin = s.marginDb;
        const inBand = noise.bandsHz.map((f, i) => (f >= s.lowHz && f <= s.highHz ? noise!.noiseDb[i]! : -Infinity));
        const noiseDb = Math.round(Math.max(...inBand) * 10) / 10;
        await save(
          { ...profile, lowHz: Math.round(s.lowHz), highHz: Math.round(s.highHz), minDb: s.minDb, noiseDb: Number.isFinite(noiseDb) ? noiseDb : null, levelCalibrated: true },
          'suggestion',
        );
        step = 'adjust';
      }
    } catch (e) {
      error = errText(e);
    }
    busy = false;
  }

  async function setField(field: 'minDb' | 'lowHz' | 'highHz', v: number) {
    await save({ ...profile, [field]: v, preset: profile.preset }, `edit_${field}`);
  }

  /** Four clicks with nobody playing: hits now mean the microphone hears the speakers. */
  async function checkBleed() {
    error = null;
    busy = true;
    step = 'bleed';
    bleedHits = null;
    track('mic.bleed_check_start', {});
    try {
      rhythmIO.arm();
      const p = await rhythmIO.play({ calibration: { bpm: 90, clicks: 4 } });
      await p.ended;
      await new Promise((r) => setTimeout(r, 200));
      const { taps } = rhythmIO.disarm();
      bleedHits = taps.filter((t) => t.source === 'mic').length;
      track('mic.bleed_check', { hits: bleedHits }, bleedHits >= 2 ? 'warn' : 'info');
    } catch (e) {
      rhythmIO.disarm();
      error = errText(e);
    }
    busy = false;
  }

  onMount(() => {
    track('mic.calibration_open', { device: key, preset: profile.preset });
    // the calibration listens even when "hits from the microphone" is off in the exercises
    if (!rhythmIO.mic) void rhythmIO.openMic('calibration');
  });

  onDestroy(() => {
    clearInterval(timer);
    if (rhythmIO.armed) rhythmIO.disarm();
    void rhythmIO.stop();
    if (!app.settings.mic.rhythmEnabled) void rhythmIO.closeMic('calibration_close');
  });
</script>

<section class="cal">
  <h2>{app.t('mic.calTitle')}</h2>
  <p class="muted small">{app.t('mic.calDevice', { device: rhythmIO.micDevice ?? app.settings.audio.inputDevice ?? app.t('mic.defaultDevice') })}</p>
  {#if error || rhythmIO.micError}
    <Banner tone="error" title={app.t('mic.error')}><span class="mono small">{error ?? rhythmIO.micError}</span></Banner>
  {/if}

  {#if step === 'intro'}
    <p>{app.t('mic.calIntro')}</p>
    <p class="hint">{app.t('mic.headphones')}</p>
    <div class="row">
      <Select
        logId="mic.preset"
        label={app.t('mic.preset')}
        value={profile.preset}
        options={PRESETS.map((p) => ({ value: p, label: app.t(`mic.presets.${p}`) }))}
        onchange={choosePreset}
      />
    </div>
    <div class="actions">
      <Button logId="mic.calibrate_start" variant="primary" disabled={busy || !rhythmIO.mic} onclick={measureNoise}>{app.t('mic.calStart')}</Button>
      <Button logId="mic.calibrate_close" variant="ghost" onclick={onfinish}>{app.t('mic.close')}</Button>
    </div>
  {:else if step === 'noise'}
    <h3>{app.t('mic.step', { n: 1, of: 5 })} · {app.t('mic.noiseTitle')}</h3>
    <p>{app.t('mic.noiseText')}</p>
    <p class="big mono" aria-live="polite">{left}</p>
  {:else if step === 'hits'}
    <h3>{app.t('mic.step', { n: 2, of: 5 })} · {app.t('mic.hitsTitle')}</h3>
    <p>{app.t('mic.hitsText', { preset: app.t(`mic.presets.${profile.preset}`) })}</p>
    {#if busy}
      <p class="big mono" aria-live="polite">{left}</p>
    {:else}
      {#if note}<p class="warn">{note}</p>{/if}
      {#if note && quiet !== null}<p class="hint">{app.t('mic.quietHits', { db: quiet })}</p>{/if}
      <div class="actions">
        <Button logId="mic.calibrate_hits" variant="primary" onclick={measureHits}>{note ? app.t('mic.again') : app.t('mic.hitsGo')}</Button>
        {#if note}<Button logId="mic.calibrate_redo_noise" variant="ghost" onclick={measureNoise}>{app.t('mic.redoNoise')}</Button>{/if}
      </div>
    {/if}
  {:else if step === 'adjust'}
    <h3>{app.t('mic.step', { n: 3, of: 5 })} · {app.t('mic.adjustTitle')}</h3>
    <p>{app.t('mic.adjustText')}</p>
    {#if heard !== null}<p class="muted small">{app.t('mic.heard', { n: heard })}</p>{/if}
    {#if quiet !== null}<p class="hint">{app.t('mic.quietHits', { db: quiet })}</p>{/if}
    {#if margin !== null && margin < 12}
      <p class="warn">{app.t('mic.lowMargin', { db: Math.round(margin) })}</p>
    {/if}
    <MicMeter />
    <div class="fields">
      <label
        >{app.t('mic.minDb')}
        <NumberField logId="mic.min_db" label={app.t('mic.minDb')} value={profile.minDb} min={-80} max={-3} onchange={(v) => setField('minDb', v)} /></label
      >
      <label
        >{app.t('mic.lowHz')}
        <NumberField logId="mic.low_hz" label={app.t('mic.lowHz')} value={profile.lowHz} min={20} max={12000} step={10} onchange={(v) => setField('lowHz', v)} /></label
      >
      <label
        >{app.t('mic.highHz')}
        <NumberField logId="mic.high_hz" label={app.t('mic.highHz')} value={profile.highHz} min={200} max={20000} step={100} onchange={(v) => setField('highHz', v)} /></label
      >
    </div>
    <p class="muted small">{app.t('mic.adjustHelp')}</p>
    <div class="actions">
      <Button logId="mic.calibrate_redo" variant="ghost" onclick={() => (step = 'hits')}>{app.t('mic.redoHits')}</Button>
      <Button logId="mic.calibrate_next" variant="primary" onclick={checkBleed}>{app.t('mic.next')}</Button>
    </div>
  {:else if step === 'bleed'}
    <h3>{app.t('mic.step', { n: 4, of: 5 })} · {app.t('mic.bleedTitle')}</h3>
    <p>{app.t('mic.bleedText')}</p>
    {#if bleedHits !== null}
      {#if bleedHits >= 2}
        <p class="warn">{app.t('mic.bleedBad', { n: bleedHits })}</p>
      {:else}
        <p class="ok">{app.t('mic.bleedOk')}</p>
      {/if}
      <div class="actions">
        <Button logId="mic.bleed_again" variant="ghost" onclick={checkBleed}>{app.t('mic.again')}</Button>
        <Button logId="mic.calibrate_latency" variant="primary" onclick={() => (step = 'latency')}>{app.t('mic.next')}</Button>
      </div>
    {/if}
  {:else if step === 'latency'}
    <h3>{app.t('mic.step', { n: 5, of: 5 })} · {app.t('mic.latencyTitle')}</h3>
    <p>{app.t('mic.latencyText')}</p>
    <Calibration via="mic" onfinish={onfinish} />
  {/if}
</section>

<style>
  .cal {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    max-width: 720px;
  }
  h2 {
    font-size: var(--fs-xl);
  }
  h3 {
    font-size: var(--fs-md);
  }
  .row,
  .actions,
  .fields {
    display: flex;
    gap: var(--s-3);
    flex-wrap: wrap;
    align-items: flex-end;
  }
  .fields label {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    font-size: var(--fs-sm);
  }
  .big {
    font-size: var(--fs-display);
    font-weight: 700;
    margin: 0;
    color: var(--c-accent-text);
  }
  .hint {
    font-size: var(--fs-sm);
    color: var(--c-accent-text);
  }
  .warn {
    color: var(--c-danger);
  }
  .ok {
    color: var(--c-success);
  }
  .small {
    font-size: var(--fs-sm);
  }
</style>
