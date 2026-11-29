# THINK — Phase 3 (p3-training-packaging), plan r2

Canonical plan: `plan.r2.json` (r1 superseded, never approved), which is authoritative if this file disagrees. Inputs: `prompt.r4.json` (REQUEST.md + REQUEST.addendum-2026-11-29.md + addendum-2026-11-29b.md, D-01…D-24).

## Evidence
- Phase 2 is merged (PR #4); the owner-test fixes are in PR #5, which awaits merge. The audio engine, sequencer, tuner, storage and activity log exist. Missing: exercise runtime, FSRS, notation, the bass/EP/guitar voices (synth has drums, clicks and tone only), MIDI, packaging.
- Content 0.2.0 (schema 1.1.0) has 111 lessons. 87 belong to Phase 3 modules; the 24 composition lessons are EV-01.
- CR-01 measurements on the owner machine (`docs/research/08-input-quality.md`): ALSA lists every device twice. The Yeti hardware entry offers 44.1/48 kHz, so "highest native rate" = 48 kHz, matching the owner's example.

## Options considered and choices
1. **Where CR-01 goes.** Options: (a) separate mini-task now, (b) first step of Phase 3, (c) with singing in S9. **Chosen: (b) S1.** It is small and self-contained. It touches the same code as the tuner, and every later mic feature (singing D-06, calibration loopback) builds on the input stream. Doing it first avoids retesting those later.
2. **Where EV-01 goes.** Options: (a) all in Phase 3, (b) all in a new Phase 4, (c) shared components in Phase 3 and the notebook in Phase 4. **Chosen: (c).** Rhythm needs staff notation and Ear needs a keyboard and fretboard anyway (SPEC §3.2), so building them once to the C-50…C-52 rules avoids a rewrite. The notebook editor, score model and rule checker are large enough that adding them to Phase 3 would delay packaging. Phase 4 then only adds the editor, the model and the lessons. The exercise runtime already loads composition content in Phase 3, so content regressions are caught early.
3. **Packaging position.** It stays near the end of Phase 3 (S12), as the owner asked earlier ("not before Phase 3"). Phase 4 reuses the release workflow.
4. **GitHub sync (D-20).** Each step ends with `tools/phase-sync.sh`: all CI checks run locally, then commit, push and a draft PR. CI on GitHub then runs on all three OSes for every step, which matters because Windows/macOS are only built in CI.

## Constraints and blast radius
- New dependencies to verify (version + licence) before adding: vexflow 5 (MIT), the Bravura font (OFL 1.1), midir, an FSRS crate (or our own implementation).
- S1 changes `audio::devices`, `audio::input`, `dsp::pitch` windows and the settings schema. A settings migration is needed: the new `inputRates` field defaults to "auto".
- S4 adds a large npm dependency (VexFlow). It must be lazy-loaded so app start stays fast.
- Risks: Windows WebView2 consent flow (S12) cannot be tested on Linux and needs a Windows 10 VM, otherwise AC5 is partially BLOCKED. Singing accuracy in noisy rooms (mitigated by a confidence gate and skippable items).

## Questions for the owner (do not block approval)
- Windows 10 VM: none available yet. The owner postponed the test (D-23); it becomes the Phase 4 release gate (AC14 there).
- D-21 (Phase 4 exports/piano roll) can wait until Phase 3 is merged; D-22 resolved (TAB + fingering).
