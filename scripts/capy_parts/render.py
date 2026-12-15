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


def preview(px, hp, cols=96, rows=22, hh=16, x0=10.0, gy=18, gm=None, dry=0.0):
    scale = 2 * hh / TH_OUT
    rpp = scale / 2
    tone = tones(dry=dry)

    def uv(x, y):
        vert = TH - (gy + 1 - y) / rpp
        horiz = (x - x0) / scale
        return math.floor(horiz), math.floor(vert)

    def get(horiz, vert):
        if RU0 <= horiz < RU0 + RW and RV0 <= vert < RV0 + RH:
            return px[vert - RV0, horiz - RU0]
        return -1

    cells = {}
    for y in range(rows):
        for x in range(cols):
            bits = 0
            for sub_y in range(3):
                for i in range(2):
                    horiz, vert = uv(x + (i + 0.5) / 2, y + (sub_y + 0.5) / 3)
                    if get(horiz, vert) >= 0:
                        bits |= 1 << (sub_y * 2 + i)
            if not bits:
                continue
            tot, count, ng = 0, 0, 0
            for sub_y in range(6):
                for i in range(4):
                    horiz, vert = uv(x + (i + 0.5) / 4, y + (sub_y + 0.5) / 6)
                    band = get(horiz, vert)
                    if band >= 0:
                        tot += band
                        count += 1
                        ng += gm is not None and bool(gm[vert - RV0, horiz - RU0])
            average = tot / count if count else 4.5
            col = ramp(average, tone)
            if ng:
                col = lerp(col, grey_of(col), ng / count)
            cells[(x, y)] = [bits, col]

    def head_xy(hu, hv):
        fu, fv = roll_feature(hp, hu + 0.5, hv + 0.5)
        return math.floor(x0 + fu * scale), math.floor(gy + 1 - (TH - fv) * rpp)

    ex, ey = head_xy(*EYE)
    if (ex, ey) in cells:
        cells[(ex, ey)][0] &= ~(1 | 2 | 4 | 8) if False else ~(2 | 8)
    nx, ny = head_xy(*NOSTRIL)
    if (nx, ny) in cells:
        cells[(nx, ny)][0] &= ~(1 | 2)
    return cells


def cells_png(cells, path, cols=96, rows=22, px=6, py=8):
    img = Image.new("RGB", (cols * 2 * px, rows * 3 * py), BG)
    draw = ImageDraw.Draw(img)
    for (x, y), (bits, col) in cells.items():
        for sub_y in range(3):
            for i in range(2):
                if bits >> (sub_y * 2 + i) & 1:
                    left, top = (x * 2 + i) * px, (y * 3 + sub_y) * py
                    draw.rectangle([left, top, left + px - 1, top + py - 1], fill=col)
    img.save(path)
    return img


def sheet(imgs, path, cols=3):
    width = max(i.width for i in imgs)
    height = max(i.height for i in imgs)
    rows = (len(imgs) + cols - 1) // cols
    out = Image.new("RGB", (cols * (width + 8), rows * (height + 8)), (0x28, 0x2a, 0x33))
    for slot, im in enumerate(imgs):
        out.paste(im, ((slot % cols) * (width + 8), (slot // cols) * (height + 8)))
    out.save(path)


def bands_png(px, path, zoom=4):
    pal = [(int(30 + 22 * band), int(20 + 15 * band), int(12 + 10 * band)) for band in range(10)]
    height, width = px.shape
    img = Image.new("RGB", (width * zoom, height * zoom), BG)
    rgb = np.array(img)
    for band in range(10):
        mask = np.kron(px == band, np.ones((zoom, zoom), bool))
        rgb[mask] = pal[band]
    Image.fromarray(rgb).save(path)


def write_previews(out, only):
    os.makedirs(out, exist_ok=True)
    imgs = []
    for pose in poses() + changes() + tweens():
        if only and pose.name not in only:
            continue
        px, hp, gm = render(pose, grey=True)
        cells = preview(px, hp, rows=32, x0=30.0, gm=gm, dry=LIE_DRY * lying_of(pose.name))
        ys = [y for _, y in cells]
        xs = [x for x, _ in cells]
        im = cells_png(cells, os.path.join(out, pose.name + ".png"), rows=32)
        ImageDraw.Draw(im).text((4 + max(0, (min(xs) - 2) * 12), 2 + max(0, (min(ys) - 2) * 24)),
                                pose.name, fill=(200, 200, 200))
        x_lo, x_hi = (min(xs) - 2) * 12, (max(xs) + 3) * 12
        y_lo, y_hi = (min(ys) - 2) * 24, (max(ys) + 2) * 24
        imgs.append(im.crop((max(0, x_lo), max(0, y_lo), x_hi, y_hi)))
        bands_png(px, os.path.join(out, pose.name + "_bands.png"))
    sheet(imgs, os.path.join(out, "sheet.png"))
