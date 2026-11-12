<#
  Saves a screenshot of the RunIt-NG popup menu on a neutral white backdrop (so no desktop
  content ends up in documentation images). Opens the menu with the global hotkey Ctrl+Alt+R
  (configured in a throw-away portable copy), then closes it with Esc.

  Usage:  pwsh tools\screenshot-menu.ps1 [-Theme light|dark] [-Language en|it] [-Out menu.png]
  Moves the real mouse pointer briefly.
#>
param(
    [string]$Exe = "$PSScriptRoot\..\target\release\RunIt-NG.exe",
    [string]$Theme = 'light',
    [string]$Language = 'en',
    [string]$Out = "$PSScriptRoot\..\Docs\images\menu-$Language-$Theme.png"
)
$ErrorActionPreference = 'Stop'
$work = Join-Path ([IO.Path]::GetTempPath()) "runitng-menu-$PID"
New-Item -ItemType Directory $work, "$work\lang" -Force | Out-Null
Copy-Item $Exe "$work\RunIt-NG.exe"
Copy-Item "$PSScriptRoot\..\lang\*.toml" "$work\lang\" -ErrorAction SilentlyContinue
@"
[options]
theme = "$Theme"
language = "$Language"
hotkey = "ctrl+alt+r"
setup_entry = "last"
[[sets]]
name = "main"
[[sets.items]]
kind = "program"
title = "Notepad"
path = 'C:\Windows\notepad.exe'
[[sets.items]]
kind = "program"
title = "Calculator"
path = 'C:\Windows\System32\calc.exe'
[[sets.items]]
kind = "separator"
[[sets.items]]
kind = "group"
title = "Tools"
items = [{ kind = "program", title = "Paint", path = 'C:\Windows\System32\mspaint.exe' }, { kind = "program", title = "Command Prompt", path = 'C:\Windows\System32\cmd.exe' }]
"@ | Set-Content "$work\config.toml" -Encoding utf8

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -Name Key -Namespace RunItNG -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, uint f, UIntPtr e);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
'@
$app = Start-Process "$work\RunIt-NG.exe" -PassThru
$form = New-Object System.Windows.Forms.Form
try {
    Start-Sleep 2
    $scr = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $form.FormBorderStyle = 'None'; $form.BackColor = 'White'; $form.TopMost = $true; $form.StartPosition = 'Manual'
    $form.Location = New-Object System.Drawing.Point(([int]($scr.Width / 2 - 200)), 150); $form.Size = New-Object System.Drawing.Size(400, 300)
    $form.Show(); [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 400
    $x = $form.Location.X + 40; $y = $form.Location.Y + 30
    [void][RunItNG.Key]::SetCursorPos($x, $y)
    foreach ($k in 0x11, 0x12, 0x52) { [RunItNG.Key]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }       # Ctrl+Alt+R down
    foreach ($k in 0x52, 0x12, 0x11) { [RunItNG.Key]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }       # ... up
    Start-Sleep -Milliseconds 900
    $bmp = New-Object System.Drawing.Bitmap 260, 190
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($x - 20, $y - 15, 0, 0, (New-Object System.Drawing.Size 260, 190)); $g.Dispose()
    New-Item -ItemType Directory (Split-Path $Out) -Force | Out-Null
    $bmp.Save($Out); $bmp.Dispose()
    [RunItNG.Key]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero); [RunItNG.Key]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
    "Saved $Out"
}
finally {
    $form.Close()
    Stop-Process $app -Force -ErrorAction SilentlyContinue
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}
