<script lang="ts">
  import { app } from '../app.svelte';
  import ViewIcon from './ViewIcon.svelte';
  import { VIEW_IDS, viewLabelKey } from './views';

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp' && e.key !== 'Home' && e.key !== 'End') return;
    e.preventDefault();
    const list = (e.currentTarget as HTMLElement).closest('ul')!;
    const items = [...list.querySelectorAll<HTMLElement>('button')];
    const i = items.indexOf(document.activeElement as HTMLElement);
    const j =
      e.key === 'Home'
        ? 0
        : e.key === 'End'
          ? items.length - 1
          : (i + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length;
    items[j]?.focus();
  }
</script>

<nav class="sidebar" class:compact={app.sidebarCompact} aria-label={app.t('nav.sections')}>
  <ul role="list">
    {#each VIEW_IDS as view, i (view)}
      {@const label = app.t(viewLabelKey(view))}
      {@const current = app.activeView === view}
      <li>
        <button
          type="button"
          aria-current={current ? 'page' : undefined}
          title={app.sidebarCompact ? `${label} (${app.mac ? '⌘' : 'Ctrl'}+${i + 1})` : undefined}
          aria-label={app.sidebarCompact ? label : undefined}
          onclick={() => app.navigate(view, 'sidebar')}
          {onkeydown}
        >
          <ViewIcon {view} />
          {#if !app.sidebarCompact}<span>{label}</span>{/if}
        </button>
      </li>
      {#if view === 'progressi'}<li class="sep" aria-hidden="true"></li>{/if}
    {/each}
  </ul>
</nav>

<style>
  .sidebar {
    width: 208px;
    flex-shrink: 0;
    padding: var(--s-3) var(--s-2);
    background: var(--c-surface2);
    border-right: 1px solid var(--c-border);
    overflow-y: auto;
    transition: width 150ms;
  }
  .sidebar.compact {
    width: 56px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  button {
    width: 100%;
    display: flex;
    align-items: center;
    gap: var(--s-3);
    height: 34px;
    padding: 0 var(--s-3);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--c-text);
    cursor: pointer;
    text-align: left;
  }
  .compact button {
    justify-content: center;
    padding: 0;
  }
  button:hover {
    background: var(--c-surface3);
  }
  button[aria-current='page'] {
    background: var(--c-surface3);
    font-weight: 600;
    box-shadow: inset 3px 0 0 var(--c-accent);
  }
  .sep {
    height: 1px;
    margin: var(--s-2) var(--s-2);
    background: var(--c-border);
  }
</style>
