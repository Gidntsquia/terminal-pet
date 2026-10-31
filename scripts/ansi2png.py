#!/usr/bin/env python3
"""Render `tmux capture-pane -e -p` output (truecolor SGR) to a PNG.

Usage: ansi2png.py in.ansi out.png   (needs Pillow; 10x20 px cells, so 120x40 -> 1200x800;
at least 120 columns, wider when the capture is wider)
"""
import re
import sys

from PIL import Image, ImageDraw, ImageFont

CW, CH = 10, 20
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
BG = (0x10, 0x12, 0x18)
FG = (0xD0, 0xD0, 0xD0)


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
    return {"\u2588": 63, "\u258c": 21, "\u2590": 42, "\u2580": 3, "\u2584": 48}.get(ch)


def blocks(d, ch, x, y, fg):
    """Fill block and sextant characters as rectangles (DejaVu has no sextant glyphs)."""
    b = sextant_bits(ch)
    if b is None:
        return False
    xs = [x * CW, x * CW + CW // 2, (x + 1) * CW]
    ys = [y * CH, y * CH + CH // 3, y * CH + 2 * CH // 3, (y + 1) * CH]
    for i in range(6):
        if b >> i & 1:
            cx, cy = i % 2, i // 2
            d.rectangle([xs[cx], ys[cy], xs[cx + 1] - 1, ys[cy + 1] - 1], fill=fg)
    return True


def main(src, dst):
    lines = open(src, encoding="utf-8").read().split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    sgr = re.compile(r"\x1b\[([0-9;]*)m")
    cols = max([120] + [len(sgr.sub("", l)) for l in lines])
    img = Image.new("RGB", (cols * CW, len(lines) * CH), BG)
    d = ImageDraw.Draw(img)
    font = ImageFont.truetype(FONT, 16)
    for y, line in enumerate(lines):
        fg, bg, x, pos = FG, None, 0, 0
        while pos < len(line):
            m = sgr.match(line, pos)
            if m:
                p = [int(v) if v else 0 for v in m.group(1).split(";")]
                i = 0
                while i < len(p):
                    if p[i] == 0:
                        fg, bg = FG, None
                    elif p[i] == 39:
                        fg = FG
                    elif p[i] == 49:
                        bg = None
                    elif p[i] in (38, 48) and i + 4 < len(p) and p[i + 1] == 2:
                        c = tuple(p[i + 2 : i + 5])
                        if p[i] == 38:
                            fg = c
                        else:
                            bg = c
                        i += 4
                    i += 1
                pos = m.end()
                continue
            ch = line[pos]
            pos += 1
            if ch == "\x1b":
                continue
            if bg:
                d.rectangle([x * CW, y * CH, (x + 1) * CW - 1, (y + 1) * CH - 1], fill=bg)
            if ch != " " and not blocks(d, ch, x, y, fg):
                d.text((x * CW, y * CH), ch, font=font, fill=fg)
            x += 1
    img.save(dst)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
