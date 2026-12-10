#!/usr/bin/env bash
# One round of the round-12 fault-finding three-judge panel for the capybara frames
# (plans/PLAN.md, round 12); the work is in scripts/capy_panel.py.
#
#   scripts/capy_panel.sh "<what changed since the last round>"
#   scripts/capy_panel.sh --judge-dir <folder> [--label <name>]   # judge dumps, no commit
#   scripts/capy_panel.sh --calibrate                              # the rejected sets
#   scripts/capy_panel.sh --no-judge                               # pictures only
#
# A round commits the capybara sources, captures every frame at 96x22 into
# plans/r12/round-<N>/, asks three fresh `claude -p` judges (blind step first, then the
# faults beside uncaptioned photos) and adds one line to plans/r12/JUDGE_LOG.md. The judge
# prompt is scripts/capy_panel_prompt.txt.
set -euo pipefail
cd "$(dirname "$0")/.."
exec plans/r8/venv/bin/python -I scripts/capy_panel.py "$@"
