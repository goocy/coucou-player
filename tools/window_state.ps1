# Minimises or restores the app's main window. Usage: window_state.ps1 min|restore
$ErrorActionPreference = 'Stop'
Add-Type -Namespace Win -Name User32 -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr hWnd, int nCmdShow);'
$p = Get-Process coucou-player
if ($p.MainWindowHandle -eq 0) { throw 'the app has no main window handle' }
$cmd = switch ($args[0]) { 'min' { 6 } 'restore' { 9 } default { throw "unknown state $($args[0])" } }
[Win.User32]::ShowWindow($p.MainWindowHandle, $cmd) | Out-Null
"window $($args[0])"
