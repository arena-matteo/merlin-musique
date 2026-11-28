# 02 — Rhythm: grids, figures, feel, meters

## Grids
- 4/4 at the 8th grid = 8 slots/bar; at the 16th grid = 16 slots/bar, counted "1 e & a" [S01, S05]. The app's internal resolution is **48 ticks per quarter** (PPQ 48) so 16ths (12 ticks), 8th triplets (16), 16th triplets (8) and swing offsets are all exact integers.

## Figures
- **Dotted** figures: dotted 8th + 16th, dotted quarter + 8th [S26] — the dotted-quarter is the basis of the 3+3+2 cell [S16].
- **Ties** across a beat create anticipations [S27, S03]. An anticipation is notated as a tie from the last 16th (or 8th) of a beat into the next beat.
- **Off-beat accents**: accented "&" or "e/a" positions [S10].
- **Triplets**: 3 in the time of 2 [S25]; 8th-note triplets are the basis of shuffle [S12].

## Swing and shuffle
- Swing ratio describes the long:short split of paired subdivisions; jazz practice ranges roughly from straight (1:1) to hard (≈3:1), with triplet 2:1 as a reference [S11, S02].
- **Shuffle** = triplet-based long-short with the middle triplet omitted, often with backbeat [S12].
- App parameter: `swing` 50–75 % (50 = straight, 66.7 = triplet, 75 = dotted). Applied separately to 8ths or 16ths. Swung-16th grooves are idiomatic to R&B/neo-soul.

## Straight vs. laid-back vs. pushed
- Feels are produced by systematic onset offsets *and* dynamics [S20, S21, S22]. Generator offsets (on the snare/backbeat and/or bass): laid-back +10…+30 ms, pushed −10…−25 ms, plus +2…+4 dB on laid-back backbeats. Values are *design choices* informed by, not copied from, the studies (D-08).

## Irregular and changing meters
- Irregular meters (5/8, 7/8, 11/8…) are additive groupings of 2s and 3s [S23, S24]; 7/8 can be 2+2+3, 3+2+2, 2+3+2. Changing meters alternate signatures (e.g. 4/4 + 3/4, 7/8 + 7/8 + 4/4).
- **Groove application:** in odd meters the backbeat lands on the *start of the last group* or on the second group; kick always on the first pulse of the bar. Bass keeps root on the one and fills groups with root/5th/octave + approach. This keeps odd-meter content groove-based rather than art-music.

## Exercise implications
- Tap scoring per onset in ms early/late; tolerance windows scale with tempo but are capped (see SPEC §6.3).
- "Find the one": a looped groove starts mid-bar; user taps the downbeat.
- "Identify feel": straight / swing / shuffle; later laid-back / on-top / pushed with exaggerated offsets that shrink as level increases.
- "Hold time": the groove mutes for N bars; user keeps tapping quarters; score = drift and variability.
