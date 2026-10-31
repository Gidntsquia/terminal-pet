#!/usr/bin/env python3
"""Draw the standing capybara, its 8 walk frames and the stand<->sit/lie in-betweens.

    python3 -I scripts/capy_walk.py             # prints the Rust `Tpl` entries
    python3 -I scripts/capy_walk.py --splice    # writes them into src/capybara_frames.rs
    python3 -I scripts/capy_walk.py --ppm DIR   # also writes one preview image per frame

References: the body is traced off Giles Laurent's side-view photo of a walking capybara
(CC BY-SA 4.0; see "the photo" below); the gait follows Eadweard Muybridge, Animal
Locomotion Plate 746 "Capybara Walking" (1887, public domain),
https://commons.wikimedia.org/wiki/File:Animal_Locomotion_Pl.746_-_Capybara_Walking.webm

It is the seated capybara standing up, so the two read as the same animal:
- The head is the seated template's own head (`SEATED` in src/capybara_art.rs, columns
  0..HEAD_U, rows 0..HEAD_V), copied pixel for pixel, scaled by HEAD_K and turned HEAD_A
  nose-down about HEAD_AT. The renderer puts the eye, ear and nostril on it through the
  same head transform (`Tpl.head`). Its outline in front of the eye is traced off the
  photo (`HEAD_PHOTO`): the seated head looks up, so its chin is as far forward as its
  nose, and turned nose-down it read as a pointed snout; the photo's nose is tall and
  blunt and overhangs the mouth. Where it overlaps the body its back fades into the coat
  (`head_back`), so there is no neck line.
- The torso outline is traced by hand off the photo (`TORSO_PHOTO`, photo pixels, mapped
  by `photo()`): a barrel about 2.8 times as long as it is deep, the back rising to its
  highest over the hips, a round rump with no tail, no neck between head and chest.
- The coat is an even reddish brown shaded like the seated one, darker along the back
  line, the belly and the rump end, with no cream bib (a real capybara has none; on the
  standing body it read as an open jaw). The legs are short, thick and darker than the
  body; the far legs two bands darker again.
- The legs' roots are where the photo's are: the forelegs under the chest, the hind leg
  folded into the rump.
The walk is a lateral-sequence walk like the plate's (near hind, near fore, far hind, far
fore, a quarter cycle apart), each foot on the ground 60% of the cycle; the body rises one
sextant row on frames 3 and 7 (index 2 and 6).
Lying down goes rump first (`LIE_LAG`): it sits back, then slides its forelegs out.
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


# ---------------------------------------------------------------- the photo
# The body is traced off a modern side-view photo of a walking capybara (Giles Laurent,
# "Capybara and Pink Ipê trees in Encontro das Águas State Park", CC BY-SA 4.0, the
# 1280 px thumbnail): https://commons.wikimedia.org/wiki/File:028_Capybara_and_Pink_Ip%C3%AA_trees_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg
# Plate 746 is blurred and seen from a little in front, which made the body too short
# (1.4:1); the photo has a real capybara's 2:1 body for its head. PHOTO_S template pixels
# per photo pixel puts the photo's ear-to-nostril span on the seated head's; mirrored (the
# photo faces right), the nostril (photo x 826) on column 1.65, the feet (photo y 668) on
# the ground row.
# The standing capybara is drawn at STAND_K of the seated scale: at full scale its 2:1
# body is 1.6 times the seated one's width, longer than the bank beside the pool on most
# panes; at 0.78 it is as wide as the old (too short) one, which fits.
STAND_K = 0.78
PHOTO_S = 0.295 * STAND_K
NOSE_X, GROUND_Y = 831.6, 642  # leg ~31% of height


def photo(x, y):
    return ((NOSE_X - x) * PHOTO_S, GROUND - (GROUND_Y - y) * PHOTO_S)


# ---------------------------------------------------------------- the head
# seated head pixels: columns 0..HEAD_U (to behind the ear), rows 0..HEAD_V (the jaw)
HEAD_U, HEAD_V = 41, 27
HEAD_PIVOT = (38, 18)  # as in capybara_art.rs
# The seated head, carried 8 degrees more nose-down than seated, as a walking capybara
# holds it (the photo's ear-to-nostril line slopes 30 degrees), as low as the photo's.
HEAD_K = 1.08 * STAND_K
HEAD_A = 0.2
HEAD_AT = (36.6 * STAND_K, GROUND - (GROUND - 34.8) * STAND_K + 22 * PHOTO_S)

# ---------------------------------------------------------------- the torso
# Outline traced off the photo (photo pixels, from behind the ear along the back): the
# back dips a little behind the head (no neck shows) and rises in one long arch to its
# highest over the hips, the rump rounds down and in to the thigh, the belly runs nearly
# level, and the chest rises in front of the forelegs to the throat and under the jaw.
TORSO_PHOTO = [
    (715, 427), (680, 424), (640, 414), (605, 404), (575, 394), (545, 387), (515, 384),
    (485, 381), (455, 381), (425, 385), (395, 393), (365, 407), (342, 425), (325, 447),
    (314, 472), (310, 497), (313, 520), (322, 540), (338, 556), (362, 567), (395, 569),
    (430, 567), (470, 569), (510, 572), (550, 574), (590, 574), (640, 572), (685, 566),
    (725, 556), (755, 545), (775, 536), (790, 520), (765, 470), (740, 440),
]
# r9 standing r13: the barrel as 3x long as deep (the trace's was 2.5x): the back lowered
# toward the belly, fully at the rump and none at the chest
TORSO_PHOTO = [(x, 572 - (572 - y) * (0.9 + 0.1 * min(1, max(0, (x - 650) / 90))))
               for x, y in TORSO_PHOTO]
# r9 standing r14: one arch peaking over the hips, the back dropping to a lower head
TORSO_PHOTO = [(x, y - 28 * max(0.0, 1 - ((x - 385) / 210) ** 2) + 12 * min(1, max(0, (x - 600) / 100))
                if y < 500 else y) for x, y in TORSO_PHOTO]
# r9 standing r15: the chest set back under the jaw, so the chin overhangs it
TORSO_PHOTO = [(x - 55 if x >= 735 and y >= 440 else x, y) for x, y in TORSO_PHOTO]
TORSO = [photo(x, y) for x, y in TORSO_PHOTO]

# legs: root (in the body), neutral toe on the ground, segment lengths, radii, swing
# (forward/back of the toe), lift. Read off the photo: the forelegs come down from the
# chest behind the throat, the hind legs out of the thigh at the back of the belly; the
# shanks are about 25-30 photo pixels thick.
FORE = {"root": photo(700, 552), "toe": photo(700, 0)[0], "len": (20.0, 19.0),
        "foot": 4.5, "r": (6.5, 5.3, 4.2, 3.5), "amp": 15.0, "lift": 5.0}
HIND = {"root": photo(372, 540), "toe": photo(380, 0)[0], "len": (21.0, 19.5),
        "foot": 7.0, "r": (11.5, 7.5, 5.2, 4.0), "amp": 15.0, "lift": 5.0}
for _leg in (FORE, HIND):
    for _k in ("len", "r"):
        _leg[_k] = tuple(x * STAND_K for x in _leg[_k])
    for _k in ("foot", "amp", "lift"):
        _leg[_k] *= STAND_K
# phase of each leg at frame 0 (frame 0 looks like Plate 746's frame 1: near hind at the
# end of its stance, far fore planted ahead)
PHASE = {"nh": 0.6, "nf": 0.85, "fh": 0.1, "ff": 0.35}
STANCE = 0.6
# the far legs sit a few pixels toward the rump, so a crossed pair still shows two legs
FAR_DU = 3.0 * STAND_K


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


def head_px(x, y, hd, shape=1.0):
    """Seated head tone under standing pixel (x, y), or None (the inverse of the
    renderer's `HeadP::map`): `hd` is (turn, scale, pivot x, pivot y). The muzzle's
    brightest highlight is capped (MUZZLE_CAP): lit from above on the seated head it is
    the nose's sheen, on the lowered standing head it read as a pale patch. With `shape`
    over a half the outline is the photo's head (HEAD_UV) instead of the seated one."""
    a, k, ax, ay = hd
    du, dv = x + 0.5 - ax, y + 0.5 - ay
    s, c = math.sin(a), math.cos(a)
    u = HEAD_PIVOT[0] + (c * du - s * dv) / k
    v = HEAD_PIVOT[1] + (s * du + c * dv) / k
    ui, vi = math.floor(u), math.floor(v)
    if shape >= 0.5 and not (u >= HEAD_KEEP_U and 0 <= ui <= HEAD_U and 0 <= vi <= HEAD_V
                             and sp(ui, vi) != "."):
        if not inside(HEAD_UV, u, v):
            return None
        # the seated tone nearest (u, v): the photo's head is deeper under the jaw
        c = min(((du_ * du_ + dv_ * dv_, sp(ui + du_, vi + dv_))
                 for du_ in range(-4, 5) for dv_ in range(-4, 5)
                 if 0 <= ui + du_ <= HEAD_U and 0 <= vi + dv_ <= HEAD_V
                 and sp(ui + du_, vi + dv_) != "."), default=(0, None))[1]
        if c is None:
            return None
        if v >= CHEEK_V:
            # under the eye the seated head's mouth and jaw shading turned nose-down
            # rounds to stripes down the cheek; the photo's muzzle and jaw are even
            ts = [int(sp(ui + du_, vi + dv_)) for du_ in range(-2, 3) for dv_ in range(-2, 3)
                  if 0 <= ui + du_ <= HEAD_U and 0 <= vi + dv_ <= HEAD_V
                  and sp(ui + du_, vi + dv_) != "."]
            if ts:
                c = str(round(sum(ts) / len(ts)))
    else:
        if not (0 <= ui <= HEAD_U and 0 <= vi <= HEAD_V):
            return None
        c = sp(ui, vi)
        if c == ".":
            return None
    return str(min(int(c), MUZZLE_CAP))


def head_back(x, y, hd):
    """How far (0..1) pixel (x, y) is into the back of the head (behind the eye), where
    the seated head is in its own shadow; 0 elsewhere."""
    a, k, ax, ay = hd
    du, dv = x + 0.5 - ax, y + 0.5 - ay
    u = HEAD_PIVOT[0] + (math.cos(a) * du - math.sin(a) * dv) / k
    return min(1.0, max(0.0, (u - BACK_U) / BACK_W))


BACK_U, BACK_W = 24, 7  # the fade starts behind the eye and is full by the ear


MUZZLE_U, MUZZLE_CAP = 14, 5
# The standing head's outline, traced off the photo like the torso (photo pixels): a long
# arched bridge, a tall blunt nose overhanging the mouth, the chin set back and the deep
# jaw rounding up into the throat. The seated head looks up, so its own outline has the
# chin as far forward as the nose, which carried nose-down read as a pointed snout. Held
# in seated head coordinates (u, v) so it turns and moves with the head.
HEAD_PHOTO = [
    (712, 440), (722, 432), (740, 433), (760, 438), (778, 443), (795, 450), (808, 457),
    (818, 465), (825, 473), (830, 482), (832, 491), (831, 501), (829, 511), (824, 519),
    (816, 527), (806, 533), (793, 536), (778, 533), (763, 526), (748, 519), (730, 515),
    (712, 515),
]
# r9 standing r12: the head 1.2x as tall (about 2/3 of the body depth), nose kept
HEAD_PHOTO = [(x, 486 + (y - 485) * 1.35) for x, y in HEAD_PHOTO]


def _head_uv(x, y):
    a, k, (ax, ay) = HEAD_A, HEAD_K, HEAD_AT
    du, dv = x - ax, y - ay
    return (HEAD_PIVOT[0] + (math.cos(a) * du - math.sin(a) * dv) / k,
            HEAD_PIVOT[1] + (math.sin(a) * du + math.cos(a) * dv) / k)


# behind the eye (the ear and crown) the seated outline is kept
HEAD_KEEP_U = 28
CHEEK_V = 15  # below the eye
HEAD_UV = curve([_head_uv(*photo(x, y)) for x, y in HEAD_PHOTO])


def coat(g, f, rim, dx=0, dy=0):
    """Tone of the torso at g (0 neck .. 1 rump across its row) and f (0 back .. 1 belly):
    the seated capybara's coat lit the same way (from in front and above): an even
    mid-brown, a little darker toward the rump, darker along the back line and shaded
    underneath. No pale bib: a
    standing capybara's throat and chest are the coat's colour."""
    # lower is darker: a flat mid-brown flank, a darker ridge along the back, a paler belly
    t = 1.0 if f < 0.12 else (5.0 if f > 0.8 else 4.0)  # r16: stronger ridge and paler belly
    return int(min(9, max(0, round(t))))


def edge(mask, x, y):
    """1 on the outline of the torso (a pixel next to an empty one), else 0."""
    h, w = len(mask), len(mask[0])
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        xx, yy = x + dx, y + dy
        if not (0 <= xx < w and 0 <= yy < h) or not mask[yy][xx]:
            return 1
    return 0


U0, U1, V0, V1 = -8, 175, 0, GROUND + 1


# ---------------------------------------------------------------- pose changes
# Sitting down / getting up and lying down / getting up are drawn as in-betweens of the
# standing body and the target template (the seated photo, or the lying template). Each
# body's outline is traced in landmarks (back of the skull, the back to the rump's far
# point, down the rump to the ground, along the belly to the chest, up the chest to the
# throat, under the jaw): the in-between outline is the two outlines blended landmark by
# landmark, so the back stays a back and the chest a chest. Each in-between pixel finds its
# place in both bodies (mean value coordinates) and takes the two coats blended, so the
# seated cream chest fades in late as it sits. The head moves whole from one pose's head to the
# other's; the legs fold between the body and the planted feet.
# Landmark index k of each outline is where segment k starts.
SIT_OUTLINE = [
    [(38, 6), (44, 12), (50, 19), (58, 26), (68, 29), (78, 31), (85, 36), (91, 42), (96, 50)],
    [(98, 60), (97, 70), (96, 80)],
    [(93, 90), (75, 92), (55, 92), (48, 86)],
    [(43, 74), (36, 71), (30, 66), (25, 59), (21, 51), (19, 43)],
    [(17, 33), (22, 24)],
    [(30, 14)],
]
LIE_OUTLINE = [
    [(40, 57), (50, 55), (62, 53), (72, 52), (84, 53), (95, 56), (104, 61), (110, 67)],
    [(116, 76), (117, 84)],
    [(114, 91), (95, 92), (70, 92), (50, 92)],
    [(42, 90), (40, 85)],
    [(39, 79), (38, 73)],
    [(38, 66)],
]
# the standing torso's landmarks, as indices into TORSO_PHOTO: skull, rump's far point,
# rump on the thigh, chest bottom, throat, under the jaw
STAND_MARKS = [0, 15, 19, 25, 29, 31]
# the target pose's head (turn, scale, pivot x, y) and leg roots/toes (fore, hind) there
SIT_POSE = {"head": (0.0, 1.0, 38.0, 18.0), "fore": ((38.0, 72.0), (36.0, 91.5)),
            "hind": ((70.0, 82.0), (56.0, 91.5))}
LIE_POSE = {"head": (0.12, 1.0, 37.0, 76.0), "fore": ((44.0, 88.0), (34.0, 91.5)),
            "hind": ((96.0, 84.0), (90.0, 91.5))}
NSEG = 24
LIE_LAG = 1.5


def segments(groups):
    """Each landmark segment as a dense point run (closed Catmull-Rom through all points)."""
    pts = [p for g in groups for p in g]
    starts = [sum(len(g) for g in groups[:k]) for k in range(len(groups))]
    n = 12
    dense = curve(pts, n)
    out = []
    for k, i in enumerate(starts):
        j = starts[k + 1] if k + 1 < len(starts) else len(pts)
        run = dense[i * n:j * n] if j > i else []
        run.append(dense[(j * n) % len(dense)])
        out.append(run)
    return out


def resample(run, m):
    """m points evenly along a run (by arc length), its last point left out."""
    d = [0.0]
    for a, b in zip(run, run[1:]):
        d.append(d[-1] + math.dist(a, b))
    out = []
    for k in range(m):
        t = d[-1] * k / m
        i = max(0, min(len(run) - 2, next((i for i in range(len(d) - 1) if d[i + 1] >= t), 0)))
        s = (t - d[i]) / max(1e-9, d[i + 1] - d[i])
        out.append((run[i][0] + (run[i + 1][0] - run[i][0]) * s,
                    run[i][1] + (run[i + 1][1] - run[i][1]) * s))
    return out


def outline(groups):
    return [p for run in segments(groups) for p in resample(run, NSEG)]


def stand_outline():
    pts = TORSO_PHOTO
    groups = []
    for k, i in enumerate(STAND_MARKS):
        j = STAND_MARKS[k + 1] if k + 1 < len(STAND_MARKS) else len(pts)
        groups.append([photo(*p) for p in pts[i:j]])
    return outline(groups)


def mvc(poly, x, y):
    """Mean value coordinates of (x, y) inside polygon `poly`."""
    n = len(poly)
    vec = [(px - x, py - y) for px, py in poly]
    r = [max(1e-9, math.hypot(*v)) for v in vec]
    tans = []
    for i in range(n):
        a, b = vec[i], vec[(i + 1) % n]
        cr = a[0] * b[1] - a[1] * b[0]
        dt = a[0] * b[0] + a[1] * b[1]
        ang = math.atan2(cr, dt)
        tans.append(math.tan(ang / 2))
    w = [(tans[i - 1] + tans[i]) / r[i] for i in range(n)]
    sw = sum(w) or 1e-9
    return [wi / sw for wi in w]


def at_w(poly, w):
    return (sum(wi * p[0] for wi, p in zip(w, poly)), sum(wi * p[1] for wi, p in zip(w, poly)))


def lie_rows():
    src = open(FRAMES).read()
    i = src.index("    Tpl { key: (2, 2, 0, -1, 0, false, false, false),")
    head = src[i:src.index("\n", i)]
    u0 = int(re.search(r"u0: (-?\d+)", head).group(1))
    v0 = int(re.search(r"v0: (-?\d+)", head).group(1))
    rows = re.findall(r'"([.0-9]+)"', src[i:src.index("    ] },", i)])
    return rows, u0, v0


def tone_of(rows, u0, v0, x, y):
    """Tone of template `rows` (placed at u0, v0) around (x, y): the mean of the drawn
    pixels within 2 (the template's 1-pixel streaks, half blended, would round to stripes),
    or of the nearest ones if all are blank."""
    xi, yi = math.floor(x) - u0, math.floor(y) - v0
    for r in range(2, 8):
        got = [int(rows[yy][xx]) for yy in range(yi - r, yi + r + 1)
               for xx in range(xi - r, xi + r + 1)
               if 0 <= yy < len(rows) and 0 <= xx < len(rows[yy]) and rows[yy][xx] != "."]
        if got:
            return sum(got) / len(got)
    return 5.0


def lerp(a, b, f):
    return a + (b - a) * f


def lerp2(a, b, f):
    return (lerp(a[0], b[0], f), lerp(a[1], b[1], f))


def change_frame(target, f):
    """One pose-change in-between, `f` of the way from standing (0) to `target` ("sit" or
    "lie", 1): (rows, head)."""
    if target == "sit":
        tgt, pose, trows = outline(SIT_OUTLINE), SIT_POSE, (SEATED, 0, 0)
    else:
        tgt, pose, trows = outline(LIE_OUTLINE), LIE_POSE, lie_rows()
    std = stand_outline()
    # a capybara lies down rump first (it sits, then slides its forelegs out), so each
    # step moves only part of the long back: the point at `s` (0 rump .. 1 nose) is LAG
    # behind
    us = [a[0] for a in std]
    lag = LIE_LAG if target == "lie" else 0.0

    def fw(u):
        s_ = (max(us) - u) / (max(us) - min(us))
        return min(1.0, max(0.0, f * (1 + lag) - lag * s_))

    poly = [lerp2(a, b, fw(a[0])) for a, b in zip(std, tgt)]
    hs = (HEAD_A, HEAD_K, HEAD_AT[0], HEAD_AT[1])
    hd = tuple(lerp(a, b, fw(min(us))) for a, b in zip(hs, pose["head"]))
    legs = {}
    for name in ("nh", "nf", "fh", "ff"):
        kind = name[1]
        du = FAR_DU if name[0] == "f" else 0.0
        rest = {"nh": 0.0, "nf": 0.0, "fh": -5.0, "ff": 5.0}[name]
        pts, _ = leg_chain(kind, None, 0, du + rest)
        root_t, toe_t = pose["fore" if kind == "f" else "hind"]
        fl = fw(pts[0][0])
        root_ = lerp2(pts[0], (root_t[0] + du, root_t[1]), fl)
        toe = lerp2(pts[-1], (toe_t[0] + du + rest, toe_t[1]), fl)
        legs[name] = leg_chain_to(kind, root_, toe, du)
    # standing coat: each standing row's span
    w, h = U1 - U0, V1 - V0
    stdc = curve([photo(*p) for p in TORSO_PHOTO])
    flat = [[inside(stdc, U0 + x + 0.5, V0 + y + 0.5) for x in range(w)] for y in range(h)]
    ys = [y for y in range(h) if any(flat[y])]
    top, bot = min(ys), max(ys)
    spans = {y: (min(xs), max(xs)) for y in ys if (xs := [x for x in range(w) if flat[y][x]])}

    def stand_tone(lu, lv):
        fy = min(bot, max(top, round(lv - V0 - 0.5)))
        x0, x1 = spans.get(fy, spans[min(spans, key=lambda k: abs(k - fy))])
        g = min(1.0, max(0.0, (lu - U0 - 0.5 - x0) / max(1, x1 - x0)))
        return coat(g, (fy - top) / max(1, bot - top), 0)

    torso = [[inside(poly, U0 + x + 0.5, V0 + y + 0.5) for x in range(w)] for y in range(h)]
    rows = []
    for y in range(h):
        line = ""
        for x in range(w):
            px, py = U0 + x + 0.5, V0 + y + 0.5
            c = head_px(U0 + x, V0 + y, hd, 1 - fw(min(us)))
            if c is not None:
                if torso[y][x] and f < 1:
                    # as on the standing frame, the back of the head lightens into the
                    # coat; the target pose's own head keeps its shading
                    a = stand_tone(*at_w(std, mvc(poly, px, py)))
                    w_ = (1 - f) * head_back(U0 + x, V0 + y, hd)
                    c = str(round(lerp(int(c), max(int(c), a), w_)))
                line += c
                continue
            if torso[y][x]:
                wts = mvc(poly, px, py)
                a = stand_tone(*at_w(std, wts))
                b = tone_of(*trows, *at_w(tgt, wts))
                # the target's coat comes in late (f squared). Its pale patch (the seated
                # chest, tones 8-9) is not faded, which against the standing coat's
                # streaks rounds to stripes: it grows from its palest middle instead,
                # whole, and is plain coat (7 at most) elsewhere
                t = lerp(a, b, f * f)
                if b >= 7.5:
                    t = b if b - 7.5 >= 4.0 * (1 - f) else min(t, 7)
                t -= (1 - f) * edge(torso, x, y)
                line += str(int(min(9, max(0, round(t)))))
                continue
            near = [chain_t(px, py, *legs[n]) for n in ("nh", "nf")]
            far = [chain_t(px, py, *legs[n]) for n in ("fh", "ff")]
            t = next((t for t in near if t is not None), None)
            dark = 0
            if t is None:
                t = next((t for t in far if t is not None), None)
                dark = 2
            if t is None:
                line += "."
                continue
            line += str(max(0, round(0.6 - 0.8 * t) - dark - 1))
        rows.append(line)
    return rows, hd


def frame(phases, lift):
    """Tone rows (U0..U1 x V0..V1) for one frame. `phases` maps leg name to phase, or None
    for the standing rest."""
    poly = curve([(u, v - lift) for u, v in TORSO])
    hd = (HEAD_A, HEAD_K, HEAD_AT[0], HEAD_AT[1] - lift)
    legs = {}
    for name in ("nh", "nf", "fh", "ff"):
        du = FAR_DU if name[0] == "f" else 0.0
        if phases is None:
            rest = {"nh": 0.0, "nf": 0.0, "fh": -5.0, "ff": 5.0}[name]
            pts, r = leg_chain(name[1], None, lift, du + rest)
        else:
            pts, r = leg_chain(name[1], phases[name], lift, du)
        legs[name] = (pts, r)
    w, h = U1 - U0, V1 - V0
    torso = [[inside(poly, U0 + x + 0.5, V0 + y + 0.5) for x in range(w)] for y in range(h)]
    ys = [y for y in range(h) if any(torso[y])]
    top, bot = min(ys), max(ys)
    spans = {y: (min(xs), max(xs)) for y in ys if (xs := [x for x in range(w) if torso[y][x]])}
    rows = []
    for y in range(h):
        line = ""
        for x in range(w):
            px, py = U0 + x, V0 + y
            c = head_px(px, py, hd)
            if c is not None:
                if torso[y][x]:
                    # the back of the head, in shadow on the seated pose, lightens into
                    # the standing coat behind it so the head is not a dark mask
                    x0, x1 = spans[y]
                    fv = (y - top) / max(1, bot - top)
                    b = coat((x - x0) / max(1, x1 - x0), fv, 0, x, y)
                    c = str(round(lerp(int(c), max(int(c), b), head_back(px, py, hd))))
                line += c
                continue
            if torso[y][x]:
                x0, x1 = spans[y]
                fv = (y - top) / max(1, bot - top)
                t = coat((x - x0) / max(1, x1 - x0), fv, edge(torso, x, y), x, y)
                line += str(t)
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
            # the legs are darker than the coat (as in the photo), darkest at the feet;
            # the far pair darker still so it reads as behind
            line += str(max(0, round(0.6 - 0.8 * t) - dark - 1))
        rows.append(line)
    return rows


def leg_chain_to(kind, rt, toe, du):
    """A planted leg from root `rt` to `toe`, the joints solved for the new root."""
    leg = FORE if kind == "f" else HIND
    if kind == "f":
        wrist = (toe[0] + leg["foot"], toe[1] - 2.5)
        elbow = ik(rt, wrist, *leg["len"], bend=+1)
        return [rt, elbow, wrist, toe], leg["r"]
    hock = (toe[0] + leg["foot"] * 0.9, toe[1] - 3.5)
    knee = ik(rt, hock, *leg["len"], bend=-1)
    return [rt, knee, hock, toe], leg["r"]


def trim(rows):
    ys = [y for y, r in enumerate(rows) if r.strip(".")]
    xs = [x for r in rows for x, c in enumerate(r) if c != "."]
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    return [r[x0:x1 + 1] for r in rows[y0:y1 + 1]], U0 + x0, V0 + y0


def entry(key, rows, hd):
    rows, u0, v0 = trim(rows)
    a, k, ax, ay = (round(x, 3) for x in hd)
    out = [f"    Tpl {{ key: {key}, head: ({a}, {k}, {k}, {ax}, {ay}), "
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
    """Replace the standing rest, walk and sit/stand in-between entries in
    capybara_frames.rs."""
    src = open(FRAMES).read()
    for key, text in entries:
        here = f"    Tpl {{ key: {key},"
        if here not in src:
            # a frame not drawn before: kept in key order, ahead of the first larger key
            keys = re.findall(r"    Tpl \{ key: (\([^)]*\)),", src)
            later = [k for k in keys if k > key]
            i = src.index(f"    Tpl {{ key: {later[0]},") if later else src.rindex("];")
            src = src[:i] + text + "\n" + src[i:]
            continue
        i = src.index(here)
        j = src.index("    ] },\n", i) + len("    ] },\n")
        src = src[:i] + text + "\n" + src[j:]
    open(FRAMES, "w").write(src)


def main(argv):
    out_dir = argv[argv.index("--ppm") + 1] if "--ppm" in argv else None
    frames = [("(1, 1, 0, -1, 0, false, false, false)", None, 0)]
    for k in range(8):
        ph = {n: PHASE[n] + k / 8 for n in PHASE}
        frames.append((f"(1, 1, 0, {k}, 0, false, false, false)", ph, 2 if k in (2, 6) else 0))
    # sitting down (stand -> sit, quarter q) and getting up (sit -> stand); lying down
    # (stand -> lie) and getting up (lie -> stand)
    entries = []
    for i, (key, ph, lift) in enumerate(frames):
        rows = frame(ph, lift)
        entries.append((key, entry(key, rows, (HEAD_A, HEAD_K, HEAD_AT[0], HEAD_AT[1] - lift))))
        if out_dir:
            ppm(os.path.join(out_dir, f"walk{i}.ppm"), rows)
    for q in (1, 2, 3):
        for target, a in (("sit", 0), ("lie", 2)):
            # steps picked so each change (rump first, see LIE_LAG) stays under 40%
            fq = {"sit": [0, 0.25, 0.5, 0.75, 1], "lie": [0, 0.32, 0.52, 0.745, 1]}[target]
            for key, f in ((f"(1, {a}, {q}, -1, 0, false, false, false)", fq[q]),
                           (f"({a}, 1, {q}, -1, 0, false, false, false)", fq[4 - q])):
                rows, hd = change_frame(target, f)
                entries.append((key, entry(key, rows, hd)))
                if out_dir:
                    ppm(os.path.join(out_dir, f"{target}{key[1]}{key[4]}{q}.ppm"), rows)
    if "--splice" in argv:
        splice(entries)
    else:
        print("\n".join(e for _, e in entries))


main(sys.argv[1:])
