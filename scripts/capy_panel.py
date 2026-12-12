#!/usr/bin/env python3
"""The round-13 capybara worker/judge loop (run capy_panel.sh): judge, score, keep or reset.

    capy_panel.sh --calibrate          judge the two sets the owner rejected (round 11's last
                                       frames and the round-9 GIF frames) with the whole
                                       pipeline and log the result; every judge must FAIL both
    capy_panel.sh --import             rounds 1-20 of the round-12 panel into results.tsv
                                       (status old-prompt, parameters diffed from git)
    capy_panel.sh --baseline           round 1's first step: score the kept best (HEAD)
    capy_panel.sh --history [ANIM]     the 20 best rows and every row for an animation
    capy_panel.sh --cand K "<fault>" "<change>"
                                       the working tree is candidate K (1-3) of this round:
                                       check its parameters against the table, run the posture
                                       checks, commit it on branch r13/r<N>-c<K>, capture its
                                       frames, and return to the kept best
    capy_panel.sh --judge-round        judge this round's candidates, write their rows, keep
                                       the lowest score if it beats the kept best, else reset
    capy_panel.sh --status             the kept best, the round, the time left of the 8 hours
    capy_panel.sh --rejudge            one more draw of judges on the baseline's frames and the
                                       kept best's; rows in plans/r13/rejudge.tsv, nothing kept
    capy_panel.sh --no-judge           capture and build pictures only, into plans/r13/preview/

A judged set's score is its count of confirmed majors over three judges and all animations.
Each judge is one fresh `claude -p` conversation (at most two at once), run in a neutral
folder (~/.cache/judge-panel/j<k>) so no project file, commit message or path says what the
animal is or that a set is new; the prompt is scripts/capy_panel_prompt.txt:
  1. blind: one walk frame alone with a 4-letter code; the reply is CODES= and ANIMAL=,
  2. each animation's frames (one coded strip) beside uncaptioned photos (photo 028 and
     Muybridge Plate 746 standing, kilby and sleeping lying, the sitting photo for seated,
     getup and situp, photo 055 for wading); the reply is CODES=, OVERALL=<one sentence> and
     zero or more FAULT=<photos show> | <drawing shows> | <part> | <major|minor> | <1-5>,
  3. rank: the strips again in a shuffled order; the reply is RANK=<codes, worst first>.
Then one second-pass conversation per set (scripts/capy_panel_filter.txt) sees every major
beside its frames and photos and answers CONFIRM or REJECT; a major counts when confirmed.
A reply the script cannot read is asked for again once in the same conversation; a second
bad reply, or a run that dies twice, is an ERROR (status crash).

PASS: all three judges name the animal blind and no confirmed major is left. A candidate is
kept (main fast-forwarded to it) when it has the round's lowest score, that score is below
the kept best's, all three judges name the animal, and its posture failures
(`capy_parts.py measure`) are no more than the kept best's; otherwise git stays on the kept
best. The round's target is the animation most judges rank worst among those with a confirmed
major. Rounds run only after a calibration of the same two prompts (plans/r13/calibrated.json).
"""
import ast
import base64
import datetime
import hashlib
import json
import os
import random
import re
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from zoneinfo import ZoneInfo

from PIL import Image, ImageOps

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PY = os.path.join(ROOT, "plans", "r8", "venv", "bin", "python")
FRAMES = os.path.join(ROOT, "scripts", "capy_frames.py")
PARTS_PY = os.path.join(ROOT, "scripts", "capy_parts.py")
CUT = os.path.join(ROOT, "scripts", "capy_r9cut.py")
PROMPT = os.path.join(ROOT, "scripts", "capy_panel_prompt.txt")
FILTER = os.path.join(ROOT, "scripts", "capy_panel_filter.txt")
R12 = os.path.join(ROOT, "plans", "r12")
R13 = os.path.join(ROOT, "plans", "r13")
LOG = os.path.join(R13, "JUDGE_LOG.md")
TSV = os.path.join(R13, "results.tsv")
FAULTS = os.path.join(R13, "faults.tsv")
PARAMS = os.path.join(R13, "params.json")
STATE = os.path.join(R13, "state.json")
CALIBRATED = os.path.join(R13, "calibrated.json")
REF = os.path.join(ROOT, "plans", "r8", "ref")
STILLS = os.path.join(ROOT, "plans", "stills")
JUDGE_HOME = os.path.expanduser("~/.cache/judge-panel")
ANSWER = "capybara"
JUDGES = 3
CANDS = 3
HOURS = 8.0
AT_ONCE = 2  # the usage guard allows two headless runs at once
STEP_TIMEOUT = 900  # seconds a judge may take for one reply
BASE_FRAMES = os.path.join(R12, "round-21", "ans")  # a05fd1a's capture
# the two sets the owner rejected, judged before any round counts
REJECTED = [("round 11", os.path.join(ROOT, "plans", "r11", "round-3", "ans")),
            ("round 9", os.path.join(R12, "calib-r9"))]
# every animation in judging order, with its frame count, frames per strip row, what it
# shows, and which photos go beside it (R10: the sitting sheet for the three sitting ones)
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
NAMES = [a[0] for a in ANIMS]
SITTING = ("seated", "situp", "getup")
COUNTS = {a[0]: a[1] for a in ANIMS}
PARTS = ("back", "neck", "head", "face", "legs", "feet", "coat")
# words a judge may use for a part, read as that part
SYNONYMS = {"body": "back", "belly": "back", "rump": "back", "torso": "back", "outline": "back",
            "back/body": "back", "barrel": "back", "throat": "neck", "ear": "head", "ears": "head",
            "skull": "head", "eye": "face", "eyes": "face", "nose": "face", "muzzle": "face",
            "snout": "face", "mouth": "face", "leg": "legs", "foot": "feet", "paws": "feet",
            "paw": "feet", "toes": "feet", "fur": "coat", "colour": "coat", "color": "coat",
            "colours": "coat", "colors": "coat"}
# what a candidate may change; the files whose constants are the table's parameters
PARAM_FILES = ["scripts/capy_parts.py", "src/capybara.rs", "src/capybara_art.rs"]
SOURCES = PARAM_FILES + ["src/capybara_frames.rs", "scripts/capy_frames.py",
                         "scripts/capy_panel.sh", "scripts/capy_panel.py",
                         "scripts/capy_panel_prompt.txt", "scripts/capy_panel_filter.txt",
                         "scripts/capy_refsheet.py", "scripts/capy_r9cut.py", "AGENTS.md"]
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
    return hashlib.sha256(open(path, "rb").read()).hexdigest()[:16]


def hashes():
    return {"prompt": file_hash(PROMPT), "filter": file_hash(FILTER)}


def sections(path):
    """A prompt file's `=== NAME` sections."""
    text = open(path, encoding="utf-8").read()
    if ANSWER in text.lower():
        sys.exit(f"{path} names the animal: take it out")
    out, name = {}, None
    for line in text.splitlines():
        m = re.match(r"=== (.+)$", line)
        if m:
            name = m.group(1).strip()
            out[name] = []
        elif name:
            out[name].append(line)
    return {k: "\n".join(v).strip() for k, v in out.items()}


def load(path, default=None):
    return json.load(open(path)) if os.path.exists(path) else default


def save(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".tmp", "w") as f:
        json.dump(data, f, indent=1)
    os.replace(path + ".tmp", path)


# ---- frames and pictures -------------------------------------------------------------------

def frames_in(d):
    """{animation: [frame files in order]} for the animations found in folder d."""
    out = {}
    for name in NAMES:
        fs = []
        i = 0
        while True:
            hit = [os.path.join(d, f"{name}-{i}{ext}") for ext in (".ans", ".png")]
            hit = [h for h in hit if os.path.exists(h)]
            if not hit:
                break
            fs.append(hit[0])
            i += 1
        if fs:
            out[name] = fs
    return out


def capture(ans):
    os.makedirs(ans, exist_ok=True)
    for f in os.listdir(ans):
        os.remove(os.path.join(ans, f))
    env = dict(os.environ, CAPY_PANEL=ans, CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "2"))
    env.pop("CARGO_HOME", None)
    env.pop("CARGO_NET_OFFLINE", None)
    r = subprocess.run(["cargo", "test", "--lib", "dump_panel", "--", "--quiet"], cwd=ROOT,
                       env=env, text=True, capture_output=True)
    if r.returncode:
        return f"cargo test dump_panel failed: {(r.stderr or r.stdout)[-600:]}"
    got = frames_in(ans)
    for name, k in COUNTS.items():
        if len(got.get(name, [])) != k:
            return f"capture has {len(got.get(name, []))} {name} frames, not {k}"
    return None


def strip(out, title, files, code=None, cols=5, prefix=""):
    os.makedirs(os.path.dirname(out), exist_ok=True)
    cmd = [PY, "-I", FRAMES, "strip", out, title, "--cols", str(cols), "--prefix", prefix]
    if code:
        cmd += ["--code", code]
    run(cmd + files)


def fit(img, w, h):
    img = img.copy()
    img.thumbnail((w, h), Image.LANCZOS)
    return img


def photo_sheets():
    """The uncaptioned photo pictures, built once into plans/r13/photos/, every animal facing
    left like the drawings: {"standing", "lying", "swimming", "sitting": path}."""
    pd = os.path.join(R13, "photos")
    os.makedirs(pd, exist_ok=True)
    paths = {k: os.path.join(pd, f"{k}.png") for k in ("standing", "lying", "swimming", "sitting")}
    if all(os.path.exists(p) for p in paths.values()):
        return paths
    white = (255, 255, 255)
    # standing: photo 028 (cropped to the animal, mirrored) over four Muybridge frames
    # (mirrored, the plate's frame numbers cut off)
    p028 = Image.open(os.path.join(REF, "028.jpg")).convert("RGB").crop((1750, 2250, 5700, 4520))
    p028 = fit(ImageOps.mirror(p028), 1480, 900)
    plates = []
    for k in (1, 3, 5, 7):
        im = Image.open(os.path.join(REF, f"plate746-{k}.jpg")).convert("RGB")
        im = im.crop((int(im.width * 0.08), int(im.height * 0.04), im.width, int(im.height * 0.96)))
        plates.append(fit(ImageOps.mirror(im), 362, 320))
    ph = max(p.height for p in plates)
    sheet = Image.new("RGB", (1500, p028.height + ph + 30), white)
    sheet.paste(p028, ((1500 - p028.width) // 2, 10))
    for i, p in enumerate(plates):
        sheet.paste(p, (10 + i * 372, p028.height + 20))
    sheet.save(paths["standing"])
    # lying: kilby (cropped to the animal) over sleeping; both already face left
    kil = Image.open(os.path.join(REF, "kilby.jpg")).convert("RGB").crop((950, 450, 4600, 2600))
    kil = fit(kil, 1400, 820)
    slp = fit(Image.open(os.path.join(REF, "sleeping.jpg")).convert("RGB"), 1400, 640)
    sheet = Image.new("RGB", (1420, kil.height + slp.height + 30), white)
    sheet.paste(kil, ((1420 - kil.width) // 2, 10))
    sheet.paste(slp, ((1420 - slp.width) // 2, kil.height + 20))
    sheet.save(paths["lying"])
    # swimming: photo 055 cropped to the head and back above the water, mirrored
    swim = Image.open(os.path.join(REF, "055.jpg")).convert("RGB").crop((600, 1300, 6400, 4000))
    fit(ImageOps.mirror(swim), 1400, 700).save(paths["swimming"])
    # sitting (R10): the Commons photo "Capybara Sitting Sideways", cropped to the animal
    # and mirrored so it faces left
    sit = Image.open(os.path.join(REF, "sitting_sideways.jpg")).convert("RGB").crop((180, 50, 820, 620))
    sit = ImageOps.mirror(sit)
    sit.resize((sit.width * 2, sit.height * 2), Image.LANCZOS).save(paths["sitting"])
    return paths


def new_code(rng, used):
    while True:
        c = "".join(rng.choice("ABCDEFGHJKLMNPQRSTUVWXYZ") for _ in range(4))
        if c not in used:
            used.add(c)
            return c


def pictures(frames, jd, blind_i, rng):
    """Judge pictures: [(animation or None, coded picture, code)], the blind frame first."""
    os.makedirs(jd, exist_ok=True)
    used = set()
    walk = frames["walk"]
    c = new_code(rng, used)
    out = [(None, os.path.join(jd, "blind.png"), c)]
    run([PY, "-I", FRAMES, "frame", walk[blind_i % len(walk)], out[0][1], c])
    for name, _, cols, _, _ in ANIMS:
        if name not in frames:
            continue
        c = new_code(rng, used)
        p = os.path.join(jd, f"{name}.png")
        strip(p, " ", frames[name], c, cols)
        out.append((name, p, c))
    return out


# ---- replies -------------------------------------------------------------------------------

def message(text, paths):
    content = [{"type": "text", "text": text}]
    for path in paths:
        data = base64.b64encode(open(path, "rb").read()).decode()
        content.append({"type": "image",
                        "source": {"type": "base64", "media_type": "image/png", "data": data}})
    return json.dumps({"type": "user", "message": {"role": "user", "content": content}})


def fields(reply):
    """{KEY: [values]} for the CODES, ANIMAL, OVERALL, FAULT, RANK and CLAIM n lines."""
    out = {}
    for line in reply.splitlines():
        line = line.strip().lstrip("-*>• ").strip("`*").strip()
        m = re.match(r"(CODES?|ANIMAL|OVERALL|FAULT|RANK|CLAIM\s*\d+)\s*[=:]\s*(.*)$", line, re.I)
        if not m:
            continue
        key = re.sub(r"\s+", " ", m.group(1).upper())
        key = "CODES" if key.startswith("CODE") else key
        out.setdefault(key, []).append(m.group(2).strip().strip("`*").strip())
    return out


def code_check(got, code):
    if "CODES" not in got:
        return "the CODES line is missing"
    if [c.upper() for c in re.findall(r"[A-Za-z]{4}", got["CODES"][-1])] != [code]:
        return f"CODES={got['CODES'][-1]} is not this picture's code"
    return None


def parse_blind(reply, code):
    got = fields(reply)
    if "ANIMAL" not in got:
        return "the ANIMAL line is missing"
    bad = code_check(got, code)
    if bad:
        return bad
    word = re.sub(r"[^a-z]", "", got["ANIMAL"][-1].lower())
    if word.endswith("s") and word[:-1] == ANSWER:
        word = ANSWER
    return {"animal": word}


def parse_anim(reply, code):
    """OVERALL plus zero or more faults (R6: none is a valid reply). A FAULT line with its
    five fields but an empty photo or drawing half is left out and counted (R7)."""
    got = fields(reply)
    bad = code_check(got, code)
    if bad:
        return bad
    if "OVERALL" not in got or not got["OVERALL"][0]:
        return "the OVERALL line is missing"
    out, dropped = [], 0
    for f in got.get("FAULT", []):
        bits = [b.strip() for b in f.split("|")]
        if len(bits) < 5:
            return ("a FAULT line has fewer than five fields (photos | drawing | part | "
                    f"major or minor | confidence): {f[:80]!r}")
        photo, drawing = " | ".join(bits[:-4]), bits[-4]
        word = re.match(r"[a-z/]*", bits[-3].lower().strip("*`[]<> ")).group(0)
        part = SYNONYMS.get(word, word)
        sev = re.match(r"[a-z]*", bits[-2].lower().strip("*`[]<> ")).group(0)
        conf = re.search(r"[1-5]", bits[-1])
        if part not in PARTS:
            return f"a FAULT line names {bits[-3]!r}, not one of {', '.join(PARTS)}"
        if sev not in ("major", "minor"):
            return f"a FAULT line rates {bits[-2]!r}, not major or minor"
        if not conf:
            return f"a FAULT line's confidence is {bits[-1]!r}, not 1 to 5"
        if len(re.sub(r"[^a-z]", "", photo.lower())) < 4 or len(re.sub(r"[^a-z]", "", drawing.lower())) < 4:
            dropped += 1
            continue
        out.append({"part": part, "sev": sev, "conf": int(conf.group(0)), "photo": photo,
                    "drawing": drawing})
    return {"overall": got["OVERALL"][0], "faults": out, "dropped": dropped}


def parse_rank(reply, codes):
    """codes: {code: animation}. The reply ranks every animation once, worst first."""
    got = fields(reply)
    if "RANK" not in got:
        return "the RANK line is missing"
    seen = [c.upper() for c in re.findall(r"[A-Za-z]{4}", got["RANK"][-1])]
    seen = [c for c in seen if c in codes]
    if sorted(seen) != sorted(codes):
        return f"RANK needs each of the {len(codes)} codes once; got {len(seen)} of them"
    return {"rank": [codes[c] for c in seen]}


def parse_claims(reply, n):
    got = fields(reply)
    out = []
    for i in range(1, n + 1):
        vals = got.get(f"CLAIM {i}")
        if not vals:
            return f"the CLAIM {i} line is missing"
        m = re.search(r"\b(CONFIRM|REJECT)(ED|S)?\b\W*$", vals[-1], re.I) or \
            re.match(r"\W*(CONFIRM|REJECT)\b", vals[-1], re.I)
        if not m:
            return f"CLAIM {i} does not end in CONFIRM or REJECT"
        out.append({"confirm": m.group(1).upper() == "CONFIRM", "why": vals[-1][:300]})
    return {"claims": out}


class UsageLimit(RuntimeError):
    """The account's usage limit stopped a run: launching it again cannot help."""


def converse(who, cwd, turns, retry, jd, attempt):
    """One launch, one conversation: each turn (tag, text, pictures, check) is sent after the
    last is answered, and a reply that cannot be read is asked for once more.
    Returns (records, cost)."""
    os.makedirs(cwd, exist_ok=True)
    os.makedirs(jd, exist_ok=True)
    events = open(os.path.join(jd, f"events-{attempt}.jsonl"), "w", encoding="utf-8")
    err = open(os.path.join(jd, f"stderr-{attempt}.txt"), "w", encoding="utf-8")
    proc = subprocess.Popen(CLAUDE, cwd=cwd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=err, text=True, bufsize=1)
    recs, cost, timer = [], 0.0, None

    def say(msg, tag):
        nonlocal cost, timer
        timer = threading.Timer(STEP_TIMEOUT, proc.kill)
        timer.start()
        proc.stdin.write(msg + "\n")
        proc.stdin.flush()
        while True:
            line = proc.stdout.readline()
            if not line:
                raise RuntimeError(f"{who} ended before answering {tag}")
            events.write(line)
            try:
                ev = json.loads(line)
            except json.JSONDecodeError:
                continue
            if ev.get("type") == "result":
                timer.cancel()
                cost = ev.get("total_cost_usd") or cost
                if ev.get("is_error"):
                    why = f"{ev.get('terminal_reason')}: {(ev.get('result') or '').strip()[:120]}"
                    if re.search(r"hit your .*limit", ev.get("result") or "", re.I):
                        raise UsageLimit(f"{who} stopped at {tag}: {why}")
                    raise RuntimeError(f"{who} error at {tag}: {why}")
                reply = ev.get("result") or ""
                with open(os.path.join(jd, f"reply-{attempt}-{tag}.txt"), "w") as f:
                    f.write(reply)
                return reply

    try:
        for tag, text, paths, check in turns:
            got = check(say(message(text, paths), tag))
            if isinstance(got, str):
                why = got
                got = check(say(message(retry.replace("{WHY}", why), []), tag + "-retry"))
                if isinstance(got, str):
                    recs.append({"name": tag, "error": f"{why}; again: {got}"})
                    break
            got["name"] = tag
            recs.append(got)
        proc.stdin.close()
        try:
            proc.wait(timeout=120)
        except subprocess.TimeoutExpired:
            proc.kill()
    finally:
        if timer:
            timer.cancel()
        if proc.poll() is None:
            proc.kill()
        events.close()
        err.close()
    return recs, cost


def launch(who, cwd, turns, retry, jd):
    """A conversation launched at most twice: {launches, cost, turns, error}."""
    rec = {"launches": 0, "cost": 0.0, "turns": [], "error": None}
    for attempt in (1, 2):
        rec["launches"] += 1
        try:
            recs, cost = converse(who, cwd, turns, retry, jd, attempt)
        except UsageLimit as e:
            rec["error"] = f"attempt {attempt}: usage limit: {e}"
            return rec
        except Exception as e:  # noqa: BLE001 - a dead run is logged and launched again
            rec["error"] = f"attempt {attempt}: {e}"
            continue
        rec["cost"] += cost
        rec["turns"] = recs
        bad = [r for r in recs if "error" in r]
        rec["error"] = f"{bad[0]['name']}: {bad[0]['error']}" if bad else None
        if len(recs) != len(turns) and not bad:
            rec["error"] = "fewer replies than turns"
        return rec
    return rec


def judge(j, pics, photos, texts, jd, frames, rng):
    """Judge j: the blind step, every animation, then the ranking."""
    k = sum(1 for name, _, _ in pics if name)
    turns = []
    for name, path, code in pics:
        if name is None:
            turns.append(("blind", texts["INTRO"] + "\n\n" + texts["BLIND"], [path],
                          lambda r, c=code: parse_blind(r, c)))
            continue
        _, _, _, what, kinds = next(a for a in ANIMS if a[0] == name)
        i = len(turns)
        text = texts["ANIMATION"].replace("{I}", str(i)).replace("{K}", str(k)) \
            .replace("{WHAT}", what).replace("{N}", str(len(frames[name])))
        if i == 1:
            text = texts["COMPARE"] + "\n\n" + text
        turns.append((name, text, [path] + [photos[x] for x in kinds],
                      lambda r, c=code: parse_anim(r, c)))
    again = [(name, path, code) for name, path, code in pics if name]
    rng.shuffle(again)  # R11: the order shuffled per judge
    codes = {code: name for name, _, code in again}
    turns.append(("rank", texts["RANK"].replace("{K}", str(k)), [p for _, p, _ in again],
                  lambda r: parse_rank(r, codes)))
    rec = launch(f"judge {j}", os.path.join(JUDGE_HOME, f"j{j}"), turns, texts["RETRY"], jd)
    rec["judge"] = j
    return rec


def second_pass(recs, frames, photos, texts, out, rng):
    """R8: one conversation sees every major of the set beside its frames and photos and
    answers CONFIRM or REJECT; sets `confirmed` on each major fault. Returns its record."""
    turns, slots = [], []
    for name, _, cols, what, kinds in ANIMS:
        claims = [(r["judge"], f) for r in recs for t in r["turns"] if t["name"] == name
                  for f in t["faults"] if f["sev"] == "major"]
        if not claims:
            continue
        rng.shuffle(claims)  # no claim's place says which judge made it
        pic = os.path.join(out, "filter", f"{name}.png")
        os.makedirs(os.path.dirname(pic), exist_ok=True)
        strip(pic, " ", frames[name], None, cols)
        lines = "\n".join(f"{i}. {f['part']}: {f['photo']} / {f['drawing']}"
                          for i, (_, f) in enumerate(claims, 1))
        text = texts["CLAIMS"].replace("{WHAT}", what).replace("{N}", str(len(frames[name]))) \
            .replace("{CLAIMS}", lines)
        if not turns:
            text = texts["INTRO"] + "\n\n" + text
        turns.append((name, text, [pic] + [photos[x] for x in kinds],
                      lambda r, n=len(claims): parse_claims(r, n)))
        slots.append(claims)
    if not turns:
        return {"launches": 0, "cost": 0.0, "turns": [], "error": None}
    rec = launch("second pass", os.path.join(JUDGE_HOME, "f"), turns, texts["RETRY"],
                 os.path.join(out, "filter"))
    if not rec["error"]:
        for claims, t in zip(slots, rec["turns"]):
            for (_, f), c in zip(claims, t["claims"]):
                f["confirmed"] = c["confirm"]
                f["filter"] = c["why"]
    return rec


# ---- scoring -------------------------------------------------------------------------------

def confirmed(rec, name=None):
    return [(t["name"], f) for t in rec["turns"] if "faults" in t and name in (None, t["name"])
            for f in t["faults"] if f["sev"] == "major" and f.get("confirmed")]


def named(rec):
    return bool(rec["turns"]) and rec["turns"][0].get("animal") == ANSWER


def mark(rec):
    """One judge's verdict: PASS when it named the animal and none of its majors stands."""
    if rec["error"] or not rec["turns"]:
        return "ERROR"
    return "PASS" if named(rec) and not confirmed(rec) else "FAIL"


def per_anim(recs):
    return {n: sum(len(confirmed(r, n)) for r in recs) for n in NAMES}


def ranking(rec):
    return next((t["rank"] for t in rec["turns"] if t["name"] == "rank"), [])


def target_of(recs):
    """R11: the animation most judges rank worst among those with a confirmed major; ties go
    to the higher score, then to the worse mean rank."""
    per = per_anim(recs)
    live = [n for n in NAMES if per[n] > 0]
    if not live:
        return None
    votes = {n: 0 for n in live}
    for r in recs:
        worst = next((n for n in ranking(r) if n in votes), None)
        if worst:
            votes[worst] += 1
    mean = {n: sum(ranking(r).index(n) for r in recs if n in ranking(r)) for n in live}
    return max(live, key=lambda n: (votes[n], per[n], -mean[n]))


def agreement(recs):
    """R13: confirmed majors grouped by (animation, part): [(animation, part, judges, texts)],
    those two or more judges named first."""
    g = {}
    for r in recs:
        for name, f in confirmed(r):
            e = g.setdefault((name, f["part"]), {"judges": set(), "texts": []})
            e["judges"].add(r["judge"])
            e["texts"].append(f"J{r['judge']}: photos {f['photo']} / drawing {f['drawing']}")
    rows = [(a, p, sorted(e["judges"]), e["texts"]) for (a, p), e in g.items()]
    return sorted(rows, key=lambda x: (-len(x[2]), NAMES.index(x[0])))


def judge_sets(sets, rng):
    """Three fresh judges and one second pass on each set [(frames, out folder, seed)], all
    from one pool of AT_ONCE. Returns one result dict per set and writes each result.json."""
    texts, ftexts = sections(PROMPT), sections(FILTER)
    photos = photo_sheets()
    tasks = []
    for si, (frames, out, seed) in enumerate(sets):
        for j in range(1, JUDGES + 1):
            jd = os.path.join(out, f"judge-{j}")
            tasks.append((si, j, pictures(frames, jd, 3 * seed + j, rng), jd, frames))
    with ThreadPoolExecutor(max_workers=AT_ONCE) as pool:
        recs = list(pool.map(lambda t: judge(t[1], t[2], photos, texts, t[3], t[4], rng), tasks))
        by_set = [[r for t, r in zip(tasks, recs) if t[0] == si] for si in range(len(sets))]

        def filt(si):
            if any(r["error"] or not r["turns"] for r in by_set[si]):
                return {"launches": 0, "cost": 0.0, "turns": [], "error": "a judge failed"}
            return second_pass(by_set[si], sets[si][0], photos, ftexts, sets[si][1], rng)
        filters = list(pool.map(filt, range(len(sets))))
    res = []
    for (frames, out, seed), rs, fl in zip(sets, by_set, filters):
        marks = [mark(r) for r in rs]
        if "ERROR" in marks or fl["error"]:
            overall, score, per, tgt = "ERROR", None, {}, None
        else:
            per = per_anim(rs)
            score = sum(per.values())
            overall = "PASS" if all(m == "PASS" for m in marks) else "FAIL"
            tgt = target_of(rs)
        d = {"verdict": overall, "marks": marks, "score": score, "per_anim": per, "target": tgt,
             "named": [named(r) for r in rs], "hashes": hashes(), "judges": rs, "filter": fl,
             "raw_majors": sum(1 for r in rs for t in r["turns"] for f in t.get("faults", [])
                               if f["sev"] == "major"),
             "cost": sum(r["cost"] for r in rs) + fl["cost"],
             "launches": sum(r["launches"] for r in rs) + fl["launches"], "time": now_et()}
        save(os.path.join(out, "result.json"), d)
        res.append(d)
    return res


# ---- reporting -------------------------------------------------------------------------------

def summary(rec, m):
    """One judge on one log line: verdict, blind answer, confirmed/claimed majors per
    animation, and the animation it ranked worst."""
    if m == "ERROR":
        return f"J{rec['judge']} ERROR ({rec['error']})"
    per = []
    for t in rec["turns"]:
        if "faults" not in t:
            continue
        maj = [f for f in t["faults"] if f["sev"] == "major"]
        ok = [f["part"] for f in maj if f.get("confirmed")]
        per.append(f"{t['name']} {len(ok)}/{len(maj)}" + (f" ({','.join(ok)})" if ok else ""))
    rk = ranking(rec)
    return (f"J{rec['judge']} {m}: blind {rec['turns'][0]['animal']}; confirmed/major "
            + ", ".join(per) + f"; worst {rk[0] if rk else '?'}")


def log_line(label, sha, d):
    h = d["hashes"]
    err = "" if d["verdict"] != "ERROR" else f" | {d['filter']['error'] or ''}"
    return (f"- {label} | {sha} | {d['time']} | prompt {h['prompt']} filter {h['filter']} | "
            f"{d['verdict']} | score {d['score']} | target {d['target']} | "
            + " || ".join(summary(r, m) for r, m in zip(d["judges"], d["marks"])) + err + "\n")


def log_header():
    os.makedirs(R13, exist_ok=True)
    if not os.path.exists(LOG):
        with open(LOG, "w") as f:
            f.write("# Capybara round 13: judge log\n\n"
                    "Calibration lines first (`scripts/capy_panel.sh --calibrate`): the whole "
                    "pipeline (three fresh judges, then the second pass) on each set the owner "
                    "rejected (`plans/r11/round-3/ans`, `plans/r12/calib-r9`). Then one line per "
                    "judged set: round.candidate, commit, time, the two prompts' hashes, verdict, "
                    "score (confirmed majors), the target its ranking gives, and per judge its "
                    "blind answer, confirmed/claimed majors per animation and the animation it "
                    "ranked worst.\n\n")


def print_set(label, d):
    print(f"{label}: {d['verdict']} ({', '.join(d['marks'])}); score {d['score']} of "
          f"{d['raw_majors']} claimed majors; target {d['target']}; "
          f"{d['launches']} launches, ${d['cost']:.2f}")
    if d["verdict"] == "ERROR":
        for r in d["judges"]:
            if r["error"]:
                print(f"  judge {r['judge']}: {r['error']}")
        if d["filter"]["error"]:
            print(f"  second pass: {d['filter']['error']}")
        return
    print("  per animation: " + ", ".join(f"{n} {k}" for n, k in d["per_anim"].items()))
    for r in d["judges"]:
        print(f"  J{r['judge']} blind {r['turns'][0]['animal']}; ranking worst first: "
              + ", ".join(ranking(r)))


def print_faults(d, only=None):
    """The overall sentences and the confirmed majors, those of two or more judges first."""
    for r in d["judges"]:
        for t in r["turns"]:
            if "overall" in t and only in (None, t["name"]):
                print(f"  overall {t['name']:8} J{r['judge']}: {t['overall'][:260]}")
    for a, p, js, texts in agreement(d["judges"]):
        if only in (None, a):
            print(f"  {a:8} {p:5} {len(js)} judge(s)")
            for t in texts:
                print(f"      {t[:330]}")


def faults_rows(label, d):
    """R13: every confirmed major group into faults.tsv, single-judge ones included."""
    new = not os.path.exists(FAULTS)
    with open(FAULTS, "a") as f:
        if new:
            f.write("set\tanimation\tpart\tjudges\twork\ttext\n")
        for a, p, js, texts in agreement(d["judges"]):
            work = "first" if len(js) >= 2 else "when it recurs"
            text = " // ".join(texts).replace("\t", " ").replace("\n", " ")
            f.write(f"{label}\t{a}\t{p}\t{len(js)}\t{work}\t{text}\n")


# ---- the table -----------------------------------------------------------------------------

def tsv_rows():
    if not os.path.exists(TSV):
        return []
    lines = open(TSV).read().splitlines()
    return [dict(zip(COLS, l.split("\t"))) for l in lines[1:] if l.strip()]


def tsv_add(row):
    os.makedirs(R13, exist_ok=True)
    new = not os.path.exists(TSV)
    with open(TSV, "a") as f:
        if new:
            f.write("\t".join(COLS) + "\n")
        f.write("\t".join(str(row.get(c, "")).replace("\t", " ").replace("\n", " ") for c in COLS) + "\n")


def consts_of(path, text):
    """{NAME: value} for a source file's upper-case constants (python by ast, Rust by regex)."""
    out = {}
    if path.endswith(".py"):
        try:
            tree = ast.parse(text)
        except SyntaxError:
            return out
        for node in tree.body:
            if isinstance(node, ast.Assign) and len(node.targets) == 1 and \
                    isinstance(node.targets[0], ast.Name) and node.targets[0].id.isupper():
                try:
                    out[node.targets[0].id] = ast.literal_eval(node.value)
                except (ValueError, SyntaxError):
                    out[node.targets[0].id] = ast.unparse(node.value)
    else:
        for m in re.finditer(r"^\s*(?:pub(?:\(\w+\))? )?const ([A-Z][A-Z0-9_]*): [^=]+ = ([^;]+);", text, re.M):
            v = re.sub(r"\s+", " ", m.group(2).strip())
            nums = re.findall(r"-?\d+\.?\d*(?:e-?\d+)?", re.sub(r"(?<=\d)_?(f32|f64|i32|u8|u16|usize)\b", "", v))
            if re.fullmatch(r"[\s\d.,()\[\]\-ef_usiz36248]+", v) and nums:
                out[m.group(1)] = [float(x) for x in nums] if len(nums) > 1 else float(nums[0])
            else:
                out[m.group(1)] = v
    return out


def consts_at(ref):
    """Every parameter at a git ref, or in the working tree for ref None."""
    out = {}
    for p in PARAM_FILES:
        if ref is None:
            full = os.path.join(ROOT, p)
            text = open(full).read() if os.path.exists(full) else ""
        else:
            r = subprocess.run(["git", "show", f"{ref}:{p}"], cwd=ROOT, text=True, capture_output=True)
            text = r.stdout if r.returncode == 0 else ""
        out.update(consts_of(p, text))
    return out


def param_diff(old, new):
    return {k: [old.get(k), new[k]] for k in new if k in old and old[k] != new[k]} | \
           {k: [None, new[k]] for k in new if k not in old}


def flat(v):
    if isinstance(v, (int, float)) and not isinstance(v, bool):
        return [float(v)]
    if isinstance(v, (list, tuple)):
        out = []
        for x in v:
            f = flat(x)
            if f is None:
                return None
            out += f
        return out
    return None


def near(a, b):
    """R5: two values within 5% of each other, number by number."""
    fa, fb = flat(a), flat(b)
    if fa is None or fb is None:
        return a == b
    return len(fa) == len(fb) and all(abs(x - y) <= 0.05 * max(abs(x), abs(y)) for x, y in zip(fa, fb))


def short(v, n=60):
    s = json.dumps(v) if not isinstance(v, str) else v
    return s if len(s) <= n else s[:n - 12] + f"...#{hashlib.sha1(s.encode()).hexdigest()[:6]}"


def params_text(diff):
    return "; ".join(f"{k} {short(a)}→{short(b)}" for k, (a, b) in sorted(diff.items())) or "(code only)"


def tried(diff):
    """R5: the candidate's parameters that land within 5% of a value a discard or
    old-prompt row already tried: [(name, value, row, its value)]."""
    hits = []
    for e in load(PARAMS, []):
        if e["status"] not in ("discard", "old-prompt"):
            continue
        for k, (_, new) in diff.items():
            if k in e["params"] and near(new, e["params"][k][1]):
                hits.append((k, new, e["row"], e["params"][k][1]))
    return hits


def import_old():
    """R4: rounds 1-20 of the round-12 panel as old-prompt rows (score = its claimed majors,
    there being no second pass then), parameters diffed between the rounds' commits."""
    if any(r["status"] == "old-prompt" for r in tsv_rows()):
        sys.exit("results.tsv already holds the old-prompt rows")
    shas = {}
    for l in open(os.path.join(R12, "JUDGE_LOG.md")).read().splitlines():
        m = re.match(r"- round (\d+) \| (\w+) \| ([^|]+) \|", l)
        if m:
            shas[int(m.group(1))] = (m.group(2), m.group(3).strip())
    plist = load(PARAMS, [])
    prev = None
    for n in sorted(shas):
        sha, when = shas[n]
        d = load(os.path.join(R12, f"round-{n}", "result.json"))
        if n > 20 or not d:
            continue
        per = {a: 0 for a in NAMES}
        for r in d["judges"]:
            for t in r["turns"][1:]:
                per[t["name"]] += sum(1 for f in t.get("faults", []) if f["sev"] == "major")
        diff = param_diff(consts_at(prev or f"{sha}~1"), consts_at(sha))
        subject = out_of(["git", "log", "-1", "--format=%s", sha])
        tsv_add({"round": f"r12-{n}", "cand": "-", "commit": sha, "score": sum(per.values()),
                 "majors_per_animation": " ".join(f"{a}={k}" for a, k in per.items()),
                 "posture_failures": "", "status": "old-prompt", "target": "all",
                 "fault": subject[:200], "params": params_text(diff), "time": when})
        plist.append({"row": f"r12-{n}", "status": "old-prompt", "target": "all", "params": diff})
        prev = sha
    # round 21's changes were tried too, though that round was never judged by the old panel
    if 21 in shas or prev:
        diff = param_diff(consts_at(prev), consts_at("a05fd1a"))
        plist.append({"row": "r12-21", "status": "old-prompt", "target": "all", "params": diff})
    save(PARAMS, plist)
    print(f"imported {len([r for r in tsv_rows() if r['status'] == 'old-prompt'])} old-prompt rows")


def history(anim):
    """R5: the 20 best rows (best last, as OPRO shows them) and every row for the target."""
    rows = tsv_rows()
    new = [r for r in rows if r["status"] in ("keep", "discard")]
    old = [r for r in rows if r["status"] == "old-prompt"]
    for title, rs in (("new-prompt rows (confirmed majors)", new), ("old-prompt rows (claimed majors)", old)):
        best = sorted((r for r in rs if r["score"].isdigit()), key=lambda r: -int(r["score"]))[-20:]
        print(f"== the {len(best)} best {title}, best last")
        for r in best:
            print(f"{r['round']}.{r['cand']} {r['commit']} score {r['score']} {r['status']} "
                  f"target {r['target']} | {r['fault'][:110]} | {r['params'][:400]}")
    if anim:
        print(f"== every row for {anim}")
        for r in rows:
            if r["target"] in (anim, "all"):
                m = re.search(rf"{anim}=(\d+)", r["majors_per_animation"])
                print(f"{r['round']}.{r['cand']} {r['commit']} score {r['score']} {anim}="
                      f"{m.group(1) if m else '?'} {r['status']} posture {r['posture_failures']} | "
                      f"{r['fault'][:110]} | {r['params'][:400]}")


# ---- the loop ------------------------------------------------------------------------------

def posture(ref_note=""):
    """R12: `capy_parts.py measure`: (failures, their lines, size check ok)."""
    r = subprocess.run([PY, "-I", PARTS_PY, "measure"], cwd=ROOT, text=True, capture_output=True)
    lines = [l for l in r.stdout.splitlines() if l.startswith("posture FAIL")]
    return len(lines), lines, r.returncode == 0, r.stdout


def need_calibration():
    cal = load(CALIBRATED, {})
    if {k: cal.get(k) for k in ("prompt", "filter")} != hashes():
        sys.exit("these prompts have not been calibrated: run capy_panel.sh --calibrate first")


def calibrate(rng):
    if not os.path.isdir(REJECTED[1][1]) or not os.listdir(REJECTED[1][1]):
        run([PY, "-I", CUT, REJECTED[1][1]], stdout=subprocess.DEVNULL)
    log_header()
    if any(l.startswith("- round ") for l in open(LOG).read().splitlines()):
        sys.exit("the log already has round lines: calibration lines go before round 1")
    cd = os.path.join(R13, "calibration")
    k = max([int(m.group(1)) for d in (os.listdir(cd) if os.path.isdir(cd) else [])
             if (m := re.match(r"run-(\d+)$", d))], default=0) + 1
    sets = []
    for label, d in REJECTED:
        out = os.path.join(cd, f"run-{k}", label.replace(" ", ""))
        os.makedirs(out, exist_ok=True)
        sets.append((frames_in(d), out, k))
    ok = True
    for (label, d), res in zip(REJECTED, judge_sets(sets, rng)):
        good = all(m == "FAIL" for m in res["marks"])
        ok &= good
        with open(LOG, "a") as f:
            f.write(log_line(f"calibration {k}, {label} ({os.path.relpath(d, ROOT)}), "
                             f"{'all judges FAIL' if good else 'NOT all FAIL'}", "-", res))
        print_set(f"calibration {k}, {label}", res)
    if ok:
        save(CALIBRATED, dict(hashes(), run=k, time=now_et()))
    print(f"calibration {k}: {'every judge FAILED both rejected sets' if ok else 'NOT calibrated'}")


def row_of(n, k, sha, d, post, status, target, fault, diff):
    return {"round": n, "cand": k, "commit": sha,
            "score": d["score"] if d["score"] is not None else "",
            "majors_per_animation": " ".join(f"{a}={c}" for a, c in d["per_anim"].items()),
            "posture_failures": post, "status": status, "target": target or "", "fault": fault,
            "params": params_text(diff), "time": d["time"]}


def baseline(rng):
    """Round 1's first step (R1): the kept best is scored by the new pipeline."""
    need_calibration()
    if load(STATE):
        sys.exit("the baseline is already scored (plans/r13/state.json)")
    sha = out_of(["git", "rev-parse", "--short", "HEAD"])
    if out_of(["git", "diff", "--stat", "a05fd1a", "HEAD", "--", "src/capybara.rs",
               "src/capybara_art.rs", "src/capybara_frames.rs"]):
        sys.exit("the capybara sources differ from a05fd1a: the baseline frames are stale")
    start = time.time()
    out = os.path.join(R13, "round-1", "kept")
    os.makedirs(out, exist_ok=True)
    post, lines, _, _ = posture()
    [d] = judge_sets([(frames_in(BASE_FRAMES), out, 1)], rng)
    log_header()
    with open(LOG, "a") as f:
        f.write(log_line("round 1.kept", sha, d))
    print_set("round 1, kept best", d)
    if d["verdict"] == "ERROR":
        sys.exit("the baseline could not be judged; run --baseline again")
    tsv_add(row_of(0, "kept", sha, d, post, "keep", d["target"], "the kept best a05fd1a as scored by the new pipeline", {}))
    faults_rows("0.kept", d)
    save(STATE, {"start": start, "start_et": d["time"], "round": 1, "cands": {},
                 "kept": {"sha": sha, "score": d["score"], "posture": post, "target": d["target"],
                          "result": os.path.relpath(out, ROOT), "per_anim": d["per_anim"]}})
    print(f"posture failures {post}")
    print_faults(d, d["target"])
    if d["verdict"] == "PASS":
        print("PASS")


def cand(k, fault, change):
    """The working tree becomes candidate k of this round: checked, committed on its own
    branch, captured, and the tree returned to the kept best."""
    st = load(STATE) or sys.exit("run --baseline first")
    n = st["round"]
    if str(k) in st["cands"]:
        sys.exit(f"round {n} already has candidate {k}")
    if out_of(["git", "rev-parse", "--abbrev-ref", "HEAD"]) != "main":
        sys.exit("candidates are built on main, from the kept best")
    diff = param_diff(consts_at("HEAD"), consts_at(None))
    hits = tried(diff)
    if hits:
        for name, v, row, w in hits:
            print(f"R5: {name} = {short(v)} is within 5% of {short(w)}, tried in row {row}")
        sys.exit("change these parameters by more than 5% from every tried value, or change the code")
    post, lines, sizes_ok, text = posture()
    if not sizes_ok:
        print(text[-1500:])
        sys.exit("measure: a part is more than a cell off the standing one")
    branch = f"r13/r{n}-c{k}"
    cd = os.path.join(R13, f"round-{n}", f"cand-{k}")
    os.makedirs(cd, exist_ok=True)
    run(["git", "checkout", "-q", "-b", branch])
    try:
        run(["git", "add", "--"] + [p for p in SOURCES if os.path.exists(os.path.join(ROOT, p))])
        trailer = os.environ.get("CAPY_COMMIT_TRAILER", "").strip()
        run(["git", "commit", "--allow-empty", "-q", "-m",
             f"Capybara r13 round {n} candidate {k} ({st['kept']['target']}): {change}"]
            + (["-m", trailer] if trailer else []))
        sha = out_of(["git", "rev-parse", "--short", "HEAD"])
        err = capture(os.path.join(cd, "ans"))
        if not err:
            frames = frames_in(os.path.join(cd, "ans"))
            for name, _, cols, _, _ in ANIMS:
                strip(os.path.join(cd, "strips", f"{name}.png"), name, frames[name], None, cols)
    finally:
        run(["git", "checkout", "-q", "main"])
    st["cands"][str(k)] = {"sha": sha, "branch": branch, "fault": fault, "change": change,
                           "params": diff, "posture": post, "posture_lines": lines, "crash": err,
                           "dir": os.path.relpath(cd, ROOT)}
    save(STATE, st)
    print(f"round {n} candidate {k}: {sha} on {branch}; posture failures {post} "
          f"(kept best {st['kept']['posture']}); params: {params_text(diff)[:600]}")
    if err:
        print(f"CRASH: {err}")
    else:
        print(f"strips in {cd}/strips")


def judge_round(rng):
    need_calibration()
    st = load(STATE) or sys.exit("run --baseline first")
    n, kept = st["round"], st["kept"]
    ks = sorted(st["cands"], key=int)
    if len(ks) != CANDS:
        sys.exit(f"round {n} has {len(ks)} candidates, not {CANDS} (R2)")
    live = [k for k in ks if not st["cands"][k]["crash"]]
    sets = [(frames_in(os.path.join(ROOT, st["cands"][k]["dir"], "ans")),
             os.path.join(ROOT, st["cands"][k]["dir"]), 10 * n + int(k)) for k in live]
    results = dict(zip(live, judge_sets(sets, rng))) if sets else {}
    log_header()
    best = None
    for k in ks:
        c, d = st["cands"][k], results.get(k)
        if d:
            with open(LOG, "a") as f:
                f.write(log_line(f"round {n}.{k}", c["sha"], d))
            print_set(f"round {n} candidate {k} ({c['change'][:80]})", d)
            print(f"  posture failures {c['posture']} (kept best {kept['posture']})")
            if d["verdict"] != "ERROR":
                faults_rows(f"{n}.{k}", d)
                ok = d["score"] < kept["score"] and all(d["named"]) and c["posture"] <= kept["posture"]
                if ok and (best is None or (d["score"], c["posture"]) <
                           (results[best]["score"], st["cands"][best]["posture"])):
                    best = k
    plist = load(PARAMS, [])
    for k in ks:
        c, d = st["cands"][k], results.get(k)
        crash = c["crash"] or not d or d["verdict"] == "ERROR"
        status = "crash" if crash else "keep" if k == best else "discard"
        d = d or {"score": None, "per_anim": {}, "time": now_et()}
        tsv_add(row_of(n, k, c["sha"], d, c["posture"], status, kept["target"], c["fault"], c["params"]))
        plist.append({"row": f"{n}.{k}", "status": status, "target": kept["target"],
                      "fault": c["fault"], "params": c["params"]})
    save(PARAMS, plist)
    if best:
        c, d = st["cands"][best], results[best]
        r = subprocess.run(["git", "merge", "--ff-only", "-q", c["branch"]], cwd=ROOT, text=True,
                           capture_output=True)
        if r.returncode:
            sys.exit(f"could not fast-forward main to {c['branch']}: {r.stderr.strip()}")
        st["kept"] = {"sha": c["sha"], "score": d["score"], "posture": c["posture"],
                      "target": d["target"], "result": c["dir"], "per_anim": d["per_anim"]}
        print(f"round {n}: KEEP candidate {best} ({c['sha']}), score {d['score']}; main is on it")
    else:
        print(f"round {n}: no candidate beat the kept best ({kept['sha']}, score {kept['score']}); "
              "all discarded, main stays on it")
    st["round"], st["cands"] = n + 1, {}
    save(STATE, st)
    kd = load(os.path.join(ROOT, st["kept"]["result"], "result.json"))
    print(f"kept best {st['kept']['sha']}: score {st['kept']['score']}, target for round {n + 1}: "
          f"{st['kept']['target']}; hours used {(time.time() - st['start']) / 3600:.2f} of {HOURS}")
    if best and results[best]["verdict"] == "PASS":
        with open(LOG, "a") as f:
            f.write(f"PASS | round {n}.{best} | {st['kept']['sha']} | {now_et()}\n")
        print("PASS")
    elif kd:
        print_faults(kd, st["kept"]["target"])


def rejudge(rng):
    """One more draw of three judges and a second pass on the baseline's frames and on the
    kept best's, for the report's question of how far a score moves between draws. Rows go to
    plans/r13/rejudge.tsv and lines to plans/r13/rejudge/LOG.md; results.tsv, JUDGE_LOG.md,
    faults.tsv and state.json are not touched, so a draw here keeps or discards nothing."""
    need_calibration()
    st = load(STATE) or sys.exit("run --baseline first")
    kept = st["kept"]
    base = [r for r in tsv_rows() if r["round"] == "0"][0]["commit"]
    rd = os.path.join(R13, "rejudge")
    k = max([int(m.group(1)) for d in (os.listdir(rd) if os.path.isdir(rd) else [])
             if (m := re.match(r"run-(\d+)$", d))], default=0) + 1
    what = [("baseline", base, BASE_FRAMES), ("kept", kept["sha"], os.path.join(ROOT, kept["result"], "ans"))]
    sets = []
    for i, (label, _, d) in enumerate(what):
        out = os.path.join(rd, f"run-{k}", label)
        os.makedirs(out, exist_ok=True)
        sets.append((frames_in(d), out, 1000 + 2 * k + i))
    tsv, log = os.path.join(R13, "rejudge.tsv"), os.path.join(rd, "LOG.md")
    cols = ["draw", "set", "commit", "score", "majors_per_animation", "verdict", "judges",
            "named", "raw_majors", "time"]
    for (label, sha, _), d in zip(what, judge_sets(sets, rng)):
        with open(log, "a") as f:
            f.write(log_line(f"rejudge {k}, {label}", sha, d))
        print_set(f"rejudge {k}, {label} {sha}", d)
        if d["verdict"] == "ERROR":
            continue
        row = {"draw": k + 1, "set": label, "commit": sha, "score": d["score"],
               "majors_per_animation": " ".join(f"{a}={c}" for a, c in d["per_anim"].items()),
               "verdict": d["verdict"], "judges": " ".join(d["marks"]),
               "named": sum(1 for x in d["named"] if x), "raw_majors": d["raw_majors"],
               "time": d["time"]}
        new = not os.path.exists(tsv)
        with open(tsv, "a") as f:
            if new:
                f.write("\t".join(cols) + "\n")
            f.write("\t".join(str(row[c]) for c in cols) + "\n")


def status():
    st = load(STATE) or sys.exit("no baseline yet")
    used = (time.time() - st["start"]) / 3600
    print(f"round {st['round']}; kept best {st['kept']['sha']} score {st['kept']['score']} posture "
          f"{st['kept']['posture']} target {st['kept']['target']}; started {st['start_et']}; "
          f"{used:.2f} h used, {HOURS - used:.2f} h left; candidates built: "
          + (", ".join(f"{k} {c['sha']}" for k, c in st["cands"].items()) or "none"))


def main():
    args = sys.argv[1:]
    rng = random.SystemRandom()
    if args == ["--calibrate"]:
        calibrate(rng)
    elif args == ["--import"]:
        import_old()
    elif args == ["--baseline"]:
        baseline(rng)
    elif args[:1] == ["--history"] and len(args) <= 2:
        history(args[1] if len(args) == 2 else None)
    elif args[:1] == ["--cand"] and len(args) == 4 and args[1] in ("1", "2", "3"):
        cand(int(args[1]), args[2], args[3])
    elif args == ["--judge-round"]:
        judge_round(rng)
    elif args == ["--status"]:
        status()
    elif args == ["--rejudge"]:
        rejudge(rng)
    elif args == ["--no-judge"]:
        rd = os.path.join(R13, "preview")
        err = capture(os.path.join(rd, "ans"))
        if err:
            sys.exit(err)
        frames = frames_in(os.path.join(rd, "ans"))
        for name, _, cols, _, _ in ANIMS:
            strip(os.path.join(rd, "strips", f"{name}.png"), name, frames[name], None, cols)
        print(f"strips in {rd}/strips")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
