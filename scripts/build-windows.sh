#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

target=x86_64-pc-windows-gnu
cargo build --release --locked --target "$target"
mkdir -p dist
cp -- "${CARGO_TARGET_DIR:-target}/$target/release/WeightedScoreTracker.exe" dist/WeightedScoreTracker.exe
printf 'Built dist/WeightedScoreTracker.exe\n'
