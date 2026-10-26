#!/usr/bin/env python3
"""Draw the standing capybara's torso (round 7) from hand-placed outline points.

    python3 -I scripts/capy_stand.py     # prints the Rust rows for STAND in src/capybara_art.rs

The outline is a closed Catmull-Rom curve through the points below (template pixels, snout
side at column 0, the seated head is pasted at the neck by the renderer); the tones come
from the same light model as `trace_capy.py`, so it is lit like the seated photo. The
shape follows the standing side-view photo (Giles Laurent, CC BY-SA 4.0, see trace_capy.py):
a deep barrel, a back that runs level from crown to rump, a rounded rump, a deep chest.
"""
import importlib.util
import math
import os
import sys

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("trace_capy", os.path.join(here, "trace_capy.py"))
tc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tc)

PTS = [
    (3, 24), (9, 15), (22, 9), (36, 5), (50, 1), (61, 0), (72, 5), (79, 18), (82, 34),
    (78, 50), (70, 62), (56, 69), (38, 70), (22, 68), (9, 60), (3, 48), (1, 36),
]
W, H = 83, 71


def curve(pts, n=24):
    out = []
    m = len(pts)
    for i in range(m):
        p0, p1, p2, p3 = (pts[(i + k) % m] for k in (-1, 0, 1, 2))
        for j in range(n):
            t = j / n
            out.append(tuple(
                0.5 * (2 * p1[c] + (-p0[c] + p2[c]) * t
                       + (2 * p0[c] - 5 * p1[c] + 4 * p2[c] - p3[c]) * t * t
                       + (-p0[c] + 3 * p1[c] - 3 * p2[c] + p3[c]) * t ** 3) for c in (0, 1)))
    return out


def main():
    poly = curve(PTS)
    mask = [[tc.inside(poly, x + 0.5, y + 0.5) for x in range(W)] for y in range(H)]
    for row in tc.model_bands(mask):
        print(f'    "{row}",')


main()
