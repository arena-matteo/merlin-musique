---
name: agent-workflow
description: Coordinate Promptizer, Prompter, Planner, Executor, and optional MCP research through explicit human-mediated handoffs. Use for task intake, prompt construction, decomposition, or implementation.
---

# Optimized Agent Workflow

## Architecture

`Promptizer -> Prompter -> Planner -> Executor` is the default path. Promptizer and Prompter are distinct: intake/classification comes first; technical prompt authoring comes second. The user controls every handoff. MCP Agent is an optional external-data broker, not an implementation stage and not an automatic sub-agent.

## Choose the Smallest Workflow

- Every request gets a concise classification: question/analysis, simple bounded change, or substantial/ambiguous/multi-operation work.
- Questions that need no file change should not be routed through an implementation chain.
- Simple, well-specified work gets one prompt and a one-step plan. Do not create Think/Plan files or multiple prompts just to follow a template.
- Substantial, ambiguous, cross-component, or multi-operation work uses separate THINK, PLAN, and CODE artifacts. Add one independently verifiable sub-DONE-WHEN per operation.
- Use the model-selection skill only to recommend a category or Auto; the user selects the model in Copilot.

## Handoff Contracts

1. **Promptizer -> Prompter:** pass a `Task Brief` with intent, task class, known target/context, constraints, unknowns, expected evidence, and authorized scope. Ask at most one focused question if a missing detail blocks a correct prompt. Do not draft the technical implementation prompt or plan.
2. **Prompter -> Planner:** pass a self-contained implementation prompt with objective, relevant context, requirements, assumptions where necessary, acceptance criteria, explicit non-goals, and a checkable DONE WHEN. Include model-category advice only when useful. Do not implement.
3. **Planner -> Executor:** pass an approved plan. For substantial work, Think records the evidence/options/chosen approach/constraints/blast radius/questions; Plan records scope, dependencies, atomic steps, verification, rollback where relevant, and acceptance coverage. Do not treat an AI draft as human approval.
4. **Executor:** implement only the next authorized plan step. Read before editing, make a small change, run the narrowest relevant deterministic check, and record PASS, FAIL, or BLOCKED with evidence. Continue only after PASS. At failure, repair from actual output and rerun the same focused check; stop at five correction cycles or sooner if progress is speculative.
5. **MCP Agent:** use only when external information is required. Send one bounded request specifying operation, source, desired output, and why it is needed. Return evidence, exact failure, and caveats; never choose implementation or alter local files.

## Context and Persistence

### Canonical JSON Handoff (v1.0)

- Use `skills/agent-workflow/handoff.schema.json` as the canonical communication contract, not prose or implicit chat history. Start from `handoff.example.json`; it contains synthetic documentation data, not a real approval or implementation instruction.
- Every role reads this section and the schema before producing or consuming a handoff. Keep a short Markdown view for human review; the JSON is authoritative. If the views disagree, stop and reconcile them before approval or execution.
- Persist each stage under an authorized `WORKFLOW_HANDOFFS/<task-slug>/` location: `brief.r1.json`, `prompt.r1.json`, `plan.r1.json`, and `report.<step-id>.r1.json`. Increment revisions rather than overwriting an earlier payload. Never overwrite a human approval. A substantive plan change resets approval to pending and requires a new revision and human review.
- The common envelope carries schema version, task/handoff IDs, revision, timestamp, producer/consumer, predecessor, intent, scope, facts, assumptions, blocking unknowns, indexed artifacts, acceptance criteria, approval, and next action. Use real timestamps. IDs are stable within a task; preserve criterion IDs across stages rather than silently dropping constraints or evidence.
- Facts reference artifact IDs via `source_ref` plus a section/symbol/line locator. Artifact paths are workspace-relative with `/`, never absolute paths or `..`. `allowed_paths` contains exact files or directory prefixes, not globs. A predecessor always has its ID, revision, and relative path. Add SHA-256 digests when stale source content matters and a tool or actual validator output supplies them; authoring roles without a terminal must omit unavailable optional digests, never invent them. The validator prints the current handoff's digest on success. A report's plan-artifact digest is mandatory and Executor computes it from actual bytes.
- Keep each envelope self-contained for its stage. Do not make readers walk the predecessor chain to discover scope, constraints, assumptions, or acceptance criteria. Referenced sources remain on-demand evidence, not a copy of the entire repository. Preserve predecessor provenance; record any human-authorized change of scope explicitly in constraints.
- Stage routing is `brief: Promptizer -> Prompter`, `prompt: Prompter -> Planner`, `plan: Planner -> Executor`, `report: Executor -> User` (or `Executor` for a user-mediated next step). `predecessor: null` is allowed for a direct user entry, not a claim that an earlier stage ran. For a normal transition, link the exact persisted preceding envelope.
- Stage payloads: brief stores the Task Brief summary; prompt stores the complete English implementation prompt and DONE WHEN; plan stores summary, ordered atomic steps, paths, dependencies, acceptance references, checks, and an optional decision-record artifact ID; report stores the plan artifact ID, step ID, changes, criterion results with evidence, status, and next step. `decision_record` is null for trivial tasks. Substantial tasks still provide human-readable THINK/PLAN files, indexed as artifacts; they must agree with the canonical plan JSON.
- Do not turn a draft or an AI assertion into approval. Only plan envelopes can record execution approval. Keep `approval.status: pending` and `evidence: null` until the human explicitly approves the exact revision. Record a resolvable chat/message or approval-file reference, the person's actual approval statement, and `approved_revision`. Approval metadata may be recorded after that event without changing the approved payload. Schema validation cannot authenticate the person or prove that the approval happened; Executor must verify that evidence independently.
- Authoring roles have `create_file`, not an edit tool. After actual human approval, create `plan.r1.approved.json` with a distinct handoff ID (for example `<task>.plan.r1.approved`), the same revision and reviewed intent/scope/context/criteria/artifacts/payload, and the real approval evidence. Keep the original prompt predecessor link. Change only handoff ID/timestamp and approval metadata; any substantive change requires a new pending revision. Name this exact approved snapshot in the Executor handoff. For revisions to any other stage, create a new revision file rather than trying to edit an existing file. Markdown links to the authoritative approval snapshot instead of becoming a separate approval ledger.
- Before sending, show the precise JSON path, `task_id`, `handoff_id`, revision, consumer, approval state, and validation evidence or `NOT RUN`. The handoff button supplies a receiving instruction, not automatic file attachment or serialization. The receiver must explicitly read that named JSON, confirm task/stage/recipient, and load only relevant indexed sources. Missing, ambiguous, stale, contradictory, or unsupported input is BLOCKED; never guess the latest task directory.
- If persistence is not authorized, return the complete JSON inline plus the human-readable review and request the exact authorized destination. Do not claim a saved/validated artifact or a completed cross-session handoff. Before a dependent transition, materialize the reviewed JSON so the predecessor can identify it. A direct user request may be normalized by the receiving role into its own stage; it does not need fabricated earlier stages.

### Deterministic Validation

The portable validator needs Python >=3.11 and `jsonschema` >=4.23.0 (already declared in this repository). These are workflow-validator prerequisites, not a requirement that future applications use Python. Do not install them or add them to another project's application dependencies without authorization. An existing compatible JSON Schema validator may validate structure, but does not replace the reference/dependency checks below.

From the workspace root, after creating a handoff:

```text
python skills/agent-workflow/validate_handoff.py WORKFLOW_HANDOFFS/<task-slug>/brief.r1.json --check-files
```

Before Executor edits any implementation file:

```text
python skills/agent-workflow/validate_handoff.py WORKFLOW_HANDOFFS/<task-slug>/plan.r1.approved.json --check-files --require-approved-plan
```

- The validator checks JSON Schema, supported version/routing, unique IDs, resolvable internal references, criterion coverage, dependency order, scope prefixes, approval revision, file existence, supplied digests, and predecessor identity/task/routing. It never executes commands stored in JSON and does not authenticate approvals or prove application correctness.
- Exit codes: 0 means the requested checks passed; 1 means invalid input; 2 means a missing/unreadable input or another runtime blocker. Missing Python/jsonschema is BLOCKED, never PASS. Without `--check-files`, filesystem references and digests are not checked.
- Promptizer, Prompter, and Planner have no terminal tool: perform a structural review and report executable validation as NOT RUN unless the user supplies actual validator output for the exact file. The user can run the command before handoff. Executor must run the full preflight itself, verify real human approval and the current step, and stop if unavailable or unsuccessful. Do not claim that frontmatter or the handoff button enforces these gates automatically.
- On later steps, read the same approved plan plus the named report chain. Verify each report against the plan: task, hashed plan artifact, actual step, step-specific scope, criterion coverage, dependency completion, and PASS evidence. A PASS for one step does not mean all plan criteria passed. Each next step is still user-mediated; failure or blocking evidence cannot authorize dependent work.

- Begin with the files being changed, definitions they depend on, and one nearby example. Add context only to resolve a concrete gap.
- Do not attach a whole repository or large source artifact when a filtered excerpt or summary suffices. Preserve meaningful error lines when quieting command output.
- Keep context at or below 60% when a reliable meter exists; start a handoff near 50%. If no reliable meter exists, estimate conservatively and label it. Do not claim exact token usage without evidence.
- Prefer a fresh session for a new task. Near 50% context, Promptizer/Prompter create `WORKFLOW_HANDOFFS/<task-slug>/HANDOFF.md` only when the location is authorized. Include the canonical JSON path/ID/revision, original request, status, completed work, remaining criteria, evidence, blockers, and next check. This is a resume summary, not a replacement contract. If the file cannot be created, return the handoff payload and name the blocker; stop before 60%.
- For substantial cross-session planning, persist the approved brief/Think/Plan in a user-approved workspace location. Do not put credentials, unmasked identifiers, or unnecessary customer/incident data in handoff artifacts.
- Store recurring guidance in the narrowest applicable skill or scoped instruction. Do not turn a one-off correction into a global rule without evidence of recurrence.

## Stop and Scope Rules

- Every reasoning or execution cycle ends with a named check and PASS, FAIL, or BLOCKED. A blocker names missing evidence and the next check.
- Completion requires evidence for every acceptance criterion. Never report an unverified hypothesis as a fact or a blocked criterion as complete.
- Do not add files, dependencies, tools, tests, or adjacent cleanup outside authorized scope. Ask the user before widening scope.
- Preserve frozen behavior in `00_AI_AGENT/`; use existing regression entrypoints and compare expected artifact schema, paths, coverage, and counters for behavior-preserving work.
- Do not execute production database changes. Protect banking identifiers and credentials; use masked data in prompts and handoffs.

## Done When

The next role receives a complete, bounded handoff; every planned action has a verification condition; human approvals remain human; and no phase claims success without evidence.
