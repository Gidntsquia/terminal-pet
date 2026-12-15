"""The judge log, the results table and what a run prints."""
import os

from common import COLS, FAULTS, LOG, PANEL_DIR, TSV, read_text
from scoring import agreement, ranking


def summary(rec, m):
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
    os.makedirs(PANEL_DIR, exist_ok=True)
    if not os.path.exists(LOG):
        with open(LOG, "w") as f:
            f.write("# Capybara round 13: judge log\n\n"
                    "Calibration lines first (`scripts/capy_panel.sh calibrate`): the whole "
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
    new = not os.path.exists(FAULTS)
    with open(FAULTS, "a") as f:
        if new:
            f.write("set\tanimation\tpart\tjudges\twork\ttext\n")
        for a, p, js, texts in agreement(d["judges"]):
            work = "first" if len(js) >= 2 else "when it recurs"
            text = " // ".join(texts).replace("\t", " ").replace("\n", " ")
            f.write(f"{label}\t{a}\t{p}\t{len(js)}\t{work}\t{text}\n")


def tsv_rows():
    if not os.path.exists(TSV):
        return []
    lines = read_text(TSV).splitlines()
    return [dict(zip(COLS, l.split("\t"))) for l in lines[1:] if l.strip()]


def tsv_add(row):
    os.makedirs(PANEL_DIR, exist_ok=True)
    new = not os.path.exists(TSV)
    with open(TSV, "a") as f:
        if new:
            f.write("\t".join(COLS) + "\n")
        f.write("\t".join(str(row.get(c, "")).replace("\t", " ").replace("\n", " ") for c in COLS) + "\n")
