# Owner request addendum 12 — 2026-12-02 (verbatim, Italian)

> o meglio anche basse ma deve variare il range. Devo poter riconoscere gli intervali facendo pratica in range normalizzati

> dai log guarda gli ultimi esercizi fatti. Cerchiamo di studiare insieme un modo per permettere di eseguire meglio gli esercizi. Qualcosa di guidato con aiuti che man mano diminuiscono a seguito di una serie di esercizi fatti bene. Grazie

Owner choices (chat): aids "Ascolta i candidati da qui", "Confronto dopo l'errore", "Ascolto facilitato" (no preview); 2 right → less help, 2 wrong → more; "Con aiuti non contano".

## Log reading (S9 live test, 11:52–12:07)
Singing 6/6; interval comparison 10/12; P4/P5 harmonic+asc 6/6; P8/P5 harmonic 5/6; P8/P5 melodic 3/6 twice; P1/P5/P8 3/6 twice; P4/P5/P8 melodic over a groove 0/5 (quit). Errors are mostly P5↔P8 in melodic form, over the groove and in changing registers; answers in 2–6 s; with root/slow/dry the answers were mostly right.

## Applied (within S9)
- **Register bands** for interval items: lower note per item from low E1–E2 (harmonic E2–Eb3), mid F2–G3, high G#3–G4 (param `registers`, default all); shown as "Registro: grave/medio/acuto".
- **Guided practice** for interval, interval comparison, degree and chord quality/extension/inversion exercises, one help level per group (same kind, options, modes; `ExerciseView.helpGroup`, settings `ear.help`), the "find the one" rule (2 right → less, 2 wrong → more), new groups start at 3:
  - 3–2: practice — the answer does not count, another item of the same step follows (`item_next` variant); no groove, 0.75×, intervals in the middle register; the options can be heard from the item's root as often as wanted (`item_listen`);
  - 1: counts; groove and every register; one option can be heard per item;
  - 0: counts, no help.
  - Always: after a wrong answer the given and the right option are played from the same root (contrast).
- Practice answers are logged as `exercise.practice` and are not reviewed (FSRS) nor stored in attempts; level changes as `ear.help`.

## Follow-up (same day, verbatim)
> se mi aiuto con uno strumento funziona. E` piu` giudato l'apprendimento e l'esercizio in se

Log: practice P5/P8 melodic went 3 → 2 → 1 → 0, two misses at 0 (back to 1), counted 4/6; the microphone (source "Voce") tracked 767 notes while the owner searched on the instrument. Owner choices: add "Cerca sullo strumento" with notes and intervals; keep 2 right for the last step.

Applied: `SearchPanel.svelte` in guided choice items — what the learner plays (microphone, MIDI, on-screen keyboard) shown live: at help 3–2 the note and the interval from the exercise's first note (degree in the key for degree items), at help 1 the notes only, at 0 nothing. It is not the answer (`guided.ts`: intervalFrom, degreeOf, firstNote, searchShows; tested).

## Owner test (evening of 2026-12-02)
- Bass-line dictation did not open: the fretboard got the tuner's tuning id ("guitar-standard") and threw `unknown tuning` (ui.error), so the item view was not drawn. Fixed: `tuning(id, notes)` finds the content tuning by its open strings and never throws (test in `instruments.test.ts`).
- Window dragging from the tab strip was refused (`core:window:allow-start-dragging` added to the capability).
