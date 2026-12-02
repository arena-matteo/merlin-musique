import { describe, expect, it } from 'vitest';
import { addNote, buildAnswer, centsAnyOctave, emptySlots, Hold, namePalette, showToken, typeToken } from './answers';

const n = (midi: number, startMs: number) => ({ midi, startMs, durMs: 0 });

describe('ear answer slots', () => {
  it('single notes fill a slot each and move on', () => {
    let s = { slots: emptySlots(3), current: 0 };
    s = addNote(s.slots, s.current, n(40, 0), false, 'midi');
    s = addNote(s.slots, s.current, n(43, 300), false, 'midi');
    expect(s.slots.map((x) => x.notes.map((y) => y.midi))).toEqual([[40], [43], []]);
    expect(s.current).toBe(2);
  });

  it('MIDI chords group within 60 ms, a later note starts the next chord', () => {
    let s = { slots: emptySlots(2), current: 0 };
    for (const [m, t] of [[60, 0], [64, 15], [67, 40], [62, 900], [65, 910]] as const) s = addNote(s.slots, s.current, n(m, t), true, 'midi');
    expect(s.slots.map((x) => x.notes.map((y) => y.midi))).toEqual([
      [60, 64, 67],
      [62, 65],
    ]);
  });

  it('a chord from the microphone is arpeggiated into one slot until the learner moves on', () => {
    let s = { slots: emptySlots(2), current: 0 };
    for (const [m, t] of [[48, 0], [52, 400], [55, 800]] as const) s = addNote(s.slots, s.current, n(m, t), true, 'instrument');
    expect(s.slots[0]!.notes.map((y) => y.midi)).toEqual([48, 52, 55]);
    expect(s.current).toBe(0);
  });

  it('typed only → notes; anything played → played with the typed tokens', () => {
    let s = typeToken(emptySlots(2), 0, 'b3');
    s = typeToken(s.slots, s.current, '5');
    expect(buildAnswer(s.slots, 'screen')).toEqual({ type: 'notes', notes: ['b3', '5'] });
    s = addNote(s.slots, 1, n(52, 0), false, 'voice');
    expect(buildAnswer(s.slots, 'voice')).toEqual({ type: 'played', source: 'voice', slots: [[], [n(52, 0)]], tokens: ['b3', null] });
  });

  it('palettes and labels', () => {
    expect(namePalette('Eb')).toContain('Ab');
    expect(namePalette('E')).toContain('G#');
    expect(showToken('Eb', 'solfege')).toBe('Mi♭');
    expect(showToken('b7', 'letters')).toBe('♭7');
  });
});

describe('singing', () => {
  it('cents fold to the nearest octave', () => {
    const a3 = 220;
    expect(Math.round(centsAnyOctave(a3, 69))).toBe(0);
    expect(Math.round(centsAnyOctave(880 * Math.pow(2, 20 / 1200), 69))).toBe(20);
    expect(Math.round(centsAnyOctave(440 * Math.pow(2, -1 / 12), 69))).toBe(-100);
  });

  it('a hold needs 300 ms in tune without gaps', () => {
    const h = new Hold(35, 300);
    for (let t = 0; t <= 200; t += 33) h.push(t, 440, 10);
    expect(h.done(200)).toBe(false);
    h.push(233, 440, 80); // out of tune: restart
    for (let t = 266; t <= 600; t += 33) h.push(t, 441, 5);
    expect(h.done(600)).toBe(true);
    expect(h.freq()).toBe(441);
    // a long gap restarts too
    const g = new Hold(35, 300);
    g.push(0, 440, 0);
    g.push(400, 440, 0);
    expect(g.held(400)).toBe(0);
  });
});
