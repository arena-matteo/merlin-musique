import { describe, expect, it } from 'vitest';
import { eighthPulse, pulseBpm, quarterBpm } from './tempo';

describe('lesson tempo across meters', () => {
  it('counts 8ths in x/8 meters only', () => {
    expect(eighthPulse({ meter: '7-8-223' })).toBe(true);
    expect(eighthPulse({ meter: '5-8-32' })).toBe(true);
    expect(eighthPulse({ meter: '5-4' })).toBe(false);
    expect(eighthPulse({ meter: '4-4' })).toBe(false);
    expect(eighthPulse({})).toBe(false);
  });

  it('carries a slower 5/4 tempo to a 5/8 item at the same speed', () => {
    // the learner slows a 5/4 riff from 90 to 70 BPM
    const q = quarterBpm({ meter: '5-4' }, 70);
    expect(q).toBe(70);
    // the next 5/8 riff runs its 8th pulse at 140, i.e. the same 70 quarter notes
    expect(pulseBpm({ meter: '5-8-32' }, q)).toBe(140);
    // and back: 160 on a 7/8 item is 80 for a 4/4 one
    expect(pulseBpm({ meter: '4-4' }, quarterBpm({ meter: '7-8-223' }, 160))).toBe(80);
  });
});
