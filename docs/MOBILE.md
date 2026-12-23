# Mobile Readiness (Android & iOS via Tauri 2)

This document captures the architecture, byte-based IPC strategy, target gating, bundle-size
tradeoffs, and verification status for running **Tax Return 4 All** on Android and iOS using Tauri 2.

---

## 1. Tauri 2 Mobile Entry Point & Desktop Window Guards

[`app/src-tauri/Cargo.toml`](../app/src-tauri/Cargo.toml) already configures the Rust library target
for both desktop and mobile embeddings:

```toml
[lib]
name = "app_lib"
crate-type = ["staticlib", "cdylib", "rlib"]
```

In [`app/src-tauri/src/lib.rs`](../app/src-tauri/src/lib.rs), `pub fn run()` carries
`#[cfg_attr(mobile, tauri::mobile_entry_point)]`, and [`app/src-tauri/tauri.conf.json`](../app/src-tauri/tauri.conf.json)
includes `"bundle": { "android": { "debugApplicationIdSuffix": ".debug" } }`.

Desktop-only window management APIs (`get_webview_window("main")`, `current_monitor()`,
`set_size(...)`, `center()`) are inapplicable on Android/iOS single-webview hosts and must remain
guarded with `#[cfg(desktop)]` inside `setup` so mobile targets compile cleanly without assuming
desktop windowing APIs.

---

## 2. Bytes-Based IPC for Sandboxed Mobile Storage

Desktop Tauri commands accept filesystem `path: String` arguments returned by
`tauri-plugin-dialog`. On mobile platforms, user-selected files come from sandboxed pickers:

- **Android:** Storage Access Framework returns `content://` URIs rather than POSIX paths readable
  by `std::fs`.
- **iOS:** `UIDocumentPickerViewController` returns security-scoped URLs/bookmarks outside the app
  container.

To avoid requiring raw filesystem paths across mobile sandboxes, core engine operations use
in-memory byte slices (`*_bytes`):

| Operation | Desktop path API | Bytes-based core API |
| --- | --- | --- |
| Open `.t4a` return | `Session::open_return` | `Session::open_return_bytes` (`crates/t4a-session/src/session.rs`) |
| Save `.t4a` return | `Session::save_return` | `Session::save_return_bytes` (`crates/t4a-session/src/session.rs`) |
| Export filing PDF | `Session::export_pdf` | `Session::export_pdf_bytes` (`crates/t4a-session/src/export.rs`) |
| Scan W-2 / 1099 PDF | `t4a_import::extract_tax_documents_from_pdf_file` | `t4a_import::extract_tax_documents_from_pdf_bytes` (`crates/t4a-import/src/pdf_forms.rs`) |
| Prior-year PDF carryover | `t4a_import::extract_carryovers_from_pdf_file` | `t4a_import::extract_carryovers_from_pdf_bytes` (`crates/t4a-import/src/prior_year.rs`) |

`Session::export_pdf_bytes` assembles and flattens the filing package in memory via
`lopdf::Document::save_to(&mut bytes)` and returns `(Vec<u8>, ExportPdfResponse)`. `Session::export_pdf`
delegates directly to `self.export_pdf_bytes()` and writes the resulting bytes to disk, keeping one
shared PDF assembly path.

On mobile, Tauri `*_bytes` commands bridge frontend `File` / `ArrayBuffer` reads (or native picker
bytes) into the Rust engine and hand exported `.t4a` / `.pdf` bytes back to the frontend for OS share
sheets or `Blob` downloads.

---

## 3. Camera / PDF Capture -> Document & BYOA Intake

Mobile users frequently photograph or scan paper W-2 and 1099 forms rather than importing desktop
PDFs:

1. **Offline PDF text-layer intake:** Text-based tax PDFs selected via the mobile file picker flow
   directly into `t4a_import::extract_tax_documents_from_pdf_bytes` with PII masking and zero
   retention outside the encrypted session.
2. **Camera / image capture + BYOA (Bring Your Own Assistant):** Because `Tax Return 4 All` makes zero
   cloud/telemetry calls and bundles no OCR weights or LLM runtimes, photographed forms are either
   normalized to a client-side PDF/text extraction pass or parsed externally via a user-chosen
   assistant into structured document box JSON before `add_document` applies them locally.
3. **Desktop CLI subprocess exclusion:** Any adapter or helper that spawns local desktop binaries
   (`t4a-cli`, `claude`, `codex`, etc.) is incompatible with iOS/Android app sandboxes and must
   remain gated out of mobile targets with:
   ```rust
   #[cfg(not(any(target_os = "android", target_os = "ios")))]
   ```

---

## 4. Responsive `<= 768px` SvelteKit Mobile Shell

The SvelteKit frontend (`app/src/`) adapts below `768px` (`375px–430px` phone viewports):

- [`MobileNavBar.svelte`](../app/src/lib/components/MobileNavBar.svelte): fixed bottom navigation
  bar shown only at `@media (max-width: 768px)` with 5 touch-friendly (`min-height: 44px`,
  `min-width: 44px`) tabs (`Interview`, `Documents`, `Forms`, `Review`, `Export`), active tab
  indicator, diagnostic count badge on `Review`, and `padding-bottom: max(0.25rem, env(safe-area-inset-bottom))`.
- [`TopBar.svelte`](../app/src/lib/components/TopBar.svelte): adds a compact `"Menu / Sections"`
  drawer trigger (`Sections`), enforces `>= 44px` touch targets, hides desktop keyboard shortcut
  badges (`Ctrl K`), and wraps `<RefundMeter />` cleanly without horizontal overflow.
- [`Sidebar.svelte`](../app/src/lib/components/Sidebar.svelte): hides the fixed desktop rail at
  `<= 768px` and opens as a slide-over drawer when triggered from `TopBar`, giving mobile users full
  access to `Start / Open`, Federal stages (`Personal & Family`, `Wages & Income`,
  `Deductions & Credits`, `Other Taxes & Payments`), active State sections,
  `Save return`, and theme switching (`Search` remains directly accessible from `TopBar`).
- [`+layout.svelte`](../app/src/routes/+layout.svelte): applies `overflow-x: clip` on `.app-shell`
  and bottom viewport clearance (`calc(4.75rem + env(safe-area-inset-bottom))`) on `.app-viewport`
  so `MobileNavBar` never overlaps bottom form controls.

---

## 5. Bundle-Size Strategy for Official Blank PDFs

Currently [`app/src-tauri/tauri.conf.json`](../app/src-tauri/tauri.conf.json) bundles two directories:

- `forms/2025/` — `107` field-map TOML files (`~1.13 MB` in the workspace)
- `forms/official/2025/` — `37` official blank PDFs (`~4.02 MB` in the workspace; `5.15 MB` total)
- `research/cache/` (`831` files, `~451.14 MB`) is **never** bundled.

As additional states' official blank PDFs are added (moving beyond the currently unembedded Batch 1–6
state PDFs), bundling every state blank inside the base APK/IPA would inflate mobile install size:

1. **Keep field maps + core federal blanks in-bundle** (`forms/2025/*.toml` + core `us` blanks) so
   offline federal filing works immediately after install.
2. **On-demand state blank PDF cache (`t4a-agent` + `t4a-session`):** Implemented for all `70`
   unique `research/cache/*.2025.pdf` official blanks referenced by `forms/2025/*.fields.toml`:
   - `t4a_agent::blank_fetch` pins each source ID, official HTTPS URL, filename, and expected SHA-256
     digest (`OFFICIAL_BLANKS`), exposes `list_blank_cache_status` / `download_official_blank`
     (atomic `.tmp` + rename only after exact SHA-256 match), and refuses unpinned IDs or digest
     mismatches.
   - `Session::set_forms_cache_dir` checks the verified cache directory before falling back to
     `T4A_CACHE_DIR`; `app/src-tauri` configures `app_cache_dir()/official_forms` and exposes opt-in
     `list_state_form_blanks` / `download_state_form_blank` IPC commands.
3. **Platform asset packs (future release option):** Play Asset Delivery (`install-time` /
   `on-demand`) on Android and On-Demand Resources on iOS if full offline state-form packs are
   distributed via app stores.

---

## 6. Host Prerequisite Check & Initializing Tauri 2 Mobile Targets

Check host Android SDK/NDK/JDK/Rust targets without modifying system installations:

```powershell
# Windows
powershell -ExecutionPolicy Bypass -File scripts/check-android-prereqs.ps1
```

```sh
# macOS / Linux
bash scripts/check-android-prereqs.sh
```

**Windows host audit & Android init (`2026-11-27`):**
- Installed user-space Android prerequisites with zero personal paths in repo files:
  - Adoptium Temurin JDK `21.0.13.1` (`JAVA_HOME`, SHA-256 `bbebea1469996b276683c9299c227b294f85c847039c82633218186a4ad4fbf2`)
  - Android SDK (`ANDROID_HOME`): `platform-tools`, `platforms;android-35`, `platforms;android-37.0` (matching generated `compileSdk = 37`), `build-tools;35.0.1`, `build-tools;37.0.0`, and `ndk;27.3.13750724` (`NDK_HOME`)
  - Rust targets: `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`, `i686-linux-android`
- `scripts/check-android-prereqs.ps1` passed `[OK]` across all checks.
- Ran `npx --prefix app tauri android init --ci`, generating `app/src-tauri/gen/android/`.
- Fixed [`app/src-tauri/build.rs`](../app/src-tauri/build.rs) to gate Windows `/MANIFESTDEPENDENCY` linker flags on target `CARGO_CFG_TARGET_OS == "windows"` instead of host `#[cfg(windows)]`.
- Verified `cargo check --manifest-path app/src-tauri/Cargo.toml --target aarch64-linux-android` and `libapp_lib.so` compilation/linking via `npx --prefix app tauri android build --debug --apk --target aarch64`. Full Windows-host APK bundling stops only at Tauri CLI's `.so` symlink creation into `jniLibs/arm64-v8a` (`SeCreateSymbolicLinkPrivilege`), which requires Windows Developer Mode enabled or building on macOS/Linux (automated in [`.github/workflows/android.yml`](../.github/workflows/android.yml)).

On a host with Developer Mode (Windows) or macOS/Linux, run from `app/`:

```sh
# Run / build on Android (requires Android SDK, NDK, Java 17+, and symlink support on Windows)
npx tauri android dev
npx tauri android build

# Initialize iOS project on macOS (writes app/src-tauri/gen/apple/)
npx tauri ios init

# Run / build on iOS (requires macOS + Xcode + Apple platform SDKs)
npx tauri ios dev
npx tauri ios build
```

---

## 7. Verification Status

| Area | Status | Notes |
| --- | --- | --- |
| `Session::export_pdf_bytes` | **Verified** | Unit test in `crates/t4a-session/src/export.rs` verifies `%PDF-` bytes and exact parity with `export_pdf`. |
| SvelteKit bytes I/O & state blank cache UI | **Verified** | Checked via `npm --prefix app run check`, `npm --prefix app run test`, and `app/e2e/byoa_and_mobile.spec.ts` (bytes `.t4a` roundtrip, `%PDF-` download, on-demand blank cache UI). |
| Responsive `<= 768px` UI & Svelte checks | **Verified** | Checked via `npm --prefix app run check`, `npm --prefix app run test`, and `app/e2e/byoa_and_mobile.spec.ts`. |
| Android native library (`aarch64-linux-android`) | **Verified (compile & link)** | `gen/android/` initialized; `cargo check` and `libapp_lib.so` link succeeded cleanly; final APK `.so` symlink requires Windows Developer Mode (`SeCreateSymbolicLinkPrivilege`) or macOS/Linux host; emulator/device UI run still pending. |
| iOS build & simulator/device run | **Unverified** | `app/src-tauri/gen/apple` is not initialized; requires macOS with Xcode and iOS simulator/device testing. |
