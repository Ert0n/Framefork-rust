use std::collections::BTreeMap;

use crate::protocol::{
    validate_display_id, validate_wallpaper_id, Command, DaemonStatus, DisplayInfo, DisplayState,
    IpcRequest, IpcResponse, ResponsePayload, PROTOCOL_VERSION,
};

/// In-memory desired state controlled by the Plasma wallpaper instances.
#[derive(Debug)]
pub struct DaemonState {
    displays: BTreeMap<String, DisplayState>,
    master_volume: f32,
}

impl Default for DaemonState {
    fn default() -> Self {
        Self {
            displays: BTreeMap::new(),
            master_volume: 1.0,
        }
    }
}

impl DaemonState {
    /// Applies a validated request and returns its correlated response.
    pub fn handle(&mut self, request: IpcRequest) -> IpcResponse {
        let request_id = request.request_id;
        if request.protocol_version != PROTOCOL_VERSION {
            return IpcResponse::failure(
                request_id,
                format!(
                    "unsupported protocol version {}; server supports {}",
                    request.protocol_version, PROTOCOL_VERSION
                ),
            );
        }

        match request.command {
            Command::Hello { client_name } => {
                if client_name.trim().is_empty()
                    || client_name.len() > 128
                    || client_name.chars().any(char::is_control)
                {
                    return IpcResponse::failure(request_id, "invalid client name");
                }
                IpcResponse::success(
                    request_id,
                    ResponsePayload::Hello {
                        daemon_name: "framefork-kde-daemon".to_string(),
                        protocol_version: PROTOCOL_VERSION,
                    },
                )
            }
            Command::RegisterDisplay { display } => {
                if let Err(error) = display.validate() {
                    return IpcResponse::failure(request_id, error);
                }
                let display_id = display.id.clone();
                match self.displays.get_mut(&display_id) {
                    Some(existing) => {
                        // Hotplug/scale/geometry changes update metadata without resetting
                        // the wallpaper selection or pause state for this output.
                        existing.display = display;
                    }
                    None => {
                        self.displays.insert(
                            display_id.clone(),
                            DisplayState {
                                display,
                                wallpaper_id: None,
                                paused: false,
                            },
                        );
                    }
                }
                IpcResponse::success(
                    request_id,
                    ResponsePayload::DisplayRegistered { display_id },
                )
            }
            Command::UnregisterDisplay { display_id } => {
                if let Err(error) = validate_display_id(&display_id) {
                    return IpcResponse::failure(request_id, error);
                }
                // Removal is idempotent so duplicate hot-unplug notifications are harmless.
                self.displays.remove(&display_id);
                IpcResponse::success(
                    request_id,
                    ResponsePayload::DisplayUnregistered { display_id },
                )
            }
            Command::SetWallpaper {
                display_id,
                wallpaper_id,
            } => {
                if let Err(error) = validate_display_id(&display_id) {
                    return IpcResponse::failure(request_id, error);
                }
                if let Some(value) = wallpaper_id.as_deref()
                    && let Err(error) = validate_wallpaper_id(value)
                {
                    return IpcResponse::failure(request_id, error);
                }
                let Some(display) = self.displays.get_mut(&display_id) else {
                    return IpcResponse::failure(
                        request_id,
                        format!("display '{display_id}' is not registered"),
                    );
                };
                display.wallpaper_id = wallpaper_id.clone();
                IpcResponse::success(
                    request_id,
                    ResponsePayload::WallpaperUpdated {
                        display_id,
                        wallpaper_id,
                    },
                )
            }
            Command::SetPaused { display_id, paused } => {
                if let Err(error) = validate_display_id(&display_id) {
                    return IpcResponse::failure(request_id, error);
                }
                let Some(display) = self.displays.get_mut(&display_id) else {
                    return IpcResponse::failure(
                        request_id,
                        format!("display '{display_id}' is not registered"),
                    );
                };
                display.paused = paused;
                IpcResponse::success(
                    request_id,
                    ResponsePayload::PauseUpdated { display_id, paused },
                )
            }
            Command::SetMasterVolume { volume } => {
                if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
                    return IpcResponse::failure(
                        request_id,
                        "master volume must be finite and between 0.0 and 1.0",
                    );
                }
                self.master_volume = volume;
                IpcResponse::success(
                    request_id,
                    ResponsePayload::VolumeUpdated { volume },
                )
            }
            Command::GetStatus => IpcResponse::success(
                request_id,
                ResponsePayload::Status {
                    status: self.snapshot(),
                },
            ),
        }
    }

    /// Returns a stable, sorted snapshot for status and tests.
    #[must_use]
    pub fn snapshot(&self) -> DaemonStatus {
        DaemonStatus {
            displays: self.displays.values().cloned().collect(),
            master_volume: self.master_volume,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display() -> DisplayInfo {
        DisplayInfo {
            id: "DP-1".to_string(),
            name: "Example Display".to_string(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
            is_primary: true,
        }
    }

    #[test]
    fn registers_updates_and_removes_display_idempotently() {
        let mut state = DaemonState::default();

        let registered = state.handle(IpcRequest::new(
            1,
            Command::RegisterDisplay { display: display() },
        ));
        assert!(registered.ok);

        let updated = state.handle(IpcRequest::new(
            2,
            Command::SetPaused {
                display_id: "DP-1".to_string(),
                paused: true,
            },
        ));
        assert!(updated.ok);
        assert!(state.snapshot().displays[0].paused);

        let removed = state.handle(IpcRequest::new(
            3,
            Command::UnregisterDisplay {
                display_id: "DP-1".to_string(),
            },
        ));
        assert!(removed.ok);
        assert!(state.snapshot().displays.is_empty());

        let removed_again = state.handle(IpcRequest::new(
            4,
            Command::UnregisterDisplay {
                display_id: "DP-1".to_string(),
            },
        ));
        assert!(removed_again.ok);
    }

    #[test]
    fn re_registering_display_preserves_runtime_selection() {
        let mut state = DaemonState::default();
        state.handle(IpcRequest::new(
            1,
            Command::RegisterDisplay { display: display() },
        ));
        state.handle(IpcRequest::new(
            2,
            Command::SetWallpaper {
                display_id: "DP-1".to_string(),
                wallpaper_id: Some("wallpaper-123".to_string()),
            },
        ));
        state.handle(IpcRequest::new(
            3,
            Command::SetPaused {
                display_id: "DP-1".to_string(),
                paused: true,
            },
        ));

        let mut changed_display = display();
        changed_display.width = 2560;
        changed_display.height = 1440;
        changed_display.scale_factor = 1.25;
        state.handle(IpcRequest::new(
            4,
            Command::RegisterDisplay {
                display: changed_display,
            },
        ));

        let snapshot = state.snapshot();
        let current = &snapshot.displays[0];
        assert_eq!(current.display.width, 2560);
        assert_eq!(current.wallpaper_id.as_deref(), Some("wallpaper-123"));
        assert!(current.paused);
    }

    #[test]
    fn rejects_unknown_protocol_versions_and_invalid_volume() {
        let mut state = DaemonState::default();
        let mut request = IpcRequest::new(1, Command::GetStatus);
        request.protocol_version = PROTOCOL_VERSION + 1;
        assert!(!state.handle(request).ok);

        let invalid_volume = state.handle(IpcRequest::new(
            2,
            Command::SetMasterVolume { volume: f32::NAN },
        ));
        assert!(!invalid_volume.ok);
        assert_eq!(state.snapshot().master_volume, 1.0);
    }
}
