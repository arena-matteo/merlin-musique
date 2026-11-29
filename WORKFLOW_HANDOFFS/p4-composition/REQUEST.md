# Original request — Phase 4 Composizione (EV-01), verbatim from the owner, 2026-11-29

The full message also contained CR-01 and the GitHub-sync request (see `WORKFLOW_HANDOFFS/p3-training-packaging/REQUEST.addendum-2026-11-29.md`). The part that defines this phase:

> una volta fixati i bug che hai trovato grazie ai log ti chiedo di predisporre il proggetto per integrare un cambio requisiti (CR) e una evolutiva. Vorrei aggiungessimo la possibilita` di scegliere il campione di frequenze captabili della periferica in input (che si traduce in qualita` sonora dell'input). Come in audacity e affini. Fai in modo che il programma di default prenda la qualita` massima ma che comunque questa possa essere configurabile. Ad esempio se selezioni il blue yeti come mic in ingresso voglio che venga selezionata di default 48KHz. Per altre periferiche verra` selezionata la qualita` massima ma ci sara` un menu a tendina che permettera` di selezionarne anche meno o di piu` (Questa la CR). Mentre, per quanto riguarda l'evolutiva vorrei predisporre il programma a contenere anche una sezione per allenamento alla composizione. Quaderno pentagrammato con chiave basso e violino (di default) ed eventualmente anche sezione gui che ti fa vedere sul piano e sulla tastiera della chitarra o basso come le note sono suonat. Possibilita` di selezionare tempo e chiave. Un qualcosa alla Ableton live/EarMaster/MuseScore Studio ma ovviamente nello stile che gia` abbiamo stabilito per l'applicazione e che sin da subito abbiamo implementato. Come per le altre sezioni procedi con lo scaricare una knowledge base. Integralo nella fase di planning ed execution decidendo tu in quali fasi sara` meglio introdurre la feature. A seguire: sistema la possibilita di comunicare per ogni fase a seguito superamento test con github aggiornando il repo remoto. Una volta ultimato tutto cio, procediamo con la fase 3

## Interpretation (agent, to be confirmed in planning)
- Section "Composizione": a staff notebook with treble and bass clef (grand staff) by default. Selectable clef, key signature, time signature and tempo. Piano and guitar/bass fretboard views show where each note is played. Playback. Composition lessons.
- Reference products: Ableton Live, EarMaster and MuseScore Studio, for features only. The look follows the existing design system (STYLE_GUIDE §5, SPEC §2).
- Knowledge base delivered on 2026-11-29: `docs/research/07-composition-notation.md`, sources S84–S105, `content/modules/composition` (4 levels, 8 units, 24 lessons), `content/generators/composition.json`, constraints C-50…C-54.
- Phase placement (D-19): shared components in Phase 3; this phase delivers the notebook, the score model, the rule checker and the lesson player for the composition module.

## Addendum 2026-11-29 (verbatim excerpt; full text in `WORKFLOW_HANDOFFS/p3-training-packaging/REQUEST.addendum-2026-11-29b.md`)

> Inoltre, a sezione compose permettera` di importare il pdf di un foglio pentagrammato e di trascriverlo virtualmente nella sezione compose? Vorrei che questa cosa fosse possibile farla facendo vedere il pentagramma sul PC e anche possibilita di cambiarne il tempo (BPM) del metronomo e di tedere tabulature e diteggiature mentre la treascrittura e` in esecuzione.

> Per il momento non ho un PC con windows 10 ma ci atrezziamo in seguito con una VM [...] tenendo traccia del test su windows 10 in una fase che ritieni sia quella necessaria (entro la quale necessariamente dovremmo fare la cosa).

## Addendum 2 — 2026-11-29 (verbatim)

> non vorrei interromperti ma ovviamente nella sezione compose aggiungi anche la possibilita di esportare il pentagramma o le tabulature/difeggiature in pdf scritte da chi usa l'applicativo

## Addendum 3 — 2026-11-29 (verbatim excerpt; full text in `WORKFLOW_HANDOFFS/p3-training-packaging/REQUEST.addendum-2026-11-29c.md`)

> volevo che studiassimo sin da subito una possibile soluzione di import del pdf del brano e questo convertito in musicxml venisse renderizzato sin da subito su pentagramma digitale con possibilita di modificarlo in note e/o in bpm. Inoltre, tra le possibilita di esportare quanto da me trascritto sul pentagramma digitale la possibilita di esportarlo non solo in pdf ma anche in musicxml.

> Aggiugno una possibile CR da integrare nella sezione compose e` quella di suonare su una testiera midi e di vedere dinamicamente o registrare diteggiatura e pentagramma. Se possibile, con microfono con una chitarra vera poter fare qualcosa di simile. Ad esempio: suono un accordo il microfono lo capta il pentagramma digitale si valorizza e vedo in contemporanea la tabulatura insieme al pentagramma.
