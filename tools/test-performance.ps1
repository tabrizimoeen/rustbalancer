<# Run from PowerShell; all compilation and workloads execute inside Ubuntu WSL. #>
[CmdletBinding()]
param(
    [ValidateSet('all', 'load', 'stress', 'soak', 'algorithms')]
    [string]$Suite = 'all',
    [ValidateRange(1, 1440)][int]$SoakMinutes = 30,
    [ValidateRange(1, 512)][int]$Clients = 16,
    [ValidateRange(1, 512)][int]$AlgorithmClients = 32,
    [ValidateRange(1, 10)][int]$Repeats = 3,
    [ValidateRange(1, 3600)][int]$AlgorithmSeconds = 20,
    [ValidateCount(3, 3)][int[]]$Weights = @(1, 1, 1),
    [string]$Distro = 'Ubuntu',
    [switch]$SkipBuild,
    [switch]$Verify,
    [switch]$Smoke,
    [switch]$IsolatedNetwork
)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$suiteArgs = @('tools/run_performance.py', '--suite', $Suite,
    '--soak-minutes', "$SoakMinutes", '--clients', "$Clients",
    '--algorithm-clients', "$AlgorithmClients", '--repeats', "$Repeats",
    '--algorithm-seconds', "$AlgorithmSeconds", '--weights')
$suiteArgs += $Weights | ForEach-Object { "$_" }
if ($SkipBuild) { $suiteArgs += '--skip-build' }
if ($Verify) { $suiteArgs += '--verify' }
if ($Smoke) { $suiteArgs += '--smoke' }
if ($IsolatedNetwork) {
    # A fresh loopback namespace avoids the host's NAT/conntrack rules. Drop
    # privileges before launching the runner, compiler, fixtures and proxy.
    $linuxUser = (& wsl.exe --distribution $Distro -- id -un).Trim()
    if ($LASTEXITCODE -ne 0 -or -not $linuxUser) { throw 'Cannot determine the WSL user.' }
    & wsl.exe --distribution $Distro --user root --cd $projectRoot -- `
        unshare --net -- bash tools/isolated-network.sh $linuxUser python3 @suiteArgs
} else {
    & wsl.exe --distribution $Distro --cd $projectRoot -- python3 @suiteArgs
}
exit $LASTEXITCODE
