# Merlin Musique

App desktop portatile per imparare la musica *groove-based*: funk minimale, soul, R&B e pop.
Moduli: **Ritmo**, **Orecchio**, **Accordatore** (chitarra/basso), **Metronomo / groove machine**.
Interfaccia in italiano (predefinita) e inglese. Offline, senza account, senza telemetria.

> **Lavori in corso (work in progress).** L'app è in sviluppo: funzioni, contenuti e formati dei dati possono cambiare, e non c'è ancora una versione da scaricare.
>
> **Stato:** Fasi 1 e 2 (ricerca, shell, motore audio, metronomo, accordatore) concluse e unite in `main`; vedi [`docs/PHASE2_NOTES.md`](docs/PHASE2_NOTES.md). Fase 3 (training ritmo e orecchio, packaging) in corso sul branch `phase/p3-training-packaging`.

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

## Avviare l'app (sviluppo)

Requisiti: Node ≥ 20, Rust stable ≥ 1.88, e le dipendenze di sistema di Tauri 2.

| Sistema | Dipendenze |
| --- | --- |
| Fedora | `sudo dnf install webkit2gtk4.1-devel gtk3-devel libsoup3-devel librsvg2-devel openssl-devel alsa-lib-devel` |
| Debian/Ubuntu | `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev libssl-dev libasound2-dev` |
| macOS | Xcode Command Line Tools (`xcode-select --install`) |
| Windows | Microsoft C++ Build Tools + WebView2 (già presente su Windows 11) |

```bash
npm ci
npm run tauri dev          # app con ricarica automatica dell'interfaccia
npx tauri build --no-bundle  # binario release in src-tauri/target/release/
```

I dati (impostazioni, preset, log) finiscono in `merlin-data/` accanto all'eseguibile; se la cartella non è scrivibile, nella cartella dati utente del sistema operativo. In sviluppo: `src-tauri/target/debug/merlin-data/`.

### Log delle attività (diagnostica)

L'app registra ogni azione dell'utente ed evento di sistema in `merlin-data/logs/activity-AAAA-MM-GG.jsonl` (una riga JSON per evento; crash in `crash-*.txt`). I log restano sul computer: niente viene inviato. Da **Impostazioni → Diagnostica** si apre la cartella o si esporta uno zip da allegare a una segnalazione. Formato ed eventi: `docs/SPEC.md` §9.

## Test

```bash
npm run check                                     # svelte-check (TypeScript + a11y)
npm test                                          # vitest: UI, i18n, contrasto WCAG, teoria, modelli metronomo/accordatore
cargo test --manifest-path src-tauri/Cargo.toml   # Rust: storage, logging, sequencer, motore audio, pitch detection
# prove su hardware reale (servono casse e microfono):
cargo test --manifest-path src-tauri/Cargo.toml --release -- --ignored live_output live_input live_loopback
cargo test --manifest-path src-tauri/Cargo.toml --release -- --ignored live_drift --nocapture   # 10 minuti
```

## Verifiche dei contenuti

Requisiti: Node ≥ 20, Python ≥ 3.11.

```bash
npm ci
npm run validate:content                 # schema + integrità + fonti + termini vietati + vincoli stilistici
pip install -r requirements-dev.txt
python tools/validate_handoffs.py        # handoff del workflow AI
```

La CI esegue queste verifiche (`content.yml`) e build/test di frontend e Rust su Linux, Windows e macOS (`ci.yml`) su ogni push/PR.

## Repository

Il repository è pubblico dal 2026-12-16: <https://github.com/arena-matteo/merlin-musique>. `main` si modifica solo tramite pull request con i controlli della CI verdi.

## Linee guida non negoziabili

- Solo contenuti originali: nessuna trascrizione, campione o riproduzione di brani protetti; nessun nome o marchio di band nell'app o in `content/`.
- Niente repertorio o convenzioni di musica classica: ogni concetto passa da un groove.
- Ogni affermazione teorica cita una fonte registrata in `docs/SOURCES.md`.

## Licenza

Non ancora definita (vedi `docs/OPEN_DECISIONS.md`, D-02). Fino ad allora: tutti i diritti riservati. Il codice si può leggere, ma non è concesso riusarlo o ridistribuirlo.
