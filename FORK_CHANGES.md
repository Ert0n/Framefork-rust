# Fork Change Log

This document records repository administration, source changes, review branches, and verified work status for **Ert0n/Framefork-rust**. It does not claim that the security project is finished.

Last reviewed: 2026-12-20.

## Repository

- Forked from [aliumutidiz/frame-rust](https://github.com/aliumutidiz/frame-rust).
- Renamed to **[Ert0n/Framefork-rust](https://github.com/Ert0n/Framefork-rust)**.
- The upstream repository was not modified.
- No pull request described here has been merged.

## Branches and review status

| Branch | Current status |
|---|---|
| `main` | Documentation-only commits update this log. Application source remains at the original fork baseline; no security source changes have been merged. |
| `secure-web` | Integration branch at `78302d7d40bc0addf6b2a129784dfcb8bed4b194`; contains the WebView and updater work listed below. Not merged. |
| `hardened-no-web` | Contains `docs/HARDENED_NO_WEB_MIGRATION.md` (commit `dbbd9c91cfca93c02db83286afd31448f48dfc3b`). No no-WebView source implementation is committed. |
| `fix/webview-protections` | Draft PR #1: https://github.com/Ert0n/Framefork-rust/pull/1 |
| `fix/updater-sha256` | Draft PR #2: https://github.com/Ert0n/Framefork-rust/pull/2 |
| `ci/variant-validation` | Draft PR #3: https://github.com/Ert0n/Framefork-rust/pull/3 |

## Security source changes on `secure-web`

### WebView protections

The following three files were changed:

- `crates/ui/src/app.rs`: removes the arguments that disabled SmartScreen and client-side phishing detection in the desktop UI WebView; limits top-level navigation to `https://frameui.localhost/`.
- `crates/web/src/host.rs`: restores those protections in Wallpaper Engine WebViews; limits top-level navigation to `https://frame.localhost/`.
- `crates/web/src/media_host.rs`: restores those protections in the local media WebView; limits top-level navigation to `https://framemedia.localhost/`.

The navigation handlers constrain top-level navigation. They are not a complete subresource/network allowlist, and they do not prevent web wallpapers from requesting external resources.

### MSI updater integrity

Files changed:

- `crates/ui/src/updater.rs`
- `crates/ui/src/app.rs`
- `crates/ui/Cargo.toml`
- `Cargo.lock`

The updater now reads the MSI asset's `digest` field from GitHub Release metadata, requires a valid `sha256:<64 hex>` value before exposing the install URL, checks the reported asset size when available, and compares the downloaded bytes' SHA-256 before saving the MSI for installation. Missing or mismatched digests fail closed. Tests cover digest parsing, absence of release digests, and matching/mismatching bytes.

**Security limitation:** this validates the file against the SHA-256 digest returned by GitHub's Release API over HTTPS. It does not yet independently verify the GitHub build-provenance attestation or a publisher signature. Do not describe it as full provenance verification.

## CI workflow update

Draft PR #3 updates `.github/workflows/ci.yml` to run the existing Windows formatting, Clippy, and workspace test job for pushes to `secure-web`, `hardened-no-web`, `fix/**`, and `ci/**`, as well as `main`. It also adds `workflow_dispatch` for manual runs.

## No-WebView migration plan

The baseline was inspected and the removal scope documented in [`docs/HARDENED_NO_WEB_MIGRATION.md`](https://github.com/Ert0n/Framefork-rust/blob/hardened-no-web/docs/HARDENED_NO_WEB_MIGRATION.md).

The key finding is that WebView2 is used not only for HTML wallpapers: it also hosts the main desktop UI and the built-in local video/image fallback. The existing native libmpv/D3D11 renderer is a potential video path, but native image rendering and a complete non-browser desktop UI still need to be implemented. The no-WebView branch is therefore not complete.

## Existing contribution rules — inherited from the baseline

These files already existed in the original fork baseline and were verified on `main`, `secure-web`, and `hardened-no-web`:

- `CONTRIBUTING.md`: clean-room implementation only; no copying/porting GPL code or patching third-party binaries; no committing copyrighted Wallpaper Engine/Workshop content or proprietary SDK binaries; every `unsafe` block must include a `// SAFETY:` explanation; Win32/COM resources should use RAII; focused pull requests and before/after screenshots for visual changes.
- `.gitignore`: excludes local fixtures and generated outputs.
- `Cargo.toml`: declares `MIT OR Apache-2.0` and denies undocumented unsafe blocks through Clippy.

These rules were adopted as mandatory working constraints; they were not newly added by the security patches.

## Validation status

- Source files were read back from GitHub after commits.
- The latest-release API was checked and the current MSI asset exposes a SHA-256 digest.
- The GitHub CI workflow is present and marked active.
- **No GitHub Actions workflow runs or check-runs were returned for PR #1, #2, or the CI workflow change.** Therefore formatting, Clippy, tests, and Windows build are not yet confirmed as passing.
- All three PRs remain draft and unmerged.

## Completion requirements

Do not mark the project finished until the focused PRs pass Windows CI, the MSI provenance/signature gap is addressed or explicitly accepted, and the `hardened-no-web` branch has an actual browser-free implementation that builds and passes runtime smoke tests. Continue following `CONTRIBUTING.md` for every change.
