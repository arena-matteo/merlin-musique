<script lang="ts">
  import Play from '@lucide/svelte/icons/play';
  import Square from '@lucide/svelte/icons/square';
  import PanelLeft from '@lucide/svelte/icons/panel-left';
  import PanelRight from '@lucide/svelte/icons/panel-right';
  import Volume2 from '@lucide/svelte/icons/volume-2';
  import { app } from '../app.svelte';
  import { transport, BPM_MIN, BPM_MAX } from '../audio/transport.svelte';
  import NumberField from '../ui/NumberField.svelte';
  import { viewLabelKey } from './views';

  const mod = $derived(app.mac ? '⌘' : 'Ctrl');
  let volumeStart = 0;
</script>

<header class="toolbar" aria-label="Toolbar">
  <div class="group">
    <button
      type="button"
      class="icon"
      aria-label={app.t('toolbar.toggleSidebar')}
      aria-pressed={app.sidebarOpen}
      title="{app.t('toolbar.toggleSidebar')} ({mod}+0)"
      onclick={() => app.toggleSidebar('button')}><PanelLeft size={18} aria-hidden="true" /></button
    >
    <h1 class="title">{app.t(viewLabelKey(app.activeView))}</h1>
  </div>

  <div class="group transport">
    <button
      type="button"
      class="play"
      class:on={transport.playing}
      aria-label={transport.playing ? app.t('toolbar.stop') : app.t('toolbar.play')}
      title="{transport.playing ? app.t('toolbar.stop') : app.t('toolbar.play')} (Space)"
      onclick={() => transport.toggle('toolbar')}
    >
      {#if transport.playing}<Square size={16} aria-hidden="true" />{:else}<Play size={16} aria-hidden="true" />{/if}
    </button>
    <label class="field" class:lesson={transport.override !== null} title={transport.override ? app.t(transport.override.eighthBpm ? 'toolbar.lessonBpmEighth' : 'toolbar.lessonBpm') : undefined}>
      <span class="lbl">{transport.override ? app.t('toolbar.lessonBpmShort') : app.t('toolbar.bpm')}{transport.override?.eighthBpm ? ' ♩' : ''}</span>
      <NumberField
        logId={transport.override ? 'toolbar.lesson_bpm' : 'toolbar.bpm'}
        label={transport.override ? app.t('toolbar.lessonBpm') : app.t('toolbar.bpm')}
        value={transport.override?.bpm ?? transport.bpm}
        min={BPM_MIN}
        max={transport.override?.max ?? BPM_MAX}
        width="64px"
        onchange={(v) =>
          transport.override
            ? transport.override.set(Math.min(transport.override.max ?? BPM_MAX, Math.max(BPM_MIN, Math.round(v))), 'toolbar')
            : transport.setBpm(v, 'toolbar')}
      />
      {#if transport.override?.eighthBpm}<span class="lbl mono">{app.t('toolbar.eighthIs', { bpm: transport.override.eighthBpm })}</span>{/if}
    </label>
    <span class="field"
      ><span class="lbl">{app.t('toolbar.meter')}</span><span class="mono meter">{transport.meter}</span></span
    >
    <label class="field vol">
      <Volume2 size={16} aria-hidden="true" />
      <input
        type="range"
        min="0"
        max="100"
        aria-label={app.t('toolbar.volume')}
        value={Math.round(transport.volume * 100)}
        onpointerdown={() => (volumeStart = transport.volume)}
        oninput={(e) => (transport.volume = Number(e.currentTarget.value) / 100)}
        onchange={(e) => {
          const v = Number(e.currentTarget.value) / 100;
          transport.volume = volumeStart;
          transport.setVolume(v, 'toolbar');
        }}
      />
    </label>
    <div class="level" role="meter" aria-label={app.t('toolbar.inputLevel')} aria-valuemin="0" aria-valuemax="100"
      aria-valuenow={Math.round(transport.inputLevel * 100)}>
      <div class="fill" style:width="{Math.round(transport.inputLevel * 100)}%"></div>
    </div>
  </div>

  <div class="group">
    <button
      type="button"
      class="icon"
      aria-label={app.t('toolbar.toggleInspector')}
      aria-pressed={app.inspectorOpen}
      title="{app.t('toolbar.toggleInspector')} ({mod}+{app.mac ? '⌥' : 'Alt'}+0)"
      onclick={() => app.toggleInspector('button')}><PanelRight size={18} aria-hidden="true" /></button
    >
  </div>
</header>

<style>
  .toolbar {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: var(--s-4);
    height: 48px;
    padding: 0 var(--s-3);
    background: var(--c-surface);
    border-bottom: 1px solid var(--c-border);
  }
  .group {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    min-width: 0;
  }
  .group:last-child {
    justify-content: flex-end;
  }
  .title {
    font-size: var(--fs-lg);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .transport {
    padding: 4px var(--s-3);
    background: var(--c-surface2);
    border: 1px solid var(--c-border);
    border-radius: var(--r-pill);
  }
  .icon,
  .play {
    display: grid;
    place-items: center;
    border: 0;
    cursor: pointer;
    color: var(--c-text);
  }
  .icon {
    width: 32px;
    height: 32px;
    border-radius: var(--r-sm);
    background: transparent;
  }
  .icon:hover {
    background: var(--c-surface3);
  }
  .play {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: var(--c-accent);
    color: var(--c-on-accent);
  }
  .field {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }
  .lbl {
    font-size: var(--fs-xs);
    color: var(--c-text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .lesson .lbl {
    color: var(--c-accent-text);
    font-weight: 600;
  }
  .meter {
    min-width: 3ch;
  }
  .vol input {
    width: 90px;
    accent-color: var(--c-accent);
  }
  .level {
    width: 60px;
    height: 6px;
    border-radius: 3px;
    background: var(--c-surface3);
    border: 1px solid var(--c-control-border);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--c-teal);
    transition: width 60ms linear;
  }
  @media (max-width: 1100px) {
    .vol,
    .level {
      display: none;
    }
  }
</style>
