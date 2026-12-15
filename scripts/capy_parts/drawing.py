"""Turning a pose into fur bands on the template grid."""
import math
from functools import cache

import numpy as np

from base import GROUND, RH, RU0, RV0, RW, SS, light_of
from head import (
    EAR_Z, HEAD_AXIS_V, HEAD_PIVOT, head_jaw, head_raster, head_roll_points, head_volume,
)
from barrel import BARREL_LEN, SPINE_V, WIDE, WIDE_K, profile
from legs import NECK_SLOPE_TO, spine, to_world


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
        return np.where(filled, g, 0).sum(2) / np.maximum(filled.sum(2), 1) > dither()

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
        thr = dither()
        q = np.clip(np.floor(mean + thr), 0, 9).astype(int)
        return np.where(filled * 2 >= SS * SS, q, -1)


@cache
def dither():
    return np.random.default_rng(12).random((RH, RW))


BARREL_FUR = [(0.0, 2.6), (0.5, 2.85), (0.9, 3.3), (1.2, 3.9), (1.5, 4.5), (1.8, 4.95),
              (2.1, 5.1), (2.4, 5.0), (2.8, 4.7), (math.pi, 4.6)]
BELLY_ROLL = [(1.6, 0.0), (2.1, 0.65), (2.6, 1.05), (math.pi, 1.25)]
NECK_DARK = 0.6
RUMP_RIM = 0.8
RUMP_DARK = (78.0, 99.0, 0.7)


def tuck_of(p):
    if p.tuck_s is not None:
        return p.tuck_s
    lo, mid, hi = p.tuck_at
    return p.tuck * np.interp(profile().s, [lo, mid, hi], [0.0, 1.0, 0.0])


def barrel_points(p):
    P, t, n, a = spine(p)
    top, bot = profile().top, profile().bot
    A = (bot - top) / 2 * (1 + (p.depth_k - 1) * profile().s / BARREL_LEN)
    E = SPINE_V - (top + bot) / 2
    B = WIDE * A * np.interp(profile().s, [k for k, _ in WIDE_K], [w for _, w in WIDE_K])
    step = 0.12
    ss = np.arange(0, len(profile().s), max(1, int(round(step / (profile().s[1] - profile().s[0])))))
    th = np.linspace(0, 2 * np.pi, int(2 * np.pi * A.max() / 0.12), endpoint=False)
    S, T = np.meshgrid(ss, th, indexing="ij")
    a_ = A[S]
    h = E[S] + a_ * np.cos(T)
    tw = tuck_of(p)
    if tw.any():
        h = h - np.where(np.cos(T) < 0, tw[S] * a_ * np.cos(T), 0.0)
    if p.scruff:
        w = np.clip((NECK_SLOPE_TO - profile().s[S]) / (NECK_SLOPE_TO - 4.0), 0, 1)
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
    band -= NECK_DARK * np.clip((34.0 - profile().s[S]) / 22.0, 0, 1) * (0.6 + 0.4 * np.clip(np.cos(T) + 0.3, 0, 1))
    g = np.minimum(np.gradient(A, profile().s), 0.0)
    band -= RUMP_RIM * (1.0 - 1.0 / np.sqrt(1.0 + g[S] ** 2))
    r0, r1, rk = RUMP_DARK
    band -= rk * np.clip((profile().s[S] - r0) / (r1 - r0), 0, 1) * np.clip(np.cos(T) + 0.4, 0, 1)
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
    U, V, E, WM = head_volume()[0], head_volume()[1], head_volume()[4], head_volume()[7]
    for u in range(int(head_raster().x0), int(head_raster().x0) + head_raster().band.shape[1] // SS):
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
        fb = fb + (1.0 - p.throat[3]) * head_jaw(head_volume()[0], head_volume()[1])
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
