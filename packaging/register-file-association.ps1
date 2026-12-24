param(
  [string]$ExePath = (Join-Path (Split-Path -Parent $PSScriptRoot) 'mdzedit.exe'),
  [switch]$Unregister
)

# Registers (or removes) the per-user .mdz file association for the portable build.
# Only .mdz is touched; .md default handlers are never changed.
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $ExePath).Path
$action = if ($Unregister) { '--unregister-mdz' } else { '--register-mdz' }
$result = Start-Process -FilePath $exe -ArgumentList $action -Wait -PassThru -WindowStyle Hidden
if ($result.ExitCode -ne 0) { throw "MDZ Edit registration command failed ($($result.ExitCode))." }
if ($Unregister) {
  Write-Host 'Removed the .mdz registration if owned by this copy of MDZ Edit.'
} else {
  Write-Host "Registered $exe for .mdz. Choose MDZ Edit in Windows Settings > Apps > Default apps."
}
