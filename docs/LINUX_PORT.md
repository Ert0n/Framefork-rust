# Linux port status

Linux support is under development. The current public release remains Windows-only; this document tracks the work required before Debian/Ubuntu and Arch Linux packages can be published.

## Landed in the Vulkan renderer foundation

- `frame-render` selects Vulkan by default on non-Windows targets; Windows keeps its existing DirectX 12 default.
- Cargo enables DX12 only for Windows builds and Vulkan for non-Windows renderer builds.
- Windows WASAPI and WinRT System Media Transport Controls implementations are isolated behind Windows target configuration.
- Platform-independent media snapshot types are shared. The current non-Windows media monitor is an inert placeholder; Linux MPRIS integration is not implemented.
- Embedded MP4 Wallpaper Engine `.tex` textures use Windows Media Foundation + D3D11 today. The non-Windows implementation currently returns an explicit unsupported error rather than trying to load Windows APIs.
- Added an initial `frame-linux-wallpaper` CLI runner behind the `linux-wallpaper` feature. It loads a scene directory or `.pkg`, creates an X11 desktop surface, and presents frames through the shared Vulkan renderer.
- Added Linux text-font lookup through Fontconfig (`fc-match`) with DejaVu/Liberation/Noto fallback paths.
- Ubuntu CI compiles the Vulkan renderer and Linux runner, verifies the Mesa software Vulkan driver (lavapipe), smoke-tests the X11 host under Xvfb, and runs renderer tests.

## Not supported yet

This foundation is not a Linux desktop application and does not produce installable Linux packages yet.

- The existing `frame-ui` and `frame-tools` management applications are still Windows-only. The Linux runner is a separate command-line program, not the full manager UI.
- The current Linux X11 host creates one root-screen-sized desktop window. Multi-monitor enumeration/hotplug and desktop-environment-specific validation are still outstanding.
- The X11 host depends on the window manager honoring EWMH desktop/below hints; this has not yet been validated on a real Xfce/KDE/GNOME X11 desktop.
- The current Linux host is limited to X11 and requires real desktop-environment validation before it can be treated as supported.
- System audio capture and media-session integration (PipeWire/PulseAudio and MPRIS) are not implemented.
- Linux external video playback and hardware decode integration are not implemented.
- The WebView host still uses Windows-specific WebView2 APIs; Linux needs its WebKitGTK-backed Wry path.
- The Linux CLI runner supports scene folders and `.pkg` files only; Web, application, and external video wallpapers are not supported by this runner yet.
- No `.deb`, Arch `PKGBUILD`, or `.pkg.tar.zst` release assets are generated yet.

## Current CLI runner (development only)

After building with the Linux feature:

```sh
cargo build --release --locked --features linux-wallpaper -p frame-desktop-host --bin frame-linux-wallpaper
```

Run it from an X11 session:

```sh
./target/release/frame-linux-wallpaper /path/to/wallpaper-folder --fps 30
```

The runner accepts `--we-assets PATH`, `--volume 0..100`, `--mute`, and `--seconds N`. Scene audio layers use the default Linux audio output when enabled. System loopback spectrum capture and MPRIS media metadata are not implemented, so audio-reactive shader uniforms currently receive silence.

## Packaging targets

Once the Linux application can launch and manage wallpapers correctly:

- Debian, Ubuntu, and Linux Mint: `.deb` package.
- Arch Linux, Manjaro, and EndeavourOS: PKGBUILD and `.pkg.tar.zst` package.

Packages will be added to GitHub Releases only after the Linux binaries build and are tested on their target desktop environments.
