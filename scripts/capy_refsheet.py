#!/usr/bin/env python3
"""The round-11 reference sheet: photos beside the pet's frames, every picture one height.

  plans/r8/venv/bin/python -I scripts/capy_refsheet.py ANS_DIR OUT.png

ANS_DIR holds the frame dumps `scripts/capy_panel.sh` writes (round-<N>/ans). Rows:
  1. photo 028 (side view, Giles Laurent) | the standing frame (getup, last frame)
  2. Muybridge Plate 746, frames 1-9
  3. the pet's walk, frames 1-8
  4. the lying photos (sleeping, resting, kilby) | lying frames (lie-down end, roll 1, nap)
"""
import os
import sys

from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import capy_frames as cf  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REF = os.path.join(ROOT, "plans", "r8", "ref")
H = 220  # every picture's height
GAP, LAB = 12, 34
PANEL = (0x28, 0x2C, 0x34)


def term(path):
    img = cf.render(open(path, encoding="utf-8").read())
    box = cf.bbox(img) or (0, 0, img.width, img.height)
    return img.crop(cf.pad(box, img, cf.CW))


def photo(name):
    return Image.open(os.path.join(REF, name)).convert("RGB")


def crop(img, f):
    """The part of a photo the animal fills (fractions of width and height)."""
    w, h = img.size
    return img.crop((round(f[0] * w), round(f[1] * h), round(f[2] * w), round(f[3] * h)))


def fit(img):
    return img.resize((max(1, round(img.width * H / img.height)), H), Image.LANCZOS)


def row(items):
    """[(label, image)] side by side at height H, labels under them."""
    tiles = [(lab, fit(im)) for lab, im in items]
    w = sum(t.width for _, t in tiles) + GAP * (len(tiles) + 1)
    out = Image.new("RGB", (w, H + LAB + GAP), PANEL)
    d = ImageDraw.Draw(out)
    f = ImageFont.truetype(cf.BOLD, 18)
    x = GAP
    for lab, t in tiles:
        out.paste(t, (x, GAP))
        d.text((x, GAP + H + 6), lab, fill=(255, 230, 120), font=f)
        x += t.width + GAP
    return out


def main(ans, out):
    a = lambda n: term(os.path.join(ans, n + ".ans"))  # noqa: E731
    rows = [
        ("Photo 028 (Laurent, CC BY-SA) beside the pet standing", row([
            ("photo 028", crop(photo("028.jpg"), (0.2, 0.42, 0.72, 0.98))),
            ("pet: standing", a("getup-4")),
        ])),
        ("Muybridge Plate 746 (public domain), frames 1-9", row([
            (f"plate {k}", photo(f"plate746-{k}.jpg")) for k in range(1, 10)
        ])),
        ("The pet's walk, frames 1-8", row([(f"walk {k + 1}", a(f"walk-{k}")) for k in range(8)])),
        ("Lying photos (Moore CC BY, Laurita CC BY-SA, Kilby CC BY-SA) beside the pet lying", row([
            ("sleeping", photo("sleeping.jpg")),
            ("resting", photo("resting.jpg")),
            ("kilby", photo("kilby.jpg")),
            ("pet: lying", a("liedown-4")),
            ("pet: roll 1", a("roll-0")),
            ("pet: nap", a("nap-0")),
        ])),
    ]
    f = ImageFont.truetype(cf.BOLD, 24)
    W = max(r.width for _, r in rows)
    Hh = sum(r.height + 40 for _, r in rows) + 60
    sheet = Image.new("RGB", (W, Hh), (0x20, 0x22, 0x28))
    d = ImageDraw.Draw(sheet)
    d.text((GAP, 14), "Capybara round 11: references and the final frames, one height", fill=(255, 255, 255), font=f)
    y = 60
    for title, r in rows:
        d.text((GAP, y + 6), title, fill=(220, 220, 220), font=ImageFont.truetype(cf.BOLD, 20))
        sheet.paste(r, (0, y + 36))
        y += r.height + 40
    sheet.save(out)
    print(out, sheet.size)


if __name__ == "__main__":
    main(*sys.argv[1:3])
