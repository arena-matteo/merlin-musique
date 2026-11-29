# 09 — Score import (PDF → MusicXML → staff) and live input (MIDI, guitar microphone)

Study requested by the owner on 2026-11-29 (`WORKFLOW_HANDOFFS/p3-training-packaging/REQUEST.addendum-2026-11-29c.md`). It covers three items, all scheduled in Phase 4:
- **D-24 (c)**: importing the PDF of a score. The score is recognised automatically (OMR), converted to MusicXML, shown at once on the digital staff, and can be edited (notes, BPM).
- **D-21 (b)**: MusicXML export, decided by the owner.
- **CR-02 / CR-03**: playing into the Composizione section with a MIDI keyboard or a real guitar on the microphone. The staff, TAB and fingering update live, and the input can be recorded.

Facts were checked on the web on 2026-11-29 (sources S114–S123). Anything not verified is marked **to verify**. Licence notes are an engineering reading, not legal advice.

## 1. Import pipeline (one path for every source)

```
PDF / image ──► OMR engine (external process) ──► MusicXML (.mxl/.musicxml)
MusicXML file (MuseScore, other editors) ───────────────┘
                                                         ▼
                        MusicXML importer (D-24 b, Rust) ──► score model (own JSON, ARCHITECTURE §3)
                                                         ▼
                        Staff + TAB + fingering rendered at once (VexFlow, Phase 3 S4 components)
                                                         ▼
                        Editable like any score: notes, durations, chords, key, meter, BPM;
                        undo/redo; side-by-side PDF with bar boxes (D-24 a)
```

- The **MusicXML importer** is the core. OMR output and files from other programs both go through it, so recognition errors are fixed in the same editor the learner already uses.
- **"Rendered at once"**: when OMR or import finishes, the notebook opens with the score. Bars the importer had to guess are marked "da verificare": OMR produced something the score model cannot represent exactly, such as an incomplete bar, a tuplet that is not supported, or a clef change in the middle of a bar. The PDF page sits next to the notebook, with the matching bar box highlighted.
- **BPM**: MusicXML carries tempo as `<sound tempo="…">` and, optionally, as a metronome mark (`<metronome>`) [S97]. The importer reads the first tempo, or 90 BPM if none is present, together with any later tempo changes. The learner changes the BPM from the transport bar (live, D-24) or writes a tempo change at a bar. The score model stores tempo as a list of `{bar, beat, bpm}` events.

## 2. OMR engines (checked 2026-11-29)

| Engine | Licence | Runtime | Input | Output | Notes |
| --- | --- | --- | --- | --- | --- |
| **Audiveris 5.11.0** (latest release) [S111, S114, S115] | AGPL-3.0 | Java. The official installers **bundle their own JRE** (Windows .msi, macOS .dmg arm64/x86_64, Linux .deb/Flatpak) | PDF, TIFF, JPG, PNG, BMP ("notably PDF" in the GUI guide). The CLI page says only "any other extension = image file", so PDF through the CLI is **to verify** | MusicXML (.mxl). The CLI form is `audiveris -batch -transcribe -export -output <dir> -- <files>` | The most mature open engine, built for clean printed scores. Beware: audiveris.com / .net are unrelated sites |
| **oemer** [S116] | MIT | Python + onnxruntime (TensorFlow optional). Weights download on first run | Images only (no PDF) | MusicXML | Accepts phone photos. "Will probably not work" on handwriting. The licence of the weights and training data is **to verify** |
| **homr** [S117] | AGPL-3.0 (commercial-use FAQ in the repo) | Python 3.11/3.12, ONNX-based backends | Photos **and PDF** | MusicXML | Successor of oemer for camera pictures. Known gaps: octave lines, octave clefs, beams, glissandos |

**Limits that apply to every engine**: OMR works on clean printed scores and gets worse with scans, photos and handwriting [S112]. The owner's realistic case is a PDF from a publisher or exported by notation software, so a vector or high-resolution source, and this is the case that works best. Common results: wrong or missing beams, ties read as slurs, chord symbols and lyrics often lost, TAB staves not read reliably. The import must therefore end in the editor, never in a read-only view.

### Options for D-24 (c)

1. **(c1, recommended) External Audiveris, installed by the user, detected by the app.**
   - The user installs the official package; the app links the download page and never downloads anything itself (no network at runtime).
   - The app finds the executable in the standard locations for each OS, or the user picks it in Settings → Import ("Motore di riconoscimento").
   - It runs `-batch -transcribe -export` as a **separate process** on a copy of the PDF in a temp folder, with a progress bar, cancel and timeout. It then imports the `.mxl` through the D-24 (b) importer.
   - Licence: the app neither ships nor links nor modifies Audiveris. It exchanges files with an independent program over the command line, which keeps the AGPL out of our distribution (D-02 unaffected). This holds only while Audiveris is not bundled.
   - Size impact on our installers: none.
   - Fallback: if the CLI refuses PDF, pdf.js (already in the stack, S110) renders the pages at 300 dpi to PNG and those images are passed instead.
2. **(c2) Bundle oemer's models (MIT) and run them in Rust** (`ort` or `tract`, S120, S121).
   - It would be fully integrated, but oemer's pipeline contains a lot of Python post-processing (staff detection, symbol grouping, rhythm) that would have to be rewritten.
   - It reads images only, and the weight licence is not verified.
   - Large effort, lower accuracy on clean PDFs than Audiveris. Not proposed for v1.
3. **(c3) homr as a second external engine** (same model as c1). It is useful for photos, but it needs a Python environment the user installs. Kept as an optional second adapter after c1.

**Proposal**: c1 in Phase 4, behind an `OmrEngine` adapter interface (detect, version, run, cancel) so c3 can be added later. Phase 4 starts with an **OMR spike**:
- Audiveris 5.11 on 5 PDFs supplied by the owner: 2 publisher PDFs, 2 exported from notation software, 1 scan.
- Measure: CLI PDF support, time per page, and bars correct without edits (note pitches + durations).
- Result in `docs/PHASE4_NOTES.md`. If fewer than about 70 % of bars on clean PDFs come out correct, the owner decides whether OMR stays as a "first draft" helper or is dropped.

## 3. MusicXML export (D-21 b, decided by the owner)

- Export of the user's score to **MusicXML 4.0** [S97]: compressed `.mxl` by default and uncompressed `.musicxml` as an option. It includes parts (one per staff/instrument), clefs, key, meter, tempo events, notes, ties, rests, chord symbols (`<harmony>`), and TAB/fingering (`<technical><string>/<fret>/<fingering>`).
- **Round-trip test**: our score → MusicXML → our importer → the same score, for every fixture. This also tests the importer.
- Conformance check against the MusicXML 4.0 XSD in CI (the schema is part of the W3C CG final specification, S97). Licence of the XSD file to verify before vendoring.
- Distinct from the PDF export (D-25). MIDI-file export (D-21 c) and the piano roll (D-21 d) remain owner decisions.

## 4. CR-02 — MIDI keyboard into Composizione

The MIDI layer comes from Phase 3: `midir` (MIT; ALSA, CoreMIDI, WinMM/WinRT) [S122], timestamped in Rust (D-14). Phase 3 must expose **note-on/off with note number, velocity, channel and timestamp**, not only taps. This is a small change to plan step S6 (plan.r3).

Modes in the notebook:
1. **Live view** (nothing is written):
   - Held notes light up on the Keyboard and appear as a chord on a "preview" staff.
   - The chord name is shown (spelling C-23/C-24, `harmony` qualities).
   - With a guitar/bass instrument, positions appear on the Fretboard and as TAB.
2. **Step entry** (already in SPEC §3.4b): a held chord or note is written at the cursor with the selected duration.
3. **Real-time recording**:
   - 1-bar count-in from the metronome, then recording at the current BPM.
   - Quantisation to a grid chosen by the learner (1/8, 1/16, triplets, swing from the rhythm module) and splitting into tied notes over beats or bars (C-50). It is reversible, because the raw take is kept.
   - Uses the separate calibrated MIDI latency offset (SPEC §6.3).
   - The left/right hand split for the grand staff uses a split point (default C4, adjustable).
   - Sustain pedal (CC64) extends durations.
- **Fingering**:
  - Guitar/bass TAB and finger numbers come from the D-22 position algorithm.
  - Piano finger numbers: v1 proposes standard shapes for triads and seventh chords and for the scale fingerings in the content. The user can edit them. Automatic fingering optimisation for arbitrary passages is out of v1.

## 5. CR-03 — Real guitar on the microphone

Detecting several notes at once (polyphony) is a different problem from the tuner's single-pitch MPM/YIN (D-11). Two levels:

1. **Live chord recognition (no ML, pure Rust)**:
   - Uses a chroma vector, or pitch-class profile (12 pitch-class energies from the spectrum), smoothed over time and matched against chord templates [S123]. A bass-note estimate comes from the low-frequency band.
   - Output: chord symbol and root/bass, at a latency of about 100–250 ms. It does **not** give the exact voicing.
   - The staff and TAB show a standard voicing for that chord taken from the content tables (marked "voicing suggerito"), or the voicing closest to the guitar's previous position.
   - Cheap, offline, no model. Strummed open and barre chords are the expected good case; muted or very fast changes are weaker.
2. **Note-level transcription with Spotify basic-pitch**:
   - Licence: code Apache-2.0 [S118]. The repository ships `nmp.onnx` / `nmp.tflite` in `saved_models/icassp_2022` [S119], so the weights are covered by the repository licence. A separate weights notice was not found (to verify in LICENSE/NOTICE before adding).
   - It is polyphonic and instrument-agnostic, works best on one instrument at a time, and takes mono 22,050 Hz input [S118].
   - Runs in Rust through `tract` (Apache-2.0/MIT, no native runtime to ship) [S120] or `ort` (wraps Microsoft ONNX Runtime, a larger native library) [S121]. Model size and tract op support are **to measure**.
   - Output: notes with onset, offset, pitch and velocity. These map to the staff with the same quantiser as MIDI recording, and to TAB through the D-22 position algorithm.
   - Expected latency: about 0.5–1 s. It works on windows of audio, so "near-live" while playing, and accurate after a recorded take.
- **Proposal**: level 1 in Phase 4 (same UI as CR-02 live view). Level 2 starts as a spike in Phase 4 (size, CPU on the owner's machine, accuracy on 20 recorded chords and 3 riffs from the owner's guitar), then:
  - feature in Phase 4 if the spike passes (≥ 85 % of chord notes correct, installer still < 50 MB on Win/mac);
  - otherwise moved to a later phase.
- Shared rules: the microphone input uses the CR-01 rate selection (decimated to the analysis rate), the guitar written/sounding octave rule (C-52), and the tuning from the tuner (`tuner:tunings`).

## 6. Effect on Phase 3 (plan.r3)

- **S4**: Keyboard, Fretboard and Staff accept a live `activeNotes` input (set of MIDI notes + optional fret positions) and render a chord preview. The props are documented for Phase 4.
- **S6**: the MIDI layer publishes full note events (note-on/off, velocity, channel, CC64, timestamp). Rhythm taps are derived from note-on. A unit test is added for note events.
- No other Phase 3 step changes. OMR, MusicXML import/export, recording and polyphonic detection stay in Phase 4.
