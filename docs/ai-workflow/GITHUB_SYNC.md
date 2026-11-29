# GitHub sync after tests (D-20)

Owner decision 2026-11-29: after each phase step passes its tests, the remote repository is updated, so CI runs on every completed step and the owner can follow the phase on GitHub.

## Rule
1. Every phase has a branch: `phase/<task-slug>` (e.g. `phase/p3-training-packaging`). Out-of-plan fixes use `fix/<topic>`. **Never `main`.**
2. When a plan step ends with **PASS** (its own checks plus the report JSON validated), the Executor runs:
   ```bash
   tools/phase-sync.sh --task <task-slug> --step <step-id> --message-file <msg.txt>        # intermediate step
   tools/phase-sync.sh --task <task-slug> --step <step-id> --message-file <msg.txt> --final  # last step
   ```
   `npm run phase:checks` runs the same checks without committing.
3. The script runs every CI check locally: content, handoffs, svelte-check, vitest, build, cargo fmt, clippy `-D warnings` and cargo test. Only if **all** pass does it commit the whole working tree, with a `Phase-Sync:` / `Checks:` trailer, and push the branch. It then opens a **draft** pull request against `main` on the first step, or adds a comment with the step's check results on later steps. With `--final` it marks the pull request ready for review.
4. If any check fails, nothing is committed or pushed (exit 1); the step is FAIL and is repaired as usual (execute-task instructions). Missing `gh`/auth or a run from `main` is BLOCKED (exit 2).
5. The **owner reviews and merges**. Agents never merge, force-push or push to `main`. A phase is closed when its pull request is merged and the HANDOFF.md says so.
6. `--no-rust` is allowed only for steps that touch no Rust or frontend code (docs/content only); the skip is written into the commit trailer.

## Commit message
The first line is the subject, and it becomes the pull request title on the first step. Put the step summary in the body. End it with the attribution line required by the session (e.g. `Co-Authored-By: …`).

## Permissions (to be added by the owner)
An agent cannot loosen its own permissions; the Claude Code guard correctly blocks this. To let the sync run without a prompt each time, the owner adds this block to `.claude/settings.json` (project) or `.claude/settings.local.json` (local only):

```json
{
  "permissions": {
    "allow": [
      "Bash(bash tools/phase-sync.sh *)",
      "Bash(npm run phase:checks)",
      "Bash(git push -u origin phase/*)",
      "Bash(git push -u origin fix/*)",
      "Bash(gh pr create *)", "Bash(gh pr view *)", "Bash(gh pr comment *)", "Bash(gh pr ready *)", "Bash(gh pr checks *)"
    ],
    "deny": [
      "Bash(git push origin main*)", "Bash(git push -u origin main*)",
      "Bash(git push --force*)", "Bash(git push -f *)", "Bash(gh pr merge *)"
    ]
  }
}
```
Without these rules the script still works; Claude Code just asks for confirmation each time.
