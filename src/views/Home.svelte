<script lang="ts">
  import { app } from '../lib/app.svelte';
  import Button from '../lib/ui/Button.svelte';
  import ViewIcon from '../lib/shell/ViewIcon.svelte';
</script>

<div class="home">
  <h2>{app.t('home.title')}</h2>
  <p class="muted">{app.t('home.intro')}</p>
  <div class="cards">
    <Button logId="home.open_rhythm" size="lg" variant="primary" onclick={() => app.navigate('ritmo', 'link')}>
      <ViewIcon view="ritmo" />{app.t('home.openRhythm')}
    </Button>
    <Button logId="home.open_tuner" size="lg" onclick={() => app.navigate('accordatore', 'link')}>
      <ViewIcon view="accordatore" />{app.t('home.openTuner')}
    </Button>
    <Button logId="home.open_metronome" size="lg" onclick={() => app.navigate('metronomo', 'link')}>
      <ViewIcon view="metronomo" />{app.t('home.openMetronome')}
    </Button>
  </div>
</div>

<style>
  .home {
    max-width: 640px;
    margin: 0 auto;
    padding: var(--s-6) var(--s-5);
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  h2 {
    font-size: var(--fs-xxl);
  }
  .cards {
    display: flex;
    gap: var(--s-3);
    flex-wrap: wrap;
    margin-top: var(--s-3);
  }
</style>
