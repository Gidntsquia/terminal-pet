#!/usr/bin/env bash
# One round of the blind three-judge panel for the capybara frames (plans/PLAN.md, round 11).
#
#   scripts/capy_panel.sh "<what changed since the last round>"
#
# It commits the capybara sources (one commit per round, before judging), captures every
# frame of seated, walk, roll and the idles at 96x22 into plans/r11/round-<N>/, builds the
# coded judge pictures, asks three fresh `claude -p` judges in three steps each, and adds
# one line to plans/r11/JUDGE_LOG.md. The judge prompt is scripts/capy_panel_prompt.txt.
set -euo pipefail
cd "$(dirname "$0")/.."
exec plans/r8/venv/bin/python -I scripts/capy_panel.py "$@"
