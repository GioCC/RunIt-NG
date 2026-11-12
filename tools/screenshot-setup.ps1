<#
  Opens the RunIt-NG settings window from a throw-away portable copy of the exe and saves
  PNG screenshots of both pages (uses PrintWindow, so the window may be partly covered).
  The real user configuration is never touched (portable config next to the copied exe).

  Usage:  pwsh tools\screenshot-setup.ps1 [-Theme light|dark|auto] [-Language auto|en|it] [-OutDir .\shots]
#>
param(
    [string]$Exe = "$PSScriptRoot\..\target\release\RunIt-NG.exe",
    [string]$Theme = 'light',
    [string]$Language = 'en',
    [string]$OutDir = "$PSScriptRoot\..\shots"
)
$ErrorActionPreference = 'Stop'
$work = Join-Path ([IO.Path]::GetTempPath()) "runitng-shot-$PID"
New-Item -ItemType Directory $work, "$work\lang" -Force | Out-Null
New-Item -ItemType Directory $OutDir -Force | Out-Null
Copy-Item $Exe "$work\RunIt-NG.exe"
Copy-Item "$PSScriptRoot\..\lang\*.toml" "$work\lang\" -ErrorAction SilentlyContinue
@"
[options]
theme = "$Theme"
language = "$Language"
edge_px = 3
[[sets]]
name = "main"
[[sets.items]]
kind = "program"
title = "Notepad"
path = 'C:\Windows\notepad.exe'
[[sets.items]]
kind = "separator"
[[sets.items]]
kind = "group"
title = "Tools"
items = [{ kind = "program", title = "Calculator", path = 'C:\Windows\System32\calc.exe' }]
[regions]
right-top = 0
top-left = 0
"@ | Set-Content "$work\config.toml" -Encoding utf8

Add-Type -AssemblyName System.Drawing
Add-Type -Name Shot -Namespace RunItNG -MemberDefinition @'
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
[DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RC r);
[DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
[StructLayout(LayoutKind.Sequential)] public struct RC { public int L, T, R, B; }
'@

function Save-Shot($hwnd, $path) {
    $r = New-Object RunItNG.Shot+RC
    [void][RunItNG.Shot]::GetWindowRect($hwnd, [ref]$r)
    $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $dc = $g.GetHdc(); [void][RunItNG.Shot]::PrintWindow($hwnd, $dc, 2); $g.ReleaseHdc($dc); $g.Dispose()
    $bmp.Save($path); $bmp.Dispose()
}

$p = Start-Process "$work\RunIt-NG.exe" -PassThru
try {
    Start-Sleep 2
    $main = [RunItNG.Shot]::FindWindow('RunItNGMain', 'RunIt-NG')
    # WM_APP+2 (tray callback) with WM_LBUTTONUP = what a click on the tray icon sends
    [void][RunItNG.Shot]::PostMessage($main, 0x8002, [IntPtr]1, [IntPtr]0x202)
    Start-Sleep 2
    $setup = [IntPtr]::Zero
    foreach ($title in 'RunIt-NG settings', 'Impostazioni di RunIt-NG') {
        $setup = [RunItNG.Shot]::FindWindow('RunItNGSetup', $title)
        if ($setup -ne [IntPtr]::Zero) { break }
    }
    if ($setup -eq [IntPtr]::Zero) { throw 'settings window not found' }
    # select the first tree item so the entry panel is populated (TVM_GETNEXTITEM/TVM_SELECTITEM)
    $tree = [RunItNG.Shot]::FindWindowEx($setup, [IntPtr]::Zero, 'SysTreeView32', [NullString]::Value)
    $first = [RunItNG.Shot]::SendMessage($tree, 0x110A, [IntPtr]0, [IntPtr]0)
    [void][RunItNG.Shot]::SendMessage($tree, 0x110B, [IntPtr]9, $first)
    Start-Sleep 1
    Save-Shot $setup "$OutDir\setup-menus-$Language-$Theme.png"
    # click the second tab header (posting the click to the tab control)
    $tab = [RunItNG.Shot]::FindWindowEx($setup, [IntPtr]::Zero, 'SysTabControl32', [NullString]::Value)
    $lp = [IntPtr](13 * 65536 + 140)
    [void][RunItNG.Shot]::PostMessage($tab, 0x201, [IntPtr]1, $lp)
    [void][RunItNG.Shot]::PostMessage($tab, 0x202, [IntPtr]0, $lp)
    Start-Sleep 1
    Save-Shot $setup "$OutDir\setup-options-$Language-$Theme.png"
    "Saved screenshots in $OutDir"
}
finally {
    Stop-Process $p -Force -ErrorAction SilentlyContinue
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}
