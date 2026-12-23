<#
.SYNOPSIS
Checks Android SDK, NDK, Java JDK (17+), and Rust Android target prerequisites for `npx tauri android init/build`.
Exits non-zero if any required tool is missing, without downloading or modifying host SDKs.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Continue'
$missing = [System.Collections.Generic.List[string]]::new()

Write-Host "=== Tax Return 4 All Android Target Prerequisite Check ==="

# 1. Java JDK 17+
$javaHome = $env:JAVA_HOME
$javacCmd = if ($javaHome -and (Test-Path (Join-Path $javaHome 'bin\javac.exe'))) {
    Join-Path $javaHome 'bin\javac.exe'
} else {
    (Get-Command javac -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source)
}

if (-not $javacCmd) {
    Write-Host "[MISSING] JDK 17+: JAVA_HOME not set and javac not found on PATH."
    $missing.Add("JDK 17+ (JAVA_HOME / javac)")
} else {
    $verOut = & $javacCmd -version 2>&1 | Out-String
    if ($verOut -match 'javac\s+(\d+)') {
        $major = [int]$Matches[1]
        if ($major -ge 17) {
            Write-Host "[OK]      JDK $major ($javacCmd)"
        } else {
            Write-Host "[MISSING] JDK 17+ required, found JDK $major ($javacCmd)."
            $missing.Add("JDK 17+ (found $major)")
        }
    } else {
        Write-Host "[WARN]    Could not parse javac version from: $($verOut.Trim())"
        $missing.Add("JDK 17+ version verification")
    }
}

# 2. ANDROID_HOME
$androidHome = $env:ANDROID_HOME
if (-not $androidHome) { $androidHome = $env:ANDROID_SDK_ROOT }
if (-not $androidHome -or -not (Test-Path $androidHome)) {
    Write-Host "[MISSING] ANDROID_HOME (or ANDROID_SDK_ROOT) is not set or directory does not exist."
    $missing.Add("ANDROID_HOME / Android SDK")
} else {
    Write-Host "[OK]      ANDROID_HOME=$androidHome"
    foreach ($sub in @('platform-tools', 'build-tools')) {
        $p = Join-Path $androidHome $sub
        if (Test-Path $p) {
            Write-Host "[OK]      Android SDK $sub present"
        } else {
            Write-Host "[MISSING] Android SDK $sub missing under $androidHome"
            $missing.Add("Android SDK $sub")
        }
    }
}

# 3. NDK_HOME
$ndkHome = $env:NDK_HOME
if (-not $ndkHome) { $ndkHome = $env:ANDROID_NDK_HOME }
if (-not $ndkHome -and $androidHome -and (Test-Path (Join-Path $androidHome 'ndk'))) {
    $cand = Get-ChildItem (Join-Path $androidHome 'ndk') -Directory -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending | Select-Object -First 1
    if ($cand) { $ndkHome = $cand.FullName }
}
if (-not $ndkHome -or -not (Test-Path $ndkHome)) {
    Write-Host "[MISSING] NDK_HOME (or ANDROID_NDK_HOME) not found."
    $missing.Add("Android NDK (NDK_HOME)")
} else {
    Write-Host "[OK]      NDK_HOME=$ndkHome"
}

# 4. Rust Android targets
$installedTargets = (& rustup target list --installed 2>$null) -split "`r?`n" | ForEach-Object { $_.Trim() }
foreach ($t in @('aarch64-linux-android', 'armv7-linux-androideabi', 'x86_64-linux-android')) {
    if ($installedTargets -contains $t) {
        Write-Host "[OK]      rustup target $t"
    } else {
        Write-Host "[MISSING] rustup target $t (install via: rustup target add $t)"
        $missing.Add("rustup target $t")
    }
}

# 5. Generated Android Gradle project
$repoRoot = Resolve-Path (Join-Path $PSScriptRoot '..')
$genAndroid = Join-Path $repoRoot 'app\src-tauri\gen\android'
if (Test-Path $genAndroid) {
    Write-Host "[OK]      Tauri Android project generated at app/src-tauri/gen/android"
} else {
    Write-Host "[INFO]    app/src-tauri/gen/android not initialized yet (run: cd app && npx tauri android init)"
}

if ($missing.Count -gt 0) {
    Write-Host "`nMissing $($missing.Count) Android build prerequisite(s)."
    Write-Host "See docs/MOBILE.md for installation and initialization steps."
    exit 1
}

Write-Host "`nAll Android build prerequisites look ready."
exit 0
