---
applyTo: "**"
---

# How to Build an Implementation Plan

## When to invoke this instruction
Load this instruction in Planner whenever a reviewed implementation prompt requires decomposition or a verification plan.

## Step 1 — Read before you plan

Read `skills/agent-workflow/SKILL.md`, `skills/agent-workflow/handoff.schema.json`, the exact named prompt JSON and its implementation prompt, relevant scoped instructions, and only affected files, necessary definitions, and one nearby example. Confirm task/revision/recipient and indexed sources. Verify every path, symbol, and check named. Keep context minimal.

## Step 2 — Decompose into atomic steps

Choose the smallest plan appropriate to complexity. A clear single-operation task gets one step. Substantial, ambiguous, cross-component, or multi-operation work gets dependency-ordered atomic steps with explicit file scope, action, prerequisites, narrow verification, and the acceptance criteria each step serves. Split any step that cannot be checked independently.

## Step 3 — Identify dependencies

Produce a dependency list before ordering steps:
- `step N requires step M to be complete first`
- Steps with no dependencies can be parallelized (mark them explicitly).

## Step 4 — Identify risks and open questions

For each material risk or open question, state evidence, consequence, and decision owner. Do not hide a human decision inside an execution step; mark dependent work BLOCKED until the authorized person decides.

## Step 5 — Write the plan

Use the Planner's output format as the human-readable view of the canonical plan-stage JSON. Preserve stable criterion IDs, constraints, indexed sources, and predecessor path/ID/revision; include an optional digest only when actually available. Include ordered steps with explicit paths, earlier-step dependencies, acceptance references, and verification in the JSON payload. State task class, verified file scope/exclusions, dependencies, checks, final acceptance checklist, context budget, assumptions, and human approval state. A trivial task still has one JSON step, but does not require THINK/PLAN Markdown files.

For substantial work, produce `THINK.md` and `PLAN.md` under the path specified in the prompt or `WORKFLOW_HANDOFFS/<task-slug>/`. THINK records evidence, viable options and trade-offs, chosen approach, constraints, blast radius, and open questions without source code. PLAN records scope, acceptance criteria, ordered atomic steps, checks, and rollback where relevant. If artifact creation exceeds authorized scope, ask before writing. Do not create these records for a trivial one-step task.

The user or authorized owner must approve the exact plan revision before Executor starts. Keep approval pending until then; record only the person's actual statement, a resolvable evidence reference, and the approved revision. Changes to plan content create a new pending revision. Never invent a signature or claim approval on a person's behalf. Display the canonical JSON path/IDs/revision and validation evidence or NOT RUN. The Executor independently validates the saved plan and the approval evidence before editing.

Do not edit an existing draft with `create_file`. After actual approval, create
the distinct `plan.r<revision>.approved.json` snapshot using the shared workflow
rules, preserving the reviewed plan content and revision. Pass that exact path
to Executor. The snapshot records an existing human decision, not AI approval.

## Step 6 — Self-check before delivering

- [ ] Plan size matches task complexity; no unnecessary phases for a simple task.
- [ ] Each step has explicit file scope, prerequisites, a narrow check, expected result, and criteria served.
- [ ] Paths and commands are verified or marked as blockers.
- [ ] Assumptions are prefixed `[ASSUMPTION]`; risks and human approvals are explicit.
- [ ] Context budget is <=60% using a reliable meter or labeled estimate; handoff starts near 50%.
- [ ] Executor receives the approved plan and only the context required for the next step.
