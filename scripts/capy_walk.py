#!/usr/bin/env python3
"""Draw the standing capybara and its 8 walk frames (round 7, after Muybridge Plate 746).

    python3 -I scripts/capy_walk.py             # prints the Rust `Tpl` entries
    python3 -I scripts/capy_walk.py --splice    # writes them into src/capybara_frames.rs
    python3 -I scripts/capy_walk.py --ppm DIR   # also writes one preview image per frame

Reference: Eadweard Muybridge, Animal Locomotion Plate 746 "Capybara Walking" (1887,
public domain), https://commons.wikimedia.org/wiki/File:Animal_Locomotion_Pl.746_-_Capybara_Walking.webm

It is the seated capybara standing up, so the two read as the same animal:
- The head is the seated template's own head (`SEATED` in src/capybara_art.rs, columns
  0..HEAD_U, rows 0..HEAD_V), copied pixel for pixel and only scaled by HEAD_K, so its
  shape, eye, ear, muzzle and tones are the seated ones; the renderer puts the eye, ear
  and nostril on it through the same head transform.
- The coat is the seated photo's coat: each torso pixel takes the tone of the seated body
  pixel at the same place across its row (front to back) and down the body (back to belly),
  so the light chest, the shaded back and the dark rump of the seated capybara are where
  they are on it. The legs take the seated front leg's tones; the far legs are two bands
  darker so they read as behind.
- The shape is the plate's: the head about a third of the length, a back that rises from
  the neck to a high round rump at about ear height, a deep body (nose to rump about twice
  back to belly) and legs about 30% of the height below the belly.
- Overall size: about the seated capybara's (it is as wide as it is tall seated, and the
  standing one is a little longer and shorter).

The walk is a lateral-sequence walk like the plate's (near hind, near fore, far hind, far
fore, a quarter cycle apart), each foot on the ground 60% of the cycle; the body rises one
sextant row on frames 3 and 7 (index 2 and 6).
"""
import math
import os
import re
import sys

here = os.path.dirname(os.path.abspath(__file__))
root = os.path.dirname(here)
ART = os.path.join(root, "src", "capybara_art.rs")
FRAMES = os.path.join(root, "src", "capybara_frames.rs")


def seated():
    src = open(ART).read()
    block = src[src.index("const SEATED: [&str; 93] = ["):]
    block = block[: block.index("];")]
    return re.findall(r'"([.0-9]+)"', block)


SEATED = seated()
TH = len(SEATED)
GROUND = TH - 1  # 92


def sp(u, v):
    if 0 <= v < TH and 0 <= u < len(SEATED[0]):
        return SEATED[v][u]
    return "."


# ---------------------------------------------------------------- the head
# seated head pixels: columns 0..HEAD_U (to behind the ear), rows 0..HEAD_V (the jaw)
HEAD_U, HEAD_V = 42, 30
HEAD_PIVOT = (38, 18)  # as in capybara_art.rs
HEAD_K = 0.85
# where the seated pivot goes in the standing frame: snout at column 0, ear tip on row
# EAR_TOP
EAR_TOP = 19
HEAD_AT = (HEAD_PIVOT[0] * HEAD_K, EAR_TOP + HEAD_PIVOT[1] * HEAD_K)

# ---------------------------------------------------------------- the torso
# outline, clockwise from the back of the skull (standing pixels, snout side at column 0,
# ground on row 92), after the plate's frames 1, 2 and 8
TORSO = [
    (34, 24), (36.2, 22.9), (47, 19.6), (57.8, 15.3), (68.6, 11), (79.4, 8.8),
    (90.2, 8.8), (101, 11), (109.6, 15.3), (116.1, 21.8), (120.4, 29.4), (121.5, 36.9),
    (120.4, 44.5), (117.7, 51), (114, 57.4), (106.4, 65), (95.6, 66.1), (84.8, 66.1),
    (74, 66.1), (63.2, 67.2), (52.4, 68.2), (42.7, 66.1), (36.2, 60.7), (28.6, 53.1),
    (20, 49.9), (12.4, 47.7), (14, 42), (24, 32),
]
# seated rows the torso's top and bottom rows take their tones from (below the jaw, above
# the feet)
SEAT_ROWS = (22, 76)
# the seated chest is near the front of each seated row's span; the standing torso's row
# runs on past it to the rump, so the front part of the row is stretched less
COAT_GAMMA = 0.7
# where the coat is lightest: across the row (neck 0 .. rump 1) and down the body
LIGHT = (0.35, 0.6)

# legs: root (in the body), neutral toe on the ground, segment lengths, radii
FORE = {"root": (48, 62), "toe": 42.0, "len": (14.0, 13.5), "foot": 5.0,
        "r": (6.5, 4.6, 3.6, 3.0), "amp": 11.0, "lift": 5.0}
HIND = {"root": (102, 55), "toe": 100.0, "len": (17.0, 15.0), "foot": 8.0,
        "r": (10.0, 5.8, 3.8, 3.0), "amp": 9.0, "lift": 5.0}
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


def ik(root_, tgt, l1, l2, bend):
    """Middle joint of a two-segment limb; bend +1 puts it toward the rump (+u)."""
    dx, dy = tgt[0] - root_[0], tgt[1] - root_[1]
    d = max(1e-3, math.hypot(dx, dy))
    d2 = min(d, l1 + l2 - 1e-3)
    a = (l1 * l1 - l2 * l2 + d2 * d2) / (2 * d2)
    h = math.sqrt(max(0.0, l1 * l1 - a * a))
    mx, my = root_[0] + dx * a / d, root_[1] + dy * a / d
    px, py = -dy / d, dx / d
    if px * bend < 0:
        px, py = -px, -py
    return mx + px * h, my + py * h


def leg_chain(kind, phase, lift_body, du):
    leg = FORE if kind == "f" else HIND
    rx, ry = leg["root"]
    rt = (rx + du, ry - lift_body)
    off, up = foot_off(phase, leg) if phase is not None else (0.0, 0.0)
    toe = (leg["toe"] + du + off, GROUND - 0.5 - up)
    k = up / max(leg["lift"], 1e-3)
    if kind == "f":
        # the wrist stands over the toe; lifted, the paw curls back under it
        wrist = (toe[0] + leg["foot"] * (1 - 0.9 * k), toe[1] - 2.5 - 2.5 * k)
        toe = (wrist[0] - leg["foot"] * (1 - 1.2 * k), toe[1] + 1.0 * k)
        elbow = ik(rt, wrist, *leg["len"], bend=+1)
        return [rt, elbow, wrist, toe], leg["r"]
    # hind: the hock behind and above the toe, the foot along the ground in stance
    hock = (toe[0] + leg["foot"] * (0.9 - 0.5 * k), toe[1] - 3.5 - 5.0 * k)
    knee = ik(rt, hock, *leg["len"], bend=-1)
    return [rt, knee, hock, toe], leg["r"]


def seg_dist(px, py, a, b):
    ax, ay = a
    bx, by = b
    vx, vy = bx - ax, by - ay
    t = ((px - ax) * vx + (py - ay) * vy) / max(1e-9, vx * vx + vy * vy)
    t = min(1.0, max(0.0, t))
    return math.hypot(px - ax - t * vx, py - ay - t * vy), t


def chain_t(px, py, pts, radii):
    """How far down the leg (0 root .. 1 toe) point (px, py) is, or None if outside."""
    best = None
    n = len(pts) - 1
    for i in range(n):
        d, t = seg_dist(px, py, pts[i], pts[i + 1])
        if d <= radii[i] + (radii[i + 1] - radii[i]) * t:
            best = (i + t) / n
    return best


def inside(poly, x, y):
    c = False
    n = len(poly)
    for i in range(n):
        (x1, y1), (x2, y2) = poly[i], poly[(i + 1) % n]
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
            c = not c
    return c


def curve(pts, n=16):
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


def seated_span(v):
    """Filled columns (first, last) of seated row v behind the head."""
    row = SEATED[v]
    xs = [u for u, c in enumerate(row) if c != "." and (v > HEAD_V or u >= HEAD_U - 12)]
    return min(xs), max(xs)


def head_px(x, y, lift):
    """Seated head tone under standing pixel (x, y), or None."""
    u = HEAD_PIVOT[0] + (x + 0.5 - HEAD_AT[0]) / HEAD_K
    v = HEAD_PIVOT[1] + (y + 0.5 + lift - HEAD_AT[1]) / HEAD_K
    ui, vi = math.floor(u), math.floor(v)
    if not (0 <= ui <= HEAD_U and 0 <= vi <= HEAD_V):
        return None
    c = sp(ui, vi)
    return None if c == "." else c


def coat(g, f, rim):
    """Tone of the torso at g (0 neck .. 1 rump across its row) and f (0 back .. 1 belly),
    lit like the seated capybara: brightest on the front flank (its cream), shading to
    the dark rump behind and to a darker back and belly."""
    t = 7.0 - 1.5 * max(0.0, LIGHT[0] - g) / LIGHT[0] - 6.5 * max(0.0, g - LIGHT[0]) / (1 - LIGHT[0])
    t -= 3.0 * max(0.0, 0.3 - f) / 0.3 + 4.0 * max(0.0, f - LIGHT[1]) / (1 - LIGHT[1])
    # the seated capybara's cream chest, low at the front under the throat
    if g < 0.3 and 0.4 < f < 0.9:
        t = max(t, 8.5 - 15.0 * max(0.0, g - 0.18))
    t -= rim
    return int(min(9, max(0, round(t))))


def edge(mask, x, y):
    """1 on the outline of the torso (a pixel next to an empty one), else 0."""
    h, w = len(mask), len(mask[0])
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        xx, yy = x + dx, y + dy
        if not (0 <= xx < w and 0 <= yy < h) or not mask[yy][xx]:
            return 1
    return 0


U0, U1, V0, V1 = -8, 140, 0, GROUND + 1


def frame(phases, lift):
    """Tone rows (U0..U1 x V0..V1) for one frame. `phases` maps leg name to phase, or None
    for the standing rest."""
    poly = curve([(u, v - lift) for u, v in TORSO])
    legs = {}
    for name in ("nh", "nf", "fh", "ff"):
        du = FAR_DU if name[0] == "f" else 0.0
        if phases is None:
            rest = {"nh": 0.0, "nf": 0.0, "fh": -5.0, "ff": 5.0}[name]
            legs[name] = leg_chain(name[1], None, lift, du + rest)
        else:
            legs[name] = leg_chain(name[1], phases[name], lift, du)
    w, h = U1 - U0, V1 - V0
    torso = [[inside(poly, U0 + x + 0.5, V0 + y + 0.5) for x in range(w)] for y in range(h)]
    # each torso row's span, for the coat transfer
    ys = [y for y in range(h) if any(torso[y])]
    top, bot = min(ys), max(ys)
    rows = []
    for y in range(h):
        line = ""
        xs = [x for x in range(w) if torso[y][x]]
        for x in range(w):
            px, py = U0 + x, V0 + y
            c = head_px(px, py, lift)
            if c is not None:
                line += c
                continue
            if torso[y][x]:
                f = (y - top) / max(1, bot - top)
                g = (x - xs[0]) / max(1, xs[-1] - xs[0])
                line += str(coat(g, f, edge(torso, x, y)))
                continue
            near = [chain_t(px + 0.5, py + 0.5, *legs[n]) for n in ("nh", "nf")]
            far = [chain_t(px + 0.5, py + 0.5, *legs[n]) for n in ("fh", "ff")]
            t = next((t for t in near if t is not None), None)
            dark = 0
            if t is None:
                t = next((t for t in far if t is not None), None)
                dark = 2
            if t is None:
                line += "."
                continue
            # the seated front leg's tones, top to toe
            sv = round(76 + t * 14)
            c = sp(38, sv)
            c = "4" if c == "." else c
            line += str(max(0, int(c) - dark))
        rows.append(line)
    return rows


def trim(rows):
    ys = [y for y, r in enumerate(rows) if r.strip(".")]
    xs = [x for r in rows for x, c in enumerate(r) if c != "."]
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    return [r[x0:x1 + 1] for r in rows[y0:y1 + 1]], U0 + x0, V0 + y0


def entry(key, rows, lift):
    rows, u0, v0 = trim(rows)
    at = (round(HEAD_AT[0], 3), round(HEAD_AT[1] - lift, 3))
    out = [f"    Tpl {{ key: {key}, head: (0.0, {HEAD_K}, {HEAD_K}, {at[0]}, {at[1]}), "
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


def splice(entries):
    """Replace the standing rest and walk entries in capybara_frames.rs."""
    src = open(FRAMES).read()
    keys = [f"(1, 1, 0, {k}, 0, false, false, false)" for k in range(-1, 8)]
    for key, text in entries:
        i = src.index(f"    Tpl {{ key: {key},")
        j = src.index("    ] },\n", i) + len("    ] },\n")
        src = src[:i] + text + "\n" + src[j:]
        keys.remove(key)
    assert not keys
    open(FRAMES, "w").write(src)


def main(argv):
    out_dir = argv[argv.index("--ppm") + 1] if "--ppm" in argv else None
    frames = [("(1, 1, 0, -1, 0, false, false, false)", None, 0)]
    for k in range(8):
        ph = {n: PHASE[n] + k / 8 for n in PHASE}
        frames.append((f"(1, 1, 0, {k}, 0, false, false, false)", ph, 2 if k in (2, 6) else 0))
    entries = []
    for i, (key, ph, lift) in enumerate(frames):
        rows = frame(ph, lift)
        entries.append((key, entry(key, rows, lift)))
        if out_dir:
            ppm(os.path.join(out_dir, f"walk{i}.ppm"), rows)
    if "--splice" in argv:
        splice(entries)
    else:
        print("\n".join(e for _, e in entries))


main(sys.argv[1:])
