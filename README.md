<div align="center">
  <img src="app/src-tauri/icons/128x128@2x.png" alt="Tax Return 4 All" width="96" height="96" />
  <h1>Tax Return 4 All</h1>
  <p><strong>Free, local-first US tax preparation — transparent to the penny, never leaving your machine.</strong></p>

[![Latest release](https://img.shields.io/github/v/release/shyoo/taxreturn4all?style=flat&logo=github)](https://github.com/shyoo/taxreturn4all/releases/latest)
[![CI](https://github.com/shyoo/taxreturn4all/actions/workflows/ci.yml/badge.svg)](https://github.com/shyoo/taxreturn4all/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue?style=flat)](LICENSE)

  <p><a href="#what-it-does">Features</a> · <a href="#download">Download</a> · <a href="#build-from-source">Build from source</a> · <a href="#documentation">Documentation</a></p>
</div>

Prepare your Federal Form 1040 (and 1040-X amended returns) alongside all 50 states, DC, and Puerto Rico on your own computer. Every calculation comes directly from official IRS and state instructions, every line shows its exact math, and your finished return exports as official fillable PDFs ready to print and mail. No cloud accounts, no upsells, and zero telemetry.

> **Beta software — use at your own risk, no warranty.** Tax Return 4 All is currently in beta. Its calculations have been verified against the author's scenarios and automated test suites, but it is not guaranteed to handle every tax corner case yet. Use it primarily for independent verification and please report issues so accuracy keeps improving over time. This software is provided **"AS IS" WITH NO WARRANTY OF ANY KIND** — **USE AT YOUR OWN RISK**. It is not tax or legal advice; review every line of your return before filing.

![Guided interview and live return ledger](docs/images/interview.png)

<sub>Illustrative example using synthetic taxpayer data and figures.</sub>

## Why Tax Return 4 All

Most consumer tax tools lock your return in the cloud, hide how your numbers were computed, and nudge you toward paid tiers for basic forms like stock sales or rental income. Tax Return 4 All keeps everything offline on your computer, gives you every supported form for free, and refuses situations it does not support instead of guessing.

## What it does

### Guided interview with live refund tracking

Step through Personal & Family, Income, Deductions & Credits, Other Taxes, and your state return with plain-English prompts and mistake-proofing checks. A live Federal and state ledger updates as you go so you always know where you stand.

### Fast document entry and Bring-Your-Own-AI import

Enter W-2, 1098, 1099-INT, 1099-DIV, 1099-B (multi-line individual transactions or category summaries), 1099-R, 1099-NEC, 1099-MISC, 1099-G, 1099-K, 1099-SA, 5498-SA, SSA-1099, and W-2G forms manually — or scan local PDFs and CSVs. Optional Bring-Your-Own-AI extraction turns brokerage and tax PDFs into reviewed drafts with local PII masking before anything leaves your machine.

![Tax documents view grouped by person](docs/images/documents.png)

### Every line explains itself

Browse every computed Federal and state form side-by-side and click **Why?** on any line to inspect its exact formula, input values, and primary-source IRS or state citation.

![Forms view with live formula and citation breakdown](docs/images/forms.png)

### Official fillable PDFs and encrypted local saves

Export filled, flattened official IRS and state PDFs arranged in mailing order with addresses and attachment checklists (paper filing only; no e-file). Your work saves locally as encrypted `.t4a` files with automatic snapshot history and optional passphrase locking.

![Export official filing package view](docs/images/export.png)

## Tax year coverage

- **2025 (beta complete):** Federal Form 1040 family, Form 1040-X amended returns, and all 52 sub-federal jurisdictions (50 states, DC, and Puerto Rico) with official PDF export.
- **2026 (early preview):** Live Federal and multi-state calculations for planning while final 2026 agency forms and instructions are pending. PDF export unlocks once final official forms are published.

## Download

Installers are published on the [Releases page](https://github.com/shyoo/taxreturn4all/releases) alongside `SHA256SUMS.txt`.

- **Windows:** `.msi` or `-setup.exe` installer (x64). Builds are currently unsigned, so SmartScreen may show a warning on first run — choose *More info* -> *Run anyway*, and verify against `SHA256SUMS.txt`.
- **macOS:** `.dmg` installers for Apple Silicon and Intel Macs (macOS 11+). Early unsigned builds can be verified against `SHA256SUMS.txt`.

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
| [`docs/RELEASING.md`](docs/RELEASING.md) | Tagging, CI, and Windows/macOS release process |
| [`docs/PDF.md`](docs/PDF.md) | Official PDF filling and assembly pipeline |
| [`docs/PLAN.md`](docs/PLAN.md) | Architecture, roadmap, and design decisions |
| [`docs/CLEANROOM.md`](docs/CLEANROOM.md) | Primary-source and clean-room rules |
| [`docs/UI_TESTING.md`](docs/UI_TESTING.md) | Browser E2E and desktop validation |
| [`AGENTS.md`](AGENTS.md) | Guide for contributors and coding agents |
| [`HANDOFF.md`](HANDOFF.md) | Current project status and next steps |

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
