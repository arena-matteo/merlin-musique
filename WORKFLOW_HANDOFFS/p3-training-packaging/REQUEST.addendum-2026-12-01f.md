# Owner request addendum 6 — 2026-12-01 (verbatim, Italian)

> in questi esercizi i riferimenti e 1 trip let vorrei fossero abbinati al tipo di conta che selezioniamo. Quindi contestualizziamoli al tipo di conta. Voglio che dinamicamente si legga la scanzione abbianata alla conta (nel mio caso ta ki ta). Inoltre, il metronomo in alto deve poter modificare il tempo dell'esercizio. se lo rallento voglio che rallenti anche per l'esercizio. Inoltre, la barra (cursore) sul pentagramma deve essere piu fluida e seguire effettivamente il tempo e le note. Grazie

Context: lesson L4 U1 ("Ascolta e ripeti con lo swing"), counting style Konnakol.

## Applied (out-of-plan fix, `--step fix`)
- **Counting words follow the style.** `countWords(style)` in `src/lib/rhythm/counting.ts` gives the syllables named in the texts (triplet, swung pair, "&", 16ths, groups of 2 and 3). The i18n texts take them as placeholders: swing caption under the staff, the swing and swing-16 counting tips, the identify-feel tip, the identify-meter grouping step. Content texts (concept card body, feedback messages) that quote a number count line ("1 trip let", «1 (trip) let», "1 e & a") are rewritten by `restyleCounts` in the chosen style. With the numbers style nothing changes.
- **Toolbar BPM = exercise tempo.** While a lesson item with a tempo is on screen the toolbar BPM shows that tempo ("BPM esercizio") and changing it rescales the item in the core (`item_tempo` → `Runtime::set_tempo` / `retempo`: material bpm, expected onsets, beat length, muted stretches, `scoreFromMs`, `tapWindowMs`), so playback and scoring stay in step. The chosen tempo carries over to the next items of the lesson attempt. A change during a take stops it and the take is not scored (`rhythm.take_cancelled`). Logged as `lesson.tempo` (UI) and `exercise.tempo` (core).
- **Smooth staff playhead.** The playhead is an overlay moved every frame from the fractional phrase position (no staff redraw per beat). Swung 8ths/16ths are written straight, so the played position is mapped to the written one (`writtenBeats`): the playhead reaches a swung offbeat when it sounds.

## Note on the log check (same day)
- Keyboard taps (17 items, before 18:08): median 29 ms after the sound, within-item spread often 12–30 ms; 26 of 153 taps more than 100 ms off. The keyboard latency (43.4 ms, calibrated 2026-11-29 with keys, spread 17 ms) no longer matched: scored with it 3/17 items passed, with 0 ms 7/17.
- MIDI pads after the new MIDI calibration (33.9 ms, spread 2.4 ms): 4/4 read-and-tap items at 100 %, spread 5–21 ms.
