#!/usr/bin/env python3
"""Render what `tmux capture-pane -e -p` prints (truecolor SGR) to a PNG."""
import argparse
import re

from PIL import Image, ImageDraw, ImageFont

CW, CH = 10, 20
MIN_COLS = 120
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
BG = (0x10, 0x12, 0x18)
FG = (0xD0, 0xD0, 0xD0)
SGR = re.compile(r"\x1b\[([0-9;]*)m")


def sextant_bits(char):
    point = ord(char)
    if 0x1FB00 <= point <= 0x1FB3B:
        bits = point - 0x1FB00 + 1
        if bits >= 21:
            bits += 1
        if bits >= 42:
            bits += 1
        return bits
    return {"█": 63, "▌": 21, "▐": 42, "▀": 3, "▄": 48}.get(char)


def draw_blocks(draw, char, x, y, fg):
    bits = sextant_bits(char)
    if bits is None:
        return False
    xs = [x * CW, x * CW + CW // 2, (x + 1) * CW]
    ys = [y * CH, y * CH + CH // 3, y * CH + 2 * CH // 3, (y + 1) * CH]
    for i in range(6):
        if bits >> i & 1:
            col, row = i % 2, i // 2
            draw.rectangle([xs[col], ys[row], xs[col + 1] - 1, ys[row + 1] - 1], fill=fg)
    return True


def apply_sgr(codes, fg, bg):
    i = 0
    while i < len(codes):
        code = codes[i]
        if code == 0:
            fg, bg = FG, None
        elif code == 39:
            fg = FG
        elif code == 49:
            bg = None
        elif code in (38, 48) and i + 4 < len(codes) and codes[i + 1] == 2:
            colour = tuple(codes[i + 2:i + 5])
            if code == 38:
                fg = colour
            else:
                bg = colour
            i += 4
        i += 1
    return fg, bg


def draw_line(draw, font, y, line):
    fg, bg, x, pos = FG, None, 0, 0
    while pos < len(line):
        match = SGR.match(line, pos)
        if match:
            codes = [int(code) if code else 0 for code in match.group(1).split(";")]
            fg, bg = apply_sgr(codes, fg, bg)
            pos = match.end()
            continue
        char = line[pos]
        pos += 1
        if char == "\x1b":
            continue
        if bg:
            draw.rectangle([x * CW, y * CH, (x + 1) * CW - 1, (y + 1) * CH - 1], fill=bg)
        if char != " " and not draw_blocks(draw, char, x, y, fg):
            draw.text((x * CW, y * CH), char, font=font, fill=fg)
        x += 1


def main():
    parser = argparse.ArgumentParser(
        description=__doc__,
        epilog="Cells are 10x20 px, so a 120x40 pane is 1200x800; a wider capture gives a "
               "wider picture.")
    parser.add_argument("src", metavar="IN.ansi")
    parser.add_argument("dst", metavar="OUT.png")
    args = parser.parse_args()
    with open(args.src, encoding="utf-8") as capture:
        lines = capture.read().split("\n")
    if lines and lines[-1] == "":
        lines.pop()
    cols = max([MIN_COLS] + [len(SGR.sub("", line)) for line in lines])
    img = Image.new("RGB", (cols * CW, len(lines) * CH), BG)
    draw = ImageDraw.Draw(img)
    font = ImageFont.truetype(FONT, 16)
    for y, line in enumerate(lines):
        draw_line(draw, font, y, line)
    img.save(args.dst)


if __name__ == "__main__":
    main()
