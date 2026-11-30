[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Game,
    [string]$Mods = (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Electronic Arts\The Sims 4\Mods'),
    [string]$Workspace = "$env:LOCALAPPDATA\TS4Accelerator",
    [ValidateRange(2,10)][int]$RunsPerMode = 3,
    [ValidateSet('compare','off','observe','normalize')][string]$CachePolicy = 'compare',
    [switch]$SkipSourceSafetyAudit,
    [switch]$Unattended,
    [string]$DetectorName,
    [string]$IsolationEvidence,
    [string]$Python = 'python',
    [ValidateRange(1,86400)][int]$DetectorTimeoutSeconds = 30,
    [ValidateRange(1,86400)][int]$LaunchTimeoutSeconds = 300,
    [ValidateRange(1,86400)][int]$MenuTimeoutSeconds = 600,
    [ValidateRange(1,86400)][int]$ExitTimeoutSeconds = 120,
    [string[]]$ProtectedTree = @()
)

$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Exe = Join-Path $Root 'out\ts4accel.exe'
$Dll = Join-Path $Root 'out\ts4accel_runtime.dll'
$Audit = Join-Path $PSScriptRoot 'safety-audit.ps1'
$State = Join-Path $Workspace 'benchmarks'
$Timestamp = (Get-Date -Format 'yyyyMMdd-HHmmss') + '-' + [Guid]::NewGuid().ToString('N')
$CsvPath = Join-Path $State "launch-$Timestamp.csv"
$JsonPath = Join-Path $State "launch-$Timestamp.json"

# Start-Process joins ArgumentList arrays with spaces. Quote each native argument
# according to the Windows CRT rules, including quotes and trailing backslashes.
function ConvertTo-NativeArgument([string]$Value) {
    $Escaped = [regex]::Replace($Value, '(\\*)"', '$1$1\"')
    $Escaped = [regex]::Replace($Escaped, '(\\+)$', '$1$1')
    return '"' + $Escaped + '"'
}

if ($Unattended) {
    if ($SkipSourceSafetyAudit) { throw 'Unattended benchmarks require the protected-tree hash audit.' }
    if ([string]::IsNullOrWhiteSpace($DetectorName)) {
        throw 'Unattended mode requires -DetectorName and an independently validated external menu detector. See docs/UNATTENDED_BENCHMARK.md.'
    }
    if ([string]::IsNullOrWhiteSpace($IsolationEvidence)) { throw 'Unattended mode requires -IsolationEvidence for a separately verified disposable Windows test account.' }
    $Harness = Join-Path $Root 'tools/benchmark_unattended.py'
    if (-not (Test-Path -LiteralPath $Harness -PathType Leaf)) { throw "Missing unattended harness: $Harness" }
    $PythonCommand = Get-Command $Python -CommandType Application -ErrorAction Stop
    $NativeArgs = @($Harness, '--game', $Game, '--mods', $Mods, '--workspace', $Workspace,
        '--accelerator', $Exe, '--runtime-dll', $Dll, '--runs', [string]$RunsPerMode,
        '--cache-policy', $CachePolicy, '--detector-name', $DetectorName, '--isolation-evidence', $IsolationEvidence,
        '--detector-timeout', [string]$DetectorTimeoutSeconds, '--launch-timeout', [string]$LaunchTimeoutSeconds,
        '--menu-timeout', [string]$MenuTimeoutSeconds, '--exit-timeout', [string]$ExitTimeoutSeconds)
    foreach ($Tree in $ProtectedTree) { $NativeArgs += @('--protected-tree', $Tree) }
    $NativeCommandLine = ($NativeArgs | ForEach-Object { ConvertTo-NativeArgument $_ }) -join ' '
    $Runner = Start-Process -FilePath $PythonCommand.Source -ArgumentList $NativeCommandLine -PassThru -NoNewWindow
    $Runner.WaitForExit()
    if ($Runner.ExitCode -ne 0) { throw "Unattended benchmark failed (exit $($Runner.ExitCode)); inspect its partial report under $Workspace/benchmarks." }
    return
}

foreach ($Required in @($Game, $Mods, $Exe, $Dll, $Audit)) {
    if (-not (Test-Path -LiteralPath $Required)) { throw "Required path not found: $Required" }
}
New-Item -ItemType Directory -Force -Path $State | Out-Null

Write-Host ''
Write-Host 'This benchmark measures real user-perceived launch time.'
Write-Host 'For every run: do not load a save, press Enter only when the main menu is fully interactive, then close TS4.'
Write-Host 'The script alternates run order to reduce temperature and ordering bias.'
if ($CachePolicy -eq 'compare') {
    Write-Host 'Compare mode measures baseline, accelerator observe-only, and accelerator normalization separately.'
}
Write-Host ''

if (-not $SkipSourceSafetyAudit) {
    & $Audit -Mods $Mods -Workspace $Workspace
}

function Get-GameProcess([datetime]$After, [int[]]$ExistingIds, [int]$ExpectedId, [int]$ExpectedParentId) {
    if ($ExpectedId -le 0 -or $ExistingIds -contains $ExpectedId) { throw 'Invalid or preexisting game process receipt.' }
    $Deadline = (Get-Date).AddSeconds(45)
    do {
        $Candidate = Get-CimInstance Win32_Process -Filter "ProcessId=$ExpectedId" -ErrorAction SilentlyContinue
        if ($Candidate) {
            $Started = if ($Candidate.CreationDate -is [datetime]) {
                [datetime]$Candidate.CreationDate
            } else {
                [Management.ManagementDateTimeConverter]::ToDateTime([string]$Candidate.CreationDate)
            }
            if ($Started -lt $After -or [string]::IsNullOrWhiteSpace($Candidate.ExecutablePath) -or
                -not ([IO.Path]::GetFullPath($Candidate.ExecutablePath)).Equals([IO.Path]::GetFullPath($Game), [StringComparison]::OrdinalIgnoreCase) -or
                ($ExpectedParentId -gt 0 -and [int]$Candidate.ParentProcessId -ne $ExpectedParentId)) {
                throw 'Game receipt failed exact executable, creation-time, or launcher-parent verification.'
            }
            $Process = Get-Process -Id $ExpectedId -ErrorAction Stop
            # Open and retain the process handle before handing it to the caller.
            $Process.Handle | Out-Null
            return $Process
        }
        Start-Sleep -Milliseconds 100
    } while ((Get-Date) -lt $Deadline)
    throw 'Could not identify the exact launched TS4 process within 45 seconds.'
}

function Get-RunPolicy([string]$Mode) {
    if ($Mode -eq 'baseline') { return 'n/a' }
    if ($Mode -eq 'accelerated-observe') { return 'observe' }
    if ($Mode -eq 'accelerated-normalize') { return 'normalize' }
    if ($Mode -eq 'accelerated-off') { return 'off' }
    throw "Unknown benchmark mode: $Mode"
}

function Invoke-LaunchRun([string]$Mode, [int]$Run) {
    $Existing = @(Get-Process TS4_x64, TS4_x64_fpb -ErrorAction SilentlyContinue | ForEach-Object Id)
    if ($Existing.Count -gt 0) {
        throw 'Close every running TS4 process before starting the next benchmark run.'
    }

    $RunPolicy = Get-RunPolicy $Mode
    $RuntimeLog = Join-Path $Workspace 'logs\runtime.log'
    $LogStart = if (Test-Path -LiteralPath $RuntimeLog) {
        (Get-Content -LiteralPath $RuntimeLog -Raw).Length
    } else { 0 }

    Read-Host "Ready for $Mode run $Run. Press Enter to launch" | Out-Null
    $StartedAt = Get-Date
    $Stopwatch = [Diagnostics.Stopwatch]::StartNew()
    if ($Mode -eq 'baseline') {
        $DirectGame = Start-Process -FilePath $Game -WorkingDirectory (Split-Path -Parent $Game) -PassThru
        $ExpectedGameId = $DirectGame.Id
        $ExpectedParentId = 0
    } else {
        $Arguments = @(
            'launch', '--mods', $Mods, '--game', $Game, '--runtime-dll', $Dll,
            '--workspace', $Workspace, '--cache-policy', $RunPolicy
        )
        $LauncherStdout = Join-Path $State "$Timestamp-$Mode-$Run-launcher.stdout.log"
        $LauncherStderr = Join-Path $State "$Timestamp-$Mode-$Run-launcher.stderr.log"
        $Launcher = Start-Process -RedirectStandardOutput $LauncherStdout -RedirectStandardError $LauncherStderr -FilePath $Exe -ArgumentList (($Arguments | ForEach-Object { ConvertTo-NativeArgument $_ }) -join ' ') -WorkingDirectory $Root -PassThru -NoNewWindow
        if (-not $Launcher.WaitForExit($LaunchTimeoutSeconds * 1000)) {
            throw "Accelerator launch timed out (PID $($Launcher.Id)). It was left untouched; inspect it before retrying."
        }
        if ($Launcher.ExitCode -ne 0) { throw "Accelerator launch failed with exit code $($Launcher.ExitCode)." }
        $Receipts = @([regex]::Matches((Get-Content -LiteralPath $LauncherStdout -Raw), '(?m)^Launched TS4 Accelerator process PID ([0-9]+) with runtime hooks confirmed\r?$'))
        if ($Receipts.Count -ne 1) { throw 'Missing or ambiguous accelerator process receipt.' }
        $ExpectedGameId = [int]$Receipts[0].Groups[1].Value
        $ExpectedParentId = $Launcher.Id
    }

    $GameProcess = Get-GameProcess -After $StartedAt -ExistingIds $Existing -ExpectedId $ExpectedGameId -ExpectedParentId $ExpectedParentId
    Read-Host 'Press Enter when the main menu is fully interactive' | Out-Null
    if ($GameProcess.HasExited) { throw 'The exact launched game exited before main-menu confirmation.' }
    $Stopwatch.Stop()
    $ElapsedMs = [math]::Round($Stopwatch.Elapsed.TotalMilliseconds, 1)
    Write-Host "$Mode run ${Run}: $ElapsedMs ms"

    if (-not $GameProcess.HasExited) {
        Write-Host 'Close TS4 normally now. The benchmark will not terminate it for you.'
        if (-not $GameProcess.WaitForExit($ExitTimeoutSeconds * 1000)) {
            throw "Game exit timed out (PID $($GameProcess.Id)). The benchmark did not terminate it."
        }
    }
    Start-Sleep -Seconds 3
    $NewRuntimeLog = ''
    if ($Mode -ne 'baseline' -and (Test-Path -LiteralPath $RuntimeLog)) {
        $FullRuntimeLog = Get-Content -LiteralPath $RuntimeLog -Raw
        if ($FullRuntimeLog.Length -gt $LogStart) {
            $NewRuntimeLog = $FullRuntimeLog.Substring($LogStart)
        }
    }

    [PSCustomObject]@{
        TimestampUtc = [DateTime]::UtcNow.ToString('o')
        Mode = $Mode
        Run = $Run
        ElapsedMs = $ElapsedMs
        CachePolicy = $RunPolicy
        CacheBypassObserved = if ($Mode -ne 'baseline') { $NewRuntimeLog.Contains('Observed explicit no-buffering/write-through') } else { $null }
        CacheFlagsNormalized = if ($Mode -ne 'baseline') { $NewRuntimeLog.Contains('Normalized explicit cache-bypass flags') } else { $null }
        CachePolicyRetry = if ($Mode -ne 'baseline') { $NewRuntimeLog.Contains('retrying with the game''s original CreateFile flags') } else { $null }
        Game = [IO.Path]::GetFullPath($Game)
        Mods = [IO.Path]::GetFullPath($Mods)
    }
}

function Get-RunOrder([int]$Run, [string[]]$Modes) {
    if ($Modes.Count -eq 2) {
        if (($Run % 2) -eq 1) { return $Modes }
        return @($Modes[1], $Modes[0])
    }
    # Rotating three-way order reduces systematic warm-cache and thermal bias.
    $Shift = ($Run - 1) % $Modes.Count
    $Order = [Collections.Generic.List[string]]::new()
    for ($Index = 0; $Index -lt $Modes.Count; $Index++) {
        $Order.Add($Modes[($Index + $Shift) % $Modes.Count])
    }
    return $Order.ToArray()
}

function Get-Median([double[]]$Values) {
    if ($Values.Count -eq 0) { return $null }
    $Sorted = @($Values | Sort-Object)
    if ($Sorted.Count % 2) { return $Sorted[[int][math]::Floor($Sorted.Count / 2)] }
    return ($Sorted[$Sorted.Count / 2 - 1] + $Sorted[$Sorted.Count / 2]) / 2
}

$Modes = if ($CachePolicy -eq 'compare') {
    @('baseline','accelerated-observe','accelerated-normalize')
} else {
    @('baseline', "accelerated-$CachePolicy")
}

$Results = [Collections.Generic.List[object]]::new()
for ($Run = 1; $Run -le $RunsPerMode; $Run++) {
    foreach ($Mode in (Get-RunOrder -Run $Run -Modes $Modes)) {
        try {
            $Results.Add((Invoke-LaunchRun -Mode $Mode -Run $Run))
            $Results | Export-Csv -LiteralPath $CsvPath -NoTypeInformation -Encoding UTF8
            [PSCustomObject]@{ Status = 'in-progress'; Results = @($Results.ToArray()) } |
                ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $JsonPath -Encoding UTF8
        } catch {
            [PSCustomObject]@{
                Status = 'failed'; FailedMode = $Mode; FailedRun = $Run
                Error = $_.Exception.Message; Results = @($Results.ToArray())
                CachePolicyRecommendation = 'None: incomplete benchmark.'
            } | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $JsonPath -Encoding UTF8
            throw
        }
    }
}

if (-not $SkipSourceSafetyAudit) {
    & $Audit -Mods $Mods -Workspace $Workspace -Compare
}

$Medians = [ordered]@{}
foreach ($Mode in $Modes) {
    $Medians[$Mode] = Get-Median @($Results | Where-Object Mode -eq $Mode | Select-Object -ExpandProperty ElapsedMs)
}
$BaselineMedian = [double]$Medians['baseline']
$ObserveMedian = if ($Medians.Contains('accelerated-observe')) { [double]$Medians['accelerated-observe'] } else { $null }
$NormalizeMedian = if ($Medians.Contains('accelerated-normalize')) { [double]$Medians['accelerated-normalize'] } else { $null }
function Get-ImprovementPercent([double]$Reference, [Nullable[double]]$Candidate) {
    if ($Reference -le 0 -or $null -eq $Candidate) { return $null }
    return [math]::Round((($Reference - [double]$Candidate) / $Reference) * 100, 2)
}
$ObserveVsBaselinePercent = Get-ImprovementPercent -Reference $BaselineMedian -Candidate $ObserveMedian
$NormalizeVsBaselinePercent = Get-ImprovementPercent -Reference $BaselineMedian -Candidate $NormalizeMedian

$Recommendation = 'No automatic cache-policy recommendation was made.'
$NormalizeVsObservePercent = $null
if ($CachePolicy -eq 'compare') {
    $NormalizationObserved = @($Results | Where-Object { $_.Mode -eq 'accelerated-normalize' -and $_.CacheFlagsNormalized }).Count -gt 0
    $NormalizationRetried = @($Results | Where-Object { $_.Mode -eq 'accelerated-normalize' -and $_.CachePolicyRetry }).Count -gt 0
    if ($ObserveMedian -gt 0) {
        $NormalizeVsObservePercent = [math]::Round((($ObserveMedian - $NormalizeMedian) / $ObserveMedian) * 100, 2)
    }
    if (-not $NormalizationObserved) {
        $Recommendation = 'Keep observe: TS4 did not present cache-bypass flags for normalization, so the policy had nothing to change.'
    } elseif ($NormalizationRetried) {
        $Recommendation = 'Keep observe: at least one normalized open required fallback to the original flags.'
    } elseif ($NormalizeVsObservePercent -ge 3.0) {
        $Recommendation = "Normalize is a candidate on this machine: median improved $NormalizeVsObservePercent% over observe with no open retry. Repeat the benchmark after a reboot before enabling it permanently."
    } else {
        $Recommendation = "Keep observe: normalization did not beat observe by the required 3% noise margin (measured $NormalizeVsObservePercent%)."
    }
}

$Results | Export-Csv -LiteralPath $CsvPath -NoTypeInformation -Encoding UTF8
$Report = [PSCustomObject]@{
    CreatedUtc = [DateTime]::UtcNow.ToString('o')
    RunsPerMode = $RunsPerMode
    RequestedCachePolicy = $CachePolicy
    MediansMs = $Medians
    ObserveVsBaselinePercent = $ObserveVsBaselinePercent
    NormalizeVsBaselinePercent = $NormalizeVsBaselinePercent
    NormalizeVsObservePercent = $NormalizeVsObservePercent
    CachePolicyRecommendation = $Recommendation
    SourceSafetyAudit = (-not $SkipSourceSafetyAudit)
    Results = $Results
}
$Report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $JsonPath -Encoding UTF8

Write-Host ''
foreach ($Mode in $Modes) {
    Write-Host ("{0,-24} {1} ms" -f $Mode, $Medians[$Mode])
}
if ($null -ne $ObserveVsBaselinePercent) {
    Write-Host "Observe versus baseline:   $ObserveVsBaselinePercent%"
}
if ($null -ne $NormalizeVsBaselinePercent) {
    Write-Host "Normalize versus baseline: $NormalizeVsBaselinePercent%"
}
if ($CachePolicy -eq 'compare') {
    Write-Host "Normalize versus observe:  $NormalizeVsObservePercent%"
    Write-Host $Recommendation
}
Write-Host "CSV:  $CsvPath"
Write-Host "JSON: $JsonPath"
