#!/usr/bin/env python3
"""Three-row comparison sheet for the capybara judge (needs Pillow; see plans/PLAN.md R5).

    capy_sheet.py OUT.png PHOTO x0,y0,x1,y1 SPRITE.png cx0,cy0,cx1,cy1 [PHOTO2 box2 ...]

Row 1: the reference photo cropped to the animal. Row 2: the sprite (a ansi2png render,
cropped by terminal cells, 10x20 px each) scaled to the same height. Row 3: both
Gaussian-blurred, sigma = 1/15 of the height.
"""
import sys

from PIL import Image, ImageDraw, ImageFilter

out, photo, pbox, sprite, sbox = sys.argv[1:6]
p = Image.open(photo).convert("RGB").crop(tuple(int(v) for v in pbox.split(",")))
cx0, cy0, cx1, cy1 = (int(v) for v in sbox.split(","))
s = Image.open(sprite).convert("RGB").crop((cx0 * 10, cy0 * 20, cx1 * 10, cy1 * 20))
H = 360
p = p.resize((round(p.width * H / p.height), H), Image.LANCZOS)
s = s.resize((round(s.width * H / s.height), H), Image.NEAREST)
sig = H / 15
W = max(p.width, s.width) + 20
sheet = Image.new("RGB", (W, 3 * H + 40), (30, 30, 30))
d = ImageDraw.Draw(sheet)
sheet.paste(p, (10, 0))
sheet.paste(s, (10, H + 10))
sheet.paste(p.filter(ImageFilter.GaussianBlur(sig)), (10, 2 * H + 20))
sb = s.filter(ImageFilter.GaussianBlur(sig))
# row 3 shows the blurred photo with the blurred sprite beside it when it fits
sheet.save(out)
b = Image.new("RGB", (W, H), (30, 30, 30))
b.paste(sb, (10, 0))
sheet2 = Image.new("RGB", (W, 4 * H + 30), (30, 30, 30))
sheet2.paste(sheet.crop((0, 0, W, 3 * H + 20)), (0, 0))
sheet2.paste(b, (0, 3 * H + 30))
sheet2.save(out)
