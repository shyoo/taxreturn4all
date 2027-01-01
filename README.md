<div align="center">
  <img src="app/src-tauri/icons/128x128@2x.png" alt="Tax Return 4 All" width="96" height="96" />
  <h1>Tax Return 4 All</h1>
  <p><strong>Free, open-source federal + state tax return software — verify every penny, keep everything on your machine.</strong></p>

[![Latest release](https://img.shields.io/github/v/release/shyoo/taxreturn4all?style=flat&logo=github)](https://github.com/shyoo/taxreturn4all/releases/latest)
[![CI](https://github.com/shyoo/taxreturn4all/actions/workflows/ci.yml/badge.svg)](https://github.com/shyoo/taxreturn4all/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue?style=flat)](LICENSE)
[![taxreturn4all.com](https://img.shields.io/badge/taxreturn4all.com-0369a1?style=flat&logo=googlechrome&logoColor=white)](https://taxreturn4all.com)

  <p><a href="https://taxreturn4all.com">Website (taxreturn4all.com)</a> · <a href="#motivation">Motivation</a> · <a href="#what-it-does">Features</a> · <a href="#download">Download</a> · <a href="#build-from-source">Build from source</a> · <a href="#documentation">Documentation</a></p>
</div>

**Prepare your US federal and state tax returns for free on your own computer.** Tax Return 4 All calculates Federal Form 1040 (plus 1040-X amendments) and all 50 states, DC, and Puerto Rico right on your computer, showing the exact math and official IRS or state citation on every line. It also exports filled official PDFs for review. No accounts, no paywalls, no upsells, and zero telemetry. Nothing leaves your machine unless you explicitly choose to enable optional AI document import. Learn more at **[taxreturn4all.com](https://taxreturn4all.com)**.

> [!WARNING]
> **Beta software. We do not recommend using this software to file a tax return yet.** Instead, use it only to cross-check your separately prepared return, for now. This software is provided **"AS IS" WITH NO WARRANTY OF ANY KIND**. **USE AT YOUR OWN RISK.** It is not tax or legal advice.

![Guided interview and live return ledger](docs/images/interview.png)

<sub>Illustrative example using synthetic taxpayer data and figures.</sub>

## Motivation

> **All US citizens and residents deserve a free tax return — no matter their income, residency, or filing status.**
>
> Preparing your return shouldn't require subscriptions, cloud accounts, or surprise paywalls for investments, self-employment, rental property, or state forms. That is why I built Tax Return 4 All: a free, open-source tax return app for everyone.

## Why Tax Return 4 All

Most consumer tax tools lock your return in the cloud, hide how they compute your numbers, and nudge you toward paid tiers for basic forms like stock sales or rental income. Tax Return 4 All keeps calculations, saves, and PDF export offline on your computer (with AI import strictly optional and off by default), gives you every supported form for free, and refuses situations it does not support instead of guessing.

## What it does

### Guided interview with live refund tracking

Step through Personal & Family, Income, Deductions & Credits, Other Taxes, and your state return with plain-English prompts and mistake-proofing checks. A live Federal and state ledger updates as you go so you always know where you stand.

### Fast document entry and optional Bring-Your-Own-AI import

Enter W-2, 1098, 1099-INT, 1099-DIV, 1099-B (multi-line individual transactions or category summaries), 1099-R, 1099-NEC, 1099-MISC, 1099-G, 1099-K, 1099-SA, 5498-SA, SSA-1099, and W-2G forms manually — or scan local PDFs and CSVs completely offline. **AI import is completely optional and disabled by default:** if you choose to enable it, information from the tax form you submit will be shared with the AI provider or agent you configure (with local SSN, EIN, and name masking enabled by default), and every extracted draft must be reviewed before it enters your return. You can skip AI entirely and use Tax Return 4 All 100% offline.

![Tax documents view grouped by person](docs/images/documents.png)

### Every line explains itself

Browse every computed Federal and state form side-by-side and click **Why?** on any line to inspect its exact formula, input values, and primary-source IRS or state citation.

![Forms view with live formula and citation breakdown](docs/images/forms.png)

### Official fillable PDFs and encrypted local saves

Export filled, flattened official IRS and state PDFs arranged in mailing order with addresses and attachment checklists (paper filing only; no e-file). All 117 official TY2025 federal and state blank PDFs are bundled in the app and SHA-256 verified so PDF export works 100% offline. Your work saves locally as encrypted `.t4a` files with automatic snapshot history and optional passphrase locking.

![Export official filing package view](docs/images/export.png)

## Tax year coverage

- **2025 (beta complete):** Federal Form 1040 family, Form 1040-X amended returns, and all 52 sub-federal jurisdictions (50 states, DC, and Puerto Rico) with official PDF export.
- **2026 (early preview):** Live Federal and multi-state calculations for planning while final 2026 agency forms and instructions are pending. PDF export unlocks once agencies publish final official forms.

## Download

Download installers from the [Releases page](https://github.com/shyoo/taxreturn4all/releases) alongside `SHA256SUMS.txt`.

- **Windows:** Download **`-setup.exe` (recommended)** — installs per-user under `%LOCALAPPDATA%` with **no UAC admin prompt** and supports 1-click in-app auto-updates verified against `SHA256SUMS.txt`. A machine-wide `.msi` installer and a `-portable.zip` (also auto-updatable without UAC) are published alongside it. Builds are currently unsigned, so SmartScreen may show a warning on first run — choose *More info* -> *Run anyway*, and verify against `SHA256SUMS.txt`.
- **macOS:** `.dmg` installers for Apple Silicon (`aarch64`) and Intel (`x64`) Macs (macOS 11+). Official GitHub Releases are Developer ID signed and Apple-notarized, and writable app bundles support 1-click in-app updates verified against `SHA256SUMS.txt` (verify any unsigned local build against `SHA256SUMS.txt`).
- **Linux:** Download the `_amd64.deb` package for Debian 13+ or Ubuntu 24.04+ on 64-bit Intel or AMD systems. From the download directory, run `sudo apt install ./Tax-Return-4-All_VERSION_amd64.deb` with the version from the downloaded filename. To update, download and install the newer package the same way.

Default save and data folders use `Tax Return 4 All` in your OS Documents and application data directories.

## Build from source

Requires stable Rust (2024 edition) and Node.js 22.12+ (or 24).

```sh
git clone https://github.com/shyoo/taxreturn4all.git
cd taxreturn4all
npm --prefix app install
cargo test --workspace
npm --prefix app run dev
```

To run the desktop app directly, see [`app/README.md`](app/README.md).

## Documentation

| Doc | What it covers |
|---|---|
| [`app/README.md`](app/README.md) | Running and building the desktop app |
| [`docs/RELEASING.md`](docs/RELEASING.md) | Tagging, CI, and desktop release process |
| [`docs/PDF.md`](docs/PDF.md) | Official PDF filling and assembly pipeline |
| [`docs/PLAN.md`](docs/PLAN.md) | Architecture, roadmap, and design decisions |
| [`docs/CLEANROOM.md`](docs/CLEANROOM.md) | Primary-source and clean-room rules |
| [`docs/UI_TESTING.md`](docs/UI_TESTING.md) | Browser E2E and desktop validation |
| [`AGENTS.md`](AGENTS.md) | Guide for contributors and coding agents |
| [`HANDOFF.md`](HANDOFF.md) | Current project status and next steps |

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
