#!/usr/bin/env python3
"""The one capybara, defined once as parts and posed into every frame the pet shows.

Run from the repo root with the Pillow venv (round 12):

    plans/r8/venv/bin/python -I scripts/capy_parts.py preview OUT_DIR   # PNGs at 96x22
    plans/r8/venv/bin/python -I scripts/capy_parts.py splice            # src/capybara_frames.rs

The parts (template pixels: the seated sprite's grid, 100 x 93, ground under row 92):

* the barrel: a tube of elliptical cross-sections along a spine that can bend and roll. Its
  side outline (back peak over the hips, steep round rump, no tail, deep chest) follows Giles
  Laurent's 028 side-view photo and Muybridge Plate 746; nose to rump is about 2.7 times the
  depth.
* the head: a box head about a quarter of the length, as one side-view raster in the seated
  grid (tall blunt nose, mouth under it, deep jaw, small round ear at the top rear, eye high
  and 56% back). It is placed whole (turned, flipped) so the eye, ear and nostril the renderer
  draws land on it.
* four legs: chains of capsules (upper leg, lower leg, foot; the hind leg has a hock), short
  and dark below the belly, 4-toed blunt forefeet and longer flat hind feet.

One band map shades all of it (`0`-`9` dark to light): on the barrel by where on the tube a
point is (dark back ridge, red-brown flank, barely paler belly) and which way it faces (the
underside in shadow); on the head by region (crown, jaw shadow); legs and feet dark. Every
frame is these parts moved and drawn with a depth buffer: nothing is traced per frame.
"""

import math
import os
import re
import sys

import numpy as np
from PIL import Image, ImageDraw

TW, TH = 100, 93
SEAT_TOP = 16
TH_OUT = TH - SEAT_TOP
GROUND = 93.0
RU0, RW, RV0 = -64, 256, -48
RH = TH + 60 - RV0
SS = 4
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)

HEAD_K = 1.22
HEAD_TRACE = [
    (39.6, 46.0), (37.0, 42.5), (33.5, 39.0), (30.0, 36.0), (26.5, 33.6), (22.0, 33.6),
    (18.0, 34.4), (14.0, 35.3), (10.0, 36.2), (6.5, 36.9), (3.2, 37.5), (1.2, 38.4),
    (0.3, 39.8), (0.0, 43.0), (0.0, 47.0), (0.0, 51.5), (0.3, 54.6), (1.2, 56.5), (3.2, 57.4),
    (7.0, 57.7), (10.0, 57.7), (14.0, 57.5), (18.0, 57.0), (22.0, 56.2), (26.0, 55.4),
    (30.0, 54.6), (33.5, 53.8), (36.5, 52.4), (38.8, 50.2), (40.3, 47.5), (40.8, 44.0),
]
NOSE_TRACE = (0.0, 46.0)


HEAD_TILT = 0.0
PIVOT_TRACE = (29.0, 46.0)


def _k(pt):
    u = NOSE_TRACE[0] + HEAD_K * (pt[0] - NOSE_TRACE[0])
    v = NOSE_TRACE[1] + HEAD_K * (pt[1] - NOSE_TRACE[1])
    pu = NOSE_TRACE[0] + HEAD_K * (PIVOT_TRACE[0] - NOSE_TRACE[0])
    pv = NOSE_TRACE[1] + HEAD_K * (PIVOT_TRACE[1] - NOSE_TRACE[1])
    c, s = math.cos(HEAD_TILT), math.sin(HEAD_TILT)
    du, dv = u - pu, v - pv
    return (pu + c * du + s * dv, pv - s * du + c * dv)


HEAD_STAND = [_k(q) for q in HEAD_TRACE]
HEAD_TOP = sorted(_k(q) for q in HEAD_TRACE[:9])
EAR_STAND = (*_k((23.2, 32.5)), 3.8, 3.3)
EYE_STAND = _k((17.3, 39.7))
NOSTRIL_STAND = _k((1.2, 41.6))
EAR_AT_STAND = _k((23.0, 32.1))
CHEEK_STAND = _k((16.0, 49.0))
MOUTH_STAND = _k((6.0, 53.0))
EAR_N = 3.0
HEAD_STAND_A = 0.05
HEAD_STAND_AT = _k(PIVOT_TRACE)
HEAD_WALK_A = HEAD_STAND_A + 0.2


def _home(pt):
    c, s = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    du, dv = pt[0] - HEAD_STAND_AT[0], pt[1] - HEAD_STAND_AT[1]
    return (c * du - s * dv, s * du + c * dv)


def _place():
    xs = [_home(q)[0] for q in HEAD_STAND]
    cx, cy, rx, ry = EAR_STAND
    ys = [_home((cx + rx * math.cos(t), cy + ry * math.sin(t)))[1]
          for t in np.linspace(0, 2 * math.pi, 64)]
    return (int(round(0.4 - min(xs))), int(round(0.2 - min(ys))))


HEAD_PIVOT = _place()


def _local(pt):
    du, dv = _home(pt)
    return (HEAD_PIVOT[0] + du, HEAD_PIVOT[1] + dv)


def _ilocal(pt):
    x, y = _local(pt)
    return (int(round(x)), int(round(y)))


HEAD_OUTLINE = [_local(q) for q in HEAD_STAND]
EAR = (*_local(EAR_STAND[:2]), EAR_STAND[2], EAR_STAND[3])
EYE = _ilocal(EYE_STAND)
NOSTRIL = _ilocal(NOSTRIL_STAND)
EAR_AT = _ilocal(EAR_AT_STAND)
CHEEK_AT = _ilocal(CHEEK_STAND)
MOUTH_AT = _ilocal(MOUTH_STAND)
HEAD_LEN = int(round(max(x for x, _ in HEAD_OUTLINE))) - 3
JAW = int(round(max(y for _, y in HEAD_OUTLINE)))
MUZZLE = 12

SPINE_V = 48.0
BARREL_U0 = 28.0
BARREL_TOP = [
    (28, 44), (28.4, 38), (29.8, 34.0), (32, 32.0), (36, 31.2), (42, 31.0), (48, 30.3),
    (54, 29.0), (60, 27.3), (66, 25.2), (72, 23.4), (78, 22.0), (84, 21.0), (90, 20.4),
    (96, 20.4), (102, 21.2), (108, 23.0), (113, 25.4), (117.5, 28.4), (121.5, 31.8),
    (124.5, 35.6), (126.8, 40.2), (128.0, 45.2), (128.4, 49.6), (128.2, 52.6),
]
BARREL_BOT = [
    (28, 46), (28.6, 51), (29.6, 54.0), (31.2, 55.6), (33.5, 56.8), (36.5, 58.6), (40.0, 61.6),
    (44.0, 65.2), (48.0, 67.8), (54, 70.0), (62, 71.0), (70, 71.3), (78, 70.8), (86, 69.4),
    (93, 67.6), (99, 65.6), (104.5, 63.4), (109.5, 61.6), (114.5, 59.8), (119.5, 58.0),
    (123.5, 55.8), (126.5, 54.0), (128.2, 52.6),
]
WIDE = 0.9
WIDE_K = [(0.0, 0.84), (12.0, 0.9), (26.0, 0.99), (42.0, 1.08), (64.0, 1.08), (84.0, 1.0),
          (100.0, 0.95)]


def catmull(pts, n=10, closed=True):
    p = [np.array(q, float) for q in pts]
    m = len(p)
    out = []
    rng = range(m) if closed else range(m - 1)
    for i in rng:
        p0 = p[(i - 1) % m] if closed or i > 0 else p[0]
        p1, p2 = p[i], p[(i + 1) % m]
        p3 = p[(i + 2) % m] if closed or i + 2 < m else p[-1]
        for k in range(n):
            t = k / n
            t2, t3 = t * t, t * t * t
            out.append(0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2
                              + (-p0 + 3 * p1 - 3 * p2 + p3) * t3))
    if not closed:
        out.append(p[-1])
    return [tuple(q) for q in out]


def profile():
    outline = catmull(BARREL_TOP, closed=False) + catmull(BARREL_BOT[::-1], closed=False)
    k = 10
    u0, u1 = BARREL_U0, max(u for u, _ in BARREL_TOP)
    w = int((u1 - u0) * k) + 4
    img = Image.new("L", (w, 100 * k), 0)
    ImageDraw.Draw(img).polygon([((u - u0) * k, v * k) for u, v in outline], fill=255)
    m = np.array(img) > 127
    s, top, bot = [], [], []
    for x in range(w):
        col = np.nonzero(m[:, x])[0]
        if len(col):
            s.append((x + 0.5) / k)
            top.append(col[0] / k)
            bot.append((col[-1] + 1) / k)
    return np.array(s), np.array(top), np.array(bot)


PROF_S, PROF_TOP, PROF_BOT = profile()
BARREL_LEN = PROF_S[-1]


def _stand_of(X, Y):
    c, si = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    return HEAD_STAND_AT[0] + c * X + si * Y, HEAD_STAND_AT[1] - si * X + c * Y


FACE_BAND = 4.3
FACE_NOSE = 0.1


def head_shade(X, Y):
    su, sv = _stand_of(X, Y)
    band = FACE_BAND + 0.0 * su
    band += FACE_NOSE * np.clip((27.0 - su) / 19.0, 0, 1)
    top = np.interp(su, [u for u, _ in HEAD_TOP], [v for _, v in HEAD_TOP])
    behind = np.clip((su - EAR_STAND[0] - 1.0) / 5.0, 0, 1)
    band -= 0.8 * np.clip((7.0 - (sv - top)) / 5.0, 0, 1) * behind
    band += 0.15 * np.exp(-((su - CHEEK_STAND[0]) ** 2 / 70.0 + (sv - CHEEK_STAND[1]) ** 2 / 24.0))
    return band - head_jaw(X + HEAD_PIVOT[0], Y + HEAD_PIVOT[1])


def head_jaw(x, y):
    return 1.1 * np.clip((y - (JAW - 6.0)) / 5.0, 0, 1) * np.clip((x - 10.0) / 8.0, 0, 1)


def ear_mask(su, sv):
    cx, cy, rx, ry = EAR_STAND
    dy = np.where(sv > cy, 0.0, np.abs((sv - cy) / ry))
    return (np.abs((su - cx) / rx) ** EAR_N + dy ** EAR_N <= 1.0) & (sv <= cy + ry)


def head_raster():
    x0, y0, x1, y1 = -4, -4, 60, 50
    w, h = (x1 - x0) * SS, (y1 - y0) * SS
    img = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(img)
    d.polygon([((x - x0) * SS, (y - y0) * SS) for x, y in catmull(HEAD_OUTLINE, 8)], fill=255)
    m = np.array(img) > 127
    ys = (np.arange(h) + 0.5) / SS + y0
    xs = (np.arange(w) + 0.5) / SS + x0
    X, Y = np.meshgrid(xs - HEAD_PIVOT[0], ys - HEAD_PIVOT[1])
    c, si = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    su = HEAD_STAND_AT[0] + c * X + si * Y
    sv = HEAD_STAND_AT[1] - si * X + c * Y
    e = ear_mask(su, sv)
    band = head_shade(X, Y)
    band = np.where(m, band, -1.0)
    band[e] = 3.3
    return band, x0, y0


HEAD_BAND, HEAD_X0, HEAD_Y0 = head_raster()

HEAD_HALF_W = [(0.0, 10.4), (5.8, 11.8), (14.0, 12.6), (23.0, 12.8), (35.0, 12.8), (46.0, 11.8)]
EAR_Z, EAR_T = 6.7, 1.4


def head_volume():
    h, w = HEAD_BAND.shape
    ys = (np.arange(h) + 0.5) / SS + HEAD_Y0
    xs = (np.arange(w) + 0.5) / SS + HEAD_X0
    X, Y = np.meshgrid(xs - HEAD_PIVOT[0], ys - HEAD_PIVOT[1])
    c, si = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    su = HEAD_STAND_AT[0] + c * X + si * Y
    sv = HEAD_STAND_AT[1] - si * X + c * Y
    ear = ear_mask(su, sv) & (HEAD_BAND >= 0)
    body = (HEAD_BAND >= 0) & ~ear
    rows = np.arange(h)[:, None].repeat(w, 1).astype(float)
    any_ = body.any(0)
    top = np.where(any_, np.where(body, rows, np.inf).min(0), 0.0)
    bot = np.where(any_, np.where(body, rows, -np.inf).max(0), 0.0)
    mid = np.broadcast_to((top + bot) / 2, (h, w))
    half = np.broadcast_to(np.maximum((bot - top) / 2, 1.0), (h, w))
    srel = np.clip((rows - mid) / half, -1, 1)
    rel = np.abs(srel)
    wmax = np.interp(X + HEAD_PIVOT[0], [a for a, _ in HEAD_HALF_W], [b for _, b in HEAD_HALF_W])
    half_w = np.maximum(wmax * (1 - rel ** 3) ** (1 / 3), 0.5)
    jj, ii = np.nonzero(HEAD_BAND >= 0)
    us, vs = [], []
    for oy in (0.25, 0.75):
        for ox in (0.25, 0.75):
            us.append((ii + ox) / SS + HEAD_X0)
            vs.append((jj + oy) / SS + HEAD_Y0)
    k = 4
    t = lambda a: np.tile(a[jj, ii], k)
    jaw = head_jaw(X + HEAD_PIVOT[0], Y + HEAD_PIVOT[1])
    return (np.concatenate(us), np.concatenate(vs), t(HEAD_BAND), t(half_w), t(ear),
            t(srel), t(half / SS), t(wmax), t(jaw))


HEAD_VOL = head_volume()
HEAD_AXIS_V = float(HEAD_PIVOT[1])


def head_roll_points(roll):
    U, V, B, W, E, R, H, WM, J = HEAD_VOL
    if abs(roll) < 1e-9:
        return U, V, np.zeros(len(U)), B
    c, s = math.cos(roll), math.sin(roll)
    hb = ~E
    us, vs, zs, bs = [], [], [], []
    for k in np.linspace(-1.0, 1.0, 9):
        z = k * W[hb]
        ndv = np.sign(R[hb]) * R[hb] ** 2 / H[hb]
        nz = np.sign(k) * (np.abs(z) / WM[hb]) ** 2 / WM[hb]
        nn = np.maximum(np.hypot(ndv, nz), 1e-6)
        up0 = -ndv / nn
        up1 = -(ndv * c - nz * s) / nn
        light = light_of
        had = np.where(up0 < 0, -J[hb] * np.clip(-up0, 0, 1), 0.0)
        us.append(U[hb]); vs.append(V[hb]); zs.append(z)
        bs.append(B[hb] + light(up1) - had)
    for side in (1.0, -1.0):
        for k in (-1.0, 0.0, 1.0):
            us.append(U[E]); vs.append(V[E]); zs.append(np.full(E.sum(), side * EAR_Z + k * EAR_T))
            bs.append(B[E])
    u, v, z, b = (np.concatenate(x) for x in (us, vs, zs, bs))
    dv = v - HEAD_AXIS_V
    return u, HEAD_AXIS_V + dv * c - z * s, dv * s + z * c, np.clip(b, 0.0, 9.0)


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


REST = Pose("rest", None)
REST.neck = (HEAD_STAND_AT[0] - BARREL_U0, SPINE_V - HEAD_STAND_AT[1])
REST.scruff = 0.0


def alpha_of(p):
    if p.alpha is not None:
        return p.alpha
    ks = np.array([k[0] for k in p.knots])
    ka = np.array([k[1] for k in p.knots])
    return np.interp(PROF_S, ks, ka)


def spine(p):
    a = alpha_of(p)
    ds = np.diff(PROF_S, prepend=PROF_S[0]) * p.len_k
    t = np.stack([np.cos(a), np.sin(a)], 1)
    P = np.cumsum(t * ds[:, None], 0)
    P = P - P[0] + np.array(p.anchor, float)
    n = np.stack([np.sin(a), -np.cos(a)], 1)
    return P, t, n, a


def station(p, s):
    P, t, n, a = spine(p)
    i = int(np.clip(np.searchsorted(PROF_S, s), 0, len(PROF_S) - 1))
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


_BONES = {}


def stand_bones(hind):
    if hind not in _BONES:
        leg = next(g for g in stand().legs if g.hind == hind and g.near)
        _BONES[hind] = [math.dist(a, b) for a, b in zip(leg.pts, leg.pts[1:])]
    return _BONES[hind]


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
    pts = [(*from_world(REST, s, q), side * d) for q, d in zip(pts, dls)]
    return Leg(hind, near, true_bones(hind, pts))


def leg_pose(p, hind, near, pts, dls=None, fur=None):
    s = HIND_S if hind else FORE_S
    side = 1 if near else -1
    dls = dls or [LEG_DL] * len(pts)
    body = [(*from_world(p, s, q), side * d) for q, d in zip(pts, dls)]
    return Leg(hind, near, true_bones(hind, body), furred=fur)


def leg_world(p, hind, near, pts, dls=None):
    s = HIND_S if hind else FORE_S
    side = 1 if near else -1
    dls = dls or [LEG_DL] * len(pts)
    return Leg(hind, near, [(*from_world(p, s, q), side * d) for q, d in zip(pts, dls)])


class Canvas:
    def __init__(self):
        self.z = np.full((RH * SS, RW * SS), -1e9)
        self.b = np.full((RH * SS, RW * SS), -1.0)
        self.g = np.zeros((RH * SS, RW * SS))

    def splat(self, u, v, z, band, grey=None):
        if grey is None:
            grey = np.zeros(len(u))
        iu = np.floor((u - RU0) * SS).astype(int)
        iv = np.floor((v - RV0) * SS).astype(int)
        ok = (iu >= 0) & (iu < RW * SS) & (iv >= 0) & (iv < RH * SS)
        iu, iv, z, band, grey = iu[ok], iv[ok], z[ok], band[ok], grey[ok]
        if len(iu) == 0:
            return
        idx = iv * (RW * SS) + iu
        o = np.lexsort((z, idx))
        idx, z, band, grey = idx[o], z[o], band[o], grey[o]
        last = np.r_[idx[1:] != idx[:-1], True]
        idx, z, band, grey = idx[last], z[last], band[last], grey[last]
        zf, bf, gf = self.z.reshape(-1), self.b.reshape(-1), self.g.reshape(-1)
        win = z > zf[idx]
        zf[idx[win]] = z[win]
        bf[idx[win]] = band[win]
        gf[idx[win]] = grey[win]

    def greys(self):
        sh = lambda a: a.reshape(RH, SS, RW, SS).transpose(0, 2, 1, 3).reshape(RH, RW, SS * SS)
        b, g = sh(self.b), sh(self.g)
        filled = b >= 0
        return np.where(filled, g, 0).sum(2) / np.maximum(filled.sum(2), 1) > DITHER

    def capsule(self, a, b, r0, r1, band, floor=None, bulge=0.3, rim=0.0):
        (ua, va, za), (ub, vb, zb) = a, b
        r = max(r0, r1)
        lo_u, hi_u = min(ua, ub) - r - 1, max(ua, ub) + r + 1
        lo_v, hi_v = min(va, vb) - r - 1, max(va, vb) + r + 1
        us = (np.arange(math.floor(lo_u * SS), math.ceil(hi_u * SS)) + 0.5) / SS
        vs = (np.arange(math.floor(lo_v * SS), math.ceil(hi_v * SS)) + 0.5) / SS
        U, V = np.meshgrid(us, vs)
        du, dv = ub - ua, vb - va
        L2 = du * du + dv * dv
        t = np.clip(((U - ua) * du + (V - va) * dv) / L2, 0, 1) if L2 > 1e-9 else U * 0
        d = np.hypot(U - (ua + t * du), V - (va + t * dv))
        rr = r0 + (r1 - r0) * t
        m = d <= rr
        if floor is not None:
            m &= V < floor
        z = za + (zb - za) * t + bulge * np.sqrt(np.maximum(rr * rr - d * d, 0))
        b0, b1 = band if isinstance(band, tuple) else (band, band)
        bb = b0 + (b1 - b0) * t
        if rim:
            bb = bb - rim * np.clip((d / np.maximum(rr, 1e-6) - 0.62) / 0.38, 0, 1)
        self.splat(U[m], V[m], z[m], bb[m])

    def pixels(self):
        b = self.b.reshape(RH, SS, RW, SS).transpose(0, 2, 1, 3).reshape(RH, RW, SS * SS)
        filled = (b >= 0).sum(2)
        mean = np.where(b >= 0, b, 0).sum(2) / np.maximum(filled, 1)
        thr = DITHER
        q = np.clip(np.floor(mean + thr), 0, 9).astype(int)
        return np.where(filled * 2 >= SS * SS, q, -1)


DITHER = np.random.default_rng(12).random((RH, RW))


BARREL_FUR = [(0.0, 2.6), (0.5, 2.85), (0.9, 3.3), (1.2, 3.9), (1.5, 4.5), (1.8, 4.95),
              (2.1, 5.1), (2.4, 5.0), (2.8, 4.7), (math.pi, 4.6)]


BELLY_ROLL = [(1.6, 0.0), (2.1, 0.65), (2.6, 1.05), (math.pi, 1.25)]
NECK_DARK = 0.6
RUMP_RIM = 0.8
RUMP_DARK = (78.0, 99.0, 0.7)
LIGHT_UP = 0.15
SHADE = 0.35


def light_of(up):
    return LIGHT_UP * np.clip(up, 0, 1) - SHADE * np.clip(-up, 0, 1)


def tuck_of(p):
    if p.tuck_s is not None:
        return p.tuck_s
    lo, mid, hi = p.tuck_at
    return p.tuck * np.interp(PROF_S, [lo, mid, hi], [0.0, 1.0, 0.0])


def barrel_points(p):
    P, t, n, a = spine(p)
    top, bot = PROF_TOP, PROF_BOT
    A = (bot - top) / 2 * (1 + (p.depth_k - 1) * PROF_S / BARREL_LEN)
    E = SPINE_V - (top + bot) / 2
    B = WIDE * A * np.interp(PROF_S, [k for k, _ in WIDE_K], [w for _, w in WIDE_K])
    step = 0.12
    ss = np.arange(0, len(PROF_S), max(1, int(round(step / (PROF_S[1] - PROF_S[0])))))
    th = np.linspace(0, 2 * np.pi, int(2 * np.pi * A.max() / 0.12), endpoint=False)
    S, T = np.meshgrid(ss, th, indexing="ij")
    a_ = A[S]
    h = E[S] + a_ * np.cos(T)
    tw = tuck_of(p)
    if tw.any():
        h = h - np.where(np.cos(T) < 0, tw[S] * a_ * np.cos(T), 0.0)
    if p.scruff:
        w = np.clip((NECK_SLOPE_TO - PROF_S[S]) / (NECK_SLOPE_TO - 4.0), 0, 1)
        h = h - np.where(np.cos(T) > 0, p.scruff * w * np.cos(T), 0.0)
    l = B[S] * np.sin(T)
    c, si = math.cos(p.roll), math.sin(p.roll)
    off = h * c + l * si
    u = P[S, 0] + off * n[S, 0]
    v = P[S, 1] + off * n[S, 1]
    z = -h * si + l * c
    d = np.abs(np.angle(np.exp(1j * T)))
    nh, nl = np.cos(T) / np.maximum(a_, 1e-3), np.sin(T) / np.maximum(B[S], 1e-3)
    nn = np.hypot(nh, nl)
    up = (nh * c + nl * si) / nn * np.cos(a[S])
    fur = np.interp(d, [k for k, _ in BARREL_FUR], [b for _, b in BARREL_FUR])
    if p.roll:
        fur = fur + (1 - c) / 2 * np.interp(d, [k for k, _ in BELLY_ROLL], [b for _, b in BELLY_ROLL])
    band = fur + light_of(up)
    band -= NECK_DARK * np.clip((34.0 - PROF_S[S]) / 22.0, 0, 1) * (0.6 + 0.4 * np.clip(np.cos(T) + 0.3, 0, 1))
    g = np.minimum(np.gradient(A, PROF_S), 0.0)
    band -= RUMP_RIM * (1.0 - 1.0 / np.sqrt(1.0 + g[S] ** 2))
    r0, r1, rk = RUMP_DARK
    band -= rk * np.clip((PROF_S[S] - r0) / (r1 - r0), 0, 1) * np.clip(np.cos(T) + 0.4, 0, 1)
    return u.ravel(), v.ravel(), z.ravel(), band.ravel()


def head_map(hp, u, v):
    a, sx, sy, au, av = hp[:5]
    s, c = math.sin(a), math.cos(a)
    du, dv = u - HEAD_PIVOT[0], v - HEAD_PIVOT[1]
    return au + c * sx * du + s * sy * dv, av - s * sx * du + c * sy * dv


def head_points(hp):
    u, v, z, b = head_roll_points(hp[5] if len(hp) > 5 else 0.0)
    fu, fv = head_map(hp, u, v)
    return fu, fv, b, z


def head_slices():
    out = []
    U, V, E, WM = HEAD_VOL[0], HEAD_VOL[1], HEAD_VOL[4], HEAD_VOL[7]
    for u in range(int(HEAD_X0), int(HEAD_X0) + HEAD_BAND.shape[1] // SS):
        m = (~E) & (U >= u) & (U < u + 1)
        if not m.any():
            continue
        out.append((u, float(V[m].min() - 0.125), float(V[m].max() + 0.125), float(WM[m].mean())))
    return out


def roll_feature(hp, u, v):
    roll = hp[5] if len(hp) > 5 else 0.0
    if abs(roll) > 1e-3:
        sl = {c: (t, b, w) for c, t, b, w in head_slices()}
        t, b, w = sl.get(int(math.floor(u)), (0.0, 0.0, 0.0))
        if v < t:
            w = EAR_Z
        else:
            mid, half = (t + b) / 2, max((b - t) / 2, 1.0)
            rel = min(abs(v - mid) / half, 1.0)
            w = w * (1 - rel ** 3) ** (1 / 3)
        c, s_ = math.cos(roll), math.sin(roll)
        z = w if c >= 0 else -w
        v = HEAD_AXIS_V + (v - HEAD_AXIS_V) * c - z * s_
    return head_map(hp, u, v)


def resolve(p):
    if p.ground:
        _, v, _, _ = barrel_points(p)
        dv = GROUND - 0.01 + p.sink - v.max()
        p.anchor = (p.anchor[0], p.anchor[1] + dv)
    if p.head_hp is not None:
        hp = tuple(p.head_hp) + ((0.0,) if len(p.head_hp) < 6 else ())
    else:
        if p.head_at is not None:
            at = p.head_at
        else:
            s, hh = p.neck
            ((u, v, _),) = to_world(p, s, [(0.0, hh, 0.0)])
            at = (u + p.head_off[0], v + p.head_off[1])
        hp = (p.head_a, 1.0, p.head_sy, at[0], at[1], p.head_roll)
        if p.head_ground:
            fv = head_points(hp)[1]
            hp = hp[:4] + (hp[4] + GROUND - 0.3 - fv.max() + p.head_sink,) + hp[5:]
    return p, hp


SUNK_DROP = 2.0
JOWL_NEAR = 2.0


THROAT_FILL = False


def throat_points(fu, fv, fb, start, slope, cap, w=1.0):
    if w < 1.0 or not THROAT_FILL:
        return np.zeros(0), np.zeros(0), np.zeros(0)
    cols = np.floor(fu * SS).astype(int)
    chin = fu[fv > fv.max() - 1.0].min() + start
    us, vs, bs = [], [], []
    for c in np.unique(cols[fu >= chin]):
        m = np.flatnonzero(cols == c)
        i = m[np.argmax(fv[m])]
        n = int(min((c / SS - chin) * slope, cap, GROUND - fv[i]) * SS)
        if n <= 0:
            continue
        b = fb[i]
        us.append(np.full(n, (c + 0.5) / SS))
        vs.append(fv[i] + (np.arange(n) + 0.5) / SS)
        bs.append(np.full(n, b))
    if not us:
        return np.zeros(0), np.zeros(0), np.zeros(0)
    return np.concatenate(us), np.minimum(np.concatenate(vs), GROUND - 0.01), np.concatenate(bs)


def jowl_points(fu, fv, fb):
    cols = np.floor(fu * SS).astype(int)
    chin = cols[fv > fv.max() - 0.5].min()
    us, vs, bs = [], [], []
    for c in np.unique(cols[cols >= chin]):
        m = np.flatnonzero(cols == c)
        i = m[np.argmax(fv[m])]
        n = int((GROUND - fv[i]) * SS)
        if n <= 0:
            continue
        us.append(np.full(n, (c + 0.5) / SS))
        vs.append(fv[i] + (np.arange(n) + 0.5) / SS)
        bs.append(np.full(n, fb[i]))
    if not us:
        return np.zeros(0), np.zeros(0), np.zeros(0)
    return np.concatenate(us), np.minimum(np.concatenate(vs), GROUND - 0.01), np.concatenate(bs)


def render(p, grey=False):
    p, hp = resolve(p)
    cv = Canvas()
    floor = GROUND if p.clamp else None
    for leg in p.legs:
        w = to_world(p, leg.s, leg.pts)
        r, b = leg.radii, leg.bands
        if floor is not None:
            w = [(u, min(v, GROUND - rr), z) for (u, v, z), rr in zip(w, r)]
        cut = floor if floor is not None else (None if p.below else GROUND)
        for k in range(len(w) - 1):
            cv.capsule(w[k], w[k + 1], r[k], r[k + 1], b[k], cut, rim=leg.rim if k == 0 else 0.0)
    u, v, z, band = barrel_points(p)
    if floor is not None:
        keep = v < GROUND + SUNK_DROP
        u, v, z, band = u[keep], v[keep], z[keep], band[keep]
        v = np.minimum(v, GROUND - 0.01)
    cv.splat(u, v, z, band)
    fu, fv, fb, fz = head_points(hp)
    if p.throat is not None and len(p.throat) > 3 and p.throat[3] < 1.0 and abs(hp[5]) < 1e-9:
        fb = fb + (1.0 - p.throat[3]) * head_jaw(HEAD_VOL[0], HEAD_VOL[1])
    mg = muzzle_grey(hp)
    if floor is not None:
        keep = fv < GROUND
        fu, fv, fb, fz, mg = fu[keep], fv[keep], fb[keep], fz[keep], mg[keep]
        fv = np.minimum(fv, GROUND - 0.01)
    cv.splat(fu, fv, 1e6 + fz, fb, mg)
    if floor is not None and len(fv) and GROUND - fv.max() < JOWL_NEAR and abs(hp[5]) < 0.05:
        ju, jv, jb = jowl_points(fu, fv, fb)
        cv.splat(ju, jv, np.full(len(ju), -1e8), jb)
    if p.throat is not None and len(fv):
        tu, tv, tb = throat_points(fu, fv, fb, *p.throat)
        cv.splat(tu, tv, np.full(len(tu), -1e8), tb)
    px = tidy(cv.pixels())
    if grey:
        return px, hp, cv.greys() & (px >= 0)
    return px, hp


MUZZLE_GREY = (5.0, 36.0)


def muzzle_grey(hp):
    u = head_roll_points(hp[5] if len(hp) > 5 else 0.0)[0]
    a, b = MUZZLE_GREY
    return np.clip((b - u) / (b - a), 0.0, 1.0)


def tidy(px):
    px = px.copy()
    for _ in range(2):
        pad = np.pad(px, 1, constant_values=-1)
        nb = np.stack([pad[:-2, 1:-1], pad[2:, 1:-1], pad[1:-1, :-2], pad[1:-1, 2:]])
        filled = nb >= 0
        cnt = filled.sum(axis=0)
        mean = np.where(filled, nb, 0).sum(axis=0) / np.maximum(cnt, 1)
        hole = (px < 0) & (cnt >= 3)
        px[hole] = np.rint(mean[hole]).astype(px.dtype)
        lone = (px == 0) & (cnt == 4) & (np.where(filled, nb, 99) > 0).all(axis=0)
        px[lone] = np.where(filled, nb, 99).min(axis=0)[lone]
    return fill_pockets(px)


POCKET_MAX = 30


def fill_pockets(px, most=None):
    most = POCKET_MAX if most is None else most
    empty = px < 0
    out = np.zeros_like(empty)
    out[0, :], out[-1, :], out[:, 0], out[:, -1] = empty[0, :], empty[-1, :], empty[:, 0], empty[:, -1]
    while True:
        grow = out.copy()
        grow[1:, :] |= out[:-1, :]
        grow[:-1, :] |= out[1:, :]
        grow[:, 1:] |= out[:, :-1]
        grow[:, :-1] |= out[:, 1:]
        grow &= empty
        if (grow == out).all():
            break
        out = grow
    pocket = empty & ~out
    if not pocket.any():
        return px
    px = px.copy()
    H, W = px.shape
    seen = np.zeros_like(pocket)
    for y0, x0 in zip(*np.nonzero(pocket)):
        if seen[y0, x0]:
            continue
        stack, comp = [(y0, x0)], []
        seen[y0, x0] = True
        while stack:
            y, x = stack.pop()
            comp.append((y, x))
            for yy, xx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if 0 <= yy < H and 0 <= xx < W and pocket[yy, xx] and not seen[yy, xx]:
                    seen[yy, xx] = True
                    stack.append((yy, xx))
        if len(comp) > most:
            continue
        rim = [px[yy, xx] for y, x in comp for yy, xx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1))
               if 0 <= yy < H and 0 <= xx < W and px[yy, xx] >= 0]
        band = int(round(sum(rim) / len(rim))) if rim else 0
        for y, x in comp:
            px[y, x] = band
    return px


def ik(hip, foot, l1, l2, bend):
    hx, hy = hip
    fx, fy = foot
    d0 = math.hypot(fx - hx, fy - hy)
    d = min(d0, l1 + l2 - 1e-3)
    a = (l1 * l1 - l2 * l2 + d * d) / (2 * d)
    hgt = math.sqrt(max(l1 * l1 - a * a, 0))
    ux, uy = (fx - hx) / max(d0, 1e-6), (fy - hy) / max(d0, 1e-6)
    mx, my = hx + a * ux, hy + a * uy
    return (mx - uy * hgt * bend, my + ux * hgt * bend)


def world_of(p, s, dh):
    ((u, v, _),) = to_world(p, s, [(0.0, dh, 0.0)])
    return (u, v)


def shoulder_of(p):
    return world_of(p, FORE_S, SPINE_V - SHOULDER[1])


def hip_of(p):
    return world_of(p, HIND_S, SPINE_V - HIP[1])


def fore_on_ground(p, near, x, lift=0.0, reach=0.0):
    sh = shoulder_of(p)
    sh = (sh[0] + FORE_SCAP * (x - (FORE_X + (0.0 if near else FAR_DX))), sh[1])
    wrist = (x, GROUND - FORE_R[2] - lift)
    heel = 0.0
    full = sum(FORE_LEN) - 0.05
    d = math.dist(sh, wrist)
    if d > full:
        k = full / d
        w2 = (sh[0] + (wrist[0] - sh[0]) * k, sh[1] + (wrist[1] - sh[1]) * k)
        heel = wrist[1] - w2[1]
        wrist = w2
    if lift > 0.5:
        k = min(1.0, lift / 6.0)
        toe = (wrist[0] - 1.5 + 2.5 * k, wrist[1] + 2.0 + 1.5 * k)
    elif heel > 0.3:
        dy = min(GROUND - FORE_R[3] - wrist[1], FORE_TOE)
        toe = (wrist[0] - math.sqrt(max(FORE_TOE ** 2 - dy * dy, 0.0)), wrist[1] + dy)
    else:
        toe = (wrist[0] - 3.0 - reach, GROUND - FORE_R[3])
    if reach == 0.0:
        dx, dy = toe[0] - wrist[0], toe[1] - wrist[1]
        k = FORE_TOE / max(math.hypot(dx, dy), 1e-6)
        toe = (wrist[0] + dx * k, wrist[1] + dy * k)
    elbow = ik(sh, wrist, *FORE_LEN, -1)
    return leg_world(p, False, near, [sh, elbow, wrist, toe])


def hind_on_ground(p, near, x, lift=0.0):
    hp = hip_of(p)
    if lift < 0.5:
        hock = (x + 0.5, GROUND - HOCK_UP)
        ball = (hock[0] - math.sqrt(HIND_META ** 2 - (HOCK_UP - HIND_R[3]) ** 2),
                GROUND - HIND_R[3])
        toe = (ball[0] - HIND_TOE, GROUND - HIND_R[4])
    else:
        hock = (x + 1.0, GROUND - HOCK_UP - lift)
        a = math.radians(55.0)
        ball = (hock[0] - HIND_META * math.cos(a), hock[1] + HIND_META * math.sin(a))
        toe = (ball[0] - HIND_TOE * 0.6, ball[1] + HIND_TOE * 0.8)
    knee = ik(hp, hock, *HIND_LEN, +1)
    leg = leg_world(p, True, near, [hp, knee, hock, ball, toe],
                    dls=[THIGH_DL, 13.0, 9.0, 8.0, 8.0])
    if near:
        leg.rim = THIGH_RIM
    return leg


def four(p, fore_x, hind_x, fore_lift=(0, 0), hind_lift=(0, 0), reach=(0, 0)):
    out = []
    for i, near in ((1, False), (0, True)):
        out.append(fore_on_ground(p, near, fore_x[i], fore_lift[i], reach[i]))
        out.append(hind_on_ground(p, near, hind_x[i], hind_lift[i]))
    return out


FORE_X = SHOULDER[0] + 7.0
HIND_X = HIP[0] - 6.0
THIGH_RIM = 1.3
FAR_DX = 3.0
FORE_SCAP = 0.4
FORE_TOE = 6.0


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
    dt0, dh0 = from_world(REST, s, HIP if hind else SHOULDER)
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
        p.tuck_s = tuck_of(p) + LIE_LIFT[0] * np.interp(PROF_S, LIE_LIFT[1], [0.0, 1.0, 1.0, 0.0])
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


_HIPS = {}


def near_hip_u(p):
    leg = next(g for g in p.legs if g.hind and g.near)
    ((u, _, _),) = to_world(p, leg.s, [leg.pts[0]])
    return u


def change_shift(p):
    m = re.fullmatch(r"([012])to([012])q(\d)", p.name)
    if not m:
        return 0
    x, y, q = int(m.group(1)), int(m.group(2)), int(m.group(3))
    ends = {0: seated, 1: stand, 2: lie}
    for e in (x, y):
        if e not in _HIPS:
            _HIPS[e] = near_hip_u(resolve(ends[e]())[0])
    k = q / (SIL_STEPS + 1)
    want = _HIPS[x] + (_HIPS[y] - _HIPS[x]) * k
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


BROWN, LIGHT, DARK = (0x8A, 0x5E, 0x44), (0xCA, 0x96, 0x72), (0x2C, 0x22, 0x1C)
NIGHT = (0x10, 0x10, 0x18)
BG = (0x10, 0x12, 0x18)


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def shade(c, k):
    return tuple(max(0, min(255, round(x * (1 + k)))) for x in c)


def dull(c, k):
    lum = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2]
    return lerp(c, tuple(max(0, min(255, round(lum + d))) for d in (6, 0, -8)), k)


BACK_DULL = 0.38
BACK_DARK = 0.48
LEG_DARK = 0.8


LIE_DRY = 0.35


def sandy(c):
    lum = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2]
    g = tuple(max(0, min(255, round(lum + d))) for d in (10, 2, -14))
    return rshade(lerp(c, g, 0.55), 0.7)


def lying_of(name):
    if name in ("lie", "tip", "side", "back", "kick", "tipback"):
        return 1.0
    if name in ("liechin", "roll_a", "roll_b", "roll_c", "roll_d", "roll_e", "roll_f"):
        return 1.0
    if len(name) == 6 and name[1:3] == "to" and name[4] == "q":
        k = int(name[5]) / 8
        return (name[0] == "2") * (1 - k) + (name[3] == "2") * k
    return 0.0


def tones(coat=BROWN, light=LIGHT, dark=DARK, dry=0.0):
    t = [rshade(dull(lerp(coat, dark, 0.6), BACK_DULL), -0.25),
         dull(lerp(coat, dark, BACK_DARK), BACK_DULL), coat,
         lerp(coat, light, 0.55), lerp(light, (0xFF, 0xF6, 0xE8), 0.3)]
    t = [lerp(c, sandy(c), dry) for c in t]
    leg = lerp(t[0], lerp(dark, NIGHT, 0.5), LEG_DARK)
    return t + [leg]


def rshade(c, k):
    return lerp(c, (255, 255, 255), k * 0.18) if k >= 0 else lerp(c, (0, 0, 0), -k * 0.25)


def grey_of(c):
    lum = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2]
    g = tuple(max(0, min(255, round(lum + d))) for d in MUZZLE_TINT)
    return lerp(c, g, MUZZLE_MIX)


MUZZLE_TINT = (2, 0, -2)
MUZZLE_MIX = 0.35


def ramp(m, tone):
    keys = [(0.0, tone[5]), (1.0, tone[0]), (3.0, tone[1]), (5.0, tone[2]), (7.0, tone[3]),
            (9.0, tone[4])]
    m = min(max(m, 0.0), 9.0)
    for (a, ca), (b, cb) in zip(keys, keys[1:]):
        if m <= b:
            return lerp(ca, cb, (m - a) / (b - a))
    return keys[-1][1]


def preview(px, hp, w=96, h=22, hh=16, x0=10.0, gy=18, gm=None, dry=0.0):
    s = 2 * hh / TH_OUT
    rpp = s / 2
    tone = tones(dry=dry)

    def uv(x, y):
        v = TH - (gy + 1 - y) / rpp
        u = (x - x0) / s
        return math.floor(u), math.floor(v)

    def get(u, v):
        if RU0 <= u < RU0 + RW and RV0 <= v < RV0 + RH:
            return px[v - RV0, u - RU0]
        return -1

    cells = {}
    for y in range(h):
        for x in range(w):
            bits = 0
            for j in range(3):
                for i in range(2):
                    u, v = uv(x + (i + 0.5) / 2, y + (j + 0.5) / 3)
                    if get(u, v) >= 0:
                        bits |= 1 << (j * 2 + i)
            if not bits:
                continue
            tot, n, ng = 0, 0, 0
            for j in range(6):
                for i in range(4):
                    u, v = uv(x + (i + 0.5) / 4, y + (j + 0.5) / 6)
                    b = get(u, v)
                    if b >= 0:
                        tot += b
                        n += 1
                        ng += gm is not None and bool(gm[v - RV0, u - RU0])
            m = tot / n if n else 4.5
            col = ramp(m, tone)
            if ng:
                col = lerp(col, grey_of(col), ng / n)
            cells[(x, y)] = [bits, col]

    def head_xy(hu, hv):
        fu, fv = roll_feature(hp, hu + 0.5, hv + 0.5)
        return math.floor(x0 + fu * s), math.floor(gy + 1 - (TH - fv) * rpp)

    ex, ey = head_xy(*EYE)
    if (ex, ey) in cells:
        cells[(ex, ey)][0] &= ~(1 | 2 | 4 | 8) if False else ~(2 | 8)
    nx, ny = head_xy(*NOSTRIL)
    if (nx, ny) in cells:
        cells[(nx, ny)][0] &= ~(1 | 2)
    return cells


def cells_png(cells, path, w=96, h=22, px=6, py=8):
    img = Image.new("RGB", (w * 2 * px, h * 3 * py), BG)
    d = ImageDraw.Draw(img)
    for (x, y), (bits, col) in cells.items():
        for j in range(3):
            for i in range(2):
                if bits >> (j * 2 + i) & 1:
                    X, Y = (x * 2 + i) * px, (y * 3 + j) * py
                    d.rectangle([X, Y, X + px - 1, Y + py - 1], fill=col)
    img.save(path)
    return img


def sheet(imgs, path, cols=3):
    w = max(i.width for i in imgs)
    h = max(i.height for i in imgs)
    rows = (len(imgs) + cols - 1) // cols
    out = Image.new("RGB", (cols * (w + 8), rows * (h + 8)), (0x28, 0x2a, 0x33))
    for k, im in enumerate(imgs):
        out.paste(im, ((k % cols) * (w + 8), (k // cols) * (h + 8)))
    out.save(path)


def bands_png(px, path, k=4):
    pal = [(int(30 + 22 * b), int(20 + 15 * b), int(12 + 10 * b)) for b in range(10)]
    h, w = px.shape
    img = Image.new("RGB", (w * k, h * k), BG)
    a = np.array(img)
    for b in range(10):
        m = np.kron(px == b, np.ones((k, k), bool))
        a[m] = pal[b]
    Image.fromarray(a).save(path)


FRAMES = os.path.join(ROOT, "src", "capybara_frames.rs")


def band_ch(b, g):
    return "." if b < 0 else (chr(ord("a") + int(b)) if g else str(b))


def rows_of(px, gm):
    ys, xs = np.nonzero(px >= 0)
    y0, y1, x0, x1 = ys.min(), ys.max(), xs.min(), xs.max()
    rows = ["".join(band_ch(b, g) for b, g in zip(px[y, x0:x1 + 1], gm[y, x0:x1 + 1]))
            for y in range(y0, y1 + 1)]
    return int(x0 + RU0), int(y0 + RV0), rows


def rs_key(k):
    return "(" + ", ".join(str(x).lower() for x in k) + ")"


def emit():
    out = []
    frames = {}
    greys = {}
    for p in poses() + changes() + tweens():
        px, hp, gm = render(p, grey=True)
        frames[p.name] = (px, hp)
        greys[p.name] = gm
        if p.name == "seated":
            continue
        u0, v0, rows = rows_of(px, gm)
        du = change_shift(p)
        u0 += du
        v0 -= SEAT_TOP
        assert -48 <= v0 and v0 + len(rows) <= TH_OUT + 60, (p.name, v0, len(rows))
        hp = (hp[0], hp[1], hp[2], hp[3] + du, hp[4] - SEAT_TOP, hp[5])
        h = ", ".join("PI" if abs(float(x) - math.pi) < 5e-4 else f"{float(x):.3f}"
                      for x in hp)
        body = "\n".join(f'        "{r}",' for r in rows)
        out.append((p.key, f"    Tpl {{ key: {rs_key(p.key)}, head: ({h}), u0: {u0}, v0: {v0}, "
                    f"rows: &[\n{body}\n    ] }},"))
    out.sort(key=lambda e: e[0])
    spx, shp = frames["seated"]
    grid = spx[-RV0 + SEAT_TOP:-RV0 + TH, -RU0:-RU0 + TW]
    ggrid = greys["seated"][-RV0 + SEAT_TOP:-RV0 + TH, -RU0:-RU0 + TW]
    lost = (spx >= 0).sum() - (grid >= 0).sum()
    if lost:
        print(f"warning: {lost} seated pixels fall outside the {TW} x {TH_OUT} grid",
              file=sys.stderr)
    used = np.nonzero((grid >= 0).any(axis=0))[0]
    grid, ggrid = grid[:, :used[-1] + 2], ggrid[:, :used[-1] + 2]
    gw = grid.shape[1]
    seated_rows = ["".join(band_ch(b, g) for b, g in zip(row, grow)) for row, grow in zip(grid, ggrid)]
    top = [int(np.nonzero(grid[:, u] >= 0)[0][0]) if (grid[:, u] >= 0).any() else TH_OUT
           for u in range(gw)]
    back = [u for u in range(HEAD_LEN + 4, gw) if top[u] < TH_OUT - 12]
    breath = (back[0], back[0] + (back[-1] - back[0]) * 3 // 4)
    rump_u = back[0] + (back[-1] - back[0]) * 3 // 4
    legs = [u for u in range(gw) if (grid[TH_OUT - 8, u] >= 0)]
    runs = []
    for u in legs:
        if runs and u == runs[-1][1] + 1:
            runs[-1][1] = u
        else:
            runs.append([u, u])
    leg_a = tuple(runs[0]) if runs else (31, 42)
    leg_b = tuple(runs[-1]) if len(runs) > 1 else (46, 62)
    def tops(px):
        t = {}
        for j in range(px.shape[1]):
            col = np.nonzero(px[:, j] >= 0)[0]
            if len(col):
                t[RU0 + j] = TH - (RV0 + int(col[0]))
        return t
    st, so = tops(frames["stand"][0]), tops(frames["soak"][0])
    both = sorted(set(st) & set(so))
    settle = []
    for u in range(0, max(st) + 1):
        near = min(both, key=lambda b: abs(b - u))
        settle.append(float(st[near] - so[near]))
    settle = [sum(settle[max(0, i - 2):i + 3]) / len(settle[max(0, i - 2):i + 3])
              for i in range(len(settle))]
    def pack(items, width=100):
        lines, line = [], "   "
        for it in items:
            if len(line) + len(it) + 2 >= width:
                lines.append(line)
                line = "   "
            line += " " + it + ","
        return lines + [line]

    slices = head_slices()
    consts = f"""
/// The seated capybara (the parts sitting upright, the head at home): `TH` rows of `TW`
/// pixels, the ear tip on row 0 and the feet on row `TH - 1`, the snout in column 0.
pub const SEATED: [&str; {TH_OUT}] = [
{chr(10).join(f'    "{r}",' for r in seated_rows)}
];
/// The head's pivot (head pixels): the back of the skull where it meets the chest.
pub const HEAD_PIVOT: (i32, i32) = {HEAD_PIVOT};
/// The head as a solid, for a head rolled over with the body: per head column from
/// `HEAD_SLICE0`, its top and bottom rows and its widest half-width across (pixels). It
/// rolls about row `HEAD_AXIS_V`; the ears stand `EAR_Z` out to either side.
pub const HEAD_SLICE0: i32 = {slices[0][0]};
pub const HEAD_SLICES: [(f32, f32, f32); {len(slices)}] = [
{chr(10).join(f'    ({t:.2f}, {b_:.2f}, {w:.2f}),' for _, t, b_, w in slices)}
];
pub const HEAD_AXIS_V: f32 = {HEAD_AXIS_V:.2f};
pub const EAR_Z: f32 = {EAR_Z:.2f};
/// Face features (head pixels): eye, nostril, the dark inside of the ear, cheek, mouth.
pub const EYE: (i32, i32) = {EYE};
pub const NOSTRIL: (i32, i32) = {NOSTRIL};
pub const EAR_AT: (i32, i32) = {EAR_AT};
pub const CHEEK_AT: (i32, i32) = {CHEEK_AT};
pub const MOUTH_AT: (i32, i32) = {MOUTH_AT};
/// The head: columns `0..HEAD_LEN` from the snout, rows down to `JAW`; `MUZZLE` columns
/// of muzzle.
pub const HEAD_LEN: i32 = {HEAD_LEN};
pub const JAW: i32 = {JAW};
pub const MUZZLE: i32 = {MUZZLE};
/// Seated: the back's columns that rise when it breathes in, above row `BREATH_V`.
pub const BREATH_U: (i32, i32) = {breath};
pub const BREATH_V: i32 = {TH_OUT - 30};
/// Seated: the top of the rump, where the bird perches.
pub const RUMP_AT: (i32, i32) = ({rump_u}, {top[rump_u]});
/// Seated: the front leg and the hind foot (columns) and the row they start on.
pub const LEG_A: (i32, i32) = {leg_a};
pub const LEG_B: (i32, i32) = {leg_b};
pub const LEG_ROW: i32 = {TH_OUT - 12};
/// Wading: per template column from the snout, pixels the standing body's top is above
/// the swimming one's back line (each column settles down by that much).
pub const WADE_SETTLE: [f32; {len(settle)}] = [
{chr(10).join(pack(f"{x:.1f}" for x in settle))}
];
/// Template pixels the swimming capybara's nostril is above the water (the water at the
/// mouth line; the settling head stops there).
pub const SOAK_NOSE: f32 = {SOAK_NOSE:.1f};
/// Template pixels the body moves on over one stride, `WALK_N` walk frames (feet planted,
/// not sliding).
pub const STRIDE: f32 = {STRIDE:.2};
pub const WALK_N: i32 = {WALK_N};
/// In-between frames per change of silhouette (the key's step runs 1 to this).
pub const SIL_STEPS: u8 = {SIL_STEPS};
/// How far from standing to swimming the two wading in-betweens are.
pub const WADE_TWEEN: (f32, f32) = {WADE_TWEEN};
"""
    head = """//! The capybara's drawn frames, all generated by `scripts/capy_parts.py` (round 12): one
//! capybara defined once as parts (a barrel that bends and rolls, a box head, four legs
//! with feet) with one band map, posed into every frame. Do not edit by hand: change the
//! parts or a pose there and run
//! `plans/r8/venv/bin/python -I scripts/capy_parts.py splice`.
//!
//! Each template is a block of fur-tone rows (`0`-`9` dark to light, the same bands as
//! letters `a`-`j` on the grey muzzle, `.` for none) in the seated grid's pixels (ground on row `TH - 1`), at columns `u0..` and rows `v0..`, with
//! where the head went (turn, squash, flip, pivot x, y, roll) so the eye, ear and nostril
//! land on it. The key is (from, to, step, walk frame or -1, stretch quarters, kick, head
//! down thirds, chin up); the step counts sixths of a change of silhouette, or the roll's
//! frames (lie to back 1-5, back to its kick 1, back to lie 1-3). Nothing is blended at run time: the sprite shows one of these.

use std::f32::consts::PI;

/// One drawn frame.
pub struct Tpl {
    pub key: (u8, u8, u8, i8, u8, bool, u8, bool),
    pub head: (f32, f32, f32, f32, f32, f32),
    pub u0: i32,
    pub v0: i32,
    pub rows: &'static [&'static str],
}

#[rustfmt::skip]
pub static TEMPLATES: &[Tpl] = &[
"""
    text = head + "\n".join(e for _, e in out) + "\n];\n" + "\n#[rustfmt::skip]" + consts
    imp = "use std::f32::consts::PI;\n\n"
    if not re.search(r"\bPI\b", text.replace(imp, "")):
        text = text.replace(imp, "")
    open(FRAMES, "w").write(text)
    print(f"wrote {FRAMES}: {len(out)} templates + SEATED", file=sys.stderr)


def main():
    if len(sys.argv) >= 3 and sys.argv[1] == "preview":
        out = sys.argv[2]
        os.makedirs(out, exist_ok=True)
        only = sys.argv[3:] or None
        imgs = []
        for p in poses() + changes() + tweens():
            if only and p.name not in only:
                continue
            px, hp, gm = render(p, grey=True)
            cells = preview(px, hp, h=32, x0=30.0, gm=gm, dry=LIE_DRY * lying_of(p.name))
            ys = [y for _, y in cells]
            xs = [x for x, _ in cells]
            im = cells_png(cells, os.path.join(out, p.name + ".png"), h=32)
            ImageDraw.Draw(im).text((4 + max(0, (min(xs) - 2) * 12), 2 + max(0, (min(ys) - 2) * 24)),
                                    p.name, fill=(200, 200, 200))
            x_lo, x_hi = (min(xs) - 2) * 12, (max(xs) + 3) * 12
            y_lo, y_hi = (min(ys) - 2) * 24, (max(ys) + 2) * 24
            imgs.append(im.crop((max(0, x_lo), max(0, y_lo), x_hi, y_hi)))
            bands_png(px, os.path.join(out, p.name + "_bands.png"))
        sheet(imgs, os.path.join(out, "sheet.png"))
        return
    if len(sys.argv) >= 2 and sys.argv[1] == "splice":
        emit()
        return
    print(__doc__)


if __name__ == "__main__":
    main()
