[CmdletBinding()]
param(
    [string]$Mods = "$env:USERPROFILE\Documents\Electronic Arts\The Sims 4\Mods",
    [string]$Workspace = "$env:LOCALAPPDATA\TS4Accelerator",
    [switch]$Compare,
    [switch]$MetadataOnly
)

$ErrorActionPreference = 'Stop'
$ModsFull = [System.IO.Path]::GetFullPath($Mods).TrimEnd('\')
$WorkspaceFull = [System.IO.Path]::GetFullPath($Workspace).TrimEnd('\')
$Comparison = [System.StringComparison]::OrdinalIgnoreCase
$WorkspaceInsideMods = $WorkspaceFull.Equals($ModsFull, $Comparison) -or $WorkspaceFull.StartsWith($ModsFull + '\', $Comparison)
$ModsInsideWorkspace = $ModsFull.StartsWith($WorkspaceFull + '\', $Comparison)
if ($WorkspaceInsideMods -or $ModsInsideWorkspace) {
    throw "Unsafe audit paths: Mods and workspace must not contain one another. Mods=$ModsFull Workspace=$WorkspaceFull"
}
if ($MetadataOnly) {
    Write-Warning 'Metadata-only mode cannot detect same-size/restored-time content changes. Do not use it for a final corruption audit.'
}

$State = Join-Path $WorkspaceFull 'state'
$SnapshotPath = Join-Path $State 'source-before.json'
New-Item -ItemType Directory -Force -Path $State | Out-Null

function Get-Snapshot([string]$Root, [bool]$SkipHash) {
    $RootPath = [System.IO.Path]::GetFullPath($Root).TrimEnd('\')
    Get-ChildItem -LiteralPath $RootPath -File -Recurse -Force | ForEach-Object {
        $Relative = $_.FullName.Substring($RootPath.Length).TrimStart('\')
        $Hash = if ($SkipHash) { $null } else { (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash }
        [PSCustomObject]@{
            RelativePath = $Relative
            Length = $_.Length
            LastWriteTimeUtc = $_.LastWriteTimeUtc.Ticks
            Sha256 = $Hash
        }
    } | Sort-Object RelativePath
}

if (-not (Test-Path -LiteralPath $Mods -PathType Container)) {
    throw "Mods directory does not exist: $Mods"
}

if (-not $Compare) {
    $Before = @(Get-Snapshot $ModsFull $MetadataOnly.IsPresent)
    $Before | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $SnapshotPath -Encoding UTF8
    Write-Host "Captured read-only source snapshot for $($Before.Count) files: $SnapshotPath"
    Write-Host 'Run the accelerator, close the game, then rerun this script with -Compare.'
    exit 0
}

if (-not (Test-Path -LiteralPath $SnapshotPath -PathType Leaf)) {
    throw "No baseline snapshot exists: $SnapshotPath"
}

$Before = @(Get-Content -LiteralPath $SnapshotPath -Raw | ConvertFrom-Json)
$After = @(Get-Snapshot $ModsFull $MetadataOnly.IsPresent)
$Differences = Compare-Object -ReferenceObject $Before -DifferenceObject $After `
    -Property RelativePath, Length, LastWriteTimeUtc, Sha256 -PassThru

if ($Differences) {
    $Report = Join-Path $State 'source-safety-differences.json'
    $Differences | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $Report -Encoding UTF8
    throw "SAFETY AUDIT FAILED: source Mods tree changed. Report: $Report"
}

Write-Host "SAFETY AUDIT PASSED: all $($After.Count) source files are unchanged."
