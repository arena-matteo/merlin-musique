//! MIDI input (D-14) via midir: ports, connection, and full note events timestamped
//! in Rust on the core clock (`clock::mono_ms`), skipping the webview. Rhythm taps are
//! the note-ons; the held-note state (with the CC64 sustain pedal) feeds `activeNotes`
//! of the staff, keyboard and fretboard and is reused by CR-02 (D-26) in Phase 4.

use crate::clock::mono_ms;
use crate::logging::{Logger, Source};
use midir::{Ignore, MidiInput, MidiInputConnection};
use serde::Serialize;
use serde_json::json;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MidiEvent {
    #[serde(rename_all = "camelCase")]
    NoteOn {
        note: u8,
        velocity: u8,
        channel: u8,
        t_ms: f64,
    },
    #[serde(rename_all = "camelCase")]
    NoteOff {
        note: u8,
        velocity: u8,
        channel: u8,
        t_ms: f64,
    },
    /// CC64: `on` when value ≥ 64.
    #[serde(rename_all = "camelCase")]
    Sustain { on: bool, channel: u8, t_ms: f64 },
    #[serde(rename_all = "camelCase")]
    ControlChange {
        controller: u8,
        value: u8,
        channel: u8,
        t_ms: f64,
    },
}

/// Parse one MIDI message (running status is resolved by the OS drivers / midir).
/// Note-on with velocity 0 is a note-off. System and other messages are ignored.
pub fn parse(bytes: &[u8], t_ms: f64) -> Option<MidiEvent> {
    let (&status, data) = bytes.split_first()?;
    let channel = status & 0x0F;
    match (status & 0xF0, data) {
        (0x90, [note, vel, ..]) if *vel > 0 => Some(MidiEvent::NoteOn {
            note: note & 0x7F,
            velocity: vel & 0x7F,
            channel,
            t_ms,
        }),
        (0x90, [note, _, ..]) | (0x80, [note, _, ..]) => Some(MidiEvent::NoteOff {
            note: note & 0x7F,
            velocity: data.get(1).copied().unwrap_or(0) & 0x7F,
            channel,
            t_ms,
        }),
        (0xB0, [64, value, ..]) => Some(MidiEvent::Sustain {
            on: *value >= 64,
            channel,
            t_ms,
        }),
        (0xB0, [controller, value, ..]) => Some(MidiEvent::ControlChange {
            controller: controller & 0x7F,
            value: value & 0x7F,
            channel,
            t_ms,
        }),
        _ => None,
    }
}

/// Notes sounding now: held keys plus keys released while the sustain pedal is down.
#[derive(Debug, Clone)]
pub struct HeldNotes {
    held: [bool; 128],
    sustained: [bool; 128],
    pedal: bool,
}

impl Default for HeldNotes {
    fn default() -> Self {
        Self {
            held: [false; 128],
            sustained: [false; 128],
            pedal: false,
        }
    }
}

impl HeldNotes {
    pub fn apply(&mut self, e: &MidiEvent) {
        match *e {
            MidiEvent::NoteOn { note, .. } => {
                self.held[note as usize] = true;
                self.sustained[note as usize] = false;
            }
            MidiEvent::NoteOff { note, .. } => {
                self.held[note as usize] = false;
                if self.pedal {
                    self.sustained[note as usize] = true;
                }
            }
            MidiEvent::Sustain { on, .. } => {
                self.pedal = on;
                if !on {
                    self.sustained = [false; 128];
                }
            }
            MidiEvent::ControlChange { .. } => {}
        }
    }

    /// Sounding notes, low to high.
    pub fn active(&self) -> Vec<u8> {
        (0..128u8)
            .filter(|n| self.held[*n as usize] || self.sustained[*n as usize])
            .collect()
    }
}

/// What the UI receives on the `midi` event.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UiMidiEvent {
    #[serde(rename_all = "camelCase")]
    Event {
        event: MidiEvent,
        active: Vec<u8>,
    },
    #[serde(rename_all = "camelCase")]
    Opened {
        port: String,
    },
    Closed,
    Error {
        detail: String,
    },
}

pub type MidiEmit = Arc<dyn Fn(UiMidiEvent) + Send + Sync>;

pub fn list_ports() -> Result<Vec<String>, String> {
    let input = MidiInput::new("Merlin Musique").map_err(|e| e.to_string())?;
    Ok(input
        .ports()
        .iter()
        .filter_map(|p| input.port_name(p).ok())
        .collect())
}

pub struct Midi {
    conn: Mutex<Option<(String, MidiInputConnection<()>)>>,
    logger: Arc<Logger>,
    emit: MidiEmit,
}

impl Midi {
    pub fn new(logger: Arc<Logger>, emit: MidiEmit) -> Self {
        Self {
            conn: Mutex::new(None),
            logger,
            emit,
        }
    }

    pub fn port(&self) -> Option<String> {
        self.conn.lock().ok()?.as_ref().map(|c| c.0.clone())
    }

    /// Open a port by name (or the first port); replaces any open port.
    pub fn open(&self, name: Option<&str>) -> Result<String, String> {
        self.close();
        let mut input = MidiInput::new("Merlin Musique").map_err(|e| e.to_string())?;
        input.ignore(Ignore::All);
        let ports = input.ports();
        let port = ports
            .iter()
            .find(|p| name.is_none_or(|n| input.port_name(p).ok().as_deref() == Some(n)))
            .ok_or_else(|| format!("MIDI port not found: {}", name.unwrap_or("(any)")))?;
        let port_name = input.port_name(port).map_err(|e| e.to_string())?;
        let emit = self.emit.clone();
        let logger = self.logger.clone();
        let state = Arc::new(Mutex::new(HeldNotes::default()));
        let conn = input
            .connect(
                port,
                "merlin-musique-in",
                move |_stamp, bytes, _| {
                    // timestamp on the core clock as soon as the message arrives
                    let t = mono_ms();
                    let Some(e) = parse(bytes, t) else { return };
                    let active = match state.lock() {
                        Ok(mut s) => {
                            s.apply(&e);
                            s.active()
                        }
                        Err(_) => Vec::new(),
                    };
                    if let MidiEvent::NoteOn { note, velocity, .. } = e {
                        logger.debug(
                            Source::Midi,
                            "midi.note_on",
                            json!({"note": note, "velocity": velocity}),
                        );
                    }
                    emit(UiMidiEvent::Event { event: e, active });
                },
                (),
            )
            .map_err(|e| e.to_string())?;
        self.logger
            .info(Source::Midi, "midi.open", json!({"port": port_name}));
        (self.emit)(UiMidiEvent::Opened {
            port: port_name.clone(),
        });
        if let Ok(mut g) = self.conn.lock() {
            *g = Some((port_name.clone(), conn));
        }
        Ok(port_name)
    }

    pub fn close(&self) {
        let old = self.conn.lock().ok().and_then(|mut g| g.take());
        if let Some((name, c)) = old {
            c.close();
            self.logger
                .info(Source::Midi, "midi.close", json!({"port": name}));
            (self.emit)(UiMidiEvent::Closed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_events_parse_notes_pedal_and_controllers() {
        assert_eq!(
            parse(&[0x92, 60, 100], 5.0),
            Some(MidiEvent::NoteOn {
                note: 60,
                velocity: 100,
                channel: 2,
                t_ms: 5.0
            })
        );
        // note-on with velocity 0 is a note-off
        assert_eq!(
            parse(&[0x90, 60, 0], 6.0),
            Some(MidiEvent::NoteOff {
                note: 60,
                velocity: 0,
                channel: 0,
                t_ms: 6.0
            })
        );
        assert_eq!(
            parse(&[0x8F, 61, 40], 7.0),
            Some(MidiEvent::NoteOff {
                note: 61,
                velocity: 40,
                channel: 15,
                t_ms: 7.0
            })
        );
        assert_eq!(
            parse(&[0xB0, 64, 127], 1.0),
            Some(MidiEvent::Sustain {
                on: true,
                channel: 0,
                t_ms: 1.0
            })
        );
        assert_eq!(
            parse(&[0xB0, 64, 10], 1.0),
            Some(MidiEvent::Sustain {
                on: false,
                channel: 0,
                t_ms: 1.0
            })
        );
        assert_eq!(
            parse(&[0xB1, 1, 90], 1.0),
            Some(MidiEvent::ControlChange {
                controller: 1,
                value: 90,
                channel: 1,
                t_ms: 1.0
            })
        );
        assert_eq!(parse(&[0xF8], 1.0), None, "clock");
        assert_eq!(parse(&[0xE0, 0, 64], 1.0), None, "pitch bend ignored");
        assert_eq!(parse(&[0x90, 60], 1.0), None, "truncated");
        assert_eq!(parse(&[], 1.0), None);
        let j = serde_json::to_value(parse(&[0x90, 60, 99], 2.5).unwrap()).unwrap();
        assert_eq!(
            j,
            serde_json::json!({"type": "note_on", "note": 60, "velocity": 99, "channel": 0, "tMs": 2.5})
        );
    }

    #[test]
    fn midi_events_held_notes_follow_the_sustain_pedal() {
        let mut h = HeldNotes::default();
        let e = |b: &[u8]| parse(b, 0.0).unwrap();
        h.apply(&e(&[0x90, 60, 90]));
        h.apply(&e(&[0x90, 64, 90]));
        assert_eq!(h.active(), vec![60, 64]);
        h.apply(&e(&[0xB0, 64, 127]));
        h.apply(&e(&[0x80, 60, 0]));
        assert_eq!(h.active(), vec![60, 64], "pedal keeps the released note");
        h.apply(&e(&[0x90, 67, 90]));
        h.apply(&e(&[0x90, 60, 80])); // re-struck while sustained
        h.apply(&e(&[0xB0, 64, 0]));
        assert_eq!(h.active(), vec![60, 64, 67]);
        h.apply(&e(&[0x80, 64, 0]));
        h.apply(&e(&[0x90, 67, 0]));
        assert_eq!(h.active(), vec![60]);
    }

    #[test]
    fn midi_ports_can_be_listed_without_hardware() {
        // CI machines may have no MIDI system at all: listing must not panic
        let _ = list_ports();
    }

    /// Opens every MIDI input the OS lists for `MIDI_SECONDS` (default 5) and prints
    /// what arrives; play a few notes and the pedal on each device.
    /// `cargo test -- --ignored live_midi_every_port --nocapture`
    #[test]
    #[ignore]
    fn live_midi_every_port() {
        let ports = list_ports().expect("MIDI system");
        println!("ports: {ports:?}");
        let secs: u64 = std::env::var("MIDI_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5);
        let dir = tempfile::tempdir().unwrap();
        let logger = Logger::start(dir.path().to_path_buf(), crate::storage::LogLevel::Debug);
        for p in &ports {
            let seen = Arc::new(Mutex::new(Vec::new()));
            let s2 = seen.clone();
            let midi = Midi::new(
                logger.clone(),
                Arc::new(move |e| s2.lock().unwrap().push(e)),
            );
            match midi.open(Some(p)) {
                Ok(name) => {
                    println!("{name}: listening {secs} s…");
                    std::thread::sleep(std::time::Duration::from_secs(secs));
                    midi.close();
                    let ev = seen.lock().unwrap();
                    let notes = ev
                        .iter()
                        .filter(|e| {
                            matches!(
                                e,
                                UiMidiEvent::Event {
                                    event: MidiEvent::NoteOn { .. },
                                    ..
                                }
                            )
                        })
                        .count();
                    println!("{name}: {} events, {notes} note-ons", ev.len());
                    for e in ev.iter().take(12) {
                        println!("  {}", serde_json::to_string(e).unwrap());
                    }
                }
                Err(e) => println!("{p}: cannot open ({e})"),
            }
        }
    }
}
