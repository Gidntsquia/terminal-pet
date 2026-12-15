"""The judge log, the results table and what a run prints."""
import os

from common import COLS, FAULTS, LOG, PANEL_DIR, TSV, read_text
from scoring import agreement, ranking


def summary(rec, mark):
    if mark == "ERROR":
        return f"J{rec['judge']} ERROR ({rec['error']})"
    per = []
    for turn in rec["turns"]:
        if "faults" not in turn:
            continue
        maj = [fault for fault in turn["faults"] if fault["sev"] == "major"]
        ok = [fault["part"] for fault in maj if fault.get("confirmed")]
        per.append(f"{turn['name']} {len(ok)}/{len(maj)}" + (f" ({','.join(ok)})" if ok else ""))
    rk = ranking(rec)
    return (f"J{rec['judge']} {mark}: blind {rec['turns'][0]['animal']}; confirmed/major "
            + ", ".join(per) + f"; worst {rk[0] if rk else '?'}")


def log_line(label, sha, result):
    hashed = result["hashes"]
    err = "" if result["verdict"] != "ERROR" else f" | {result['filter']['error'] or ''}"
    return (f"- {label} | {sha} | {result['time']} | prompt {hashed['prompt']} filter {hashed['filter']} | "
            f"{result['verdict']} | score {result['score']} | target {result['target']} | "
            + " || ".join(summary(rec, mark) for rec, mark in zip(result["judges"], result["marks"])) + err + "\n")


def log_header():
    os.makedirs(PANEL_DIR, exist_ok=True)
    if not os.path.exists(LOG):
        with open(LOG, "w") as file:
            file.write("# Capybara round 13: judge log\n\n"
                    "Calibration lines first (`scripts/capy_panel.sh calibrate`): the whole "
                    "pipeline (three fresh judges, then the second pass) on each set the owner "
                    "rejected (`plans/r11/round-3/ans`, `plans/r12/calib-r9`). Then one line per "
                    "judged set: round.candidate, commit, time, the two prompts' hashes, verdict, "
                    "score (confirmed majors), the target its ranking gives, and per judge its "
                    "blind answer, confirmed/claimed majors per animation and the animation it "
                    "ranked worst.\n\n")


def print_set(label, result):
    print(f"{label}: {result['verdict']} ({', '.join(result['marks'])}); score {result['score']} of "
          f"{result['raw_majors']} claimed majors; target {result['target']}; "
          f"{result['launches']} launches, ${result['cost']:.2f}")
    if result["verdict"] == "ERROR":
        for rec in result["judges"]:
            if rec["error"]:
                print(f"  judge {rec['judge']}: {rec['error']}")
        if result["filter"]["error"]:
            print(f"  second pass: {result['filter']['error']}")
        return
    print("  per animation: " + ", ".join(f"{name} {count}" for name, count in result["per_anim"].items()))
    for rec in result["judges"]:
        print(f"  J{rec['judge']} blind {rec['turns'][0]['animal']}; ranking worst first: "
              + ", ".join(ranking(rec)))


def print_faults(result, only=None):
    for rec in result["judges"]:
        for turn in rec["turns"]:
            if "overall" in turn and only in (None, turn["name"]):
                print(f"  overall {turn['name']:8} J{rec['judge']}: {turn['overall'][:260]}")
    for anim, part, js, texts in agreement(result["judges"]):
        if only in (None, anim):
            print(f"  {anim:8} {part:5} {len(js)} judge(s)")
            for turn in texts:
                print(f"      {turn[:330]}")


def faults_rows(label, result):
    new = not os.path.exists(FAULTS)
    with open(FAULTS, "a") as file:
        if new:
            file.write("set\tanimation\tpart\tjudges\twork\ttext\n")
        for anim, part, js, texts in agreement(result["judges"]):
            work = "first" if len(js) >= 2 else "when it recurs"
            text = " // ".join(texts).replace("\t", " ").replace("\n", " ")
            file.write(f"{label}\t{anim}\t{part}\t{len(js)}\t{work}\t{text}\n")


def tsv_rows():
    if not os.path.exists(TSV):
        return []
    lines = read_text(TSV).splitlines()
    return [dict(zip(COLS, line.split("\t"))) for line in lines[1:] if line.strip()]


def tsv_add(row):
    os.makedirs(PANEL_DIR, exist_ok=True)
    new = not os.path.exists(TSV)
    with open(TSV, "a") as file:
        if new:
            file.write("\t".join(COLS) + "\n")
        file.write("\t".join(str(row.get(col, "")).replace("\t", " ").replace("\n", " ") for col in COLS) + "\n")
