<# Run Linux protocol/profile tools while temporarily preventing idle sleep. #>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$RustBalancer,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [ValidateSet('protocols','profiles','tcp-profiles','selection-study')][string]$Mode = 'protocols',
    [string]$BeforeBinary,
    [ValidateRange(1,300)][int]$Seconds = 30,
    [ValidateRange(3,10)][int]$Repeats = 3,
    [ValidateRange(200,10000)][int]$Requests = 1000,
    [ValidateSet('http1','h2c')][string]$ProfileCase = 'http1',
    [string]$Distro = 'Ubuntu',
    [switch]$Smoke
)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
if ($Mode -eq 'selection-study' -and (-not $BeforeBinary -or $Smoke)) { throw 'selection-study requires BeforeBinary and does not support Smoke.' }
if (-not $OutputDirectory.StartsWith('/')) { throw 'OutputDirectory must be an absolute Linux path outside the checkout.' }
$powerStart = [DateTimeOffset]::UtcNow
if (-not ('RustBalancerProtocolPower' -as [type])) {
    Add-Type @'
using System.Runtime.InteropServices;
public static class RustBalancerProtocolPower {
    [StructLayout(LayoutKind.Sequential)]
    public struct PowerStatus {
        public byte ACLineStatus, BatteryFlag, BatteryLifePercent, SystemStatusFlag;
        public uint BatteryLifeTime, BatteryFullLifeTime;
    }
    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool GetSystemPowerStatus(out PowerStatus status);
    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern uint SetThreadExecutionState(uint flags);
}
'@
}
$powerStatus = [RustBalancerProtocolPower+PowerStatus]::new()
$powerKnown = [RustBalancerProtocolPower]::GetSystemPowerStatus([ref]$powerStatus)
if (-not $Smoke -and (-not $powerKnown -or $powerStatus.ACLineStatus -ne 1)) {
    throw 'Connect AC power before non-smoke benchmarks/profiles; Modern Standby may expire wake requests on battery.'
}
$previousState = [RustBalancerProtocolPower]::SetThreadExecutionState([uint32]2147483651)
if ($previousState -eq 0) { throw 'Cannot acquire the temporary system/display wake request.' }
try {
    $linuxUser = (& wsl.exe --distribution $Distro -- id -un).Trim()
    if ($LASTEXITCODE -ne 0 -or -not $linuxUser) { throw 'Cannot determine the WSL user.' }
    $runner = if ($Mode -eq 'selection-study') { 'tools/selection_study.py' } elseif ($Mode -eq 'tcp-profiles') { 'tools/tcp_profile.py' } else { 'tools/protocol_baseline.py' }
    $runnerArgs = if ($Mode -eq 'selection-study') { @($runner,'--before',$BeforeBinary,'--after',$RustBalancer,'--output',$OutputDirectory,'--seconds',"$Seconds") } else { @($runner, '--rustbalancer', $RustBalancer, '--output', $OutputDirectory) }
    if ($Mode -in @('protocols','profiles')) {
        $runnerArgs += @('--mode', $Mode, '--seconds', "$Seconds", '--repeats', "$Repeats", '--profile-case', $ProfileCase)
        if ($Smoke) { $runnerArgs += '--smoke' }
    }
    $effectiveRequests = if ($Smoke -and $Mode -eq 'tcp-profiles') { 200 } else { $Requests }
    if ($Mode -ne 'selection-study') { $runnerArgs += @('--requests', "$effectiveRequests") }
    & wsl.exe --distribution $Distro --user root --cd $projectRoot -- `
        unshare --net -- bash tools/isolated-network.sh $linuxUser python3 @runnerArgs
    $runnerExit = $LASTEXITCODE
    $windowsOutput = (& wsl.exe --distribution $Distro -- wslpath -w $OutputDirectory).Trim()
    if ($LASTEXITCODE -ne 0) { throw 'Cannot resolve the result directory for power-event audit.' }
    $reportPath = Join-Path $windowsOutput 'results.json'
    if (Test-Path -LiteralPath $reportPath) {
        $powerEnd = [DateTimeOffset]::UtcNow
        $powerErrors = @()
        $powerEvents = @(Get-WinEvent -FilterHashtable @{
            LogName='System'; ProviderName='Microsoft-Windows-Kernel-Power'
            Id=@(42,107,506,507); StartTime=$powerStart.LocalDateTime; EndTime=$powerEnd.LocalDateTime
        } -ErrorAction SilentlyContinue -ErrorVariable powerErrors)
        $realErrors = @($powerErrors | Where-Object { $_.FullyQualifiedErrorId -notlike 'NoMatchingEventsFound*' })
        $quality = @{
            start_utc=$powerStart.UtcDateTime.ToString('o'); end_utc=$powerEnd.UtcDateTime.ToString('o')
            query_success=($realErrors.Count -eq 0); idle_wake_request_acquired=$true
            initial_ac_line_status=$powerStatus.ACLineStatus
            uninterrupted=($realErrors.Count -eq 0 -and $powerEvents.Count -eq 0)
            events=@($powerEvents | ForEach-Object { @{id=$_.Id; time_utc=$_.TimeCreated.ToUniversalTime().ToString('o')} })
        }
        $report = Get-Content -LiteralPath $reportPath -Raw | ConvertFrom-Json
        $report | Add-Member -NotePropertyName workload_passed -NotePropertyValue ([bool]$report.passed) -Force
        if (-not $quality.uninterrupted) { $report.passed = $false }
        $report | Add-Member -NotePropertyName quality_audit -NotePropertyValue $quality -Force
        $encoding = [Text.UTF8Encoding]::new($false)
        [IO.File]::WriteAllText($reportPath, ($report | ConvertTo-Json -Depth 24), $encoding)
        [IO.File]::WriteAllText((Join-Path $windowsOutput 'power-audit.json'), ($quality | ConvertTo-Json -Depth 8), $encoding)
        if (-not $quality.uninterrupted) { throw 'Power audit failed: suspend/resume events occurred or the event log could not be checked.' }
    } else {
        throw "Runner did not create results.json (exit $runnerExit); cannot verify the run."
    }
    if ($runnerExit -ne 0) { throw "Protocol/profile runner failed (exit $runnerExit)." }
} finally {
    $null = [RustBalancerProtocolPower]::SetThreadExecutionState($previousState)
}
