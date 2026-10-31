#!/usr/bin/env python3
"""Rotoscope the standing capybara and its walk off a photo (round 10).

    plans/r8/venv/bin/python -I scripts/capy_roto.py [--preview DIR]

The standing body, its 8-frame walk and the grazing head are cut straight out of Giles
Laurent's side-view photo of a walking capybara (CC BY-SA 4.0, `plans/r8/ref/028.jpg`):
the animal is segmented off its background (colour threshold, then closing / filling /
largest blob), every template pixel takes the mean brightness of the photo pixels under
it, and the brightness is mapped to the fur bands 0-9 by its rank in the body, so the
sprite keeps the photo's own outline and light (dark legs, lit back, shadowed belly).
The legs are cut out below the belly and swung as rigid pieces about their tops (behind
the body, so a swung leg never opens a gap); the head is fitted to the seated head's eye,
ear and nostril so the renderer's eye, ear fold and nostril land on the photo's.
Writes the templates into `src/capybara_frames.rs`.
"""
import math
import os
import re
import sys

import numpy as np
from PIL import Image
from scipy import ndimage as nd

Image.MAX_IMAGE_PIXELS = None
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REF = os.path.join(ROOT, "plans", "r8", "ref")
FRAMES = os.path.join(ROOT, "src", "capybara_frames.rs")
GROUND = 92  # the template ground row
HEAD_PIVOT = (38, 18)  # as in capybara_art.rs

# ------------------------------------------------------------------ the photo
W1 = 1280  # the photo is worked at 1280 px wide
PS = 0.235  # template pixels per photo pixel (a seated capybara's size)
NOSE_X, GROUND_Y = 834.0, 673.0  # nose tip on column 0, feet on the ground row


def load():
    im = Image.open(os.path.join(REF, "028.jpg")).convert("RGB")
    im = im.resize((W1, round(W1 * im.height / im.width)), Image.LANCZOS)
    return np.asarray(im).astype(float)


def segment(a):
    """The capybara's pixels: dark, red-over-green-and-blue, smoothed into one blob."""
    b = nd.gaussian_filter(a, (2.5, 2.5, 0))
    r, g, bl = b[..., 0], b[..., 1], b[..., 2]
    lum = 0.3 * r + 0.59 * g + 0.11 * bl
    m = (lum < 112) & (r > g + 4) & (r > bl + 12)
    m |= (lum < 70) & (g < r + 10)
    m = nd.binary_closing(m, iterations=1)
    m = nd.binary_fill_holes(m)
    m = nd.binary_opening(m, iterations=2)
    lab, n = nd.label(m)
    m = lab == 1 + int(np.argmax(nd.sum(m, lab, range(1, n + 1))))
    h, w = m.shape
    yy, xx = np.mgrid[0:h, 0:w]
    # the grey fur behind the eye fails the colour test: fill the head as its hull
    head = m & (xx >= 700) & (yy < 545)
    m |= hull(head)
    # the ear is a small round lobe on the crown; at a cell's size the photo's thin
    # ear is lost, so it is drawn as a disc as wide as the real one is tall
    m |= (xx - PHOTO_EAR[0]) ** 2 + (yy - PHOTO_EAR[1] + 4) ** 2 <= 12 ** 2
    # No neck: the photo's head is stretched out mid-stride, so the chest is filled in
    # to drop straight from the chin to the forelegs (moved forward under it, LEGS dx)
    m |= poly_mask(CHEST, m.shape)
    # the muzzle ends square: its front is as tall as it is a little behind the tip
    col = np.nonzero(m[:, int(NOSE_X) - 14] & (yy[:, 0] < 545))[0]
    m |= (xx >= NOSE_X - 14) & (yy >= col.min() + 4) & (yy <= col.max())
    # a deep jaw: the head's underside runs level back from the lips to the throat
    m |= poly_mask(JAW, m.shape)
    # the nose overhangs the mouth: below it the lips and chin are set back
    m &= ~poly_mask(MOUTH, m.shape)
    m &= xx <= NOSE_X  # whiskers and the grey beard past the nose
    # the grass between the feet: below the hooves' tops keep only the dark legs
    lum0 = 0.3 * a[..., 0] + 0.59 * a[..., 1] + 0.11 * a[..., 2]
    m &= ~((yy > 650) & (lum0 > 95))
    m = nd.binary_opening(m, iterations=1)
    lab, n = nd.label(m)
    m = lab == 1 + int(np.argmax(nd.sum(m, lab, range(1, n + 1))))
    return m & (yy <= GROUND_Y)


def hull(m):
    """Filled convex hull of mask `m`."""
    ys, xs = np.nonzero(m)
    pts = sorted(set(zip(xs.tolist(), ys.tolist())))

    def cross(o, p, q):
        return (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])

    lo, up = [], []
    for p in pts:
        while len(lo) >= 2 and cross(lo[-2], lo[-1], p) <= 0:
            lo.pop()
        lo.append(p)
    for p in reversed(pts):
        while len(up) >= 2 and cross(up[-2], up[-1], p) <= 0:
            up.pop()
        up.append(p)
    poly = lo[:-1] + up[:-1]
    return poly_mask(poly, m.shape)


def poly_mask(poly, shape):
    img = Image.new("L", (shape[1], shape[0]), 0)
    from PIL import ImageDraw
    ImageDraw.Draw(img).polygon([tuple(p) for p in poly], fill=1)
    return np.asarray(img).astype(bool)


# ------------------------------------------------------------------ the pieces
# The belly line (photo y) the legs are cut off below, and the four legs: the photo
# polygon each is cut from (reaching up under the belly, so a swung leg's top stays
# hidden), the point it swings about, and the angle (deg, + = foot toward the nose) it
# has in the photo. Far legs are drawn darker, behind.
BELLY = 556
FAR_DX = 34  # the far foreleg is drawn this far behind the near one
JAW = [(740, 480), (NOSE_X - 14, 500), (NOSE_X - 30, 546), (760, 548), (745, 540)]
MOUTH = [(NOSE_X - 4, 498), (NOSE_X + 2, 490), (NOSE_X + 2, 600), (790, 600), (790, 552), (NOSE_X - 30, 548), (NOSE_X - 24, 512)]
CHEST = [(600, 470), (700, 470), (742, 530), (738, 556), (600, 556)]
LEGS = {
    # near hind: the shin out of the thigh, reaching back at the end of its stance
    "nh": {"poly": [(278, 562), (346, 562), (338, 680), (284, 680)],
           "pivot": (305, 545), "photo": 0.0, "far": False, "dx": 62.0},
    # far hind: the dark leg under the flank
    "fh": {"poly": [(380, 530), (432, 530), (434, 680), (380, 680)],
           "pivot": (402, 556), "photo": 2.0, "far": True, "dx": -8.0},
    # near fore: straight under the shoulder (both forelegs are drawn from it)
    "nf": {"poly": [(556, 530), (612, 530), (618, 680), (552, 680)],
           "pivot": (585, 552), "photo": 2.0, "far": False, "dx": 114.0},
}
# phase of each leg at walk frame 0, a lateral-sequence walk (near hind, near fore, far
# hind, far fore a quarter apart); stance is the first STANCE of the cycle
PHASE = {"nh": 0.62, "nf": 0.87, "fh": 0.12, "ff": 0.37}
STANCE = 0.62
SWING = {"h": 5.0, "f": 4.0}  # degrees either side of upright
LIFT = 9.0  # photo px a swinging foot rises


def leg_angle(phase, amp):
    """(angle, lift) of a leg at `phase`: in stance the planted foot moves back from +amp
    to -amp; in the swing it comes forward again, raised."""
    p = phase % 1.0
    if p < STANCE:
        return amp - 2 * amp * p / STANCE, 0.0
    s = (p - STANCE) / (1 - STANCE)
    return -amp + 2 * amp * (0.5 - 0.5 * math.cos(math.pi * s)), LIFT * math.sin(math.pi * s)


# ------------------------------------------------------------------ splatting
# A capybara's barrel hangs deep and its legs show only about a quarter of its height
# (photo 028 is mid-stride, legs stretched); the photo's rows from the flank down are
# remapped so the belly drops to DEEP_BELLY and the legs below it shorten to match.
FLANK, DEEP_BELLY = 450.0, 575.0
LEG_UP = 14.0  # photo px the legs are drawn up into the body
SINK = 27.0
CHEST_X = 805.0  # the chest's front, under the chin


def deepen(x, y):
    """Remapped photo row; the head and the throat below it (x past the shoulder) keep
    theirs, fading in over the shoulder."""
    y = np.asarray(y, dtype=float)
    t = np.clip((CHEST_X - np.asarray(x, dtype=float)) / 110.0, 0, 1)  # the chest stays above the elbows
    # and the whole animal sinks SINK px, its legs shortening under it
    sink = SINK * np.clip((GROUND_Y - y) / (GROUND_Y - BELLY), 0, 1)
    return y + t * (deep_rows(y) - y) + sink


def deep_rows(y):
    up = FLANK + (y - FLANK) * (DEEP_BELLY - FLANK) / (BELLY - FLANK)
    dn = DEEP_BELLY + (y - BELLY) * (GROUND_Y - DEEP_BELLY) / (GROUND_Y - BELLY)
    return np.where(y <= FLANK, y, np.where(y <= BELLY, up, dn))


# The back peaks over the hips and runs down to a lower crown: the topline in front of
# HIP_X is let down by up to DROP photo px at the head (which drops whole), the drop
# fading to nothing at the belly line so the legs stay put.
HIP_X, DROP = 330.0, 34.0
FLAT = 0.15
HIP_LIFT = 0.2
HEAD_DROP = 30.0


def slope(x, y):
    x = np.asarray(x, dtype=float)
    y = np.asarray(y, dtype=float)
    d = DROP * np.clip((x - HIP_X) / (700.0 - HIP_X), 0, 1)
    head = np.clip((x - 690.0) / 40.0, 0, 1)
    w = np.clip((BELLY - y) / 150.0, 0, 1)
    # and the barrel is let down by FLAT of its height above the belly line, to about
    # 3 times as long as deep
    # (less over the shoulder, so the neck's top meets the head's crown without a dip)
    f = FLAT - (FLAT - HEAD_DROP / (BELLY - 420.0)) * np.clip((x - 560.0) / 130.0, 0, 1)
    y = np.where(y < BELLY, BELLY - (BELLY - y) * (1 - f * (1 - head)), y)
    y = y + head * HEAD_DROP  # the head drops with the neck's top
    # and the hips stand highest: the back over them is raised by HIP_LIFT of its height
    lift = HIP_LIFT * np.clip((560.0 - x) / (560.0 - HIP_X), 0, 1)
    y = np.where(y < BELLY, BELLY - (BELLY - y) * (1 + lift), y)
    return y + d * (w + head * (1 - w))


# The photo's barrel is stretched out mid-stride: the flank between the hip and the
# shoulder is shortened to SQUEEZE, so the whole animal is about twice as long as tall.
SQ0, SQ1, SQUEEZE = 380.0, 640.0, 1.05


def squeeze(x):
    x = np.asarray(x, dtype=float)
    return np.where(x >= SQ1, x, np.where(x >= SQ0, SQ1 - (SQ1 - x) * SQUEEZE,
                                          x + (SQ1 - SQ0) * (1 - SQUEEZE)))


def to_tpl(x, y):
    """Template (u, v) of photo point (x, y): mirrored so the nose is on the left."""
    y = slope(x, y)
    x = squeeze(x)
    return (NOSE_X - x) * PS, GROUND + 1 - (GROUND_Y - deepen(x, y)) * PS


class Raster:
    """Template pixels accumulated from photo pixels: brightness sum and coverage."""

    def __init__(self):
        self.u0, self.v0, self.w, self.h = -20, -10, 200, GROUND + 12
        self.s = np.zeros((self.h, self.w))
        self.n = np.zeros((self.h, self.w))
        self.top = np.zeros((self.h, self.w), dtype=bool)

    def splat(self, xs, ys, lum, over):
        """Photo pixels at (xs, ys) with brightness `lum`; `over` paints over what is
        there (the body over the legs), otherwise only adds where nothing is on top."""
        u, v = to_tpl(xs, ys)
        iu = np.floor(u).astype(int) - self.u0
        iv = np.floor(v).astype(int) - self.v0
        ok = (iu >= 0) & (iu < self.w) & (iv >= 0) & (iv < self.h)
        iu, iv, lum = iu[ok], iv[ok], lum[ok]
        if over:
            fresh = np.zeros_like(self.s)
            cnt = np.zeros_like(self.n)
            np.add.at(fresh, (iv, iu), lum)
            np.add.at(cnt, (iv, iu), 1)
            hit = cnt > 0
            full = cnt * PS * PS >= 0.45
            # a pixel the body covers shows only the body
            self.s[full] = fresh[full]
            self.n[full] = cnt[full]
            part = hit & ~full
            self.s[part] += fresh[part]
            self.n[part] += cnt[part]
            self.top |= full
        else:
            keep = ~self.top[iv, iu]
            np.add.at(self.s, (iv[keep], iu[keep]), lum[keep])
            np.add.at(self.n, (iv[keep], iu[keep]), 1)

    def put(self, cov, rows, c, ref):
        """Fill template column c over `rows` with fur, lit like column `ref` there."""
        for r in rows:
            if cov[r, c] and self.top[r, c]:
                continue
            if cov[r, ref] and self.top[r, ref] and self.n[r, ref]:
                val = self.s[r, ref] / self.n[r, ref]
            else:  # never a leg's darker fur
                val = self.coat
            cov[r, c] = True
            self.top[r, c] = True
            self.s[r, c], self.n[r, c] = val, 1

    def brick(self, cov, tp, eu, ptop, bel):
        """The head as a brick: a flat crown sloping a little to the nose, a rounded
        corner, then a tall vertical nose face down to the mouth (the chin below it is
        the photo's, set back)."""
        body0 = cov & self.top
        self.coat = float(np.median(self.s[body0] / np.maximum(self.n[body0], 1)))
        nose = int(np.nonzero(body0.any(0))[0].min())
        ec = eu - 3  # the ear's column: its bump is kept
        te0 = int(tp[eu])
        te = te0 - HEAD_UP  # the crown stands above the back's line at the ear
        jb = int(np.nonzero(body0[:, nose + 10])[0].max())
        # the head is HEAD_DEEP of the barrel's depth: its jaw sits well above the belly
        # line, and the chest, from under the ear back, drops below it to the forelegs
        chest = ec + CHEST_AT
        jb = int(te0 + HEAD_DEEP * (bel - ptop))
        for c in range(nose + NOTCH, chest):  # a flat jaw from the chin back to the chest
            self.put(cov, range(te + 2, jb + 1), c, c)
        for c in range(nose, chest):
            cov[jb + 1:, c] &= ~self.top[jb + 1:, c]
            self.top[jb + 1:, c] = False
        for c in range(chest, chest + 14):
            col = np.nonzero(cov[:, c] & self.top[:, c])[0]
            if len(col):
                self.put(cov, range(int(col.min()), bel + 1), c, chest + 16)
        H = jb - te
        self.head = (nose, ec, chest, te, jb)
        mouth = int(te + NOSE_TALL * H)
        R = BRICK_R
        for c in range(nose, ec - EAR_HALF):
            d = c - nose
            lim = te + CROWN_SLOPE * (ec - c)
            if d < R:
                lim += R - math.sqrt(max(0.0, R * R - (R - d) ** 2))
            v0 = int(math.ceil(lim - 1e-6))
            cut = np.arange(cov.shape[0]) < v0
            cov[cut, c] = False
            self.top[cut, c] = False
            self.put(cov, range(v0, mouth + 1), c, nose + R + 2)
        # the ear stands EAR_UP rows proud of the crown, and behind it the nape dips
        # NAPE rows before the back rises: the head reads as a block set on the body
        for c in range(ec - EAR_HALF, ec + EAR_HALF + 1):
            d = abs(c - ec) / (EAR_HALF + 0.5)
            up = int(round(EAR_UP * math.sqrt(max(0.0, 1 - d * d))))
            self.put(cov, range(te - up, te + 2), c, c)
        for c in range(ec + EAR_HALF + 1, ec + EAR_HALF + 1 + NAPE_W):
            d = (c - (ec + EAR_HALF + 1)) / NAPE_W
            dip = NAPE * math.sin(math.pi * min(1.0, 0.25 + d))
            v0 = int(round(te + dip))
            cut = np.arange(cov.shape[0]) < v0
            cov[cut, c] = False
            self.top[cut, c] = False
        # under the nose the mouth and chin step back NOTCH columns (the nose overhangs);
        # under the tall nose face a small notch (the mouth), then the chin a little
        # behind the nose and a level jaw back to the throat: the head stays a deep brick
        chin = nose + NOTCH
        for c in range(nose, chest):
            bot = jb if c >= chin else int(round(jb - (chin - c) * CHIN_SLOPE))
            if MOUTH_W > 0 and c < nose + MOUTH_W:
                bot = max(bot, mouth)
            cov[bot + 1:, c] &= ~self.top[bot + 1:, c]
            self.top[bot + 1:, c] = False
            have = np.nonzero(cov[:, c] & self.top[:, c])[0]
            start = int(have.min()) if len(have) else te
            self.put(cov, range(start, bot + 1), c, min(c, nose + NOTCH + 6))
        self.mouth = (mouth, nose + 2, nose + MOUTH_W + 4)
        # the mouth: a notch MOUTH_W wide, MOUTH_H tall, cut in under the nose face
        for c in range(nose, nose + MOUTH_W):
            rows = np.arange(cov.shape[0])
            cut = (rows > mouth) & (rows <= mouth + MOUTH_H)
            cov[cut, c] = False
            self.top[cut, c] = False

    def bands(self, lo, hi):
        """Rows of fur bands: covered pixels' mean brightness ranked into 0-9."""
        cov = self.n * PS * PS >= 0.3  # stretched rows thin the splats out
        # a body column the stretched neck skipped is filled from its neighbours, so the
        # legs behind do not show through it as a dark seam
        for _ in range(2):
            lt = np.roll(self.top, 1, 1) & np.roll(self.top, -1, 1) & ~self.top
            m1 = np.where(self.n > 0, self.s / np.maximum(self.n, 1), 0)
            nb = (np.roll(m1, 1, 1) * np.roll(self.top, 1, 1) + np.roll(m1, -1, 1) * np.roll(self.top, -1, 1)) / 2
            self.s[lt], self.n[lt] = nb[lt], 1
            self.top |= lt
            cov |= lt
        cov = nd.binary_fill_holes(cov)
        # no neck: the topline runs straight from behind the ear to the rump's peak (its
        # upper hull there), filling the dip a stretched-out neck leaves
        body0 = cov & self.top
        cols = np.nonzero(body0.any(0))[0]
        tp = np.argmax(body0, 0)
        eu = int(round(to_tpl(*grow_head(np.float64(PHOTO_EAR[0]), np.float64(PHOTO_EAR[1])))[0])) - self.u0 + 3
        seg = [c for c in cols if c >= eu]
        if seg:
            # one arch: the peak sits over the hips, a fifth of the length from the
            # rear, and behind it the rump falls away on a quarter ellipse, steep and
            # round, down to RUMP_LOW of the barrel's depth
            rear = int(cols.max())
            hip = int(rear - HIP_AT * (rear - cols.min()))
            ptop = int(tp[[c for c in seg if c <= hip]].min()) if any(c <= hip for c in seg) else int(tp[hip])
            bel = int(np.nonzero(body0[:, hip])[0].max())
            drop = RUMP_LOW * (bel - ptop)
            for c in range(hip, rear + 1):
                t = (c - hip) / max(1, rear - hip)
                lim = ptop + drop * (1 - math.sqrt(max(0.0, 1 - t * t)))
                cut = np.arange(cov.shape[0]) < lim
                cov[cut, c] = False
                self.top[cut, c] = False
                if tp[c] > lim:  # fill up to the arch where the photo's back is lower
                    fill = slice(int(math.ceil(lim)), tp[c])
                    cov[fill, c] = True
                    self.top[fill, c] = True
                    self.s[fill, c] = self.s[tp[c], c] / max(1, self.n[tp[c], c])
                    self.n[fill, c] = 1
            # in front of the hips the back falls in a dome to the crown behind the ear
            te = int(tp[eu]) if eu < len(tp) else ptop
            for c in range(eu, hip):
                t = (hip - c) / max(1, hip - eu)
                lim = ptop + (te - ptop) * t ** DOME
                v0 = int(math.ceil(lim - 1e-6))
                cut = np.arange(cov.shape[0]) < v0
                cov[cut, c] = False
                self.top[cut, c] = False
                if tp[c] > v0:
                    fill = slice(v0, tp[c])
                    cov[fill, c] = True
                    self.top[fill, c] = True
                    self.s[fill, c] = self.s[tp[c], c] / max(1, self.n[tp[c], c])
                    self.n[fill, c] = 1
        if seg:  # nothing sticks out behind the rump
            cov[:, rear - 2:] &= self.top[:, rear - 2:]
            # the rump's lower rear rounds in towards the hock, no corner left behind
            L = int(RUMP_IN_H * (bel - ptop))
            for r in range(bel - L, cov.shape[0]):
                q = min(1.0, (r - (bel - L)) / max(1, L))
                inset = RUMP_IN * (1 - math.sqrt(max(0.0, 1 - q * q)))
                c0 = int(rear + 1 - inset)
                body_r = cov[r, c0:] & self.top[r, c0:]
                cov[r, c0:] &= ~body_r
                self.top[r, c0:] &= ~body_r
        if seg:  # no hind foot trails out behind the thigh
            tu, _ = to_tpl(np.float64(THIGH[0]), np.float64(THIGH[1]))
            c_lim = int(round(tu - self.u0 + THIGH_R[0]))
            cov[:, c_lim:] &= self.top[:, c_lim:]
        if seg:
            self.brick(cov, tp, eu, ptop, bel)
            # no foot reaches out under the head: the chest drops clean to the forelegs
            chest = self.head[2]
            cov[:, :chest] &= self.top[:, :chest]
        lab, n = nd.label(cov)
        if n > 1:  # loose specks (a toe tip, a whisker) go
            sz = nd.sum(cov, lab, range(1, n + 1))
            cov = np.isin(lab, [i + 1 for i in range(n) if sz[i] >= 6])
        mean = np.where(self.n > 0, self.s / np.maximum(self.n, 1), 0)
        # One cell is 2x3 sextant pixels, about 4x6 template pixels, and takes one tone,
        # so the photo's light is kept only in broad strokes (a wide blur, squeezed
        # around the coat tone) on top of the coat's own pattern: a darker ridge along
        # the back, a paler belly, darker legs.
        body = cov & self.top
        sm = nd.gaussian_filter(np.where(body, mean, 0), BLUR)
        wt = nd.gaussian_filter(body.astype(float), BLUR)
        lit = np.where(body, sm / np.maximum(wt, 1e-6), 0)
        z = (lit - np.median(lit[body])) / max(1e-6, (hi - lo) / 4)
        # bands 0-9 as the seated template has them (the renderer dithers between its
        # five tones): the photo's light, ranked around the coat's middle band
        band = 4.0 + LIGHT * np.clip(z, -1.0, 1.0)
        top = np.where(body.any(0), np.argmax(body, 0), 0)
        dpx = np.arange(body.shape[0])[:, None] - top[None, :]
        bot = body.shape[0] - 1 - np.argmax(body[::-1], 0)
        bot = nd.maximum_filter1d(bot, 9)  # a steady line, not each column's stair
        dbot = bot[None, :] - np.arange(body.shape[0])[:, None]
        # the paler belly: the lowest cell of the barrel (not the head, left of HEAD_U)
        pale = (dbot < BELLY_PX) & (np.arange(body.shape[1])[None, :] > HEAD_U)
        band = np.where(pale, np.maximum(band, 6.0), band)
        cc = np.arange(body.shape[1])[None, :]
        rr = np.arange(body.shape[0])[:, None]
        nose, ec, chest, te, jb = self.head if hasattr(self, "head") else (0, -99, -99, 0, 0)
        # the ridge runs along the back only: the head is one even block of coat
        band = np.where((dpx < RIDGE) & (cc > ec + EAR_HALF + NAPE_W // 2), np.minimum(band, RIDGE_BAND), band)
        head = body & (cc < chest)
        band = np.where(head, 4.0, band)
        if hasattr(self, "mouth"):  # the mouth line: a dark dash along the nose's lower edge
            mr, mc0, mc1 = self.mouth
            ml = body & (rr >= mr - 2) & (rr <= mr) & (cc >= mc0) & (cc < mc1)
            band = np.where(ml, 0.0, band)
        # the throat: a darker crease from under the ear down to the jaw's back corner
        mid = te + THROAT * (jb - te)
        crease = body & (abs(cc - (chest - 1 - (rr - mid) * 0.15)) < 1.6) & (rr > mid) & (rr <= jb + 2)
        band = np.where(crease, 2.0, band)
        legs = cov & ~self.top
        raw = np.where(self.n > 0, self.s / np.maximum(self.n, 1), 0)
        lz = (raw - np.median(lit[body])) / max(1e-6, (hi - lo) / 4)
        band = np.where(legs, 0.0, band)  # the legs are the darkest of the coat
        # the hind thigh: a darker oval in the rump that the hind shin comes out of
        tu, tv = to_tpl(np.float64(THIGH[0]), np.float64(THIGH[1]))
        vv, uu = np.mgrid[0:band.shape[0], 0:band.shape[1]]
        oval = ((uu + self.u0 - tu) / THIGH_R[0]) ** 2 + ((vv + self.v0 - tv) / THIGH_R[1]) ** 2 <= 1
        band = np.where(body & oval, np.minimum(band, 1.0), band)
        # the pale belly stops in front of the thigh
        band = np.where(body & (uu + self.u0 > tu - THIGH_R[0]) & (band >= 6), 4.0, band)
        band = np.clip(np.round(band), 0, 9).astype(int)
        return cov, band


BLUR = 2.6  # template px: the wet fur's streaks are noise at this size
TONE_BAND = (0, 2, 4, 7, 9)
HIP_AT = 0.2
THIGH, THIGH_R = (392.0, 520.0), (10.0, 13.0)  # photo centre, template radii
THROAT = 0.35  # the throat crease starts this far down the head
NOSE_TALL = 0.75  # the nose face's share of the head's height
HEAD_DEEP = 0.6  # head height over barrel depth
CHEST_AT = 1  # the chest's front, columns behind the ear
JAW_CURVE = 0.2  # the jaw's underside: under 1 drops fast behind the chin
HEAD_UP = 4  # template px the crown is raised over the photo's
LIP_R = 5.0  # template px: the nose's lower front corner, rounded
MOUTH_W, MOUTH_H = 15, 30  # template px: the mouth notch under the nose
CHIN_SLOPE = 0.8  # the chin's front, rows per column, back from the nose
NOTCH = 18  # template px the chin sits behind the nose
BRICK_R = 6  # template px: the rounded corner between crown and nose
CROWN_SLOPE = 0.0  # rows per column the crown falls toward the nose
EAR_HALF = 3
EAR_UP = 4  # rows the ear stands above the crown
NAPE, NAPE_W = 2.0, 10  # the dip behind the ear: rows deep, columns long
RUMP_IN, RUMP_IN_H = 10.0, 0.45  # the rump's lower rear rounds in: columns, of the depth
DOME = 1.5  # the back's fall toward the head: 1 straight, 2 a round dome
RUMP_LOW = 0.95
BELLY_PX = 6  # template px of paler belly fur
HEAD_U = 66  # template columns of head and chin, which keep the coat tone
LIGHT = 0.35  # bands the photo's light moves the coat
RIDGE_BAND = 2.0  # the ridge: solid tone 1, partial cells resolve without dithering
RIDGE = 10  # template px: the dark ridge along the back, fading out over as much again


def tone_ends(lum, body):
    v = lum[body]
    return np.percentile(v, 3), np.percentile(v, 97)


def rot(xs, ys, piv, deg, lift):
    a = math.radians(deg)
    # + = foot toward the nose (the photo faces right): turn counter-clockwise on screen
    c, s = math.cos(a), math.sin(a)
    dx, dy = xs - piv[0], ys - piv[1]
    return piv[0] + c * dx + s * dy, piv[1] - s * dx + c * dy - lift


# ------------------------------------------------------------------ the head
# Photo landmarks (1280 px photo): eye centre, ear centre, nostril; and the seated head's
# (template px, + 0.5 as the renderer's head_xy samples) eye (EYE_AT + EYE_DROP), ear
# (EAR_AT) and the standing nostril (STAND_NOSTRIL).
PHOTO_EYE, PHOTO_EAR, PHOTO_NOSTRIL = (757, 433), (734, 430), (827, 458)  # eye and nostril set high, as the brick head has them
HEAD_EYE, HEAD_EAR, HEAD_NOSTRIL = (22.5, 14.5), (33.5, 3.5), (5.5, 16.5)


def fit_head(dv=0.0):
    """(a, sx, sy, at.u, at.v) putting the seated head's eye, ear and nostril on the
    photo's: frame = at + k R(-a) (p - pivot), solved as a complex least squares."""
    zs = [complex(p[0] - HEAD_PIVOT[0], p[1] - HEAD_PIVOT[1])
          for p in (HEAD_EYE, HEAD_EAR, HEAD_NOSTRIL)]
    ws = [complex(*to_tpl(*grow_head(np.float64(p[0]), np.float64(p[1]))))
          for p in (PHOTO_EYE, PHOTO_EAR, PHOTO_NOSTRIL)]
    ws = [w + complex(0, dv) for w in ws]
    n = len(zs)
    mz, mw = sum(zs) / n, sum(ws) / n
    al = sum((w - mw) * (z - mz).conjugate() for z, w in zip(zs, ws)) / sum(
        abs(z - mz) ** 2 for z in zs)
    be = mw - al * mz
    k, a = abs(al), -math.atan2(al.imag, al.real)
    return (round(a, 3), round(k, 3), round(k, 3), round(be.real, 3), round(be.imag, 3))


# ------------------------------------------------------------------ frames
def build(a, m, lum, frame=None, graze=0.0):
    """One standing template: walk frame `frame` (None = standing still), its rows, u0,
    v0. `graze` (0..1) bends the head and neck down to the grass."""
    h, w = m.shape
    yy, xx = np.mgrid[0:h, 0:w]
    lo, hi = tone_ends(lum, m & (yy < BELLY))
    r = Raster()
    body = m & ((yy < BELLY) | (xx > 790))
    # legs first (far ones darker), then the body over them
    order = [("fh", "fh", "h"), ("ff", "nf", "f"), ("nh", "nh", "h"), ("nf", "nf", "f")]
    for name, src, kind in order:
        L = LEGS[src]
        pm = nd.binary_dilation(poly_mask(L["poly"], m.shape) & m, iterations=1)
        ys_, xs_ = np.nonzero(pm)
        if frame is None:
            ang, lift = 0.0, 0.0
        else:
            ang, lift = leg_angle(PHASE[name] + frame / 8.0, SWING[kind])
            if kind == "h":  # a hind foot is not pushed out past the rump
                ang = max(ang, 0.1 * SWING["h"])  # under the hips, never trailing
            ang = ang - (L["photo"] if src == name else L["photo"])
        if frame is None and name != src:  # standing: the far fore just behind the near
            ang = 0.0
        if name != src:  # the far leg sits a little toward the rump
            xs_s = xs_ - FAR_DX
        else:
            xs_s = xs_
        x2, y2 = rot(xs_s.astype(float), ys_.astype(float), (L["pivot"][0] - (FAR_DX if name != src else 0), L["pivot"][1]), ang, lift)
        # clip to the ground row
        l2 = lum[ys_, xs_] * (0.6 if name in ("fh", "ff") else 0.8)
        x2 = x2 + L.get("dx", 0.0)
        y2 = y2 - LEG_UP  # shorter legs: the feet drawn up under the body
        keep = y2 <= GROUND_Y
        r.splat(x2[keep], y2[keep], l2[keep], over=False)
    bob = 0.0
    if frame is not None:
        # the body rides highest when one foot of a pair is under it, twice a cycle
        bob = 3.0 * (0.5 + 0.5 * math.cos(4 * math.pi * (frame / 8.0)))
    ys_, xs_ = np.nonzero(body)
    x2, y2 = xs_.astype(float), ys_.astype(float) - bob
    x2, y2 = grow_head(x2, y2)
    if graze > 0:
        x2, y2 = bend_head(x2, y2, graze)
    r.splat(x2, y2, lum[ys_, xs_], over=True)
    cov, band = r.bands(lo, hi)
    return pack(r, cov, band), bob


# At a cell's size the eye, ear and nostril crowd onto a head a dozen pixels long; like
# any small sprite the head is drawn a little big (HEAD_GROW), grown from the neck.
HEAD_GROW = 1.4
HEAD_GROW_X = 1.15
GROW_AT = (650.0, 480.0)


def grow_head(xs, ys):
    t = np.clip((np.asarray(xs) - GROW_AT[0]) / 70.0, 0, 1)
    k = 1 + (HEAD_GROW - 1) * t
    kx = 1 + (HEAD_GROW_X - 1) * t  # grown less in length: a short, deep block
    return GROW_AT[0] + (xs - GROW_AT[0]) * kx, GROW_AT[1] + (ys - GROW_AT[1]) * k


NECK = (705.0, 470.0)  # the neck bends about here when it grazes


def bend_head(xs, ys, k):
    """Bend the head (and the neck behind it, fading) down toward the grass."""
    t = np.clip((xs - (NECK[0] - 60)) / 60.0, 0, 1)
    a = math.radians(48 * k) * t
    c, s = np.cos(a), np.sin(a)
    dx, dy = xs - NECK[0], ys - NECK[1]
    return NECK[0] + c * dx - s * dy, NECK[1] + s * dx + c * dy + 18 * k * t


def pack(r, cov, band):
    vs, us = np.nonzero(cov)
    v0, v1, u0, u1 = vs.min(), vs.max(), us.min(), us.max()
    rows = []
    for v in range(v0, v1 + 1):
        rows.append("".join(str(band[v, u]) if cov[v, u] else "." for u in range(u0, u1 + 1)))
    return rows, int(u0 + r.u0), int(v0 + r.v0)


# ------------------------------------------------------------------ splice
def key_str(key):
    a, b, q, f, st, kick, down, chin = key
    return f"({a}, {b}, {q}, {f}, {st}, {str(kick).lower()}, {str(down).lower()}, {str(chin).lower()})"


def splice(text, key, head, rows, u0, v0):
    pat = re.compile(r"    Tpl \{ key: " + re.escape(key_str(key)) + r", head: \([^)]*\), u0: -?\d+, v0: -?\d+, rows: &\[\n(?:        \"[^\n]*\",\n)+    \] \},\n")
    hd = ", ".join(repr(float(x)) for x in head)
    new = (f"    Tpl {{ key: {key_str(key)}, head: ({hd}), u0: {u0}, v0: {v0}, rows: &[\n"
           + "".join(f'        "{row}",\n' for row in rows) + "    ] },\n")
    out, n = pat.subn(lambda _: new, text)
    if n != 1:
        sys.exit(f"key {key} matched {n} templates")
    return out


def main():
    a = load()
    m = segment(a)
    lum = 0.3 * a[..., 0] + 0.59 * a[..., 1] + 0.11 * a[..., 2]
    # the filled-in chest has grass and a striding leg behind it: give it the coat's light
    chest = poly_mask(CHEST, m.shape)
    lum = np.where(chest, np.median(lum[m & ~chest & (np.mgrid[0:m.shape[0], 0:m.shape[1]][0] < BELLY)]), lum)
    text = open(FRAMES).read()
    still, _ = build(a, m, lum)
    text = splice(text, (1, 1, 0, -1, 0, False, False, False), fit_head(), *still)
    for f in range(8):
        (rows, u0, v0), bob = build(a, m, lum, frame=f)
        text = splice(text, (1, 1, 0, f, 0, False, False, False), fit_head(-bob * PS), rows, u0, v0)
    open(FRAMES, "w").write(text)
    if "--preview" in sys.argv:
        d = sys.argv[sys.argv.index("--preview") + 1]
        Image.fromarray((m * 255).astype("uint8")).save(os.path.join(d, "roto_mask.png"))
        for line in still[0]:
            print(line)


if __name__ == "__main__":
    main()
