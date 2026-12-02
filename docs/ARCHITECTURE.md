# Merlin Musique — Architecture

Status: **approved 2026-11-28** (Phase 1, `WORKFLOW_HANDOFFS/p1-knowledge-base/plan.r1.approved.json`); updated 2026-11-28 with owner decisions D-02…D-15 and 2026-11-29 with CR-01 (D-18), EV-01 (D-19) and the per-phase GitHub sync (D-20) (`OPEN_DECISIONS.md`). Version evidence: `docs/research/06-stack-verification.md`.

## 1. Stack

| Layer | Choice | Version line (2026-11) |
| --- | --- | --- |
| Shell | Tauri 2 | 2.12 [S70] |
| Core | Rust stable | ≥ 1.88 (let-chains; dev 1.100) |
| Audio I/O | cpal | 0.18 [S74] |
| MIDI input | midir (D-14) | **0.11.1 (exact pin), MIT**, verified 2026-11-29. 0.11.2 was published 2026-11-25, too recent to adopt; to be reviewed later |
| Review scheduler | FSRS, Rust implementation (D-05) [S63] | version and licence to verify in Phase 3 |
| UI | Svelte 5 + TypeScript + Vite | Svelte 5.57 [S79] |
| Notation | VexFlow + SMuFL font Bravura (SIL OFL 1.1) | 5.0 (MIT) [S80, S98, S99] |
| Icons | Lucide (ISC) | — |
| Content validation | ajv 8 (JSON Schema 2020-12) | 8.20 |

Alternatives compared in research note 06; none materially better.

## 2. Repository layout

```text
.github/            agents (AI workflow), workflows (CI), copilot-instructions.md
instructions/ skills/   AI workflow template (adopted)
WORKFLOW_HANDOFFS/  brief/prompt/plan/report JSON per task
docs/               SPEC, STYLE_GUIDE, ARCHITECTURE, SOURCES, OPEN_DECISIONS, research/
content/            schema/, manifest.json, modules/, generators/, feedback/
tools/              validate-content.mjs, validate_handoffs.py
src/                (Phase 2) Svelte UI: lib/design-system, lib/i18n, routes/views, stores
src-tauri/          (Phase 2) Rust: audio/, dsp/, theory/, exercises/, storage/, commands.rs
```

## 3. Rust core modules (`src-tauri/src/`)

| Module | Responsibility |
| --- | --- |
| `audio::engine` | Owns cpal output stream; lock-free command queue (rtrb ring buffer) from UI thread; sample-accurate event scheduler; voice mixer. |
| `audio::input` | cpal input stream → ring buffer → analysis thread (tuner, onset detection for calibration). |
| `audio::devices` | Enumerate/select devices, hot-plug errors → UI events. |
| `audio::synth` | Offline-quality realtime synth voices: kick, snare, hat, clap, click, bass (FM), EP (FM), muted guitar (Karplus-Strong). No allocations in callback. |
| `audio::samples` | CC0 sample kits (D-09): decoded to f32 at load time (never in the callback), resampled to the stream rate, played by the same voice mixer. A kit manifest lists each file with source URL and licence; the content validator rejects samples without a CC0 entry. |
| `midi` | MIDI input via midir (D-14): device enumeration/hot-plug, note-on → tap events timestamped in Rust and mapped to the output-stream clock; separate calibrated latency. |
| `dsp::pitch` | MPM/NSDF + YIN CMNDF, parabolic interpolation, octave-error guard; f → (note, cents). Shared by the tuner and singing exercises (D-06; voice range 80 Hz–1 kHz, smoothing and hold detection). |
| `sequencer` | Metronome/groove patterns at PPQ 48: meter + grouping, accents, mutes, swing, muted-bar modes, tempo trainer. Pure, deterministic, unit-testable (renders to event list). |
| `score` | (EV-01, Phase 4) Score model for the Composizione notebook: document → parts (clef, instrument) → measures → notes/rests (pitch with spelling, duration, dots, ties) + chord symbols; validation of bar length, beaming groups (C-50), ranges (C-51), written/sounding mapping (C-52); rule checker for composition briefs (C-53) reusing `theory` and the C-1x/C-3x checks of `exercises`; conversion to sequencer events for playback; (de)serialization of `compositions/*.json`. Pure and unit-tested. |
| `theory` | Pitch classes with spelling (letter + accidental), intervals, scales, chords, voicings, Roman-numeral progressions, note naming (Do-Re-Mi / C-D-E). |
| `exercises` | Content loader (bundled JSON), generators, answer keys, scoring (timing windows, accuracy, singing cents tolerance). Feel offsets (laid-back/pushed) come from user settings (D-08). Ear backing grooves accept any meter/grouping from `sequencer` (D-15). Deterministic with seed. |
| `review` | FSRS scheduler (D-05): rating mapping, per-item memory state, due queue. |
| `storage` | Data-folder resolution, atomic JSON writes, schema migrations. |
| `logging` | Activity log (D-16, SPEC §9): `tracing` subscriber writing JSON Lines to `<data>/logs/` with daily rotation and size cap (crate choice — e.g. `tracing-appender` — to verify in Phase 2); `log_ui_events` command receives batched webview events; panic hook writes `crash-<ts>.txt`; audio/MIDI threads report via a lock-free queue, never from the callback. |
| `commands` | Tauri commands/events — thin layer. |

**Shared UI components (built in Phase 3, reused by Composizione in Phase 4)** — `src/lib/notation/`: `Staff` (VexFlow; treble, bass or grand staff with brace; key and time signature; beaming by groups; ties; rests; highlight and playhead; click-to-place hit testing, rendered off the audio path), `ChordSymbols`; `src/lib/instruments/`: `Keyboard` (2–4 octaves, scrollable) and `Fretboard` (guitar 6 / bass 4–5 strings from `tuner:tunings`, frets 0–12, all positions of a pitch, written/sounding toggle per C-52). The Ear module uses the same components for its on-screen keyboard and fretboard, the Rhythm module uses `Staff` for notation, so the notebook adds only the editor, the score model and the rule checker.

Every UI interaction goes through a single `track(event, data)` helper in `src/lib/log` that batches events to `log_ui_events`; `window.onerror` / `unhandledrejection` are forwarded as `ui.error`.

The UI never schedules audio. It sends intents (`play_pattern`, `stop`, `set_bpm`, `play_exercise_item`) and receives events (`beat` with sample time → UI time mapping, `pitch`, `level`, `device_error`).

## 4. Audio engine design

- **Clock**: the output callback's running sample counter is the master clock. Events are scheduled in *samples*; the scheduler renders events falling in `[t, t+frames)` at exact offsets. UI timers are irrelevant to timing → drift = 0 by construction (acceptance: < 5 ms over 10 min at 120 BPM, verified by rendering 10 min offline and comparing onset sample positions to ideal; plus a live test logging callback timestamps under UI load).
- **Tempo math** in f64 samples-per-tick, accumulated without rounding error (onset_n = round(n · spt) computed from n, not by summation).
- **Look-ahead**: pattern engine fills a 1-bar look-ahead event list; edits apply at next bar or immediately (configurable).
- **UI sync**: engine emits `beat` events with stream timestamp; UI maps to `performance.now()` using cpal `OutputCallbackInfo` timestamps + measured output latency, for visual pulse only.
- **Tap timing**: key/mouse events timestamped in the webview (`performance.now()`), sent to Rust with an offset mapping established by periodic sync pings; corrected by calibrated input latency. MIDI note-on events are timestamped directly in Rust (midir) and skip the webview path. Calibration: tap along 16 clicks, median offset = user+system latency.
- **Buffer**: default 512 frames @ 48 kHz (10.7 ms, D-17), user-selectable 128–1024. Phase 3: underrun detection suggests a larger buffer; latency calibration compensates the constant offset for tap scoring.
- **Input**: mono downmix; sample rate per device (CR-01, D-18): default "Automatica (massima)" = highest **native** rate (ALSA lists each device twice, hardware with discrete rates and a resampling "plug" entry with a continuous range — entries are merged by name and the native list wins; resampling-only devices default to their default config rate), user-selectable among the standard rates 8–192 kHz the device supports; refused rate → fallback to automatic + `audio.input_rate_fallback`. Analysis windows scale with the rate (same duration as at 48 kHz) or the signal is decimated to ≤ 48 kHz first, so tuner accuracy is rate-independent. Analysis ≈ every 33 ms. Window cascade (Phase 2 measurement): 4096 samples, 8192 below 150 Hz, 16384 (≈ 340 ms) below 60 Hz — needed for ≤ 1 cent on a pure 30 Hz sine with −30 dB noise.

## 5. Pitch detection accuracy plan
- MPM NSDF (autocorrelation by FFT, `rustfft`) with parabolic peak interpolation, then least-squares refinement over the peaks at n·τ (multi-period); below 120 Hz a YIN CMNDF check (threshold 0.15) prefers 2τ when the detected lag is a harmonic. Median of 5 readings for display.
- Unit tests: synthetic sines and harmonic-rich saw/plucked tones 30 Hz–1 kHz in 1/3-semitone steps, ± noise at −30 dB; assert |error| ≤ 1 cent.

## 6. Persistence
- Data folder resolution order: (1) `<exe_dir>/merlin-data/` if writable (Windows exe dir; macOS dir containing the `.app`; Linux `$APPIMAGE` dir, else exe dir); (2) OS user-data dir via Tauri `app_data_dir()`. A `portable.flag` file is not required; writability test creates/deletes a temp file.

## 7. Content pipeline
- `content/` is bundled as Tauri resources; loaded at startup; validated in CI with `npm run validate:content` (ajv + integrity checks). Rust deserializes with serde and rejects unknown `schemaVersion` majors.

## 8. Packaging (Phase 3)
- GitHub Actions matrix: `windows-latest` (single NSIS installer, D-03 — see below), `macos-latest` (`--target universal-apple-darwin`, `.app` + `.dmg`, ad-hoc signed), `ubuntu-22.04` (AppImage). Artifacts uploaded with sizes reported in the job summary.
- **Windows installer (D-03)**: one installer for Windows 10 and 11. Before installing, it checks whether the WebView2 Runtime is present. If it is missing (typically Windows 10), it shows a dialog explaining what WebView2 is, why the app needs it and that it will be downloaded from Microsoft; only on explicit consent does it download and run the Evergreen bootstrapper. On refusal it installs nothing and exits with instructions for installing WebView2 manually. Implementation: Tauri NSIS bundle with WebView2 auto-install disabled and a custom pre-install hook doing check → consent → bootstrapper; exact Tauri config keys to verify in Phase 3. The app still runs the D-03 runtime check at startup as a fallback.
- Per-OS artefacts are inevitable: the Windows installer, the macOS `.dmg` and the Linux AppImage are separate files.

## 9. CI (now)
- `content.yml`: on push/PR → `npm ci`, `npm run validate:content`, handoff validation.
- `ci.yml` (Phase 2): cargo fmt/clippy/test on Linux/Windows/macOS, svelte-check, vitest, build. Phase 3 adds `release.yml`.
- **Per-step / per-phase GitHub sync (D-20)**: `tools/phase-sync.sh` runs the same checks locally (content, handoffs, svelte-check, vitest, build, cargo fmt/clippy/test) and only if all pass commits, pushes the phase branch and opens or updates its pull request (draft until the phase's last step, then ready for review). It refuses to run on `main`; the owner merges. See `docs/ai-workflow/GITHUB_SYNC.md`.

## 10. Risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| macOS mic denied → silence (cpal blind to TCC) [S75] | Tuner looks broken | Phase 2: `NSMicrophoneUsageDescription` + 3 s no-signal warning + System Settings deep link. AVFoundation status pre-check deferred until a macOS test machine is available |
| Win10 without WebView2 | UI won't start | Installer detects it and installs WebView2 after user consent (D-03); runtime check before window creation as fallback |
| MIDI device timing/drivers vary | Tap scoring offset | Separate MIDI latency calibration; hot-plug handling |
| Singing in noisy rooms / octave errors on voice | Wrong feedback | Confidence gate, octave-equivalence option, skippable items |
| Linux audio stacks (ALSA/PipeWire/Pulse) latency variance | Timing feedback off | Calibration mandatory on first run; buffer selector |
| Webview key event timestamp jitter | Tap scoring noise ±2–4 ms | Use `event.timeStamp`; report ms rounded; windows ≥ 20 ms |
| AppImage > 50 MB | Size target miss (Linux not targeted) | Accept (D-04) |
| Unsigned macOS | Gatekeeper friction | Documented right-click → Open / `xattr -dr com.apple.quarantine` |
| Content claims wrong/unsourced | Pedagogical errors | Source IDs required by schema; validator; expert review flag |
| Activity log grows or slows the app | Disk use, jank | Rotation + cap, batching, logger thread off the audio path; no per-frame events |
| Notation editor complexity (input, layout, beaming) | Phase 4 overrun | Score model first with unit tests; VexFlow does layout; feature set capped by SPEC §3.4b; piano roll and MusicXML/MIDI export behind D-21 |
| Input rates above 48 kHz | CPU, pitch-window mismatch | Rate-scaled windows or decimation; offline accuracy test at 16–192 kHz |
| Copyright | Legal | Original-only content; banned-terms check; samples only CC0 with licence recorded per file (D-09) |

## Phase 3 S6 — rhythm timing (implemented)
- **One clock.** `clock::mono_ms()` is the core clock. MIDI events are stamped with it in the midir callback. `phrase_started` carries `startMonoMs`, the moment beat 0 sounds, already corrected for output latency. The webview maps `performance.now()` to the core clock with `clock_now` pings. Taps are sent to `item_answer` in ms from beat 0, with their `source` ("key", "mouse", "touch", "midi").
- **Scoring.** Rust subtracts the calibrated latency of the source: `audio.inputLatencyMs` for webview taps, `midi.latencyMs` for MIDI. With a laid-back or pushed feel, backbeat targets move by the midpoint of the user's ranges in Settings (D-08, C-41). Windows follow SPEC §6.3. Hold-time and muted-bar items judge drift (mean offset) and steadiness (SD) only inside the muted bars, against `maxMeanOffsetMs` and `maxSdMs` (feedback `rhythm.drift` / `rhythm.unsteady`).
- **Calibration.** The user taps along 16 clicks. `latency_calibrate` matches each tap to a click within ±150 ms and saves the median offset for that source. A run is refused when fewer than 12 taps match or the median absolute deviation exceeds 20 ms.
- **MIDI.** `midi` publishes note-on/off with note, velocity and channel, CC64 sustain and other CCs, plus the notes sounding now (held keys plus sustained ones). The UI can feed them directly to `activeNotes` of Staff, Keyboard and Fretboard (CR-02, D-26). Rhythm taps are the note-ons. The last opened port is saved in `settings.midi.inputDevice` and reopened at start. Hot-plug comes in S11.
- **Groove constraints.** `exercises::rhythm::groove_violations` checks C-01…C-06 and C-42. Varied grooves that break a rule fall back to the original pattern. Every bundled pattern, 40 seeds × 2 variation levels per pattern and all dictation grooves are checked in `style_constraints` tests.

