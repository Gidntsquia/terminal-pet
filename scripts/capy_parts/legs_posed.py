"""Placing feet on the ground and solving the joints above them."""
import math

from base import GROUND
from barrel import SPINE_V
from legs import (
    FORE_LEN, FORE_R, FORE_S, HIND_LEN, HIND_META, HIND_R, HIND_S, HIND_TOE, HIP, HOCK_UP,
    SHOULDER, THIGH_DL, leg_world, to_world,
)


def ik(hip, foot, l1, l2, bend):
    hx, hy = hip
    fx, fy = foot
    d0 = math.hypot(fx - hx, fy - hy)
    span = min(d0, l1 + l2 - 1e-3)
    along = (l1 * l1 - l2 * l2 + span * span) / (2 * span)
    hgt = math.sqrt(max(l1 * l1 - along * along, 0))
    ux, uy = (fx - hx) / max(d0, 1e-6), (fy - hy) / max(d0, 1e-6)
    mx, my = hx + along * ux, hy + along * uy
    return (mx - uy * hgt * bend, my + ux * hgt * bend)


def world_of(pose, station, dh):
    ((horiz, vert, _),) = to_world(pose, station, [(0.0, dh, 0.0)])
    return (horiz, vert)


def shoulder_of(pose):
    return world_of(pose, FORE_S, SPINE_V - SHOULDER[1])


def hip_of(pose):
    return world_of(pose, HIND_S, SPINE_V - HIP[1])


def fore_on_ground(pose, near, x, lift=0.0, reach=0.0):
    sh = shoulder_of(pose)
    sh = (sh[0] + FORE_SCAP * (x - (FORE_X + (0.0 if near else FAR_DX))), sh[1])
    wrist = (x, GROUND - FORE_R[2] - lift)
    heel = 0.0
    full = sum(FORE_LEN) - 0.05
    span = math.dist(sh, wrist)
    if span > full:
        scale = full / span
        w2 = (sh[0] + (wrist[0] - sh[0]) * scale, sh[1] + (wrist[1] - sh[1]) * scale)
        heel = wrist[1] - w2[1]
        wrist = w2
    if lift > 0.5:
        scale = min(1.0, lift / 6.0)
        toe = (wrist[0] - 1.5 + 2.5 * scale, wrist[1] + 2.0 + 1.5 * scale)
    elif heel > 0.3:
        dy = min(GROUND - FORE_R[3] - wrist[1], FORE_TOE)
        toe = (wrist[0] - math.sqrt(max(FORE_TOE ** 2 - dy * dy, 0.0)), wrist[1] + dy)
    else:
        toe = (wrist[0] - 3.0 - reach, GROUND - FORE_R[3])
    if reach == 0.0:
        dx, dy = toe[0] - wrist[0], toe[1] - wrist[1]
        scale = FORE_TOE / max(math.hypot(dx, dy), 1e-6)
        toe = (wrist[0] + dx * scale, wrist[1] + dy * scale)
    elbow = ik(sh, wrist, *FORE_LEN, -1)
    return leg_world(pose, False, near, [sh, elbow, wrist, toe])


def hind_on_ground(pose, near, x, lift=0.0):
    hp = hip_of(pose)
    if lift < 0.5:
        hock = (x + 0.5, GROUND - HOCK_UP)
        ball = (hock[0] - math.sqrt(HIND_META ** 2 - (HOCK_UP - HIND_R[3]) ** 2),
                GROUND - HIND_R[3])
        toe = (ball[0] - HIND_TOE, GROUND - HIND_R[4])
    else:
        hock = (x + 1.0, GROUND - HOCK_UP - lift)
        angle = math.radians(55.0)
        ball = (hock[0] - HIND_META * math.cos(angle), hock[1] + HIND_META * math.sin(angle))
        toe = (ball[0] - HIND_TOE * 0.6, ball[1] + HIND_TOE * 0.8)
    knee = ik(hp, hock, *HIND_LEN, +1)
    leg = leg_world(pose, True, near, [hp, knee, hock, ball, toe],
                    dls=[THIGH_DL, 13.0, 9.0, 8.0, 8.0])
    if near:
        leg.rim = THIGH_RIM
    return leg


def four(pose, fore_x, hind_x, fore_lift=(0, 0), hind_lift=(0, 0), reach=(0, 0)):
    out = []
    for i, near in ((1, False), (0, True)):
        out.append(fore_on_ground(pose, near, fore_x[i], fore_lift[i], reach[i]))
        out.append(hind_on_ground(pose, near, hind_x[i], hind_lift[i]))
    return out


FORE_X = SHOULDER[0] + 7.0
HIND_X = HIP[0] - 6.0
THIGH_RIM = 1.3
FAR_DX = 3.0
FORE_SCAP = 0.4
FORE_TOE = 6.0
