import { describe, expect, it } from 'vitest';
import {
  activateTab,
  activeTab,
  closeTab,
  cycleTab,
  initialTabs,
  moveTab,
  navigate,
  openTab,
} from './tabs';
import { matchShortcut, type KeyLike } from './shortcuts';

const key = (k: Partial<KeyLike> & { key: string }): KeyLike => ({
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  ...k,
});

describe('tabs', () => {
  it('opens next to the active tab and activates it', () => {
    let s = initialTabs();
    s = openTab(s, 'metronomo');
    s = activateTab(s, 1);
    s = openTab(s, 'accordatore');
    expect(s.tabs.map((t) => t.view)).toEqual(['home', 'accordatore', 'metronomo']);
    expect(activeTab(s).view).toBe('accordatore');
  });

  it('closing the active tab activates its right neighbour, else the left', () => {
    let s = openTab(openTab(initialTabs(), 'ritmo'), 'orecchio'); // home, ritmo, orecchio(active)
    s = activateTab(s, 2);
    s = closeTab(s);
    expect(activeTab(s).view).toBe('orecchio');
    s = closeTab(s);
    expect(activeTab(s).view).toBe('home');
  });

  it('closing the last tab leaves a new Home tab', () => {
    const s = closeTab(initialTabs('metronomo'));
    expect(s.tabs).toHaveLength(1);
    expect(activeTab(s).view).toBe('home');
  });

  it('cycles in both directions with wrap-around', () => {
    let s = openTab(openTab(initialTabs(), 'ritmo'), 'orecchio');
    s = cycleTab(s, 1);
    expect(activeTab(s).view).toBe('home');
    s = cycleTab(s, -1);
    expect(activeTab(s).view).toBe('orecchio');
  });

  it('reorders by drag and navigates in place', () => {
    let s = openTab(openTab(initialTabs(), 'ritmo'), 'orecchio');
    s = moveTab(s, 2, 0);
    expect(s.tabs.map((t) => t.view)).toEqual(['orecchio', 'home', 'ritmo']);
    s = navigate(s, 'impostazioni');
    expect(activeTab(s).view).toBe('impostazioni');
    expect(s.tabs).toHaveLength(3);
  });
});

describe('shortcuts', () => {
  it('uses Ctrl on Linux/Windows and Cmd on macOS', () => {
    expect(matchShortcut(key({ key: 't', ctrlKey: true }), false)).toEqual({ type: 'newTab' });
    expect(matchShortcut(key({ key: 't', ctrlKey: true }), true)).toBeNull();
    expect(matchShortcut(key({ key: 't', metaKey: true }), true)).toEqual({ type: 'newTab' });
    expect(matchShortcut(key({ key: 'w', ctrlKey: true }), false)).toEqual({ type: 'closeTab' });
  });

  it('Ctrl+Tab cycles on every platform', () => {
    expect(matchShortcut(key({ key: 'Tab', ctrlKey: true }), true)).toEqual({ type: 'nextTab' });
    expect(matchShortcut(key({ key: 'Tab', ctrlKey: true, shiftKey: true }), false)).toEqual({ type: 'prevTab' });
  });

  it('mod+0 toggles sidebar, mod+alt+0 the inspector (layout-independent)', () => {
    expect(matchShortcut(key({ key: '0', code: 'Digit0', ctrlKey: true }), false)).toEqual({ type: 'toggleSidebar' });
    expect(matchShortcut(key({ key: 'º', code: 'Digit0', metaKey: true, altKey: true }), true)).toEqual({
      type: 'toggleInspector',
    });
  });

  it('mod+1…7 jumps to a section', () => {
    expect(matchShortcut(key({ key: '4', code: 'Digit4', ctrlKey: true }), false)).toEqual({
      type: 'view',
      view: 'accordatore',
    });
    expect(matchShortcut(key({ key: '9', code: 'Digit9', ctrlKey: true }), false)).toBeNull();
  });

  it('ignores plain keys', () => {
    expect(matchShortcut(key({ key: 't' }), false)).toBeNull();
  });
});
