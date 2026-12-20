#[cfg(unix)]
use std::env;
#[cfg(unix)]
use std::io;
#[cfg(unix)]
use std::path::PathBuf;
use std::process::ExitCode;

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

    while let Some(argument) = args.next() {
        if argument == "--help" || argument == "-h" {
            println!(
                "framefork-kde-daemon [--socket PATH]\n\n\
                 Starts the local KDE control-plane socket.\n\
                 The renderer and frame transport are added in a later milestone."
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
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unknown argument: {}", argument.to_string_lossy()),
        )
        .into());
    }

    let socket_path = match socket_path {
        Some(path) => path,
        None => {
            let runtime_dir = env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "XDG_RUNTIME_DIR is not set; pass --socket PATH explicitly",
                )
            })?;
            PathBuf::from(runtime_dir)
                .join("framefork")
                .join("daemon.sock")
        }
    };

    let server = frame_kde_ipc::unix::UnixIpcServer::bind(&socket_path)?;
    println!(
        "framefork-kde-daemon: listening on {} (protocol v{})",
        server.socket_path().display(),
        frame_kde_ipc::PROTOCOL_VERSION
    );
    println!("framefork-kde-daemon: control plane only; rendering is not connected yet");
    server.serve_forever()?;
    Ok(())
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    eprintln!("framefork-kde-daemon is currently supported on Unix-like systems only");
    ExitCode::FAILURE
}
