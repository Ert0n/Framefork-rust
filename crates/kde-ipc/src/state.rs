use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::protocol::{
    Command, DaemonStatus, DisplayState, IpcRequest, IpcResponse, PROTOCOL_VERSION,
    ResponsePayload, validate_display_id, validate_scene_path, validate_wallpaper_id,
};

/// A registered Plasma output must refresh its lease before this timeout expires.
const DISPLAY_LEASE_TTL: Duration = Duration::from_secs(60);

/// In-memory desired state controlled by the Plasma wallpaper instances.
#[derive(Debug)]
pub struct DaemonState {
    displays: BTreeMap<String, DisplayState>,
    display_last_seen: BTreeMap<String, Instant>,
    scene_paths: BTreeMap<String, String>,
    master_volume: f32,
}

impl Default for DaemonState {
    fn default() -> Self {
        Self {
            displays: BTreeMap::new(),
            display_last_seen: BTreeMap::new(),
            scene_paths: BTreeMap::new(),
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

        self.expire_stale_displays();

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
                self.display_last_seen
                    .insert(display_id.clone(), Instant::now());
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
            Command::SetScene {
                display,
                scene_path,
            } => {
                if let Err(error) = display.validate() {
                    return IpcResponse::failure(request_id, error);
                }
                let canonical_path = match validate_scene_path(&scene_path) {
                    Ok(path) => path,
                    Err(error) => return IpcResponse::failure(request_id, error),
                };
                let display_id = display.id.clone();
                self.display_last_seen
                    .insert(display_id.clone(), Instant::now());
                match self.displays.get_mut(&display_id) {
                    Some(existing) => existing.display = display,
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
                self.scene_paths
                    .insert(display_id.clone(), canonical_path.clone());
                IpcResponse::success(
                    request_id,
                    ResponsePayload::SceneLoadRequested {
                        display_id,
                        scene_path: canonical_path,
                    },
                )
            }
            Command::StopScene { display_id } => {
                if let Err(error) = validate_display_id(&display_id) {
                    return IpcResponse::failure(request_id, error);
                }
                self.scene_paths.remove(&display_id);
                IpcResponse::success(
                    request_id,
                    ResponsePayload::SceneStopped { display_id },
                )
            }
            Command::UnregisterDisplay { display_id } => {
                if let Err(error) = validate_display_id(&display_id) {
                    return IpcResponse::failure(request_id, error);
                }
                // Removal is idempotent so duplicate hot-unplug notifications are harmless.
                self.displays.remove(&display_id);
                self.display_last_seen.remove(&display_id);
                self.scene_paths.remove(&display_id);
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
                IpcResponse::success(request_id, ResponsePayload::VolumeUpdated { volume })
            }
            Command::GetStatus => IpcResponse::success(
                request_id,
                ResponsePayload::Status {
                    status: self.snapshot(),
                },
            ),
        }
    }

    fn expire_stale_displays(&mut self) {
        let now = Instant::now();
        let expired_ids: Vec<String> = self
            .display_last_seen
            .iter()
            .filter(|(_, last_seen)| now.duration_since(**last_seen) >= DISPLAY_LEASE_TTL)
            .map(|(display_id, _)| display_id.clone())
            .collect();

        for display_id in expired_ids {
            self.display_last_seen.remove(&display_id);
            self.displays.remove(&display_id);
            self.scene_paths.remove(&display_id);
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
    use crate::protocol::DisplayInfo;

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
    fn expires_display_when_its_registration_lease_is_stale() {
        let mut state = DaemonState::default();
        let registered = state.handle(IpcRequest::new(
            1,
            Command::RegisterDisplay { display: display() },
        ));
        assert!(registered.ok);
        assert_eq!(state.snapshot().displays.len(), 1);

        state.display_last_seen.insert(
            "DP-1".to_string(),
            Instant::now() - DISPLAY_LEASE_TTL - Duration::from_secs(1),
        );

        let hello = state.handle(IpcRequest::new(
            2,
            Command::Hello {
                client_name: "test-client".to_string(),
            },
        ));
        assert!(hello.ok);
        assert!(state.snapshot().displays.is_empty());
        assert!(!state.display_last_seen.contains_key("DP-1"));
    }

    #[test]
    fn loads_and_stops_a_scene_without_unregistering_the_output() {
        let scene_dir = std::env::temp_dir().join(format!(
            "framefork-kde-scene-state-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&scene_dir).expect("create scene directory");
        let canonical = std::fs::canonicalize(&scene_dir).expect("canonical scene directory");
        let mut state = DaemonState::default();

        let loaded = state.handle(IpcRequest::new(
            1,
            Command::SetScene {
                display: display(),
                scene_path: canonical.to_string_lossy().into_owned(),
            },
        ));
        assert!(loaded.ok);
        assert_eq!(
            state.scene_paths.get("DP-1").map(String::as_str),
            Some(canonical.to_string_lossy().as_ref())
        );

        let stopped = state.handle(IpcRequest::new(
            2,
            Command::StopScene {
                display_id: "DP-1".to_string(),
            },
        ));
        assert!(stopped.ok);
        assert!(!state.scene_paths.contains_key("DP-1"));
        assert_eq!(state.snapshot().displays.len(), 1);

        std::fs::remove_dir_all(scene_dir).expect("remove scene directory");
    }

    #[test]
    fn rejects_relative_and_missing_scene_paths() {
        let mut state = DaemonState::default();
        for (request_id, scene_path) in [
            (1, "relative/scene"),
            (2, "/definitely/not/a/framefork/scene"),
        ] {
            let response = state.handle(IpcRequest::new(
                request_id,
                Command::SetScene {
                    display: display(),
                    scene_path: scene_path.to_string(),
                },
            ));
            assert!(!response.ok);
        }
        assert!(state.scene_paths.is_empty());
        assert!(state.snapshot().displays.is_empty());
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
