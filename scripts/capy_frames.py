#!/usr/bin/env python3
"""Turn captured terminal frames into pictures: one frame, or a labelled strip of them."""
import argparse
import re

from PIL import Image, ImageDraw, ImageFont

PX, PY = 6, 8
CW, CH = 2 * PX, 3 * PY
BG = (0x10, 0x12, 0x18)
LABEL = (255, 230, 120)
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"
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
    return {"█": 63, "▌": 21, "▐": 42, "▓": 63, "▒": 63}.get(char)


def apply_sgr(codes, fg, bg):
    i = 0
    while i < len(codes):
        code = codes[i]
        if code == 0:
            fg, bg = None, None
        elif code == 39:
            fg = None
        elif code == 49:
            bg = None
        elif code in (38, 48) and i + 4 <= len(codes) and codes[i + 1] == 2:
            colour = tuple(codes[i + 2:i + 5])
            if code == 38:
                fg = colour
            else:
                bg = colour
            i += 4
        i += 1
    return fg, bg


def cells(text):
    out = []
    for line in text.split("\n"):
        row, fg, bg, pos = [], None, None, 0
        while pos < len(line):
            match = SGR.match(line, pos)
            if match:
                codes = [int(code) if code else 0 for code in match.group(1).split(";")]
                fg, bg = apply_sgr(codes, fg, bg)
                pos = match.end()
                continue
            row.append((line[pos], fg, bg))
            pos += 1
        out.append(row)
    while out and not out[-1]:
        out.pop()
    return out


def draw_cell(draw, font, x0, y0, char, colour):
    bits = sextant_bits(char)
    if char == "▀":
        draw.rectangle([x0, y0, x0 + CW - 1, y0 + CH // 2 - 1], fill=colour)
    elif char == "▄":
        draw.rectangle([x0, y0 + CH // 2, x0 + CW - 1, y0 + CH - 1], fill=colour)
    elif bits is not None:
        for i in range(6):
            if bits >> i & 1:
                left, top = x0 + i % 2 * PX, y0 + i // 2 * PY
                draw.rectangle([left, top, left + PX - 1, top + PY - 1], fill=colour)
    else:
        draw.text((x0 + 1, y0), char, fill=colour, font=font)


def render(text):
    rows = cells(text)
    width = max([len(row) for row in rows] + [1])
    img = Image.new("RGB", (width * CW, len(rows) * CH), BG)
    draw = ImageDraw.Draw(img)
    font = ImageFont.truetype(FONT, CH - 2)
    for y, row in enumerate(rows):
        for x, (char, fg, bg) in enumerate(row):
            x0, y0 = x * CW, y * CH
            if bg:
                draw.rectangle([x0, y0, x0 + CW - 1, y0 + CH - 1], fill=bg)
            if char == " " or fg is None and char.strip() == "":
                continue
            draw_cell(draw, font, x0, y0, char, fg or (0xD0, 0xD0, 0xD0))
    return img


def bbox(img):
    pixels = img.load()
    xs, ys = [], []
    for y in range(img.height):
        for x in range(img.width):
            if pixels[x, y] != BG:
                xs.append(x)
                ys.append(y)
    if not xs:
        return None
    return min(xs), min(ys), max(xs) + 1, max(ys) + 1


def pad(box, img, margin):
    left, top, right, bottom = box
    return (max(0, left - margin), max(0, top - margin),
            min(img.width, right + margin), min(img.height, bottom + margin))


def code_mark(img, code):
    if not code:
        return img
    draw = ImageDraw.Draw(img)
    draw.rectangle([0, 0, 4 + 19 * len(code), 36], fill=(0, 0, 0))
    draw.text((4, 2), code, fill=(255, 255, 255), font=ImageFont.truetype(BOLD, 28))
    return img


def is_picture(src):
    return src.lower().endswith((".png", ".gif", ".jpg"))


def load(src):
    if is_picture(src):
        return Image.open(src).convert("RGB")
    with open(src, encoding="utf-8") as dump:
        return render(dump.read())


def frame(src, out, code=None, label=None):
    img = load(src)
    if not is_picture(src):
        box = bbox(img) or (0, 0, img.width, img.height)
        img = img.crop(pad(box, img, 3 * CW))
    big = Image.new("RGB", (img.width, img.height + 44 + (44 if label else 0)), BG)
    big.paste(img, (0, 44))
    if label:
        ImageDraw.Draw(big).text((img.width // 2 - 9 * len(label), img.height + 48), label,
                                 fill=LABEL, font=ImageFont.truetype(BOLD, 30))
    code_mark(big, code).save(out)


def same_size(imgs):
    width, height = max(img.width for img in imgs), max(img.height for img in imgs)
    out = []
    for img in imgs:
        canvas = Image.new("RGB", (width, height), BG)
        canvas.paste(img, ((width - img.width) // 2, height - img.height))
        out.append(canvas)
    return out


def shared_box(imgs, pictures):
    width, height = max(img.width for img in imgs), max(img.height for img in imgs)
    boxes = [] if pictures else [box for box in map(bbox, imgs) if box]
    if boxes:
        box = (min(box[0] for box in boxes), min(box[1] for box in boxes),
               max(box[2] for box in boxes), max(box[3] for box in boxes))
    else:
        box = (0, 0, width, height)
    return pad(box, Image.new("RGB", (width, height)), 2 * CW)


def strip(out, title, srcs, code=None, cols=None, prefix=""):
    pictures = any(is_picture(src) for src in srcs)
    imgs = [load(src) for src in srcs]
    if pictures:
        imgs = same_size(imgs)
    box = shared_box(imgs, pictures)
    crops = [img.crop(box) for img in imgs]
    frame_w, frame_h = crops[0].size
    cols = cols or len(crops)
    rows = (len(crops) + cols - 1) // cols
    gap, label_h, top = 16, 40, 52
    sheet = Image.new("RGB", (cols * (frame_w + gap) + gap, top + rows * (frame_h + label_h + gap)),
                      (0x2A, 0x2C, 0x34))
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.truetype(BOLD, 30)
    draw.text((gap + (130 if code else 0), 8), title, fill=(240, 240, 240), font=font)
    for index, crop in enumerate(crops):
        row, col = divmod(index, cols)
        x, y = gap + col * (frame_w + gap), top + row * (frame_h + label_h + gap)
        sheet.paste(crop, (x, y))
        label = f"{prefix}{index + 1}"
        draw.text((x + frame_w // 2 - 9 * len(label), y + frame_h + 4), label, fill=LABEL, font=font)
    code_mark(sheet, code).save(out)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__,
        epilog="An input is what `tmux capture-pane -e -p` prints, or a .png already cropped "
               "to the animal. A sextant pixel is drawn 6 x 8 px.")
    commands = parser.add_subparsers(dest="command", required=True)
    frame_cmd = commands.add_parser("frame", help="one frame cropped to the animal")
    frame_cmd.add_argument("src", metavar="IN.ansi")
    frame_cmd.add_argument("out", metavar="OUT.png")
    frame_cmd.add_argument("code", nargs="?", help="check code drawn in the corner")
    strip_cmd = commands.add_parser("strip", help="frames side by side at one scale, numbered")
    strip_cmd.add_argument("out", metavar="OUT.png")
    strip_cmd.add_argument("title")
    strip_cmd.add_argument("--code", help="check code drawn in the corner")
    strip_cmd.add_argument("--cols", type=int, help="frames per row (default: all in one row)")
    strip_cmd.add_argument("--prefix", default="", help="put before each frame's number")
    strip_cmd.add_argument("srcs", nargs="+", metavar="IN.ansi")
    args = parser.parse_args()
    if args.command == "frame":
        frame(args.src, args.out, args.code)
    else:
        strip(args.out, args.title, args.srcs, args.code, args.cols, args.prefix)


if __name__ == "__main__":
    main()
