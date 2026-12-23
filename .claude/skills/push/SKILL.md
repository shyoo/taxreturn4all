---
name: push
description: Ship Tax Return 4 All's verified work to origin/main — refresh HANDOFF.md (< 200 lines) and docs/activity_history.md, run Rust/Tauri/SvelteKit checks and `cargo xtask verify-landing`, commit cleanly, push to origin, and watch `ci.yml`. Use when the user runs "/push" or asks to "commit and push", "ship this", or "get this on main".
---

# /push — docs, checks, commit, push, watch CI

Only run when explicitly asked to push.

## 0. Check checkout & branch

```bash
git rev-parse --git-dir --git-common-dir --abbrev-ref HEAD
git remote -v
```

- Same path twice -> trunk (`main`). Two different paths -> linked worktree.
- Verify `origin` is configured; if not, see [`docs/RELEASING.md`](../../../docs/RELEASING.md).
- Confirm you are not editing immutable TY2025 math crates (`t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`, `t4a-states-2025`) unless explicitly approved.

## 1. Sync with `origin/main`

```bash
git fetch origin
git rev-list --left-right --count origin/main...HEAD
```

- If behind and working tree is clean: `git pull --rebase origin main`.
- If behind and working tree is dirty: do **not** stash — commit first, rebase onto `origin/main`, then re-run checks.
- If a rebase conflicts, stop and report the conflict cleanly.

## 2. Refresh docs

- Update `HANDOFF.md` in place (keep strictly under 200 lines; `cargo test --workspace` warns at 200–250 and fails above 250).
- Record completed activity in `docs/activity_history.md`.
- Update any `docs/` page made inaccurate by the change.

## 3. Run verification checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask pii-scan
cargo clippy --manifest-path app/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path app/src-tauri/Cargo.toml
npm --prefix app run check && npm --prefix app test
cargo xtask verify-landing
```

Fix any failure before committing or pushing. Do not skip `pii-scan`.

## 4. Commit cleanly

```bash
git status --short
```

Verify no generated artifacts, `.t4a` files, credentials, or real taxpayer data are staged. Commit with a clear message explaining *why*, not *what*. Never use `--no-verify`.

## 5. Push and watch CI

```bash
git push                    # from trunk on main
git push origin HEAD:main   # from a worktree
```

Never force-push without explicit approval. Then check `ci.yml`:

```bash
gh run list --workflow ci.yml --limit 3
```

Report the run ID/URL and offer to watch it (`gh run watch <run-id> --exit-status`). Do not claim `main` is green before `ci.yml` finishes. For releases, follow up with `/release rc`.
