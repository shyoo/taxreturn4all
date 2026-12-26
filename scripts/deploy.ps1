<#
.SYNOPSIS
    Builds and stages Tax Return 4 All (taxreturn4all.exe) into a standalone portable folder and optionally launches it.
.DESCRIPTION
    1. Builds the SvelteKit frontend (`npm --prefix app run build`) unless `-SkipFrontendBuild`.
    2. Builds the Tauri desktop binary (`tauri build --no-bundle`, or full installers with `-Installer`).
    3. Stages `taxreturn4all.exe`, bundled `forms/`, and locally cached state PDFs (if available)
       into `-OutDir` (defaults to `<repo>\dist\Tax Return 4 All`) along with `Run-TaxReturn4All.cmd`.
    4. Launches `taxreturn4all.exe` unless `-NoRun` is specified.
#>
[CmdletBinding()]
param(
    [string]$OutDir = "",
    [switch]$Installer,
    [switch]$NoRun,
    [switch]$SkipFrontendBuild,
    [switch]$Clean,
    [switch]$SkipCachedStatePdfs
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $RepoRoot "dist\Tax Return 4 All"
} else {
    $OutDir = [System.IO.Path]::GetFullPath($OutDir)
}

$AppVersion = "0.1.1"
$TauriVersion = "0.1.1"
if (Get-Command "node" -ErrorAction SilentlyContinue) {
    $VersionScript = Join-Path $RepoRoot "scripts\version.mjs"
    if (Test-Path -LiteralPath $VersionScript -PathType Leaf) {
        Push-Location $RepoRoot
        try {
            $resolvedFull = (& node $VersionScript 2>$null | Select-Object -First 1)
            if ($LASTEXITCODE -eq 0 -and -not [string]::IsNullOrWhiteSpace($resolvedFull)) {
                $AppVersion = $resolvedFull.Trim()
            }
            $resolvedBase = (& node $VersionScript --base 2>$null | Select-Object -First 1)
            if ($LASTEXITCODE -eq 0 -and -not [string]::IsNullOrWhiteSpace($resolvedBase)) {
                $TauriVersion = $resolvedBase.Trim()
            }
        } finally {
            Pop-Location
        }
    }
}

Write-Host "==> Tax Return 4 All deploy"
Write-Host "    Repo root : $RepoRoot"
Write-Host "    Output dir: $OutDir"
Write-Host "    Version   : v$AppVersion"

# Verify required toolchain binaries
foreach ($cmd in @("cargo", "node", "npm")) {
    if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) {
        throw "Required tool '$cmd' was not found on PATH."
    }
}

# Check Microsoft Edge WebView2 Runtime presence on Windows
if ($env:OS -eq "Windows_NT") {
    $wv2Guid = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    $wv2Keys = @(
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$wv2Guid",
        "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$wv2Guid",
        "HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$wv2Guid"
    )
    $hasWebView2 = $false
    foreach ($k in $wv2Keys) {
        if (Test-Path $k) {
            $pv = (Get-ItemProperty -Path $k -ErrorAction SilentlyContinue).pv
            if (-not [string]::IsNullOrWhiteSpace($pv) -and $pv -ne "0.0.0.0") {
                $hasWebView2 = $true
                break
            }
        }
    }
    if (-not $hasWebView2) {
        Write-Warning "Microsoft Edge WebView2 Runtime was not detected in the registry. Download Evergreen Bootstrapper from https://developer.microsoft.com/en-us/microsoft-edge/webview2/ before launching the app."
    }
}

$AppDir = Join-Path $RepoRoot "app"
$NpmCmd = if (Get-Command "npm.cmd" -ErrorAction SilentlyContinue) { "npm.cmd" } else { "npm" }

Push-Location $AppDir
$TempConfigPath = $null
$PrevAppVersion = $env:T4A_APP_VERSION
$env:T4A_APP_VERSION = $AppVersion
try {
    if (-not $SkipFrontendBuild) {
        Write-Host "==> Building SvelteKit frontend..."
        & $NpmCmd run build
        if ($LASTEXITCODE -ne 0) {
            throw "Frontend build failed with exit code $LASTEXITCODE."
        }
    }

    Write-Host "==> Building Tauri desktop release binary..."
    $TauriConfig = @{ version = $TauriVersion }
    $TempConfigPath = Join-Path ([System.IO.Path]::GetTempPath()) ("t4a-tauri-config-" + [guid]::NewGuid().ToString("N") + ".json")
    [System.IO.File]::WriteAllText($TempConfigPath, ($TauriConfig | ConvertTo-Json -Compress -Depth 4))
    if ($Installer) {
        & $NpmCmd exec -- tauri build --config $TempConfigPath
    } else {
        & $NpmCmd exec -- tauri build --no-bundle --config $TempConfigPath
    }
    if ($LASTEXITCODE -ne 0) {
        throw "Tauri build failed with exit code $LASTEXITCODE."
    }
} finally {
    if ($null -eq $PrevAppVersion) {
        Remove-Item Env:T4A_APP_VERSION -ErrorAction SilentlyContinue
    } else {
        $env:T4A_APP_VERSION = $PrevAppVersion
    }
    if ($TempConfigPath -and (Test-Path -LiteralPath $TempConfigPath)) {
        Remove-Item -LiteralPath $TempConfigPath -Force -ErrorAction SilentlyContinue
    }
    Pop-Location
}

$ReleaseDir = Join-Path $AppDir "src-tauri\target\release"
$SourceExe = Join-Path $ReleaseDir "taxreturn4all.exe"
if (-not (Test-Path $SourceExe)) {
    throw "Expected built executable was not found at $SourceExe"
}

if ($Clean -and (Test-Path $OutDir)) {
    Write-Host "==> Cleaning existing output directory..."
    Remove-Item -Recurse -Force $OutDir
}
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Write-Host "==> Staging portable application bundle..."
$DestExe = Join-Path $OutDir "taxreturn4all.exe"
Copy-Item -Force $SourceExe $DestExe

$DestForms = Join-Path $OutDir "forms"
if (Test-Path $DestForms) {
    Remove-Item -Recurse -Force $DestForms
}
$ReleaseForms = Join-Path $ReleaseDir "forms"
if (Test-Path $ReleaseForms) {
    Copy-Item -Recurse -Force $ReleaseForms $DestForms
} else {
    $Forms2025Dest = Join-Path $DestForms "2025"
    $FormsOfficialDest = Join-Path $DestForms "official\2025"
    New-Item -ItemType Directory -Force -Path $Forms2025Dest, $FormsOfficialDest | Out-Null
    Copy-Item -Force (Join-Path $RepoRoot "forms\2025\*") $Forms2025Dest
    Copy-Item -Force (Join-Path $RepoRoot "forms\official\2025\*") $FormsOfficialDest
}

$CachedPdfCount = 0
if (-not $SkipCachedStatePdfs) {
    $SourceCacheDir = if (-not [string]::IsNullOrWhiteSpace($env:T4A_CACHE_DIR) -and (Test-Path $env:T4A_CACHE_DIR)) {
        $env:T4A_CACHE_DIR
    } else {
        Join-Path $RepoRoot "research\cache"
    }
    if (Test-Path $SourceCacheDir) {
        $DestCacheDir = Join-Path $OutDir "research\cache"
        New-Item -ItemType Directory -Force -Path $DestCacheDir | Out-Null
        $FieldMaps = Get-ChildItem -Path (Join-Path $DestForms "2025") -Filter "*.fields.toml" -ErrorAction SilentlyContinue
        foreach ($fm in $FieldMaps) {
            $match = Select-String -Path $fm.FullName -Pattern '^\s*pdf\s*=\s*"research/cache/([^"]+)"' | Select-Object -First 1
            if ($match) {
                $rel = $match.Matches[0].Groups[1].Value.Replace('/', '\')
                $srcPdf = Join-Path $SourceCacheDir $rel
                if (Test-Path $srcPdf) {
                    $dstPdf = Join-Path $DestCacheDir $rel
                    $dstParent = Split-Path -Parent $dstPdf
                    if (-not (Test-Path $dstParent)) {
                        New-Item -ItemType Directory -Force -Path $dstParent | Out-Null
                    }
                    Copy-Item -Force $srcPdf $dstPdf
                    $CachedPdfCount++
                }
            }
        }
    }
}

$LauncherPath = Join-Path $OutDir "Run-TaxReturn4All.cmd"
$LauncherBody = @(
    "@echo off",
    "setlocal",
    "if exist ""%~dp0research\cache"" set ""T4A_CACHE_DIR=%~dp0research\cache""",
    "start """" ""%~dp0taxreturn4all.exe"" %*"
) -join "`r`n"
Set-Content -Path $LauncherPath -Value ($LauncherBody + "`r`n") -Encoding Ascii

$ExeInfo = Get-Item $DestExe
$Sha256 = (Get-FileHash -Path $DestExe -Algorithm SHA256).Hash.ToLowerInvariant()
$FormMapCount = (Get-ChildItem -Path (Join-Path $DestForms "2025") -Filter "*.fields.toml" -ErrorAction SilentlyContinue).Count

Write-Host ""
Write-Host "==> Staged successfully:"
Write-Host ("    Executable : {0} ({1:N2} MB)" -f $DestExe, ($ExeInfo.Length / 1MB))
Write-Host ("    SHA-256    : {0}" -f $Sha256)
Write-Host ("    Launcher   : {0}" -f $LauncherPath)
Write-Host ("    Form maps  : {0}" -f $FormMapCount)
Write-Host ("    State PDFs : {0}" -f $CachedPdfCount)

if ($Installer) {
    $BundleDir = Join-Path $ReleaseDir "bundle"
    if (Test-Path $BundleDir) {
        $Installers = Get-ChildItem -Recurse -Path $BundleDir -File | Where-Object { $_.Extension -in @(".exe", ".msi") }
        if ($Installers) {
            Write-Host "    Installers :"
            foreach ($inst in $Installers) {
                Write-Host ("      - {0}" -f $inst.FullName)
            }
        }
    }
}

if (-not $NoRun) {
    Write-Host "==> Launching taxreturn4all.exe..."
    $DestCache = Join-Path $OutDir "research\cache"
    $Psi = New-Object System.Diagnostics.ProcessStartInfo
    $Psi.FileName = $DestExe
    $Psi.WorkingDirectory = $OutDir
    $Psi.UseShellExecute = $false
    if (Test-Path $DestCache) {
        $Psi.EnvironmentVariables["T4A_CACHE_DIR"] = $DestCache
    }
    [System.Diagnostics.Process]::Start($Psi) | Out-Null
}
