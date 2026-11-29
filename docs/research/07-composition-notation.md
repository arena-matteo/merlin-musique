# 07 — Notation and composition (EV-01, "Composizione")

Knowledge base for the composition section (owner request 2026-11-29, D-19): a staff notebook (grand staff by default), keyboard and fretboard views that show where each written note is played, selectable clef, key and time signature, and composition lessons. Same musical direction as the rest of the app: groove-based (funk, soul, R&B, pop) and no classical repertoire or framing. Sources are used to check concepts and terminology only (policy in `SOURCES.md`).

## 1. Staff, clefs and the grand staff
- A staff has five lines and four spaces; notes above or below it use **ledger lines**, which work with any clef [S96, S85].
- **Treble clef** (G clef): lines E4 G4 B4 D5 F5, spaces F4 A4 C5 E5. **Bass clef** (F clef): lines G2 B2 D3 F3 A3, spaces A2 C3 E3 G3 [S85].
- **Grand staff** = treble staff above a bass staff, joined on the left by a brace and a line. Middle C (C4) is written on the first ledger line below the treble staff or above the bass staff [S84].
- Pitch names use **scientific pitch notation**: middle C = C4 = MIDI note 60. Some software calls MIDI 60 "C3" or "C5": the app always shows C4 and never relies on the octave label alone [S92].
- Notebook default (owner): grand staff (treble + bass). The learner can switch to treble only or bass only.

## 2. Written vs. sounding pitch (keyboard and fretboard views)
- Piano and the grand staff are written at concert pitch.
- **Guitar** is an octave-transposing instrument: it is written in treble clef **one octave above** the sounding pitch. Often no "8" is shown under the clef [S91, S97].
- **Bass guitar** is written in bass clef, also sounding **one octave below** the written note [S91]. Community practice is less uniform than for guitar, so the app states the convention in the view ("suona un'ottava sotto").
- Consequence for the views (rule C-52): the fretboard uses the current tuning (`tuner:tunings`, e.g. guitar E2…E4 open strings [S52], bass E1…G2 [S54]). A written note maps to the fretboard at sounding = written − 12 semitones, and to the keyboard at written pitch, unless the staff is set to "suono reale" (concert pitch).
- A note can be played in several fret/string positions. The view shows all of them within frets 0–12 and highlights the lowest-fret one.

## 3. Rhythm on paper (applied to grooves)
- The time signature gives the beats per bar and the beat unit; in simple meters beams group notes **by beat** [S86, S23].
- "Show the beat" convention: in 4/4 a note crossing the middle of the bar (beat 3) is written as two tied notes instead of hiding the beat. Syncopation is shown with ties, dots and rests [S86, S27, S26, S04].
- Groove notation uses 16th grids, anticipations tied over the bar line, and rests for space. Ghost notes are written in parentheses [S07, S03].
- Odd meters are beamed by their 2/3 groups (7/8 = 2+2+3), as in the metronome [S24].

## 4. Key signatures
- Sharps always appear in the order F♯ C♯ G♯ D♯ A♯ E♯ B♯; flats in the reverse order B♭ E♭ A♭ D♭ G♭ C♭ F♭. A major key's tonic is a half step above the last sharp [S90]. In flat keys the tonic is the second-to-last flat; F major, with a single flat, is learned by heart [S87].
- Keys common in funk/soul vamps: E, A, D, G (sharps; open strings on guitar and bass) and F, B♭, E♭ (flats; horn-friendly) [S14, S90].
- **Modal vamps** (Dorian, Mixolydian) are written with the key signature of the parent major scale. For example, E Dorian is written with 2 sharps, like D major. This is a design choice for reading clarity: the mode's color notes are not marked as accidentals. The lesson text explains it [S34, S35, S90].
- Accidentals are spelled by interval number (C-23). The blue note over a minor pentatonic is written ♭5 when it falls to 4 and ♯4 when it rises to 5 [S31, S33].

## 5. Composing in a groove style
- **Riff**: a short repeated figure in the melody or accompaniment. In popular music it is the equivalent of an ostinato [S94, S19]. **Hook**: the most memorable idea, usually in the chorus [S89].
- **Motif** = a short recurring idea. It develops by repetition, transposition, sequence, fragmentation and changes of rhythm or ending [S95].
- **Call and response**: a phrase answered by a related phrase. It is the basis of the 2-bar exercises (C-32) [S13].
- **Form**: pop sections are usually 8–24 bars made of 2–4 phrases of about 4 bars; verse and chorus are the core, and pre-chorus and bridge are optional [S88, S89].
- **Lead sheet**: melody on the staff, chord symbols above it (letter names, slash for bass note), lyrics below. Without a melody it is a chord chart [S93, S37, S40].
- **Bass line writing** reuses the bass templates and constraints C-10…C-14 [S17]. **Harmony** reuses the progression and voicing tables (C-20…C-24).
- Teaching approach: short constrained tasks with immediate rule-based feedback, then open writing. Songwriting work builds general creativity [S105]; sequencing and review follow `05-pedagogy.md`.

## 6. Reference tools (features only, no code or assets)
- **MuseScore Studio** (GPL-3.0): note input by "duration first, then pitch", plus a MIDI keyboard input mode [S100, S101].
- **Ableton Live**: piano-roll note editor with draw mode and grid snapping, notes as rectangles on a time grid [S102, S104].
- **EarMaster**: rhythm and melodic dictation written on an empty staff, sight-reading with tapping [S103].
- Our notebook mixes these: staff input (duration then pitch, keyboard shortcuts), input from the on-screen piano/fretboard and MIDI (D-14), and a piano-roll view as an alternative layout (Phase 4, D-21).

## 6b. Import, tablature and fingering (owner request 2026-11-29)
- **PDF**: PDF.js (Apache-2.0) renders pages to canvas inside the webview, with no network [S110]. The learner transcribes manually and can mark bar boxes on the page.
- **MusicXML** is the robust import path. Score editors and OMR programs export it [S97, S111].
- **OMR** (automatic recognition) works on clean printed scores and degrades with scans, photos and handwriting [S112]. Audiveris is AGPLv3 and exports MusicXML 4.0 [S111]. It is kept out of v1 (D-24 c).
- **TAB and fingering**: VexFlow has a TAB staff, fret/string notes and finger-number modifiers [S113]. Fret positions follow the tuning tables [S52, S54]. The guitar/bass written-octave rule still applies (C-52).

## 7. Rendering stack
- **VexFlow 5** (MIT) is already chosen for rhythm notation [S80]. It renders staves, clefs, key and time signatures, beams, ties and stave connectors (brace for the grand staff). Voices on different staves must be formatted together [S99].
- Music glyphs come from **SMuFL** fonts. **Bravura** and **Petaluma** use the SIL Open Font License 1.1, which allows embedding and redistribution with software, including commercial software [S98].
- **MusicXML 4.0** (W3C Community Group, Final Specification Agreement) is the interchange format for a later export [S97]. Native save format: our own JSON score model (see ARCHITECTURE §3).

## 8. Constraints added to STYLE_GUIDE
C-50 beaming by beat/group, C-51 written ranges and clef choice, C-52 written/sounding octave for guitar and bass, C-53 rule-based checking of composition tasks, C-54 notebook defaults.
