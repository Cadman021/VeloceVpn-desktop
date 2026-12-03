# Contributing

Thanks for taking a look at Veloce. Small, focused pull requests are easiest to review.

## Before you start

- Open an issue for anything larger than a typo or a one-line fix, so we can agree on the approach first.
- **Never** commit signing keys, `.crx` files, tokens, real server configurations or traffic captures. CI fails if key material is tracked.
- Report security problems privately — see [SECURITY.md](SECURITY.md).

## Development setup

```bash
npm install
npm run build:ext        # generates a local extension key + dist-extension/
npm run dev:desktop      # Tauri window
npm run dev:ext          # extension dev server
```

The backend sidecar and Xray are **not** in this repository. Without them the UI
loads but every action fails with "Backend is offline". See
[README § Build from source](README.md#build-from-source) to produce
`src-tauri/binaries/backend-<triple>.exe`, `xray.exe`, `geoip.dat`,
`geosite.dat` and `veloce-native-host.exe` from your own copies.

## Guidelines

- Keep the shared UI in `src/` free of platform checks: anything
  platform-specific goes through `src/platform.js`.
- Windows-only code in `src-tauri/src/main.rs` belongs in a `#[cfg(target_os = "windows")]`
  module with a `#[cfg(not(target_os = "windows"))]` fallback that returns a
  clear error instead of panicking.
- New user-facing strings need entries in all five languages in `src/i18n.jsx`.
  Persian is RTL — check layouts in both directions.
- Prefer `Result<_, String>` in Tauri commands so the UI can show a real message.
- Run `npm run build:ext` (CI also runs `node scripts/build-desktop.mjs`, which
  needs that step first) before pushing.

## Commit messages

`type(scope): summary` — e.g. `fix(proxy): restore bypass list on reconnect`,
`feat(i18n): add Turkish`. Types: `feat`, `fix`, `docs`, `refactor`, `build`,
`ci`, `chore`.
