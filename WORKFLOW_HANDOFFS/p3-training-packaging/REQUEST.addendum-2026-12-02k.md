# Owner request addendum 11 — 2026-12-02 (verbatim, Italian)

> riguardo la correzione necessaria: possiamo fare che anche qui come per gli esercizi ritmici possiamo variare il tempo al metronomo? (Dove previsto un tempo di esecuzione) Se si, ok. Se no, integriamo questa cosa. Dopo procediamo con S9

Context: addendum j doubles the ear BPM in x/8 meters (the BPM counts the 8th).

## Answer and changes (`--step fix`)
- **Already supported in the core:** the toolbar-BPM override of fix f (`item_tempo` → `Runtime::set_tempo`) works for any item with a tempo, ear items included (chords and notes are in beats, so they follow the new BPM). The lesson player is shared by every module. The Ear view (S9) wires the toolbar override like Ritmo does; until S9 the ear lessons have no view.
- **Fixed: tempo carried across meters.** The chosen tempo was carried to the next items as an absolute BPM, so slowing a 5/4 riff to 70 would have played the next 5/8 riff at 70 eighths (half speed). It is now kept in quarter notes and converted to each item's pulse (`src/lib/lesson/tempo.ts`, test `tempo.test.ts`). This also applies to rhythm lessons with x/8 items.
- **Toolbar hint:** in x/8 items the toolbar shows "BPM esercizio ♪" with a tooltip saying the beat is the 8th.
