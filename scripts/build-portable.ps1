param(
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot

# Ensure Cargo bin is on PATH
$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path $CargoBin) {
    $env:PATH = "$CargoBin;$env:PATH"
}

# Ensure MSVC linker (link.exe) environment is loaded for Visual Studio 2022 / 2026
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
    $vcvarsCandidates = @(
        "C:\Program Files\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\18\Professional\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
    )
    $vcvars = $vcvarsCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($vcvars) {
        Write-Host "Initializing Visual Studio MSVC build environment..." -ForegroundColor DarkCyan
        $envLines = cmd /c "`"$vcvars`" && set"
        foreach ($line in $envLines) {
            if ($line -match '^([^=]+)=(.*)$') {
                [System.Environment]::SetEnvironmentVariable($matches[1], $matches[2], 'Process')
            }
        }
        $env:PATH = "$CargoBin;$env:PATH"
    }
}

if (-not $SkipBuild) {
    Write-Host "Building StreamForge frontend and standalone release binary..." -ForegroundColor Cyan
    npm run build
    if ($LASTEXITCODE -ne 0) {
        throw "Frontend build failed with exit code $LASTEXITCODE"
    }
    Push-Location (Join-Path $ProjectRoot "src-tauri")
    try {
        cargo build --release --features custom-protocol
        if ($LASTEXITCODE -ne 0) {
            throw "Rust release build failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

$ReleaseExe = Join-Path $ProjectRoot "src-tauri\target\release\streamforge.exe"
if (-not (Test-Path $ReleaseExe)) {
    throw "Release executable not found at $ReleaseExe"
}

$OutRoot = Join-Path $ProjectRoot "dist-portable"
$PortableDir = Join-Path $OutRoot "StreamForge-Portable-win64"
$ZipPath = Join-Path $OutRoot "StreamForge-Portable-win64.zip"

if (Test-Path $PortableDir) { Remove-Item $PortableDir -Recurse -Force }
if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
New-Item -ItemType Directory -Path $PortableDir -Force | Out-Null

Copy-Item $ReleaseExe (Join-Path $PortableDir "StreamForge.exe")

@"
StreamForge — Windows 11 Web Video Downloader & Encoder (Portable)
==================================================================
1. Double-click StreamForge.exe to launch.
2. On first run, open "Settings & Engines" to verify or one-click install/update
   yt-dlp, FFmpeg, and aria2c (or use your existing PATH installations).
3. App data, persistent login browser session, and queues are stored in:
   %LOCALAPPDATA%\StreamForge
"@ | Set-Content (Join-Path $PortableDir "README.txt") -Encoding UTF8

Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($PortableDir, $ZipPath)

Write-Host ""
Write-Host "Portable bundle ready:" -ForegroundColor Green
Write-Host "  Folder : $PortableDir"
Write-Host "  ZIP    : $ZipPath"
$BundleDir = Join-Path $ProjectRoot "src-tauri\target\release\bundle"
if (Test-Path $BundleDir) {
    Write-Host "  Installers (NSIS/MSI): $BundleDir"
}
