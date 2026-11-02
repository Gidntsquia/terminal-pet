#!/usr/bin/env python3
"""Judge sheet: capy_sheet.py POSE SPRITE.png OUT.png (run with plans/r8/venv/bin/python -I).

Row 1 the reference photo cropped to the animal (plans/r8/ref), row 2 the sprite (an
ansi2png render, cropped to its brown pixels) scaled to the same height, row 3 both
Gaussian-blurred at sigma = height/15. Photo boxes are fractions of the 1200x800 thumbnail.
"""
import os
import sys

from PIL import Image, ImageDraw, ImageFilter

Image.MAX_IMAGE_PIXELS = None
REF = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "plans", "r8", "ref")
PHOTOS = {
    "standing": ("028.jpg", (230, 345, 790, 645)),
    "lying": ("kilby.jpg", (290, 150, 1090, 590)),
    "soaking": ("055.jpg", (110, 330, 870, 560)),
}
pose, out = sys.argv[1:3]
name, (a, b, c, d) = PHOTOS[pose]
ph = Image.open(os.path.join(REF, name)).convert("RGB")
k = ph.width / 1200
p = ph.crop((round(a * k), round(b * k), round(c * k), round(d * k)))
frames = sys.argv[3:]  # consecutive captures, 0.5 s apart; the first whole one is used


def body(path):
    """The sprite's brown pixels (dark-brown legs included): (image, bbox, centre x), bbox None when there are none."""
    im = Image.open(path).convert("RGB")
    px = im.load()
    cols, rows = {}, {}
    for y in range(0, im.height - 60):
        for x in range(im.width):
            r, g, bl = px[x, y]
            if 60 < r < 235 and r - g > 15 and g - bl > 10 and r - bl > 40 and g < 190:
                cols[x] = cols.get(x, 0) + 1
                rows[y] = rows.get(y, 0) + 1
    xs = [x for x, n in cols.items() if n >= 20]
    ys = [y for y, n in rows.items() if n >= 20]
    if not xs:
        return im, None, 0
    return im, (min(xs), min(ys), max(xs) + 1, max(ys) + 1), sum(xs) / len(xs)


info = [body(f) for f in frames]
pick = 0
for i, (im, bb, cx) in enumerate(info):  # whole in the pane: not cut at an edge
    if bb and bb[0] > 0 and bb[2] < im.width:
        pick = i
        break
else:
    print("no whole frame; using the first", file=sys.stderr)
s, bb, cx = info[pick]
flip = False
if pose == "standing" and pick + 1 < len(info):
    flip = info[pick + 1][2] < cx  # walking left: the photo faces right
if pose == "soaking":  # keep the water around the head in the picture
    flip = True  # the soaking sprite faces left, the photo right
    bb = (max(0, bb[0] - 10), max(0, bb[1] - 14), min(s.width, bb[2] + 10), min(s.height - 60, bb[3] + 40))
else:  # a dark margin, so a sprite's edge is not taken for the picture's
    bb = (max(0, bb[0] - 12), max(0, bb[1] - 12), min(s.width, bb[2] + 12), min(s.height - 60, bb[3] + 12))
s = s.crop(bb)
if flip:
    s = s.transpose(Image.FLIP_LEFT_RIGHT)
H = 300
p = p.resize((round(p.width * H / p.height), H), Image.LANCZOS)
s = s.resize((round(s.width * H / s.height), H), Image.NEAREST)
sig = H / 15
W = max(p.width, s.width) + 20
sheet = Image.new("RGB", (W, 3 * H + 40), (30, 30, 30))
sheet.paste(p, (10, 0))
sheet.paste(s, (10, H + 10))
sheet.paste(p.filter(ImageFilter.GaussianBlur(sig)), (10, 2 * H + 20))
# row 3 is both blurred, side by side only when they fit; else photo and sprite are stacked in W
if W >= p.width + s.width + 30:
    sheet.paste(s.filter(ImageFilter.GaussianBlur(sig)), (20 + p.width, 2 * H + 20))
else:
    big = Image.new("RGB", (W, 4 * H + 50), (30, 30, 30))
    big.paste(sheet.crop((0, 0, W, 3 * H + 40)), (0, 0))
    big.paste(s.filter(ImageFilter.GaussianBlur(sig)), (10, 3 * H + 40))
    sheet = big
sheet.save(out)
