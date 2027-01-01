# Contributing to Tax Return 4 All

Thank you for your interest in contributing! Tax Return 4 All is an open-source (Apache-2.0), local-first independent tax return verifier and planner desktop app.

## 1. Strict No-PII Policy

- **Never commit, paste, or attach real taxpayer data** — no real names, SSNs/ITINs, EINs, street addresses, bank/brokerage account numbers, W-2/1099 PDFs, or figures from a real tax return.
- Use clearly synthetic data for all tests, screenshots, bug reports, and pull requests.
- Enable the repository's pre-commit PII guard once per checkout:
  ```bash
  git config core.hooksPath .githooks
  ```

## 2. Development Prerequisites

- **Rust** (stable toolchain, edition 2024)
- **Node.js** >= 22.16 and `npm`
- **Tauri 2 prerequisites** for desktop builds (Windows MSVC / WebView2, or macOS Xcode Command Line Tools)
- Optional: **Playwright Chromium** for end-to-end UI tests (`npx --prefix app playwright install chromium`)

## 3. Core Engineering Rules

1. **No tax rule from memory.** Every tax parameter and line formula must cite a primary IRS, FTB, NYS-DTF, or state DOR source registered in `research/sources/*.toml`. See [`docs/CONVENTIONS.md`](docs/CONVENTIONS.md).
2. **No floating-point arithmetic in tax math.** Use `t4a_money::Money` and `t4a_money::Rate` (`clippy::float_arithmetic` is denied).
3. **Year crates are immutable once shipped.** Put TY2026 fixes and rules in `t4a-*-2026`, not in shipped TY2025 crates (`t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`, `t4a-states-2025`), unless explicitly approved.
4. **Clean-room development.** Do not inspect commercial tax software binaries, data files, traffic, or memory, and do not copy GPL/AGPL code. See [`docs/CLEANROOM.md`](docs/CLEANROOM.md).
5. **UI consistency.** If modifying `app/src/` templates or CSS, read [`docs/DESIGN.md`](docs/DESIGN.md) and [`docs/UI_GUIDELINES.md`](docs/UI_GUIDELINES.md).

## 4. Verification Before Opening a Pull Request

Run the landing verification suite and make sure it exits cleanly:

```bash
cargo xtask verify-landing
```

If you only changed Rust code, the core workspace checks are:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask pii-scan
```

If you changed `app/`, also run:

```bash
npm --prefix app run check
npm --prefix app test
npm --prefix app run test:e2e
```

## 5. Submitting Changes

1. Open an issue first for large features, new tax forms, or changes to shipped TY2025 crates.
2. Create a topic branch from `main` and keep pull requests focused and easy to review.
3. Fill out the pull request checklist and note which IRS/state publications you verified against.

## 6. License

By contributing, you agree that your contributions will be licensed under the **Apache License 2.0** ([`LICENSE`](LICENSE)).
