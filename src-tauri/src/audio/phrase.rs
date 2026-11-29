//! Phrases: the notes, chords and groove of an exercise item turned into sample-
//! timed events for the engine (Phase 3 S5). Built on a normal thread, handed to the
//! audio callback in an `Arc` and freed back on the event thread (no allocation or
//! free in the callback). Options: dry (no groove), slow (0.5–1×), arpeggiate
//! chords, reference root before the phrase, loops.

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
}

impl Default for PhraseOptions {
    fn default() -> Self {
        Self {
            slow: 1.0,
            dry: false,
            arpeggiate: false,
            reference_root: false,
            loops: 0,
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
    let span = (bars * beats_per_bar).max(content_end);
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
        if !opts.dry {
            groove(m, patterns, meters, base, span, &at, &mut events);
        }
    }
    events.sort_by_key(|e| e.at);
    Phrase {
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        events,
        length: at(lead + loops as f64 * span),
        beat_samples: spb,
        lead_in: at(lead),
    }
}

/// Drum lanes of the backing pattern (or the item's varied lanes) over `span` beats.
fn groove(
    m: &Material,
    patterns: &BTreeMap<String, PatternDef>,
    meters: &BTreeMap<String, MeterDef>,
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
    let mut bar = 0.0;
    while bar < span - 1e-9 {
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
                let t = bar + pulse + frac;
                if t < span - 1e-9 {
                    events.push(PhraseEvent {
                        at: at(base + t),
                        kind: PhraseKind::Hit {
                            sound,
                            gain,
                            accent,
                        },
                    });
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
