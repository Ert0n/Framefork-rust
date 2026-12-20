//! Linux placeholder for the native OS media-session monitor.
//!
//! The platform-independent media snapshot types remain available, but desktop media-session
//! integration is not implemented yet. This monitor intentionally reports an empty snapshot.

use crate::media_types::MediaMetadataSnapshot;

/// Linux media-session monitor placeholder.
///
/// Linux MPRIS integration is planned separately; no media metadata is synthesized here.
#[derive(Debug, Default)]
pub struct SmtcMediaMonitor {
    snapshot: MediaMetadataSnapshot,
    initial_snapshot_reported: bool,
}

impl SmtcMediaMonitor {
    /// Creates an inert monitor until Linux MPRIS support is implemented.
    #[must_use]
    pub fn start() -> Self {
        Self::default()
    }

    /// Reports the initial empty snapshot once, then returns only future changes.
    #[must_use]
    pub fn snapshot_if_changed(&mut self, last_rev: &mut u64) -> Option<MediaMetadataSnapshot> {
        if self.initial_snapshot_reported {
            return None;
        }
        self.initial_snapshot_reported = true;
        *last_rev = last_rev.wrapping_add(1);
        Some(self.snapshot.clone())
    }

    /// No timeline updates are available until MPRIS integration is implemented.
    #[must_use]
    pub fn timeline_if_changed(&self, _last_rev: &mut u64) -> Option<(f64, f64)> {
        None
    }

    /// Returns the latest available snapshot (empty until Linux media integration exists).
    #[must_use]
    pub fn latest(&self) -> MediaMetadataSnapshot {
        self.snapshot.clone()
    }

    /// Stops the monitor. There is no worker thread in the current Linux placeholder.
    pub fn stop(&mut self) {}
}
