#!/usr/bin/env python3
"""Trace a capybara photo into a tone-indexed pixel template for src/capybara_art.rs.

Stdlib only (run with `python3 -I`); ffmpeg decodes the photo.

    python3 -I scripts/trace_capy.py seated PHOTO.jpg           # print the Rust rows
    python3 -I scripts/trace_capy.py seated PHOTO.jpg --ppm OUT  # also write a preview image
    python3 -I scripts/trace_capy.py seated --fetch DIR          # download the photo first

How it works:
1. The outline: each photo has a hand-traced polygon (photo pixel coordinates of the
   960-px-wide Commons thumbnail) around the animal. Where the fur and the background
   differ in colour, the edge is then refined by thresholding: a template pixel on the
   polygon's edge goes to whichever side (fur inside, background outside, sampled a few
   pixels away) its colour is closer to.
2. The pixels: the photo is cut into square template pixels, `ROWS` of them from the ear
   tip to the feet. The renderer samples them at 2 x 3 per terminal cell (sextants).
3. The tones: each fur pixel's mean luminance, smoothed over its neighbours, is put into
   one of ten bands `0`-`9` (dark to light) by percentile inside the body. The renderer
   maps them onto the look's five fur tones with dithered blends between them.
4. The snout is turned to the left (column 0), the way the sprite is drawn.
The eye, nostril and ear are dark cells placed by the renderer at the `features`
points, printed as Rust constants under the rows.
"""

import math
import os
import subprocess
import sys
import urllib.request

# template rows from the frame top (`top`, or the outline's) to the feet
ROWS = 93
# smoothing radius (template pixels) for the tone bands: gradients, not fur noise
BLUR = 4

PHOTOS = {
    "seated": {
        "url": "https://commons.wikimedia.org/wiki/File:Capybara_Sitting_Sideways_(18114724916).jpg",
        "thumb": "https://upload.wikimedia.org/wikipedia/commons/thumb/3/3c/"
        "Capybara_Sitting_Sideways_%2818114724916%29.jpg/"
        "960px-Capybara_Sitting_Sideways_%2818114724916%29.jpg",
        "credit": "Eric Kilby, CC BY-SA 2.0",
        # clockwise from the back of the ear, snout to the right as in the photo. The ear is
        # stood up: in this photo the head is raised and the ears are laid back, so they barely
        # break the skull line, but standing, lying and swimming capybaras (the swimming one in
        # the SOURCES list is a true profile) carry them upright as a rounded cup about an
        # eighth of the head's length tall above the skull. That is what the points from
        # (553, 96) to (594, 99) draw, over the photo's dark background.
        "outline": [
            (552, 108), (551, 96), (553, 86), (558, 79), (566, 75), (580, 75),
            (588, 78), (593, 84), (595, 92), (595, 100), (599, 104), (615, 105),
            (640, 108), (660, 112), (695, 122), (730, 134), (750, 145), (760, 155),
            (764, 167), (763, 185), (759, 200), (752, 215), (740, 224), (720, 230),
            (700, 237), (685, 248), (670, 262), (663, 282), (665, 303), (660, 330),
            (653, 347), (640, 368), (630, 382), (620, 407), (600, 435), (588, 458),
            (583, 480), (578, 503), (576, 537), (582, 552), (595, 560), (590, 566),
            (553, 566), (545, 545), (541, 505), (535, 482), (524, 472), (514, 500),
            (507, 540), (501, 553), (487, 564), (455, 564), (430, 567), (403, 568),
            (353, 571), (303, 567), (272, 548), (263, 520), (256, 487), (246, 453),
            (238, 420), (236, 387), (243, 360), (258, 330), (278, 300), (300, 277),
            (325, 252), (365, 237), (410, 222), (450, 208), (480, 195), (510, 162),
            (530, 138), (548, 118),
        ],
        "features": {"EYE": (645, 139), "NOSTRIL": (756, 166), "EAR": (586, 92)},
        # the frame's top edge (photo y): one ear-height above the photo's own ear tip, so
        # the template keeps the photo's scale (480 px / 90 rows) with the ear stood up
        "top": 75,
        # regions whose tone comes from elsewhere in the photo, unsmoothed: the stood-up ear
        # (its pixels above the skull are background in the photo) takes the colour of the
        # photo's own pale ear cup (its rim, not the dark fold, which the renderer draws)
        "regions": [
            {
                "area": [(550, 70), (600, 70), (600, 104), (550, 112)],
                "from": [(558, 104), (578, 104), (578, 138), (560, 138)],
            },
        ],
        # hand-cleaning after the trace: (row, column, text) in the finished template
        "fixes": [],
    },
}


def decode(path):
    """RGB bytes, width, height of the photo (via ffmpeg)."""
    probe = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
         "stream=width,height", "-of", "csv=p=0", path],
        capture_output=True, text=True, check=True,
    ).stdout.strip().split(",")
    w, h = int(probe[0]), int(probe[1])
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        capture_output=True, check=True,
    ).stdout
    return raw, w, h


def inside(poly, x, y):
    """Even-odd point in polygon."""
    c = False
    n = len(poly)
    for i in range(n):
        (x1, y1), (x2, y2) = poly[i], poly[(i + 1) % n]
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
            c = not c
    return c


def trace(spec, raw, w, h, rows=ROWS):
    poly = spec["outline"]
    xs = [p[0] for p in poly]
    ys = [p[1] for p in poly]
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    y0 = min(y0, spec.get("top", y0))
    step = (y1 - y0) / rows
    cols = math.ceil((x1 - x0) / step)

    def rgb(x, y):
        x = min(max(int(x), 0), w - 1)
        y = min(max(int(y), 0), h - 1)
        i = (y * w + x) * 3
        return raw[i], raw[i + 1], raw[i + 2]

    # coverage and mean colour of each template pixel (4 x 4 samples)
    n = 4
    cover = [[0.0] * cols for _ in range(rows)]
    mean = [[(0, 0, 0)] * cols for _ in range(rows)]
    for r in range(rows):
        for c in range(cols):
            hit = 0
            acc = [0, 0, 0]
            for j in range(n):
                for i in range(n):
                    px = x0 + (c + (i + 0.5) / n) * step
                    py = y0 + (r + (j + 0.5) / n) * step
                    hit += inside(poly, px, py)
                    p = rgb(px, py)
                    acc = [a + b for a, b in zip(acc, p)]
            cover[r][c] = hit / (n * n)
            mean[r][c] = tuple(a / (n * n) for a in acc)

    def dist(a, b):
        return sum((p - q) ** 2 for p, q in zip(a, b)) ** 0.5

    # threshold the edge pixels against the background next to them
    mask = [[cover[r][c] >= 0.5 for c in range(cols)] for r in range(rows)]
    out = [row[:] for row in mask]
    k = 3
    for r in range(rows):
        for c in range(cols):
            if not 0.0 < cover[r][c] < 1.0:
                continue
            cx, cy = x0 + (c + 0.5) * step, y0 + (r + 0.5) * step
            if any(inside(reg["area"], cx, cy) for reg in spec.get("regions", [])):
                continue  # drawn, not photographed: keep the traced line
            fur, bg = [], []
            for dr in range(-k, k + 1):
                for dc in range(-k, k + 1):
                    rr, cc = r + dr, c + dc
                    if 0 <= rr < rows and 0 <= cc < cols:
                        if cover[rr][cc] == 1.0:
                            fur.append(mean[rr][cc])
                        elif cover[rr][cc] == 0.0:
                            bg.append(mean[rr][cc])
            if not fur or not bg:
                continue
            mf = tuple(sum(p[i] for p in fur) / len(fur) for i in range(3))
            mb = tuple(sum(p[i] for p in bg) / len(bg) for i in range(3))
            if dist(mf, mb) < 40:
                continue  # fur and ground look alike here: keep the traced line
            out[r][c] = dist(mean[r][c], mf) < dist(mean[r][c], mb)
    mask = out

    # luminance, smoothed over the fur around each pixel
    lum = [[0.299 * m[0] + 0.587 * m[1] + 0.114 * m[2] for m in row] for row in mean]
    fixed = {}
    for reg in spec.get("regions", []):
        src = reg["from"]
        sx = [p[0] for p in src]
        sy = [p[1] for p in src]
        acc = []
        for py in range(min(sy), max(sy) + 1):
            for px in range(min(sx), max(sx) + 1):
                if inside(src, px, py):
                    q = rgb(px, py)
                    acc.append(0.299 * q[0] + 0.587 * q[1] + 0.114 * q[2])
        v = sum(acc) / len(acc)
        for r in range(rows):
            for c in range(cols):
                cx, cy = x0 + (c + 0.5) * step, y0 + (r + 0.5) * step
                if mask[r][c] and inside(reg["area"], cx, cy):
                    lum[r][c] = v
                    fixed[(r, c)] = v
    smooth = [[0.0] * cols for _ in range(rows)]
    for r in range(rows):
        for c in range(cols):
            if not mask[r][c]:
                continue
            acc, wsum = 0.0, 0.0
            for dr in range(-BLUR, BLUR + 1):
                for dc in range(-BLUR, BLUR + 1):
                    rr, cc = r + dr, c + dc
                    if 0 <= rr < rows and 0 <= cc < cols and mask[rr][cc]:
                        wgt = math.exp(-(dr * dr + dc * dc) / (BLUR * BLUR))
                        acc += lum[rr][cc] * wgt
                        wsum += wgt
            smooth[r][c] = fixed.get((r, c), acc / wsum)
    vals = sorted(smooth[r][c] for r in range(rows) for c in range(cols) if mask[r][c])
    cuts = [vals[int(len(vals) * q / 10)] for q in range(1, 10)]

    def band(v):
        return sum(v >= t for t in cuts)

    grid = []
    for r in range(rows):
        line = ""
        for c in range(cols):
            line += str(band(smooth[r][c])) if mask[r][c] else "."
        grid.append(line[::-1])  # snout to the left
    # trim empty columns
    left = min(len(l) - len(l.lstrip(".")) for l in grid)
    right = min(len(l) - len(l.rstrip(".")) for l in grid)
    grid = [l[left:len(l) - right] for l in grid]
    width = cols - left - right

    for r, c, text in spec.get("fixes", []):
        grid[r] = grid[r][:c] + text + grid[r][c + len(text):]

    feats = {}
    for name, (fx, fy) in spec["features"].items():
        c = int((fx - x0) / step)
        r = int((fy - y0) / step)
        feats[name] = (cols - 1 - c - left, r)
    return grid, width, feats


def write_ppm(path, grid, scale=4):
    h = len(grid)
    w = len(grid[0])
    with open(path, "wb") as f:
        f.write(b"P6 %d %d 255\n" % (w * scale, h * scale))
        for row in grid:
            line = bytearray()
            for ch in row:
                if ch == ".":
                    px = (40, 60, 90)
                else:
                    v = 50 + int(ch) * 22
                    px = (v, int(v * 0.8), int(v * 0.6))
                line += bytes(px) * scale
            f.write(bytes(line) * scale)


def main(argv):
    if len(argv) < 2 or argv[1] not in PHOTOS:
        print(__doc__)
        print("templates:", ", ".join(PHOTOS))
        return 2
    name = argv[1]
    spec = PHOTOS[name]
    args = argv[2:]
    if args and args[0] == "--fetch":
        os.makedirs(args[1], exist_ok=True)
        path = os.path.join(args[1], name + ".jpg")
        req = urllib.request.Request(spec["thumb"], headers={"User-Agent": "terminal-pet trace_capy.py"})
        with urllib.request.urlopen(req) as r, open(path, "wb") as f:
            f.write(r.read())
        args = args[2:]
    else:
        path = args[0]
        args = args[1:]
    raw, w, h = decode(path)
    grid, width, feats = trace(spec, raw, w, h)
    up = name.upper()
    print(f"// {name}: {spec['url']} ({spec['credit']})")
    print(f"const {up}: [&str; {len(grid)}] = [")
    for row in grid:
        print(f'    "{row}",')
    print("];")
    for k, (u, v) in feats.items():
        print(f"const {up}_{k}: (i32, i32) = ({u}, {v});")
    if args and args[0] == "--ppm":
        write_ppm(args[1], grid)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
