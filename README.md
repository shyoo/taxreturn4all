<div align="center">
  <img src="app/src-tauri/icons/128x128@2x.png" alt="Tax Return 4 All" width="96" height="96" />
  <h1>Tax Return 4 All</h1>
  <p><strong>Free, open-source independent US federal + state tax return verifier &amp; planner — check every line, inspect every formula and citation, keep everything on your machine.</strong></p>

[![Latest release](https://img.shields.io/github/v/release/shyoo/taxreturn4all?style=flat&logo=github)](https://github.com/shyoo/taxreturn4all/releases/latest)
[![CI](https://github.com/shyoo/taxreturn4all/actions/workflows/ci.yml/badge.svg)](https://github.com/shyoo/taxreturn4all/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue?style=flat)](LICENSE)
[![taxreturn4all.com](https://img.shields.io/badge/taxreturn4all.com-0369a1?style=flat&logo=googlechrome&logoColor=white)](https://taxreturn4all.com)

  <p><a href="https://taxreturn4all.com">Website (taxreturn4all.com)</a> · <a href="#motivation">Motivation</a> · <a href="#why-not-for-filing">Why not for filing?</a> · <a href="#why-no-e-file">Why no e-file</a> · <a href="#what-it-does">Features</a> · <a href="#tax-year-coverage">Coverage</a> · <a href="#maintenance-and-support">Support</a> · <a href="#download">Download</a> · <a href="#documentation">Documentation</a></p>
</div>

**Independently verify and plan your US federal and state tax returns on your own computer.** Tax Return 4 All computes Federal Form 1040 (plus 1040-X amendments) and state returns locally, shows the exact formula and primary IRS or state citation on every line, supports year-over-year comparison, and generates filled official PDFs for side-by-side review and record-keeping. No accounts, no paywalls, no upsells, and zero telemetry. Nothing leaves your machine unless you explicitly choose to enable optional AI document import. Learn more at **[taxreturn4all.com](https://taxreturn4all.com)**.

> [!WARNING]
> **Independent verification &amp; planning tool — not recommended for filing.** Use Tax Return 4 All to cross-check a separately prepared return, explore what-if scenarios, and inspect line-by-line formulas — see [Why not for filing?](#why-not-for-filing) and [Why e-file is not supported](#why-no-e-file). This software is provided **"AS IS" WITH NO WARRANTY OF ANY KIND**. **USE AT YOUR OWN RISK.** It is not tax or legal advice.

![Guided interview and live return ledger](docs/images/interview.png)

<sub>Illustrative example using synthetic taxpayer data and figures.</sub>

## Motivation

> **Everyone deserves a free, transparent way to verify and understand their tax return — no matter their income, residency, or filing status.**
>
> Commercial tax software treats calculations like a black box, locks your data in the cloud, and pushes complex forms behind paid tiers. That is why I built Tax Return 4 All: an open-source, local-first verifier and planner that lets you inspect the exact rule and primary-source citation behind every number on your return.

## Why Tax Return 4 All

Commercial e-file tools are built to transmit returns quickly, not to show you how every dollar was computed or let you test scenarios privately offline. Tax Return 4 All complements your filing service or tax professional:

- **100% local and private:** Calculations, encrypted saves, and PDF export run offline on your machine (optional AI import is disabled by default).
- **Glass-box math:** Every computed line exposes its formula, inputs, and official IRS or state primary-source citation.
- **No paywalls on complex schedules:** Stocks, self-employment, rentals, HSA, K-1, foreign tax credit, AMT, and multi-state nonconformity are all included for free.
- **Fail-closed honesty:** Instead of silently guessing on unsupported rules, the engine emits explicit `Unsupported` boundaries telling you what to verify separately.

## Why not for filing?

Even though Tax Return 4 All computes full federal and state forms and exports filled official PDFs, **we do not recommend using it to file a tax return**:

- **Not audited or reviewed by a CPA or Enrolled Agent:** Rules are built from primary IRS/state sources and checked with extensive automated tests and formal proofs, but independent human tax-practitioner review is not complete — rule-interpretation bugs remain possible.
- **Long-tail edge cases may be unsupported:** Complex or uncommon tax situations may fall outside implemented scope or require professional judgment.
- **No e-file (paper forms only):** There is no electronic filing and no IRS/state acceptance receipt.
- **Best-effort open-source maintenance &amp; no warranty:** There is no tax-season SLA or guarantee of filing-deadline fixes. Provided **"AS IS"**; not tax or legal advice.

**Recommended workflow:** File electronically with your chosen filing service or a qualified tax professional, and use Tax Return 4 All locally to cross-check every line, understand federal/state differences, and plan ahead.

## Why no e-file

**e-File is not supported, and there are no plans to support it in the future.**

Transmitting returns electronically through the IRS Modernized e-File (MeF) system requires becoming an authorized ERO/Transmitter, passing suitability checks and fingerprinting, maintaining EFIN/ETIN credentials, completing annual live Assurance Testing System (ATS) certification, and operating hosted transmission servers. That infrastructure and compliance burden conflicts with keeping Tax Return 4 All a free, zero-account, local-only desktop application.

## What it does

### Guided interview, live ledger &amp; what-if planning

Step through Personal &amp; Family, Income, Deductions &amp; Credits, Other Taxes, and your state return with plain-English prompts and mistake-proofing checks. A live Federal and state ledger updates instantly as you adjust figures, alongside Year-over-Year return comparison and Form 1040-X diff computation.

### Fast document entry and optional Bring-Your-Own-AI import

Enter W-2, 1098, 1099-INT, 1099-DIV, 1099-B (multi-line individual transactions or category summaries), 1099-R, 1099-NEC, 1099-MISC, 1099-G, 1099-K, 1099-SA, 5498-SA, SSA-1099, and W-2G forms manually — or scan local PDFs and CSVs completely offline. **AI import is completely optional and disabled by default:** if you choose to enable it, information from the tax form you submit will be shared with the AI provider or agent you configure (with local SSN, EIN, and name masking enabled by default), and every extracted draft must be reviewed before it enters your return. You can skip AI entirely and use Tax Return 4 All 100% offline.

![Tax documents view grouped by person](docs/images/documents.png)

### Every line explains itself

Browse every computed Federal and state form side-by-side and click **Why?** on any line to inspect its exact formula, input values, and primary-source IRS or state citation. Unsupported scenarios fail closed with explicit diagnostics instead of silent estimates.

![Forms view with live formula and citation breakdown](docs/images/forms.png)

### Filled official PDFs (for verification &amp; reference) and encrypted local saves

Export filled, flattened official IRS and state PDFs arranged in attachment order for side-by-side review and record-keeping (an optional reference mailing checklist is collapsed by default; we do not recommend filing with these PDFs). All 117 official TY2025 federal and state blank PDFs are bundled in the app and SHA-256 verified so PDF export works 100% offline. Your work saves locally as encrypted `.t4a` files with automatic snapshot history and optional passphrase locking.

![Export filled official tax forms view](docs/images/export.png)

## Tax year coverage

Jurisdictions are organized into two maintenance tiers:

- **Tier 1 (primary focus):** Federal Form 1040 family (`21` forms + Form 1040-X amendments), California (Form 540/540NR, Schedule CA nonconformity, Schedule P AMT), New York (IT-201/IT-203, NYC/Yonkers/MCTMT), and the 9 no-income-tax states.
- **Tier 2 (best-effort):** All remaining state and territory modules remain available in the app (`53` total TY2025 jurisdictions; `42` active and `10` deferred TY2026 jurisdictions), maintained on a best-effort basis.

By tax year:

- **2025:** Complete for verification, planning, and reference PDF export (`117` bundled official PDFs across 44 jurisdictions).
- **2026 (preview):** Live Federal and multi-state calculations for verification and planning now. Filled TY2026 PDF forms will become available once final IRS and state forms are ready — **use filled forms for verification only, not real filing**.

## Maintenance and Support

Tax Return 4 All is maintained on a **best-effort** open-source basis:

- **No tax-season SLA:** There is no guarantee of rapid hotfixes before tax-filing deadlines.
- **Fail-closed bug handling:** When a calculation bug is confirmed, affected rules may be suspended and marked `Unsupported` until a verified, source-cited fix ships.
- **Synthetic bug reports only:** Please report calculation or UI issues using synthetic numbers via GitHub Issues — never post real taxpayer data, documents, or SSNs/EINs.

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
