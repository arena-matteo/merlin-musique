# Handoff — p3-training-packaging

- Canonical JSON: `brief.r3.json` → `prompt.r3.json` → `prompt.r4.json` → `plan.r2.json` → `plan.r3.json` (approved) → `plan.r4.json` (approved) → **`plan.r5.json` (approved 2026-11-29, `plan.r5.approved.json`: S7 gains `src-tauri` + `tools`, S9/S10 gain `tools`)**. Readable view: `PLAN.md`; decision record: `THINK.md`.
- Requests: `REQUEST.md` (original) and `REQUEST.addendum-2026-11-29.md` (CR-01, EV-01, GitHub sync, verbatim), `REQUEST.addendum-2026-11-29b.md` and `-29c.md` (OMR study, MusicXML export, CR-02 MIDI keyboard, CR-03 guitar mic, guided setup).

## Status (end of session 2026-11-29)
- Branch `phase/p3-training-packaging`, draft PR #7. Steps **S1–S7 PASS** (reports `report.S1.r1` … `report.S7.r1`). Last commits: `cdacfa0` (plan r5 + owner addendum d: counting-aloud study `docs/research/10-counting-aloud.md`, S124–S134), `db1430d` (S7).
- S7 delivered: lesson player; all rhythm exercise views; first-run latency calibration; taps from the keyboard, the pointer and every MIDI input. Also counting aloud (addendum d): styles numbers / Takadimi / Konnakol / words IT-EN, "Conta insieme" count-along, "Ascolta il groove", start on the learner's press with a countdown, lit syllable; find the one counts from the learner's taps; identify meter has a "Qui è l'1" counter. Staff: triplets under a "3" bracket, playhead on the notes, notes eye toggle, swing captions. Find the one now plays a bass line on the kicks.
- Owner devices for live tests: computer keyboard, Keystation Mini 32 MK3 (keys), MPD218 (pads). Run the app with `npm run tauri dev`; the activity log is in `src-tauri/target/debug/merlin-data/logs/`.

## Update 2026-11-30
- Owner addendum e (`REQUEST.addendum-2026-11-30e.md`), commit `57188dd` (`--step fix`): find the one has 2 listening bars before the 4 scored ones, fading help per meter (levels 3→0, setting `counting.findOneHelp`), live per-tap feedback, and is judged on the beat (±a 16th), not on precision. Owner live test in 4/4: help faded 3→0 and came back after 2 misses. The owner often gets "rushing" (taps ~30–40 ms early): watch the latency calibration.

## Update 2026-12-01
- Log check: keyboard taps were scored with a stale keyboard calibration (43 ms, from 2026-11-29); MIDI pads after recalibration (34 ms, spread 2 ms) scored 4/4 at 100 %. Keyboard users should recalibrate (inspector → Calibra).
- Owner addendum f (`REQUEST.addendum-2026-12-01f.md`), commit `c36f7b0` (`--step fix`): counting texts name the syllables of the chosen style («ta ki ta» instead of «1 trip let»); the toolbar BPM is the exercise tempo during a lesson item (`item_tempo`, playback and scoring rescaled, carried over to the next items); smooth staff playhead that follows the written notes, swing included.
- Owner addendum g (`REQUEST.addendum-2026-12-01g.md`), commit `1c2d567` (`--step fix`): in x/8 meters each group of 8ths is a beat, so "&" is always an 8th and "e"/"a" 16ths (5/8 3+2: "1 e & a 2 e | 3 e & a"), in every counting style and in the feedback slot names.
- Owner tests all passed: shuffle/swing L4, identify meter L5, counting styles, find the one in 7/8 and 5/4.

## Update 2026-12-02
- Owner addendum h → plan r6 (approved): new step **S7b** rhythm with the microphone. S7b PASS on automated checks (`report.S7b.r1`): onset detector in `src-tauri/src/audio/onset.rs`, per-device mic profiles (`settings.mic.rhythm[device]`), 5-step calibration in Ritmo (`MicCalibration.svelte`), tap source "mic".
- Owner live test 1 (Yeti, muted guitar, building work on the roof): calibration heard 1–4 of ~10 strums → fixed with a band-by-band hit finder over the measured noise; unusable suggestions are not applied. The previously saved Yeti profile (354–16000 Hz, −57.5 dB) is bad: the next calibration overwrites it.
- Owner addendum i → plan r7 (approved, D-28): the mic live test is **DEFERRED to the S9 owner session** (quiet room; muted guitar, bass ghost notes, snare; calibration + 2 read-and-tap each), deadline before S13, else Phase 4 release gate. Improvements weighed on that test's data (list in `REQUEST.addendum-2026-12-02i.md`).

- **S8 PASS** (`report.S8.r1`): ear feedback and style checks (`exercises/ear.rs`), source-independent answers (`exercises/answer_input.rs`, `UserAnswer::Played`), note tracking from the mic (`audio/note_track.rs`, commands `answer_input_open/close`, "note" events). Generator fixes: slash bass, loop-aware chromatic approach, riff rests, guitar voicings ≥ C3, simpler enharmonic roots, odd-meter grooves (D-15). For S9: TS types for `UserAnswer.played` and `ChordEvent.bass`; `bass.dictation` has no `groove` param in content yet.

- Addendum j (`cc2fbae`): ear level ear-l7 "Tempi dispari". Addendum k: lesson tempo carried in quarter notes across meters, toolbar "♪" in x/8. **S9 must wire the toolbar BPM override in the Ear view** (as in `Rhythm.svelte`, with `eighth: eighthPulse(...)`).

## Update evening 2026-12-02 (commit `--step S9-wip` 2)
- Owner tested tests 1, 2 and 5 of the list below: OK. Fixed from the log: bass-line dictation did not open (fretboard tuning ids, `tuning(id, notes)`), window dragging permission, and the toolbar lesson BPM is now **always in quarter notes** with "♪ = …" in x/8 (owner choice, addendum k follow-up).
- **Resume 2026-12-03:** owner retests **3** (L3 "Dorica, misolidia e linee di basso", last lesson: dictation boxes, degree palette, keyboard/fretboard) and **4** (L7 lesson 1: BPM ≈ 84 with "♪ = 168"; typing 70 → ♪ 140). Then report.S9.r1 + phase-sync --step S9, then **S10**.

## Session end 2026-12-02 — S9 implemented, owner live test pending (commit `--step S9-wip`)
- **plan.r8 approved** (S9 also covers `content`: singing types). S9 built: Ear view (`src/views/Ear.svelte`, `src/views/ear/*`), controls R/S/A/F/D, answers from screen/MIDI/voice/instrument, dictation boxes, singing (D-06, ±35 cents held 300 ms, any octave, skippable), interval register bands (addendum l), guided practice with fading help (levels 3–2 practice that does not count, 1, 0; candidates "▶", contrast after a mistake, "Cerca sullo strumento"). No `report.S9.r1` yet.
- **To test on return** (`npm run tauri dev`, headphones):
  1. Orecchio → L1 "Ottava e quinta" lessons 1–3: register bands, help dots going down, "▶" candidates, contrast after a wrong answer, "Cerca sullo strumento" with the guitar (inspector → Rispondi con → Strumento al microfono).
  2. Answers by playing: Keystation (MIDI), voice, instrument; singing items and "Non posso cantare ora".
  3. Bass-line dictation (L3) with the degree palette and by playing; a progression (L6/L7) typed or on MIDI.
  4. L7 "Tempi dispari": toolbar BPM "♪" in 7/8 and 5/8, tempo kept across 5/4 → 5/8.
  5. Deferred S7b microphone test (D-28), only in a quiet room.
- After the owner's OK: read the log, fix, write `report.S9.r1` (predecessor `plan.r8.approved` + sha256, ACs AC1 AC7 AC8 AC11 AC14 and AC13 if the mic test is done), `tools/phase-sync.sh --step S9`; then S10.

## Known limits / open items
- Changing meters (4/4|3/4) are shown on the beat grid, not the staff. Cross-bar ties are not drawn.
- One MIDI latency is shared by all MIDI devices (per-device latency is possible later).
- Tuner buffer underruns (`tuner.stream_error`) are in the logs → S11.
- SPEC/ARCHITECTURE text for the lesson player and the counting settings → S13.
- The repo has no prettier config: use `npx prettier --single-quote --print-width 150`; .svelte files are not formatted.

## Next
1. **S9: ear UI and singing** (`plan.r7.approved.json`) with the answer-source choice. Then S9 (ear UI, owner live test with the mic and MIDI **plus the deferred S7b mic test, D-28**), S10–S13.
2. After each PASS: `tools/phase-sync.sh --task p3-training-packaging --step Sx --message-file …`; the owner merges PR #7 at the end of the phase.

## Earlier status (before Phase 3 execution)
- Phase 2 fixes from the owner's test: PR #5 (`fix/p2-owner-test-1`), awaiting merge.
- Preparation done: CR-01 rules (`docs/research/08-input-quality.md`, D-18); EV-01 knowledge base (`docs/research/07-composition-notation.md`, S84–S109, `content/modules/composition`, C-50…C-54, D-19); D-20 sync script `tools/phase-sync.sh` + `docs/ai-workflow/GITHUB_SYNC.md`.
- Phase 4 created: `WORKFLOW_HANDOFFS/p4-composition` (brief.r4, prompt.r4: PDF import, MusicXML import, TAB + fingering, live BPM, PDF export, Windows 10 release gate); planning after Phase 3 and the owner decisions D-21 (c)(d), D-24 (c), D-26, D-27 (study: `docs/research/09-score-import-live-input.md`).

### Earlier next steps (done)
1. Owner approves plan.r3 explicitly → create `plan.r3.approved.json` with the approval evidence.
2. Executor: branch `phase/p3-training-packaging` from main (after PR #5 is merged), step S1 (CR-01), then `tools/phase-sync.sh --task p3-training-packaging --step S1 ...`.
