<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { audioDevices } from '../../lib/audio/devices.svelte';
  import Select from '../../lib/ui/Select.svelte';
  import Row from '../../lib/ui/Row.svelte';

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
