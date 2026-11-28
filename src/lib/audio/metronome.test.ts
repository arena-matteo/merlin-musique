import { describe, expect, it } from 'vitest';
import {
  TapTempo,
  cycleBeat,
  defaultGrouping,
  defaultParams,
  grouping,
  isValidGrouping,
  meterLabel,
  toggleGroupSize,
  withMeter,
} from './metronome';

describe('metronome model', () => {
  it('default groupings match the Rust sequencer', () => {
    expect(defaultGrouping(4, 4)).toEqual([1, 1, 1, 1]);
    expect(defaultGrouping(6, 8)).toEqual([3, 3]);
    expect(defaultGrouping(5, 8)).toEqual([2, 3]);
    expect(defaultGrouping(7, 8)).toEqual([2, 2, 3]);
    expect(defaultGrouping(11, 8)).toEqual([2, 2, 2, 2, 3]);
  });

  it('serialises 16-slot arrays like SeqParams', () => {
    const p = withMeter(defaultParams(), 7, 8);
    expect(p.groups).toHaveLength(16);
    expect(p.beats).toHaveLength(16);
    expect(grouping(p)).toEqual([2, 2, 3]);
    expect(p.beats.slice(0, 3)).toEqual(['accent', 'normal', 'normal']);
    expect(meterLabel(p)).toBe('7/8 (2+2+3)');
    expect(meterLabel(withMeter(p, 6, 8))).toBe('6/8');
  });

  it('switching to an odd meter drops drum loops', () => {
    const p = { ...defaultParams(), sound: { kind: 'groove', style: 'funk' } as const };
    expect(withMeter(p, 7, 8).sound).toEqual({ kind: 'click', style: 'tick' });
    expect(withMeter(p, 4, 4).sound.kind).toBe('groove');
  });

  it('beat click cycles normal → accent → mute', () => {
    expect(cycleBeat('normal')).toBe('accent');
    expect(cycleBeat('accent')).toBe('mute');
    expect(cycleBeat('mute')).toBe('normal');
  });

  it('editing a group keeps the sum (7/8 = 2+2+3 → 3+2+2)', () => {
    expect(toggleGroupSize([2, 2, 3], 0)).toEqual([3, 2, 2]);
    expect(toggleGroupSize([2, 2, 3], 2)).toEqual([2, 3, 2]);
    expect(toggleGroupSize([2, 3], 1)).toEqual([3, 2]);
    expect(toggleGroupSize([3, 3], 0)).toBeNull();
    expect(isValidGrouping([2, 2, 3], 7, 8)).toBe(true);
    expect(isValidGrouping([4, 3], 7, 8)).toBe(false);
  });
});

describe('tap tempo', () => {
  it('averages the last four intervals', () => {
    const t = new TapTempo();
    expect(t.tap(0)).toBeNull();
    expect(t.tap(500)).toBe(120);
    t.tap(1000);
    t.tap(1500);
    expect(t.tap(2000)).toBe(120);
    // a slower tap shifts the average of the last four intervals
    expect(t.tap(2600)).toBe(Math.round((60_000 * 4) / (2600 - 500)));
  });

  it('resets after 2 s without taps', () => {
    const t = new TapTempo();
    t.tap(0);
    t.tap(600);
    expect(t.tap(5000)).toBeNull();
    expect(t.count()).toBe(1);
  });

  it('clamps to 30–300 BPM', () => {
    const t = new TapTempo();
    t.tap(0);
    expect(t.tap(100)).toBe(300);
    const u = new TapTempo();
    u.tap(0);
    expect(u.tap(1999)).toBe(30);
  });
});
