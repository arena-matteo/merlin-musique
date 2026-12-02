import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { colors, contrastPairs, contrastRatio, tokensStylesheet, setTheme } from './tokens';

describe('design tokens', () => {
  for (const theme of ['light', 'dark'] as const) {
    for (const [fg, bg, min] of contrastPairs) {
      it(`${theme}: ${fg} on ${bg} ≥ ${min}:1`, () => {
        const r = contrastRatio(colors[theme][fg], colors[theme][bg]);
        expect(r).toBeGreaterThanOrEqual(min);
      });
    }
  }

  it('contrast math matches known values', () => {
    expect(contrastRatio('#000000', '#ffffff')).toBeCloseTo(21, 5);
    expect(contrastRatio('#777777', '#ffffff')).toBeCloseTo(4.48, 1);
  });

  it('stylesheet defines both themes and system preference', () => {
    const css = tokensStylesheet();
    expect(css).toContain('--c-text:');
    expect(css).toContain('[data-theme="dark"]');
    expect(css).toContain('prefers-color-scheme: dark');
  });

  it('setTheme toggles the data-theme attribute', () => {
    setTheme('dark');
    expect(document.documentElement.dataset.theme).toBe('dark');
    setTheme('system');
    expect(document.documentElement.hasAttribute('data-theme')).toBe(false);
  });

  it('every CSS variable used in the app is defined', () => {
    const files: string[] = [];
    const walk = (d: string) => {
      for (const n of readdirSync(d)) {
        const p = join(d, n);
        if (statSync(p).isDirectory()) walk(p);
        else if (/\.(svelte|css|ts)$/.test(n) && !n.endsWith('.test.ts')) files.push(p);
      }
    };
    walk('src');
    const sources = files.map((f) => readFileSync(f, 'utf8')).join('\n');
    const defined = new Set<string>();
    for (const m of (tokensStylesheet() + sources).matchAll(/(?:^|[\s;{(])(--[a-z0-9-]+)\s*:/g)) defined.add(m[1]!);
    for (const m of sources.matchAll(/style:(--[a-z0-9-]+)/g)) defined.add(m[1]!);
    const used = new Set([...sources.matchAll(/var\((--[a-z0-9-]+)/g)].map((m) => m[1]!));
    const missing = [...used].filter((v) => !defined.has(v));
    expect(missing).toEqual([]);
  });
});
