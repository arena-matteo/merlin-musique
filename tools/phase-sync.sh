#!/usr/bin/env bash
# Per-step / per-phase GitHub sync (D-20, docs/ai-workflow/GITHUB_SYNC.md).
#
# Runs every local check that CI runs. Only if all of them pass it commits the working tree,
# pushes the current branch and opens (draft) or updates the pull request of the phase.
# It never pushes to main/master and never merges: the owner merges.
#
# Usage:
#   tools/phase-sync.sh --task <task-slug> --step <step-id> --message-file <file> [--final] [--no-rust] [--dry-run]
#   tools/phase-sync.sh --checks-only            # run the checks, change nothing
#
#   --task          WORKFLOW_HANDOFFS/<task-slug> (e.g. p3-training-packaging)
#   --step          plan step id (e.g. S1) or "fix" for out-of-plan fixes
#   --message-file  commit message (first line = subject); a trailer with task/step/checks is appended
#   --final         last step of the phase: mark the pull request ready for review
#   --no-rust       skip cargo checks (docs/content-only steps); recorded in the commit trailer
#   --dry-run       run checks and show what would be committed/pushed, change nothing
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

TASK="" STEP="" MSG_FILE="" FINAL=0 RUST=1 DRY=0 CHECKS_ONLY=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --task) TASK="$2"; shift 2 ;;
    --step) STEP="$2"; shift 2 ;;
    --message-file) MSG_FILE="$2"; shift 2 ;;
    --final) FINAL=1; shift ;;
    --no-rust) RUST=0; shift ;;
    --dry-run) DRY=1; shift ;;
    --checks-only) CHECKS_ONLY=1; shift ;;
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
    *) echo "phase-sync: unknown argument $1" >&2; exit 2 ;;
  esac
done

fail() { echo "phase-sync: BLOCKED — $*" >&2; exit 2; }

if [[ $CHECKS_ONLY -eq 0 ]]; then
  [[ -n "$TASK" && -n "$STEP" && -n "$MSG_FILE" ]] || fail "--task, --step and --message-file are required"
  [[ -f "$MSG_FILE" ]] || fail "message file $MSG_FILE not found"
  [[ -d "WORKFLOW_HANDOFFS/$TASK" ]] || fail "unknown task WORKFLOW_HANDOFFS/$TASK"
  BRANCH="$(git rev-parse --abbrev-ref HEAD)"
  [[ "$BRANCH" != "main" && "$BRANCH" != "master" && "$BRANCH" != "HEAD" ]] || fail "refusing to sync from '$BRANCH'; work on a phase branch"
  command -v gh >/dev/null || fail "GitHub CLI (gh) not installed"
  gh auth status >/dev/null 2>&1 || fail "gh is not authenticated (run: gh auth login)"
fi

# ---------------------------------------------------------------- python for the handoff validator
PY=python3
if ! "$PY" -c 'import jsonschema' 2>/dev/null; then
  if [[ ! -x .venv/bin/python ]]; then
    echo "phase-sync: creating .venv for jsonschema (requirements-dev.txt)"
    python3 -m venv .venv
    .venv/bin/pip install -q -r requirements-dev.txt
  fi
  PY=.venv/bin/python
fi

# ---------------------------------------------------------------- checks (same as CI)
LOG_DIR="$(mktemp -d)"
declare -a NAMES=() RESULTS=()
run() { # name, command...
  local name="$1"; shift
  local log="$LOG_DIR/${name//[^a-z0-9]/_}.log"
  printf '  %-22s ' "$name"
  if "$@" >"$log" 2>&1; then echo PASS; RESULTS+=("PASS"); else echo FAIL; RESULTS+=("FAIL"); tail -30 "$log" | sed 's/^/      /'; fi
  NAMES+=("$name")
}
echo "phase-sync: running checks"
run "content"      npm run -s validate:content
run "handoffs"     "$PY" tools/validate_handoffs.py
run "svelte-check" npm run -s check
run "vitest"       npm test --silent
run "build"        npm run -s build
if [[ $RUST -eq 1 ]]; then
  run "cargo fmt"    cargo fmt --manifest-path src-tauri/Cargo.toml --check
  run "cargo clippy" cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
  run "cargo test"   cargo test --manifest-path src-tauri/Cargo.toml
fi

SUMMARY=""
ALL_PASS=1
for i in "${!NAMES[@]}"; do
  SUMMARY+="${NAMES[$i]}: ${RESULTS[$i]}"$'\n'
  [[ "${RESULTS[$i]}" == PASS ]] || ALL_PASS=0
done
[[ $RUST -eq 1 ]] || SUMMARY+="cargo checks: SKIPPED (--no-rust)"$'\n'

if [[ $ALL_PASS -ne 1 ]]; then
  echo "phase-sync: FAIL — nothing committed or pushed. Logs: $LOG_DIR" >&2
  exit 1
fi
echo "phase-sync: all checks PASS"
[[ $CHECKS_ONLY -eq 1 ]] && exit 0

# ---------------------------------------------------------------- commit
MSG="$(cat "$MSG_FILE")"
FINAL_TAG=""; [[ $FINAL -eq 1 ]] && FINAL_TAG=" (final)"
TRAILER=$'\n\n'"Phase-Sync: task=$TASK step=$STEP$FINAL_TAG"$'\n'"Checks: $(echo "$SUMMARY" | paste -sd ';' - | sed 's/;$//')"
if [[ $DRY -eq 1 ]]; then
  echo "--- dry run: would commit on $BRANCH ---"; git status --short; echo "--- message ---"; echo "$MSG$TRAILER"; exit 0
fi
git add -A
if git diff --cached --quiet; then
  echo "phase-sync: nothing to commit, pushing existing commits"
else
  git commit -q -F - <<<"$MSG$TRAILER"
  echo "phase-sync: committed $(git rev-parse --short HEAD)"
fi

# ---------------------------------------------------------------- push + pull request
git push -q -u origin "$BRANCH"
echo "phase-sync: pushed $BRANCH"

BODY="Task \`$TASK\` — step \`$STEP\`"$'\n\n'"Local checks (tools/phase-sync.sh):"$'\n'"$(echo "$SUMMARY" | sed '/^$/d; s/^/- /')"
PR="$(gh pr view "$BRANCH" --json number,isDraft -q '.number' 2>/dev/null || true)"
if [[ -z "$PR" ]]; then
  TITLE="$(head -1 "$MSG_FILE")"
  gh pr create --base main --head "$BRANCH" --draft --title "[$TASK] $TITLE" \
    --body "$BODY"$'\n\n'"Plan: \`WORKFLOW_HANDOFFS/$TASK/\` (approved plan + step reports). Draft until the last step passes; the owner reviews and merges." >/dev/null
  PR="$(gh pr view "$BRANCH" --json number -q '.number')"
  echo "phase-sync: opened draft PR #$PR"
else
  gh pr comment "$PR" --body "$BODY" >/dev/null
  echo "phase-sync: updated PR #$PR"
fi
if [[ $FINAL -eq 1 ]]; then
  gh pr ready "$PR" >/dev/null 2>&1 || true
  echo "phase-sync: PR #$PR marked ready for review (owner merges)"
fi
gh pr view "$PR" --json url -q '.url'
