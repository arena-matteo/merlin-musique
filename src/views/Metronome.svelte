<script lang="ts">
  import { onMount } from 'svelte';
  import Play from '@lucide/svelte/icons/play';
  import Square from '@lucide/svelte/icons/square';
  import { app } from '../lib/app.svelte';
  import { transport, BPM_MIN, BPM_MAX } from '../lib/audio/transport.svelte';
  import { metronome } from '../lib/audio/metronome.svelte';
  import {
    METERS,
    cycleBeat,
    grouping,
    meterLabel,
    toggleGroupSize,
    type BeatState,
    type ClickKind,
    type GrooveStyle,
    type Subdivision,
  } from '../lib/audio/metronome';
  import { track } from '../lib/log';
  import Button from '../lib/ui/Button.svelte';
  import Segmented from '../lib/ui/Segmented.svelte';
  import Select from '../lib/ui/Select.svelte';
  import AudioErrorBanner from '../lib/audio/AudioErrorBanner.svelte';
  import MetronomeInspector from './metronome/MetronomeInspector.svelte';

  const p = $derived(metronome.params);
  const groups = $derived(grouping(p));
  const isGroove = $derived(p.sound.kind === 'groove');
  const is44 = $derived(p.numerator === 4 && p.denominator === 4);
  const currentMeterId = $derived(
    METERS.find(
      (m) =>
        m.numerator === p.numerator &&
        m.denominator === p.denominator &&
        (m.groups ? m.groups.join() === groups.join() : true),
    )?.id ?? meterLabel(p),
  );

  onMount(() => {
    void metronome.init();
    app.inspector = inspector;
    return () => {
      if (app.inspector === inspector) app.inspector = null;
    };
  });

  function bump(delta: number, via: string) {
    void transport.setBpm(transport.bpm + delta, via);
  }

  let wheelAcc = 0;
  function onwheel(e: WheelEvent) {
    e.preventDefault();
    wheelAcc += e.deltaY;
    if (Math.abs(wheelAcc) >= 40) {
      bump(wheelAcc < 0 ? 1 : -1, 'wheel');
      wheelAcc = 0;
    }
  }

  function onBpmKey(e: KeyboardEvent) {
    const step = e.shiftKey ? 5 : 1;
    if (e.key === 'ArrowUp' || e.key === 'ArrowRight') bump(step, 'keyboard');
    else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') bump(-step, 'keyboard');
    else if (e.key === 'PageUp') bump(10, 'keyboard');
    else if (e.key === 'PageDown') bump(-10, 'keyboard');
    else return;
    e.preventDefault();
  }

  function setBeat(i: number) {
    const beats = [...p.beats];
    const next: BeatState = cycleBeat(beats[i]!);
    track('metronome.beat_state', { beat: i + 1, from: beats[i], to: next });
    beats[i] = next;
    void metronome.update({ beats }, 'beats', 'beat_grid');
  }

  function toggleGroup(i: number) {
    const g = toggleGroupSize(groups, i);
    if (g) metronome.setGrouping(g, 'group_editor');
    else track('metronome.grouping_rejected', { index: i, grouping: groups.join('+') }, 'debug');
  }

  const unitKey = $derived(
    p.denominator === 8 ? 'metronome.unitEighth' : p.denominator === 2 ? 'metronome.unitHalf' : 'metronome.unitQuarter',
  );

  const subdivisionOptions = $derived(
    p.denominator === 8
      ? [
          { value: 'none' as Subdivision, label: app.t('metronome.subNone') },
          { value: 'sixteenth' as Subdivision, label: app.t('metronome.subSixteenth') },
        ]
      : [
          { value: 'none' as Subdivision, label: app.t('metronome.subNone') },
          { value: 'eighth' as Subdivision, label: app.t('metronome.subEighth') },
          { value: 'sixteenth' as Subdivision, label: app.t('metronome.subSixteenth') },
          { value: 'triplet' as Subdivision, label: app.t('metronome.subTriplet') },
        ],
  );

  const soundValue = $derived(`${p.sound.kind}:${p.sound.style}`);
  const soundOptions = $derived([
    { value: 'click:tick', label: `${app.t('metronome.click')} · ${app.t('metronome.clickTick')}` },
    { value: 'click:wood', label: `${app.t('metronome.click')} · ${app.t('metronome.clickWood')}` },
    { value: 'click:beep', label: `${app.t('metronome.click')} · ${app.t('metronome.clickBeep')}` },
    ...(is44
      ? [
          { value: 'groove:funk', label: `${app.t('metronome.groove')} · ${app.t('metronome.grooveFunk')}` },
          { value: 'groove:backbeat', label: `${app.t('metronome.groove')} · ${app.t('metronome.grooveBackbeat')}` },
          { value: 'groove:half_time', label: `${app.t('metronome.groove')} · ${app.t('metronome.grooveHalfTime')}` },
          { value: 'groove:shuffle', label: `${app.t('metronome.groove')} · ${app.t('metronome.grooveShuffle')}` },
        ]
      : []),
  ]);

  function setSound(v: string) {
    const [kind, style] = v.split(':') as ['click' | 'groove', string];
    const sound =
      kind === 'click'
        ? { kind, style: style as ClickKind }
        : { kind, style: style as GrooveStyle };
    void metronome.update({ sound }, 'sound', 'sound_select');
    if (kind === 'click') metronome.preview(style === 'tick' ? 'click_tick' : style === 'wood' ? 'click_wood' : 'click_beep');
  }

  const swingEnabled = $derived(
    isGroove ? p.sound.style !== 'shuffle' : p.subdivision === 'eighth' || p.subdivision === 'sixteenth',
  );
</script>

{#snippet inspector()}
  <MetronomeInspector />
{/snippet}

<div class="metro">
  {#if metronome.error}
    <AudioErrorBanner error={metronome.error} onretry={() => transport.play('retry')} />
  {/if}

  <section class="hero">
    <div class="bpm-row">
      <Button logId="metronome.bpm_minus5" size="sm" ariaLabel="−5 BPM" onclick={() => bump(-5, 'button')}>−5</Button>
      <Button logId="metronome.bpm_minus1" size="sm" ariaLabel="−1 BPM" onclick={() => bump(-1, 'button')}>−1</Button>
      <div
        class="bpm"
        role="spinbutton"
        tabindex="0"
        aria-label="BPM"
        aria-valuemin={BPM_MIN}
        aria-valuemax={BPM_MAX}
        aria-valuenow={transport.bpm}
        {onwheel}
        onkeydown={onBpmKey}
      >
        <span class="value mono">{transport.bpm}</span>
        <span class="unit muted">{app.t(unitKey)}</span>
      </div>
      <Button logId="metronome.bpm_plus1" size="sm" ariaLabel="+1 BPM" onclick={() => bump(1, 'button')}>+1</Button>
      <Button logId="metronome.bpm_plus5" size="sm" ariaLabel="+5 BPM" onclick={() => bump(5, 'button')}>+5</Button>
    </div>

    <div class="actions">
      <Button
        logId="metronome.play_toggle"
        size="lg"
        variant="primary"
        onclick={() => transport.toggle('metronome_view')}
      >
        {#if transport.playing}<Square size={18} aria-hidden="true" />{app.t('toolbar.stop')}{:else}<Play
            size={18}
            aria-hidden="true"
          />{app.t('toolbar.play')}{/if}
      </Button>
      <Button logId="metronome.tap" size="lg" title={app.t('metronome.tapHelp')} onclick={() => metronome.tap('button')}>
        {app.t('metronome.tap')}
      </Button>
    </div>

    <div class="beats" role="group" aria-label={app.t('metronome.beats')}>
      {#each groups as g, i (i)}
        {@const state = p.beats[i]}
        {@const lit = metronome.pulse.beat === i}
        <button
          type="button"
          class="beat {state}"
          class:lit
          class:muted-bar={lit && metronome.pulse.muted}
          style:flex-grow={g}
          aria-label="{app.t('metronome.beats')} {i + 1}: {app.t(
            state === 'accent' ? 'metronome.beatAccent' : state === 'mute' ? 'metronome.beatMute' : 'metronome.beatNormal',
          )}"
          title={app.t('metronome.beatsHelp')}
          onclick={() => setBeat(i)}
        >
          <span class="num">{i + 1}</span>
          {#if p.denominator === 8}<span class="size muted">{g}</span>{/if}
        </button>
      {/each}
    </div>
    <p class="status muted" aria-live="polite">
      {#if transport.playing && metronome.pulse.muted}{app.t('metronome.mutedNow')}{:else if transport.playing}{app.t(
          'metronome.bar',
          { n: metronome.pulse.bar + 1 },
        )}{:else}&nbsp;{/if}
    </p>
  </section>

  <section class="controls">
    <div class="ctl">
      <span class="lbl">{app.t('metronome.meter')}</span>
      <Select
        logId="metronome.meter"
        label={app.t('metronome.meter')}
        value={currentMeterId}
        options={[
          ...METERS.map((m) => ({ value: m.id, label: `${m.id} · ${app.t(`metronome.${m.kind}`)}` })),
          ...(METERS.some((m) => m.id === currentMeterId) ? [] : [{ value: currentMeterId, label: currentMeterId }]),
        ]}
        onchange={(id) => {
          const m = METERS.find((x) => x.id === id);
          if (m) metronome.setMeter(m.numerator, m.denominator, m.groups, 'meter_select');
        }}
      />
    </div>

    {#if p.denominator === 8 && groups.length > 1}
      <div class="ctl">
        <span class="lbl">{app.t('metronome.grouping')}</span>
        <div class="groups" role="group" aria-label={app.t('metronome.grouping')} title={app.t('metronome.groupingHelp')}>
          {#each groups as g, i (i)}
            {#if i > 0}<span class="plus muted">+</span>{/if}
            <button type="button" class="group" onclick={() => toggleGroup(i)}>{g}</button>
          {/each}
        </div>
      </div>
    {/if}

    <div class="ctl">
      <span class="lbl">{app.t('metronome.sound')}</span>
      <Select logId="metronome.sound" label={app.t('metronome.sound')} value={soundValue} options={soundOptions} onchange={setSound} />
      {#if !is44}<span class="hint muted">{app.t('metronome.grooveNeeds44')}</span>{/if}
    </div>

    {#if !isGroove}
      <div class="ctl">
        <span class="lbl">{app.t('metronome.subdivision')}</span>
        <Segmented
          logId="metronome.subdivision"
          label={app.t('metronome.subdivision')}
          value={p.subdivision}
          options={subdivisionOptions}
          onchange={(v) => metronome.update({ subdivision: v }, 'subdivision', 'segmented')}
        />
      </div>
    {/if}

    <div class="ctl">
      <label class="lbl" for="swing">{app.t('metronome.swing')}</label>
      <input
        id="swing"
        type="range"
        min="50"
        max="75"
        step="1"
        disabled={!swingEnabled}
        value={Math.round(p.swing * 100)}
        onchange={(e) => {
          // p.swing still holds the value before this change (keyboard or pointer)
          const v = Number(e.currentTarget.value) / 100;
          track('ui.change', { id: 'metronome.swing', from: Math.round(p.swing * 100), to: Math.round(v * 100) });
          void metronome.update({ swing: v }, 'swing', 'slider');
        }}
      />
      <span class="mono">{Math.round(p.swing * 100)}%</span>
    </div>
  </section>

  {#if metronome.output}
    <p class="out muted">
      {app.t('metronome.output', { device: metronome.output.device, rate: metronome.output.sampleRate / 1000 })}
    </p>
  {/if}
</div>

<style>
  .metro {
    max-width: 860px;
    margin: 0 auto;
    padding: var(--s-5);
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
  }
  .hero {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s-4);
    padding: var(--s-5);
    background: var(--c-surface2);
    border: 1px solid var(--c-border);
    border-radius: var(--r-lg);
  }
  .bpm-row {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }
  .bpm {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 200px;
    padding: 0 var(--s-4);
    border-radius: var(--r-md);
    cursor: ns-resize;
  }
  .value {
    font-size: var(--fs-display);
    font-weight: 600;
    line-height: 1.05;
  }
  .unit {
    font-size: var(--fs-sm);
  }
  .actions {
    display: flex;
    gap: var(--s-3);
  }
  .beats {
    display: flex;
    gap: var(--s-2);
    width: 100%;
    max-width: 640px;
  }
  .beat {
    flex-basis: 0;
    min-width: 44px;
    height: 56px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    border-radius: var(--r-md);
    border: 2px solid var(--c-control-border);
    background: var(--c-surface);
    cursor: pointer;
    transition:
      background 60ms,
      transform 60ms;
  }
  .beat.accent {
    border-color: var(--c-accent);
  }
  .beat.accent .num {
    font-weight: 700;
    color: var(--c-accent-text);
  }
  .beat.mute {
    border-style: dashed;
    opacity: 0.6;
  }
  .beat.lit {
    background: var(--c-accent);
    color: var(--c-on-accent);
    transform: scale(1.04);
  }
  .beat.lit .num {
    color: var(--c-on-accent);
  }
  .beat.lit.muted-bar {
    background: var(--c-surface3);
    color: var(--c-text);
  }
  :global(.reduced-motion) .beat.lit {
    transform: none;
  }
  .num {
    font-size: var(--fs-lg);
  }
  .size {
    font-size: var(--fs-xs);
  }
  .status {
    min-height: 1.4em;
  }
  .controls {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: var(--s-4) var(--s-5);
  }
  .ctl {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    flex-wrap: wrap;
  }
  .lbl {
    min-width: 96px;
    font-weight: 500;
  }
  .hint {
    font-size: var(--fs-xs);
  }
  .groups {
    display: flex;
    align-items: center;
    gap: var(--s-1);
  }
  .group {
    width: 32px;
    height: 30px;
    border-radius: var(--r-sm);
    border: 1px solid var(--c-control-border);
    background: var(--c-surface);
    cursor: pointer;
    font-family: var(--font-mono);
  }
  input[type='range'] {
    accent-color: var(--c-accent);
    width: 140px;
  }
  .out {
    font-size: var(--fs-xs);
    text-align: center;
  }
</style>
