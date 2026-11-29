# 05 — Didactic sequencing and spaced repetition

## Sequencing principles
- **Body before notation**: first tap/hear, then see the notation of what was just played. Notation reading starts in rhythm L1 but always paired with audio.
- **Contrast pairs**: introduce items in maximally different pairs (P5 vs. m3; straight vs. shuffle), then add neighbors (m3 vs. M3) — common ear-training practice [S51].
- **Context first**: every pitch exercise sounds over a bass root or a vamp; the "dry" mode is an option, not the default.
- **3–5 minute lessons**, one task per screen, 6–12 items per lesson.
- **Interleaving** after mastery: unit checkpoints mix all items of the unit.

## Spaced repetition
- Spaced repetition schedules reviews at expanding intervals; errors shorten the interval [S61]. The Leitner box system implements this with discrete boxes [S62]. FSRS is a modern parametric scheduler with MIT-licensed implementations [S63].
- **v1 decision (D-05, 2026-11-28)**: FSRS [S63] with default parameters and desired retention 0.9. Each answer maps to a rating: wrong → Again; correct but slow or timing "ok" → Hard; correct → Good; correct, fast and timing "perfect" → Easy. Leitner [S62] is not used. "Item" = an atomic skill key, e.g. `interval:m7:melodic:asc`, `rhythm-cell:16th:e-a`, `feel:shuffle`, `chord:m9:root`. 
- Review queue = due items (FSRS `due` ≤ today) ∪ items with ≥ 2 errors in last 3 sessions. Daily review session ≤ 10 items.
- **Implemented (Phase 3 S3).** `src-tauri/src/review.rs` holds the FSRS-5 model with default weights and retention 0.9. Learning steps are 5 min (Again) and 10 min (Hard) inside a session. "Slow" means more than 8 s to answer and "fast" less than 2.5 s. For tap items the timing grade is the window that contains every hit. `storage::learner` writes `profile.json`, `progress.json`, `review.json` (schema 2; schema 1 items become new FSRS cards) and `attempts.jsonl` (one line per answer, with the session id). `review_queue` returns at most 10 keys.

## Pass thresholds (defaults; per exercise overridable)
- Ear multiple choice: ≥ 80 % correct in a lesson; checkpoint ≥ 85 %.
- Rhythm tap: ≥ 80 % onsets within the "good" window, no missed "one".
- Hold time: |mean drift| ≤ 30 ms and SD ≤ 25 ms at 90 BPM (scaled for tempo).
- Tuner: string within ±5 cents held for 1 s.

## Feedback writing rules
- Say *what* happened, *where* (beat/slot), and *one* next action. Dry, playful, short (≤ 140 characters). Examples in `content/feedback/feedback.json`.
