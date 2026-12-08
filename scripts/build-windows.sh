#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

target=x86_64-pc-windows-gnu
binary=WeightedScoreTracker
cargo_status=0
messages=$(cargo build --release --locked --target "$target" \
    --message-format=json-render-diagnostics --bin "$binary") || cargo_status=$?
jq_status=0
artifact=$(jq -nr --arg binary "$binary" --argjson cargo_status "$cargo_status" '
        [inputs |
            if .reason == "compiler-message" then
                (.message.rendered // empty | stderr | empty)
            elif .reason == "compiler-artifact" and .target.name == $binary
                and (.target.kind | index("bin")) and .executable != null then
                .executable
            else empty end
        ] |
        if $cargo_status != 0 then empty
        elif length == 1 and (.[0] | endswith(".exe")) then .[0]
        else error("Expected one Windows executable in the Cargo build output.") end
    ' <<< "$messages") || jq_status=$?
if ((cargo_status != 0)); then exit "$cargo_status"; fi
if ((jq_status != 0)); then exit "$jq_status"; fi
mkdir -p dist
cp -- "$artifact" dist/WeightedScoreTracker.exe
printf 'Built dist/WeightedScoreTracker.exe\n'
