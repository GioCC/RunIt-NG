<#
  Builds everything and assembles a ready-to-ship folder:  dist\RunIt-NG\
      RunIt-NG.exe · lang\*.toml · README.md · Docs\ (User-Guide / Guida-Utente, .md + .pdf, images)
  Usage:  pwsh tools\package.ps1
#>
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\.."
Push-Location $root
try {
    Get-Process RunIt-NG -ErrorAction SilentlyContinue | Stop-Process -Force
    cargo test
    if ($LASTEXITCODE) { throw 'tests failed' }
    cargo build --release
    if ($LASTEXITCODE) { throw 'build failed' }
    python tools\build-docs.py
    if ($LASTEXITCODE) { throw 'docs failed' }

    $dist = Join-Path $root 'dist\RunIt-NG'
    Remove-Item $dist -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory "$dist\lang", "$dist\Docs\images" -Force | Out-Null
    Copy-Item target\release\RunIt-NG.exe $dist
    Copy-Item lang\*.toml "$dist\lang\"
    Copy-Item lang\en.toml.template "$dist\lang\"
    Copy-Item README.md $dist
    Copy-Item Docs\User-Guide.*, Docs\Guida-Utente.* "$dist\Docs\"
    Copy-Item Docs\images\*.png "$dist\Docs\images\"
    Get-ChildItem $dist -Recurse -File | ForEach-Object { '{0,8:N0} KB  {1}' -f ($_.Length / 1KB), $_.FullName.Substring($dist.Length + 1) }
}
finally { Pop-Location }
