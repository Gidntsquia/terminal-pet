#!/usr/bin/env python3
"""Terminal frames to pictures: capy_frames.py (run with plans/r8/venv/bin/python -I).

  capy_frames.py frame IN.ansi OUT.png [CODE]
      one frame, cropped to the animal on the terminal background, each sextant pixel
      6 x 8 px (a cell is 12 x 24 px, the 1:2 of a terminal cell), with CODE (a 4-letter
      check code) in a corner
  capy_frames.py strip OUT.png TITLE [--code CODE] [--cols N] [--prefix P] IN1.ansi ...
      the frames of one animation side by side at one scale, each labelled P1, P2, ...
      under it, cropped to the union of their boxes so the animal does not jump between
      frames

The input is what `tmux capture-pane -e -p` prints (or the capybara dump test writes):
truecolor SGR, block and sextant glyphs, 96 x 22 cells. An input ending in .png is a
picture already cropped to the animal (the round-9 GIF frames scripts/capy_r9cut.py cuts):
it is used as it is, centred on the terminal background when the frames differ in size.
"""
import os
import re
import sys

from PIL import Image, ImageDraw, ImageFont

PX, PY = 6, 8  # one sextant pixel, in picture pixels (a terminal cell is 1:2, 12 x 24)
CW, CH = 2 * PX, 3 * PY
BG = (0x10, 0x12, 0x18)
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"
SGR = re.compile(r"\x1b\[([0-9;]*)m")


def sextant_bits(ch):
    """The 2x3 cell bits (bit 0 top left .. bit 5 bottom right) of a block or sextant."""
    c = ord(ch)
    if 0x1FB00 <= c <= 0x1FB3B:
        n = c - 0x1FB00 + 1
        if n >= 21:
            n += 1
        if n >= 42:
            n += 1
        return n
    return {"█": 63, "▌": 21, "▐": 42, "▓": 63, "▒": 63}.get(ch)


def cells(text):
    """Rows of (char, fg, bg) parsed from SGR text."""
    out = []
    for line in text.split("\n"):
        row, fg, bg, pos = [], None, None, 0
        while pos < len(line):
            m = SGR.match(line, pos)
            if m:
                p = [int(v) if v else 0 for v in m.group(1).split(";")]
                i = 0
                while i < len(p):
                    if p[i] == 0:
                        fg, bg = None, None
                    elif p[i] == 39:
                        fg = None
                    elif p[i] == 49:
                        bg = None
                    elif p[i] in (38, 48) and i + 4 < len(p) + 1 and p[i + 1] == 2:
                        c = tuple(p[i + 2 : i + 5])
                        if p[i] == 38:
                            fg = c
                        else:
                            bg = c
                        i += 4
                    i += 1
                pos = m.end()
                continue
            row.append((line[pos], fg, bg))
            pos += 1
        out.append(row)
    while out and not out[-1]:
        out.pop()
    return out


def render(text):
    """The whole capture as a picture, sextant pixels PX x PY."""
    rows = cells(text)
    w = max([len(r) for r in rows] + [1])
    img = Image.new("RGB", (w * CW, len(rows) * CH), BG)
    d = ImageDraw.Draw(img)
    font = ImageFont.truetype(FONT, CH - 2)
    for y, row in enumerate(rows):
        for x, (ch, fg, bg) in enumerate(row):
            x0, y0 = x * CW, y * CH
            if bg:
                d.rectangle([x0, y0, x0 + CW - 1, y0 + CH - 1], fill=bg)
            if ch == " " or fg is None and ch.strip() == "":
                continue
            col = fg or (0xD0, 0xD0, 0xD0)
            b = sextant_bits(ch)
            if ch == "▀":
                d.rectangle([x0, y0, x0 + CW - 1, y0 + CH // 2 - 1], fill=col)
            elif ch == "▄":
                d.rectangle([x0, y0 + CH // 2, x0 + CW - 1, y0 + CH - 1], fill=col)
            elif b is not None:
                for i in range(6):
                    if b >> i & 1:
                        cx, cy = i % 2, i // 2
                        d.rectangle(
                            [x0 + cx * PX, y0 + cy * PY, x0 + (cx + 1) * PX - 1, y0 + (cy + 1) * PY - 1],
                            fill=col,
                        )
            else:
                d.text((x0 + 1, y0), ch, fill=col, font=font)
    return img


def bbox(img):
    """Box of everything that is not terminal background (None if empty)."""
    px = img.load()
    xs, ys = [], []
    for y in range(img.height):
        for x in range(img.width):
            if px[x, y] != BG:
                xs.append(x)
                ys.append(y)
    if not xs:
        return None
    return min(xs), min(ys), max(xs) + 1, max(ys) + 1


def pad(box, img, m):
    a, b, c, d = box
    return max(0, a - m), max(0, b - m), min(img.width, c + m), min(img.height, d + m)


def code_mark(img, code):
    """CODE in the top-left corner, white on black, big enough to read after scaling."""
    if not code:
        return img
    d = ImageDraw.Draw(img)
    f = ImageFont.truetype(BOLD, 28)
    d.rectangle([0, 0, 4 + 19 * len(code), 36], fill=(0, 0, 0))
    d.text((4, 2), code, fill=(255, 255, 255), font=f)
    return img


def is_picture(src):
    return src.lower().endswith((".png", ".gif", ".jpg"))


def load(src):
    """A frame as a picture: a terminal dump is drawn, a picture file is read."""
    if is_picture(src):
        return Image.open(src).convert("RGB")
    return render(open(src, encoding="utf-8").read())


def frame(src, out, code=None, label=None):
    img = load(src)
    if not is_picture(src):
        box = bbox(img) or (0, 0, img.width, img.height)
        img = img.crop(pad(box, img, 3 * CW))
    big = Image.new("RGB", (img.width, img.height + 44 + (44 if label else 0)), BG)
    big.paste(img, (0, 44))
    if label:
        d = ImageDraw.Draw(big)
        f = ImageFont.truetype(BOLD, 30)
        d.text((img.width // 2 - 9 * len(label), img.height + 48), label, fill=(255, 230, 120), font=f)
    code_mark(big, code).save(out)


def strip(out, title, srcs, code=None, cols=None, prefix=""):
    imgs = [load(s) for s in srcs]
    if any(is_picture(s) for s in srcs):
        # pictures are already cropped: centre each on one canvas of the largest size
        W, H = max(i.width for i in imgs), max(i.height for i in imgs)
        canv = []
        for i in imgs:
            c = Image.new("RGB", (W, H), BG)
            c.paste(i, ((W - i.width) // 2, H - i.height))
            canv.append(c)
        imgs = canv
    boxes = [bbox(i) for i in imgs] if not any(is_picture(s) for s in srcs) else []
    boxes = [b for b in boxes if b]
    W = max(i.width for i in imgs)
    H = max(i.height for i in imgs)
    if boxes:
        box = (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))
    else:
        box = (0, 0, W, H)
    box = pad(box, Image.new("RGB", (W, H)), 2 * CW)
    crops = [i.crop(box) for i in imgs]
    fw, fh = crops[0].size
    n = len(crops)
    cols = cols or n
    rows = (n + cols - 1) // cols
    gap, lab, top = 16, 40, 52
    sheet = Image.new("RGB", (cols * (fw + gap) + gap, top + rows * (fh + lab + gap)), (0x2A, 0x2C, 0x34))
    d = ImageDraw.Draw(sheet)
    f = ImageFont.truetype(BOLD, 30)
    d.text((gap + (130 if code else 0), 8), title, fill=(240, 240, 240), font=f)
    for k, c in enumerate(crops):
        r, q = divmod(k, cols)
        x, y = gap + q * (fw + gap), top + r * (fh + lab + gap)
        sheet.paste(c, (x, y))
        lab_t = f"{prefix}{k + 1}"
        d.text((x + fw // 2 - 9 * len(lab_t), y + fh + 4), lab_t, fill=(255, 230, 120), font=f)
    code_mark(sheet, code).save(out)


def main(a):
    if a[:1] == ["frame"] and len(a) in (3, 4):
        frame(a[1], a[2], a[3] if len(a) > 3 else None)
    elif a[:1] == ["strip"] and len(a) >= 4:
        out, title, rest = a[1], a[2], a[3:]
        code = cols = None
        prefix = ""
        while rest and rest[0].startswith("--"):
            if rest[0] == "--code":
                code, rest = rest[1], rest[2:]
            elif rest[0] == "--cols":
                cols, rest = int(rest[1]), rest[2:]
            elif rest[0] == "--prefix":
                prefix, rest = rest[1], rest[2:]
            else:
                break
        strip(out, title, rest, code, cols, prefix)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
