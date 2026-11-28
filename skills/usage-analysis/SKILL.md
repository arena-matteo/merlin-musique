---
name: usage-analysis
description: Analyze AI workflow waste from observable evidence and test one improvement at a time. Use when optimizing model, context, tool, or agent usage or when the same correction/retry recurs.
---

# Usage Analysis

## Observe

After a task or representative run, inspect only available evidence:

- retries and their causes;
- relevant versus missing, irrelevant, or repeated context;
- tool calls and output that did not contribute to the result;
- failed assumptions and avoidable mistakes;
- time to a useful result, only when recorded.

Use a reliable usage meter, logs, user-provided records, or a conservative labeled estimate. Never invent token counts, credit usage, timing, or a cause not supported by evidence. Do not collect customer or banking data merely to measure assistant efficiency.

## Hypothesize and Test

1. State one falsifiable hypothesis that connects an observed waste pattern to a proposed change.
2. Define a baseline signal and a success condition that preserves correctness, coverage, and relevant evidence.
3. Change one variable at a time where practical: model category, context selection, tool output, instruction, skill, guardrail, or stop condition.
4. Compare the next representative run with the baseline. Keep the change only if retries, output, or effort improve without quality loss.
5. If evidence is missing or results are mixed, report BLOCKED or inconclusive; do not standardize a guess.

## Reduce Context and Tool Noise

- Filter large files/logs before sending them to a model; provide the relevant excerpt and enough surrounding context to interpret it.
- Prefer a narrow command and concise summary, but preserve errors and output needed to diagnose the failure.
- Use the fewest tools with the minimum permissions needed. External or side-effecting tools need explicit authorization and their effects must be checked.
- Use short task-focused sessions. Prefer a fresh chat for a new task; use `/compact` only where supported and appropriate.

## Standardize Confirmed Lessons

Choose the narrowest durable home:

- scoped instruction for a recurring rule;
- skill for a repeatable procedure with clear inputs and outputs;
- deterministic test or validation gate for a known failure class;
- model-selection rule for a stable task/capability fit;
- explicit stop condition where continued work no longer adds value.

Do not add telemetry, external utilities, dependencies, or persistent instructions as a side effect of a narrow task. Verify the proposed default on a later representative task before claiming it helped.

## Done When

The observation and evidence are named, the hypothesis is falsifiable, one bounded change and a comparison check are defined, quality safeguards remain intact, and missing evidence is marked BLOCKED rather than guessed.
