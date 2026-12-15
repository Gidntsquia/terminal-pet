"""The head: its traced outline, landmarks, shading and rolled volume."""
import math
from collections import namedtuple
from functools import cache

from PIL import Image
from PIL import ImageDraw
import numpy as np

from base import SS, catmull, light_of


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
HeadRaster = namedtuple("HeadRaster", "band x0 y0")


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


@cache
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
    return HeadRaster(band, x0, y0)


HEAD_HALF_W = [(0.0, 10.4), (5.8, 11.8), (14.0, 12.6), (23.0, 12.8), (35.0, 12.8), (46.0, 11.8)]
EAR_Z, EAR_T = 6.7, 1.4


@cache
def head_volume():
    h, w = head_raster().band.shape
    ys = (np.arange(h) + 0.5) / SS + head_raster().y0
    xs = (np.arange(w) + 0.5) / SS + head_raster().x0
    X, Y = np.meshgrid(xs - HEAD_PIVOT[0], ys - HEAD_PIVOT[1])
    c, si = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    su = HEAD_STAND_AT[0] + c * X + si * Y
    sv = HEAD_STAND_AT[1] - si * X + c * Y
    ear = ear_mask(su, sv) & (head_raster().band >= 0)
    body = (head_raster().band >= 0) & ~ear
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
    jj, ii = np.nonzero(head_raster().band >= 0)
    us, vs = [], []
    for oy in (0.25, 0.75):
        for ox in (0.25, 0.75):
            us.append((ii + ox) / SS + head_raster().x0)
            vs.append((jj + oy) / SS + head_raster().y0)
    k = 4
    t = lambda a: np.tile(a[jj, ii], k)
    jaw = head_jaw(X + HEAD_PIVOT[0], Y + HEAD_PIVOT[1])
    return (np.concatenate(us), np.concatenate(vs), t(head_raster().band), t(half_w), t(ear),
            t(srel), t(half / SS), t(wmax), t(jaw))


HEAD_AXIS_V = float(HEAD_PIVOT[1])


def head_roll_points(roll):
    U, V, B, W, E, R, H, WM, J = head_volume()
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
