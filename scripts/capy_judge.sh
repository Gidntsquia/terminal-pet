#!/usr/bin/env bash
# One judge round: scripts/capy_judge.sh standing|lying|soaking
# Exit 0 PASS, 1 FAIL, 2 tool error (nothing logged). See plans/PLAN.md R2-R4.
# DRY=N: a trial, not a round: the sheet goes to plans/r8/dry/, the judge is asked N times
# (each a fresh context) and the verdicts are printed, nothing is logged.
set -u
pose=${1:-}
cd "$(dirname "$0")/.." || exit 2
R=plans/r8; V=$R/venv/bin/python; LOG=plans/JUDGE_LOG.md
case $pose in
  standing) idle=walk; wait=2; items="A1 A2 A3 A4 A5 A6"; first=11;;
  lying)    idle=lie;  wait=5; items="A1 A2 A4 A6 A8"; first=1;;
  soaking)  idle=soak; wait=17; items="A1 A2 A6 A9"; first=1;;
  *) echo "usage: $0 standing|lying|soaking" >&2; exit 2;;
esac
[ -x "$V" ] || { echo "no venv $V" >&2; exit 2; }
. ~/.cargo/env
cargo build --release 2>&1 | tail -1 | grep -q Finished || { echo "build failed" >&2; exit 2; }
n=$(grep -c "^r[0-9]* $pose " "$LOG" 2>/dev/null); n=$((first + n))
sock=cj$$; tmp=$(mktemp -d "$R/tmp.XXXXXX"); trap 'tmux -L $sock kill-server 2>/dev/null; rm -rf "$tmp"' EXIT
tmux -L $sock new-session -d -x 96 -y 22 "CAPY_IDLE=$idle ./target/release/terminal-pet --pet capybara --solo --seed 7" || exit 2
sleep $wait
# standing: the walk crosses the pane, so take frames 0.5 s apart; the sheet uses the first
# one with the whole animal in the pane (and the next one to see which way it walks)
frames=
for k in 0 1 2 3 4 5 6 7 8 9 10 11; do
  tmux -L $sock capture-pane -e -p > "$tmp/a$k.ansi" || exit 2
  $V -I scripts/ansi2png.py "$tmp/a$k.ansi" "$tmp/a$k.png" || exit 2
  frames="$frames $tmp/a$k.png"
  [ $pose = standing ] || break
  sleep 0.5
done
sheet=$R/sheets/$pose-r$n.png
dry=${DRY:-0}
[ "$dry" -gt 0 ] && { mkdir -p $R/dry; sheet=$R/dry/$pose-$(date +%H%M%S).png; }
$V -I scripts/capy_sheet.py "$pose" "$sheet" $frames || exit 2
case $pose in
 standing) apps="A1 Head a brick: nose-to-ear 1/4 of body length, 2/3 of body depth tall; nose tall, blunt, overhanging the mouth; chin set back; deep jaw. A2 Eye small in the upper rear half; ear small, round, on the crown at the back; nostril at the top front of the nose. A3 No neck; chest drops nearly vertically from chin to forelegs. A4 Barrel ~3x long as deep, ~2x long as tall; one arch peaking over the hips; steep round rump; no tail. A5 Legs short (~1/4 of shoulder height visible), forelegs under the shoulder, hind leg a thick thigh in the rump; legs darkest. A6 Coat even reddish brown, darker ridge, paler belly, no bib.";;
 lying) apps="A1 Head a brick: nose tall, blunt, overhanging the mouth; chin set back; deep jaw. A2 Eye small in the upper rear half; ear small, round, on the crown at the back; nostril at the top front of the nose. A4 Barrel ~3x long as deep; one low arch; steep round rump; no tail. A6 Coat even reddish brown, darker ridge, paler belly, no bib. A8 Lying: flat on the belly, chin on the ground, low arch, legs tucked or out behind.";;
 soaking) apps="A1 Head a brick: nose tall, blunt, overhanging the mouth; deep jaw. A2 Eye small in the upper rear half; ear small, round, on the crown at the back; nostril at the top front of the nose. A6 Coat even reddish brown, darker ridge. A9 Soaking: only the head top (ears, eyes, nostrils) and the top of the back above the water.";;
esac
prompt="Read the image $PWD/$sheet with the Read tool. Row 1 is a reference photo of a capybara, row 2 the pixel-art sprite being judged (a terminal drawing, so coarse), then both blurred (squint test). Judge the sprite only. Question: would you name this animal a capybara, unprompted? Checklist for the pose ($pose): $apps
Reply with exactly these lines and nothing else, no 'partly' or 'mostly': first 'CAPY=YES' or 'CAPY=NO'; then one line per item in this order: $items, each 'A<n>=MET' or 'A<n>=NOT'; then 'FIX: <one sentence naming one shape change>'."
ask() {
  verdict=
  for try in 1 2; do
    out=$(cd /tmp && timeout 300 claude -p --model opus --effort medium --allowedTools Read --output-format text "$prompt" 2>/dev/null)
    ok=1; echo "$out" | grep -qE '^CAPY=(YES|NO)$' || ok=0
    for i in $items; do echo "$out" | grep -qE "^$i=(MET|NOT)$" || ok=0; done
    echo "$out" | grep -q '^FIX: ' || ok=0
    [ $ok = 1 ] && { verdict=$out; break; }
  done
  [ -n "$verdict" ] || { echo "judge reply did not parse: $out" >&2; return 2; }
  capy=$(echo "$verdict" | sed -n 's/^CAPY=//p' | head -1)
  pass=1; [ "$capy" = YES ] || pass=0; its=
  for i in $items; do v=$(echo "$verdict" | sed -n "s/^$i=//p" | head -1); its="$its $i=$v"; [ "$v" = MET ] || pass=0; done
  fix=$(echo "$verdict" | sed -n 's/^FIX: //p' | head -1 | tr '\n' ' ')
  res=FAIL; [ $pass = 1 ] && res=PASS
  return 0
}
if [ "$dry" -gt 0 ]; then
  for k in $(seq "$dry"); do (ask && echo "dry $pose $res CAPY=$capy$its FIX=$fix") & done; wait
  echo "sheet=$sheet"; exit 0
fi
ask || exit 2
echo "r$n $pose $res CAPY=$capy$its FIX=$fix sheet=$sheet commit=$(git rev-parse --short HEAD)" | tee -a "$LOG"
[ $pass = 1 ] && exit 0 || exit 1
