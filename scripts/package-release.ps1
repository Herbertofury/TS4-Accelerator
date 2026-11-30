[CmdletBinding()]
param(
    [ValidatePattern('^[A-Za-z0-9][A-Za-z0-9._-]*$')][string]$Name = 'ts4-accelerator-windows-x64'
)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Out = Join-Path $Root 'out'
$ReleaseRoot = Join-Path $Root 'release'
$Stage = Join-Path $ReleaseRoot $Name
$Zip = Join-Path $ReleaseRoot "$Name.zip"

if (-not (Test-Path (Join-Path $Out 'ts4accel.exe'))) {
    throw 'Missing out\ts4accel.exe. Run scripts\build.ps1 first.'
}
if (-not (Test-Path (Join-Path $Out 'ts4accel_runtime.dll'))) {
    throw 'Missing out\ts4accel_runtime.dll. Run scripts\build.ps1 first.'
}

& python (Join-Path $Root 'tools/build_receipt.py') --root $Root --verify
if ($LASTEXITCODE -ne 0) { throw 'Build identity verification failed; package refused.' }

if ((Test-Path -LiteralPath $Stage) -or (Test-Path -LiteralPath $Zip)) {
    throw 'Release destination already exists. Choose a new -Name to preserve prior output.'
}
New-Item -ItemType Directory -Force -Path $Stage | Out-Null
# Preserve the same root/out/scripts/tools layout used by launch and audit scripts.
$BinStage = Join-Path $Stage 'out'
New-Item -ItemType Directory -Path $BinStage | Out-Null
Copy-Item (Join-Path $Out 'ts4accel.exe') $BinStage
Copy-Item (Join-Path $Out 'ts4accel_runtime.dll') $BinStage
Copy-Item (Join-Path $Out 'BUILD-INFO.json') $BinStage
Copy-Item (Join-Path $Out 'SOURCE-SHA256SUMS.txt') $BinStage
Copy-Item (Join-Path $Root 'README.md') $Stage
Copy-Item (Join-Path $Root 'PROGRESS.md') $Stage
Copy-Item (Join-Path $Root 'VALIDATION.md') $Stage
Copy-Item (Join-Path $Root 'BENCHMARKS.md') $Stage
Copy-Item (Join-Path $Root 'CHANGELOG.md') $Stage
Copy-Item (Join-Path $Root 'LICENSE') $Stage
Copy-Item (Join-Path $Root 'THIRD_PARTY_NOTICES.md') $Stage
Copy-Item (Join-Path $Root 'AGENT_FINISH_PROMPT.md') $Stage
Copy-Item (Join-Path $Root 'scripts') (Join-Path $Stage 'scripts') -Recurse
New-Item -ItemType Directory -Path (Join-Path $Stage 'tools') | Out-Null
Get-ChildItem (Join-Path $Root 'tools') -File | Where-Object { $_.Extension -in @('.py', '.ps1', '.sh') } |
    Copy-Item -Destination (Join-Path $Stage 'tools')
$DocsStage = Join-Path $Stage 'docs'
New-Item -ItemType Directory -Force -Path $DocsStage | Out-Null
Get-ChildItem (Join-Path $Root 'docs') -File -Filter '*.md' | Copy-Item -Destination $DocsStage
$Evidence = Join-Path $Root 'docs/evidence'
if (Test-Path -LiteralPath $Evidence) {
    Copy-Item $Evidence (Join-Path $DocsStage 'evidence') -Recurse
}

Get-ChildItem $Stage -File -Recurse | Get-FileHash -Algorithm SHA256 |
    Sort-Object Path |
    ForEach-Object { "{0}  {1}" -f $_.Hash.ToLowerInvariant(), $_.Path.Substring($Stage.Length).TrimStart('\').Replace('\', '/') } |
    Set-Content (Join-Path $Stage 'SHA256SUMS.txt') -Encoding ascii

Compress-Archive -Path (Join-Path $Stage '*') -DestinationPath $Zip -CompressionLevel Optimal
Write-Host "Release: $Zip"
