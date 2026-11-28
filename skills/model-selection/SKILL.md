---
name: model-selection
description: Select a suitable GitHub Copilot model category for the task, balancing capability, latency, and total cost. Use during Promptizer intake and Prompter drafting; model selection remains with the user.
---

# Task-Aware Model Selection

## Purpose

Recommend a model category from the task evidence. Optimize for total task cost and quality, including retries and tool use, rather than choosing the cheapest model by name. This skill advises; it cannot change the model selected in Copilot Chat.

## Decision Procedure

1. Classify the task as one or more of: small/repetitive, general coding or analysis, complex reasoning/debugging, long-horizon agentic work, or visual/multimodal analysis.
2. Start with **Auto** when the task is ordinary or the best model is uncertain. Auto selects based on task complexity and current availability, but the user remains responsible for selecting the model in the UI.
3. Recommend a **Lightweight** model for small, clear, repetitive edits or short explanations; a **Versatile** model for routine coding, writing, and analysis; a **Powerful** model for ambiguous root-cause analysis, architecture, or difficult multi-step reasoning. Reserve long-context tiers for tasks that demonstrably need them, not as a substitute for relevant context.
4. For screenshots, diagrams, or other visual inputs, confirm that the chosen model supports image input in the current Copilot experience. If unavailable, request an accessible textual description or an approved visual tool; do not claim to have inspected an image the model cannot read.
5. Recommend a category and brief rationale, not a forced model switch. State when the needed category/model is unavailable and offer the closest available category or Auto.

## Examples

| Task | Starting choice | Why |
| --- | --- | --- |
| Correct a typo, reformat a small document, or make a fully specified repetitive edit | Lightweight or Auto | Low ambiguity and small reasoning burden. |
| Routine implementation or a focused maintenance analysis | Versatile or Auto | Balanced quality, speed, and agentic capability. |
| Trace an ambiguous incident across code, logs, and domain evidence; assess an architectural change | Powerful, with Planner review | The task depends on multi-step reasoning and evidence integration. |
| Analyze a supplied screenshot or diagram | A currently available multimodal model or Auto after confirming support | Visual input must be supported in the active Chat surface. |

## Cost and Availability

- Model names, capabilities, availability, plan eligibility, and rates change. Check the current picker and official documentation when an exact model or cost matters; do not treat examples below as guaranteed availability.
- GitHub documents token pricing for input, output, cached input, and in some cases cache writes. Allowances and overage billing differ by plan; organization/enterprise allowances may be pooled. Avoid quoting a cost unless the model, token usage, rates, and plan are known.
- One AI credit is USD 0.01 in the current pricing documentation. Prices are per million tokens; verify current rates before a cost estimate.
- Code completions/next-edit suggestions and Copilot code review have different billing behavior from ordinary chat. Code review chooses its model automatically, so do not claim to know its exact model or per-review token cost.
- Compare the total work: a capable first response can be cheaper than repeated retries. Do not equate a lower per-token rate with a lower total task cost.

Examples observed from GitHub documentation on 2026-10-15 (verify before use): Lightweight: GPT-6 Luna, Claude Haiku 5.5, Gemini 3.8 Flash; Versatile: GPT-5.6 Terra, Claude Sonnet 5.5; Powerful: GPT-5.6 Sol, Claude Opus 5.5, Gemini 4 Argon. Visual support listed examples including GPT-5 mini and Claude Sonnet 4.6. This is a dated snapshot, not a compatibility guarantee.

## Official References

- [GitHub Copilot AI model comparison](https://docs.github.com/en/copilot/reference/ai-models/model-comparison)
- [GitHub Copilot models and pricing](https://docs.github.com/en/copilot/reference/copilot-billing/models-and-pricing)

## Done When

The task category, recommended model category or Auto, and short rationale are stated; current availability is not assumed; no exact usage or price is invented; and the user retains control of the model picker.
