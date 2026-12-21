# Framefork KDE Plasma 6 Wallpaper

KDE Plasma 6 wallpaper package for Framefork-rust. Plasma owns the desktop
surface; a compiled Qt 6 QML extension connects each wallpaper instance to the
Rust control-plane daemon through a private Unix-domain socket.

## Current integration

- Plasma 6 `Plasma/Wallpaper` package and per-output QML `WallpaperItem`.
- Compiled Qt 6 QML extension exposing `DaemonClient` and `FrameImageItem`.
- Versioned JSON control requests for output registration, scene selection,
  pause state and status.
- Per-output registration heartbeat every 15 seconds; both daemon state and
  renderer worker expire outputs after 60 seconds without a heartbeat.
- One daemon-owned Vulkan context and one existing `frame-render`
  `SceneRenderer` per active output. The renderer runs off-screen at 30 FPS
  by default (configurable from 1 to 60 FPS).
- QML reads the latest RGBA8 frame from
  `$XDG_RUNTIME_DIR/framefork/frames/`; files are named using a SHA-256 digest
  of the display ID and are protected by POSIX shared/exclusive `flock`
  locks. The file and directory permissions are 0600 and 0700 respectively.
- The Qt `FrameImageItem` polls at approximately 30 Hz, validates the frame
  header and dimensions, and copies a complete frame before releasing its
  shared lock.

The render path uses the existing Rust scene renderer; it does not add a
separate rendering engine. The GPU readback and file-backed runtime frame
exchange are a first working bridge, not the final zero-copy design. The
renderer is currently copied from GPU to CPU RGBA and then read by Qt. It does
not yet use DMA-BUF or a directly shared GPU texture.

A default scene can be selected when starting the daemon with `--scene`.
Alternatively, the QML `scenePath` property sends a per-output scene selection.
The path must be absolute and identify a scene directory or a `.pkg` file.

## Known Linux media limitations

PipeWire loopback capture and MPRIS metadata are not connected (audio capture
reports silence and media metadata is empty). Embedded MP4-in-TEX decoding is
unavailable on non-Windows builds. The existing Windows Media Foundation
decoder and WASAPI/SMTC adapters remain Windows-only. Scene sound playback
uses the portable `rodio` path, but it does not replace PipeWire capture.

## Requirements

- KDE Plasma 6
- Qt 6.4 or newer development/runtime packages, including Qt Quick
- CMake 3.16 or newer
- Rust toolchain for the control daemon and shared renderer
- Vulkan-capable graphics driver for off-screen rendering
- ALSA development headers when building the renderer/audio workspace crate
- `kpackagetool6`

On Debian/Ubuntu, the build dependencies are:

    sudo apt install qt6-base-dev qt6-declarative-dev pkg-config libasound2-dev

The Qt plugin is separate from the Rust workspace and does not add Qt
dependencies to the Rust crates.

## Build the package

From the repository root:

    cmake -S kde/plasma-wallpaper -B build/kde-wallpaper -DCMAKE_BUILD_TYPE=Release
    cmake --build build/kde-wallpaper --target package

The archive is created at:

    build/kde-wallpaper/framefork-kde-wallpaper.zip

The ZIP has KPackage's expected root layout: `metadata.json` and
`contents/`. It includes the compiled QML extension at
`contents/ui/bridge/libframeforkkdebridge.so`.

## Install and start the user service

Install the daemon executable with the renderer feature enabled:

    cargo install --path crates/kde-ipc --features renderer --bin framefork-kde-daemon --root "$HOME/.local"

Install only the systemd user unit from CMake:

    cmake --install build/kde-wallpaper --prefix "$HOME/.local" --component framefork-daemon

Reload systemd and enable the daemon for this user:

    systemctl --user daemon-reload
    systemctl --user enable --now framefork-kde-daemon.service

The daemon creates its control socket at:

    $XDG_RUNTIME_DIR/framefork/daemon.sock

To start the same default scene on every registered output, add a systemd user
override. Use an absolute scene directory or `.pkg` path:

    systemctl --user edit framefork-kde-daemon.service

Add the following override, changing the example path:

    [Service]
    ExecStart=
    ExecStart=%h/.local/bin/framefork-kde-daemon --scene /absolute/path/to/your/scene

Then reload and restart the service:

    systemctl --user daemon-reload
    systemctl --user restart framefork-kde-daemon.service

The default render rate is 30 FPS. It can be changed to 1–60 FPS by adding
`--fps 30` (or another value) to `ExecStart`.

Install the wallpaper package into Plasma:

    kpackagetool6 --type Plasma/Wallpaper --install \
      build/kde-wallpaper/framefork-kde-wallpaper.zip

Then open Desktop and Wallpaper → Wallpaper Type → Framefork in Plasma's
desktop configuration. When a scene has been selected, the diagnostic surface
is replaced by live RGBA frames from the daemon. A scene can also be selected
per output by setting the QML `scenePath` property to an absolute path.

Useful service commands:

    systemctl --user status framefork-kde-daemon.service
    journalctl --user -u framefork-kde-daemon.service -f

To remove the wallpaper package and disable the daemon service:

    kpackagetool6 --type Plasma/Wallpaper --remove org.framefork.kde
    systemctl --user disable --now framefork-kde-daemon.service
    rm "$HOME/.local/share/systemd/user/framefork-kde-daemon.service"
    systemctl --user daemon-reload

If Plasma does not list a newly installed package, restart the Plasma shell
or log out and back in.

## Validation

CI compiles the Qt bridge and QML frame item, then loads and instantiates both
through a `QQmlEngine`. It builds the KPackage ZIP and validates the package
and systemd install components. The Rust jobs compile the daemon with its
renderer feature, test the frame-file format and permissions, run IPC tests
and Clippy, and run the existing synthetic scene renderer on the Mesa software
Vulkan adapter (lavapipe). Windows workspace formatting, Clippy and unit tests
are also checked.

A real Plasma 6 session is still required to validate KPackage discovery,
Wayland/X11 wallpaper composition, frame presentation, multi-monitor hotplug,
and systemd lifecycle. The CI does not claim those desktop-runtime checks.

## Remaining integration work

1. Validate end-to-end frame presentation, output hotplug and daemon restart in
   a real Plasma 6 Wayland and X11 session.
2. Replace the file-backed runtime frame exchange with a lower-copy shared
   memory design and evaluate DMA-BUF for direct GPU sharing.
3. Connect PipeWire capture and MPRIS metadata; add a Linux embedded-video
   decoder.
