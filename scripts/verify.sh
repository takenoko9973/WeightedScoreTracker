#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

skip_fmt=false
skip_clippy=false
skip_test=false
skip_deny=false
require_deny=false
for arg in "$@"; do
    case "$arg" in
        --skip-fmt) skip_fmt=true ;;
        --skip-clippy) skip_clippy=true ;;
        --skip-test) skip_test=true ;;
        --skip-deny) skip_deny=true ;;
        --require-deny) require_deny=true ;;
        *) printf 'verify: unknown option %s\n' "$arg" >&2; exit 2 ;;
    esac
done

run_stage() {
    local stage=$1 code
    shift
    if stage_output=$(cargo "$@" 2>&1); then
        return 0
    else
        code=$?
        printf 'verify: %s failed (exit %s)\n%s\n' "$stage" "$code" "$stage_output" >&2
        exit "$code"
    fi
}

summary=()
if ! "$skip_fmt"; then
    run_stage fmt fmt --all -- --check
    summary+=(fmt)
fi
if ! "$skip_clippy"; then
    run_stage Clippy clippy --locked --all-targets -- -D warnings
    summary+=(Clippy)
fi
if ! "$skip_test" || ! "$skip_deny"; then
    run_stage 'cargo --list' --list
    commands=${stage_output//$'\r'/}
fi
if ! "$skip_test"; then
    if grep -Eq '^[[:blank:]]+nextest[[:blank:]]*$' <<< "$commands"; then
        run_stage nextest nextest run --locked
        summary+=(nextest)
    else
        run_stage test test --locked
        summary+=(test)
    fi
fi
if ! "$skip_deny"; then
    if grep -Eq '^[[:blank:]]+deny[[:blank:]]*$' <<< "$commands"; then
        run_stage deny deny check
        summary+=(deny)
    elif "$require_deny"; then
        printf 'verify: deny failed (cargo-deny is not installed)\n' >&2
        exit 1
    else
        summary+=('deny skipped (cargo-deny is not installed)')
    fi
fi

if ((${#summary[@]} == 0)); then
    summary+=('all stages skipped')
fi
printf -v result '%s, ' "${summary[@]}"
printf 'verify: OK (%s)\n' "${result%, }"
