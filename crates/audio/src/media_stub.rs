//! Non-Windows media-session adapter placeholder.
//!
//! Linux desktop media-session integration (MPRIS over D-Bus) is not wired yet.
//! This implementation deliberately reports no active session rather than
//! pretending that Windows SMTC is available.

/// Playback state mapped to Wallpaper Engine media event integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaPlaybackState {
    /// No active media session or playback stopped (0).
    #[default]
    Stopped = 0,
    /// Media is actively playing (1).
    Playing = 1,
    /// Media is paused (2).
    Paused = 2,
}

impl MediaPlaybackState {
    /// Returns the integer state value expected by Wallpaper Engine media listeners.
    #[must_use]
    pub const fn as_we_u32(self) -> u32 {
        self as u32
    }
}

/// Snapshot of the currently playing media session.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaMetadataSnapshot {
    /// Track title.
    pub title: String,
    /// Track artist.
    pub artist: String,
    /// Track subtitle.
    pub sub_title: String,
    /// Album title.
    pub album_title: String,
    /// Album artist.
    pub album_artist: String,
    /// Current playback state.
    pub state: MediaPlaybackState,
    /// Current playback position in seconds.
    pub position_sec: f64,
    /// Total track duration in seconds.
    pub duration_sec: f64,
}

impl MediaMetadataSnapshot {
    /// Returns true if track metadata or playback state differs.
    #[must_use]
    pub fn metadata_or_state_differs(&self, other: &Self) -> bool {
        self.title != other.title
            || self.artist != other.artist
            || self.sub_title != other.sub_title
            || self.album_title != other.album_title
            || self.album_artist != other.album_artist
            || self.state != other.state
    }
}

/// No-op media monitor on platforms without a platform media-session adapter.
pub struct SmtcMediaMonitor;

impl SmtcMediaMonitor {
    /// Creates a monitor that reports no active media session.
    #[must_use]
    pub const fn start() -> Self {
        Self
    }

    /// Returns None because no non-Windows media adapter is connected.
    #[must_use]
    pub fn snapshot_if_changed(&self, _last_rev: &mut u64) -> Option<MediaMetadataSnapshot> {
        None
    }

    /// Returns None because no media timeline provider is connected.
    #[must_use]
    pub fn timeline_if_changed(&self, _last_rev: &mut u64) -> Option<(f64, f64)> {
        None
    }

    /// Returns an empty media snapshot.
    #[must_use]
    pub fn latest(&self) -> MediaMetadataSnapshot {
        MediaMetadataSnapshot::default()
    }

    /// No background worker is active on this platform.
    pub fn stop(&mut self) {}
}
