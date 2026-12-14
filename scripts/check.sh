#!/bin/bash
# The project's check: tests, clippy and fmt. Finishes within 10 s on a warm build; the last line
# is the elapsed seconds.
# ~/.cargo/env on this machine exports CARGO_HOME=/tmp/agent-eval-work/c13-cache/cargo-home and
# CARGO_NET_OFFLINE=true (left by an old eval run). That folder holds no registry, so any shell
# that sourced the file fails with "no matching package named `crossterm` found". Clear both so
# cargo uses ~/.cargo, where the crates are.
unset CARGO_HOME CARGO_NET_OFFLINE
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.." || exit 1
start=$EPOCHREALTIME
cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check
rc=$?
awk -v r="$rc" -v a="$start" -v b="$EPOCHREALTIME" 'BEGIN { printf "check.sh: rc %d in %.1f s\n", r, b - a }'
exit $rc
