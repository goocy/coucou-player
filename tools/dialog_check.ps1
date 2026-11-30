# Lists the top-level windows of the app process, and with "close" closes every one except the main window.
# Usage: dialog_check.ps1 list|close
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$proc = Get-Process coucou-player
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $proc.Id)
$root = [System.Windows.Automation.AutomationElement]::RootElement
$wins = $root.FindAll([System.Windows.Automation.TreeScope]::Children, $cond)
foreach ($w in $wins) { 'top-level window: "{0}" class {1}' -f $w.Current.Name, $w.Current.ClassName }
# a folder dialog is owned by the main window, so it may sit under it rather than at the top level
$main = $wins | Where-Object { $_.Current.Name -eq 'Coucou player' } | Select-Object -First 1
$dialogs = @($main.FindAll([System.Windows.Automation.TreeScope]::Children, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Window))))
$dialogs += @($wins | Where-Object { $_.Current.ClassName -eq '#32770' })   # the standard dialog class; Tao's hidden event window is not one
foreach ($d in $dialogs) { 'dialog: "{0}" class {1}' -f $d.Current.Name, $d.Current.ClassName }
if ($args[0] -eq 'close') {
    foreach ($d in $dialogs) { $d.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close(); 'closed "{0}"' -f $d.Current.Name }
}
