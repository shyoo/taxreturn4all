---
name: release
description: Cut or promote a Tax Return 4 All release — "/release rc" tags the next release candidate (`0.1.1-rc.1` baseline, then patch/minor/major) and triggers GitHub Actions to build & publish a pre-release; "/release promote" tags the verified RC's own commit as the final `/releases/latest` version. No manifest edit or commit — the annotated git tag IS the version (`scripts/version.mjs`). Use when the user asks to "release rc", "cut an rc", "promote the rc", "cut a release", "bump version", or "tag v0.1.1".
---

# /release — plan, gate, notes, annotated tag, push. **No commit.**

The version is a git fact, not a file edit (`scripts/version.mjs`):
- On a clean tagged commit (`v0.1.1`), `scripts/version.mjs` resolves to `0.1.1`.
- Between tags, it resolves to `<last tag>+<count>.g<sha>[.dirty]`.
- Before any `v*` tag exists, it starts at the `0.1.1` baseline (`0.1.1+g<sha>[.dirty]`).

## What this skill never does

1. **Never edit `app/package.json`, `Cargo.toml`, `app/src-tauri/Cargo.toml`, or `app/src-tauri/tauri.conf.json` to cut a release.** Tagging is the only version bump; `scripts/version.mjs` and `T4A_VERSION` drive the build.
2. **Never tag an unlanded worktree commit.** Land onto `main` first (and push to `origin/main` when pushing a tag).
3. **Never put real taxpayer names, SSNs, EINs, or private paths into tag notes.**
4. **Never tag a commit whose `ci.yml` push run has not succeeded** (when pushing to `origin`).

## 0. Plan the next version

Accept `rc` (default), `promote`, `patch`, `minor`, `major`, or an explicit semver version (`0.1.1`, `0.2.0-rc.1`, etc.):

```bash
node scripts/release-tag.mjs plan rc                 # 0.1.1-rc.1 baseline, or continues open rc series, else patch
node scripts/release-tag.mjs plan rc --bump minor    # e.g. 0.1.1 -> 0.2.0-rc.1 (or major -> 1.0.0-rc.1)
node scripts/release-tag.mjs plan promote            # highest open rc -> bare final version on the RC's own commit
node scripts/release-tag.mjs plan patch              # direct final bump (0.1.1 baseline when no tags exist)
node scripts/release-tag.mjs plan 0.2.0-rc.1         # explicit version (must exceed all existing v* tags)
```

Read `version`, `commit`, `target`, `since`, `why`, and whether it publishes as a **pre-release** or **latest**. A refusal ends the skill — report why.

## 1. Check the release base

If `origin` is configured:

```bash
node scripts/check-release-base.mjs
```

| Result | Action |
|---|---|
| `release base ok` | Proceed to Step 2. |
| **Only** `the trunk's main is N commit(s) ahead of origin/main` | Run `/push` first to land and publish `main`, then re-run `check-release-base.mjs` and `plan`. |
| `uncommitted change(s)` | Stop and ask. Do not commit or discard edits you do not own. |
| `this branch is N commit(s) behind origin/main` | Stop and report the stale checkout. |

If no `origin` remote exists yet, local-only tagging against local `main` is still supported (see `docs/RELEASING.md` to create the GitHub repo).

## 2. Draft concise, PII-free release notes

For `rc`, inspect commits since the previous final tag (`<since>` from Step 0):

```bash
git log --no-merges --format='%h %s' <since>..<commit>
```

For `promote`, start from the verified RC's tag body and fold in any follow-up RC notes:

```bash
git tag -l --format='%(contents:body)' v<rc>
```

Do **not** include a top-level `#` heading (`release-tag.mjs` prefixes `Tax Return 4 All v<version>`, and `release.yml` appends checksums, attestation status, present platform sections, and the beta/no-warranty notice):

```markdown
## What's new
- Summary of user-visible changes and fixes

## Known issues
- Any known limitations (omit if none)
```

Save notes outside git tracking (e.g. `$env:TEMP/t4a-release-notes.md` on Windows or `/tmp/t4a-release-notes.md` on macOS/Linux) and show them to the user.

## 3. Dry-run and cut the annotated tag

Always dry-run first and verify the version, commit SHA, target, and message:

```bash
# With origin remote (enforces check-release-base + green ci.yml check + pushes tag to trigger release.yml):
node scripts/release-tag.mjs cut <version> --notes <notes-file> --push --dry-run
node scripts/release-tag.mjs cut <version> --notes <notes-file> --push --wait

# Local-only (when no origin remote is configured yet):
node scripts/release-tag.mjs cut <version> --notes <notes-file> --dry-run
node scripts/release-tag.mjs cut <version> --notes <notes-file>
```

- **For `promote`, always pass `--commit <rc-commit>`** (the SHA printed by `plan promote`) so the final tag lands on the exact verified RC commit rather than a newer commit on `main`. Because RC builds bake the final `X.Y.Z` core version (`scripts/version.mjs --core`), `release.yml` skips the build matrix and republishes the verified RC installers verbatim (falling back to a full rebuild if no final-versioned dual-platform RC release matches).
- `--wait` waits for an in-progress `ci.yml` push run via `gh run watch --exit-status` before tagging.

## 4. Watch and report

When pushed to GitHub:

```bash
gh run list --workflow release.yml --limit 1
```

Report:
- Version and exact commit SHA
- Whether it publishes as **pre-release** (`-rc.*`) or **latest** (final)
- GitHub release URL (`https://github.com/<owner>/<repo>/releases/tag/v<version>`)
- Next step: for an RC, download/install and verify the artifacts, then run `/release promote`.

For local-only tags, confirm `node scripts/version.mjs` and optionally rebuild locally (`scripts/deploy.ps1 -Installer -NoRun -Clean` on Windows or `scripts/build-macos.sh` on macOS).
