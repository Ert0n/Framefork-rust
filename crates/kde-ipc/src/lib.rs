//! Versioned control protocol shared by the Framefork KDE wallpaper host and daemon.
//!
//! The crate deliberately contains no rendering or desktop-shell dependencies. Keeping the
//! protocol isolated allows its serialization and state machine to be tested on CI before
//! the platform-specific renderer and Plasma bridge are connected.

mod protocol;
mod state;

#[cfg(all(unix, feature = "renderer"))]
pub mod frame_file;

#[cfg(unix)]
pub mod unix;

pub use protocol::{
    Command, DaemonStatus, DisplayInfo, DisplayState, IpcRequest, IpcResponse, PROTOCOL_VERSION,
    ResponsePayload,
};
pub use state::DaemonState;

/// Maximum accepted JSON message size, including its terminating newline.
pub const MAX_MESSAGE_BYTES: usize = 64 * 1024;

/// Returns the crate identifier for workspace smoke tests.
#[must_use]
pub const fn crate_name() -> &'static str {
    "frame-kde-ipc"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_round_trips_as_versioned_json() {
        let request = IpcRequest::new(
            7,
            Command::Hello {
                client_name: "framefork-kde".to_string(),
            },
        );

        let encoded = serde_json::to_vec(&request).expect("request serializes");
        let decoded: IpcRequest = serde_json::from_slice(&encoded).expect("request deserializes");

        assert_eq!(decoded.protocol_version, PROTOCOL_VERSION);
        assert_eq!(decoded.request_id, 7);
        match decoded.command {
            Command::Hello { client_name } => assert_eq!(client_name, "framefork-kde"),
            _ => panic!("expected hello command"),
        }
    }

    #[test]
    fn rejects_non_finite_or_out_of_range_display_scale() {
        let display = DisplayInfo {
            id: "DP-1".to_string(),
            name: "Example Display".to_string(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: f64::NAN,
            is_primary: true,
        };

        assert!(display.validate().is_err());
    }
}
