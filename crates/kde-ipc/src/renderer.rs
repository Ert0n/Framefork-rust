use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use frame_kde_ipc::DisplayInfo;
use frame_kde_ipc::frame_file::FrameFileWriter;
use frame_render::{GpuContext, GpuContextConfig, SceneAssetSource, SceneRenderer};

const MAX_RENDER_PIXELS: u64 = 33_554_432;
pub(crate) const DEFAULT_FPS: u32 = 30;

#[derive(Debug)]
pub(crate) enum RenderCommand {
    CleanupStaleFrames,
    RegisterDisplay {
        display: DisplayInfo,
        default_scene: Option<PathBuf>,
    },
    LoadScene {
        display: DisplayInfo,
        scene_path: PathBuf,
    },
    StopScene(String),
    UnregisterDisplay(String),
    SetPaused {
        display_id: String,
        paused: bool,
    },
    Shutdown,
}

pub(crate) struct RenderService {
    sender: SyncSender<RenderCommand>,
    join: Option<JoinHandle<()>>,
}

impl RenderService {
    pub(crate) fn start(runtime_dir: PathBuf, fps: u32) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(64);
        let join = thread::Builder::new()
            .name("framefork-scene-renderer".to_string())
            .spawn(move || RendererWorker::new(receiver, runtime_dir, fps).run())?;
        Ok(Self {
            sender,
            join: Some(join),
        })
    }

    pub(crate) fn sender(&self) -> SyncSender<RenderCommand> {
        self.sender.clone()
    }
}

impl Drop for RenderService {
    fn drop(&mut self) {
        let _ = self.sender.send(RenderCommand::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

struct OutputRenderer {
    display: DisplayInfo,
    scene_path: Option<PathBuf>,
    renderer: Option<SceneRenderer>,
    frame_file: Option<FrameFileWriter>,
    started_at: Instant,
    next_frame_at: Instant,
    paused: bool,
    last_seen: Instant,
    last_error: Option<String>,
}

impl OutputRenderer {
    fn new(display: DisplayInfo) -> Self {
        Self {
            display,
            scene_path: None,
            renderer: None,
            frame_file: None,
            started_at: Instant::now(),
            next_frame_at: Instant::now(),
            paused: false,
            last_seen: Instant::now(),
            last_error: None,
        }
    }

    fn remove_frame_file(&mut self) {
        self.renderer = None;
        if let Some(frame_file) = self.frame_file.take() {
            let _ = frame_file.remove();
        }
    }
}

struct RendererWorker {
    receiver: Receiver<RenderCommand>,
    runtime_dir: PathBuf,
    frame_interval: Duration,
    gpu: Option<GpuContext>,
    outputs: HashMap<String, OutputRenderer>,
}

impl RendererWorker {
    fn new(receiver: Receiver<RenderCommand>, runtime_dir: PathBuf, fps: u32) -> Self {
        Self {
            receiver,
            runtime_dir,
            frame_interval: Duration::from_secs_f64(1.0 / f64::from(fps.clamp(1, 60))),
            gpu: None,
            outputs: HashMap::new(),
        }
    }

    fn run(mut self) {
        'worker: loop {
            let wait = self.next_wait_duration();
            match self.receiver.recv_timeout(wait) {
                Ok(command) => {
                    if self.handle_command(command) {
                        break 'worker;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }

            loop {
                match self.receiver.try_recv() {
                    Ok(command) => {
                        if self.handle_command(command) {
                            break 'worker;
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => break 'worker,
                }
            }

            self.render_due_frames();
        }

        for output in self.outputs.values_mut() {
            output.remove_frame_file();
        }
    }

    fn next_wait_duration(&self) -> Duration {
        let now = Instant::now();
        self.outputs
            .values()
            .filter(|output| output.renderer.is_some() && !output.paused)
            .map(|output| output.next_frame_at.saturating_duration_since(now))
            .min()
            .unwrap_or(Duration::from_millis(250))
            .min(Duration::from_millis(250))
    }

    fn handle_command(&mut self, command: RenderCommand) -> bool {
        match command {
            RenderCommand::CleanupStaleFrames => self.cleanup_stale_frame_files(),
            RenderCommand::RegisterDisplay {
                display,
                default_scene,
            } => self.register_display(display, default_scene),
            RenderCommand::LoadScene {
                display,
                scene_path,
            } => {
                let display_id = display.id.clone();
                if let Some(output) = self.outputs.get_mut(&display_id) {
                    output.display = display;
                    output.last_seen = Instant::now();
                } else {
                    self.outputs.insert(
                        display_id.clone(),
                        OutputRenderer::new(display),
                    );
                }
                self.load_scene(&display_id, scene_path);
            }
            RenderCommand::StopScene(display_id) => self.stop_scene(&display_id),
            RenderCommand::UnregisterDisplay(display_id) => {
                if let Some(mut output) = self.outputs.remove(&display_id) {
                    output.remove_frame_file();
                    eprintln!("[Framefork] stopped renderer for output {display_id}");
                }
            }
            RenderCommand::SetPaused { display_id, paused } => {
                if let Some(output) = self.outputs.get_mut(&display_id) {
                    output.paused = paused;
                    output.next_frame_at = Instant::now();
                }
            }
            RenderCommand::Shutdown => return true,
        }
        false
    }

    fn register_display(&mut self, display: DisplayInfo, default_scene: Option<PathBuf>) {
        let display_id = display.id.clone();
        let is_new = !self.outputs.contains_key(&display_id);
        let changed_size = self.outputs.get(&display_id).is_some_and(|output| {
            output.display.width != display.width || output.display.height != display.height
        });

        if let Some(output) = self.outputs.get_mut(&display_id) {
            output.display = display;
            output.last_seen = Instant::now();
        } else {
            self.outputs
                .insert(display_id.clone(), OutputRenderer::new(display));
        }

        if is_new && let Some(scene_path) = default_scene {
            self.load_scene(&display_id, scene_path);
        } else if changed_size
            && let Some(scene_path) = self
                .outputs
                .get(&display_id)
                .and_then(|output| output.scene_path.clone())
        {
            self.load_scene(&display_id, scene_path);
        }
    }

    fn cleanup_stale_frame_files(&self) {
        let directory = self.runtime_dir.join("framefork").join("frames");
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => {
                eprintln!(
                    "[Framefork] cannot inspect stale frame directory {}: {error}",
                    directory.display()
                );
                return;
            }
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .is_none_or(|extension| extension != "ffrgba")
            {
                continue;
            }
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            if let Err(error) = fs::remove_file(&path) {
                eprintln!(
                    "[Framefork] cannot remove stale frame file {}: {error}",
                    path.display()
                );
            }
        }
    }

    fn ensure_gpu(&mut self) -> Result<(), String> {
        if self.gpu.is_some() {
            return Ok(());
        }

        let config = GpuContextConfig::default();
        let instance = GpuContext::create_instance(config);
        let gpu = GpuContext::new(instance, None, config)
            .map_err(|error| format!("cannot initialize off-screen GPU context: {error}"))?;
        eprintln!(
            "[Framefork] renderer initialized: {} ({:?}, {:?})",
            gpu.summary().name,
            gpu.summary().backend,
            gpu.summary().device_type
        );
        self.gpu = Some(gpu);
        Ok(())
    }

    fn load_scene(&mut self, display_id: &str, scene_path: PathBuf) {
        let Some(output) = self.outputs.get(display_id) else {
            eprintln!("[Framefork] cannot load scene for unregistered output {display_id}");
            return;
        };
        let width = output.display.width;
        let height = output.display.height;
        let scene_label = scene_path.display().to_string();

        if let Err(error) = validate_frame_dimensions(width, height) {
            eprintln!("[Framefork] refusing {scene_label} for {display_id}: {error}");
            return;
        }
        if let Err(error) = self.ensure_gpu() {
            eprintln!("[Framefork] cannot start scene {scene_label}: {error}");
            return;
        }

        let assets = match SceneAssetSource::open(&scene_path, None) {
            Ok(assets) => assets,
            Err(error) => {
                eprintln!("[Framefork] cannot open scene {scene_label}: {error}");
                return;
            }
        };

        let gpu = self.gpu.as_ref().expect("GPU initialized above");
        let renderer =
            match SceneRenderer::load_offscreen_for_viewport(gpu, &assets, Some((width, height))) {
                Ok(renderer) => renderer,
                Err(error) => {
                    eprintln!("[Framefork] cannot prepare scene {scene_label}: {error}");
                    return;
                }
            };
        drop(assets);

        let frame_file = match FrameFileWriter::create(&self.runtime_dir, display_id) {
            Ok(file) => file,
            Err(error) => {
                eprintln!("[Framefork] cannot create RGBA frame file for {display_id}: {error}");
                return;
            }
        };

        if let Some(output) = self.outputs.get_mut(display_id) {
            output.scene_path = Some(scene_path);
            output.renderer = Some(renderer);
            output.frame_file = Some(frame_file);
            output.started_at = Instant::now();
            output.next_frame_at = Instant::now();
            output.last_error = None;
            eprintln!(
                "[Framefork] scene loaded for {display_id}: {scene_label} ({width}x{height})"
            );
        }
    }

    fn stop_scene(&mut self, display_id: &str) {
        if let Some(output) = self.outputs.get_mut(display_id) {
            output.remove_frame_file();
            output.scene_path = None;
            output.last_error = None;
            eprintln!("[Framefork] scene stopped for output {display_id}");
        }
    }

    fn render_due_frames(&mut self) {
        let now = Instant::now();
        let expired_ids: Vec<String> = self
            .outputs
            .iter()
            .filter(|(_, output)| now.duration_since(output.last_seen) >= Duration::from_secs(60))
            .map(|(display_id, _)| display_id.clone())
            .collect();
        for display_id in expired_ids {
            if let Some(mut output) = self.outputs.remove(&display_id) {
                output.remove_frame_file();
                eprintln!("[Framefork] expired output lease and removed renderer for {display_id}");
            }
        }

        let Some(gpu) = self.gpu.as_ref() else {
            return;
        };

        for (display_id, output) in &mut self.outputs {
            if output.paused || output.renderer.is_none() || now < output.next_frame_at {
                continue;
            }

            output.next_frame_at = now + self.frame_interval;
            let Some(renderer) = output.renderer.as_ref() else {
                continue;
            };
            let time_sec = output.started_at.elapsed().as_secs_f32();
            match renderer.render_to_rgba(
                gpu,
                output.display.width,
                output.display.height,
                time_sec,
                None,
            ) {
                Ok(rgba) => {
                    let result = output
                        .frame_file
                        .as_mut()
                        .ok_or_else(|| "frame output file is not open".to_string())
                        .and_then(|file| {
                            file.publish(output.display.width, output.display.height, &rgba)
                                .map_err(|error| error.to_string())
                        });
                    match result {
                        Ok(_) => {
                            output.last_error = None;
                        }
                        Err(error) => {
                            if output.last_error.as_deref() != Some(&error) {
                                eprintln!(
                                    "[Framefork] frame publish failed for {display_id}: {error}"
                                );
                                output.last_error = Some(error);
                            }
                        }
                    }
                }
                Err(error) => {
                    let message = error.to_string();
                    if output.last_error.as_deref() != Some(&message) {
                        eprintln!("[Framefork] scene render failed for {display_id}: {message}");
                        output.last_error = Some(message);
                    }
                }
            }
        }
    }
}

fn validate_frame_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("display dimensions must be non-zero".to_string());
    }
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_RENDER_PIXELS {
        return Err(format!(
            "display resolution {width}x{height} exceeds the 128 MiB RGBA frame limit"
        ));
    }
    Ok(())
}

pub(crate) fn validate_default_scene_path(path: &Path) -> Result<PathBuf, String> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| format!("cannot resolve default scene '{}': {error}", path.display()))?;
    let metadata = fs::metadata(&canonical).map_err(|error| {
        format!(
            "cannot inspect default scene '{}': {error}",
            canonical.display()
        )
    })?;
    let is_pkg = canonical
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pkg"));
    if !metadata.is_dir() && !(metadata.is_file() && is_pkg) {
        return Err("default scene must be a directory or a .pkg file".to_string());
    }
    Ok(canonical)
}
