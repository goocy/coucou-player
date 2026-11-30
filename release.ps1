# Builds the portable app (one exe, no installer) with the Tauri CLI and writes the exe and a zip beside it into $OutDir (default: dist/).
# The exe keeps its data where an installed copy would (%LOCALAPPDATA%\local.coucou.player), so it can be started from any folder and finds the library of earlier versions.
# Needs the Tauri CLI (cargo install tauri-cli --version "^2" --locked, run after dot-sourcing msvc-env.ps1); a plain cargo build would lack the custom-protocol feature that serves the page from inside the exe.
# Usage: .\release.ps1 [-OutDir <path>]
param([string]$OutDir = (Join-Path $PSScriptRoot 'dist'))
. (Join-Path $PSScriptRoot 'msvc-env.ps1')
Push-Location (Join-Path $PSScriptRoot 'src-tauri')
try {
    & cargo tauri build --no-bundle
    if ($LASTEXITCODE -ne 0) { throw "tauri build failed with exit code $LASTEXITCODE" }
} finally { Pop-Location }
$conf = Get-Content (Join-Path $PSScriptRoot 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json
$version = $conf.version
$built = Get-Item (Join-Path $env:CARGO_TARGET_DIR 'release\coucou-player.exe')
$builtVersion = $built.VersionInfo.ProductVersion
if ($builtVersion -ne $version) { throw "the built exe reports version $builtVersion, tauri.conf.json says $version" }
New-Item -ItemType Directory -Force $OutDir | Out-Null
$target = Join-Path $OutDir "Coucou player $version.exe"
if (Test-Path $target) { throw "$target exists already; a release is written once, so raise the version first" }
Copy-Item $built.FullName $target
# Package a compressed zip beside the bare exe for easier sharing.
$zipPath = Join-Path $OutDir "Coucou player $version.zip"
if (Test-Path $zipPath) { throw "$zipPath exists already; a release is written once, so raise the version first" }
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::Open($zipPath, 'Create')
try {
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $target, "Coucou player $version.exe", 'Optimal') | Out-Null
} finally { $zip.Dispose() }
Get-Item $target, $zipPath | Select-Object Name, Length
