# Sets up the current PowerShell for building: Rust from rustup (CARGO_HOME and RUSTUP_HOME read from the user
# environment, so a shell started before Rust was installed still finds it), the environment of a Visual Studio whose
# C++ tools include the desktop x64 libraries, and the build output outside the synced folder.
# Dot-source it:  . .\msvc-env.ps1
$ErrorActionPreference = 'Stop'
$defaults = @{
    CARGO_HOME  = Join-Path $env:USERPROFILE '.cargo'
    RUSTUP_HOME = Join-Path $env:USERPROFILE '.rustup'
}
foreach ($name in 'CARGO_HOME', 'RUSTUP_HOME') {
    $value = [Environment]::GetEnvironmentVariable($name, 'Process')
    if ([string]::IsNullOrEmpty($value)) { $value = [Environment]::GetEnvironmentVariable($name, 'User') }
    if ([string]::IsNullOrEmpty($value) -and (Test-Path $defaults[$name])) { $value = $defaults[$name] }
    if ([string]::IsNullOrEmpty($value)) { throw "$name is not set and $($defaults[$name]) does not exist; install Rust with rustup first" }
    Set-Item "env:$name" $value
}
if (-not (Test-Path (Join-Path $env:CARGO_HOME 'bin\cargo.exe'))) { throw "cargo not found in $env:CARGO_HOME\bin" }
# Select a Visual Studio installation that has the desktop x64 C++ libraries (skipping installs that only carry onecore).
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath |
    Where-Object { Test-Path (Join-Path $_ 'VC\Auxiliary\Build\vcvars64.bat') } |
    Where-Object { (Get-ChildItem -Recurse -Filter msvcrt.lib (Join-Path $_ 'VC\Tools\MSVC') | Where-Object { $_.FullName.EndsWith('lib\x64\msvcrt.lib') }).Count -gt 0 } |
    Select-Object -First 1
if ($null -eq $vs) { throw 'no Visual Studio with the x64 C++ desktop libraries found' }
$vcvars = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
foreach ($line in (& cmd /c "`"$vcvars`" >nul && set")) {
    $eq = $line.IndexOf('=')
    if ($eq -gt 0) { Set-Item ("env:" + $line.Substring(0, $eq)) $line.Substring($eq + 1) }
}
$env:PATH = (Join-Path $env:CARGO_HOME 'bin') + ';' + $env:PATH
if ([string]::IsNullOrEmpty($env:CARGO_TARGET_DIR)) {
    $env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'CoucouPlayer\build\target'
}
