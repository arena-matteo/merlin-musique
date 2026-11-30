# Handoff — p3-training-packaging

- Canonical JSON: `brief.r3.json` → `prompt.r3.json` → `prompt.r4.json` → `plan.r2.json` → `plan.r3.json` (approved) → `plan.r4.json` (approved) → **`plan.r5.json` (approved 2026-11-29, `plan.r5.approved.json`: S7 gains `src-tauri` + `tools`, S9/S10 gain `tools`)**. Readable view: `PLAN.md`; decision record: `THINK.md`.
- Requests: `REQUEST.md` (original) and `REQUEST.addendum-2026-11-29.md` (CR-01, EV-01, GitHub sync, verbatim), `REQUEST.addendum-2026-11-29b.md` and `-29c.md` (OMR study, MusicXML export, CR-02 MIDI keyboard, CR-03 guitar mic, guided setup).

## Status (end of session 2026-11-29)
- Branch `phase/p3-training-packaging`, draft PR #7. Steps **S1–S7 PASS** (reports `report.S1.r1` … `report.S7.r1`). Last commits: `cdacfa0` (plan r5 + owner addendum d: counting-aloud study `docs/research/10-counting-aloud.md`, S124–S134), `db1430d` (S7).
- S7 delivered: lesson player; all rhythm exercise views; first-run latency calibration; taps from the keyboard, the pointer and every MIDI input. Also counting aloud (addendum d): styles numbers / Takadimi / Konnakol / words IT-EN, "Conta insieme" count-along, "Ascolta il groove", start on the learner's press with a countdown, lit syllable; find the one counts from the learner's taps; identify meter has a "Qui è l'1" counter. Staff: triplets under a "3" bracket, playhead on the notes, notes eye toggle, swing captions. Find the one now plays a bass line on the kicks.
- Owner devices for live tests: computer keyboard, Keystation Mini 32 MK3 (keys), MPD218 (pads). Run the app with `npm run tauri dev`; the activity log is in `src-tauri/target/debug/merlin-data/logs/`.

## Update 2026-11-30
- Owner addendum e (`REQUEST.addendum-2026-11-30e.md`), commit `57188dd` (`--step fix`): find the one has 2 listening bars before the 4 scored ones, fading help per meter (levels 3→0, setting `counting.findOneHelp`), live per-tap feedback, and is judged on the beat (±a 16th), not on precision. Owner live test in 4/4: help faded 3→0 and came back after 2 misses. The owner often gets "rushing" (taps ~30–40 ms early): watch the latency calibration.

## To test (owner, next session)
1. **Shuffle / swing** (L4): triplets on the staff with the "3" bracket, swing caption, eye toggle. Last test about 30 % with two items without taps: if it happens again, were taps lost or did the exercise start too early?
2. **Identify meter** (L5): "Qui è l'1" counter and "Tra i tuoi ultimi due 1: n colpi" (4 = 4/4, 7 = 7/8, 5 = 5/4).
3. **Counting styles** (Settings → Conteggio): numbers / Takadimi / Konnakol / words IT-EN on triplets (L4) and 7/8 (L5); lit syllables in time, 2+2+3 groups readable; countdown "Si parte tra 4 · 3 · 2 · 1" after "Inizia".
4. **Find the one in odd meters** (L5 U1 L3, L5 U2 L3: 7/8 and 5/4): help restarts at level 3 per meter. Is a click on every beat enough, or should group starts (2+2+3) be accented too?
After the tests the agent reads the session log (scores and taps), also where things look fine.

## Known limits / open items
- Changing meters (4/4|3/4) are shown on the beat grid, not the staff. Cross-bar ties are not drawn.
- One MIDI latency is shared by all MIDI devices (per-device latency is possible later).
- Tuner buffer underruns (`tuner.stream_error`) are in the logs → S11.
- SPEC/ARCHITECTURE text for the lesson player and the counting settings → S13.
- The repo has no prettier config: use `npx prettier --single-quote --print-width 150`; .svelte files are not formatted.

## Next
1. Owner tests above (and any fixes), then **S8: ear engine** (`plan.r5.approved.json`, paths `src-tauri`): no UI, so no owner live test. Then S9 (ear UI, owner live test with the mic and MIDI), S10–S13.
2. After each PASS: `tools/phase-sync.sh --task p3-training-packaging --step Sx --message-file …`; the owner merges PR #7 at the end of the phase.

## Earlier status (before Phase 3 execution)
- Phase 2 fixes from the owner's test: PR #5 (`fix/p2-owner-test-1`), awaiting merge.
- Preparation done: CR-01 rules (`docs/research/08-input-quality.md`, D-18); EV-01 knowledge base (`docs/research/07-composition-notation.md`, S84–S109, `content/modules/composition`, C-50…C-54, D-19); D-20 sync script `tools/phase-sync.sh` + `docs/ai-workflow/GITHUB_SYNC.md`.
- Phase 4 created: `WORKFLOW_HANDOFFS/p4-composition` (brief.r4, prompt.r4: PDF import, MusicXML import, TAB + fingering, live BPM, PDF export, Windows 10 release gate); planning after Phase 3 and the owner decisions D-21 (c)(d), D-24 (c), D-26, D-27 (study: `docs/research/09-score-import-live-input.md`).

### Earlier next steps (done)
1. Owner approves plan.r3 explicitly → create `plan.r3.approved.json` with the approval evidence.
2. Executor: branch `phase/p3-training-packaging` from main (after PR #5 is merged), step S1 (CR-01), then `tools/phase-sync.sh --task p3-training-packaging --step S1 ...`.
