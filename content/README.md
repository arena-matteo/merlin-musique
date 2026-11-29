# content/

Bundled, versioned, schema-validated lesson content (IT + EN). Code reads it; it never contains code.

```text
manifest.json              schemaVersion, contentVersion, module + generator + feedback paths
schema/                    JSON Schema 2020-12: manifest, module, unit, lesson, exercise, generators, feedback, common
modules/<module>/module.json        levels (order, prerequisites, units, checkpoint lesson)
modules/<module>/units/<unit>.json  unit -> lessons -> exercises
generators/<namespace>.json         parametric generators + data tables (cells, grooves, bass templates, intervals,
                                    scales, keys, chord qualities, voicings, progressions, tunings)
feedback/feedback.json              error-feedback catalog (code -> IT/EN text with {placeholders})
```

## Model
- **Path**: module → level → unit → lesson (3–5 min) → exercise. Prerequisites at every layer; a level's `checkpoint` lesson unlocks the next level.
- **Exercise**: `type` (see `schema/exercise.schema.json`), localized `prompt`, `generator: { ref: "<namespace>.<id>", params }`, `items`, `pass` thresholds, `feedback` codes.
- **Generators** declare their params (type, enum, range, `dataRef` into a data table) and the STYLE_GUIDE constraints (`C-xx`) their output must satisfy.
- **Skills** in each unit are review-item keys for the spaced-repetition queue.
- **Sources**: every lesson lists `sources` IDs from `docs/SOURCES.md`.

## Validation
`npm run validate:content` checks: schemas; IDs/prerequisites/checkpoints; generator refs and param values; feedback codes and placeholders; source IDs (content and docs); banned terms (band name, classical repertoire); music data (interval sizes, scale degrees, voicing tones vs quality, C-24, numerals); grooves (C-01..C-06, C-42); bass templates (C-10, C-11, C-13); tunings; composition data (clef lines/spaces, middle C, ranges and ledger lines C-51, written-octave offsets C-52, key-signature order/tonic/relative minor, brief references and riff/bass checks).

## Versioning
`contentVersion` follows semver: patch = text fixes, minor = new lessons/units (IDs never reused), major = breaking structure. User progress is keyed by stable lesson IDs. `schemaVersion` changes only with schema changes.
