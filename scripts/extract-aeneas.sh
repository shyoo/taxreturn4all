#!/usr/bin/env bash
# Extract pure #![no_std] Rust kernel crates into Lean 4 via Charon + Aeneas.
#
# Supported environments:
#   - macOS (local developer workflow with charon/aeneas on PATH or Nix flakes)
#   - Headless Linux CI (GitHub Actions ubuntu-latest in .github/workflows/aeneas.yml)
#
# Tax Return 4 All targets Windows and macOS only (no Linux desktop build).
#
# Usage:
#   scripts/extract-aeneas.sh [--check] [--out <dir>]
#
# Environment variables:
#   AENEAS_FLAKE   Nix flake ref (default: github:AeneasVerif/aeneas)

set -euo pipefail

REPO_ROOT="$(git rev-parse --show-toplevel)"
OUT_DIR="${REPO_ROOT}/formal/aeneas/generated"
CHECK_ONLY=0
AENEAS_FLAKE="${AENEAS_FLAKE:-github:AeneasVerif/aeneas}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --check)
      CHECK_ONLY=1
      shift
      ;;
    --out)
      if [[ $# -lt 2 ]]; then
        echo "extract-aeneas: --out requires a directory argument" >&2
        exit 2
      fi
      OUT_DIR="$2"
      shift 2
      ;;
    -h|--help)
      sed -n '2,15p' "$0"
      exit 0
      ;;
    *)
      echo "extract-aeneas: unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

run_charon() {
  if command -v charon >/dev/null 2>&1; then
    charon "$@"
  elif command -v nix >/dev/null 2>&1; then
    nix run "${AENEAS_FLAKE}#charon" -- "$@"
  else
    echo "extract-aeneas: neither 'charon' nor 'nix' was found on PATH." >&2
    echo "Install Nix (macOS/CI) or build Charon+Aeneas locally, or run the aeneas.yml workflow." >&2
    exit 1
  fi
}

run_aeneas() {
  if command -v aeneas >/dev/null 2>&1; then
    aeneas "$@"
  elif command -v nix >/dev/null 2>&1; then
    nix run "${AENEAS_FLAKE}" -- "$@"
  else
    echo "extract-aeneas: neither 'aeneas' nor 'nix' was found on PATH." >&2
    echo "Install Nix (macOS/CI) or build Charon+Aeneas locally, or run the aeneas.yml workflow." >&2
    exit 1
  fi
}

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

DEST_DIR="${OUT_DIR}"
if [[ "${CHECK_ONLY}" -eq 1 ]]; then
  DEST_DIR="${TMP_DIR}/generated"
fi

mkdir -p "${DEST_DIR}"

echo "==> Extracting crates/t4a-money-core via Charon..."
LLBC_FILE="${TMP_DIR}/t4a_money_core.llbc"
run_charon cargo \
  --preset=aeneas \
  --dest-file "${LLBC_FILE}" \
  -- \
  --manifest-path "${REPO_ROOT}/crates/t4a-money-core/Cargo.toml"

echo "==> Translating t4a_money_core.llbc to Lean 4 via Aeneas..."
MONEY_OUT="${DEST_DIR}/t4a_money_core"
mkdir -p "${MONEY_OUT}"
run_aeneas -backend lean -dest "${MONEY_OUT}" "${LLBC_FILE}"

echo "==> Generated Lean 4 files:"
find "${DEST_DIR}" -type f -name '*.lean' | sort

if [[ "${CHECK_ONLY}" -eq 1 ]]; then
  if [[ ! -d "${OUT_DIR}" ]]; then
    echo "extract-aeneas: --check skipped diff because ${OUT_DIR} does not exist yet (Phase 1A)."
    exit 0
  fi
  echo "==> Checking freshness against ${OUT_DIR}..."
  diff -ru "${OUT_DIR}" "${DEST_DIR}"
  echo "extract-aeneas: generated Lean 4 files are up to date."
fi
