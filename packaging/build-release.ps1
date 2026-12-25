#Requires -Version 7.2
# Build both Windows distributions from one locked, non-driver Release build.
[CmdletBinding()]
param(
    [string]$MakeNsis,
    [string]$Tag,
    [switch]$StageOnly,
    [switch]$Offline
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (!$IsWindows) { throw 'Build Windows packages on Windows x64.' }
Push-Location -LiteralPath $root
try {
    if (!$MakeNsis) {
        $MakeNsis = @(
            (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source
            "$root\target\tools\nsis-3.13\Bin\makensis.exe"
            "$env:NSISDIR\Bin\makensis.exe"
            "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
            "$env:ProgramFiles\NSIS\makensis.exe"
        ) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
    }
    if (!$MakeNsis) { throw 'Install NSIS 3 (winget install -e --id NSIS.NSIS), or specify -MakeNsis.' }
    $MakeNsis = (Resolve-Path -LiteralPath $MakeNsis).Path
    $cargo = (Get-Command cargo.exe -ErrorAction SilentlyContinue).Source
    if (!$cargo) { $cargo = "$HOME\.cargo\bin\cargo.exe" }
    $flags = @('--locked')
    if ($Offline) { $flags += '--offline' }
    $metadata = & $cargo metadata --no-deps --format-version 1 @flags | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read Cargo workspace metadata.' }
    $version = ($metadata.packages | Where-Object name -eq 'mdpack-app').version
    if ($version -notmatch '^(\d+\.\d+\.\d+)(?:-[0-9A-Za-z.-]+)?$') { throw "Invalid version: $version" }
    $core = $Matches[1]
    if ($Tag -and $Tag -cne "v$version") { throw "Release tag must be v$version, got $Tag" }
    $prefix = "MDZ-Edit-$version-win-x64"
    $stage = Join-Path $metadata.target_directory 'windows-packages'
    New-Item -ItemType Directory -Force -Path $stage, "$root\dist" | Out-Null
    $portable = Join-Path $stage "$prefix-portable.zip"
    $setup = Join-Path $stage "$prefix-setup.exe"

    $build = & $cargo build -p mdpack-app --release --message-format=json-render-diagnostics @flags
    if ($LASTEXITCODE) { throw 'Release build failed.' }
    $app = $build | Where-Object { $_ -match '"executable"\s*:\s*"' } |
        ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'mdzedit' -and $_.executable } |
        Select-Object -Last 1 -ExpandProperty executable
    if (!$app) { throw 'No mdzedit.exe artifact in Cargo output.' }
    # Cargo reports the per-build asset folder, including on a cached build.
    $icon = $build | Where-Object { $_ -match '"build-script-executed"' } |
        ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.package_id -match 'mdpack-app#' } |
        ForEach-Object { Join-Path $_.out_dir 'mdz-edit.ico' } | Select-Object -Last 1
    if (!$icon -or !(Test-Path -LiteralPath $icon)) { throw 'Missing MDZ Edit app icon.' }
    $binary = [IO.BinaryReader]::new([IO.File]::OpenRead($app))
    try {
        $binary.BaseStream.Position = 0x3c
        $binary.BaseStream.Position = $binary.ReadUInt32()
        if ($binary.ReadUInt32() -ne 0x4550 -or $binary.ReadUInt16() -ne 0x8664) {
            throw 'The Release executable must target Windows x64.'
        }
    } finally { $binary.Dispose() }

    # Only the named distribution files enter the archive. Keep UTF-8 names and ZIP separators.
    $files = @(
        'mdzedit.exe', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'README.md', 'README.en.md', 'DECISIONS.md',
        'docs/开发任务.md', 'docs/架构说明.md', 'docs/验证报告.md',
        'samples/湖畔手记.mdz', 'samples/Lake-Journal.mdz',
        'samples/项目方案.mdz', 'samples/banner.png', 'samples/legacy.md', 'samples/legacy-imported.mdz',
        'samples/legacy-md/legacy.md', 'samples/legacy-md/pics/diagram.svg', 'samples/legacy-md/report.pdf',
        'packaging/register-file-association.ps1', 'scripts/benchmark_open.py'
    )
    foreach ($folder in 'docs/screenshots', 'docs/screenshots/en') {
        $files += Get-ChildItem -LiteralPath $folder -File -Filter '??-*.png' |
            Sort-Object Name | ForEach-Object { "$folder/$($_.Name)" }
    }
    $stream = [IO.File]::Create($portable)
    try {
        $zip = [IO.Compression.ZipArchive]::new($stream, 'Create', $true, [Text.Encoding]::UTF8)
        try {
            foreach ($name in $files) {
                $path = if ($name -eq 'mdzedit.exe') { $app } else { Join-Path $root $name }
                [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $path, $name, 'Optimal') | Out-Null
            }
        } finally { $zip.Dispose() }
    } finally { $stream.Dispose() }

    # NSIS's license page accepts UTF-16LE with a BOM. Distribute the original LICENSE unchanged.
    $notice = Join-Path $stage 'license-utf16.txt'
    [IO.File]::WriteAllText($notice, (Get-Content -LiteralPath LICENSE -Raw -Encoding utf8).ReplaceLineEndings(), [Text.Encoding]::Unicode)
    & $MakeNsis /V2 /WX /INPUTCHARSET UTF8 "/DLICENSE_PAGE=$notice" "/DAPP_VERSION=$version" "/DVERSION_CORE=$core" "/DAPP_EXE=$app" "/DAPP_ICON=$icon" "/DSETUP_PATH=$setup" "$PSScriptRoot\mdpack.nsi"
    if ($LASTEXITCODE) { throw 'NSIS build failed.' }
    if ((Get-Item -LiteralPath $setup).VersionInfo.ProductVersion -ne $version) { throw 'Unexpected installer version.' }

    # Untagged development builds must not overwrite synced release files.
    if ($StageOnly -or !$Tag -or $env:GITHUB_ACTIONS -ne 'true') {
        Write-Host "Test builds staged in $stage"
        return
    }
    # Publish only after both packages have built successfully.
    if ((Get-FileHash $app).Hash -ne (Get-FileHash "$root\mdzedit.exe" -ErrorAction SilentlyContinue).Hash) {
        Copy-Item -LiteralPath $app -Destination "$root\mdzedit.exe" -Force
    }
    foreach ($file in $portable, $setup) {
        Copy-Item -LiteralPath $file -Destination "$root\dist" -Force
        $artifact = Join-Path "$root\dist" (Split-Path -Leaf $file)
        Write-Host "$artifact  SHA256 $((Get-FileHash -LiteralPath $artifact).Hash)"
    }
} finally { Pop-Location }
