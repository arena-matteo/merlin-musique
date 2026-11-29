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
    /// Every offered rate with its bit depth (CR-01, research/08 rules 1–4).
    pub rate_options: Vec<RateOption>,
    /// "Automatica (massima)": highest native rate, else the device default rate.
    pub default_rate: Option<u32>,
    /// `false` when the OS only reports a resampling range (no native list).
    pub native_rates: bool,
}

/// Standard candidate rates (research/08 rule 1).
pub const STANDARD_RATES: [u32; 11] = [
    8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000,
];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RateOption {
    pub rate: u32,
    /// Highest bit depth reported for this rate (read-only information in the UI).
    pub bits: u32,
    pub float: bool,
}

/// Rates a device offers, from what the OS reports for every entry sharing its name.
#[derive(Debug, Clone, PartialEq)]
pub struct RateSet {
    pub options: Vec<RateOption>,
    pub default_rate: Option<u32>,
    pub native: bool,
}

impl RateSet {
    pub fn rates(&self) -> Vec<u32> {
        self.options.iter().map(|o| o.rate).collect()
    }
}

/// Sample formats the capture stream can be built with (`input::open_at`).
pub fn capturable(f: cpal::SampleFormat) -> bool {
    use cpal::SampleFormat as F;
    matches!(f, F::F32 | F::I16 | F::U16 | F::I32)
}

/// A continuous range covering the whole 8–192 kHz span is a software
/// resampler (ALSA plug, PipeWire default), not a hardware capability.
fn is_resampling(r: &cpal::SupportedStreamConfigRange) -> bool {
    r.min_sample_rate() != r.max_sample_rate()
        && r.min_sample_rate() <= STANDARD_RATES[0]
        && r.max_sample_rate() >= STANDARD_RATES[STANDARD_RATES.len() - 1]
}

/// Rules 1–3 of research/08: merge entries, prefer the native list, choose the default.
/// Generic: works only on the ranges the OS reports, never on device names.
pub fn rate_set(ranges: &[cpal::SupportedStreamConfigRange], default_rate: Option<u32>) -> RateSet {
    let ranges: Vec<_> = ranges
        .iter()
        .filter(|r| capturable(r.sample_format()))
        .collect();
    let native: Vec<_> = ranges
        .iter()
        .copied()
        .filter(|r| !is_resampling(r))
        .collect();
    let use_native = native.iter().any(|r| {
        STANDARD_RATES
            .iter()
            .any(|s| (r.min_sample_rate()..=r.max_sample_rate()).contains(s))
    });
    let pool: Vec<_> = if use_native { native } else { ranges };
    let mut options: Vec<RateOption> = Vec::new();
    for &rate in &STANDARD_RATES {
        let best = pool
            .iter()
            .filter(|r| (r.min_sample_rate()..=r.max_sample_rate()).contains(&rate))
            .map(|r| r.sample_format())
            .max_by_key(|f| (f.bits_per_sample(), f.is_float()));
        if let Some(f) = best {
            options.push(RateOption {
                rate,
                bits: f.bits_per_sample(),
                float: f.is_float(),
            });
        }
    }
    let default_rate = if use_native {
        options.last().map(|o| o.rate)
    } else {
        default_rate
            .filter(|d| options.iter().any(|o| o.rate == *d))
            .or_else(|| options.iter().map(|o| o.rate).find(|&r| r == 48_000))
            .or_else(|| options.last().map(|o| o.rate))
    };
    RateSet {
        options,
        default_rate,
        native: use_native,
    }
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

fn collect_info(
    devs: impl Iterator<Item = cpal::Device>,
    default_name: Option<&str>,
    input: bool,
) -> Vec<DeviceInfo> {
    // entries with the same name (ALSA hw + plug) are merged (rule 2)
    let mut by_name: Vec<(String, Vec<cpal::SupportedStreamConfigRange>, Option<u32>)> = Vec::new();
    for d in devs {
        let name = device_name(&d);
        let ranges: Vec<_> = if input {
            d.supported_input_configs()
                .map(|r| r.collect())
                .unwrap_or_default()
        } else {
            d.supported_output_configs()
                .map(|r| r.collect())
                .unwrap_or_default()
        };
        let def = if input {
            d.default_input_config().ok()
        } else {
            d.default_output_config().ok()
        }
        .map(|c| c.sample_rate());
        match by_name.iter_mut().find(|e| e.0 == name) {
            Some(e) => {
                e.1.extend(ranges);
                e.2 = e.2.or(def);
            }
            None => by_name.push((name, ranges, def)),
        }
    }
    by_name
        .into_iter()
        .map(|(name, ranges, def)| {
            let set = rate_set(&ranges, def);
            DeviceInfo {
                is_default: default_name == Some(name.as_str()),
                channels: ranges.iter().map(|r| r.channels()).max().unwrap_or(0),
                sample_rates: set.rates(),
                rate_options: set.options,
                default_rate: set.default_rate,
                native_rates: set.native,
                name,
            }
        })
        .collect()
}

pub fn list_devices() -> DeviceList {
    let host = cpal::default_host();
    let default_out = host.default_output_device().map(|d| device_name(&d));
    let default_in = host.default_input_device().map(|d| device_name(&d));
    let outputs = host
        .output_devices()
        .map(|devs| collect_info(devs, default_out.as_deref(), false))
        .unwrap_or_default();
    let inputs = host
        .input_devices()
        .map(|devs| collect_info(devs, default_in.as_deref(), true))
        .unwrap_or_default();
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

/// Every input entry named `name` (ALSA lists hw and plug entries under one name),
/// or the default input device. Returns the resolved name and the entries.
pub fn input_entries(name: Option<&str>) -> Result<(String, Vec<cpal::Device>), AudioError> {
    let host = cpal::default_host();
    if let Some(name) = name
        && let Ok(devs) = host.input_devices()
    {
        let found: Vec<_> = devs.filter(|d| device_name(d) == name).collect();
        if !found.is_empty() {
            return Ok((name.to_string(), found));
        }
    }
    let d = host
        .default_input_device()
        .ok_or_else(|| AudioError::new(AudioErrorCode::NoInputDevice, "no input device"))?;
    let name = device_name(&d);
    // the default device may share its name with other entries too
    let mut found: Vec<_> = host
        .input_devices()
        .map(|devs| devs.filter(|e| device_name(e) == name).collect())
        .unwrap_or_default();
    if found.is_empty() {
        found.push(d);
    }
    Ok((name, found))
}

/// What one device entry reports: its default config and all supported ranges.
pub struct EntryConfigs {
    pub default: Option<cpal::SupportedStreamConfig>,
    pub ranges: Vec<cpal::SupportedStreamConfigRange>,
    /// Why the ranges could not be read, if they could not.
    pub error: Option<AudioError>,
}

/// Choose the entry and stream config that capture at `rate` (CR-01 rule 4).
/// Entries that support the rate natively win over resampling ones; within an
/// entry the default channel count and format are kept when possible, else the
/// highest bit depth. `None` if no entry supports the rate.
pub fn choose_input_config(
    entries: &[EntryConfigs],
    rate: u32,
    buffer_frames: Option<u32>,
) -> Option<(usize, cpal::StreamConfig, cpal::SampleFormat)> {
    let supports = |r: &cpal::SupportedStreamConfigRange| {
        (r.min_sample_rate()..=r.max_sample_rate()).contains(&rate)
    };
    let pick = |native_only: bool| {
        entries.iter().enumerate().find_map(|(i, e)| {
            let mut cands: Vec<_> = e
                .ranges
                .iter()
                .filter(|r| {
                    supports(r)
                        && capturable(r.sample_format())
                        && (!native_only || !is_resampling(r))
                })
                .collect();
            let (ch, fmt) = e.default.as_ref().map_or((None, None), |d| {
                (Some(d.channels()), Some(d.sample_format()))
            });
            cands.sort_by_key(|r| {
                (
                    Some(r.channels()) != ch,
                    Some(r.sample_format()) != fmt,
                    std::cmp::Reverse(r.sample_format().bits_per_sample()),
                )
            });
            cands.first().map(|r| (i, **r))
        })
    };
    let (i, range) = pick(true).or_else(|| pick(false))?;
    let supported = range.try_with_sample_rate(rate)?;
    let format = supported.sample_format();
    let config = choose_config(supported, &[], buffer_frames);
    Some((i, config, format))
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

    use cpal::SampleFormat as F;
    use cpal::SupportedStreamConfigRange as R;

    const UNKNOWN: cpal::SupportedBufferSize = cpal::SupportedBufferSize::Unknown;

    fn discrete(ch: u16, rates: &[u32], formats: &[F]) -> Vec<R> {
        formats
            .iter()
            .flat_map(|&f| rates.iter().map(move |&r| R::new(ch, r, r, UNKNOWN, f)))
            .collect()
    }

    /// ALSA "plug" entry: continuous, software-resampled range.
    fn plug(ch: u16, f: F) -> R {
        R::new(ch, 4_000, u32::MAX, UNKNOWN, f)
    }

    // Fixtures measured on the owner's machine (research/08, ALSA via cpal 0.18.2)
    fn yeti() -> Vec<R> {
        let mut v = discrete(2, &[44_100, 48_000], &[F::I16]);
        v.push(plug(2, F::I16));
        v
    }
    fn hda() -> Vec<R> {
        let mut v = discrete(2, &[44_100, 48_000, 96_000, 192_000], &[F::I16, F::I32]);
        v.push(plug(2, F::I32));
        v
    }
    fn webcam() -> Vec<R> {
        let mut v = discrete(1, &[16_000, 24_000, 32_000, 48_000], &[F::I16]);
        v.push(plug(1, F::I16));
        v
    }

    fn rates(set: &RateSet) -> Vec<u32> {
        set.rates()
    }

    #[test]
    fn input_rate_owner_devices_offer_native_lists_with_highest_default() {
        let y = rate_set(&yeti(), Some(44_100));
        assert_eq!(rates(&y), [44_100, 48_000]);
        assert_eq!(y.default_rate, Some(48_000));
        assert!(y.native);
        assert!(y.options.iter().all(|o| o.bits == 16 && !o.float));

        let h = rate_set(&hda(), Some(48_000));
        assert_eq!(rates(&h), [44_100, 48_000, 96_000, 192_000]);
        assert_eq!(h.default_rate, Some(192_000));
        assert_eq!(h.options[0].bits, 32, "highest bit depth is reported");

        // 24 kHz is not a standard candidate rate (rule 1)
        let w = rate_set(&webcam(), Some(48_000));
        assert_eq!(rates(&w), [16_000, 32_000, 48_000]);
        assert_eq!(w.default_rate, Some(48_000));
    }

    #[test]
    fn input_rate_entry_order_does_not_matter() {
        let mut v = yeti();
        v.reverse(); // plug entry first
        assert_eq!(rate_set(&v, Some(44_100)), rate_set(&yeti(), Some(44_100)));
    }

    #[test]
    fn input_rate_resampling_only_device_defaults_to_its_default_rate() {
        // PipeWire / "default" device: only a continuous range
        let set = rate_set(&[plug(2, F::F32)], Some(44_100));
        assert!(!set.native);
        assert_eq!(rates(&set), STANDARD_RATES);
        assert_eq!(set.default_rate, Some(44_100));
        // default rate unknown or unusual → 48 kHz
        assert_eq!(
            rate_set(&[plug(2, F::F32)], Some(12_345)).default_rate,
            Some(48_000)
        );
        assert_eq!(
            rate_set(&[plug(2, F::F32)], None).default_rate,
            Some(48_000)
        );
    }

    #[test]
    fn input_rate_coreaudio_style_native_list() {
        // CoreAudio reports AvailableNominalSampleRates as discrete entries
        let set = rate_set(
            &discrete(1, &[44_100, 48_000, 88_200, 96_000], &[F::F32]),
            Some(48_000),
        );
        assert_eq!(rates(&set), [44_100, 48_000, 88_200, 96_000]);
        assert_eq!(set.default_rate, Some(96_000));
        assert!(set.options.iter().all(|o| o.bits == 32 && o.float));
    }

    #[test]
    fn input_rate_wasapi_shared_mode_single_rate() {
        let set = rate_set(&discrete(2, &[48_000], &[F::F32]), Some(48_000));
        assert_eq!(rates(&set), [48_000]);
        assert_eq!(set.default_rate, Some(48_000));
        assert!(set.native);
    }

    #[test]
    fn input_rate_narrow_continuous_range_counts_as_native() {
        let set = rate_set(&[R::new(2, 32_000, 96_000, UNKNOWN, F::I16)], Some(48_000));
        assert!(set.native);
        assert_eq!(rates(&set), [32_000, 44_100, 48_000, 88_200, 96_000]);
        assert_eq!(set.default_rate, Some(96_000));
    }

    #[test]
    fn input_rate_ignores_formats_the_stream_cannot_capture() {
        let set = rate_set(&discrete(2, &[48_000, 96_000], &[F::I24]), Some(48_000));
        assert!(set.options.is_empty());
        assert_eq!(set.default_rate, None);
    }

    fn entry(def_rate: u32, f: F, ranges: Vec<R>) -> EntryConfigs {
        EntryConfigs {
            default: Some(cpal::SupportedStreamConfig::new(2, def_rate, UNKNOWN, f)),
            ranges,
            error: None,
        }
    }

    #[test]
    fn input_rate_config_prefers_native_entry_over_plug() {
        // plug entry listed first, hw entry second (same device name)
        let entries = [
            entry(48_000, F::I16, vec![plug(2, F::I16)]),
            entry(44_100, F::I16, discrete(2, &[44_100, 48_000], &[F::I16])),
        ];
        let (i, cfg, f) = choose_input_config(&entries, 48_000, Some(512)).unwrap();
        assert_eq!((i, cfg.sample_rate, f), (1, 48_000, F::I16));
        assert_eq!(cfg.buffer_size, cpal::BufferSize::Fixed(512));
        // a rate the hardware lacks goes through the resampling entry
        let (i, cfg, _) = choose_input_config(&entries, 16_000, None).unwrap();
        assert_eq!((i, cfg.sample_rate), (0, 16_000));
        assert_eq!(cfg.buffer_size, cpal::BufferSize::Default);
    }

    #[test]
    fn input_rate_config_keeps_default_format_and_refuses_unknown_rates() {
        let entries = [entry(48_000, F::I16, hda())];
        let (_, _, f) = choose_input_config(&entries, 192_000, None).unwrap();
        assert_eq!(f, F::I16, "default format kept even if I32 exists");
        let only_hw = [entry(
            48_000,
            F::I16,
            discrete(2, &[44_100, 48_000], &[F::I16]),
        )];
        assert!(choose_input_config(&only_hw, 96_000, None).is_none());
    }

    #[test]
    fn listing_devices_never_panics() {
        // CI machines may have no audio hardware at all: listing must still succeed
        let l = list_devices();
        assert!(!l.host.is_empty());
    }
}
