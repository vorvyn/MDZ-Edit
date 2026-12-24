$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$makensis = Get-Command makensis -ErrorAction SilentlyContinue
if (-not $makensis) {
  foreach ($candidate in 'C:\Program Files (x86)\NSIS\makensis.exe', 'C:\Program Files\NSIS\makensis.exe') {
    if (Test-Path -LiteralPath $candidate) { $makensis = Get-Item -LiteralPath $candidate; break }
  }
}
if (-not $makensis) {
  Write-Error 'makensis (NSIS 3) not found. Install NSIS, then run this script again. The portable ZIP and mdzedit.exe do not require NSIS.'
  exit 1
}
New-Item -ItemType Directory -Force -Path (Join-Path $root 'dist') | Out-Null
$exe = if ($makensis.Source) { $makensis.Source } else { $makensis.FullName }
& $exe (Join-Path $root 'packaging\mdpack.nsi')
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host 'Installer built under dist\.'
