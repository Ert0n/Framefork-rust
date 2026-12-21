# Framefork KDE Plasma 6 Wallpaper

KDE Plasma 6 wallpaper package for Framefork-rust. Plasma owns the desktop
surface; a small Qt 6 QML extension connects each wallpaper instance to the
Rust control-plane daemon through a local Unix-domain socket.

## Current integration

- Plasma 6 `Plasma/Wallpaper` package and QML `WallpaperItem`.
- Compiled Qt 6 QML extension plugin (`contents/ui/bridge`) exposing the
  `DaemonClient` type.
- Versioned JSON control requests over the private local daemon socket.
- Automatic hello/reconnect attempts, per-output registration and 15-second
  lease heartbeats; the daemon expires output registrations after 60 seconds.
- Physical output dimensions are calculated from Qt's device-independent
  screen size multiplied by its device-pixel ratio.
- CMake packaging and install rules.

The bridge currently supports hello, display registration/unregistration,
wallpaper selection, pause state, master volume and status requests. A systemd
user unit is provided as a separate install component; it can keep the daemon
running for the duration of the KDE login session.

The Rust `frame-render` scene renderer now compiles for Linux and selects
Vulkan by default. It is **not yet called by the KDE daemon or QML plugin**:
the wallpaper still displays a diagnostic placeholder, and GPU frames are not
transported to Plasma.

Linux-specific media support is incomplete and is reported explicitly rather
than silently emulated. PipeWire loopback capture and MPRIS metadata are not
connected (audio capture reports silence and media metadata is empty), and
embedded MP4-in-TEX decoding is unavailable on non-Windows builds. The existing
Windows Media Foundation decoder remains Windows-only. Scene sound playback
uses the portable `rodio` path, but it does not replace PipeWire capture.

## Requirements

- KDE Plasma 6
- Qt 6.4 or newer development/runtime packages
- CMake 3.16 or newer
- Rust toolchain for the control daemon and shared renderer
- Vulkan-capable graphics driver for off-screen rendering
- ALSA development headers when building the renderer/audio workspace crate
- `kpackagetool6`

On Debian/Ubuntu, the Qt build dependencies are:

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

Install the daemon executable into `~/.local/bin`:

    cargo install --path crates/kde-ipc --bin framefork-kde-daemon --root "$HOME/.local"

Install only the systemd user unit from CMake:

    cmake --install build/kde-wallpaper --prefix "$HOME/.local" --component framefork-daemon

Reload systemd and enable the daemon for this user:

    systemctl --user daemon-reload
    systemctl --user enable --now framefork-kde-daemon.service

The service restarts the daemon after an unexpected failure. Its socket is
created at:

    $XDG_RUNTIME_DIR/framefork/daemon.sock

Install the wallpaper package into Plasma:

    kpackagetool6 --type Plasma/Wallpaper --install \
      build/kde-wallpaper/framefork-kde-wallpaper.zip

Then open Desktop and Wallpaper → Wallpaper Type → Framefork in Plasma's
desktop configuration. The wallpaper instance should report its display to the
daemon; the QML surface indicates whether the control socket is reachable.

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

CI compiles and loads the Qt extension, builds the KPackage ZIP, checks the
QML module files, and validates the package and systemd install components.
The Linux renderer job checks the Rust renderer/video crates, verifies the
Vulkan default, and renders a synthetic scene through the software Vulkan
adapter. The IPC job runs formatting, unit tests and Clippy.

A real Plasma session is still required to validate QML plugin discovery,
wallpaper loading and multi-monitor hotplug behaviour. Useful logs:

    journalctl --user -f | grep -i '\[Framefork\]'

## Remaining integration work

1. Add reliable display leases/cleanup when a Plasma wallpaper instance is destroyed.
2. Add daemon-side renderer orchestration: resolve scene assets, retain a renderer per output and drive frame timing.
3. Add shared-memory frame transport from the existing off-screen RGBA renderer to the Qt/Plasma surface, then evaluate DMA-BUF.
4. Connect PipeWire capture and MPRIS media metadata; add a Linux embedded-video decoder.
5. Validate package discovery and multi-monitor hotplug in a real Plasma 6 session.
