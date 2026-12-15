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
    leg = next(each for each in stand().legs if each.hind == hind and each.near)
    return [math.dist(start, end) for start, end in zip(leg.pts, leg.pts[1:])]


def true_bones(hind, pts):
    out = [pts[0]]
    for start, end, length in zip(pts, pts[1:], stand_bones(hind)):
        delta = [y - x for x, y in zip(start, end)]
        scale = length / max(math.hypot(*delta), 1e-6)
        out.append(tuple(base + scale * part for base, part in zip(out[-1], delta)))
    return out


def leg_rest(hind, near, pts, dls=None):
    station = HIND_S if hind else FORE_S
    side = 1 if near else -1
    dls = dls or [LEG_DL] * len(pts)
    pts = [(*from_world(rest_pose(), station, point), side * lateral) for point, lateral in zip(pts, dls)]
    return Leg(hind, near, true_bones(hind, pts))


def leg_pose(pose, hind, near, pts, dls=None, fur=None):
    station = HIND_S if hind else FORE_S
    side = 1 if near else -1
    dls = dls or [LEG_DL] * len(pts)
    body = [(*from_world(pose, station, point), side * lateral) for point, lateral in zip(pts, dls)]
    return Leg(hind, near, true_bones(hind, body), furred=fur)


def pose_key(shape, legs, step=0, walk=-1, st=0, kick=False, down=0, chin=False):
    return (shape, legs, step, walk, st, kick, down, chin)


def stand():
    pose = Pose("stand", pose_key(1, 1))
    pose.legs = four(pose, (FORE_X, FORE_X + FAR_DX), (HIND_X, HIND_X + FAR_DX))
    return pose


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
    point = (ph - WALK_DUTY) / (1 - WALK_DUTY)
    return -WALK_A + 2 * WALK_A * point, math.sin(math.pi * point)


def walk(i):
    pose = Pose(f"walk{i}", pose_key(1, 1, 0, i))
    ph = (i + 1) / WALK_N
    feet = {which: foot_at(ph - offset) for which, offset in WALK_PHASE.items()}
    reach = max(feet["LF"][0] * (feet["LF"][1] == 0), feet["RF"][0] * (feet["RF"][1] == 0))
    pose.head_a = HEAD_WALK_A + 0.04 * (reach > WALK_A * 0.6)
    under = min(abs(feet["LH"][0]) if feet["LH"][1] == 0 else 99,
                abs(feet["RH"][0]) if feet["RH"][1] == 0 else 99)
    pose.anchor = (BARREL_U0, SPINE_V - (0.8 if under < 0.3 * WALK_A else 0.0))
    pose.legs = four(
        pose,
        (FORE_X - feet["LF"][0], FORE_X + FAR_DX - feet["RF"][0]),
        (HIND_X - feet["LH"][0] * WALK_AH / WALK_A, HIND_X + FAR_DX - feet["RH"][0] * WALK_AH / WALK_A),
        (WALK_LIFT[0] * feet["LF"][1], WALK_LIFT[0] * feet["RF"][1]),
        (WALK_LIFT[1] * feet["LH"][1], WALK_LIFT[1] * feet["RH"][1]),
    )
    return pose


def graze():
    pose = Pose("graze", pose_key(1, 1, down=3))
    pose.knots = [(0.0, -0.42), (22.0, -0.10), (45.0, 0.0), (BARREL_LEN, 0.0)]
    points, _, _, _ = spine(pose)
    pose.anchor = (BARREL_U0 + 2.0, SPINE_V + (SPINE_V - points[-1][1]) + 1.0)
    pose.head_a = HEAD_STAND_A + GRAZE_HEAD_A
    pose.head_off = (GRAZE_HEAD_OFF[0], GRAZE_HEAD_OFF[1] - HEAD_DROP)
    pose.head_ground = True
    pose.legs = four(pose, (FORE_X - 2, FORE_X + 10), (HIND_X - 2, HIND_X + 9))
    return pose


GRAZE_HEAD_A = 0.95
GRAZE_HEAD_OFF = (-2.0, 6.3)
STRETCH_DROP = (0.0, 3.0, 6.0)
STRETCH_REACH = (0.0, 1.0, 2.0)
STRETCH_FAR = (0.0, 22.0, 29.0)
STRETCH_LIFT = (0.0, 1.0, 2.0)
STRETCH_HEAD = ((0.0, 0.0), (-5.0, 1.0), (-9.0, 2.0))
STRETCH_HEAD_A = (0.0, 0.02, 0.04)
STRETCH_BEND = 0.5


def fore_bow(pose, near, reach):
    sh = shoulder_of(pose)
    wrist = (sh[0] - reach, GROUND - 3.2)
    elbow = ik(sh, wrist, *FORE_LEN, -1)
    toe = (wrist[0] - FORE_TOE, GROUND - 2.8)
    return leg_world(pose, False, near, [sh, elbow, wrist, toe])


def stretch(step):
    pose = Pose(f"stretch{step}", pose_key(1, 1, st=2 * step))
    drop, reach, lift = STRETCH_DROP[step], STRETCH_REACH[step], STRETCH_LIFT[step]

    def bend(amount):
        bow = STRETCH_BEND * step
        pose.knots = [(0.0, 0.14 * bow + amount), (30.0, -0.02 * bow + amount), (60.0, -0.12 * bow + amount),
                   (90.0, -0.10 * bow + amount), (BARREL_LEN, 0.06 * bow + 0.3 * amount)]
        pose.anchor = (BARREL_U0, SPINE_V)
        dv = HIP[1] - lift - hip_of(pose)[1]
        pose.anchor = (BARREL_U0 - 0.7 * step, SPINE_V + dv)
        return shoulder_of(pose)[1] - (SHOULDER[1] + drop)

    lo, hi = -1.2, 0.0
    for _ in range(40):
        mid = 0.5 * (lo + hi)
        if bend(mid) > 0:
            lo = mid
        else:
            hi = mid
    bend(0.5 * (lo + hi))
    pose.head_a = HEAD_WALK_A + STRETCH_HEAD_A[step]
    pose.head_off = STRETCH_HEAD[step]
    hind = four(pose, (FORE_X, FORE_X + FAR_DX), (HIND_X + 1.0 * step, HIND_X + 1.0 * step + FAR_DX))
    if step == 0:
        pose.legs = hind
    else:
        pose.legs = [fore_bow(pose, False, STRETCH_FAR[step]), hind[1],
                  fore_bow(pose, True, reach), hind[3]]
    return pose


def leg_screen(pose, hind, near, offs, fur=5):
    station = HIND_S if hind else FORE_S
    dt0, dh0 = from_world(rest_pose(), station, HIP if hind else SHOULDER)
    dl0 = LEG_DL if near else -LEG_DL
    cos_a, si = math.cos(pose.roll), math.sin(pose.roll)
    pts = [(dt0, dh0, dl0)] + [(dt0 + along, dh0 + horiz * cos_a - depth * si, dl0 + horiz * si + depth * cos_a)
                               for along, horiz, depth in offs]
    return Leg(hind, near, true_bones(hind, pts), furred=fur)


def lie():
    pose = Pose("lie", pose_key(2, 2))
    pose.knots = LIE_KNOTS
    pose.depth_k = LIE_DEPTH_K
    pose.len_k = LIE_LEN_K
    pose.tuck, pose.tuck_at = LIE_TUCK
    if LIE_LIFT[0]:
        pose.tuck_s = tuck_of(pose) + LIE_LIFT[0] * np.interp(profile().along, LIE_LIFT[1], [0.0, 1.0, 1.0, 0.0])
    pose.ground, pose.sink, pose.clamp = True, LIE_SINK, True
    pose.head_a = LIE_HEAD_A
    pose.head_off = LIE_HEAD_OFF
    pose.head_ground = True
    pose.head_sink = LIE_HEAD_SINK
    pose.scruff = LIE_SCRUFF
    resolve(pose)
    sh, hip = shoulder_of(pose), hip_of(pose)
    ground = GROUND
    pose.legs = [
        leg_pose(pose, False, False, [sh, (sh[0] + 14, ground - 4), (sh[0] - 3, ground - 3), (sh[0] - 7, ground - 2.5)],
                 fur=5),
        leg_pose(pose, True, False, [hip, (hip[0] - 14, ground - 4), (hip[0] + 4, ground - 3.5), (hip[0] - 4, ground - 2.5),
                                  (hip[0] - 8, ground - 2.5)], fur=5),
        leg_pose(pose, False, True, [sh, LIE_ELBOW, LIE_WRIST, LIE_TOE], dls=[LEG_DL, 15, 19, 19]),
        leg_pose(pose, True, True, [hip, lie_knee(hip), LIE_HOCK,
                                 (LIE_HOCK[0] - HIND_META, GROUND - 3.3),
                                 (LIE_HOCK[0] - HIND_META - HIND_TOE, GROUND - 3.0)],
                 dls=[THIGH_DL, 20.0, 26.0, 26.0, 26.0]),
    ]
    fore, hind = pose.legs[2], pose.legs[3]
    if LIE_HIND_R:
        pose.legs[1].r_list = hind.r_list = LIE_HIND_R
    fore.band_list = LIE_FORE_BANDS
    hind.band_list = LIE_HIND_BANDS
    hind.rim = LIE_HIND_RIM
    return pose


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
    return min((ik(hip, LIE_HOCK, *stand_bones(True)[:2], sd) for sd in (1, -1)), key=lambda found: found[0])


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


def sleg(pose, hind, near, offs, front):
    leg = leg_screen(pose, hind, near, offs, fur=None)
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


def flop_legs(pose, ff, fh, nf, nh):
    ku, kz = FLOP_FORESHORTEN
    squash = lambda offs: [(along, horiz * ku, depth * kz) for along, horiz, depth in offs]
    pose.legs = [sleg(pose, False, False, squash(ff), False), sleg(pose, True, False, squash(fh), False),
              sleg(pose, False, True, squash(nf), True), sleg(pose, True, True, squash(nh), True)]


def tip():
    pose = Pose("tip", pose_key(2, 4, 2))
    pose.roll = ROLL_TIP
    pose.ground, pose.sink, pose.clamp = True, 2.0, True
    pose.head_a, pose.head_off, pose.head_ground = HEAD_STAND_A + FLOP_TIP_PITCH[0], (5.0, -1.0), True
    pose.head_roll = FLOP_TIP_HEAD[0]
    flop_legs(pose, *TIP_LEGS)
    return pose


def side():
    pose = Pose("side", pose_key(2, 4, 4))
    pose.roll = ROLL_SIDE
    pose.ground, pose.sink, pose.clamp = True, 1.0, True
    pose.head_a, pose.head_off, pose.head_ground = HEAD_STAND_A + FLOP_TIP_PITCH[1], (6.0, -2.0), True
    pose.head_roll = FLOP_TIP_HEAD[1]
    flop_legs(pose, *SIDE_LEGS)
    return pose


BACK_KNOTS = [(0.0, -0.06), (45.0, -0.01), (75.0, 0.02), (BARREL_LEN, 0.10)]
BACK_LEGS = ([(4, 8, -2), (3, 16, -4), (-2, 17, -4)],
             [(-10, 3, -4), (-5, 10, -6), (-12, 11, -6), (-15, 11, -6)],
             [(0, 8, 10), (-2, 16, 12), (-8, 17, 12)],
             [(-8, 4, 8), (-2, 11, 8), (-9, 12, 8), (-12, 12, 8)])


def on_back(kick=False):
    pose = Pose("kick" if kick else "back", pose_key(4, 4, kick=kick))
    pose.roll = ROLL_BACK
    pose.knots = list(BACK_KNOTS)
    pose.ground, pose.sink, pose.clamp = True, 2.0, True
    pose.head_roll, pose.head_a = FLOP_HEAD_ROLL, HEAD_STAND_A - 0.35
    pose.head_off = (6.0, -2.0)
    pose.head_ground = True
    if kick:
        flop_legs(pose, [(4, 8, -2), (5, 16, -4), (1, 18, -4)],
                  [(-8, 4, -4), (-2, 12, -6), (-8, 15, -6), (-11, 16, -6)],
                  [(-4, 9, 10), (-9, 15, 12), (-14, 16, 12)],
                  [(-6, 6, 8), (-1, 13, 8), (-7, 16, 8), (-10, 17, 8)])
    else:
        flop_legs(pose, *BACK_LEGS)
    return pose


def tip_back():
    pose = Pose("tipback", pose_key(4, 2, 2))
    pose.roll = ROLL_TIPBACK
    pose.ground, pose.sink, pose.clamp = True, 1.0, True
    pose.head_a, pose.head_off, pose.head_ground = HEAD_STAND_A + FLOP_TIP_PITCH[2], (5.5, -1.5), True
    pose.head_roll = FLOP_TIP_HEAD[2]
    flop_legs(pose, *TIPBACK_LEGS)
    return pose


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
    pose = Pose("seated", pose_key(0, 0))
    pose.knots = SEAT_KNOTS
    pose.len_k = SEAT_LEN_K
    pose.depth_k = SEAT_DEPTH_K
    pose.tuck, pose.tuck_at = SEAT_TUCK
    pose.anchor = (0.0, 0.0)
    _, vert, _, _ = barrel_points(pose)
    pose.anchor = (SEAT_AT, GROUND - 0.01 - vert.max())
    pose.head_hp = (SEAT_HEAD_A, 1.0, 1.0, float(HEAD_PIVOT[0]), float(HEAD_PIVOT[1] + SEAT_TOP))
    pose.scruff = 0.0
    pose.clamp = True
    pose.throat = SEAT_THROAT
    sh = shoulder_of(pose)
    hip = SEAT_HIP_W
    legs = []
    for near in (False, True):
        dx = 0.0 if near else SEAT_FAR
        fx = SEAT_FORE[0] + dx
        top = (sh[0] + dx, sh[1])
        elbow = (fx + 2.0, SEAT_FORE[1])
        wrist = (fx, GROUND - 3.2)
        fore = leg_world(pose, False, near, [top, elbow, wrist, (fx - FORE_TOE, GROUND - 2.8)])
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
        leg = leg_world(pose, True, near, [hip, knee, hock, ball, toe],
                        dls=[SEAT_THIGH_DL, SEAT_THIGH_DL, 36.0, 36.0, 36.0] if near
                        else [LEG_DL, 16.0, 22.0, 23.0, 23.0])
        if near:
            leg.rim = SEAT_RIM
            leg.band_list = list(SEAT_HIND_BANDS)
        legs.append(leg)
    pose.legs = legs
    return pose


SOAK_KNOTS = [(0.0, 0.35), (16.0, 0.5), (36.0, 0.7), (BARREL_LEN, 1.0)]
SOAK_BACK = 9.0
SOAK_HEAD_A = HEAD_STAND_A - 0.04
SOAK_NOSE = 4.5


def soak():
    pose = Pose("soak", pose_key(3, 3))
    pose.knots = list(SOAK_KNOTS)
    pose.anchor = (BARREL_U0, 0.0)
    pose.below = True
    _, vert, _, _ = barrel_points(pose)
    pose.anchor = (BARREL_U0, TH - SOAK_BACK - vert.min())
    pose.head_a = SOAK_HEAD_A
    s_, c_ = math.sin(SOAK_HEAD_A), math.cos(SOAK_HEAD_A)
    du, dv = NOSTRIL[0] + 0.5 - HEAD_PIVOT[0], NOSTRIL[1] + 0.5 - HEAD_PIVOT[1]
    pose.head_at = (HEAD_STAND_AT[0] - 2.0, TH - SOAK_NOSE - (-s_ * du + c_ * dv))
    pose.legs = [
        leg_rest(False, False, [SHOULDER, (50, 68), (44, 82), (39, 84)]),
        leg_rest(True, False, [HIP, (112, 66), (126, 76), (131, 80), (136, 82)]),
        leg_rest(False, True, [SHOULDER, (42, 66), (34, 78), (29, 80)]),
        leg_rest(True, True, [HIP, (110, 66), (120, 80), (122, 86), (126, 90)]),
    ]
    return pose


def blend(name, key, start, end, share, front=None, rear=None, head=None):
    (pa, ha), (pb, hb) = resolve(start), resolve(end)
    fr = share if front is None else front
    rr = share if rear is None else rear
    pose = Pose(name, key)
    lerp1 = lambda x, y, target: x + (y - x) * target
    pose.alpha = lerp1(alpha_of(pa), alpha_of(pb), share if rear is None else fr)
    pose.len_k = lerp1(pa.len_k, pb.len_k, share)
    pose.depth_k = lerp1(pa.depth_k, pb.depth_k, share)
    pose.tuck_s = lerp1(tuck_of(pa), tuck_of(pb), share)
    pose.anchor = (lerp1(pa.anchor[0], pb.anchor[0], fr), lerp1(pa.anchor[1], pb.anchor[1], fr))
    if rr != fr:
        drop = (pb.anchor[1] - pa.anchor[1]) * (rr - fr)
        pose.alpha = pose.alpha + math.atan2(drop, BARREL_LEN * pose.len_k)
    pose.roll = lerp1(pa.roll, pb.roll, share)
    pose.scruff = lerp1(pa.scruff, pb.scruff, fr if head is None else head)
    pose.head_hp = tuple(lerp1(x, y, fr if head is None else head) for x, y in zip(ha, hb))
    hk = fr if head is None else head
    ta, tb = pa.throat, pb.throat
    if ta is not None or tb is not None:
        target = ta if ta is not None else tb
        weight = (1.0 - hk) if ta is not None else hk
        pose.throat = (target[0], target[1], target[2], weight)
    pose.legs = []
    for la, lb in zip(pa.legs, pb.legs):
        part = rr if la.hind else fr
        pts = [tuple(lerp1(x, y, part) for x, y in zip(qa, qb)) for qa, qb in zip(la.pts, lb.pts)]
        if pa.roll == 0.0 and pb.roll == 0.0:
            lens = [lerp1(math.dist(a1, a2), math.dist(b1, b2), part)
                    for a1, a2, b1, b2 in zip(la.pts, la.pts[1:], lb.pts, lb.pts[1:])]
            pts = planted(pa, pb, pose, la, lb, part, pts, lens)
            bones = sized_bones(pts, lens)
        else:
            bones = true_bones(la.hind, pts)
        leg = Leg(la.hind, la.near, bones, furred=(lb if part >= 0.5 else la).furred)
        if la.r_list is not None or lb.r_list is not None:
            leg.r_list = [lerp1(x, y, part) for x, y in zip(la.radii, lb.radii)]
        ba, bb = la.bands, lb.bands
        leg.band_list = [tuple(lerp1(x, y, part) for x, y in zip(qa, qb)) for qa, qb in zip(ba, bb)]
        leg.rim = lerp1(la.rim, lb.rim, part)
        pose.legs.append(leg)
    pose.clamp = True
    return pose


HOCK_PATH = "line"


def sized_bones(pts, lens):
    out = [pts[0]]
    for start, end, length in zip(pts, pts[1:], lens):
        delta = [y - x for x, y in zip(start, end)]
        scale = length / max(math.hypot(*delta), 1e-6)
        out.append(tuple(base + scale * part for base, part in zip(out[-1], delta)))
    return out


def planted(pa, pb, pose, la, lb, share, pts, lens=None):
    station = HIND_S if la.hind else FORE_S
    wa, wb = to_world(pa, station, la.pts), to_world(pb, station, lb.pts)
    ((tu, tv, _),) = to_world(pose, station, [pts[0]])
    world = [(tu + (qa[0] - wa[0][0]) + ((qb[0] - wb[0][0]) - (qa[0] - wa[0][0])) * share,
          qa[1] + (qb[1] - qa[1]) * share, qa[2] + (qb[2] - qa[2]) * share)
         for qa, qb in zip(wa, wb)]
    bones = stand_bones(la.hind) if lens is None else lens
    dl = [scale[2] for scale in pts]
    l1 = math.sqrt(max(bones[0] ** 2 - (dl[1] - dl[0]) ** 2, 1.0))
    l2 = math.sqrt(max(bones[1] ** 2 - (dl[2] - dl[1]) ** 2, 1.0))
    low = (world[2][0], world[2][1])
    gap = math.dist((tu, tv), low)
    if gap > l1 + l2 - 0.05:
        scale = (l1 + l2 - 0.05) / gap
        nu, nv = tu + (low[0] - tu) * scale, tv + (low[1] - tv) * scale
        du, dv = nu - low[0], nv - low[1]
        world = world[:2] + [(x + du, y + dv, depth) for x, y, depth in world[2:]]
        low = (nu, nv)
    mid = min((ik((tu, tv), low, l1, l2, sd) for sd in (+1, -1)),
              key=lambda scale: math.dist(scale, world[1][:2]))
    side = lambda top_pt, lo, mid_pt: math.copysign(1.0, (lo[0] - top_pt[0]) * (mid_pt[1] - top_pt[1]) - (lo[1] - top_pt[1]) * (mid_pt[0] - top_pt[0]))
    sa, sb = side(wa[0], wa[2], wa[1]), side(wb[0], wb[2], wb[1])
    if sa == sb:
        for sd in (+1, -1):
            scale = ik((tu, tv), low, l1, l2, sd)
            if side((tu, tv), low, scale) == sa:
                mid = scale
                break
    if True:
        def ang(q0, q1):
            return math.atan2(q1[1] - q0[1], q1[0] - q0[0])

        def turn(x, y):
            y = x + (y - x + math.pi) % (2 * math.pi) - math.pi
            return x + (y - x) * share

        al = turn(ang(wa[0], wa[2]), ang(wb[0], wb[2]))
        da, db = math.dist(wa[0][:2], wa[2][:2]), math.dist(wb[0][:2], wb[2][:2])
        dist = da + (db - da) * share
        if math.sin(al) > 0.25:
            dist = (world[2][1] - tv) / math.sin(al)
        dist = min(max(dist, abs(l1 - l2) + 0.5), l1 + l2 - 0.05)
        low = (tu + dist * math.cos(al), tv + dist * math.sin(al))
        if HOCK_PATH == "line":
            low = (world[2][0], world[2][1])
            dd = math.dist((tu, tv), low)
            if dd > l1 + l2 - 0.05:
                scale = (l1 + l2 - 0.05) / dd
                low = (tu + (low[0] - tu) * scale, tv + (low[1] - tv) * scale)
        th = turn(ang(wa[0], wa[1]), ang(wb[0], wb[1]))
        fk = (tu + l1 * math.cos(th), tv + l1 * math.sin(th))
        two = [ik((tu, tv), low, l1, l2, sd) for sd in (+1, -1)]
        if sa == sb:
            mid = next((scale for scale in two if side((tu, tv), low, scale) == sa), two[0])
        else:
            mid = min(two, key=lambda scale: math.dist(scale, fk))
        out = [pts[0], (*from_world(pose, station, mid), dl[1]), (*from_world(pose, station, low), dl[2])]
        horiz, vert = low
        for i in range(2, len(wa) - 1):
            turned = turn(ang(wa[i], wa[i + 1]), ang(wb[i], wb[i + 1]))
            na, nb = math.dist(wa[i][:2], wa[i + 1][:2]), math.dist(wb[i][:2], wb[i + 1][:2])
            length = na + (nb - na) * share
            horiz, vert = horiz + length * math.cos(turned), vert + length * math.sin(turned)
            out.append((*from_world(pose, station, (horiz, vert)), dl[i + 1]))
        return out
    out = [pts[0]]
    for i, (horiz, vert) in enumerate([mid] + [(x, y) for x, y, _ in world[2:]], start=1):
        out.append((*from_world(pose, station, (horiz, vert)), dl[i]))
    return out


_LIE_QUARTERS = ((0.54, 0.0, 0.0), (0.92, 0.3, 0.3), (1.0, 0.64, 0.52))
_SIT_QUARTERS = (0.26, 0.55, 0.84)


def _seven(first, middle, last):
    half = lambda x, y: tuple((left + right) / 2 for left, right in zip(x, y)) if isinstance(x, tuple) else (x + y) / 2
    lo, hi = ((0.0,) * 3, (1.0,) * 3) if isinstance(first, tuple) else (0.0, 1.0)
    return (half(lo, first), first, half(first, middle), middle, half(middle, last), last, half(last, hi))


LIE_STEPS = _seven(*_LIE_QUARTERS)
SIT_STEPS = _seven(*_SIT_QUARTERS)
SIL_STEPS = 7


def changes():
    out = []
    ends = {0: seated, 1: stand, 2: lie}
    steps = SIL_STEPS
    for x, y in ((0, 1), (1, 0), (0, 2), (2, 0), (1, 2), (2, 1)):
        for step in range(1, steps + 1):
            share = step / 8
            front = rear = None
            head = None
            if (x, y, step) == (0, 2, 5):
                share = 0.66
            elif (x, y, step) == (2, 0, 3):
                share = 0.34
            if (x, y) == (0, 1):
                share = SIT_STEPS[step - 1]
            elif (x, y) == (1, 0):
                share = 1.0 - SIT_STEPS[steps - step]
            if (x, y) == (1, 2):
                rear, front, head = LIE_STEPS[step - 1]
            elif (x, y) == (2, 1):
                rear, front, head = (1.0 - value for value in LIE_STEPS[steps - step])
            out.append(blend(f"{x}to{y}q{step}", pose_key(x, y, step), ends[x](), ends[y](), share, front, rear,
                             head))
    return out


def near_hip_u(pose):
    leg = next(each for each in pose.legs if each.hind and each.near)
    ((horiz, _, _),) = to_world(pose, leg.along, [leg.pts[0]])
    return horiz


@cache
def settled_hip_u(end):
    pose = (seated, stand, lie)[end]()
    return near_hip_u(resolve(pose)[0])


def change_shift(pose):
    match = re.fullmatch(r"([012])to([012])q(\d)", pose.name)
    if not match:
        return 0
    x, y, step = int(match.group(1)), int(match.group(2)), int(match.group(3))
    share = step / (SIL_STEPS + 1)
    want = settled_hip_u(x) + (settled_hip_u(y) - settled_hip_u(x)) * share
    return int(round(want - near_hip_u(resolve(pose)[0])))


def stand_chin():
    pose = stand()
    pose.name, pose.key = "standchin", pose_key(1, 1, chin=True)
    pose.head_a = HEAD_WALK_A - 0.34
    pose.head_off = (1.0, -3.5)
    return pose


def lie_chin():
    pose = lie()
    pose.name, pose.key = "liechin", pose_key(2, 2, chin=True)
    pose.head_a = LIE_HEAD_A - 0.42
    pose.head_off = (LIE_HEAD_OFF[0] + 1.0, LIE_HEAD_OFF[1] - 6.0)
    pose.head_ground = False
    pose.head_sink = 0.0
    return pose


def tweens():
    out = []
    for step in (1, 2):
        out.append(blend(f"graze{step}", pose_key(1, 1, down=step), stand(), graze(), step / 3))
    out.append(blend("stretch_a", pose_key(1, 1, st=1), stand(), stretch(1), 0.5))
    out.append(blend("stretch_b", pose_key(1, 1, st=3), stretch(1), stretch(2), 0.5))
    for step, share in ((1, WADE_TWEEN[0]), (2, WADE_TWEEN[1])):
        pose = blend(f"wade{step}", pose_key(1, 3, step), stand(), soak(), share)
        pose.clamp, pose.below = False, True
        out.append(pose)
    roll = [("roll_a", pose_key(2, 4, 1), lie, tip), ("roll_b", pose_key(2, 4, 3), tip, side),
            ("roll_c", pose_key(2, 4, 5), side, on_back), ("roll_d", pose_key(4, 4, 1), on_back, lambda: on_back(True)),
            ("roll_e", pose_key(4, 2, 1), lambda: on_back(True), tip_back), ("roll_f", pose_key(4, 2, 3), tip_back, lie)]
    for name, key, start, end in roll:
        out.append(blend(name, key, start(), end(), 0.5))
    return out


WADE_TWEEN = (0.93, 0.96)


def poses():
    out = [stand()] + [walk(i) for i in range(WALK_N)]
    out += [lie(), tip(), side(), on_back(), on_back(True), tip_back()]
    out += [seated(), graze(), stretch(1), stretch(2), soak()]
    out += [stand_chin(), lie_chin()]
    return out
