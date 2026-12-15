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
    if {key: cal.get(key) for key in ("prompt", "filter")} != hashes():
        sys.exit("these prompts have not been calibrated: run capy_panel.sh calibrate first")


def calibrate(rng):
    if not os.path.isdir(REJECTED[1][1]) or not os.listdir(REJECTED[1][1]):
        run([PY, "-I", CUT, REJECTED[1][1]], stdout=subprocess.DEVNULL)
    log_header()
    if any(line.startswith("- round ") for line in read_text(LOG).splitlines()):
        sys.exit("the log already has round lines: calibration lines go before round 1")
    cd = os.path.join(PANEL_DIR, "calibration")
    number = max([int(match.group(1)) for entry in (os.listdir(cd) if os.path.isdir(cd) else [])
             if (match := re.match(r"run-(\d+)$", entry))], default=0) + 1
    sets = []
    for label, folder in REJECTED:
        out = os.path.join(cd, f"run-{number}", label.replace(" ", ""))
        os.makedirs(out, exist_ok=True)
        sets.append((frames_in(folder), out, number))
    ok = True
    for (label, folder), res in zip(REJECTED, judge_sets(sets, rng)):
        good = all(mark == "FAIL" for mark in res["marks"])
        ok &= good
        with open(LOG, "a") as log:
            log.write(log_line(f"calibration {number}, {label} ({os.path.relpath(folder, ROOT)}), "
                             f"{'all judges FAIL' if good else 'NOT all FAIL'}", "-", res))
        print_set(f"calibration {number}, {label}", res)
    if ok:
        save(CALIBRATED, dict(hashes(), run=number, time=now_et()))
    print(f"calibration {number}: {'every judge FAILED both rejected sets' if ok else 'NOT calibrated'}")


def row_of(round_no, cand_no, sha, result, post, status, target, fault, diff):
    return {"round": round_no, "cand": cand_no, "commit": sha,
            "score": result["score"] if result["score"] is not None else "",
            "majors_per_animation": " ".join(f"{anim}={count}" for anim, count in result["per_anim"].items()),
            "posture_failures": post, "status": status, "target": target or "", "fault": fault,
            "params": params_text(diff), "time": result["time"]}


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
    [result] = judge_sets([(frames_in(BASE_FRAMES), out, 1)], rng)
    log_header()
    with open(LOG, "a") as log:
        log.write(log_line("round 1.kept", sha, result))
    print_set("round 1, kept best", result)
    if result["verdict"] == "ERROR":
        sys.exit("the baseline could not be judged; run baseline again")
    tsv_add(row_of(0, "kept", sha, result, post, "keep", result["target"], f"the kept best {KEPT_BEST} as scored by the new pipeline", {}))
    faults_rows("0.kept", result)
    save(STATE, {"start": start, "start_et": result["time"], "round": 1, "cands": {},
                 "kept": {"sha": sha, "score": result["score"], "posture": post, "target": result["target"],
                          "result": os.path.relpath(out, ROOT), "per_anim": result["per_anim"]}})
    print(f"posture failures {post}")
    print_faults(result, result["target"])
    if result["verdict"] == "PASS":
        print("PASS")


def cand(number, fault, change):
    st = load(STATE) or sys.exit("run baseline first")
    round_no = st["round"]
    if str(number) in st["cands"]:
        sys.exit(f"round {round_no} already has candidate {number}")
    if out_of(["git", "rev-parse", "--abbrev-ref", "HEAD"]) != "main":
        sys.exit("candidates are built on main, from the kept best")
    diff = param_diff(consts_at("HEAD"), consts_at(None))
    hits = tried(diff)
    if hits:
        for name, value, row, where in hits:
            print(f"{name} = {short(value)} is within 5% of {short(where)}, tried in row {row}")
        sys.exit("change these parameters by more than 5% from every tried value, or change the code")
    post, lines = 0, []
    branch = f"panel/r{round_no}-c{number}"
    cd = os.path.join(PANEL_DIR, f"round-{round_no}", f"cand-{number}")
    os.makedirs(cd, exist_ok=True)
    run(["git", "checkout", "-q", "-b", branch])
    try:
        run(["git", "add", "--"] + [path for path in SOURCES if os.path.exists(os.path.join(ROOT, path))])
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
    st["cands"][str(number)] = {"sha": sha, "branch": branch, "fault": fault, "change": change,
                           "params": diff, "posture": post, "posture_lines": lines, "crash": err,
                           "dir": os.path.relpath(cd, ROOT)}
    save(STATE, st)
    print(f"round {round_no} candidate {number}: {sha} on {branch}; posture failures {post} "
          f"(kept best {st['kept']['posture']}); params: {params_text(diff)[:600]}")
    if err:
        print(f"CRASH: {err}")
    else:
        print(f"strips in {cd}/strips")


def judge_round(rng):
    need_calibration()
    st = load(STATE) or sys.exit("run baseline first")
    round_no, kept = st["round"], st["kept"]
    ks = sorted(st["cands"], key=int)
    if len(ks) != CANDS:
        sys.exit(f"round {round_no} has {len(ks)} candidates, not {CANDS}")
    live = [number for number in ks if not st["cands"][number]["crash"]]
    sets = [(frames_in(os.path.join(ROOT, st["cands"][number]["dir"], "ans")),
             os.path.join(ROOT, st["cands"][number]["dir"]), 10 * round_no + int(number)) for number in live]
    results = dict(zip(live, judge_sets(sets, rng))) if sets else {}
    log_header()
    best = None
    for number in ks:
        entry, result = st["cands"][number], results.get(number)
        if result:
            with open(LOG, "a") as log:
                log.write(log_line(f"round {round_no}.{number}", entry["sha"], result))
            print_set(f"round {round_no} candidate {number} ({entry['change'][:80]})", result)
            print(f"  posture failures {entry['posture']} (kept best {kept['posture']})")
            if result["verdict"] != "ERROR":
                faults_rows(f"{round_no}.{number}", result)
                ok = result["score"] < kept["score"] and all(result["named"]) and entry["posture"] <= kept["posture"]
                if ok and (best is None or (result["score"], entry["posture"]) <
                           (results[best]["score"], st["cands"][best]["posture"])):
                    best = number
    plist = load(PARAMS, [])
    for number in ks:
        entry, result = st["cands"][number], results.get(number)
        crash = entry["crash"] or not result or result["verdict"] == "ERROR"
        status = "crash" if crash else "keep" if number == best else "discard"
        result = result or {"score": None, "per_anim": {}, "time": now_et()}
        tsv_add(row_of(round_no, number, entry["sha"], result, entry["posture"], status, kept["target"], entry["fault"], entry["params"]))
        plist.append({"row": f"{round_no}.{number}", "status": status, "target": kept["target"],
                      "fault": entry["fault"], "params": entry["params"]})
    save(PARAMS, plist)
    if best:
        entry, result = st["cands"][best], results[best]
        merged = subprocess.run(["git", "merge", "--ff-only", "-q", entry["branch"]], cwd=ROOT, text=True,
                           capture_output=True)
        if merged.returncode:
            sys.exit(f"could not fast-forward main to {entry['branch']}: {merged.stderr.strip()}")
        st["kept"] = {"sha": entry["sha"], "score": result["score"], "posture": entry["posture"],
                      "target": result["target"], "result": entry["dir"], "per_anim": result["per_anim"]}
        print(f"round {round_no}: KEEP candidate {best} ({entry['sha']}), score {result['score']}; main is on it")
    else:
        print(f"round {round_no}: no candidate beat the kept best ({kept['sha']}, score {kept['score']}); "
              "all discarded, main stays on it")
    st["round"], st["cands"] = round_no + 1, {}
    save(STATE, st)
    kd = load(os.path.join(ROOT, st["kept"]["result"], "result.json"))
    print(f"kept best {st['kept']['sha']}: score {st['kept']['score']}, target for round {round_no + 1}: "
          f"{st['kept']['target']}; hours used {(time.time() - st['start']) / 3600:.2f} of {HOURS}")
    if best and results[best]["verdict"] == "PASS":
        with open(LOG, "a") as log:
            log.write(f"PASS | round {round_no}.{best} | {st['kept']['sha']} | {now_et()}\n")
        print("PASS")
    elif kd:
        print_faults(kd, st["kept"]["target"])


def rejudge(rng):
    need_calibration()
    st = load(STATE) or sys.exit("run baseline first")
    kept = st["kept"]
    base = [old for old in tsv_rows() if old["round"] == "0"][0]["commit"]
    rd = os.path.join(PANEL_DIR, "rejudge")
    number = max([int(match.group(1)) for entry in (os.listdir(rd) if os.path.isdir(rd) else [])
             if (match := re.match(r"run-(\d+)$", entry))], default=0) + 1
    what = [("baseline", base, BASE_FRAMES), ("kept", kept["sha"], os.path.join(ROOT, kept["result"], "ans"))]
    sets = []
    for i, (label, _, result) in enumerate(what):
        out = os.path.join(rd, f"run-{number}", label)
        os.makedirs(out, exist_ok=True)
        sets.append((frames_in(result), out, 1000 + 2 * number + i))
    tsv, log = os.path.join(PANEL_DIR, "rejudge.tsv"), os.path.join(rd, "LOG.md")
    cols = ["draw", "set", "commit", "score", "majors_per_animation", "verdict", "judges",
            "named", "raw_majors", "time"]
    for (label, sha, _), result in zip(what, judge_sets(sets, rng)):
        with open(log, "a") as log_file:
            log_file.write(log_line(f"rejudge {number}, {label}", sha, result))
        print_set(f"rejudge {number}, {label} {sha}", result)
        if result["verdict"] == "ERROR":
            continue
        row = {"draw": number + 1, "set": label, "commit": sha, "score": result["score"],
               "majors_per_animation": " ".join(f"{anim}={count}" for anim, count in result["per_anim"].items()),
               "verdict": result["verdict"], "judges": " ".join(result["marks"]),
               "named": sum(1 for x in result["named"] if x), "raw_majors": result["raw_majors"],
               "time": result["time"]}
        new = not os.path.exists(tsv)
        with open(tsv, "a") as log_file:
            if new:
                log_file.write("\t".join(cols) + "\n")
            log_file.write("\t".join(str(row[count]) for count in cols) + "\n")


def status():
    st = load(STATE) or sys.exit("no baseline yet")
    used = (time.time() - st["start"]) / 3600
    print(f"round {st['round']}; kept best {st['kept']['sha']} score {st['kept']['score']} posture "
          f"{st['kept']['posture']} target {st['kept']['target']}; started {st['start_et']}; "
          f"{used:.2f} h used, {HOURS - used:.2f} h left; candidates built: "
          + (", ".join(f"{number} {entry['sha']}" for number, entry in st["cands"].items()) or "none"))


def preview():
    rd = os.path.join(PANEL_DIR, "preview")
    err = capture(os.path.join(rd, "ans"))
    if err:
        sys.exit(err)
    frames = frames_in(os.path.join(rd, "ans"))
    for name, _, cols, _, _ in ANIMS:
        strip(os.path.join(rd, "strips", f"{name}.png"), name, frames[name], None, cols)
    print(f"strips in {rd}/strips")
