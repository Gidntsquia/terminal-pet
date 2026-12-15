"""The table of parameter values earlier candidates tried."""
import ast
import hashlib
import json
import os
import re
import subprocess
import sys

from common import (
    KEPT_BEST, NAMES, OLD_PANEL_DIR, PARAMS, PARAM_FILES, ROOT, load, out_of, read_text, save,
)
from reporting import tsv_add, tsv_rows


def consts_of(path, text):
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
        for match in re.finditer(r"^\s*(?:pub(?:\(\w+\))? )?const ([A-Z][A-Z0-9_]*): [^=]+ = ([^;]+);", text, re.M):
            value = re.sub(r"\s+", " ", match.group(2).strip())
            nums = re.findall(r"-?\d+\.?\d*(?:e-?\d+)?", re.sub(r"(?<=\d)_?(f32|f64|i32|u8|u16|usize)\b", "", value))
            if re.fullmatch(r"[\s\d.,()\[\]\-ef_usiz36248]+", value) and nums:
                out[match.group(1)] = [float(x) for x in nums] if len(nums) > 1 else float(nums[0])
            else:
                out[match.group(1)] = value
    return out


def consts_at(ref):
    out = {}
    for path in PARAM_FILES:
        if ref is None:
            full = os.path.join(ROOT, path)
            text = read_text(full) if os.path.exists(full) else ""
        else:
            shown = subprocess.run(["git", "show", f"{ref}:{path}"], cwd=ROOT, text=True, capture_output=True)
            text = shown.stdout if shown.returncode == 0 else ""
        out.update(consts_of(path, text))
    return out


def param_diff(old, new):
    return {name: [old.get(name), new[name]] for name in new if name in old and old[name] != new[name]} | \
           {name: [None, new[name]] for name in new if name not in old}


def flat(value):
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return [float(value)]
    if isinstance(value, (list, tuple)):
        out = []
        for x in value:
            inner = flat(x)
            if inner is None:
                return None
            out += inner
        return out
    return None


def near(left, right):
    fa, fb = flat(left), flat(right)
    if fa is None or fb is None:
        return left == right
    return len(fa) == len(fb) and all(abs(x - y) <= 0.05 * max(abs(x), abs(y)) for x, y in zip(fa, fb))


def short(value, limit=60):
    text = json.dumps(value) if not isinstance(value, str) else value
    return text if len(text) <= limit else text[:limit - 12] + f"...#{hashlib.sha1(text.encode()).hexdigest()[:6]}"


def params_text(diff):
    return "; ".join(f"{name} {short(old)}→{short(new)}" for name, (old, new) in sorted(diff.items())) or "(code only)"


def tried(diff):
    hits = []
    for entry in load(PARAMS, []):
        if entry["status"] not in ("discard", "old-prompt"):
            continue
        for name, (_, new) in diff.items():
            if name in entry["params"] and near(new, entry["params"][name][1]):
                hits.append((name, new, entry["row"], entry["params"][name][1]))
    return hits


def import_old():
    if any(rec["status"] == "old-prompt" for rec in tsv_rows()):
        sys.exit("results.tsv already holds the old-prompt rows")
    shas = {}
    for line in read_text(os.path.join(OLD_PANEL_DIR, "JUDGE_LOG.md")).splitlines():
        match = re.match(r"- round (\d+) \| (\w+) \| ([^|]+) \|", line)
        if match:
            shas[int(match.group(1))] = (match.group(2), match.group(3).strip())
    plist = load(PARAMS, [])
    prev = None
    for number in sorted(shas):
        sha, when = shas[number]
        result = load(os.path.join(OLD_PANEL_DIR, f"round-{number}", "result.json"))
        if number > 20 or not result:
            continue
        per = {anim: 0 for anim in NAMES}
        for rec in result["judges"]:
            for turn in rec["turns"][1:]:
                per[turn["name"]] += sum(1 for fault in turn.get("faults", []) if fault["sev"] == "major")
        diff = param_diff(consts_at(prev or f"{sha}~1"), consts_at(sha))
        subject = out_of(["git", "log", "-1", "--format=%s", sha])
        tsv_add({"round": f"r12-{number}", "cand": "-", "commit": sha, "score": sum(per.values()),
                 "majors_per_animation": " ".join(f"{anim}={count}" for anim, count in per.items()),
                 "posture_failures": "", "status": "old-prompt", "target": "all",
                 "fault": subject[:200], "params": params_text(diff), "time": when})
        plist.append({"row": f"r12-{number}", "status": "old-prompt", "target": "all", "params": diff})
        prev = sha
    if 21 in shas or prev:
        diff = param_diff(consts_at(prev), consts_at(KEPT_BEST))
        plist.append({"row": "r12-21", "status": "old-prompt", "target": "all", "params": diff})
    save(PARAMS, plist)
    print(f"imported {len([rec for rec in tsv_rows() if rec['status'] == 'old-prompt'])} old-prompt rows")


def history(anim):
    rows = tsv_rows()
    new = [row for row in rows if row["status"] in ("keep", "discard")]
    old = [row for row in rows if row["status"] == "old-prompt"]
    for title, rs in (("new-prompt rows (confirmed majors)", new), ("old-prompt rows (claimed majors)", old)):
        best = sorted((row for row in rs if row["score"].isdigit()), key=lambda row: -int(row["score"]))[-20:]
        print(f"== the {len(best)} best {title}, best last")
        for row in best:
            print(f"{row['round']}.{row['cand']} {row['commit']} score {row['score']} {row['status']} "
                  f"target {row['target']} | {row['fault'][:110]} | {row['params'][:400]}")
    if anim:
        print(f"== every row for {anim}")
        for row in rows:
            if row["target"] in (anim, "all"):
                match = re.search(rf"{anim}=(\d+)", row["majors_per_animation"])
                print(f"{row['round']}.{row['cand']} {row['commit']} score {row['score']} {anim}="
                      f"{match.group(1) if match else '?'} {row['status']} posture {row['posture_failures']} | "
                      f"{row['fault'][:110]} | {row['params'][:400]}")
