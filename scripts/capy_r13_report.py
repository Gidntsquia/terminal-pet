#!/usr/bin/env python3
"""Round-13 report tables: writes plans/r13/REPORT.md from plans/r13/results.tsv,
faults.tsv, state.json and `capy_parts.py measure` (R16: score by round, majors per
animation by round, the target and three changes of each round with status, judge
agreement per fault, the posture failures still open). Starts no judge.

    plans/r8/venv/bin/python -I scripts/capy_r13_report.py ["<note for the top>"]
"""
import csv
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
R13 = os.path.join(ROOT, "plans", "r13")
ANIMS = ["walk", "roll", "seated", "graze", "stretch", "liedown", "getup", "situp", "nap", "wade"]


def rows(name):
    with open(os.path.join(R13, name), newline="") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def cell(s):
    return str(s).replace("|", "/").replace("\n", " ")


def table(head, body):
    out = ["| " + " | ".join(head) + " |", "|" + "|".join(" --- " for _ in head) + "|"]
    out += ["| " + " | ".join(cell(c) for c in r) + " |" for r in body]
    return "\n".join(out) + "\n"


def passed(kept):
    """The opening's last sentence: whether the kept best's own judging was a PASS."""
    try:
        d = json.load(open(os.path.join(ROOT, kept["result"], "result.json")))
    except (OSError, KeyError, ValueError):
        d = {}
    if d.get("verdict") == "PASS":
        return (f"The kept best passed at {d.get('time', '?')}: all three judges named the "
                "animal blind and the second pass confirmed no major "
                f"({d.get('raw_majors', '?')} claimed); it was judged once.")
    return "No judged set passed: every judge marked every set FAIL."


def main():
    note = sys.argv[1] if len(sys.argv) > 1 else ""
    res = [r for r in rows("results.tsv") if r["status"] != "old-prompt"]
    state = json.load(open(os.path.join(R13, "state.json")))
    rounds = sorted({int(r["round"]) for r in res})
    out = ["# Capybara round 13: report\n"]
    if note:
        out.append(note + "\n")
    kept = state["kept"]
    out.append(f"Kept best: `{kept['sha']}`, score {kept['score']} confirmed majors, "
               f"{kept['posture']} posture failures; the clock started {state['start_et']}. "
               "Score = majors the second pass confirmed, summed over three judges and ten "
               "animations. " + passed(kept) + "\n")

    out.append("## 1. Score by round\n")
    body, best = [], None
    for n in rounds:
        rs = [r for r in res if int(r["round"]) == n]
        if n == 0:
            best = int(rs[0]["score"])
            body.append(["0 (baseline)", "-", "-", "-", f"baseline {rs[0]['commit']}", best])
            continue
        sc = {r["cand"]: r for r in rs}
        keep = [r for r in rs if r["status"] in ("keep", "kept")]
        if keep:
            best = int(keep[0]["score"])
        body.append([n] + [sc[k]["score"] if k in sc else "-" for k in "123"]
                    + [f"candidate {keep[0]['cand']} ({keep[0]['commit']})" if keep
                       else "none (all discarded)", best])
    out.append(table(["round", "c1", "c2", "c3", "kept", "kept score after"], body))

    out.append("## 2. Confirmed majors per animation by round\n")
    body = []
    for r in res:
        per = dict(p.split("=") for p in r["majors_per_animation"].split())
        body.append([f"{r['round']}.{r['cand'] if r['cand'] != '-' else 'kept'}", r["status"]]
                    + [per.get(a, "") for a in ANIMS] + [r["score"]])
    out.append(table(["set", "status"] + ANIMS + ["total"], body))

    out.append("## 3. Target and the three changes of each round\n")
    body = []
    for r in res:
        if int(r["round"]) == 0:
            continue
        body.append([r["round"], r["target"], r["cand"], r["commit"], r["fault"], r["params"],
                     r["score"], r["status"]])
    out.append(table(["round", "target", "cand", "commit", "fault worked on", "parameters changed",
                      "score", "status"], body))

    out.append("## 4. Judge agreement per fault\n")
    out.append("Confirmed majors grouped by animation and part; `judges` is how many of the "
               "three named it on that set.\n")
    fr = rows("faults.tsv")
    by = {}
    for f in fr:
        by.setdefault(int(f["judges"]), []).append(f)
    tot = len(fr) or 1
    out.append(table(["judges naming the fault", "faults", "share"],
                     [[k, len(by.get(k, [])), f"{100 * len(by.get(k, [])) / tot:.0f}%"]
                      for k in (3, 2, 1)]))
    out.append(table(["set", "animation", "part", "judges", "what they said"],
                     [[f["set"], f["animation"], f["part"], f["judges"], f["text"][:260]]
                      for f in fr if int(f["judges"]) >= 2]))
    out.append(f"The {len(by.get(1, []))} faults one judge named are in `plans/r13/faults.tsv`.\n")

    out.append("## 5. Posture failures still open\n")
    m = subprocess.run([sys.executable, "-I", os.path.join(ROOT, "scripts", "capy_parts.py"),
                        "measure"], capture_output=True, text=True, cwd=ROOT)
    lines = [l.strip() for l in (m.stdout + m.stderr).splitlines() if "posture" in l]
    fails = [l for l in lines if l.startswith("posture FAIL")]
    out.append(f"`capy_parts.py measure` on the kept best: {len(fails)} failing posture lines "
               f"of {len(lines)}.\n")
    out.append(table(["posture line"], [[l] for l in (fails or lines)]))
    with open(os.path.join(R13, "REPORT.md"), "w") as f:
        f.write("\n".join(out))
    print("wrote plans/r13/REPORT.md:", len(res), "sets,", len(fr), "faults,", len(fails),
          "posture failures")


if __name__ == "__main__":
    main()
