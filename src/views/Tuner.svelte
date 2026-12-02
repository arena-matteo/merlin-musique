<script lang="ts">
  import { onMount } from 'svelte';
  import Mic from '@lucide/svelte/icons/mic';
  import Volume2 from '@lucide/svelte/icons/volume-2';
  import { app } from '../lib/app.svelte';
  import { tuner } from '../lib/audio/tuner.svelte';
  import { IN_TUNE_CENTS, needle, tuningsFor } from '../lib/audio/tuner';
  import { noteName } from '../lib/theory/notes';
  import Button from '../lib/ui/Button.svelte';
  import Segmented from '../lib/ui/Segmented.svelte';
  import Select from '../lib/ui/Select.svelte';
  import NumberField from '../lib/ui/NumberField.svelte';
  import Banner from '../lib/ui/Banner.svelte';
  import AudioErrorBanner from '../lib/audio/AudioErrorBanner.svelte';
  import { formatRate } from '../lib/audio/inputRate';

  onMount(() => {
    void tuner.start('view_open');
    app.inspector = inspector;
    return () => {
      if (app.inspector === inspector) app.inspector = null;
      void tuner.stop('view_close');
    };
  });

  const r = $derived(tuner.reading);
  const inTune = $derived(r !== null && Math.abs(r.cents) <= IN_TUNE_CENTS);
  const pos = $derived(r ? needle(r.cents) : 0);
  const tunings = $derived(tuningsFor(app.settings.instrument.type, app.settings.instrument.strings));
  const lang = $derived(app.settings.language);
</script>

{#snippet inspector()}
  <div class="insp">
    <h3>{app.t('tuner.reference')}</h3>
    <p class="muted small">{app.t('tuner.referenceHelp')}</p>
    <div class="ref">
      {#each tuner.targets as s (s.index)}
        {@const label = noteName(s.note, app.settings.noteNaming, true)}
        <Button
          logId="tuner.reference_string_{s.index + 1}"
          size="sm"
          pressed={tuner.toneFreq !== null && Math.abs(tuner.toneFreq - s.freq) < 0.01}
          onclick={() => tuner.playTone(s.freq, 3, label)}
        >
          <Volume2 size={13} aria-hidden="true" />{label}
        </Button>
      {/each}
    </div>
    {#if tuner.toneFreq !== null}
      <Button logId="tuner.stop_tone" size="sm" onclick={() => tuner.stopTone('button')}>{app.t('tuner.stopTone')}</Button>
    {/if}
    <h3>{app.t('tuner.a4')}</h3>
    <div class="a4">
      <input
        type="range"
        min="430"
        max="450"
        step="1"
        aria-label={app.t('settings.a4')}
        value={app.settings.a4Hz}
        onchange={(e) => {
          const v = Number(e.currentTarget.value);
          app.updateSettings((x) => (x.a4Hz = v));
        }}
      />
      <NumberField
        logId="tuner.a4"
        label={app.t('settings.a4')}
        value={app.settings.a4Hz}
        min={430}
        max={450}
        width="64px"
        onchange={(v) => app.updateSettings((x) => (x.a4Hz = v))}
      />
      <span class="muted">Hz</span>
    </div>
  </div>
{/snippet}

<div class="tuner">
  {#if tuner.error}
    <AudioErrorBanner error={tuner.error} onretry={() => tuner.start('retry')} />
  {:else if tuner.noSignal}
    <Banner tone="warn" title={app.t('tuner.noSignal')}>
      {#snippet actions()}
        <Button logId="tuner.no_signal_settings" size="sm" onclick={() => app.navigate('impostazioni', 'link')}>
          {app.t('audioErrors.openSettings')}
        </Button>
      {/snippet}
    </Banner>
  {/if}
  {#if tuner.rateFallback}
    <Banner
      tone="warn"
      title={app.t('tuner.rateFallback', {
        device: tuner.rateFallback.device,
        requested: formatRate(tuner.rateFallback.requested, app.settings.language),
        rate: formatRate(tuner.rateFallback.sampleRate, app.settings.language),
      })}
    >
      {#snippet actions()}
        <Button logId="tuner.rate_fallback_settings" size="sm" onclick={() => app.navigate('impostazioni', 'link')}>
          {app.t('audioErrors.openSettings')}
        </Button>
      {/snippet}
    </Banner>
  {/if}

  <div class="bar">
    <Segmented
      logId="tuner.mode"
      label={app.t('tuner.mode')}
      value={tuner.mode}
      options={[
        { value: 'string', label: app.t('tuner.perString') },
        { value: 'chromatic', label: app.t('tuner.chromatic') },
      ]}
      onchange={(v) => tuner.setMode(v)}
    />
    {#if tuner.mode === 'string'}
      <Select
        logId="tuner.tuning"
        label={app.t('tuner.tuning')}
        value={tuner.tuning.id}
        options={tunings.map((t) => ({ value: t.id, label: t.label[lang] }))}
        onchange={(id) => app.updateSettings((x) => (x.instrument.tuningId = id))}
      />
    {/if}
    <Button
      logId="tuner.listen_toggle"
      size="sm"
      variant={tuner.running ? 'secondary' : 'primary'}
      onclick={() => (tuner.running ? tuner.stop('button') : tuner.start('button'))}
    >
      <Mic size={14} aria-hidden="true" />{tuner.running ? app.t('tuner.stop') : app.t('tuner.start')}
    </Button>
  </div>

  <section class="dial" class:in-tune={inTune} aria-live="polite">
    <div class="note">
      {#if r}
        <span class="name">{r.name}</span>
        <span class="freq mono muted">{tuner.freq?.toFixed(1)} Hz → {r.target.toFixed(1)} Hz</span>
      {:else}
        <span class="name idle">–</span>
        <span class="freq muted">{tuner.running ? app.t('tuner.listening') : ' '}</span>
      {/if}
    </div>

    <div class="meter" role="meter" aria-label="cents" aria-valuemin={-50} aria-valuemax={50}
      aria-valuenow={r ? Math.round(r.cents) : 0}>
      <div class="zone" style:left="{50 - IN_TUNE_CENTS}%" style:width="{IN_TUNE_CENTS * 2}%"></div>
      {#each [-50, -25, 0, 25, 50] as tick (tick)}
        <div class="tick" class:major={tick === 0} style:left="{50 + tick}%"><span>{tick > 0 ? `+${tick}` : tick}</span></div>
      {/each}
      {#if r}
        <div class="needle" style:left="{50 + pos * 50}%"></div>
      {/if}
    </div>

    <p class="verdict">
      {#if r}
        <span class="mono cents">{r.cents >= 0 ? '+' : '−'}{Math.abs(r.cents).toFixed(1)} {app.t('tuner.cents')}</span>
        {#if inTune}
          <strong class="ok">✓ {app.t('tuner.inTune')}</strong>
        {:else if r.cents < 0}
          <span class="dir">▲ {app.t('tuner.flat')}</span>
        {:else}
          <span class="dir">▼ {app.t('tuner.sharp')}</span>
        {/if}
        {#if tuner.streak >= 10}<span class="muted">· {app.t('tuner.stable')}</span>{/if}
      {:else}&nbsp;{/if}
    </p>
  </section>

  {#if tuner.mode === 'string'}
    <div class="strings" role="radiogroup" aria-label={app.t('tuner.string')}>
      <button
        type="button"
        role="radio"
        aria-checked={tuner.selectedString === null}
        class="str auto"
        onclick={() => tuner.selectString(null, 'button')}>{app.t('tuner.auto')}</button
      >
      {#each tuner.targets as s (s.index)}
        {@const active = r?.stringIndex === s.index}
        <button
          type="button"
          role="radio"
          aria-checked={tuner.selectedString === s.index}
          class="str"
          class:active
          class:ok={active && inTune}
          onclick={() => tuner.selectString(s.index, 'button')}
        >
          <span class="snum muted">{tuner.targets.length - s.index}</span>
          <span>{noteName(s.note, app.settings.noteNaming, true)}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if tuner.input}
    <p class="in muted">{app.t('tuner.input', { device: tuner.input.device, rate: tuner.input.sampleRate / 1000 })}</p>
  {/if}
</div>

<style>
  .tuner {
    max-width: 760px;
    margin: 0 auto;
    padding: var(--s-5);
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
  }
  .bar {
    display: flex;
    gap: var(--s-3);
    align-items: center;
    flex-wrap: wrap;
  }
  .dial {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s-4);
    padding: var(--s-6) var(--s-5) var(--s-5);
    background: var(--c-surface2);
    border: 1px solid var(--c-border);
    border-radius: var(--r-lg);
    transition: border-color 120ms;
  }
  .dial.in-tune {
    border-color: var(--c-success);
  }
  .note {
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .name {
    font-size: 72px;
    font-weight: 600;
    line-height: 1;
  }
  .name.idle {
    color: var(--c-text-muted);
  }
  .freq {
    font-size: var(--fs-sm);
    min-height: 1.4em;
  }
  .meter {
    position: relative;
    width: 100%;
    max-width: 560px;
    height: 64px;
    border-bottom: 2px solid var(--c-control-border);
  }
  .zone {
    position: absolute;
    bottom: 0;
    top: 8px;
    background: color-mix(in srgb, var(--c-success) 22%, transparent);
    border-radius: 4px 4px 0 0;
  }
  .tick {
    position: absolute;
    bottom: 0;
    width: 1px;
    height: 14px;
    background: var(--c-control-border);
  }
  .tick.major {
    height: 28px;
    width: 2px;
    background: var(--c-text);
  }
  .tick span {
    position: absolute;
    top: 30px;
    transform: translateX(-50%);
    font-size: var(--fs-xs);
    color: var(--c-text-muted);
    font-family: var(--font-mono);
    white-space: nowrap;
  }
  .tick.major span {
    top: 44px;
  }
  .needle {
    position: absolute;
    bottom: 0;
    width: 3px;
    height: 60px;
    margin-left: -1.5px;
    background: var(--c-accent);
    border-radius: 2px;
    transition: left 80ms linear;
  }
  .in-tune .needle {
    background: var(--c-success);
  }
  .verdict {
    display: flex;
    gap: var(--s-3);
    align-items: baseline;
    margin-top: var(--s-4);
    min-height: 1.6em;
  }
  .cents {
    font-size: var(--fs-lg);
  }
  .ok {
    color: var(--c-success);
  }
  .strings {
    display: flex;
    gap: var(--s-2);
    justify-content: center;
    flex-wrap: wrap;
  }
  .str {
    min-width: 64px;
    height: 52px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    border-radius: var(--r-md);
    border: 2px solid var(--c-control-border);
    background: var(--c-surface);
    cursor: pointer;
  }
  .str[aria-checked='true'] {
    border-color: var(--c-accent);
  }
  .str.active {
    background: var(--c-surface3);
  }
  .str.ok {
    border-color: var(--c-success);
  }
  .snum {
    font-size: var(--fs-xs);
  }
  .in {
    font-size: var(--fs-xs);
    text-align: center;
  }
  .insp {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
  .insp h3 {
    font-size: var(--fs-md);
    margin-top: var(--s-2);
  }
  .small {
    font-size: var(--fs-sm);
  }
  .ref {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-1);
  }
  .a4 {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }
  .a4 input[type='range'] {
    flex: 1;
    accent-color: var(--c-accent);
  }
  @media (prefers-reduced-motion: reduce) {
    .needle {
      transition: none;
    }
  }
</style>
