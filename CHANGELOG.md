# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- One-command extension build (`npm run build:ext`) that generates a local signing key when none exists, pins the resulting extension ID in `manifest.json`, and injects the same ID into the desktop build (`VITE_EXTENSION_ID`)
- `npm run backend` and `npm run native-host` scripts that replace the manual PyInstaller / `cargo build` steps
- `npm run check:extension-id` helper to print the ID of the current signing key
- `scripts/prepare-sidecar.mjs` and a `prepare` step in the release workflow that fetch the backend sidecar from `VELOCE_SIDECAR_ARTIFACT` (or `VELOCE_SIDECAR_DIR` locally), so tagged releases ship a working installer without committing binaries
- CI workflow: extension + frontend build, a Windows `cargo check`, a guard that fails on committed key material or build output, and a smoke test for the prepare script
- Release workflow producing Windows MSI/NSIS, Linux bundles, a zipped extension and `SHA256SUMS.txt`

### Changed

- `VELOCE_EXTENSION_KEY` is honoured from the environment, so CI uses the secret instead of generating a throwaway key; the derived public key is passed to the manifest through the separate `VELOCE_EXTENSION_PUBKEY` variable
- The native messaging host is registered with the extension ID reported by the client at runtime instead of a hard-coded one, so builds from any key keep working
- `register_native_host` validates the supplied ID before writing the host manifest
- README split into English (`README.md`) and Persian (`README.fa.md`)

### Fixed

- Extension ID derivation left hex digits `a`–`f` unmapped, producing an ID that did not match the signing key; the alphabet conversion now uses `parseInt(c, 16)`

### Removed

- Committed extension signing key, `dist-extension.pem`, `dist-extension.crx` and the prebuilt `dist-extension/` folder
- Hard-coded `api.honeyface.ir` host permission (the desktop client never calls it) and the unused `veloce-native-host-manifest.json` pointing at a fixed install path
- Prebuilt `src-tauri/binaries/backend-old.exe`

### Security

- Repository history no longer ships a private extension key; each developer or CI run uses its own, optionally supplied through the `VELOCE_EXTENSION_KEY` secret
- The previously committed key is treated as compromised: releases use a freshly generated key with a new extension ID

## [1.0.0]

- First public desktop release: Tauri shell with a Python/Xray sidecar, system-wide Windows proxy, system tray, autostart, bypass list and ad-block toggle
- Chrome extension sharing the same UI, talking to the local backend over native messaging
