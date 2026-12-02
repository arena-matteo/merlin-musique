<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import Flag from '@lucide/svelte/icons/flag';
  import { app } from '../../lib/app.svelte';
  import { localized, type ModuleOutline } from '../../lib/exercises/types';

  interface Props {
    outline: ModuleOutline;
    onopen: (lessonId: string) => void;
  }

  let { outline, onopen }: Props = $props();
  const lang = $derived(app.settings.language);
</script>

<div class="list">
  {#each outline.levels as level, li (level.id)}
    <section>
      <h3>
        <span class="muted small">{app.t('rhythm.level', { n: li + 1 })}</span>
        {localized(level.title, lang)}
      </h3>
      <p class="muted">{localized(level.description, lang)}</p>
      {#each level.units as unit (unit.id)}
        <h4>{localized(unit.title, lang)}</h4>
        <ul>
          {#each unit.lessons as lesson (lesson.id)}
            <li>
              <button type="button" class="lesson" class:passed={lesson.passed} onclick={() => onopen(lesson.id)}>
                <span class="title">
                  {#if lesson.checkpoint}<Flag size={13} aria-label={app.t('rhythm.checkpoint')} />{/if}
                  {localized(lesson.title, lang)}
                </span>
                <span class="goal muted">{localized(lesson.goal, lang)}</span>
                <span class="meta small">
                  <span class="muted">{app.t('rhythm.minutes', { n: lesson.minutes })}</span>
                  {#if lesson.passed}
                    <span class="ok"><Check size={12} aria-hidden="true" />{app.t('rhythm.passed')}</span>
                  {/if}
                  {#if lesson.bestAccuracy !== null}
                    <span class="mono">{app.t('rhythm.best', { pct: Math.round(lesson.bestAccuracy * 100) })}</span>
                  {:else}
                    <span class="muted">{app.t('rhythm.notStarted')}</span>
                  {/if}
                </span>
              </button>
            </li>
          {/each}
        </ul>
      {/each}
    </section>
  {/each}
</div>

<style>
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--s-6);
  }
  h3 {
    display: flex;
    flex-direction: column;
    font-size: var(--fs-lg);
  }
  h4 {
    margin-top: var(--s-4);
    font-size: var(--fs-md);
    font-weight: 600;
  }
  ul {
    list-style: none;
    padding: 0;
    margin: var(--s-2) 0 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: var(--s-3);
  }
  .lesson {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--s-1);
    padding: var(--s-3) var(--s-4);
    border: 1px solid var(--c-border);
    border-radius: var(--r-md);
    background: var(--c-surface2);
    color: var(--c-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .lesson:hover {
    border-color: var(--c-control-border);
    background: var(--c-surface3);
  }
  .lesson:focus-visible {
    outline: 2px solid var(--c-focus);
  }
  .lesson.passed {
    border-left: 3px solid var(--c-success);
  }
  .title {
    display: flex;
    align-items: center;
    gap: var(--s-1);
    font-weight: 600;
  }
  .goal {
    font-size: var(--fs-sm);
  }
  .meta {
    display: flex;
    gap: var(--s-3);
    margin-top: auto;
    padding-top: var(--s-2);
  }
  .ok {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    color: var(--c-success);
  }
  .small {
    font-size: var(--fs-sm);
  }
</style>
