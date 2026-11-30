# Waits until the app's page answers on its DevTools port and shows its library. Usage: wait_ready.ps1 -Port <port> [-Python <python path>]
param(
    [Parameter(Mandatory)][int]$Port,
    [string]$Python = 'python'
)
$ErrorActionPreference = 'Stop'
$cdp = Join-Path $PSScriptRoot 'cdp.py'
$sw = [Diagnostics.Stopwatch]::StartNew()
while ($sw.Elapsed.TotalSeconds -lt 60) {
    Start-Sleep -Milliseconds 300
    $r = & $Python $cdp $Port eval "typeof state !== 'undefined' && state !== null && document.querySelectorAll('.area').length > 0" 2>$null
    if ($r -eq 'true') { 'ready after {0:N1} s' -f $sw.Elapsed.TotalSeconds; exit 0 }
}
throw 'the app was not ready within 60 s'
