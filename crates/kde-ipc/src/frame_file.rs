//! File-backed RGBA frame exchange in the per-user runtime directory.
//!
//! The control protocol never carries pixel data. The renderer publishes one complete
//! frame while holding an exclusive flock; the Qt scene-graph item reads under a
//! shared lock and copies the pixels before releasing it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

const HEADER_LEN: usize = 32;
const MAGIC: &[u8; 8] = b"FFRGBA01";
const FORMAT_VERSION: u32 = 1;
const MAX_FRAME_BYTES: usize = 128 * 1024 * 1024;

/// Returns the stable frame-file path for one display ID.
#[must_use]
pub fn frame_path_for_display(runtime_dir: &Path, display_id: &str) -> PathBuf {
    let digest = Sha256::digest(display_id.as_bytes());
    let file_name = format!("{}.ffrgba", hex_digest(&digest));
    runtime_dir.join("framefork").join("frames").join(file_name)
}

fn hex_digest(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(result, "{byte:02x}");
    }
    result
}

/// Exclusive writer for one display's latest RGBA frame.
pub struct FrameFileWriter {
    file: File,
    path: PathBuf,
    sequence: u64,
}

impl FrameFileWriter {
    /// Creates a private frame file under XDG_RUNTIME_DIR/framefork/frames.
    pub fn create(runtime_dir: &Path, display_id: &str) -> io::Result<Self> {
        let path = frame_path_for_display(runtime_dir, display_id);
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "frame file path has no parent")
        })?;
        fs::create_dir_all(parent)?;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .mode(0o600)
            .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW)
            .open(&path)?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;

        let mut sequence = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros()
            .min(u128::from(u64::MAX)) as u64;
        if file.metadata()?.len() >= HEADER_LEN as u64 {
            let _lock = FileLock::shared(&file)?;
            let mut header = [0u8; HEADER_LEN];
            let mut reader = &file;
            if reader.read_exact(&mut header).is_ok()
                && &header[0..8] == MAGIC
                && u32::from_le_bytes(header[8..12].try_into().unwrap()) == FORMAT_VERSION
            {
                sequence = u64::from_le_bytes(header[24..32].try_into().unwrap());
            }
        }

        Ok(Self {
            file,
            path,
            sequence,
        })
    }

    /// Returns the absolute path consumed by the Qt FrameImageItem.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Publishes a tightly packed RGBA8 frame. Readers see either the previous
    /// complete frame or this complete frame; they cannot observe a partial write.
    pub fn publish(&mut self, width: u32, height: u32, rgba: &[u8]) -> io::Result<u64> {
        if width == 0 || height == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "frame dimensions must be non-zero",
            ));
        }

        let stride = width.checked_mul(4).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "frame row stride overflow")
        })?;
        let expected_len = (stride as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "frame byte size overflow")
            })?;
        if expected_len > MAX_FRAME_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "frame exceeds the 128 MiB transport limit",
            ));
        }
        if rgba.len() != expected_len {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "RGBA payload has {} bytes; expected {expected_len}",
                    rgba.len()
                ),
            ));
        }

        let mut header = [0u8; HEADER_LEN];
        header[0..8].copy_from_slice(MAGIC);
        header[8..12].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
        header[12..16].copy_from_slice(&width.to_le_bytes());
        header[16..20].copy_from_slice(&height.to_le_bytes());
        header[20..24].copy_from_slice(&stride.to_le_bytes());
        let next_sequence = self.sequence.wrapping_add(1).max(1);
        header[24..32].copy_from_slice(&next_sequence.to_le_bytes());

        let _lock = FileLock::exclusive(&self.file)?;
        let total_len = (HEADER_LEN + expected_len) as u64;
        self.file.set_len(total_len)?;
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header)?;
        self.file.write_all(rgba)?;
        self.file.flush()?;
        self.sequence = next_sequence;
        Ok(next_sequence)
    }

    /// Removes the frame file after the Qt item has been stopped.
    pub fn remove(self) -> io::Result<()> {
        let path = self.path.clone();
        drop(self);
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }
}

struct FileLock {
    file: File,
}

impl FileLock {
    fn exclusive(file: &File) -> io::Result<Self> {
        let lock_handle = file.try_clone()?;
        lock_file(&lock_handle, libc::LOCK_EX)?;
        Ok(Self { file: lock_handle })
    }

    fn shared(file: &File) -> io::Result<Self> {
        let lock_handle = file.try_clone()?;
        lock_file(&lock_handle, libc::LOCK_SH)?;
        Ok(Self { file: lock_handle })
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // SAFETY: FileLock owns a live descriptor for this file until after Drop returns.
        // flock accepts any valid open-file descriptor; LOCK_UN releases this process's lock.
        // Closing the descriptor also releases the lock if this explicit unlock fails.
        let _ = unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
    }
}

fn lock_file(file: &File, operation: libc::c_int) -> io::Result<()> {
    loop {
        // SAFETY: the descriptor is live for the duration of this call.
        if unsafe { libc::flock(file.as_raw_fd(), operation) } == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(1);

    fn runtime_dir() -> PathBuf {
        let id = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("framefork-frame-file-{}-{id}", std::process::id()))
    }

    #[test]
    fn publishes_a_complete_rgba_frame_with_private_permissions() {
        let runtime = runtime_dir();
        let display_id = "DP-1";
        let mut writer = FrameFileWriter::create(&runtime, display_id).expect("create frame file");
        let pixels = [
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ];

        let sequence = writer.publish(2, 2, &pixels).expect("publish frame");
        assert_ne!(sequence, 0);
        let metadata = fs::metadata(writer.path()).expect("frame metadata");
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
        assert_eq!(metadata.len(), (HEADER_LEN + pixels.len()) as u64);

        let reader = File::open(writer.path()).expect("open frame reader");
        let _lock = FileLock::shared(&reader).expect("shared frame lock");
        let mut contents = Vec::new();
        (&reader)
            .take((HEADER_LEN + pixels.len()) as u64)
            .read_to_end(&mut contents)
            .expect("read complete frame");
        assert_eq!(&contents[0..8], MAGIC);
        assert_eq!(
            u32::from_le_bytes(contents[8..12].try_into().unwrap()),
            FORMAT_VERSION
        );
        assert_eq!(u32::from_le_bytes(contents[12..16].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(contents[16..20].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(contents[20..24].try_into().unwrap()), 8);
        assert_eq!(
            u64::from_le_bytes(contents[24..32].try_into().unwrap()),
            sequence
        );
        assert_eq!(&contents[HEADER_LEN..], &pixels);

        drop(_lock);
        drop(reader);
        writer.remove().expect("remove frame file");
        let _ = fs::remove_dir_all(runtime);
    }

    #[test]
    fn rejects_inconsistent_pixel_payloads_and_oversized_frames() {
        let runtime = runtime_dir();
        let mut writer = FrameFileWriter::create(&runtime, "DP-1").expect("create frame file");

        assert_eq!(
            writer.publish(2, 2, &[0; 8]).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            writer.publish(20_000, 20_000, &[]).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );

        writer.remove().expect("remove frame file");
        let _ = fs::remove_dir_all(runtime);
    }

    #[test]
    fn display_ids_map_to_stable_non_user_controlled_file_names() {
        let runtime = Path::new("/run/user/1000");
        let first = frame_path_for_display(runtime, "DP-1");
        let second = frame_path_for_display(runtime, "DP-1");
        let traversal = frame_path_for_display(runtime, "../../other/path");
        assert_eq!(first, second);
        assert_eq!(first.parent(), traversal.parent());
        assert_ne!(first.file_name(), traversal.file_name());
        assert!(
            first
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with(".ffrgba")
        );
    }
}
