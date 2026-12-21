//! Unix-domain-socket transport for the Framefork KDE control protocol.
//!
//! Each connection carries exactly one bounded newline-delimited JSON request and one response.
//! This is a control channel; pixel data must use a separate shared-memory or DMA-BUF transport.

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Serialize;

use crate::{DaemonState, IpcRequest, IpcResponse, MAX_MESSAGE_BYTES, PROTOCOL_VERSION};

const IO_TIMEOUT: Duration = Duration::from_secs(5);

/// A client for the local Framefork KDE daemon socket.
#[derive(Debug, Clone)]
pub struct UnixIpcClient {
    socket_path: PathBuf,
}

impl UnixIpcClient {
    /// Creates a client for an explicit socket path.
    #[must_use]
    pub fn new(socket_path: impl Into<PathBuf>) -> Self {
        Self {
            socket_path: socket_path.into(),
        }
    }

    /// Sends one request and waits for its correlated response.
    pub fn request(&self, request: &IpcRequest) -> io::Result<IpcResponse> {
        let mut stream = UnixStream::connect(&self.socket_path)?;
        stream.set_read_timeout(Some(IO_TIMEOUT))?;
        stream.set_write_timeout(Some(IO_TIMEOUT))?;

        write_frame(&mut stream, request)?;
        stream.shutdown(std::net::Shutdown::Write)?;

        let mut reader = BufReader::new(stream);
        let frame = read_frame(&mut reader)?.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "daemon closed without a response",
            )
        })?;
        let response: IpcResponse = serde_json::from_slice(&frame)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;

        if response.protocol_version != PROTOCOL_VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "daemon returned unsupported protocol version {}",
                    response.protocol_version
                ),
            ));
        }
        if response.request_id != request.request_id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "response id {} does not match request id {}",
                    response.request_id, request.request_id
                ),
            ));
        }

        Ok(response)
    }
}

/// A local Unix socket server that owns the in-memory daemon control state.
type RequestObserver = Arc<dyn Fn(&IpcRequest, &IpcResponse) + Send + Sync>;

pub struct UnixIpcServer {
    listener: UnixListener,
    socket_path: PathBuf,
    state: Arc<Mutex<DaemonState>>,
    observer: Option<RequestObserver>,
}

impl UnixIpcServer {
    /// Binds a private socket. A live socket is never removed; only a stale socket inode
    /// that refuses connections is cleaned up automatically.
    pub fn bind(socket_path: impl AsRef<Path>) -> io::Result<Self> {
        Self::bind_inner(socket_path.as_ref(), None)
    }

    /// Binds the socket and invokes an observer after each validated request has
    /// updated daemon state. The callback runs outside the state mutex.
    pub fn bind_with_observer<F>(
        socket_path: impl AsRef<Path>,
        observer: F,
    ) -> io::Result<Self>
    where
        F: Fn(&IpcRequest, &IpcResponse) + Send + Sync + 'static,
    {
        Self::bind_inner(socket_path.as_ref(), Some(Arc::new(observer)))
    }

    fn bind_inner(
        requested_path: &Path,
        observer: Option<RequestObserver>,
    ) -> io::Result<Self> {
        let parent = requested_path
            .parent()
            .filter(|value| !value.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let parent = fs::canonicalize(parent)?;
        let file_name = requested_path.file_name().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "socket path must include a filename",
            )
        })?;
        let socket_path = parent.join(file_name);

        remove_stale_socket(&socket_path)?;
        let listener = UnixListener::bind(&socket_path)?;
        if let Err(error) = fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600)) {
            let _ = fs::remove_file(&socket_path);
            return Err(error);
        }

        Ok(Self {
            listener,
            socket_path,
            state: Arc::new(Mutex::new(DaemonState::default())),
            observer,
        })
    }

    /// Serves one client connection. Exposed for controlled embedding and deterministic tests.
    pub fn serve_one(&self) -> io::Result<()> {
        let (stream, _) = self.listener.accept()?;
        serve_stream(stream, Arc::clone(&self.state), self.observer.clone())
    }

    /// Accepts clients until the process is stopped. Each connection is handled on its own
    /// worker thread so one slow local client cannot block other display instances.
    pub fn serve_forever(&self) -> io::Result<()> {
        loop {
            let (stream, _) = match self.listener.accept() {
                Ok(connection) => connection,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            let state = Arc::clone(&self.state);
            let observer = self.observer.clone();
            thread::Builder::new()
                .name("framefork-kde-ipc".to_string())
                .spawn(move || {
                    if let Err(error) = serve_stream(stream, state, observer) {
                        eprintln!("framefork-kde-daemon: IPC client error: {error}");
                    }
                })?;
        }
    }

    /// Returns the bound socket path.
    #[must_use]
    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }
}

impl Drop for UnixIpcServer {
    fn drop(&mut self) {
        // Only this server instance removes the socket path it successfully bound.
        let _ = fs::remove_file(&self.socket_path);
    }
}

fn serve_stream(
    mut stream: UnixStream,
    state: Arc<Mutex<DaemonState>>,
    observer: Option<RequestObserver>,
) -> io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;

    let mut reader = BufReader::new(stream.try_clone()?);
    let response = match read_frame(&mut reader)? {
        None => return Ok(()),
        Some(frame) => match serde_json::from_slice::<IpcRequest>(&frame) {
            Ok(request) => {
                let request_id = request.request_id;
                let response = match state.lock() {
                    Ok(mut guard) => guard.handle(request.clone()),
                    Err(_) => IpcResponse::failure(request_id, "daemon state lock is poisoned"),
                };
                if let Some(observer) = &observer {
                    observer(&request, &response);
                }
                response
            }
            Err(error) => IpcResponse::failure(0, format!("invalid request JSON: {error}")),
        },
    };

    write_frame(&mut stream, &response)
}

fn read_frame<R: Read>(reader: &mut BufReader<R>) -> io::Result<Option<Vec<u8>>> {
    let mut frame = Vec::new();
    let mut limited = (&mut *reader).take((MAX_MESSAGE_BYTES + 1) as u64);
    let bytes_read = limited.read_until(b'\n', &mut frame)?;

    if bytes_read == 0 {
        return Ok(None);
    }
    if bytes_read > MAX_MESSAGE_BYTES || frame.last() != Some(&b'\n') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("IPC frame exceeds {MAX_MESSAGE_BYTES} bytes or has no newline terminator"),
        ));
    }

    frame.pop();
    Ok(Some(frame))
}

fn write_frame<W: Write, T: Serialize>(writer: &mut W, value: &T) -> io::Result<()> {
    let frame = serde_json::to_vec(value)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if frame.len() + 1 > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "serialized IPC frame exceeds the configured message limit",
        ));
    }
    writer.write_all(&frame)?;
    writer.write_all(b"\n")?;
    writer.flush()
}

fn remove_stale_socket(path: &Path) -> io::Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };

    if !metadata.file_type().is_socket() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("refusing to replace non-socket path '{}'", path.display()),
        ));
    }

    match UnixStream::connect(path) {
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            format!(
                "another Framefork daemon is already listening at '{}'",
                path.display()
            ),
        )),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
            ) =>
        {
            fs::remove_file(path)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Command, DisplayInfo, IpcRequest, ResponsePayload};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(1);

    fn socket_path() -> PathBuf {
        let id = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!("framefork-kde-ipc-{}-{id}", std::process::id()))
            .join("daemon.sock")
    }

    #[test]
    fn client_and_server_exchange_one_versioned_request() {
        let path = socket_path();
        let server = UnixIpcServer::bind(&path).expect("socket binds");
        let client_path = server.socket_path().to_path_buf();
        let server_thread = thread::spawn(move || {
            server.serve_one().expect("server handles one client");
        });

        let client = UnixIpcClient::new(client_path);
        let response = client
            .request(&IpcRequest::new(
                42,
                Command::Hello {
                    client_name: "framefork-kde-test".to_string(),
                },
            ))
            .expect("client receives response");

        assert!(response.ok);
        assert_eq!(response.request_id, 42);
        assert!(matches!(response.data, Some(ResponsePayload::Hello { .. })));
        server_thread.join().expect("server thread exits");
    }

    #[test]
    fn server_rejects_non_socket_path_instead_of_deleting_it() {
        let path = socket_path();
        let parent = path.parent().expect("test path has parent");
        fs::create_dir_all(parent).expect("test directory created");
        fs::write(&path, "keep me").expect("regular file created");

        let error = match UnixIpcServer::bind(&path) {
            Err(error) => error,
            Ok(server) => {
                drop(server);
                panic!("regular file path was unexpectedly replaced by a socket");
            }
        };
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&path).expect("file remains"), "keep me");

        let _ = fs::remove_dir_all(parent);
    }

    #[test]
    fn registered_display_is_visible_through_status_command() {
        let path = socket_path();
        let server = UnixIpcServer::bind(&path).expect("socket binds");
        let client_path = server.socket_path().to_path_buf();

        let server_thread = thread::spawn(move || {
            server.serve_one().expect("server handles registration");
            server.serve_one().expect("server handles status");
        });
        let client = UnixIpcClient::new(client_path);

        let registration = client
            .request(&IpcRequest::new(
                1,
                Command::RegisterDisplay {
                    display: DisplayInfo {
                        id: "DP-1".to_string(),
                        name: "Example Display".to_string(),
                        x: 0,
                        y: 0,
                        width: 1920,
                        height: 1080,
                        scale_factor: 1.0,
                        is_primary: true,
                    },
                },
            ))
            .expect("registration response");
        assert!(registration.ok);

        let status = client
            .request(&IpcRequest::new(2, Command::GetStatus))
            .expect("status response");
        assert!(status.ok);
        match status.data {
            Some(ResponsePayload::Status { status }) => {
                assert_eq!(status.displays.len(), 1);
                assert_eq!(status.displays[0].display.id, "DP-1");
            }
            other => panic!("unexpected status payload: {other:?}"),
        }

        server_thread.join().expect("server thread exits");
    }
}
