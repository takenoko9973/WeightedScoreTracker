param([string]$Target)

$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)

$cargoArgs = @('build', '--release', '--locked', '--message-format=json-render-diagnostics', '--bin', 'WeightedScoreTracker')
if ($Target) {
    $cargoArgs += @('--target', $Target)
}

$originalEncoding = [Console]::OutputEncoding
try {
    [Console]::OutputEncoding = [Text.Encoding]::UTF8
    $messages = & cargo @cargoArgs
    $code = $LASTEXITCODE
} finally {
    [Console]::OutputEncoding = $originalEncoding
}

$artifacts = @(foreach ($line in $messages) {
    $message = ConvertFrom-Json -InputObject $line
    if ($message.reason -ceq 'compiler-message' -and $message.message.rendered) {
        [Console]::Error.Write($message.message.rendered)
    }
    if ($message.reason -ceq 'compiler-artifact' -and $message.target.name -ceq 'WeightedScoreTracker' -and
        $message.target.kind -ccontains 'bin' -and $message.executable) {
        $message.executable
    }
})
if ($code -ne 0) { exit $code }
if ($artifacts.Count -ne 1 -or [IO.Path]::GetExtension($artifacts[0]) -ne '.exe') {
    throw 'Expected one Windows executable in the Cargo build output.'
}

$null = New-Item -ItemType Directory -Path dist -Force
Copy-Item -LiteralPath $artifacts[0] -Destination 'dist/WeightedScoreTracker.exe' -Force
Write-Output 'Built dist/WeightedScoreTracker.exe'
