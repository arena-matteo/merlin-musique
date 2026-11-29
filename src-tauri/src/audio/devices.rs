//! Device enumeration, selection and error mapping.

use cpal::traits::{DeviceTrait, HostTrait};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub name: String,
    pub is_default: bool,
    pub channels: u16,
    pub sample_rates: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceList {
    pub host: String,
    pub outputs: Vec<DeviceInfo>,
    pub inputs: Vec<DeviceInfo>,
}

/// Stable error codes shown to the user with an action (SPEC §3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioErrorCode {
    NoOutputDevice,
    NoInputDevice,
    DeviceNotAvailable,
    DeviceBusy,
    PermissionDenied,
    UnsupportedConfig,
    Backend,
}

#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{code:?}: {detail}")]
pub struct AudioError {
    pub code: AudioErrorCode,
    pub detail: String,
}

impl AudioError {
    pub fn new(code: AudioErrorCode, detail: impl ToString) -> Self {
        Self {
            code,
            detail: detail.to_string(),
        }
    }
}

impl From<cpal::Error> for AudioError {
    fn from(e: cpal::Error) -> Self {
        use cpal::ErrorKind as K;
        let code = match e.kind() {
            K::DeviceNotAvailable | K::StreamInvalidated => AudioErrorCode::DeviceNotAvailable,
            K::DeviceBusy => AudioErrorCode::DeviceBusy,
            K::PermissionDenied => AudioErrorCode::PermissionDenied,
            K::UnsupportedConfig | K::InvalidInput => AudioErrorCode::UnsupportedConfig,
            _ => AudioErrorCode::Backend,
        };
        Self::new(code, e)
    }
}

pub fn device_name(d: &cpal::Device) -> String {
    d.description()
        .map(|desc| desc.name().to_string())
        .unwrap_or_else(|_| d.to_string())
}

fn rates(configs: impl Iterator<Item = cpal::SupportedStreamConfigRange>) -> (u16, Vec<u32>) {
    let mut ch = 0;
    let mut out = Vec::new();
    for c in configs {
        ch = ch.max(c.channels());
        for r in [44_100u32, 48_000, 88_200, 96_000] {
            if (c.min_sample_rate()..=c.max_sample_rate()).contains(&r) && !out.contains(&r) {
                out.push(r);
            }
        }
    }
    out.sort_unstable();
    (ch, out)
}

pub fn list_devices() -> DeviceList {
    let host = cpal::default_host();
    let default_out = host.default_output_device().map(|d| device_name(&d));
    let default_in = host.default_input_device().map(|d| device_name(&d));
    let mut outputs = Vec::new();
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            let name = device_name(&d);
            if outputs.iter().any(|o: &DeviceInfo| o.name == name) {
                continue;
            }
            let (channels, sample_rates) =
                d.supported_output_configs().map(rates).unwrap_or_default();
            outputs.push(DeviceInfo {
                is_default: default_out.as_deref() == Some(&name),
                name,
                channels,
                sample_rates,
            });
        }
    }
    let mut inputs = Vec::new();
    if let Ok(devs) = host.input_devices() {
        for d in devs {
            let name = device_name(&d);
            if inputs.iter().any(|o: &DeviceInfo| o.name == name) {
                continue;
            }
            let (channels, sample_rates) =
                d.supported_input_configs().map(rates).unwrap_or_default();
            inputs.push(DeviceInfo {
                is_default: default_in.as_deref() == Some(&name),
                name,
                channels,
                sample_rates,
            });
        }
    }
    DeviceList {
        host: host.id().name().to_string(),
        outputs,
        inputs,
    }
}

/// Find a device by name, falling back to the default one.
pub fn find_output(name: Option<&str>) -> Result<cpal::Device, AudioError> {
    let host = cpal::default_host();
    if let Some(name) = name
        && let Ok(mut devs) = host.output_devices()
        && let Some(d) = devs.find(|d| device_name(d) == name)
    {
        return Ok(d);
    }
    host.default_output_device()
        .ok_or_else(|| AudioError::new(AudioErrorCode::NoOutputDevice, "no output device"))
}

pub fn find_input(name: Option<&str>) -> Result<cpal::Device, AudioError> {
    let host = cpal::default_host();
    if let Some(name) = name
        && let Ok(mut devs) = host.input_devices()
        && let Some(d) = devs.find(|d| device_name(d) == name)
    {
        return Ok(d);
    }
    host.default_input_device()
        .ok_or_else(|| AudioError::new(AudioErrorCode::NoInputDevice, "no input device"))
}

/// Pick a stream config: preferred rate 48 kHz if supported, requested buffer if in range.
/// `None` asks for the device's default buffer (the fallback when a fixed size is refused).
pub fn choose_config(
    default: cpal::SupportedStreamConfig,
    ranges: &[cpal::SupportedStreamConfigRange],
    buffer_frames: Option<u32>,
) -> cpal::StreamConfig {
    let preferred = ranges
        .iter()
        .filter(|r| {
            r.sample_format() == default.sample_format() && r.channels() == default.channels()
        })
        .find_map(|r| r.try_with_sample_rate(48_000))
        .unwrap_or(default);
    let buffer_size = match (buffer_frames, preferred.buffer_size()) {
        (Some(n), cpal::SupportedBufferSize::Range { min, max }) if (*min..=*max).contains(&n) => {
            cpal::BufferSize::Fixed(n)
        }
        // the real range may only be known when the stream is built (ALSA hw devices):
        // callers retry with `None` if this is refused
        (Some(n), cpal::SupportedBufferSize::Unknown) => cpal::BufferSize::Fixed(n),
        _ => cpal::BufferSize::Default,
    };
    cpal::StreamConfig {
        channels: preferred.channels(),
        sample_rate: preferred.sample_rate(),
        buffer_size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_kinds_map_to_actionable_codes() {
        let e: AudioError = cpal::Error::new(cpal::ErrorKind::PermissionDenied).into();
        assert_eq!(e.code, AudioErrorCode::PermissionDenied);
        let e: AudioError = cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable).into();
        assert_eq!(e.code, AudioErrorCode::DeviceNotAvailable);
        let e: AudioError = cpal::Error::new(cpal::ErrorKind::UnsupportedConfig).into();
        assert_eq!(e.code, AudioErrorCode::UnsupportedConfig);
    }

    #[test]
    fn buffer_request_is_honoured_or_left_to_the_device() {
        let cfg = |b| cpal::SupportedStreamConfig::new(2, 48_000, b, cpal::SampleFormat::F32);
        let range = cpal::SupportedBufferSize::Range {
            min: 1024,
            max: 1024,
        };
        // out of range → device default
        let c = choose_config(cfg(range), &[], Some(512));
        assert_eq!(c.buffer_size, cpal::BufferSize::Default);
        let c = choose_config(cfg(range), &[], Some(1024));
        assert_eq!(c.buffer_size, cpal::BufferSize::Fixed(1024));
        // unknown range → try the request (callers fall back to `None` if refused)
        let c = choose_config(cfg(cpal::SupportedBufferSize::Unknown), &[], Some(512));
        assert_eq!(c.buffer_size, cpal::BufferSize::Fixed(512));
        let c = choose_config(cfg(cpal::SupportedBufferSize::Unknown), &[], None);
        assert_eq!(c.buffer_size, cpal::BufferSize::Default);
    }

    #[test]
    fn listing_devices_never_panics() {
        // CI machines may have no audio hardware at all: listing must still succeed
        let l = list_devices();
        assert!(!l.host.is_empty());
    }
}
