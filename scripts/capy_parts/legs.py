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
    def s(self):
        return HIND_S if self.hind else FORE_S

    @property
    def radii(self):
        if self.r_list is not None:
            return self.r_list
        return HIND_R if self.hind else FORE_R

    @property
    def bands(self):
        n = len(self.pts) - 1
        if self.band_list is not None:
            return list(self.band_list)[:n]
        if self.furred is not None:
            f = self.furred if self.near else max(self.furred - 2.5, 1.0)
            return [(f, f), (f, f - 1.2)] + [(1.0, 0.4)] * (n - 2)
        if self.near and self.hind:
            return [THIGH_BANDS, (0.2, 0.0)] + [(0.0, 0.0)] * (n - 2)
        if self.near:
            return [(4.4, 3.4), (0.2, 0.0)] + [(0.0, 0.0)] * (n - 2)
        if self.hind:
            return [(3.2, 2.9), (0.6, 0.45)] + [(0.45, 0.35)] * (n - 2)
        return [(3.2, 2.6), (0.6, 0.45)] + [(0.45, 0.35)] * (n - 2)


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
    p = Pose("rest", None)
    p.neck = (HEAD_STAND_AT[0] - BARREL_U0, SPINE_V - HEAD_STAND_AT[1])
    p.scruff = 0.0
    return p


def alpha_of(p):
    if p.alpha is not None:
        return p.alpha
    ks = np.array([k[0] for k in p.knots])
    ka = np.array([k[1] for k in p.knots])
    return np.interp(profile().s, ks, ka)


def spine(p):
    a = alpha_of(p)
    ds = np.diff(profile().s, prepend=profile().s[0]) * p.len_k
    t = np.stack([np.cos(a), np.sin(a)], 1)
    P = np.cumsum(t * ds[:, None], 0)
    P = P - P[0] + np.array(p.anchor, float)
    n = np.stack([np.sin(a), -np.cos(a)], 1)
    return P, t, n, a


def station(p, s):
    P, t, n, a = spine(p)
    i = int(np.clip(np.searchsorted(profile().s, s), 0, len(profile().s) - 1))
    return P[i], t[i], n[i], a[i]


def to_world(p, s, pts):
    P, t, n, _ = station(p, s)
    c, si = math.cos(p.roll), math.sin(p.roll)
    out = []
    for dt, dh, dl in pts:
        img = P + dt * t + (dh * c + dl * si) * n
        out.append((float(img[0]), float(img[1]), -dh * si + dl * c))
    return out


def from_world(p, s, w):
    P, t, n, _ = station(p, s)
    d = np.array(w, float) - P
    return float(d @ t), float(d @ n)


def leg_world(p, hind, near, pts, dls=None):
    s = HIND_S if hind else FORE_S
    side = 1 if near else -1
    dls = dls or [LEG_DL] * len(pts)
    return Leg(hind, near, [(*from_world(p, s, q), side * d) for q, d in zip(pts, dls)])
