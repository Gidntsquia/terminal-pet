#!/usr/bin/env python3
"""Write the panel's report tables from its results, faults and state files; starts no judge."""
import argparse
import csv
import json
import os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PANEL_DIR = os.path.join(ROOT, "plans", "r13")
ANIMS = ["walk", "roll", "seated", "graze", "stretch", "liedown", "getup", "situp", "nap", "wade"]


def read_json(path):
    with open(path) as file:
        return json.load(file)


def rows(name):
    with open(os.path.join(PANEL_DIR, name), newline="") as file:
        return list(csv.DictReader(file, delimiter="\t"))


def cell(value):
    return str(value).replace("|", "/").replace("\n", " ")


def table(head, body):
    out = ["| " + " | ".join(head) + " |", "|" + "|".join(" --- " for _ in head) + "|"]
    out += ["| " + " | ".join(cell(value) for value in row) + " |" for row in body]
    return "\n".join(out) + "\n"


def passed(kept):
    try:
        result = read_json(os.path.join(ROOT, kept["result"], "result.json"))
    except (OSError, KeyError, ValueError):
        result = {}
    if result.get("verdict") == "PASS":
        return (f"The kept best passed at {result.get('time', '?')}: all three judges named the "
                "animal blind and the second pass confirmed no major "
                f"({result.get('raw_majors', '?')} claimed); it was judged once.")
    return "No judged set passed: every judge marked every set FAIL."


def score_by_round(results):
    body, best = [], None
    for number in sorted({int(row["round"]) for row in results}):
        in_round = [row for row in results if int(row["round"]) == number]
        if number == 0:
            best = int(in_round[0]["score"])
            body.append(["0 (baseline)", "-", "-", "-", f"baseline {in_round[0]['commit']}", best])
            continue
        by_cand = {row["cand"]: row for row in in_round}
        keep = [row for row in in_round if row["status"] in ("keep", "kept")]
        if keep:
            best = int(keep[0]["score"])
        kept = f"candidate {keep[0]['cand']} ({keep[0]['commit']})" if keep else "none (all discarded)"
        body.append([number] + [by_cand[k]["score"] if k in by_cand else "-" for k in "123"]
                    + [kept, best])
    return table(["round", "c1", "c2", "c3", "kept", "kept score after"], body)


def majors_by_animation(results):
    body = []
    for row in results:
        per_anim = dict(pair.split("=") for pair in row["majors_per_animation"].split())
        name = f"{row['round']}.{row['cand'] if row['cand'] != '-' else 'kept'}"
        body.append([name, row["status"]] + [per_anim.get(anim, "") for anim in ANIMS]
                    + [row["score"]])
    return table(["set", "status"] + ANIMS + ["total"], body)


def changes_by_round(results):
    body = [[row["round"], row["target"], row["cand"], row["commit"], row["fault"], row["params"],
             row["score"], row["status"]]
            for row in results if int(row["round"]) != 0]
    return table(["round", "target", "cand", "commit", "fault worked on", "parameters changed",
                  "score", "status"], body)


def judge_agreement(faults):
    by_judges = {}
    for fault in faults:
        by_judges.setdefault(int(fault["judges"]), []).append(fault)
    total = len(faults) or 1
    counts = table(
        ["judges naming the fault", "faults", "share"],
        [[k, len(by_judges.get(k, [])), f"{100 * len(by_judges.get(k, [])) / total:.0f}%"]
         for k in (3, 2, 1)])
    shared = table(
        ["set", "animation", "part", "judges", "what they said"],
        [[fault["set"], fault["animation"], fault["part"], fault["judges"], fault["text"][:260]]
         for fault in faults if int(fault["judges"]) >= 2])
    alone = f"The {len(by_judges.get(1, []))} faults one judge named are in `plans/r13/faults.tsv`.\n"
    return [counts, shared, alone]


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, epilog="The report goes to plans/r13/REPORT.md.")
    parser.add_argument("note", nargs="?", default="", help="a paragraph for the top")
    note = parser.parse_args().note
    results = [row for row in rows("results.tsv") if row["status"] != "old-prompt"]
    faults = rows("faults.tsv")
    state = read_json(os.path.join(PANEL_DIR, "state.json"))
    kept = state["kept"]
    out = ["# Capybara round 13: report\n"]
    if note:
        out.append(note + "\n")
    out.append(f"Kept best: `{kept['sha']}`, score {kept['score']} confirmed majors, "
               f"{kept['posture']} posture failures; the clock started {state['start_et']}. "
               "Score = majors the second pass confirmed, summed over three judges and ten "
               "animations. " + passed(kept) + "\n")
    out += ["## 1. Score by round\n", score_by_round(results),
            "## 2. Confirmed majors per animation by round\n", majors_by_animation(results),
            "## 3. Target and the three changes of each round\n", changes_by_round(results),
            "## 4. Judge agreement per fault\n",
            "Confirmed majors grouped by animation and part; `judges` is how many of the "
            "three named it on that set.\n", *judge_agreement(faults)]
    with open(os.path.join(PANEL_DIR, "REPORT.md"), "w") as report:
        report.write("\n".join(out))
    print("wrote plans/r13/REPORT.md:", len(results), "sets,", len(faults), "faults")


if __name__ == "__main__":
    main()
