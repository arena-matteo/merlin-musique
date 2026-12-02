<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';

  interface Props {
    /** what the learner should do now ("Batti adesso", "Conteggio…") */
    status: string;
    muted?: boolean;
  }

  let { status, muted = false }: Props = $props();

  // restart the flash animation on every tap
  let flashing = $state(false);
  $effect(() => {
    void rhythmIO.flash;
    if (rhythmIO.flash === 0) return;
    flashing = false;
    requestAnimationFrame(() => (flashing = true));
  });

  /** "MPD218:MPD218 Port A 32:0" → "MPD218" (the OS's client name) */
  const shortPort = (p: string) => p.split(':')[0] || p;

  const sourceLabel = $derived(
    rhythmIO.lastSource === 'midi'
      ? app.t('rhythm.sourceMidi')
      : rhythmIO.lastSource === 'mic'
        ? app.t('rhythm.sourceMic')
      : rhythmIO.lastSource === 'pointer'
        ? app.t('rhythm.sourcePointer')
        : app.t('rhythm.sourceKey'),
  );
</script>

<button
  type="button"
  class="pad"
  class:armed={rhythmIO.armed}
  class:flash={flashing}
  class:muted
  aria-label={app.t('rhythm.pad')}
  onpointerdown={(e) => {
    e.preventDefault();
    rhythmIO.tapPointer(e.timeStamp);
  }}
>
  <span class="status">{status}</span>
  <span class="count mono">{app.t('rhythm.taps', { n: rhythmIO.taps.length })}</span>
  {#if rhythmIO.lastSource && rhythmIO.taps.length > 0}
    <span class="src muted">{app.t('rhythm.tapsSource', { source: sourceLabel })}</span>
  {/if}
  <span class="src muted">
    {rhythmIO.midiPort ? app.t('rhythm.midiOn', { port: shortPort(rhythmIO.midiPort) }) : app.t('rhythm.midiOff')}
  </span>
  {#if rhythmIO.mic}
    <span class="src muted">{app.t('mic.padOn', { preset: app.t(`mic.presets.${rhythmIO.mic.preset}`) })}</span>
  {/if}
</button>

<style>
  .pad {
    width: 100%;
    min-height: 140px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--s-2);
    border: 2px dashed var(--c-control-border);
    border-radius: var(--r-lg);
    background: var(--c-surface2);
    color: var(--c-text);
    font: inherit;
    cursor: pointer;
    touch-action: none;
    user-select: none;
  }
  .pad.armed {
    border-style: solid;
    border-color: var(--c-accent);
  }
  .pad.muted {
    border-color: var(--c-teal);
  }
  .pad.flash {
    animation: flash 140ms ease-out;
  }
  @keyframes flash {
    from {
      background: var(--c-accent);
      color: var(--c-on-accent);
    }
    to {
      background: var(--c-surface2);
    }
  }
  :global(.reduced-motion) .pad.flash {
    animation: none;
  }
  .status {
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  .count {
    font-size: var(--fs-sm);
  }
  .src {
    font-size: var(--fs-xs);
  }
</style>
