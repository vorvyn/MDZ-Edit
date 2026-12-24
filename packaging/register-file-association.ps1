param(
  [string]$ExePath = (Join-Path (Split-Path -Parent $PSScriptRoot) 'mdzedit.exe'),
  [ValidateSet('mdz','md','txt')][string[]]$Extension = @('mdz'),
  [switch]$Unregister
)

# Only change the requested extensions. Windows owns the default application choice.
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $ExePath).Path
$action = if ($Unregister) { 'unregister' } else { 'register' }
$flags = $Extension | ForEach-Object { "--$action-$($_.ToLowerInvariant())" }
$result = Start-Process -FilePath $exe -ArgumentList $flags -Wait -PassThru -WindowStyle Hidden
if ($result.ExitCode -ne 0) { throw "MDZ Edit registration command failed ($($result.ExitCode))." }
Write-Host "MDZ Edit $action completed for: $($Extension -join ', ')."
