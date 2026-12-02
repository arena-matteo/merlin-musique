# Owner request addendum 10 — 2026-12-02 (verbatim, Italian)

> prima di procedere con S8 integra anche qualche esercizio con i tempi dispari. Dopo procediamo con S9. Grazie

Context: asked right after S8 PASS (`f8a8467`), which made the ear generators follow an odd-meter groove (D-15) but left the content in 4/4. Applied before S9 as an out-of-plan content addition (`--step fix`).

## Applied
- **New level ear-l7 "Tempi dispari"** (after ear-l6), unit `ear-l7-u1`, three lessons:
  1. *Il basso in 7/8*: concept card (bass line over 2+2+3), scale degrees over a 7/8 groove, bass-line dictation over 3+2+2.
  2. *Riff in 5/4 e 5/8*: concept card, riff dictation in 5/4 and in 5/8 (3+2).
  3. *Checkpoint: giri in tempi dispari*: concept card, progression identification in 7/8, Roman-numeral dictation in 5/4.
- `bass.dictation` declares the `groove` param (default `funk-sparse`, as before).
- Ear tempos are chosen in quarter-note BPM; in x/8 meters the material's BPM counts the 8th, so it is doubled (`BarShape::pulse_bpm`). Tested: every odd-meter item keeps a quarter-note tempo of 60–130.
- Checks: `npm run validate:content` PASS; style constraints over every ear item (new ones included) PASS; `npm run test:content-playable -- --module ear` PASS (39 lessons, 996 items).
- The ear lessons can be played in the app from S9 (ear views).
