#!/usr/bin/env python3
"""Build the reference sheet: the photos beside the pet's frames, every picture one height."""
import argparse
import os
import sys

from PIL import Image, ImageDraw, ImageFont

# python -I leaves the script's folder off the import path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import capy_frames  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REF = os.path.join(ROOT, "plans", "r8", "ref")
TILE_HEIGHT = 220
GAP, LABEL_HEIGHT = 12, 34
PANEL = (0x28, 0x2C, 0x34)
BACKGROUND = (0x20, 0x22, 0x28)


def frame(ans_dir, name):
    with open(os.path.join(ans_dir, name + ".ans"), encoding="utf-8") as dump:
        img = capy_frames.render(dump.read())
    box = capy_frames.bbox(img) or (0, 0, img.width, img.height)
    return img.crop(capy_frames.pad(box, img, capy_frames.CW))


def photo(name):
    return Image.open(os.path.join(REF, name)).convert("RGB")


def crop(img, fractions):
    width, height = img.size
    left, top, right, bottom = fractions
    return img.crop((round(left * width), round(top * height),
                     round(right * width), round(bottom * height)))


def fit(img):
    width = max(1, round(img.width * TILE_HEIGHT / img.height))
    return img.resize((width, TILE_HEIGHT), Image.LANCZOS)


def row(items):
    tiles = [(label, fit(img)) for label, img in items]
    width = sum(tile.width for _, tile in tiles) + GAP * (len(tiles) + 1)
    out = Image.new("RGB", (width, TILE_HEIGHT + LABEL_HEIGHT + GAP), PANEL)
    draw = ImageDraw.Draw(out)
    font = ImageFont.truetype(capy_frames.BOLD, 18)
    x = GAP
    for label, tile in tiles:
        out.paste(tile, (x, GAP))
        draw.text((x, GAP + TILE_HEIGHT + 6), label, fill=(255, 230, 120), font=font)
        x += tile.width + GAP
    return out


def rows_of(ans_dir):
    return [
        ("The side-view photo (Laurent, CC BY-SA) beside the pet standing", row([
            ("photo", crop(photo("standing_side.jpg"), (0.2, 0.42, 0.72, 0.98))),
            ("pet: standing", frame(ans_dir, "getup-4")),
        ])),
        ("Muybridge Plate 746 (public domain), frames 1-9", row([
            (f"plate {k}", photo(f"plate746-{k}.jpg")) for k in range(1, 10)
        ])),
        ("The pet's walk, frames 1-8", row([
            (f"walk {k + 1}", frame(ans_dir, f"walk-{k}")) for k in range(8)
        ])),
        ("Lying photos (Moore CC BY, Laurita CC BY-SA, Kilby CC BY-SA) beside the pet lying", row([
            ("sleeping", photo("sleeping.jpg")),
            ("resting", photo("resting.jpg")),
            ("kilby", photo("kilby.jpg")),
            ("pet: lying", frame(ans_dir, "liedown-4")),
            ("pet: roll 1", frame(ans_dir, "roll-0")),
            ("pet: nap", frame(ans_dir, "nap-0")),
        ])),
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ans_dir", metavar="ANS_DIR", help="frame dumps the panel captured")
    parser.add_argument("out", metavar="OUT.png")
    args = parser.parse_args()
    rows = rows_of(args.ans_dir)
    width = max(strip.width for _, strip in rows)
    height = sum(strip.height + 40 for _, strip in rows) + 60
    sheet = Image.new("RGB", (width, height), BACKGROUND)
    draw = ImageDraw.Draw(sheet)
    draw.text((GAP, 14), "Capybara: references and the pet's frames, one height",
              fill=(255, 255, 255), font=ImageFont.truetype(capy_frames.BOLD, 24))
    y = 60
    for title, strip in rows:
        draw.text((GAP, y + 6), title, fill=(220, 220, 220),
                  font=ImageFont.truetype(capy_frames.BOLD, 20))
        sheet.paste(strip, (0, y + 36))
        y += strip.height + 40
    sheet.save(args.out)
    print(args.out, sheet.size)


if __name__ == "__main__":
    main()
