# Skill: Ask Questions

## Description
A structured clarification workflow for resolving ambiguities one question at a time without overwhelming the user or stalling the task.

## When to invoke this skill
- The user's request contains ambiguous requirements (the meaning changes depending on interpretation).
- A decision must be made that has significant impact on the solution (e.g., which pattern to use, which API to call, whether to overwrite existing functionality).
- The request refers to a file, class, or concept that does not exist in the workspace.
- Two or more valid interpretations exist and the wrong choice would require rework.

## When NOT to invoke this skill
- The request is clear and a single valid interpretation exists.
- The ambiguity is minor and a safe, reversible default exists (state the default in the response instead).
- You have already asked a question and are waiting for the answer — do not stack more questions.

## Procedure

### Step 1 — Identify all ambiguities
List internally all unclear points. Do not show this list to the user yet.

### Step 2 — Prioritize
Select the single most blocking ambiguity. Resolving it may automatically resolve other ambiguities downstream.

### Step 3 — Ask one question
Format the question as:

```
Before I proceed, I need to clarify one point:

**[Precise question]**

[Optional: provide 2-3 concrete options if the answer space is bounded]
- Option A: [description and implication]
- Option B: [description and implication]
```

### Step 4 — Wait
Do NOT proceed with implementation or planning until an answer is received.

### Step 5 — Re-evaluate
After receiving the answer, re-check the remaining ambiguity list. If another question is needed, repeat from Step 2. If all ambiguities are resolved, proceed.

## Rules
- One question per turn. Never ask a bulleted list of questions.
- Questions must be specific and actionable — not "what do you want?" but "should the endpoint accept query parameters or path variables for the user ID?"
- If the user provides a partial answer, do not assume the rest. Ask the remaining question.
- State explicitly when all ambiguities are resolved: "I have all the information I need. Proceeding."
