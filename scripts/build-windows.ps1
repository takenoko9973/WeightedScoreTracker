param([string]$Target)

$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)

$cargoArgs = @('build', '--release', '--locked')
$targetDir = 'target'
if ($env:CARGO_TARGET_DIR) { $targetDir = $env:CARGO_TARGET_DIR }
if ($Target) {
    $cargoArgs += @('--target', $Target)
    $targetDir = Join-Path $targetDir $Target
}

& cargo @cargoArgs
$code = $LASTEXITCODE
if ($code -ne 0) { exit $code }

$artifact = Join-Path $targetDir 'release/WeightedScoreTracker.exe'
$null = New-Item -ItemType Directory -Path dist -Force
Copy-Item -LiteralPath $artifact -Destination 'dist/WeightedScoreTracker.exe' -Force
Write-Output 'Built dist/WeightedScoreTracker.exe'
