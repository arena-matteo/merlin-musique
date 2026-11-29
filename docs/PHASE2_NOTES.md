# Fase 2 — Note di consegna

Branch `phase-2-shell-audio` · piano approvato `WORKFLOW_HANDOFFS/p2-shell-audio-tools/plan.r1.approved.json` · report per passo `report.S1…S7.r1.json`.

## Criteri di accettazione

| ID | Criterio | Esito | Evidenza |
| --- | --- | --- | --- |
| AC1 | Accordatore entro ±1 cent su toni sintetici 30 Hz – 1 kHz | PASS | `cargo test dsp::pitch`: 549 toni (sinusoide, dente di sega, corda pizzicata con fondamentale debole), passi di 1/3 di semitono, rumore bianco a −30 dB. Errore peggiore **0,90 cent** (sinusoide pura a 30 Hz); toni con armonici ≤ 0,2 cent. Loopback acustico casse → microfono: tono di riferimento a 220 Hz letto come 220,0 Hz. |
| AC2 | Deriva del metronomo < 5 ms su 10 min a 120 BPM, UI sotto carico | PASS con riserva | Offline: onset letti nell'audio reso, deriva massima < 0,05 ms su 10 min (blocchi da 509 campioni); 44,1 kHz/117 BPM entro ½ campione. Dal vivo (10 min, 8 core al 100%): con buffer **512** nessun underrun → audio continuo, onset esatti rispetto al clock della scheda; con buffer **256** 1 underrun anche con priorità real-time (≈ 5 ms di slittamento udibile ciascuno). **Decisione D-17: predefinito 512.** |
| AC3 | L'app si avvia e i due strumenti funzionano offline sul sistema di sviluppo | PASS (Linux) | Build release avviata in un namespace senza rete (`unshare -rn`, `curl` fallisce): `app.start` + `ui.ready` nel log. Output, microfono e loopback provati dal vivo (vedi sotto). Interazioni di interfaccia: checklist manuale qui sotto. |
| AC4 | Impostazioni nella cartella portabile con fallback | PASS | `cargo test storage`: eseguibile, bundle `.app`, AppImage, cartella non scrivibile → cartella di sistema. Dal vivo: `merlin-data/` creato accanto al binario. |
| AC5 | Log delle attività (D-16) | PASS | `cargo test logging` (11 test) + `track.test.ts`; ogni controllo UI richiede un `logId`; eventi core per audio, accordatore, impostazioni, preset. |

Piattaforme: **testato** su Fedora (Linux x86_64, PipeWire). Windows e macOS: **solo compilati** dalla CI (`ci.yml`), non provati.

## Prove dal vivo (Fedora, dispositivo "Default Audio Device", 48 kHz)

| Prova | Risultato |
| --- | --- |
| `live_output_plays_metronome` | stream aperto a 48 kHz / 256 frame, latenza di uscita misurata 15,7 ms, 3 battiti in 1,1 s, stop riportato |
| `live_input_opens_and_reports_level` | microfono aperto, 33 eventi in 1,5 s, chiusura pulita |
| `live_loopback_reads_reference_tone` | 57 letture; dopo l'assestamento 220,0 Hz su un tono di 220 Hz |
| `live_drift_ten_minutes_under_load` (8 core saturi) | buffer 256 + build release in parallelo: 1201 battiti, 2 underrun · buffer 256 + priorità real-time: 1 underrun · buffer 512 + priorità real-time: **0 underrun**, PASS |
| Le tre prove precedenti dentro `unshare -rn` (nessuna rete) | tutte PASS |

Nota sulla misura: lo scostamento dei battiti rispetto all'orologio di sistema (6–12 ms nelle tre prove) **non** misura la deriva. La posizione del motore usata per stimare l'istante udibile si aggiorna una volta per callback (incertezza ±1 buffer) e il quarzo della scheda audio non coincide con l'orologio del computer. Ciò che si sente è scandito dal clock della scheda: senza underrun è esatto al campione.

## Test dell'owner (2026-11-28) e correzioni

Sessione di 17 minuti (`npm run tauri dev`): metronomo (metri fino a 11/8 con raggruppamenti, suddivisioni, swing, battute mute, solo 2 e 4, tap tempo, suoni), accordatore (6 corde in modalità per corda + cromatica), impostazioni (lingua, tema, nomi delle note, strumento, riduci animazioni, livello log). Nessun underrun, nessun crash. Problemi trovati nel log e corretti (branch `fix/p2-owner-test-1`):

1. **"Apri cartella" non funzionava** (`settings.open_folder_error`: *Not allowed to open path*): lo scope `$EXE/**` del plugin opener non copre la cartella portabile accanto all'eseguibile su Linux. Ora la cartella è aperta dal comando Rust `open_data_folder` (percorso risolto nel core, nessun percorso arbitrario dalla UI, permesso `opener:allow-open-path` rimosso); in caso di errore la UI mostra il messaggio con il percorso.
2. **Microfono Yeti rifiutato dall'accordatore** (`unsupported_config`: *Buffer size 512 is not in the supported range 1024..=1024*): il dispositivo ALSA dichiara il range solo all'apertura. Ingresso e uscita ora riprovano con il buffer predefinito del dispositivo e registrano `audio.buffer_fallback`. Verificato dal vivo sul Yeti (`INPUT_DEVICE=… cargo test -- --ignored live_input`).
3. **Log: `metronome.trainer_step` falsi** a ogni cambio di BPM manuale (il motore conferma ogni cambio con lo stesso evento). L'evento `tempo` ora ha `trainer: bool`; la UI registra solo i veri passi del trainer.
4. **Log: `ui.change` dello swing con `from` sbagliato** se il cursore era mosso da tastiera.
5. **Log: eventi UI registrati fino a 250 ms dopo gli eventi core che causano** (ordine invertito nel file). Ora ogni evento UI porta `ageMs` e il core lo retrodata.

Chiusura della finestra: `app.stop` presente. Non ancora provati: scorciatoie da tastiera, preset, groove, tempo trainer, tono di riferimento, scollegamento del microfono, esportazione log.

## Deviazioni dalla specifica

1. **Campioni CC0 (D-09):** caricatore WAV, kit con manifest e rifiuto di ogni licenza diversa da CC0-1.0 sono implementati e testati, ma **nessun campione è incluso**: per decisione (D-09, aggiornamento) per ora si usa il kit sintetizzato; suoni migliori in una fase successiva.
2. **Sequenze a metro variabile** (SPEC §3.4, non richieste dalla Fase 2): non implementate; il cambio di metro manuale avviene alla battuta successiva.
3. **BPM nei metri x/8:** il BPM conta l'unità del denominatore (♪ in 7/8, ♩ in 4/4); l'interfaccia lo indica sotto il numero.
4. **Groove (funk, backbeat, half-time, shuffle) solo in 4/4**, come da STYLE_GUIDE; lo swing del groove agisce sui sedicesimi.
5. **Finestre dell'accordatore:** 4096 / 8192 / 16384 campioni (ARCHITECTURE indicava 8192 come massimo). Sul Si basso a 5 corde la lettura impiega ≈ 340 ms.
6. **macOS:** nessun controllo preventivo dei permessi AVFoundation (manca una macchina macOS per provarlo). Coprono il caso: `NSMicrophoneUsageDescription`, avviso "nessun segnale" dopo 3 s, pulsante verso Impostazioni di sistema.
7. **Priorità real-time del thread audio** su Linux tramite cpal `realtime` + `realtime-dbus` (rtkit, senza privilegi). Aggiunge il crate `audio_thread_priority` (licenza MPL-2.0, copyleft a livello di file: compatibile anche con una licenza proprietaria se non modificato; da tenere presente per D-02).
8. **Rust ≥ 1.88** (ARCHITECTURE diceva ≥ 1.85) per le `let`-chain.
9. **Dipendenze npm fissate alla minor del crate Tauri** (`@tauri-apps/api ~2.11`, `plugin-opener ~2.5`, `plugin-dialog ~2.7`), altrimenti la CLI rifiuta la build; TypeScript 6 perché `svelte-check` non supporta ancora la 7.
10. **Lezioni, Progressi, Ritmo, Orecchio:** schermate "In arrivo" (Fase 3).

## Checklist manuale (interfaccia)

Da provare con `npm run tauri dev`; ogni azione deve comparire in `logs/activity-*.jsonl`.

- [ ] Schede: `Ctrl+T`, `Ctrl+W`, `Ctrl+Tab`, trascinamento, frecce + `Alt` per spostare, clic centrale per chiudere.
- [ ] Barra laterale `Ctrl+0`, inspector `Ctrl+Alt+0`; sotto 1100 px l'inspector si chiude e si apre sovrapposto; `Esc` lo chiude.
- [ ] `Ctrl+1…7` cambia sezione; `Tab`/`Shift+Tab` raggiungono ogni controllo con anello di focus visibile.
- [ ] Tema chiaro/scuro/sistema, lingua IT/EN, Do-Re-Mi/C-D-E, "Riduci animazioni".
- [ ] Metronomo: `Spazio` avvia/ferma; ±1/±5, rotella, frecce sul numero; tap tempo; 7/8 con raggruppamento 2+2+3 → 3+2+2; accento/muto per battito; sedicesimi + swing; groove funk; solo 2 e 4; battute mute periodiche e casuali; tempo trainer; salva/carica/elimina preset; volume.
- [ ] Accordatore: modalità per corda e cromatica; tutte le accordature di chitarra e basso (impostare "Basso 5 corde" in Impostazioni); La4 430–450; tono di riferimento per corda; scollegare il microfono durante l'ascolto → banner con azioni.
- [ ] Impostazioni: cambiare uscita/ingresso e buffer; feel laid-back/pushed + "Ripristina predefiniti"; "Apri cartella log"; "Esporta log" → zip.
- [ ] Chiudere la finestra → `app.stop` nel log.
