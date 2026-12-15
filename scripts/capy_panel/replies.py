"""Talking to one judge and reading its replies."""
import base64
import json
import os
import re
import subprocess
import threading

from common import ANIMS, ANSWER, CLAUDE, JUDGE_HOME, PARTS, STEP_TIMEOUT, SYNONYMS
from frames import strip


def message(text, paths):
    content = [{"type": "text", "text": text}]
    for path in paths:
        with open(path, "rb") as file:
            data = base64.b64encode(file.read()).decode()
        content.append({"type": "image",
                        "source": {"type": "base64", "media_type": "image/png", "data": data}})
    return json.dumps({"type": "user", "message": {"role": "user", "content": content}})


def fields(reply):
    out = {}
    for line in reply.splitlines():
        line = line.strip().lstrip("-*>• ").strip("`*").strip()
        match = re.match(r"(CODES?|ANIMAL|OVERALL|FAULT|RANK|CLAIM\s*\d+)\s*[=:]\s*(.*)$", line, re.I)
        if not match:
            continue
        key = re.sub(r"\s+", " ", match.group(1).upper())
        key = "CODES" if key.startswith("CODE") else key
        out.setdefault(key, []).append(match.group(2).strip().strip("`*").strip())
    return out


def code_check(got, code):
    if "CODES" not in got:
        return "the CODES line is missing"
    if [word.upper() for word in re.findall(r"[A-Za-z]{4}", got["CODES"][-1])] != [code]:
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
    got = fields(reply)
    bad = code_check(got, code)
    if bad:
        return bad
    if "OVERALL" not in got or not got["OVERALL"][0]:
        return "the OVERALL line is missing"
    out, dropped = [], 0
    for fault_line in got.get("FAULT", []):
        bits = [bit.strip() for bit in fault_line.split("|")]
        if len(bits) < 5:
            return ("a FAULT line has fewer than five fields (photos | drawing | part | "
                    f"major or minor | confidence): {fault_line[:80]!r}")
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
    got = fields(reply)
    if "RANK" not in got:
        return "the RANK line is missing"
    seen = [word.upper() for word in re.findall(r"[A-Za-z]{4}", got["RANK"][-1])]
    seen = [word for word in seen if word in codes]
    if sorted(seen) != sorted(codes):
        return f"RANK needs each of the {len(codes)} codes once; got {len(seen)} of them"
    return {"rank": [codes[word] for word in seen]}


def parse_claims(reply, count):
    got = fields(reply)
    out = []
    for i in range(1, count + 1):
        vals = got.get(f"CLAIM {i}")
        if not vals:
            return f"the CLAIM {i} line is missing"
        match = re.search(r"\b(CONFIRM|REJECT)(ED|S)?\b\W*$", vals[-1], re.I) or \
            re.match(r"\W*(CONFIRM|REJECT)\b", vals[-1], re.I)
        if not match:
            return f"CLAIM {i} does not end in CONFIRM or REJECT"
        out.append({"confirm": match.group(1).upper() == "CONFIRM", "why": vals[-1][:300]})
    return {"claims": out}


class UsageLimit(RuntimeError):
    """The account's usage limit stopped a run: launching it again cannot help."""


def converse(who, cwd, turns, retry, jd, attempt):
    os.makedirs(cwd, exist_ok=True)
    os.makedirs(jd, exist_ok=True)
    with open(os.path.join(jd, f"events-{attempt}.jsonl"), "w", encoding="utf-8") as events, \
            open(os.path.join(jd, f"stderr-{attempt}.txt"), "w", encoding="utf-8") as err:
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
                    with open(os.path.join(jd, f"reply-{attempt}-{tag}.txt"), "w") as file:
                        file.write(reply)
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
    return recs, cost


def launch(who, cwd, turns, retry, jd):
    rec = {"launches": 0, "cost": 0.0, "turns": [], "error": None}
    for attempt in (1, 2):
        rec["launches"] += 1
        try:
            recs, cost = converse(who, cwd, turns, retry, jd, attempt)
        except UsageLimit as e:
            rec["error"] = f"attempt {attempt}: usage limit: {e}"
            return rec
        except Exception as e:
            rec["error"] = f"attempt {attempt}: {e}"
            continue
        rec["cost"] += cost
        rec["turns"] = recs
        bad = [one for one in recs if "error" in one]
        rec["error"] = f"{bad[0]['name']}: {bad[0]['error']}" if bad else None
        if len(recs) != len(turns) and not bad:
            rec["error"] = "fewer replies than turns"
        return rec
    return rec


def judge(judge_no, pics, photos, texts, jd, frames, rng):
    count = sum(1 for name, _, _ in pics if name)
    turns = []
    for name, path, code in pics:
        if name is None:
            turns.append(("blind", texts["INTRO"] + "\n\n" + texts["BLIND"], [path],
                          lambda reply, shown=code: parse_blind(reply, shown)))
            continue
        _, _, _, what, kinds = next(anim for anim in ANIMS if anim[0] == name)
        i = len(turns)
        text = texts["ANIMATION"].replace("{I}", str(i)).replace("{K}", str(count)) \
            .replace("{WHAT}", what).replace("{N}", str(len(frames[name])))
        if i == 1:
            text = texts["COMPARE"] + "\n\n" + text
        turns.append((name, text, [path] + [photos[x] for x in kinds],
                      lambda reply, shown=code: parse_anim(reply, shown)))
    again = [(name, path, code) for name, path, code in pics if name]
    rng.shuffle(again)
    codes = {code: name for name, _, code in again}
    turns.append(("rank", texts["RANK"].replace("{K}", str(count)), [pic for _, pic, _ in again],
                  lambda reply: parse_rank(reply, codes)))
    rec = launch(f"judge {judge_no}", os.path.join(JUDGE_HOME, f"j{judge_no}"), turns, texts["RETRY"], jd)
    rec["judge"] = judge_no
    return rec


def second_pass(recs, frames, photos, texts, out, rng):
    turns, slots = [], []
    for name, _, cols, what, kinds in ANIMS:
        claims = [(rec["judge"], fault) for rec in recs for turn in rec["turns"] if turn["name"] == name
                  for fault in turn["faults"] if fault["sev"] == "major"]
        if not claims:
            continue
        rng.shuffle(claims)
        pic = os.path.join(out, "filter", f"{name}.png")
        os.makedirs(os.path.dirname(pic), exist_ok=True)
        strip(pic, " ", frames[name], None, cols)
        lines = "\n".join(f"{i}. {fault['part']}: {fault['photo']} / {fault['drawing']}"
                          for i, (_, fault) in enumerate(claims, 1))
        text = texts["CLAIMS"].replace("{WHAT}", what).replace("{N}", str(len(frames[name]))) \
            .replace("{CLAIMS}", lines)
        if not turns:
            text = texts["INTRO"] + "\n\n" + text
        turns.append((name, text, [pic] + [photos[x] for x in kinds],
                      lambda reply, count=len(claims): parse_claims(reply, count)))
        slots.append(claims)
    if not turns:
        return {"launches": 0, "cost": 0.0, "turns": [], "error": None}
    rec = launch("second pass", os.path.join(JUDGE_HOME, "f"), turns, texts["RETRY"],
                 os.path.join(out, "filter"))
    if not rec["error"]:
        for claims, turn in zip(slots, rec["turns"]):
            for (_, fault), verdict in zip(claims, turn["claims"]):
                fault["confirmed"] = verdict["confirm"]
                fault["filter"] = verdict["why"]
    return rec
