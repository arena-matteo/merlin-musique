<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from './lib/app.svelte';
  import { transport } from './lib/audio/transport.svelte';
  import { track } from './lib/log';
  import { matchShortcut } from './lib/shell/shortcuts';
  import TabStrip from './lib/shell/TabStrip.svelte';
  import Toolbar from './lib/shell/Toolbar.svelte';
  import Sidebar from './lib/shell/Sidebar.svelte';
  import Inspector from './lib/shell/Inspector.svelte';
  import Home from './views/Home.svelte';
  import Settings from './views/Settings.svelte';
  import ComingSoon from './views/ComingSoon.svelte';
  import Metronome from './views/Metronome.svelte';
  import Tuner from './views/Tuner.svelte';
  import Rhythm from './views/Rhythm.svelte';
  import Ear from './views/Ear.svelte';
  import { metronome } from './lib/audio/metronome.svelte';

  onMount(() => {
    void app.load();
    void metronome.init();
    const ro = new ResizeObserver(([entry]) => entry && app.setWidth(entry.contentRect.width));
    ro.observe(document.documentElement);
    return () => ro.disconnect();
  });

  function isTextEntry(el: Element | null): boolean {
    if (!el) return false;
    const tag = el.tagName;
    return tag === 'INPUT' || tag === 'SELECT' || tag === 'TEXTAREA' || (el as HTMLElement).isContentEditable;
  }

  function onkeydown(e: KeyboardEvent) {
    const action = matchShortcut(e, app.mac);
    if (action) {
      e.preventDefault();
      track('shortcut.use', { action: action.type, ...(action.type === 'view' ? { target: action.view } : {}) });
      switch (action.type) {
        case 'newTab':
          return app.newTab('shortcut');
        case 'closeTab':
          return app.closeTab(app.tabs.active, 'shortcut');
        case 'nextTab':
          return app.cycleTab(1);
        case 'prevTab':
          return app.cycleTab(-1);
        case 'toggleSidebar':
          return app.toggleSidebar('shortcut');
        case 'toggleInspector':
          return app.toggleInspector('shortcut');
        case 'view':
          return app.navigate(action.view, 'shortcut');
      }
    }
    if (e.key === 'Escape') {
      app.closeInspectorOverlay();
      return;
    }
    // Space = play/stop, unless typing or a focused control should get it
    const active = document.activeElement;
    if (e.key === ' ' && !e.repeat && !isTextEntry(active) && !(active instanceof HTMLButtonElement) &&
        active?.getAttribute('role') !== 'tab') {
      e.preventDefault();
      track('shortcut.use', { action: 'playStop' });
      void transport.toggle('space');
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="shell">
  <TabStrip />
  <Toolbar />
  <div class="body">
    <Sidebar />
    <main>
      <div id="main-view" class="panel" role="tabpanel" aria-label={app.t(`nav.${app.activeView}`)}>
      {#key app.tabs.active}
        {#if app.activeView === 'home'}
          <Home />
        {:else if app.activeView === 'impostazioni'}
          <Settings />
        {:else if app.activeView === 'metronomo'}
          <Metronome />
        {:else if app.activeView === 'accordatore'}
          <Tuner />
        {:else if app.activeView === 'ritmo'}
          <Rhythm />
        {:else if app.activeView === 'orecchio'}
          <Ear />
        {:else}
          <ComingSoon view={app.activeView} />
        {/if}
      {/key}
      </div>
    </main>
    {#if app.inspectorOpen}<Inspector />{/if}
  </div>
</div>

<style>
  .shell {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .body {
    position: relative;
    flex: 1;
    display: flex;
    min-height: 0;
  }
  main {
    flex: 1;
    min-width: 0;
    overflow: auto;
    background: var(--c-surface);
  }
  .panel {
    height: 100%;
  }
</style>
