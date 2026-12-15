#!/usr/bin/env python3
"""Cut the frames the panel calibrates on out of the recorded GIFs of a rejected drawing."""
import argparse
import os

import numpy as np
from PIL import Image, ImageSequence
from scipy import ndimage

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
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
FOOTER_TOP = 395


def animal_box(frame):
    pixels = np.asarray(frame).astype(int)
    red, green, blue = pixels[..., 0], pixels[..., 1], pixels[..., 2]
    brown = ((red > green + 8) & (green > blue) & (red - blue > 35) & (red > 60)
             & ((green - blue) <= 90))
    brown[FOOTER_TOP:, :] = False
    labels, count = ndimage.label(ndimage.binary_closing(brown, iterations=3))
    sizes = ndimage.sum(np.ones_like(labels), labels, range(1, count + 1))
    ys, xs = np.nonzero(labels == 1 + int(np.argmax(sizes)))
    return xs.min(), ys.min(), xs.max() + 1, ys.max() + 1


def gif_frames(gif):
    path = os.path.join(ROOT, "plans", "stills", f"capy-r9-{gif}.gif")
    with Image.open(path) as recording:
        return [frame.convert("RGB") for frame in ImageSequence.Iterator(recording)]


def shared_box(frames):
    boxes = [animal_box(frame) for frame in frames]
    width, _ = frames[0].size
    return (max(0, min(box[0] for box in boxes) - MARGIN),
            max(0, min(box[1] for box in boxes) - MARGIN),
            min(width, max(box[2] for box in boxes) + MARGIN),
            min(FOOTER_TOP, max(box[3] for box in boxes) + MARGIN))


def main():
    parser = argparse.ArgumentParser(
        description=__doc__,
        epilog="Each animation's frames are cropped to one box around the animal, so it does "
               "not jump between frames, and written as OUT_DIR/<animation>-<i>.png.")
    parser.add_argument("out_dir", metavar="OUT_DIR")
    out_dir = parser.parse_args().out_dir
    os.makedirs(out_dir, exist_ok=True)
    recordings = {}
    for name, (gif, picks) in PICKS.items():
        if gif not in recordings:
            recordings[gif] = gif_frames(gif)
        frames = [recordings[gif][pick] for pick in picks]
        box = shared_box(frames)
        for i, frame in enumerate(frames):
            frame.crop(box).save(os.path.join(out_dir, f"{name}-{i}.png"))
        print(f"{name}: {len(frames)} frames from {gif}.gif {picks}, box {box}")


if __name__ == "__main__":
    main()
