---
applyTo: "**"
---

# How to Execute an Approved Plan Step

## When to invoke this instruction
Load this instruction in Executor before implementing an approved plan step or a targeted correction.

## Mandatory pre-execution checks

Before editing, read `.github/copilot-instructions.md`, the exact approved plan JSON, `skills/agent-workflow/SKILL.md`, the shared schema, target files, and relevant scoped instructions/skills. Run `python skills/agent-workflow/validate_handoff.py <plan-json-path> --check-files --require-approved-plan`. If Python/jsonschema, source files, or actual approval evidence are unavailable, stop as BLOCKED. Verify the person's actual approval of this revision independently: schema validation cannot authenticate a person. Verify that this is the next step, scope is authorized, and its acceptance check is known. Do not create unplanned implementation files. Only the task-specific report may be created additionally, and only in an authorized workflow location.

## Execution procedure

1. **Change one logical slice.** Modify only files in the current step; preserve user edits and frozen behavior.
2. **Run the narrowest relevant deterministic check immediately.** Use existing tests, lint, typecheck, build, script, or artifact/schema/coverage checks as appropriate. Do not run an unrelated full suite by default.
3. **Read relevant output completely.** Record PASS, FAIL, or BLOCKED against the named criterion with evidence.
4. **On FAIL, stop dependent work.** Diagnose from actual output, make one targeted correction, and rerun the same focused check. If BLOCKED, name missing evidence and the next check.
5. **Track corrections.** Stop after five failed correction cycles, or sooner if further action would be speculative or exceed scope.
6. **Respect step boundaries.** In a multi-step plan, finish this invocation after the current step and report the next step for a fresh, user-mediated continuation. Validate prior report JSON files and check them against the approved plan, including task, plan digest, step scope, criterion coverage, dependencies, and PASS evidence. Do not infer completion from prose or advance past FAIL/BLOCKED.

## Corrective action rules

- Each corrective action must be based on the actual error output. Never guess.
- Change only the code identified by the error. Do not widen scope.
- If the same error repeats after two consecutive correction attempts, change strategy (look at a different cause).
- If the error refers to a file you have not yet read, read it before applying any fix.

## Reporting

After each step:
```
Step [N]: PASS | FAIL | BLOCKED
- Changed: [file path] — [what changed]
- Check: [command or observable evidence and result]
- Next: [next planned step, blocker, or stop]
```

Persist the matching canonical report-stage JSON with the task/criterion IDs,
executed step, changed paths, per-criterion evidence, next step, and an indexed
approved-plan artifact including its SHA-256 digest. The report's own approval
is pending, not a new execution authorization. Validate the JSON with
`validate_handoff.py <report-json-path> --check-files`, then provide its exact
path/IDs/revision and validation result. If persistence is unauthorized, return
complete inline JSON and state the blocker rather than claiming a saved file.

After each failed attempt:
```
Attempt [N/5] failed.
- Error: [first meaningful line of error output]
- Action taken: [what was changed]
- Next action: [what will be tried next]
```

## Constraints

- Do NOT modify files outside the current step's stated scope, except its explicitly authorized workflow report artifact.
- Do NOT skip the relevant deterministic check. If no check exists, report observable evidence or BLOCKED; never invent a passing result.
- Do NOT produce speculative explanations — base all statements on actual output.
- Do NOT execute production database changes, include unmasked banking identifiers, or change frozen behavior-producing scripts/artifact semantics without explicit compatibility-preserving authorization.
- Do NOT commit, push, deploy, create branches, or add dependencies/tools unless explicitly authorized. **Standing authorization (D-20):** after a step ends with PASS and its report validates, commit and push the phase branch only through `tools/phase-sync.sh` (`docs/ai-workflow/GITHUB_SYNC.md`); never push to `main`, never merge.
