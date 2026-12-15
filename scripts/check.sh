#!/bin/bash
set -euo pipefail
# ~/.cargo/env here exports a CARGO_HOME with no registry, so cargo must not inherit it.
unset CARGO_HOME CARGO_NET_OFFLINE
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."
start=$EPOCHREALTIME

history_words='round[- ]?[0-9]|rounds? [0-9]|(since|until) round|judges?|the owner|20[0-9]{2}-[0-9]{2}-[0-9]{2}'
history_words+='|before:|R[0-9]+:|candidate [0-9]|(was|were) [0-9]|earlier value'
numbered_name='\b(R|ROUND_?)[0-9]+\b|\b(\w*_)?round_?[0-9]+\w*|\b\w+_[rR][0-9]+\b|\b[rR][0-9]+_[A-Za-z]\w*'

mapfile -t sources < <(git ls-files src scripts | grep -E '\.(rs|py|sh)$' | grep -v '^src/capybara_frames\.rs$')

comments() {
    local file
    for file in "$@"; do
        case "$file" in
            *.rs) grep -HnE '^[[:space:]]*//' "$file" || true ;;
            *) grep -HnE '^[[:space:]]*#[^!]' "$file" || true ;;
        esac
    done
}

count() {
    local label=$1 found=$2 n=0
    if [[ -n "$found" ]]; then
        n=$(wc -l <<<"$found")
        echo "$found"
    fi
    echo "$label: $n"
    ((failures += n)) || true
}

failures=0
count "history comments" "$(comments "${sources[@]}" | grep -iE "$history_words" || true)"
count "banners" "$(comments "${sources[@]}" | grep -E '(//|#)[[:space:]]*[-=#*~_]{4,}' || true)"
count "round-numbered names" "$({
    printf '%s\n' "${sources[@]}" | grep -E "$numbered_name"
    grep -HnvE '^[[:space:]]*(//|#[^!\[])' "${sources[@]}" | sed -E 's#plans/r[0-9]+##g' | grep -E "$numbered_name"
} || true)"
count "files over 3% comments" "$(for file in "${sources[@]}"; do
    lines=$(wc -l <"$file")
    commented=$(comments "$file" | wc -l)
    if ((commented * 100 > lines * 3)); then
        echo "$file: $commented of $lines lines"
    fi
done)"

rc=0
if ((failures > 0)); then
    rc=1
else
    { cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check; } || rc=$?
fi
awk -v r="$rc" -v a="$start" -v b="$EPOCHREALTIME" 'BEGIN { printf "check.sh: rc %d in %.1f s\n", r, b - a }'
exit "$rc"
