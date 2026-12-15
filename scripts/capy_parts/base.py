"""The template grid, the light and the paths every capybara part shares."""
import numpy as np


TW, TH = 100, 93
SEAT_TOP = 16
TH_OUT = TH - SEAT_TOP
GROUND = 93.0
RU0, RW, RV0 = -64, 256, -48
RH = TH + 60 - RV0
SS = 4


def catmull(pts, n=10, closed=True):
    p = [np.array(q, float) for q in pts]
    m = len(p)
    out = []
    rng = range(m) if closed else range(m - 1)
    for i in rng:
        p0 = p[(i - 1) % m] if closed or i > 0 else p[0]
        p1, p2 = p[i], p[(i + 1) % m]
        p3 = p[(i + 2) % m] if closed or i + 2 < m else p[-1]
        for k in range(n):
            t = k / n
            t2, t3 = t * t, t * t * t
            out.append(0.5 * ((2 * p1) + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2
                              + (-p0 + 3 * p1 - 3 * p2 + p3) * t3))
    if not closed:
        out.append(p[-1])
    return [tuple(q) for q in out]


LIGHT_UP = 0.15
SHADE = 0.35


def light_of(up):
    return LIGHT_UP * np.clip(up, 0, 1) - SHADE * np.clip(-up, 0, 1)
