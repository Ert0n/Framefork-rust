//! Platform audio capture and cross-platform sound/media data types.

pub mod fft;
#[cfg(windows)]
pub mod media;
#[cfg(not(windows))]
#[path = "media_stub.rs"]
pub mod media;
pub mod media_types;
pub mod sound;
#[cfg(windows)]
pub mod wasapi;

pub use fft::{AudioSpectrumSnapshot, BANDS_PER_CHANNEL, FFT_SIZE, SpectrumAnalyzer};
pub use media::SmtcMediaMonitor;
pub use media_types::{MediaMetadataSnapshot, MediaPlaybackState};
pub use sound::{SceneSoundPlayer, SoundLayerSpec, SoundPlaybackMode};
#[cfg(windows)]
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
