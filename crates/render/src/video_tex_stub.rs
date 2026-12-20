//! Linux fallback for embedded MP4 `.tex` texture playback.
//!
//! Windows currently uses Media Foundation + D3D11 for this specific Wallpaper Engine texture
//! format. Linux video-texture decoding is not implemented yet; external media playback is a
//! separate path and will be ported with the Linux desktop host.

use crate::GpuContext;
use crate::texture::GpuTexture;

/// Embedded MP4 texture player placeholder for non-Windows platforms.
pub struct VideoTexturePlayer;

impl VideoTexturePlayer {
    /// Returns a clear unsupported-platform error instead of attempting a Windows-only decoder.
    pub fn from_mp4_bytes(
        _gpu: &GpuContext,
        _mp4_bytes: &[u8],
        _flags_raw: u32,
        _label: &str,
    ) -> Result<(Self, GpuTexture), String> {
        Err("embedded MP4 .tex playback is not supported on this platform yet".to_string())
    }

    /// No-op while the platform-specific decoder is unavailable.
    pub fn request_time(&self, _time_sec: f32) {}

    /// No-op while the platform-specific decoder is unavailable.
    pub fn upload_ready(
        &self,
        _gpu: &GpuContext,
        _encoder: &mut wgpu::CommandEncoder,
        _target: &GpuTexture,
    ) {
    }
}
