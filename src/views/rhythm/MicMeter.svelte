<!--
  Microphone hit meter (S7b): the level in the trigger band, the level that makes a hit
  and the noise floor, with a flash on every hit the core detects.
-->
<script lang="ts">
  import { app } from '../../lib/app.svelte';
  import { rhythmIO } from '../../lib/rhythm/rhythmIO.svelte';

  const LOW = -80;
  const pct = (db: number) => Math.max(0, Math.min(100, ((db - LOW) / -LOW) * 100));

  let flashing = $state(false);
  $effect(() => {
    if (!rhythmIO.micHit) return;
    flashing = false;
    requestAnimationFrame(() => (flashing = true));
  });

  const band = $derived(rhythmIO.micBand);
</script>

<div class="meter" aria-label={app.t('mic.meter')}>
  <div class="bar" class:flash={flashing}>
    {#if band}
      <div class="fill" class:over={band.db >= band.thresholdDb} style:width="{pct(band.db)}%"></div>
      <div class="floor" style:left="{pct(band.floorDb)}%" title={app.t('mic.floor', { db: Math.round(band.floorDb) })}></div>
      <div class="thr" style:left="{pct(band.thresholdDb)}%" title={app.t('mic.threshold', { db: Math.round(band.thresholdDb) })}></div>
    {/if}
  </div>
  <p class="small muted mono">
    {#if band}
      {app.t('mic.levels', { db: Math.round(band.db), thr: Math.round(band.thresholdDb) })}
    {:else}
      {app.t('mic.waiting')}
    {/if}
    {#if rhythmIO.micHit}
      · {app.t('mic.hitsHeard', { n: rhythmIO.micHit.n, db: Math.round(rhythmIO.micHit.db) })}
    {/if}
  </p>
</div>

<style>
  .meter {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }
  .bar {
    position: relative;
    height: 14px;
    border-radius: var(--r-sm);
    background: var(--c-surface3);
    overflow: hidden;
    border: 1px solid var(--c-border);
  }
  .bar.flash {
    animation: hit 220ms ease-out;
  }
  @keyframes hit {
    from {
      box-shadow: 0 0 0 3px var(--c-accent);
    }
  }
  :global(.reduced-motion) .bar.flash {
    animation: none;
  }
  .fill {
    position: absolute;
    inset: 0 auto 0 0;
    background: var(--c-text-muted);
  }
  .fill.over {
    background: var(--c-accent);
  }
  .thr,
  .floor {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
  }
  .thr {
    background: var(--c-text);
  }
  .floor {
    background: var(--c-border);
  }
  .small {
    margin: 0;
    font-size: var(--fs-xs);
  }
</style>
