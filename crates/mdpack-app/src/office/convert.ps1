# Embedded in the EXE. Only the generated, macro-free DOCX enters Office.
# Paths are supplied as environment values, never as PowerShell source.
$ErrorActionPreference = 'Stop'
$providers = 'Word.Application', 'KWPS.Application', 'WPS.Application'
$status = 2
foreach ($provider in $providers) {
    $app = $null
    $doc = $null
    $owned = $false
    try {
        if (![type]::GetTypeFromProgID($provider)) { continue }
        $status = 3
        $app = New-Object -ComObject $provider
        # Some editions of WPS reuse an interactive application instance.
        if ($app.Visible -or $app.Documents.Count -ne 0) { continue }
        $owned = $true
        $app.DisplayAlerts = 0
        $doc = $app.Documents.Open($env:MDZ_INPUT, $false, $true, $false)
        $doc.ExportAsFixedFormat($env:MDZ_OUTPUT, 17)
        if ([IO.File]::Exists($env:MDZ_OUTPUT)) {
            $status = 0
            break
        }
    } catch {
        $status = 3
    } finally {
        if ($null -ne $doc) {
            try { $doc.Close([ref]0) } catch { $doc.Close(0) }
        }
        if ($owned -and !$app.Visible -and $app.Documents.Count -eq 0) {
            try { $app.Quit([ref]0) } catch { $app.Quit(0) }
        }
    }
}
exit $status
