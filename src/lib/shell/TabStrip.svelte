<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus';
  import X from '@lucide/svelte/icons/x';
  import { app } from '../app.svelte';
  import ViewIcon from './ViewIcon.svelte';
  import { viewLabelKey } from './views';
  import { track } from '../log';

  let dragFrom = $state<number | null>(null);
  let dropAt = $state<number | null>(null);

  function onkeydown(e: KeyboardEvent, index: number, id: number) {
    const n = app.tabs.tabs.length;
    if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
      e.preventDefault();
      const j = (index + (e.key === 'ArrowRight' ? 1 : -1) + n) % n;
      if (e.altKey || e.shiftKey) app.moveTab(index, j, 'keyboard');
      else app.activateTab(app.tabs.tabs[j]!.id, 'keyboard');
      focusActive();
    } else if (e.key === 'Delete') {
      e.preventDefault();
      app.closeTab(id, 'shortcut');
      focusActive();
    }
  }

  function focusActive() {
    queueMicrotask(() => document.querySelector<HTMLElement>('.tab[aria-selected="true"]')?.focus());
  }

  function drop(to: number) {
    if (dragFrom !== null && dragFrom !== to) app.moveTab(dragFrom, to, 'drag');
    dragFrom = null;
    dropAt = null;
  }
</script>

<div class="strip" data-tauri-drag-region>
  <div class="tabs" role="tablist" aria-label={app.t('tabs.list')}>
    {#each app.tabs.tabs as tab, i (tab.id)}
      {@const selected = tab.id === app.tabs.active}
      <div
        class="tab"
        class:selected
        class:drop={dropAt === i && dragFrom !== i}
        role="tab"
        tabindex={selected ? 0 : -1}
        aria-selected={selected}
        aria-controls="main-view"
        draggable="true"
        onclick={() => app.activateTab(tab.id, 'click')}
        onauxclick={(e) => e.button === 1 && app.closeTab(tab.id, 'middle_click')}
        onkeydown={(e) => onkeydown(e, i, tab.id)}
        ondragstart={(e) => {
          dragFrom = i;
          e.dataTransfer?.setData('text/plain', String(tab.id));
          track('nav.tab_drag_start', { index: i });
        }}
        ondragover={(e) => {
          e.preventDefault();
          dropAt = i;
        }}
        ondragleave={() => (dropAt = null)}
        ondrop={(e) => {
          e.preventDefault();
          drop(i);
        }}
        ondragend={() => {
          dragFrom = null;
          dropAt = null;
        }}
      >
        <ViewIcon view={tab.view} size={15} />
        <span class="title">{app.t(viewLabelKey(tab.view))}</span>
        <button
          type="button"
          class="close"
          tabindex="-1"
          aria-label={app.t('tabs.close')}
          title={app.t('tabs.close')}
          onclick={(e) => {
            e.stopPropagation();
            app.closeTab(tab.id, 'button');
          }}><X size={13} aria-hidden="true" /></button
        >
      </div>
    {/each}
  </div>
  <button
    type="button"
    class="new"
    aria-label={app.t('tabs.newTab')}
    title="{app.t('tabs.newTab')} ({app.mac ? '⌘' : 'Ctrl'}+T)"
    onclick={() => app.newTab('button')}><Plus size={16} aria-hidden="true" /></button
  >
</div>

<style>
  .strip {
    display: flex;
    align-items: flex-end;
    gap: var(--s-1);
    height: 40px;
    padding: 6px var(--s-3) 0;
    background: var(--c-bg);
    min-width: 0;
  }
  .tabs {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    min-width: 0;
    overflow: hidden;
  }
  .tab {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s-2);
    height: 34px;
    min-width: 80px;
    max-width: 220px;
    flex: 1 1 180px;
    padding: 0 var(--s-2) 0 var(--s-3);
    border-radius: var(--r-md) var(--r-md) 0 0;
    color: var(--c-text-muted);
    cursor: default;
  }
  .tab:hover:not(.selected) {
    background: var(--c-surface3);
  }
  .tab.selected {
    background: var(--c-tab-active);
    color: var(--c-text);
    box-shadow: 0 -1px 3px var(--c-shadow);
  }
  .tab.drop::before {
    content: '';
    position: absolute;
    left: -2px;
    top: 6px;
    bottom: 6px;
    width: 2px;
    background: var(--c-accent);
  }
  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .close,
  .new {
    display: grid;
    place-items: center;
    border: 0;
    background: transparent;
    border-radius: 50%;
    cursor: pointer;
    color: inherit;
  }
  .close {
    width: 20px;
    height: 20px;
    flex-shrink: 0;
  }
  .new {
    width: 28px;
    height: 28px;
    margin-bottom: 3px;
    color: var(--c-text-muted);
  }
  .close:hover,
  .new:hover {
    background: var(--c-surface3);
    color: var(--c-text);
  }
</style>
