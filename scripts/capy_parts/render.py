"""Previews of a pose as the terminal cells the pet draws."""
import math
import os

from PIL import Image
from PIL import ImageDraw
import numpy as np

from base import RH, RU0, RV0, RW, TH, TH_OUT
from head import EYE, NOSTRIL
from drawing import render, roll_feature
from poses import changes, poses, tweens
from colours import BG, LIE_DRY, grey_of, lerp, lying_of, ramp, tones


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


def write_previews(out, only):
    os.makedirs(out, exist_ok=True)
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
