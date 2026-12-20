# Framefork KDE IPC

This crate defines the versioned control plane used by the KDE Plasma wallpaper
plugin and the future Linux renderer daemon.

## Current scope

- Versioned JSON request/response messages.
- Per-display register/unregister lifecycle.
- Per-display wallpaper selection and pause state.
- Master audio volume setting.
- Status snapshots.
- Unix-domain-socket transport on Unix-like systems.
- Socket permissions restricted to the current user (0600).
- Bounded message size and request/response correlation.
- Protection against deleting regular files or replacing a live socket.

The daemon currently stores desired state in memory. It does **not** render
wallpapers, open PipeWire, or transport GPU frames yet.

## Build and test

From the repository root:

    cargo test -p frame-kde-ipc --locked
    cargo clippy -p frame-kde-ipc --all-targets --locked -- -D warnings

## Run the control daemon

    cargo run -p frame-kde-ipc --bin framefork-kde-daemon

By default the socket is created at:

    $XDG_RUNTIME_DIR/framefork/daemon.sock

An explicit path can be supplied for development:

    cargo run -p frame-kde-ipc --bin framefork-kde-daemon -- --socket /tmp/framefork-daemon.sock

The daemon refuses to replace a regular file or a socket that is still accepting
connections. A stale socket inode is removed only after a connection attempt
returns ConnectionRefused or NotFound.

## Wire format

One connection carries one newline-terminated JSON request and response. The
protocol version is 1; every response echoes the request ID.

Example request:

    {"protocol_version":1,"request_id":1,"command":{"type":"hello","client_name":"framefork-kde"}}

Example response:

    {"protocol_version":1,"request_id":1,"ok":true,"data":{"type":"hello","daemon_name":"framefork-kde-daemon","protocol_version":1}}

The socket is for infrequent control-plane events only. Pixel frames must use
a separate shared-memory or DMA-BUF data path.
