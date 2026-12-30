# Security Policy

Tax Return 4 All handles sensitive personal financial information locally on your computer. We take security and privacy seriously.

## Security Architecture

- **100% local execution:** No account creation, no cloud storage, and no telemetry.
- **Encrypted saves:** Return files (`.t4a`) and local auto-save snapshots are encrypted at rest with AES-256-GCM (`T4A_ENC_02`).
- **Optional AI intake (BYOA):** Disabled by default. When enabled, SSNs/EINs and personal identifiers are pseudonymized locally before sending requests to the provider you configure.
- **Bundled & verified official PDFs:** All `117` official TY2025 federal and state blank PDFs are bundled offline in the app and verified against pinned SHA-256 digests (any non-bundled blank fetched over HTTPS is likewise verified against its pinned SHA-256 before caching).

## Reporting a Vulnerability

**Please do not open a public GitHub issue for security vulnerabilities.**

Instead, report vulnerabilities privately through GitHub Security Advisories:

- https://github.com/shyoo/taxreturn4all/security/advisories/new

Include:
1. A clear description of the issue and its potential impact.
2. Minimal reproduction steps using **synthetic data only**.
3. The app version, commit SHA, and operating system.

**Never attach real tax returns, SSNs/ITINs, EINs, API keys, or personal financial documents to any security report.**

## Supported Versions

During the public beta, security fixes are applied to the latest `main` commit and the newest `v0.1.x` release or release candidate.
