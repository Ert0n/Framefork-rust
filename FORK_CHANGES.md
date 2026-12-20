# Fork Change Log

This document records the repository-management and source changes made in the **Ert0n/Framefork-rust** fork. It is a factual status log, not a claim that the security work is complete.

Last reviewed: 2026-12-20.

## Repository

- Fork of the upstream repository: [aliumutidiz/frame-rust](https://github.com/aliumutidiz/frame-rust).
- The fork was renamed to **Framefork-rust**: [Ert0n/Framefork-rust](https://github.com/Ert0n/Framefork-rust).
- The upstream repository was not modified by this work.
- No pull request has been opened or merged as part of these changes.

## Branches

| Branch | Current state |
|---|---|
| `main` | Remains at the fork's original baseline commit `2367a03496f5e2f7be0f8fccc7ed12a06beae5a1`. |
| `secure-web` | Contains one follow-up commit, `b9afa7cfdd13c202206cea14085eae3f87fc064f`, based on the same baseline. |
| `hardened-no-web` | Created from the original baseline; no source changes have been committed to it yet. |

## Source change committed so far

### `secure-web` — `crates/ui/src/app.rs`

Commit: `b9afa7cfdd13c202206cea14085eae3f87fc064f`

The commit makes these changes to the desktop UI WebView configuration:

1. Removes `msSmartScreenProtection` from the UI WebView's `--disable-features` argument list.
2. Removes `--disable-client-side-phishing-detection` from the UI WebView arguments.
3. Adds a Wry navigation handler that allows navigation only to URLs beginning with `https://frameui.localhost/`.

**Important limitation:** this is a partial hardening change, not a complete WebView security fix. The corresponding browser arguments in `crates/web/src/host.rs` and `crates/web/src/media_host.rs` have not yet been changed. The updater in `crates/ui/src/updater.rs` has not yet been changed to verify the downloaded installer's published digest or provenance. The source change has not been recorded here as passing a Windows build or test run.

## Existing project rules — inherited, not newly added here

The following files already existed in the fork's baseline and contain the project's working rules:

- `CONTRIBUTING.md` — clean-room implementation only; no GPL code copying or third-party binary patching; no committing copyrighted Wallpaper Engine / Workshop assets or proprietary SDK binaries; explain every `unsafe` block with a `// SAFETY:` comment; use RAII for Win32/COM resources; keep pull requests focused and include before/after screenshots for visual changes when possible.
- `.gitignore` — excludes local test fixtures and generated outputs, among other local-only or build artifacts.
- `Cargo.toml` — declares `MIT OR Apache-2.0` and enables Clippy's `undocumented_unsafe_blocks = "deny"` lint.

These baseline files are present on `main`, `secure-web`, and `hardened-no-web`. They were checked and adopted as mandatory working rules; they are not represented as new code changes made by this fork.

## Work not yet completed

- Finish the `secure-web` hardening consistently across the UI WebView and wallpaper/media WebViews.
- Implement updater verification of the release asset digest, and evaluate independent provenance/signature verification before launching an installer.
- Build and test the Windows workspace after each focused change; record the actual CI results.
- Design and implement the `hardened-no-web` variant. Removing WebView2 is an architectural change because the current desktop UI and some wallpaper/media paths depend on it; the branch is not yet a completed no-WebView build.

## Change-control commitments

All future work in this fork must follow `CONTRIBUTING.md`: use clean-room implementations, do not add copyrighted or proprietary assets, document `unsafe` invariants, manage Win32/COM handles with RAII, and keep each pull request focused. Do not describe a change as complete until the relevant source changes have been read back and the applicable build/tests have actually passed.
