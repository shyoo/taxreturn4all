# Windows desktop validation

The revised harness tests a **staged release executable**, not an installed MSI/NSIS package.
Browser scenarios, desktop DOM semantics and screen-reader usability are separate evidence;
each recorded run below lists the exact build hashes and checks exercised.

## Run

Requires Windows, Rust stable, Node 22.12+ or Node 24, WebView2, and an unlocked interactive
desktop with English Windows file dialogs. From the repository root:

```powershell
npm --prefix app ci
npm --prefix app run test:desktop:types
npm --prefix app run test:desktop
```

`test:desktop` builds this checkout with `tauri build --no-bundle` before running. It copies that
build's executable and Tauri-produced forms into a fresh temporary directory outside the checkout,
prints its SHA-256 and asserts that staged and build executables match. It never selects a shared
temp executable or a dev binary. This command does not install the application.

The child runs with that staging directory as its working directory, an isolated WebView2 profile
and `T4A_ROOT` pointing at an absent directory. WebView2 chooses an ephemeral CDP port. The harness
reads the new profile's `EBWebView/DevToolsActivePort` and matches its WebSocket path to the
discovery response before connecting. It also checks the application title and `tauri.localhost`
origin. Remote debugging is confined to this child process's environment. Production code adds
no test server, invoke shim or test mode.

The [Microsoft CDP guide](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/chromium-devtools-protocol)
documents protocol access in WebView2. Tauri also documents a
[Windows WebDriver route](https://v2.tauri.app/develop/tests/webdriver/); this harness reuses our
existing Playwright dependency. CDP operates browser content; a separate PID-scoped Windows
native-control helper handles common dialogs. It searches only the test application's windows
and descendants, uses HWNDs/control IDs with class and button-label checks, and never sends
global desktop keystrokes. It runs in
a hidden PowerShell process without changing machine/user settings. Unsupported control layouts,
a locked desktop or absent dialogs must fail rather than count as a pass.

All input and output are synthetic. The test closes its own application and removes its isolated
return/PDF/profile directory. It neither installs globally nor selects existing user return files.

## Assertions and evidence

| Check | Evidence supplied |
|---|---|
| Launch | Current release staged outside checkout, isolated WebView2, real Tauri runtime |
| Keyboard and DOM | Tab reaches Start and Enter activates it; main/header and six tab roles exist |
| Repeat lists | Add students by keyboard, remove first and check survivor renumbering; add business and nested vehicle amounts |
| PDF resources | Verify blank-return export refusal under eager fixed-point diagnostics, then set baseline US+CA synthetic facts and generate synthetic PDF; rename staged resources and require export to reject missing forms |
| Native save/open | Cancel both actual OS pickers, then select only the isolated synthetic path through each |
| Persistence | Check encrypted envelope header and absence of plaintext fact key; reject wrong passphrase, replace in-memory return, reopen and verify saved inputs |
| TY2026, YoY & PDF import | Start TY2026 US + Illinois (`IL-1040`) return and verify live Federal/IL tax; run `compare_prior_return` against the saved encrypted TY2025 `.t4a`; scan a runtime-generated synthetic W-2 PDF with `preview_pdf_documents` and assert extracted Box 1 without leaking synthetic SSNs |
| Human accessibility | **Unproven**: DOM roles and limited keyboard checks do not establish assistive-technology usability |
| Installer | **Unproven**: no MSI/NSIS installation is exercised |

The app always sets its Tauri resource root, even if forms are missing. Export then fails rather
than silently searching a checkout. The negative control runs while the source tree is accessible,
detecting that fallback. Session tests separately verify an explicitly configured empty root.

The Rust crypto implementation/tests establish algorithms; ciphertext appearance alone does not.
This smoke checks the real encrypted envelope, authentication failure and reload. It does not
claim a filing-ready return: PDF export precedes deliberately incomplete student/business answers.

## Remaining manual acceptance

Record commit, installer hash/version, Windows/WebView2 version, tester, date and pass/fail per item.
Until recorded these remain unproven:

1. Build MSI/NSIS with Tauri tooling. In an isolated test account or disposable VM, install per-user
   without replacing an existing installation. Start via the installed shortcut outside the source
   tree and verify official PDF export with synthetic data.
2. Manually cancel and select files in Save/Open, including overwrite confirmation and paths with
   spaces. Restart the installed app and reopen the encrypted return; a wrong passphrase must
   preserve the active return.
3. With Narrator or NVDA, traverse tabs and student/business/vehicle lists. Check announced labels,
   selection, counts, add/remove focus, validation errors and wrong-passphrase feedback. Verify
   modal focus containment, Escape/cancel, return focus and keyboard-only completion. Visually
   check high contrast and 200% scaling. Record actual usability defects.

## Recorded result

Run on 2026-12-05 (after diagnostic deduplication in `t4a-session`, Personal Wizard Step 2 deceased-date opt-in gating/deduplication, Step 4 MFS-only placement, UX-invariant tests, and desktop installer rebuild):

- **`npm --prefix app run test:desktop`:** Passed after rebuilding the current checkout with
  `tauri build --no-bundle`. The isolated staged release executable (`taxreturn4all.exe`) SHA-256
  was `91a5f79d28bcd05f71899aef840bf7b19f65cf8b87f18468a003829ba824fb45`. All automated desktop
  smoke assertions passed (WebView2 CDP + DOM landmarks + `Tab`/`Enter` + `new_return` dispatch,
  blank-return export refusal, bundled official PDF export after baseline facts and missing-resource
  negative control, keyboard student add/remove + renumbering and business + nested vehicle entry,
  native Win32 Save/Open cancel and selection, default passwordless `T4A_ENC_02` mode `0x01` save
  and reopen without passphrase prompt, opt-in passphrase `T4A_ENC_02` mode `0x02` save via
  `"Lock this file with a passphrase"` + wrong-passphrase rejection + in-memory reload, live
  TY2026 US + `IL` computation, `compare_prior_return` against the saved 2025 `.t4a`, synthetic
  W-2 `preview_pdf_documents` extraction with PII stripping, and BYOA `list_agent_providers` /
  `get_agent_settings` IPC with zero secret leakage). Temporary synthetic files and isolated profiles
  were removed.
- **Portable stage & installers (`scripts/deploy.ps1 -Installer -NoRun -Clean` on 2026-12-05):**
  - `dist/taxreturn4all/taxreturn4all.exe`: SHA-256
    `9c4a8fbed5f74284f03dbc0960c85e4d9debf861864bda6fa745fe472fb30cfe` (76.79 MiB, 114 form maps, 76 state PDFs)
  - `app/src-tauri/target/release/bundle/msi/taxreturn4all_0.1.0_x64_en-US.msi`: SHA-256
    `02b1ccb0e66db0c3ad89814edea94adeee7d41eb1f39812dd15849c9746a8b06` (24.40 MiB)
  - `app/src-tauri/target/release/bundle/nsis/taxreturn4all_0.1.0_x64-setup.exe`: SHA-256
    `640d0e34ef04e5aa33293e4b11efe3e5787179d8ca859d6bb38f1bae5f5a5a66` (15.53 MiB)

Desktop installer execution in a clean VM/test account and human screen-reader
(`Narrator`/`NVDA`) walkthroughs were not automated and remain open under
[Remaining manual acceptance](#remaining-manual-acceptance).
