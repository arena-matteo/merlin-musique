import { VIEW_IDS, type ViewId } from './views';
import type { MessageKey } from '../i18n';

/** Global shortcuts (SPEC §2). `mod` = Cmd on macOS, Ctrl elsewhere. */
export type Action =
  | { type: 'newTab' }
  | { type: 'closeTab' }
  | { type: 'nextTab' }
  | { type: 'prevTab' }
  | { type: 'toggleSidebar' }
  | { type: 'toggleInspector' }
  | { type: 'view'; view: ViewId };

export interface KeyLike {
  key: string;
  code?: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

export function isMacPlatform(nav: { platform?: string; userAgent?: string } = navigator): boolean {
  return /Mac|iPhone|iPad/.test(nav.platform ?? '') || /Mac OS X/.test(nav.userAgent ?? '');
}

export function matchShortcut(e: KeyLike, mac: boolean): Action | null {
  const mod = mac ? e.metaKey : e.ctrlKey;
  // Ctrl+Tab cycles on every platform (browser convention)
  if (e.ctrlKey && e.key === 'Tab') return { type: e.shiftKey ? 'prevTab' : 'nextTab' };
  if (!mod) return null;
  const k = e.key.toLowerCase();
  // physical key for digits so Alt/Option layouts still work
  const digit = e.code?.startsWith('Digit') ? e.code.slice(5) : /^\d$/.test(e.key) ? e.key : null;
  if (digit === '0') return { type: e.altKey ? 'toggleInspector' : 'toggleSidebar' };
  if (e.altKey) return null;
  if (k === 't' && !e.shiftKey) return { type: 'newTab' };
  if (k === 'w' && !e.shiftKey) return { type: 'closeTab' };
  if (digit && !e.shiftKey) {
    const view = VIEW_IDS[Number(digit) - 1];
    if (view) return { type: 'view', view };
  }
  return null;
}

/** Rows for the shortcut map in Impostazioni. */
export function shortcutMap(mac: boolean): Array<{ keys: string; label: MessageKey }> {
  const m = mac ? '⌘' : 'Ctrl';
  const alt = mac ? '⌥' : 'Alt';
  return [
    { keys: `${m}+T`, label: 'shortcuts.newTab' },
    { keys: `${m}+W`, label: 'shortcuts.closeTab' },
    { keys: 'Ctrl+Tab', label: 'shortcuts.nextTab' },
    { keys: 'Ctrl+Shift+Tab', label: 'shortcuts.prevTab' },
    { keys: `${m}+0`, label: 'shortcuts.sidebar' },
    { keys: `${m}+${alt}+0`, label: 'shortcuts.inspector' },
    { keys: `${m}+1…7`, label: 'shortcuts.view' },
    { keys: 'Spazio / Space', label: 'shortcuts.playStop' },
  ];
}
