<script lang="ts">
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { app } from '../../lib/app.svelte';
  import { metronome } from '../../lib/audio/metronome.svelte';
  import { meterLabel, type MuteMode } from '../../lib/audio/metronome';
  import Button from '../../lib/ui/Button.svelte';
  import Segmented from '../../lib/ui/Segmented.svelte';
  import Switch from '../../lib/ui/Switch.svelte';
  import NumberField from '../../lib/ui/NumberField.svelte';

  const p = $derived(metronome.params);
  let presetName = $state('');
  let savedMsg = $state(false);

  function setMute(mode: MuteMode['mode']) {
    const mute: MuteMode =
      mode === 'off'
        ? { mode: 'off' }
        : mode === 'periodic'
          ? { mode: 'periodic', play: 3, mute: 1 }
          : { mode: 'random', percent: 25 };
    void metronome.update({ mute }, 'mute', 'segmented');
  }

  async function save() {
    const name = presetName.trim();
    if (!name) return;
    savedMsg = await metronome.savePreset(name);
    if (savedMsg) presetName = '';
  }
</script>

<div class="group">
  <h3>{app.t('metronome.modes')}</h3>
  <div class="row">
    <span>{app.t('metronome.only24')}</span>
    <Switch
      logId="metronome.only_2_4"
      label={app.t('metronome.only24')}
      checked={p.only2And4}
      onchange={(v) => metronome.update({ only2And4: v }, 'only2And4', 'switch')}
    />
  </div>

  <span class="sub">{app.t('metronome.mutedBars')}</span>
  <Segmented
    logId="metronome.mute_mode"
    label={app.t('metronome.mutedBars')}
    value={p.mute.mode}
    options={[
      { value: 'off', label: app.t('metronome.muteOff') },
      { value: 'periodic', label: app.t('metronome.mutePeriodic') },
      { value: 'random', label: app.t('metronome.muteRandom') },
    ]}
    onchange={setMute}
  />
  {#if p.mute.mode === 'periodic'}
    {@const m = p.mute}
    <div class="row">
      <span>{app.t('metronome.playBars')}</span>
      <NumberField
        logId="metronome.mute_play"
        label={app.t('metronome.playBars')}
        value={m.play}
        min={1}
        max={16}
        width="56px"
        onchange={(v) => metronome.update({ mute: { ...m, play: v } }, 'mute', 'field')}
      />
    </div>
    <div class="row">
      <span>{app.t('metronome.muteBars')}</span>
      <NumberField
        logId="metronome.mute_mute"
        label={app.t('metronome.muteBars')}
        value={m.mute}
        min={1}
        max={16}
        width="56px"
        onchange={(v) => metronome.update({ mute: { ...m, mute: v } }, 'mute', 'field')}
      />
    </div>
  {:else if p.mute.mode === 'random'}
    {@const m = p.mute}
    <div class="row">
      <span>{app.t('metronome.probability')}</span>
      <NumberField
        logId="metronome.mute_percent"
        label={app.t('metronome.probability')}
        value={m.percent}
        min={5}
        max={90}
        step={5}
        width="56px"
        onchange={(v) => metronome.update({ mute: { mode: 'random', percent: v } }, 'mute', 'field')}
      />
    </div>
  {/if}
</div>

<div class="group">
  <div class="row">
    <h3>{app.t('metronome.trainer')}</h3>
    <Switch
      logId="metronome.trainer_enabled"
      label={app.t('metronome.trainer')}
      checked={p.trainer.enabled}
      onchange={(v) =>
        metronome.update(
          { trainer: { ...p.trainer, enabled: v, targetBpm: Math.max(p.trainer.targetBpm, Math.round(p.bpm)) } },
          'trainer',
          'switch',
        )}
    />
  </div>
  {#if p.trainer.enabled}
    <div class="row">
      <span>{app.t('metronome.trainerStep')}</span>
      <NumberField
        logId="metronome.trainer_step"
        label={app.t('metronome.trainerStep')}
        value={p.trainer.stepBpm}
        min={1}
        max={20}
        width="56px"
        onchange={(v) => metronome.update({ trainer: { ...p.trainer, stepBpm: v } }, 'trainer', 'field')}
      />
    </div>
    <div class="row">
      <span>{app.t('metronome.trainerEvery')}</span>
      <NumberField
        logId="metronome.trainer_every"
        label={app.t('metronome.trainerEvery')}
        value={p.trainer.everyBars}
        min={1}
        max={64}
        width="56px"
        onchange={(v) => metronome.update({ trainer: { ...p.trainer, everyBars: v } }, 'trainer', 'field')}
      />
    </div>
    <div class="row">
      <span>{app.t('metronome.trainerTarget')}</span>
      <NumberField
        logId="metronome.trainer_target"
        label={app.t('metronome.trainerTarget')}
        value={p.trainer.targetBpm}
        min={30}
        max={300}
        width="64px"
        onchange={(v) => metronome.update({ trainer: { ...p.trainer, targetBpm: v } }, 'trainer', 'field')}
      />
    </div>
  {/if}
</div>

<div class="group">
  <h3>{app.t('metronome.presets')}</h3>
  <form
    class="save"
    onsubmit={(e) => {
      e.preventDefault();
      void save();
    }}
  >
    <input
      type="text"
      maxlength="60"
      placeholder={app.t('metronome.presetName')}
      aria-label={app.t('metronome.presetName')}
      bind:value={presetName}
      oninput={() => (savedMsg = false)}
    />
    <Button logId="metronome.preset_save" size="sm" variant="primary" disabled={!presetName.trim()} onclick={save}>
      {app.t('metronome.save')}
    </Button>
  </form>
  {#if savedMsg}<p class="ok" role="status">{app.t('metronome.saved')}</p>{/if}
  {#if metronome.presets.length === 0}
    <p class="muted">{app.t('metronome.noPresets')}</p>
  {:else}
    <ul>
      {#each metronome.presets as preset (preset.name)}
        <li>
          <button type="button" class="load" title={app.t('metronome.load')} onclick={() => metronome.applyPreset(preset)}>
            <span class="name">{preset.name}</span>
            <span class="meta muted mono">{Math.round(preset.params.bpm)} · {meterLabel(preset.params)}</span>
          </button>
          <button
            type="button"
            class="del"
            aria-label="{app.t('metronome.delete')} {preset.name}"
            title={app.t('metronome.delete')}
            onclick={() => metronome.deletePreset(preset.name)}><Trash2 size={14} aria-hidden="true" /></button
          >
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
    padding-bottom: var(--s-4);
    border-bottom: 1px solid var(--c-border);
  }
  .group:last-child {
    border-bottom: 0;
  }
  h3 {
    font-size: var(--fs-md);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
  }
  .sub {
    font-size: var(--fs-sm);
    color: var(--c-text-muted);
  }
  .save {
    display: flex;
    gap: var(--s-2);
  }
  input[type='text'] {
    flex: 1;
    min-width: 0;
    height: 28px;
    padding: 0 var(--s-2);
    border-radius: var(--r-sm);
    border: 1px solid var(--c-control-border);
    background: var(--c-surface);
    user-select: text;
  }
  .ok {
    color: var(--c-success);
    font-size: var(--fs-sm);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  li {
    display: flex;
    align-items: center;
  }
  .load {
    flex: 1;
    display: flex;
    justify-content: space-between;
    gap: var(--s-2);
    padding: 6px var(--s-2);
    border: 0;
    background: transparent;
    border-radius: var(--r-sm);
    cursor: pointer;
    text-align: left;
    min-width: 0;
  }
  .load:hover,
  .del:hover {
    background: var(--c-surface3);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    font-size: var(--fs-xs);
    flex-shrink: 0;
  }
  .del {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border: 0;
    background: transparent;
    border-radius: var(--r-sm);
    cursor: pointer;
    color: var(--c-text-muted);
  }
</style>
