# Owner request addendum 4 — 2026-11-29 (verbatim, Italian)

> a me sembra tutto ok. Magari quello che si potrebbe fare e` rendere i passaggi "piu giudati". Ad esempio durante il count down degli esercizi ritmici dare consigli su come scandire mentalmente o a voce il tempo al fine di eseguire meglio l'esercizio ritmico. Ad esempio, l'esercizio comporta il dover scandire delle terzine ti viene proposta una parola di tre sillabe che ti permetta di scandire il movimento in tre suoni. E cose di questo tipo. Si puo` aggiungere sin da adesso questa cosa? Magari trovare tips and tricks su queste cose online sia per lingua eng che ita aggiungerli alla knoledge base del progetto e poi andare ad implementare il tutto. Grazie

## Applied
- Study: `docs/research/10-counting-aloud.md` (sources S124–S134).
- Implemented in S7 (rhythm UI, paths `src`, `src/lib/i18n`): counting tip derived from each item's material (subdivision, meter grouping, exercise kind), with the current beat highlighted during the count-in and playback. No change to `content/`.

## Follow-up (verbatim, Italian)

> e se consentissimo sia di usare i numeri, che le sillabe takadimi, sia quelle konnakol che parole in ita o eng dalle impostazioni ed inoltre durante il count down compaiono le lettere/parole/sillabe delle quali si illumina la parte che si dovrebbe pronunciare in base al tempo che scorre. Uno vaolta fatta questa parte tramite una interazione da parte dell'utente (es premi un pulsante) parte il vero esercizio

### Applied
- Settings `counting.style` (numbers, takadimi, konnakol, wordsIt, wordsEn) and `counting.countAlong` (on by default); Rust `storage::CountingSettings`.
- Count-along: phrase option `countBars` (clicks only, bar by bar in the item's meter); the lit syllable follows the playback position; the exercise starts on the learner's button press.

## Follow-up 2 (verbatim, Italian)

> non trovo siano spiegate bene le lezioni sul trova l'uno. Inoltre non vedo la scanzione vocale sul ritmo per capire come devo contare le battute e quindi trovare l'uno. Serve che questa cosa sia fatta per tutti gli esercizi ritmici. Anche quelli sulle terzine o tempi irregolari

### Applied
- Count line for every rhythm exercise kind (`docs/research/10-counting-aloud.md` rule 4): find_the_one follows the learner's taps, identify_feel follows the playback with the same line for every option, identify_meter gets a "Qui è l'1" pulse counter. Step-by-step guidance for find_the_one and identify_meter (i18n, no content change).
- Playhead on the staff placed on the drawn notes (owner report: the bar did not land on the quarter notes).

## Follow-up 3 (verbatim, Italian)

> le lezioni di dritto o swing. quelle in cui fai contare le terzine, scandire pero solo il primo e ultimo delle tre crome e poi fai riprodurre un altro beat che ha colpi solo su alcune note penso che serva anche la possibilita di vedere le note sulle barre. magari una cosa che posso anche tramite click su icona omettere, pero` si ha  bisogno di poter anche vedere in modo tale che uno capisca dove deve suonare il colpo

### Applied
- Staff: 8th-note triplets drawn under a "3" bracket, triplet rests included (they previously fell back to the beat grid). `StaffNote.tuplet`, `rhythm/notation.ts` `tripletBeat`.
- Notes shown in read_and_tap and listen_and_repeat, with an eye icon to hide them. The choice is saved in the setting `counting.showNotes` (default on), also switchable in Settings.
- A caption for swung 8ths and 16ths (written straight, played long-short).

## Follow-up 4 (verbatim, Italian)

> un altra modifica. parte l'esercizio ora e parte subito la conta con la sezione per scandire il tempo. Vorrei che parte l'esercizio, posso leggermi il tutto. click su il primo tasto posso fare la conta con scanzione del tempo. Ascoltare solo il groove e con un altro tasto ancora posso far partire l'esercizio

### Applied
- No automatic count-along. The tap exercise opens idle with three buttons: "Conta insieme" (count-along), "Ascolta il groove" (the groove alone, no taps, only when the item has a groove) and "Inizia" (the exercise). Groove listening is logged as `rhythm.groove_listen` and is labelled as practice in the counting box.
