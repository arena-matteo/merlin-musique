import { describe, expect, it } from 'vitest';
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
});
