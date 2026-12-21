//! Non-Windows embedded MP4 texture adapter placeholder.
//!
//! Windows Media Foundation decoding is intentionally unavailable here.
//! A Linux decoder (for example libmpv or GStreamer with PipeWire integration)
//! must be added before embedded video textures can be rendered.

use crate::context::GpuContext;
use crate::texture::GpuTexture;

/// Placeholder video texture player for non-Windows targets.
pub struct VideoTexturePlayer;

impl VideoTexturePlayer {
    /// Returns an explicit unsupported-backend error instead of failing to compile
    /// the static/off-screen scene renderer on non-Windows targets.
    pub fn from_mp4_bytes(
        _gpu: &GpuContext,
        _mp4_bytes: &[u8],
        _flags_raw: u32,
        label: &str,
    ) -> Result<(Self, GpuTexture), String> {
        Err(format!(
            "embedded MP4 decoding is not implemented for this platform (texture: {label})"
        ))
    }

    /// Video frame width in pixels (zero when no decoder is available).
    #[must_use]
    pub const fn width(&self) -> u32 {
        0
    }

    /// Video frame height in pixels (zero when no decoder is available).
    #[must_use]
    pub const fn height(&self) -> u32 {
        0
    }

    /// No decode worker is active.
    pub fn request_time(&self, _time_sec: f32) {}

    /// No frame can be uploaded without a platform decoder.
    pub fn upload_ready(
        &self,
        _gpu: &GpuContext,
        _encoder: &mut wgpu::CommandEncoder,
        _target: &GpuTexture,
    ) {
    }
}
