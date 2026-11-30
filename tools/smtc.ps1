# Windows' media sessions (what the media keys and the media overlay control), through WinRT.
# Usage: smtc.ps1 list                  every session with its app id, title and state
#        smtc.ps1 toggle|next|previous <part of the app id>   sends that command to the matching session only
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
function Wait-Op($op, [Type]$type) { $t = $asTask.MakeGenericMethod($type).Invoke($null, @($op)); $t.Wait(10000) | Out-Null; return $t.Result }
$null = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
$mgr = Wait-Op ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$sessions = @($mgr.GetSessions())
if ($args[0] -eq 'list') {
    foreach ($s in $sessions) {
        $p = Wait-Op ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
        '{0} | "{1}" by "{2}" | {3}' -f $s.SourceAppUserModelId, $p.Title, $p.Artist, $s.GetPlaybackInfo().PlaybackStatus
    }
    exit 0
}
$want = $args[1].ToLower()
$match = @()
foreach ($s in $sessions) { if ($null -ne $s -and $s.SourceAppUserModelId.ToLower().Contains($want)) { $match += $s } }
if ($match.Count -ne 1) { throw "expected one session matching $($args[1]), found $($match.Count)" }
$s = $match[0]
$op = switch ($args[0]) { 'toggle' { $s.TryTogglePlayPauseAsync() } 'next' { $s.TrySkipNextAsync() } 'previous' { $s.TrySkipPreviousAsync() } default { throw "unknown command $($args[0])" } }
'{0} sent to {1}: {2}' -f $args[0], $s.SourceAppUserModelId, (Wait-Op $op ([bool]))
