//! Data-folder resolution, atomic JSON writes, settings and presets.
//!
//! Resolution order (ARCHITECTURE §6, D-13):
//! 1. `<portable base>/merlin-data/` if writable — the portable base is the
//!    directory of the executable (Windows, Linux), the directory that
//!    contains the `.app` bundle (macOS), or the directory of `$APPIMAGE`.
//! 2. The OS user-data directory supplied by Tauri (`app_data_dir()`).

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub mod learner;
#[cfg(test)]
mod roundtrip;

pub const DATA_DIR_NAME: &str = "merlin-data";
pub const SETTINGS_FILE: &str = "settings.json";
pub const SETTINGS_SCHEMA: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid JSON in {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("no writable data folder (tried {tried:?})")]
    NoWritableDir { tried: Vec<PathBuf> },
}

fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> StorageError + '_ {
    move |source| StorageError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Where the data lives and whether it is the portable location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataDir {
    pub path: PathBuf,
    pub portable: bool,
}

impl DataDir {
    pub fn logs(&self) -> PathBuf {
        self.path.join("logs")
    }
    pub fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

/// Directory next to which the portable `merlin-data` folder is placed.
///
/// `exe` is the running executable, `appimage` the value of `$APPIMAGE` (Linux).
pub fn portable_base(exe: &Path, appimage: Option<&Path>) -> Option<PathBuf> {
    if let Some(image) = appimage {
        return image.parent().map(Path::to_path_buf);
    }
    // macOS bundle: <dir>/Name.app/Contents/MacOS/<exe> → <dir>
    let mut ancestors = exe.ancestors();
    ancestors.next(); // the executable itself
    let macos = ancestors.next();
    let contents = ancestors.next();
    let bundle = ancestors.next();
    if let (Some(m), Some(c), Some(b)) = (macos, contents, bundle)
        && m.file_name().is_some_and(|n| n == "MacOS")
        && c.file_name().is_some_and(|n| n == "Contents")
        && b.extension().is_some_and(|e| e == "app")
    {
        return b.parent().map(Path::to_path_buf);
    }
    exe.parent().map(Path::to_path_buf)
}

/// True if `dir` can be created and a file written and removed inside it.
pub fn is_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".write-probe-{}", std::process::id()));
    let ok = fs::write(&probe, b"ok").is_ok();
    let _ = fs::remove_file(&probe);
    ok
}

/// Resolve the data folder: portable location first, then the OS fallback.
pub fn resolve_data_dir(
    portable_base: Option<&Path>,
    os_fallback: &Path,
) -> Result<DataDir, StorageError> {
    let mut tried = Vec::new();
    if let Some(base) = portable_base {
        let candidate = base.join(DATA_DIR_NAME);
        if is_writable(&candidate) {
            return Ok(DataDir {
                path: candidate,
                portable: true,
            });
        }
        tried.push(candidate);
    }
    if is_writable(os_fallback) {
        return Ok(DataDir {
            path: os_fallback.to_path_buf(),
            portable: false,
        });
    }
    tried.push(os_fallback.to_path_buf());
    Err(StorageError::NoWritableDir { tried })
}

/// Write bytes atomically: temp file in the same directory, fsync, rename.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(io_err(dir))?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "data".into());
    let tmp = dir.join(format!(".{file_name}.tmp-{}", std::process::id()));
    {
        let mut f = fs::File::create(&tmp).map_err(io_err(&tmp))?;
        f.write_all(bytes).map_err(io_err(&tmp))?;
        f.sync_all().map_err(io_err(&tmp))?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        io_err(path)(e)
    })
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), StorageError> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|source| StorageError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    bytes.push(b'\n');
    atomic_write(path, &bytes)
}

/// Read JSON; `Ok(None)` if the file does not exist.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, StorageError> {
    match fs::read(path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|source| StorageError::Json {
                    path: path.to_path_buf(),
                    source,
                })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io_err(path)(e)),
    }
}

// ---------------------------------------------------------------- settings

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    It,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum NoteNaming {
    #[default]
    Solfege,
    Letters,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum InstrumentType {
    #[default]
    Guitar,
    Bass,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Instrument {
    #[serde(rename = "type")]
    pub kind: InstrumentType,
    pub strings: u8,
    pub tuning_id: String,
}

impl Default for Instrument {
    fn default() -> Self {
        Self {
            kind: InstrumentType::Guitar,
            strings: 6,
            tuning_id: "guitar-standard".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioSettings {
    pub output_device: Option<String>,
    pub input_device: Option<String>,
    /// Chosen input sample rate per device name (CR-01); absent = "Automatica (massima)".
    pub input_rates: BTreeMap<String, u32>,
    pub buffer_frames: u32,
    pub output_latency_ms: f32,
    pub input_latency_ms: f32,
    /// the tap latency was measured (first-run calibration, Phase 3 S7)
    pub input_latency_calibrated: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            output_device: None,
            input_device: None,
            input_rates: BTreeMap::new(),
            buffer_frames: 512,
            output_latency_ms: 0.0,
            input_latency_ms: 0.0,
            input_latency_calibrated: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MidiSettings {
    pub input_device: Option<String>,
    pub note_filter: Option<Vec<u8>>,
    pub latency_ms: f32,
    /// the MIDI latency was measured (Phase 3 S7)
    pub latency_calibrated: bool,
}

/// What is played into the microphone in rhythm exercises (owner addendum h, S7b):
/// each preset is a trigger band; calibration refines it per device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum MicPreset {
    #[default]
    Snare,
    /// kick, toms, snare, cymbals: the whole kit
    Drums,
    /// muted strums and ghost notes on the guitar ("chuck")
    MutedGuitar,
    /// ghost notes and muted slaps on the bass
    BassGhost,
    /// hand claps, tapping on a table
    Claps,
    /// band and level set by hand or by calibration
    Custom,
}

impl MicPreset {
    /// Trigger band (Hz) and minimum level (dBFS) before calibration. Design choices
    /// (docs/research/11-mic-onsets.md): the band keeps the attack of the instrument and
    /// leaves out hum, rumble and the sustained low notes.
    pub fn defaults(self) -> (f32, f32, f32) {
        match self {
            MicPreset::Snare => (150.0, 8000.0, -40.0),
            MicPreset::Drums => (40.0, 8000.0, -40.0),
            MicPreset::MutedGuitar => (800.0, 6000.0, -42.0),
            MicPreset::BassGhost => (50.0, 1200.0, -42.0),
            MicPreset::Claps => (700.0, 8000.0, -40.0),
            MicPreset::Custom => (100.0, 8000.0, -42.0),
        }
    }
}

/// Microphone hit settings of one input device (`mic.rhythm[device]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MicRhythmProfile {
    pub preset: MicPreset,
    pub low_hz: f32,
    pub high_hz: f32,
    /// a sound counts as a hit from this level up (dBFS, in the band)
    pub min_db: f32,
    /// room noise measured in the band at calibration (dBFS)
    pub noise_db: Option<f32>,
    /// band and level were measured (calibration step 1–2)
    pub level_calibrated: bool,
    pub latency_ms: f32,
    /// the latency was measured (calibration step 3)
    pub latency_calibrated: bool,
}

impl MicRhythmProfile {
    pub fn of(preset: MicPreset) -> Self {
        let (low_hz, high_hz, min_db) = preset.defaults();
        Self {
            preset,
            low_hz,
            high_hz,
            min_db,
            noise_db: None,
            level_calibrated: false,
            latency_ms: 0.0,
            latency_calibrated: false,
        }
    }

    pub fn onset_config(&self) -> crate::audio::onset::OnsetConfig {
        crate::audio::onset::OnsetConfig {
            low_hz: self.low_hz,
            high_hz: self.high_hz,
            min_db: self.min_db,
            ..Default::default()
        }
    }
}

impl Default for MicRhythmProfile {
    fn default() -> Self {
        Self::of(MicPreset::default())
    }
}

/// Microphone as an input for exercises (S7b: rhythm hits; S8/S9: notes).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MicSettings {
    /// rhythm exercises listen to the microphone too
    pub rhythm_enabled: bool,
    /// per input device name ("" = the system default input)
    pub rhythm: BTreeMap<String, MicRhythmProfile>,
}

impl MicSettings {
    pub fn key(device: Option<&str>) -> String {
        device.unwrap_or("").to_string()
    }

    /// Profile of a device (preset defaults when it was never set up).
    pub fn profile(&self, device: Option<&str>) -> MicRhythmProfile {
        self.rhythm
            .get(&Self::key(device))
            .cloned()
            .unwrap_or_default()
    }
}

/// Ear exercises (S9): where melody/harmony answers come from and which instrument
/// plays into the microphone (its range preset for note tracking).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EarSettings {
    /// screen | midi | voice | instrument
    pub answer_source: String,
    /// guitar | bass | keys (instrument through the microphone)
    pub instrument: String,
    /// guided practice (addendum l): help level per exercise group
    /// ("interval_identify:P5,P8"), the same fading rule as "find the one"
    pub help: BTreeMap<String, FindOneHelp>,
}

impl Default for EarSettings {
    fn default() -> Self {
        Self {
            answer_source: "screen".into(),
            instrument: "guitar".into(),
            help: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MsRange {
    pub min: f32,
    pub max: f32,
}

/// Laid-back / pushed offsets (D-08); defaults from STYLE_GUIDE [C-41].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FeelSettings {
    pub laid_back_ms: MsRange,
    pub pushed_ms: MsRange,
}

impl Default for FeelSettings {
    fn default() -> Self {
        Self {
            laid_back_ms: MsRange {
                min: 10.0,
                max: 30.0,
            },
            pushed_ms: MsRange {
                min: -25.0,
                max: -10.0,
            },
        }
    }
}

/// How the rhythm exercises say the time (S7, docs/research/10-counting-aloud.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CountingStyle {
    /// "1 e & a"
    #[default]
    Numbers,
    /// "ta ka di mi"
    Takadimi,
    /// "ta ka", "ta ki ta" groups
    Konnakol,
    /// Italian words ("dón-do-la")
    WordsIt,
    /// English words ("pine-ap-ple")
    WordsEn,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CountingSettings {
    pub style: CountingStyle,
    /// say the count along with clicks before each tap exercise
    pub count_along: bool,
    /// show the rhythm's notes on the staff in read-and-tap and listen-and-repeat
    pub show_notes: bool,
    /// find the one, fading help per meter id (owner addendum 2026-11-30e)
    pub find_one_help: BTreeMap<String, FindOneHelp>,
}

/// Help level of "find the one" for one meter: 3 = most help … 0 = none. `streak`
/// counts passed items in a row (> 0) or failed ones (< 0) at this level.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FindOneHelp {
    pub level: u8,
    pub streak: i8,
}

impl Default for FindOneHelp {
    fn default() -> Self {
        Self {
            level: 3,
            streak: 0,
        }
    }
}

impl Default for CountingSettings {
    fn default() -> Self {
        Self {
            style: CountingStyle::default(),
            count_along: true,
            show_notes: true,
            find_one_help: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub schema: u32,
    pub language: Language,
    pub theme: Theme,
    pub note_naming: NoteNaming,
    pub instrument: Instrument,
    pub audio: AudioSettings,
    pub midi: MidiSettings,
    pub feel: FeelSettings,
    pub counting: CountingSettings,
    pub mic: MicSettings,
    pub ear: EarSettings,
    pub a4_hz: f32,
    pub daily_goal_xp: u32,
    pub reduced_motion: bool,
    pub log_level: LogLevel,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema: SETTINGS_SCHEMA,
            language: Language::default(),
            theme: Theme::default(),
            note_naming: NoteNaming::default(),
            instrument: Instrument::default(),
            audio: AudioSettings::default(),
            midi: MidiSettings::default(),
            feel: FeelSettings::default(),
            counting: CountingSettings::default(),
            mic: MicSettings::default(),
            ear: EarSettings::default(),
            a4_hz: 440.0,
            daily_goal_xp: 20,
            reduced_motion: false,
            log_level: LogLevel::default(),
        }
    }
}

impl Settings {
    /// Clamp values into the ranges allowed by the spec.
    pub fn sanitized(mut self) -> Self {
        self.schema = SETTINGS_SCHEMA;
        self.a4_hz = self.a4_hz.clamp(430.0, 450.0).round();
        self.audio.buffer_frames = self.audio.buffer_frames.clamp(128, 1024);
        if !crate::exercises::answer_input::SOURCES.contains(&self.ear.answer_source.as_str()) {
            self.ear.answer_source = "screen".into();
        }
        if !["guitar", "bass", "keys"].contains(&self.ear.instrument.as_str()) {
            self.ear.instrument = "guitar".into();
        }
        self.audio
            .input_rates
            .retain(|_, r| crate::audio::devices::STANDARD_RATES.contains(r));
        for h in self.ear.help.values_mut() {
            h.level = h.level.min(3);
            h.streak = h.streak.clamp(-2, 2);
        }
        for h in self.counting.find_one_help.values_mut() {
            h.level = h.level.min(3);
            h.streak = h.streak.clamp(-2, 2);
        }
        for p in self.mic.rhythm.values_mut() {
            p.low_hz = p.low_hz.clamp(20.0, 16000.0);
            p.high_hz = p.high_hz.clamp(p.low_hz * 1.5, 20000.0);
            p.min_db = p.min_db.clamp(-80.0, -3.0);
            p.latency_ms = p.latency_ms.clamp(-50.0, 250.0);
        }
        if !matches!(self.daily_goal_xp, 10 | 20 | 30 | 50) {
            self.daily_goal_xp = 20;
        }
        self
    }
}

/// Upgrade an older settings document to the current schema.
pub fn migrate_settings(mut raw: serde_json::Value) -> serde_json::Value {
    let schema = raw.get("schema").and_then(|v| v.as_u64()).unwrap_or(0);
    if schema == 0
        && let Some(obj) = raw.as_object_mut()
    {
        // Pre-release drafts stored the A4 reference as "a4".
        if let Some(a4) = obj.remove("a4") {
            obj.entry("a4Hz").or_insert(a4);
        }
        obj.insert("schema".into(), SETTINGS_SCHEMA.into());
    }
    raw
}

/// Load settings; a missing file gives defaults, a corrupt one is kept aside
/// as `settings.json.corrupt` and replaced by defaults.
pub fn load_settings(dir: &DataDir) -> Result<(Settings, Option<String>), StorageError> {
    let path = dir.file(SETTINGS_FILE);
    match read_json::<serde_json::Value>(&path) {
        Ok(None) => Ok((Settings::default(), None)),
        Ok(Some(raw)) => match serde_json::from_value::<Settings>(migrate_settings(raw)) {
            Ok(s) => Ok((s.sanitized(), None)),
            Err(e) => {
                let _ = fs::rename(&path, dir.file("settings.json.corrupt"));
                Ok((Settings::default(), Some(e.to_string())))
            }
        },
        Err(StorageError::Json { source, .. }) => {
            let _ = fs::rename(&path, dir.file("settings.json.corrupt"));
            Ok((Settings::default(), Some(source.to_string())))
        }
        Err(e) => Err(e),
    }
}

pub fn save_settings(dir: &DataDir, settings: &Settings) -> Result<(), StorageError> {
    write_json(&dir.file(SETTINGS_FILE), settings)
}

/// Flattened `path → value` pairs that differ between two settings, for the activity log.
pub fn settings_diff(
    old: &Settings,
    new: &Settings,
) -> Vec<(String, serde_json::Value, serde_json::Value)> {
    fn walk(
        prefix: &str,
        a: &serde_json::Value,
        b: &serde_json::Value,
        out: &mut Vec<(String, serde_json::Value, serde_json::Value)>,
    ) {
        match (a, b) {
            (serde_json::Value::Object(x), serde_json::Value::Object(y)) => {
                let mut keys: Vec<&String> = x.keys().chain(y.keys()).collect();
                keys.sort();
                keys.dedup();
                for k in keys {
                    let p = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    let null = serde_json::Value::Null;
                    walk(
                        &p,
                        x.get(k).unwrap_or(&null),
                        y.get(k).unwrap_or(&null),
                        out,
                    );
                }
            }
            _ if a != b => out.push((prefix.to_string(), a.clone(), b.clone())),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let a = serde_json::to_value(old).unwrap_or_default();
    let b = serde_json::to_value(new).unwrap_or_default();
    walk("", &a, &b, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn portable_base_plain_exe() {
        let exe = Path::new("/opt/mm/merlin-musique");
        assert_eq!(portable_base(exe, None), Some(PathBuf::from("/opt/mm")));
    }

    #[test]
    fn portable_base_macos_bundle_is_dir_containing_app() {
        let exe = Path::new("/Users/a/Music/Merlin Musique.app/Contents/MacOS/merlin-musique");
        assert_eq!(
            portable_base(exe, None),
            Some(PathBuf::from("/Users/a/Music"))
        );
    }

    #[test]
    fn portable_base_appimage_uses_image_dir() {
        let exe = Path::new("/tmp/.mount_xyz/usr/bin/merlin-musique");
        let img = Path::new("/home/u/Apps/Merlin.AppImage");
        assert_eq!(
            portable_base(exe, Some(img)),
            Some(PathBuf::from("/home/u/Apps"))
        );
    }

    #[test]
    fn resolve_prefers_portable_when_writable() {
        let base = tempdir().unwrap();
        let os = tempdir().unwrap();
        let d = resolve_data_dir(Some(base.path()), os.path()).unwrap();
        assert!(d.portable);
        assert_eq!(d.path, base.path().join(DATA_DIR_NAME));
    }

    #[cfg(unix)]
    #[test]
    fn resolve_falls_back_when_portable_not_writable() {
        use std::os::unix::fs::PermissionsExt;
        let base = tempdir().unwrap();
        fs::set_permissions(base.path(), fs::Permissions::from_mode(0o555)).unwrap();
        let root_ignores_bits = is_writable(&base.path().join("probe"));
        let os = tempdir().unwrap();
        let fallback = os.path().join("app-data");
        let d = resolve_data_dir(Some(base.path()), &fallback).unwrap();
        fs::set_permissions(base.path(), fs::Permissions::from_mode(0o755)).unwrap();
        if root_ignores_bits {
            return; // running as root: permission bits are not enforced
        }
        assert!(!d.portable);
        assert_eq!(d.path, fallback);
    }

    #[test]
    fn resolve_uses_fallback_without_portable_base() {
        let os = tempdir().unwrap();
        let d = resolve_data_dir(None, os.path()).unwrap();
        assert!(!d.portable);
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_temp() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("a.json");
        atomic_write(&p, b"one").unwrap();
        atomic_write(&p, b"two").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"two");
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn settings_roundtrip_and_defaults() {
        let dir = tempdir().unwrap();
        let d = DataDir {
            path: dir.path().to_path_buf(),
            portable: true,
        };
        let (s, warn) = load_settings(&d).unwrap();
        assert!(warn.is_none());
        assert_eq!(s, Settings::default());
        let mut s2 = s.clone();
        s2.a4_hz = 442.0;
        s2.note_naming = NoteNaming::Letters;
        s2.counting.find_one_help.insert(
            "7-8-223".into(),
            FindOneHelp {
                level: 2,
                streak: -1,
            },
        );
        save_settings(&d, &s2).unwrap();
        assert_eq!(load_settings(&d).unwrap().0, s2);
    }

    #[test]
    fn corrupt_settings_are_kept_aside() {
        let dir = tempdir().unwrap();
        let d = DataDir {
            path: dir.path().to_path_buf(),
            portable: true,
        };
        fs::write(d.file(SETTINGS_FILE), b"{not json").unwrap();
        let (s, warn) = load_settings(&d).unwrap();
        assert_eq!(s, Settings::default());
        assert!(warn.is_some());
        assert!(d.file("settings.json.corrupt").exists());
    }

    #[test]
    fn sanitize_clamps_ranges() {
        let s = Settings {
            a4_hz: 470.0,
            daily_goal_xp: 7,
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.a4_hz, 450.0);
        assert_eq!(s.daily_goal_xp, 20);
        let mut s = Settings::default();
        s.counting.find_one_help.insert(
            "4-4".into(),
            FindOneHelp {
                level: 9,
                streak: 40,
            },
        );
        let h = s.sanitized().counting.find_one_help["4-4"];
        assert_eq!((h.level, h.streak), (3, 2));
    }

    #[test]
    fn migrate_schema0_renames_a4() {
        let raw = serde_json::json!({"a4": 432.0});
        let m = migrate_settings(raw);
        assert_eq!(m["a4Hz"], 432.0);
        assert_eq!(m["schema"], 1);
    }

    #[test]
    fn input_rate_settings_are_per_device_and_sanitized() {
        // settings written before CR-01 have no inputRates: defaults to Automatica everywhere
        let old =
            serde_json::json!({"schema": 1, "audio": {"inputDevice": "Yeti", "bufferFrames": 512}});
        let s: Settings = serde_json::from_value(migrate_settings(old)).unwrap();
        assert!(s.audio.input_rates.is_empty());
        let mut s = s;
        s.audio.input_rates.insert("Yeti".into(), 44_100);
        s.audio.input_rates.insert("Broken".into(), 12_345); // not a standard rate
        let s = s.sanitized();
        assert_eq!(s.audio.input_rates.len(), 1);
        assert_eq!(s.audio.input_rates["Yeti"], 44_100);
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["audio"]["inputRates"]["Yeti"], 44_100);
        // the change is logged as settings.change with the device in the path
        let d = settings_diff(&Settings::default(), &s);
        assert!(
            d.iter()
                .any(|(p, _, to)| p == "audio.inputRates.Yeti" && to == 44_100)
        );
    }

    #[test]
    fn diff_lists_changed_leaves() {
        let a = Settings::default();
        let b = Settings {
            a4_hz: 441.0,
            ..Settings::default()
        };
        let d = settings_diff(&a, &b);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].0, "a4Hz");
    }
}

// ---------------------------------------------------------------- presets

pub const PRESETS_FILE: &str = "presets.json";
pub const MAX_PRESETS: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetronomePreset {
    pub name: String,
    pub params: crate::sequencer::SeqParams,
    pub volume: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Presets {
    pub schema: u32,
    pub metronome: Vec<MetronomePreset>,
}

impl Default for Presets {
    fn default() -> Self {
        Self {
            schema: 1,
            metronome: Vec::new(),
        }
    }
}

pub fn load_presets(dir: &DataDir) -> Result<Presets, StorageError> {
    Ok(read_json(&dir.file(PRESETS_FILE))?.unwrap_or_default())
}

/// Insert or replace (by case-insensitive name) a preset and persist.
pub fn upsert_preset(dir: &DataDir, preset: MetronomePreset) -> Result<Presets, StorageError> {
    let mut p = load_presets(dir)?;
    let name = preset.name.trim().to_string();
    let preset = MetronomePreset {
        name: name.clone(),
        ..preset
    };
    match p
        .metronome
        .iter_mut()
        .find(|x| x.name.to_lowercase() == name.to_lowercase())
    {
        Some(existing) => *existing = preset,
        None => {
            p.metronome.push(preset);
            if p.metronome.len() > MAX_PRESETS {
                p.metronome.remove(0);
            }
        }
    }
    write_json(&dir.file(PRESETS_FILE), &p)?;
    Ok(p)
}

pub fn delete_preset(dir: &DataDir, name: &str) -> Result<Presets, StorageError> {
    let mut p = load_presets(dir)?;
    p.metronome
        .retain(|x| x.name.to_lowercase() != name.to_lowercase());
    write_json(&dir.file(PRESETS_FILE), &p)?;
    Ok(p)
}

#[cfg(test)]
mod preset_tests {
    use super::*;
    use crate::sequencer::SeqParams;

    #[test]
    fn presets_roundtrip_upsert_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let d = DataDir {
            path: dir.path().to_path_buf(),
            portable: true,
        };
        assert!(load_presets(&d).unwrap().metronome.is_empty());
        let mut params = SeqParams::with_meter(96.0, 7, 8);
        params.swing = 0.6;
        upsert_preset(
            &d,
            MetronomePreset {
                name: " Funk 7/8 ".into(),
                params,
                volume: 0.7,
            },
        )
        .unwrap();
        let p = upsert_preset(
            &d,
            MetronomePreset {
                name: "funk 7/8".into(),
                params: SeqParams::default(),
                volume: 0.5,
            },
        )
        .unwrap();
        assert_eq!(
            p.metronome.len(),
            1,
            "same name (case-insensitive) replaces"
        );
        assert_eq!(load_presets(&d).unwrap(), p);
        assert!(delete_preset(&d, "FUNK 7/8").unwrap().metronome.is_empty());
    }
}
