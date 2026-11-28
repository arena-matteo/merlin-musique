import { describe, expect, it } from 'vitest';
import { chordSymbol, midiToHz, noteName, parseNote, spellMidi, toMidi } from './notes';

describe('note naming', () => {
  it('spells MIDI notes in both namings', () => {
    expect(noteName(spellMidi(69), 'letters', true)).toBe('A4');
    expect(noteName(spellMidi(69), 'solfege', true)).toBe('La4');
    expect(noteName(spellMidi(61), 'solfege')).toBe('Do♯');
    expect(noteName(spellMidi(61, 'flat'), 'letters')).toBe('D♭');
    expect(noteName(spellMidi(67), 'solfege')).toBe('Sol');
    expect(noteName(spellMidi(71), 'solfege')).toBe('Si');
    expect(noteName(spellMidi(23), 'letters', true)).toBe('B0'); // 5-string low B
  });

  it('parses and converts notes', () => {
    expect(toMidi(parseNote('E2')!)).toBe(40);
    expect(toMidi(parseNote('Eb2')!)).toBe(39);
    expect(toMidi(parseNote('F#3')!)).toBe(54);
    expect(toMidi(parseNote('B♭3')!)).toBe(58);
    expect(toMidi(parseNote('C##4')!)).toBe(62);
    expect(parseNote('H2')).toBeNull();
  });

  it('frequency follows 12-TET with configurable A4 (S57)', () => {
    expect(midiToHz(69)).toBeCloseTo(440, 9);
    expect(midiToHz(69, 432)).toBeCloseTo(432, 9);
    expect(midiToHz(40)).toBeCloseTo(82.4069, 3);
  });
});

describe('lead-sheet chord symbols', () => {
  it.each([
    ['Dm7', 'Dm7'],
    ['G13', 'G13'],
    ['C/E', 'C/E'],
    ['F#m7b5', 'F♯m7♭5'],
    ['Bb7#9', 'B♭7♯9'],
    ['Ebmaj7/G', 'E♭maj7/G'],
    ['Ab/Bb', 'A♭/B♭'],
    ['C7b9', 'C7♭9'],
  ])('%s → %s', (input, out) => {
    expect(chordSymbol(input)).toBe(out);
  });
});
