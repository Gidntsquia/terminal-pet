"""The template grid, the light and the paths every capybara part shares."""
import numpy as np


TW, TH = 100, 93
SEAT_TOP = 16
TH_OUT = TH - SEAT_TOP
GROUND = 93.0
RU0, RW, RV0 = -64, 256, -48
RH = TH + 60 - RV0
SS = 4


def catmull(pts, steps=10, closed=True):
    points = [np.array(point, float) for point in pts]
    count = len(points)
    out = []
    rng = range(count) if closed else range(count - 1)
    for i in rng:
        p0 = points[(i - 1) % count] if closed or i > 0 else points[0]
        p1, p2 = points[i], points[(i + 1) % count]
        p3 = points[(i + 2) % count] if closed or i + 2 < count else points[-1]
        for step in range(steps):
            frac = step / steps
            t2, t3 = frac * frac, frac * frac * frac
            out.append(0.5 * ((2 * p1) + (-p0 + p2) * frac + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2
                              + (-p0 + 3 * p1 - 3 * p2 + p3) * t3))
    if not closed:
        out.append(points[-1])
    return [tuple(point) for point in out]


LIGHT_UP = 0.15
SHADE = 0.35


def light_of(up):
    return LIGHT_UP * np.clip(up, 0, 1) - SHADE * np.clip(-up, 0, 1)
