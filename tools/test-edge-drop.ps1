<#
  End-to-end test of "drag a file from Explorer onto an active screen edge".
  It opens a real Explorer window on a scratch folder, drives the mouse with synthetic input
  (UI Automation locates the file) and checks that the file appears in the portable config.
  The user's real configuration is not touched. NOTE: this moves the real mouse pointer for
  ~5 seconds and presses the left button on the Explorer file icon - do not use the mouse meanwhile.

  Usage:  pwsh tools\test-edge-drop.ps1 [-Exe path] [-EdgeX 1916] [-EdgeY 300]
  (-EdgeX/-EdgeY must be inside an active edge strip of the primary monitor: the test config
   assigns right-top, i.e. the right edge, upper half.)

  Lessons learned (also in Docs\Technical-details.md):
   * the strips only exist while the left button is held for > ~250 ms, so the drag must be slow;
   * a hand-made .NET drag source is NOT a valid test (cross-process OLE did not work with it),
     a real Explorer drag is;
   * PowerShell is DPI-unaware: coordinates from UIA and SetCursorPos can disagree if Explorer
     is moved/resized - leave the Explorer window where it opens.
#>
param(
    [string]$Exe = "$PSScriptRoot\..\target\release\RunIt-NG.exe",
    [int]$EdgeX = 1916,
    [int]$EdgeY = 300
)
$ErrorActionPreference = 'Stop'
$work = Join-Path ([IO.Path]::GetTempPath()) "runitng-drop-$PID"
$files = Join-Path $work 'files'
New-Item -ItemType Directory $work, $files -Force | Out-Null
Copy-Item $Exe "$work\RunIt-NG.exe"
Set-Content "$files\dropme_test.txt" 'x'
@'
[options]
drop_to_add = true
[[sets]]
name = "t"
[[sets.items]]
kind = "program"
title = "Notepad"
path = "notepad.exe"
[regions]
right-top = 0
right-bottom = 0
'@ | Set-Content "$work\config.toml" -Encoding utf8

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -Name Mouse -Namespace RunItNG -MemberDefinition @'
[DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint d, UIntPtr e);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
'@

function Find-ExplorerWindow {
    $root = [System.Windows.Automation.AutomationElement]::RootElement
    foreach ($w in $root.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)) {
        if ($w.Current.Name -like '*files*' -and $w.Current.ClassName -eq 'CabinetWClass') { return $w }
    }
}

$app = Start-Process "$work\RunIt-NG.exe" -PassThru
Start-Process explorer.exe $files
try {
    $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'dropme_test.txt')
    $item = $null
    for ($try = 0; $try -lt 30 -and -not $item; $try++) {      # Explorer can take a few seconds to open
        Start-Sleep -Milliseconds 500
        $win = Find-ExplorerWindow
        if ($win) { $item = $win.FindFirst('Descendants', $cond) }
    }
    if (-not $item) { throw 'Explorer window / file item not found' }
    Start-Sleep 1                                                 # let the window settle before measuring
    $r = $item.Current.BoundingRectangle
    $cx = [int]($r.X + $r.Width / 2); $cy = [int]($r.Y + $r.Height / 2)
    [void][RunItNG.Mouse]::SetCursorPos($cx, $cy); Start-Sleep -Milliseconds 400
    [RunItNG.Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 300   # left down
    for ($i = 1; $i -le 40; $i++) {
        [void][RunItNG.Mouse]::SetCursorPos([int]($cx + ($EdgeX - $cx) * $i / 40), [int]($cy + ($EdgeY - $cy) * $i / 40))
        Start-Sleep -Milliseconds 50
    }
    Start-Sleep -Milliseconds 800
    [RunItNG.Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)                                  # left up = drop
    Start-Sleep 2
    $cfg = Get-Content "$work\config.toml" -Raw
    if ($cfg -match 'dropme_test') { 'PASS: the dropped file was added to the set' } else { 'FAIL: file not added'; exit 1 }
}
finally {
    Stop-Process $app -Force -ErrorAction SilentlyContinue
    foreach ($w in [System.Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition)) {
        if ($w.Current.Name -like '*files*' -and $w.Current.ClassName -eq 'CabinetWClass') {
            try { $w.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close() } catch {}
        }
    }
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}
