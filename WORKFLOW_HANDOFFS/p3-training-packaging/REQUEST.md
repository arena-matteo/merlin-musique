# Original request — Phase 3 (verbatim)

Objective: Implement rhythm training, ear training and the progression system, then package Merlin Musique as a portable double-click app.

Context: Build on the existing codebase, /docs/STYLE_GUIDE.md and the validated lesson JSON in /content. All exercises are groove-based; avoid classical examples, sounds and framing.

Requirements:
1. Rhythm module: rhythm notation rendering (VexFlow or equivalent permissively licensed library); exercise types: read and tap (spacebar/mouse), listen and repeat, groove dictation, find "the one", identify meter/feel (straight, swing, shuffle), hold time through muted bars. Include input-latency calibration and per-note early/late feedback in ms.
2. Ear module: intervals, melodic and bass-line progressions, chords with extensions and inversions, harmonic progressions. Exercises play over a backing groove, with a dry mode for isolation. Controls: replay, slow playback, arpeggiate, reference root, on-screen keyboard and fretboard (guitar/bass).
3. Sound palette: dry, tight drums, round electric bass, electric piano, muted guitar; offline synthesis or compatibly licensed samples.
4. UX modeled on Duolingo, with no avatar or mascot: visual learning path with unlockable units, 3-5 minute lessons, one task per screen, immediate feedback with explanation, progress bar, XP, daily streak, daily goal, spaced-repetition review queue driven by errors.
5. Free-practice mode with all exercise parameters configurable, including key, tempo, feel and groove.
6. Progress dashboard: accuracy per topic, timing tendency (rushing/dragging), weak items, history.
7. Packaging via CI matrix (GitHub Actions):
   - Windows: single portable .exe
   - macOS: universal .app in .dmg
   - Linux: AppImage
   No installer or runtime to be installed manually.
8. Document per-OS caveats: WebView2 availability on Windows, Gatekeeper for unsigned macOS builds, AppImage executable bit.

Assumptions: Single local user profile; code signing and notarization are out of scope.

Acceptance criteria:
- Every lesson in /content is playable end to end.
- Exercise generators and scoring have unit tests; generated answers are musically correct, including enharmonic spelling.
- Generated grooves and progressions pass the idiomatic constraints in STYLE_GUIDE.md.
- Progress survives restart.
- CI produces the three artifacts; report binary sizes (target under 50 MB for Windows and macOS).
- Report which platforms were actually tested and which were only built.

Expected response format: Code, tests, CI workflow, user README in Italian, QA checklist per OS.
