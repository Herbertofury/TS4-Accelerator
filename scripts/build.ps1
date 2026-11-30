[CmdletBinding()]
param(
    [ValidateSet('Release','Debug')]
    [string]$Configuration = 'Release'
)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Out = Join-Path $Root 'out'
New-Item -ItemType Directory -Force -Path $Out | Out-Null

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'Rust is required. Install the current stable Rust toolchain from rustup.rs, then rerun this script.'
}
if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) {
    throw 'CMake 3.24+ is required.'
}
foreach ($RequiredTool in @('python', 'pwsh')) {
    if (-not (Get-Command $RequiredTool -CommandType Application -ErrorAction SilentlyContinue)) {
        throw "Required validation tool missing: $RequiredTool. See README build prerequisites; tests must not be silently skipped."
    }
}

# Windows PowerShell 5.1 does not turn native nonzero exits into terminating errors.
function Invoke-CheckedNative {
    param([string]$Program, [string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "Required build gate failed: $Program $($Arguments -join ' ') (exit $LASTEXITCODE)"
    }
}

Push-Location $Root
try {
    & (Join-Path $Root 'tools/validate-powershell.ps1')
    Invoke-CheckedNative 'python' @('-c', 'import sys; sys.version_info >= (3,10) or sys.exit("Python 3.10+ required"); import blake3')
    Invoke-CheckedNative 'python' @('tools/test_benchmark_unattended.py')
    Invoke-CheckedNative 'python' @('tools/test_release_layout.py')
    Invoke-CheckedNative 'python' @('tools/test_validator_optimization.py')
    Invoke-CheckedNative 'python' @('tools/test_analyze_presentmon.py')
    Invoke-CheckedNative 'cargo' @('fmt', '--all', '--', '--check')
    Invoke-CheckedNative 'cargo' @('clippy', '--locked', '--workspace', '--all-targets', '--', '-D', 'warnings')
    Invoke-CheckedNative 'cargo' @('test', '--locked', '--workspace', '--all-targets')
    Invoke-CheckedNative 'python' @('tools/reference_dbpf_validator.py', '--self-test')
    Invoke-CheckedNative 'python' @('tools/reference_dbpf_validator.py', 'fixtures/synthetic.package', '--minimum-resources', '10000')
    Invoke-CheckedNative 'python' @('tools/deep_package_audit.py', '--self-test')
    Invoke-CheckedNative 'python' @('-m', 'json.tool', 'fixtures/real-world-package-contracts.json')
    Invoke-CheckedNative 'python' @('tools/reference_snapshot_validator.py', '--self-test')
    Invoke-CheckedNative 'python' @('tools/reference_usn_contract_validator.py')
    Invoke-CheckedNative 'cargo' @('build', '--locked', '--release', '--workspace')
    $DifferentialOutput = Join-Path ([System.IO.Path]::GetTempPath()) ('ts4accel-dbpf-' + [guid]::NewGuid().ToString('N'))
    Invoke-CheckedNative 'python' @('tools/run_dbpf_differential_matrix.py', '--cli', (Join-Path $Root 'target/release/ts4accel.exe'), '--output', $DifferentialOutput)
    Write-Host "DBPF differential evidence: $DifferentialOutput"

    $BuildDir = Join-Path $Root 'runtime/build'
    Invoke-CheckedNative 'cmake' @('-S', (Join-Path $Root 'runtime'), '-B', $BuildDir, '-A', 'x64',
        ('-DTS4ACCEL_CLI=' + (Join-Path $Root 'target/release/ts4accel.exe')))
    Invoke-CheckedNative 'cmake' @('--build', $BuildDir, '--config', $Configuration)
    Invoke-CheckedNative 'ctest' @('--test-dir', $BuildDir, '-C', $Configuration, '--output-on-failure')

    Copy-Item (Join-Path $Root 'target/release/ts4accel.exe') $Out -Force
    $Dll = Join-Path (Join-Path $BuildDir $Configuration) 'ts4accel_runtime.dll'
    if (-not (Test-Path -LiteralPath $Dll -PathType Leaf)) {
        throw "Runtime DLL missing for the tested configuration: $Dll"
    }
    Copy-Item -LiteralPath $Dll -Destination $Out -Force
    Invoke-CheckedNative 'python' @('tools/build_receipt.py', '--root', $Root)
    $Receipt = Get-Content (Join-Path $Out 'BUILD-INFO.json') -Raw | ConvertFrom-Json
    $RuntimeVersion = [Diagnostics.FileVersionInfo]::GetVersionInfo((Join-Path $Out 'ts4accel_runtime.dll')).ProductVersion
    if ($RuntimeVersion -ne $Receipt.version) { throw 'DLL and CLI version metadata disagree.' }
    Write-Host "Built: $Out"
}
finally {
    Pop-Location
}
