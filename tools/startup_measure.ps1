# Starts the app with its DevTools port and measures the time from launch until the first redraw, then the memory
# of the app's process tree. Usage: startup_measure.ps1 -Port <port> [-Python <python path>]
param(
    [Parameter(Mandatory)][int]$Port,
    [string]$Python = 'python'
)
$ErrorActionPreference = 'Stop'
$cdp = Join-Path $PSScriptRoot 'cdp.py'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port"
$sw = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -PassThru "$env:LOCALAPPDATA\CoucouPlayer\build\target\release\coucou-player.exe"
$ready = $false
while (-not $ready -and $sw.Elapsed.TotalSeconds -lt 60) {
    Start-Sleep -Milliseconds 100
    try { $r = & $Python $cdp $Port eval "state !== null && document.querySelectorAll('.area').length > 0" 2>$null; if ($r -eq 'true') { $ready = $true } } catch { }
}
if (-not $ready) { throw 'the app did not show its library within 60 s' }
'launch to first redraw (as seen through DevTools, includes polling): {0:N2} s' -f $sw.Elapsed.TotalSeconds
& $Python $cdp $Port eval "JSON.stringify(window.coucouTimings)"
Start-Sleep 3
$all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, WorkingSetSize, PrivatePageCount
$ids = @($p.Id); $grew = $true
while ($grew) { $grew = $false; foreach ($x in $all) { if ($ids -contains $x.ParentProcessId -and -not ($ids -contains $x.ProcessId)) { $ids += $x.ProcessId; $grew = $true } } }
$tree = $all | Where-Object { $ids -contains $_.ProcessId }
foreach ($x in $tree) { '{0,-22} {1,8:N0} MB working set, {2,8:N0} MB private' -f $x.Name, ($x.WorkingSetSize / 1MB), ($x.PrivatePageCount / 1MB) }
'TOTAL {0} processes: {1:N0} MB working set, {2:N0} MB private' -f $tree.Count, (($tree | Measure-Object WorkingSetSize -Sum).Sum / 1MB), (($tree | Measure-Object PrivatePageCount -Sum).Sum / 1MB)
