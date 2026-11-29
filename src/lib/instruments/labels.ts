/** Accessible labels of the instrument views (kept here: shared by Phase 3 and Phase 4). */
export const LABELS = {
  it: {
    keyboard: 'Tastiera',
    fretboard: 'Manico',
    string: 'Corda {n}',
    open: 'a vuoto',
    fret: 'tasto {n}',
    pressed: 'suonata',
  },
  en: {
    keyboard: 'Keyboard',
    fretboard: 'Fretboard',
    string: 'String {n}',
    open: 'open',
    fret: 'fret {n}',
    pressed: 'sounding',
  },
} as const;

export type Lang = keyof typeof LABELS;

export function label(lang: Lang, key: keyof (typeof LABELS)['it'], n?: number): string {
  return LABELS[lang][key].replace('{n}', String(n ?? ''));
}
