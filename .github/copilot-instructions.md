# Merlin Musique — Project Context

Keep this file short. It defines durable architecture and non-negotiable boundaries; role procedures live in `instructions/` and `skills/`.

## Product

Portable desktop music-education app for groove-based music (minimalist funk, soul, R&B, pop). Modules: rhythm training, ear training, guitar/bass tuner, metronome/groove machine. UI in Italian (default) and English. Offline, no accounts, no telemetry.

## Architecture (see `docs/ARCHITECTURE.md`)

- Tauri 2 shell; Svelte 5 + TypeScript UI in `src/`; Rust core in `src-tauri/`.
- **All audio I/O and scheduling runs in Rust** (cpal). The webview never produces timing-critical audio and never uses `getUserMedia`.
- Pedagogical content is data: versioned, schema-validated JSON in `content/` (IT + EN), decoupled from code. Code reads content; content never contains code.
- Persistence: portable data folder next to the executable, fallback to the OS user-data directory.

## AI Workflow

- Core roles: Promptizer -> Prompter -> Planner -> Executor (`.github/agents/`). MCP Agent optional and user-mediated.
- No agent invokes another agent/session automatically. Handoffs are self-contained JSON envelopes (`skills/agent-workflow/handoff.schema.json`) persisted under `WORKFLOW_HANDOFFS/<task-slug>/`.
- Human approval belongs to an exact plan revision, never to an AI assertion.

## Repository Conventions

- Agents: `.github/agents/*.agent.md`. Scoped instructions: `instructions/*.instructions.md`. Skills: `skills/*/SKILL.md`.
- Docs: `docs/SPEC.md`, `docs/STYLE_GUIDE.md`, `docs/ARCHITECTURE.md`, `docs/SOURCES.md`, `docs/OPEN_DECISIONS.md`, research notes in `docs/research/`.
- Content: `content/schema/` (JSON Schema 2020-12), `content/modules/<module>/`, `content/generators/`, `content/feedback/`.
- Branches: `main` protected; work on `phase/<task-slug>`, `feat/*`, `fix/*`, `docs/*`, `content/*`. Conventional Commits. After each PASS step: `tools/phase-sync.sh` (D-20, `docs/ai-workflow/GITHUB_SYNC.md`).

## Musical and Legal Boundaries (non-negotiable)

- Frame every concept through funk/soul/R&B/pop grooves. No classical repertoire, examples or art-music conventions.
- Original content only: never transcribe, sample or reproduce copyrighted songs, riffs, audio or artwork. Study stylistic traits only.
- The reference band's name and branding never appear inside the app or in `content/` (the validator enforces this).
- Every theory claim in content cites a source ID logged in `docs/SOURCES.md`.

## Verification

- Content: `npm run validate:content` (schema + referential integrity + banned terms + source IDs).
- Handoffs: `npm run validate:handoffs`.
- Mark each criterion PASS, FAIL or BLOCKED with evidence; never report an unverified result as complete.
