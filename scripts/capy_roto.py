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
LEG_GAP = 2  # template rows under the pale belly before the legs go dark
BOB = 5.0  # photo px the body rides up twice a stride
LEG_UP_T = 3  # template px the feet are drawn up, then the whole template let down
SINK = 27.0
# the forelegs, drawn (template px): the near leg's front edge FORE_AT behind the throat,
# FORE_W (top, foot) wide, the far one FORE_FAR behind it, both swung about a point
# FORE_PIVOT above the belly line; the chest's lower front rounds off over FORE_ROUND
FORE_AT, FORE_W, FORE_FAR, FORE_PIVOT = 9, (12, 9), 0, 14
FORE_TOE, FORE_FOOT, FORE_ROUND, FORE_CLEAR = 3, 3, 4, 30
FORE_SWING = 2.0  # the drawn legs swing this many times the photo's leg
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
SQ0, SQ1, SQUEEZE = 380.0, 640.0, 0.95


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
        self.mouth = (mouth, nose + 2, nose + MOUTH_DASH)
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
        # measured from the topline smoothed along the back, so the ridge is an even band
        # and not a stair of dark blocks under each step of the outline
        top_s = nd.uniform_filter1d(top.astype(float), RIDGE_SMOOTH)
        dpx = np.arange(body.shape[0])[:, None] - top_s[None, :]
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
            band = np.where(ml, 1.0, band)
        # the throat: a darker crease from under the ear down to the jaw's back corner
        mid = te + THROAT * (jb - te)
        crease = body & (abs(cc - (chest - 1 - (rr - mid) * 0.15)) < 1.6) & (rr > mid) & (rr <= jb + 2)
        band = np.where(crease, 2.0, band)
        legs = cov & ~self.top
        raw = np.where(self.n > 0, self.s / np.maximum(self.n, 1), 0)
        lz = (raw - np.median(lit[body])) / max(1e-6, (hi - lo) / 4)
        band = np.where(legs, 0.0, band)  # the legs are the darkest of the coat
        # below the barrel's belly line everything is leg: the chest's foot of coat too
        if pale.any():
            low = pale.shape[0] - 1 - np.argmax(pale[::-1], 0)  # each column's lowest pale row
            belly_r = int(np.percentile(low[pale.any(0)], 25))  # the barrel's, not the chest's
            band = np.where(cov & (rr > belly_r + LEG_GAP), 0.0, band)
        # the hind thigh: a darker oval in the rump that the hind shin comes out of
        tu, tv = to_tpl(np.float64(THIGH[0]), np.float64(THIGH[1]))
        vv, uu = np.mgrid[0:band.shape[0], 0:band.shape[1]]
        oval = ((uu + self.u0 - tu) / THIGH_R[0]) ** 2 + ((vv + self.v0 - tv) / THIGH_R[1]) ** 2 <= 1
        band = np.where(body & oval, np.minimum(band, 1.0), band)
        # the pale belly stops in front of the thigh
        band = np.where(body & (uu + self.u0 > tu - THIGH_R[0]) & (band >= 6), 4.0, band)
        band = np.clip(np.round(band), 0, 9).astype(int)
        if hasattr(self, "head"):
            # the barrel's belly line: the pale belly's lowest row, mid-barrel
            pr = np.nonzero(((band >= 6) & cov & self.top).any(1))[0]
            if len(pr):
                self.forelegs(cov, band, int(pr.max()))
        return cov, band

    def forelegs(self, cov, band, belly_r):
        """The forelegs drawn clean: whatever the photo left under the chest (a striding
        leg seen at a slant, the chest's fur run down it) goes, and in its place the chest
        ends at the belly line in a rounded corner and a straight dark leg drops from under
        the shoulder to the ground, a short foot pointing forward; the far leg, when the
        walk swings it apart from the near one, shows behind it."""
        nose, ec, chest, te, jb = self.head
        ground = int(np.nonzero(cov.any(1))[0].max())
        c0, c1 = chest - 4, chest + FORE_CLEAR
        rows = np.arange(cov.shape[0])[:, None]
        cols = np.arange(cov.shape[1])[None, :]
        zone = (cols >= c0) & (cols < c1) & (rows > belly_r)
        cov &= ~zone
        # the chest's lower front rounds off into the elbow
        for r in range(belly_r - FORE_ROUND + 1, belly_r + 1):
            q = (r - (belly_r - FORE_ROUND)) / FORE_ROUND
            inset = int(round(FORE_ROUND * (1 - math.sqrt(max(0.0, 1 - q * q)))))
            have = np.nonzero(cov[r])[0]
            if len(have) and inset:
                cov[r, have.min():have.min() + inset] = False
        ang = getattr(self, "fore_ang", {"nf": (0.0, 0.0), "ff": (0.0, 0.0)})
        px = chest + FORE_AT
        piv = (px, belly_r - FORE_PIVOT)
        for name in ("ff", "nf"):
            a, lift = ang[name]
            a = math.radians(a)
            off = FORE_FAR if name == "ff" else 0
            for r in range(belly_r + 1, ground + 1):
                # the leg's half widths (toward the nose, toward the rump) at this row
                t = (r - belly_r) / max(1, ground - belly_r)
                back = FORE_W[0] / 2 + (FORE_W[1] - FORE_W[0]) / 2 * t
                front = back + (FORE_TOE if r >= ground - FORE_FOOT else 0)
                for c in range(c0 - 4, c1 + 4):
                    # rotate the cell back into the upright leg's frame
                    dx, dy = c + 0.5 - piv[0] - off, r + 0.5 - piv[1] + lift
                    ux = math.cos(a) * dx + math.sin(a) * dy
                    uy = -math.sin(a) * dx + math.cos(a) * dy
                    if -front <= ux <= back and uy <= ground + 0.5 - piv[1]:
                        cov[r, c] = True
                        band[r, c] = 0


BLUR = 2.6  # template px: the wet fur's streaks are noise at this size
TONE_BAND = (0, 2, 4, 7, 9)
HIP_AT = 0.2
THIGH, THIGH_R = (392.0, 520.0), (10.0, 13.0)  # photo centre, template radii
THROAT = 0.35  # the throat crease starts this far down the head
NOSE_TALL = 0.72  # the nose face's share of the head's height
HEAD_DEEP = 0.45  # head height over barrel depth
CHEST_AT = 1  # the chest's front, columns behind the ear
JAW_CURVE = 0.2  # the jaw's underside: under 1 drops fast behind the chin
HEAD_UP = 8  # template px the crown is raised over the photo's
LIP_R = 5.0  # template px: the nose's lower front corner, rounded
MOUTH_W, MOUTH_H = 8, 30  # template px: the mouth notch under the nose
MOUTH_DASH = 8  # template px: the dark mouth line along the nose's lower edge
CHIN_SLOPE = 10.0  # the chin's front, rows per column, back from the nose
NOTCH = 8  # template px the chin sits behind the nose
BRICK_R = 4  # template px: the rounded corner between crown and nose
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
RIDGE_SMOOTH = 15  # template px the topline is averaged over for the ridge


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
    fore = {}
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
        if kind == "f":  # the forelegs are drawn afresh (Raster.forelegs) at this swing
            fore[name] = (0.0 if frame is None else ang + L["photo"], lift)
        keep = y2 <= GROUND_Y
        y2 = y2 - LEG_UP_T / PS  # shorter legs: the feet drawn up (the template is let down after)
        r.splat(x2[keep], y2[keep], l2[keep], over=False)
    bob = 0.0
    if frame is not None:
        # the body rides highest when one foot of a pair is under it, twice a cycle
        bob = BOB * (0.5 + 0.5 * math.cos(4 * math.pi * (frame / 8.0)))
    ys_, xs_ = np.nonzero(body)
    x2, y2 = xs_.astype(float), ys_.astype(float) - bob
    x2, y2 = grow_head(x2, y2)
    if graze > 0:
        x2, y2 = bend_head(x2, y2, graze)
    r.splat(x2, y2, lum[ys_, xs_], over=True)
    r.fore_ang = {k: (v[0] * FORE_SWING, v[1] * PS) for k, v in fore.items()}
    cov, band = r.bands(lo, hi)
    build.last = r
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



# ------------------------------------------------------------------ derived poses
# The pose changes (stand <-> sit, lie, roll), the graze and the stretch were drawn by
# capy_walk.py from its standing capybara. They are carried over to this one: each old
# template's body outline moves by the change from the old standing body to this one
# (signed distance fields, weighted by how standing the template is), and its head is
# this standing head, placed by the old template's head transform moved the same way.
# sitting is morphed straight from the seated outline; lying (rump first) and the roll
# keep the old in-betweens' steps, moved by the change in the standing body
MORPH_BLEND = (0,)
OLD_REV = "f590208^"  # the last frames capy_walk.py wrote
SIT_F = [0, 0.25, 0.5, 0.75, 1]
LIE_F = [0, 0.3, 0.58, 0.8, 1]


def stand_weight(key):
    a, b, q, f, st, kick, down, chin = key
    if (a, b) == (1, 1):
        return 1.0 if f == -1 and (st or down or chin) else None
    if 1 not in (a, b) or a == b:
        return None
    other = b if a == 1 else a
    fq = {0: SIT_F, 2: LIE_F}.get(other, SIT_F)
    toward = fq[q] if a == 1 else fq[4 - q]  # fraction of the way to the other pose
    return 1.0 - toward


def parse_tpls(text):
    out = {}
    for mt in re.finditer(r"Tpl \{ key: \(([^)]*)\), head: \(([^)]*)\), u0: (-?\d+), v0: (-?\d+), rows: &\[(.*?)\] \}", text, re.S):
        k = [x.strip() for x in mt.group(1).split(",")]
        key = tuple(int(x) for x in k[:5]) + tuple(x == "true" for x in k[5:])
        head = tuple(float(x) for x in mt.group(2).split(","))
        out[key] = (head, int(mt.group(3)), int(mt.group(4)), re.findall(r'"([.0-9]+)"', mt.group(5)))
    return out


CU0, CV0, CW, CH = -40, -40, 240, 200  # the common canvas (template px)


def canvas(rows, u0, v0):
    g = np.full((CH, CW), -1, int)
    for y, line in enumerate(rows):
        for x, ch in enumerate(line):
            if ch != ".":
                g[v0 + y - CV0, u0 + x - CU0] = int(ch)
    return g


def sdf(mask):
    return nd.distance_transform_edt(~mask) - nd.distance_transform_edt(mask)


def head_inv(hd, pu, pv):
    """Seated-head coordinates of template points (the inverse of HeadP::map)."""
    a, sx, sy, au, av = hd
    s, c = math.sin(a), math.cos(a)
    du, dv = pu - au, pv - av
    # [c sx, s sy; -s sx, c sy]^-1 = [c/sx, -s/sx; s/sy, c/sy]
    return HEAD_PIVOT[0] + (c * du - s * dv) / sx, HEAD_PIVOT[1] + (s * du + c * dv) / sy


def head_fwd(hd, qu, qv):
    a, sx, sy, au, av = hd
    s, c = math.sin(a), math.cos(a)
    du, dv = qu - HEAD_PIVOT[0], qv - HEAD_PIVOT[1]
    return au + c * sx * du + s * sy * dv, av - s * sx * du + c * sy * dv


def derive(text, new_rows, nu0, nv0, new_hd, head_mask_new):
    """Rewrite the derived templates in `text` from the old ones (OLD_REV)."""
    import subprocess
    old_text = subprocess.run(["git", "-C", ROOT, "show", OLD_REV + ":src/capybara_frames.rs"],
                              capture_output=True, text=True, check=True).stdout
    old = parse_tpls(old_text)
    o_hd, ou0, ov0, orows = old[(1, 1, 0, -1, 0, False, False, False)]
    vv, uu = np.mgrid[0:CH, 0:CW]
    U, V = uu + CU0 + 0.5, vv + CV0 + 0.5

    def old_head(hd, g):
        # the old head: the seated head's box (capy_walk.py copied cols 0..41, rows 0..27)
        qu, qv = head_inv(hd, U, V)
        return (g >= 0) & (qu >= -2) & (qu <= 43) & (qv >= -2) & (qv <= 29)

    gn = canvas(new_rows, nu0, nv0)
    go = canvas(orows, ou0, ov0)
    n_head = head_mask_new & (gn >= 0)
    n_body, o_body = (gn >= 0) & ~n_head, (go >= 0) & ~old_head(o_hd, go)
    delta = sdf(n_body) - sdf(o_body)
    tn = np.where(gn >= 0, gn, -1)
    ni = nd.distance_transform_edt(tn < 0, return_distances=False, return_indices=True)
    tone_new = tn[ni[0], ni[1]]  # the standing tone nearest each canvas pixel
    for key, (hd, u0, v0, rows) in old.items():
        w = stand_weight(key)
        if w is None:
            continue
        if key[0] == key[1]:  # graze and stretch: this standing body, the head bent
            g = canvas(rows, u0, v0)
            ohead = old_head(hd, g)
            low = GROUND - 1 if key[6] else None  # the grazing mouth at the grass
            text = bend(text, key, gn, n_head, new_hd, hd[0] - o_hd[0], low)
            continue
        g = canvas(rows, u0, v0)
        body = (g >= 0) & ~old_head(hd, g)
        o = key[1] if key[0] == 1 else key[0]
        if o in MORPH_BLEND:  # straight from the other pose at rest to this standing one
            if o == 0:  # the seated template lives in capybara_art.rs, at 0, 0
                art = open(os.path.join(ROOT, "src", "capybara_art.rs")).read()
                blk = art[art.index("const SEATED: [&str; 93] = ["):]
                trows = re.findall(r'"([.0-9]+)"', blk[: blk.index("];")])
                t_hd, tu0, tv0 = (0.0, 1.0, 1.0, float(HEAD_PIVOT[0]), float(HEAD_PIVOT[1])), 0, 0
            else:
                t_hd, tu0, tv0, trows = old[(o, o, 0, -1, 0, False, False, False)]
            g = canvas(trows, tu0, tv0)
            body = (g >= 0) & ~old_head(t_hd, g)
            nb = ((1 - w) * sdf(body) + w * sdf(n_body)) < 0
        else:
            nb = (sdf(body) + w * delta) < 0
        # tones: the standing ones, fading to the old template's by how far it has gone
        idx = nd.distance_transform_edt(g < 0, return_distances=False, return_indices=True)
        tone_old = g[idx[0], idx[1]]
        out = np.where(nb, np.round(w * tone_new + (1 - w) * tone_old).astype(int), -1)
        # the head: this standing head under the old transform moved by w of the change
        h2 = tuple(x + w * (n - o) for x, n, o in zip(hd, new_hd, o_hd))
        qu, qv = head_inv(h2, U, V)
        su, sv = head_fwd(new_hd, qu, qv)
        si, sj = np.floor(sv).astype(int) - CV0, np.floor(su).astype(int) - CU0
        ok = (si >= 0) & (si < CH) & (sj >= 0) & (sj < CW)
        si, sj = np.clip(si, 0, CH - 1), np.clip(sj, 0, CW - 1)
        hm = ok & n_head[si, sj]
        out = np.where(hm, gn[si, sj], out)
        # close the seam where the head meets the morphed neck
        near = nd.binary_dilation(hm, iterations=6)
        fill = nd.binary_closing(out >= 0, structure=np.ones((5, 5)), iterations=2) & near & (out < 0)
        out = np.where(fill, tone_new, out)
        vs, us = np.nonzero(out >= 0)
        v_0, v_1, u_0, u_1 = vs.min(), vs.max(), us.min(), us.max()
        rows2 = ["".join(str(out[v, u]) if out[v, u] >= 0 else "." for u in range(u_0, u_1 + 1))
                 for v in range(v_0, v_1 + 1)]
        text = splice(text, key, tuple(round(x, 3) for x in h2), rows2, int(u_0 + CU0), int(v_0 + CV0))
    return text



NECK_W = 14  # template columns behind the head over which a bend fades out


def bend(text, key, gn, n_head, new_hd, da, low):
    """The standing template with its head turned `da` (nose down when positive) about
    the top of the neck, the neck behind fading; with `low` the head is let down until
    its lowest pixel is on that row (the grazing mouth in the grass)."""
    vs, us = np.nonzero(n_head)
    chest = us.max() + 1
    top, jaw = vs.min(), vs.max()
    P = (chest + 0.5, top + 0.5)
    vv, uu = np.nonzero(gn >= 0)
    out = np.full(gn.shape, -1, int)
    c0 = np.full(gn.shape, 0.0)
    best = {}
    for dy in (0.125, 0.375, 0.625, 0.875):
        for dx in (0.125, 0.375, 0.625, 0.875):
            u, v = uu + dx, vv + dy
            t = np.clip((P[0] + NECK_W - u) / NECK_W, 0, 1)
            t = t * np.clip((jaw + 3 - v) / 3, 0, 1)  # the forelegs stay put
            a = da * t
            s_, c_ = np.sin(a), np.cos(a)
            du, dv = u - P[0], v - P[1]
            pu, pv = P[0] + c_ * du + s_ * dv, P[1] - s_ * du + c_ * dv
            best.setdefault("pts", []).append((pu, pv, t, gn[vv, uu]))
    pts = best["pts"]
    drop = 0.0
    if low is not None:
        hv = np.concatenate([pv[t > 0.99] for pu, pv, t, _ in pts])
        drop = max(0.0, low - CV0 + 0.5 - hv.max())
    for pu, pv, t, tone in pts:
        pv = pv + drop * t
        i, j = np.floor(pv).astype(int), np.floor(pu).astype(int)
        ok = (i >= 0) & (i < gn.shape[0]) & (j >= 0) & (j < gn.shape[1])
        out[i[ok], j[ok]] = tone[ok]
    # the head tuple turned and let down the same way
    a, sx, sy, au, av = new_hd
    du, dv = au - CU0 - P[0], av - CV0 - P[1]
    s_, c_ = math.sin(da), math.cos(da)
    hu, hv_ = P[0] + c_ * du + s_ * dv + CU0, P[1] - s_ * du + c_ * dv + drop + CV0
    h2 = (round(a + da, 3), sx, sy, round(hu, 3), round(hv_, 3))
    vs, us = np.nonzero(out >= 0)
    v_0, v_1, u_0, u_1 = vs.min(), vs.max(), us.min(), us.max()
    rows = ["".join(str(out[v, u]) if out[v, u] >= 0 else "." for u in range(u_0, u_1 + 1))
            for v in range(v_0, v_1 + 1)]
    return splice(text, key, h2, rows, int(u_0 + CU0), int(v_0 + CV0))


# lying and soaking are this standing capybara too, so every pose shows one animal: lying
# down lets the body down onto its belly rump first (the legs fold away under it, the
# chin comes to rest on the ground), and soaking is the standing body sunk in the water
# to just under the eye and nostril
LIE_LAG = 3.0  # the rump goes down this much ahead of the nose
LIE_SQUASH = 0.0  # how much lower the back is lying than standing, of its height
LIE_LOWER = 7  # px the lying back's peak is under the standing back's
LIE_PEAK = 0.6  # where along the body (shoulder 0, rump 1) the lying back peaks
LIE_SHOULDER = -3  # px the shoulder stands above the head's crown
LIE_ROUND = 1.4  # the dome's fullness (1 an ellipse; under 1 fuller)
LIE_RUMP = 3.0  # the rump's steepness (2 an ellipse)
LIE_RUMP_CUT = 8  # px the lying rump ends short of the standing hind leg's back
LIE_CHIN = 1.0  # the head goes on down until the chin is on the ground (share of the gap)
LIE_NECK = 18  # template columns behind the head the extra drop of the head fades over
LIE_PAW = (12, 8)  # the forepaw showing under the chest: px long, rows tall
LIE_HIND = (20, 6)  # the hind foot along the ground under the rump
SOAK_EYE = (28, -3)  # the eye and nostril (as capybara_art.rs's STAND_EYE/STAND_NOSTRIL)
SOAK_NOSTRIL = (0, -3)
SOAK_ABOVE = 11  # template px of fur under the lower of the eye and nostril above the water
SOAK_BACK = 5  # template px of the back above the water (the body is tipped nose up to it)
SOAK_HEAD_TILT = 0.1  # and its head
SOAK_HEAD_MIN = 4  # the darkest tone band left on the soaking head
SOAK_CROWN_CUT = True  # cut the head's top off flat at its crown (ear and all)
SOAK_MUZZLE_R = 4  # px: the muzzle's rounded top front corner
SOAK_CROWN_PCT = 12  # the flat crown: this percentile of the head's column tops
SOAK_EAR = (4, 3)  # the ear: a nub on the crown, px wide and tall
SOAK_EAR_BACK = 3  # px in from the back of the head
SOAK_SMOOTH = 21  # template px the back's top is averaged over
SOAK_SLOPE = 6  # template px behind the head over which the neck runs down to the back
SOAK_BACK_LEN = 45  # template px behind the head that the back shows for
SOAK_EAR_DARK = 0  # px of the ear's dark patch
SOAK_NOSE = (0, 0)  # the nose block's px width and the px it stands above the crown
SOAK_EAR_TONE = -1  # the ear's tone band (-1: the crown's)
SOAK_SPECK = 60  # template px: smaller pieces above the water are left under it
SOAK_NECK = 20  # template columns behind the head the raised head bends the back up over


# The soaking outline above the water, traced off the reference photo (a capybara head
# in water, Wikimedia), mirrored to face left: (distance behind the nose, height above
# the water), both in head lengths (nose to the back of the ear).
SOAK_PROFILE = True
SOAK_TOP = [(0.1, 0.225), (0.25, 0.215), (0.45, 0.245), (0.8, 0.275), (0.9, 0.255), (0.98, 0.19),
            (1.08, 0.09), (1.18, 0.06), (1.35, 0.075), (1.6, 0.085), (1.9, 0.075), (2.1, 0.045),
            (2.25, 0.0)]
SOAK_SCALE = 1.25  # the head drawn this much bigger than the standing one: the
# features it is known by need cells to show in
SOAK_SNOUT = (0.12, 0.13, 0.12, 0.155)  # the nose: a round bulge (centre, radii) over the
# set-back chin, in front of the skull, which starts SOAK_TOP[0][0] behind the nose tip
SOAK_SNOUT_P = 3.5
SOAK_MOUTH = (0.06, 0.045)  # the mouth: a notch under the nose at the water (head lengths)
SOAK_EAR_AT = (0.86, 0.0, 0.065, 0.05)  # the ear: a small round lobe on the crown (centre,
# height of its centre over the crown, radii)
SOAK_EYE_AT = (0.66, 0.155)  # the eye and the nostril (head lengths)
SOAK_NOSE_AT = (0.04, 0.22)
SOAK_VA = 1.4  # template rows per template column of the same length on screen
SOAK_RIDGE_FROM = 0.95  # head lengths behind the nose the darker ridge starts
SOAK_RIDGE = 4  # template rows of darker ridge along the top


def soak_profile(keep, wl, n0, L, hd):
    """Redraw `keep` above the water line `wl` (nose at column `n0`, head length `L`): the
    head (a round nose over a set-back chin, a skull rising to the ear), the ear, and the
    nape and back that break the surface behind it."""
    keep = keep.copy()
    keep[: wl + 1] = -1
    ds, hs = zip(*SOAK_TOP)
    rr, cc = np.mgrid[0: wl + 1, 0:CW]
    d = (cc + 0.5 - n0) / L
    h = (wl + 1 - (rr + 0.5)) / (L * SOAK_VA)
    top = np.interp(d, ds, hs, left=-1, right=-1)
    body = (d >= ds[0]) & (h <= top) & (top > 0)
    nu, nv, nru, nrv = SOAK_SNOUT
    # a squarish block (a superellipse) with rounded corners
    nose = np.abs((d - nu) / nru) ** SOAK_SNOUT_P + np.abs((h - nv) / nrv) ** SOAK_SNOUT_P <= 1
    ec, eup, er, erv = SOAK_EAR_AT
    ev = float(np.interp(ec, ds, hs)) + eup
    ear = ((d - ec) / er) ** 2 + ((h - ev) / erv) ** 2 <= 1
    fur = (body | nose | ear) & ~((d < SOAK_MOUTH[0]) & (h < SOAK_MOUTH[1]))
    keep[: wl + 1] = np.where(fur, 4, -1)
    # the darker ridge along the nape and back, and the ear
    for c in range(CW):
        col = np.nonzero(fur[:, c])[0]
        if len(col) and (c + 0.5 - n0) / L > SOAK_RIDGE_FROM:
            keep[col[0]: col[0] + SOAK_RIDGE, c] = 2
    keep[: wl + 1][ear & ~body] = 2
    for name, (dd, hh) in (("eye", SOAK_EYE_AT), ("nostril", SOAK_NOSE_AT)):
        pu, pv = n0 + dd * L + CU0, wl + 1 - hh * L * SOAK_VA + CV0
        qu, qv = head_inv(hd, pu, pv)
        print(f"soak {name} head cell ({round(qu - 0.5)}, {round(qv - 1.0)})", file=sys.stderr)
    return keep


def tpl_rows(out):
    vs, us = np.nonzero(out >= 0)
    v_0, v_1, u_0, u_1 = vs.min(), vs.max(), us.min(), us.max()
    rows = ["".join(str(out[v, u]) if out[v, u] >= 0 else "." for u in range(u_0, u_1 + 1))
            for v in range(v_0, v_1 + 1)]
    return rows, int(u_0 + CU0), int(v_0 + CV0)


def lowered(gn, n_head, new_hd, f):
    """The standing canvas `f` of the way down to lying (rump first): (canvas, head mask,
    head tuple)."""
    g_rows = GROUND - CV0
    body = (gn >= 0) & ~n_head
    cols = np.nonzero(body.any(0))[0]
    umin, umax = np.nonzero((gn >= 0).any(0))[0][[0, -1]]
    hu = np.nonzero(n_head.any(0))[0]
    chest = hu.max() + 1
    # the drop: from the belly (the barrel's lowest row over its middle) to the ground
    mid = cols[(cols > chest + 0.3 * (umax - chest)) & (cols < chest + 0.7 * (umax - chest))]
    legs = (gn == 0)
    barrel = body & ~legs
    bot = np.array([np.nonzero(barrel[:, c])[0].max() for c in mid if barrel[:, c].any()])
    D = g_rows - int(np.median(bot))
    jaw = np.nonzero(n_head.any(1))[0].max()
    extra = max(0.0, (g_rows - (jaw + D)) * LIE_CHIN)

    def fw(u):
        s_ = (umax - u) / (umax - umin)
        return float(np.clip(f * (1 + LIE_LAG) - LIE_LAG * s_, 0.0, 1.0))

    out = np.full(gn.shape, -1, int)
    hm = np.zeros(gn.shape, bool)
    fh = fw(chest)
    for c in range(gn.shape[1]):
        col = np.nonzero(gn[:, c] >= 0)[0]
        if not len(col):
            continue
        k = np.clip(1 - (c - chest) / LIE_NECK, 0, 1) if c >= chest else 0.0
        for v in col:
            if n_head[v, c]:
                sh = D * fh + extra * fh
            else:
                sh = D * fw(c) + extra * fh * k
            nv = v + int(round(sh))
            if not n_head[v, c]:
                # lying on its belly the barrel spreads and its back comes down: the body
                # is squashed toward the ground (the head is not)
                nv = g_rows - int(round((g_rows - nv) * (1 - LIE_SQUASH * fw(c))))
            if nv <= g_rows:
                out[nv, c] = gn[v, c]
                hm[nv, c] = n_head[v, c]
    # the back lying down: one low even dome from the shoulder to a round rump, peaking
    # behind the middle, LIE_LOWER px under the standing back's height (each column's fur
    # is stretched between its new top and the ground, so its shading goes with it)
    bc = [c for c in range(chest, gn.shape[1]) if ((out[:, c] >= 0) & ~hm[:, c]).any()]
    if f > 0 and bc:
        t0 = {c: np.nonzero((out[:, c] >= 0) & ~hm[:, c])[0].min() for c in bc}
        c_end = bc[-1] + 1 - LIE_RUMP_CUT
        # the dome is fixed by the lying pose (f = 1), whatever f: each column goes to it
        # as it goes down
        stand_top = min(np.nonzero(body[:, c])[0].min() for c in bc if body[:, c].any())
        hpk = g_rows - (stand_top + D) - LIE_LOWER
        pk = chest + LIE_PEAK * (c_end - chest)
        hd_top = np.nonzero(n_head.any(1))[0].min() + int(round(D + extra))
        h_sh = min(hpk - 1, g_rows - hd_top + LIE_SHOULDER)
        # the front half-width puts the shoulder at h_sh
        wf = (pk - chest) / math.sqrt(max(1e-6, 1 - (h_sh / hpk) ** 2))
        new = out.copy()
        for c in bc:
            if c < pk:
                x = (pk - c) / wf
                h1 = hpk * math.sqrt(max(0.0, 1 - x * x)) ** LIE_ROUND
            else:
                # the rump: full over the hips, then a steep round drop to the ground
                x = (c - pk) / (c_end - pk)
                h1 = hpk * math.sqrt(max(0.0, 1 - x ** LIE_RUMP))
            t1 = g_rows - h1 if h1 > 0 else g_rows + 1
            t = int(round(t0[c] + (t1 - t0[c]) * fw(c)))
            src = out[:, c].copy()
            body_c = (src >= 0) & ~hm[:, c]
            new[body_c, c] = -1
            if t > g_rows:
                continue
            for r in range(t, g_rows + 1):
                if hm[r, c]:
                    continue
                sr = t0[c] + (r - t) * (g_rows - t0[c]) / max(1, g_rows - t)
                sr = int(min(g_rows, round(sr)))
                if src[sr] >= 0 and not hm[sr, c]:
                    new[r, c] = src[sr]
        out = new
    a, sx, sy, au, av = new_hd
    hd = (a, sx, sy, au, round(av + int(round((D + extra) * fh)), 3))
    if f >= 1.0:
        # the folded legs: a forepaw under the chest, a hind foot under the rump
        bodyc = np.nonzero((out >= 0).any(0))[0]
        pw, ph = LIE_PAW
        out[g_rows - ph + 1:g_rows + 1, chest + 2:chest + 2 + pw] = 0
        hw, hh = LIE_HIND
        r_end = bodyc.max()
        out[g_rows - hh + 1:g_rows + 1, r_end - 10 - hw:r_end - 10] = 0
    return out, hm, hd


def lie_soak(text, new_rows, nu0, nv0, new_hd, head_mask_new):
    gn = canvas(new_rows, nu0, nv0)
    n_head = head_mask_new & (gn >= 0)
    lie, lie_head, lie_hd = lowered(gn, n_head, new_hd, 1.0)
    rows, u0, v0 = tpl_rows(lie)
    text = splice(text, (2, 2, 0, -1, 0, False, False, False), tuple(round(x, 3) for x in lie_hd), rows, u0, v0)
    for q in (1, 2, 3):
        out, _, hd = lowered(gn, n_head, new_hd, LIE_F[q])
        rows, u0, v0 = tpl_rows(out)
        hd = tuple(round(x, 3) for x in hd)
        text = splice(text, (1, 2, q, -1, 0, False, False, False), hd, rows, u0, v0)
        out, _, hd = lowered(gn, n_head, new_hd, LIE_F[4 - q])
        rows, u0, v0 = tpl_rows(out)
        text = splice(text, (2, 1, q, -1, 0, False, False, False), tuple(round(x, 3) for x in hd), rows, u0, v0)
    # sitting down from lying and back: the seated outline blended into the lying one
    art = open(os.path.join(ROOT, "src", "capybara_art.rs")).read()
    blk = art[art.index("const SEATED: [&str; 93] = ["):]
    trows = re.findall(r'"([.0-9]+)"', blk[: blk.index("];")])
    gs = canvas(trows, 0, 0)
    vv, uu = np.mgrid[0:CH, 0:CW]
    U, V = uu + CU0 + 0.5, vv + CV0 + 0.5
    s_hd = (0.0, 1.0, 1.0, float(HEAD_PIVOT[0]), float(HEAD_PIVOT[1]))
    qu, qv = head_inv(s_hd, U, V)
    s_head = (gs >= 0) & (qu >= -2) & (qu <= 43) & (qv >= -2) & (qv <= 29)
    s_body, l_body = (gs >= 0) & ~s_head, (lie >= 0) & ~lie_head
    sd_s, sd_l = sdf(s_body), sdf(l_body)
    ts = np.where(gs >= 0, gs, -1)
    i_s = nd.distance_transform_edt(ts < 0, return_distances=False, return_indices=True)
    tl = np.where(lie >= 0, lie, -1)
    i_l = nd.distance_transform_edt(tl < 0, return_distances=False, return_indices=True)
    tone_s, tone_l = ts[i_s[0], i_s[1]], tl[i_l[0], i_l[1]]
    for q in (1, 2, 3):
        for key, t in (((0, 2, q), SIT_F[q]), ((2, 0, q), 1 - SIT_F[q])):
            nb = ((1 - t) * sd_s + t * sd_l) < 0
            out = np.where(nb, np.round(t * tone_l + (1 - t) * tone_s).astype(int), -1)
            h2 = tuple(x + t * (n - o) for x, n, o in zip(s_hd, lie_hd, s_hd))
            qu, qv = head_inv(h2, U, V)
            su, sv = head_fwd(new_hd, qu, qv)
            si, sj = np.floor(sv).astype(int) - CV0, np.floor(su).astype(int) - CU0
            ok = (si >= 0) & (si < CH) & (sj >= 0) & (sj < CW)
            si, sj = np.clip(si, 0, CH - 1), np.clip(sj, 0, CW - 1)
            hm = ok & n_head[si, sj]
            out = np.where(hm, gn[si, sj], out)
            near = nd.binary_dilation(hm, iterations=6)
            fill = nd.binary_closing(out >= 0, structure=np.ones((5, 5)), iterations=2) & near & (out < 0)
            out = np.where(fill, tone_l, out)
            rows, u0, v0 = tpl_rows(out)
            text = splice(text, key + (-1, 0, False, False, False), tuple(round(x, 3) for x in h2), rows, u0, v0)
    # soaking: the standing body tipped nose up (it floats with its head up and its rump
    # low) and sunk until the water is just under the eye; the back behind the head runs
    # down into the water
    hv, hu_ = np.nonzero(n_head)
    P = (hu_.max() + 1.0, float(hv.max()))  # canvas px: the chest at the jaw's row
    vv, uu = np.mgrid[0:CH, 0:CW]

    def turned(src, t):
        ct, st = math.cos(t), math.sin(t)
        du, dv = uu + 0.5 - P[0], vv + 0.5 - P[1]
        # inverse of u' = P + R(t)(u - P), R(t) = [[c, -s], [s, c]]
        su = P[0] + ct * du + st * dv
        sv = P[1] - st * du + ct * dv
        si, sj = np.floor(sv).astype(int), np.floor(su).astype(int)
        ok = (si >= 0) & (si < CH) & (sj >= 0) & (sj < CW)
        return np.where(ok, src[np.clip(si, 0, CH - 1), np.clip(sj, 0, CW - 1)], -1)

    # the body tips further than the head, which stays nearer level
    th = turned(np.where(n_head, gn, -1), SOAK_HEAD_TILT)
    # the dark mouth, jaw and cheek shading is under the water: what shows is even coat,
    # not dark bars standing in the water like legs
    th = np.where(th >= 0, np.maximum(th, SOAK_HEAD_MIN), th)
    # the ear: a low round nub on the crown, not a post standing up out of the water
    tops = np.array([np.nonzero(th[:, c] >= 0)[0].min() for c in range(CW) if (th[:, c] >= 0).any()])
    if SOAK_CROWN_CUT:
        crown = int(np.percentile(tops, SOAK_CROWN_PCT))
        th[: max(0, crown)] = -1
    hc = [c for c in range(CW) if (th[:, c] >= 0).any()]
    ew, eh = SOAK_EAR
    # the ear: a small round nub standing on the back corner of the flat crown
    ctop = {c: np.nonzero(th[:, c] >= 0)[0].min() for c in hc}
    crown_row = min(ctop.values())
    back = max(c for c in hc if ctop[c] <= crown_row + 2) - SOAK_EAR_BACK
    nape0 = back + SOAK_EAR_BACK + 1  # the first column behind the crown
    # the crown flat from the brow to the ear, no notches
    for c in hc:
        if ctop[c] <= crown_row + 3 and c <= back + SOAK_EAR_BACK:
            th[crown_row:ctop[c], c] = th[ctop[c], c]
    for k, c in enumerate(range(back - ew + 1, back + 1) if ew else []):
        x = (k + 0.5) / ew * 2 - 1
        e = eh if abs(x) < 0.5 else eh - 1
        tone = th[ctop[c], c] if SOAK_EAR_TONE < 0 else SOAK_EAR_TONE
        th[crown_row - e:ctop[c], c] = tone
    # the nose: a tall blunt block at the front standing a step above the crown
    for c in hc[:SOAK_NOSE[0]]:
        top = np.nonzero(th[:, c] >= 0)[0].min()
        th[top - SOAK_NOSE[1]:top, c] = th[top, c]
    # the muzzle's top front corner rounded off
    r = SOAK_MUZZLE_R
    for k, c in enumerate(hc[:r]):
        d = r - k - 0.5
        th[crown_row:crown_row + int(round(r - math.sqrt(max(0.0, r * r - d * d)))), c] = -1
    t = SOAK_HEAD_TILT
    ct, st = math.cos(t), math.sin(t)
    ha, hsx, hsy, hau, hav = new_hd
    pu, pv = hau - CU0 - P[0], hav - CV0 - P[1]
    t_hd = (ha - t, hsx, hsy, P[0] + ct * pu - st * pv + CU0, P[1] + st * pu + ct * pv + CV0)
    ev = max(head_fwd(t_hd, SOAK_EYE[0] + 0.5, SOAK_EYE[1] + 1.0)[1],
             head_fwd(t_hd, SOAK_NOSTRIL[0] + 0.5, SOAK_NOSTRIL[1] + 1.0)[1])
    # the water line (template row): SOAK_ABOVE px of the head under the flat crown show
    cut = crown_row + CV0 + SOAK_ABOVE
    if os.environ.get("SOAK_DEBUG"):
        print("eye", head_fwd(t_hd, SOAK_EYE[0] + 0.5, SOAK_EYE[1] + 1.0),
              "nostril", head_fwd(t_hd, SOAK_NOSTRIL[0] + 0.5, SOAK_NOSTRIL[1] + 1.0),
              "crown_row", crown_row + CV0, "ear cols", back - ew + 1 + CU0, back + CU0,
              "front", hc[0] + CU0, "cut", cut)
        for u in range(-2, 34, 4):
            for v in range(-4, 12, 4):
                print((u, v), [round(x, 1) for x in head_fwd(t_hd, u, v)], end="  ")
            print()
    # the body tipped until the top of its back is SOAK_BACK above the water
    best = None
    for tt in np.linspace(0.0, 0.6, 61):
        tb = turned(np.where(n_head, -1, gn), tt)
        rows_b = np.nonzero((tb[:, int(P[0]) + SOAK_NECK:] >= 0).any(1))[0]
        above = cut - (rows_b.min() + CV0)
        if best is None or abs(above - SOAK_BACK) < best[0]:
            best = (abs(above - SOAK_BACK), tb)
    tb = best[1].copy()
    # the back's top smoothed along its length, so the strip breaking the water is one
    # even curve and not cell-sized teeth
    cols = [c for c in range(CW) if (tb[:, c] >= 0).any()]
    tops = np.array([np.nonzero(tb[:, c] >= 0)[0].min() for c in cols], float)
    sm = nd.uniform_filter1d(tops, SOAK_SMOOTH, mode="nearest")
    for c, t0, t1 in zip(cols, tops, sm):
        t0, t1 = int(t0), int(round(t1))
        if t1 < t0:
            tb[t1:t0, c] = tb[t0, c]
        else:
            tb[t0:t1, c] = -1
    tilted = np.where(th >= 0, th, tb)
    dvv = GROUND - cut
    keep = tilted.copy()
    # what breaks the surface: the head and the back, not slivers cut off the neck
    lab, n = nd.label(keep[: cut - CV0 + 1] >= 0)
    for i in range(1, n + 1):
        if (lab == i).sum() < SOAK_SPECK:
            keep[: cut - CV0 + 1][lab == i] = -1
    # no water between the head and the back: from the back of the head the line of the
    # neck runs straight down to where the back breaks the surface, as in the photo
    wl = cut - CV0  # canvas row of the water line
    above = keep[: wl + 1] >= 0
    hr = nape0 - 1
    h_top = crown_row
    # behind the head: the nape dips smoothly to one low round hump of back, which goes
    # under again SOAK_BACK_LEN behind the head
    for c in range(hr + 1, CW):
        x = (c - hr) / SOAK_BACK_LEN
        hump = SOAK_BACK * math.sqrt(max(0.0, 1 - ((x - 0.45) / 0.55) ** 2)) if x < 1 else -1
        if c - hr < SOAK_SLOPE:
            k = 0.5 - 0.5 * math.cos(math.pi * (c - hr) / SOAK_SLOPE)
            hump = (wl - h_top) * (1 - k) + max(hump, 0) * k
        top = int(round(wl + 1 - hump))
        tone = next((keep[r, c] for r in range(wl + 1, CH) if keep[r, c] >= 0), 2)
        keep[:top, c] = -1
        if top <= wl:
            keep[top: wl + 3, c] = np.where(keep[top: wl + 3, c] >= 0, keep[top: wl + 3, c], tone)
            keep[top: wl + 1, c] = np.where(keep[top: wl + 1, c] >= 0, keep[top: wl + 1, c], tone)
    # no water showing through inside the outline: each column is fur from its top down
    for c in range(CW):
        col = keep[: wl + 3, c]
        if (col >= 0).any():
            top = np.nonzero(col >= 0)[0].min()
            idx = nd.distance_transform_edt(col[top:] < 0, return_distances=False, return_indices=True)[0]
            col[top:] = col[top:][idx]
    if SOAK_PROFILE:
        keep = soak_profile(keep, wl, hc[0], (back + SOAK_EAR_BACK + 1 - hc[0]) * SOAK_SCALE, t_hd)
    out = np.full(gn.shape, -1, int)
    src = np.nonzero(keep >= 0)
    ok = (src[0] + dvv >= 0) & (src[0] + dvv < CH)
    out[src[0][ok] + dvv, src[1][ok]] = keep[src[0][ok], src[1][ok]]
    rows, u0, v0 = tpl_rows(out)
    a, sx, sy, au, av = t_hd
    text = splice(text, (3, 3, 0, -1, 0, False, False, False),
                  tuple(round(x, 3) for x in (a, sx, sy, au, av + dvv)), rows, u0, v0)
    return text


def main():
    a = load()
    m = segment(a)
    lum = 0.3 * a[..., 0] + 0.59 * a[..., 1] + 0.11 * a[..., 2]
    # the filled-in chest has grass and a striding leg behind it: give it the coat's light
    chest = poly_mask(CHEST, m.shape)
    lum = np.where(chest, np.median(lum[m & ~chest & (np.mgrid[0:m.shape[0], 0:m.shape[1]][0] < BELLY)]), lum)
    text = open(FRAMES).read()
    # the drawn-up feet are let down to the ground row again, the head anchor with them
    (rows, u0, v0), _ = build(a, m, lum)
    sh = GROUND - (v0 + len(rows) - 1)
    text = splice(text, (1, 1, 0, -1, 0, False, False, False), fit_head(sh), rows, u0, v0 + sh)
    r = build.last
    chest_u = r.head[2] + r.u0
    vv, uu = np.mgrid[0:CH, 0:CW]
    head_mask = (uu + CU0 < chest_u) & (vv + CV0 <= r.head[4] + r.v0 + sh + 2)
    text = derive(text, rows, u0, v0 + sh, fit_head(sh), head_mask)
    text = lie_soak(text, rows, u0, v0 + sh, fit_head(sh), head_mask)
    for f in range(8):
        (rows, u0, v0), bob = build(a, m, lum, frame=f)
        sh = GROUND - (v0 + len(rows) - 1)
        text = splice(text, (1, 1, 0, f, 0, False, False, False), fit_head(sh - bob * PS), rows, u0, v0 + sh)
    open(FRAMES, "w").write(text)
    if "--preview" in sys.argv:
        d = sys.argv[sys.argv.index("--preview") + 1]
        Image.fromarray((m * 255).astype("uint8")).save(os.path.join(d, "roto_mask.png"))
        for line in rows:
            print(line)


if __name__ == "__main__":
    main()
