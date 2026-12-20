# Linux package previews

The Linux target in this branch is currently an **experimental X11 command-line scene player**, not the full Framefork desktop manager.

## Debian / Ubuntu

Build the binary and create a local .deb:

```sh
bash packaging/debian/build-deb.sh 2.3.2
```

If the release binary has already been built:

```sh
bash packaging/debian/build-deb.sh 2.3.2 --skip-build
```

Install it with:

```sh
sudo apt install ./dist/framefork-wallpaper_2.3.2_amd64.deb
```

Run it from an X11 session:

```sh
frame-linux-wallpaper /path/to/wallpaper-folder --fps 30
```

## Arch Linux

The experimental PKGBUILD in packaging/arch/PKGBUILD builds directly from the linux/vulkan-render-foundation branch:

```sh
cd packaging/arch
makepkg -si
```

It creates an Arch package for the CLI runner only. It is not yet an AUR release.

## Runtime limitations

- X11 only. Wayland sessions are rejected.
- Requires a Vulkan loader and a working Vulkan ICD from the system or GPU vendor.
- Scene folders and .pkg wallpapers are the current supported inputs.
- Web, application, and external video wallpapers are not supported by this runner yet.
- Embedded MP4 .tex textures, system loopback spectrum capture, and MPRIS metadata are not implemented.
- The current desktop host creates one X11 root-screen-sized window; multi-monitor hotplug and real desktop-environment validation are outstanding.

Do not treat these packages as a stable Linux release until they have been tested on real Debian/Ubuntu and Arch desktop installations.