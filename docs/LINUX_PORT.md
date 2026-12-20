# Linux port status

Linux support is under development. The current public release remains Windows-only; this document tracks the work required before Debian/Ubuntu and Arch Linux packages can be published.

## Landed in the Vulkan renderer foundation

- `frame-render` selects Vulkan by default on non-Windows targets; Windows keeps its existing DirectX 12 default.
- Cargo enables DX12 only for Windows builds and Vulkan for non-Windows renderer builds.
- Windows WASAPI and WinRT System Media Transport Controls implementations are isolated behind Windows target configuration.
- Platform-independent media snapshot types are shared. The current non-Windows media monitor is an inert placeholder; Linux MPRIS integration is not implemented.
- Embedded MP4 Wallpaper Engine `.tex` textures use Windows Media Foundation + D3D11 today. The non-Windows implementation currently returns an explicit unsupported error rather than trying to load Windows APIs.
- Ubuntu CI compiles `frame-render` and `frame-script`, and runs renderer tests using Mesa's software Vulkan driver (lavapipe).

## Not supported yet

This foundation is not a Linux desktop application and does not produce installable Linux packages yet.

- `frame-ui`, `frame-tools`, and `frame-desktop-host` still contain Windows-specific Win32 desktop, process, tray, hotkey, monitor, and window-host code.
- There is no Linux wallpaper window host or desktop-environment integration yet.
- System audio capture and media-session integration (PipeWire/PulseAudio and MPRIS) are not implemented.
- Linux external video playback and hardware decode integration are not implemented.
- The WebView host still uses Windows-specific WebView2 APIs; Linux needs its WebKitGTK-backed Wry path.
- No `.deb`, Arch `PKGBUILD`, or `.pkg.tar.zst` release assets are generated yet.

## Packaging targets

Once the Linux application can launch and manage wallpapers correctly:

- Debian, Ubuntu, and Linux Mint: `.deb` package.
- Arch Linux, Manjaro, and EndeavourOS: PKGBUILD and `.pkg.tar.zst` package.

Packages will be added to GitHub Releases only after the Linux binaries build and are tested on their target desktop environments.
