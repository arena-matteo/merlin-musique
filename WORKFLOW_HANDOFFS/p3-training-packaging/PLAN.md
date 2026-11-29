# PLAN — Phase 3 (p3-training-packaging), plan r1 — **approval pending**

Canonical: `plan.r1.json` (handoff `p3-training-packaging.plan.r1`). Decision record: `THINK.md`. Branch: `phase/p3-training-packaging`. After every PASS step: `tools/phase-sync.sh` (D-20).

## Acceptance criteria

- **AC1** Every lesson of the rhythm, ear, metronome and tuner modules in content/ is playable end to end; composition lessons load and generate items (player in Phase 4).  
  Check: `npm run test:content-playable` → each lesson loads, generates items and scores a scripted answer; composition lessons load and generate
- **AC2** Generators and scoring have unit tests; answers are musically correct incl. enharmonic spelling.  
  Check: `cargo test --manifest-path src-tauri/Cargo.toml theory exercises` → all pass
- **AC3** Generated grooves and progressions pass STYLE_GUIDE C-xx constraints.  
  Check: `cargo test --manifest-path src-tauri/Cargo.toml style_constraints` → all pass over seeded batches
- **AC4** Progress survives restart.  
  Check: `cargo test --manifest-path src-tauri/Cargo.toml storage::roundtrip` → pass
- **AC5** CI produces a Windows installer (WebView2 consent flow per D-03), a macOS universal dmg and a Linux AppImage, with sizes reported.  
  Check: `GitHub Actions release workflow run; on a Windows 10 VM without WebView2, run the installer and both decline and accept the WebView2 prompt` → three artifacts; Win/mac < 50 MB; decline installs nothing with an actionable message, accept installs WebView2 then the app
- **AC6** Tested vs only-built platforms reported; Italian user README and per-OS QA checklist.  
  Check: `Read README.md and QA.md` → present and explicit
- **AC7** Phase 3 features (lessons, exercises, review, singing, MIDI, free practice, progress, input-rate selection) emit activity-log events per SPEC §9.  
  Check: `npm run test:content-playable -- --check-log` → each scripted lesson run produces exercise.start/answer/end events with expected fields
- **AC8** Review scheduling uses FSRS; singing and MIDI tap inputs are scored per SPEC §3.2 and §6.3.  
  Check: `cargo test --manifest-path src-tauri/Cargo.toml review midi exercises::singing` → all pass
- **AC9** CR-01: input sample rate selectable per device; default is the highest native rate (fixtures from the owner machine: Yeti → 48000, HDA → 192000, webcam → 48000; resampling-only device → its default rate); refused rate falls back to automatic with a log event; tuner stays within ±1 cent at 16, 44.1, 48, 96 and 192 kHz.  
  Check: `cargo test --manifest-path src-tauri/Cargo.toml input_rate pitch_rates` → all pass; plus owner observation: Settings shows 44.1/48 kHz for the Yeti with 48 kHz preselected
- **AC10** Shared notation and instrument components follow C-50…C-52: staff positions on treble/bass/grand staff, key signatures, beaming groups (incl. odd meters), ties across beat 3, keyboard mapping, all fretboard positions within frets 0–12 with the guitar/bass written-octave offset.  
  Check: `npx vitest run src/lib/notation src/lib/instruments` → all pass
- **AC11** D-20: every PASS step is on GitHub — one or more commits with a Phase-Sync trailer per step on phase/p3-training-packaging and a pull request to main (draft until the last step, then ready).  
  Check: `git log --format=%B origin/phase/p3-training-packaging | grep -c "Phase-Sync: task=p3-training-packaging"` → ≥ number of PASS steps; gh pr view phase/p3-training-packaging shows the PR
- **AC12** Sound palette (STYLE_GUIDE §4): round electric bass, electric piano and muted guitar voices, synthesized, in tune and allocation-free in the callback.  
  Check: `cargo test --manifest-path src-tauri/Cargo.toml synth_palette` → each voice within ±5 cents of target over its range, no NaN/clipping, no allocation in render

## Steps

| Step | Depends on | Criteria | What | Check |
| --- | --- | --- | --- | --- |
| S1 | — | AC9, AC7, AC11 | CR-01 input sample rate (D-18): audio::devices merges entries by device name and lists native standard rates 8–192 kHz (plug/continuous ranges only when no native list); choose default (highest native, else default config rate); settings.audio.inputRates per device; input opens at the chosen rate with fallback + audio.input_rate_fallback; Detector windows scale with the rate (or decimate to ≤ 48 kHz); Settings → Audio drop-down "Frequenza di campionamento" with "Automatica (massima)" + rates + bit depth, IT/EN; log settings.change and tuner.input_open {sampleRate, format}. Unit fixtures replicate the owner machine (Yeti, HDA, webcam, plug). | `cargo test --manifest-path src-tauri/Cargo.toml input_rate pitch_rates && npx vitest run && INPUT_DEVICE="Yeti Stereo Microphone, USB Audio" cargo test --manifest-path src-tauri/Cargo.toml -- --ignored live_input` |
| S2 | S1 | AC1, AC2, AC11 | Exercise runtime in Rust: exercises module loads bundled content 0.2.0 (serde, rejects unknown schema major), seeded RNG, generator registry for all namespaces incl. composition (items only), answer keys with spelling from theory; Tauri commands lesson_load / item_next / item_answer; npm script test:content-playable (Node harness over a Rust test binary) that loads every lesson and generates items. | `cargo test --manifest-path src-tauri/Cargo.toml exercises theory && npm run test:content-playable -- --load-only` |
| S3 | S2 | AC4, AC8, AC11 | Persistence and review: profile/progress/review/attempts files (SPEC §7) with atomic writes and schema migration; FSRS scheduler (crate verified for licence, else own implementation from S63) with rating mapping and due queue; storage::roundtrip and review tests. | `cargo test --manifest-path src-tauri/Cargo.toml storage::roundtrip review` |
| S4 | S1 | AC10, AC11 | Shared notation and instrument components (EV-01, D-19): add vexflow 5 + Bravura font; src/lib/notation Staff (treble/bass/grand + brace, key/time signatures, beaming by beat/group C-50, ties over beat 3, rests, highlight/playhead, pitch hit testing) and ChordSymbols; src/lib/instruments Keyboard (2–4 octaves) and Fretboard (tunings from content, positions 0–12, written/sounding C-52); keyboard accessible and themed with the design system; documented props for Phase 4. | `npx vitest run src/lib/notation src/lib/instruments && npm run check` |
| S5 | S2 | AC12, AC11 | Sound palette (STYLE_GUIDE §4): synthesized round electric bass (FM), electric piano (FM) and muted guitar (Karplus-Strong) voices in audio::synth, allocation-free; engine command to play note/chord phrases over an optional groove (dry mode, slow 0.5–0.75×, arpeggiate, reference root). | `cargo test --manifest-path src-tauri/Cargo.toml synth_palette` |
| S6 | S2, S5 | AC2, AC3, AC8, AC11 | Rhythm engine: rhythm/groove generators (cells, meters, feel, find-the-one, hold-time), timing scoring windows (SPEC §6.3) with calibrated latency per source, latency calibration routine, MIDI input via midir (D-14) timestamped in Rust; style_constraints tests for grooves. | `cargo test --manifest-path src-tauri/Cargo.toml exercises::rhythm style_constraints midi` |
| S7 | S3, S4, S6 | AC1, AC7, AC11 | Rhythm UI: lesson player (progress bar, one item per screen, immediate feedback with ms/arrow/colour, explanation, summary), exercise views read_and_tap, listen_and_repeat, groove_dictation, find_the_one, identify_feel, identify_meter, hold_time using Staff; first-run calibration flow; activity-log events. | `npx vitest run && npm run test:content-playable -- --module rhythm --check-log` |
| S8 | S2, S5 | AC2, AC3, AC11 | Ear engine: interval, scale-degree, melodic and bass-line dictation, chord quality/inversion/extension/voicing and progression generators with enharmonic spelling (C-23, C-24) and style constraints (C-10…C-32, D-15 odd meters); scoring. | `cargo test --manifest-path src-tauri/Cargo.toml theory exercises::ear style_constraints` |
| S9 | S4, S7, S8 | AC1, AC7, AC8, AC11 | Ear UI and singing: exercise views with controls R/S/A/F/D, Keyboard and Fretboard answers, dry/groove toggle; singing items (D-06) with live needle, ±35 cents held ≥ 300 ms, skippable, mic banners; activity-log events. | `cargo test --manifest-path src-tauri/Cargo.toml exercises::singing && npm run test:content-playable -- --module ear --check-log` |
| S10 | S3, S7, S9 | AC1, AC4, AC7, AC11 | Progression system: Home learning path with unit unlocks, XP, streak with freezes, daily goal, review queue (FSRS) screen, free practice for every exercise type with inspector parameters, Progress dashboard (accuracy per topic, timing tendency, weak items, history); metronome and tuner module lessons playable. | `npx vitest run && npm run test:content-playable -- --module metronome,tuner --check-log && cargo test --manifest-path src-tauri/Cargo.toml storage::roundtrip` |
| S11 | S10 | AC1, AC7, AC11 | Robustness: adaptive underrun suggestion (D-17), hot-plug of audio/MIDI devices during lessons, full content-playable run with log checks over every module (composition: load + generate only). | `npm run test:content-playable -- --check-log` |
| S12 | S11 | AC5, AC11 | Packaging: .github/workflows/release.yml matrix — Windows NSIS installer with WebView2 check + consent hook (D-03), macOS universal .app/.dmg ad-hoc signed (min 11, D-10), Linux AppImage; job summary with sizes; README per-OS caveats. | `GitHub Actions release workflow run on the phase branch (workflow_dispatch)` |
| S13 | S12 | AC6, AC11 | Documentation and closure: Italian user README, QA.md per OS, docs/PHASE3_NOTES.md (results per AC, deviations, tested vs only built), HANDOFF.md; final sync marks the PR ready. | `npm run phase:checks` |

## Approval
To approve, the owner writes explicitly, e.g. "approvo plan.r1 della fase 3". The approval is then recorded in `plan.r1.approved.json` and the Executor starts with S1.
