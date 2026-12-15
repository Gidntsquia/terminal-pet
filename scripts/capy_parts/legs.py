"""Legs and poses as data, and the body frame that carries them."""
import math
from functools import cache

import numpy as np

from head import HEAD_STAND_AT, HEAD_WALK_A
from barrel import BARREL_LEN, BARREL_U0, SPINE_V, profile


FORE_R = [9.8, 6.5, 4.2, 3.0]
HIND_R = [10.5, 7.2, 4.3, 3.6, 2.7]
FORE_LEN = (19.0, 18.0)
HIND_LEN = (18.5, 20.0)
SHOULDER = (41.0, 55.0)
HIP = (121.5, 51.0)
FORE_S = SHOULDER[0] - BARREL_U0
HIND_S = HIP[0] - BARREL_U0
HIND_META = 8.5
HIND_TOE = 5.5
HOCK_UP = 9.5
LEG_DL = 7.5
THIGH_BANDS = (3.9, 3.6)
THIGH_DL = 19.0
HEAD_DROP = 2.0
NECK_SLOPE_TO = 45.0
NECK_SCRUFF = 3.0


class Leg:

    def __init__(self, hind, near, pts, furred=None):
        self.hind, self.near, self.pts = hind, near, pts
        self.furred = furred
        self.rim = 0.0
        self.band_list = None
        self.r_list = None

    @property
    def along(self):
        return HIND_S if self.hind else FORE_S

    @property
    def radii(self):
        if self.r_list is not None:
            return self.r_list
        return HIND_R if self.hind else FORE_R

    @property
    def bands(self):
        last = len(self.pts) - 1
        if self.band_list is not None:
            return list(self.band_list)[:last]
        if self.furred is not None:
            fur = self.furred if self.near else max(self.furred - 2.5, 1.0)
            return [(fur, fur), (fur, fur - 1.2)] + [(1.0, 0.4)] * (last - 2)
        if self.near and self.hind:
            return [THIGH_BANDS, (0.2, 0.0)] + [(0.0, 0.0)] * (last - 2)
        if self.near:
            return [(4.4, 3.4), (0.2, 0.0)] + [(0.0, 0.0)] * (last - 2)
        if self.hind:
            return [(3.2, 2.9), (0.6, 0.45)] + [(0.45, 0.35)] * (last - 2)
        return [(3.2, 2.6), (0.6, 0.45)] + [(0.45, 0.35)] * (last - 2)


class Pose:

    def __init__(self, name, key):
        self.name = name
        self.key = key
        self.knots = [(0.0, 0.0), (BARREL_LEN, 0.0)]
        self.alpha = None
        self.len_k = 1.0
        self.depth_k = 1.0
        self.tuck = 0.0
        self.tuck_at = (15.0, 40.0, 70.0)
        self.tuck_s = None
        self.anchor = (BARREL_U0, SPINE_V)
        self.roll = 0.0
        self.head_a = HEAD_WALK_A
        self.head_sy = 1.0
        self.head_roll = 0.0
        self.head_at = None
        self.neck = (HEAD_STAND_AT[0] - BARREL_U0, SPINE_V - HEAD_STAND_AT[1] - HEAD_DROP)
        self.scruff = NECK_SCRUFF
        self.head_off = (0.0, 0.0)
        self.head_hp = None
        self.legs = []
        self.ground = False
        self.sink = 0.0
        self.head_ground = False
        self.head_sink = 0.0
        self.throat = None
        self.clamp = False
        self.below = False


@cache
def rest_pose():
    pose = Pose("rest", None)
    pose.neck = (HEAD_STAND_AT[0] - BARREL_U0, SPINE_V - HEAD_STAND_AT[1])
    pose.scruff = 0.0
    return pose


def alpha_of(pose):
    if pose.alpha is not None:
        return pose.alpha
    ks = np.array([knot[0] for knot in pose.knots])
    ka = np.array([knot[1] for knot in pose.knots])
    return np.interp(profile().along, ks, ka)


def spine(pose):
    angles = alpha_of(pose)
    ds = np.diff(profile().along, prepend=profile().along[0]) * pose.len_k
    tangent = np.stack([np.cos(angles), np.sin(angles)], 1)
    points = np.cumsum(tangent * ds[:, None], 0)
    points = points - points[0] + np.array(pose.anchor, float)
    normal = np.stack([np.sin(angles), -np.cos(angles)], 1)
    return points, tangent, normal, angles


def station(pose, along):
    origin, tangent, normal, angle = spine(pose)
    i = int(np.clip(np.searchsorted(profile().along, along), 0, len(profile().along) - 1))
    return origin[i], tangent[i], normal[i], angle[i]


def to_world(pose, along, pts):
    origin, tangent, normal, _ = station(pose, along)
    cos_a, si = math.cos(pose.roll), math.sin(pose.roll)
    out = []
    for dt, dh, dl in pts:
        img = origin + dt * tangent + (dh * cos_a + dl * si) * normal
        out.append((float(img[0]), float(img[1]), -dh * si + dl * cos_a))
    return out


def from_world(pose, along, world):
    origin, tangent, normal, _ = station(pose, along)
    delta = np.array(world, float) - origin
    return float(delta @ tangent), float(delta @ normal)


def leg_world(pose, hind, near, pts, dls=None):
    along = HIND_S if hind else FORE_S
    side = 1 if near else -1
    dls = dls or [LEG_DL] * len(pts)
    return Leg(hind, near, [(*from_world(pose, along, point), side * lateral) for point, lateral in zip(pts, dls)])
