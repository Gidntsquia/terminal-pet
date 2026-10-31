#!/bin/bash
# capy_gif.sh NAME SECONDS START_WAIT [CAPY_IDLE] [KEYS]: record the capybara at 96x22 at 10 fps into plans/stills/capy-r9-NAME.gif
set -u
cd "$(dirname "$0")/.."
name=$1; secs=$2; wait=$3; idle=${4:-}; keys=${5:-}
S=capygif$$; dir=$(mktemp -d); sock=$S
env_idle=""; [ -n "$idle" ] && env_idle="CAPY_IDLE=$idle"
tmux -L $sock new-session -d -x 96 -y 22 "env $env_idle ./target/release/terminal-pet --pet capybara --solo --seed 7"
sleep "$wait"
[ -n "$keys" ] && tmux -L $sock send-keys "$keys"
n=$((secs*10))
for i in $(seq 1 $n); do
  tmux -L $sock capture-pane -e -p > "$dir/f$(printf %04d $i).ans"
  sleep 0.1
done
tmux -L $sock kill-server
plans/r8/venv/bin/python - "$dir" "plans/stills/capy-r9-$name.gif" <<'P'
import sys, glob, importlib.util
from PIL import Image
spec = importlib.util.spec_from_file_location("a2p", "scripts/ansi2png.py"); a = importlib.util.module_from_spec(spec); spec.loader.exec_module(a)
d, out = sys.argv[1:]
fr = []
for f in sorted(glob.glob(d + "/*.ans")):
    a.main(f, f + ".png")
    im = Image.open(f + ".png").convert("RGB").crop((0, 0, 960, 440))
    fr.append(im.quantize(128))
fr[0].save(out, save_all=True, append_images=fr[1:], duration=100, loop=0)
print(out, len(fr))
P
rm -rf "$dir"
