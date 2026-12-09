#!/usr/bin/env python3
"""One round of the blind three-judge panel for the capybara frames (run capy_panel.sh).

    capy_panel.sh "<what changed since the last round>"   commit, capture, judge, log
    capy_panel.sh --no-judge                               capture and build pictures only
                                                           (no commit, no judges, no log),
                                                           into plans/r11/preview/

Each round:
  1. commits the capybara sources (one commit per round, before judging; the message is
     "Capybara r11 panel round <N>: <argument>"),
  2. captures every frame of seated, walk, roll and the idles at 96x22 with the
     `dump_panel` test into plans/r11/round-<N>/ans/,
  3. builds the pictures, cropped to the animal on the terminal background, each sextant
     pixel 6 x 8 px, with a random 4-letter code in the top-left corner of each picture,
  4. asks three fresh `claude -p` judges (at most two at once), each in three steps in one
     conversation: one walk frame (N mod 8) alone; seated + three walk + three roll; the
     full suite, one picture per animation,
  5. checks every reply (the codes echoed, the reply lines present); a bad reply repeats
     that judge's call once, then the round is ERROR,
  6. prints the verdict (on FAIL each judge's guesses, WRONG frames and FIX sentence) and
     adds one line to plans/r11/JUDGE_LOG.md.

PASS: every judge names the animal at all three steps, lists no WRONG frame at step 3, says
the walk picture (B) shows walking and the roll picture (C) rolling onto its back.

The judges run in a neutral folder (~/.cache/judge-panel/j<k>) outside the repo, so no
project file, commit message or path tells them what the animal is; the pictures go inline
with neutral captions. The prompt is scripts/capy_panel_prompt.txt and never names it.
"""
import base64
import datetime
import json
import os
import random
import re
import subprocess
import sys
import threading
from concurrent.futures import ThreadPoolExecutor
from zoneinfo import ZoneInfo

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PY = os.path.join(ROOT, "plans", "r8", "venv", "bin", "python")
FRAMES = os.path.join(ROOT, "scripts", "capy_frames.py")
PROMPT = os.path.join(ROOT, "scripts", "capy_panel_prompt.txt")
R11 = os.path.join(ROOT, "plans", "r11")
LOG = os.path.join(R11, "JUDGE_LOG.md")
JUDGE_HOME = os.path.expanduser("~/.cache/judge-panel")
ANSWER = "capybara"
JUDGES = 3
AT_ONCE = 2  # the usage guard allows two headless runs at once
STEP_TIMEOUT = 900  # seconds a judge may take for one step
# every animation the panel captures, with its frame count
COUNTS = {"seated": 1, "walk": 8, "roll": 7, "getup": 5, "liedown": 5, "situp": 5,
          "graze": 2, "stretch": 3, "nap": 1, "wade": 4}
# the step-3 pictures in order: (letter, animation, frames per row)
SUITE = [("A", "seated", 5), ("B", "walk", 4), ("C", "roll", 4), ("D", "getup", 5),
         ("E", "liedown", 5), ("F", "situp", 5), ("G", "graze", 5), ("H", "stretch", 5),
         ("I", "nap", 5), ("J", "wade", 4)]
WALK, ROLL = "B", "C"
SOURCES = ["src/capybara.rs", "src/capybara_art.rs", "src/capybara_frames.rs",
           "scripts/capy_parts.py", "scripts/capy_frames.py", "scripts/capy_panel.sh",
           "scripts/capy_panel.py", "scripts/capy_panel_prompt.txt", "scripts/capy_refsheet.py",
           "AGENTS.md"]
CLAUDE = ["claude", "-p", "--input-format", "stream-json", "--output-format", "stream-json",
          "--verbose", "--model", "opus", "--effort", "medium", "--max-budget-usd", "3",
          "--max-turns", "6", "--tools", "", "--strict-mcp-config",
          "--disable-slash-commands", "--no-session-persistence"]
KEYS = ("CODES", "ANIMAL", "WRONG", "FIX")


def run(cmd, **kw):
    return subprocess.run(cmd, cwd=ROOT, check=True, text=True, **kw)


def sections():
    """The prompt file's sections (INTRO, STEP 1, STEP 2, STEP 3)."""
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


def next_round():
    os.makedirs(R11, exist_ok=True)
    done = [int(m.group(1)) for d in os.listdir(R11) if (m := re.match(r"round-(\d+)$", d))]
    return max(done, default=0) + 1


def commit(n, msg):
    run(["git", "add", "--"] + [p for p in SOURCES if os.path.exists(os.path.join(ROOT, p))])
    run(["git", "commit", "--allow-empty", "-q", "-m", f"Capybara r11 panel round {n}: {msg}"])
    return run(["git", "rev-parse", "--short", "HEAD"], capture_output=True).stdout.strip()


def capture(ans):
    os.makedirs(ans, exist_ok=True)
    for f in os.listdir(ans):
        os.remove(os.path.join(ans, f))
    env = dict(os.environ, CAPY_PANEL=ans, CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "2"))
    run(["cargo", "test", "--lib", "dump_panel", "--", "--quiet"], env=env,
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for name, k in COUNTS.items():
        for i in range(k):
            if not os.path.exists(os.path.join(ans, f"{name}-{i}.ans")):
                sys.exit(f"capture missing {name}-{i}.ans")
        if os.path.exists(os.path.join(ans, f"{name}-{k}.ans")):
            sys.exit(f"capture has more {name} frames than {k}")


def ansi(ans, name, i):
    return os.path.join(ans, f"{name}-{i}.ans")


def strip(out, title, files, code=None, cols=5, prefix=""):
    cmd = [PY, "-I", FRAMES, "strip", out, title, "--cols", str(cols), "--prefix", prefix]
    if code:
        cmd += ["--code", code]
    run(cmd + files)


def new_code(rng, used):
    while True:
        c = "".join(rng.choice("ABCDEFGHJKLMNPQRSTUVWXYZ") for _ in range(4))
        if c not in used:
            used.add(c)
            return c


def pictures(rd, ans, n, j, rng):
    """Judge j's pictures: [(step text key, [(caption, path, code)])] for the three steps."""
    jd = os.path.join(rd, f"judge-{j}")
    os.makedirs(jd, exist_ok=True)
    used = set()
    w = n % 8
    c = new_code(rng, used)
    s1 = [(None, os.path.join(jd, "step1.png"), c)]
    strip(s1[0][1], " ", [ansi(ans, "walk", w)], c, 1, "F")
    c = new_code(rng, used)
    s2 = [(None, os.path.join(jd, "step2.png"), c)]
    two = [ansi(ans, "seated", 0)] + [ansi(ans, "walk", (w + d) % 8) for d in (2, 4, 6)]
    two += [ansi(ans, "roll", i) for i in (2, 3, 5)]
    strip(s2[0][1], " ", two, c, 4, "P")
    s3 = []
    for letter, name, cols in SUITE:
        c = new_code(rng, used)
        p = os.path.join(jd, f"step3-{letter}.png")
        strip(p, f"Picture {letter}", [ansi(ans, name, i) for i in range(COUNTS[name])],
              c, cols, letter)
        s3.append((f"Picture {letter}:", p, c))
    return [s1, s2, s3]


def message(text, pics):
    content = [{"type": "text", "text": text}]
    for caption, path, _ in pics:
        if caption:
            content.append({"type": "text", "text": caption})
        data = base64.b64encode(open(path, "rb").read()).decode()
        content.append({"type": "image",
                        "source": {"type": "base64", "media_type": "image/png", "data": data}})
    return json.dumps({"type": "user", "message": {"role": "user", "content": content}})


def ask(j, steps, texts, jd, attempt):
    """One judge launch: three user turns in one conversation, each answered before the
    next is sent. Returns ([reply text per step], cost in USD)."""
    cwd = os.path.join(JUDGE_HOME, f"j{j}")
    os.makedirs(cwd, exist_ok=True)
    events = open(os.path.join(jd, f"events-{attempt}.jsonl"), "w", encoding="utf-8")
    err = open(os.path.join(jd, f"stderr-{attempt}.txt"), "w", encoding="utf-8")
    proc = subprocess.Popen(CLAUDE, cwd=cwd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=err, text=True, bufsize=1)
    replies, cost = [], 0.0
    timer = None
    try:
        for k, (text, pics) in enumerate(zip(texts, steps)):
            timer = threading.Timer(STEP_TIMEOUT, proc.kill)
            timer.start()
            proc.stdin.write(message(text, pics) + "\n")
            proc.stdin.flush()
            while True:
                line = proc.stdout.readline()
                if not line:
                    raise RuntimeError(f"judge {j} ended before answering step {k + 1}")
                events.write(line)
                try:
                    ev = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if ev.get("type") == "result":
                    replies.append(ev.get("result") or "" if not ev.get("is_error") else "")
                    cost = ev.get("total_cost_usd") or cost
                    break
            timer.cancel()
            with open(os.path.join(jd, f"reply-{attempt}-step{k + 1}.txt"), "w") as f:
                f.write(replies[-1])
        proc.stdin.close()
        proc.wait(timeout=120)
    finally:
        if timer:
            timer.cancel()
        if proc.poll() is None:
            proc.kill()
        events.close()
        err.close()
    return replies, cost


def parse(reply, codes, letters=None, earlier=()):
    """The reply's fields, or a string saying what is wrong with it. A reply that also
    repeats the codes of earlier steps before this step's still echoes them."""
    kv = {}
    for line in reply.splitlines():
        line = line.strip().strip("`*").strip()
        m = re.match(r"(CODES|ANIMAL|WRONG|FIX|DOING\s+[A-Z])\s*=\s*(.*)$", line, re.I)
        if m:
            kv[re.sub(r"\s+", " ", m.group(1).upper())] = m.group(2).strip().strip("`*").strip()
    missing = [k for k in KEYS if k not in kv]
    if letters:
        missing += [f"DOING {x}" for x in letters if f"DOING {x}" not in kv]
    if missing:
        return f"missing {', '.join(missing)}"
    got = [c.upper() for c in re.findall(r"[A-Za-z]{4}", kv["CODES"])]
    if got != codes and got != list(earlier) + codes:
        return f"codes {got} != {codes}"
    wrong = kv["WRONG"]
    frames = [] if re.fullmatch(r"(?i)none\.?|-|", wrong) else re.findall(r"[A-Z]\d+", wrong.upper())
    if wrong and not frames and not re.fullmatch(r"(?i)none\.?|-", wrong):
        return f"WRONG unreadable: {wrong!r}"
    return {"animal": re.sub(r"[^a-z]", "", kv["ANIMAL"].lower()), "wrong": frames,
            "fix": kv["FIX"], "doing": {k[-1]: v for k, v in kv.items() if k.startswith("DOING")}}


def judge(j, steps, texts, jd):
    """Ask judge j, repeating the call once on a bad reply. Returns its record."""
    codes = [[c for _, _, c in s] for s in steps]
    letters = [x for x, _, _ in SUITE]
    rec = {"judge": j, "launches": 0, "cost": 0.0, "steps": [], "error": None}
    for attempt in (1, 2):
        rec["launches"] += 1
        try:
            replies, cost = ask(j, steps, texts, jd, attempt)
        except Exception as e:  # noqa: BLE001 - any failure is logged and retried once
            rec["error"] = f"attempt {attempt}: {e}"
            continue
        rec["cost"] += cost
        parsed = [parse(r, codes[k], letters if k == 2 else None, sum(codes[:k], []))
                  for k, r in enumerate(replies)]
        bad = [f"step {k + 1}: {p}" for k, p in enumerate(parsed) if isinstance(p, str)]
        if not bad:
            rec["steps"], rec["error"] = parsed, None
            return rec
        rec["error"] = f"attempt {attempt}: " + "; ".join(bad)
    return rec


def verdict(rec):
    s = rec["steps"]
    if rec["error"] or len(s) != 3:
        return "ERROR"
    named = all(x["animal"] == ANSWER for x in s)
    walk = "walk" in s[2]["doing"].get(WALK, "").lower()
    roll = s[2]["doing"].get(ROLL, "").lower()
    rolls = "roll" in roll and "back" in roll
    return "PASS" if named and not s[2]["wrong"] and walk and rolls else "FAIL"


def log_line(n, sha, recs, overall):
    now = datetime.datetime.now(ZoneInfo("America/New_York")).strftime("%Y-%m-%d %H:%M ET")
    parts = []
    for r in recs:
        if r["error"] and not r["steps"]:
            parts.append(f"J{r['judge']} error ({r['error']})")
            continue
        s = r["steps"]
        parts.append(
            f"J{r['judge']} {'/'.join(x['animal'] for x in s)}; wrong "
            f"{','.join(s[2]['wrong']) or 'none'}; walk '{s[2]['doing'].get(WALK, '')}'; "
            f"roll '{s[2]['doing'].get(ROLL, '')}'")
    if not os.path.exists(LOG):
        with open(LOG, "w") as f:
            f.write("# Capybara round 11: judge log\n\nOne line per panel round "
                    "(scripts/capy_panel.sh): round, commit, time, verdict, each judge's "
                    "animal at steps 1/2/3, WRONG frames at step 3, and what it says the walk "
                    "(B) and roll (C) pictures show.\n\n")
    with open(LOG, "a") as f:
        f.write(f"- round {n} | {sha} | {now} | {overall} | " + " || ".join(parts) + "\n")


def main():
    args = sys.argv[1:]
    texts = sections()
    letters = ", ".join(x for x, _, _ in SUITE)
    texts = [texts["INTRO"] + "\n\n" + texts["STEP 1"], texts["STEP 2"],
             texts["STEP 3"].replace("{LETTERS}", letters)]
    if args == ["--no-judge"]:
        rd, n, sha = os.path.join(R11, "preview"), next_round(), None
    elif len(args) == 1 and args[0].strip() and not args[0].startswith("-"):
        n = next_round()
        rd = os.path.join(R11, f"round-{n}")
        os.makedirs(rd)
        sha = commit(n, args[0])
        print(f"round {n}: commit {sha}")
    else:
        sys.exit(__doc__)
    ans = os.path.join(rd, "ans")
    capture(ans)
    # the plain strips, for people (the judges get the coded pictures)
    sd = os.path.join(rd, "strips")
    os.makedirs(sd, exist_ok=True)
    for _, name, cols in SUITE:
        strip(os.path.join(sd, f"{name}.png"), name,
              [ansi(ans, name, i) for i in range(COUNTS[name])], None, cols)
    rng = random.SystemRandom()
    steps = {j: pictures(rd, ans, n, j, rng) for j in range(1, JUDGES + 1)}
    if sha is None:
        print(f"pictures in {rd}")
        return
    with ThreadPoolExecutor(max_workers=AT_ONCE) as pool:
        recs = list(pool.map(lambda j: judge(j, steps[j], texts, os.path.join(rd, f"judge-{j}")),
                             range(1, JUDGES + 1)))
    marks = [verdict(r) for r in recs]
    overall = "ERROR" if "ERROR" in marks else "PASS" if all(m == "PASS" for m in marks) else "FAIL"
    with open(os.path.join(rd, "result.json"), "w") as f:
        json.dump({"round": n, "commit": sha, "verdict": overall, "judges": recs,
                   "codes": {j: [[c for _, _, c in s] for s in steps[j]] for j in steps}}, f, indent=1)
    log_line(n, sha, recs, overall)
    launches = sum(r["launches"] for r in recs)
    cost = sum(r["cost"] for r in recs)
    print(f"round {n}: {overall} ({launches} judge launches, ${cost:.2f})")
    for r, m in zip(recs, marks):
        if r["error"] and not r["steps"]:
            print(f"  judge {r['judge']}: ERROR {r['error']}")
            continue
        s = r["steps"]
        print(f"  judge {r['judge']}: {m}; guesses {[x['animal'] for x in s]}; WRONG "
              f"{s[2]['wrong'] or 'none'}")
        for k, x in enumerate(s):
            if x["fix"].lower().rstrip(".") != "none":
                print(f"    FIX (step {k + 1}): {x['fix']}")
        for letter, what in sorted(s[2]["doing"].items()):
            print(f"    DOING {letter}: {what}")


if __name__ == "__main__":
    main()
