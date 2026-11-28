# Original request — Phase 1 (verbatim)

Objective: Research and build the pedagogical knowledge base and technical specification for "Merlin Musique", a portable desktop music-education app focused on groove-based music in the style of Vulfpeck (minimalist funk, soul, R&B, pop). No application code in this phase.

Context:
- Greenfield project. Targets: Windows 10/11, macOS (Intel + Apple Silicon), Linux x86_64. Desktop only for now.
- Modules: rhythm training, ear training, guitar/bass tuner, metronome.
- Preferred stack: Tauri 2, Rust, TypeScript, Svelte.
- UI language: Italian (default) and English.
- If a research/knowledge-base template exists in the repository or is supplied with this prompt, follow it; its structure overrides the file layout below.

Musical direction (applies to all content):
- Frame every concept through funk/soul/R&B/pop: grooves, bass lines, riffs, comping patterns, drum loops.
- Minimize classical references: no classical repertoire, examples, or art-music conventions (e.g. species counterpoint, figured bass). Include traditional theory only when it directly enables playing or hearing these genres, and explain it with a groove example.

Requirements:
1. Research online, using reputable and preferably openly licensed sources:
   a. Style analysis: groove, pocket, backbeat, syncopation, ghost notes, space/rests, call and response, bass-drum interlock, arrangement economy.
   b. Rhythm: 8th and 16th-note grids, dotted figures, ties, anticipations, off-beat accents, triplets, swung 8ths/16ths, shuffle, straight vs. laid-back vs. pushed feel, then irregular and changing meters (5/8, 7/8, etc.) applied to groove.
   c. Intervals: unison to octave, then 9ths/11ths/13ths; melodic and harmonic, anchored to bass and riff contexts.
   d. Melodic progressions: scale degrees, major/minor pentatonic, blues, Dorian, Mixolydian, chromatic approach notes, bass-line patterns, melodic dictation.
   e. Chords: triads, maj7/m7/dom7/m7b5, 9/11/13, sus, slash chords, inversions, funk and R&B voicings.
   f. Harmonic progressions: one- and two-chord vamps, I-IV, ii-V-I, backdoor, secondary dominants, borrowed chords, gospel-style passing chords, turnarounds.
   g. Didactic sequencing and spaced repetition for ear and rhythm training.
2. Write original lesson content, grooves and lines. Do not transcribe, sample or reproduce Vulfpeck or any other copyrighted songs, riffs, audio or artwork; study stylistic traits only. Do not use the band's name or branding inside the app.
3. Log every source (URL, license, usage) in /docs/SOURCES.md.
4. Per module, define a progressive path: level > unit > lesson > exercise, with prerequisites, exercise types, parametric generation rules (stylistically idiomatic, not random notes), pass thresholds and error-feedback text.
5. Store content as versioned, schema-validated JSON in /content, IT and EN, decoupled from code.
6. Verify current stable versions and platform limitations of the stack, including microphone capture and audio latency in each OS webview. If another stack is materially better for a light portable app, justify it with a comparison.
7. Produce /docs/SPEC.md (features, screens, user flows, data model), /docs/STYLE_GUIDE.md (musical and sound direction) and /docs/ARCHITECTURE.md (modules, audio engine, packaging, risks).

Assumptions: "Vulfpeck style" refers primarily to musical content and sound, secondarily to a dry, playful, minimal tone in UI copy. Audience ranges from beginner to intermediate/advanced. Content is bundled; no network needed at runtime.

Acceptance criteria: All four modules are specified; every lesson JSON passes schema validation; every theory claim is traceable to a logged source; no lesson relies on classical repertoire; open decisions are listed explicitly.

Expected response format: Files in /docs and /content plus a short summary of decisions and open points. Stop for approval before implementation.
