# Releasing Tax Return 4 All

Tax Return 4 All uses **git-tag-driven versioning** (`scripts/version.mjs`) and GitHub Actions
(`.github/workflows/ci.yml` + `.github/workflows/release.yml`) modeled on Warmstart and Award
Tracker:

- Every release candidate is an annotated `vX.Y.Z-rc.N` tag on a commit that is on `origin/main`
  and passed `ci.yml`.
- Promoting an RC creates an annotated `vX.Y.Z` tag on the **same verified RC commit**.
- `release.yml` validates the tag, builds Windows and macOS artifacts, generates `SHA256SUMS.txt`,
  attests build provenance on public repositories, and publishes the GitHub Release with dynamic
  notes and a beta / no-warranty notice.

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
> - macOS CI checks in `ci.yml` run only on `workflow_dispatch` and tag refs to control runner
>   cost on private repositories.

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
- **Release metadata:** `SHA256SUMS.txt`, optional build attestation (public repos), dynamic notes
  listing only platforms present in the release, and a beta / no-warranty notice

RC tags (`-rc.*`) are always published as **pre-releases**.

### Step C — Verify the RC artifacts
Download and test the RC installers from the GitHub Release page (`SHA256SUMS.txt` check, install,
launch, create/open encrypted `.t4a` return, export synthetic PDF). If fixes are needed, land them
on `main` via `/push` and cut the next RC (`0.1.1-rc.2`).

### Step D — Promote the verified RC to final
```bash
node scripts/release-tag.mjs plan promote
# Note the exact `commit` SHA printed above (the verified RC's commit, NOT a newer main commit).

node scripts/release-tag.mjs cut 0.1.1 --commit <rc-commit> --notes /tmp/t4a-notes.md --push --dry-run
node scripts/release-tag.mjs cut 0.1.1 --commit <rc-commit> --notes /tmp/t4a-notes.md --push
```

Or simply invoke **`/release promote`**. The final tag publishes as `/releases/latest`.

---

## 4. Manual workflow dispatch (cost control)

When iterating on packaging or CI, trigger `.github/workflows/release.yml` manually instead of
cutting a tag:

```bash
gh workflow run release.yml -f platforms=windows -f draft=true
```

Available `platforms` values: `windows` (default), `macos`, `windows+macos`, `all`. Manual runs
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
