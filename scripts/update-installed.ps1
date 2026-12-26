<#
.SYNOPSIS
    Builds Tax Return 4 All (taxreturn4all.exe, without creating an installer) and copies it directly to the installed location.
.DESCRIPTION
    1. Resolves the installed Tax Return 4 All directory from the Windows Uninstall registry keys
       (HKCU/HKLM) or standard Tauri install paths (preferring "Tax Return 4 All" with fallback to
       legacy "taxreturn4all"), unless -InstallDir is specified.
    2. Builds the Tauri release executable (`tauri build --no-bundle`, which runs `beforeBuildCommand`
       to build the SvelteKit frontend once unless -SkipFrontendBuild is specified) unless -SkipBuild is specified.
    3. If -AutoStop is specified, stops any running taxreturn4all.exe process from that install
       directory before overwriting the executable.
    4. Copies taxreturn4all.exe and bundled `forms/` (unless -SkipForms) into the installed
       directory while leaving uninstaller files and any user directories untouched, and verifies
       the SHA-256 hash matches the built binary.
    5. Optionally launches the updated installed executable when -Run is specified.
#>
[CmdletBinding()]
param(
    [string]$InstallDir = "",
    [switch]$AutoStop,
    [switch]$SkipFrontendBuild,
    [switch]$SkipBuild,
    [switch]$SkipForms,
    [switch]$Run
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

function Normalize-FullPath {
    param([AllowEmptyString()][string]$Path = "")
    $clean = $Path.Trim().Trim('"')
    if ([string]::IsNullOrWhiteSpace($clean)) {
        return ""
    }
    return [System.IO.Path]::GetFullPath($clean).TrimEnd('\', '/')
}

function Get-FileSha256Hex {
    param([Parameter(Mandatory = $true)][string]$Path)

    $sha256 = [System.Security.Cryptography.SHA256]::Create()
    try {
        $stream = [System.IO.File]::OpenRead($Path)
        try {
            $hashBytes = $sha256.ComputeHash($stream)
            return ([System.BitConverter]::ToString($hashBytes)).Replace("-", "").ToLowerInvariant()
        } finally {
            $stream.Dispose()
        }
    } finally {
        $sha256.Dispose()
    }
}

function Resolve-InstalledDir {
    param([string]$ExplicitDir)

    if (-not [string]::IsNullOrWhiteSpace($ExplicitDir)) {
        $resolved = Normalize-FullPath $ExplicitDir
        if (-not (Test-Path -LiteralPath $resolved -PathType Container)) {
            throw "Specified install directory does not exist: $resolved"
        }
        return $resolved
    }

    $candidates = New-Object System.Collections.Generic.List[string]
    $regRoots = @(
        "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*",
        "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*",
        "HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*"
    )

    foreach ($namePattern in @("Tax Return 4 All*", "taxreturn4all*")) {
        foreach ($root in $regRoots) {
            $entries = Get-ItemProperty -Path $root -ErrorAction SilentlyContinue |
                Where-Object { $_.DisplayName -like $namePattern }
            foreach ($entry in $entries) {
                if (-not [string]::IsNullOrWhiteSpace($entry.InstallLocation)) {
                    $candidates.Add((Normalize-FullPath $entry.InstallLocation))
                }
                foreach ($prop in @($entry.DisplayIcon, $entry.UninstallString)) {
                    if (-not [string]::IsNullOrWhiteSpace($prop)) {
                        $trimmed = ($prop.Trim() -replace '^"([^"]+)".*$', '$1') -replace ',.*$', ''
                        if (-not [string]::IsNullOrWhiteSpace($trimmed)) {
                            $parent = Split-Path -Parent $trimmed -ErrorAction SilentlyContinue
                            if (-not [string]::IsNullOrWhiteSpace($parent)) {
                                $candidates.Add((Normalize-FullPath $parent))
                            }
                        }
                    }
                }
            }
        }
    }

    foreach ($fallback in @(
        (Join-Path $env:LOCALAPPDATA "Tax Return 4 All"),
        (Join-Path $env:LOCALAPPDATA "Programs\Tax Return 4 All"),
        (Join-Path $env:ProgramFiles "Tax Return 4 All"),
        (Join-Path ${env:ProgramFiles(x86)} "Tax Return 4 All"),
        (Join-Path $env:LOCALAPPDATA "taxreturn4all"),
        (Join-Path $env:LOCALAPPDATA "Programs\taxreturn4all"),
        (Join-Path $env:ProgramFiles "taxreturn4all"),
        (Join-Path ${env:ProgramFiles(x86)} "taxreturn4all")
    )) {
        if (-not [string]::IsNullOrWhiteSpace($fallback)) {
            $candidates.Add((Normalize-FullPath $fallback))
        }
    }

    $seen = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    $unique = New-Object System.Collections.Generic.List[string]
    foreach ($c in $candidates) {
        if (-not [string]::IsNullOrWhiteSpace($c) -and $seen.Add($c)) {
            $unique.Add($c)
        }
    }

    foreach ($dir in $unique) {
        if (Test-Path -LiteralPath (Join-Path $dir "taxreturn4all.exe") -PathType Leaf) {
            return $dir
        }
    }
    foreach ($dir in $unique) {
        if (Test-Path -LiteralPath $dir -PathType Container) {
            return $dir
        }
    }

    throw "Could not locate an installed Tax Return 4 All directory. Install the app once or pass -InstallDir <path>."
}

function Get-RunningInstalledProcesses {
    param([Parameter(Mandatory = $true)][string]$TargetExe)

    $normalizedTarget = Normalize-FullPath $TargetExe
    $matches = New-Object System.Collections.Generic.List[System.Diagnostics.Process]
    $procs = Get-Process -Name "taxreturn4all" -ErrorAction SilentlyContinue
    foreach ($proc in $procs) {
        $procPath = ""
        try {
            if ($proc.Path) {
                $procPath = Normalize-FullPath $proc.Path
            }
        } catch {
            $procPath = ""
        }
        if ([string]::Equals($procPath, $normalizedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
            $matches.Add($proc)
        }
    }
    return $matches
}

function Stop-InstalledProcesses {
    param([Parameter(Mandatory = $true)][string]$TargetExe)

    $running = Get-RunningInstalledProcesses -TargetExe $TargetExe
    if ($running.Count -eq 0) {
        return
    }

    foreach ($proc in $running) {
        Write-Host ("==> AutoStop: closing running taxreturn4all.exe (PID {0})..." -f $proc.Id)
        try {
            if (-not $proc.HasExited) {
                [void]$proc.CloseMainWindow()
            }
        } catch {
            # Ignore window-close errors; force stop below if still alive.
        }
    }

    $deadline = (Get-Date).AddSeconds(3)
    while ((Get-Date) -lt $deadline) {
        $alive = Get-RunningInstalledProcesses -TargetExe $TargetExe
        if ($alive.Count -eq 0) {
            return
        }
        Start-Sleep -Milliseconds 200
    }

    foreach ($proc in (Get-RunningInstalledProcesses -TargetExe $TargetExe)) {
        Write-Host ("==> AutoStop: force stopping taxreturn4all.exe (PID {0})..." -f $proc.Id)
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        try {
            [void]$proc.WaitForExit(5000)
        } catch {
            # Ignore if already exited.
        }
    }
}

$ResolvedInstallDir = Resolve-InstalledDir -ExplicitDir $InstallDir
$DestExe = Join-Path $ResolvedInstallDir "taxreturn4all.exe"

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

Write-Host "==> Tax Return 4 All update-installed"
Write-Host "    Repo root  : $RepoRoot"
Write-Host "    Install dir: $ResolvedInstallDir"
Write-Host "    Version    : v$AppVersion"

$AppDir = Join-Path $RepoRoot "app"
$ReleaseDir = Join-Path $AppDir "src-tauri\target\release"
$SourceExe = Join-Path $ReleaseDir "taxreturn4all.exe"

if (-not $SkipBuild) {
    foreach ($cmd in @("cargo", "node", "npm")) {
        if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) {
            throw "Required tool '$cmd' was not found on PATH."
        }
    }

    $NpmCmd = if (Get-Command "npm.cmd" -ErrorAction SilentlyContinue) { "npm.cmd" } else { "npm" }

    Push-Location $AppDir
    $TempConfigPath = $null
    $PrevAppVersion = $env:T4A_APP_VERSION
    $env:T4A_APP_VERSION = $AppVersion
    try {
        if (-not $SkipFrontendBuild) {
            $EnsureModulesScript = Join-Path $AppDir "scripts\ensure-node-modules.mjs"
            if (Test-Path -LiteralPath $EnsureModulesScript -PathType Leaf) {
                & node $EnsureModulesScript
                if ($LASTEXITCODE -ne 0) {
                    throw "Failed to sync app/node_modules (exit code $LASTEXITCODE)."
                }
            }
        }
        Write-Host "==> Building Tauri desktop release executable (no installer bundle)..."
        $TauriConfig = @{ version = $TauriVersion }
        if ($SkipFrontendBuild) {
            $TauriConfig["build"] = @{ beforeBuildCommand = "" }
        }
        $TempConfigPath = Join-Path ([System.IO.Path]::GetTempPath()) ("t4a-tauri-config-" + [guid]::NewGuid().ToString("N") + ".json")
        [System.IO.File]::WriteAllText($TempConfigPath, ($TauriConfig | ConvertTo-Json -Compress -Depth 4))
        & $NpmCmd exec -- tauri build --no-bundle --config $TempConfigPath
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
}

if (-not (Test-Path -LiteralPath $SourceExe -PathType Leaf)) {
    throw "Expected built executable was not found at $SourceExe"
}

$running = Get-RunningInstalledProcesses -TargetExe $DestExe
if ($running.Count -gt 0) {
    if ($AutoStop) {
        Stop-InstalledProcesses -TargetExe $DestExe
    } else {
        $pids = ($running | ForEach-Object { $_.Id }) -join ", "
        throw "taxreturn4all.exe is currently running from '$DestExe' (PID: $pids). Close it or re-run with -AutoStop."
    }
}

Write-Host "==> Copying taxreturn4all.exe to installed location..."
$copied = $false
$lastCopyError = $null
for ($attempt = 1; $attempt -le 5; $attempt++) {
    try {
        Copy-Item -LiteralPath $SourceExe -Destination $DestExe -Force
        $copied = $true
        break
    } catch {
        $lastCopyError = $_
        if ($attempt -lt 5) {
            Start-Sleep -Milliseconds 300
        }
    }
}
if (-not $copied) {
    throw "Failed to copy '$SourceExe' to '$DestExe': $($lastCopyError.Exception.Message)"
}

if (-not $SkipForms) {
    $DestForms = Join-Path $ResolvedInstallDir "forms"
    if (Test-Path -LiteralPath $DestForms) {
        Remove-Item -LiteralPath $DestForms -Recurse -Force
    }
    $ReleaseForms = Join-Path $ReleaseDir "forms"
    if (Test-Path -LiteralPath $ReleaseForms -PathType Container) {
        Copy-Item -LiteralPath $ReleaseForms -Destination $DestForms -Recurse -Force
    } else {
        $Forms2025Dest = Join-Path $DestForms "2025"
        $FormsOfficialDest = Join-Path $DestForms "official\2025"
        New-Item -ItemType Directory -Force -Path $Forms2025Dest, $FormsOfficialDest | Out-Null
        Copy-Item -Force (Join-Path $RepoRoot "forms\2025\*") $Forms2025Dest
        Copy-Item -Force (Join-Path $RepoRoot "forms\official\2025\*") $FormsOfficialDest
    }
}

$SourceHash = Get-FileSha256Hex -Path $SourceExe
$DestHash = Get-FileSha256Hex -Path $DestExe
if ($SourceHash -ne $DestHash) {
    throw "SHA-256 verification failed after copy: source=$SourceHash dest=$DestHash"
}

$ExeInfo = Get-Item -LiteralPath $DestExe
Write-Host ""
Write-Host "==> Updated installed executable:"
Write-Host ("    Executable : {0} ({1:N2} MB)" -f $DestExe, ($ExeInfo.Length / 1MB))
Write-Host ("    SHA-256    : {0}" -f $DestHash)

if ($Run) {
    Write-Host "==> Launching installed taxreturn4all.exe..."
    $Psi = New-Object System.Diagnostics.ProcessStartInfo
    $Psi.FileName = $DestExe
    $Psi.WorkingDirectory = $ResolvedInstallDir
    $Psi.UseShellExecute = $false
    [System.Diagnostics.Process]::Start($Psi) | Out-Null
}
