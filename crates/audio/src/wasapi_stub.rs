//! Non-Windows audio-capture placeholders.
//!
//! PipeWire loopback capture and Linux application-audio monitoring are not
//! implemented yet. These adapters explicitly report silence/no other app.

use crate::fft::AudioSpectrumSnapshot;

/// No-op replacement for WASAPI loopback capture on non-Windows platforms.
pub struct WasapiLoopbackCapture;

impl WasapiLoopbackCapture {
    /// Creates a silent capture placeholder.
    #[must_use]
    pub const fn start() -> Self {
        Self
    }

    /// No-op until a PipeWire loopback backend is implemented.
    pub fn set_paused(&self, _paused: bool) {}

    /// Returns silence because no non-Windows capture backend is connected.
    #[must_use]
    pub const fn snapshot(&self) -> AudioSpectrumSnapshot {
        AudioSpectrumSnapshot::SILENT
    }

    /// No background capture worker is active.
    pub fn stop(&mut self) {}
}

/// No-op replacement for Windows other-application audio monitoring.
pub struct OtherAudioMonitor;

impl OtherAudioMonitor {
    /// Creates an inactive monitor placeholder.
    #[must_use]
    pub const fn start() -> Self {
        Self
    }

    /// Returns false until Linux application audio monitoring is implemented.
    #[must_use]
    pub const fn is_other_app_playing(&self) -> bool {
        false
    }

    /// No background monitor is active.
    pub fn stop(&mut self) {}
}
