"""Scoring a judged set from its confirmed faults."""
import os
from concurrent.futures import ThreadPoolExecutor

from common import ANSWER, AT_ONCE, FILTER, JUDGES, NAMES, PROMPT, hashes, now_et, save, sections
from frames import photo_sheets, pictures
from replies import judge, second_pass


def confirmed(rec, name=None):
    return [(turn["name"], fault) for turn in rec["turns"] if "faults" in turn and name in (None, turn["name"])
            for fault in turn["faults"] if fault["sev"] == "major" and fault.get("confirmed")]


def named(rec):
    return bool(rec["turns"]) and rec["turns"][0].get("animal") == ANSWER


def mark(rec):
    if rec["error"] or not rec["turns"]:
        return "ERROR"
    return "PASS" if named(rec) and not confirmed(rec) else "FAIL"


def per_anim(recs):
    return {name: sum(len(confirmed(rec, name)) for rec in recs) for name in NAMES}


def ranking(rec):
    return next((turn["rank"] for turn in rec["turns"] if turn["name"] == "rank"), [])


def target_of(recs):
    per = per_anim(recs)
    live = [name for name in NAMES if per[name] > 0]
    if not live:
        return None
    votes = {name: 0 for name in live}
    for rec in recs:
        worst = next((name for name in ranking(rec) if name in votes), None)
        if worst:
            votes[worst] += 1
    mean = {name: sum(ranking(rec).index(name) for rec in recs if name in ranking(rec)) for name in live}
    return max(live, key=lambda name: (votes[name], per[name], -mean[name]))


def agreement(recs):
    groups = {}
    for rec in recs:
        for name, fault in confirmed(rec):
            entry = groups.setdefault((name, fault["part"]), {"judges": set(), "texts": []})
            entry["judges"].add(rec["judge"])
            entry["texts"].append(f"J{rec['judge']}: photos {fault['photo']} / drawing {fault['drawing']}")
    rows = [(anim, part, sorted(entry["judges"]), entry["texts"]) for (anim, part), entry in groups.items()]
    return sorted(rows, key=lambda x: (-len(x[2]), NAMES.index(x[0])))


def judge_sets(sets, rng):
    texts, ftexts = sections(PROMPT), sections(FILTER)
    photos = photo_sheets()
    tasks = []
    for si, (frames, out, seed) in enumerate(sets):
        for judge_no in range(1, JUDGES + 1):
            jd = os.path.join(out, f"judge-{judge_no}")
            tasks.append((si, judge_no, pictures(frames, jd, 3 * seed + judge_no, rng), jd, frames))
    with ThreadPoolExecutor(max_workers=AT_ONCE) as pool:
        recs = list(pool.map(lambda task: judge(task[1], task[2], photos, texts, task[3], task[4], rng), tasks))
        by_set = [[rec for turn, rec in zip(tasks, recs) if turn[0] == si] for si in range(len(sets))]

        def filt(si):
            if any(rec["error"] or not rec["turns"] for rec in by_set[si]):
                return {"launches": 0, "cost": 0.0, "turns": [], "error": "a judge failed"}
            return second_pass(by_set[si], sets[si][0], photos, ftexts, sets[si][1], rng)
        filters = list(pool.map(filt, range(len(sets))))
    res = []
    for (frames, out, seed), rs, fl in zip(sets, by_set, filters):
        marks = [mark(rec) for rec in rs]
        if "ERROR" in marks or fl["error"]:
            overall, score, per, tgt = "ERROR", None, {}, None
        else:
            per = per_anim(rs)
            score = sum(per.values())
            overall = "PASS" if all(verdict == "PASS" for verdict in marks) else "FAIL"
            tgt = target_of(rs)
        result = {"verdict": overall, "marks": marks, "score": score, "per_anim": per, "target": tgt,
             "named": [named(rec) for rec in rs], "hashes": hashes(), "judges": rs, "filter": fl,
             "raw_majors": sum(1 for rec in rs for turn in rec["turns"] for fault in turn.get("faults", [])
                               if fault["sev"] == "major"),
             "cost": sum(rec["cost"] for rec in rs) + fl["cost"],
             "launches": sum(rec["launches"] for rec in rs) + fl["launches"], "time": now_et()}
        save(os.path.join(out, "result.json"), result)
        res.append(result)
    return res
