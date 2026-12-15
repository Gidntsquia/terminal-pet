"""Paths, tables and small helpers the capybara panel shares."""
import datetime
import hashlib
import json
import os
import re
import subprocess
import sys
from zoneinfo import ZoneInfo


ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PY = os.path.join(ROOT, "plans", "r8", "venv", "bin", "python")
FRAMES = os.path.join(ROOT, "scripts", "capy_frames.py")
CUT = os.path.join(ROOT, "scripts", "capy_calibration_frames.py")
PROMPT = os.path.join(ROOT, "scripts", "capy_panel_prompt.txt")
FILTER = os.path.join(ROOT, "scripts", "capy_panel_filter.txt")
OLD_PANEL_DIR = os.path.join(ROOT, "plans", "r12")
PANEL_DIR = os.path.join(ROOT, "plans", "r13")
LOG = os.path.join(PANEL_DIR, "JUDGE_LOG.md")
TSV = os.path.join(PANEL_DIR, "results.tsv")
FAULTS = os.path.join(PANEL_DIR, "faults.tsv")
PARAMS = os.path.join(PANEL_DIR, "params.json")
STATE = os.path.join(PANEL_DIR, "state.json")
CALIBRATED = os.path.join(PANEL_DIR, "calibrated.json")
REF = os.path.join(ROOT, "plans", "r8", "ref")
STILLS = os.path.join(ROOT, "plans", "stills")
JUDGE_HOME = os.path.expanduser("~/.cache/judge-panel")
ANSWER = "capybara"
JUDGES = 3
CANDS = 3
HOURS = 8.0
KEPT_BEST = "a05fd1a"
AT_ONCE = 2
STEP_TIMEOUT = 900
BASE_FRAMES = os.path.join(OLD_PANEL_DIR, "round-21", "ans")
REJECTED = [("round 11", os.path.join(ROOT, "plans", "r11", "round-3", "ans")),
            ("round 9", os.path.join(OLD_PANEL_DIR, "calib-r9"))]
ANIMS = [
    ("walk", 8, 4, "walk, the animal walking to the left, one full stride", ("standing",)),
    ("roll", 7, 4, "roll, the animal lying on its belly flops onto its side, onto its back, "
     "kicks its legs, tips back and ends on its belly again", ("lying",)),
    ("seated", 1, 1, "seated, the animal sitting at rest", ("sitting",)),
    ("graze", 2, 2, "graze, the animal standing, then lowering its head to graze", ("standing",)),
    ("stretch", 3, 3, "stretch, the animal standing and stretching forward", ("standing",)),
    ("liedown", 5, 3, "lie down, the animal going from standing to lying on its belly",
     ("standing", "lying")),
    ("getup", 5, 3, "get up, the animal going from sitting to standing", ("sitting", "standing")),
    ("situp", 5, 3, "sit up, the animal going from lying on its belly to sitting",
     ("lying", "sitting")),
    ("nap", 1, 1, "nap, the animal asleep lying on its belly", ("lying",)),
    ("wade", 4, 2, "wade, the animal standing in the water of its pool", ("standing", "swimming")),
]
NAMES = [anim[0] for anim in ANIMS]
SITTING = ("seated", "situp", "getup")
COUNTS = {anim[0]: anim[1] for anim in ANIMS}
PARTS = ("back", "neck", "head", "face", "legs", "feet", "coat")
SYNONYMS = {"body": "back", "belly": "back", "rump": "back", "torso": "back", "outline": "back",
            "back/body": "back", "barrel": "back", "throat": "neck", "ear": "head", "ears": "head",
            "skull": "head", "eye": "face", "eyes": "face", "nose": "face", "muzzle": "face",
            "snout": "face", "mouth": "face", "leg": "legs", "foot": "feet", "paws": "feet",
            "paw": "feet", "toes": "feet", "fur": "coat", "colour": "coat", "color": "coat",
            "colours": "coat", "colors": "coat"}
PARTS_MODULES = ("base", "head", "barrel", "legs", "drawing", "legs_posed", "poses", "colours",
                 "render", "emit")
PARAM_FILES = (
    [f"scripts/capy_parts/{name}.py" for name in PARTS_MODULES]
    + ["src/capybara.rs"]
    + [f"src/capybara/{name}.rs" for name in ("variants", "pose", "pet")]
    + ["src/capybara_art.rs"]
    + [f"src/capybara_art/{name}.rs"
       for name in ("layout", "scene", "template", "sprite", "coat", "body", "props")]
    + ["scripts/capy_parts.py"]
)
PANEL_MODULES = ("__main__", "common", "frames", "replies", "scoring", "reporting", "params",
                 "loop")
SOURCES = PARAM_FILES + ["src/capybara_frames.rs", "scripts/capy_frames.py",
                         "scripts/capy_panel.sh",
                         *(f"scripts/capy_panel/{name}.py" for name in PANEL_MODULES),
                         "scripts/capy_panel_prompt.txt", "scripts/capy_panel_filter.txt",
                         "scripts/capy_refsheet.py", "scripts/capy_calibration_frames.py", "AGENTS.md"]
CLAUDE = ["claude", "-p", "--input-format", "stream-json", "--output-format", "stream-json",
          "--verbose", "--model", "opus", "--effort", "medium", "--max-budget-usd", "6",
          "--max-turns", "40", "--tools", "", "--strict-mcp-config",
          "--disable-slash-commands", "--no-session-persistence"]
COLS = ["round", "cand", "commit", "score", "majors_per_animation", "posture_failures",
        "status", "target", "fault", "params", "time"]


def run(cmd, **kw):
    return subprocess.run(cmd, cwd=ROOT, check=True, text=True, **kw)


def out_of(cmd):
    return run(cmd, capture_output=True).stdout.strip()


def now_et():
    return datetime.datetime.now(ZoneInfo("America/New_York")).strftime("%Y-%m-%d %H:%M ET")


def file_hash(path):
    with open(path, "rb") as file:
        return hashlib.sha256(file.read()).hexdigest()[:16]


def hashes():
    return {"prompt": file_hash(PROMPT), "filter": file_hash(FILTER)}


def read_text(path):
    with open(path, encoding="utf-8") as file:
        return file.read()


def sections(path):
    text = read_text(path)
    if ANSWER in text.lower():
        sys.exit(f"{path} names the animal: take it out")
    out, name = {}, None
    for line in text.splitlines():
        match = re.match(r"=== (.+)$", line)
        if match:
            name = match.group(1).strip()
            out[name] = []
        elif name:
            out[name].append(line)
    return {key: "\n".join(body).strip() for key, body in out.items()}


def load(path, default=None):
    if not os.path.exists(path):
        return default
    with open(path) as file:
        return json.load(file)


def save(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".tmp", "w") as file:
        json.dump(data, file, indent=1)
    os.replace(path + ".tmp", path)
