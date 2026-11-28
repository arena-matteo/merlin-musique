<script lang="ts">
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { app } from '../app.svelte';
  import { track } from '../log';
  import Banner from '../ui/Banner.svelte';
  import Button from '../ui/Button.svelte';
  import type { MessageKey } from '../i18n';
  import type { AudioErrorInfo } from './metronome.svelte';

  interface Props {
    error: AudioErrorInfo;
    onretry?: () => void;
  }

  let { error, onretry }: Props = $props();

  const messages: Record<AudioErrorInfo['code'], MessageKey> = {
    no_output_device: 'audioErrors.noOutputDevice',
    no_input_device: 'audioErrors.noInputDevice',
    device_not_available: 'audioErrors.deviceNotAvailable',
    device_busy: 'audioErrors.deviceBusy',
    permission_denied: 'audioErrors.permissionDenied',
    unsupported_config: 'audioErrors.unsupportedConfig',
    backend: 'audioErrors.backend',
  };

  /** OS privacy page for the microphone, where one exists. */
  const systemUrl = $derived(
    app.info?.os === 'macos'
      ? 'x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone'
      : app.info?.os === 'windows'
        ? 'ms-settings:privacy-microphone'
        : null,
  );

  async function openSystem() {
    if (!systemUrl) return;
    try {
      await openUrl(systemUrl);
      track('audio.open_system_settings', { os: app.info?.os });
    } catch (e) {
      track('audio.open_system_settings_error', { error: String(e) }, 'error');
    }
  }
</script>

<Banner tone="error" title={app.t(messages[error.code])}>
  <span class="mono detail">{error.detail}</span>
  {#snippet actions()}
    {#if onretry}
      <Button logId="audio_error.retry" size="sm" variant="primary" onclick={onretry}>{app.t('audioErrors.retry')}</Button>
    {/if}
    {#if error.code === 'permission_denied' && systemUrl}
      <Button logId="audio_error.system_settings" size="sm" onclick={openSystem}>{app.t('audioErrors.openSystemSettings')}</Button>
    {/if}
    <Button logId="audio_error.open_settings" size="sm" onclick={() => app.navigate('impostazioni', 'link')}>
      {app.t('audioErrors.openSettings')}
    </Button>
  {/snippet}
</Banner>

<style>
  .detail {
    font-size: var(--fs-xs);
  }
</style>
