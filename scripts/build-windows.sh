#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

target=x86_64-pc-windows-gnu
binary=WeightedScoreTracker
artifact=$(cargo build --release --locked --target "$target" \
    --message-format=json-render-diagnostics --bin "$binary" |
    jq -nr --arg binary "$binary" '
        [inputs |
            if .reason == "compiler-message" then
                (.message.rendered // empty | stderr | empty)
            elif .reason == "compiler-artifact" and .target.name == $binary
                and (.target.kind | index("bin")) and .executable != null then
                .executable
            else empty end
        ] |
        if length == 1 and (.[0] | endswith(".exe")) then .[0]
        else error("Expected one Windows executable in the Cargo build output.") end
    ')
mkdir -p dist
cp -- "$artifact" dist/WeightedScoreTracker.exe
printf 'Built dist/WeightedScoreTracker.exe\n'
