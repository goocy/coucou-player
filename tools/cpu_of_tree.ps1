# CPU used by a process and all its descendants over a number of seconds, in percent of one core.
# Usage: cpu_of_tree.ps1 <process name> <seconds>
$ErrorActionPreference = 'Stop'
$name = $args[0]; $seconds = [double]$args[1]
$root = Get-Process $name
if (@($root).Count -ne 1) { throw "expected one $name process, found $(@($root).Count)" }
function Get-Tree($rootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
    $ids = @($rootId); $grew = $true
    while ($grew) {
        $grew = $false
        foreach ($p in $all) { if ($ids -contains $p.ParentProcessId -and -not ($ids -contains $p.ProcessId)) { $ids += $p.ProcessId; $grew = $true } }
    }
    return $ids
}
$ids = Get-Tree $root.Id
function Get-Cpu($ids) { $t = @{}; foreach ($i in $ids) { $p = Get-Process -Id $i -ErrorAction Stop; $t[$i] = @($p.ProcessName, $p.TotalProcessorTime.TotalSeconds) }; return $t }
$a = Get-Cpu $ids
Start-Sleep -Milliseconds ([int]($seconds * 1000))
$b = Get-Cpu $ids
$total = 0
foreach ($i in $ids) {
    $d = $b[$i][1] - $a[$i][1]; $total += $d
    '{0,-22} pid {1,6}: {2,6:N1} % of one core' -f $b[$i][0], $i, ($d / $seconds * 100)
}
'TOTAL {0} processes: {1:N1} % of one core' -f $ids.Count, ($total / $seconds * 100)
