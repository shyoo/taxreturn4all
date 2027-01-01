# Releasing Tax Return 4 All

Tax Return 4 All uses **git-tag-driven versioning** (`scripts/version.mjs`) and GitHub Actions
(`.github/workflows/ci.yml` + `.github/workflows/release.yml`):

- Every release candidate is an annotated `vX.Y.Z-rc.N` tag on a commit that is on `origin/main`
  and passed `ci.yml`.
- Promoting an RC creates an annotated `vX.Y.Z` tag on the **same verified RC commit**.
- `release.yml` validates the tag, bakes the final `X.Y.Z` core version into RC and final installers
  alike (so `/release promote` skips the `build` matrix and republishes the already-signed/notarized
  RC artifacts verbatim in ~20 seconds with zero rebuild or auto-update loop), generates
  `SHA256SUMS.txt`, attests build provenance on public repositories, and publishes the GitHub
  Release with dynamic notes and a beta / no-warranty notice.

The current baseline version is **`0.1.1`**.

---

## 1. One-time GitHub repository setup

Ensure the repository is clean and `cargo xtask pii-scan` passes before pushing history for the
first time. Then create the GitHub repository and push `main`:

```bash
gh repo create shyoo/taxreturn4all --private --source=. --remote=origin --push
```

Switch `--private` to `--public` when you are ready to make the repository public.

> **Private vs. public repositories**
> - On a **public** repository, standard GitHub Actions runners are free and `release.yml` runs
>   `actions/attest-build-provenance@v2` automatically so users can run `gh attestation verify`.
> - On a **private** repository, GitHub disables build provenance attestations; `release.yml`
>   detects repository visibility automatically, skips attestation cleanly, and notes in the
>   release description that `SHA256SUMS.txt` is the verification provided.
> - `ci.yml` runs native Tauri checks on Windows, macOS, and Ubuntu when desktop inputs change.
>   CI builds Windows and macOS bundles, and `release.yml` builds the Linux `.deb`.
> - Android remains experimental. The debug APK workflow runs on manual dispatch only.

---

## 2. Optional macOS Developer ID signing & notarization secrets

Without secrets, `release.yml` and `scripts/build-macos.sh` still build Apple Silicon (`aarch64`)
and Intel (`x64`) `.dmg` bundles **unsigned** and emit a warning (macOS Gatekeeper will warn users
until allowed manually or stripped of quarantine).

To enable signed and notarized macOS builds in GitHub Actions, configure repository secrets
(**Settings -> Secrets and variables -> Actions**):

### Code signing certificate
| Secret | Description |
|---|---|
| `APPLE_CERTIFICATE` | Base64-encoded Developer ID Application `.p12` certificate |
| `APPLE_CERTIFICATE_PASSWORD` | Password used to export the `.p12` certificate |
| `APPLE_SIGNING_IDENTITY` | Exact identity name, e.g. `Developer ID Application: Name (TEAMID)` |

### Notarization (choose one method)

**Option A — App Store Connect API key (recommended):**
| Secret | Description |
|---|---|
| `AC_API_KEY_ID` (or `APPLE_API_KEY`) | App Store Connect API Key ID |
| `AC_API_ISSUER_ID` (or `APPLE_API_ISSUER`) | App Store Connect Issuer ID UUID |
| `AC_API_KEY_P8` | Raw PEM text or base64-encoded contents of the `.p8` private key |

**Option B — Apple ID:**
| Secret | Description |
|---|---|
| `APPLE_ID` | Apple Developer account email |
| `APPLE_PASSWORD` (or `APPLE_APP_SPECIFIC_PASSWORD`) | App-specific password for `notarytool` |
| `APPLE_TEAM_ID` | 10-character Apple Developer Team ID |

### Step-by-step setup (Option A — App Store Connect API Key)

1. **Enroll & note your Team ID:** Join the [Apple Developer Program](https://developer.apple.com/programs/) ($99/year) and copy your 10-character **Team ID** from *Membership details*.
2. **Create a Developer ID Application certificate:**
   - **Easiest (on a Mac with Xcode):** *Xcode -> Settings -> Accounts -> Manage Certificates -> `+` -> Developer ID Application*.
   - **Or via web portal:** Open Keychain Access -> *Certificate Assistant -> Request a Certificate From a Certificate Authority...* (save CSR to disk), upload at *developer.apple.com/account/resources/certificates/add* under **Developer ID Application**, download the `.cer`, and double-click to install it into your login keychain.
3. **Export the `.p12` and base64-encode it:**
   - In Keychain Access -> *My Certificates*, expand your `Developer ID Application: <Name> (<TEAMID>)` certificate, select both the certificate and its private key, right-click -> *Export 2 items...*, save as `developer-id.p12` with a strong export password.
   - Base64-encode on macOS/Linux (or PowerShell on Windows):
     ```bash
     # macOS / Linux
     base64 -i developer-id.p12 | tr -d '\n' > cert.b64
     # Windows PowerShell
     # [Convert]::ToBase64String([IO.File]::ReadAllBytes('developer-id.p12')) | Set-Content -NoNewline cert.b64
     ```
   - Note the exact identity string printed by `security find-identity -v -p codesigning` (e.g. `Developer ID Application: Jane Doe (ABCD123456)`).
4. **Create an App Store Connect API key:**
   - Open *appstoreconnect.apple.com -> Users and Access -> Integrations -> App Store Connect API -> Generate API Key*.
   - Choose the **Developer** (or **App Manager**) role, download the `.p8` file **once** (Apple does not let you re-download it), and copy both the **Key ID** and **Issuer ID** UUID.
5. **Upload the 6 repository secrets via `gh secret set`:**
   ```bash
   gh secret set APPLE_CERTIFICATE --repo shyoo/taxreturn4all < cert.b64
   gh secret set APPLE_CERTIFICATE_PASSWORD --repo shyoo/taxreturn4all
   gh secret set APPLE_SIGNING_IDENTITY --repo shyoo/taxreturn4all   # paste exact identity string
   gh secret set AC_API_KEY_ID --repo shyoo/taxreturn4all
   gh secret set AC_API_ISSUER_ID --repo shyoo/taxreturn4all
   gh secret set AC_API_KEY_P8 --repo shyoo/taxreturn4all < AuthKey_XXXXXXXXXX.p8
   ```
   Delete local temporary `developer-id.p12` and `cert.b64` files once stored safely in a password manager / GitHub Secrets.
6. **Test and verify a signed macOS draft build:**
   ```bash
   gh workflow run release.yml --repo shyoo/taxreturn4all -f platforms=macos -f draft=true
   ```
   After downloading and mounting the resulting `.dmg` on a Mac, verify signing, Gatekeeper, and stapled notarization ticket:
   ```bash
   codesign --verify --deep --strict "/Applications/Tax Return 4 All.app"
   spctl --assess --type execute --verbose=2 "/Applications/Tax Return 4 All.app"
   xcrun stapler validate "/Applications/Tax Return 4 All.app"
   ```

---

## 3. Standard release flow (`/push` -> `/release rc` -> `/release promote`)

### Step A — Push `main` and verify CI is green
Run `/push` (or run the checks locally, push `main`, and watch `ci.yml`):

```bash
git push origin main
gh run list --workflow ci.yml --limit 1
```

Wait until the `ci.yml` push run concludes `success`.

### Step B — Plan and cut a release candidate
```bash
# Check what version and commit will be tagged (starts at 0.1.1-rc.1 before any tags exist)
node scripts/release-tag.mjs plan rc

# Verify the trunk is clean and synced with origin/main
node scripts/check-release-base.mjs

# Write PII-free markdown notes (no top-level # heading) outside git tracking, then dry-run:
node scripts/release-tag.mjs cut 0.1.1-rc.1 --notes /tmp/t4a-notes.md --push --dry-run

# Create annotated tag, verify green ci.yml (or wait with --wait), and push:
node scripts/release-tag.mjs cut 0.1.1-rc.1 --notes /tmp/t4a-notes.md --push --wait
```

Or simply invoke **`/release rc`** (or `/release rc --bump minor`).

`release.yml` automatically builds:
- **Windows (`windows-latest`):** `.msi`, NSIS `-setup.exe`, and `-portable.zip`
- **macOS (`macos-latest`):** Apple Silicon (`aarch64`) and Intel (`x64`) `.dmg`
- **Linux (`ubuntu-24.04`):** `Tax-Return-4-All_<version>_amd64.deb` targeting Debian 13+ and Ubuntu 24.04+ on x86-64
- **Release metadata:** `SHA256SUMS.txt`, optional build attestation (public repos), dynamic notes
  listing only platforms present in the release, and a beta / no-warranty notice

RC tags (`-rc.*`) are always published as **pre-releases**.

### Step C — Verify the RC artifacts
Download and test the RC installers from the GitHub Release page (`SHA256SUMS.txt` check, install,
launch, create/open encrypted `.t4a` return, export synthetic PDF). If fixes are needed, land them
on `main` via `/push` and cut the next RC (`0.1.1-rc.2`).
On Linux, install the downloaded package with `sudo apt install ./Tax-Return-4-All_VERSION_amd64.deb`
using the version from the filename. Launch Tax Return 4 All from the application menu and export
a synthetic TY2025 PDF to exercise the installed form resources.

### Step D — Promote the verified RC to final
```bash
node scripts/release-tag.mjs plan promote
# Note the exact `commit` SHA printed above (the verified RC's commit, NOT a newer main commit).

node scripts/release-tag.mjs cut 0.1.1 --commit <rc-commit> --notes /tmp/t4a-notes.md --push --dry-run
node scripts/release-tag.mjs cut 0.1.1 --commit <rc-commit> --notes /tmp/t4a-notes.md --push
```

Or simply invoke **`/release promote`**. Because RCs bake the final `X.Y.Z` core version into the
binary, installers, and macOS signatures, `release.yml` skips rebuilding and republishes the
already-verified RC artifacts directly to `/releases/latest` (falling back to a full rebuild only
if no matching final-versioned RC release with Windows, macOS, and Linux amd64 assets exists).

---

## 4. Manual workflow dispatch (cost control)

When iterating on packaging or CI, trigger `.github/workflows/release.yml` manually instead of
cutting a tag:

```bash
gh workflow run release.yml -f platforms=linux -f draft=true
```

Available `platforms` values are `all` (default), `windows+macos`, `windows`, `macos`, and `linux`. Manual runs
default to `draft=true` and `prerelease=true` so they never overwrite `/releases/latest`.

---

## 5. Building macOS locally

On a macOS machine with Rust, Node 22.12+/24, and Xcode Command Line Tools:

```bash
# Host architecture (.dmg -> dist/macos/)
bash scripts/build-macos.sh

# Both Apple Silicon and Intel (.dmg -> dist/macos/)
bash scripts/build-macos.sh --target all
```

If `APPLE_SIGNING_IDENTITY` and notarization variables are set, `build-macos.sh` signs and
notarizes automatically; otherwise it warns and builds unsigned, then prints `codesign` and `spctl`
verification output.
