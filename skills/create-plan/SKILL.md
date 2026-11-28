# Skill: Create Plan

## Description
Procedure for producing a task-sized, evidence-grounded plan with independent checks. Use for Planner handoffs and pair with `skills/agent-workflow/SKILL.md`.

## When to invoke this skill
- Producing a new plan from an implementation prompt.
- Refining an existing plan based on user feedback.
- Estimating the scope of a request before committing to execution.

## Procedure

### Step 1 — Parse the implementation prompt
Extract intent, task class, scope/constraints, acceptance criteria, DONE WHEN, evidence, assumptions, and exclusions. Stop if a blocking requirement is materially ambiguous.

### Step 2 — Explore the affected workspace
Inspect only affected files, necessary definitions, and one nearby example. Verify paths and available checks. Respect applicable instructions, frozen behavior, and sensitive-data rules.

### Step 3 — Identify work units
Choose one plan step for a clear single-operation task. For substantial or multi-operation work, define atomic units with explicit file scope, action, dependencies, narrow check, expected result, and acceptance criteria served.

### Step 4 — Identify dependencies
Map out which work units must complete before others can start:
```
unit A → must precede → unit B
unit C → can run in parallel with → unit D
```

### Step 5 — Group into milestones
Group related steps into milestones only when it improves reviewability. A milestone passes only when its required checks pass.

Milestone naming convention: verb + noun (`Create UserService`, `Expose REST Endpoint`, `Add Validation Layer`).

### Step 6 — Write acceptance criteria per step
For each step, name the narrowest existing deterministic check and expected result. If no automated check exists, name observable evidence and mark missing evidence BLOCKED. Never invent a command or test.

BAD: "the code looks good"
GOOD: "`mvn test` exits 0 and `UserServiceTest` reports 3 tests passed"

### Step 7 — Surface risks
List material risks, missing dependencies, external availability, and decisions with their evidence and owner. Do not plan dependent work past unresolved decisions.

### Step 8 — Assemble the plan
Create the canonical plan-stage JSON using `skills/agent-workflow/handoff.schema.json` and the shared workflow's transport rules. Preserve the task/criterion IDs, scope, constraints, indexed evidence, and predecessor path/ID/revision; include an optional digest only when actually available. Encode each step's ID, action, paths, earlier dependencies, acceptance references, and check; cover every acceptance criterion. Use `decision_record: null` when no THINK artifact is needed. The human-readable plan must agree with this JSON. Show its exact path/IDs/revision and validation evidence or NOT RUN.

For substantial work, persist THINK and PLAN records in the approved task path or `WORKFLOW_HANDOFFS/<task-slug>/`; do not create them for trivial work or beyond authorized scope. THINK captures evidence/options/decision/constraints/blast radius/questions without source code. PLAN captures scope, acceptance criteria, atomic steps, checks, and rollback where relevant. Execution requires human approval.

Approval belongs to the exact JSON plan revision. Record only explicit human evidence; a changed plan creates a new pending revision. Executable schema validation does not prove approval authenticity. Executor must run the shared validator with file and approval preflight checks before implementation.

Before handoff verify: plan size matches complexity; paths and commands are real; assumptions use `[ASSUMPTION]`; each step is scoped and has a narrow check; all criteria are covered; context budget is <=60% or a labeled estimate; and approval remains pending until supplied by a human.
