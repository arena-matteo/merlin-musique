---
applyTo: "**"
---

# How to Build an Implementation Prompt

## When to invoke this instruction
Load this instruction in Prompter whenever converting a reviewed Promptizer Task Brief or direct user request into an implementation prompt.

## Step 1 — Understand the request

Read the exact brief JSON named by the user/handoff and the canonical contract in `skills/agent-workflow/SKILL.md` and `skills/agent-workflow/handoff.schema.json`. Confirm task/revision/recipient and indexed sources. For a direct request, normalize its envelope without fabricating previous stages. Identify one intent, task class, verified target/context, expected evidence, authorized scope, constraints, exclusions, and available checks. Preserve the user's requested outcome; do not turn a question into an implementation task.

## Step 2 — Resolve ambiguities first

Ask at most ONE focused question, and only when a missing detail makes the prompt materially ambiguous or wrong. If the answer can be safely marked as an assumption, do so. Use `skills/ask-questions/SKILL.md` where needed; do not ask optional questions that are not blockers.

## Step 3 — Inspect the workspace

Inspect the smallest relevant context: affected files, necessary definitions, one nearby example, and applicable project instructions/skills. Verify paths and available checks. Reuse an existing prompt or agent when suitable; do not attach the whole repository by default.

## Step 4 — Write the implementation prompt

Use this prompt structure in English:

```markdown
## Objective
[One sentence: what must be built or changed. Use precise verbs: add, remove, replace, rename, validate, expose.]

## Context
[Files and modules affected. Use workspace-relative paths. Include existing patterns the Executor must follow.]

## Requirements
1. [Specific, testable requirement]
2. ...

## Assumptions
[Only inferred assumptions; omit if none.]

## Acceptance Criteria
1. [Verifiable condition: "endpoint X returns 200 with body Y", "test suite passes", "file exists at path Z"]
2. ...

## Expected Response Format
[Specific deliverable and response shape.]

## Out of Scope
- [Explicitly list what is NOT part of this request]

## Context Budget
[At or below 60% of available context; use a reliable meter or label a conservative estimate. Begin handoff near 50%.]

## DONE WHEN
[One observable stop condition with the narrowest runnable check and expected result, or evidence and blocker when no automated check exists. This is the final prompt section.]
```

Cover INTENT, CONTEXT, CONSTRAINTS, and DONE WHEN. Keep critical constraints and DONE WHEN near the end. Use one prompt by default; split into 2-4 self-contained prompts only when a substantial multi-operation task has independently verifiable scope for each.

Store the complete prompt in `payload.implementation_prompt` and its stop condition in `payload.done_when` of the canonical prompt-stage JSON. Preserve stable criterion IDs, scope, evidence, and predecessor path/ID/revision; include an optional digest only when actually available. The Markdown prompt is a human-readable view of that payload, not an alternate contract. Save only authorized workflow artifacts; otherwise return inline JSON and the persistence blocker. Report the exact JSON path/IDs/revision and validation evidence or NOT RUN before the manual handoff.

## Step 5 — Self-check before delivering

- [ ] Objective is precise, singular, and within authorized scope.
- [ ] Paths, conventions, claims, and available checks are verified or explicitly labeled as assumptions.
- [ ] Context is minimal but sufficient; sensitive banking/customer data is masked.
- [ ] Acceptance criteria have observable evidence or a named blocker; DONE WHEN names a runnable relevant check and expected result when available.
- [ ] Context budget is <=60% using a reliable meter or labeled estimate; prepare a handoff near 50%.
- [ ] Model advice is a category/Auto recommendation only; the user chooses the Copilot model.
- [ ] No dependency, tool, test, approval, or automation is claimed unless it exists or is explicitly authorized.
