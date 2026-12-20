# Framefork KDE Plasma 6 Wallpaper

Initial KDE integration for Framefork-rust. This milestone provides a native
Plasma wallpaper package and a per-output diagnostic surface. It does not yet
start the Rust renderer or daemon.

## Scope

- Plasma 6 wallpaper package (Plasma/Wallpaper).
- QML WallpaperItem entry point.
- Per-wallpaper-instance output diagnostics using Qt Screen attached
  properties: output name, pixel size, virtual desktop origin and device scale.
- CMake packaging and install rules.

Plasma owns the desktop surface. The shared Framefork Rust engine remains
responsible for scenes, animation, audio analysis and rendering. IPC and GPU
frame transport will be introduced in subsequent milestones.

## Requirements

- KDE Plasma 6
- Qt 6 QML runtime
- CMake 3.16 or newer
- kpackagetool6

The plugin uses Plasma-provided QML imports at runtime and does not add a Qt
or KDE dependency to the Rust workspace.

## Build package

From the repository root:

    cmake -S kde/plasma-wallpaper -B build/kde-wallpaper
    cmake --build build/kde-wallpaper --target package

The archive is created at:

    build/kde-wallpaper/framefork-kde-wallpaper.zip

The ZIP has KPackage's expected root layout: metadata.json and contents/.

## Install for the current user

    kpackagetool6 --type Plasma/Wallpaper --install \
      build/kde-wallpaper/framefork-kde-wallpaper.zip

Then open Desktop and Wallpaper → Wallpaper Type → Framefork in Plasma's
desktop configuration.

To remove the package:

    kpackagetool6 --type Plasma/Wallpaper --remove org.framefork.kde

If Plasma does not list a newly installed package, restart the Plasma shell
or log out and back in.

## Validation

1. Select Framefork as the wallpaper on a single display.
2. Confirm that the diagnostic gradient and FRAMEFORK label are visible.
3. On a multi-monitor setup, assign Framefork to each display.
4. Confirm each instance prints its own output name, resolution, scale and
   virtual desktop origin to the Plasma log.

Useful log command:

    journalctl --user -f | grep -i '\[Framefork\]'

## Next steps

1. Add automated metadata/QML/package checks.
2. Define the versioned daemon IPC contract.
3. Add a Rust KDE host/daemon and per-display lifecycle.
4. Connect an off-screen wgpu render target.
5. Add shared-memory frame transport, then evaluate DMA-BUF.
