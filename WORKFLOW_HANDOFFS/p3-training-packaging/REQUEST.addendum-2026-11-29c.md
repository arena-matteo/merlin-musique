# Owner request addendum 3 — 2026-11-29 (verbatim, Italian)

> volevo che studiassimo sin da subito una possibile soluzione di import del pdf del brano e questo convertito in musicxml venisse renderizzato sin da subito su pentagramma digitale con possibilita di modificarlo in note e/o in bpm. Inoltre, tra le possibilita di esportare quanto da me trascritto sul pentagramma digitale la possibilita di esportarlo non solo in pdf ma anche in musicxml. Ultima cosa mi stavi proponendo delle modifica da fare per la configurazione di git locale/repo remoto tramite un json per il quale avrei dovuto valorizzare i parametri in base a quanto da te trascritto in un particolare file di markdown. Riusciamo a fare questa cosa in modo guidato?
> Aggiugno una possibile CR da integrare nella sezione compose e` quella di suonare su una testiera midi e di vedere dinamicamente o registrare diteggiatura e pentagramma. Se possibile, con microfono con una chitarra vera poter fare qualcosa di simile. Ad esempio: suono un accordo il microfono lo capta il pentagramma digitale si valorizza e vedo in contemporanea la tabulatura insieme al pentagramma. Grazie
>
> Una volta fatto cio procediamo con la fase 3

## Applied
- Study: `docs/research/09-score-import-live-input.md` (sources S114–S123).
- D-21 (b) MusicXML export resolved (owner); D-21 (c)(d) still open.
- D-24 (c) proposal c1 (external Audiveris, result opened at once in the editable notebook, BPM editable); still an owner decision.
- New CR-02 (MIDI keyboard, D-26) and CR-03 (guitar on the microphone, D-27): proposals for Phase 4; Phase 3 hook in plan.r3 (S4 `activeNotes`, S6 full MIDI note events).
- Guided Claude Code / git setup: `docs/ai-workflow/CLAUDE_CODE_SETUP.md`.
