//! Phrases: the notes, chords and groove of an exercise item turned into sample-
//! timed events for the engine (Phase 3 S5). Built on a normal thread, handed to the
//! audio callback in an `Arc` and freed back on the event thread (no allocation or
//! free in the callback). Options: dry (no groove), slow (0.5–1×), arpeggiate
//! chords, reference root before the phrase, loops, audible rhythm.
//!
//! Rhythm items (S7): `countInBars` clicks before beat 1 (part of `lead_in`, so taps
//! are measured from `start + lead_in`), `mutedBars` silence the groove (hold time),
//! `offsetMs` moves the snare (laid-back / pushed feel), `startStep` starts the groove
//! mid-bar (find the one) and `onsetsBeats` can be played on a woodblock.

use super::synth::Sound;
use super::synth_palette::Instrument;
use crate::exercises::Material;
use crate::exercises::content::{MeterDef, PatternDef};
use crate::theory::{Note, PitchClass};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhraseKind {
    Note {
        instrument: Instrument,
        midi: i32,
        gain: f32,
        /// samples before release
        hold: u32,
    },
    Hit {
        sound: Sound,
        gain: f32,
        accent: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhraseEvent {
    /// samples from the phrase start
    pub at: u64,
    pub kind: PhraseKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Phrase {
    pub id: u64,
    /// sorted by `at`
    pub events: Vec<PhraseEvent>,
    /// samples until the phrase is over (last bar end)
    pub length: u64,
    /// samples per beat after the slow factor (UI playhead)
    pub beat_samples: f64,
    /// samples before beat 1 of the material (reference root)
    pub lead_in: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PhraseOptions {
    /// tempo factor 0.5–1.0 (slow practice 0.5–0.75×)
    pub slow: f32,
    /// no backing groove
    pub dry: bool,
    /// play chords as arpeggios
    pub arpeggiate: bool,
    /// play the key's root (bass) before the phrase
    pub reference_root: bool,
    /// how many times to play the material (≥ 1; 0 = as the item asks)
    pub loops: u32,
    /// play the item's rhythm (`onsetsBeats`) on a woodblock (listen and repeat)
    pub rhythm: bool,
    /// count-along (S7): only clicks for this many bars of the item's meter, no
    /// material; the learner says the count before the exercise (0 = off)
    pub count_bars: u32,
    /// find the one, fading help (owner addendum e) in the listening bars:
    /// 3 = a click on every beat with an accented "1", 2 = a click on each "1",
    /// 1 = one click on the first "1", 0 = none
    pub hint: u8,
}

impl Default for PhraseOptions {
    fn default() -> Self {
        Self {
            slow: 1.0,
            dry: false,
            arpeggiate: false,
            reference_root: false,
            loops: 0,
            rhythm: false,
            count_bars: 0,
            hint: 0,
        }
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn instrument_of(voice: &str) -> Option<(Instrument, f32)> {
    Some(match voice {
        "bass" => (Instrument::Bass, 0.9),
        "bass-dead" => (Instrument::BassMuted, 0.45),
        "guitar" => (Instrument::Guitar, 0.8),
        "ep" | "piano" | "sine" => (Instrument::Ep, 0.7),
        _ => return None,
    })
}

fn lane_sound(lane: &str) -> Option<(Sound, f32, bool)> {
    Some(match lane {
        "kick" => (Sound::Kick, 0.9, false),
        "snare" => (Sound::Snare, 0.8, false),
        "ghost" => (Sound::Snare, 0.22, false),
        "hat" => (Sound::HatClosed, 0.45, false),
        "open" => (Sound::HatOpen, 0.45, false),
        "click" => (Sound::ClickTick, 0.6, false),
        "accent" => (Sound::ClickTick, 0.7, true),
        _ => return None,
    })
}

/// Build a phrase from an item's material.
pub fn build(
    m: &Material,
    patterns: &BTreeMap<String, PatternDef>,
    meters: &BTreeMap<String, MeterDef>,
    opts: &PhraseOptions,
    sr: u32,
) -> Phrase {
    let slow = opts.slow.clamp(0.5, 1.0) as f64;
    let bpm = m.bpm.unwrap_or(90.0).clamp(30.0, 300.0) * slow;
    let spb = sr as f64 * 60.0 / bpm;
    let at = |beats: f64| (beats * spb).round().max(0.0) as u64;
    let mut events: Vec<PhraseEvent> = Vec::new();

    // reference root: the key's tonic on the bass, then one beat of space
    let mut lead = 0.0;
    if opts.reference_root
        && let Some(tonic) = m.key.as_deref().and_then(|k| PitchClass::parse(k).ok())
    {
        let root = Note::at_or_above(tonic, 28).midi();
        events.push(PhraseEvent {
            at: 0,
            kind: PhraseKind::Note {
                instrument: Instrument::Bass,
                midi: root,
                gain: 0.9,
                hold: at(1.5) as u32,
            },
        });
        lead = 2.0;
    }

    // material length in beats: bars of the meter, else the last note/chord end
    let meter = m.meter.as_deref().and_then(|id| meters.get(id));
    let beats_per_bar = meter.map(|d| d.pulses() as f64).unwrap_or(4.0);
    let bar_pulses: Vec<f64> = m
        .extra
        .get("barPulses")
        .and_then(|v| serde_json::from_value::<Vec<u32>>(v.clone()).ok())
        .map(|v| v.into_iter().map(f64::from).collect())
        .unwrap_or_default();

    // count-along: clicks only, bar by bar in the item's meter (changing meters cycle)
    if opts.count_bars > 0 {
        let shapes: Vec<f64> = if bar_pulses.is_empty() {
            vec![beats_per_bar]
        } else {
            bar_pulses.clone()
        };
        let mut t = 0.0;
        for b in 0..opts.count_bars.min(8) as usize {
            let pulses = shapes[b % shapes.len()];
            for p in 0..pulses as u32 {
                events.push(PhraseEvent {
                    at: at(t + p as f64),
                    kind: PhraseKind::Hit {
                        sound: Sound::ClickTick,
                        gain: if p == 0 { 0.8 } else { 0.55 },
                        accent: p == 0,
                    },
                });
            }
            t += pulses;
        }
        return Phrase {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            events,
            length: at(t),
            beat_samples: spb,
            lead_in: 0,
        };
    }

    // count-in: one click per pulse of the first bar, accent on its beat 1
    let count_in = m.count_in_bars.unwrap_or(0).min(4);
    if count_in > 0 {
        let pulses = bar_pulses.first().copied().unwrap_or(beats_per_bar);
        for b in 0..count_in {
            for p in 0..pulses as u32 {
                events.push(PhraseEvent {
                    at: at(lead + b as f64 * pulses + p as f64),
                    kind: PhraseKind::Hit {
                        sound: Sound::ClickTick,
                        gain: if p == 0 { 0.8 } else { 0.55 },
                        accent: p == 0,
                    },
                });
            }
        }
        lead += count_in as f64 * pulses;
    }
    let content_end = m
        .notes
        .iter()
        .map(|n| n.start + n.dur)
        .chain(m.chords.iter().map(|c| c.start + c.dur))
        .fold(0.0f64, f64::max);
    let bars = m
        .bars
        .map(|b| b as f64)
        .unwrap_or_else(|| (content_end / beats_per_bar).ceil().max(1.0));
    // changing meters: the bars' own pulses
    let bar_span = if bar_pulses.len() as f64 == bars {
        bar_pulses.iter().sum()
    } else {
        bars * beats_per_bar
    };
    let span = bar_span.max(content_end);
    let onsets: Vec<f64> = m
        .extra
        .get("onsetsBeats")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let play_rhythm =
        opts.rhythm || m.extra.get("playRhythm").and_then(|v| v.as_bool()) == Some(true);
    let shape = GrooveShape::of(m, &bar_pulses, opts.slow.clamp(0.5, 1.0) as f64);
    let loops = if opts.loops > 0 {
        opts.loops
    } else {
        m.extra
            .get("loops")
            .and_then(|v| v.as_u64())
            .unwrap_or(1)
            .max(1) as u32
    };
    let arpeggio =
        opts.arpeggiate || m.extra.get("playback").and_then(|v| v.as_str()) == Some("arpeggio");
    let comp = match m
        .extra
        .get("comping")
        .or_else(|| m.extra.get("instrument"))
        .and_then(|v| v.as_str())
    {
        Some("guitar") => Instrument::Guitar,
        _ => Instrument::Ep,
    };

    for l in 0..loops {
        let base = lead + l as f64 * span;
        for n in &m.notes {
            let Some((instrument, gain)) = instrument_of(&n.voice) else {
                continue;
            };
            events.push(PhraseEvent {
                at: at(base + n.start),
                kind: PhraseKind::Note {
                    instrument,
                    midi: n.midi,
                    gain,
                    hold: at(n.dur) as u32,
                },
            });
        }
        for c in &m.chords {
            let step = if arpeggio { 0.25 } else { 0.0 };
            for (i, midi) in c.voicing_midi.iter().enumerate() {
                events.push(PhraseEvent {
                    at: at(base + c.start + step * i as f64),
                    kind: PhraseKind::Note {
                        instrument: comp,
                        midi: *midi,
                        gain: 0.55,
                        hold: at((c.dur - step * i as f64).max(0.25)) as u32,
                    },
                });
            }
        }
        if play_rhythm {
            for b in &onsets {
                events.push(PhraseEvent {
                    at: at(base + b),
                    kind: PhraseKind::Hit {
                        sound: Sound::ClickWood,
                        gain: 0.85,
                        accent: false,
                    },
                });
            }
        }
        if !opts.dry {
            groove(m, patterns, meters, &shape, base, span, &at, &mut events);
        }
    }
    hint_clicks(m, opts.hint, beats_per_bar, lead, &at, &mut events);
    events.sort_by_key(|e| e.at);
    Phrase {
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        events,
        length: at(lead + loops as f64 * span),
        beat_samples: spb,
        lead_in: at(lead),
    }
}

/// Find the one: help clicks over the listening bars (`firstOne` beats to the first
/// "1", `listenOnes` ones before the scored part). Clicks on the beats keep the
/// groove's own grid: the groove enters off the one but on a beat or a subdivision.
fn hint_clicks(
    m: &Material,
    level: u8,
    pulses: f64,
    lead: f64,
    at: &dyn Fn(f64) -> u64,
    events: &mut Vec<PhraseEvent>,
) {
    let get = |k: &str| m.extra.get(k).and_then(|v| v.as_f64());
    let (Some(first), Some(listen)) = (get("firstOne"), get("listenOnes")) else {
        return;
    };
    let ones = listen.max(0.0) as u32;
    if level == 0 || ones == 0 {
        return;
    }
    let click = |t: f64, accent: bool| PhraseEvent {
        at: at(lead + t),
        kind: PhraseKind::Hit {
            sound: Sound::ClickTick,
            gain: if accent { 0.85 } else { 0.5 },
            accent,
        },
    };
    let end = first + (ones - 1) as f64 * pulses;
    match level {
        1 => events.push(click(first, true)),
        2 => events.extend((0..ones).map(|k| click(first + k as f64 * pulses, true))),
        _ => {
            // every beat up to the last listening "1", counted back from the first one
            let mut t = first.fract();
            while t <= end + 1e-9 {
                let from_one = (t - first) / pulses;
                let accent = (from_one - from_one.round()).abs() < 1e-9;
                events.push(click(t, accent));
                t += 1.0;
            }
        }
    }
}

/// Rhythm-item changes to the backing groove.
#[derive(Debug, Default)]
struct GrooveShape {
    /// [start, end) beats of the material where the groove is silent
    muted: Vec<(f64, f64)>,
    /// snare shift in beats (laid-back > 0, pushed < 0)
    snare_shift: f64,
}

impl GrooveShape {
    fn of(m: &Material, bar_pulses: &[f64], slow: f64) -> Self {
        let get = |k: &str| m.extra.get(k);
        let mut muted = Vec::new();
        if let Some(bars) =
            get("mutedBars").and_then(|v| serde_json::from_value::<Vec<usize>>(v.clone()).ok())
        {
            for b in bars {
                if b < bar_pulses.len() {
                    let start: f64 = bar_pulses[..b].iter().sum();
                    muted.push((start, start + bar_pulses[b]));
                }
            }
        }
        let bpm = m.bpm.unwrap_or(90.0).clamp(30.0, 300.0) * slow;
        let offset_ms = get("offsetMs").and_then(|v| v.as_f64()).unwrap_or(0.0);
        Self {
            muted,
            snare_shift: offset_ms / 1000.0 * bpm / 60.0,
        }
    }

    fn is_muted(&self, t: f64) -> bool {
        self.muted
            .iter()
            .any(|(a, b)| t >= *a - 1e-9 && t < *b - 1e-9)
    }
}

/// Drum lanes of the backing pattern (or the item's varied lanes) over `span` beats.
#[allow(clippy::too_many_arguments)]
fn groove(
    m: &Material,
    patterns: &BTreeMap<String, PatternDef>,
    meters: &BTreeMap<String, MeterDef>,
    shape: &GrooveShape,
    base: f64,
    span: f64,
    at: &dyn Fn(f64) -> u64,
    events: &mut Vec<PhraseEvent>,
) {
    let Some(p) = m.groove.as_deref().and_then(|g| patterns.get(g)) else {
        return;
    };
    let lanes: BTreeMap<String, String> = m
        .extra
        .get("lanes")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_else(|| p.lanes.clone());
    let per_pulse = match p.grid.as_str() {
        "triplet" => 3.0,
        "8th" => 1.0,
        _ => 4.0,
    };
    let steps = lanes.values().next().map(|s| s.len()).unwrap_or(0);
    if steps == 0 {
        return;
    }
    let bar_beats = meters
        .get(&p.meter)
        .map(|d| d.pulses() as f64)
        .unwrap_or(4.0);
    // swing moves the offbeat 16th pairs / 8ths (S6 adds the feel offsets)
    let swing = m.swing.map(|s| s / 100.0).unwrap_or(0.5);
    // find the one: the groove enters at `startStep` (grid steps into the bar)
    let start = m
        .extra
        .get("startStep")
        .and_then(|v| v.as_f64())
        .map(|s| s / per_pulse)
        .unwrap_or(0.0);
    // find the one with bass: the root (E1) doubles every kick, so the low end marks the one
    let with_bass = m.extra.get("withBass").and_then(|v| v.as_bool()) == Some(true);
    let mut bar = 0.0;
    while bar < span + start - 1e-9 {
        for (lane, hits) in &lanes {
            let Some((sound, gain, accent)) = lane_sound(lane) else {
                continue;
            };
            for (i, c) in hits.chars().enumerate() {
                if c != 'x' {
                    continue;
                }
                let pulse = (i as f64 / per_pulse).floor();
                let frac = i as f64 / per_pulse - pulse;
                let frac = if per_pulse == 4.0 && (frac - 0.5).abs() < 1e-9 {
                    swing
                } else if per_pulse == 4.0 && frac > 0.5 {
                    swing + (frac - 0.5) * 2.0 * (1.0 - swing)
                } else if per_pulse == 4.0 {
                    frac * 2.0 * swing
                } else {
                    frac
                };
                let shift = if lane == "snare" {
                    shape.snare_shift
                } else {
                    0.0
                };
                let t = bar + pulse + frac - start;
                if t >= -1e-9 && t < span - 1e-9 && !shape.is_muted(t) {
                    let t = (t + shift).max(0.0);
                    events.push(PhraseEvent {
                        at: at(base + t),
                        kind: PhraseKind::Hit {
                            sound,
                            gain,
                            accent,
                        },
                    });
                    if with_bass && lane == "kick" {
                        events.push(PhraseEvent {
                            at: at(base + t),
                            kind: PhraseKind::Note {
                                instrument: Instrument::Bass,
                                midi: 28,
                                gain: 0.9,
                                hold: at(0.5) as u32,
                            },
                        });
                    }
                }
            }
        }
        bar += bar_beats;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercises::content::{Content, repo_content_dir};
    use crate::exercises::{ChordEvent, NoteEvent};

    fn content() -> Content {
        Content::load(&repo_content_dir()).unwrap()
    }

    fn material() -> Material {
        Material {
            bpm: Some(120.0),
            meter: Some("4-4".into()),
            groove: Some("backbeat-basic".into()),
            bars: Some(1),
            key: Some("E".into()),
            notes: vec![NoteEvent {
                start: 1.0,
                dur: 1.0,
                midi: 40,
                name: "E2".into(),
                voice: "bass".into(),
            }],
            chords: vec![ChordEvent {
                start: 0.0,
                dur: 4.0,
                symbol: "Em7".into(),
                root: "E".into(),
                quality: "m7".into(),
                voicing_midi: vec![52, 55, 59, 62],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn synth_palette_phrase_times_notes_chords_and_groove() {
        let c = content();
        let sr = 48_000;
        let p = build(
            &material(),
            &c.data.patterns,
            &c.data.meters,
            &PhraseOptions::default(),
            sr,
        );
        // 120 BPM: a beat is 24 000 samples, one bar = 96 000
        assert_eq!(p.beat_samples, 24_000.0);
        assert_eq!(p.length, 96_000);
        assert!(p.events.windows(2).all(|w| w[0].at <= w[1].at));
        let bass: Vec<_> = p
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    PhraseKind::Note {
                        instrument: Instrument::Bass,
                        ..
                    }
                )
            })
            .collect();
        assert_eq!(bass.len(), 1);
        assert_eq!(bass[0].at, 24_000);
        let chord: Vec<_> = p
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    PhraseKind::Note {
                        instrument: Instrument::Ep,
                        ..
                    }
                )
            })
            .collect();
        assert_eq!(chord.len(), 4);
        assert!(chord.iter().all(|e| e.at == 0), "block chord");
        // backbeat: kick on 1, snare on 2 and 4
        let at_of = |s: Sound| -> Vec<u64> {
            p.events
                .iter()
                .filter(|e| matches!(e.kind, PhraseKind::Hit { sound, .. } if sound == s))
                .map(|e| e.at)
                .collect()
        };
        assert!(at_of(Sound::Kick).contains(&0));
        assert_eq!(at_of(Sound::Snare), vec![24_000, 72_000]);
    }

    fn rhythm_material(extra: &[(&str, serde_json::Value)]) -> Material {
        let mut m = Material {
            bpm: Some(120.0),
            meter: Some("4-4".into()),
            groove: Some("backbeat-basic".into()),
            bars: Some(2),
            ..Default::default()
        };
        for (k, v) in extra {
            m.set(k, v.clone());
        }
        m
    }

    fn hits(p: &Phrase, s: Sound) -> Vec<u64> {
        p.events
            .iter()
            .filter(|e| matches!(e.kind, PhraseKind::Hit { sound, .. } if sound == s))
            .map(|e| e.at)
            .collect()
    }

    #[test]
    fn rhythm_phrase_count_in_and_audible_rhythm() {
        let c = content();
        let mut m = rhythm_material(&[("onsetsBeats", serde_json::json!([0.0, 1.5, 3.0]))]);
        m.count_in_bars = Some(1);
        let opts = PhraseOptions {
            rhythm: true,
            ..Default::default()
        };
        let p = build(&m, &c.data.patterns, &c.data.meters, &opts, 48_000);
        // one bar of clicks (4 × 24 000 samples) before beat 1
        assert_eq!(p.lead_in, 96_000);
        assert_eq!(hits(&p, Sound::ClickTick), vec![0, 24_000, 48_000, 72_000]);
        assert_eq!(p.length, 96_000 + 8 * 24_000);
        // the rhythm on a woodblock, from beat 1
        assert_eq!(hits(&p, Sound::ClickWood), vec![96_000, 132_000, 168_000]);
        // without the option the rhythm stays silent
        let p = build(
            &m,
            &c.data.patterns,
            &c.data.meters,
            &PhraseOptions::default(),
            48_000,
        );
        assert!(hits(&p, Sound::ClickWood).is_empty());
    }

    #[test]
    fn rhythm_phrase_count_along_is_clicks_only() {
        let c = content();
        let mut m = rhythm_material(&[
            ("onsetsBeats", serde_json::json!([0.0, 1.5, 3.0])),
            ("barPulses", serde_json::json!([4, 3])),
        ]);
        m.count_in_bars = Some(1);
        m.bars = Some(2);
        let opts = PhraseOptions {
            count_bars: 2,
            rhythm: true,
            ..Default::default()
        };
        let p = build(&m, &c.data.patterns, &c.data.meters, &opts, 48_000);
        assert_eq!(p.lead_in, 0);
        // 4 + 3 clicks, accents on each bar's 1, nothing else
        let clicks = hits(&p, Sound::ClickTick);
        assert_eq!(clicks.len(), 7);
        assert_eq!(p.events.len(), 7);
        assert_eq!(p.length, 7 * 24_000);
        let accents: Vec<u64> = p
            .events
            .iter()
            .filter(|e| matches!(e.kind, PhraseKind::Hit { accent: true, .. }))
            .map(|e| e.at)
            .collect();
        assert_eq!(accents, vec![0, 96_000]);
    }

    #[test]
    fn rhythm_phrase_muted_bars_feel_and_mid_bar_start() {
        let c = content();
        // hold time: bar 2 (index 1) muted
        let m = rhythm_material(&[
            ("mutedBars", serde_json::json!([1])),
            ("barPulses", serde_json::json!([4, 4])),
        ]);
        let p = build(
            &m,
            &c.data.patterns,
            &c.data.meters,
            &PhraseOptions::default(),
            48_000,
        );
        assert!(!p.events.is_empty());
        assert!(p.events.iter().all(|e| e.at < 96_000), "bar 2 silent");
        // laid-back 20 ms at 120 BPM: snare 960 samples late, kick unchanged
        let m = rhythm_material(&[("offsetMs", serde_json::json!(20.0))]);
        let p = build(
            &m,
            &c.data.patterns,
            &c.data.meters,
            &PhraseOptions::default(),
            48_000,
        );
        assert_eq!(&hits(&p, Sound::Snare)[..2], &[24_960, 72_960]);
        assert!(hits(&p, Sound::Kick).contains(&0));
        // find the one: the groove enters on beat 3 (step 8 of 16): its snare on 4 comes first
        let m = rhythm_material(&[("startStep", serde_json::json!(8))]);
        let p = build(
            &m,
            &c.data.patterns,
            &c.data.meters,
            &PhraseOptions::default(),
            48_000,
        );
        assert_eq!(hits(&p, Sound::Snare)[0], 24_000);
        assert!(
            hits(&p, Sound::Kick).contains(&48_000),
            "the one, two beats in"
        );
        // withBass: a bass note on every kick, rotated with the groove
        let mut mb = m.clone();
        mb.set("withBass", true);
        let pb = build(
            &mb,
            &c.data.patterns,
            &c.data.meters,
            &PhraseOptions::default(),
            48_000,
        );
        let bass: Vec<u64> = pb
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    PhraseKind::Note {
                        instrument: Instrument::Bass,
                        ..
                    }
                )
            })
            .map(|e| e.at)
            .collect();
        assert_eq!(bass, hits(&pb, Sound::Kick));
        assert!(!bass.is_empty());
    }

    #[test]
    fn rhythm_phrase_find_the_one_help_fades() {
        let c = content();
        // 120 BPM 4/4, first one 1.5 beats in (an 8th offset), 2 listening ones
        let mut m = rhythm_material(&[
            ("firstOne", serde_json::json!(1.5)),
            ("listenOnes", serde_json::json!(2)),
        ]);
        m.bars = Some(6);
        let at = |level: u8| {
            let p = build(
                &m,
                &c.data.patterns,
                &c.data.meters,
                &PhraseOptions {
                    hint: level,
                    ..Default::default()
                },
                48_000,
            );
            let all = hits(&p, Sound::ClickTick);
            let accents: Vec<u64> = p
                .events
                .iter()
                .filter(|e| {
                    matches!(
                        e.kind,
                        PhraseKind::Hit {
                            sound: Sound::ClickTick,
                            accent: true,
                            ..
                        }
                    )
                })
                .map(|e| e.at)
                .collect();
            (all, accents)
        };
        let one = |k: u64| 36_000 + k * 4 * 24_000;
        assert_eq!(at(0), (vec![], vec![]));
        assert_eq!(at(1), (vec![one(0)], vec![one(0)]));
        assert_eq!(at(2), (vec![one(0), one(1)], vec![one(0), one(1)]));
        // every beat from 0.5 to the last listening one (5.5): 6 clicks, the ones accented
        let (all, accents) = at(3);
        assert_eq!(all, (0..6).map(|b| 12_000 + b * 24_000).collect::<Vec<_>>());
        assert_eq!(accents, vec![one(0), one(1)]);
    }

    #[test]
    fn synth_palette_phrase_options() {
        let c = content();
        let sr = 48_000;
        let opts = PhraseOptions {
            slow: 0.5,
            dry: true,
            arpeggiate: true,
            reference_root: true,
            loops: 2,
            ..Default::default()
        };
        let p = build(&material(), &c.data.patterns, &c.data.meters, &opts, sr);
        // half speed: 48 000 samples per beat; 2 beats of reference root, 2 loops of 4 beats
        assert_eq!(p.beat_samples, 48_000.0);
        assert_eq!(p.lead_in, 96_000);
        assert_eq!(p.length, 96_000 + 2 * 4 * 48_000);
        // dry: no drums
        assert!(
            p.events
                .iter()
                .all(|e| matches!(e.kind, PhraseKind::Note { .. }))
        );
        // reference root: the key's tonic (E1) first
        assert!(matches!(
            p.events[0].kind,
            PhraseKind::Note { midi: 28, .. }
        ));
        // arpeggio: chord tones a 16th apart (12 000 samples at half speed)
        let chord: Vec<u64> = p
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    PhraseKind::Note {
                        instrument: Instrument::Ep,
                        ..
                    }
                )
            })
            .map(|e| e.at)
            .take(4)
            .collect();
        assert_eq!(chord, vec![96_000, 108_000, 120_000, 132_000]);
        // slow factor is clamped to 0.5
        let slower = build(
            &material(),
            &c.data.patterns,
            &c.data.meters,
            &PhraseOptions { slow: 0.1, ..opts },
            sr,
        );
        assert_eq!(slower.beat_samples, 48_000.0);
        assert_ne!(slower.id, p.id);
    }

    /// Every lesson's first item becomes a phrase; those with notes, chords or a
    /// groove are rendered through the engine: finite, unclipped, not silent.
    #[test]
    fn synth_palette_phrase_from_every_lesson_renders_cleanly() {
        use crate::audio::engine::{Command, EngineCore};
        use crate::exercises::{generate, item_count};
        let c = content();
        let sr = 48_000u32;
        let (mut rendered, mut built) = (0, 0);
        for (_, lesson) in c.lessons() {
            for (k, ex) in lesson.exercises.iter().enumerate() {
                if ex.kind == "multiple_choice" || item_count(ex) == 0 {
                    continue;
                }
                let item = generate(&c, lesson, ex, 0, 1).unwrap();
                let p = build(
                    &item.material,
                    &c.data.patterns,
                    &c.data.meters,
                    &PhraseOptions::default(),
                    sr,
                );
                built += 1;
                assert!(
                    p.events.windows(2).all(|w| w[0].at <= w[1].at),
                    "{}",
                    item.id
                );
                if p.events.is_empty() || k % 2 == 1 {
                    continue;
                }
                let (mut core, mut h) = EngineCore::new(sr, None);
                h.commands.push(Command::SetVolume(1.0)).ok();
                h.commands
                    .push(Command::PlayPhrase {
                        phrase: std::sync::Arc::new(p),
                        delay: 0,
                    })
                    .ok();
                let mut buf = vec![0.0f32; 512 * 2];
                let mut peak = 0.0f32;
                for _ in 0..(sr as usize / 512) {
                    core.process(&mut buf, 2);
                    for s in &buf {
                        assert!(s.is_finite() && s.abs() <= 1.0, "{}: {s}", item.id);
                        peak = peak.max(s.abs());
                    }
                }
                assert!(peak > 0.01, "{}: silent", item.id);
                rendered += 1;
            }
        }
        println!("built {built} phrases, rendered {rendered}");
        assert!(rendered > 50);
    }
}
