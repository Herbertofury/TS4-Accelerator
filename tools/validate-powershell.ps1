[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Failures = [Collections.Generic.List[string]]::new()

foreach ($File in (Get-ChildItem -LiteralPath (Join-Path $Root 'scripts') -Filter '*.ps1' -File -Recurse | Sort-Object FullName)) {
    $Tokens = $null
    $Errors = $null
    [System.Management.Automation.Language.Parser]::ParseFile(
        $File.FullName,
        [ref]$Tokens,
        [ref]$Errors
    ) | Out-Null
    foreach ($ParseError in $Errors) {
        $Failures.Add("$($File.FullName):$($ParseError.Extent.StartLineNumber):$($ParseError.Extent.StartColumnNumber): $($ParseError.Message)")
    }
}

if ($Failures.Count -gt 0) {
    $Failures | ForEach-Object { Write-Error $_ }
    throw "PowerShell parser validation failed with $($Failures.Count) error(s)."
}

Write-Host 'PowerShell parser validation passed.'
