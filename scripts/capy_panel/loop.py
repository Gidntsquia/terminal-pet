"""The commands of the loop: calibrate, baseline, candidates, judging."""
import os
import re
import subprocess
import sys
import time

from common import (
    ANIMS, BASE_FRAMES, CALIBRATED, CANDS, CUT, HOURS, KEPT_BEST, LOG, PANEL_DIR, PARAMS, PY,
    REJECTED, ROOT, SOURCES, STATE, hashes, load, now_et, out_of, read_text, run, save,
)
from frames import capture, frames_in, strip
from scoring import judge_sets
from reporting import faults_rows, log_header, log_line, print_faults, print_set, tsv_add, tsv_rows
from params import consts_at, param_diff, params_text, short, tried


def need_calibration():
    cal = load(CALIBRATED, {})
    if {k: cal.get(k) for k in ("prompt", "filter")} != hashes():
        sys.exit("these prompts have not been calibrated: run capy_panel.sh calibrate first")


def calibrate(rng):
    if not os.path.isdir(REJECTED[1][1]) or not os.listdir(REJECTED[1][1]):
        run([PY, "-I", CUT, REJECTED[1][1]], stdout=subprocess.DEVNULL)
    log_header()
    if any(l.startswith("- round ") for l in read_text(LOG).splitlines()):
        sys.exit("the log already has round lines: calibration lines go before round 1")
    cd = os.path.join(PANEL_DIR, "calibration")
    k = max([int(m.group(1)) for d in (os.listdir(cd) if os.path.isdir(cd) else [])
             if (m := re.match(r"run-(\d+)$", d))], default=0) + 1
    sets = []
    for label, d in REJECTED:
        out = os.path.join(cd, f"run-{k}", label.replace(" ", ""))
        os.makedirs(out, exist_ok=True)
        sets.append((frames_in(d), out, k))
    ok = True
    for (label, d), res in zip(REJECTED, judge_sets(sets, rng)):
        good = all(m == "FAIL" for m in res["marks"])
        ok &= good
        with open(LOG, "a") as f:
            f.write(log_line(f"calibration {k}, {label} ({os.path.relpath(d, ROOT)}), "
                             f"{'all judges FAIL' if good else 'NOT all FAIL'}", "-", res))
        print_set(f"calibration {k}, {label}", res)
    if ok:
        save(CALIBRATED, dict(hashes(), run=k, time=now_et()))
    print(f"calibration {k}: {'every judge FAILED both rejected sets' if ok else 'NOT calibrated'}")


def row_of(n, k, sha, d, post, status, target, fault, diff):
    return {"round": n, "cand": k, "commit": sha,
            "score": d["score"] if d["score"] is not None else "",
            "majors_per_animation": " ".join(f"{a}={c}" for a, c in d["per_anim"].items()),
            "posture_failures": post, "status": status, "target": target or "", "fault": fault,
            "params": params_text(diff), "time": d["time"]}


def baseline(rng):
    need_calibration()
    if load(STATE):
        sys.exit("the baseline is already scored (plans/r13/state.json)")
    sha = out_of(["git", "rev-parse", "--short", "HEAD"])
    if out_of(["git", "diff", "--stat", KEPT_BEST, "HEAD", "--", "src/capybara.rs",
               "src/capybara_art.rs", "src/capybara_frames.rs"]):
        sys.exit(f"the capybara sources differ from {KEPT_BEST}: the baseline frames are stale")
    start = time.time()
    out = os.path.join(PANEL_DIR, "round-1", "kept")
    os.makedirs(out, exist_ok=True)
    post = 0
    [d] = judge_sets([(frames_in(BASE_FRAMES), out, 1)], rng)
    log_header()
    with open(LOG, "a") as f:
        f.write(log_line("round 1.kept", sha, d))
    print_set("round 1, kept best", d)
    if d["verdict"] == "ERROR":
        sys.exit("the baseline could not be judged; run baseline again")
    tsv_add(row_of(0, "kept", sha, d, post, "keep", d["target"], f"the kept best {KEPT_BEST} as scored by the new pipeline", {}))
    faults_rows("0.kept", d)
    save(STATE, {"start": start, "start_et": d["time"], "round": 1, "cands": {},
                 "kept": {"sha": sha, "score": d["score"], "posture": post, "target": d["target"],
                          "result": os.path.relpath(out, ROOT), "per_anim": d["per_anim"]}})
    print(f"posture failures {post}")
    print_faults(d, d["target"])
    if d["verdict"] == "PASS":
        print("PASS")


def cand(k, fault, change):
    st = load(STATE) or sys.exit("run baseline first")
    n = st["round"]
    if str(k) in st["cands"]:
        sys.exit(f"round {n} already has candidate {k}")
    if out_of(["git", "rev-parse", "--abbrev-ref", "HEAD"]) != "main":
        sys.exit("candidates are built on main, from the kept best")
    diff = param_diff(consts_at("HEAD"), consts_at(None))
    hits = tried(diff)
    if hits:
        for name, v, row, w in hits:
            print(f"{name} = {short(v)} is within 5% of {short(w)}, tried in row {row}")
        sys.exit("change these parameters by more than 5% from every tried value, or change the code")
    post, lines = 0, []
    branch = f"panel/r{n}-c{k}"
    cd = os.path.join(PANEL_DIR, f"round-{n}", f"cand-{k}")
    os.makedirs(cd, exist_ok=True)
    run(["git", "checkout", "-q", "-b", branch])
    try:
        run(["git", "add", "--"] + [p for p in SOURCES if os.path.exists(os.path.join(ROOT, p))])
        trailer = os.environ.get("CAPY_COMMIT_TRAILER", "").strip()
        run(["git", "commit", "--allow-empty", "-q", "-m",
             f"Capybara {st['kept']['target']}: {change}"]
            + (["-m", trailer] if trailer else []))
        sha = out_of(["git", "rev-parse", "--short", "HEAD"])
        err = capture(os.path.join(cd, "ans"))
        if not err:
            frames = frames_in(os.path.join(cd, "ans"))
            for name, _, cols, _, _ in ANIMS:
                strip(os.path.join(cd, "strips", f"{name}.png"), name, frames[name], None, cols)
    finally:
        run(["git", "checkout", "-q", "main"])
    st["cands"][str(k)] = {"sha": sha, "branch": branch, "fault": fault, "change": change,
                           "params": diff, "posture": post, "posture_lines": lines, "crash": err,
                           "dir": os.path.relpath(cd, ROOT)}
    save(STATE, st)
    print(f"round {n} candidate {k}: {sha} on {branch}; posture failures {post} "
          f"(kept best {st['kept']['posture']}); params: {params_text(diff)[:600]}")
    if err:
        print(f"CRASH: {err}")
    else:
        print(f"strips in {cd}/strips")


def judge_round(rng):
    need_calibration()
    st = load(STATE) or sys.exit("run baseline first")
    n, kept = st["round"], st["kept"]
    ks = sorted(st["cands"], key=int)
    if len(ks) != CANDS:
        sys.exit(f"round {n} has {len(ks)} candidates, not {CANDS} (R2)")
    live = [k for k in ks if not st["cands"][k]["crash"]]
    sets = [(frames_in(os.path.join(ROOT, st["cands"][k]["dir"], "ans")),
             os.path.join(ROOT, st["cands"][k]["dir"]), 10 * n + int(k)) for k in live]
    results = dict(zip(live, judge_sets(sets, rng))) if sets else {}
    log_header()
    best = None
    for k in ks:
        c, d = st["cands"][k], results.get(k)
        if d:
            with open(LOG, "a") as f:
                f.write(log_line(f"round {n}.{k}", c["sha"], d))
            print_set(f"round {n} candidate {k} ({c['change'][:80]})", d)
            print(f"  posture failures {c['posture']} (kept best {kept['posture']})")
            if d["verdict"] != "ERROR":
                faults_rows(f"{n}.{k}", d)
                ok = d["score"] < kept["score"] and all(d["named"]) and c["posture"] <= kept["posture"]
                if ok and (best is None or (d["score"], c["posture"]) <
                           (results[best]["score"], st["cands"][best]["posture"])):
                    best = k
    plist = load(PARAMS, [])
    for k in ks:
        c, d = st["cands"][k], results.get(k)
        crash = c["crash"] or not d or d["verdict"] == "ERROR"
        status = "crash" if crash else "keep" if k == best else "discard"
        d = d or {"score": None, "per_anim": {}, "time": now_et()}
        tsv_add(row_of(n, k, c["sha"], d, c["posture"], status, kept["target"], c["fault"], c["params"]))
        plist.append({"row": f"{n}.{k}", "status": status, "target": kept["target"],
                      "fault": c["fault"], "params": c["params"]})
    save(PARAMS, plist)
    if best:
        c, d = st["cands"][best], results[best]
        r = subprocess.run(["git", "merge", "--ff-only", "-q", c["branch"]], cwd=ROOT, text=True,
                           capture_output=True)
        if r.returncode:
            sys.exit(f"could not fast-forward main to {c['branch']}: {r.stderr.strip()}")
        st["kept"] = {"sha": c["sha"], "score": d["score"], "posture": c["posture"],
                      "target": d["target"], "result": c["dir"], "per_anim": d["per_anim"]}
        print(f"round {n}: KEEP candidate {best} ({c['sha']}), score {d['score']}; main is on it")
    else:
        print(f"round {n}: no candidate beat the kept best ({kept['sha']}, score {kept['score']}); "
              "all discarded, main stays on it")
    st["round"], st["cands"] = n + 1, {}
    save(STATE, st)
    kd = load(os.path.join(ROOT, st["kept"]["result"], "result.json"))
    print(f"kept best {st['kept']['sha']}: score {st['kept']['score']}, target for round {n + 1}: "
          f"{st['kept']['target']}; hours used {(time.time() - st['start']) / 3600:.2f} of {HOURS}")
    if best and results[best]["verdict"] == "PASS":
        with open(LOG, "a") as f:
            f.write(f"PASS | round {n}.{best} | {st['kept']['sha']} | {now_et()}\n")
        print("PASS")
    elif kd:
        print_faults(kd, st["kept"]["target"])


def rejudge(rng):
    need_calibration()
    st = load(STATE) or sys.exit("run baseline first")
    kept = st["kept"]
    base = [r for r in tsv_rows() if r["round"] == "0"][0]["commit"]
    rd = os.path.join(PANEL_DIR, "rejudge")
    k = max([int(m.group(1)) for d in (os.listdir(rd) if os.path.isdir(rd) else [])
             if (m := re.match(r"run-(\d+)$", d))], default=0) + 1
    what = [("baseline", base, BASE_FRAMES), ("kept", kept["sha"], os.path.join(ROOT, kept["result"], "ans"))]
    sets = []
    for i, (label, _, d) in enumerate(what):
        out = os.path.join(rd, f"run-{k}", label)
        os.makedirs(out, exist_ok=True)
        sets.append((frames_in(d), out, 1000 + 2 * k + i))
    tsv, log = os.path.join(PANEL_DIR, "rejudge.tsv"), os.path.join(rd, "LOG.md")
    cols = ["draw", "set", "commit", "score", "majors_per_animation", "verdict", "judges",
            "named", "raw_majors", "time"]
    for (label, sha, _), d in zip(what, judge_sets(sets, rng)):
        with open(log, "a") as f:
            f.write(log_line(f"rejudge {k}, {label}", sha, d))
        print_set(f"rejudge {k}, {label} {sha}", d)
        if d["verdict"] == "ERROR":
            continue
        row = {"draw": k + 1, "set": label, "commit": sha, "score": d["score"],
               "majors_per_animation": " ".join(f"{a}={c}" for a, c in d["per_anim"].items()),
               "verdict": d["verdict"], "judges": " ".join(d["marks"]),
               "named": sum(1 for x in d["named"] if x), "raw_majors": d["raw_majors"],
               "time": d["time"]}
        new = not os.path.exists(tsv)
        with open(tsv, "a") as f:
            if new:
                f.write("\t".join(cols) + "\n")
            f.write("\t".join(str(row[c]) for c in cols) + "\n")


def status():
    st = load(STATE) or sys.exit("no baseline yet")
    used = (time.time() - st["start"]) / 3600
    print(f"round {st['round']}; kept best {st['kept']['sha']} score {st['kept']['score']} posture "
          f"{st['kept']['posture']} target {st['kept']['target']}; started {st['start_et']}; "
          f"{used:.2f} h used, {HOURS - used:.2f} h left; candidates built: "
          + (", ".join(f"{k} {c['sha']}" for k, c in st["cands"].items()) or "none"))


def preview():
    rd = os.path.join(PANEL_DIR, "preview")
    err = capture(os.path.join(rd, "ans"))
    if err:
        sys.exit(err)
    frames = frames_in(os.path.join(rd, "ans"))
    for name, _, cols, _, _ in ANIMS:
        strip(os.path.join(rd, "strips", f"{name}.png"), name, frames[name], None, cols)
    print(f"strips in {rd}/strips")
