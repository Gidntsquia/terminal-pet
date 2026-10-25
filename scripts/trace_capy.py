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

The other poses (see `templates` below; `back` is the standing torso turned belly up) are torsos: the outline is traced
the same way with the head cut off at the neck (the renderer pastes the seated head
there), and the tones are not the photo's but a light model fitted to the seated photo:
a uniform coat on a rounded body, lit from in front of the snout and a little above
(`LIGHT`). Each pixel's tone comes from the outline's depth (chamfer distance, the body's
roundness) and how much its surface faces the light, so every pose is shaded as if it
stood in the seated photo's light; another `--light x,y,z` reshades it for other light.
`python3 -I scripts/trace_capy.py` with no arguments prints SOURCES, one photo URL per
template.
"""

import math
import os
import subprocess
import sys
import urllib.request

# SOURCES (one photo per template; the same list is in src/capybara_art.rs):
# seated: https://commons.wikimedia.org/wiki/File:Capybara_Sitting_Sideways_(18114724916).jpg (Eric Kilby, CC BY-SA 2.0)
# stand:  https://commons.wikimedia.org/wiki/File:028_Capybara_and_Pink_Ip%C3%AA_trees_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg (Giles Laurent, CC BY-SA 4.0)
# lie:    https://commons.wikimedia.org/wiki/File:Capybara_Resting_(21995770022).jpg (Eric Kilby, CC BY-SA 2.0)
# soak:   https://commons.wikimedia.org/wiki/File:055_Capybara_swimming_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg (Giles Laurent, CC BY-SA 4.0)
# back:   the stand photo's torso turned belly up and relit (no on-back photo allows derivatives)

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
    # The other poses are torsos: the head is cut off at the neck and the renderer puts the
    # seated head there (so eye, ear and nostril stay the ones judged against the seated
    # photo, and the head can turn, lower and tilt on its own). The fur tones of a torso
    # come from the light model (`model_bands`) fitted on the seated photo, so every pose is
    # lit the same way; its outline comes from its photo. Anchors are photo points turned
    # into template (u, v): NECK where the head's neck pivot goes, HIP and SHOULDER where the
    # drawn legs hang from, GROUND the feet's row (u unused), WATER the waterline.
    "stand": {
        "url": "https://commons.wikimedia.org/wiki/File:028_Capybara_and_Pink_Ip%C3%AA_trees_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg",
        "thumb": "https://upload.wikimedia.org/wikipedia/commons/thumb/9/90/"
        "028_Capybara_and_Pink_Ip%C3%AA_trees_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg/"
        "960px-028_Capybara_and_Pink_Ip%C3%AA_trees_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg",
        "credit": "Giles Laurent, CC BY-SA 4.0",
        "torso": True,
        # a walking profile, snout right; the outline runs along the back from the neck to the
        # rump, under the belly where the legs join (the renderer draws the legs) and up the
        # throat to the neck cut
        "outline": [
            (537, 321), (503, 320), (470, 319), (437, 307), (403, 296), (370, 289),
            (337, 287), (303, 292), (270, 307), (248, 328), (238, 350), (233, 370),
            (234, 393), (238, 410), (250, 425), (280, 432), (320, 434), (370, 437),
            (430, 437), (460, 437), (490, 430), (520, 415), (553, 407),
        ],
        # 3.33 photo px per template px makes the back 65 px over the ground, 0.7 of the
        # seated template's height, as a standing capybara is to a sitting one
        "step": (3.33, 3.33),
        "anchors": {"NECK": (530, 360), "HIP": (260, 417), "SHOULDER": (447, 432), "GROUND": (0, 503)},
    },
    "lie": {
        "url": "https://commons.wikimedia.org/wiki/File:Capybara_Resting_(21995770022).jpg",
        "thumb": "https://upload.wikimedia.org/wikipedia/commons/thumb/1/1b/"
        "Capybara_Resting_%2821995770022%29.jpg/960px-Capybara_Resting_%2821995770022%29.jpg",
        "credit": "Eric Kilby, CC BY-SA 2.0",
        "torso": True,
        "snout": "left",
        # a loaf, chin on the ground; the body is turned about 45 degrees to the camera, so
        # its length is foreshortened: the columns are 5.5 photo px and the rows 7.6 (the
        # template is stretched back to a side view, about cos 45 degrees)
        "outline": [
            (420, 310), (395, 190), (445, 165), (495, 155), (545, 148), (595, 140),
            (645, 132), (695, 135), (745, 150), (785, 175), (820, 210), (850, 260),
            (865, 310), (870, 350), (865, 390), (850, 415), (820, 430), (670, 435),
            (570, 440), (495, 442), (445, 440), (430, 390),
        ],
        "step": (5.5, 7.6),
        "anchors": {"NECK": (435, 275), "GROUND": (0, 437)},
    },
    "soak": {
        "url": "https://commons.wikimedia.org/wiki/File:055_Capybara_swimming_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg",
        "thumb": "https://upload.wikimedia.org/wikipedia/commons/thumb/d/df/"
        "055_Capybara_swimming_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg/"
        "960px-055_Capybara_swimming_in_Encontro_das_%C3%81guas_State_Park_Photo_by_Giles_Laurent.jpg",
        "credit": "Giles Laurent, CC BY-SA 4.0",
        "torso": True,
        # swimming: only the back's ridge is above the water, sloping from behind the ear
        # down into the water; the template stops at the waterline
        "outline": [
            (380, 287), (349, 291), (327, 304), (291, 338), (247, 369), (193, 396),
            (140, 413), (87, 430), (87, 435), (380, 435),
        ],
        # head length 335 photo px to the seated head's 40 template px
        "step": (8.4, 8.4),
        "anchors": {"NECK": (371, 356), "WATER": (0, 434)},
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


# ---------------------------------------------------------------------------------------
# Why the capybara looks the way it does: a light model.
#
# A capybara is a barrel: a big rounded body with short dense fur of one colour (the coat
# has no pattern; the darker back and paler belly of the looks are light and fur length,
# not markings). So a fur pixel's tone is mostly how much light its surface faces:
#   * the surface normal comes from the silhouette: the body is treated as a pillow whose
#     height rises from the outline as a circle quadrant of radius RADIUS pixels (a deep
#     round body, so almost the whole template is curved, not just its rim);
#   * the light is one direction L (x right toward the tail, y down, z toward the viewer)
#     plus sky fill: tone = c0 + c1 * lambert + c2 * depth + c3 * lambert^2, where lambert
#     is max(0, n . L) and depth is how far the pixel is inside the outline (fur thickens
#     and the rim's fur is seen edge on, so the rim reads darker);
#   * fitted to the seated photo's ten bands by least squares over a grid of light
#     directions (`--fit`), the best light comes from in front of the snout, a little above
#     and low toward the viewer: a raking evening key light, as in the photo, and the model
#     explains about half the variance of the bands (R^2 0.55; the rest is fur texture and
#     the head's own colour, which the renderer keeps from the photo).
# A new pose is lit by running the model on its outline; `--light X,Y,Z` relights it.
RADIUS = 32
LIGHT = (-0.6, -0.3, 0.3)
FIT = (0.73, 17.06, 1.39, -14.77)


def chamfer(mask):
    """Distance (pixels) from each fur pixel to the nearest background pixel."""
    h, w = len(mask), len(mask[0])
    big = 1e9
    d = [[(big if mask[y][x] else 0.0) for x in range(w)] for y in range(h)]

    def at(y, x):
        return d[y][x] if 0 <= x < w and 0 <= y < h else 0.0

    for y in range(h):
        for x in range(w):
            if d[y][x]:
                d[y][x] = min(d[y][x], at(y, x - 1) + 1, at(y - 1, x) + 1,
                              at(y - 1, x - 1) + 1.414, at(y - 1, x + 1) + 1.414)
    for y in range(h - 1, -1, -1):
        for x in range(w - 1, -1, -1):
            if d[y][x]:
                d[y][x] = min(d[y][x], at(y, x + 1) + 1, at(y + 1, x) + 1,
                              at(y + 1, x + 1) + 1.414, at(y + 1, x - 1) + 1.414)
    return d


def light_terms(mask, light, radius=RADIUS):
    """Per fur pixel (y, x): the model's terms (1, lambert, depth, lambert^2)."""
    h, w = len(mask), len(mask[0])
    d = chamfer(mask)
    hgt = [[(radius * math.sqrt(max(0.0, 1 - (1 - min(d[y][x], radius) / radius) ** 2))
             if mask[y][x] else 0.0) for x in range(w)] for y in range(h)]
    # smoothed, so the normals follow the body's roundness and not the distance
    # transform's facets
    r = 3
    soft = [[0.0] * w for _ in range(h)]
    for y in range(h):
        for x in range(w):
            if not mask[y][x]:
                continue
            acc = wsum = 0.0
            for dy in range(-r, r + 1):
                for dx in range(-r, r + 1):
                    if 0 <= y + dy < h and 0 <= x + dx < w:
                        k = math.exp(-(dx * dx + dy * dy) / (r * r))
                        acc += hgt[y + dy][x + dx] * k
                        wsum += k
            soft[y][x] = acc / wsum
    hgt = soft
    n = math.sqrt(sum(c * c for c in light))
    lx, ly, lz = (c / n for c in light)

    def at(y, x):
        return hgt[y][x] if 0 <= x < w and 0 <= y < h else 0.0

    out = {}
    for y in range(h):
        for x in range(w):
            if not mask[y][x]:
                continue
            nx = -(at(y, x + 1) - at(y, x - 1)) / 2
            ny = -(at(y + 1, x) - at(y - 1, x)) / 2
            k = math.sqrt(nx * nx + ny * ny + 1)
            lam = max(0.0, (nx * lx + ny * ly + lz) / k)
            out[(y, x)] = (1.0, lam, min(d[y][x], 12) / 12, lam * lam)
    return out


def model_bands(mask, light=LIGHT, fit=FIT):
    """Tone bands 0-9 of the light model over a mask (snout at column 0)."""
    terms = light_terms(mask, light)
    grid = []
    for y in range(len(mask)):
        line = ""
        for x in range(len(mask[0])):
            if (y, x) in terms:
                v = sum(c * t for c, t in zip(fit, terms[(y, x)]))
                line += str(min(9, max(0, round(v))))
            else:
                line += "."
        grid.append(line)
    return grid


def solve(a, b):
    """Least squares by the normal equations."""
    n = len(a[0])
    m = [[sum(r[i] * r[j] for r in a) for j in range(n)] for i in range(n)]
    v = [sum(r[i] * q for r, q in zip(a, b)) for i in range(n)]
    for i in range(n):
        p = max(range(i, n), key=lambda r: abs(m[r][i]))
        m[i], m[p], v[i], v[p] = m[p], m[i], v[p], v[i]
        for r in range(n):
            if r != i:
                f = m[r][i] / m[i][i]
                m[r] = [x - f * y for x, y in zip(m[r], m[i])]
                v[r] -= f * v[i]
    return [v[i] / m[i][i] for i in range(n)]


def fit_light(grid):
    """Best light direction and coefficients for a traced template's bands (skipping the
    ear rows, whose tone is borrowed), with R^2."""
    mask = [[c != "." for c in row] for row in grid]
    best = None
    for lx in (-0.9, -0.6, -0.3, 0.0, 0.3):
        for ly in (-0.6, -0.3, 0.0, 0.3):
            for lz in (0.1, 0.3, 0.5, 1.0):
                terms = light_terms(mask, (lx, ly, lz))
                keys = [k for k in terms if k[0] > 12]
                a = [terms[k] for k in keys]
                b = [int(grid[y][x]) for y, x in keys]
                c = solve(a, b)
                pred = [sum(p * q for p, q in zip(c, r)) for r in a]
                mb = sum(b) / len(b)
                r2 = 1 - sum((p - q) ** 2 for p, q in zip(pred, b)) / sum((q - mb) ** 2 for q in b)
                if best is None or r2 > best[0]:
                    best = (r2, (lx, ly, lz), c)
    return best


def trace_torso(spec, raw, w, h, light=LIGHT):
    """A torso template: its outline on a grid of `step` photo pixels, snout at column 0,
    toned by the light model; and its anchors in template (u, v)."""
    poly = spec["outline"]
    sx, sy = spec["step"]
    xs = [p[0] for p in poly]
    ys = [p[1] for p in poly]
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    cols = math.ceil((x1 - x0) / sx)
    rows = math.ceil((y1 - y0) / sy)
    n = 4
    mask = []
    for r in range(rows):
        line = []
        for c in range(cols):
            hit = sum(
                inside(poly, x0 + (c + (i + 0.5) / n) * sx, y0 + (r + (j + 0.5) / n) * sy)
                for j in range(n) for i in range(n)
            )
            line.append(hit * 2 >= n * n)
        mask.append(line)
    right = spec.get("snout", "right") == "right"
    if right:
        mask = [row[::-1] for row in mask]
    grid = model_bands(mask, light)
    feats = {}
    for name, (fx, fy) in spec["anchors"].items():
        c = (fx - x0) / sx
        u = round(cols - c) if right else round(c)
        feats[name] = (u, round((fy - y0) / sy))
    return grid, len(grid[0]), feats


def on_back(stand, feats, light=LIGHT):
    """The roll's on-back torso: the standing torso turned belly up (flipped top to bottom)
    and relit, so the belly now facing the sky takes the light. No photo of a capybara on
    its back allows derivatives (the one reference, Flickr 7555141102, is CC BY-ND), so
    this one is derived, not traced."""
    mask = [[c != "." for c in row] for row in stand[::-1]]
    h = len(stand)
    out = {k: (u, h - 1 - v) for k, (u, v) in feats.items() if k != "GROUND"}
    out["GROUND"] = (0, h)
    return model_bands(mask, light), out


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


def fetch(spec, d, name):
    os.makedirs(d, exist_ok=True)
    path = os.path.join(d, name + ".jpg")
    req = urllib.request.Request(spec["thumb"], headers={"User-Agent": "terminal-pet trace_capy.py"})
    with urllib.request.urlopen(req) as r, open(path, "wb") as f:
        f.write(r.read())
    return path


def print_template(name, spec, grid, feats):
    up = name.upper()
    print(f"// {name}: {spec['url']} ({spec['credit']})")
    print(f"const {up}: [&str; {len(grid)}] = [")
    for row in grid:
        print(f'    "{row}",')
    print("];")
    for k, (u, v) in feats.items():
        print(f"const {up}_{k}: (i32, i32) = ({u}, {v});")


def main(argv):
    names = list(PHOTOS) + ["back"]
    if len(argv) < 2 or argv[1] not in names:
        print(__doc__)
        print("templates:", ", ".join(names))
        print("SOURCES:")
        for k, v in PHOTOS.items():
            print(f"  {k}: {v['url']} ({v['credit']})")
        return 2
    name = argv[1]
    spec = PHOTOS["stand" if name == "back" else name]
    args = argv[2:]
    if args and args[0] == "--fetch":
        path = fetch(spec, args[1], "stand" if name == "back" else name)
        args = args[2:]
    else:
        path = args[0]
        args = args[1:]
    light = LIGHT
    if "--light" in args:
        light = tuple(float(x) for x in args[args.index("--light") + 1].split(","))
    raw, w, h = decode(path)
    if name == "back":
        grid, _, feats = trace_torso(spec, raw, w, h, light)
        grid, feats = on_back(grid, feats, light)
        spec = dict(spec, url=spec["url"] + " (flipped and relit)")
    elif spec.get("torso"):
        grid, _, feats = trace_torso(spec, raw, w, h, light)
    else:
        grid, _, feats = trace(spec, raw, w, h)
        if "--light" in args:
            grid = model_bands([[c != "." for c in row] for row in grid], light)
    if "--fit" in args:
        r2, l, c = fit_light(grid)
        print(f"// light fit: R^2 {r2:.3f}, LIGHT = {l}, FIT = {tuple(round(x, 2) for x in c)}")
        return 0
    print_template(name, spec, grid, feats)
    if "--ppm" in args:
        write_ppm(args[args.index("--ppm") + 1], grid)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
