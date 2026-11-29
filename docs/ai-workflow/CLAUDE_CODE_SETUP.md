# Configurazione guidata di Claude Code per git e GitHub

Per il proprietario del progetto. Valori verificati il 2026-11-29 con `git remote -v`, `gh auth status` e `gh repo view`. Un agente non può allargarsi i permessi da solo (la protezione di Claude Code lo blocca, ed è corretto): questi passi li esegui tu. Dentro Claude Code puoi lanciare ogni comando scrivendo `! <comando>` nel prompt.

## Valori del progetto

| Parametro | Valore |
| --- | --- |
| Repo locale | `/home/semola/Documents/workspace/merlin_musique` |
| Remote `origin` | `https://github.com/arena-matteo/merlin-musique` (privato) |
| Account GitHub / `gh` | `arena-matteo`, autenticato (keyring); scope `repo`, `workflow` |
| Branch di default | `main`: lo modifichi solo tu tramite merge delle PR |
| Branch degli agenti | `phase/<task>` (fasi), `fix/<tema>` (correzioni), `docs/<tema>` (preparazione) |
| Protezione di `main` | Non disponibile su GitHub (repo privato, piano free). La garantiscono le regole `deny` qui sotto e le regole di lavoro (GITHUB_SYNC.md) |

## Passo 1: permessi del progetto (`.claude/settings.local.json`)

Il file è **locale**: git lo ignora di default e vale solo sul tuo PC. Se preferisci che le regole valgano per chiunque cloni il repo, usa lo stesso contenuto in `.claude/settings.json` e fai il commit.

```json
{
  "permissions": {
    "allow": [
      "Bash(tools/phase-sync.sh *)",
      "Bash(bash tools/phase-sync.sh *)",
      "Bash(npm run phase:checks)",
      "Bash(git push -u origin phase/*)",
      "Bash(git push -u origin fix/*)",
      "Bash(git push -u origin docs/*)",
      "Bash(gh pr create *)",
      "Bash(gh pr view *)",
      "Bash(gh pr comment *)",
      "Bash(gh pr ready *)",
      "Bash(gh pr checks *)",
      "Bash(gh pr list *)",
      "Bash(gh run view *)",
      "Bash(gh run list *)"
    ],
    "deny": [
      "Bash(git push origin main*)",
      "Bash(git push -u origin main*)",
      "Bash(git push origin HEAD:main*)",
      "Bash(git push origin +*)",
      "Bash(git push --force*)",
      "Bash(git push -f *)",
      "Bash(git push * --force*)",
      "Bash(git push * -f *)",
      "Bash(gh pr merge *)",
      "Bash(gh repo delete *)"
    ]
  }
}
```

Cosa fanno:
- **allow**: lo script di sync (D-20), i check, il push dei soli branch di lavoro e i comandi per aprire o commentare le PR in bozza non chiedono più conferma.
- **deny**: push su `main`, force-push, merge delle PR e cancellazione del repo restano vietati anche se un agente ci provasse. Le regole `deny` vincono sempre sulle `allow`.

## Passo 2: contesto di auto mode (`~/.claude/settings.json`, utente)

Nel tuo `~/.claude/settings.json`, la sezione `autoMode.environment` descrive ancora il repo come "no remotes configured". Vanno aggiornate cinque righe; le altre restano uguali:

| Chiave | Nuovo valore |
| --- | --- |
| `**Repository visibility**` | github.com/arena-matteo/merlin-musique is PRIVATE (checked with `gh repo view` on 2026-11-29) |
| `**Default / protected branches**` | `main` is the default branch and is protected by convention only (GitHub branch protection is not available for private repos on the free plan): agents never push to `main`, never force-push and never merge pull requests; work goes on `phase/*`, `fix/*` or `docs/*` branches and the owner merges |
| `**CI/CD deploy targets**` | GitHub Actions in github.com/arena-matteo/merlin-musique only (CI checks and release builds as workflow artifacts); no deployments |
| `**Source control**` | the trusted repo is the local working directory /home/semola/Documents/workspace/merlin_musique with remote `origin` = https://github.com/arena-matteo/merlin-musique (GitHub account arena-matteo, gh CLI authenticated); pushing feature branches and opening/commenting draft pull requests there is expected work |
| `**Trusted repo**` | /home/semola/Documents/workspace/merlin_musique and its remote github.com/arena-matteo/merlin-musique (private) |

Durante la sessione l'agente prepara una copia già compilata di entrambi i file nello scratchpad e ti dà i comandi `!` per copiarli, con un backup dell'originale.

## Passo 3: verifica

1. Riavvia Claude Code nella cartella del progetto (le impostazioni si leggono all'avvio).
2. Scrivi `/permissions`: devono comparire le regole `allow` e `deny` del passo 1.
3. Prova a secco: `! npm run phase:checks`. Esegue tutti i check senza commit né push.
4. Al primo step della Fase 3 lo script fa commit, push e apre la PR in bozza senza chiederti conferma. Un push su `main` verrebbe invece rifiutato.
