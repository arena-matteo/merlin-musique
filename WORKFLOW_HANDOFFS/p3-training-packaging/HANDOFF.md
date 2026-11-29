# Handoff — p3-training-packaging

- Canonical JSON: `brief.r3.json` → `prompt.r3.json` → `prompt.r4.json` → **`plan.r2.json` (approval pending; r1 superseded)**. Readable view: `PLAN.md`; decision record: `THINK.md`.
- Requests: `REQUEST.md` (original) and `REQUEST.addendum-2026-11-29.md` (CR-01, EV-01, GitHub sync, verbatim).

## Status (2026-11-29)
- Phase 2 fixes from the owner's test: PR #5 (`fix/p2-owner-test-1`), awaiting merge.
- Preparation done: CR-01 rules (`docs/research/08-input-quality.md`, D-18); EV-01 knowledge base (`docs/research/07-composition-notation.md`, S84–S109, `content/modules/composition`, C-50…C-54, D-19); D-20 sync script `tools/phase-sync.sh` + `docs/ai-workflow/GITHUB_SYNC.md`.
- Phase 4 created: `WORKFLOW_HANDOFFS/p4-composition` (brief.r3, prompt.r3: PDF import, MusicXML import, TAB + fingering, live BPM, PDF export, Windows 10 release gate); planning after Phase 3 and D-21.

## Next
1. Owner approves plan.r2 explicitly → create `plan.r2.approved.json` with the approval evidence.
2. Executor: branch `phase/p3-training-packaging` from main (after PR #5 is merged), step S1 (CR-01), then `tools/phase-sync.sh --task p3-training-packaging --step S1 ...`.
