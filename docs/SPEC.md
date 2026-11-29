# Merlin Musique — Functional Specification

Status: **approved 2026-11-28** (Phase 1, `WORKFLOW_HANDOFFS/p1-knowledge-base/plan.r1.approved.json`); updated 2026-11-28 with owner decisions D-02…D-15 (`OPEN_DECISIONS.md`). Companion docs: `STYLE_GUIDE.md`, `ARCHITECTURE.md`, `OPEN_DECISIONS.md`, `SOURCES.md`. Content lives in `content/` (see `content/README.md`).

## 1. Scope

| Area | v1 (this spec) | Later |
| --- | --- | --- |
| Platforms | Windows 10/11 x64, macOS 11+ universal, Linux x86_64 | ARM Linux, mobile |
| Modules | Ritmo, Orecchio (incl. singing exercises, D-06), Accordatore, Metronomo, Progressi, Impostazioni, Home | MIDI output, profile export |
| Input | Keyboard, mouse, **MIDI input** (D-14), microphone | — |
| Languages | IT (default), EN | — |
| Data | Single local profile, offline, no telemetry | Export/import profile |
| Diagnostics | **Local activity log from Phase 2 onward** (D-16, §9): every user action and system event, never sent anywhere | — |

## 2. Navigation and layout

- **Top tab strip (Chrome-like)**: one tab per open tool/lesson; `Ctrl/Cmd+T` new tab (opens Home), `Ctrl/Cmd+W` close, `Ctrl+Tab` cycle. Tabs have rounded tops, close button, drag-reorder.
- **Unified toolbar (Xcode-like)** under tabs: transport (play/stop), BPM field, meter, master volume, input level meter, "toggle sidebar" and "toggle inspector" buttons.
- **Left sidebar (collapsible, `Ctrl/Cmd+0`)**: Home · Ritmo · Orecchio · Accordatore · Metronomo · Progressi · Impostazioni.
- **Right inspector (collapsible, `Ctrl/Cmd+Alt+0`)**: context parameters for the current view (e.g. metronome accents, exercise settings in free practice, chord tones explanation after an answer).
- **Main canvas**: one task per screen in lessons; tool UI for tuner/metronome.
- Resizable window; min 960×600. Layout collapses inspector first, then sidebar to icons, below 1100 px width.
- **Keyboard**: everything reachable by Tab/Shift+Tab, arrows within lists/grids, Enter/Space to activate, Esc closes panels; visible focus ring; space = tap in rhythm exercises (focus trap prevents accidental activation of buttons). Shortcut map in Impostazioni.
- **Accessibility**: WCAG 2.2 AA contrast for text (≥ 4.5:1) and UI elements (≥ 3:1) in both themes; no information by color only (early/late also shown with sign and arrow); reduced-motion setting disables pulse animations.

## 3. Screens

### 3.1 Home
Learning path (Duolingo-like, no mascot): vertical path of unit nodes per module, locked/unlocked/completed states; "Continua" button for the next lesson; daily goal ring (XP), streak counter, "Ripasso" (review queue) badge with count.

### 3.2 Ritmo / Orecchio (module views)
- Path view for the module (levels → units → lessons).
- **Lesson player**: progress bar on top, one exercise item per screen, immediate feedback panel (correct/incorrect + explanation + "Riascolta"), "Continua". End screen: accuracy, XP, timing tendency (rhythm), weak items added to review.
- **Pratica libera** (free practice): every exercise type with all parameters exposed in the inspector (key, tempo, feel, groove, meter, item set, swing, voicing instrument, playback mode).
- Ear backing grooves: 4/4 by default; odd and changing meters (5/8, 7/8, 5/4…) are allowed in Ear v1 (D-15), selectable in free practice and used by dedicated advanced items.
- **Singing exercises** (D-06): the learner sings a target pitch/interval/scale degree into the microphone; pitch is detected by the tuner engine (`dsp::pitch`), shown live as a needle, and scored against a cents tolerance (default ±35 cents, held ≥ 300 ms). Singing items are skippable ("Non posso cantare ora") without breaking the streak; mic errors reuse the tuner banners (§3.3).
- Ear controls: replay (`R`), slow (`S`, 0.5–0.75×), arpeggiate (`A`), reference root (`F`), dry/groove toggle (`D`), on-screen keyboard (2 octaves, scrollable) and fretboard (guitar 6-string / bass 4–5-string, using current tuning).

### 3.3 Accordatore (tuner)
- Modes: **chromatic** and **per corda** (string-by-string with instrument + tuning selector).
- Display: note name (in chosen naming), octave, frequency (Hz, 0.1), cents deviation (±50), needle with ±5 cents green zone; stability indicator.
- A4 reference slider 430–450 Hz (default 440), step 1 Hz.
- Tunings — guitar: Standard (E A D G B E), E♭ Standard, D Standard, Drop D (D A D G B E), Drop C (C G C F A D), Open G (D G D G B D), Open D (D A D F♯ A D), DADGAD [S52, S53]; bass: 4-string Standard (E A D G), Drop D (D A D G), E♭ Standard, 5-string Standard (B E A D G) [S54].
- Reference tone per string (sine + soft harmonics, 3 s or held).
- Errors: no input device / permission denied / no signal → banner with action (open OS settings, choose another device, check gain).

### 3.4 Metronomo / groove machine
- BPM 30–300, ±1 / ±5 buttons, scroll, tap tempo (average of last 4 taps, reset after 2 s).
- Meter: simple (2/4, 3/4, 4/4), compound (6/8, 9/8, 12/8), irregular (5/8, 7/8, 9/8 2+2+2+3, 11/8…), editable grouping (e.g. 7/8 = 2+2+3), changing-meter sequences.
- Per-beat state: accent / normal / mute (click cycles).
- Subdivision: none, 8th, 16th, 8th triplet; swing 50–75 %.
- Sounds: click (tick / wood / beep) or drum loops: **funk**, **backbeat**, **half-time**, **shuffle**. Each kit voice is either synthesized or a **CC0 sample** (D-09); the kit selector offers "Sintetizzato" and "Campioni". Every bundled sample has its licence recorded in `docs/SOURCES.md`.
- Modes: click on 2 and 4 only; muted bars (periodic: play X bars / mute Y bars; random: probability p); tempo trainer (+N BPM every M bars up to target).
- Volume, visual pulse (beat dots + flash, respects reduced motion), saved presets (name, all params).

### 3.5 Progressi
Accuracy per topic (bar/radar), timing tendency (mean offset ms, rushing/dragging per tempo band), weak items list (top 10 by error rate), history (last 30 days XP + sessions), streak calendar.

### 3.6 Impostazioni
Language, theme (system/light/dark), note naming (Do-Re-Mi / C-D-E), audio output & input device, **MIDI input device** (D-14; any note-on counts as a tap, optional note filter), buffer size, latency calibration (output + input, separate MIDI offset), **feel offsets** (D-08: laid-back and pushed ms values used by generators and scoring, defaults from STYLE_GUIDE [C-41], with "Ripristina predefiniti"), A4 default, instrument (guitar/bass, string count), daily goal (10/20/30/50 XP), reduced motion, data folder location (read-only display + "open folder"), reset progress. **Diagnostica** (D-16): log level (`info` default during test builds / `debug`), "Apri cartella log", "Esporta log" (zip of the last N days for a bug report, saved where the user chooses; nothing is uploaded).

## 4. User flows

1. **First run**: language → note naming → instrument → audio check (play click, optional mic test, optional MIDI device) → latency calibration (tap along to 16 clicks; optional loopback) → Home.
2. **Lesson**: Home → Continua → N items (one per screen, immediate feedback) → summary → XP, streak, review queue updated → next lesson unlocked if passed.
3. **Review**: Home badge → up to 10 due items mixed → summary.
4. **Tuner**: sidebar → Accordatore → (permission prompt on macOS) → play string → green zone → next string auto-advance (optional).
5. **Metronome**: sidebar → Metronomo → set BPM/meter → play; save preset.
6. **Free practice**: module → Pratica libera → configure in inspector → run endless items with running accuracy.

## 5. Gamification
- XP: 10 per lesson passed (+5 if ≥ 95 %), 2 per review item correct; daily goal from settings.
- Streak: +1 per local calendar day with daily goal met; one "pausa" (freeze) earned per 7-day streak, max 2.
- Unit unlock: all lessons of prerequisite unit passed; level unlock: checkpoint lesson passed.

## 6. Exercises and scoring

### 6.1 Exercise types (enum in `content/schema/lesson.schema.json`)
- Rhythm: `read_and_tap`, `listen_and_repeat`, `groove_dictation`, `find_the_one`, `identify_feel`, `identify_meter`, `hold_time`.
- Ear — singing (D-06): `sing_note`, `sing_interval`, `sing_scale_degree` (added to the schema enum in Phase 3).
- Ear: `interval_identify`, `interval_compare`, `scale_degree_identify`, `melodic_dictation`, `bassline_dictation`, `chord_quality_identify`, `chord_inversion_identify`, `chord_extension_identify`, `voicing_identify`, `progression_identify`, `progression_dictation`.
- Metronome: `click_on_2_4`, `muted_bars`, `tempo_trainer`, `subdivision_switch`, `tempo_estimate`.
- Tuner: `tune_string`, `sharp_or_flat`, `match_reference`, `identify_string`.
- Generic: `concept_card` (short explanation + audio demo, no score), `multiple_choice` (theory check tied to a groove).

### 6.2 Generation
Each exercise references a generator in `content/generators/*.json` and parameters (item pool, tempo range, feel, key set, voicing set). Generators produce *idiomatic* material bound by STYLE_GUIDE constraints C-xx; the generated answer key includes correct spelling.

### 6.3 Timing scoring (rhythm)
- Tap sources: Space / any key / mouse (webview timestamp) and MIDI note-on (`midir` timestamp, captured in Rust — no webview jitter). Each source has its own calibrated latency.
- Offset = tap time − (scheduled onset + calibrated latency), ms; sign: negative = early.
- Laid-back/pushed targets come from the user's feel offsets (§3.6), so a teacher's preferred values change both playback and scoring.
- Windows: **perfect** ≤ min(20 ms, 10 % of a 16th), **good** ≤ min(45 ms, 22 %), **ok** ≤ min(70 ms, 33 %); beyond = miss. Extra taps count as errors.
- Per-note feedback: ms value, early/late arrow, color (teal early / amber late + text).
- Lesson tendency: mean offset; |mean| > 15 ms → "rushing"/"dragging" message.

### 6.4 Pass thresholds
Defined per exercise in content (`pass` object); defaults in `docs/research/05-pedagogy.md`.

## 7. Data model (persisted, JSON files in data folder)

```text
settings.json      { schema: 1, language, theme, noteNaming, instrument{type,strings,tuningId},
                     audio{outputDevice, inputDevice, bufferFrames, outputLatencyMs, inputLatencyMs},
                     midi{inputDevice, noteFilter?, latencyMs},
                     feel{laidBackMs{min,max}, pushedMs{min,max}},
                     a4Hz, dailyGoalXp, reducedMotion }
profile.json       { schema: 1, createdAt, xpTotal, streak{current, best, lastDay, freezes},
                     daily{ "YYYY-MM-DD": xp } }
progress.json      { schema: 1, contentVersion, lessons{ lessonId: {bestAccuracy, passed, attempts, lastAt} },
                     units{ unitId: "locked"|"unlocked"|"done" } }
review.json        { schema: 2, scheduler: "fsrs", params[], desiredRetention: 0.9,
                     items{ itemKey: {stability, difficulty, due, lastReview, reps, lapses,
                                     state: "new"|"learning"|"review"|"relearning"} } }
attempts.jsonl     one line per exercise item: {ts, lessonId, exerciseId, itemKey, correct,
                     offsetsMs?[], answer, expected}
presets.json       { schema: 1, metronome[ {name, bpm, meter, grouping, accents, subdivision, swing,
                     sound, modes{...}} ] }
logs/activity-YYYY-MM-DD.jsonl   activity log (D-16, §9) — diagnostics only, separate from attempts.jsonl
logs/crash-<ts>.txt              panic/crash report
```
- Writes are atomic (write temp + rename). Each file carries `schema` for migrations. `contentVersion` lets progress survive content updates (lessons matched by stable ID).

## 8. Module learning paths (summary)

Full detail in `content/modules/*/module.json` and units.

| Module | Levels |
| --- | --- |
| Ritmo | L1 Pulse & backbeat · L2 16th grid & ghost notes · L3 Syncopation, ties, dotted figures · L4 Feel: triplets, swing, shuffle, laid-back/pushed · L5 Odd & changing meters |
| Orecchio | L1 Bass intervals (P8 P5 P4) · L2 Thirds, 7ths, steps, chromatic · L3 Scales & bass lines · L4 Triads & 7th chords · L5 Extensions, sus, slash, voicings · L6 Progressions |
| Metronomo | L1 Internal time (2&4, muted bars) · L2 Tempo control (trainer, subdivisions, tempo estimate) |
| Accordatore | L1 Know your instrument & tune · L2 Fine ear for pitch (sharp/flat, match reference) |

## 9. Activity log (diagnostics, D-16)

Purpose: debugging and bug fixing from the very first test builds. The log is **local only** — it is never transmitted (consistent with "no telemetry"); the user may export it manually to attach to a bug report.

- **What is logged (every user activity and system event)**: app start/stop (version, OS, arch, locale, data-folder path, session id); navigation (tab open/close/switch, sidebar view, inspector toggle); every command/control interaction (button, shortcut, slider/field change with old → new value); settings changes; metronome (play/stop, BPM, meter, grouping, sound, modes, preset save/load); tuner (start/stop, mode, instrument/tuning, A4, detected-note summary at ≤ 2 Hz, not per frame); lessons and exercises (start, each answer with expected/given, timing offsets, score, end); review queue actions; audio/MIDI device enumeration, selection, hot-plug, stream errors, buffer underruns, permission results; warnings, errors and panics with context and backtrace; UI errors (uncaught exceptions, rejected promises) forwarded from the webview.
- **What is never logged**: audio samples or recordings, file contents outside the data folder, anything typed that is not an app control value.
- **Format**: JSON Lines, one event per line: `{ts (RFC 3339, ms), mono_ms, session, level, source: "ui"|"core"|"audio"|"midi"|"storage", event, view?, data{...}}`. Event names are a stable dotted vocabulary (e.g. `nav.tab_open`, `metronome.bpm_change`, `exercise.answer`, `audio.device_error`).
- **Retention**: daily files, keep 14 days or 100 MB total (oldest deleted first); crash reports kept 30 days.
- **Performance**: logging never runs in the audio callback; the callback pushes compact codes into a lock-free queue drained by a logger thread. UI events are batched (≤ 250 ms) to the core; each carries `ageMs` (time spent queued) and the core back-dates `ts`/`mono_ms` by it, so UI and core events sort in the order they happened.
- **Failure**: if the log folder is not writable, the app keeps working and shows one non-blocking notice; logging falls back to the OS user-data directory.
