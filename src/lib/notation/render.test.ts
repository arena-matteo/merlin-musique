import { describe, expect, it } from 'vitest';
import { staveAt, type StaveGeometry } from './render';

const g = (clef: 'treble' | 'bass', bar: number, x: number, top: number): StaveGeometry => ({
  clef, bar, x, width: 200, top, spacing: 10, noteStartX: x + 20,
});

describe('staff hit testing', () => {
  it('finds the staff and bar under the pointer on a grand staff', () => {
    const staves = [g('treble', 0, 10, 40), g('bass', 0, 10, 130), g('treble', 1, 210, 40), g('bass', 1, 210, 130)];
    expect(staveAt(staves, 50, 60)).toMatchObject({ clef: 'treble', bar: 0 });
    expect(staveAt(staves, 50, 150)).toMatchObject({ clef: 'bass', bar: 0 });
    expect(staveAt(staves, 300, 35)).toMatchObject({ clef: 'treble', bar: 1 }); // a ledger note above
    expect(staveAt(staves, 300, 105)).toMatchObject({ clef: 'treble' }); // nearer the treble staff
    expect(staveAt(staves, 5, 60)).toBeNull(); // left of the staff
    expect(staveAt(staves, 50, 400)).toBeNull(); // far below
  });
});
