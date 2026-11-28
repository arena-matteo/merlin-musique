# Skill: Validate Output

## Description
A structured self-check procedure to confirm that a completed change satisfies its acceptance criteria before reporting success.

## When to invoke this skill
- After completing a plan step and before marking it as done.
- Before producing a Success Report.
- When uncertain whether a build/test result fully satisfies the stated criteria.

## Procedure

### Step 1 — Retrieve acceptance criteria
Read criteria for the current approved step and the parent prompt. List them explicitly:
```
Criteria to verify:
1. [criterion]
2. [criterion]
```

### Step 2 — Run verification commands
For each criterion that requires a command (build, test, HTTP call):
1. Run the command.
2. Read relevant output completely, including meaningful errors.
3. Map evidence to PASS, FAIL, or BLOCKED. A blocker names missing evidence and the next check.

### Step 3 — Inspect file state
For each criterion that references an artifact or file (existence, content, structure):
1. Use `read_file` or `grep_search` to confirm the expected state.
2. Map result to PASS, FAIL, or BLOCKED.

### Step 4 — Assess completeness
Every criterion must have evidence-backed PASS before reporting completion. If any criterion is FAIL, stop dependent work and apply a targeted fix based on its output. If any criterion is BLOCKED, report the missing evidence and next check; do not claim completion.

### Step 5 — Report
If all criteria are PASS, produce the Success Report using the Executor's Success Report Format.

Also produce the canonical report JSON defined in `skills/agent-workflow/handoff.schema.json`.
Keep the approved plan immutable; reference it as an indexed artifact with its
actual SHA-256 digest. Preserve task and criterion IDs, identify the actual step,
record criterion-specific evidence, and name the next step only after PASS.
Validate the report with the shared validator and `--check-files`; the human-readable
report and JSON must agree. A passing step is not proof that all plan criteria passed.
Return the exact report path/IDs/revision and actual validation status. Missing
runtime, files, authorization, or evidence must be disclosed rather than reported PASS.

## Rules
- Never report success based on the result "looking correct" — only based on verified criteria.
- Never skip a criterion because it seems covered by another.
- If a criterion needs human judgment, flag it `[REQUIRES HUMAN REVIEW]`; it is not PASS until a human records the review.
- Use the narrowest relevant deterministic check. Do not claim a test/build exists when no such check is configured.
- Confirm the change remains within authorized scope and no unrelated user changes were overwritten.
