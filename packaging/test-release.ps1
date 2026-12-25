#Requires -Version 7.0
# Real per-user install, upgrade and uninstall test. Only run in a clean test profile.
param([Parameter(Mandatory)][string]$Setup, [switch]$TestLaunch, [string]$AppExe)

$ErrorActionPreference = 'Stop'
$installer = Get-Item -LiteralPath $Setup
$version = $installer.VersionInfo.ProductVersion
$zip = Join-Path $installer.Directory "MDZ-Edit-$version-win-x64-portable.zip"
$root = Split-Path -Parent $PSScriptRoot
if (!$AppExe) { $AppExe = Join-Path $root 'target\release\mdzedit.exe' }
$iconIds = @{mdz=2; md=3; txt=4}
$stage = Join-Path $root "target\package-test-$([guid]::NewGuid().ToString('N'))"
$location = Join-Path $stage '安装 测试'
$uninstall = Join-Path $location 'uninstall.exe'
$app = Join-Path $location 'mdzedit.exe'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MDZ Edit'
$caps = 'HKCU:\Software\MDZEdit\Capabilities'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'MDZ Edit\MDZ Edit.lnk'
$ids = [ordered]@{mdz='MDZEdit.Document'; md='MDZEdit.Markdown'; txt='MDZEdit.Text'}
function Read-RegValue($path, $name = '') {
    if (Test-Path -LiteralPath $path) { (Get-Item -LiteralPath $path).GetValue($name) }
}
function Read-Defaults {
    foreach ($ext in $ids.Keys) {
        $default = Read-RegValue "HKCU:\Software\Classes\.$ext"
        $choice = Read-RegValue "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.$ext\UserChoice" 'ProgId'
        "$ext=$default/$choice"
    }
}
function Test-Registrations([string[]]$expected) {
    if (Compare-Object $defaults (Read-Defaults)) { throw 'Default application changed.' }
    foreach ($ext in $ids.Keys) {
        $prog = $ids[$ext]
        $cmd = Read-RegValue "HKCU:\Software\Classes\$prog\shell\open\command"
        $type = Read-RegValue "$caps\FileAssociations" ".$ext"
        $open = Read-RegValue "HKCU:\Software\Classes\.$ext\OpenWithProgids" $prog
        $icon = Read-RegValue "HKCU:\Software\Classes\$prog\DefaultIcon"
        if ($ext -in $expected) {
            if ($icon -ne ('"{0}",-{1}' -f $app,$iconIds[$ext])) { throw "Wrong icon resource: $ext" }
            if ($cmd -ne ('"{0}" "%1"' -f $app) -or $type -ne $prog -or $null -eq $open) { throw "Missing registration: $ext" }
        } elseif ($cmd -or $icon -or $type -or $null -ne $open) { throw "Unexpected registration: $ext" }
    }
    Write-Host "Verified selected types [$($expected -join ', ')] and unchanged defaults."
}
function Invoke-Setup([string]$options = '') {
    $process = Start-Process -FilePath $installer.FullName -ArgumentList "/S $options /D=$location" -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode) { throw "Setup failed ($($process.ExitCode))." }
    if ((Read-RegValue $key 'InstallLocation') -ne $location -or (Read-RegValue $key 'DisplayVersion') -ne $version) { throw 'Wrong installation path or version.' }
    if (!(Test-Path -LiteralPath $shortcut)) { throw 'Missing Start menu shortcut.' }
}

# Never take ownership of an existing installation or portable registration.
foreach ($path in @($key, $caps, $shortcut) + @($ids.Values | ForEach-Object { "HKCU:\Software\Classes\$_" })) {
    if (Test-Path -LiteralPath $path) { throw "Existing MDZ Edit setup detected: $path" }
}
if (Read-RegValue 'HKCU:\Software\RegisteredApplications' 'MDZ Edit') { throw 'Existing MDZ Edit registration.' }
$defaults = Read-Defaults
Test-Registrations @()
New-Item -ItemType Directory -Path $location -Force | Out-Null
$extract = Join-Path $stage 'portable'
[IO.Compression.ZipFile]::ExtractToDirectory($zip, $extract)
$sample = Join-Path $location 'samples\项目方案.mdz'
$custom = Join-Path $location 'samples\保留.txt'
try {
    Invoke-Setup
    Test-Registrations @('mdz')
    foreach ($name in 'mdzedit.exe','LICENSE','THIRD_PARTY_NOTICES.md','README.md','README.en.md',
                      'docs\screenshots\01-home.png','docs\screenshots\en\01-home.png',
                      'samples\湖畔手记.mdz','samples\Lake-Journal.mdz','samples\项目方案.mdz') {
        $reference = if ($name -eq 'mdzedit.exe') { $AppExe } else { Join-Path $root $name }
        $source = (Get-FileHash -LiteralPath $reference).Hash
        if ((Get-FileHash -LiteralPath "$location\$name").Hash -ne $source -or (Get-FileHash -LiteralPath "$extract\$name").Hash -ne $source) {
            throw "Package mismatch: $name"
        }
    }
    Set-Content -LiteralPath $custom -Value '用户文件' -Encoding utf8 -NoNewline
    $edited = Join-Path $location 'samples\legacy.md'
    Add-Content -LiteralPath $edited -Value 'edited sample'
    Invoke-Setup '/MDZ=0 /MD=1 /TXT=1'
    Test-Registrations @('md','txt')
    Invoke-Setup
    Test-Registrations @('md','txt')
    Invoke-Setup '/MDZ=1'
    Test-Registrations @('mdz','md','txt')
    if (!(Select-String -LiteralPath $edited -Pattern 'edited sample' -Quiet)) { throw 'Upgrade replaced an edited file.' }
    if ($TestLaunch) {
        $savedData = $env:MDPACK_DATA_DIR
        $env:MDPACK_DATA_DIR = Join-Path $stage 'app-data'
        $session = Join-Path $env:MDPACK_DATA_DIR 'session.json'
        $editor = $null
        try {
            $editor = Start-Process -FilePath $app -ArgumentList ('"{0}" "{1}" "{2}"' -f $sample,$edited,$custom) -WindowStyle Hidden -PassThru
            $timer = [Diagnostics.Stopwatch]::StartNew()
            do {
                Start-Sleep -Milliseconds 150
                if ($editor.HasExited) { throw "Editor exited early ($($editor.ExitCode))." }
                if (Test-Path -LiteralPath $session) {
                    $tabs = (Get-Content -LiteralPath $session -Raw | ConvertFrom-Json).tabs
                    if ($tabs.Count -eq 3) { break }
                }
            } while ($timer.Elapsed.TotalSeconds -lt 20)
            if ($tabs.Count -ne 3 -or (Compare-Object @($sample,$edited,$custom) $tabs)) { throw 'Not all document formats opened.' }
            Write-Host 'The installed editor opened MDZ, MD and TXT from Unicode paths.'
        } finally {
            $env:MDPACK_DATA_DIR = $savedData
            if ($editor -and !$editor.HasExited) {
                if (!$editor.CloseMainWindow() -or !$editor.WaitForExit(5000)) {
                    $editor.Kill()
                    $editor.WaitForExit()
                }
            }
        }
    }
    Write-Host 'Both packages match. Upgrades preserved the edited example.'
} finally {
    if ((Test-Path -LiteralPath $uninstall) -and (Read-RegValue $key 'InstallLocation') -eq $location) {
        $process = Start-Process -FilePath $uninstall -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
        if ($process.ExitCode) { throw "Uninstall failed ($($process.ExitCode))." }
    }
}
Test-Registrations @()
foreach ($path in $app,$uninstall,$key,$caps,$shortcut,$sample,"$location\README.en.md","$location\docs\screenshots") {
    if (Test-Path -LiteralPath $path) { throw "Uninstall left $path" }
}
if ((Get-Content -LiteralPath $custom -Raw) -ne '用户文件' -or !(Select-String -LiteralPath $edited -Pattern 'edited sample' -Quiet)) {
    throw 'Uninstall removed a user file.'
}
Write-Host "Install, upgrade and uninstall passed for $version."
