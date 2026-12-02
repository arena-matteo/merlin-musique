# Third-party components bundled with the app

This file lists the notices required by the licences of components shipped in the app bundle. Phase 3 S12 copies it into the installers.

| Component | Version | Licence | Notes |
| --- | --- | --- | --- |
| VexFlow | 5.0.0 (exact pin) | MIT | Music notation rendering. https://github.com/vexflow/vexflow |
| midir (Rust crate) | 0.11.1 (exact pin) | MIT | MIDI input. https://github.com/Boddlnagg/midir |
| Bravura (music font, embedded in `vexflow/bravura`) | as shipped in VexFlow 5.0.0 | SIL Open Font License 1.1 | "Copyright © 2021, Steinberg Media Technologies GmbH (http://www.steinberg.net/), with Reserved Font Name "Bravura"." |
| Academico (text font, embedded in `vexflow/bravura`) | as shipped in VexFlow 5.0.0 | SIL Open Font License 1.1 | "Copyright © 2022, Steinberg Media Technologies GmbH (http://www.steinberg.net/), with Reserved Font Name "Academico"." |

The font notices were read on 2026-11-29 from the embedded WOFF2 name tables (copyright, licence description, licence URL http://scripts.sil.org/OFL). The fonts are used unmodified. Under the OFL they may be bundled with software, including commercial software, but must not be sold on their own, and the Reserved Font Names may not be used for modified versions.

Other dependencies are listed with their licences in `docs/SOURCES.md` and `docs/research/06-stack-verification.md`.
