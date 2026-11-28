# Open Decisions

Each item needs an owner decision before (or during) the indicated phase. All items D-01 … D-15 were decided by the owner on 2026-11-28; the "Decision" column is binding for Phase 2/3.

| ID | Topic | Options | Decision | Needed by |
| --- | --- | --- | --- | --- |
| D-01 | Product name | — | **Resolved 2026-11-28: "Merlin Musique"** (user decision). Bundle id `app.merlinmusique.desktop`, package `merlin-musique`, repo `merlin-musique`, working folder `merlin_musique` | Done |
| D-02 | Repository licence (private repo) | Proprietary/all rights reserved, MIT, GPL-3.0 | **Resolved 2026-11-28: deferred.** No licence file; README stays "All rights reserved" | Before first public release |
| D-03 | Windows Win10 without WebView2 | (a) detect & show message with download link, (b) ship separate "installer" variant with bootstrapper | **Resolved 2026-11-28: single Windows installer** that detects Win10 vs Win11. If WebView2 is missing it explains what it is about to do and why, then downloads and installs WebView2 **only after explicit user consent**; on refusal it does not install and exits with an actionable message. Replaces the "single portable exe" target on Windows | Phase 3 |
| D-04 | Linux AppImage size (bundles WebKitGTK, likely > 50 MB) | Accept; or also ship `.deb`/tarball | **Resolved 2026-11-28: accept** > 50 MB AppImage only (target < 50 MB only Win/mac) | Phase 3 |
| D-05 | SRS algorithm | Leitner (5 boxes, error-driven) / FSRS | **Resolved 2026-11-28: FSRS in v1** (no Leitner) | Phase 3 |
| D-06 | Singing exercises (mic pitch for ear training) | Include / exclude | **Resolved 2026-11-28: included in v1**, reusing the tuner pitch engine | Phase 3 |
| D-07 | Gospel passing-chord content depth (thin open sources) | Expert review; keep as advanced optional unit | **Resolved 2026-11-28:** keep unit `ear-l6-u2` as advanced optional, flagged `review_required: true`; expert review before release | Before release |
| D-08 | Laid-back/pushed ms values are design choices informed by studies [S20, S21] | Keep / tune with musicians | **Resolved 2026-11-28: both.** Defaults tuned in beta with a teacher; values are also user-configurable in Settings (with "reset to defaults") so a learner following another teacher can change them | Phase 3 beta |
| D-09 | Sound source | 100 % synthesized / add CC0 samples | **Resolved 2026-11-28: synthesis + CC0 samples** (licence of every sample recorded in `docs/SOURCES.md`). **Update 2026-11-28 (owner): synthesized kit only for now**; better sounds (CC0 samples) in a later phase. The CC0-only kit loader stays in the code | Later phase |
| D-10 | macOS minimum version | 11 / 12 / 13 | **Resolved 2026-11-28: macOS 11** (Tauri 2 practical floor; universal) — confirm in CI | Phase 3 |
| D-11 | Pitch algorithm | YIN / MPM / both | **Resolved 2026-11-28: MPM (NSDF) primary + YIN-style CMNDF check** for low bass (30–60 Hz) | Phase 2 |
| D-12 | Sources marked `ref` must be re-fetched | — | **Resolved 2026-11-28: verified.** All 50 `ref` sources re-fetched and checked; 6 renamed/redirected entries updated (S11, S12, S19, S37, S45, S57 → MIDI tuning standard) | Done |
| D-13 | Portable data folder on macOS (.app is read-only/signed) | Next to `.app` / always user-data | **Resolved 2026-11-28:** next to `.app` if writable, else `~/Library/Application Support/Merlin Musique` | Phase 2 |
| D-14 | Spacebar vs. MIDI/keyboard input for tapping | Space/mouse only / add MIDI | **Resolved 2026-11-28: MIDI in v1** in addition to space + mouse + any key | Phase 3 |
| D-15 | Odd meters in Ear module backing grooves | Allow / 4/4 only | **Resolved 2026-11-28: allow odd meters** in Ear v1 | Phase 3 |
| D-16 | Activity logging for debugging | — | **Resolved 2026-11-28 (owner request): log every user activity and system event from Phase 2 onward**, locally only (no telemetry), with rotation and manual export — see SPEC §9 | Phase 2 |
| D-17 | Default audio buffer | 256 / 512 frames | **Resolved 2026-11-28 (owner): 512 frames** (10.7 ms @ 48 kHz). Live 10-min test with all cores saturated: 0 underruns at 512, 1–2 at 256. 128/256 stay selectable in Settings; adaptive suggestion on underrun in Phase 3 | Phase 2 |
