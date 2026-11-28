# Merlin Musique

App desktop portatile per imparare la musica *groove-based*: funk minimale, soul, R&B e pop.
Moduli: **Ritmo**, **Orecchio**, **Accordatore** (chitarra/basso), **Metronomo / groove machine**.
Interfaccia in italiano (predefinita) e inglese. Offline, senza account, senza telemetria.

> **Stato:** Fase 1 completata (knowledge base, specifiche, contenuti). **In attesa di approvazione** prima dell'implementazione (Fase 2).

## Fasi

| Fase | Contenuto | Handoff |
| --- | --- | --- |
| 1 | Ricerca, SPEC, STYLE_GUIDE, ARCHITECTURE, contenuti JSON validati | `WORKFLOW_HANDOFFS/p1-knowledge-base/` |
| 2 | Shell Tauri, design system, motore audio Rust, metronomo, accordatore | `WORKFLOW_HANDOFFS/p2-shell-audio-tools/` |
| 3 | Training ritmo/orecchio, progressi, pratica libera, packaging CI | `WORKFLOW_HANDOFFS/p3-training-packaging/` |

## Struttura

```text
.github/                agenti AI (agents/), CI (workflows/), copilot-instructions.md, template PR
instructions/ skills/   template di workflow AI adottato (Promptizer → Prompter → Planner → Executor)
WORKFLOW_HANDOFFS/      richieste originali + handoff JSON per ogni fase
docs/                   SPEC, STYLE_GUIDE, ARCHITECTURE, SOURCES, OPEN_DECISIONS, research/
content/                contenuti didattici versionati (schema, generatori, moduli, feedback)
tools/                  validatori (contenuti e handoff)
```

## Verifiche

Requisiti: Node ≥ 20, Python ≥ 3.11.

```bash
npm ci
npm run validate:content                 # schema + integrità + fonti + termini vietati + vincoli stilistici
pip install -r requirements-dev.txt
python tools/validate_handoffs.py        # handoff del workflow AI
```

La CI (`.github/workflows/content.yml`) esegue entrambe le verifiche su ogni push/PR.

## Pubblicazione su GitHub (repo privato)

```bash
git add -A
git commit -m "chore: phase 1 knowledge base, spec and content"
gh repo create merlin-musique --private --source=. --remote=origin --push
```

Consigliato dopo la creazione: proteggere `main` (PR obbligatoria + check `content / validate`).

## Linee guida non negoziabili

- Solo contenuti originali: nessuna trascrizione, campione o riproduzione di brani protetti; nessun nome o marchio di band nell'app o in `content/`.
- Niente repertorio o convenzioni di musica classica: ogni concetto passa da un groove.
- Ogni affermazione teorica cita una fonte registrata in `docs/SOURCES.md`.

## Licenza

Non ancora definita (vedi `docs/OPEN_DECISIONS.md`, D-02). Fino ad allora: tutti i diritti riservati.
