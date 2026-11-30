[CmdletBinding()]
param(
    [string]$Game,
    [string]$Mods,
    [string]$Workspace = "$env:LOCALAPPDATA\TS4Accelerator",
    [ValidateSet('off','observe','normalize')][string]$CachePolicy = 'observe',
    [switch]$NoBuild
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Exe = Join-Path $Root 'out\ts4accel.exe'
$Dll = Join-Path $Root 'out\ts4accel_runtime.dll'

if (-not $Mods) {
    $Documents = [Environment]::GetFolderPath('MyDocuments')
    $Mods = Join-Path $Documents 'Electronic Arts\The Sims 4\Mods'
}
if (-not (Test-Path -LiteralPath $Mods -PathType Container)) {
    throw "The Sims 4 Mods folder was not found: $Mods"
}

if (-not $Game) {
    $Candidates = @(
        (Join-Path $env:ProgramFiles 'EA Games\The Sims 4\Game\Bin\TS4_x64_fpb.exe'),
        (Join-Path $env:ProgramFiles 'EA Games\The Sims 4\Game\Bin\TS4_x64.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Origin Games\The Sims 4\Game\Bin\TS4_x64_fpb.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Origin Games\The Sims 4\Game\Bin\TS4_x64.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Steam\steamapps\common\The Sims 4\Game\Bin\TS4_x64_fpb.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Steam\steamapps\common\The Sims 4\Game\Bin\TS4_x64.exe')
    ) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) }
    $Game = $Candidates | Select-Object -First 1
}
if (-not $Game -or -not (Test-Path -LiteralPath $Game -PathType Leaf)) {
    throw 'Neither TS4_x64_fpb.exe nor TS4_x64.exe was found automatically. Rerun with -Game "C:\...\Game\Bin\TS4_x64_fpb.exe" (or TS4_x64.exe).'
}

if (-not $NoBuild -and (-not (Test-Path $Exe) -or -not (Test-Path $Dll))) {
    & (Join-Path $PSScriptRoot 'build.ps1')
}
if (-not (Test-Path $Exe)) { throw "Missing accelerator executable: $Exe" }
if (-not (Test-Path $Dll)) { throw "Missing accelerator runtime DLL: $Dll" }

Write-Host "Mods (read-only source): $Mods"
Write-Host "Game: $Game"
Write-Host "Accelerator workspace: $Workspace"
& $Exe launch --mods $Mods --game $Game --runtime-dll $Dll --workspace $Workspace --cache-policy $CachePolicy
if ($LASTEXITCODE -ne 0) {
    throw "TS4 Accelerator exited with code $LASTEXITCODE"
}
