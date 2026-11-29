<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { save } from '@tauri-apps/plugin-dialog';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import Download from '@lucide/svelte/icons/download';
  import { app, DEFAULT_FEEL, type CountingStyle } from '../lib/app.svelte';
  import { COUNTING_STYLES } from '../lib/rhythm/counting';
  import type { MessageKey } from '../lib/i18n';
  import { track } from '../lib/log';
  import { shortcutMap } from '../lib/shell/shortcuts';
  import Button from '../lib/ui/Button.svelte';
  import Segmented from '../lib/ui/Segmented.svelte';
  import Select from '../lib/ui/Select.svelte';
  import Switch from '../lib/ui/Switch.svelte';
  import NumberField from '../lib/ui/NumberField.svelte';
  import Row from '../lib/ui/Row.svelte';
  import AudioDevices from './settings/AudioDevices.svelte';

  const s = $derived(app.settings);
  let exportMessage = $state<{ ok: boolean; text: string } | null>(null);
  let folderError = $state<{ which: 'data' | 'logs'; text: string } | null>(null);

  async function openFolder(which: 'data' | 'logs') {
    folderError = null;
    try {
      await invoke('open_data_folder', { which });
    } catch (e) {
      const detail = (e as { detail?: string })?.detail ?? String(e);
      track('settings.open_folder_error', { which, error: detail }, 'error');
      const path = (which === 'data' ? app.info?.dataDir : app.info?.logsDir) ?? '';
      folderError = { which, text: app.t('settings.openFolderFailed', { detail, path }) };
    }
  }

  async function exportLogs() {
    const stamp = new Date().toISOString().slice(0, 10);
    const dest = await save({
      defaultPath: `merlin-musique-log-${stamp}.zip`,
      filters: [{ name: 'Zip', extensions: ['zip'] }],
    });
    if (!dest) {
      track('logs.export_cancel');
      return;
    }
    try {
      const n = await invoke<number>('export_logs', { dest });
      exportMessage = { ok: true, text: app.t('settings.exported', { n }) };
    } catch (e) {
      const detail = (e as { detail?: string })?.detail ?? String(e);
      exportMessage = { ok: false, text: app.t('settings.exportFailed', { detail }) };
    }
  }
</script>

<div class="page">
  <section>
    <h2>{app.t('settings.general')}</h2>
    <Row label={app.t('settings.language')}>
      <Segmented
        logId="settings.language"
        label={app.t('settings.language')}
        value={s.language}
        options={[
          { value: 'it', label: 'Italiano' },
          { value: 'en', label: 'English' },
        ]}
        onchange={(v) => app.updateSettings((x) => (x.language = v))}
      />
    </Row>
    <Row label={app.t('settings.theme')}>
      <Segmented
        logId="settings.theme"
        label={app.t('settings.theme')}
        value={s.theme}
        options={[
          { value: 'system', label: app.t('settings.themeSystem') },
          { value: 'light', label: app.t('settings.themeLight') },
          { value: 'dark', label: app.t('settings.themeDark') },
        ]}
        onchange={(v) => app.updateSettings((x) => (x.theme = v))}
      />
    </Row>
    <Row label={app.t('settings.noteNaming')}>
      <Segmented
        logId="settings.note_naming"
        label={app.t('settings.noteNaming')}
        value={s.noteNaming}
        options={[
          { value: 'solfege', label: app.t('settings.noteSolfege') },
          { value: 'letters', label: app.t('settings.noteLetters') },
        ]}
        onchange={(v) => app.updateSettings((x) => (x.noteNaming = v))}
      />
    </Row>
    <Row label={app.t('settings.instrument')}>
      <Segmented
        logId="settings.instrument"
        label={app.t('settings.instrument')}
        value={s.instrument.type}
        options={[
          { value: 'guitar', label: app.t('settings.guitar') },
          { value: 'bass', label: app.t('settings.bass') },
        ]}
        onchange={(v) =>
          app.updateSettings((x) => {
            x.instrument.type = v;
            x.instrument.strings = v === 'guitar' ? 6 : 4;
            x.instrument.tuningId = v === 'guitar' ? 'guitar-standard' : 'bass4-standard';
          })}
      />
      {#if s.instrument.type === 'bass'}
        <Segmented
          logId="settings.bass_strings"
          label={app.t('settings.strings')}
          value={s.instrument.strings}
          options={[
            { value: 4, label: '4' },
            { value: 5, label: '5' },
          ]}
          onchange={(v) =>
            app.updateSettings((x) => {
              x.instrument.strings = v;
              x.instrument.tuningId = v === 5 ? 'bass5-standard' : 'bass4-standard';
            })}
        />
      {/if}
    </Row>
    <Row label={app.t('settings.a4')} forId="a4">
      <NumberField
        id="a4"
        logId="settings.a4"
        label={app.t('settings.a4')}
        value={s.a4Hz}
        min={430}
        max={450}
        onchange={(v) => app.updateSettings((x) => (x.a4Hz = v))}
      />
      <span class="muted">Hz</span>
    </Row>
    <Row label={app.t('settings.dailyGoal')}>
      <Segmented
        logId="settings.daily_goal"
        label={app.t('settings.dailyGoal')}
        value={s.dailyGoalXp}
        options={[10, 20, 30, 50].map((v) => ({ value: v, label: `${v} XP` }))}
        onchange={(v) => app.updateSettings((x) => (x.dailyGoalXp = v))}
      />
    </Row>
    <Row label={app.t('settings.reducedMotion')}>
      <Switch
        logId="settings.reduced_motion"
        label={app.t('settings.reducedMotion')}
        checked={s.reducedMotion}
        onchange={(v) => app.updateSettings((x) => (x.reducedMotion = v))}
      />
    </Row>
  </section>

  <section>
    <h2>{app.t('settings.audio')}</h2>
    <AudioDevices />
    <Row label={app.t('settings.bufferSize')}>
      <Select
        logId="settings.buffer_frames"
        label={app.t('settings.bufferSize')}
        value={String(s.audio.bufferFrames)}
        options={[128, 256, 512, 1024].map((v) => ({
          value: String(v),
          label: `${v} (${((v / 48000) * 1000).toFixed(1)} ms @ 48 kHz)`,
        }))}
        onchange={(v) => app.updateSettings((x) => (x.audio.bufferFrames = Number(v)))}
      />
    </Row>
  </section>

  <section>
    <h2>{app.t('settings.counting')}</h2>
    <p class="muted intro">{app.t('settings.countingHelp')}</p>
    <Row label={app.t('settings.countingStyle')}>
      <Select
        logId="settings.counting.style"
        label={app.t('settings.countingStyle')}
        value={s.counting.style}
        options={COUNTING_STYLES.map((v) => ({
          value: v,
          label: `${app.t(`settings.countingStyles.${v}` as MessageKey)} — ${app.t(`settings.countingExamples.${v}` as MessageKey)}`,
        }))}
        onchange={(v) => app.updateSettings((x) => (x.counting.style = v as CountingStyle))}
      />
    </Row>
    <Row label={app.t('settings.countAlong')} help={app.t('settings.countAlongHelp')}>
      <Switch
        logId="settings.counting.count_along"
        label={app.t('settings.countAlong')}
        checked={s.counting.countAlong}
        onchange={(v) => app.updateSettings((x) => (x.counting.countAlong = v))}
      />
    </Row>
    <Row label={app.t('settings.showNotes')} help={app.t('settings.showNotesHelp')}>
      <Switch
        logId="settings.counting.show_notes"
        label={app.t('settings.showNotes')}
        checked={s.counting.showNotes}
        onchange={(v) => app.updateSettings((x) => (x.counting.showNotes = v))}
      />
    </Row>
  </section>

  <section>
    <h2>{app.t('settings.feel')}</h2>
    <p class="muted intro">{app.t('settings.feelHelp')}</p>
    <Row label={app.t('settings.laidBack')}>
      <NumberField
        logId="settings.feel.laid_back_min"
        label="{app.t('settings.laidBack')} min"
        value={s.feel.laidBackMs.min}
        min={0}
        max={80}
        onchange={(v) => app.updateSettings((x) => (x.feel.laidBackMs.min = Math.min(v, x.feel.laidBackMs.max)))}
      />
      <span class="muted">–</span>
      <NumberField
        logId="settings.feel.laid_back_max"
        label="{app.t('settings.laidBack')} max"
        value={s.feel.laidBackMs.max}
        min={0}
        max={80}
        onchange={(v) => app.updateSettings((x) => (x.feel.laidBackMs.max = Math.max(v, x.feel.laidBackMs.min)))}
      />
    </Row>
    <Row label={app.t('settings.pushed')}>
      <NumberField
        logId="settings.feel.pushed_min"
        label="{app.t('settings.pushed')} min"
        value={s.feel.pushedMs.min}
        min={-80}
        max={0}
        onchange={(v) => app.updateSettings((x) => (x.feel.pushedMs.min = Math.min(v, x.feel.pushedMs.max)))}
      />
      <span class="muted">–</span>
      <NumberField
        logId="settings.feel.pushed_max"
        label="{app.t('settings.pushed')} max"
        value={s.feel.pushedMs.max}
        min={-80}
        max={0}
        onchange={(v) => app.updateSettings((x) => (x.feel.pushedMs.max = Math.max(v, x.feel.pushedMs.min)))}
      />
    </Row>
    <div class="actions">
      <Button logId="settings.feel.reset" size="sm" onclick={() => app.updateSettings((x) => (x.feel = structuredClone(DEFAULT_FEEL)))}>
        {app.t('settings.resetDefaults')}
      </Button>
    </div>
  </section>

  <section>
    <h2>{app.t('settings.data')}</h2>
    <Row
      label={app.t('settings.dataFolder')}
      help={app.info ? `${app.info.dataDir} (${app.info.portable ? app.t('settings.portable') : app.t('settings.osFolder')})` : ''}
    >
      <Button logId="settings.open_data_folder" size="sm" onclick={() => openFolder('data')}>
        <FolderOpen size={14} aria-hidden="true" />{app.t('settings.openFolder')}
      </Button>
      {#if folderError?.which === 'data'}
        <span role="status" class="err">{folderError.text}</span>
      {/if}
    </Row>
  </section>

  <section>
    <h2>{app.t('settings.diagnostics')}</h2>
    <p class="muted intro">{app.t('settings.diagnosticsHelp')}</p>
    <Row label={app.t('settings.logLevel')}>
      <Segmented
        logId="settings.log_level"
        label={app.t('settings.logLevel')}
        value={s.logLevel === 'debug' ? 'debug' : 'info'}
        options={[
          { value: 'info', label: app.t('settings.logInfo') },
          { value: 'debug', label: app.t('settings.logDebug') },
        ]}
        onchange={(v) => app.updateSettings((x) => (x.logLevel = v))}
      />
    </Row>
    <div class="actions">
      <Button logId="settings.open_logs" size="sm" onclick={() => openFolder('logs')}>
        <FolderOpen size={14} aria-hidden="true" />{app.t('settings.openLogs')}
      </Button>
      <Button logId="settings.export_logs" size="sm" onclick={exportLogs}>
        <Download size={14} aria-hidden="true" />{app.t('settings.exportLogs')}
      </Button>
      {#if folderError?.which === 'logs'}
        <span role="status" class="err">{folderError.text}</span>
      {/if}
      {#if exportMessage}
        <span role="status" class:err={!exportMessage.ok}>{exportMessage.text}</span>
      {/if}
    </div>
  </section>

  <section>
    <h2>{app.t('settings.shortcuts')}</h2>
    <table>
      <tbody>
        {#each shortcutMap(app.mac) as row (row.label)}
          <tr><td><kbd>{row.keys}</kbd></td><td>{app.t(row.label)}</td></tr>
        {/each}
      </tbody>
    </table>
  </section>

  {#if app.info}
    <p class="muted version">
      {app.t('settings.version', { version: app.info.version })} · {app.info.os}/{app.info.arch}
    </p>
  {/if}
</div>

<style>
  .page {
    max-width: 760px;
    margin: 0 auto;
    padding: var(--s-5) var(--s-5) var(--s-6);
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
  }
  section {
    background: var(--c-surface);
    border: 1px solid var(--c-border);
    border-radius: var(--r-lg);
    padding: var(--s-4) var(--s-5);
  }
  h2 {
    font-size: var(--fs-lg);
    margin-bottom: var(--s-2);
  }
  .intro {
    font-size: var(--fs-sm);
    margin-bottom: var(--s-2);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding-top: var(--s-3);
    flex-wrap: wrap;
  }
  .err {
    color: var(--c-danger);
  }
  table {
    border-collapse: collapse;
  }
  td {
    padding: 4px var(--s-4) 4px 0;
  }
  kbd {
    font-family: var(--font-mono);
    font-size: var(--fs-sm);
    padding: 1px 6px;
    border: 1px solid var(--c-control-border);
    border-bottom-width: 2px;
    border-radius: 4px;
    background: var(--c-surface2);
  }
  .version {
    text-align: center;
    font-size: var(--fs-sm);
  }
</style>
