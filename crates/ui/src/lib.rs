//! Desktop GUI application (`frame-ui`) built on a native Win32 window + on-demand
//! WebView2 (`wry`), Wallpaper Engine–inspired library browser, dynamic `project.json`
//! property inspector, multi-monitor display map, system tray integration, and an
//! isolated background wallpaper worker supervisor.

pub mod app;
pub mod archive;
pub mod autostart;
pub mod catalog;
pub mod hotkeys;
pub mod instance;
pub mod ipc;
pub mod portable;
pub mod protocol;
pub mod sources;
pub mod supervisor;
pub mod updater;
pub mod window;
pub mod workshop;

/// Returns the diagnostics log directory (per-user AppData or the portable data folder).
#[must_use]
pub fn logs_dir() -> std::path::PathBuf {
    frame_scene::app_data_dir().join("logs")
}

pub use app::{UiApp, UiAppConfig};
pub use supervisor::{SupervisorStatus, WallpaperSupervisor};

/// Returns the crate identifier for smoke testing the workspace layout.
#[must_use]
pub const fn crate_name() -> &'static str {
    "frame-ui"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_smoke_test() {
        assert_eq!(crate_name(), "frame-ui");
    }
}
