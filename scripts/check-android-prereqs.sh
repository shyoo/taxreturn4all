#!/usr/bin/env bash
set -euo pipefail

missing=0
echo "=== Tax Return 4 All Android Target Prerequisite Check ==="

# 1. JDK 17+
javac_bin=""
if [[ -n "${JAVA_HOME:-}" && -x "${JAVA_HOME}/bin/javac" ]]; then
  javac_bin="${JAVA_HOME}/bin/javac"
elif command -v javac >/dev/null 2>&1; then
  javac_bin="$(command -v javac)"
fi

if [[ -z "${javac_bin}" ]]; then
  echo "[MISSING] JDK 17+: JAVA_HOME not set and javac not found on PATH."
  missing=$((missing + 1))
else
  ver_out="$("${javac_bin}" -version 2>&1 || true)"
  major="$(echo "${ver_out}" | sed -nE 's/.*javac[[:space:]]+([0-9]+).*/\1/p')"
  if [[ -n "${major}" && "${major}" -ge 17 ]]; then
    echo "[OK]      JDK ${major} (${javac_bin})"
  else
    echo "[MISSING] JDK 17+ required (saw: ${ver_out})"
    missing=$((missing + 1))
  fi
fi

# 2. ANDROID_HOME
android_home="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [[ -z "${android_home}" || ! -d "${android_home}" ]]; then
  echo "[MISSING] ANDROID_HOME (or ANDROID_SDK_ROOT) is not set or does not exist."
  missing=$((missing + 1))
else
  echo "[OK]      ANDROID_HOME=${android_home}"
  for sub in platform-tools build-tools; do
    if [[ -d "${android_home}/${sub}" ]]; then
      echo "[OK]      Android SDK ${sub} present"
    else
      echo "[MISSING] Android SDK ${sub} missing under ${android_home}"
      missing=$((missing + 1))
    fi
  done
fi

# 3. NDK_HOME
ndk_home="${NDK_HOME:-${ANDROID_NDK_HOME:-}}"
if [[ -z "${ndk_home}" || ! -d "${ndk_home}" ]]; then
  echo "[MISSING] NDK_HOME (or ANDROID_NDK_HOME) not found."
  missing=$((missing + 1))
else
  echo "[OK]      NDK_HOME=${ndk_home}"
fi

# 4. Rust Android targets
installed_targets="$(rustup target list --installed 2>/dev/null || true)"
for target in aarch64-linux-android armv7-linux-androideabi x86_64-linux-android; do
  if grep -qx "${target}" <<<"${installed_targets}"; then
    echo "[OK]      rustup target ${target}"
  else
    echo "[MISSING] rustup target ${target} (run: rustup target add ${target})"
    missing=$((missing + 1))
  fi
done

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/.." && pwd)"
if [[ -d "${repo_root}/app/src-tauri/gen/android" ]]; then
  echo "[OK]      Tauri Android project generated at app/src-tauri/gen/android"
else
  echo "[INFO]    app/src-tauri/gen/android not initialized yet (run: cd app && npx tauri android init)"
fi

if [[ "${missing}" -gt 0 ]]; then
  echo ""
  echo "Missing ${missing} Android build prerequisite(s). See docs/MOBILE.md."
  exit 1
fi

echo ""
echo "All Android build prerequisites look ready."
