#!/usr/bin/env python3
"""Cut the round-9 frames the round-12 panel calibrates on out of the round-9 GIFs.

    plans/r8/venv/bin/python -I scripts/capy_r9cut.py OUT_DIR

The round-9 recordings (plans/stills/capy-r9-*.gif, 960 x 440, the whole pane) show the
animal in its scene. Each animation's frames are cropped to the union of the animal's boxes
in them (the largest brown patch of each frame), so the animal does not jump between
frames, and written as OUT_DIR/<animation>-<i>.png for `capy_panel.sh --judge-dir`.
"""
import os
import sys

import numpy as np
from PIL import Image, ImageSequence
from scipy import ndimage

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# animation: (gif, [frame numbers]); picked from the GIFs' runs of identical poses
PICKS = {
    "seated": ("idle", [0]),
    "walk": ("walk", [5, 6, 7, 8, 9, 10, 11, 12]),
    "roll": ("roll", [21, 24, 26, 29]),
    "getup": ("walk", [0, 2, 3, 4, 5]),
    "liedown": ("idle", [0, 69, 70, 71, 72]),
    "situp": ("idle", [72, 106, 107, 108, 109]),
    "graze": ("graze", [7, 26]),
    "stretch": ("stretch", [5, 6, 12]),
    "nap": ("idle", [90]),
    "wade": ("soak", [0, 10, 20, 30]),
}
MARGIN = 20


def animal_box(fr):
    """Box of the largest brown patch (the animal) in a recorded frame."""
    a = np.asarray(fr).astype(int)
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    m = (r > g + 8) & (g > b) & (r - b > 35) & (r > 60) & ((g - b) <= 90)
    m[395:, :] = False  # the footer
    lab, n = ndimage.label(ndimage.binary_closing(m, iterations=3))
    sizes = ndimage.sum(np.ones_like(lab), lab, range(1, n + 1))
    ys, xs = np.nonzero(lab == 1 + int(np.argmax(sizes)))
    return xs.min(), ys.min(), xs.max() + 1, ys.max() + 1


def main(out):
    os.makedirs(out, exist_ok=True)
    gifs = {}
    for name, (gif, ks) in PICKS.items():
        if gif not in gifs:
            im = Image.open(os.path.join(ROOT, "plans", "stills", f"capy-r9-{gif}.gif"))
            gifs[gif] = [f.convert("RGB") for f in ImageSequence.Iterator(im)]
        frames = [gifs[gif][k] for k in ks]
        boxes = [animal_box(f) for f in frames]
        w, h = frames[0].size
        box = (max(0, min(b[0] for b in boxes) - MARGIN), max(0, min(b[1] for b in boxes) - MARGIN),
               min(w, max(b[2] for b in boxes) + MARGIN), min(395, max(b[3] for b in boxes) + MARGIN))
        for i, f in enumerate(frames):
            f.crop(box).save(os.path.join(out, f"{name}-{i}.png"))
        print(f"{name}: {len(frames)} frames from {gif}.gif {ks}, box {box}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
