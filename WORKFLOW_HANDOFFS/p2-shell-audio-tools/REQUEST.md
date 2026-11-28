# Original request — Phase 2 (verbatim)

Objective: Implement the Merlin Musique application shell, design system, audio engine, metronome and tuner.

Context: Follow /docs/SPEC.md, /docs/STYLE_GUIDE.md and /docs/ARCHITECTURE.md. Stack: Tauri 2 + Rust + TypeScript + Svelte, unless the approved architecture states otherwise.

Requirements:
1. GUI: blend of Google Chrome (top tabs, rounded surfaces, clean whitespace) and Xcode (collapsible left sidebar, unified toolbar, right inspector panel). Do not copy proprietary assets, icons or logos.
2. Light and dark themes, design tokens, resizable window, full keyboard navigation, accessible contrast.
3. Navigation: Home, Ritmo, Orecchio, Accordatore, Metronomo, Progressi, Impostazioni.
4. Audio engine: sample-accurate scheduling independent of UI timers; input/output device selection.
5. Metronome / groove machine:
   - 30-300 BPM, tap tempo
   - simple, compound and irregular meters with editable beat grouping (e.g. 7/8 = 2+2+3)
   - per-beat accent/mute, 8th, 16th and triplet subdivisions, adjustable swing
   - click sounds plus dry, tight drum loops: funk, backbeat, half-time, shuffle
   - modes: click on 2 and 4 only, random or periodic muted bars (internal-time training)
   - volume, visual pulse, tempo trainer (BPM increment every N bars), saved presets
6. Tuner:
   - microphone capture and pitch detection in Rust (cpal + YIN or McLeod); do not depend on webview getUserMedia
   - chromatic and string-by-string modes, note, cents deviation, needle indicator
   - A4 reference 430-450 Hz (default 440)
   - guitar: Standard, Eb Standard, D Standard, Drop D, Drop C, Open G, Open D, DADGAD
   - bass: 4-string Standard, Drop D, Eb Standard; 5-string Standard (low B)
   - reference tone per string
7. Note naming selectable: Do-Re-Mi (default) or C-D-E. Chord symbols always in lead-sheet notation (e.g. Dm7, G13).
8. Handle missing device and denied microphone permission with actionable messages.
9. Persist settings in a portable data folder next to the executable; fall back to the OS user-data directory if not writable.

Assumptions: No accounts, cloud sync or telemetry. Drum sounds are synthesized or compatibly licensed.

Acceptance criteria:
- Tuner accuracy within ±1 cent on synthetic tones from 30 Hz to 1 kHz (unit tests).
- Metronome drift below 5 ms over 10 minutes at 120 BPM, UI under load.
- App starts and both tools work offline on the development OS.

Expected response format: Working code, tests, build/run instructions, list of deviations from the spec.
