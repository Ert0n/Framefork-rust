#[cfg(unix)]
mod renderer;

#[cfg(unix)]
use std::collections::HashSet;
#[cfg(unix)]
use std::env;
#[cfg(unix)]
use std::io;
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::sync::mpsc::SyncSender;
#[cfg(unix)]
use std::sync::{Arc, Mutex};
use std::process::ExitCode;

#[cfg(unix)]
use frame_kde_ipc::{Command, IpcRequest, IpcResponse};
#[cfg(unix)]
use renderer::{RenderCommand, RenderService, DEFAULT_FPS, validate_default_scene_path};

#[cfg(unix)]
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("framefork-kde-daemon: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(unix)]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let mut socket_path = None;
    let mut default_scene = None;
    let mut fps = DEFAULT_FPS;

    while let Some(argument) = args.next() {
        if argument == "--help" || argument == "-h" {
            println!(
                "framefork-kde-daemon [--socket PATH] [--scene PATH] [--fps 1..60]\n\n\
                 Starts the private KDE control socket and optional per-output scene renderer.\n\
                 PATH may be a Wallpaper Engine scene directory or a .pkg file.\n\
                 Rendered RGBA frames are published under $XDG_RUNTIME_DIR/framefork/frames."
            );
            return Ok(());
        }
        if argument == "--socket" {
            let value = args.next().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "--socket requires a path")
            })?;
            socket_path = Some(PathBuf::from(value));
            continue;
        }
        if argument == "--scene" {
            let value = args.next().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "--scene requires a path")
            })?;
            default_scene = Some(validate_default_scene_path(Path::new(&value.to_string_lossy()))
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?);
            continue;
        }
        if argument == "--fps" {
            let value = args.next().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "--fps requires a number")
            })?;
            let parsed = value.to_string_lossy().parse::<u32>().map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidInput, "--fps must be an integer")
            })?;
            if !(1..=60).contains(&parsed) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "--fps must be between 1 and 60",
                )
                .into());
            }
            fps = parsed;
            continue;
        }
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unknown argument: {}", argument.to_string_lossy()),
        )
        .into());
    }

    let runtime_dir = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "XDG_RUNTIME_DIR is not set; run from a desktop user session",
            )
        })?;

    let socket_path = socket_path.unwrap_or_else(|| {
        runtime_dir.join("framefork").join("daemon.sock")
    });

    let render_service = RenderService::start(runtime_dir, fps)?;
    let render_sender = render_service.sender();
    let active_displays = Arc::new(Mutex::new(HashSet::<String>::new()));
    let callback_displays = Arc::clone(&active_displays);
    let callback_default_scene = default_scene.clone();

    let server = frame_kde_ipc::unix::UnixIpcServer::bind_with_observer(
        &socket_path,
        move |request: &IpcRequest, response: &IpcResponse| {
            if !response.ok {
                return;
            }
            dispatch_request(
                request,
                &render_sender,
                &callback_displays,
                callback_default_scene.as_deref(),
            );
        },
    )?;

    println!(
        "framefork-kde-daemon: listening on {} (protocol v{})",
        server.socket_path().display(),
        frame_kde_ipc::PROTOCOL_VERSION
    );
    println!("framefork-kde-daemon: Vulkan scene renderer ready at {fps} FPS");
    if let Some(scene) = &default_scene {
        println!("framefork-kde-daemon: default scene {}", scene.display());
    } else {
        println!("framefork-kde-daemon: waiting for a scene selection from Plasma");
    }

    // Keep the worker owner alive for the lifetime of the IPC server.
    let _render_service = render_service;
    server.serve_forever()?;
    Ok(())
}

#[cfg(unix)]
fn dispatch_request(
    request: &IpcRequest,
    sender: &SyncSender<RenderCommand>,
    active_displays: &Arc<Mutex<HashSet<String>>>,
    default_scene: Option<&Path>,
) {
    match &request.command {
        Command::RegisterDisplay { display } => {
            queue_render(sender, RenderCommand::RegisterDisplay(display.clone()));
            let is_new = active_displays
                .lock()
                .map(|mut active| active.insert(display.id.clone()))
                .unwrap_or(false);
            if is_new
                && let Some(scene_path) = default_scene
            {
                queue_render(
                    sender,
                    RenderCommand::LoadScene {
                        display: display.clone(),
                        scene_path: scene_path.to_path_buf(),
                    },
                );
            }
        }
        Command::SetScene {
            display,
            scene_path,
        } => {
            if let Ok(mut active) = active_displays.lock() {
                active.insert(display.id.clone());
            }
            queue_render(
                sender,
                RenderCommand::LoadScene {
                    display: display.clone(),
                    scene_path: PathBuf::from(scene_path),
                },
            );
        }
        Command::StopScene { display_id } => {
            queue_render(sender, RenderCommand::StopScene(display_id.clone()));
        }
        Command::UnregisterDisplay { display_id } => {
            if let Ok(mut active) = active_displays.lock() {
                active.remove(display_id);
            }
            queue_render(
                sender,
                RenderCommand::UnregisterDisplay(display_id.clone()),
            );
        }
        Command::SetPaused { display_id, paused } => {
            queue_render(
                sender,
                RenderCommand::SetPaused {
                    display_id: display_id.clone(),
                    paused: *paused,
                },
            );
        }
        _ => {}
    }
}

#[cfg(unix)]
fn queue_render(sender: &SyncSender<RenderCommand>, command: RenderCommand) {
    if let Err(error) = sender.try_send(command) {
        eprintln!("framefork-kde-daemon: renderer command queue unavailable: {error}");
    }
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    eprintln!("framefork-kde-daemon is currently supported on Unix-like systems only");
    ExitCode::FAILURE
}
