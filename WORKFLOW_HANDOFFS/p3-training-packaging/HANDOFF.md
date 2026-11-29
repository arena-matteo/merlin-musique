# Handoff — p3-training-packaging

- Canonical JSON: `brief.r3.json` → `prompt.r3.json` → `prompt.r4.json` → `plan.r2.json` → `plan.r3.json` (approved) → `plan.r4.json` (approved) → **`plan.r5.json` (approved 2026-11-29, `plan.r5.approved.json`: S7 gains `src-tauri` + `tools`, S9/S10 gain `tools`)**. Readable view: `PLAN.md`; decision record: `THINK.md`.
- Requests: `REQUEST.md` (original) and `REQUEST.addendum-2026-11-29.md` (CR-01, EV-01, GitHub sync, verbatim), `REQUEST.addendum-2026-11-29b.md` and `-29c.md` (OMR study, MusicXML export, CR-02 MIDI keyboard, CR-03 guitar mic, guided setup).

## Status (2026-11-29)
- Phase 2 fixes from the owner's test: PR #5 (`fix/p2-owner-test-1`), awaiting merge.
- Preparation done: CR-01 rules (`docs/research/08-input-quality.md`, D-18); EV-01 knowledge base (`docs/research/07-composition-notation.md`, S84–S109, `content/modules/composition`, C-50…C-54, D-19); D-20 sync script `tools/phase-sync.sh` + `docs/ai-workflow/GITHUB_SYNC.md`.
- Phase 4 created: `WORKFLOW_HANDOFFS/p4-composition` (brief.r4, prompt.r4: PDF import, MusicXML import, TAB + fingering, live BPM, PDF export, Windows 10 release gate); planning after Phase 3 and the owner decisions D-21 (c)(d), D-24 (c), D-26, D-27 (study: `docs/research/09-score-import-live-input.md`).

## Next
1. Owner approves plan.r3 explicitly → create `plan.r3.approved.json` with the approval evidence.
2. Executor: branch `phase/p3-training-packaging` from main (after PR #5 is merged), step S1 (CR-01), then `tools/phase-sync.sh --task p3-training-packaging --step S1 ...`.
