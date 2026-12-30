#!/usr/bin/env bash
# Extract pure #![no_std] Rust kernel crates into Lean 4 via Charon + Aeneas.
#
# Supported environments:
#   - macOS (local developer workflow with charon/aeneas on PATH, --fetch-prebuilt, or Nix flakes)
#   - Headless Linux CI (GitHub Actions ubuntu-latest in .github/workflows/aeneas.yml)
#
# Tax Return 4 All targets Windows and macOS only (no Linux desktop build).
#
# Usage:
#   scripts/extract-aeneas.sh [--check] [--out <dir>] [--fetch-prebuilt]
#
# Environment variables:
#   AENEAS_RELEASE_TAG   Pinned upstream prebuilt release tag (default: nightly-2026.12.26-b8ec57b)
#   AENEAS_FLAKE         Nix flake ref fallback (default: github:AeneasVerif/aeneas)
#   AENEAS_CACHE_DIR     Where --fetch-prebuilt caches the downloaded bundle
#                        (default: ${TMPDIR:-/tmp}/t4a-aeneas-${AENEAS_RELEASE_TAG})

set -euo pipefail

REPO_ROOT="$(git rev-parse --show-toplevel)"
OUT_DIR="${REPO_ROOT}/formal/aeneas/generated"
CHECK_ONLY=0
FETCH_PREBUILT=0
AENEAS_RELEASE_TAG="${AENEAS_RELEASE_TAG:-nightly-2026.12.26-b8ec57b}"
AENEAS_FLAKE="${AENEAS_FLAKE:-github:AeneasVerif/aeneas}"
AENEAS_CACHE_DIR="${AENEAS_CACHE_DIR:-${TMPDIR:-/tmp}/t4a-aeneas-${AENEAS_RELEASE_TAG}}"

# Pinned SHA-256 checksums for AENEAS_RELEASE_TAG=nightly-2026.12.26-b8ec57b
PINNED_TAG="nightly-2026.12.26-b8ec57b"
SHA256_LINUX_X64="7e66d524375d1f2e6fa2a577891bd81bbdb009dae04f8397f44aa30267858655"
SHA256_LINUX_ARM64="53c78b202e5a542f3876c3de6fd9b0b7a8a107a8f325c553bc44551b5a0b40f0"
SHA256_MACOS_ARM64="108f738632120398fea4182203f881155b85f43c00920bdb2c3752053e36d8fd"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --check)
      CHECK_ONLY=1
      shift
      ;;
    --fetch-prebuilt)
      FETCH_PREBUILT=1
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
      sed -n '2,18p' "$0"
      exit 0
      ;;
    *)
      echo "extract-aeneas: unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

verify_sha256() {
  local expected="$1"
  local file="$2"
  if command -v sha256sum >/dev/null 2>&1; then
    echo "${expected}  ${file}" | sha256sum -c -
  elif command -v shasum >/dev/null 2>&1; then
    echo "${expected}  ${file}" | shasum -a 256 -c -
  else
    echo "extract-aeneas: neither sha256sum nor shasum found to verify archive." >&2
    exit 1
  fi
}

fetch_prebuilt_bundle() {
  local os arch asset expected
  os="$(uname -s)"
  arch="$(uname -m)"
  case "${os}:${arch}" in
    Linux:x86_64)
      asset="aeneas-linux-x86_64.tar.gz"
      expected="${SHA256_LINUX_X64}"
      ;;
    Linux:aarch64|Linux:arm64)
      asset="aeneas-linux-aarch64.tar.gz"
      expected="${SHA256_LINUX_ARM64}"
      ;;
    Darwin:arm64|Darwin:aarch64)
      asset="aeneas-macos-aarch64.tar.gz"
      expected="${SHA256_MACOS_ARM64}"
      ;;
    *)
      echo "extract-aeneas: no prebuilt Aeneas bundle for ${os}:${arch}." >&2
      exit 1
      ;;
  esac

  if [[ ! -x "${AENEAS_CACHE_DIR}/charon" || ! -x "${AENEAS_CACHE_DIR}/aeneas" ]]; then
    local url="https://github.com/AeneasVerif/aeneas/releases/download/${AENEAS_RELEASE_TAG}/${asset}"
    local archive="${AENEAS_CACHE_DIR}/${asset}"
    mkdir -p "${AENEAS_CACHE_DIR}"
    echo "==> Downloading ${url}..."
    curl -fsSL --retry 3 -o "${archive}" "${url}"
    if [[ "${AENEAS_RELEASE_TAG}" == "${PINNED_TAG}" ]]; then
      verify_sha256 "${expected}" "${archive}"
    else
      echo "extract-aeneas: skipping pinned checksum check for custom tag ${AENEAS_RELEASE_TAG}." >&2
    fi
    tar -xzf "${archive}" -C "${AENEAS_CACHE_DIR}"
    rm -f "${archive}"
    chmod +x "${AENEAS_CACHE_DIR}/charon" "${AENEAS_CACHE_DIR}/charon-driver" "${AENEAS_CACHE_DIR}/aeneas"
  fi

  local channel=""
  channel="$("${AENEAS_CACHE_DIR}/charon" toolchain-version 2>/dev/null || true)"
  if [[ -z "${channel}" && -f "${AENEAS_CACHE_DIR}/rust-toolchain" ]]; then
    local parsed
    parsed="$(sed -n 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' "${AENEAS_CACHE_DIR}/rust-toolchain" | head -n 1)"
    if [[ -n "${parsed}" ]]; then
      channel="${parsed}"
    fi
  fi
  if [[ -z "${channel}" ]]; then
    channel="nightly-2026-11-25"
  fi

  if command -v rustup >/dev/null 2>&1; then
    rustup toolchain install "${channel}" \
      --profile minimal \
      --component rustc-dev,llvm-tools,rust-src,miri \
      --no-self-update
    local sysroot
    sysroot="$(rustc "+${channel}" --print sysroot)"
    export PATH="${AENEAS_CACHE_DIR}:${sysroot}/bin:${PATH}"
    export LD_LIBRARY_PATH="${sysroot}/lib${LD_LIBRARY_PATH:+:${LD_LIBRARY_PATH}}"
    if [[ "${os}" == "Darwin" ]]; then
      export DYLD_LIBRARY_PATH="${sysroot}/lib${DYLD_LIBRARY_PATH:+:${DYLD_LIBRARY_PATH}}"
    fi
    export CHARON_TOOLCHAIN_IS_IN_PATH=1
    export RUSTUP_TOOLCHAIN="${channel}"
  else
    export PATH="${AENEAS_CACHE_DIR}:${PATH}"
  fi
}

if [[ "${FETCH_PREBUILT}" -eq 1 ]]; then
  fetch_prebuilt_bundle
fi

run_charon() {
  if command -v charon >/dev/null 2>&1; then
    charon "$@"
  elif command -v nix >/dev/null 2>&1; then
    nix run "${AENEAS_FLAKE}#charon" -- "$@"
  else
    echo "extract-aeneas: neither 'charon' nor 'nix' was found on PATH." >&2
    echo "Re-run with --fetch-prebuilt (macOS arm64 / Linux), install Nix, or run the aeneas.yml workflow." >&2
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
    echo "Re-run with --fetch-prebuilt (macOS arm64 / Linux), install Nix, or run the aeneas.yml workflow." >&2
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

echo "==> Extracting crates/t4a-tax-kernel via Charon..."
TAX_LLBC_FILE="${TMP_DIR}/t4a_tax_kernel.llbc"
run_charon cargo \
  --preset=aeneas \
  --dest-file "${TAX_LLBC_FILE}" \
  -- \
  --manifest-path "${REPO_ROOT}/crates/t4a-tax-kernel/Cargo.toml"

echo "==> Translating t4a_tax_kernel.llbc to Lean 4 via Aeneas..."
TAX_OUT="${DEST_DIR}/t4a_tax_kernel"
mkdir -p "${TAX_OUT}"
run_aeneas -backend lean -split-files -subdir T4aTaxKernel -dest "${TAX_OUT}" "${TAX_LLBC_FILE}"

echo "==> Generated Lean 4 files:"
find "${DEST_DIR}" -type f -name '*.lean' | sort

if [[ "${CHECK_ONLY}" -eq 1 ]]; then
  if [[ ! -d "${OUT_DIR}" ]]; then
    echo "extract-aeneas: --check skipped diff because ${OUT_DIR} does not exist yet (Phase 1A)."
    exit 0
  fi
  echo "==> Checking freshness against ${OUT_DIR}..."
  for crate_dir in "${OUT_DIR}"/*; do
    [[ -d "${crate_dir}" ]] || continue
    crate_name="$(basename "${crate_dir}")"
    if [[ ! -d "${DEST_DIR}/${crate_name}" ]]; then
      echo "extract-aeneas: missing generated output for committed crate ${crate_name} in ${DEST_DIR}" >&2
      exit 1
    fi
    diff -ru -x lean-toolchain -x '*_Template.lean' "${crate_dir}" "${DEST_DIR}/${crate_name}"
  done
  echo "extract-aeneas: generated Lean 4 files are up to date."
fi
