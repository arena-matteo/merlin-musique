//! Merlin Musique core: audio engine, DSP, sequencer, storage and logging.
//! Module map: see `docs/ARCHITECTURE.md` §3.

pub mod audio;
pub mod clock;
pub mod commands;
pub mod dsp;
pub mod exercises;
pub mod logging;
pub mod midi;
pub mod review;
pub mod sequencer;
pub mod storage;
pub mod theory;

use commands::AppState;
use logging::{Logger, Source};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Emitter, Manager};

/// Resolve the data folder for this run (portable first, OS fallback).
fn data_dir(app: &tauri::AppHandle) -> Result<storage::DataDir, storage::StorageError> {
    let exe = std::env::current_exe().ok();
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let base = exe
        .as_deref()
        .and_then(|e| storage::portable_base(e, appimage.as_deref()));
    let fallback = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("merlin-musique"));
    storage::resolve_data_dir(base.as_deref(), &fallback)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data = data_dir(app.handle())?;
            let (settings, settings_warning) = storage::load_settings(&data)?;
            let logger = Logger::start(data.logs(), settings.log_level);
            logging::install_panic_hook(logger.clone());
            logging::install_tracing(logger.clone());
            logger.info(
                Source::Core,
                "app.start",
                json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "os": std::env::consts::OS,
                    "arch": std::env::consts::ARCH,
                    "dataDir": data.path.display().to_string(),
                    "portable": data.portable,
                    "logLevel": settings.log_level,
                }),
            );
            if let Some(w) = settings_warning {
                logger.warn(
                    Source::Storage,
                    "settings.corrupt_reset",
                    json!({"error": w}),
                );
            }
            let handle = app.handle().clone();
            let output = audio::output::AudioOutput::new(
                logger.clone(),
                std::sync::Arc::new(move |ev| {
                    let _ = handle.emit("audio", ev);
                }),
            );
            let handle = app.handle().clone();
            let input = audio::input::AudioInput::new(
                logger.clone(),
                std::sync::Arc::new(move |ev| {
                    let _ = handle.emit("tuner", ev);
                }),
            );
            // bundled content (tauri.conf.json resources); dev builds fall back to the repo
            let content_dir = app
                .path()
                .resource_dir()
                .map(|d| d.join("content"))
                .ok()
                .filter(|d| d.join("manifest.json").is_file())
                .unwrap_or_else(exercises::content::repo_content_dir);
            let exercises = exercises::runtime::Runtime::load(&content_dir);
            match exercises.content() {
                Ok(c) => logger.info(
                    Source::Core,
                    "content.load",
                    json!({"dir": content_dir.display().to_string(), "contentVersion": c.manifest.content_version,
                           "lessons": c.lesson_index.len(), "generators": c.generators.len()}),
                ),
                Err(e) => logger.error(
                    Source::Core,
                    "content.load_error",
                    json!({"dir": content_dir.display().to_string(), "error": e.0}),
                ),
            }
            let (learner, learner_warnings) = storage::learner::Learner::load(&data)?;
            for w in learner_warnings {
                logger.warn(Source::Storage, "learner.file_reset", json!({"warning": w}));
            }
            logger.info(
                Source::Storage,
                "learner.load",
                json!({"lessons": learner.progress.lessons.len(), "reviewItems": learner.review.items.len(),
                       "xp": learner.profile.xp_total}),
            );
            let handle = app.handle().clone();
            let midi = midi::Midi::new(
                logger.clone(),
                std::sync::Arc::new(move |ev| {
                    let _ = handle.emit("midi", ev);
                }),
            );
            // reopen the MIDI input chosen last time, if it is still connected
            if let Some(port) = settings.midi.input_device.clone()
                && let Err(e) = midi.open(Some(&port))
            {
                logger.warn(Source::Midi, "midi.reopen_failed", json!({"port": port, "error": e}));
            }
            app.manage(AppState {
                midi,
                learner: Mutex::new(learner),
                exercises,
                data,
                settings: Mutex::new(settings),
                logger,
                output,
                input,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::get_settings,
            commands::update_settings,
            commands::log_ui_events,
            commands::export_logs,
            commands::open_data_folder,
            commands::list_audio_devices,
            commands::audio_status,
            commands::metronome_start,
            commands::metronome_stop,
            commands::metronome_set_params,
            commands::audio_set_volume,
            commands::audio_preview,
            commands::list_presets,
            commands::save_preset,
            commands::delete_preset,
            commands::tuner_start,
            commands::tuner_stop,
            commands::tuner_reference_tone,
            commands::tuner_stop_tone,
            commands::module_outline,
            commands::calibration_play,
            commands::feedback_messages,
            commands::lesson_load,
            commands::item_next,
            commands::item_tempo,
            commands::item_skip,
            commands::item_listen,
            commands::item_answer,
            commands::lesson_complete,
            commands::review_queue,
            commands::phrase_play,
            commands::phrase_stop,
            commands::midi_list,
            commands::midi_open,
            commands::midi_close,
            commands::clock_now,
            commands::latency_calibrate,
            commands::mic_rhythm_open,
            commands::mic_rhythm_close,
            commands::answer_input_open,
            commands::answer_input_close,
            commands::mic_measure,
            commands::mic_suggest,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Merlin Musique")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event
                && let Some(state) = app.try_state::<AppState>()
            {
                state.input.stop();
                state.output.close();
                state.logger.info(Source::Core, "app.stop", json!({}));
                state.logger.shutdown();
            }
        });
}
