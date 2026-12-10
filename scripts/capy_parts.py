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
import sys

import numpy as np
from PIL import Image, ImageDraw

TW, TH = 100, 93
GROUND = 93.0  # the ground surface (continuous rows); row TH - 1 is the feet row
RU0, RW, RV0 = -64, 256, -48
RH = TH + 60 - RV0
SS = 4  # subpixels per template pixel, each way
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)

# ------------------------------------------------------------------ the head
# Drawn standing, in world pixels, traced from Giles Laurent's 028 photo on a 1-pixel grid
# (nose at u = 0, ground at v = 93, facing left): a long box head as deep as the neck behind
# it, the top a straight slope from the ear to a blunt nose with the nostril at its front,
# the eye a slit high on the head about 45% of the way back, a small round ear on the crown
# behind it, the jaw nearly level, a full lower lip under the mouth corner, the throat
# running into the neck with no notch. Its back edge sits inside the neck.
HEAD_STAND = [
    (0.2, 47.5), (0.5, 45.2), (1.3, 43.3), (3.0, 41.3), (5.0, 39.7), (8.0, 37.5),
    (12.0, 36.1), (15.0, 35.3), (18.0, 34.3), (22.0, 33.4), (26.0, 32.9), (30.0, 32.6),
    (34.0, 32.6), (37.0, 34.0), (38.5, 38.0), (39.0, 45.0), (38.5, 51.0), (37.0, 55.0),
    (33.0, 56.2), (28.0, 55.6), (24.0, 55.3), (20.0, 55.5), (16.0, 56.3), (12.0, 57.1),
    (9.0, 57.6), (7.0, 57.3), (5.5, 56.4), (4.0, 55.2), (2.5, 54.3), (1.2, 52.9),
    (0.5, 50.6),
]
# a small rounded ear standing up on the crown, about a sixth of the head's depth above
# its top line (028)
EAR_STAND = (27.5, 31.4, 3.0, 3.2)  # centre, half-sizes
EYE_STAND = (15.5, 39.3)  # the slit's middle, high on the head
NOSTRIL_STAND = (1.0, 46.5)  # at the front of the blunt nose
EAR_AT_STAND = (27.0, 30.6)  # the ear's dark nub above the crown
CHEEK_STAND = (21.0, 48.0)
MOUTH_STAND = (4.0, 55.0)  # the mouth corner, under the nose
# the back edge of the grey muzzle, top to bottom: in front of it the nose and lips are
# paler and greyer than the brown head (028)
MUZZLE_LINE_STAND = [(8.0, 30.0), (9.5, 40.0), (10.5, 46.0), (10.0, 52.0), (8.5, 62.0)]
EAR_N = 3.0  # the ear's superellipse power: rounded corners, flat top and straight sides
HEAD_STAND_A = 0.30  # standing, the head is turned this far nose-down from home (seated)
HEAD_STAND_AT = (35.0, 45.0)  # the pivot (back of the skull), world, standing


def _home(pt):
    """Standing world point to head offsets from the pivot at home (the seated grid)."""
    c, s = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    du, dv = pt[0] - HEAD_STAND_AT[0], pt[1] - HEAD_STAND_AT[1]
    return (c * du - s * dv, s * du + c * dv)


def _place():
    """The pivot in head pixels: the snout on column 0 and the ear tip on row 0 at home."""
    xs = [_home(q)[0] for q in HEAD_STAND]
    cx, cy, rx, ry = EAR_STAND
    ys = [_home((cx + rx * math.cos(t), cy + ry * math.sin(t)))[1]
          for t in np.linspace(0, 2 * math.pi, 64)]
    return (int(round(0.4 - min(xs))), int(round(0.2 - min(ys))))


# Head-local coordinates are the seated grid's: the seated frame shows the head untouched.
HEAD_PIVOT = _place()


def _local(pt):
    du, dv = _home(pt)
    return (HEAD_PIVOT[0] + du, HEAD_PIVOT[1] + dv)


def _ilocal(pt):
    x, y = _local(pt)
    return (int(round(x)), int(round(y)))


HEAD_OUTLINE = [_local(q) for q in HEAD_STAND]
MUZZLE_LINE = [_local(q) for q in MUZZLE_LINE_STAND]
EAR = (*_local(EAR_STAND[:2]), EAR_STAND[2], EAR_STAND[3])
EYE = _ilocal(EYE_STAND)
NOSTRIL = _ilocal(NOSTRIL_STAND)
EAR_AT = _ilocal(EAR_AT_STAND)
CHEEK_AT = _ilocal(CHEEK_STAND)
MOUTH_AT = _ilocal(MOUTH_STAND)
HEAD_LEN = int(round(max(x for x, _ in HEAD_OUTLINE))) - 3  # snout to the back of the jaw
JAW = int(round(max(y for _, y in HEAD_OUTLINE)))  # down to the jaw
MUZZLE = 12

# ------------------------------------------------------------------ the barrel
# Its side outline standing (template pixels, facing left), front of the chest to the rump.
SPINE_V = 47.0  # the axis the barrel bends and rolls about, standing
BARREL_U0 = 24.0  # the neck's front, hidden under the back of the head
# from the 028 photo: a thick neck as deep as the head running level from the ear to the
# shoulder, the back rising from there to its peak over the loins and hips, a big round rump
# with no tail, a deep chest and a belly line that rises a little toward the thigh
BARREL_TOP = [
    (24, 45), (24.6, 39), (26.5, 35), (30, 32.8), (35, 31.9), (45, 32.3), (55, 31.8),
    (63, 28.3), (70, 24.8), (80, 21.4), (88, 20.8), (94, 21.0), (101, 22.2), (107, 23.7),
    (113, 25.4), (117.5, 27.0), (121.5, 29.9), (125, 33.5), (127.6, 37.2), (129, 41),
    (129.9, 45), (130.4, 49), (130.8, 53),
]
BARREL_BOT = [
    (24, 45), (24.6, 50), (26.5, 54), (30, 55.8), (32.5, 56.6), (35.8, 58.3), (39.6, 61.7),
    (42.2, 64.7), (44.5, 67.4), (49, 69.8), (54.8, 70.6), (62.4, 70.3), (70, 69.5),
    (77.6, 68.9), (85.2, 68.5), (92.8, 67.9), (100.4, 67.3), (108, 67.2), (114, 67.5),
    (120, 67.0), (125, 65.6), (128.5, 62.5), (130.4, 58), (130.8, 53),
]
WIDE = 0.9  # half-width over half-depth of a cross-section


def catmull(pts, n=10, closed=True):
    """Points on a Catmull-Rom curve through `pts`."""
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
    """The barrel's top and bottom (rows, standing) at each spine station (0.1 px apart)."""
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


def head_raster():
    """The head (and ear) as band values on a subpixel grid in head-local coordinates."""
    x0, y0, x1, y1 = -4, -4, 44, 42
    w, h = (x1 - x0) * SS, (y1 - y0) * SS
    img = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(img)
    d.polygon([((x - x0) * SS, (y - y0) * SS) for x, y in catmull(HEAD_OUTLINE, 8)], fill=255)
    m = np.array(img) > 127
    ys = (np.arange(h) + 0.5) / SS + y0
    xs = (np.arange(w) + 0.5) / SS + x0
    # the ear, upright when standing: a superellipse in the standing frame
    X, Y = np.meshgrid(xs - HEAD_PIVOT[0], ys - HEAD_PIVOT[1])
    c, si = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    su = HEAD_STAND_AT[0] + c * X + si * Y
    sv = HEAD_STAND_AT[1] - si * X + c * Y
    cx, cy, rx, ry = EAR_STAND
    e = np.abs((su - cx) / rx) ** EAR_N + np.abs((sv - cy) / ry) ** EAR_N <= 1.0
    # the head is the brown of the coat (028) all over, the throat running into the neck
    # in the same brown: a paler cap on the muzzle drew a round snout of its own
    band = np.where(m, 5, -1)
    band[e] = 1  # the ear, dark
    return band, x0, y0


HEAD_BAND, HEAD_X0, HEAD_Y0 = head_raster()

# ------------------------------------------------------------------ legs
# Joint radii (pixels): fore = shoulder, elbow, wrist, toe; hind = hip, knee, hock, ball, toe.
FORE_R = [7.0, 4.6, 3.2, 2.8]
HIND_R = [10.0, 6.0, 3.9, 3.0, 2.5]
FORE_LEN = (19.0, 19.0)  # upper arm, forearm
HIND_LEN = (18.5, 20.0)  # thigh, shank
SHOULDER = (52.0, 54.0)  # standing, world
HIP = (116.0, 49.5)
FORE_S = SHOULDER[0] - BARREL_U0  # the stations they hang from
HIND_S = HIP[0] - BARREL_U0
LEG_DL = 7.5  # how far the near legs sit toward the viewer (the far ones away)


class Leg:
    """One leg: its joints in the body frame (along, up, toward the viewer) at its station."""

    def __init__(self, hind, near, pts, furred=None):
        self.hind, self.near, self.pts = hind, near, pts
        # lying or rolled: the near leg's band up to the paw (the paw dark); None: standing
        self.furred = furred

    @property
    def s(self):
        return HIND_S if self.hind else FORE_S

    @property
    def radii(self):
        return HIND_R if self.hind else FORE_R

    @property
    def bands(self):
        # the near legs are the coat's brown where they leave the body and near-black from
        # the elbow and knee down (028); the far legs in shadow, darker all along
        fur, dark = (5, 1) if self.near else (1, 0)
        n = len(self.pts) - 1
        if self.furred is not None:
            # lying or rolled (the sleeping and kilby photos): the legs are furred in the
            # coat's brown (shaded where they lie across the belly), the far ones in
            # shadow, only the paws dark
            fur = self.furred if self.near else max(self.furred - 3, 1)
            return [fur, fur] + [1 if self.near else 0] * (n - 2)
        return [fur] + [dark] * (n - 1)


class Pose:
    """One frame as parameters: the spine's bend and roll, where the head is, the legs."""

    def __init__(self, name, key):
        self.name = name
        self.key = key
        self.knots = [(0.0, 0.0), (BARREL_LEN, 0.0)]  # (station, tangent angle)
        self.alpha = None  # tangent angle per station, instead of knots
        self.len_k = 1.0  # the spine folded up this much (sitting)
        self.depth_k = 1.0  # and the haunch this much deeper
        self.anchor = (BARREL_U0, SPINE_V)  # world point of station 0
        self.roll = 0.0
        self.head_a = HEAD_STAND_A
        self.head_sy = 1.0
        self.head_at = None  # world pivot; None: ride on the chest at `neck`
        self.neck = (HEAD_STAND_AT[0] - BARREL_U0, SPINE_V - HEAD_STAND_AT[1])  # station, height
        self.head_off = (0.0, 0.0)  # moved from there
        self.head_hp = None  # (a, sx, sy, u, v) given outright (in-betweens)
        self.legs = []
        self.ground = False  # rest the barrel's lowest point on the ground
        self.sink = 0.0  # ... this far into it (a soft belly flattens)
        self.head_ground = False  # rest the head's lowest point on the ground
        self.clamp = False  # nothing goes below the ground
        self.below = False  # in the pool: the legs may go below the ground row


REST = Pose("rest", None)


def alpha_of(p):
    if p.alpha is not None:
        return p.alpha
    ks = np.array([k[0] for k in p.knots])
    ka = np.array([k[1] for k in p.knots])
    return np.interp(PROF_S, ks, ka)


def spine(p):
    """Spine positions P(s), tangents t(s) and dorsal normals n(s) at the profile stations."""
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
    """Body-frame points (along, up, toward the viewer) at station `s` to (u, v, depth)."""
    P, t, n, _ = station(p, s)
    c, si = math.cos(p.roll), math.sin(p.roll)
    out = []
    for dt, dh, dl in pts:
        img = P + dt * t + (dh * c + dl * si) * n
        out.append((float(img[0]), float(img[1]), -dh * si + dl * c))
    return out


def from_world(p, s, w):
    """World point (upright pose) to body-frame (along, up) at station `s`."""
    P, t, n, _ = station(p, s)
    d = np.array(w, float) - P
    return float(d @ t), float(d @ n)


_BONES = {}


def stand_bones(hind):
    """The standing near leg's bone lengths (body frame), shoulder or hip down to the toe."""
    if hind not in _BONES:
        leg = next(g for g in stand().legs if g.hind == hind and g.near)
        _BONES[hind] = [math.dist(a, b) for a, b in zip(leg.pts, leg.pts[1:])]
    return _BONES[hind]


def true_bones(hind, pts):
    """The same joints redrawn from the shoulder or hip with the standing leg's bone
    lengths, each bone keeping its direction, so a folded or raised leg is the same size."""
    out = [pts[0]]
    for a, b, n in zip(pts, pts[1:], stand_bones(hind)):
        d = [y - x for x, y in zip(a, b)]
        k = n / max(math.hypot(*d), 1e-6)
        out.append(tuple(o + k * e for o, e in zip(out[-1], d)))
    return out


def leg_rest(hind, near, pts, dls=None):
    """A leg given as world points of the standing body (it rides along however the body
    moves); `dls` sets each joint's offset toward the viewer. Its bones keep the standing
    leg's lengths whatever the points say."""
    s = HIND_S if hind else FORE_S
    side = 1 if near else -1
    dls = dls or [LEG_DL] * len(pts)
    pts = [(*from_world(REST, s, q), side * d) for q, d in zip(pts, dls)]
    return Leg(hind, near, true_bones(hind, pts))


def leg_world(p, hind, near, pts, dls=None):
    """A leg given as world points of pose `p` before any roll; `dls` sets each joint's
    offset toward the viewer (the far legs mirrored)."""
    s = HIND_S if hind else FORE_S
    side = 1 if near else -1
    dls = dls or [LEG_DL] * len(pts)
    return Leg(hind, near, [(*from_world(p, s, q), side * d) for q, d in zip(pts, dls)])


# ------------------------------------------------------------------ drawing


class Canvas:
    def __init__(self):
        self.z = np.full((RH * SS, RW * SS), -1e9)
        self.b = np.full((RH * SS, RW * SS), -1, int)

    def splat(self, u, v, z, band):
        iu = np.floor((u - RU0) * SS).astype(int)
        iv = np.floor((v - RV0) * SS).astype(int)
        ok = (iu >= 0) & (iu < RW * SS) & (iv >= 0) & (iv < RH * SS)
        iu, iv, z, band = iu[ok], iv[ok], z[ok], band[ok]
        if len(iu) == 0:
            return
        idx = iv * (RW * SS) + iu
        o = np.lexsort((z, idx))
        idx, z, band = idx[o], z[o], band[o]
        last = np.r_[idx[1:] != idx[:-1], True]
        idx, z, band = idx[last], z[last], band[last]
        zf, bf = self.z.reshape(-1), self.b.reshape(-1)
        win = z > zf[idx]
        zf[idx[win]] = z[win]
        bf[idx[win]] = band[win]

    def capsule(self, a, b, r0, r1, band, floor=None, bulge=0.3):
        """A tapered capsule from a to b ((u, v, depth) each)."""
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
        self.splat(U[m], V[m], z[m], np.full(m.sum(), band))

    def pixels(self):
        """Template pixels: a band where at least half the subpixels are filled."""
        b = self.b.reshape(RH, SS, RW, SS).transpose(0, 2, 1, 3).reshape(RH, RW, SS * SS)
        filled = (b >= 0).sum(2)
        counts = np.stack([(b == k).sum(2) for k in range(10)], 2)
        mode = counts.argmax(2)
        return np.where(filled * 2 >= SS * SS, mode, -1)


def barrel_points(p):
    P, t, n, a = spine(p)
    top, bot = PROF_TOP, PROF_BOT
    A = (bot - top) / 2 * (1 + (p.depth_k - 1) * PROF_S / BARREL_LEN)
    E = SPINE_V - (top + bot) / 2  # centre above the axis
    B = WIDE * A
    step = 0.12
    ss = np.arange(0, len(PROF_S), max(1, int(round(step / (PROF_S[1] - PROF_S[0])))))
    th = np.linspace(0, 2 * np.pi, int(2 * np.pi * A.max() / 0.12), endpoint=False)
    S, T = np.meshgrid(ss, th, indexing="ij")
    a_ = A[S]
    h = E[S] + a_ * np.cos(T)
    l = B[S] * np.sin(T)
    c, si = math.cos(p.roll), math.sin(p.roll)
    off = h * c + l * si
    u = P[S, 0] + off * n[S, 0]
    v = P[S, 1] + off * n[S, 1]
    z = -h * si + l * c
    # shading: where on the tube (ridge, flank, belly) and which way it faces
    d = np.abs(np.angle(np.exp(1j * T)))  # 0 on the ridge .. pi on the belly
    # one red-brown coat over the back, flanks and belly (028: no dark stripe on the back,
    # none along the belly's edge); turned up or toward the viewer the belly is paler
    nh, nl = np.cos(T) / np.maximum(a_, 1e-3), np.sin(T) / np.maximum(B[S], 1e-3)
    nn = np.hypot(nh, nl)
    up = (nh * c + nl * si) / nn * np.cos(a[S])
    toward = (-nh * si + nl * c) / nn
    shown = (up > 0.3) | ((abs(p.roll) > 0.5) & (toward > 0.5))
    # the pale belly is an oval from behind the forelegs to the groin, widest mid-way,
    # not a stripe the length of the barrel
    e = np.minimum(((PROF_S[S] / BARREL_LEN - 0.56) / 0.34) ** 2, 1.0)
    band = np.where((d > 2.2 + (math.pi - 2.2) * e) & shown, 6, 5)
    return u.ravel(), v.ravel(), z.ravel(), band.ravel()


def head_map(hp, u, v):
    a, sx, sy, au, av = hp
    s, c = math.sin(a), math.cos(a)
    du, dv = u - HEAD_PIVOT[0], v - HEAD_PIVOT[1]
    return au + c * sx * du + s * sy * dv, av - s * sx * du + c * sy * dv


def head_points(hp):
    jj, ii = np.nonzero(HEAD_BAND >= 0)
    band = HEAD_BAND[jj, ii]
    us, vs, bs = [], [], []
    for oy in (0.25, 0.75):
        for ox in (0.25, 0.75):
            us.append((ii + ox) / SS + HEAD_X0)
            vs.append((jj + oy) / SS + HEAD_Y0)
            bs.append(band)
    fu, fv = head_map(hp, np.concatenate(us), np.concatenate(vs))
    return fu, fv, np.concatenate(bs)


def resolve(p):
    """Settle the pose on the ground and place its head: (pose, head placement)."""
    if p.ground:
        _, v, _, _ = barrel_points(p)
        dv = GROUND - 0.01 + p.sink - v.max()
        p.anchor = (p.anchor[0], p.anchor[1] + dv)
    if p.head_hp is not None:
        hp = p.head_hp
    else:
        if p.head_at is not None:
            at = p.head_at
        else:
            s, hh = p.neck
            ((u, v, _),) = to_world(p, s, [(0.0, hh, 0.0)])
            at = (u + p.head_off[0], v + p.head_off[1])
        hp = (p.head_a, 1.0, p.head_sy, at[0], at[1])
        if p.head_ground:
            _, fv, _ = head_points(hp)
            hp = hp[:4] + (hp[4] + GROUND - 0.3 - fv.max(),)
    return p, hp


def render(p):
    """The frame's template pixels (window grid) and its head placement."""
    p, hp = resolve(p)
    cv = Canvas()
    floor = GROUND if p.clamp else None
    for leg in p.legs:
        w = to_world(p, leg.s, leg.pts)
        r, b = leg.radii, leg.bands
        if floor is not None:
            # a joint pressed into the ground stays on it
            w = [(u, min(v, GROUND - rr), z) for (u, v, z), rr in zip(w, r)]
        # feet stand flat on the ground row (TH - 1) unless the body is in the pool
        cut = floor if floor is not None else (None if p.below else GROUND)
        for k in range(len(w) - 1):
            cv.capsule(w[k], w[k + 1], r[k], r[k + 1], b[k], cut)
    u, v, z, band = barrel_points(p)
    if floor is not None:
        v = np.minimum(v, GROUND - 0.01)
    cv.splat(u, v, z, band)
    fu, fv, fb = head_points(hp)
    if floor is not None:
        fv = np.minimum(fv, GROUND - 0.01)
    cv.splat(fu, fv, np.full(len(fu), 1e6), fb)
    return cv.pixels(), hp


# ------------------------------------------------------------------ legs posed


def ik(hip, foot, l1, l2, bend):
    """Middle joint between `hip` and `foot` (2D); `bend` +1 puts it in front (toward -u,
    the knee), -1 behind (toward +u, the elbow)."""
    hx, hy = hip
    fx, fy = foot
    d = math.hypot(fx - hx, fy - hy)
    d = min(d, l1 + l2 - 1e-3)
    a = (l1 * l1 - l2 * l2 + d * d) / (2 * d)
    hgt = math.sqrt(max(l1 * l1 - a * a, 0))
    ux, uy = (fx - hx) / max(d, 1e-6), (fy - hy) / max(d, 1e-6)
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
    """A foreleg from the shoulder to a forefoot whose heel is at column `x` (lifted by
    `lift`, the toes hanging when lifted)."""
    sh = shoulder_of(p)
    wrist = (x, GROUND - 3.0 - lift)
    if lift > 0.5:
        k = min(1.0, lift / 6.0)
        toe = (wrist[0] - 4.0 + 1.5 * k, wrist[1] + 1.5 + 3.0 * k)
    else:
        toe = (wrist[0] - 4.0 - reach, GROUND - 2.0)  # short toes, little overhang
    elbow = ik(sh, wrist, *FORE_LEN, -1)
    return leg_world(p, False, near, [sh, elbow, wrist, toe])


def hind_on_ground(p, near, x, lift=0.0):
    """A hind leg from the hip to a hind foot flat on the ground, heel at column `x`
    (lifted and curled up under the rump by `lift`)."""
    hp = hip_of(p)
    if lift < 0.5:
        # the hind foot flat on the ground under the hock, the heel a little up and short
        # stubby toes (028, Plate 746)
        hock = (x + 0.5, GROUND - 7.5)
        ball = (x - 5.5, GROUND - 2.7)
        toe = (x - 8.5, GROUND - 2.3)
    else:
        # lifted, the foot hangs under the hock, toes down
        hock = (x + 1.0, GROUND - 7.5 - lift)
        ball = (x - 3.0, GROUND - 3.0 - lift * 0.6)
        toe = (x - 5.5, GROUND - 1.0 - lift * 0.4)
    knee = ik(hp, hock, *HIND_LEN, +1)
    return leg_world(p, True, near, [hp, knee, hock, ball, toe])


def four(p, fore_x, hind_x, fore_lift=(0, 0), hind_lift=(0, 0), reach=(0, 0)):
    """Far fore, far hind, near fore, near hind; index 0 near, 1 far in each pair."""
    out = []
    for i, near in ((1, False), (0, True)):
        out.append(fore_on_ground(p, near, fore_x[i], fore_lift[i], reach[i]))
        out.append(hind_on_ground(p, near, hind_x[i], hind_lift[i]))
    return out


FORE_X = SHOULDER[0] - 0.5  # the forefoot's heel at rest
HIND_X = HIP[0]
FAR_DX = 3.0  # the far feet sit a little behind the near ones, so both read


# ------------------------------------------------------------------ the poses

K = lambda a, b, q=0, w=-1, st=0, kick=False, down=False, chin=False: (  # noqa: E731
    a, b, q, w, st, kick, down, chin)


def stand():
    p = Pose("stand", K(1, 1))
    p.legs = four(p, (FORE_X, FORE_X + FAR_DX), (HIND_X, HIND_X + FAR_DX))
    return p


WALK_A = 16.0  # each foot moves this far either side of its rest spot (pixels)
WALK_DUTY = 0.75
# lateral sequence: left hind, left fore, right hind, right fore (near = left)
WALK_PHASE = {"LH": 0.0, "LF": 0.25, "RH": 0.5, "RF": 0.75}
STRIDE = 2 * WALK_A / WALK_DUTY  # pixels the body moves per 8 frames


def foot_at(ph):
    """(along: + forward of rest, lift 0..1) for a foot at gait phase `ph` (0 = touch down)."""
    ph %= 1.0
    if ph < WALK_DUTY:
        return WALK_A - 2 * WALK_A * ph / WALK_DUTY, 0.0
    q = (ph - WALK_DUTY) / (1 - WALK_DUTY)
    return -WALK_A + 2 * WALK_A * q, math.sin(math.pi * q)


def walk(i):
    p = Pose(f"walk{i}", K(1, 1, 0, i))
    ph = (i + 0.5) / 8
    f = {k: foot_at(ph - v) for k, v in WALK_PHASE.items()}
    # forward is -u (the capybara faces left)
    reach = max(f["LF"][0] * (f["LF"][1] == 0), f["RF"][0] * (f["RF"][1] == 0))
    p.head_a = HEAD_STAND_A + 0.05 * (reach > WALK_A * 0.6)
    under = min(abs(f["LH"][0]) if f["LH"][1] == 0 else 99,
                abs(f["RH"][0]) if f["RH"][1] == 0 else 99)
    # the back rises a little while a hind foot is under the hip (mid-stance)
    p.anchor = (BARREL_U0, SPINE_V - (0.8 if under < 0.3 * WALK_A else 0.0))
    p.legs = four(
        p,
        (FORE_X - f["LF"][0], FORE_X + FAR_DX - f["RF"][0]),
        (HIND_X - f["LH"][0], HIND_X + FAR_DX - f["RH"][0]),
        (6.0 * f["LF"][1], 6.0 * f["RF"][1]),
        (8.0 * f["LH"][1], 8.0 * f["RH"][1]),
    )
    return p


def graze():
    p = Pose("graze", K(1, 1, down=True))
    p.knots = [(0.0, -0.38), (35.0, -0.15), (70.0, 0.0), (BARREL_LEN, 0.0)]
    # the chest drops to the grass: lower the front, keep the hips; the head hangs nearly
    # straight down from the lowered neck with the nose on the grass (photo 073's young one)
    P, _, _, _ = spine(p)
    p.anchor = (BARREL_U0 + 2.0, SPINE_V + (SPINE_V - P[-1][1]) + 1.0)
    p.head_a = 1.25
    p.head_off = (-2.0, 6.3)
    p.legs = four(p, (FORE_X + 1, FORE_X + 1 + FAR_DX), (HIND_X, HIND_X + FAR_DX))
    return p


def stretch(k):
    p = Pose(f"stretch{k}", K(1, 1, st=k))
    dip = [0, -0.14, -0.30][k]
    p.knots = [(0.0, dip), (50.0, dip * 0.6), (BARREL_LEN, 0.0)]
    P, _, _, _ = spine(p)
    p.anchor = (BARREL_U0 - 2.0 * k, SPINE_V + (SPINE_V - P[-1][1]) - 1.0 * k)
    p.head_a = [0.3, 0.05, -0.2][k]
    reach = [0, 9, 17][k]
    p.legs = four(p, (FORE_X - reach, FORE_X - reach + FAR_DX), (HIND_X, HIND_X + FAR_DX),
                  reach=(2 * k, 2 * k))
    return p


def leg_screen(p, hind, near, offs, fur=5):
    """A leg posed in the frame's own screen terms: each joint after the shoulder or hip as
    (along, up, toward the viewer) from that joint, turned back into the body frame through
    the pose's roll. Only the directions count: the bones keep the standing lengths."""
    s = HIND_S if hind else FORE_S
    dt0, dh0 = from_world(REST, s, HIP if hind else SHOULDER)
    dl0 = LEG_DL if near else -LEG_DL
    c, si = math.cos(p.roll), math.sin(p.roll)
    pts = [(dt0, dh0, dl0)] + [(dt0 + a, dh0 + u * c - z * si, dl0 + u * si + z * c)
                               for a, u, z in offs]
    return Leg(hind, near, true_bones(hind, pts), furred=fur)


def lie():
    """On its belly, the head flat on the ground and the neck lowered to it, so the top runs
    on from the crown over the shoulders to the hips; the forefeet folded under the chest,
    the near hind foot along the ground beside the belly, toes forward (the sleeping photo)."""
    p = Pose("lie", K(2, 2))
    p.knots = [(0.0, -0.16), (30.0, -0.06), (50.0, 0.0), (BARREL_LEN, 0.0)]
    p.ground, p.sink, p.clamp = True, 9.0, True
    p.head_a = 0.08
    p.head_off = (-4.0, 0.0)
    p.head_ground = True
    p.legs = [
        leg_screen(p, False, False, [(4, -10, -2), (-6, -16, -2), (-10, -17, -2)]),
        leg_screen(p, True, False, [(-12, -12, -2), (2, -21, -2), (-6, -23, -2), (-9, -23, -2)]),
        leg_screen(p, False, True, [(4, -10, 2), (-6, -16, 3), (-10, -17, 3)]),
        leg_screen(p, True, True, [(-12, -12, 4), (2, -21, 10), (-6, -23, 16), (-9, -23, 16)]),
    ]
    return p


ROLL_TIP, ROLL_SIDE, ROLL_BACK, ROLL_TIPBACK = 0.85, 1.5, math.pi, 1.2


def far_side_legs(p):
    """The legs on the ground side of a body on its side: folded under it, out of sight."""
    return [
        leg_screen(p, False, False, [(3, -10, -8), (-7, -15, -10), (-11, -16, -10)]),
        leg_screen(p, True, False, [(-11, -10, -8), (2, -18, -10), (-6, -20, -10),
                                    (-9, -20, -10)]),
    ]


def tip():
    """Tipping: the back rolls away, the belly turns to the viewer and the near legs swing
    up off the ground, bent at the elbow and the hock, the paws flopped toward the head."""
    p = Pose("tip", K(2, 4, 1))
    p.roll = ROLL_TIP
    p.ground, p.sink, p.clamp = True, 2.0, True
    p.head_a, p.head_off, p.head_ground = 0.0, (-2.0, 0.0), True
    p.legs = far_side_legs(p) + [
        leg_screen(p, False, True, fur=3, offs=[(-6, 10, 10), (-14, 26, 12), (-10, 30, 12)]),
        leg_screen(p, True, True, fur=3, offs=[(-8, 9, 10), (2, 24, 12), (-2, 28, 12), (-5, 29, 12)]),
    ]
    return p


def side():
    """Halfway over, belly to the viewer: the near legs stand up off the belly, bent at the
    wrist and the hock, the paws flopped."""
    p = Pose("side", K(2, 4, 2))
    p.roll = ROLL_SIDE
    p.ground, p.sink, p.clamp = True, 1.0, True
    p.head_a, p.head_off, p.head_ground = -0.1, (-1.0, 0.0), True
    p.legs = far_side_legs(p) + [
        leg_screen(p, False, True, fur=3, offs=[(-4, 12, 10), (-8, 29, 12), (-3, 32, 12)]),
        leg_screen(p, True, True, fur=3, offs=[(-8, 11, 10), (0, 27, 12), (-4, 31, 12), (-7, 31, 12)]),
    ]
    return p


def on_back(kick=False):
    """Belly up: the forelegs up from the chest, bent at the wrist with the paws flopped
    back; the hind legs up from under the thighs, knees bent, the feet flopped forward."""
    p = Pose("kick" if kick else "back", K(4, 4, kick=kick))
    p.roll = ROLL_BACK
    p.knots = [(0.0, -0.10), (BARREL_LEN, -0.10)]
    p.ground, p.sink, p.clamp = True, 2.0, True
    p.head_sy, p.head_a = -1.0, -0.25
    p.head_off = (-1.0, 0.0)
    p.head_ground = True
    tw = 6.0 if kick else 0.0  # the twitch: the near hind paw kicks one cell up
    p.legs = [
        leg_screen(p, False, False, [(-3, 17, 6), (4, 28, 6), (8, 26, 6)]),
        leg_screen(p, True, False, [(-12, 17, 6), (-2, 29, 6), (-8, 32, 6), (-11, 32, 6)]),
        leg_screen(p, False, True, [(-1, 16, -4), (7, 27, -4), (11, 25, -4)]),
        leg_screen(p, True, True, [(-9, 16, -4), (3, 28 + tw, -4), (-3, 31 + tw, -4),
                                   (-6, 31 + tw, -4)]),
    ]
    return p


def tip_back():
    """Tipping back toward the belly: the near legs coming back down."""
    p = Pose("tipback", K(4, 2, 2))
    p.roll = ROLL_TIPBACK
    p.ground, p.sink, p.clamp = True, 1.0, True
    p.head_a, p.head_off, p.head_ground = -0.05, (-1.5, 0.0), True
    p.legs = far_side_legs(p) + [
        leg_screen(p, False, True, fur=3, offs=[(-10, 8, 10), (-22, 18, 12), (-24, 22, 12)]),
        leg_screen(p, True, True, fur=3, offs=[(-10, 7, 10), (2, 18, 12), (-2, 22, 12), (-6, 22, 12)]),
    ]
    return p


def seated():
    """Sitting upright (the seated photo): the spine curves in one even arc from the neck
    down to the haunch on the ground, so the back is a single convex line from behind the
    ears to the rump, the body a pear widening to the big round haunch; the forelegs
    straight under the chest, the hind foot flat on the ground in front of the haunch, the
    head at home."""
    p = Pose("seated", K(0, 0))
    # the photo's proportions: a little wider than tall, the back leaning back at about
    # 35 degrees from the shoulders to the round haunch
    p.knots = [(0.0, 1.45), (25.0, 1.2), (55.0, 0.6), (85.0, 0.55), (BARREL_LEN, 0.5)]
    p.len_k = 0.92
    p.depth_k = 1.12
    # the neck's front starts up behind the head, so its back line leaves the head just
    # behind the ear (started lower, the head sat on the neck with a notch behind it)
    p.anchor = (29.0, 9.0)
    p.head_hp = (0.0, 1.0, 1.0, float(HEAD_PIVOT[0]), float(HEAD_PIVOT[1]))
    p.clamp = True
    sh = shoulder_of(p)
    top = (max(sh[0], 30.0), max(sh[1], 58.0))
    legs = []
    hip = hip_of(p)
    for near in (False, True):
        dx = 0.0 if near else 3.0
        fx = 30.0 + dx
        legs.append(leg_world(p, False, near, [(top[0] + dx, top[1]),
                                               (fx + 1.0, (top[1] + GROUND) / 2),
                                               (fx, GROUND - 3.0), (fx - 5.5, GROUND - 1.9)]))
        # the shank comes down the front of the haunch and the foot lies flat along the
        # ground beside it, outside the haunch's bulge so it shows
        hx = 60.0 + dx
        legs.append(leg_world(p, True, near, [hip, (hx + 8, GROUND - 12), (hx + 8, GROUND - 4),
                                              (hx - 1, GROUND - 2.2), (hx - 8, GROUND - 1.9)],
                              dls=[LEG_DL, 16.0, 22.0, 23.0, 23.0]))
    p.legs = legs
    return p


SOAK_TILT = 0.05  # the chest up by this much (radians): the rump stays a blunt round end at the water
SOAK_BACK = 26.0  # pixels of back above the water line: about half the barrel, so it shows as a barrel with its steep rump
SOAK_HEAD = -6.0  # the head's drop from the neck (pixels, + down): the whole head out, jaw on the water


def soak():
    """Floating, chest a little up: only the top of the back and the head above the water
    line (row TH); the legs paddle under it."""
    p = Pose("soak", K(3, 3))
    # the chest tipped up a little: the back shows from the shoulders to the hips and the
    # rump drops steeply into the water as a blunt round end (tipped further, the back met
    # the water in a long taper that read as a tail)
    p.knots = [(0.0, SOAK_TILT), (BARREL_LEN, SOAK_TILT)]
    p.anchor = (BARREL_U0, 0.0)
    p.below = True
    _, v, _, _ = barrel_points(p)
    p.anchor = (BARREL_U0, TH - SOAK_BACK - v.min())
    p.head_a = -0.12
    p.head_off = (-2.0, SOAK_HEAD)
    p.legs = [
        leg_rest(False, False, [SHOULDER, (50, 68), (44, 82), (39, 84)]),
        leg_rest(True, False, [HIP, (112, 66), (126, 76), (131, 80), (136, 82)]),
        leg_rest(False, True, [SHOULDER, (42, 66), (34, 78), (29, 80)]),
        leg_rest(True, True, [HIP, (110, 66), (120, 80), (122, 86), (126, 90)]),
    ]
    return p


def blend(name, key, a, b, f, front=None, rear=None, head=None):
    """The pose `f` of the way from pose `a` to pose `b` (both settled): every part moves
    in a straight line, the head with it. `front`/`rear` give the chest and the rump their
    own fractions (lying down rump first, getting up chest first), `head` the head its own."""
    (pa, ha), (pb, hb) = resolve(a), resolve(b)
    fr = f if front is None else front
    rr = f if rear is None else rear
    p = Pose(name, key)
    lerp1 = lambda x, y, t: x + (y - x) * t  # noqa: E731
    p.alpha = lerp1(alpha_of(pa), alpha_of(pb), f)
    p.len_k = lerp1(pa.len_k, pb.len_k, f)
    p.depth_k = lerp1(pa.depth_k, pb.depth_k, f)
    p.anchor = (lerp1(pa.anchor[0], pb.anchor[0], fr), lerp1(pa.anchor[1], pb.anchor[1], fr))
    if rr != fr:
        # the rump's own drop: the spine tips from the chest
        drop = (pb.anchor[1] - pa.anchor[1]) * (rr - fr)
        p.alpha = p.alpha + math.atan2(drop, BARREL_LEN * p.len_k)
    p.roll = lerp1(pa.roll, pb.roll, f)
    p.head_hp = tuple(lerp1(x, y, fr if head is None else head) for x, y in zip(ha, hb))
    # each leg moves with its own end of the body: the hind legs with the rump, the
    # forelegs with the chest
    p.legs = [Leg(la.hind, la.near, [tuple(lerp1(x, y, rr if la.hind else fr)
                                           for x, y in zip(qa, qb))
                                     for qa, qb in zip(la.pts, lb.pts)],
                  furred=(lb if (rr if la.hind else fr) >= 0.5 else la).furred)
              for la, lb in zip(pa.legs, pb.legs)]
    p.clamp = True
    return p


# lying down, (rump, chest, head) fractions at the quarter steps: the rump goes down first,
# the chest follows and the head comes down last, so no step moves more than a third or so
# of the body's cells as the pet places them (searched against its no-pop test)
LIE_STEPS = ((0.54, 0.0, 0.0), (0.9, 0.11, 0.21), (1.0, 0.58, 0.43))


def changes():
    """The in-betweens: sit <-> stand, sit <-> lie, stand <-> lie, three quarter steps each
    way (lying down goes rump first, getting up chest first)."""
    out = []
    ends = {0: seated, 1: stand, 2: lie}
    for x, y in ((0, 1), (1, 0), (0, 2), (2, 0), (1, 2), (2, 1)):
        for q in (1, 2, 3):
            f = q / 4
            front = rear = None
            head = None
            if (x, y) == (1, 2):
                rear, front, head = LIE_STEPS[q - 1]
            elif (x, y) == (2, 1):
                # getting up is lying down played backwards
                rear, front, head = (1.0 - v for v in LIE_STEPS[3 - q])
            out.append(blend(f"{x}to{y}q{q}", K(x, y, q), ends[x](), ends[y](), f, front, rear,
                             head))
    return out


def poses():
    out = [stand()] + [walk(i) for i in range(8)]
    out += [lie(), tip(), side(), on_back(), on_back(True), tip_back()]
    out += [seated(), graze(), stretch(1), stretch(2), soak()]
    return out


def roll_strip():
    """The seven flop poses `space` plays, in order."""
    return [lie(), tip(), side(), on_back(), on_back(True), tip_back(), lie()]


# ------------------------------------------------------------------ preview (as the pet draws it)

BROWN, LIGHT, DARK = (0x8A, 0x4E, 0x34), (0xB6, 0x97, 0x7F), (0x2E, 0x25, 0x1C)
NIGHT = (0x10, 0x10, 0x18)
BG = (0x10, 0x12, 0x18)


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def shade(c, k):
    return tuple(max(0, min(255, round(x * (1 + k)))) for x in c)


def tones(coat=BROWN, light=LIGHT, dark=DARK):
    t = [shade(lerp(coat, dark, 0.6), -0.25), lerp(coat, dark, 0.3), coat,
         lerp(coat, light, 0.55), lerp(light, (0xFF, 0xF6, 0xE8), 0.3)]
    leg = lerp(t[0], lerp(dark, NIGHT, 0.5), 0.65)
    return t + [leg]


def preview(px, hp, w=96, h=22, hh=16, x0=10.0, gy=18):
    """Cells as the pet draws them at w x h: sextant bits and colour per cell."""
    s = 2 * hh / TH
    rpp = s / 2
    tone = tones()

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
            tot, n = 0, 0
            for j in range(6):
                for i in range(4):
                    u, v = uv(x + (i + 0.5) / 4, y + (j + 0.5) / 6)
                    b = get(u, v)
                    if b >= 0:
                        tot += b
                        n += 1
            m = tot / n if n else 4.5
            ti = 5 if m < 0.6 else min(4, int(round(m / 9 * 4)))
            cells[(x, y)] = [bits, tone[ti]]

    def head_xy(hu, hv):
        fu, fv = head_map(hp, hu + 0.5, hv + 0.5)
        return math.floor(x0 + fu * s), math.floor(gy + 1 - (TH - fv) * rpp)

    # the eye: a 2 x 2 hole in the top of its cell, toward the back of the head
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


def rows_of(px):
    """Crop to the filled pixels: (u0, v0, rows of `.`/band digits)."""
    ys, xs = np.nonzero(px >= 0)
    y0, y1, x0, x1 = ys.min(), ys.max(), xs.min(), xs.max()
    rows = ["".join("." if b < 0 else str(b) for b in px[y, x0:x1 + 1]) for y in range(y0, y1 + 1)]
    return int(x0 + RU0), int(y0 + RV0), rows


def rs_key(k):
    return "(" + ", ".join(str(x).lower() for x in k) + ")"


def emit():
    """Write src/capybara_frames.rs: every template, the seated grid and the landmarks."""
    out = []
    frames = {}
    for p in poses() + changes():
        px, hp = render(p)
        frames[p.name] = (px, hp)
        if p.name == "seated":
            continue
        u0, v0, rows = rows_of(px)
        h = ", ".join(f"{float(x):.3f}" for x in hp)
        body = "\n".join(f'        "{r}",' for r in rows)
        out.append((p.key, f"    Tpl {{ key: {rs_key(p.key)}, head: ({h}), u0: {u0}, v0: {v0}, "
                    f"rows: &[\n{body}\n    ] }},"))
    out.sort(key=lambda e: e[0])
    # the seated grid: TW x TH, the head at home
    spx, shp = frames["seated"]
    grid = spx[-RV0:-RV0 + TH, -RU0:-RU0 + TW]
    lost = (spx >= 0).sum() - (grid >= 0).sum()
    if lost:
        print(f"warning: {lost} seated pixels fall outside the {TW} x {TH} grid", file=sys.stderr)
    # cut the empty columns behind the rump, so the template's middle is the body's middle
    # (the game centres the seated sprite on its column and keeps it clear of the pool)
    used = np.nonzero((grid >= 0).any(axis=0))[0]
    grid = grid[:, :used[-1] + 1]
    gw = grid.shape[1]
    seated_rows = ["".join("." if b < 0 else str(b) for b in row) for row in grid]
    # landmarks
    top = [int(np.nonzero(grid[:, u] >= 0)[0][0]) if (grid[:, u] >= 0).any() else TH
           for u in range(gw)]
    back = [u for u in range(HEAD_LEN + 4, gw) if top[u] < TH - 12]
    breath = (back[0], back[0] + (back[-1] - back[0]) * 3 // 4)
    rump_u = back[0] + (back[-1] - back[0]) * 3 // 4
    legs = [u for u in range(gw) if (grid[TH - 8, u] >= 0)]
    runs = []
    for u in legs:
        if runs and u == runs[-1][1] + 1:
            runs[-1][1] = u
        else:
            runs.append([u, u])
    leg_a = tuple(runs[0]) if runs else (31, 42)
    leg_b = tuple(runs[-1]) if len(runs) > 1 else (46, 62)
    spx, shp = frames["stand"]
    _, ev = head_map(shp, EYE[0] + 0.5, EYE[1] + 0.5)
    soak_water = int(math.floor(ev)) + 3
    consts = f"""
/// The seated capybara (the parts sitting upright, the head at home): `TH` rows of `TW`
/// pixels, the ear tip on row 0 and the feet on row `TH - 1`, the snout in column 0.
pub const SEATED: [&str; {TH}] = [
{chr(10).join(f'    "{r}",' for r in seated_rows)}
];
/// The head's pivot (head pixels): the back of the skull where it meets the chest.
pub const HEAD_PIVOT: (i32, i32) = {HEAD_PIVOT};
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
pub const BREATH_V: i32 = {TH - 30};
/// Seated: the top of the rump, where the bird perches.
pub const RUMP_AT: (i32, i32) = ({rump_u}, {top[rump_u]});
/// Seated: the front leg and the hind foot (columns) and the row they start on.
pub const LEG_A: (i32, i32) = {leg_a};
pub const LEG_B: (i32, i32) = {leg_b};
pub const LEG_ROW: i32 = {TH - 12};
/// The standing frames' ground row, and the standing row that stays at the water line
/// when it wades in deepest (just under the eye).
pub const STAND_GROUND: i32 = {TH - 1};
pub const SOAK_WATER: i32 = {soak_water};
/// Template pixels the body moves on over the 8 walk frames (feet planted, not sliding).
pub const STRIDE: f32 = {STRIDE:.2};
"""
    head = """//! The capybara's drawn frames, all generated by `scripts/capy_parts.py` (round 12): one
//! capybara defined once as parts (a barrel that bends and rolls, a box head, four legs
//! with feet) with one band map, posed into every frame. Do not edit by hand: change the
//! parts or a pose there and run
//! `plans/r8/venv/bin/python -I scripts/capy_parts.py splice`.
//!
//! Each template is a block of fur-tone rows (`0`-`9` dark to light, `.` for none) in the
//! seated grid's pixels (ground on row `TH - 1`), at columns `u0..` and rows `v0..`, with
//! where the head went (turn, squash, flip, pivot x, y) so the eye, ear and nostril land on
//! it. The key is (from, to, quarter step, walk frame or -1, stretch halves, kick, head
//! down, chin up). Nothing is blended at run time: the sprite shows one of these.

/// One drawn frame.
pub struct Tpl {
    pub key: (u8, u8, u8, i8, u8, bool, bool, bool),
    pub head: (f32, f32, f32, f32, f32),
    pub u0: i32,
    pub v0: i32,
    pub rows: &'static [&'static str],
}

#[rustfmt::skip]
pub static TEMPLATES: &[Tpl] = &[
"""
    text = head + "\n".join(e for _, e in out) + "\n];\n" + "\n#[rustfmt::skip]" + consts
    open(FRAMES, "w").write(text)
    print(f"wrote {FRAMES}: {len(out)} templates + SEATED", file=sys.stderr)


# ------------------------------------------------------------------ measure (R3)

CELL_U, CELL_V = 34 / 96, 16 / 93  # cells across / rows down per template pixel at 96x22


def part_sizes(p):
    """Each part drawn alone: {part: (cells across, rows down)}, and the frame's bands."""
    p, hp = resolve(p)
    out = {}

    def box(cv):
        px = cv.pixels()
        jj, ii = np.nonzero(px >= 0)
        return ((ii.max() - ii.min() + 1) * CELL_U, (jj.max() - jj.min() + 1) * CELL_V)

    cv = Canvas()
    cv.splat(*head_points(hp)[:2], np.zeros(len(head_points(hp)[0])), head_points(hp)[2])
    out["head"] = box(cv)
    cv = Canvas()
    cv.splat(*barrel_points(p))
    out["barrel"] = box(cv)
    for leg in p.legs:
        # the leg's own length, bone by bone in 3D (a raised or folded leg seen end on is
        # foreshortened, not smaller), in rows as a standing leg is measured
        n = sum(math.dist(a, b) for a, b in zip(leg.pts, leg.pts[1:]))
        name = ("hind" if leg.hind else "fore") + ("-near" if leg.near else "-far")
        out[name] = (n * CELL_V, None)
    px, _ = render(p)
    return out, set(np.unique(px[px >= 0]).tolist())


def measure():
    """R3: every walk and roll frame's head, barrel and legs against the standing frame's,
    in cells at 96x22; the frame's band set against the standing frame's."""
    ref, ref_b = part_sizes(stand())
    frames = [(f"walk{i + 1}", walk(i)) for i in range(8)]
    frames += [(f"roll{k + 1}", q) for k, q in enumerate(roll_strip())]
    print("part sizes in cells (across x rows); legs: bone length in rows; * = more than 1 off")
    print(f"{'stand':8} " + "  ".join(f"{k} {a:.1f}" + (f"x{b:.1f}" if b else "") for k, (a, b) in ref.items()))
    worst = 0.0
    for name, q in frames:
        got, bands = part_sizes(q)
        cells = []
        for k, (a, b) in got.items():
            ra, rb = ref[k]
            if k == "barrel" and name.startswith("roll"):
                # rolled over, the barrel shows its length and its own width or depth
                d = abs(a - ra)
            else:
                d = max(abs(a - ra), abs(b - rb) if b else 0.0)
            worst = max(worst, d)
            cells.append(f"{k} {a:.1f}" + (f"x{b:.1f}" if b else "") + ("*" if d > 1.0 else ""))
        extra = sorted(bands - ref_b)
        print(f"{name:8} " + "  ".join(cells) + (f"  bands not in stand: {extra}" if extra else ""))
    print(f"largest difference {worst:.2f} cells")
    return worst


def main():
    if len(sys.argv) >= 2 and sys.argv[1] == "measure":
        sys.exit(0 if measure() <= 1.0 else 1)
    if len(sys.argv) >= 3 and sys.argv[1] == "preview":
        out = sys.argv[2]
        os.makedirs(out, exist_ok=True)
        only = sys.argv[3:] or None
        imgs = []
        for p in poses() + changes():
            if only and p.name not in only:
                continue
            px, hp = render(p)
            cells = preview(px, hp, h=32, x0=30.0)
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
