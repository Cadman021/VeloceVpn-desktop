# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- One-command extension build (`npm run build:ext`) that generates a local signing key when none exists, pins the resulting extension ID in `manifest.json`, and injects the same ID into the desktop build (`VITE_EXTENSION_ID`)
- `npm run backend` and `npm run native-host` scripts that replace the manual PyInstaller / `cargo build` steps
- `npm run check:extension-id` helper to print the ID of the current signing key
- CI workflow (frontend + extension build, and a guard that fails if key material is committed)
- Release workflow producing Windows MSI/NSIS, Linux bundles and a zipped extension

### Changed

- The native messaging host is registered with the extension ID reported by the client at runtime instead of a hard-coded one, so builds from any key keep working
- `register_native_host` validates the supplied ID before writing the host manifest

### Removed

- Committed extension signing key, `dist-extension.pem`, `dist-extension.crx` and the prebuilt `dist-extension/` folder
- Hard-coded `api.honeyface.ir` host permission (the desktop client never calls it) and the unused `veloce-native-host-manifest.json` pointing at a fixed install path
- Prebuilt `src-tauri/binaries/backend-old.exe`

### Security

- Repository history no longer ships a private extension key; each developer or CI run uses its own, optionally supplied through the `VELOCE_EXTENSION_KEY` secret

## [1.0.0]

- First public desktop release: Tauri shell with a Python/Xray sidecar, system-wide Windows proxy, system tray, autostart, bypass list and ad-block toggle
- Chrome extension sharing the same UI, talking to the local backend over native messaging
