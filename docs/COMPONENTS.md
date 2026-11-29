# Shared notation and instrument components (Phase 3 S4, EV-01 / D-19)

Used by the Rhythm and Ear modules in Phase 3 and by the Composizione notebook in Phase 4. Pitches go in as **sounding** pitch: spelled names with octave ("Eb4"), or MIDI numbers for live input. Every user interaction is logged with `track()` (D-16).

## `Staff` — `src/lib/notation/Staff.svelte`
VexFlow 5.0.0 with the Bravura font. The staff is drawn after the music fonts are loaded; otherwise VexFlow would place note heads with fallback metrics.

| Prop | Type | Default | Notes |
| --- | --- | --- | --- |
| `layout` | `'treble' \| 'bass' \| 'grand'` | `'grand'` | grand = treble + bass, brace, split at `splitMidi` |
| `keySig` | `string` | `'C'` | major `"Eb"` or minor `"F#m"`, up to 7 ♯/♭ |
| `timeSig` | `string` | `'4/4'` | any x/4, x/8, 2/2 |
| `grouping` | `number[]` | — | odd-meter groups in pulses, e.g. `[2, 2, 3]` for 7/8 (C-50 beaming) |
| `measures` | `Measure[]` | one empty bar | `Measure = { notes: StaffNote[] }`; `StaffNote = { keys: string[]; start: number; dur: number; highlight?: boolean }`, with `start`/`dur` in 16ths from the bar start; `keys: []` is not allowed (gaps become rests) |
| `writing` | `'concert' \| 'guitar' \| 'bass'` | `'concert'` | guitar/bass are written an octave above their sound (C-52) |
| `activeNotes` | `number[]` | `[]` | MIDI notes held now (MIDI keyboard CR-02, guitar mic CR-03): drawn as a highlighted chord in an extra bar |
| `playhead` | `{ bar, at } \| null` | `null` | `at` in 16ths |
| `chords` | `{ bar, at, symbol }[]` | `[]` | lead-sheet symbols above the staff |
| `splitMidi` | `number` | `60` (C4) | grand-staff split (C-51) |
| `label` | `string` | — | accessible name |
| `onpitch` | `(note, clef, bar) => void` | — | makes the staff clickable; the note under the pointer, with the key signature applied |

Rendering rules (`staff.ts`, tested in `staff.test.ts`):
- **Beams (C-50).** A beam never crosses the beat in simple meters, the half bar in 2/2, the dotted quarter in compound meters, or the 2/3 groups in odd meters.
- **Ties (C-50).** A note that would hide beat 3 in 4/4 is split into tied notes. In other meters the same applies to notes crossing a group, unless they start on the group.
- **Accidentals.** They follow the key signature and earlier accidentals on the same letter and octave in the bar; a return to the signature shows a natural.
- **Layout.** Each bar gets the width its content needs. Bars wrap onto new systems, and full systems are justified.
- **Pure helpers for Phase 4.** `staffPosition`, `ledgerLines`, `noteAtPosition`, `grandStaffClef`, `keySignature`, `barAccidentals`, `beamBoundaries`, `beamGroups`, `splitForBeats`, `writableParts`, `vexDuration`, `toWritten`/`toSounding` and `pitchAtY`.

## `ChordSymbols` — `src/lib/notation/ChordSymbols.svelte`
A lead-sheet row: `chords: { symbol, beats, numeral? }[]`, `current` (index being played), `showNumerals`, `label`. Symbols are normalised with `chordSymbol()` (F♯m7♭5).

## `Keyboard` — `src/lib/instruments/Keyboard.svelte`
| Prop | Type | Default | Notes |
| --- | --- | --- | --- |
| `low` | `number` | `48` (C3) | must be a C |
| `octaves` | `2 \| 3 \| 4` | `2` | |
| `activeNotes` | `number[]` | `[]` | held keys (amber) |
| `marked` | `number[]` | `[]` | targets/answers (teal underline) |
| `showNames` | `'none' \| 'c' \| 'all'` | `'c'` | names follow Settings (Do-Re-Mi / C-D-E) |
| `computerKeys` | `boolean` | `false` | while focused, A W S E D F T G Y H U J K… play from `low` |
| `onnote` | `(midi, on) => void` | — | pointer, Enter/Space or computer key |

Accessibility: `role="toolbar"` with roving focus. Arrows move between keys, Home/End jump to the ends. Each key is a button with its note name as label and `aria-pressed` when sounding.

## `Fretboard` — `src/lib/instruments/Fretboard.svelte`
| Prop | Type | Default | Notes |
| --- | --- | --- | --- |
| `tuningId` | `string` | `'gtr-standard'` | any id of `content/generators/tuner.json` (guitar and 4/5-string bass) |
| `frets` | `number` | `12` | positions 0…frets (max 12) |
| `activeNotes` | `number[]` | `[]` | sounding MIDI notes; every position is lit |
| `activePositions` | `{ string, fret }[]` | `[]` | exact positions (CR-03); string 1 = highest |
| `marked` | `{ string, fret }[]` | `[]` | targets/answers |
| `showNames` | `boolean` | `false` | note names in the dots |
| `onposition` | `(pos, midi, on) => void` | — | |

Logic in `fretboard.ts`: `positionsOf` (all positions of a note within the frets, highest string first), `midiAt`, `openStrings`, `writtenMidi`/`soundingMidi` (C-52) and `markerDots`. Accessibility: `role="grid"`; arrows move between strings and frets; each cell reads "Corda 1, tasto 5: La4".

## Licences
See `THIRD_PARTY.md`: VexFlow (MIT), plus the Bravura and Academico fonts embedded in `vexflow/bravura` (SIL OFL 1.1, © Steinberg Media Technologies GmbH).
