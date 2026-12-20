//! Portable-mode bootstrap.
//!
//! The portable release archive contains portable.mode next to frame-rust.exe. Users may
//! also opt in with --portable when running a development or installed build. Writable app data
//! is placed in a sibling data/ directory and the setting is inherited by wallpaper workers.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const PORTABLE_MARKER_FILE: &str = "portable.mode";

fn portable_requested(force: bool, marker_exists: bool) -> bool {
    force || marker_exists
}

/// Detects portable mode and configures the shared app-data directory.
///
/// Returns Ok(true) when portable mode is active. Portable mode fails closed when the
/// executable's folder is not writable instead of silently putting data in the user profile.
pub fn initialize(args: &[String]) -> Result<bool, String> {
    let executable = std::env::current_exe()
        .map_err(|e| format!("Failed to locate the running executable: {e}"))?;
    let executable_dir = executable
        .parent()
        .ok_or_else(|| "The running executable has no parent directory".to_string())?;
    let force = args.iter().any(|arg| arg == "--portable");
    let marker_exists = executable_dir.join(PORTABLE_MARKER_FILE).is_file();

    if !portable_requested(force, marker_exists) {
        return Ok(false);
    }

    let data_dir = executable_dir.join("data");
    fs::create_dir_all(&data_dir).map_err(|e| {
        format!(
            "Portable mode could not create {}: {e}. Extract the portable archive into a folder where you have write permission.",
            data_dir.display()
        )
    })?;

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let probe_path = data_dir.join(format!(
        ".portable-write-check-{}-{nonce}",
        std::process::id()
    ));
    let mut probe = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe_path)
        .map_err(|e| {
            format!(
                "Portable mode needs a writable data folder ({}). Move or extract the portable folder to a writable location: {e}",
                data_dir.display()
            )
        })?;
    probe
        .write_all(b"portable")
        .map_err(|e| format!("Portable data-folder write check failed: {e}"))?;
    drop(probe);
    fs::remove_file(&probe_path)
        .map_err(|e| format!("Portable data-folder cleanup failed: {e}"))?;

    // SAFETY: this bootstrap is called as the first operation in main(), before logging,
    // worker processes, background threads, or UI callbacks are initialized. The environment
    // value is then inherited by frame-tools and its child processes.
    unsafe {
        std::env::set_var(frame_scene::DATA_DIR_ENV, &data_dir);
    }

    // Keep references to wallpapers stored inside data/ valid when the whole portable folder is
    // moved to another drive letter or directory. External folders such as Steam Workshop remain
    // absolute and are not rewritten.
    let location_file = data_dir.join("portable-location.txt");
    if let Ok(previous_root) = fs::read_to_string(&location_file) {
        let previous_root = previous_root.trim();
        if !previous_root.is_empty() {
            let previous_data_dir = PathBuf::from(previous_root).join("data");
            if previous_data_dir != data_dir {
                let settings_path = data_dir.join("settings.json");
                if settings_path.is_file() {
                    let mut settings =
                        frame_scene::AppSettings::load_or_default(&settings_path)?;
                    settings.rebase_portable_paths(&previous_data_dir, &data_dir);
                    settings.save(&settings_path)?;
                }
            }
        }
    }
    fs::write(&location_file, executable_dir.to_string_lossy().as_bytes()).map_err(|e| {
        format!(
            "Portable mode could not save its location metadata in {}: {e}",
            location_file.display()
        )
    })?;

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_mode_requires_flag_or_marker() {
        assert!(portable_requested(true, false));
        assert!(portable_requested(false, true));
        assert!(portable_requested(true, true));
        assert!(!portable_requested(false, false));
    }
}
