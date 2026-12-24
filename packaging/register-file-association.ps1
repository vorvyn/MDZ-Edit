param(
  [string]$ExePath = (Join-Path (Split-Path -Parent $PSScriptRoot) 'mdzedit.exe'),
  [switch]$Unregister
)

# Registers (or removes) the per-user .mdz file association for the portable build.
# Only .mdz is touched; .md default handlers are never changed.
$ErrorActionPreference = 'Stop'
$root = 'HKCU:\Software\Classes'
if ($Unregister) {
  Remove-Item -LiteralPath "$root\MDZEdit.Document" -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath "$root\.mdz" -Recurse -Force -ErrorAction SilentlyContinue
  Write-Host 'MDZ Edit .mdz association removed for the current user.'
  exit 0
}
$exe = (Resolve-Path -LiteralPath $ExePath).Path
New-Item -Path "$root\.mdz" -Force | Out-Null
Set-ItemProperty -Path "$root\.mdz" -Name '(default)' -Value 'MDZEdit.Document'
New-Item -Path "$root\.mdz\OpenWithProgids" -Force | Out-Null
Set-ItemProperty -Path "$root\.mdz\OpenWithProgids" -Name 'MDZEdit.Document' -Value ''
New-Item -Path "$root\MDZEdit.Document" -Force | Out-Null
Set-ItemProperty -Path "$root\MDZEdit.Document" -Name '(default)' -Value 'MDZ Edit Document'
New-Item -Path "$root\MDZEdit.Document\DefaultIcon" -Force | Out-Null
Set-ItemProperty -Path "$root\MDZEdit.Document\DefaultIcon" -Name '(default)' -Value "$exe,0"
New-Item -Path "$root\MDZEdit.Document\shell\open\command" -Force | Out-Null
Set-ItemProperty -Path "$root\MDZEdit.Document\shell\open\command" -Name '(default)' -Value ('"' + $exe + '" "%1"')
Write-Host "MDZ Edit .mdz association registered: $exe"
