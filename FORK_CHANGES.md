# Fork Change Log

This document records repository administration, source changes, pull requests, and verified work status for **Ert0n/Framefork-rust**. It is a factual status log; it does not claim that both product variants are complete.

Last reviewed: 2026-12-20.

## Repository

- Forked from [aliumutidiz/frame-rust](https://github.com/aliumutidiz/frame-rust).
- Renamed to **[Ert0n/Framefork-rust](https://github.com/Ert0n/Framefork-rust)**.
- The upstream repository was not modified.

## Current branches

| Branch | Current status |
|---|---|
| `main` | Contains the merged WebView hardening, MSI SHA-256 updater check, and CI workflow updates. Current head: `f85a87c8314be36a0239ce02d9cda01ccfb1a168`. |
| `secure-web` | Synced with the validated `main` source tree in merge commit `5d76da9c6700e4b004e20d74aa4abe3e23e06304`. Latest Windows push CI passed. |
| `hardened-no-web` | Synced with the validated `main` baseline while retaining `docs/HARDENED_NO_WEB_MIGRATION.md` in merge commit `8e1a6fa7ad630d170ebcc0f83a78844890f97f1b`. It still has no browser-free application implementation. Latest baseline Windows push CI passed. |
| `fix/webview-protections` | PR #1 merged. |
| `fix/updater-sha256` | PR #2 merged. |
| `ci/variant-validation` | PR #3 merged. |

## Merged changes

### PR #1 — WebView browser protections

PR: https://github.com/Ert0n/Framefork-rust/pull/1  
Merge commit: `c601110b572e07466a715492736570ea4ec507d3`

Files changed:

- `crates/ui/src/app.rs`: removes the arguments that disabled SmartScreen and client-side anti-phishing protection in the desktop UI WebView; limits top-level navigation to `https://frameui.localhost/`.
- `crates/web/src/host.rs`: restores those protections in Wallpaper Engine WebViews; limits top-level navigation to `https://frame.localhost/`.
- `crates/web/src/media_host.rs`: restores those protections in the local media WebView; limits top-level navigation to `https://framemedia.localhost/`.

**Validation:** GitHub Actions Windows job passed all three steps on PR #1: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.

**Security limitation:** these handlers constrain top-level navigation only. They are not a complete subresource/network allowlist; web wallpapers may still request external resources.

### PR #3 — CI for working branches

PR: https://github.com/Ert0n/Framefork-rust/pull/3  
Merge commit: `c846167ae4c462bb43a53a2ae47996c6b90c48f8`

Updated `.github/workflows/ci.yml` so Windows formatting, Clippy, and workspace tests run on pushes to `secure-web`, `hardened-no-web`, `fix/**`, and `ci/**`, in addition to `main`. Added `workflow_dispatch` for manual runs.

**Validation:** Windows CI passed for both the PR event and the push event, including formatting, Clippy, and workspace unit tests.

### PR #2 — Updater SHA-256 verification

PR: https://github.com/Ert0n/Framefork-rust/pull/2  
Merge commit: `44b23c912eb08e678785bde3774912b340ac1443`  
Validated head: `41ada1ab7ffaf82a40b4431c832bbf91c2326b1c`

Files changed:

- `crates/ui/src/updater.rs`
- `crates/ui/src/app.rs`
- `crates/ui/Cargo.toml`
- `Cargo.lock`

The updater now reads the MSI asset's `digest` field from GitHub Release metadata, requires a valid `sha256:<64 hex>` before exposing the install URL, checks the reported asset size when available, and compares the downloaded bytes' SHA-256 before saving the MSI for installation. Missing or mismatched digests fail closed. Tests cover digest parsing, absent digest metadata, and matching/mismatching bytes.

**Validation:** the final PR #2 Windows Actions run (#7) passed `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.

**Security limitation:** this validates the installer against the SHA-256 digest returned by GitHub's Release API over HTTPS. It does not independently verify the GitHub build-provenance attestation or a publisher signature. This is not full provenance verification.

## No-WebView migration plan

The architectural investigation and migration plan are documented in [`docs/HARDENED_NO_WEB_MIGRATION.md`](https://github.com/Ert0n/Framefork-rust/blob/hardened-no-web/docs/HARDENED_NO_WEB_MIGRATION.md).

The baseline uses WebView2 not only for HTML wallpapers: it also hosts the main desktop UI and the built-in local video/image fallback. The existing native libmpv/D3D11 renderer is a potential video path, but native image/GIF rendering and a complete browser-free desktop UI still need to be implemented. The no-WebView branch is not complete.

## Portable Windows mode

Work is underway on branch `fix/portable-mode`. The current portable ZIP is being changed from a no-installer archive into a self-contained data layout: the archive receives a `portable.mode` marker and writes mutable state into `data/` beside the executable. Settings, downloads, imported wallpapers, catalog content, WebView2 profiles, logs, and shader cache use the shared portable data directory. Stored paths beneath that data directory are rebased if the portable folder is moved.

Portable mode intentionally disables Windows auto-start registration and MSI-based automatic updates; updates are performed by downloading the portable ZIP. The MSI installer remains separate and keeps per-user Windows data paths. This work still requires a passing Windows CI run and code review before it is considered complete.

## Existing contribution rules — inherited from the baseline

These files already existed in the original fork baseline and were verified on `main`, `secure-web`, and `hardened-no-web`:

- `CONTRIBUTING.md`: clean-room implementation only; no copying/porting GPL code or patching third-party binaries; no committing copyrighted Wallpaper Engine/Workshop content or proprietary SDK binaries; every `unsafe` block must include a `// SAFETY:` explanation; Win32/COM resources should use RAII; focused pull requests and before/after screenshots for visual changes.
- `.gitignore`: excludes local fixtures and generated outputs.
- `Cargo.toml`: declares `MIT OR Apache-2.0` and denies undocumented unsafe blocks through Clippy.

These rules were adopted as mandatory working constraints; they were not newly added by the security patches.

## Current validation and completion criteria

- PR #1: merged after all Windows CI checks passed.
- PR #2: merged after all Windows CI checks passed, including tests for the SHA-256 verification helper.
- PR #3: merged after Windows CI passed on both PR and push events.
- Post-merge Windows push CI passed on `main` (run #14), `secure-web` (run #15), and `hardened-no-web` (run #16). Each run passed formatting, Clippy, and workspace tests. The `hardened-no-web` result validates only the current workspace baseline; it does not validate a browser-free build because that implementation does not exist yet.
- `hardened-no-web`: still needs native media rendering and a native desktop UI, plus a no-WebView-specific build and runtime checks showing no WebView2 processes.
- The updater still needs independent provenance/signature verification, or an explicit, documented decision to accept the GitHub API digest as the trust anchor.

Do not mark the project finished until the remaining work is implemented, reviewed, and validated. Continue following `CONTRIBUTING.md` for every change.
