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
    horiz = NOSE_TRACE[0] + HEAD_K * (pt[0] - NOSE_TRACE[0])
    vert = NOSE_TRACE[1] + HEAD_K * (pt[1] - NOSE_TRACE[1])
    pu = NOSE_TRACE[0] + HEAD_K * (PIVOT_TRACE[0] - NOSE_TRACE[0])
    pv = NOSE_TRACE[1] + HEAD_K * (PIVOT_TRACE[1] - NOSE_TRACE[1])
    cos_a, sin_a = math.cos(HEAD_TILT), math.sin(HEAD_TILT)
    du, dv = horiz - pu, vert - pv
    return (pu + cos_a * du + sin_a * dv, pv - sin_a * du + cos_a * dv)


HEAD_STAND = [_k(point) for point in HEAD_TRACE]
HEAD_TOP = sorted(_k(point) for point in HEAD_TRACE[:9])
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
    cos_a, sin_a = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    du, dv = pt[0] - HEAD_STAND_AT[0], pt[1] - HEAD_STAND_AT[1]
    return (cos_a * du - sin_a * dv, sin_a * du + cos_a * dv)


def _place():
    xs = [_home(point)[0] for point in HEAD_STAND]
    cx, cy, rx, ry = EAR_STAND
    ys = [_home((cx + rx * math.cos(angle), cy + ry * math.sin(angle)))[1]
          for angle in np.linspace(0, 2 * math.pi, 64)]
    return (int(round(0.4 - min(xs))), int(round(0.2 - min(ys))))


HEAD_PIVOT = _place()


def _local(pt):
    du, dv = _home(pt)
    return (HEAD_PIVOT[0] + du, HEAD_PIVOT[1] + dv)


def _ilocal(pt):
    x, y = _local(pt)
    return (int(round(x)), int(round(y)))


HEAD_OUTLINE = [_local(point) for point in HEAD_STAND]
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


def _stand_of(grid_x, grid_y):
    cos_a, si = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    return HEAD_STAND_AT[0] + cos_a * grid_x + si * grid_y, HEAD_STAND_AT[1] - si * grid_x + cos_a * grid_y


FACE_BAND = 4.3
FACE_NOSE = 0.1


def head_shade(grid_x, grid_y):
    su, sv = _stand_of(grid_x, grid_y)
    band = FACE_BAND + 0.0 * su
    band += FACE_NOSE * np.clip((27.0 - su) / 19.0, 0, 1)
    top = np.interp(su, [horiz for horiz, _ in HEAD_TOP], [vert for _, vert in HEAD_TOP])
    behind = np.clip((su - EAR_STAND[0] - 1.0) / 5.0, 0, 1)
    band -= 0.8 * np.clip((7.0 - (sv - top)) / 5.0, 0, 1) * behind
    band += 0.15 * np.exp(-((su - CHEEK_STAND[0]) ** 2 / 70.0 + (sv - CHEEK_STAND[1]) ** 2 / 24.0))
    return band - head_jaw(grid_x + HEAD_PIVOT[0], grid_y + HEAD_PIVOT[1])


def head_jaw(x, y):
    return 1.1 * np.clip((y - (JAW - 6.0)) / 5.0, 0, 1) * np.clip((x - 10.0) / 8.0, 0, 1)


def ear_mask(su, sv):
    cx, cy, rx, ry = EAR_STAND
    dy = np.where(sv > cy, 0.0, np.abs((sv - cy) / ry))
    return (np.abs((su - cx) / rx) ** EAR_N + dy ** EAR_N <= 1.0) & (sv <= cy + ry)


@cache
def head_raster():
    x0, y0, x1, y1 = -4, -4, 60, 50
    width, height = (x1 - x0) * SS, (y1 - y0) * SS
    img = Image.new("L", (width, height), 0)
    draw = ImageDraw.Draw(img)
    draw.polygon([((x - x0) * SS, (y - y0) * SS) for x, y in catmull(HEAD_OUTLINE, 8)], fill=255)
    mask = np.array(img) > 127
    ys = (np.arange(height) + 0.5) / SS + y0
    xs = (np.arange(width) + 0.5) / SS + x0
    grid_x, grid_y = np.meshgrid(xs - HEAD_PIVOT[0], ys - HEAD_PIVOT[1])
    cos_a, si = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    su = HEAD_STAND_AT[0] + cos_a * grid_x + si * grid_y
    sv = HEAD_STAND_AT[1] - si * grid_x + cos_a * grid_y
    ear_at = ear_mask(su, sv)
    band = head_shade(grid_x, grid_y)
    band = np.where(mask, band, -1.0)
    band[ear_at] = 3.3
    return HeadRaster(band, x0, y0)


HEAD_HALF_W = [(0.0, 10.4), (5.8, 11.8), (14.0, 12.6), (23.0, 12.8), (35.0, 12.8), (46.0, 11.8)]
EAR_Z, EAR_T = 6.7, 1.4


@cache
def head_volume():
    height, width = head_raster().band.shape
    ys = (np.arange(height) + 0.5) / SS + head_raster().y0
    xs = (np.arange(width) + 0.5) / SS + head_raster().x0
    grid_x, grid_y = np.meshgrid(xs - HEAD_PIVOT[0], ys - HEAD_PIVOT[1])
    cos_a, si = math.cos(HEAD_STAND_A), math.sin(HEAD_STAND_A)
    su = HEAD_STAND_AT[0] + cos_a * grid_x + si * grid_y
    sv = HEAD_STAND_AT[1] - si * grid_x + cos_a * grid_y
    ear = ear_mask(su, sv) & (head_raster().band >= 0)
    body = (head_raster().band >= 0) & ~ear
    rows = np.arange(height)[:, None].repeat(width, 1).astype(float)
    any_ = body.any(0)
    top = np.where(any_, np.where(body, rows, np.inf).min(0), 0.0)
    bot = np.where(any_, np.where(body, rows, -np.inf).max(0), 0.0)
    mid = np.broadcast_to((top + bot) / 2, (height, width))
    half = np.broadcast_to(np.maximum((bot - top) / 2, 1.0), (height, width))
    srel = np.clip((rows - mid) / half, -1, 1)
    rel = np.abs(srel)
    wmax = np.interp(grid_x + HEAD_PIVOT[0], [along for along, _ in HEAD_HALF_W], [wide for _, wide in HEAD_HALF_W])
    half_w = np.maximum(wmax * (1 - rel ** 3) ** (1 / 3), 0.5)
    jj, ii = np.nonzero(head_raster().band >= 0)
    us, vs = [], []
    for oy in (0.25, 0.75):
        for ox in (0.25, 0.75):
            us.append((ii + ox) / SS + head_raster().x0)
            vs.append((jj + oy) / SS + head_raster().y0)
    copies = 4
    tiled = lambda along: np.tile(along[jj, ii], copies)
    jaw = head_jaw(grid_x + HEAD_PIVOT[0], grid_y + HEAD_PIVOT[1])
    return (np.concatenate(us), np.concatenate(vs), tiled(head_raster().band), tiled(half_w), tiled(ear),
            tiled(srel), tiled(half / SS), tiled(wmax), tiled(jaw))


HEAD_AXIS_V = float(HEAD_PIVOT[1])


def head_roll_points(roll):
    grid_u, grid_v, bands, half_w, ear, rel, half_h, WM, jaw = head_volume()
    if abs(roll) < 1e-9:
        return grid_u, grid_v, np.zeros(len(grid_u)), bands
    cos_a, sin_a = math.cos(roll), math.sin(roll)
    hb = ~ear
    us, vs, zs, bs = [], [], [], []
    for slice_at in np.linspace(-1.0, 1.0, 9):
        depth = slice_at * half_w[hb]
        ndv = np.sign(rel[hb]) * rel[hb] ** 2 / half_h[hb]
        nz = np.sign(slice_at) * (np.abs(depth) / WM[hb]) ** 2 / WM[hb]
        nn = np.maximum(np.hypot(ndv, nz), 1e-6)
        up0 = -ndv / nn
        up1 = -(ndv * cos_a - nz * sin_a) / nn
        light = light_of
        had = np.where(up0 < 0, -jaw[hb] * np.clip(-up0, 0, 1), 0.0)
        us.append(grid_u[hb]); vs.append(grid_v[hb]); zs.append(depth)
        bs.append(bands[hb] + light(up1) - had)
    for side in (1.0, -1.0):
        for slice_at in (-1.0, 0.0, 1.0):
            us.append(grid_u[ear]); vs.append(grid_v[ear]); zs.append(np.full(ear.sum(), side * EAR_Z + slice_at * EAR_T))
            bs.append(bands[ear])
    horiz, vert, depth, band = (np.concatenate(x) for x in (us, vs, zs, bs))
    dv = vert - HEAD_AXIS_V
    return horiz, HEAD_AXIS_V + dv * cos_a - depth * sin_a, dv * sin_a + depth * cos_a, np.clip(band, 0.0, 9.0)
