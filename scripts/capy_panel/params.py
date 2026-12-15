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
        for m in re.finditer(r"^\s*(?:pub(?:\(\w+\))? )?const ([A-Z][A-Z0-9_]*): [^=]+ = ([^;]+);", text, re.M):
            v = re.sub(r"\s+", " ", m.group(2).strip())
            nums = re.findall(r"-?\d+\.?\d*(?:e-?\d+)?", re.sub(r"(?<=\d)_?(f32|f64|i32|u8|u16|usize)\b", "", v))
            if re.fullmatch(r"[\s\d.,()\[\]\-ef_usiz36248]+", v) and nums:
                out[m.group(1)] = [float(x) for x in nums] if len(nums) > 1 else float(nums[0])
            else:
                out[m.group(1)] = v
    return out


def consts_at(ref):
    out = {}
    for p in PARAM_FILES:
        if ref is None:
            full = os.path.join(ROOT, p)
            text = read_text(full) if os.path.exists(full) else ""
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
    hits = []
    for e in load(PARAMS, []):
        if e["status"] not in ("discard", "old-prompt"):
            continue
        for k, (_, new) in diff.items():
            if k in e["params"] and near(new, e["params"][k][1]):
                hits.append((k, new, e["row"], e["params"][k][1]))
    return hits


def import_old():
    if any(r["status"] == "old-prompt" for r in tsv_rows()):
        sys.exit("results.tsv already holds the old-prompt rows")
    shas = {}
    for l in read_text(os.path.join(OLD_PANEL_DIR, "JUDGE_LOG.md")).splitlines():
        m = re.match(r"- round (\d+) \| (\w+) \| ([^|]+) \|", l)
        if m:
            shas[int(m.group(1))] = (m.group(2), m.group(3).strip())
    plist = load(PARAMS, [])
    prev = None
    for n in sorted(shas):
        sha, when = shas[n]
        d = load(os.path.join(OLD_PANEL_DIR, f"round-{n}", "result.json"))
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
    if 21 in shas or prev:
        diff = param_diff(consts_at(prev), consts_at(KEPT_BEST))
        plist.append({"row": "r12-21", "status": "old-prompt", "target": "all", "params": diff})
    save(PARAMS, plist)
    print(f"imported {len([r for r in tsv_rows() if r['status'] == 'old-prompt'])} old-prompt rows")


def history(anim):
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
