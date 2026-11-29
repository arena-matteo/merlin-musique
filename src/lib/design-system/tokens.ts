/**
 * Design tokens (STYLE_GUIDE §5): neutral greys, one warm accent (amber),
 * one cool accent (teal) used for timing early/late. Both themes must meet
 * WCAG 2.2 AA — enforced by tokens.test.ts.
 */

export type ThemeName = 'light' | 'dark';

export interface ColorTokens {
  bg: string;
  surface: string;
  surface2: string;
  surface3: string;
  border: string;
  controlBorder: string;
  text: string;
  textMuted: string;
  accent: string;
  accentText: string;
  onAccent: string;
  teal: string;
  danger: string;
  success: string;
  focus: string;
  tabActive: string;
  shadow: string;
}

export const colors: Record<ThemeName, ColorTokens> = {
  light: {
    bg: '#eceae6',
    surface: '#ffffff',
    surface2: '#f5f4f1',
    surface3: '#e4e2dd',
    border: '#d6d3cc',
    controlBorder: '#86837c',
    text: '#1d1c1a',
    textMuted: '#57544e',
    accent: '#b45309',
    accentText: '#9a4507',
    onAccent: '#ffffff',
    teal: '#0f766e',
    danger: '#b91c1c',
    success: '#15803d',
    focus: '#b45309',
    tabActive: '#ffffff',
    shadow: 'rgba(0, 0, 0, 0.08)',
  },
  dark: {
    bg: '#121211',
    surface: '#1d1d1b',
    surface2: '#252523',
    surface3: '#30302d',
    border: '#3a3a36',
    controlBorder: '#86857e',
    text: '#eeede9',
    textMuted: '#aeada6',
    accent: '#f59e0b',
    accentText: '#fbbf24',
    onAccent: '#1d1c1a',
    teal: '#2dd4bf',
    danger: '#f87171',
    success: '#4ade80',
    focus: '#fbbf24',
    tabActive: '#1d1d1b',
    shadow: 'rgba(0, 0, 0, 0.4)',
  },
};

export const radius = { sm: '6px', md: '10px', lg: '14px', pill: '999px' } as const;
export const space = { 1: '4px', 2: '8px', 3: '12px', 4: '16px', 5: '24px', 6: '32px' } as const;
export const font = {
  family: "system-ui, -apple-system, 'Segoe UI', Roboto, Ubuntu, sans-serif",
  mono: "ui-monospace, 'SF Mono', 'Cascadia Mono', 'DejaVu Sans Mono', monospace",
  size: { xs: '11px', sm: '12px', md: '13px', lg: '15px', xl: '20px', xxl: '32px', display: '56px' },
} as const;

/** Pairs that must meet AA: [foreground, background, minimum ratio]. */
export const contrastPairs: Array<[keyof ColorTokens, keyof ColorTokens, number]> = [
  ['text', 'bg', 4.5],
  ['text', 'surface', 4.5],
  ['text', 'surface2', 4.5],
  ['text', 'surface3', 4.5],
  ['textMuted', 'surface', 4.5],
  ['textMuted', 'surface2', 4.5],
  ['textMuted', 'bg', 4.5],
  ['accentText', 'surface', 4.5],
  ['onAccent', 'accent', 4.5],
  ['teal', 'surface', 4.5],
  ['danger', 'surface', 4.5],
  ['success', 'surface', 4.5],
  ['controlBorder', 'surface', 3],
  ['controlBorder', 'surface2', 3],
  ['focus', 'surface', 3],
  ['focus', 'bg', 3],
  ['accent', 'surface', 3],
];

function channel(c: number): number {
  const s = c / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

export function luminance(hex: string): number {
  const h = hex.replace('#', '');
  const n = parseInt(h.length === 3 ? h.replace(/./g, (x) => x + x) : h, 16);
  const r = (n >> 16) & 255;
  const g = (n >> 8) & 255;
  const b = n & 255;
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

export function contrastRatio(a: string, b: string): number {
  const la = luminance(a);
  const lb = luminance(b);
  const [hi, lo] = la > lb ? [la, lb] : [lb, la];
  return (hi + 0.05) / (lo + 0.05);
}

/** camelCase → kebab-case; digits stay attached ("surface3" → "surface3", as the components use it). */
function kebab(s: string): string {
  return s.replace(/[A-Z]/g, (m) => '-' + m.toLowerCase());
}

/** CSS custom properties for one theme. */
export function themeCss(theme: ThemeName): string {
  return Object.entries(colors[theme])
    .map(([k, v]) => `--c-${kebab(k)}: ${v};`)
    .join(' ');
}

/** Full stylesheet: light on :root, dark via data-theme or system preference. */
export function tokensStylesheet(): string {
  const shared = [
    ...Object.entries(radius).map(([k, v]) => `--r-${k}: ${v};`),
    ...Object.entries(space).map(([k, v]) => `--s-${k}: ${v};`),
    `--font: ${font.family};`,
    `--font-mono: ${font.mono};`,
    ...Object.entries(font.size).map(([k, v]) => `--fs-${k}: ${v};`),
  ].join(' ');
  return [
    `:root { ${shared} ${themeCss('light')} color-scheme: light; }`,
    `:root[data-theme="dark"] { ${themeCss('dark')} color-scheme: dark; }`,
    `@media (prefers-color-scheme: dark) { :root:not([data-theme="light"]) { ${themeCss('dark')} color-scheme: dark; } }`,
  ].join('\n');
}

export function applyTokens(doc: Document = document): void {
  let el = doc.getElementById('mm-tokens') as HTMLStyleElement | null;
  if (!el) {
    el = doc.createElement('style');
    el.id = 'mm-tokens';
    doc.head.appendChild(el);
  }
  el.textContent = tokensStylesheet();
}

/** `system` removes the attribute so the media query decides. */
export function setTheme(theme: 'system' | ThemeName, doc: Document = document): void {
  if (theme === 'system') doc.documentElement.removeAttribute('data-theme');
  else doc.documentElement.setAttribute('data-theme', theme);
}
