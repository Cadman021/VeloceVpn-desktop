# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project uses [Semantic Versioning](https://semver.org/).

## [1.1.0] - 2026-12-11

The desktop becomes a **static, signed client**: the Python sidecar is gone
entirely, and the desktop now runs the same trust model as the Android client
(static config files + Ed25519 verification + hardened configs). This release
also ships a complete UI redesign in dark and light, and the home screen now
shows the selected server's real protocol (VLESS, VMess, …) instead of a
placeholder label.

### Added

- **Ed25519 signature verification for every Xray config** (desktop and extension). Signatures are verified on the exact downloaded bytes before parsing, with sha256 and a pinned public key selected by `key_id` (`v1`). A compromised GitHub Pages/Cloudflare account or mirror can no longer inject a different config into the desktop.
- **Config hardening with an allowlist.** Downloaded configs are rebuilt from scratch, mirroring the Android `XrayConfigBuilder`: a single loopback SOCKS inbound on a port the client picked itself (the port inside the config is never trusted), exactly one proxy outbound (vless/vmess/trojan/shadowsocks, always first), validated block rules only, and log/dns/api/stats/env/reverse dropped. Malicious rules (regexp, catch-all `0.0.0.0/0`, unknown scope matchers) are rejected.
- **Static multi-origin fetch** in Rust: fixed origin order (main domain + GitHub Pages), 4 s connect / 8 s per-origin timeout, hard byte caps (candidates 5 MB, config 2 MB, signature 4 KB), and the last healthy origin preferred for 10 minutes.
- **Offline cache**: the last verified server list is kept and served — clearly marked stale — when no origin is reachable.
- **Real download speed through the tunnel**, measured with a built-in minimal SOCKS5 client (DNS also resolved inside the tunnel); when a probe fails the meter shows "—" instead of a fake 0 B/s. **Upload is measured too** (POST to Cloudflare `__up`, httpbin fallback) using a short sampling window and server-ack timing, so the number never mixes in connection setup or idle tails.
- **Update checker** in Settings: fetches the newest *stable* release from the GitHub Releases API (`releases/latest`, drafts/pre-releases excluded), compares it with the running version in Rust, and offers a one-click open of the release page when a newer version exists. The **Powered by Cadman** footer is now a link to the author's GitHub profile.
- Orphan-proxy repair: if a previous crash (or `kill -9`) left the Windows system proxy enabled but pointing at a dead port, the next launch clears it and shows a one-time warning.
- Unit tests and a release gate: `npm test` (vitest), `npm run lint` (eslint), and `cargo test` run in CI; the i18n dictionaries are checked for key parity across all five languages.
- The extension's native host is now **built from this repository's source** (`src-tauri/src/bin/veloce-native-host.rs`) and shares the same Rust core as the desktop app.
- **The selected server's real protocol is shown on the home screen** (e.g. `VLESS · 00:14`) instead of a hardcoded label. The Rust locations mapping exposes only the config URI scheme as `protocol` (vless/vmess/trojan/ss — no credential material ever reaches the UI), the extension's native host provides it through the same core, and the choice persists across restarts. Servers whose scheme is unknown fall back to the previous placeholder label.
- **Documentation in five languages.** French, Chinese and Russian READMEs join the English and Persian ones, and every README now carries screenshots of the redesigned UI.

### Removed

- **The Python backend sidecar, the loopback HTTP API on port 8000, and the per-install bearer token.** The desktop fetches the backend's static files directly and runs Xray itself; the extension's native host does the same over native messaging. Installers get noticeably smaller and startup no longer waits on a PyInstaller cold boot.
- The dead `select_app_file` command and its file-dialog allowlist entry.

### Changed

- The local SOCKS port is chosen at connect time (default 27080, with automatic fallback to a free port); the UI enables the system proxy with the port Rust actually reports.
- A strict CSP is now enforced in the desktop window (previously `null`).
- Error states are actionable: config-not-found navigates back to the location list, signature failures state that a config was rejected for safety, and network failures distinguish the fetch origin.
- CI/CD: the `prepare` step now fetches only the Xray runtime (`VELOCE_XRAY_ARTIFACT`; the old `VELOCE_SIDECAR_ARTIFACT` variable still works), and the native host is built from source during `build:desktop`.
- **Full UI/UX redesign (Veloce Carbon).** New design-token palettes for dark (carbon graphite `#121315`, coral `#FF516A`, mint `#64DCA0`) and light, with Outfit/Geist/Geist Mono bundled locally so no web fonts are requested under CSP. The home screen is rebuilt around a status headline ("Your traffic is exposed" / "Tunnel encrypted"), a pill power button, Down/Up speed cards, and AdBlock/Bypass mini-cards with a live rule count; Locations gets segmented tabs, an icon search field, an optimal-server card, per-country lowest-ping hints and an Active badge; Settings is grouped into Protection & Startup / Appearance & Language / About with icon theme pills; Bypass gets a Split Tunneling card and an empty-state panel. The window keeps its width and grows taller (620 → 720 px). Existing themes, language, favorites, recents and bypass domains are preserved across the upgrade; the only removed Settings row is the dead Terms of Service link, which pointed nowhere.

### Security

- Unsigned configs, unknown `key_id`s, hash mismatches and re-serialized JSON are all rejected (negative-tested); a config whose `.sig` is missing fails closed.
- The hardened config exposes no listeners beyond `127.0.0.1`, and the temp config file with connection credentials is removed on every stop path (drop, error, quit).
- The temporary config file is written atomically (`.tmp` + rename) in the user profile.

### Fixed

- **SOCKS port could diverge from the hardened config.** `xray::start` chose the port a second time instead of using the `inbounds[0].port` already baked into the config the caller built, so the UI (and the Windows system proxy) could be pointed at a port nothing was listening on. The port is now read from the config (`xray::config_socks_port`), with regression tests. Verified end-to-end against the live backend: real config → verify → harden → xray launch → SOCKS reachable on the reported port → real download through the tunnel.
- **Chrome extension was never wired to the desktop.** `vite.config.desktop.js` injected `import.meta.env.VELOCE_EXTENSION_ID` while `platform.js` read `import.meta.env.VITE_EXTENSION_ID`, so the value always inlined as `""`, `getExtensionId()` returned `null`, and native-host registration was silently skipped. Both sides now use `VITE_EXTENSION_ID`.
- **The active location was never highlighted** in the location list: the UI read `vpn.selectedMeta.id`, but `selectedMeta` only carried `{country, city, countryCode}` (and was restored the same way). `id` is now part of every assignment, including the restored-from-storage path.
- **Raw i18n keys leaked into the UI.** `t()` returns the key itself when a string is missing, so `t("active") || "فعال"` rendered the literal `active`. Added `active`, `timeout`, `testPing`, `pingUpdated`, `favorite`, `noFavorites`, `noRecents`, and `locationsCount` to all five dictionaries and used `locationsCount` instead of the hardcoded `Location(s)`.
- **Country flags were blocked by the CSP.** `img-src` did not allow `https://flagcdn.com`, so every flag fell back to the placeholder. Added the origin to `img-src`.
- **`SettingsScreen` called `get_autostart_state` in the extension**, where no Tauri command exists; it is now guarded by `isTauri()`.
- **Country flags flipped to the two-letter code badge after a few seconds** (e.g. the active country showed "AT" instead of Austria's flag). The old 4-second give-up timer permanently replaced a still-loading flag — easily exceeded when flagcdn answered slowly or many flags queued up — and `loading="lazy"` started that timer before below-fold flags had even begun loading. Flags now verify `complete`/`naturalWidth` at timeout (covering cache-load races), retry once with a cache-busting URL before falling back, allow 6 s per attempt, and load eagerly; a successfully loaded flag is never replaced.

### Known limitations

- **Still a system proxy, not a VPN:** UDP and DNS outside applications that honour the Windows proxy setting do not go through the tunnel; a real TUN mode is planned for 2.0.0.
- The extension requires the desktop client to be installed (or at least its bundled Xray runtime).
- The installers are not code-signed, so Windows SmartScreen shows a warning on first run.
- Only the per-config files are signed in this release; the candidates list itself is unsigned until contract v2 (planned).
- Ad-block availability is decided per server at connect time (missing variant → automatic downgrade).

### Distribution

- Windows installers (MSI and NSIS) and the unpacked MV3 extension (`veloce-extension.zip`) are attached to the release, alongside `SHA256SUMS.txt` — as in 1.0.0.
- The Xray runtime artifact (`VELOCE_XRAY_ARTIFACT`) now only needs `xray.exe`; the native host is built from source inside the release pipeline.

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
