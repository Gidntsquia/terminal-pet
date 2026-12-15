"""Every pose of the capybara and the in-betweens from one to the next."""
import math
import re
from functools import cache

import numpy as np

from base import GROUND, SEAT_TOP, TH
from head import HEAD_PIVOT, HEAD_STAND_A, HEAD_STAND_AT, HEAD_WALK_A, NOSTRIL
from barrel import BARREL_LEN, BARREL_U0, SPINE_V, profile
from legs import (
    FORE_LEN, FORE_S, HEAD_DROP, HIND_META, HIND_S, HIND_TOE, HIP, LEG_DL, Leg, Pose, SHOULDER,
    THIGH_DL, alpha_of, from_world, leg_world, rest_pose, spine, to_world,
)
from drawing import barrel_points, resolve, tuck_of
from legs_posed import FAR_DX, FORE_TOE, FORE_X, HIND_X, four, hip_of, ik, shoulder_of


@cache
def stand_bones(hind):
    leg = next(g for g in stand().legs if g.hind == hind and g.near)
    return [math.dist(a, b) for a, b in zip(leg.pts, leg.pts[1:])]


def true_bones(hind, pts):
    out = [pts[0]]
    for a, b, n in zip(pts, pts[1:], stand_bones(hind)):
        d = [y - x for x, y in zip(a, b)]
        k = n / max(math.hypot(*d), 1e-6)
        out.append(tuple(o + k * e for o, e in zip(out[-1], d)))
    return out


def leg_rest(hind, near, pts, dls=None):
    s = HIND_S if hind else FORE_S
    side = 1 if near else -1
    dls = dls or [LEG_DL] * len(pts)
    pts = [(*from_world(rest_pose(), s, q), side * d) for q, d in zip(pts, dls)]
    return Leg(hind, near, true_bones(hind, pts))


def leg_pose(p, hind, near, pts, dls=None, fur=None):
    s = HIND_S if hind else FORE_S
    side = 1 if near else -1
    dls = dls or [LEG_DL] * len(pts)
    body = [(*from_world(p, s, q), side * d) for q, d in zip(pts, dls)]
    return Leg(hind, near, true_bones(hind, body), furred=fur)


K = lambda a, b, q=0, w=-1, st=0, kick=False, down=0, chin=False: (
    a, b, q, w, st, kick, down, chin)


def stand():
    p = Pose("stand", K(1, 1))
    p.legs = four(p, (FORE_X, FORE_X + FAR_DX), (HIND_X, HIND_X + FAR_DX))
    return p


WALK_A = 19.0
WALK_DUTY = 0.75
WALK_PHASE = {"LH": 0.0, "LF": 0.25, "RH": 0.5, "RF": 0.75}
WALK_N = 16
STRIDE = 2 * WALK_A / WALK_DUTY
WALK_LIFT = (11.0, 11.0)
WALK_AH = 12.0


def foot_at(ph):
    ph %= 1.0
    if ph < WALK_DUTY:
        return WALK_A - 2 * WALK_A * ph / WALK_DUTY, 0.0
    q = (ph - WALK_DUTY) / (1 - WALK_DUTY)
    return -WALK_A + 2 * WALK_A * q, math.sin(math.pi * q)


def walk(i):
    p = Pose(f"walk{i}", K(1, 1, 0, i))
    ph = (i + 1) / WALK_N
    f = {k: foot_at(ph - v) for k, v in WALK_PHASE.items()}
    reach = max(f["LF"][0] * (f["LF"][1] == 0), f["RF"][0] * (f["RF"][1] == 0))
    p.head_a = HEAD_WALK_A + 0.04 * (reach > WALK_A * 0.6)
    under = min(abs(f["LH"][0]) if f["LH"][1] == 0 else 99,
                abs(f["RH"][0]) if f["RH"][1] == 0 else 99)
    p.anchor = (BARREL_U0, SPINE_V - (0.8 if under < 0.3 * WALK_A else 0.0))
    p.legs = four(
        p,
        (FORE_X - f["LF"][0], FORE_X + FAR_DX - f["RF"][0]),
        (HIND_X - f["LH"][0] * WALK_AH / WALK_A, HIND_X + FAR_DX - f["RH"][0] * WALK_AH / WALK_A),
        (WALK_LIFT[0] * f["LF"][1], WALK_LIFT[0] * f["RF"][1]),
        (WALK_LIFT[1] * f["LH"][1], WALK_LIFT[1] * f["RH"][1]),
    )
    return p


def graze():
    p = Pose("graze", K(1, 1, down=3))
    p.knots = [(0.0, -0.42), (22.0, -0.10), (45.0, 0.0), (BARREL_LEN, 0.0)]
    P, _, _, _ = spine(p)
    p.anchor = (BARREL_U0 + 2.0, SPINE_V + (SPINE_V - P[-1][1]) + 1.0)
    p.head_a = HEAD_STAND_A + GRAZE_HEAD_A
    p.head_off = (GRAZE_HEAD_OFF[0], GRAZE_HEAD_OFF[1] - HEAD_DROP)
    p.head_ground = True
    p.legs = four(p, (FORE_X - 2, FORE_X + 10), (HIND_X - 2, HIND_X + 9))
    return p


GRAZE_HEAD_A = 0.95
GRAZE_HEAD_OFF = (-2.0, 6.3)
STRETCH_DROP = (0.0, 3.0, 6.0)
STRETCH_REACH = (0.0, 1.0, 2.0)
STRETCH_FAR = (0.0, 22.0, 29.0)
STRETCH_LIFT = (0.0, 1.0, 2.0)
STRETCH_HEAD = ((0.0, 0.0), (-5.0, 1.0), (-9.0, 2.0))
STRETCH_HEAD_A = (0.0, 0.02, 0.04)
STRETCH_BEND = 0.5


def fore_bow(p, near, reach):
    sh = shoulder_of(p)
    wrist = (sh[0] - reach, GROUND - 3.2)
    elbow = ik(sh, wrist, *FORE_LEN, -1)
    toe = (wrist[0] - FORE_TOE, GROUND - 2.8)
    return leg_world(p, False, near, [sh, elbow, wrist, toe])


def stretch(k):
    p = Pose(f"stretch{k}", K(1, 1, st=2 * k))
    drop, reach, lift = STRETCH_DROP[k], STRETCH_REACH[k], STRETCH_LIFT[k]

    def bend(d):
        b = STRETCH_BEND * k
        p.knots = [(0.0, 0.14 * b + d), (30.0, -0.02 * b + d), (60.0, -0.12 * b + d),
                   (90.0, -0.10 * b + d), (BARREL_LEN, 0.06 * b + 0.3 * d)]
        p.anchor = (BARREL_U0, SPINE_V)
        dv = HIP[1] - lift - hip_of(p)[1]
        p.anchor = (BARREL_U0 - 0.7 * k, SPINE_V + dv)
        return shoulder_of(p)[1] - (SHOULDER[1] + drop)

    lo, hi = -1.2, 0.0
    for _ in range(40):
        mid = 0.5 * (lo + hi)
        if bend(mid) > 0:
            lo = mid
        else:
            hi = mid
    bend(0.5 * (lo + hi))
    p.head_a = HEAD_WALK_A + STRETCH_HEAD_A[k]
    p.head_off = STRETCH_HEAD[k]
    hind = four(p, (FORE_X, FORE_X + FAR_DX), (HIND_X + 1.0 * k, HIND_X + 1.0 * k + FAR_DX))
    if k == 0:
        p.legs = hind
    else:
        p.legs = [fore_bow(p, False, STRETCH_FAR[k]), hind[1],
                  fore_bow(p, True, reach), hind[3]]
    return p


def leg_screen(p, hind, near, offs, fur=5):
    s = HIND_S if hind else FORE_S
    dt0, dh0 = from_world(rest_pose(), s, HIP if hind else SHOULDER)
    dl0 = LEG_DL if near else -LEG_DL
    c, si = math.cos(p.roll), math.sin(p.roll)
    pts = [(dt0, dh0, dl0)] + [(dt0 + a, dh0 + u * c - z * si, dl0 + u * si + z * c)
                               for a, u, z in offs]
    return Leg(hind, near, true_bones(hind, pts), furred=fur)


def lie():
    p = Pose("lie", K(2, 2))
    p.knots = LIE_KNOTS
    p.depth_k = LIE_DEPTH_K
    p.len_k = LIE_LEN_K
    p.tuck, p.tuck_at = LIE_TUCK
    if LIE_LIFT[0]:
        p.tuck_s = tuck_of(p) + LIE_LIFT[0] * np.interp(profile().s, LIE_LIFT[1], [0.0, 1.0, 1.0, 0.0])
    p.ground, p.sink, p.clamp = True, LIE_SINK, True
    p.head_a = LIE_HEAD_A
    p.head_off = LIE_HEAD_OFF
    p.head_ground = True
    p.head_sink = LIE_HEAD_SINK
    p.scruff = LIE_SCRUFF
    resolve(p)
    sh, hip = shoulder_of(p), hip_of(p)
    g = GROUND
    p.legs = [
        leg_pose(p, False, False, [sh, (sh[0] + 14, g - 4), (sh[0] - 3, g - 3), (sh[0] - 7, g - 2.5)],
                 fur=5),
        leg_pose(p, True, False, [hip, (hip[0] - 14, g - 4), (hip[0] + 4, g - 3.5), (hip[0] - 4, g - 2.5),
                                  (hip[0] - 8, g - 2.5)], fur=5),
        leg_pose(p, False, True, [sh, LIE_ELBOW, LIE_WRIST, LIE_TOE], dls=[LEG_DL, 15, 19, 19]),
        leg_pose(p, True, True, [hip, lie_knee(hip), LIE_HOCK,
                                 (LIE_HOCK[0] - HIND_META, GROUND - 3.3),
                                 (LIE_HOCK[0] - HIND_META - HIND_TOE, GROUND - 3.0)],
                 dls=[THIGH_DL, 20.0, 26.0, 26.0, 26.0]),
    ]
    fore, hind = p.legs[2], p.legs[3]
    if LIE_HIND_R:
        p.legs[1].r_list = hind.r_list = LIE_HIND_R
    fore.band_list = LIE_FORE_BANDS
    hind.band_list = LIE_HIND_BANDS
    hind.rim = LIE_HIND_RIM
    return p


LIE_KNOTS = [(0.0, -0.62), (20.0, -0.30), (40.0, -0.06), (55.0, 0.10), (75.0, 0.40),
             (BARREL_LEN, 1.1)]
LIE_DEPTH_K = 0.97
LIE_LEN_K = 0.945
LIE_SINK = 5.0
LIE_HEAD_A = HEAD_STAND_A + 0.2
LIE_HEAD_SINK = 3.0
LIE_HEAD_OFF = (-2.0, 0.0)
LIE_SCRUFF = -3.0
LIE_ELBOW = (50.0, GROUND - 5.5)
LIE_WRIST = (36.0, GROUND - 4.0)
LIE_TOE = (28.0, GROUND - 3.4)


def lie_knee(hip):
    return min((ik(hip, LIE_HOCK, *stand_bones(True)[:2], sd) for sd in (1, -1)), key=lambda q: q[0])


LIE_LIFT = (0.0, (40.0, 52.0, 80.0, 92.0))
LIE_HIND_R = [11.0, 6.0, 3.8, 3.4, 2.6]
LIE_HOCK = (105.0, GROUND - 3.6)
LIE_TUCK = (-0.6, (-30.0, 6.0, 38.0))
LIE_FORE_BANDS = [(5.0, 4.6), (4.4, 3.4), (2.8, 2.0)]
LIE_HIND_BANDS = [(4.2, 4.0), (4.0, 3.4), (2.2, 1.6), (1.6, 1.2)]
LIE_HIND_RIM = 0.0
ROLL_TIP, ROLL_SIDE, ROLL_BACK, ROLL_TIPBACK = 0.85, 1.5, math.pi, 1.2
ROLL_FRONT = {False: [(4.6, 4.2), (3.6, 2.2), (1.2, 0.8)],
              True: [(4.8, 4.4), (3.8, 2.4), (1.2, 0.8), (0.9, 0.7)]}
ROLL_BACKS = {False: [(3.2, 2.8), (2.4, 1.2), (0.6, 0.4)],
              True: [(3.4, 3.0), (2.4, 1.2), (0.6, 0.4), (0.5, 0.4)]}
ROLL_R = {False: [10.0, 6.2, 3.9, 4.3], True: [13.0, 8.0, 4.3, 3.6, 3.9]}
FLOP_FORESHORTEN = (0.8, 1.2)


def sleg(p, hind, near, offs, front):
    leg = leg_screen(p, hind, near, offs, fur=None)
    leg.band_list = list((ROLL_FRONT if front else ROLL_BACKS)[hind])
    leg.r_list = list(ROLL_R[hind])
    return leg


FLOP_HEAD_ROLL = 3.04
FLOP_TIP_HEAD = (0.9, 2.4, 2.1)
FLOP_TIP_PITCH = (-0.12, -0.3, -0.3)
TIP_LEGS = ([(-2, 1, -4), (-1, 3, -6), (-5, 3, -6)],
            [(-4, 1, -4), (0, 3, -6), (-6, 4, -6), (-9, 4, -6)],
            [(-3, 4, 12), (-1, 9, 14), (-5, 10, 14)],
            [(-8, 4, 10), (-4, 10, 12), (-10, 12, 12), (-13, 12, 12)])
SIDE_LEGS = ([(-2, 2, -4), (-1, 4, -6), (-5, 4, -6)],
             [(-3, 2, -4), (1, 4, -6), (-6, 5, -6), (-9, 5, -6)],
             [(-3, 7, 12), (-1, 13, 14), (-5, 14, 14)],
             [(-9, 6, 10), (-5, 13, 12), (-12, 15, 12), (-15, 15, 12)])
TIPBACK_LEGS = ([(-2, 1, -4), (-1, 3, -6), (-5, 3, -6)],
                [(-3, 1, -4), (1, 3, -6), (-5, 4, -6), (-8, 4, -6)],
                [(-3, 5, 12), (-1, 10, 14), (-5, 11, 14)],
                [(-8, 5, 10), (-4, 11, 12), (-10, 13, 12), (-13, 13, 12)])


def flop_legs(p, ff, fh, nf, nh):
    ku, kz = FLOP_FORESHORTEN
    f = lambda offs: [(a, u * ku, z * kz) for a, u, z in offs]
    p.legs = [sleg(p, False, False, f(ff), False), sleg(p, True, False, f(fh), False),
              sleg(p, False, True, f(nf), True), sleg(p, True, True, f(nh), True)]


def tip():
    p = Pose("tip", K(2, 4, 2))
    p.roll = ROLL_TIP
    p.ground, p.sink, p.clamp = True, 2.0, True
    p.head_a, p.head_off, p.head_ground = HEAD_STAND_A + FLOP_TIP_PITCH[0], (5.0, -1.0), True
    p.head_roll = FLOP_TIP_HEAD[0]
    flop_legs(p, *TIP_LEGS)
    return p


def side():
    p = Pose("side", K(2, 4, 4))
    p.roll = ROLL_SIDE
    p.ground, p.sink, p.clamp = True, 1.0, True
    p.head_a, p.head_off, p.head_ground = HEAD_STAND_A + FLOP_TIP_PITCH[1], (6.0, -2.0), True
    p.head_roll = FLOP_TIP_HEAD[1]
    flop_legs(p, *SIDE_LEGS)
    return p


BACK_KNOTS = [(0.0, -0.06), (45.0, -0.01), (75.0, 0.02), (BARREL_LEN, 0.10)]
BACK_LEGS = ([(4, 8, -2), (3, 16, -4), (-2, 17, -4)],
             [(-10, 3, -4), (-5, 10, -6), (-12, 11, -6), (-15, 11, -6)],
             [(0, 8, 10), (-2, 16, 12), (-8, 17, 12)],
             [(-8, 4, 8), (-2, 11, 8), (-9, 12, 8), (-12, 12, 8)])


def on_back(kick=False):
    p = Pose("kick" if kick else "back", K(4, 4, kick=kick))
    p.roll = ROLL_BACK
    p.knots = list(BACK_KNOTS)
    p.ground, p.sink, p.clamp = True, 2.0, True
    p.head_roll, p.head_a = FLOP_HEAD_ROLL, HEAD_STAND_A - 0.35
    p.head_off = (6.0, -2.0)
    p.head_ground = True
    if kick:
        flop_legs(p, [(4, 8, -2), (5, 16, -4), (1, 18, -4)],
                  [(-8, 4, -4), (-2, 12, -6), (-8, 15, -6), (-11, 16, -6)],
                  [(-4, 9, 10), (-9, 15, 12), (-14, 16, 12)],
                  [(-6, 6, 8), (-1, 13, 8), (-7, 16, 8), (-10, 17, 8)])
    else:
        flop_legs(p, *BACK_LEGS)
    return p


def tip_back():
    p = Pose("tipback", K(4, 2, 2))
    p.roll = ROLL_TIPBACK
    p.ground, p.sink, p.clamp = True, 1.0, True
    p.head_a, p.head_off, p.head_ground = HEAD_STAND_A + FLOP_TIP_PITCH[2], (5.5, -1.5), True
    p.head_roll = FLOP_TIP_HEAD[2]
    flop_legs(p, *TIPBACK_LEGS)
    return p


SEAT_KNOTS = [(0.0, 1.611), (15.0, 0.352), (40.0, 1.269), (70.0, 1.45), (BARREL_LEN, 2.232)]
SEAT_LEN_K = 0.562
SEAT_DEPTH_K = 1.493
SEAT_TUCK = (0.15, (25.0, 45.0, 70.0))
SEAT_HEAD_A = -0.14
SEAT_AT = 31.4
SEAT_FORE_RIM = 1.2
SEAT_FORE = (26.5, 70.0)
SEAT_THROAT = (3.0, 1.3, 16.0)
SEAT_FORE_R = [4.6, 3.0, 2.5, 2.6]
SEAT_FAR = 0.0
SEAT_FAR_HIND = 0.0
SEAT_HIP_W = (66.0, 68.0)
SEAT_KNEE = (41.5, 85.0)
SEAT_HOCK = 60.0
SEAT_SOLE = 1.45
SEAT_THIGH_DL = 30.0
SEAT_RIM = 1.6
SEAT_HIND_BANDS = [(4.2, 3.9), (3.9, 3.5), (1.4, 1.0), (1.0, 0.6), (0.6, 0.4)]


def seated():
    p = Pose("seated", K(0, 0))
    p.knots = SEAT_KNOTS
    p.len_k = SEAT_LEN_K
    p.depth_k = SEAT_DEPTH_K
    p.tuck, p.tuck_at = SEAT_TUCK
    p.anchor = (0.0, 0.0)
    _, v, _, _ = barrel_points(p)
    p.anchor = (SEAT_AT, GROUND - 0.01 - v.max())
    p.head_hp = (SEAT_HEAD_A, 1.0, 1.0, float(HEAD_PIVOT[0]), float(HEAD_PIVOT[1] + SEAT_TOP))
    p.scruff = 0.0
    p.clamp = True
    p.throat = SEAT_THROAT
    sh = shoulder_of(p)
    hip = SEAT_HIP_W
    legs = []
    for near in (False, True):
        dx = 0.0 if near else SEAT_FAR
        fx = SEAT_FORE[0] + dx
        top = (sh[0] + dx, sh[1])
        elbow = (fx + 2.0, SEAT_FORE[1])
        wrist = (fx, GROUND - 3.2)
        fore = leg_world(p, False, near, [top, elbow, wrist, (fx - FORE_TOE, GROUND - 2.8)])
        fore.r_list = list(SEAT_FORE_R)
        if near:
            fore.rim = SEAT_FORE_RIM
        fore.band_list = ([(4.6, 4.3), (4.2, 3.2), (2.2, 1.0)] if near
                          else [(4.3, 4.0), (3.8, 2.8), (1.9, 0.8)])
        legs.append(fore)
        hdx = dx * SEAT_FAR_HIND
        knee = (SEAT_KNEE[0] + hdx, SEAT_KNEE[1])
        hock = (SEAT_HOCK + hdx, GROUND - 3.4)
        ball = (hock[0] - HIND_META * SEAT_SOLE, GROUND - 3.1)
        toe = (ball[0] - HIND_TOE * SEAT_SOLE, GROUND - 2.8)
        leg = leg_world(p, True, near, [hip, knee, hock, ball, toe],
                        dls=[SEAT_THIGH_DL, SEAT_THIGH_DL, 36.0, 36.0, 36.0] if near
                        else [LEG_DL, 16.0, 22.0, 23.0, 23.0])
        if near:
            leg.rim = SEAT_RIM
            leg.band_list = list(SEAT_HIND_BANDS)
        legs.append(leg)
    p.legs = legs
    return p


SOAK_KNOTS = [(0.0, 0.35), (16.0, 0.5), (36.0, 0.7), (BARREL_LEN, 1.0)]
SOAK_BACK = 9.0
SOAK_HEAD_A = HEAD_STAND_A - 0.04
SOAK_NOSE = 4.5


def soak():
    p = Pose("soak", K(3, 3))
    p.knots = list(SOAK_KNOTS)
    p.anchor = (BARREL_U0, 0.0)
    p.below = True
    _, v, _, _ = barrel_points(p)
    p.anchor = (BARREL_U0, TH - SOAK_BACK - v.min())
    p.head_a = SOAK_HEAD_A
    s_, c_ = math.sin(SOAK_HEAD_A), math.cos(SOAK_HEAD_A)
    du, dv = NOSTRIL[0] + 0.5 - HEAD_PIVOT[0], NOSTRIL[1] + 0.5 - HEAD_PIVOT[1]
    p.head_at = (HEAD_STAND_AT[0] - 2.0, TH - SOAK_NOSE - (-s_ * du + c_ * dv))
    p.legs = [
        leg_rest(False, False, [SHOULDER, (50, 68), (44, 82), (39, 84)]),
        leg_rest(True, False, [HIP, (112, 66), (126, 76), (131, 80), (136, 82)]),
        leg_rest(False, True, [SHOULDER, (42, 66), (34, 78), (29, 80)]),
        leg_rest(True, True, [HIP, (110, 66), (120, 80), (122, 86), (126, 90)]),
    ]
    return p


def blend(name, key, a, b, f, front=None, rear=None, head=None):
    (pa, ha), (pb, hb) = resolve(a), resolve(b)
    fr = f if front is None else front
    rr = f if rear is None else rear
    p = Pose(name, key)
    lerp1 = lambda x, y, t: x + (y - x) * t
    p.alpha = lerp1(alpha_of(pa), alpha_of(pb), f if rear is None else fr)
    p.len_k = lerp1(pa.len_k, pb.len_k, f)
    p.depth_k = lerp1(pa.depth_k, pb.depth_k, f)
    p.tuck_s = lerp1(tuck_of(pa), tuck_of(pb), f)
    p.anchor = (lerp1(pa.anchor[0], pb.anchor[0], fr), lerp1(pa.anchor[1], pb.anchor[1], fr))
    if rr != fr:
        drop = (pb.anchor[1] - pa.anchor[1]) * (rr - fr)
        p.alpha = p.alpha + math.atan2(drop, BARREL_LEN * p.len_k)
    p.roll = lerp1(pa.roll, pb.roll, f)
    p.scruff = lerp1(pa.scruff, pb.scruff, fr if head is None else head)
    p.head_hp = tuple(lerp1(x, y, fr if head is None else head) for x, y in zip(ha, hb))
    hk = fr if head is None else head
    ta, tb = pa.throat, pb.throat
    if ta is not None or tb is not None:
        t = ta if ta is not None else tb
        w = (1.0 - hk) if ta is not None else hk
        p.throat = (t[0], t[1], t[2], w)
    p.legs = []
    for la, lb in zip(pa.legs, pb.legs):
        k = rr if la.hind else fr
        pts = [tuple(lerp1(x, y, k) for x, y in zip(qa, qb)) for qa, qb in zip(la.pts, lb.pts)]
        if pa.roll == 0.0 and pb.roll == 0.0:
            lens = [lerp1(math.dist(a1, a2), math.dist(b1, b2), k)
                    for a1, a2, b1, b2 in zip(la.pts, la.pts[1:], lb.pts, lb.pts[1:])]
            pts = planted(pa, pb, p, la, lb, k, pts, lens)
            bones = sized_bones(pts, lens)
        else:
            bones = true_bones(la.hind, pts)
        leg = Leg(la.hind, la.near, bones, furred=(lb if k >= 0.5 else la).furred)
        if la.r_list is not None or lb.r_list is not None:
            leg.r_list = [lerp1(x, y, k) for x, y in zip(la.radii, lb.radii)]
        ba, bb = la.bands, lb.bands
        leg.band_list = [tuple(lerp1(x, y, k) for x, y in zip(qa, qb)) for qa, qb in zip(ba, bb)]
        leg.rim = lerp1(la.rim, lb.rim, k)
        p.legs.append(leg)
    p.clamp = True
    return p


HOCK_PATH = "line"


def sized_bones(pts, lens):
    out = [pts[0]]
    for a, b, n in zip(pts, pts[1:], lens):
        d = [y - x for x, y in zip(a, b)]
        q = n / max(math.hypot(*d), 1e-6)
        out.append(tuple(o + q * e for o, e in zip(out[-1], d)))
    return out


def planted(pa, pb, p, la, lb, k, pts, lens=None):
    s = HIND_S if la.hind else FORE_S
    wa, wb = to_world(pa, s, la.pts), to_world(pb, s, lb.pts)
    ((tu, tv, _),) = to_world(p, s, [pts[0]])
    w = [(tu + (qa[0] - wa[0][0]) + ((qb[0] - wb[0][0]) - (qa[0] - wa[0][0])) * k,
          qa[1] + (qb[1] - qa[1]) * k, qa[2] + (qb[2] - qa[2]) * k)
         for qa, qb in zip(wa, wb)]
    bones = stand_bones(la.hind) if lens is None else lens
    dl = [q[2] for q in pts]
    l1 = math.sqrt(max(bones[0] ** 2 - (dl[1] - dl[0]) ** 2, 1.0))
    l2 = math.sqrt(max(bones[1] ** 2 - (dl[2] - dl[1]) ** 2, 1.0))
    low = (w[2][0], w[2][1])
    d = math.dist((tu, tv), low)
    if d > l1 + l2 - 0.05:
        q = (l1 + l2 - 0.05) / d
        nu, nv = tu + (low[0] - tu) * q, tv + (low[1] - tv) * q
        du, dv = nu - low[0], nv - low[1]
        w = w[:2] + [(x + du, y + dv, z) for x, y, z in w[2:]]
        low = (nu, nv)
    mid = min((ik((tu, tv), low, l1, l2, sd) for sd in (+1, -1)),
              key=lambda q: math.dist(q, w[1][:2]))
    side = lambda t, lo, m: math.copysign(1.0, (lo[0] - t[0]) * (m[1] - t[1]) - (lo[1] - t[1]) * (m[0] - t[0]))
    sa, sb = side(wa[0], wa[2], wa[1]), side(wb[0], wb[2], wb[1])
    if sa == sb:
        for sd in (+1, -1):
            q = ik((tu, tv), low, l1, l2, sd)
            if side((tu, tv), low, q) == sa:
                mid = q
                break
    if True:
        def ang(q0, q1):
            return math.atan2(q1[1] - q0[1], q1[0] - q0[0])

        def turn(x, y):
            y = x + (y - x + math.pi) % (2 * math.pi) - math.pi
            return x + (y - x) * k

        al = turn(ang(wa[0], wa[2]), ang(wb[0], wb[2]))
        da, db = math.dist(wa[0][:2], wa[2][:2]), math.dist(wb[0][:2], wb[2][:2])
        dist = da + (db - da) * k
        if math.sin(al) > 0.25:
            dist = (w[2][1] - tv) / math.sin(al)
        dist = min(max(dist, abs(l1 - l2) + 0.5), l1 + l2 - 0.05)
        low = (tu + dist * math.cos(al), tv + dist * math.sin(al))
        if HOCK_PATH == "line":
            low = (w[2][0], w[2][1])
            dd = math.dist((tu, tv), low)
            if dd > l1 + l2 - 0.05:
                q = (l1 + l2 - 0.05) / dd
                low = (tu + (low[0] - tu) * q, tv + (low[1] - tv) * q)
        th = turn(ang(wa[0], wa[1]), ang(wb[0], wb[1]))
        fk = (tu + l1 * math.cos(th), tv + l1 * math.sin(th))
        two = [ik((tu, tv), low, l1, l2, sd) for sd in (+1, -1)]
        if sa == sb:
            mid = next((q for q in two if side((tu, tv), low, q) == sa), two[0])
        else:
            mid = min(two, key=lambda q: math.dist(q, fk))
        out = [pts[0], (*from_world(p, s, mid), dl[1]), (*from_world(p, s, low), dl[2])]
        u, v = low
        for i in range(2, len(wa) - 1):
            g = turn(ang(wa[i], wa[i + 1]), ang(wb[i], wb[i + 1]))
            na, nb = math.dist(wa[i][:2], wa[i + 1][:2]), math.dist(wb[i][:2], wb[i + 1][:2])
            n = na + (nb - na) * k
            u, v = u + n * math.cos(g), v + n * math.sin(g)
            out.append((*from_world(p, s, (u, v)), dl[i + 1]))
        return out
    out = [pts[0]]
    for i, (u, v) in enumerate([mid] + [(x, y) for x, y, _ in w[2:]], start=1):
        out.append((*from_world(p, s, (u, v)), dl[i]))
    return out


_LIE3 = ((0.54, 0.0, 0.0), (0.92, 0.3, 0.3), (1.0, 0.64, 0.52))
_SIT3 = (0.26, 0.55, 0.84)


def _seven(a, b, c):
    half = lambda x, y: tuple((p + q) / 2 for p, q in zip(x, y)) if isinstance(x, tuple) else (x + y) / 2
    lo, hi = ((0.0,) * 3, (1.0,) * 3) if isinstance(a, tuple) else (0.0, 1.0)
    return (half(lo, a), a, half(a, b), b, half(b, c), c, half(c, hi))


LIE_STEPS = _seven(*_LIE3)
SIT_STEPS = _seven(*_SIT3)
SIL_STEPS = 7


def changes():
    out = []
    ends = {0: seated, 1: stand, 2: lie}
    n = SIL_STEPS
    for x, y in ((0, 1), (1, 0), (0, 2), (2, 0), (1, 2), (2, 1)):
        for q in range(1, n + 1):
            f = q / 8
            front = rear = None
            head = None
            if (x, y, q) == (0, 2, 5):
                f = 0.66
            elif (x, y, q) == (2, 0, 3):
                f = 0.34
            if (x, y) == (0, 1):
                f = SIT_STEPS[q - 1]
            elif (x, y) == (1, 0):
                f = 1.0 - SIT_STEPS[n - q]
            if (x, y) == (1, 2):
                rear, front, head = LIE_STEPS[q - 1]
            elif (x, y) == (2, 1):
                rear, front, head = (1.0 - v for v in LIE_STEPS[n - q])
            out.append(blend(f"{x}to{y}q{q}", K(x, y, q), ends[x](), ends[y](), f, front, rear,
                             head))
    return out


def near_hip_u(p):
    leg = next(g for g in p.legs if g.hind and g.near)
    ((u, _, _),) = to_world(p, leg.s, [leg.pts[0]])
    return u


@cache
def settled_hip_u(end):
    pose = (seated, stand, lie)[end]()
    return near_hip_u(resolve(pose)[0])


def change_shift(p):
    m = re.fullmatch(r"([012])to([012])q(\d)", p.name)
    if not m:
        return 0
    x, y, q = int(m.group(1)), int(m.group(2)), int(m.group(3))
    k = q / (SIL_STEPS + 1)
    want = settled_hip_u(x) + (settled_hip_u(y) - settled_hip_u(x)) * k
    return int(round(want - near_hip_u(resolve(p)[0])))


def stand_chin():
    p = stand()
    p.name, p.key = "standchin", K(1, 1, chin=True)
    p.head_a = HEAD_WALK_A - 0.34
    p.head_off = (1.0, -3.5)
    return p


def lie_chin():
    p = lie()
    p.name, p.key = "liechin", K(2, 2, chin=True)
    p.head_a = LIE_HEAD_A - 0.42
    p.head_off = (LIE_HEAD_OFF[0] + 1.0, LIE_HEAD_OFF[1] - 6.0)
    p.head_ground = False
    p.head_sink = 0.0
    return p


def tweens():
    out = []
    for q in (1, 2):
        out.append(blend(f"graze{q}", K(1, 1, down=q), stand(), graze(), q / 3))
    out.append(blend("stretch_a", K(1, 1, st=1), stand(), stretch(1), 0.5))
    out.append(blend("stretch_b", K(1, 1, st=3), stretch(1), stretch(2), 0.5))
    for q, f in ((1, WADE_TWEEN[0]), (2, WADE_TWEEN[1])):
        p = blend(f"wade{q}", K(1, 3, q), stand(), soak(), f)
        p.clamp, p.below = False, True
        out.append(p)
    roll = [("roll_a", K(2, 4, 1), lie, tip), ("roll_b", K(2, 4, 3), tip, side),
            ("roll_c", K(2, 4, 5), side, on_back), ("roll_d", K(4, 4, 1), on_back, lambda: on_back(True)),
            ("roll_e", K(4, 2, 1), lambda: on_back(True), tip_back), ("roll_f", K(4, 2, 3), tip_back, lie)]
    for name, key, a, b in roll:
        out.append(blend(name, key, a(), b(), 0.5))
    return out


WADE_TWEEN = (0.93, 0.96)


def poses():
    out = [stand()] + [walk(i) for i in range(WALK_N)]
    out += [lie(), tip(), side(), on_back(), on_back(True), tip_back()]
    out += [seated(), graze(), stretch(1), stretch(2), soak()]
    out += [stand_chin(), lie_chin()]
    return out
