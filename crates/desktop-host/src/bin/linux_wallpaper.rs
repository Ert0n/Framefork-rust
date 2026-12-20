//! Initial X11 scene wallpaper runner for Linux.
//!
//! This binary is deliberately separate from the Windows UI and does not claim Wayland,
//! multi-monitor hotplug, media-session, or system audio-capture support.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use frame_audio::{AudioSpectrumSnapshot, SceneSoundPlayer};
use frame_desktop_host::x11::X11DesktopWindow;
use frame_render::{
    GpuContext, GpuContextConfig, SceneAlignment, SceneAssetSource, SceneMonitorSurface,
    SceneQualityConfig, SceneRenderer,
};

// rquickjs-sys builds a static QuickJS archive in its OUT_DIR. Declare the native
// dependency at the final executable so strict linkers (including Arch's LLD toolchain)
// do not rely on transitive build-script metadata propagation.
#[link(
    name = "quickjs",
    kind = "static",
    modifiers = "+whole-archive"
)]
unsafe extern "C" {}

fn value_after(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].clone())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|arg| arg == flag)
}

fn print_help() {
    println!(
        "Framefork Linux scene wallpaper runner (X11 only)\n\
         Usage: frame-linux-wallpaper <scene-dir-or-pkg> [options]\n\n\
         Options:\n\
           --fps N             Target frame rate, 1..240 (default: 30)\n\
           --seconds N         Exit after N seconds (default: run until Ctrl-C)\n\
           --we-assets PATH    Wallpaper Engine assets directory\n\
           --volume 0..100     Scene sound volume (default: 100)\n\
           --mute              Mute scene sound layers\n\
           --help              Show this help\n\n\
         Requirements: an X11 desktop session, Vulkan driver, and Xlib. Wayland is not supported."
    );
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if has_flag(&args, "--help") || has_flag(&args, "-h") || args.is_empty() {
        print_help();
        return if args.is_empty() {
            Err("missing <scene-dir-or-pkg> argument".into())
        } else {
            Ok(())
        };
    }

    let scene_path = args
        .iter()
        .find(|arg| !arg.starts_with("--"))
        .map(PathBuf::from)
        .ok_or_else(|| "missing <scene-dir-or-pkg> argument".to_string())?;
    if !scene_path.exists() {
        return Err(format!(
            "scene path does not exist: {}",
            scene_path.display()
        ));
    }

    let fps = value_after(&args, "--fps")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(30)
        .clamp(1, 240);
    let max_seconds = value_after(&args, "--seconds").and_then(|value| value.parse::<u64>().ok());
    let volume_pct = value_after(&args, "--volume")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(100)
        .min(100);
    let muted = has_flag(&args, "--mute") || volume_pct == 0;
    let we_assets = value_after(&args, "--we-assets").map(PathBuf::from);

    let running = Arc::new(AtomicBool::new(true));
    let ctrlc_running = Arc::clone(&running);
    ctrlc::set_handler(move || {
        ctrlc_running.store(false, Ordering::Release);
    })
    .map_err(|error| format!("could not install Ctrl-C handler: {error}"))?;

    // Keep the native X11 window alive until every surface using its raw handles has dropped.
    let mut window = X11DesktopWindow::new()?;
    let size = window.size();
    let gpu_config = GpuContextConfig::default();
    let instance = GpuContext::create_instance(gpu_config);

    // SAFETY: window owns the X11 display and window for the entire lifetime of this surface.
    let raw_surface = unsafe { GpuContext::create_surface_for_window(&instance, &window) }
        .map_err(|error| error.to_string())?;
    let gpu = GpuContext::new(instance, Some(&raw_surface), gpu_config)
        .map_err(|error| format!("could not initialize Vulkan GPU: {error}"))?;
    let surface = SceneMonitorSurface::new(&gpu, raw_surface, size.width, size.height)
        .map_err(|error| format!("could not configure Vulkan surface: {error}"))?;

    let assets = SceneAssetSource::open(&scene_path, we_assets.as_deref())
        .map_err(|error| format!("could not open wallpaper assets: {error}"))?;
    let quality = SceneQualityConfig {
        alignment: SceneAlignment::Cover,
        ..SceneQualityConfig::default()
    };
    let mut renderer = SceneRenderer::load_for_viewport_with_quality(
        &gpu,
        &assets,
        surface.format(),
        Some((size.width, size.height)),
        quality,
    )
    .map_err(|error| format!("could not load scene: {error}"))?;
    drop(assets);
    renderer.run_script_gc();

    let sound_specs = renderer.take_sound_specs();
    let sound_player = if sound_specs.is_empty() || muted {
        None
    } else {
        Some(SceneSoundPlayer::start(
            sound_specs,
            volume_pct as f32 / 100.0,
            false,
        ))
    };

    window.show();
    println!(
        "Framefork Linux X11 runner: {}x{}, GPU={} ({:?}), FPS={}{}",
        size.width,
        size.height,
        gpu.summary().name,
        gpu.summary().backend,
        fps,
        if sound_player.is_some() {
            ", scene audio enabled"
        } else {
            ", scene audio muted/unavailable"
        }
    );

    let start = Instant::now();
    let frame_interval = Duration::from_secs_f64(1.0 / fps as f64);
    while running.load(Ordering::Acquire) {
        let frame_start = Instant::now();
        if let Some(seconds) = max_seconds
            && start.elapsed() >= Duration::from_secs(seconds)
        {
            break;
        }
        if window.poll_events() {
            break;
        }

        // System loopback capture / MPRIS are not ported yet. SceneScript receives a silent
        // spectrum rather than synthetic or incorrect values.
        renderer.set_audio_spectrum(AudioSpectrumSnapshot::SILENT);
        surface
            .render_scene_frame(&gpu, &renderer, start.elapsed().as_secs_f32(), None)
            .map_err(|error| format!("wallpaper frame failed: {error}"))?;

        let spent = frame_start.elapsed();
        if spent < frame_interval {
            thread::sleep(frame_interval - spent);
        }
    }

    drop(sound_player);
    println!("Framefork Linux wallpaper runner stopped.");
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("frame-linux-wallpaper: {error}");
        std::process::exit(1);
    }
}
