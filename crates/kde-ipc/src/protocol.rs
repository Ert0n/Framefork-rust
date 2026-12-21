use serde::{Deserialize, Serialize};

/// Current version of the Framefork KDE control protocol.
pub const PROTOCOL_VERSION: u16 = 1;

/// One control request sent over the local IPC socket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IpcRequest {
    pub protocol_version: u16,
    pub request_id: u64,
    pub command: Command,
}

impl IpcRequest {
    /// Creates a request using the current protocol version.
    #[must_use]
    pub fn new(request_id: u64, command: Command) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id,
            command,
        }
    }
}

/// Commands accepted by the KDE runtime control plane.
///
/// These commands only describe desired state. They do not expose arbitrary process execution,
/// filesystem access, or a remote shutdown operation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    Hello {
        client_name: String,
    },
    /// Registers or refreshes the 60-second lease for one Plasma output.
    RegisterDisplay {
        display: DisplayInfo,
    },
    SetScene {
        display: DisplayInfo,
        scene_path: String,
    },
    StopScene {
        display_id: String,
    },
    UnregisterDisplay {
        display_id: String,
    },
    SetWallpaper {
        display_id: String,
        wallpaper_id: Option<String>,
    },
    SetPaused {
        display_id: String,
        paused: bool,
    },
    SetMasterVolume {
        volume: f32,
    },
    GetStatus,
}

/// Physical output information reported by the Plasma wallpaper instance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayInfo {
    /// Stable identifier used by this Plasma instance, ideally based on the output name.
    pub id: String,
    /// Human-readable output name.
    pub name: String,
    /// Output origin in the compositor's virtual desktop coordinate space.
    pub x: i32,
    pub y: i32,
    /// Physical pixel dimensions, not device-independent QML units.
    pub width: u32,
    pub height: u32,
    /// Effective scale factor, for example 1.0, 1.25, or 2.0.
    pub scale_factor: f64,
    /// Whether Plasma currently identifies this as the primary output.
    pub is_primary: bool,
}

impl DisplayInfo {
    /// Validates data received from the desktop shell before storing it.
    pub fn validate(&self) -> Result<(), String> {
        validate_text(&self.id, "display id", 256)?;
        validate_text(&self.name, "display name", 512)?;

        if self.width == 0 || self.height == 0 {
            return Err("display width and height must be greater than zero".to_string());
        }
        if self.width > 32_768 || self.height > 32_768 {
            return Err("display dimensions exceed the supported limit".to_string());
        }
        if !self.scale_factor.is_finite() || !(0.25..=8.0).contains(&self.scale_factor) {
            return Err("display scale factor must be finite and between 0.25 and 8.0".to_string());
        }

        Ok(())
    }
}

/// Current runtime state associated with one registered output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplayState {
    pub display: DisplayInfo,
    pub wallpaper_id: Option<String>,
    pub paused: bool,
}

/// Snapshot returned by the GetStatus command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DaemonStatus {
    pub displays: Vec<DisplayState>,
    pub master_volume: f32,
}

/// Optional successful response payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResponsePayload {
    Hello {
        daemon_name: String,
        protocol_version: u16,
    },
    DisplayRegistered {
        display_id: String,
    },
    DisplayUnregistered {
        display_id: String,
    },
    SceneLoadRequested {
        display_id: String,
        scene_path: String,
    },
    SceneStopped {
        display_id: String,
    },
    WallpaperUpdated {
        display_id: String,
        wallpaper_id: Option<String>,
    },
    PauseUpdated {
        display_id: String,
        paused: bool,
    },
    VolumeUpdated {
        volume: f32,
    },
    Status {
        status: DaemonStatus,
    },
}

/// One response corresponding to an IpcRequest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IpcResponse {
    pub protocol_version: u16,
    pub request_id: u64,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<ResponsePayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl IpcResponse {
    pub(crate) fn success(request_id: u64, data: ResponsePayload) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id,
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    pub(crate) fn failure(request_id: u64, error: impl Into<String>) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id,
            ok: false,
            data: None,
            error: Some(error.into()),
        }
    }
}

fn validate_text(value: &str, label: &str, max_bytes: usize) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("{label} must not be empty"));
    }
    if trimmed.len() > max_bytes {
        return Err(format!("{label} exceeds {max_bytes} bytes"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(format!("{label} contains a control character"));
    }
    Ok(())
}

pub(crate) fn validate_display_id(value: &str) -> Result<(), String> {
    validate_text(value, "display id", 256)
}

pub(crate) fn validate_wallpaper_id(value: &str) -> Result<(), String> {
    validate_text(value, "wallpaper id", 1024)
}

pub(crate) fn validate_scene_path(value: &str) -> Result<String, String> {
    use std::fs;
    use std::path::Path;

    validate_text(value, "scene path", 4096)?;
    let path = Path::new(value);
    if !path.is_absolute() {
        return Err("scene path must be absolute".to_string());
    }

    let canonical = fs::canonicalize(path)
        .map_err(|error| format!("cannot resolve scene path '{}': {error}", path.display()))?;
    let metadata = fs::metadata(&canonical).map_err(|error| {
        format!(
            "cannot inspect scene path '{}': {error}",
            canonical.display()
        )
    })?;
    let is_pkg = canonical
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pkg"));

    if !metadata.is_dir() && !(metadata.is_file() && is_pkg) {
        return Err("scene path must be a directory or a .pkg file".to_string());
    }

    Ok(canonical.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_physical_output_metadata() {
        let display = DisplayInfo {
            id: "DP-1".to_string(),
            name: "Example Display".to_string(),
            x: -1920,
            y: 0,
            width: 2560,
            height: 1440,
            scale_factor: 1.25,
            is_primary: false,
        };
        assert!(display.validate().is_ok());
    }

    #[test]
    fn rejects_zero_sized_outputs() {
        let display = DisplayInfo {
            id: "DP-1".to_string(),
            name: "Example Display".to_string(),
            x: 0,
            y: 0,
            width: 0,
            height: 1080,
            scale_factor: 1.0,
            is_primary: true,
        };
        assert!(display.validate().is_err());
    }
}
