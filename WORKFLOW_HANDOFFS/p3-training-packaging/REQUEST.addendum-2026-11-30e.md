# Owner request addendum 5 — 2026-11-30 (verbatim, Italian)

> sul trova l'uno. ho serie difficolta a trovarlo. Bisogna studiare un modo/metodo didattico che permetta di svolgere l'esercizio con piu` naturalezza. Va bene che sia difficile ma non deve sembrare "impossibile". Che sia un countdown iniziale che parte con il num della reale battuta o qualcosa di simile proponi soluzioni da integrare e selezioneremo quella piu` adatta

Proposals A–F were given in chat (A listen first, B musical cues, C fading help, D snare anchor, E live feedback, F choice before taps).

## Owner choice (verbatim, Italian)

> io proporrei un approccio da A + C + E con aiuti che man mano diventano sempre minori. Questo fa si che chi sta studiando ci arrivi pian piano ad acquisire la skill in modo naturale

## Applied (out-of-plan fix, `--step fix`)
- **A — listen first.** `find_the_one` plays `listenBars` (default 2) extra bars before the scored ones. Only the last 4 "1"s are scored; taps before the scored part are ignored by scoring (`scoreFromMs`), so they never count as extra taps.
- **C — fading help.** Four help levels per meter, saved in the settings (`counting.findOneHelp`):
  - 3: clicks on every beat with an accented "1" during the listening bars, and the count line follows the real "1" ("3 · 4 · 1") during those bars;
  - 2: the count line follows the real "1" in the first listening bar, a click on each "1" of the listening bars;
  - 1: a single click on the first "1";
  - 0: no help.
  A new meter starts at level 3. Two passed items in a row → one level less; two failed items in a row → one level more.
- **E — live feedback.** Each tap shows at once where it fell ("✓ 1", "sul 3 · l'1 è 2 battiti dopo"), in the listening bars too (marked as practice).

## Follow-up 1 (verbatim, Italian)

> guarda i log dell'esercizio fatto ora in img, non mi torna che abbia sbagliato quanto mi dice lui

### Applied
- Owner log: the four scored ones were all on the right beat, 5, 31, 71 and 56 ms early (after latency). The S7 "ok" window (±55 ms at 89 BPM) turned the last two into misses plus extra taps (33 %). Find the one now judges *which* beat: `tapWindowMs` = a 16th of a beat (score.rs widens the window to it); precision stays visible in the per-tap ms.
- Feedback for find the one: `rhythm.one_wrong` (how far the one was) or `rhythm.missed_one` comes first, instead of "extra tap on 2", which counted beats from the loop start, not from the one.
