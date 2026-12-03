# Security Policy

## Supported versions

Security fixes land in the latest published release. Builds from `main` are development builds and are not supported releases.

## Reporting a vulnerability

Please **do not** open a public issue for anything that could expose users, server credentials or traffic.

Use GitHub's private vulnerability reporting:

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability**.

Include the app version, Windows version, reproduction steps and a redacted proof of concept. Never attach real Xray configurations, server addresses, UUIDs, keys or traffic captures — replace them with dummy values that keep the same structure.

## Scope

In scope:

- System proxy handling (Windows Internet Settings) and bypass list parsing
- Backend loopback API authentication (the token in `%APPDATA%\Veloce VPN\api_token`)
- Native messaging host registration and message validation
- Handling of downloaded Xray configurations
- Sidecar process lifecycle, log contents and update/install behaviour

Out of scope:

- The logging policy or security of third-party VPN servers
- Network operators blocking or censoring traffic
- Malware or a compromised machine with administrator access
- Denial of service against the public backend

## Secrets in this repository

No signing keys, tokens or certificates are committed. The extension key is generated locally (or supplied through the `VELOCE_EXTENSION_KEY` secret in CI). If you ever find key material in the repository or its history, report it privately instead of opening an issue.
