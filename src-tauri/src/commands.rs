//! Tauri commands and events — thin layer over the core modules.

use crate::logging::{self, Logger, Source, UiEvent};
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
    *guard = new.clone();
    Ok(new)
}

#[tauri::command]
pub fn log_ui_events(state: State<'_, AppState>, events: Vec<UiEvent>) -> usize {
    state.logger.ingest_ui(events)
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
