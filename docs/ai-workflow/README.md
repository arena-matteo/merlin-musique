# AI Agent Workflow v2

A reusable template for AI-assisted maintenance workflows with concise prompts, verifiable plans, and human-mediated handoffs. These files are a snapshot of this repository's runtime configuration; the active runtime remains under `.github/agents/`, `instructions/`, and `skills/`.

## Structure Around the Future Project

This template defines the AI operating structure around which a specific project is built: roles, handoffs, execution rules, and reusable skills. It does not scaffold the application itself or impose a universal technology stack or source layout.

When adopted for a new project, the Planner uses its domain, stack, and requirements to compose the final structure. The AI layer typically remains under `.github/agents/`, `instructions/`, `skills/`, and, when useful, `prompts/`; the project adds its application areas, such as `src/`, `tests/`, `docs/`, and the build/configuration files required by its stack. Choose and verify paths, conventions, and checks for that project instead of blindly copying this workspace.

`project-context.example.md` is a starting point to adapt and place in the global context location used by the target environment. Add project-specific instructions and skills only when there is a real need; the template must not force unused directories, dependencies, or validators.

## Architecture

```mermaid
flowchart LR
    U[User] --> PZ[Promptizer: intake and classification]
    PZ -->|Task Brief, manual handoff| PR[Prompter: technical prompt]
    PR -->|Reviewed prompt| PL[Planner: minimal plan or Think/Plan]
    PL -->|Human-approved plan| EX[Executor: one step and its check]
    EX -->|PASS: step complete| U
    EX -->|next step, fresh session| PL
    U -. explicit external request .-> MCP[Optional MCP Agent]
    MCP -->|evidence and caveats, no decisions| U
```

Promptizer and Prompter are separate roles. Planner avoids unnecessary phases for simple requests; Executor does not change code before human approval of the plan. MCP is optional and is never invoked automatically.

## Responsibilities

| Component | Responsibility | Does not |
| --- | --- | --- |
| **Promptizer** | Classifies the request as a question, small change, or substantial task; gathers minimal context and produces a Task Brief. | Does not write the technical prompt or plan, and does not modify application files. |
| **Prompter** | Converts the brief into an English prompt with INTENT, CONTEXT, CONSTRAINTS, acceptance criteria, context budget, and DONE WHEN; recommends a model category when useful. | Does not choose the model in the picker, plan, or implement. |
| **Planner** | Verifies paths/checks and creates the smallest suitable plan. For substantial tasks, drafts Think decision and Plan implementation records. | Does not implement, invent tests, or approve on behalf of a person. |
| **Executor** | Executes the next authorized step, reads files before editing, and immediately runs the narrowest deterministic check. | Does not expand scope, skip checks, deploy, or make production database changes without authorization. |
| **MCP Agent (optional)** | The user invokes it directly to retrieve external evidence with necessary, authorized tools; it returns data and caveats. | It is not an automatic handoff, does not decide the plan, modify local files, or invoke other agents. |

## Communication Contracts

The canonical payload is a versioned JSON envelope validated against
`skills/agent-workflow/handoff.schema.json`. Markdown is the human-readable
review view, not a second source of truth. The shared workflow skill defines
the exact fields, persistence, approval, and validation procedures.

1. Promptizer passes Prompter a `Task Brief`: intent, task class, verified paths/evidence, authorized scope, constraints, available checks, and only blocking unknowns.
2. Prompter passes Planner a self-contained prompt with the objective, minimal context, requirements, assumptions, acceptance criteria, out-of-scope items, and DONE WHEN. For multiple operations, define independent sub-DONE-WHEN conditions.
3. Planner passes Executor a plan with file scope, dependencies, prerequisites, one atomic action, and its check per step. For substantial work, persist `THINK.md` and `PLAN.md` under the path authorized in the brief or `WORKFLOW_HANDOFFS/<slug>/`.
4. Executor runs only the next approved plan step. Each cycle ends with `PASS`, `FAIL`, or `BLOCKED`, evidence, and the next check. After PASS, stop for a new handoff/session on the next step; after FAIL, do not continue dependent work.
5. Every transition is manual and reviewable. No agent starts another agent/session on its own. Substantial handoffs are self-contained and persist as files only within authorized scope.

### JSON Transport and Metadata

Every stage uses the same envelope: schema version, task/handoff IDs, revision,
timestamp, producer/consumer, predecessor path/ID/revision, intent, authorized
scope, facts with indexed source references, assumptions, blocking unknowns,
artifacts, acceptance criteria, human approval evidence, and next action.
Predecessor/source SHA-256 digests are optional when unavailable to restricted
authoring roles; include actual computed values, never invented hashes. The
validator prints the handoff digest on success. Executor reports require the
actual approved-plan digest.
Its `payload` is specific to `brief`, `prompt`, `plan`, or `report`. IDs allow
direct lookup and criterion tracking; do not duplicate whole source files.

When authorized, save `brief.r1.json`, `prompt.r1.json`, `plan.r1.json`, and
`report.<step-id>.r1.json` under `WORKFLOW_HANDOFFS/<task-slug>/`. Name the exact
JSON path/IDs/revision in the handoff summary. The receiver explicitly reads
that file; the button does not attach or serialize it automatically. Missing
or ambiguous input is BLOCKED. If writing is unauthorized, provide complete
inline JSON and obtain permission to persist it before a dependent transition.
Direct entry at a role is supported without fabricated earlier stages.

Keep approval pending until the human explicitly approves the exact plan
revision; record their actual statement and a resolvable evidence reference.
Substantive changes create a new pending revision. Schema validity cannot
authenticate a human approval. Executor independently checks evidence and
validates the plan before edits, then produces a report with the actual plan
digest, step-specific criteria/evidence, and PASS/FAIL/BLOCKED. It stops after
one step; subsequent steps require a fresh user-mediated invocation.

Authoring agents have only `create_file` for persistence: drafts and revisions
are immutable. After real human approval, Planner creates a distinct
`plan.r1.approved.json` snapshot with the same reviewed plan content/revision,
a distinct handoff ID, and actual approval metadata. That exact snapshot is
passed to Executor; no extra file-editing permission is needed.

### Validator

The included validator requires Python >=3.11 and `jsonschema` >=4.23.0. This
is optional workflow tooling for adoption, not a required application stack;
installation or dependencies in a target project require authorization.
Once adopting this validator, unavailable prerequisites block execution rather
than silently bypassing the gate. Other JSON Schema tools can check structure,
but the included script also checks references, dependency order, criterion
coverage, scope, file digests, predecessor identity, and report-to-plan consistency.
It never executes commands contained in JSON.

After copying the template into a target project, from that project's root:

```text
python skills/agent-workflow/validate_handoff.py skills/agent-workflow/handoff.example.json --check-files
python skills/agent-workflow/validate_handoff.py WORKFLOW_HANDOFFS/<task-slug>/plan.r1.approved.json --check-files --require-approved-plan
```

Promptizer/Prompter/Planner retain their restricted tools: they report validation
as NOT RUN unless actual user-supplied output is available. Executor runs the
preflight itself. This is an explicit instruction-based gate, not a VS Code
hook or an automatic pipeline. The synthetic example demonstrates structure
only and never constitutes real task authorization.

## Model Selection and Efficient Usage

The [model-selection](skills/model-selection/SKILL.md) skill recommends **Lightweight**, **Versatile**, or **Powerful** categories, multimodal support when needed, or **Auto** by default when task complexity is unclear. Model names are dated examples; the user checks the picker and current official availability/pricing.

Every prompt defines a context budget of <=60%, using a reliable meter or a labeled estimate; begin a handoff near 50%. Provide only relevant files/evidence and concise command output without suppressing meaningful errors.

## Structure

```text
templates/agent-workflow-v2/
  README.md
  project-context.example.md
  agents/
    promptizer.agent.md
    prompter.agent.md
    planner.agent.md
    executor.agent.md
    mcp-agent.agent.md (optional)
  instructions/
    create-prompt.instructions.md
    create-plan.instructions.md
    execute-task.instructions.md
    mcp-integration.instructions.md
  skills/
    agent-workflow/
      SKILL.md
      handoff.schema.json
      handoff.example.json
      validate_handoff.py
    ask-questions/SKILL.md
    create-plan/SKILL.md
    model-selection/SKILL.md
    promptizer/prompter-system-instructions.md
    usage-analysis/SKILL.md
    validate-output/SKILL.md
```

## Skill Map

| Skill | When to load it |
| --- | --- |
| `agent-workflow` | Tasks spanning multiple roles, scope, handoffs, or context budgets. |
| `model-selection` | Promptizer/Prompter need to recommend Auto or a model category. |
| `usage-analysis` | Analyzing waste, repeated retries, or workflow optimization hypotheses. |
| `create-plan` | Planner prepares or reviews a plan. |
| `validate-output` | Executor checks evidence against acceptance criteria. |
| `ask-questions` | A focused blocking question must be formulated. |
| `promptizer/prompter-system-instructions` | Prompter drafts the technical prompt. |

## Adopting the Template in a Project

1. Copy the four core agent files into `.github/agents/` and verify agent names in the `handoffs` fields. In this workspace, the Promptizer agent file remains named `prompt-builder.agent.md` for compatibility with the existing setup.
2. Copy instructions and skills to their corresponding paths, including the entire `skills/agent-workflow/` directory with schema, example, and validator. Keep only what is needed and update `applyTo`, paths, and conventions for the target project. Authorize the task-artifact location explicitly.
3. Update the target project's architecture summary; keep detailed procedures out of global context.
4. Verify that referenced agents, tools, checks, schemas, and human roles actually exist. Treat MCP, new validators, telemetry, and dependencies as separately authorized changes.
5. In this repository, run `python -m pytest tests/unit/test_agent_workflow_v2.py` for contract regressions and exact runtime/template parity. That repository-specific test is not part of the template: in a target project run the example validation command above and validate each actual handoff, then use that project's deterministic checks for functional changes.

## Safeguards

- In this repository, `00_AI_AGENT/` and its outputs are frozen baselines; use existing regression entrypoints for changes that could affect them.
- Do not execute production `UPDATE`/`DELETE` scripts. Do not include credentials, tokens, IBANs, PANs, or unmasked identifiers in prompts or persistent records.
- Do not add agents, skills, MCP servers, dependencies, branches, commits, or deployments outside authorized scope.
- Executor's limit is five failed correction cycles; stop earlier if the next attempt is not evidence-based.

## Sources

The template incorporates principles from Workshop Token Optimization Modules 0-9 and the public Coding Pal prompt catalog kept in `prompts/coding-pal/`. For model availability and pricing, use the current official links in the `model-selection` skill.
