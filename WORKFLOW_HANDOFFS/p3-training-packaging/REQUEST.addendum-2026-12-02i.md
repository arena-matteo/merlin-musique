# Owner request addendum 9 — 2026-12-02 (verbatim, Italian)

> lasciamo la feature. L'ho testata ma data l'attuale situazione e` complicato testarla bene. Chiedo di rimandare il ultimare i test quando sara` possibile. Per il momento fai un planning di quando inm futuro testeremo e miglioreremo questa feature. dontinuiamo con S8

Context: first live test of S7b (Yeti microphone, muted guitar) during building work on the roof. The calibration heard 1–4 of ~10 strums; fixed the same day (hits found band by band above the measured room noise; unusable suggestions are not applied; hint when hits are quiet). See `docs/research/11-mic-onsets.md`, "Owner live test 1".

## Planning (proposal: plan.r7, decision D-28)
1. **Now:** S7b is kept as built and closed on its automated checks; the owner live test is reported DEFERRED (D-28).
2. **Retest — S9 owner live session** (the ear views use the same microphone): in a quiet room, mic calibration (all 5 steps) and two "Leggi e batti" exercises each with muted guitar, bass ghost notes and snare. I read the log (hit levels per band, suggestion, timing errors) and fix what it shows (`--step fix`).
3. **Deadline:** before S13 (phase closure). If a quiet test is still not possible, PHASE3_NOTES lists it as DEFERRED and it moves to the Phase 4 release gate, together with the guitar-on-mic work (D-27), which uses the same input.
4. **Improvements to weigh after the retest, not before** (they need real recordings to tune):
   - reject knocks and bangs that do not match the calibrated instrument's spectrum (the per-band shape of the calibration hits);
   - live hit count during calibration step 2;
   - opt-in local diagnostic recording of the calibration (WAV, never sent) so the detector can be tuned offline on the owner's real sounds;
   - flams and fast rolls (hits < 50 ms apart): shorter re-arm per preset;
   - a reminder to recalibrate when the input device changes.
