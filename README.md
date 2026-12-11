# Veloce VPN — Desktop & Browser Extension

<p align="center">
  <img src="app-icon.png" alt="Veloce VPN" width="128" height="128" />
</p>

<p align="center">
  <b>English</b> · <a href="README.fa.md">فارسی</a> · <a href="README.fr.md">Français</a> · <a href="README.zh.md">中文</a> · <a href="README.ru.md">Русский</a>
</p>

A lightweight Windows VPN client built with **Tauri** and **React** that drives the [Xray-core](https://github.com/XTLS/Xray-core) directly from Rust — plus a Chrome/Edge extension that reuses the same UI.

It downloads a health-checked server list from the Veloce backend, verifies every Xray configuration with its **Ed25519 signature** before use, connects through a local SOCKS proxy on `127.0.0.1` and then routes traffic through it:

| Build | How traffic is routed |
|---|---|
| **Desktop (Windows)** | System-wide: Windows Internet Settings proxy (`HKCU\…\Internet Settings`), so most apps — not just the browser — go through the tunnel |
| **Browser extension** | `chrome.proxy` only: the browser goes through the tunnel, other apps are untouched |

Both share the same React UI, the same signed static config files and the same Xray configuration format.

> **Status:** Windows only, v1.1.0. macOS and Linux are scaffolded but the proxy layer is not implemented yet (the client returns a clear "not supported" error there).

---

## Contents

- [Features](#features)
- [Screenshots](#screenshots)
- [Architecture](#architecture)
- [Install](#install)
- [First run](#first-run)
- [Privacy and security](#privacy-and-security)
- [Build from source](#build-from-source)
- [Platform support](#platform-support)
- [Release process](#release-process)
- [Related projects](#related-projects)
- [License](#license)

---

## Features

- One-click connect/disconnect with a location picker grouped by country and city
- Latency test for a single server or the whole list, plus an "optimal server" shortcut
- Live throughput and ping indicators (throughput measured through the tunnel itself)
- Bypass list: domains that should skip the proxy (desktop applies it to the system proxy, the extension to `chrome.proxy`)
- Ad-block configuration variant (`*.adblock.json` on the backend), with automatic downgrade when a server has no ad-block variant
- System tray with a connection indicator; closing the window hides to tray so a misclick cannot drop your tunnel
- Optional autostart on Windows login
- Dark/light theme and UI in English, Persian, French, Chinese and Russian, with real RTL layout for Persian
- **No Python, no local HTTP API, no port 8000**: the client fetches static config files directly and runs Xray itself
- **Ed25519 signature verification**: every downloaded config is verified on raw bytes (sha256 + pinned key) before parsing; unsigned or tampered configs are rejected
- Offline cache: the last verified server list still loads without internet, clearly marked as stale
- Single-instance guard and clean shutdown: quitting kills Xray, never leaving an orphan proxy or dead port behind

---

## Screenshots

<p align="center">
  <img src="docs/screenshots/home-dark.png" width="240" alt="Home (dark)" />
  <img src="docs/screenshots/settings-dark.png" width="240" alt="Settings (dark)" />
  <img src="docs/screenshots/bypass-dark.png" width="240" alt="Bypass list (dark)" />
  <img src="docs/screenshots/home-light.png" width="240" alt="Home (light)" />
  <img src="docs/screenshots/settings-light.png" width="240" alt="Settings (light)" />
</p>

---

## Architecture

```
┌──────────────────────── Veloce VPN (Tauri shell, Rust) ───────────────────────┐
│  React UI (same code as the extension)                                       │
│      │ invoke()                                                              │
│      ▼                                                                       │
│  Rust commands                                                               │
│  · static fetch (multi-origin, timeouts, byte caps)                          │
│  · Ed25519 signature verify (raw bytes, pinned key)                          │
│  · config hardening (allowlist rebuild, own SOCKS port)                      │
│  · xray lifecycle (spawn, wait, tree-kill, temp cleanup)                     │
│  · system proxy (registry) / tray / autostart / native host registration     │
│      │ spawn                                                                 │
│      ▼                                                                       │
│  xray.exe (bundled resource, SOCKS on the port Rust picked)                  │
└───────────────────────────────────────────────────────────────────────────────┘
```

The extension does the same jobs through a **native messaging host**
(`veloce-native-host.exe`, registered as `com.veloce.vpn`), built from the same
Rust core. There is no loopback HTTP between the app parts: the desktop uses
Tauri commands, the extension uses native messaging.

### Repository layout

```
src/                    shared React UI (components, screens, i18n, platform shims)
src/background.js       extension service worker (chrome.proxy + native messaging)
src-tauri/src/lib.rs    shared Rust core: net, signing, xray_config, xray, locations, speed
src-tauri/src/main.rs   desktop app: Tauri commands, registry proxy, tray, autostart
src-tauri/src/bin/veloce-native-host.rs   extension native host (same core)
src-tauri/tauri.conf.json
scripts/                build helpers (extension, frontend, xray runtime, native host)
manifest.config.js      MV3 manifest; the public key is injected at build time
.github/workflows/      CI (build, tests, secret guard) and tagged release pipeline
```

### Where things live at runtime

| Path | Purpose |
|---|---|
| `%APPDATA%\com.veloce.vpn\veloce-native-host-manifest.json` | native messaging manifest written by the app |
| `%APPDATA%\com.veloce.vpn\candidates-cache.json` | last verified server list, for offline fallback |
| `%APPDATA%\com.veloce.vpn\xray-current.json` | hardened config for the running tunnel; deleted on stop |

---

## Install

1. Open the [Releases](https://github.com/Cadman021/VeloceVpn-desktop/releases) page.
2. Download `veloce-vpn_<version>_x64_en-US.msi` (or the `veloce-vpn_<version>_x64-setup.exe` NSIS installer) for the latest release.
3. Compare the SHA-256 with `SHA256SUMS.txt` from the same release.
4. Run the installer and launch **Veloce VPN**. The app has no code signing certificate, so Windows SmartScreen may warn — "More info → Run anyway".

**Requirements:** Windows 10/11 x64 with WebView2 (preinstalled on current builds). No admin rights are needed: the proxy is a per-user registry value.

### Browser extension

1. Download `veloce-extension.zip` from the same release and unzip it.
2. Open `chrome://extensions`, enable **Developer mode**, choose **Load unpacked** and select the unzipped folder.
3. Launch the desktop app once: on startup it registers the native messaging host for the extension ID that was compiled into it. That ID is listed in the release notes and printed during the build.

The extension needs the desktop app installed — it does not ship its own Xray runtime.

---

## First run

1. The power button connects to the last used location, or use the location card / lightning icon to pick and test servers.
2. While connected the tray icon switches to the "connected" state and the window shows live throughput.
3. **Settings → Language / Theme** switches the UI language and palette.
4. **Bypass list** adds domains that must never go through the tunnel (e.g. banking sites).
5. Closing the window keeps the app in the tray; **Quit** from the tray menu disconnects and exits cleanly.

---

## Privacy and security

- No analytics, advertising or crash-reporting SDKs are included.
- The client fetches the server list and Xray configurations from the Veloce backend over HTTPS. That server sees your IP address and standard request metadata. The origins are listed in `src-tauri/src/net.rs`.
- **Every Xray configuration is signed** (Ed25519, detached `.sig`). The client verifies the signature on the exact downloaded bytes before parsing, selects the pinned public key by `key_id`, and rejects any config that fails — a compromised mirror cannot hand you a different config. Like Android, only the config files are signed in this release; manifest signing arrives with contract v2.
- Downloaded configs are treated as untrusted input: the client rebuilds the config from an allowlist (local loopback inbound only, one known-protocol proxy outbound, validated block rules) and never trusts the port inside the config.
- VPN traffic is carried by third-party servers. Veloce does not operate every server in the list and cannot guarantee an operator's logging policy.
- Server configurations contain connection credentials; they are written to a temporary file in the user profile and removed when the tunnel stops.
- Disconnecting always clears the system proxy. If the app crashes while connected, the next launch detects the orphaned proxy pointing at a dead port and clears it automatically.
- A strict CSP is enforced in the desktop window (`csp` in `tauri.conf.json`).
- No signing keys or tokens are committed to this repository, and CI fails if any appear. See [SECURITY.md](SECURITY.md).

---

## Build from source

### Prerequisites

- Node.js 20+ and npm
- [Rust](https://www.rust-lang.org/tools/install) (stable, MSVC toolchain on Windows)
- Tauri v1 Windows prerequisites (Visual Studio Build Tools with the C++ workload, WebView2 runtime)

### 1. Extension

```bash
npm install
npm run build:ext          # → dist-extension/
npm run check:extension-id # prints the ID derived from the signing key
```

`build:ext` derives the extension ID from the signing key, pins it in
`dist-extension/manifest.json` (`key`) and records it in
`dist-extension/.extension-id`. On first run a fresh key is generated and
git-ignored. To reuse a specific key (for example the one your users already
installed), drop it at `veloce-extension-key.pem` in the repository root.

### 2. Xray runtime

The desktop app and the native host run `xray.exe` as a bundled resource. It is
not committed; place it in `src-tauri/binaries/` yourself (download from
[Xray-core releases](https://github.com/XTLS/Xray-core/releases)):

```bash
cp xray.exe <repo>/src-tauri/binaries/
# geoip.dat and geosite.dat are committed; replace them if you want newer maps
```

The native messaging host is built from this repository's source:

```bash
npm run native-host        # → src-tauri/binaries/veloce-native-host.exe
```

### 3. Run in development

```bash
npm run dev:desktop     # Tauri window with hot reload (Vite on 127.0.0.1:1420)
npm run dev:ext         # extension dev server (Vite on 127.0.0.1:5173)
```

### 4. Build installers

```bash
npm run build:desktop   # build:ext → frontend → native host → `tauri build`
                        # → MSI and NSIS in src-tauri/target/release/bundle/
```

`npm run build:desktop` reads `dist-extension/.extension-id` and passes it to the
frontend build through `VITE_EXTENSION_ID`, so native messaging registration
always matches the extension you shipped. If `build:ext` has not run, the app
still builds but native messaging registration is skipped with a warning.

Nothing under `src-tauri/binaries/` is committed except the Xray geodata files:
Xray itself is supplied by the step above and the native host is built from this
repository's source.

---

## Platform support

| | Windows | macOS | Linux |
|---|---|---|---|
| Desktop app | ✅ system proxy via registry | 🚧 needs `networksetup` | 🚧 needs `gsettings`/`nmcli` |
| Extension | ✅ Chrome / Edge | ✅ Chrome / Edge | ✅ Chrome / Edge |

The proxy layer lives in the `win_proxy` module in `src-tauri/src/main.rs`; adding
a platform means implementing `enable`/`disable`/`is_active` for it and removing
the `not(target_os = "windows")` stubs.

---

## Release process

1. Bump `version` in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, then update [CHANGELOG.md](CHANGELOG.md).
2. Commit, then tag: `git tag -a v1.0.0 -m "v1.0.0"`.
3. Push the tag: `git push origin v1.0.0`.

[`.github/workflows/release.yml`](.github/workflows/release.yml) then builds and
attaches to the GitHub release:

| Asset | Contents |
|---|---|
| `veloce-vpn_<version>_x64_en-US.msi` | Windows MSI installer (WiX) |
| `veloce-vpn_<version>_x64-setup.exe` | Windows NSIS installer |
| `veloce-extension.zip` | Unpacked MV3 extension |
| `SHA256SUMS.txt` | Hashes of every asset above |

The Linux job still builds `.deb` and AppImage artifacts, but they are **not**
attached to the release: the proxy layer is Windows-only, so those packages
would install and launch yet never tunnel. The job is `continue-on-error` and
does not block a release.

The Windows job needs the Xray runtime (see
[Build from source](#build-from-source)). It fetches it in a `prepare` step
(`scripts/prepare-sidecar.mjs`) from a zip archive:

1. Zip **`xray.exe`** (optionally with fresh `geoip.dat`/`geosite.dat`) and
   upload it as a release asset on an `xray-v<version>` tag. That keeps a
   stable, public HTTPS URL and no extra secrets:

   ```powershell
   Compress-Archive -Path xray.exe -DestinationPath veloce-xray-1.1.0.zip -Force
   gh release create xray-v1.1.0 veloce-xray-1.1.0.zip \
     --title "Xray runtime v1.1.0" --notes "Xray binary for the desktop installer."
   ```

2. Add a repository **variable** `VELOCE_XRAY_ARTIFACT` with that URL:

   ```bash
   gh variable set VELOCE_XRAY_ARTIFACT -R Cadman021/VeloceVpn-desktop \
     -b https://github.com/Cadman021/VeloceVpn-desktop/releases/download/xray-v1.1.0/veloce-xray-1.1.0.zip
   ```

A plain bucket or static host works just as well — anything that serves the zip
over HTTPS. For a *private* asset, put a token in `VELOCE_SIDECAR_TOKEN`
(`GITHUB_TOKEN` is the fallback). The older `VELOCE_SIDECAR_ARTIFACT` variable
name is still honoured. If `VELOCE_XRAY_ARTIFACT` is unset the job logs a
warning and publishes a shell-only installer, so a missing artifact is never
silent.

Locally, the same script works against a folder:

```powershell
$env:VELOCE_XRAY_DIR="C:\path\to\binaries"
node scripts/prepare-sidecar.mjs
```

### Extension ID across releases

`VELOCE_EXTENSION_KEY` (repository **secret**) holds the PEM private key that
fixes the extension ID. With it set, every release ships the same ID and users
keep their installed extension. Without it, each run generates a throwaway key,
the ID changes, and the summary prints a warning.

To generate and install a fresh key:

```bash
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out veloce-extension-key.pem
npm run check:extension-id                          # e.g. ebgi…pnb
gh secret set VELOCE_EXTENSION_KEY -R Cadman021/VeloceVpn-desktop < veloce-extension-key.pem
```

The ID printed by that command is the one to publish in the release notes.

---

## Related projects

- [Veloce VPN for Android](https://github.com/Cadman021/VeloceVpn-android) — Flutter client with TUN mode and split tunneling
- Veloce backend — a scheduled pipeline that scrapes, health-checks and publishes signed Xray configurations as static files on GitHub Pages / Cloudflare Pages

---

## License

Released under the **GNU Affero General Public License v3.0**
([LICENSE](LICENSE)) — the same license as the Android client.

Veloce bundles or launches the following third-party components:

| Component | License |
|---|---|
| [Xray-core](https://github.com/XTLS/Xray-core) | MPL-2.0 |
| [Tauri](https://github.com/tauri-apps/tauri) | Apache-2.0 / MIT |
| [React](https://github.com/facebook/react) | MIT |

Xray binaries are **not** distributed in this repository; supply them yourself
following the steps above.

---

<p align="center">
  Built by <a href="https://github.com/Cadman021">Cadman</a>
</p>
