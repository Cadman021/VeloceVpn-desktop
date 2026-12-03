# Veloce VPN — Desktop & Browser Extension

<p align="center">
  <img src="app-icon.png" alt="Veloce VPN" width="128" height="128" />
</p>

<p align="center">
  <b>English</b> · <a href="README.fa.md">فارسی</a>
</p>

A lightweight Windows VPN client built with **Tauri**, **React** and a Python sidecar that drives the [Xray-core](https://github.com/XTLS/Xray-core) — plus a Chrome/Edge extension that reuses the same UI.

It downloads a health-checked server list from the Veloce backend, connects through a local SOCKS proxy on `127.0.0.1:27080` and then routes traffic through it:

| Build | How traffic is routed |
|---|---|
| **Desktop (Windows)** | System-wide: Windows Internet Settings proxy (`HKCU\…\Internet Settings`), so most apps — not just the browser — go through the tunnel |
| **Browser extension** | `chrome.proxy` only: the browser goes through the tunnel, other apps are untouched |

Both share the same React UI, the same backend API and the same Xray configuration format.

> **Status:** Windows only, v1.0.0. macOS and Linux are scaffolded but the proxy layer is not implemented yet (the client returns a clear "not supported" error there).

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
- Live throughput and ping indicators
- Bypass list: domains that should skip the proxy (desktop applies it to the system proxy, the extension to `chrome.proxy`)
- Ad-block configuration variant (`*.adblock.json` on the backend)
- System tray with a connection indicator; closing the window hides to tray so a misclick cannot drop your tunnel
- Optional autostart on Windows login
- Dark/light theme and UI in English, Persian, French, Chinese and Russian, with real RTL layout for Persian
- Single-instance guard and sidecar cleanup: quitting kills the backend process tree (the Uvicorn worker **and** Xray), never leaving port 8000 orphaned
- Backend is reachable only on loopback and every API call carries a per-install bearer token created at startup

---

## Screenshots

<!-- Drop images in docs/screenshots/ and reference them here, e.g.:
<p align="center">
  <img src="docs/screenshots/connected-dark.png" width="260" alt="Connected" />
  <img src="docs/screenshots/locations.png" width="260" alt="Locations" />
  <img src="docs/screenshots/settings-light.png" width="260" alt="Settings" />
</p>
-->

_No screenshots committed yet._

---

## Architecture

```
┌──────────────────────── Veloce VPN (Tauri shell, Rust) ───────────────────────┐
│  React UI (same code as the extension)                                       │
│      │ invoke()                    │ fetch + Bearer token                     │
│      ▼                             ▼                                          │
│  Rust commands                 http://127.0.0.1:8000/api/v1  ─┐                │
│  · system proxy (registry)                                    │                │
│  · tray / autostart / native host registration                │                │
│  · token file reader                                          │                │
│      │ spawn (sidecar)                                        │                │
│      ▼                                                        ▼                │
│  backend.exe (PyInstaller bundle)  ──spawns──▶  xray.exe (SOCKS 27080)         │
└───────────────────────────────────────────────────────────────────────────────┘
```

The extension reaches the same backend through a **native messaging host**
(`veloce-native-host.exe`, registered as `com.veloce.vpn`), which is how a browser
extension is allowed to talk to a local process.

### Repository layout

```
src/                    shared React UI (components, screens, i18n, platform shims)
src/background.js       extension service worker (chrome.proxy + native messaging)
src-tauri/src/main.rs   Rust: registry proxy toggle, tray, autostart, sidecar, native host
src-tauri/tauri.conf.json
scripts/                build helpers (extension, frontend, backend sidecar, native host)
manifest.config.js      MV3 manifest; the public key is injected at build time
.github/workflows/      CI (build + secret guard) and tagged release pipeline
```

### Where things live at runtime

| Path | Purpose |
|---|---|
| `%APPDATA%\Veloce VPN\api_token` | bearer token created by the backend on first start |
| `%APPDATA%\com.veloce.vpn\veloce-native-host-manifest.json` | native messaging manifest written by the app |
| `%APPDATA%\com.veloce.vpn\backend.log` | sidecar stdout/stderr, rotated at 5 MB |

---

## Install

1. Open the [Releases](https://github.com/Cadman021/VeloceVpn-desktop/releases) page.
2. Download `veloce-vpn_1.0.0_x64_en-US.msi` (or the `veloce-vpn_1.0.0_x64-setup.exe` NSIS installer).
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
- The client fetches the server list and Xray configuration from the Veloce backend. As with any HTTPS request, that server sees your IP address and standard request metadata. The backend URL is configurable in `src/api.js`.
- The local backend listens on loopback only and requires a bearer token stored in `%APPDATA%\Veloce VPN\api_token`. The token is created per install and never leaves the machine.
- VPN traffic is carried by third-party servers. Veloce does not operate every server in the list and cannot guarantee an operator's logging policy.
- Server configurations contain connection credentials; they are written to a temporary file next to the sidecar and removed when the tunnel stops.
- Disconnecting always clears the system proxy. If the app crashes while connected, reopen it and disconnect, or clear the proxy manually.
- No signing keys or tokens are committed to this repository, and CI fails if any appear. See [SECURITY.md](SECURITY.md).

---

## Build from source

### Prerequisites

- Node.js 20+ and npm
- [Rust](https://www.rust-lang.org/tools/install) (stable, MSVC toolchain on Windows)
- Tauri v1 Windows prerequisites (Visual Studio Build Tools with the C++ workload, WebView2 runtime)
- Optional, for the backend sidecar: Python 3.11+, PyInstaller, and the backend sources (`main.py`, `config.py`, …). **Those sources are not part of this repository.**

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

### 2. Backend sidecar and Xray

The desktop app launches a sidecar named `backend-<target-triple>.exe`. Either:

```powershell
$env:VELOCE_BACKEND_SRC="C:\path\to\Veloce-Githab"
npm run backend
```

or do it by hand:

```bash
cd /path/to/Veloce-Githab
pip install -r requirements.txt pyinstaller
pyinstaller --onefile --name backend main.py
cp dist/backend.exe <repo>/src-tauri/binaries/backend-x86_64-pc-windows-msvc.exe
cp xray.exe geoip.dat geosite.dat <repo>/src-tauri/binaries/
```

`rustc -vV` prints the exact target triple (the `host:` line).

The native messaging host is built the same way:

```powershell
$env:VELOCE_NATIVE_HOST_SRC="C:\path\to\native-host"
npm run native-host        # → src-tauri/binaries/veloce-native-host.exe
```

### 3. Run in development

```bash
npm run dev:desktop     # Tauri window with hot reload (Vite on 127.0.0.1:1420)
npm run dev:ext         # extension dev server (Vite on 127.0.0.1:5173)
```

### 4. Build installers

```bash
npm run build:desktop   # build:ext → frontend → `tauri build`
                        # → MSI and NSIS in src-tauri/target/release/bundle/
```

`npm run build:desktop` reads `dist-extension/.extension-id` and passes it to the
frontend build through `VITE_EXTENSION_ID`, so native messaging registration
always matches the extension you shipped. If `build:ext` has not run, the app
still builds but native messaging registration is skipped with a warning.

Nothing under `src-tauri/binaries/` is committed except the Xray geodata files:
the sidecar, Xray itself and the native host are supplied by the steps above.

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

The Windows job needs the backend sidecar (see
[Build from source](#build-from-source)). It fetches it in a `prepare` step
(`scripts/prepare-sidecar.mjs`) from a zip archive:

1. Build the sidecar on a Windows machine:

   ```powershell
   node scripts/build-backend.mjs      # → src-tauri/binaries/backend-<triple>.exe + xray.exe
   node scripts/build-native-host.mjs  # → veloce-native-host.exe
   ```

2. Zip **`backend-*.exe`, `xray.exe` and `veloce-native-host.exe`** together and
   upload it as a release asset on a `sidecar-v<version>` tag. That keeps a
   stable, public HTTPS URL and no extra secrets:

   ```powershell
   Compress-Archive -Path backend-x86_64-pc-windows-msvc.exe,xray.exe,veloce-native-host.exe `
                    -DestinationPath veloce-sidecar-1.0.0.zip -Force
   gh release create sidecar-v1.0.0 veloce-sidecar-1.0.0.zip \
     --title "Sidecar v1.0.0" --notes "Backend + Xray binaries for the desktop installer."
   ```

3. Add a repository **variable** `VELOCE_SIDECAR_ARTIFACT` with that URL:

   ```bash
   gh variable set VELOCE_SIDECAR_ARTIFACT -R Cadman021/VeloceVpn-desktop \
     -b https://github.com/Cadman021/VeloceVpn-desktop/releases/download/sidecar-v1.0.0/veloce-sidecar-1.0.0.zip
   ```

A plain bucket or static host works just as well — anything that serves the zip
over HTTPS. For a *private* asset, put a token in `VELOCE_SIDECAR_TOKEN`
(`GITHUB_TOKEN` is the fallback). If `VELOCE_SIDECAR_ARTIFACT` is unset the job
logs a warning and publishes a shell-only installer, so a missing artifact is
never silent.

When you bump the client version, build and publish a matching `sidecar-v<version>`
release and update the variable; the two versions do not have to match, but
keeping them aligned makes support easier.

Locally, the same script works against a folder:

```powershell
$env:VELOCE_SIDECAR_DIR="C:\path\to\binaries"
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

Xray binaries and the Python backend are **not** distributed in this repository;
build them yourself following the steps above.

---

<p align="center">
  Built by <a href="https://github.com/Cadman021">Cadman</a>
</p>
