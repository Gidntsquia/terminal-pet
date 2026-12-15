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
        self.depth = np.full((RH * SS, RW * SS), -1e9)
        self.band = np.full((RH * SS, RW * SS), -1.0)
        self.grey = np.zeros((RH * SS, RW * SS))

    def splat(self, horiz, vert, depth, band, grey=None):
        if grey is None:
            grey = np.zeros(len(horiz))
        iu = np.floor((horiz - RU0) * SS).astype(int)
        iv = np.floor((vert - RV0) * SS).astype(int)
        ok = (iu >= 0) & (iu < RW * SS) & (iv >= 0) & (iv < RH * SS)
        iu, iv, depth, band, grey = iu[ok], iv[ok], depth[ok], band[ok], grey[ok]
        if len(iu) == 0:
            return
        idx = iv * (RW * SS) + iu
        order = np.lexsort((depth, idx))
        idx, depth, band, grey = idx[order], depth[order], band[order], grey[order]
        last = np.r_[idx[1:] != idx[:-1], True]
        idx, depth, band, grey = idx[last], depth[last], band[last], grey[last]
        zf, bf, gf = self.depth.reshape(-1), self.band.reshape(-1), self.grey.reshape(-1)
        win = depth > zf[idx]
        zf[idx[win]] = depth[win]
        bf[idx[win]] = band[win]
        gf[idx[win]] = grey[win]

    def greys(self):
        sh = lambda cells: cells.reshape(RH, SS, RW, SS).transpose(0, 2, 1, 3).reshape(RH, RW, SS * SS)
        bands, greys = sh(self.band), sh(self.grey)
        filled = bands >= 0
        return np.where(filled, greys, 0).sum(2) / np.maximum(filled.sum(2), 1) > dither()

    def capsule(self, start, end, r0, r1, band, floor=None, bulge=0.3, rim=0.0):
        (ua, va, za), (ub, vb, zb) = start, end
        radius = max(r0, r1)
        lo_u, hi_u = min(ua, ub) - radius - 1, max(ua, ub) + radius + 1
        lo_v, hi_v = min(va, vb) - radius - 1, max(va, vb) + radius + 1
        us = (np.arange(math.floor(lo_u * SS), math.ceil(hi_u * SS)) + 0.5) / SS
        vs = (np.arange(math.floor(lo_v * SS), math.ceil(hi_v * SS)) + 0.5) / SS
        grid_u, grid_v = np.meshgrid(us, vs)
        du, dv = ub - ua, vb - va
        len_sq = du * du + dv * dv
        frac = np.clip(((grid_u - ua) * du + (grid_v - va) * dv) / len_sq, 0, 1) if len_sq > 1e-9 else grid_u * 0
        dist = np.hypot(grid_u - (ua + frac * du), grid_v - (va + frac * dv))
        rr = r0 + (r1 - r0) * frac
        mask = dist <= rr
        if floor is not None:
            mask &= grid_v < floor
        depth = za + (zb - za) * frac + bulge * np.sqrt(np.maximum(rr * rr - dist * dist, 0))
        b0, b1 = band if isinstance(band, tuple) else (band, band)
        bb = b0 + (b1 - b0) * frac
        if rim:
            bb = bb - rim * np.clip((dist / np.maximum(rr, 1e-6) - 0.62) / 0.38, 0, 1)
        self.splat(grid_u[mask], grid_v[mask], depth[mask], bb[mask])

    def pixels(self):
        bands = self.band.reshape(RH, SS, RW, SS).transpose(0, 2, 1, 3).reshape(RH, RW, SS * SS)
        filled = (bands >= 0).sum(2)
        mean = np.where(bands >= 0, bands, 0).sum(2) / np.maximum(filled, 1)
        thr = dither()
        level = np.clip(np.floor(mean + thr), 0, 9).astype(int)
        return np.where(filled * 2 >= SS * SS, level, -1)


@cache
def dither():
    return np.random.default_rng(12).random((RH, RW))


BARREL_FUR = [(0.0, 2.6), (0.5, 2.85), (0.9, 3.3), (1.2, 3.9), (1.5, 4.5), (1.8, 4.95),
              (2.1, 5.1), (2.4, 5.0), (2.8, 4.7), (math.pi, 4.6)]
BELLY_ROLL = [(1.6, 0.0), (2.1, 0.65), (2.6, 1.05), (math.pi, 1.25)]
NECK_DARK = 0.6
RUMP_RIM = 0.8
RUMP_DARK = (78.0, 99.0, 0.7)


def tuck_of(pose):
    if pose.tuck_s is not None:
        return pose.tuck_s
    lo, mid, hi = pose.tuck_at
    return pose.tuck * np.interp(profile().along, [lo, mid, hi], [0.0, 1.0, 0.0])


def barrel_points(pose):
    points, tangent, normal, angles = spine(pose)
    top, bot = profile().top, profile().bot
    half_depth = (bot - top) / 2 * (1 + (pose.depth_k - 1) * profile().along / BARREL_LEN)
    centre = SPINE_V - (top + bot) / 2
    half_wide = WIDE * half_depth * np.interp(profile().along, [at for at, _ in WIDE_K], [weight for _, weight in WIDE_K])
    step = 0.12
    ss = np.arange(0, len(profile().along), max(1, int(round(step / (profile().along[1] - profile().along[0])))))
    th = np.linspace(0, 2 * np.pi, int(2 * np.pi * half_depth.max() / 0.12), endpoint=False)
    along, around = np.meshgrid(ss, th, indexing="ij")
    a_ = half_depth[along]
    radial = centre[along] + a_ * np.cos(around)
    tw = tuck_of(pose)
    if tw.any():
        radial = radial - np.where(np.cos(around) < 0, tw[along] * a_ * np.cos(around), 0.0)
    if pose.scruff:
        weight = np.clip((NECK_SLOPE_TO - profile().along[along]) / (NECK_SLOPE_TO - 4.0), 0, 1)
        radial = radial - np.where(np.cos(around) > 0, pose.scruff * weight * np.cos(around), 0.0)
    lateral = half_wide[along] * np.sin(around)
    cos_a, si = math.cos(pose.roll), math.sin(pose.roll)
    off = radial * cos_a + lateral * si
    horiz = points[along, 0] + off * normal[along, 0]
    vert = points[along, 1] + off * normal[along, 1]
    depth = -radial * si + lateral * cos_a
    from_top = np.abs(np.angle(np.exp(1j * around)))
    nh, nl = np.cos(around) / np.maximum(a_, 1e-3), np.sin(around) / np.maximum(half_wide[along], 1e-3)
    nn = np.hypot(nh, nl)
    up = (nh * cos_a + nl * si) / nn * np.cos(angles[along])
    fur = np.interp(from_top, [at for at, _ in BARREL_FUR], [value for _, value in BARREL_FUR])
    if pose.roll:
        fur = fur + (1 - cos_a) / 2 * np.interp(from_top, [at for at, _ in BELLY_ROLL], [value for _, value in BELLY_ROLL])
    band = fur + light_of(up)
    band -= NECK_DARK * np.clip((34.0 - profile().along[along]) / 22.0, 0, 1) * (0.6 + 0.4 * np.clip(np.cos(around) + 0.3, 0, 1))
    slope = np.minimum(np.gradient(half_depth, profile().along), 0.0)
    band -= RUMP_RIM * (1.0 - 1.0 / np.sqrt(1.0 + slope[along] ** 2))
    r0, r1, rk = RUMP_DARK
    band -= rk * np.clip((profile().along[along] - r0) / (r1 - r0), 0, 1) * np.clip(np.cos(around) + 0.4, 0, 1)
    return horiz.ravel(), vert.ravel(), depth.ravel(), band.ravel()


def head_map(hp, horiz, vert):
    angle, sx, sy, au, av = hp[:5]
    sin_a, cos_a = math.sin(angle), math.cos(angle)
    du, dv = horiz - HEAD_PIVOT[0], vert - HEAD_PIVOT[1]
    return au + cos_a * sx * du + sin_a * sy * dv, av - sin_a * sx * du + cos_a * sy * dv


def head_points(hp):
    horiz, vert, depth, band = head_roll_points(hp[5] if len(hp) > 5 else 0.0)
    fu, fv = head_map(hp, horiz, vert)
    return fu, fv, band, depth


def head_slices():
    out = []
    grid_u, grid_v, ear, WM = head_volume()[0], head_volume()[1], head_volume()[4], head_volume()[7]
    for horiz in range(int(head_raster().x0), int(head_raster().x0) + head_raster().band.shape[1] // SS):
        mask = (~ear) & (grid_u >= horiz) & (grid_u < horiz + 1)
        if not mask.any():
            continue
        out.append((horiz, float(grid_v[mask].min() - 0.125), float(grid_v[mask].max() + 0.125), float(WM[mask].mean())))
    return out


def roll_feature(hp, horiz, vert):
    roll = hp[5] if len(hp) > 5 else 0.0
    if abs(roll) > 1e-3:
        sl = {cos_a: (top, bottom, half_w) for cos_a, top, bottom, half_w in head_slices()}
        top, bottom, half_w = sl.get(int(math.floor(horiz)), (0.0, 0.0, 0.0))
        if vert < top:
            half_w = EAR_Z
        else:
            mid, half = (top + bottom) / 2, max((bottom - top) / 2, 1.0)
            rel = min(abs(vert - mid) / half, 1.0)
            half_w = half_w * (1 - rel ** 3) ** (1 / 3)
        cos_a, s_ = math.cos(roll), math.sin(roll)
        depth = half_w if cos_a >= 0 else -half_w
        vert = HEAD_AXIS_V + (vert - HEAD_AXIS_V) * cos_a - depth * s_
    return head_map(hp, horiz, vert)


def resolve(pose):
    if pose.ground:
        _, vert, _, _ = barrel_points(pose)
        dv = GROUND - 0.01 + pose.sink - vert.max()
        pose.anchor = (pose.anchor[0], pose.anchor[1] + dv)
    if pose.head_hp is not None:
        hp = tuple(pose.head_hp) + ((0.0,) if len(pose.head_hp) < 6 else ())
    else:
        if pose.head_at is not None:
            at = pose.head_at
        else:
            station, hh = pose.neck
            ((horiz, vert, _),) = to_world(pose, station, [(0.0, hh, 0.0)])
            at = (horiz + pose.head_off[0], vert + pose.head_off[1])
        hp = (pose.head_a, 1.0, pose.head_sy, at[0], at[1], pose.head_roll)
        if pose.head_ground:
            fv = head_points(hp)[1]
            hp = hp[:4] + (hp[4] + GROUND - 0.3 - fv.max() + pose.head_sink,) + hp[5:]
    return pose, hp


SUNK_DROP = 2.0
JOWL_NEAR = 2.0
THROAT_FILL = False


def throat_points(fu, fv, fb, start, slope, cap, weight=1.0):
    if weight < 1.0 or not THROAT_FILL:
        return np.zeros(0), np.zeros(0), np.zeros(0)
    cols = np.floor(fu * SS).astype(int)
    chin = fu[fv > fv.max() - 1.0].min() + start
    us, vs, bs = [], [], []
    for col in np.unique(cols[fu >= chin]):
        hits = np.flatnonzero(cols == col)
        i = hits[np.argmax(fv[hits])]
        count = int(min((col / SS - chin) * slope, cap, GROUND - fv[i]) * SS)
        if count <= 0:
            continue
        band = fb[i]
        us.append(np.full(count, (col + 0.5) / SS))
        vs.append(fv[i] + (np.arange(count) + 0.5) / SS)
        bs.append(np.full(count, band))
    if not us:
        return np.zeros(0), np.zeros(0), np.zeros(0)
    return np.concatenate(us), np.minimum(np.concatenate(vs), GROUND - 0.01), np.concatenate(bs)


def jowl_points(fu, fv, fb):
    cols = np.floor(fu * SS).astype(int)
    chin = cols[fv > fv.max() - 0.5].min()
    us, vs, bs = [], [], []
    for col in np.unique(cols[cols >= chin]):
        hits = np.flatnonzero(cols == col)
        i = hits[np.argmax(fv[hits])]
        count = int((GROUND - fv[i]) * SS)
        if count <= 0:
            continue
        us.append(np.full(count, (col + 0.5) / SS))
        vs.append(fv[i] + (np.arange(count) + 0.5) / SS)
        bs.append(np.full(count, fb[i]))
    if not us:
        return np.zeros(0), np.zeros(0), np.zeros(0)
    return np.concatenate(us), np.minimum(np.concatenate(vs), GROUND - 0.01), np.concatenate(bs)


def render(pose, grey=False):
    pose, hp = resolve(pose)
    cv = Canvas()
    floor = GROUND if pose.clamp else None
    for leg in pose.legs:
        world = to_world(pose, leg.along, leg.pts)
        radii, bands = leg.radii, leg.bands
        if floor is not None:
            world = [(horiz, min(vert, GROUND - rr), depth) for (horiz, vert, depth), rr in zip(world, radii)]
        cut = floor if floor is not None else (None if pose.below else GROUND)
        for joint in range(len(world) - 1):
            cv.capsule(world[joint], world[joint + 1], radii[joint], radii[joint + 1], bands[joint], cut, rim=leg.rim if joint == 0 else 0.0)
    horiz, vert, depth, band = barrel_points(pose)
    if floor is not None:
        keep = vert < GROUND + SUNK_DROP
        horiz, vert, depth, band = horiz[keep], vert[keep], depth[keep], band[keep]
        vert = np.minimum(vert, GROUND - 0.01)
    cv.splat(horiz, vert, depth, band)
    fu, fv, fb, fz = head_points(hp)
    if pose.throat is not None and len(pose.throat) > 3 and pose.throat[3] < 1.0 and abs(hp[5]) < 1e-9:
        fb = fb + (1.0 - pose.throat[3]) * head_jaw(head_volume()[0], head_volume()[1])
    mg = muzzle_grey(hp)
    if floor is not None:
        keep = fv < GROUND
        fu, fv, fb, fz, mg = fu[keep], fv[keep], fb[keep], fz[keep], mg[keep]
        fv = np.minimum(fv, GROUND - 0.01)
    cv.splat(fu, fv, 1e6 + fz, fb, mg)
    if floor is not None and len(fv) and GROUND - fv.max() < JOWL_NEAR and abs(hp[5]) < 0.05:
        ju, jv, jb = jowl_points(fu, fv, fb)
        cv.splat(ju, jv, np.full(len(ju), -1e8), jb)
    if pose.throat is not None and len(fv):
        tu, tv, tb = throat_points(fu, fv, fb, *pose.throat)
        cv.splat(tu, tv, np.full(len(tu), -1e8), tb)
    px = tidy(cv.pixels())
    if grey:
        return px, hp, cv.greys() & (px >= 0)
    return px, hp


MUZZLE_GREY = (5.0, 36.0)


def muzzle_grey(hp):
    horiz = head_roll_points(hp[5] if len(hp) > 5 else 0.0)[0]
    low, high = MUZZLE_GREY
    return np.clip((high - horiz) / (high - low), 0.0, 1.0)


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
    rows, cols = px.shape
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
                if 0 <= yy < rows and 0 <= xx < cols and pocket[yy, xx] and not seen[yy, xx]:
                    seen[yy, xx] = True
                    stack.append((yy, xx))
        if len(comp) > most:
            continue
        rim = [px[yy, xx] for y, x in comp for yy, xx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1))
               if 0 <= yy < rows and 0 <= xx < cols and px[yy, xx] >= 0]
        band = int(round(sum(rim) / len(rim))) if rim else 0
        for y, x in comp:
            px[y, x] = band
    return px
