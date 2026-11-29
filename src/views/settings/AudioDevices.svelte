<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { audioDevices } from '../../lib/audio/devices.svelte';
  import Select from '../../lib/ui/Select.svelte';
  import Row from '../../lib/ui/Row.svelte';
  import {
    effectiveInput,
    rateSelectOptions,
    selectedRate,
    showMacRateNote,
    showWindowsRateHint,
    withRate,
  } from '../../lib/audio/inputRate';

  const DEFAULT = '';

  $effect(() => {
    void audioDevices.refresh('settings_open');
  });

  const outputs = $derived([
    { value: DEFAULT, label: app.t('settings.systemDefault') },
    ...audioDevices.outputs.map((d) => ({ value: d.name, label: d.name })),
  ]);
  const inputs = $derived([
    { value: DEFAULT, label: app.t('settings.systemDefault') },
    ...audioDevices.inputs.map((d) => ({ value: d.name, label: d.name })),
  ]);

  // CR-01: the rate applies to the chosen input, or to the system default one
  const rateDevice = $derived(effectiveInput(audioDevices.inputs, app.settings.audio.inputDevice));
  const rateOptions = $derived(
    rateDevice
      ? rateSelectOptions(rateDevice, app.settings.language, {
          auto: (rate) => app.t('settings.inputRateAuto', { rate }),
          float: app.t('settings.inputRateFloat'),
        })
      : [],
  );
  const rateHelp = $derived.by(() => {
    if (!rateDevice) return app.t('settings.inputRateHelp');
    if (showWindowsRateHint(audioDevices.host, rateDevice)) return app.t('settings.inputRateWindowsHint');
    const notes = [app.t('settings.inputRateHelp')];
    if (!rateDevice.nativeRates) notes.push(app.t('settings.inputRateResampling'));
    if (showMacRateNote(audioDevices.host)) notes.push(app.t('settings.inputRateMacNote'));
    return notes.join(' ');
  });
</script>

<Row label={app.t('settings.outputDevice')}>
  <Select
    logId="settings.output_device"
    label={app.t('settings.outputDevice')}
    value={app.settings.audio.outputDevice ?? DEFAULT}
    options={outputs}
    onchange={(v) => app.updateSettings((x) => (x.audio.outputDevice = v || null))}
  />
</Row>
<Row label={app.t('settings.inputDevice')}>
  <Select
    logId="settings.input_device"
    label={app.t('settings.inputDevice')}
    value={app.settings.audio.inputDevice ?? DEFAULT}
    options={inputs}
    onchange={(v) => app.updateSettings((x) => (x.audio.inputDevice = v || null))}
  />
</Row>
{#if rateDevice && rateOptions.length > 1}
  <Row label={app.t('settings.inputRate')} help={rateHelp}>
    <Select
      logId="settings.input_rate"
      label={app.t('settings.inputRate')}
      value={selectedRate(rateDevice, app.settings.audio.inputRates)}
      options={rateOptions}
      onchange={(v) =>
        app.updateSettings((x) => (x.audio.inputRates = withRate(x.audio.inputRates, rateDevice.name, v)))}
    />
  </Row>
{/if}
