/**
 * Activity log, UI side (D-16, SPEC §9).
 *
 * Every user interaction calls `track(event, data)`. Events are batched and
 * sent to the Rust core (`log_ui_events`) at most every 250 ms, or sooner when
 * the batch is full. Nothing leaves the machine: the core writes local files.
 */

export type LogLevel = 'error' | 'warn' | 'info' | 'debug';

export interface UiEvent {
  event: string;
  level?: LogLevel;
  view?: string;
  data?: Record<string, unknown>;
  /** Milliseconds between `track()` and sending; the core back-dates the event by this. */
  ageMs?: number;
}

/** Queued event with the time it was tracked. */
interface Queued {
  e: UiEvent;
  at: number;
}

export type Sender = (events: UiEvent[]) => Promise<unknown>;

export const FLUSH_MS = 250;
export const MAX_BATCH = 50;
/** Events kept while the core is unreachable; older ones are dropped first. */
export const MAX_PENDING = 2000;

const EVENT_NAME = /^[a-z0-9_]+(\.[a-z0-9_]+)+$/;

export class ActivityLog {
  private queue: Queued[] = [];
  private timer: ReturnType<typeof setTimeout> | null = null;
  private sending = false;
  private dropped = 0;
  view: string | undefined;

  constructor(
    private send: Sender,
    private flushMs = FLUSH_MS,
  ) {}

  track(event: string, data?: Record<string, unknown>, level: LogLevel = 'info'): void {
    if (!EVENT_NAME.test(event)) {
      // keep the bad name visible to developers instead of silently losing it
      data = { name: event, ...data };
      event = 'log.invalid_event';
      level = 'warn';
    }
    const e: UiEvent = { event, level };
    if (this.view) e.view = this.view;
    if (data && Object.keys(data).length > 0) e.data = data;
    this.queue.push({ e, at: Date.now() });
    if (this.queue.length > MAX_PENDING) {
      const over = this.queue.length - MAX_PENDING;
      this.queue.splice(0, over);
      this.dropped += over;
    }
    if (this.queue.length >= MAX_BATCH) void this.flush();
    else this.schedule();
  }

  private schedule(): void {
    if (this.timer === null) {
      this.timer = setTimeout(() => {
        this.timer = null;
        void this.flush();
      }, this.flushMs);
    }
  }

  /** Send everything queued. Failed batches are put back and retried later. */
  async flush(): Promise<void> {
    if (this.timer !== null) {
      clearTimeout(this.timer);
      this.timer = null;
    }
    if (this.sending || this.queue.length === 0) return;
    this.sending = true;
    if (this.dropped > 0) {
      this.queue.unshift({ e: { event: 'log.ui_dropped', level: 'warn', data: { count: this.dropped } }, at: Date.now() });
      this.dropped = 0;
    }
    const batch = this.queue.splice(0, MAX_BATCH);
    const now = Date.now();
    try {
      await this.send(batch.map((q) => ({ ...q.e, ageMs: Math.max(0, now - q.at) })));
    } catch {
      this.queue.unshift(...batch);
      this.sending = false;
      this.schedule();
      return;
    }
    this.sending = false;
    if (this.queue.length > 0) {
      if (this.queue.length >= MAX_BATCH) await this.flush();
      else this.schedule();
    }
  }

  pending(): number {
    return this.queue.length;
  }
}

function describeError(err: unknown): Record<string, unknown> {
  if (err instanceof Error) return { message: err.message, name: err.name, stack: err.stack };
  return { message: String(err) };
}

/** Forward uncaught errors and unhandled rejections as `ui.error`. */
export function installGlobalErrorForwarding(log: ActivityLog, target: Window = window): void {
  target.addEventListener('error', (e: ErrorEvent) => {
    // a benign layout notice of WebKit/Chromium, not an app error
    if (typeof e.message === 'string' && e.message.startsWith('ResizeObserver loop')) {
      log.track('ui.resize_observer_loop', { message: e.message }, 'debug');
      return;
    }
    log.track(
      'ui.error',
      {
        kind: 'error',
        ...describeError(e.error ?? e.message),
        source: e.filename,
        line: e.lineno,
        col: e.colno,
      },
      'error',
    );
  });
  target.addEventListener('unhandledrejection', (e: PromiseRejectionEvent) => {
    log.track('ui.error', { kind: 'unhandledrejection', ...describeError(e.reason) }, 'error');
  });
}
