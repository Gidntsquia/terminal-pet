#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
exec plans/r8/venv/bin/python -I scripts/capy_panel.py "$@"
