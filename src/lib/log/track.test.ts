import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { ActivityLog, MAX_BATCH, installGlobalErrorForwarding, type UiEvent } from './track';

describe('ActivityLog', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('batches events and flushes after the interval', async () => {
    const sent: UiEvent[][] = [];
    const log = new ActivityLog(async (b) => void sent.push(b), 250);
    log.view = 'metronomo';
    log.track('metronome.play');
    log.track('metronome.bpm_change', { from: 100, to: 104 });
    expect(sent).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(250);
    expect(sent).toHaveLength(1);
    expect(sent[0]).toEqual([
      { event: 'metronome.play', level: 'info', view: 'metronomo', ageMs: 250 },
      { event: 'metronome.bpm_change', level: 'info', view: 'metronomo', data: { from: 100, to: 104 }, ageMs: 250 },
    ]);
  });

  it('flushes immediately when the batch is full', async () => {
    const send = vi.fn(async () => {});
    const log = new ActivityLog(send, 10_000);
    for (let i = 0; i < MAX_BATCH; i++) log.track('ui.click', { i });
    await vi.advanceTimersByTimeAsync(0);
    expect(send).toHaveBeenCalledTimes(1);
    expect((send.mock.calls[0] as unknown as [UiEvent[]])[0]).toHaveLength(MAX_BATCH);
  });

  it('re-queues a failed batch and retries in order', async () => {
    let fail = true;
    const sent: UiEvent[][] = [];
    const log = new ActivityLog(async (b) => {
      if (fail) throw new Error('core not ready');
      sent.push(b);
    }, 100);
    log.track('nav.view_open', { view: 'home' });
    await vi.advanceTimersByTimeAsync(100);
    expect(log.pending()).toBe(1);
    fail = false;
    log.track('nav.view_open', { view: 'accordatore' });
    await vi.advanceTimersByTimeAsync(100);
    expect(sent.flat().map((e) => e.data?.view)).toEqual(['home', 'accordatore']);
    // the retried event keeps its original time: it waited two flush intervals
    expect(sent.flat().map((e) => e.ageMs)).toEqual([200, 100]);
  });

  it('turns invalid names into log.invalid_event', async () => {
    const sent: UiEvent[][] = [];
    const log = new ActivityLog(async (b) => void sent.push(b), 10);
    log.track('Bad Name', { x: 1 });
    await vi.advanceTimersByTimeAsync(10);
    expect(sent[0]?.[0]).toEqual({ event: 'log.invalid_event', level: 'warn', data: { name: 'Bad Name', x: 1 }, ageMs: 10 });
  });
});

describe('installGlobalErrorForwarding', () => {
  it('keeps the benign ResizeObserver notice out of ui.error', async () => {
    vi.useFakeTimers();
    const sent: UiEvent[][] = [];
    const target = new EventTarget() as unknown as Window;
    const log = new ActivityLog(async (b) => void sent.push(b), 10);
    installGlobalErrorForwarding(log, target);
    target.dispatchEvent(new ErrorEvent('error', { message: 'ResizeObserver loop completed with undelivered notifications.' }));
    await vi.advanceTimersByTimeAsync(10);
    expect(sent[0]?.[0]).toMatchObject({ event: 'ui.resize_observer_loop', level: 'debug' });
    vi.useRealTimers();
  });

  it('logs uncaught errors as ui.error', async () => {
    vi.useFakeTimers();
    const sent: UiEvent[][] = [];
    const log = new ActivityLog(async (b) => void sent.push(b), 10);
    installGlobalErrorForwarding(log, window);
    window.dispatchEvent(new ErrorEvent('error', { error: new Error('kaboom'), message: 'kaboom' }));
    await vi.advanceTimersByTimeAsync(10);
    const e = sent[0]?.[0];
    expect(e?.event).toBe('ui.error');
    expect(e?.level).toBe('error');
    expect(e?.data?.message).toBe('kaboom');
    vi.useRealTimers();
  });
});
