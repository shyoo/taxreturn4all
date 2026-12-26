#!/usr/bin/env bash
set -euo pipefail

# Build Tax Return 4 All macOS bundles (.dmg) for Apple Silicon, Intel, or both.
#
# Usage:
#   scripts/build-macos.sh [--target <aarch64-apple-darwin|x86_64-apple-darwin|all>]
#                          [--out-dir <dir>]
#                          [--skip-frontend-build]
#                          [--no-bundle]
#
# Signing & notarization (all optional; gracefully falls back to an unsigned build):
#   APPLE_SIGNING_IDENTITY             Developer ID Application identity
#   APPLE_CERTIFICATE                  Base64-encoded .p12 certificate (optional in CI)
#   APPLE_CERTIFICATE_PASSWORD         Password for APPLE_CERTIFICATE (optional in CI)
#
#   Notarization option A (App Store Connect API Key):
#     APPLE_API_KEY (or AC_API_KEY_ID)
#     APPLE_API_ISSUER (or AC_API_ISSUER_ID)
#     APPLE_API_KEY_PATH (or AC_API_KEY_PATH, or raw PEM/base64 AC_API_KEY_P8)
#
#   Notarization option B (Apple ID):
#     APPLE_ID
#     APPLE_PASSWORD (or APPLE_APP_SPECIFIC_PASSWORD)
#     APPLE_TEAM_ID

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

TARGET=""
OUT_DIR="$REPO_ROOT/dist/macos"
SKIP_FRONTEND_BUILD=0
NO_BUNDLE=0

usage() {
  cat <<'EOF'
Usage: scripts/build-macos.sh [options]

Options:
  --target <target>       aarch64-apple-darwin, x86_64-apple-darwin, or all (default: host arch)
  --out-dir <dir>         Output directory for copied .dmg artifacts (default: dist/macos)
  --skip-frontend-build   Reuse existing app/build output instead of running npm run build
  --no-bundle             Build the release binary only without creating a .dmg bundle
  -h, --help              Show this help message
EOF
}

warn() {
  if [ "${GITHUB_ACTIONS:-}" = "true" ]; then
    echo "::warning::$*"
  else
    echo "WARNING: $*" >&2
  fi
}

while [ $# -gt 0 ]; do
  case "$1" in
    --target)
      [ $# -ge 2 ] || { echo "Missing value for --target" >&2; exit 1; }
      TARGET="$2"
      shift 2
      ;;
    --target=*)
      TARGET="${1#*=}"
      shift
      ;;
    --out-dir)
      [ $# -ge 2 ] || { echo "Missing value for --out-dir" >&2; exit 1; }
      OUT_DIR="$2"
      shift 2
      ;;
    --out-dir=*)
      OUT_DIR="${1#*=}"
      shift
      ;;
    --skip-frontend-build)
      SKIP_FRONTEND_BUILD=1
      shift
      ;;
    --no-bundle)
      NO_BUNDLE=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

for cmd in rustup cargo node npm; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Required tool '$cmd' was not found on PATH." >&2
    exit 1
  fi
done

if [ -z "$TARGET" ]; then
  HOST_ARCH="$(uname -m)"
  if [ "$HOST_ARCH" = "arm64" ]; then
    TARGET="aarch64-apple-darwin"
  else
    TARGET="x86_64-apple-darwin"
  fi
fi

case "$TARGET" in
  aarch64-apple-darwin) TARGETS=("aarch64-apple-darwin") ;;
  x86_64-apple-darwin)  TARGETS=("x86_64-apple-darwin") ;;
  all)                  TARGETS=("aarch64-apple-darwin" "x86_64-apple-darwin") ;;
  *)
    echo "Invalid --target '$TARGET' (expected aarch64-apple-darwin, x86_64-apple-darwin, or all)" >&2
    exit 1
    ;;
esac

TEMP_FILES=()
cleanup() {
  for f in "${TEMP_FILES[@]:-}"; do
    if [ -n "$f" ] && [ -e "$f" ]; then
      rm -f "$f"
    fi
  done
}
trap cleanup EXIT

cd "$REPO_ROOT"

APP_VERSION="$(node scripts/version.mjs)"
TAURI_VERSION="$(node scripts/version.mjs --base)"

echo "==> Tax Return 4 All macOS build"
echo "    Repo root : $REPO_ROOT"
echo "    Version   : v$APP_VERSION (bundle: $TAURI_VERSION)"
echo "    Targets   : ${TARGETS[*]}"
echo "    Out dir   : $OUT_DIR"

# Normalize optional notarization env var aliases without modifying the caller's environment.
if [ -z "${APPLE_API_KEY:-}" ] && [ -n "${AC_API_KEY_ID:-}" ]; then
  export APPLE_API_KEY="$AC_API_KEY_ID"
fi
if [ -z "${APPLE_API_ISSUER:-}" ] && [ -n "${AC_API_ISSUER_ID:-}" ]; then
  export APPLE_API_ISSUER="$AC_API_ISSUER_ID"
fi
if [ -z "${APPLE_API_KEY_PATH:-}" ] && [ -n "${AC_API_KEY_PATH:-}" ]; then
  export APPLE_API_KEY_PATH="$AC_API_KEY_PATH"
fi
if [ -z "${APPLE_API_KEY_PATH:-}" ] && [ -n "${AC_API_KEY_P8:-}" ]; then
  KEY_FILE="$(mktemp "${TMPDIR:-/tmp}/t4a-ac-key.XXXXXX.p8")"
  TEMP_FILES+=("$KEY_FILE")
  if [[ "$AC_API_KEY_P8" == *"-----BEGIN"* ]]; then
    printf '%s\n' "$AC_API_KEY_P8" > "$KEY_FILE"
  else
    printf '%s' "$AC_API_KEY_P8" | base64 --decode > "$KEY_FILE"
  fi
  chmod 600 "$KEY_FILE"
  export APPLE_API_KEY_PATH="$KEY_FILE"
fi
if [ -z "${APPLE_PASSWORD:-}" ] && [ -n "${APPLE_APP_SPECIFIC_PASSWORD:-}" ]; then
  export APPLE_PASSWORD="$APPLE_APP_SPECIFIC_PASSWORD"
fi

HAS_SIGNING=0
if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
  HAS_SIGNING=1
else
  warn "APPLE_SIGNING_IDENTITY is not set; building unsigned macOS bundle(s). Hardened runtime flags require a signing certificate."
  unset APPLE_SIGNING_IDENTITY || true
fi

HAS_API_KEY_NOTARY=0
if [ -n "${APPLE_API_KEY:-}" ] && [ -n "${APPLE_API_ISSUER:-}" ] && [ -n "${APPLE_API_KEY_PATH:-}" ]; then
  HAS_API_KEY_NOTARY=1
fi

HAS_APPLE_ID_NOTARY=0
if [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_PASSWORD:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ]; then
  HAS_APPLE_ID_NOTARY=1
fi

if [ "$HAS_SIGNING" -eq 1 ] && [ "$HAS_API_KEY_NOTARY" -eq 1 ]; then
  echo "    Signing   : Developer ID + App Store Connect API notarization"
  unset APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID || true
elif [ "$HAS_SIGNING" -eq 1 ] && [ "$HAS_APPLE_ID_NOTARY" -eq 1 ]; then
  echo "    Signing   : Developer ID + Apple ID notarization"
  unset APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_PATH || true
else
  if [ "$HAS_SIGNING" -eq 1 ]; then
    warn "Signing identity is set, but notarization credentials are incomplete. Building signed without notarization; Gatekeeper will warn until notarized."
  else
    warn "Building without notarization. Gatekeeper will refuse unsigned/unnotarized .dmg downloads until opened manually."
  fi
  # Unset partial notarization variables so Tauri does not fail on half-configured credentials.
  unset APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_PATH || true
fi

# Ensure requested Rust targets are installed.
INSTALLED_TARGETS="$(rustup target list --installed)"
for t in "${TARGETS[@]}"; do
  if ! printf '%s\n' "$INSTALLED_TARGETS" | grep -qx "$t"; then
    echo "==> Adding Rust target $t..."
    rustup target add "$t"
  fi
done

if [ "$SKIP_FRONTEND_BUILD" -eq 0 ]; then
  echo "==> Building SvelteKit frontend..."
  npm --prefix app run build
fi

TMP_CFG="$(mktemp "${TMPDIR:-/tmp}/t4a-tauri-macos.XXXXXX.json")"
TEMP_FILES+=("$TMP_CFG")
node -e 'const fs=require("fs"); fs.writeFileSync(process.argv[1], JSON.stringify({ version: process.argv[2], build: { beforeBuildCommand: "" } }));' "$TMP_CFG" "$TAURI_VERSION"

mkdir -p "$OUT_DIR"

for t in "${TARGETS[@]}"; do
  echo "==> Building Tauri macOS target: $t"
  if [ "$NO_BUNDLE" -eq 1 ]; then
    T4A_APP_VERSION="$APP_VERSION" npm --prefix app exec -- tauri build --target "$t" --no-bundle --config "$TMP_CFG"
    continue
  fi

  T4A_APP_VERSION="$APP_VERSION" npm --prefix app exec -- tauri build --target "$t" --bundles dmg --config "$TMP_CFG"

  BUNDLE_ROOT="$REPO_ROOT/app/src-tauri/target/$t/release/bundle"
  APP_PATH="$(find "$BUNDLE_ROOT/macos" -maxdepth 2 -name '*.app' -print -quit 2>/dev/null || true)"
  if [ -n "$APP_PATH" ]; then
    echo "==> Inspecting signing status for $APP_PATH"
    if command -v codesign >/dev/null 2>&1; then
      codesign --display --verbose=2 "$APP_PATH" 2>&1 || true
    fi
    if command -v spctl >/dev/null 2>&1; then
      echo "==> Gatekeeper assessment for $APP_PATH"
      spctl --assess --type execute --verbose=2 "$APP_PATH" 2>&1 || true
    fi
  else
    warn "No .app bundle found under $BUNDLE_ROOT/macos"
  fi

  DMG_PATH="$(find "$BUNDLE_ROOT/dmg" -maxdepth 1 -name '*.dmg' -print -quit 2>/dev/null || true)"
  if [ -z "$DMG_PATH" ]; then
    echo "Expected .dmg bundle was not found under $BUNDLE_ROOT/dmg" >&2
    exit 1
  fi

  case "$t" in
    aarch64-apple-darwin) ARCH_LABEL="aarch64" ;;
    x86_64-apple-darwin)  ARCH_LABEL="x64" ;;
    *)                    ARCH_LABEL="$t" ;;
  esac

  DEST_DMG="$OUT_DIR/Tax-Return-4-All_${TAURI_VERSION}_${ARCH_LABEL}.dmg"
  cp -f "$DMG_PATH" "$DEST_DMG"
  echo "==> Staged $DEST_DMG"
  if command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$DEST_DMG"
  elif command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$DEST_DMG"
  fi
done

echo "==> macOS build complete."
