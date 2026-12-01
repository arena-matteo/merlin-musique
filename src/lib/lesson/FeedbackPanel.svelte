<script lang="ts">
  import ArrowLeft from '@lucide/svelte/icons/arrow-left';
  import ArrowRight from '@lucide/svelte/icons/arrow-right';
  import Check from '@lucide/svelte/icons/check';
  import X from '@lucide/svelte/icons/x';
  import { app } from '../app.svelte';
  import { fillMessage, localized, optionLabel, type ExerciseView, type Item, type Localized, type Score, type UserAnswer } from '../exercises/types';
  import { direction, formatOffset, grade, type Grade } from '../rhythm/taps';
  import { restyleCounts } from '../rhythm/counting';
  import Button from '../ui/Button.svelte';

  interface Props {
    item: Item;
    exercise: ExerciseView | null;
    score: Score;
    answer: UserAnswer | null;
    messages: Record<string, Localized>;
    oncontinue: () => void;
  }

  let { item, exercise, score, answer, messages, oncontinue }: Props = $props();
  const lang = $derived(app.settings.language);

  const tone = $derived(score.correct ? 'ok' : score.accuracy >= 0.5 ? 'partial' : 'wrong');
  const title = $derived(score.correct ? app.t('lesson.correct') : tone === 'partial' ? app.t('lesson.partial') : app.t('lesson.wrong'));

  // taps: one marker per expected onset
  const offsets = $derived((score.details['offsetsMs'] as Array<number | null> | undefined) ?? null);
  const windows = $derived.by((): [number, number, number] => {
    const w = score.details['windowsMs'] as number[] | undefined;
    return w && w.length === 3 ? [w[0]!, w[1]!, w[2]!] : [20, 45, 70];
  });
  const extra = $derived((score.details['extra'] as number | undefined) ?? 0);
  const gradeLabel: Record<Grade, string> = $derived({
    perfect: app.t('rhythm.gradePerfect'),
    good: app.t('rhythm.gradeGood'),
    ok: app.t('rhythm.gradeOk'),
    miss: app.t('rhythm.gradeMiss'),
  });

  // choices: the right option
  const expectedLabel = $derived.by(() => {
    if (score.expected.type !== 'choice' || item.question.type !== 'choice') return null;
    const o = item.question.options.find((x) => x.id === score.expected['id']);
    return o ? optionLabel(o, lang) : null;
  });

  // slots: hit / missed / extra per step
  const slotCells = $derived.by(() => {
    if (score.expected.type !== 'slots' || item.question.type !== 'slots') return null;
    const exp = new Set((score.expected['slots'] as number[]) ?? []);
    const given = new Set(answer?.type === 'slots' ? answer.slots : []);
    return Array.from({ length: item.question.steps }, (_, s) =>
      exp.has(s) && given.has(s) ? 'hit' : exp.has(s) ? 'missed' : given.has(s) ? 'extra' : 'empty',
    );
  });
  const perBeat = $derived(item.question.type === 'slots' ? item.question.stepsPerBeat : 4);

  const texts = $derived(
    score.feedback
      .map((f) => {
        const m = messages[f.code];
        return m ? restyleCounts(fillMessage(localized(m, lang), f.params), app.settings.counting.style) : null;
      })
      // a message whose placeholders could not be filled says nothing useful
      .filter((t): t is string => t !== null && !/\{\w+\}/.test(t)),
  );
  const explanation = $derived(localized(exercise?.explanation, lang));

  let button = $state<HTMLDivElement | null>(null);
  $effect(() => {
    // keyboard users continue with Enter / Space right away
    button?.querySelector('button')?.focus();
  });
</script>

<section class="fb {tone}" aria-live="polite">
  <header>
    <span class="icon" aria-hidden="true">{#if score.correct}<Check size={18} />{:else}<X size={18} />{/if}</span>
    <strong>{title}</strong>
    {#if item.kind !== 'concept_card'}
      <span class="muted">{app.t('lesson.accuracy', { pct: Math.round(score.accuracy * 100) })}</span>
    {/if}
  </header>

  {#if offsets}
    <ol class="onsets">
      {#each offsets as o, i (i)}
        {@const g = grade(o, windows)}
        {@const d = direction(o, windows[0])}
        <li class="onset {g}" title={gradeLabel[g]}>
          <span class="n">{i + 1}</span>
          {#if d === 'early'}<ArrowLeft size={13} aria-label={app.t('rhythm.early')} />{:else if d === 'late'}<ArrowRight
              size={13}
              aria-label={app.t('rhythm.late')}
            />{:else if d === 'on'}<Check size={13} aria-label={app.t('rhythm.onBeat')} />{:else}<X
              size={13}
              aria-label={app.t('rhythm.missed')}
            />{/if}
          <span class="mono">{o === null ? '—' : formatOffset(o)}</span>
        </li>
      {/each}
    </ol>
    <p class="muted small">
      {app.t('rhythm.meanOffset', {
        ms: formatOffset((score.details['meanMs'] as number) ?? 0),
        sd: Math.round((score.details['sdMs'] as number) ?? 0),
      })}{#if extra > 0}{' · '}{app.t('rhythm.extra', { n: extra })}{/if}
    </p>
  {/if}

  {#if slotCells}
    <div class="slots">
      {#each slotCells as c, s (s)}
        <span class="slot {c}" class:beat={s % perBeat === 0}></span>
      {/each}
    </div>
  {/if}

  {#if expectedLabel && !score.correct}
    <p>{app.t('lesson.expected', { answer: expectedLabel })}</p>
  {/if}

  {#each texts as t (t)}
    <p>{t}</p>
  {/each}

  {#if explanation}
    <details open={!score.correct}>
      <summary>{app.t('lesson.explanation')}</summary>
      <p>{explanation}</p>
    </details>
  {/if}

  <div class="next" bind:this={button}>
    <Button logId="lesson.continue" variant="primary" onclick={oncontinue}>{app.t('lesson.continue')}</Button>
  </div>
</section>

<style>
  .fb {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-4);
    border-radius: var(--r-md);
    border: 1px solid var(--c-border);
    border-left-width: 4px;
    background: var(--c-surface2);
  }
  .fb.ok {
    border-left-color: var(--c-success);
  }
  .fb.partial {
    border-left-color: var(--c-accent);
  }
  .fb.wrong {
    border-left-color: var(--c-danger);
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }
  .ok .icon {
    color: var(--c-success);
  }
  .partial .icon {
    color: var(--c-accent);
  }
  .wrong .icon {
    color: var(--c-danger);
  }
  .onsets {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .onset {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px var(--s-2);
    border-radius: var(--r-pill);
    border: 1px solid var(--c-border);
    font-size: var(--fs-sm);
  }
  .onset .n {
    color: var(--c-text-muted);
    font-size: var(--fs-xs);
  }
  .onset.perfect {
    border-color: var(--c-success);
    color: var(--c-success);
  }
  .onset.good {
    border-color: var(--c-teal);
    color: var(--c-teal);
  }
  .onset.ok {
    border-color: var(--c-accent);
    color: var(--c-accent-text);
  }
  .onset.miss {
    border-color: var(--c-danger);
    color: var(--c-danger);
  }
  .slots {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
  }
  .slot {
    width: 16px;
    height: 22px;
    border-radius: 3px;
    border: 1px solid var(--c-border);
  }
  .slot.beat {
    margin-left: 6px;
  }
  .slot.hit {
    background: var(--c-success);
    border-color: var(--c-success);
  }
  .slot.missed {
    border: 2px solid var(--c-danger);
  }
  .slot.extra {
    background: var(--c-danger);
    border-color: var(--c-danger);
    opacity: 0.6;
  }
  .small {
    font-size: var(--fs-sm);
  }
  summary {
    cursor: pointer;
    color: var(--c-text-muted);
  }
  .next {
    margin-top: var(--s-2);
  }
</style>
