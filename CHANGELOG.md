# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project uses [Semantic Versioning](https://semver.org/).

## [1.0.0] - 2026-12-03

First public release of the desktop client and the browser extension.

### Added

**Desktop client (Windows)**

- One-click connect and disconnect, with a location list grouped by country and city, and a search field
- Latency test for a single server, for the whole list, and an "optimal server" shortcut
- Live throughput and ping indicators
- System-wide routing: traffic is sent through the Windows Internet Settings proxy (`HKCU\…\Internet Settings`), so applications other than the browser use the tunnel too, and the change is pushed to running processes immediately
- Bypass list for domains that must stay outside the tunnel
- Optional ad-block configuration, fetched as a separate `*.adblock.json` variant
- System tray icon reflecting the connection state; closing the window hides to the tray so a misclick cannot drop the tunnel, and **Quit** disconnects cleanly
- Optional autostart on Windows login
- Single-instance guard, so a second launch does not fight the first over port 8000
- Clean process-tree shutdown: quitting terminates the PyInstaller worker **and** Xray, leaving no orphan on port 8000

**Browser extension (Chrome / Edge, MV3)**

- Reuses the same React UI as the desktop client
- Applies `chrome.proxy` settings for the browser only
- Talks to the local backend over native messaging (`com.veloce.vpn`)

**Shared**

- Dark and light themes
- UI in English, Persian, French, Chinese and Russian, with real RTL layout for Persian
- Loopback-only backend API, protected by a per-install bearer token created at startup

### Security

- The local backend listens on `127.0.0.1` only and rejects requests without the per-install bearer token
- CORS is restricted to the known desktop and extension origins instead of `*`
- The previously committed extension signing key is treated as compromised: this release is signed with a freshly generated key, so the extension ID changed to `bkiepanfppkkebaipaplkheoncnnepkj`. Load the 1.0.0 build afresh; older copies keep the old ID and will not reach the redesigned native host registration
- No signing keys, tokens or certificates are stored in the repository, and CI fails if any are added

### Fixed

- Extension ID derivation left hex digits `a`–`f` unmapped, so the reported ID did not match the signing key
- CI passed the signing key as an environment variable while the build only read a local file, silently producing a different extension ID on every run

### Changed

- The native messaging host is registered with the extension ID the client reports at runtime, instead of a hard-coded one
- The extension public key reaches `manifest.json` through `VELOCE_EXTENSION_PUBKEY` at build time rather than being committed
- Build output is no longer tracked: the extension key, packaged CRX and `dist-extension/`, plus the backend sidecar and `xray.exe`, are all produced by the scripts

### Known limitations

- **Windows only.** macOS and Linux are scaffolded, but the proxy layer is not implemented; those builds return a clear "not supported" error
- The extension requires the desktop client to be installed, because it does not bundle its own Xray runtime
- The installers are not code-signed, so Windows SmartScreen shows a warning on first run
- VPN traffic is carried by third-party servers; Veloce does not operate all of them and cannot guarantee their logging policies

### Distribution

- Windows installers (MSI and NSIS) and the unpacked MV3 extension (`veloce-extension.zip`) are attached to the release, alongside `SHA256SUMS.txt`
- The Linux `.deb` and AppImage builds are published by the same pipeline; they install and launch, but cannot tunnel until the proxy layer is implemented
- The backend sidecar and Xray are not part of this repository. They are built separately and attached to the `sidecar-v1.0.0` release for the packaging pipeline
