#!/usr/bin/env python3
"""The round-12 fault-finding three-judge panel for the capybara frames (run capy_panel.sh).

    capy_panel.sh "<what changed since the last round>"   one round: commit, capture, judge, log
    capy_panel.sh --judge-dir DIR [--label NAME]           judge the frames already in DIR
                                                           (<animation>-<i>.ans or .png); no
                                                           commit, no capture, no log line
    capy_panel.sh --calibrate                              judge the two rejected sets (round
                                                           11's last frames and the round-9
                                                           GIF frames) and log the result
    capy_panel.sh --no-judge                               capture and build pictures only,
                                                           into plans/r12/preview/

Each judge is one fresh `claude -p` conversation (at most two at once), run in a neutral
folder (~/.cache/judge-panel/j<k>) so no project file, commit message or path says what the
animal is; the prompt is scripts/capy_panel_prompt.txt, which never names it:
  1. blind: one walk frame alone, with a 4-letter code in its corner; the reply is CODES= and
     ANIMAL=<one word>,
  2. it then reads that the owner rejected the drawing as unlike the real animal and sees
     each animation's frames (one coded strip) beside uncaptioned photos of the real animal
     (photo 028 and Muybridge Plate 746 for standing poses, kilby and sleeping for lying
     poses and the roll, both sets for the pose changes, photo 055 too for wading); the reply
     is CODES= and three or more FAULT=<part> | <major|minor> | <drawing> ; <photos> lines.
A reply the script cannot read is asked for again once in the same conversation; a second
bad reply, or a judge that dies twice, is an ERROR.

PASS: all three judges answer the animal at step 1, echo every code, and rate no fault major
in any animation. A round commits the capybara sources first (one commit per round, message
"Capybara r12 panel round <N>: <argument>"), captures every frame at 96x22 with the
`dump_panel` test into plans/r12/round-<N>/ans/, and adds one line to plans/r12/JUDGE_LOG.md.
A round runs only after a calibration of the same prompt in which every judge failed both
rejected sets (plans/r12/calibrated.json holds the prompt's hash).
"""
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
from concurrent.futures import ThreadPoolExecutor
from zoneinfo import ZoneInfo

from PIL import Image, ImageOps

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PY = os.path.join(ROOT, "plans", "r8", "venv", "bin", "python")
FRAMES = os.path.join(ROOT, "scripts", "capy_frames.py")
CUT = os.path.join(ROOT, "scripts", "capy_r9cut.py")
PROMPT = os.path.join(ROOT, "scripts", "capy_panel_prompt.txt")
R12 = os.path.join(ROOT, "plans", "r12")
LOG = os.path.join(R12, "JUDGE_LOG.md")
CALIBRATED = os.path.join(R12, "calibrated.json")
REF = os.path.join(ROOT, "plans", "r8", "ref")
STILLS = os.path.join(ROOT, "plans", "stills")
JUDGE_HOME = os.path.expanduser("~/.cache/judge-panel")
ANSWER = "capybara"
JUDGES = 3
AT_ONCE = 2  # the usage guard allows two headless runs at once
STEP_TIMEOUT = 900  # seconds a judge may take for one reply
# the two sets the owner rejected, judged before any round counts
REJECTED = [("round 11", os.path.join(ROOT, "plans", "r11", "round-3", "ans")),
            ("round 9", os.path.join(R12, "calib-r9"))]
# every animation in judging order (walk first, then the flop, then the rest), with its
# frame count, frames per strip row, what it shows, and which photos go beside it
ANIMS = [
    ("walk", 8, 4, "walk, the animal walking to the left, one full stride", ("standing",)),
    ("roll", 7, 4, "roll, the animal lying on its belly flops onto its side, onto its back, "
     "kicks its legs, tips back and ends on its belly again", ("lying",)),
    ("seated", 1, 1, "seated, the animal sitting at rest", ("standing", "lying")),
    ("graze", 2, 2, "graze, the animal standing, then lowering its head to graze", ("standing",)),
    ("stretch", 3, 3, "stretch, the animal standing and stretching forward", ("standing",)),
    ("liedown", 5, 3, "lie down, the animal going from standing to lying on its belly",
     ("standing", "lying")),
    ("getup", 5, 3, "get up, the animal going from sitting to standing", ("standing", "lying")),
    ("situp", 5, 3, "sit up, the animal going from lying on its belly to sitting",
     ("standing", "lying")),
    ("nap", 1, 1, "nap, the animal asleep lying on its belly", ("lying",)),
    ("wade", 4, 2, "wade, the animal standing in the water of its pool", ("standing", "swimming")),
]
COUNTS = {a[0]: a[1] for a in ANIMS}
PARTS = ("back", "neck", "head", "face", "legs", "feet", "coat")
# words a judge may use for a part, read as that part
SYNONYMS = {"body": "back", "belly": "back", "rump": "back", "torso": "back", "outline": "back",
            "back/body": "back", "barrel": "back", "throat": "neck", "ear": "head", "ears": "head",
            "skull": "head", "eye": "face", "eyes": "face", "nose": "face", "muzzle": "face",
            "snout": "face", "mouth": "face", "leg": "legs", "foot": "feet", "paws": "feet",
            "paw": "feet", "toes": "feet", "fur": "coat", "colour": "coat", "color": "coat",
            "colours": "coat", "colors": "coat"}
GROW_PARTS = ("coat", "feet", "face")  # the detail faults that make the animal grow (R3)
SOURCES = ["src/capybara.rs", "src/capybara_art.rs", "src/capybara_frames.rs",
           "scripts/capy_parts.py", "scripts/capy_frames.py", "scripts/capy_panel.sh",
           "scripts/capy_panel.py", "scripts/capy_panel_prompt.txt", "scripts/capy_refsheet.py",
           "scripts/capy_r9cut.py", "AGENTS.md"]
CLAUDE = ["claude", "-p", "--input-format", "stream-json", "--output-format", "stream-json",
          "--verbose", "--model", "opus", "--effort", "medium", "--max-budget-usd", "6",
          "--max-turns", "40", "--tools", "", "--strict-mcp-config",
          "--disable-slash-commands", "--no-session-persistence"]


def run(cmd, **kw):
    return subprocess.run(cmd, cwd=ROOT, check=True, text=True, **kw)


def now_et():
    return datetime.datetime.now(ZoneInfo("America/New_York")).strftime("%Y-%m-%d %H:%M ET")


def prompt_hash():
    return hashlib.sha256(open(PROMPT, "rb").read()).hexdigest()[:16]


def sections():
    """The prompt file's sections (INTRO, BLIND, REJECTED, ANIMATION, RETRY)."""
    text = open(PROMPT, encoding="utf-8").read()
    if ANSWER in text.lower():
        sys.exit(f"{PROMPT} names the animal: take it out")
    out, name = {}, None
    for line in text.splitlines():
        m = re.match(r"=== (.+)$", line)
        if m:
            name = m.group(1).strip()
            out[name] = []
        elif name:
            out[name].append(line)
    return {k: "\n".join(v).strip() for k, v in out.items()}


# ---- frames and pictures -------------------------------------------------------------------

def frames_in(d):
    """{animation: [frame files in order]} for the animations found in folder d."""
    out = {}
    for name, *_ in ANIMS:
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
    run(["cargo", "test", "--lib", "dump_panel", "--", "--quiet"], env=env,
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    got = frames_in(ans)
    for name, k in COUNTS.items():
        if len(got.get(name, [])) != k:
            sys.exit(f"capture has {len(got.get(name, []))} {name} frames, not {k}")


def strip(out, title, files, code=None, cols=5, prefix=""):
    cmd = [PY, "-I", FRAMES, "strip", out, title, "--cols", str(cols), "--prefix", prefix]
    if code:
        cmd += ["--code", code]
    run(cmd + files)


def fit(img, w, h):
    img = img.copy()
    img.thumbnail((w, h), Image.LANCZOS)
    return img


def photo_sheets():
    """The uncaptioned photo pictures, built once into plans/r12/photos/, every animal facing
    left like the drawings: {"standing": path, "lying": path, "swimming": path}."""
    pd = os.path.join(R12, "photos")
    os.makedirs(pd, exist_ok=True)
    paths = {k: os.path.join(pd, f"{k}.png") for k in ("standing", "lying", "swimming")}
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


# ---- one judge -----------------------------------------------------------------------------

def message(text, paths):
    content = [{"type": "text", "text": text}]
    for path in paths:
        data = base64.b64encode(open(path, "rb").read()).decode()
        content.append({"type": "image",
                        "source": {"type": "base64", "media_type": "image/png", "data": data}})
    return json.dumps({"type": "user", "message": {"role": "user", "content": content}})


def fields(reply):
    """(CODES value, ANIMAL value, [FAULT values]) from a reply."""
    codes = animal = None
    faults = []
    for line in reply.splitlines():
        line = line.strip().lstrip("-*>• ").strip("`*").strip()
        m = re.match(r"(CODES?|ANIMAL|FAULT)\s*[=:]\s*(.*)$", line, re.I)
        if not m:
            continue
        key, val = m.group(1).upper(), m.group(2).strip().strip("`*").strip()
        if key.startswith("CODE"):
            codes = val
        elif key == "ANIMAL":
            animal = val
        else:
            faults.append(val)
    return codes, animal, faults


def parse_blind(reply, code):
    codes, animal, _ = fields(reply)
    if codes is None or animal is None:
        return "the CODES or ANIMAL line is missing"
    got = [c.upper() for c in re.findall(r"[A-Za-z]{4}", codes)]
    if got != [code]:
        return f"CODES={codes} is not this drawing's code"
    word = re.sub(r"[^a-z]", "", animal.lower())
    if word.endswith("s") and word[:-1] == ANSWER:
        word = ANSWER
    return {"animal": word}


def parse_anim(reply, code):
    codes, _, faults = fields(reply)
    if codes is None:
        return "the CODES line is missing"
    got = [c.upper() for c in re.findall(r"[A-Za-z]{4}", codes)]
    if got != [code]:
        return f"CODES={codes} is not this picture's code"
    out = []
    for f in faults:
        bits = [b.strip() for b in f.split("|")]
        if len(bits) < 3:
            return f"a FAULT line has fewer than three parts: {f[:80]!r}"
        word = re.match(r"[a-z/]*", bits[0].lower().strip("*`[]<> ")).group(0)
        part = SYNONYMS.get(word, word)
        sev = re.match(r"[a-z]*", bits[1].lower().strip("*`[]<> ")).group(0)
        if part not in PARTS:
            return f"a FAULT line names {bits[0]!r}, not one of {', '.join(PARTS)}"
        if sev not in ("major", "minor"):
            return f"a FAULT line rates {bits[1]!r}, not major or minor"
        out.append({"part": part, "sev": sev, "what": " | ".join(bits[2:])})
    if len(out) < 3:
        return f"{len(out)} FAULT lines, not three or more"
    return {"faults": out}


class UsageLimit(RuntimeError):
    """The account's usage limit stopped a judge: launching it again cannot help."""


def converse(j, turns, texts, jd, attempt):
    """One judge launch, one conversation: each turn is sent after the last is answered,
    and a reply that cannot be read is asked for once more. Returns (records, cost)."""
    cwd = os.path.join(JUDGE_HOME, f"j{j}")
    os.makedirs(cwd, exist_ok=True)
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
                raise RuntimeError(f"judge {j} ended before answering {tag}")
            events.write(line)
            try:
                ev = json.loads(line)
            except json.JSONDecodeError:
                continue
            if ev.get("type") == "result":
                timer.cancel()
                cost = ev.get("total_cost_usd") or cost
                if ev.get("is_error"):
                    # the reason is in terminal_reason and the result text (subtype stays
                    # "success" even then), e.g. "You've hit your 5-hour limit"
                    why = f"{ev.get('terminal_reason')}: {(ev.get('result') or '').strip()[:120]}"
                    if re.search(r"hit your .*limit", ev.get("result") or "", re.I):
                        raise UsageLimit(f"judge {j} stopped at {tag}: {why}")
                    raise RuntimeError(f"judge {j} error at {tag}: {why}")
                reply = ev.get("result") or ""
                with open(os.path.join(jd, f"reply-{attempt}-{tag}.txt"), "w") as f:
                    f.write(reply)
                return reply

    try:
        for k, (name, text, paths, code) in enumerate(turns):
            tag = name or "blind"
            check = parse_blind if name is None else parse_anim
            got = check(say(message(text, paths), tag), code)
            if isinstance(got, str):
                why = got
                got = check(say(message(texts["RETRY"].replace("{WHY}", why), []),
                                tag + "-retry"), code)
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


def judge(j, pics, photos, texts, jd, frames):
    """Judge j's record; a judge that dies is launched once more."""
    k = sum(1 for name, _, _ in pics if name)
    turns = []
    for name, path, code in pics:
        if name is None:
            turns.append((None, texts["INTRO"] + "\n\n" + texts["BLIND"], [path], code))
            continue
        _, _, _, what, kinds = next(a for a in ANIMS if a[0] == name)
        i = len(turns)
        n = len(frames[name])
        text = texts["ANIMATION"].replace("{I}", str(i)).replace("{K}", str(k)) \
            .replace("{WHAT}", what).replace("{N}", str(n))
        if i == 1:
            text = texts["REJECTED"] + "\n\n" + text
        turns.append((name, text, [path] + [photos[x] for x in kinds], code))
    rec = {"judge": j, "launches": 0, "cost": 0.0, "turns": [], "error": None}
    for attempt in (1, 2):
        rec["launches"] += 1
        try:
            recs, cost = converse(j, turns, texts, jd, attempt)
        except UsageLimit as e:
            rec["error"] = f"attempt {attempt}: usage limit: {e}"
            return rec
        except Exception as e:  # noqa: BLE001 - a dead judge is logged and launched again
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


def verdict(rec):
    if rec["error"] or not rec["turns"]:
        return "ERROR"
    named = rec["turns"][0].get("animal") == ANSWER
    majors = sum(1 for t in rec["turns"][1:] for f in t["faults"] if f["sev"] == "major")
    return "PASS" if named and majors == 0 else "FAIL"


def judge_sets(sets, rng):
    """Three fresh judges on each set [(frames, out folder, seed)], all from one pool of
    AT_ONCE; returns [(overall, records, marks)] per set and writes each result.json."""
    texts = sections()
    photos = photo_sheets()
    tasks = []
    for si, (frames, out, seed) in enumerate(sets):
        for j in range(1, JUDGES + 1):
            jd = os.path.join(out, f"judge-{j}")
            tasks.append((si, j, pictures(frames, jd, 3 * seed + j, rng), jd, frames))
    with ThreadPoolExecutor(max_workers=AT_ONCE) as pool:
        recs = list(pool.map(lambda t: judge(t[1], t[2], photos, texts, t[3], t[4]), tasks))
    res = []
    for si, (frames, out, seed) in enumerate(sets):
        rs = [r for t, r in zip(tasks, recs) if t[0] == si]
        pics = {t[1]: t[2] for t in tasks if t[0] == si}
        marks = [verdict(r) for r in rs]
        overall = ("ERROR" if "ERROR" in marks else
                   "PASS" if all(m == "PASS" for m in marks) else "FAIL")
        with open(os.path.join(out, "result.json"), "w") as f:
            json.dump({"verdict": overall, "marks": marks, "prompt": prompt_hash(), "judges": rs,
                       "codes": {j: [c for _, _, c in pics[j]] for j in pics}}, f, indent=1)
        res.append((overall, rs, marks))
    return res


# ---- reporting -----------------------------------------------------------------------------

def summary(rec, mark):
    """One judge on one log line: verdict, blind answer, major faults per animation."""
    if mark == "ERROR":
        return f"J{rec['judge']} ERROR ({rec['error']})"
    t = rec["turns"]
    per = []
    for x in t[1:]:
        m = [f["part"] for f in x["faults"] if f["sev"] == "major"]
        per.append(f"{x['name']} {len(m)}M" + (f" ({','.join(m)})" if m else ""))
    return f"J{rec['judge']} {mark}: blind {t[0]['animal']}; major " + ", ".join(per)


def print_faults(recs, marks):
    for r, m in zip(recs, marks):
        if m == "ERROR":
            print(f"  judge {r['judge']}: ERROR {r['error']}")
            continue
        print(f"  judge {r['judge']}: {m}; blind ANIMAL={r['turns'][0]['animal']}")
        for x in r["turns"][1:]:
            for f in x["faults"]:
                print(f"    {x['name']:8} {f['sev']:5} {f['part']:5} {f['what'][:170]}")


def tally(recs):
    """Major faults by part over all judges and animations, most first."""
    c = {}
    for r in recs:
        for x in r["turns"][1:]:
            for f in x.get("faults", []):
                if f["sev"] == "major":
                    c[f["part"]] = c.get(f["part"], 0) + 1
    return ", ".join(f"{p} {n}" for p, n in sorted(c.items(), key=lambda kv: -kv[1])) or "none"


def log_header():
    os.makedirs(R12, exist_ok=True)
    if not os.path.exists(LOG):
        with open(LOG, "w") as f:
            f.write("# Capybara round 12: judge log\n\n"
                    "Calibration lines first (`scripts/capy_panel.sh --calibrate`): three fresh "
                    "judges on each set the owner rejected (round 11's last frames, "
                    "`plans/r11/round-3/ans`, and frames cut from the round-9 GIFs, "
                    "`plans/r12/calib-r9`). Then one line per panel round (`scripts/capy_panel.sh "
                    "\"<msg>\"`): round, commit, time, verdict, and per judge its blind answer and "
                    "the number of major faults (and their parts) in each animation.\n\n")


def round_lines():
    if not os.path.exists(LOG):
        return []
    return [l for l in open(LOG).read().splitlines() if l.startswith("- round ")]


def next_round():
    os.makedirs(R12, exist_ok=True)
    done = [int(m.group(1)) for d in os.listdir(R12) if (m := re.match(r"round-(\d+)$", d))]
    return max(done, default=0) + 1


def commit(n, msg):
    run(["git", "add", "--"] + [p for p in SOURCES if os.path.exists(os.path.join(ROOT, p))])
    # CAPY_COMMIT_TRAILER: the attribution lines the session that runs the round must end
    # its commits with (they name that session, so the caller passes them)
    trailer = os.environ.get("CAPY_COMMIT_TRAILER", "").strip()
    run(["git", "commit", "--allow-empty", "-q", "-m", f"Capybara r12 panel round {n}: {msg}"]
        + (["-m", trailer] if trailer else []))
    return run(["git", "rev-parse", "--short", "HEAD"], capture_output=True).stdout.strip()


def grow_check():
    """GROW when the same coat, feet or face fault was major (two judges or more) in each of
    the last three rounds (R3)."""
    rounds = []
    for d in sorted((d for d in os.listdir(R12) if re.match(r"round-\d+$", d)),
                    key=lambda d: int(d.split("-")[1])):
        p = os.path.join(R12, d, "result.json")
        if not os.path.exists(p):
            continue
        res = json.load(open(p))
        if res.get("verdict") == "ERROR":
            continue
        major = set()
        for part in GROW_PARTS:
            n = sum(1 for r in res["judges"]
                    if any(f["part"] == part and f["sev"] == "major"
                           for x in r["turns"][1:] for f in x.get("faults", [])))
            if n >= 2:
                major.add(part)
        rounds.append((d, major))
    last = rounds[-3:]
    if len(last) == 3:
        same = set.intersection(*(m for _, m in last))
        if same:
            return f"GROW: {', '.join(sorted(same))} major in {', '.join(d for d, _ in last)}"
    return None


def people_strips(frames, sd):
    os.makedirs(sd, exist_ok=True)
    for name, _, cols, _, _ in ANIMS:
        if name in frames:
            strip(os.path.join(sd, f"{name}.png"), name, frames[name], None, cols)


def still_strips(frames, tag):
    """plans/stills/capy-r12-<animation>-strip.png, frames large and numbered."""
    for name, _, cols, _, _ in ANIMS:
        if name in frames:
            strip(os.path.join(STILLS, f"capy-r12-{name}-strip.png"),
                  f"{name} ({tag})", frames[name], None, cols)


# ---- modes ---------------------------------------------------------------------------------

def calibrate(rng):
    if not os.path.isdir(REJECTED[1][1]) or not os.listdir(REJECTED[1][1]):
        run([PY, "-I", CUT, REJECTED[1][1]], stdout=subprocess.DEVNULL)
    log_header()
    if round_lines():
        sys.exit("the log already has round lines: calibration lines go before round 1")
    cd = os.path.join(R12, "calibration")
    k = max([int(m.group(1)) for d in (os.listdir(cd) if os.path.isdir(cd) else [])
             if (m := re.match(r"run-(\d+)$", d))], default=0) + 1
    ok, total, launches = True, 0.0, 0
    sets = []
    for label, d in REJECTED:
        out = os.path.join(cd, f"run-{k}", label.replace(" ", ""))
        os.makedirs(out, exist_ok=True)
        sets.append((frames_in(d), out, k))
    for (label, d), (overall, recs, marks) in zip(REJECTED, judge_sets(sets, rng)):
        total += sum(r["cost"] for r in recs)
        launches += sum(r["launches"] for r in recs)
        good = all(m == "FAIL" for m in marks)
        ok &= good
        with open(LOG, "a") as f:
            f.write(f"- calibration {k} | {label} ({os.path.relpath(d, ROOT)}) | {now_et()} | "
                    f"prompt {prompt_hash()} | {'all judges FAIL' if good else 'NOT all FAIL'} | "
                    + " || ".join(summary(r, m) for r, m in zip(recs, marks)) + "\n")
        print(f"calibration {k}, {label}: {marks}; majors by part: {tally(recs)}")
        print_faults(recs, marks)
    if ok:
        json.dump({"prompt": prompt_hash(), "run": k, "time": now_et()}, open(CALIBRATED, "w"))
    print(f"calibration {k}: {'every judge FAILED both rejected sets' if ok else 'NOT calibrated'}"
          f" ({launches} judge launches, ${total:.2f})")


def judge_dir(d, label, rng):
    frames = frames_in(d)
    if "walk" not in frames:
        sys.exit(f"{d} has no walk-0.ans or walk-0.png")
    stamp = datetime.datetime.now(ZoneInfo("America/New_York")).strftime("%Y%m%d-%H%M%S")
    out = os.path.join(R12, "judged", f"{label or os.path.basename(os.path.normpath(d))}-{stamp}")
    os.makedirs(out)
    [(overall, recs, marks)] = judge_sets([(frames, out, random.randrange(8))], rng)
    print(f"{d}: {overall} ({', '.join(marks)}); majors by part: {tally(recs)}; in {out}")
    for r, m in zip(recs, marks):
        print("  " + summary(r, m))
    print_faults(recs, marks)


def one_round(msg, rng):
    cal = json.load(open(CALIBRATED)) if os.path.exists(CALIBRATED) else {}
    if cal.get("prompt") != prompt_hash():
        sys.exit("this prompt has not been calibrated: run capy_panel.sh --calibrate first")
    n = next_round()
    rd = os.path.join(R12, f"round-{n}")
    os.makedirs(rd)
    sha = commit(n, msg)
    print(f"round {n}: commit {sha}")
    ans = os.path.join(rd, "ans")
    capture(ans)
    frames = frames_in(ans)
    people_strips(frames, os.path.join(rd, "strips"))
    [(overall, recs, marks)] = judge_sets([(frames, rd, n)], rng)
    log_header()
    with open(LOG, "a") as f:
        f.write(f"- round {n} | {sha} | {now_et()} | {overall} | "
                + " || ".join(summary(r, m) for r, m in zip(recs, marks)) + "\n")
    launches = sum(r["launches"] for r in recs)
    cost = sum(r["cost"] for r in recs)
    print(f"round {n}: {overall} ({', '.join(marks)}; {launches} judge launches, ${cost:.2f})")
    print(f"majors by part: {tally(recs)}")
    if overall != "PASS":
        print_faults(recs, marks)
    fails = sum(1 for l in round_lines() if " | FAIL | " in l)
    if overall == "FAIL" and fails % 5 == 0:
        still_strips(frames, f"round {n}")
        print(f"strips refreshed in plans/stills/capy-r12-*-strip.png (FAIL round {fails})")
    g = grow_check()
    if g:
        print(g)


def main():
    args = sys.argv[1:]
    rng = random.SystemRandom()
    if args == ["--calibrate"]:
        calibrate(rng)
    elif args[:1] == ["--judge-dir"] and len(args) in (2, 4) and (len(args) == 2 or args[2] == "--label"):
        judge_dir(args[1], args[3] if len(args) == 4 else None, rng)
    elif args == ["--no-judge"]:
        rd = os.path.join(R12, "preview")
        ans = os.path.join(rd, "ans")
        capture(ans)
        people_strips(frames_in(ans), os.path.join(rd, "strips"))
        print(f"strips in {rd}/strips")
    elif len(args) == 1 and args[0].strip() and not args[0].startswith("-"):
        one_round(args[0], rng)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
