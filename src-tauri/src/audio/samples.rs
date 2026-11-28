//! CC0 sample kits (D-09).
//!
//! A kit is a folder with `kit.json` and WAV files. Every entry must declare
//! `license: "CC0-1.0"` and a source URL; anything else is rejected, so no
//! sample with an incompatible licence can ship. Samples are decoded and
//! resampled to the stream rate when the kit is loaded — never in the callback.

use super::synth::Sound;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const ALLOWED_LICENSE: &str = "CC0-1.0";
const MAX_SAMPLE_SECONDS: f32 = 2.0;
const MAX_PLAYING: usize = 24;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KitEntry {
    pub sound: Sound,
    pub file: String,
    pub license: String,
    pub source_url: String,
    pub author: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KitManifest {
    pub name: String,
    pub entries: Vec<KitEntry>,
}

#[derive(Debug, thiserror::Error)]
pub enum KitError {
    #[error("kit manifest: {0}")]
    Manifest(String),
    #[error("entry {file}: licence {license:?} is not {ALLOWED_LICENSE}")]
    License { file: String, license: String },
    #[error("entry {0}: missing source URL")]
    Source(String),
    #[error("entry {file}: {reason}")]
    Wav { file: String, reason: String },
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
}

pub fn validate_manifest(m: &KitManifest) -> Result<(), KitError> {
    if m.entries.is_empty() {
        return Err(KitError::Manifest("no entries".into()));
    }
    for e in &m.entries {
        if e.license != ALLOWED_LICENSE {
            return Err(KitError::License {
                file: e.file.clone(),
                license: e.license.clone(),
            });
        }
        if !(e.source_url.starts_with("https://") || e.source_url.starts_with("http://")) {
            return Err(KitError::Source(e.file.clone()));
        }
        if e.file.contains("..") || e.file.starts_with('/') || e.file.contains('\\') {
            return Err(KitError::Manifest(format!("unsafe path {}", e.file)));
        }
    }
    Ok(())
}

/// Minimal RIFF/WAVE reader: PCM 16/24/32-bit integer or 32-bit float, any channel count (downmixed).
pub fn decode_wav(bytes: &[u8]) -> Result<(Vec<f32>, u32), String> {
    let rd16 = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let rd32 = |b: &[u8], o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".into());
    }
    let mut pos = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = rd32(bytes, pos + 4) as usize;
        let body = pos + 8;
        let end = body
            .checked_add(size)
            .filter(|&e| e <= bytes.len())
            .ok_or("truncated chunk")?;
        if id == b"fmt " {
            if size < 16 {
                return Err("short fmt chunk".into());
            }
            let mut tag = rd16(bytes, body);
            if tag == 0xFFFE && size >= 26 {
                tag = rd16(bytes, body + 24); // WAVE_FORMAT_EXTENSIBLE sub-format
            }
            fmt = Some((
                tag,
                rd16(bytes, body + 2),
                rd32(bytes, body + 4),
                rd16(bytes, body + 14),
            ));
        } else if id == b"data" {
            let (tag, ch, sr, bits) = fmt.ok_or("data before fmt")?;
            let ch = ch.max(1) as usize;
            let bps = (bits / 8) as usize;
            if bps == 0 {
                return Err("invalid bit depth".into());
            }
            let frame = bps * ch;
            let data = &bytes[body..end];
            let frames = data.len() / frame;
            let mut out = Vec::with_capacity(frames);
            for f in 0..frames {
                let mut acc = 0.0f32;
                for c in 0..ch {
                    let o = f * frame + c * bps;
                    let s = match (tag, bits) {
                        (1, 16) => i16::from_le_bytes([data[o], data[o + 1]]) as f32 / 32768.0,
                        (1, 24) => {
                            let v = i32::from_le_bytes([0, data[o], data[o + 1], data[o + 2]]) >> 8;
                            v as f32 / 8_388_608.0
                        }
                        (1, 32) => {
                            i32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]])
                                as f32
                                / 2_147_483_648.0
                        }
                        (3, 32) => {
                            f32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]])
                        }
                        _ => return Err(format!("unsupported format tag {tag} / {bits} bit")),
                    };
                    acc += s;
                }
                out.push(acc / ch as f32);
            }
            return Ok((out, sr));
        }
        pos = end + (size & 1);
    }
    Err("no data chunk".into())
}

/// Linear resampling (adequate for short one-shots).
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let n = ((input.len() as f64) / ratio).floor() as usize;
    (0..n)
        .map(|i| {
            let x = i as f64 * ratio;
            let j = x.floor() as usize;
            let t = (x - j as f64) as f32;
            let a = input[j];
            let b = *input.get(j + 1).unwrap_or(&a);
            a + (b - a) * t
        })
        .collect()
}

pub struct SampleKit {
    pub name: String,
    sounds: Vec<(Sound, Vec<f32>)>,
}

impl SampleKit {
    pub fn from_parts(name: String, sounds: Vec<(Sound, Vec<f32>)>) -> Self {
        Self { name, sounds }
    }

    /// Load and validate a kit folder, resampling to `sample_rate`.
    pub fn load(dir: &Path, sample_rate: u32) -> Result<Self, KitError> {
        let raw = std::fs::read(dir.join("kit.json"))?;
        let m: KitManifest =
            serde_json::from_slice(&raw).map_err(|e| KitError::Manifest(e.to_string()))?;
        validate_manifest(&m)?;
        let mut sounds = Vec::new();
        for e in &m.entries {
            let bytes = std::fs::read(dir.join(&e.file))?;
            let (pcm, sr) = decode_wav(&bytes).map_err(|reason| KitError::Wav {
                file: e.file.clone(),
                reason,
            })?;
            let mut pcm = resample(&pcm, sr, sample_rate);
            pcm.truncate((MAX_SAMPLE_SECONDS * sample_rate as f32) as usize);
            sounds.push((e.sound, pcm));
        }
        Ok(Self {
            name: m.name,
            sounds,
        })
    }

    pub fn index_of(&self, sound: Sound) -> Option<usize> {
        self.sounds.iter().position(|(s, _)| *s == sound)
    }

    fn pcm(&self, idx: usize) -> &[f32] {
        self.sounds
            .get(idx)
            .map(|(_, p)| p.as_slice())
            .unwrap_or(&[])
    }
}

#[derive(Clone, Copy, Default)]
struct Playing {
    idx: usize,
    pos: usize,
    gain: f32,
    active: bool,
}

/// Fixed pool of sample playheads (no allocation).
#[derive(Default)]
pub struct SampleVoices {
    v: [Playing; MAX_PLAYING],
    next: usize,
}

impl SampleVoices {
    pub fn play(&mut self, idx: usize, gain: f32) {
        let slot = self
            .v
            .iter()
            .position(|p| !p.active)
            .unwrap_or(self.next % MAX_PLAYING);
        self.next = self.next.wrapping_add(1);
        self.v[slot] = Playing {
            idx,
            pos: 0,
            gain,
            active: true,
        };
    }

    pub fn silence(&mut self) {
        for p in self.v.iter_mut() {
            p.active = false;
        }
    }

    #[inline]
    pub fn next(&mut self, kit: Option<&SampleKit>) -> f32 {
        let Some(kit) = kit else { return 0.0 };
        let mut s = 0.0;
        for p in self.v.iter_mut().filter(|p| p.active) {
            let pcm = kit.pcm(p.idx);
            if let Some(x) = pcm.get(p.pos) {
                s += x * p.gain;
                p.pos += 1;
            } else {
                p.active = false;
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav16(samples: &[i16], sr: u32, channels: u16) -> Vec<u8> {
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&channels.to_le_bytes());
        b.extend_from_slice(&sr.to_le_bytes());
        b.extend_from_slice(&(sr * 2 * channels as u32).to_le_bytes());
        b.extend_from_slice(&(2 * channels).to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(&data);
        b
    }

    fn entry(license: &str, url: &str) -> KitEntry {
        KitEntry {
            sound: Sound::Kick,
            file: "kick.wav".into(),
            license: license.into(),
            source_url: url.into(),
            author: "someone".into(),
        }
    }

    #[test]
    fn manifest_rejects_non_cc0_and_missing_source() {
        let ok = KitManifest {
            name: "k".into(),
            entries: vec![entry("CC0-1.0", "https://example.org/k")],
        };
        assert!(validate_manifest(&ok).is_ok());
        for lic in ["CC-BY-4.0", "CC-BY-SA-4.0", "proprietary", ""] {
            let m = KitManifest {
                name: "k".into(),
                entries: vec![entry(lic, "https://example.org/k")],
            };
            assert!(
                matches!(validate_manifest(&m), Err(KitError::License { .. })),
                "{lic}"
            );
        }
        let m = KitManifest {
            name: "k".into(),
            entries: vec![entry("CC0-1.0", "")],
        };
        assert!(matches!(validate_manifest(&m), Err(KitError::Source(_))));
        let mut e = entry("CC0-1.0", "https://x");
        e.file = "../secret.wav".into();
        assert!(
            validate_manifest(&KitManifest {
                name: "k".into(),
                entries: vec![e]
            })
            .is_err()
        );
    }

    #[test]
    fn decodes_pcm16_stereo_downmix() {
        let (pcm, sr) = decode_wav(&wav16(&[16384, 0, -16384, -16384], 44_100, 2)).unwrap();
        assert_eq!(sr, 44_100);
        assert_eq!(pcm.len(), 2);
        assert!((pcm[0] - 0.25).abs() < 1e-4);
        assert!((pcm[1] + 0.5).abs() < 1e-4);
        assert!(decode_wav(b"not a wav").is_err());
    }

    #[test]
    fn resampling_preserves_duration() {
        let x = vec![0.5f32; 44_100];
        assert_eq!(resample(&x, 44_100, 48_000).len(), 48_000);
    }

    #[test]
    fn load_kit_from_folder() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("kick.wav"), wav16(&[1000; 4800], 48_000, 1)).unwrap();
        let m = KitManifest {
            name: "test".into(),
            entries: vec![entry("CC0-1.0", "https://example.org/k")],
        };
        std::fs::write(d.path().join("kit.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        let kit = SampleKit::load(d.path(), 48_000).unwrap();
        assert_eq!(kit.index_of(Sound::Kick), Some(0));
        assert_eq!(kit.index_of(Sound::Snare), None);
        let mut v = SampleVoices::default();
        v.play(0, 1.0);
        assert!(v.next(Some(&kit)) > 0.0);
    }
}
