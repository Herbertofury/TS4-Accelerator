[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Game,
    [string]$Mods = (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Electronic Arts\The Sims 4\Mods'),
    [string]$Workspace = "$env:LOCALAPPDATA\TS4Accelerator",
    [ValidateSet('off','observe','normalize')][string]$CachePolicy = 'observe'
)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Exe = Join-Path $Root 'out\ts4accel.exe'
$Dll = Join-Path $Root 'out\ts4accel_runtime.dll'
if (-not (Test-Path $Exe)) { throw 'Run scripts/build.ps1 first.' }
if (-not (Test-Path $Dll)) { throw 'Run scripts/build.ps1 first.' }
& $Exe launch --mods $Mods --game $Game --runtime-dll $Dll --workspace $Workspace --cache-policy $CachePolicy
if ($LASTEXITCODE -ne 0) { throw "TS4 Accelerator exited with code $LASTEXITCODE" }
