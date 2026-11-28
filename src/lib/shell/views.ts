import type { MessageKey } from '../i18n';

/** Sidebar order (SPEC §2). */
export const VIEW_IDS = [
  'home',
  'ritmo',
  'orecchio',
  'accordatore',
  'metronomo',
  'progressi',
  'impostazioni',
] as const;

export type ViewId = (typeof VIEW_IDS)[number];

export function viewLabelKey(id: ViewId): MessageKey {
  return `nav.${id}` as MessageKey;
}

export function isViewId(s: string): s is ViewId {
  return (VIEW_IDS as readonly string[]).includes(s);
}
