#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

check_docs=0
check_headers=0
check_unsafe_lint=0
for arg in "$@"; do
    case "$arg" in
        --check-docs) check_docs=1 ;;
        --check-headers) check_headers=1 ;;
        --check-unsafe-lint) check_unsafe_lint=1 ;;
        *) printf 'check-structure: unknown option %s\n' "$arg" >&2; exit 2 ;;
    esac
done

shopt -s globstar nullglob
sources=(src/**/*.rs)
if ((${#sources[@]} == 0)); then
    printf 'check-structure: no Rust source files found\n' >&2
    exit 1
fi

failed=0
awk -v check_headers="$check_headers" '
function report(file, line, message) {
    printf "%s:%d: %s\n", file, line, message
    failed = 1
}

function inspect_source(file, count,    i, line, dependency, heading, prefix, source, allowance_line, parts) {
    split(file, parts, "/")
    for (i = 1; i <= count; i++) {
        line = lines[i]
        if (line !~ /^[[:blank:]]*\/\//) {
            source = source line "\n"
            if ((parts[2] in forbidden) && match(line, forbidden[parts[2]])) {
                dependency = substr(line, RSTART, RLENGTH)
                sub(/^[^[:alnum:]_]/, "", dependency)
                sub(/[^[:alnum:]_]$/, "", dependency)
                report(file, i, "forbidden dependency: " dependency)
            }
        } else {
            source = source "\n"
        }

        if (!check_headers || line !~ separator_pattern) continue

        heading = lines[i + 1]
        prefix = substr(line, 1, length(line) - 65)
        if (i + 2 > count || lines[i + 2] != line || index(heading, prefix) != 1 ||
            substr(heading, length(prefix) + 1) !~ /^[^[:space:]]/ || heading ~ separator_pattern) {
            report(file, i, "expected a three-line heading with matching indentation")
            continue
        }
        if (match(tolower(heading), generic_heading)) {
            report(file, i + 1, "generic heading: " substr(heading, RSTART, RLENGTH))
        }
        source = source "\n\n"
        i += 2
    }

    allowance_line = 1
    while (match(source, unsafe_allowance)) {
        line = substr(source, 1, RSTART - 1)
        allowance_line += gsub(/\n/, "", line)
        report(file, allowance_line, "unsafe lint allowance")
        line = substr(source, RSTART, RLENGTH)
        allowance_line += gsub(/\n/, "", line)
        source = substr(source, RSTART + RLENGTH)
    }
}

BEGIN {
    boundary = "(^|[^[:alnum:]_])"
    end_word = "([^[:alnum:]_]|$)"
    crate = "crate[[:blank:]]*::[[:blank:]]*"
    gui = "(eframe|egui|egui_plot|wgpu|winit)"
    forbidden["domain"] = boundary "(" crate "(application|infrastructure|ui)|" gui "|serde_json|num_format)" end_word
    forbidden["application"] = boundary "(" crate "(infrastructure|ui)|" gui "|serde|serde_json|chrono)" end_word
    forbidden["infrastructure"] = boundary "(" crate "ui|" gui "|serde|chrono|num_format)" end_word
    forbidden["ui"] = boundary "(" crate "(application|infrastructure)|serde_json|wgpu|winit)" end_word
    unsafe_allowance = "#[[:space:]]*!?[[:space:]]*\\[[[:space:]]*allow[[:space:]]*\\(([^)]*,)?[[:space:]]*unsafe_[[:alnum:]_]+"
    separator_pattern = "^[[:blank:]]*// "
    for (i = 0; i < 65; i++) separator_pattern = separator_pattern "="
    separator_pattern = separator_pattern "$"
    generic_heading = "内部ロジック|ヘルパー|参照系ヘルパー|操作系ロジック|public|private"
}

FNR == 1 {
    if (count) inspect_source(file, count)
    for (i in lines) delete lines[i]
    file = FILENAME
    count = 0
}

{
    sub(/\r$/, "")
    lines[++count] = $0
}

END {
    if (count) inspect_source(file, count)
    if (failed) exit 1
}
' "${sources[@]}" >&2 || failed=1

if ((check_docs)); then
    for doc in README.md AGENTS.md; do
        paths=$(awk '
        {
            line = $0
            while (match(line, /(^|[^[:alnum:]_])src\/([[:alnum:]_.-]+\/)*[[:alnum:]_-][[:alnum:]_.-]*\.[[:alnum:]_-]+/)) {
                path = substr(line, RSTART, RLENGTH)
                sub(/^.?src\//, "src/", path)
                print NR, path
                line = substr(line, RSTART + RLENGTH)
            }
        }
        ' "$doc")
        while read -r line path; do
            if [[ -n $path && ! -f $path ]]; then
                printf '%s:%s: missing source file: %s\n' "$doc" "$line" "$path" >&2
                failed=1
            fi
        done <<< "$paths"
    done
fi

if ((check_unsafe_lint)); then
    if ! awk '
        /^[[:blank:]]*\[/ { rust_lints = ($0 ~ /^[[:blank:]]*\[lints\.rust\][[:blank:]]*(#.*)?\r?$/) }
        rust_lints && /^[[:blank:]]*unsafe_code[[:blank:]]*=[[:blank:]]*("forbid"|\047forbid\047)[[:blank:]]*(#.*)?\r?$/ { found = 1 }
        END { exit !found }
    ' Cargo.toml; then
        printf '%s\n' 'Cargo.toml: expected unsafe_code = "forbid" in [lints.rust]' >&2
        failed=1
    fi
fi

if ((failed)); then exit 1; fi
printf 'check-structure: OK\n'
