# 11 — Rhythm hits from the microphone (owner addendum h, plan r6 S7b)

Owner request (2026-12-02): every rhythm exercise can be played into the microphone (muted strums and ghost notes on guitar or bass, a snare), with a calibration per microphone for latency, the frequency band that triggers a hit for the instrument, and the minimum level in dB from which a sound counts.

## Background
- An onset is the start of a note or a percussive event. The usual pipeline reduces the signal to a detection function at a lower rate (energy envelope, spectral flux, phase deviation…), then picks peaks above a threshold. An adaptive threshold that follows a local average of the detection function reduces false onsets from changing loudness [S135].
- Energy-based detection functions work well for percussive sounds with sharp attacks (drums, muted strums). Spectral and phase-based functions help with soft, tonal onsets (bowed strings, legato) [S135, S137]. The exercises use percussive hits, so the app uses an energy envelope in a band, which costs little CPU and has low latency.
- Band-pass filtering before the envelope keeps the part of the spectrum where the instrument's attack is, and leaves out mains hum, rumble and sustained low notes. The filters are second-order sections from the RBJ cookbook [S136].

## App rules (implemented in S7b)
1. **Signal path.** The selected input (CR-01 rate) is analysed in Rust (`src-tauri/src/audio/onset.rs`) on the raw samples, in the same thread as the tuner. Four biquads (two 12 dB/oct high-pass, two low-pass, Butterworth Q) make a 24 dB/oct band-pass [S136]. A rectified envelope with 0.5 ms attack and 20 ms release follows the band.
2. **What counts as a hit.** The envelope crosses the threshold = the higher of (a) the minimum level set by the learner (dBFS in the band) and (b) the noise floor + 10 dB. The floor is tracked slowly (500 ms) only in gaps, at least 200 ms after the last hit, so the tails of the hits do not raise it [S135].
3. **One hit per attack.** After a hit the detector waits 50 ms and until the envelope has fallen 8 dB below the hit's peak. A new hit must rise at least 3 dB above the lowest level since then. Ghost notes 10–20 dB below the accents are found even while the previous hit still rings.
4. **Time of the hit.** The time is where the rise began (the last sample near the valley or the noise floor, at most 10 ms before the crossing), not where it crossed the threshold. Sample counts become core-clock times through the capture callbacks: each callback gives "frames so far, now"; the smallest offset over the last 64 callbacks removes the wake-up jitter. Hits then go through the same path as MIDI taps: merge window 35 ms, per-source latency, scoring windows (SPEC §6.3).
5. **Presets** (design choices, refined by calibration): snare 150–8000 Hz, drum kit 40–8000 Hz, muted guitar / ghost notes 800–6000 Hz, bass ghost notes 50–1200 Hz, claps / table 700–8000 Hz, custom 100–8000 Hz; minimum level −40/−42 dBFS.
6. **Calibration** (per input device, `settings.mic.rhythm[device]`):
   1. *Silence* (3 s): the 90th percentile of each octave band (63 Hz–16 kHz) is the room noise.
   2. *Hits* (7 s, 8–12 hits, loud and soft): a wide-band detector finds the hits; each hit's peak per octave band within 30 ms is kept. The band is the run of octave bands around the one where the weakest hit stands out most from the noise, within 6 dB of it. The minimum level sits 40 % of the way from the loudest noise to the weakest hit in that band (at least 6 dB above the noise). Below 12 dB of margin the app asks to move the microphone closer or play louder.
   3. *Adjust and try*: live meter (band level, threshold, noise floor, a flash per hit); band and minimum level editable.
   4. *Click check*: 4 clicks with nobody playing. If the microphone hears ≥ 2 of them, it asks for headphones: otherwise the app's own click would count as the learner's hits.
   5. *Latency*: play along 16 clicks, the same routine as keyboard and MIDI; stored as the device's microphone latency.
7. **Logging (D-16)**: `mic.rhythm_open/close`, `mic.measure` (noise per band, hits and their peaks), `mic.suggestion`, `mic.bleed_check`, `mic.profile_saved`, `settings.change` for every edited value, `latency.calibrated` with source `mic`; `rhythm.taps` counts `mic` hits and their levels.

## Tests (AC13)
`cargo test audio::onset` and `cargo test onset`: synthetic snare, muted strum and bass ghost notes at 16ths (120 BPM), accents and ghosts 12–14 dB apart, −60 dB room noise: every hit found, 0–5 ms after the true start; nothing below the minimum level, no 60 Hz hum in a guitar band, no hits from steady room noise; band/level suggestion; clock fit with late callbacks; hit time through the capture path within 2 ms. Live test with the owner's instruments after the step.

## Limits
- Several hits closer than 50 ms (flams, fast rolls) count as one, like on the MIDI pads (merge window 35 ms).
- A ghost note quieter than the tail of the previous accent at that moment cannot be told apart by level alone [S135]; the calibration hint suggests closer miking.
- Polyphonic chord recognition from the microphone is D-27 (Phase 4); single notes from an instrument through the microphone come with S8/S9.

## Owner live test 1 (2026-12-02): noisy room
- Room with building work: noise −40…−41 dBFS in the 63–250 Hz bands, −55…−63 dBFS above 2 kHz (Yeti, muted guitar). The calibration found only 1–4 of ~10 strums: its wide-band finder (40 Hz–16 kHz, 12 dB rise) was swamped by the low rumble. One suggestion was then saved with a negative margin (−7.5 dB) and a minimum level below the noise.
- Fix: the calibration finds hits band by band (`HitFinder`): a hit is any octave band rising 10 dB above that band's measured room noise. A synthetic test (50/110 Hz rumble at −38 dBFS, strums at −36/−46 dBFS) finds 12/12; the old finder found 2/12.
- A suggestion whose weakest hit is less than 6 dB above the noise is flagged `usable: false` and not applied; the page explains why and offers to measure the noise again. The minimum level never sits less than 3 dB above the noise. Quiet hits (broadband peak below −30 dBFS) get a hint to raise the microphone gain or move it closer.
