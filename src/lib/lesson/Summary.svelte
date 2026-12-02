<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import X from '@lucide/svelte/icons/x';
  import { app } from '../app.svelte';
  import { localized, type LessonProgress, type LessonView } from '../exercises/types';
  import type { LessonSummary } from './flow';
  import Button from '../ui/Button.svelte';

  interface Props {
    lesson: LessonView;
    summary: LessonSummary;
    saved: LessonProgress | null;
    onretry: () => void;
    onclose: () => void;
  }

  let { lesson, summary, saved, onretry, onclose }: Props = $props();
  const lang = $derived(app.settings.language);
  const pct = (x: number) => Math.round(x * 100);
  const prompt = (id: string) => localized(lesson.exercises.find((e) => e.id === id)?.prompt, lang);
</script>

<section class="summary" aria-live="polite">
  <h3>{app.t('lesson.summaryTitle')}</h3>
  <p class="headline" class:passed={summary.passed}>
    <strong>{app.t('lesson.accuracy', { pct: pct(summary.accuracy) })}</strong>
    {summary.passed ? app.t('lesson.summaryPassed') : app.t('lesson.summaryFailed')}
  </p>
  <table>
    <thead>
      <tr><th>{app.t('lesson.summaryExercise')}</th><th>{app.t('lesson.summaryResult')}</th></tr>
    </thead>
    <tbody>
      {#each summary.exercises.filter((e) => e.passed !== null) as e (e.id)}
        <tr class:failed={e.passed === false}>
          <td>{prompt(e.id)}</td>
          <td class="res">
            {#if e.passed}<Check size={14} aria-hidden="true" />{:else}<X size={14} aria-hidden="true" />{/if}
            <span class="mono">{pct(e.accuracy)}%</span>
            <span class="muted small">{app.t('lesson.summaryMin', { pct: pct(e.minAccuracy) })}</span>
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if saved}
    <p class="muted small">{app.t('lesson.summaryBest', { pct: pct(saved.bestAccuracy), n: saved.attempts })}</p>
  {/if}
  <div class="actions">
    <Button logId="lesson.repeat" onclick={onretry}>{app.t('lesson.repeat')}</Button>
    <Button logId="lesson.to_list" variant="primary" onclick={onclose}>{app.t('lesson.toList')}</Button>
  </div>
</section>

<style>
  .summary {
    display: flex;
    flex-direction: column;
    gap: var(--s-4);
  }
  h3 {
    font-size: var(--fs-xl, var(--fs-lg));
  }
  .headline {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    padding: var(--s-3) var(--s-4);
    border-radius: var(--r-md);
    border-left: 4px solid var(--c-accent);
    background: var(--c-surface2);
  }
  .headline.passed {
    border-left-color: var(--c-success);
  }
  table {
    border-collapse: collapse;
    width: 100%;
  }
  th {
    text-align: left;
    font-size: var(--fs-sm);
    color: var(--c-text-muted);
    font-weight: 500;
    padding: var(--s-1) var(--s-2);
  }
  td {
    padding: var(--s-2);
    border-top: 1px solid var(--c-border);
  }
  tr.failed td {
    color: var(--c-danger);
  }
  .res {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    white-space: nowrap;
  }
  .small {
    font-size: var(--fs-sm);
  }
  .actions {
    display: flex;
    gap: var(--s-3);
  }
</style>
