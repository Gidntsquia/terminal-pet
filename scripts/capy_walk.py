#!/usr/bin/env python3
"""Draw the standing capybara and its 8 walk frames (round 7, after Muybridge Plate 746).

    python3 -I scripts/capy_walk.py            # prints the Rust `Tpl` entries
    python3 -I scripts/capy_walk.py --ppm DIR  # also writes one preview image per frame

Reference: Eadweard Muybridge, Animal Locomotion Plate 746 "Capybara Walking" (1887,
public domain), https://commons.wikimedia.org/wiki/File:Animal_Locomotion_Pl.746_-_Capybara_Walking.webm
The torso, head and leg roots were measured on the plate's frames (frame 1 and 8
for the body): a body about twice as long as it is deep (nose to rump vs back to belly),
a long back that runs nearly level from the crown to a high round rump, and legs whose
visible part below the belly is about a third of the animal's height.

Pixels are the seated template's (`SEATED` in src/capybara_art.rs): snout side at column
0, the ground on row 92 (outlines are squashed toward it by VSQ). The head is drawn from the plate too (a level crown, a deep blunt
muzzle); HEAD_A/HEAD_K/HEAD_AT map the seated head's eye, ear, nostril and mouth points
onto it (fitted by least squares), so the features the renderer puts there land on it.
The whole body is shaded by
the light model of `trace_capy.py` (lit like the seated photo); the far legs are a band
darker so they read as behind.

The walk is a lateral-sequence walk like the plate's (near hind, near fore, far hind, far
fore, a quarter cycle apart), each foot on the ground 60% of the cycle; the body rises one
sextant row on frames 3 and 7 (index 2 and 6).
"""
import importlib.util
import math
import os
import sys

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("trace_capy", os.path.join(here, "trace_capy.py"))
tc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tc)

GROUND = 92
# the outlines below are squashed toward the ground by VSQ (measured on the sheet: the
# plate's nose-to-rump length is about 1.5x its height, ears to feet)
VSQ = 0.9
HEAD_K = (0.86, 0.84 * VSQ)
HEAD_A = 0.06
HEAD_AT = (33.4, 92 - (92 - 33.0) * VSQ)

# the head, drawn after the plate: a level crown, a deep blunt muzzle with the nostril at
# the top of its front, the jaw running back to the throat (snout at column 0)
HEAD = [
    (36, 23), (26, 21.5), (16, 22.5), (8, 25), (3, 28.5), (0.5, 33), (0, 37.5), (1, 41.5),
    (4, 44.5), (9, 47), (15, 50), (22, 53), (30, 55), (38, 52),
]
# the ear: a rounded cup standing on the crown behind the eye
EAR = [(24.5, 23), (24.5, 18.5), (26.5, 16), (29.5, 16), (32, 18.5), (32, 23)]
# torso outline, clockwise from the back of the skull (template pixels)
TORSO = [
    (36, 23), (48, 20), (60, 17), (72, 15), (82, 15.5), (90, 18.5), (96, 24), (99.5, 33),
    (100.5, 44), (98, 52), (92, 58), (83, 62), (70, 63.5), (55, 63.5), (42, 63), (31, 61),
    (22, 57), (14, 51), (8, 45), (10, 38), (18, 30), (26, 25),
]

# legs: root (in the body), neutral toe on the ground, segment lengths, radii
FORE = {"root": (36, 57), "toe": 30.0, "len": (15.0, 15.5), "foot": 5.0,
        "r": (7.0, 5.0, 3.8, 3.0), "amp": 8.0, "lift": 5.0}
HIND = {"root": (85, 53), "toe": 77.0, "len": (15.5, 15.5), "foot": 9.0,
        "r": (10.0, 6.5, 4.0, 3.0), "amp": 8.0, "lift": 5.0}
# phase of each leg at frame 0 (frame 0 looks like the plate's frame 1: near hind at the
# end of its stance, far fore planted ahead)
PHASE = {"nh": 0.6, "nf": 0.85, "fh": 0.1, "ff": 0.35}
STANCE = 0.6
# the far legs sit a few pixels toward the rump, so a crossed pair still shows two legs
FAR_DU = 3.0


def smooth(s):
    return s * s * (3 - 2 * s)


def foot_off(p, leg):
    """(forward/back offset, lift) of a foot at cycle phase p (forward is -u)."""
    p %= 1.0
    a = leg["amp"]
    if p < STANCE:
        return -a + 2 * a * p / STANCE, 0.0
    s = (p - STANCE) / (1 - STANCE)
    return a - 2 * a * smooth(s), leg["lift"] * math.sin(math.pi * s)


def ik(root, tgt, l1, l2, bend):
    """Middle joint of a two-segment limb from root to tgt; bend +1 puts it toward the
    rump (+u), -1 toward the snout."""
    dx, dy = tgt[0] - root[0], tgt[1] - root[1]
    d = max(1e-3, math.hypot(dx, dy))
    d2 = min(d, l1 + l2 - 1e-3)
    a = (l1 * l1 - l2 * l2 + d2 * d2) / (2 * d2)
    h = math.sqrt(max(0.0, l1 * l1 - a * a))
    mx, my = root[0] + dx * a / d, root[1] + dy * a / d
    # perpendicular, pointing toward +u when bend is +1 for a limb going down
    px, py = -dy / d, dx / d
    if px * bend < 0:
        px, py = -px, -py
    return mx + px * h, my + py * h


def leg_chain(kind, phase, lift_body, du):
    leg = FORE if kind == "f" else HIND
    rx, ry = leg["root"]
    root = (rx + du, 92 - (92 - ry) * VSQ - lift_body)
    off, up = foot_off(phase, leg) if phase is not None else (0.0, 0.0)
    toe = (leg["toe"] + du + off, GROUND - 0.5 - up)
    if kind == "f":
        # the wrist stands over the toe; lifted, the paw curls back under it
        k = up / max(leg["lift"], 1e-3)
        wrist = (toe[0] + leg["foot"] * (1 - 0.9 * k), toe[1] - 2.5 - 2.5 * k)
        toe = (wrist[0] - leg["foot"] * (1 - 1.2 * k), toe[1] + 1.0 * k)
        elbow = ik(root, wrist, *leg["len"], bend=+1)
        return [root, elbow, wrist, toe], leg["r"]
    # hind: the hock behind and above the toe, the foot along the ground in stance; lifted,
    # the foot hangs from the hock
    k = up / max(leg["lift"], 1e-3)
    hock = (toe[0] + leg["foot"] * (0.9 - 0.5 * k), toe[1] - 3.5 - 5.0 * k)
    knee = ik(root, hock, *leg["len"], bend=-1)
    return [root, knee, hock, toe], leg["r"]


def seg_dist(px, py, a, b):
    ax, ay = a
    bx, by = b
    vx, vy = bx - ax, by - ay
    t = ((px - ax) * vx + (py - ay) * vy) / max(1e-9, vx * vx + vy * vy)
    t = min(1.0, max(0.0, t))
    return math.hypot(px - ax - t * vx, py - ay - t * vy), t


def in_chain(px, py, pts, radii):
    for i in range(len(pts) - 1):
        d, t = seg_dist(px, py, pts[i], pts[i + 1])
        if d <= radii[i] + (radii[i + 1] - radii[i]) * t:
            return True
    return False


U0, U1, V0, V1 = -8, 116, 0, GROUND + 1


def frame(phases, lift):
    """Tone rows (U0..U1 x V0..V1) and the head's pivot for one frame. `phases` maps leg
    name to phase, or None for the standing rest."""
    def sq(pts):
        return [(u, 92 - (92 - v) * VSQ - lift) for u, v in pts]

    torso = sq(TORSO)
    at = (HEAD_AT[0], HEAD_AT[1] - lift)
    legs = {}
    for name in ("nh", "nf", "fh", "ff"):
        kind = name[1]
        du = FAR_DU if name[0] == "f" else 0.0
        if phases is None:
            # standing: near legs straight down, far legs a step behind / ahead
            rest = {"nh": 0.0, "nf": 0.0, "fh": -4.0, "ff": 4.0}[name]
            pts, r = leg_chain(kind, None, lift, du + rest)
        else:
            pts, r = leg_chain(kind, phases[name], lift, du)
        legs[name] = (pts, r)
    poly = tc_curve(torso)
    hpoly = tc_curve(sq(HEAD))
    epoly = tc_curve(sq(EAR), 6)
    w, h = U1 - U0, V1 - V0
    mask = [[False] * w for _ in range(h)]
    far = [[False] * w for _ in range(h)]
    for y in range(h):
        for x in range(w):
            px, py = U0 + x + 0.5, V0 + y + 0.5
            if tc.inside(poly, px, py) or tc.inside(hpoly, px, py) or tc.inside(epoly, px, py):
                mask[y][x] = True
                continue
            if any(in_chain(px, py, *legs[n]) for n in ("nh", "nf")):
                mask[y][x] = True
                continue
            if any(in_chain(px, py, *legs[n]) for n in ("fh", "ff")):
                mask[y][x] = True
                far[y][x] = True
    bands = tc.model_bands(mask)
    rows = []
    for y in range(h):
        line = ""
        for x in range(w):
            if bands[y][x] == ".":
                line += "."
            elif far[y][x]:
                line += str(max(0, int(bands[y][x]) - 3))
            else:
                line += bands[y][x]
        rows.append(line)
    return rows, at


def tc_curve(pts, n=16):
    out = []
    m = len(pts)
    for i in range(m):
        p0, p1, p2, p3 = (pts[(i + k) % m] for k in (-1, 0, 1, 2))
        for j in range(n):
            t = j / n
            out.append(tuple(
                0.5 * (2 * p1[c] + (-p0[c] + p2[c]) * t
                       + (2 * p0[c] - 5 * p1[c] + 4 * p2[c] - p3[c]) * t * t
                       + (-p0[c] + 3 * p1[c] - 3 * p2[c] + p3[c]) * t ** 3) for c in (0, 1)))
    return out


def trim(rows):
    ys = [y for y, r in enumerate(rows) if r.strip(".")]
    xs = [x for r in rows for x, c in enumerate(r) if c != "."]
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    return [r[x0:x1 + 1] for r in rows[y0:y1 + 1]], U0 + x0, V0 + y0


def entry(key, rows, at):
    rows, u0, v0 = trim(rows)
    out = [f"    Tpl {{ key: {key}, head: ({HEAD_A}, {HEAD_K[0]}, {HEAD_K[1]}, {at[0]}, {at[1]}), "
           f"u0: {u0}, v0: {v0}, rows: &["]
    out += [f'        "{r}",' for r in rows]
    out.append("    ] },")
    return "\n".join(out)


def ppm(path, rows, scale=4):
    h, w = len(rows), len(rows[0])
    with open(path, "wb") as f:
        f.write(f"P6 {w * scale} {h * scale} 255\n".encode())
        for r in rows:
            line = b""
            for c in r:
                if c == ".":
                    px = bytes((20, 22, 30))
                else:
                    k = int(c) / 9
                    px = bytes((int(90 + 130 * k), int(60 + 100 * k), int(30 + 70 * k)))
                line += px * scale
            f.write(line * scale)


def main(argv):
    out_dir = argv[argv.index("--ppm") + 1] if "--ppm" in argv else None
    frames = [("(1, 1, 0, -1, 0, false, false, false)", None, 0)]
    for k in range(8):
        ph = {n: PHASE[n] + k / 8 for n in PHASE}
        frames.append((f"(1, 1, 0, {k}, 0, false, false, false)", ph, 2 if k in (2, 6) else 0))
    for i, (key, ph, lift) in enumerate(frames):
        rows, at = frame(ph, lift)
        print(entry(key, rows, at))
        if out_dir:
            ppm(os.path.join(out_dir, f"walk{i}.ppm"), rows)


main(sys.argv[1:])
