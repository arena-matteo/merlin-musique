import { describe, expect, it } from 'vitest';
import { staveAt, xAt, type StaveGeometry } from './render';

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

describe('playhead position', () => {
  const meter = { num: 4, den: 4, grouping: [4] };
  it('sits on the drawn notes and interpolates between them', () => {
    // 4/4 bar from x=10, 200 wide; quarters drawn at uneven x (as the formatter places them)
    const geo = { ...g('treble', 0, 10, 40), anchors: [{ at: 0, x: 40 }, { at: 4, x: 90 }, { at: 8, x: 120 }, { at: 12, x: 170 }] };
    expect(xAt(geo, 0, meter)).toBe(40);
    expect(xAt(geo, 4, meter)).toBe(90);
    expect(xAt(geo, 12, meter)).toBe(170);
    expect(xAt(geo, 6, meter)).toBe(105);
    // after the last note: towards the bar end (x + width − 10)
    expect(xAt(geo, 14, meter)).toBe(185);
  });
  it('without notes it is linear inside the note area', () => {
    const geo = g('treble', 0, 10, 40);
    expect(xAt(geo, 0, meter)).toBe(30);
    expect(xAt(geo, 16, meter)).toBe(200);
  });
});

describe('triplets on the staff', () => {
  it('draws a bar of 8th triplets with brackets and anchors on the real times', async () => {
    const { renderStaff } = await import('./render');
    const { rhythmStaff } = await import('../rhythm/notation');
    const s = rhythmStaff({ extra: { meterSignature: '4/4', barPulses: [4], cellSlots: ['xxx', 'x.x', '..x', 'x..'] } })!;
    const el = document.createElement('div');
    document.body.appendChild(el);
    const r = renderStaff(el, {
      layout: 'treble',
      keySig: 'C',
      timeSig: s.timeSig,
      measures: s.measures,
      width: 600,
      colors: { text: '#000', accent: '#f80', muted: '#888' },
    });
    // three "3" brackets (beats 1–3), none on the plain quarter
    expect(el.querySelectorAll('.vf-tuplet')).toHaveLength(3);
    const anchors = r.staves[0]!.anchors!;
    expect(anchors).toHaveLength(8);
    // left to right in time
    expect(anchors.every((a, i) => i === 0 || a.x > anchors[i - 1]!.x)).toBe(true);
  });
});
