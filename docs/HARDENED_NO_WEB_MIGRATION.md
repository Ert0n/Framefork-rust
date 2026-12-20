# Hardened No-WebView Migration Plan

## Goal

Create a build of Framefork-rust that does not use WebView2, Wry, embedded browser content, or HTML/JavaScript wallpaper hosting. Preserve the wallpaper manager, tray, settings, local video, static/animated images, Live2D, and native scene rendering wherever those features can be supported without a browser engine.

This is a migration plan, not a claim that the no-WebView implementation is already complete.

## Verified current dependencies

The baseline source was inspected before planning this migration:

1. **Main desktop UI**
   - `crates/ui/src/app.rs` creates the main UI with Wry `WebViewBuilder`, a custom `frameui.localhost` protocol, and JavaScript IPC.
   - `crates/ui/src/protocol.rs` uses `wry::http` for the embedded UI protocol and preview/thumbnail responses.
   - `crates/ui/src/window.rs` owns the native Win32 top-level window and message pump, but currently hosts the WebView2 UI surface. It is not, by itself, a replacement UI.

2. **Web wallpaper support**
   - `crates/web` contains the Wallpaper Engine WebView2 host, local asset protocol, JavaScript shim, and media WebView.
   - `crates/tools/src/phase3.rs` implements the `run-web` and WebView2 shim smoke-test paths.
   - The `frame-web` crate is included in the root workspace.

3. **Video and image fallback**
   - `crates/tools/src/main.rs` uses `frame_web::MediaWallpaperView` for the built-in local video/image fallback when libmpv is unavailable and for image formats.
   - `crates/video` already contains a native `libmpv` / D3D11 video player. This is a candidate for the no-WebView video path, subject to packaging and runtime tests.
   - A native static/animated image rendering path still needs to be selected and tested; do not assume that removing the WebView fallback preserves image support.

## Required migration stages

### Stage 1 — Native media renderers

- Make the local video path independent of `frame-web`, using the existing native `frame-video` / libmpv integration.
- Define explicit behavior when libmpv is unavailable: fail with a clear actionable error rather than silently opening a WebView.
- Implement or select a native image/GIF renderer using the existing rendering stack or a separately reviewed native dependency.
- Preserve pause/resume, monitor sizing, scaling, audio, and lifecycle behavior.
- Add tests for supported formats, missing files, monitor changes, and resource cleanup.

### Stage 2 — Remove Wallpaper Engine HTML hosting

- Remove `run-web`, WebView2 wallpaper hosting, and the WebView2 shim smoke test from the no-WebView CLI build.
- Retain only Wallpaper Engine content formats that have a native implementation in this project.
- Update command help and error messages so unsupported HTML/JS wallpapers are clearly identified.
- Do not copy GPL code or proprietary binaries to recreate browser behavior.

### Stage 3 — Replace the main desktop UI

- Replace the WebView/HTML/JavaScript interface in `crates/ui/src/app.rs` with native Win32 controls or another reviewed non-browser UI toolkit.
- Preserve the current workflows: wallpaper library, import/archive handling, settings, playlist, monitor selection, hotkeys, workshop/catalog navigation where available, updater, tray, and status notifications.
- Keep the existing business logic and supervisor where possible; isolate the presentation rewrite from security-sensitive operations.
- Remove the `frameui.localhost` custom protocol and browser-specific IPC only after equivalent native actions/events are implemented.
- Verify that no browser runtime is created by the UI.

### Stage 4 — Dependency and packaging cleanup

- Remove `crates/web` from workspace members only after all callers are migrated.
- Remove Wry and browser protocol dependencies from all crates in the no-WebView feature set.
- Update `Cargo.lock`, CI, CLI help, installer packaging, and documentation.
- Ensure local fixtures remain gitignored and no Wallpaper Engine/Workshop/proprietary assets are committed.

## Acceptance criteria

The branch is not complete until all of these are true:

- The no-WebView build compiles on Windows with the documented stable toolchain.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass.
- A dependency audit confirms that no crate in the no-WebView application depends on Wry/WebView2.
- A runtime check confirms that starting the UI and each supported wallpaper type does not create WebView2/Edge browser processes.
- Local video, static images, animated GIFs, Live2D, native scenes, multi-monitor layout, pause/resume, tray controls, import, and updater workflows pass Windows smoke tests.
- Unsupported web/HTML wallpapers fail safely with a clear explanation.
- Each focused feature is committed separately and reviewed before merging.

## Working constraints

- Follow `CONTRIBUTING.md`: clean-room implementation only, no GPL code copying, no third-party binary patching, no proprietary/copyrighted assets in Git, and focused pull requests.
- Every new `unsafe` block must document its safety invariants with `// SAFETY:`.
- Wrap Win32/COM resources in RAII types with `Drop`.
- Never describe the migration as complete based only on removing a dependency or deleting a module. Require compilation and runtime validation.
