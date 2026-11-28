//! Merlin Musique core: audio engine, DSP, sequencer, storage and logging.
//! Module map: see `docs/ARCHITECTURE.md` §3.

pub mod audio;
pub mod commands;
pub mod dsp;
pub mod logging;
pub mod sequencer;
pub mod storage;
pub mod theory;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running Merlin Musique");
}
