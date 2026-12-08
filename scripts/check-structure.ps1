param(
    [switch]$CheckDocs,
    [switch]$CheckHeaders,
    [switch]$CheckUnsafeLint
)

$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)

$guiCrates = '\b(eframe|egui|egui_plot)\b'
$backendCrates = '\b(wgpu|winit)\b'
$forbiddenDependencies = @{
    domain = "\bcrate\s*::\s*(application|infrastructure|ui)\b|$guiCrates|$backendCrates|\b(serde_json|num_format)\b"
    application = "\bcrate\s*::\s*(infrastructure|ui)\b|$guiCrates|$backendCrates|\b(serde|serde_json|chrono)\b"
    infrastructure = "\bcrate\s*::\s*ui\b|$guiCrates|$backendCrates|\b(serde|chrono|num_format)\b"
    ui = "\bcrate\s*::\s*(application|infrastructure)\b|$backendCrates|\bserde_json\b"
}
$unsafeAllowance = '#\s*!?\s*\[\s*allow\s*\((?:[^)]*,)?\s*unsafe_[a-zA-Z0-9_]+\b'
$separator = '// ' + ('=' * 65)
$genericHeading = [regex]::Unescape('\u5185\u90e8\u30ed\u30b8\u30c3\u30af|\u30d8\u30eb\u30d1\u30fc|\u53c2\u7167\u7cfb\u30d8\u30eb\u30d1\u30fc|\u64cd\u4f5c\u7cfb\u30ed\u30b8\u30c3\u30af|Public|Private')
$issues = New-Object 'System.Collections.Generic.List[string]'

foreach ($file in Get-ChildItem -LiteralPath src -Recurse -File -Filter '*.rs') {
    $path = $file.FullName.Substring($PWD.Path.Length + 1).Replace('\', '/')
    $layer = ($path -split '/')[1]
    $dependency = $forbiddenDependencies[$layer]
    $lines = @(Get-Content -LiteralPath $file.FullName -Encoding UTF8)

    for ($i = 0; $i -lt $lines.Count; $i++) {
        $line = $lines[$i]
        if ($dependency -and $line -cnotmatch '^\s*//' -and $line -cmatch $dependency) {
            $issues.Add(('{0}:{1}: forbidden dependency: {2}' -f $path, ($i + 1), $Matches[0]))
        }
        if (-not $CheckHeaders -or $line.TrimStart() -cne $separator) { continue }

        $indent = $line.Substring(0, $line.Length - $separator.Length)
        $headingPrefix = "$indent// "
        if ($i + 2 -ge $lines.Count -or $lines[$i + 2] -cne $line -or
            $lines[$i + 1] -cnotmatch ('^' + [regex]::Escape($headingPrefix) + '\S') -or
            $lines[$i + 1].TrimStart() -ceq $separator) {
            $issues.Add(('{0}:{1}: expected a three-line heading with matching indentation' -f $path, ($i + 1)))
            continue
        }
        if ($lines[$i + 1] -match $genericHeading) {
            $issues.Add(('{0}:{1}: generic heading: {2}' -f $path, ($i + 2), $Matches[0]))
        }
        $i += 2
    }

    $source = $lines -join "`n"
    foreach ($match in [regex]::Matches($source, $unsafeAllowance)) {
        $lineNumber = [regex]::Matches($source.Substring(0, $match.Index), "`n").Count + 1
        if ($lines[$lineNumber - 1] -cnotmatch '^\s*//') {
            $issues.Add(('{0}:{1}: unsafe lint allowance' -f $path, $lineNumber))
        }
    }
}

if ($CheckDocs) {
    $sourcePath = '\bsrc/(?:[a-zA-Z0-9_.-]+/)*[a-zA-Z0-9_-][a-zA-Z0-9_.-]*\.[a-zA-Z0-9_-]+'
    foreach ($doc in 'README.md', 'AGENTS.md') {
        $lineNumber = 0
        foreach ($line in Get-Content -LiteralPath $doc -Encoding UTF8) {
            $lineNumber++
            foreach ($match in [regex]::Matches($line, $sourcePath)) {
                if (-not (Test-Path -LiteralPath $match.Value -PathType Leaf)) {
                    $issues.Add(('{0}:{1}: missing source file: {2}' -f $doc, $lineNumber, $match.Value))
                }
            }
        }
    }
}

if ($CheckUnsafeLint) {
    $rustLints = $false
    $hasUnsafeLint = $false
    foreach ($line in Get-Content -LiteralPath Cargo.toml -Encoding UTF8) {
        if ($line -cmatch '^\s*\[') {
            $rustLints = $line -cmatch '^\s*\[lints\.rust\]\s*(#.*)?$'
        }
        if ($rustLints -and $line -cmatch '^\s*unsafe_code\s*=\s*("forbid"|''forbid'')\s*(#.*)?$') {
            $hasUnsafeLint = $true
            break
        }
    }
    if (-not $hasUnsafeLint) {
        $issues.Add('Cargo.toml: expected unsafe_code = "forbid" in [lints.rust]')
    }
}

if ($issues.Count -gt 0) {
    foreach ($issue in $issues) { [Console]::Error.WriteLine($issue) }
    exit 1
}
Write-Output 'check-structure: OK'
