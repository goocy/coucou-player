# Runs cargo for the app (environment from msvc-env.ps1, build output outside the sync folder).
# Usage: .\cargo.ps1 build --release   |   .\cargo.ps1 run --release --bin coucou-player
. (Join-Path $PSScriptRoot 'msvc-env.ps1')
$manifest = Join-Path $PSScriptRoot 'src-tauri\Cargo.toml'
$sub = $args[0]
$rest = @()
if ($args.Count -gt 1) { $rest = $args[1..($args.Count - 1)] }
& cargo $sub --manifest-path $manifest @rest
exit $LASTEXITCODE
