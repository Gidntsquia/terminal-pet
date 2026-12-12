#!/bin/bash
# usage: scripts/capy_demo.sh <walk|lie|nap|graze|stretch|soak|roll|situp|getup> [breed]
# Runs the capybara alone with that animation first (CAPY_IDLE), in this terminal; best at 96x22.
# roll: press space once it sits. situp: it lies down, then sits up after about 8 s.
# getup: the seated capybara gets up at once (the stretch's first second).
set -e
cd "$(dirname "$0")/.."
bin=target/release/terminal-pet
[ -x "$bin" ] || env -u CARGO_HOME -u CARGO_NET_OFFLINE cargo build --release
a="${1:-walk}"; breed="${2:-brown}"
case "$a" in
  walk|lie|nap|graze|stretch|soak) idle="$a" ;;
  situp) idle=lie ;;
  getup) idle=stretch ;;
  roll) idle="" ;;
  *) echo "unknown animation $a"; exit 1 ;;
esac
if [ -n "$idle" ]; then CAPY_IDLE="$idle" exec "$bin" --pet capybara --solo --breed "$breed"
else exec "$bin" --pet capybara --solo --breed "$breed"; fi
