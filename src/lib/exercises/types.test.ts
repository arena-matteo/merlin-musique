import { describe, expect, it } from 'vitest';
import { localized, optionLabel } from './types';

describe('exercise texts', () => {
  it('localizes with Italian fallback', () => {
    expect(localized({ it: 'Terza', en: 'Third' }, 'en')).toBe('Third');
    expect(localized({ it: 'Terza' }, 'en')).toBe('Terza');
    expect(localized({ en: 'Only English' }, 'it')).toBe('Only English');
    expect(localized(undefined, 'it')).toBe('');
  });

  it('labels options from label, text or id', () => {
    expect(optionLabel({ id: 'first', label: { it: 'Il primo', en: 'The first' } }, 'en')).toBe('The first');
    expect(optionLabel({ id: 'm3', text: 'm3' }, 'it')).toBe('m3');
    expect(optionLabel({ id: 'x' }, 'it')).toBe('x');
  });
});
