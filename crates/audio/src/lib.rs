//! Audio analysis and platform media adapters for Wallpaper Engine scenes.
//!
//! Windows uses WASAPI loopback capture and SMTC media sessions. Other platforms
//! currently expose explicit silent/no-session placeholders until PipeWire and
//! MPRIS backends are implemented. The 128-band stereo FFT itself is portable.

pub mod fft;
#[cfg(windows)]
pub mod media;
#[cfg(not(windows))]
#[path = "media_stub.rs"]
pub mod media;
pub mod sound;
#[cfg(windows)]
pub mod wasapi;
#[cfg(not(windows))]
#[path = "wasapi_stub.rs"]
pub mod wasapi;

pub use fft::{AudioSpectrumSnapshot, BANDS_PER_CHANNEL, FFT_SIZE, SpectrumAnalyzer};
pub use media::{MediaMetadataSnapshot, MediaPlaybackState, SmtcMediaMonitor};
pub use sound::{SceneSoundPlayer, SoundLayerSpec, SoundPlaybackMode};
pub use wasapi::{OtherAudioMonitor, WasapiLoopbackCapture};

/// Returns the crate identifier for smoke testing the workspace layout.
#[must_use]
pub const fn crate_name() -> &'static str {
    "frame-audio"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_smoke_test() {
        assert_eq!(crate_name(), "frame-audio");
    }
}
