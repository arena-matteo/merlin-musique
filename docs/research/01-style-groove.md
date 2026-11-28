# 01 — Style analysis: minimalist funk / soul / R&B / pop

Knowledge-base note. Claims cite `docs/SOURCES.md` IDs. Stylistic traits only; no song is transcribed or referenced.

## Groove and pocket
- **Groove** is the felt, repeating rhythmic pattern that makes a part "move"; a solid groove with strong feel is informally "in the pocket" [S08]. Pocket is a *relationship* (between players and the pulse), not a single note event [S08, S22].
- Pocket is described qualitatively as *tight* or *loose*; a player can *lay back*, sit *on top*, or *push* [S22]. Experimental studies show drummers produce laid-back and pushed feels with systematic onset shifts **and** intensity/duration cues (louder/longer laid-back snares), and different drummers combine these cues differently [S20, S21].
- Design consequence: feel exercises must vary *both* timing offset and accent/length, and timing feedback must be relative to the grid in ms, not only right/wrong.

## Backbeat
- Snare on beats 2 and 4 in 4/4 is the backbeat, dominant in popular music since mid-20th century [S09, S02]. **Half-time** moves the backbeat to beat 3 (one per bar) [S15].
- App rule: every generated 4/4 drum loop except `half-time` carries snare on 2 and 4; half-time carries snare on 3 only.

## The one, interlock, space
- Funk emphasizes the downbeat ("the one") and builds parts that **interlock** rather than double each other [S14]. Bass and kick usually agree on the one, then diverge into complementary syncopations [S14, S17].
- **Space / rests** are structural: minimal funk arrangements leave many 16th slots empty so that each attack is audible. App rule (STYLE_GUIDE §3): generated bass and comping patterns keep ≥ 35% of 16th slots silent per bar.
- **Ghost notes**: very soft snare strokes, written in parentheses, sitting under the main groove and creating a 16th feel around the backbeat [S07].

## Syncopation and anticipation
- Syncopation = accents that contradict the metric hierarchy; created by ties, dots, rests and accents [S04, S10]. In pop it is usefully modeled as a "square" rhythm with some notes shifted *early* by half their value (an anticipation) [S03].
- The 3+3+2 (tresillo-type) cell is pervasive in R&B/pop grooves [S16, S03].

## Call and response, arrangement economy
- Call-and-response between voice and horns/guitar is a soul/funk idiom [S13]. App usage: dictation exercises where a 1-bar "call" is answered by a 1-bar "response".
- Arrangement economy (few parts, each with a clear role: kick-bass foundation, backbeat, one comping instrument, one hook) follows from the interlock principle [S14, S18]. Generated textures use at most 4 layers.

## Harmonic language at a glance
- Long one-chord vamps (often m7 or dominant 7/9), two-chord vamps, extended chords (9, 11, 13) and sus voicings are characteristic [S14, S19, S38, S39]. Detailed in note 04.

## What we deliberately avoid
- No classical repertoire, no figured bass, no species counterpoint, no art-music "voice-leading rules" beyond what makes an EP/guitar voicing move smoothly.
