#!/usr/bin/env python3
"""Validate every handoff JSON under WORKFLOW_HANDOFFS/ with the template validator (--check-files)."""
import subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
validator = ROOT / "skills" / "agent-workflow" / "validate_handoff.py"
files = sorted((ROOT / "WORKFLOW_HANDOFFS").glob("*/*.json"))
failed = 0
for f in files:
    r = subprocess.run([sys.executable, str(validator), str(f), "--check-files", "--root", str(ROOT)], capture_output=True, text=True)
    status = r.stdout.splitlines()[0] if r.stdout else r.stderr.strip()
    print(f"{f.relative_to(ROOT)}: {status}")
    if r.returncode != 0:
        failed += 1
        print(r.stdout + r.stderr)
print(f"{len(files) - failed}/{len(files)} handoffs valid")
sys.exit(1 if failed else 0)
