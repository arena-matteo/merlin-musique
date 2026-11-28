import type { ViewId } from './views';

/** Chrome-like tab strip model (SPEC §2). Pure: every method returns a new state. */
export interface Tab {
  id: number;
  view: ViewId;
}

export interface TabsState {
  tabs: Tab[];
  active: number;
  nextId: number;
}

export function initialTabs(view: ViewId = 'home'): TabsState {
  return { tabs: [{ id: 1, view }], active: 1, nextId: 2 };
}

export function openTab(s: TabsState, view: ViewId = 'home'): TabsState {
  const tab = { id: s.nextId, view };
  const i = s.tabs.findIndex((t) => t.id === s.active);
  const tabs = [...s.tabs];
  tabs.splice(i + 1, 0, tab);
  return { tabs, active: tab.id, nextId: s.nextId + 1 };
}

/** Closing the last tab leaves a fresh Home tab, like a browser window that stays open. */
export function closeTab(s: TabsState, id: number = s.active): TabsState {
  const i = s.tabs.findIndex((t) => t.id === id);
  if (i < 0) return s;
  const tabs = s.tabs.filter((t) => t.id !== id);
  if (tabs.length === 0) {
    return { tabs: [{ id: s.nextId, view: 'home' }], active: s.nextId, nextId: s.nextId + 1 };
  }
  const active = s.active === id ? tabs[Math.min(i, tabs.length - 1)]!.id : s.active;
  return { ...s, tabs, active };
}

export function activateTab(s: TabsState, id: number): TabsState {
  return s.tabs.some((t) => t.id === id) ? { ...s, active: id } : s;
}

export function cycleTab(s: TabsState, dir: 1 | -1): TabsState {
  const i = s.tabs.findIndex((t) => t.id === s.active);
  const n = s.tabs.length;
  return { ...s, active: s.tabs[(i + dir + n) % n]!.id };
}

export function moveTab(s: TabsState, from: number, to: number): TabsState {
  if (from === to || from < 0 || to < 0 || from >= s.tabs.length || to >= s.tabs.length) return s;
  const tabs = [...s.tabs];
  const [t] = tabs.splice(from, 1);
  tabs.splice(to, 0, t!);
  return { ...s, tabs };
}

/** Navigating from the sidebar changes the view of the active tab. */
export function navigate(s: TabsState, view: ViewId): TabsState {
  return { ...s, tabs: s.tabs.map((t) => (t.id === s.active ? { ...t, view } : t)) };
}

export function activeTab(s: TabsState): Tab {
  return s.tabs.find((t) => t.id === s.active) ?? s.tabs[0]!;
}
