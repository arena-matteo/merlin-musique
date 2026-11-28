from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

try:
    from jsonschema import Draft202012Validator, FormatChecker
except ModuleNotFoundError:
    print("BLOCKED: jsonschema >=4.23.0 is required for handoff validation.", file=sys.stderr)
    raise SystemExit(2)


def load_json(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8-sig"))


def validate_handoff(document: dict, schema: dict) -> list[str]:
    validator = Draft202012Validator(schema, format_checker=FormatChecker())
    errors = [
        f"{'.'.join(map(str, error.absolute_path)) or '$'}: {error.message}"
        for error in validator.iter_errors(document)
    ]
    if errors:
        return errors

    def indexed(items: list[dict], name: str) -> set[str]:
        identifiers = [item["id"] for item in items]
        if len(identifiers) != len(set(identifiers)):
            errors.append(f"{name}: duplicate IDs")
        return set(identifiers)

    artifact_ids = indexed(document["artifacts"], "artifacts")
    criterion_ids = indexed(document["acceptance_criteria"], "acceptance_criteria")
    indexed(document["context"]["facts"], "context.facts")
    for fact in document["context"]["facts"]:
        if fact["source_ref"] not in artifact_ids:
            errors.append(f"{fact['id']}: unknown artifact {fact['source_ref']}")
    approval = document["approval"]
    if approval["status"] == "approved":
        if document["stage"] != "plan":
            errors.append("Only a plan can carry execution approval")
        if approval["evidence"]["approved_revision"] != document["revision"]:
            errors.append("Approval does not refer to the current plan revision")

    if document["stage"] == "plan":
        steps = document["payload"]["steps"]
        decision_record = document["payload"]["decision_record"]
        if decision_record is not None and decision_record not in artifact_ids:
            errors.append("Plan references an unknown decision-record artifact")
        indexed(steps, "payload.steps")
        seen = set()
        covered = set()
        for step in steps:
            if not set(step["depends_on"]) <= seen:
                errors.append(f"{step['id']}: dependencies must reference earlier steps")
            if not set(step["acceptance_refs"]) <= criterion_ids:
                errors.append(f"{step['id']}: unknown acceptance criterion")
            covered.update(step["acceptance_refs"])
            for target in step["paths"]:
                if not in_scope(target, document["scope"]["allowed_paths"]):
                    errors.append(f"{step['id']}: path outside allowed scope: {target}")
            seen.add(step["id"])
        if covered != criterion_ids:
            errors.append("Plan steps must cover every acceptance criterion")

    if document["stage"] == "report":
        payload = document["payload"]
        if payload["plan_ref"] not in artifact_ids:
            errors.append("Report references an unknown plan artifact")
        else:
            plan_artifact = next(
                artifact for artifact in document["artifacts"]
                if artifact["id"] == payload["plan_ref"]
            )
            if "sha256" not in plan_artifact:
                errors.append("Report requires the approved plan artifact digest")
        for target in payload["changed_paths"]:
            if not in_scope(target, document["scope"]["allowed_paths"]):
                errors.append(f"Report path outside allowed scope: {target}")
        result_refs = [result["criterion_ref"] for result in payload["results"]]
        if len(result_refs) != len(set(result_refs)):
            errors.append("Report has duplicate criterion results")
        for result in payload["results"]:
            if result["criterion_ref"] not in criterion_ids:
                errors.append("Report references an unknown acceptance criterion")
        if payload["status"] == "PASS" and any(
            result["status"] != "PASS" for result in payload["results"]
        ):
            errors.append("PASS report contains a non-PASS result")
        if payload["status"] != "PASS" and payload["next_step"] is not None:
            errors.append("Failed or blocked reports cannot advance to another step")
    return errors


def in_scope(target: str, allowed_paths: list[str]) -> bool:
    return any(
        target == allowed.rstrip("/") or target.startswith(allowed.rstrip("/") + "/")
        for allowed in allowed_paths
    )


def workspace_path(root: Path, relative: str) -> Path:
    resolved = (root / relative).resolve()
    if not resolved.is_relative_to(root.resolve()):
        raise ValueError(f"Path escapes workspace: {relative}")
    return resolved


def check_files(document: dict, root: Path, schema: dict) -> list[str]:
    errors = []
    for artifact in document["artifacts"]:
        path = workspace_path(root, artifact["path"])
        if not path.is_file():
            errors.append(f"Missing artifact: {artifact['path']}")
        elif "sha256" in artifact:
            if hashlib.sha256(path.read_bytes()).hexdigest() != artifact["sha256"]:
                errors.append(f"Stale artifact: {artifact['path']}")
    predecessor = document["predecessor"]
    if predecessor is not None:
        path = workspace_path(root, predecessor["path"])
        previous = load_json(path)
        previous_errors = validate_handoff(previous, schema)
        if previous_errors:
            return errors + [f"predecessor: {error}" for error in previous_errors]
        if "sha256" in predecessor:
            if hashlib.sha256(path.read_bytes()).hexdigest() != predecessor["sha256"]:
                errors.append("Predecessor digest mismatch")
        if previous.get("handoff_id") != predecessor["handoff_id"]:
            errors.append("Predecessor ID mismatch")
        if previous.get("revision") != predecessor["revision"]:
            errors.append("Predecessor revision mismatch")
        if previous.get("task_id") != document["task_id"]:
            errors.append("Predecessor belongs to another task")
        if previous.get("consumer") != document["producer"]:
            errors.append("Predecessor recipient does not match current producer")
    if document["stage"] == "report":
        payload = document["payload"]
        plan_artifact = next(
            artifact for artifact in document["artifacts"]
            if artifact["id"] == payload["plan_ref"]
        )
        plan_path = workspace_path(root, plan_artifact["path"])
        plan = load_json(plan_path)
        plan_errors = validate_handoff(plan, schema)
        if plan_errors:
            return errors + [f"plan: {error}" for error in plan_errors]
        if plan["stage"] != "plan" or plan["task_id"] != document["task_id"]:
            return errors + ["Report must reference a plan for the same task"]
        if payload["status"] != "BLOCKED" and plan["approval"]["status"] != "approved":
            errors.append("Execution report requires an approved plan")
        if document["scope"] != plan["scope"]:
            errors.append("Report scope differs from the approved plan")
        if document["acceptance_criteria"] != plan["acceptance_criteria"]:
            errors.append("Report acceptance criteria differ from the approved plan")
        steps = {step["id"]: step for step in plan["payload"]["steps"]}
        step = steps.get(payload["step_id"])
        if step is None:
            return errors + ["Report references an unknown plan step"]
        if {result["criterion_ref"] for result in payload["results"]} != set(step["acceptance_refs"]):
            errors.append("Report results must cover exactly the executed step's criteria")
        for target in payload["changed_paths"]:
            if not in_scope(target, step["paths"]):
                errors.append(f"Report changed a path outside the executed step: {target}")
        next_step = payload["next_step"]
        if next_step is not None:
            order = list(steps)
            if next_step not in steps or order.index(next_step) <= order.index(payload["step_id"]):
                errors.append("Report next_step must reference a later plan step")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser(description="Validate an agent handoff; never executes its commands.")
    parser.add_argument("handoff", type=Path)
    parser.add_argument("--root", type=Path, default=Path.cwd())
    parser.add_argument("--check-files", action="store_true")
    parser.add_argument("--require-approved-plan", action="store_true")
    args = parser.parse_args()
    try:
        schema = load_json(Path(__file__).with_name("handoff.schema.json"))
        document = load_json(args.handoff)
        errors = validate_handoff(document, schema)
        if not errors and args.check_files:
            errors.extend(check_files(document, args.root, schema))
        if not errors and args.require_approved_plan:
            if document["stage"] != "plan" or document["approval"]["status"] != "approved":
                errors.append("Execution requires an explicitly approved plan")
            if document["context"]["blocking_unknowns"]:
                errors.append("Execution is blocked by unresolved questions")
        if errors:
            print("FAIL\n" + "\n".join(errors))
            return 1
    except (OSError, ValueError, TypeError) as error:
        print(f"BLOCKED: {error}", file=sys.stderr)
        return 2
    print("PASS: structure and references valid; human approval authenticity must be checked separately.")
    print(f"task_id={document['task_id']} handoff_id={document['handoff_id']} revision={document['revision']}")
    print(f"sha256={hashlib.sha256(args.handoff.read_bytes()).hexdigest()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())