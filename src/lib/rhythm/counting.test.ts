import { describe, expect, it } from 'vitest';
import type { Item, Material } from '../exercises/types';
import { barOf, countingTip, countWords, eighthsBar, followPos, fromOne, groupsOfMeter, pulsesOfMeter, restyleCounts, shapesFor, subdivisionOf, tokenAt } from './counting';

const item = (kind: string, material: Material, question: Item['question'] = { type: 'taps', target: 'rhythm', expected: 4 }): Item => ({
  id: 'x',
  lessonId: 'l',
  exerciseId: 'e',
  index: 0,
  seed: 0,
  kind,
  skill: null,
  question,
  material,
});

const line = (tip: ReturnType<typeof countingTip>) => tip?.bars?.map((b) => b.map((p) => p.tokens.join(' ')).join(' ')).join(' | ');

describe('counting tips', () => {
  it('takes the finest subdivision with a note', () => {
    expect(subdivisionOf(['x...', 'x...'])).toBe(1);
    expect(subdivisionOf(['x.x.', 'x...'])).toBe(2);
    expect(subdivisionOf(['x.x.', 'x.xx'])).toBe(4);
    expect(subdivisionOf(['x..', 'xxx'])).toBe(3);
    expect(subdivisionOf(['x..'])).toBe(1);
    expect(subdivisionOf(['x.', '.x'])).toBe(2);
    expect(subdivisionOf(['x.>.'])).toBe(2);
  });

  it('reads meter groups from the id', () => {
    expect(groupsOfMeter('7-8-223', 7)).toEqual([2, 2, 3]);
    expect(groupsOfMeter('6-8', 6)).toEqual([3, 3]);
    expect(groupsOfMeter('5-4', 5)).toEqual([3, 2]);
    expect(groupsOfMeter('4-4', 4)).toEqual([4]);
    expect(barOf('numbers', 3, [3], 4).map((p) => p.tokens.join(''))).toEqual(['1e&a', '2e&a', '3e&a']);
  });

  it('16ths in 4/4: count line, takadimi, word', () => {
    const tip = countingTip(
      item('read_and_tap', {
        meter: '4-4',
        extra: {
          cellSlots: ['x.xx', 'x...'],
          barPulses: [4],
          meterGrouping: [4],
        },
      }),
    );
    expect(line(tip)).toBe('1 e & a 2 e & a 3 e & a 4 e & a');
    expect(tip?.sub).toBe(4);
    expect(tip?.groups).toBeNull();
    expect(tip?.mode).toBe('playback');
  });

  it('triplets get three syllables', () => {
    const tip = countingTip(
      item('listen_and_repeat', {
        meter: '4-4',
        extra: { cellSlots: ['xxx'], barPulses: [4] },
      }),
    );
    expect(tip?.sub).toBe(3);
    expect(line(tip)).toContain('1 trip let 2 trip let');
  });

  it('swung 8ths are counted as a triplet with a silent middle', () => {
    const tip = countingTip(
      item('listen_and_repeat', {
        meter: '4-4',
        feel: 'swing8',
        extra: { cellSlots: ['x.x.'], barPulses: [4] },
      }),
    );
    expect(tip?.swing).toBe('eighths');
    expect(line(tip)?.startsWith('1 (trip) let 2 (trip) let')).toBe(true);
  });

  it('7/8 shows its groups with konnakol syllables', () => {
    const tip = countingTip(
      item('read_and_tap', {
        meter: '7-8-322',
        extra: {
          cellSlots: ['x.', 'x.'],
          barPulses: [7],
          meterGrouping: [3, 2, 2],
        },
      }),
    );
    expect(tip?.groups).toEqual([3, 2, 2]);
    // owner addendum g: each group is a beat (3+2+2 → "1 & 2 | 3 & | 4 &")
    expect(tip?.bars?.[0]?.filter((p) => p.groupStart).map((p) => p.tokens[0])).toEqual(['1', '3', '4']);
  });

  it('changing meters show one bar per shape, each from 1', () => {
    const tip = countingTip(
      item('hold_time', {
        meter: '4-4+3-4',
        extra: { barPulses: [4, 3, 4, 3] },
      }),
    );
    expect(tip?.changing).toBe(true);
    expect(line(tip)).toBe('1 2 3 4 | 1 2 3');
  });

  it('dictation follows its grid', () => {
    const tip = countingTip(item('groove_dictation', { meter: '4-4' }, { type: 'slots', steps: 12, stepsPerBeat: 3, bars: 1 }));
    expect(tip?.sub).toBe(3);
  });

  it('never leaks the answer of find-the-one, feel and meter', () => {
    // identify meter: no bar at all, only a counter from the learner's mark
    const meter = countingTip(item('identify_meter', { meter: '7-8-223', extra: { barPulses: [7] } }));
    expect(meter?.bars).toBeNull();
    expect(meter?.mode).toBe('counter');
    // identify feel: the same 4/4 triplet line for a straight and a shuffle item
    const choice = { type: 'choice' as const, options: [{ id: 'straight', label: {} }, { id: 'shuffle', label: {} }] } as unknown as Item['question'];
    const straight = countingTip(item('identify_feel', { meter: '4-4', feel: 'straight' }, choice));
    const shuffle = countingTip(item('identify_feel', { meter: '4-4', feel: 'shuffle' }, choice));
    expect(line(straight)).toBe(line(shuffle));
    expect(line(straight)).toBe('1 trip let 2 trip let 3 trip let 4 trip let');
    expect(straight?.mode).toBe('playback');
    // find the one: the groove's meter, counted from the learner's taps
    const one = countingTip(item('find_the_one', { meter: '7-8-223' }));
    expect(line(one)).toBe('1 2 3 4 5 6 7');
    expect(one?.groups).toEqual([2, 2, 3]);
    expect(one?.mode).toBe('taps');
    expect(countingTip(item('concept_card', {}))).toBeNull();
  });

  it('identify feel picks the line for the lesson', () => {
    const q = (ids: string[]) => ({ type: 'choice', options: ids.map((id) => ({ id, label: {} })) }) as unknown as Item['question'];
    expect(countingTip(item('identify_feel', { groove: 'rnb-swing16' }, q(['straight', 'swing'])))?.sub).toBe(4);
    expect(countingTip(item('identify_feel', { groove: 'backbeat-basic' }, q(['laidback', 'ontop', 'pushed'])))?.sub).toBe(1);
  });

  it('counts from the learner\'s one', () => {
    expect(fromOne(5, null, 4)).toBeNull();
    expect(fromOne(2.9, 3.2, 4)).toBeNull();
    expect(fromOne(3.2, 3.2, 4)).toMatchObject({ pulse: 0, count: 0 });
    expect(fromOne(4.15, 3.2, 4)).toMatchObject({ pulse: 1, count: 1 });
    expect(fromOne(7.2, 3.2, 4)).toMatchObject({ pulse: 0, count: 4 });
    expect(fromOne(10.2, 3.2, 7)?.count).toBe(7);
    expect(pulsesOfMeter('7-8-223')).toBe(7);
    expect(pulsesOfMeter('5-4')).toBe(5);
    expect(pulsesOfMeter(undefined)).toBe(4);
  });

  it('follows the count-in and the bars', () => {
    // 4-beat count-in, then 4/4 + 3/4
    expect(followPos(-1, 4, [4, 3], 2)).toBeNull();
    expect(followPos(0, 4, [4, 3], 2)).toEqual({ bar: 0, pulse: 0, frac: 0 });
    expect(followPos(3.5, 4, [4, 3], 2)).toEqual({
      bar: 0,
      pulse: 3,
      frac: 0.5,
    });
    expect(followPos(5, 4, [4, 3], 2)).toEqual({ bar: 0, pulse: 1, frac: 0 });
    expect(followPos(9, 4, [4, 3, 4, 3], 2)).toEqual({
      bar: 1,
      pulse: 1,
      frac: 0,
    });
    expect(followPos(13.75, 4, [4, 3, 4, 3], 2)).toEqual({
      bar: 0,
      pulse: 2,
      frac: 0.75,
    });
    // the syllable within the pulse
    expect([0, 0.3, 0.5, 0.8, 0.999].map((f) => tokenAt(f, 4))).toEqual([0, 1, 2, 3, 3]);
    expect(tokenAt(0.5, 1)).toBe(0);
    expect(followPos(40, 4, [4, 3], 2)).toBeNull();
  });

  it('says each style its own way', () => {
    const m = (cells: string[], meter = '4-4', bp = [4], grouping = [4]) => ({
      meter,
      extra: { cellSlots: cells, barPulses: bp, meterGrouping: grouping },
    });
    const t = (style: Parameters<typeof countingTip>[1], cells: string[], ...rest: [string?, number[]?, number[]?]) =>
      line(countingTip(item('read_and_tap', m(cells, ...(rest as [string, number[], number[]]))), style));
    expect(t('takadimi', ['x.xx'])).toBe('ta ka di mi ta ka di mi ta ka di mi ta ka di mi');
    expect(t('wordsIt', ['xxx'])).toBe('dón do la dón do la dón do la dón do la');
    expect(t('wordsEn', ['x.x.'])).toBe('ap ple ap ple ap ple ap ple');
    expect(t('konnakol', ['x.x.'])).toBe('ta ka ta ka ta ka ta ka');
    // beats only: the bar (or each group) is one konnakol word
    expect(t('konnakol', ['x...'])).toBe('ta ka di mi');
    expect(t('konnakol', ['x.'], '7-8-223', [7], [2, 2, 3])).toBe('ta ka ta ka ta ki ta');
    expect(t('numbers', ['x.'], '7-8-223', [7], [2, 2, 3])).toBe('1 & 2 & 3 & 4');
  });

  it('a swung pair keeps the middle syllable silent in every style', () => {
    const tip = (style: Parameters<typeof countingTip>[1]) =>
      countingTip(
        item('listen_and_repeat', {
          meter: '4-4',
          feel: 'swing8',
          extra: { cellSlots: ['x.x.'], barPulses: [4] },
        }),
        style,
      );
    expect(tip('takadimi')?.bars?.[0]?.[0]?.tokens).toEqual(['ta', '(ki)', 'da']);
    expect(tip('wordsIt')?.bars?.[0]?.[0]?.tokens).toEqual(['dón', '(do)', 'la']);
  });

  it('the count-along cycles the bar shapes', () => {
    const tip = countingTip(
      item('hold_time', {
        meter: '4-4+3-4',
        extra: { barPulses: [4, 3, 4, 3] },
      }),
    )!;
    expect(shapesFor(tip, 3)).toEqual([4, 3, 4]);
    const simple = countingTip(
      item('read_and_tap', {
        meter: '4-4',
        extra: { cellSlots: ['x...'], barPulses: [4, 4] },
      }),
    )!;
    expect(shapesFor(simple, 2)).toEqual([4, 4]);
  });
});

describe('count words follow the style (owner request 2026-12-01)', () => {
  it('names the triplet and the swing in the chosen style', () => {
    expect(countWords('numbers').trip3).toBe('1 trip let');
    expect(countWords('konnakol').trip3).toBe('ta ki ta');
    expect(countWords('takadimi').swing3).toBe('ta (ki) da');
    expect(countWords('numbers').and2).toBe('&');
    expect(countWords('takadimi').s16).toBe('ta ka di mi');
    expect(countWords('konnakol').g3).toBe('ta-ki-ta');
    expect(countWords('numbers').g2).toBe('1-2');
  });
  it('rewrites the number count lines of the content', () => {
    expect(restyleCounts('Conta "1 trip let".', 'konnakol')).toBe('Conta "ta ki ta".');
    expect(restyleCounts('come «1 (trip) let» e "1 e & a"', 'wordsIt')).toBe('come «dón (do) la» e "gió ca me lo"');
    expect(restyleCounts('Conta "1 trip let".', 'numbers')).toBe('Conta "1 trip let".');
    // a single "e" (Italian "and") is never touched
    expect(restyleCounts('1 e 2', 'konnakol')).toBe('1 e 2');
  });
});

describe('x/8: each group is a beat (owner addendum g)', () => {
  const line = (bar: Array<{ tokens: string[] }>) => bar.map((p) => p.tokens.join(' ')).join(' ');
  it('says 16ths as 16ths in every style (5/8 = 3+2)', () => {
    expect(line(eighthsBar('numbers', 5, [3, 2], true))).toBe('1 e & a 2 e 3 e & a');
    expect(line(eighthsBar('takadimi', 5, [3, 2], true))).toBe('ta va ki di da ma ta ka di mi');
    expect(line(eighthsBar('konnakol', 5, [3, 2], true))).toBe('ta ka di mi ta ka ta ka di mi');
    expect(line(eighthsBar('wordsIt', 5, [3, 2], true))).toBe('gió ca me lo pét to gió ca me lo');
  });
  it('says 8ths with "&" only on 8ths', () => {
    expect(line(eighthsBar('numbers', 5, [3, 2], false))).toBe('1 & 2 3 &');
    expect(line(eighthsBar('numbers', 7, [2, 2, 3], false))).toBe('1 & 2 & 3 & 4');
    expect(line(eighthsBar('takadimi', 7, [2, 2, 3], false))).toBe('ta di ta di ta ki da');
    expect(line(eighthsBar('konnakol', 7, [2, 2, 3], false))).toBe('ta ka ta ka ta ki ta');
    expect(eighthsBar('numbers', 5, [3, 2], false).map((p) => p.groupStart)).toEqual([true, false, false, true, false]);
  });
  it('is used by the count line of a 5/8 read-and-tap item with 16ths', () => {
    const tip = countingTip(
      item('read_and_tap', { bars: 1, meter: '5-8-32', extra: { meterSignature: '5/8', meterGrouping: [3, 2], barPulses: [5], cellSlots: ['x.', 'xx', 'x.', 'x.', 'x.'] } }),
      'numbers',
    );
    expect(tip?.bars?.[0]?.map((p) => p.tokens.join(' ')).join(' ')).toBe('1 e & a 2 e 3 e & a');
  });
});
