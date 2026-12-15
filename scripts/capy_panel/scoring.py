"""Scoring a judged set from its confirmed faults."""
import os
from concurrent.futures import ThreadPoolExecutor

from common import ANSWER, AT_ONCE, FILTER, JUDGES, NAMES, PROMPT, hashes, now_et, save, sections
from frames import photo_sheets, pictures
from replies import judge, second_pass


def confirmed(rec, name=None):
    return [(t["name"], f) for t in rec["turns"] if "faults" in t and name in (None, t["name"])
            for f in t["faults"] if f["sev"] == "major" and f.get("confirmed")]


def named(rec):
    return bool(rec["turns"]) and rec["turns"][0].get("animal") == ANSWER


def mark(rec):
    if rec["error"] or not rec["turns"]:
        return "ERROR"
    return "PASS" if named(rec) and not confirmed(rec) else "FAIL"


def per_anim(recs):
    return {n: sum(len(confirmed(r, n)) for r in recs) for n in NAMES}


def ranking(rec):
    return next((t["rank"] for t in rec["turns"] if t["name"] == "rank"), [])


def target_of(recs):
    per = per_anim(recs)
    live = [n for n in NAMES if per[n] > 0]
    if not live:
        return None
    votes = {n: 0 for n in live}
    for r in recs:
        worst = next((n for n in ranking(r) if n in votes), None)
        if worst:
            votes[worst] += 1
    mean = {n: sum(ranking(r).index(n) for r in recs if n in ranking(r)) for n in live}
    return max(live, key=lambda n: (votes[n], per[n], -mean[n]))


def agreement(recs):
    g = {}
    for r in recs:
        for name, f in confirmed(r):
            e = g.setdefault((name, f["part"]), {"judges": set(), "texts": []})
            e["judges"].add(r["judge"])
            e["texts"].append(f"J{r['judge']}: photos {f['photo']} / drawing {f['drawing']}")
    rows = [(a, p, sorted(e["judges"]), e["texts"]) for (a, p), e in g.items()]
    return sorted(rows, key=lambda x: (-len(x[2]), NAMES.index(x[0])))


def judge_sets(sets, rng):
    texts, ftexts = sections(PROMPT), sections(FILTER)
    photos = photo_sheets()
    tasks = []
    for si, (frames, out, seed) in enumerate(sets):
        for j in range(1, JUDGES + 1):
            jd = os.path.join(out, f"judge-{j}")
            tasks.append((si, j, pictures(frames, jd, 3 * seed + j, rng), jd, frames))
    with ThreadPoolExecutor(max_workers=AT_ONCE) as pool:
        recs = list(pool.map(lambda t: judge(t[1], t[2], photos, texts, t[3], t[4], rng), tasks))
        by_set = [[r for t, r in zip(tasks, recs) if t[0] == si] for si in range(len(sets))]

        def filt(si):
            if any(r["error"] or not r["turns"] for r in by_set[si]):
                return {"launches": 0, "cost": 0.0, "turns": [], "error": "a judge failed"}
            return second_pass(by_set[si], sets[si][0], photos, ftexts, sets[si][1], rng)
        filters = list(pool.map(filt, range(len(sets))))
    res = []
    for (frames, out, seed), rs, fl in zip(sets, by_set, filters):
        marks = [mark(r) for r in rs]
        if "ERROR" in marks or fl["error"]:
            overall, score, per, tgt = "ERROR", None, {}, None
        else:
            per = per_anim(rs)
            score = sum(per.values())
            overall = "PASS" if all(m == "PASS" for m in marks) else "FAIL"
            tgt = target_of(rs)
        d = {"verdict": overall, "marks": marks, "score": score, "per_anim": per, "target": tgt,
             "named": [named(r) for r in rs], "hashes": hashes(), "judges": rs, "filter": fl,
             "raw_majors": sum(1 for r in rs for t in r["turns"] for f in t.get("faults", [])
                               if f["sev"] == "major"),
             "cost": sum(r["cost"] for r in rs) + fl["cost"],
             "launches": sum(r["launches"] for r in rs) + fl["launches"], "time": now_et()}
        save(os.path.join(out, "result.json"), d)
        res.append(d)
    return res
