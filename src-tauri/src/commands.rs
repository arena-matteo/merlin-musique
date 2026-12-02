//! Tauri commands and events — thin layer over the core modules.

use crate::audio::devices::{self, AudioError, DeviceList};
use crate::audio::engine::Command;
use crate::audio::input::AudioInput;
use crate::audio::output::{AudioOutput, OutputStatus};
use crate::audio::synth::Sound;
use crate::logging::{self, Logger, Source, UiEvent};
use crate::sequencer::SeqParams;
use crate::storage::{self, DataDir, Settings};
use serde::Serialize;
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::State;

pub struct AppState {
    pub data: DataDir,
    pub settings: Mutex<Settings>,
    pub logger: Arc<Logger>,
    pub output: AudioOutput,
    pub input: AudioInput,
    pub exercises: crate::exercises::runtime::Runtime,
    pub learner: Mutex<storage::learner::Learner>,
    pub midi: crate::midi::Midi,
}

/// Error returned to the UI: a stable code plus a human-readable detail.
#[derive(Debug, Serialize)]
pub struct CmdError {
    pub code: &'static str,
    pub detail: String,
}

impl CmdError {
    pub fn new(code: &'static str, detail: impl ToString) -> Self {
        Self {
            code,
            detail: detail.to_string(),
        }
    }
}

type CmdResult<T> = Result<T, CmdError>;

/// Audio errors keep their actionable code for the UI banner.
#[derive(Debug, Serialize)]
pub struct AudioCmdError {
    pub code: devices::AudioErrorCode,
    pub detail: String,
}

impl From<AudioError> for AudioCmdError {
    fn from(e: AudioError) -> Self {
        Self {
            code: e.code,
            detail: e.detail,
        }
    }
}

type AudioResult<T> = Result<T, AudioCmdError>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub data_dir: PathBuf,
    pub portable: bool,
    pub logs_dir: PathBuf,
    pub session: String,
}

#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        data_dir: state.data.path.clone(),
        portable: state.data.portable,
        logs_dir: state.data.logs(),
        session: state.logger.session().to_string(),
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> CmdResult<Settings> {
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .map_err(|e| CmdError::new("state_poisoned", e))
}

/// Replace settings; every changed leaf is logged as `settings.change`.
#[tauri::command]
pub fn update_settings(state: State<'_, AppState>, settings: Settings) -> CmdResult<Settings> {
    let new = settings.sanitized();
    let mut guard = state
        .settings
        .lock()
        .map_err(|e| CmdError::new("state_poisoned", e))?;
    for (path, from, to) in storage::settings_diff(&guard, &new) {
        state.logger.info(
            Source::Storage,
            "settings.change",
            json!({"path": path, "from": from, "to": to}),
        );
    }
    if let Err(e) = storage::save_settings(&state.data, &new) {
        state.logger.error(
            Source::Storage,
            "settings.save_error",
            json!({"error": e.to_string()}),
        );
        return Err(CmdError::new("settings_save_failed", e));
    }
    state.logger.set_level(new.log_level);
    let audio_changed = guard.audio.output_device != new.audio.output_device
        || guard.audio.buffer_frames != new.audio.buffer_frames;
    let input_changed = guard.audio.input_device != new.audio.input_device
        || guard.audio.input_rates != new.audio.input_rates;
    *guard = new.clone();
    drop(guard);
    // a new input device or rate reopens the running input stream (CR-01 rule 4)
    if input_changed
        && state.input.is_open()
        && let Err(e) = state
            .input
            .start(new.audio.input_device.as_deref(), &new.audio.input_rates)
    {
        state.logger.error(
            Source::Audio,
            "tuner.reopen_error",
            json!({"code": e.code, "detail": e.detail}),
        );
    }
    // rhythm with the microphone (S7b): a changed profile applies at once
    if state.input.onset().is_some() {
        let cfg = new
            .mic
            .profile(new.audio.input_device.as_deref())
            .onset_config();
        if state.input.onset() != Some(cfg) {
            state.input.set_onset(Some(cfg));
        }
    }
    if audio_changed
        && state.output.status().open
        && let Err(e) = state
            .output
            .reopen(new.audio.output_device.as_deref(), new.audio.buffer_frames)
    {
        state.logger.error(
            Source::Audio,
            "audio.reopen_error",
            json!({"code": e.code, "detail": e.detail}),
        );
    }
    Ok(new)
}

#[tauri::command]
pub fn log_ui_events(state: State<'_, AppState>, events: Vec<UiEvent>) -> usize {
    state.logger.ingest_ui(events)
}

/// Open the data or logs folder in the system file manager.
///
/// The path is resolved here, never taken from the UI, so the window needs no
/// `opener:allow-open-path` scope (the portable data folder sits next to the
/// executable, which `$EXE` does not cover on Linux).
#[tauri::command]
pub fn open_data_folder(state: State<'_, AppState>, which: String) -> CmdResult<()> {
    let path = match which.as_str() {
        "data" => state.data.path.clone(),
        "logs" => state.data.logs(),
        _ => return Err(CmdError::new("invalid_folder", which)),
    };
    tauri_plugin_opener::open_path(&path, None::<&str>)
        .map_err(|e| CmdError::new("open_failed", e))?;
    state.logger.info(
        Source::Core,
        "settings.open_folder",
        json!({"which": which}),
    );
    Ok(())
}

/// Write a zip of the last `days` days of logs to `dest` (chosen by the user in a save dialog).
#[tauri::command]
pub fn export_logs(
    state: State<'_, AppState>,
    dest: PathBuf,
    days: Option<i64>,
) -> CmdResult<usize> {
    state.logger.flush();
    let today = time::OffsetDateTime::now_utc().date();
    let days = days
        .unwrap_or(logging::KEEP_DAYS)
        .clamp(1, logging::KEEP_DAYS);
    match logging::export_logs(&state.data.logs(), &dest, today, days) {
        Ok(n) => {
            state.logger.info(
                Source::Storage,
                "logs.export",
                json!({"files": n, "days": days, "dest": dest.display().to_string()}),
            );
            Ok(n)
        }
        Err(e) => {
            state.logger.error(
                Source::Storage,
                "logs.export_error",
                json!({"error": e.to_string()}),
            );
            Err(CmdError::new("logs_export_failed", e))
        }
    }
}

// ---------------------------------------------------------------- audio

fn audio_send(state: &AppState, cmd: Command, what: &str) -> AudioResult<()> {
    let (device, buffer) = {
        let s = state
            .settings
            .lock()
            .map_err(|_| AudioError::new(devices::AudioErrorCode::Backend, "state poisoned"))?;
        (s.audio.output_device.clone(), s.audio.buffer_frames)
    };
    state
        .output
        .send(device.as_deref(), buffer, cmd)
        .map_err(|e| {
            state.logger.error(
                Source::Audio,
                "audio.command_error",
                json!({"command": what, "code": e.code, "detail": e.detail}),
            );
            e.into()
        })
}

fn checked(state: &AppState, params: &SeqParams) -> AudioResult<()> {
    params.validate().map_err(|e| {
        state.logger.warn(
            Source::Audio,
            "metronome.invalid_params",
            json!({"error": e.to_string()}),
        );
        AudioCmdError {
            code: devices::AudioErrorCode::UnsupportedConfig,
            detail: e.to_string(),
        }
    })
}

#[tauri::command]
pub fn list_audio_devices(state: State<'_, AppState>) -> DeviceList {
    let list = devices::list_devices();
    state.logger.debug(
        Source::Audio,
        "audio.devices",
        json!({"host": list.host, "outputs": list.outputs.iter().map(|d| &d.name).collect::<Vec<_>>(),
               "inputs": list.inputs.iter().map(|d| &d.name).collect::<Vec<_>>()}),
    );
    list
}

#[tauri::command]
pub fn audio_status(state: State<'_, AppState>) -> OutputStatus {
    state.output.status()
}

#[tauri::command]
pub fn metronome_start(state: State<'_, AppState>, params: SeqParams) -> AudioResult<()> {
    checked(&state, &params)?;
    audio_send(&state, Command::SetParams(params), "set_params")?;
    // short delay so the first click is not cut by a partially rendered block
    let delay = state.output.sample_rate().unwrap_or(48_000) / 20;
    audio_send(&state, Command::Start { delay }, "start")?;
    state.logger.info(
        Source::Audio,
        "metronome.start",
        serde_json::to_value(params).unwrap_or_default(),
    );
    Ok(())
}

#[tauri::command]
pub fn metronome_stop(state: State<'_, AppState>) -> AudioResult<()> {
    if !state.output.status().open {
        return Ok(());
    }
    audio_send(&state, Command::Stop, "stop")?;
    state
        .logger
        .info(Source::Audio, "metronome.stop", json!({}));
    Ok(())
}

#[tauri::command]
pub fn metronome_set_params(state: State<'_, AppState>, params: SeqParams) -> AudioResult<()> {
    checked(&state, &params)?;
    if !state.output.status().open {
        return Ok(());
    }
    audio_send(&state, Command::SetParams(params), "set_params")
}

#[tauri::command]
pub fn audio_set_volume(state: State<'_, AppState>, volume: f32) -> AudioResult<()> {
    if !state.output.status().open {
        return Ok(());
    }
    audio_send(&state, Command::SetVolume(volume), "set_volume")
}

#[tauri::command]
pub fn audio_preview(
    state: State<'_, AppState>,
    sound: Sound,
    gain: Option<f32>,
) -> AudioResult<()> {
    audio_send(
        &state,
        Command::Preview {
            sound,
            gain: gain.unwrap_or(0.8),
        },
        "preview",
    )
}

// ---------------------------------------------------------------- presets

#[tauri::command]
pub fn list_presets(state: State<'_, AppState>) -> CmdResult<storage::Presets> {
    storage::load_presets(&state.data).map_err(|e| CmdError::new("presets_load_failed", e))
}

#[tauri::command]
pub fn save_preset(
    state: State<'_, AppState>,
    preset: storage::MetronomePreset,
) -> CmdResult<storage::Presets> {
    if preset.name.trim().is_empty() || preset.name.len() > 60 {
        return Err(CmdError::new("preset_name_invalid", "1-60 characters"));
    }
    preset
        .params
        .validate()
        .map_err(|e| CmdError::new("preset_params_invalid", e))?;
    let name = preset.name.trim().to_string();
    let r = storage::upsert_preset(&state.data, preset)
        .map_err(|e| CmdError::new("presets_save_failed", e))?;
    state
        .logger
        .info(Source::Storage, "preset.save", json!({"name": name}));
    Ok(r)
}

#[tauri::command]
pub fn delete_preset(state: State<'_, AppState>, name: String) -> CmdResult<storage::Presets> {
    let r = storage::delete_preset(&state.data, &name)
        .map_err(|e| CmdError::new("presets_save_failed", e))?;
    state
        .logger
        .info(Source::Storage, "preset.delete", json!({"name": name}));
    Ok(r)
}

// ---------------------------------------------------------------- microphone hits (S7b)

/// Listen for hits on the selected input (rhythm exercises, calibration): opens the
/// input if needed and applies the device's hit profile. Returns the profile.
#[tauri::command]
pub fn mic_rhythm_open(state: State<'_, AppState>) -> AudioResult<storage::MicRhythmProfile> {
    let (device, rates, profile) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.audio.input_device.clone(),
                s.audio.input_rates.clone(),
                s.mic.profile(s.audio.input_device.as_deref()),
            )
        })
        .unwrap_or_default();
    if !state.input.is_open() {
        state.input.start(device.as_deref(), &rates).map_err(|e| {
            state.logger.error(
                Source::Audio,
                "mic.open_error",
                json!({"code": e.code, "detail": e.detail}),
            );
            AudioCmdError::from(e)
        })?;
    }
    state.input.set_onset(Some(profile.onset_config()));
    state.logger.info(
        Source::Audio,
        "mic.rhythm_open",
        json!({"device": device, "preset": profile.preset, "lowHz": profile.low_hz, "highHz": profile.high_hz,
               "minDb": profile.min_db, "latencyMs": profile.latency_ms, "levelCalibrated": profile.level_calibrated,
               "latencyCalibrated": profile.latency_calibrated}),
    );
    Ok(profile)
}

/// Ear answers from the microphone (S8, AC14): open the input and track the notes sung
/// or played (`range`: voice | guitar | bass | keys). Notes arrive as "note" events on
/// the tuner channel; the view groups them into answer slots.
#[tauri::command]
pub fn answer_input_open(
    state: State<'_, AppState>,
    range: String,
) -> AudioResult<crate::audio::note_track::RangePreset> {
    let mic_min_db = state
        .settings
        .lock()
        .map(|s| s.mic.profile(s.audio.input_device.as_deref()))
        .ok()
        .filter(|p| p.level_calibrated)
        .map(|p| p.min_db);
    let preset = crate::audio::note_track::range_preset(&range).ok_or_else(|| {
        AudioCmdError::from(crate::audio::devices::AudioError::new(
            crate::audio::devices::AudioErrorCode::Backend,
            format!("unknown range preset {range}"),
        ))
    })?;
    let (device, rates) = state
        .settings
        .lock()
        .map(|s| (s.audio.input_device.clone(), s.audio.input_rates.clone()))
        .unwrap_or_default();
    if !state.input.is_open() {
        state.input.start(device.as_deref(), &rates).map_err(|e| {
            state.logger.error(
                Source::Audio,
                "answer_input.open_error",
                json!({"code": e.code, "detail": e.detail}),
            );
            AudioCmdError::from(e)
        })?;
    }
    let mut cfg = crate::audio::note_track::TrackConfig::new(preset);
    // an instrument reuses the minimum level calibrated for this microphone (S7b)
    if range != "voice" {
        cfg.min_db = mic_min_db;
    }
    state.input.set_note_track(Some(cfg));
    state.logger.info(
        Source::Audio,
        "answer_input.open",
        json!({"device": device, "range": range, "lowMidi": preset.low_midi, "highMidi": preset.high_midi, "minDb": cfg.min_db}),
    );
    Ok(preset)
}

/// Stop tracking notes; the input closes unless rhythm hits still use it.
#[tauri::command]
pub fn answer_input_close(state: State<'_, AppState>) {
    if state.input.note_track().is_some() {
        state.input.set_note_track(None);
        if state.input.onset().is_none() {
            state.input.stop();
        }
        state
            .logger
            .info(Source::Audio, "answer_input.close", json!({}));
    }
}

/// Stop listening for hits and close the input.
#[tauri::command]
pub fn mic_rhythm_close(state: State<'_, AppState>) {
    if state.input.onset().is_some() {
        state.input.set_onset(None);
        if state.input.note_track().is_none() {
            state.input.stop();
        }
        state
            .logger
            .info(Source::Audio, "mic.rhythm_close", json!({}));
    }
}

/// Calibration: measure the room noise or the hits for `ms` on the open input.
#[tauri::command]
pub fn mic_measure(
    state: State<'_, AppState>,
    kind: crate::audio::input::MeasureKind,
    ms: f64,
    noise_db: Option<Vec<f32>>,
) -> AudioResult<crate::audio::input::Measurement> {
    let ms = ms.clamp(500.0, 15_000.0);
    let m = state
        .input
        .measure(kind, ms, noise_db.unwrap_or_default())
        .map_err(|e| {
            state.logger.warn(
                Source::Audio,
                "mic.measure_error",
                json!({"kind": kind_name(kind), "code": e.code, "detail": e.detail}),
            );
            AudioCmdError::from(e)
        })?;
    state.logger.info(
        Source::Audio,
        "mic.measure",
        json!({"kind": kind_name(kind), "ms": ms, "noiseDb": m.noise_db, "hits": m.hits_db.len(), "hitPeaksDb": m.hit_peaks_db}),
    );
    Ok(m)
}

fn kind_name(k: crate::audio::input::MeasureKind) -> &'static str {
    match k {
        crate::audio::input::MeasureKind::Noise => "noise",
        crate::audio::input::MeasureKind::Hits => "hits",
    }
}

/// Calibration: trigger band and minimum level from the measured noise and hits.
#[tauri::command]
pub fn mic_suggest(
    state: State<'_, AppState>,
    noise_db: Vec<f32>,
    hits_db: Vec<Vec<f32>>,
) -> CmdResult<crate::audio::onset::Suggestion> {
    let s = crate::audio::onset::suggest(&noise_db, &hits_db)
        .ok_or_else(|| CmdError::new("no_hits", "no hits were heard"))?;
    state.logger.info(
        Source::Core,
        "mic.suggestion",
        json!({"lowHz": s.low_hz, "highHz": s.high_hz, "minDb": s.min_db, "marginDb": s.margin_db, "usable": s.usable, "hits": hits_db.len(), "noiseDb": noise_db, "hitsDb": hits_db}),
    );
    Ok(s)
}

// ---------------------------------------------------------------- tuner

#[tauri::command]
pub fn tuner_start(state: State<'_, AppState>) -> AudioResult<()> {
    let (device, rates) = state
        .settings
        .lock()
        .map(|s| (s.audio.input_device.clone(), s.audio.input_rates.clone()))
        .unwrap_or_default();
    state.input.start(device.as_deref(), &rates).map_err(|e| {
        state.logger.error(
            Source::Audio,
            "tuner.start_error",
            json!({"code": e.code, "detail": e.detail}),
        );
        AudioCmdError::from(e)
    })?;
    state.logger.info(Source::Audio, "tuner.start", json!({}));
    Ok(())
}

#[tauri::command]
pub fn tuner_stop(state: State<'_, AppState>) {
    if state.input.is_open() {
        state.input.stop();
        state.logger.info(Source::Audio, "tuner.stop", json!({}));
    }
}

/// Reference tone for a string: `seconds` = None holds until `tuner_stop_tone`.
#[tauri::command]
pub fn tuner_reference_tone(
    state: State<'_, AppState>,
    freq: f32,
    seconds: Option<f32>,
) -> AudioResult<()> {
    if !(20.0..=2_000.0).contains(&freq) {
        return Err(AudioCmdError {
            code: devices::AudioErrorCode::UnsupportedConfig,
            detail: "frequency out of range".into(),
        });
    }
    let sr = state.output.sample_rate().unwrap_or(48_000) as f32;
    let hold = seconds
        .map(|s| (s.clamp(0.1, 30.0) * sr) as u32)
        .unwrap_or(u32::MAX);
    audio_send(
        &state,
        Command::Tone {
            freq,
            gain: 0.7,
            hold,
        },
        "tone",
    )?;
    state.logger.info(
        Source::Audio,
        "tuner.reference_tone",
        json!({"freq": freq, "seconds": seconds}),
    );
    Ok(())
}

#[tauri::command]
pub fn tuner_stop_tone(state: State<'_, AppState>) -> AudioResult<()> {
    if state.output.status().open {
        audio_send(&state, Command::StopTone, "stop_tone")?;
    }
    Ok(())
}

// ---- lessons and exercise items (Phase 3 S2) ---------------------------------------

impl AppState {
    /// Lesson attempts (load, items, answers, completion) with their log events.
    pub fn lessons(&self) -> crate::exercises::session::Lessons<'_> {
        crate::exercises::session::Lessons {
            rt: &self.exercises,
            learner: &self.learner,
            logger: &self.logger,
            data: &self.data,
        }
    }
}

fn exercise_cmd_err(e: crate::exercises::GenError) -> CmdError {
    CmdError::new("exercise_error", e.0)
}

/// Levels, units and lessons of a module with the learner's progress.
#[tauri::command]
pub fn module_outline(
    state: State<'_, AppState>,
    module: String,
) -> CmdResult<crate::exercises::session::ModuleOutline> {
    state.lessons().outline(&module).map_err(exercise_cmd_err)
}

/// Feedback messages of the content (code → it/en text with `{placeholders}`).
#[tauri::command]
pub fn feedback_messages(
    state: State<'_, AppState>,
) -> CmdResult<std::collections::BTreeMap<String, crate::exercises::content::Localized>> {
    state
        .exercises
        .content()
        .map(|c| c.feedback.clone())
        .map_err(exercise_cmd_err)
}

/// Open a lesson: its exercises plus a fresh salt, so every attempt gets new items.
#[tauri::command]
pub fn lesson_load(
    state: State<'_, AppState>,
    lesson_id: String,
) -> CmdResult<crate::exercises::LessonView> {
    let salt = uuid::Uuid::new_v4().as_u64_pair().0;
    state
        .lessons()
        .load(&lesson_id, salt)
        .map_err(exercise_cmd_err)
}

#[tauri::command]
pub fn item_next(
    state: State<'_, AppState>,
    lesson_id: String,
    exercise_id: String,
    index: u32,
    salt: String,
    variant: Option<u32>,
    help: Option<u8>,
) -> CmdResult<crate::exercises::Item> {
    let salt = u64::from_str_radix(&salt, 16).map_err(|e| CmdError::new("bad_salt", e))?;
    state
        .lessons()
        .next_with(
            &lesson_id,
            &exercise_id,
            index,
            salt,
            variant.unwrap_or(0),
            help.unwrap_or(0).min(3),
        )
        .map_err(exercise_cmd_err)
}

/// Guided practice (addendum l): play options of an item from its own root — the
/// candidates before answering, or the given and the right one after a mistake.
#[tauri::command]
pub fn item_listen(
    state: State<'_, AppState>,
    item_id: String,
    options: Vec<String>,
    why: String,
) -> AudioResult<PhraseInfo> {
    let backend = |detail: String| AudioCmdError {
        code: devices::AudioErrorCode::Backend,
        detail,
    };
    let item = state.exercises.item(&item_id).map_err(|e| backend(e.0))?;
    let content = state.exercises.content().map_err(|e| backend(e.0))?;
    let m = crate::exercises::help::listen_material(&item, &content.data, &options)
        .map_err(|e| backend(e.0))?;
    play_material(
        &state,
        &m,
        &Default::default(),
        "ear.listen",
        json!({"itemId": item.id, "options": options, "why": why}),
    )
}

/// Play an item at another tempo (the toolbar BPM during a lesson): playback and
/// scoring of that item follow the new tempo. Returns the updated item.
#[tauri::command]
pub fn item_tempo(
    state: State<'_, AppState>,
    item_id: String,
    bpm: f64,
) -> CmdResult<crate::exercises::Item> {
    let (item, from) = state
        .exercises
        .set_tempo(&item_id, bpm)
        .map_err(exercise_cmd_err)?;
    state.logger.info(
        Source::Core,
        "exercise.tempo",
        json!({"itemId": item_id, "from": (from * 10.0).round() / 10.0, "to": bpm}),
    );
    Ok(item)
}

/// Skip a singing item ("Non posso cantare ora", D-06): neither right nor wrong.
#[tauri::command]
pub fn item_skip(state: State<'_, AppState>, item_id: String, reason: String) -> CmdResult<()> {
    state
        .lessons()
        .skip(&item_id, &reason)
        .map_err(exercise_cmd_err)
}

/// Score an answer, append it to attempts.jsonl and reschedule the item's skill (FSRS).
#[tauri::command]
pub fn item_answer(
    state: State<'_, AppState>,
    item_id: String,
    answer: crate::exercises::UserAnswer,
    elapsed_ms: Option<f64>,
    help: Option<u8>,
) -> CmdResult<crate::exercises::score::Score> {
    let ctx = state
        .settings
        .lock()
        .map(|s| crate::exercises::score::ScoreContext::from_settings(&s))
        .unwrap_or_default();
    state
        .lessons()
        .answer_with(
            &item_id,
            &answer,
            elapsed_ms,
            &ctx,
            help.unwrap_or(0).min(3),
        )
        .map_err(exercise_cmd_err)
}

/// Record the end of a lesson attempt in progress.json (best result kept).
#[tauri::command]
pub fn lesson_complete(
    state: State<'_, AppState>,
    lesson_id: String,
    accuracy: f64,
    passed: bool,
) -> CmdResult<storage::learner::LessonProgress> {
    state
        .lessons()
        .complete(&lesson_id, accuracy, passed)
        .map_err(|e| CmdError::new("progress_save_failed", e))
}

/// Skill keys to review now: due FSRS items plus recently missed ones (max 10).
#[tauri::command]
pub fn review_queue(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    let attempts = storage::learner::read_attempts(&state.data).unwrap_or_default();
    let l = state
        .learner
        .lock()
        .map_err(|e| CmdError::new("state_poisoned", e))?;
    let q = storage::learner::review_queue(
        &l.review,
        &attempts,
        time::OffsetDateTime::now_utc(),
        storage::learner::REVIEW_SESSION_MAX,
    );
    state
        .logger
        .debug(Source::Core, "review.queue", json!({"size": q.len()}));
    Ok(q)
}

// ---- exercise playback (Phase 3 S5) ---------------------------------------------------

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhraseInfo {
    pub id: u64,
    pub beat_ms: f64,
    pub lead_in_ms: f64,
    pub length_ms: f64,
}

/// Build and start a phrase; the UI gets its timing and, on the `audio` event,
/// `phrase_started` with the core-clock time of its first sample.
fn play_material(
    state: &AppState,
    material: &crate::exercises::Material,
    opts: &crate::audio::phrase::PhraseOptions,
    what: &str,
    log: serde_json::Value,
) -> AudioResult<PhraseInfo> {
    let content = state.exercises.content().map_err(|e| AudioCmdError {
        code: devices::AudioErrorCode::Backend,
        detail: e.0,
    })?;
    // open the output first: the phrase is timed in samples of the device rate
    audio_send(state, Command::StopPhrase, "phrase_stop")?;
    let sr = state.output.status().sample_rate.unwrap_or(48_000);
    let phrase = crate::audio::phrase::build(
        material,
        &content.data.patterns,
        &content.data.meters,
        opts,
        sr,
    );
    let ms = |s: f64| s / sr as f64 * 1000.0;
    let info = PhraseInfo {
        id: phrase.id,
        beat_ms: ms(phrase.beat_samples),
        lead_in_ms: ms(phrase.lead_in as f64),
        length_ms: ms(phrase.length as f64),
    };
    let mut data = json!({"phraseId": info.id, "events": phrase.events.len(),
               "slow": opts.slow, "dry": opts.dry, "arpeggiate": opts.arpeggiate,
               "referenceRoot": opts.reference_root, "rhythm": opts.rhythm,
               "leadInMs": info.lead_in_ms.round(), "lengthMs": info.length_ms.round()});
    if let (Some(d), serde_json::Value::Object(extra)) = (data.as_object_mut(), log) {
        d.extend(extra);
    }
    state.logger.info(Source::Audio, what, data);
    audio_send(
        state,
        Command::PlayPhrase {
            phrase: std::sync::Arc::new(phrase),
            delay: sr / 20, // 50 ms so the first note is never cut
        },
        what,
    )?;
    Ok(info)
}

/// Play an item's material (notes, chords, groove) with the palette voices.
#[tauri::command]
pub fn phrase_play(
    state: State<'_, AppState>,
    item_id: String,
    options: Option<crate::audio::phrase::PhraseOptions>,
) -> AudioResult<PhraseInfo> {
    let item = state.exercises.item(&item_id).map_err(|e| AudioCmdError {
        code: devices::AudioErrorCode::Backend,
        detail: e.0,
    })?;
    let opts = options.unwrap_or_default();
    play_material(
        &state,
        &item.material,
        &opts,
        "phrase.play",
        json!({"itemId": item.id}),
    )
}

/// Latency calibration (S7): `clicks` woodblock clicks at `bpm`, no count-in.
#[tauri::command]
pub fn calibration_play(
    state: State<'_, AppState>,
    bpm: f64,
    clicks: u32,
) -> AudioResult<PhraseInfo> {
    let clicks = clicks.clamp(4, 32);
    let mut m = crate::exercises::Material {
        bpm: Some(bpm.clamp(60.0, 140.0)),
        meter: Some("4-4".into()),
        bars: Some(clicks.div_ceil(4)),
        ..Default::default()
    };
    m.set(
        "onsetsBeats",
        (0..clicks).map(|k| k as f64).collect::<Vec<_>>(),
    );
    m.set("playRhythm", true);
    play_material(
        &state,
        &m,
        &Default::default(),
        "latency.calibration_play",
        json!({"bpm": m.bpm, "clicks": clicks}),
    )
}

#[tauri::command]
pub fn phrase_stop(state: State<'_, AppState>) -> AudioResult<()> {
    if state.output.status().open {
        audio_send(&state, Command::StopPhrase, "phrase_stop")?;
        state.logger.info(Source::Audio, "phrase.stop", json!({}));
    }
    Ok(())
}

// ---- MIDI input, clock and latency calibration (Phase 3 S6) -------------------------------

#[tauri::command]
pub fn midi_list(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    let ports = crate::midi::list_ports().map_err(|e| CmdError::new("midi_unavailable", e))?;
    state
        .logger
        .debug(Source::Midi, "midi.ports", json!({"ports": ports}));
    Ok(ports)
}

/// Open a MIDI input (`None` = first port) and remember it in the settings.
#[tauri::command]
pub fn midi_open(state: State<'_, AppState>, port: Option<String>) -> CmdResult<String> {
    let name = state.midi.open(port.as_deref()).map_err(|e| {
        state.logger.error(
            Source::Midi,
            "midi.open_error",
            json!({"port": port, "error": e}),
        );
        CmdError::new("midi_open_failed", e)
    })?;
    if let Ok(mut s) = state.settings.lock()
        && s.midi.input_device.as_deref() != Some(name.as_str())
    {
        s.midi.input_device = Some(name.clone());
        let _ = storage::save_settings(&state.data, &s);
    }
    Ok(name)
}

#[tauri::command]
pub fn midi_close(state: State<'_, AppState>) {
    state.midi.close();
}

/// The core clock (ms), for mapping webview `performance.now()` to Rust time.
#[tauri::command]
pub fn clock_now() -> f64 {
    crate::clock::mono_ms()
}

/// Tap along clicks: the median offset becomes the latency of `source`
/// ("midi" → MIDI latency, anything else → keyboard/mouse tap latency).
#[tauri::command]
pub fn latency_calibrate(
    state: State<'_, AppState>,
    source: String,
    clicks_ms: Vec<f64>,
    taps_ms: Vec<f64>,
) -> CmdResult<crate::exercises::rhythm::Calibration> {
    let cal = crate::exercises::rhythm::calibrate(&clicks_ms, &taps_ms).map_err(|e| {
        state.logger.warn(
            Source::Core,
            "latency.calibration_refused",
            json!({"source": source, "taps": taps_ms.len(), "reason": e}),
        );
        CmdError::new("calibration_refused", e)
    })?;
    let mut s = state
        .settings
        .lock()
        .map_err(|e| CmdError::new("state_poisoned", e))?;
    let value = cal.latency_ms.clamp(-50.0, 250.0) as f32;
    let (path, old) = if source == "midi" {
        s.midi.latency_calibrated = true;
        (
            "midi.latencyMs".to_string(),
            std::mem::replace(&mut s.midi.latency_ms, value),
        )
    } else if source == "mic" {
        // the microphone of the selected input device (S7b)
        let key = storage::MicSettings::key(s.audio.input_device.as_deref());
        let mut p = s.mic.profile(s.audio.input_device.as_deref());
        let old = std::mem::replace(&mut p.latency_ms, value);
        p.latency_calibrated = true;
        s.mic.rhythm.insert(key.clone(), p);
        (format!("mic.rhythm.{key}.latencyMs"), old)
    } else {
        s.audio.input_latency_calibrated = true;
        (
            "audio.inputLatencyMs".to_string(),
            std::mem::replace(&mut s.audio.input_latency_ms, value),
        )
    };
    storage::save_settings(&state.data, &s)
        .map_err(|e| CmdError::new("settings_save_failed", e))?;
    state.logger.info(
        Source::Storage,
        "settings.change",
        json!({"path": path, "from": old, "to": value}),
    );
    state.logger.info(
        Source::Core,
        "latency.calibrated",
        json!({"source": source, "latencyMs": cal.latency_ms, "spreadMs": cal.spread_ms, "matched": cal.matched}),
    );
    Ok(cal)
}
