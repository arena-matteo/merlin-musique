import { invoke } from '@tauri-apps/api/core';
import { ActivityLog, installGlobalErrorForwarding, type LogLevel } from './track';

/** App-wide activity log instance; sends batches to the Rust core. */
export const activityLog = new ActivityLog((events) => invoke('log_ui_events', { events }));

export function track(event: string, data?: Record<string, unknown>, level?: LogLevel): void {
  activityLog.track(event, data, level);
}

export function setLogView(view: string): void {
  activityLog.view = view;
}

export function startActivityLog(): void {
  installGlobalErrorForwarding(activityLog);
  window.addEventListener('beforeunload', () => void activityLog.flush());
  track('ui.ready', { width: window.innerWidth, height: window.innerHeight });
}

export type { LogLevel };
