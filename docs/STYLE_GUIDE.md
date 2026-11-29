# Merlin Musique — Style Guide (musical and sound direction)

Status: **draft for approval** (Phase 1). Rules marked **[C-xx]** are *idiomatic constraints* that generators must satisfy and Phase 3 tests must check automatically.

## 1. Musical identity

Minimalist funk, soul, R&B and pop: tight, dry, close-miked, few parts, lots of space, deep pocket. Playful but precise. Every concept is taught *through a groove*: a bass line, a riff, a comping figure or a drum loop. Traditional theory appears only when it helps play or hear these grooves. No classical repertoire, examples, sounds (strings sections, harpsichord, organ chorales) or art-music conventions. Sources: [S08, S14, S17, S19] and `docs/research/01-style-groove.md`.

Inspiration is limited to *stylistic traits* of contemporary minimalist funk bands. No song, riff, bass line, recording, artwork or band name/branding is reproduced or mentioned in the app or in `content/`.

## 2. Tone of voice (UI copy)

- Dry, playful, minimal. Short sentences. No exclamation storms, no mascots, no "Great job!!!".
- Address the user as *tu* (IT) / *you* (EN). Musician slang only if explained once (pocket, ghost note, the one).
- Feedback = what + where + next action, ≤ 140 characters. Example IT: "Sul 2 sei in anticipo di 18 ms. Rilassa la mano destra." EN: "You're 18 ms early on the 2. Relax the right hand."
- Italian is the source language; English is a faithful, idiomatic adaptation (not literal).
- Note names: Do-Re-Mi (default, fixed-do [S50]) or C-D-E, user-selectable. **Chord symbols always lead-sheet**: Dm7, G13, C/E, F♯m7♭5 [S37]. Roman numerals for function: ii7–V7–Imaj7.

## 3. Groove constraints (generators)

### Drums
- **[C-01]** In 4/4 non-half-time loops, snare (or clap) on beats 2 and 4 of every bar [S09].
- **[C-02]** In half-time loops, snare on beat 3 only (plus optional ghost notes) [S15].
- **[C-03]** Kick on beat 1 of every bar ("the one") except in exercises whose target is "find the one", where the downbeat is still kicked but the loop starts elsewhere [S14].
- **[C-04]** Ghost notes: velocity ≤ 35 % of backbeat velocity, never on a backbeat slot, max 6 per bar [S07].
- **[C-05]** Hi-hat on a steady 8th or 16th grid; open hat max 1 per bar; shuffle loops use the triplet grid with middle triplet omitted [S12].
- **[C-06]** Max 4 simultaneous layers (kick, snare, hat, + one percussion/bass) per generated texture.

### Bass
- **[C-10]** Root of the current chord on the first strong beat of each chord change, or anticipated by exactly one 16th when the lesson target is anticipation [S17, S03].
- **[C-11]** ≥ 35 % of 16th slots silent per bar (space).
- **[C-12]** Range: 4-string E1–G3; 5-string B0–G3. Max leap = octave + P5.
- **[C-13]** Non-chord tones only as (a) scale steps in the current mode or (b) chromatic approach a half-step from the next target on a weak 16th [S36].
- **[C-14]** Bass and kick coincide on beat 1; elsewhere at least one bass attack per bar falls on a slot with no kick (interlock) [S14].

### Harmony
- **[C-20]** Progressions come only from `content/generators/harmony.json` templates (vamps, I–IV, ii–V–I, backdoor, secondary dominants, borrowed, gospel passing, turnarounds) [S43–S49].
- **[C-21]** Voicings come from the voicing tables; no root-position close triads in the bass register (below C3) except power-chord-like 1–5.
- **[C-22]** Voice leading: each upper voice moves ≤ 4 semitones between adjacent chords; top voice within a 7-semitone window per phrase.
- **[C-23]** Spelling by interval number; key spelled with fewer accidentals; secondary dominants spelled in target key [S31].
- **[C-24]** Dominant 11/13 voicings omit the natural 11 with the major 3rd [S38].

### Melody / riffs
- **[C-30]** Riffs use one scale vocabulary per vamp (minor/major pentatonic, blues, Dorian, Mixolydian) [S32–S35].
- **[C-31]** Riff length 1–2 bars; ends on a chord tone; contains ≥ 1 rest.
- **[C-32]** Call-and-response pairs share rhythm and differ in contour or final note [S13].

### Tempo and feel
- **[C-40]** Default tempo ranges: funk 92–112 BPM, half-time 70–90, shuffle 100–130, R&B swung-16th 68–92, pop 96–124. Free practice: 30–300.
- **[C-41]** Swing 50–75 %; triplet swing = 66.7 %. Laid-back offsets +10…+30 ms on backbeat, pushed −10…−25 ms (see D-08). These are defaults: tuned in beta with a teacher and user-configurable in Impostazioni.
- **[C-42]** Odd meters: groupings of 2s and 3s only; kick on group 1; backbeat on the first pulse of the last group (e.g. 7/8 2+2+3 → snare on pulse 5) [S24].

### Notation and composition (EV-01, D-19; research `research/07-composition-notation.md`)
- **[C-50]** Beaming follows the beat: beams never cross a beat in simple meters (quarter beat; half bar in 2/2), group by dotted quarter in compound meters and by the 2/3 groups in odd meters; a note that would hide beat 3 in 4/4 is written as tied notes [S86, S24].
- **[C-51]** Clef and range: treble-clef material within A3–C6 (≤ 2 ledger lines below, 3 above), bass-clef material within C2–E4, piano parts on the grand staff with C4 as the default split; bass-guitar parts in bass clef, guitar parts in treble clef, down to written E3 (open low E, below the third ledger line) [S84, S85].
- **[C-52]** Guitar and bass guitar are written one octave above sounding pitch; fretboard views and playback apply −12 semitones unless the staff is set to concert pitch; piano and grand staff are at concert pitch [S91, S97].
- **[C-53]** Composition tasks are scored only against explicit rules (the C-xx constraints named in the task brief plus bar completeness and key spelling), never against one "correct" answer; every failed rule produces a feedback message naming the bar and the rule.
- **[C-54]** Notebook defaults: grand staff (treble + bass), 4/4, C major / A minor signature, 96 BPM, 8 bars; clef (grand, treble, bass), key signature (up to 6 ♯/♭), time signature (metronome meters) and tempo are user-selectable per document.

## 4. Sound palette

| Voice | Character | Implementation (Phase 2/3) |
| --- | --- | --- |
| Kick | Short, round, low thump, no long sub tail | Synth: sine + pitch envelope (≈ 110→50 Hz, 120 ms) + click |
| Snare | Dry, tight, mid crack, short ring | Synth: noise (band-passed) + 180–220 Hz tone, 90 ms |
| Ghost snare | Same snare, −12 dB, shorter | Velocity layer |
| Hi-hat closed/open | Tight tick / short open (≤ 250 ms) | High-passed noise + metallic FM |
| Clap / rim | Dry, roomless | Noise bursts |
| Bass | Round electric (flatwound-like), short decay, muted option | 2-op FM / filtered saw + low-pass envelope |
| Electric piano | Bell-ish tine, soft bark at high velocity | FM (2–4 op) tine model |
| Muted guitar | Percussive "chank", 16th scratches | Karplus-Strong with damping + noise burst |
| Click | Wood-block-like accent / plain tick | Short sine bursts 1.5 kHz (accent 2.5 kHz) |

- All dry: no reverb by default; optional "room" send ≤ 10 % wet.
- Mix targets: −14 LUFS-ish integrated for loops, peaks ≤ −1 dBFS, kick and bass not masking (bass high-pass at 40 Hz, kick low-pass on bass voice).
- All sounds synthesized offline in Rust (no third-party samples) unless D-09 approves CC0 samples.

## 5. Visual direction (summary; detailed in SPEC §4)
Chrome-like top tabs and rounded surfaces + Xcode-like sidebar/toolbar/inspector; neutral greys with one warm accent (amber/orange) and one cool accent (teal) for timing early/late. No proprietary icons/logos; use an open icon set (Lucide, ISC) or custom SVG.
