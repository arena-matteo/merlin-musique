# Owner request addendum 8 — 2026-12-02 (verbatim, Italian)

> prima di partire con S8 ti chiedo di integrare quanto segue: vorrei che tutti gli ese ritmici sia possibile farli anche con il microfono. Cosicche posso suoanre 'gost notes' alla chitarra/basso (strumming stoppato) oppure proprio un rullante. Devi permettermi di calibrare il microfono per questa tipologia come per il midi o barra spazziatrice ma con un occhio di riguardo all'input del microfono scelto. In particolare : latenza, range freq che triggerano in base allo strumento usato, decibel minimi per i quali prendo 'per buono' il suono/l'esecuzione. Predisponi inoltre il programma ad gia da ora per la fase S8 per poter non solo cantare o eseguire gli ese sulla melodia/armonia ma anche poter usare un input midi oppure uno strumento attraverso il microfono.
>
> Una volta fatto cio, partiamo con la fase S8. Grazie

## Where it goes (proposal: plan.r6)
- **New step S7b, before S8: rhythm with the microphone.** Every rhythm tap exercise accepts hits picked up by the selected microphone (muted strums and ghost notes on guitar/bass, snare, claps). A calibration per input device sets the latency, the frequency band that triggers a hit (instrument presets + custom), and the minimum level in dB below which a sound does not count. Owner live test with guitar/bass and snare.
- **S8 gains the answer-input model.** Melody/harmony answers do not depend on where they come from: on-screen keyboard/fretboard, MIDI notes, the voice, or an instrument through the microphone (monophonic pitch → notes). The engine (S8) does the note segmentation and scoring; the views and the input choice come with S9.
- **Limit.** Chords played on a real guitar through the microphone (several notes at once) need polyphonic recognition: that is D-27 (CR-03), still planned for Phase 4. Until then chords can be answered with MIDI, on screen, or note by note (arpeggio) through the microphone.
