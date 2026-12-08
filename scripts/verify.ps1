param(
    [switch]$SkipFmt,
    [switch]$SkipClippy,
    [switch]$SkipTest,
    [switch]$SkipDeny,
    [switch]$RequireDeny
)

$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)

function Invoke-CargoStage {
    param([string]$Stage, [string[]]$CargoArgs)

    $cargo = Get-Command cargo -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $cargo) {
        [Console]::Error.WriteLine("verify: $Stage failed (cargo is not installed)")
        exit 127
    }
    # PowerShell 5.1 can surface redirected native stderr as error records.
    $ErrorActionPreference = 'Continue'
    $output = & $cargo @CargoArgs 2>&1
    $code = $LASTEXITCODE
    if ($code -ne 0) {
        [Console]::Error.WriteLine("verify: $Stage failed (exit $code)")
        foreach ($line in $output) { [Console]::Error.WriteLine($line.ToString()) }
        exit $code
    }
    $output
}

$summary = @()
if (-not $SkipFmt) {
    $null = Invoke-CargoStage 'fmt' @('fmt', '--all', '--', '--check')
    $summary += 'fmt'
}
if (-not $SkipClippy) {
    $null = Invoke-CargoStage 'Clippy' @('clippy', '--locked', '--all-targets', '--', '-D', 'warnings')
    $summary += 'Clippy'
}
if (-not $SkipTest -or -not $SkipDeny) {
    $commands = Invoke-CargoStage 'cargo --list' @('--list')
}
if (-not $SkipTest) {
    if ($commands -cmatch '^\s+nextest\s*$') {
        $null = Invoke-CargoStage 'nextest' @('nextest', 'run', '--locked')
        $summary += 'nextest'
    } else {
        $null = Invoke-CargoStage 'test' @('test', '--locked')
        $summary += 'test'
    }
}
if (-not $SkipDeny) {
    if ($commands -cmatch '^\s+deny\s*$') {
        $null = Invoke-CargoStage 'deny' @('deny', 'check')
        $summary += 'deny'
    } elseif ($RequireDeny) {
        [Console]::Error.WriteLine('verify: deny failed (cargo-deny is not installed)')
        exit 1
    } else {
        $summary += 'deny skipped (cargo-deny is not installed)'
    }
}

if ($summary.Count -eq 0) { $summary += 'all stages skipped' }
Write-Output ('verify: OK (' + ($summary -join ', ') + ')')
