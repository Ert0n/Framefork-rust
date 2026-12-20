#!/usr/bin/env bash
set -euo pipefail

version="${1:-}"
build_mode="${2:-}"

if [[ -z "$version" ]]; then
    echo "Usage: bash packaging/debian/build-deb.sh <version> [--skip-build]" >&2
    exit 2
fi
if [[ ! "$version" =~ ^[0-9][A-Za-z0-9.+~:-]*$ ]]; then
    echo "Invalid Debian package version: $version" >&2
    exit 2
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"

if [[ "$build_mode" != "--skip-build" ]]; then
    cargo build --release --locked --features linux-wallpaper -p frame-desktop-host --bin frame-linux-wallpaper
fi

binary="target/release/frame-linux-wallpaper"
if [[ ! -x "$binary" ]]; then
    echo "Linux runner binary not found or not executable: $binary" >&2
    exit 1
fi

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

install -Dm755 "$binary" "$stage/usr/bin/frame-linux-wallpaper"
install -Dm644 LICENSE-MIT "$stage/usr/share/doc/framefork-wallpaper/copyright-MIT"
install -Dm644 LICENSE-APACHE "$stage/usr/share/doc/framefork-wallpaper/copyright-APACHE"
install -Dm644 docs/LINUX_PORT.md "$stage/usr/share/doc/framefork-wallpaper/LINUX_PORT.md"

mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: framefork-wallpaper
Version: $version
Section: graphics
Priority: optional
Architecture: amd64
Maintainer: Framefork contributors
Homepage: https://github.com/Ert0n/Framefork-rust
Depends: libc6, libgcc-s1, libstdc++6, libvulkan1, libx11-6, libfontconfig1, fonts-dejavu-core, libasound2 | libasound2t64
Description: Experimental X11 Wallpaper Engine scene renderer
 Experimental command-line scene wallpaper renderer using Vulkan and X11.
 This package is not the full Framefork desktop manager and does not
 support Wayland, Web wallpapers, application wallpapers, embedded MP4
 .tex textures, or system audio spectrum capture yet.
CONTROL

mkdir -p dist
output="dist/framefork-wallpaper_${version}_amd64.deb"
dpkg-deb --build --root-owner-group "$stage" "$output"
echo "Created $output"
