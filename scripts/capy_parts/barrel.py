"""The barrel: the body's top and bottom lines and its width along the spine."""
from collections import namedtuple
from functools import cache

from PIL import Image
from PIL import ImageDraw
import numpy as np

from base import catmull


SPINE_V = 48.0
BARREL_U0 = 28.0
BARREL_TOP = [
    (28, 44), (28.4, 38), (29.8, 34.0), (32, 32.0), (36, 31.2), (42, 31.0), (48, 30.3),
    (54, 29.0), (60, 27.3), (66, 25.2), (72, 23.4), (78, 22.0), (84, 21.0), (90, 20.4),
    (96, 20.4), (102, 21.2), (108, 23.0), (113, 25.4), (117.5, 28.4), (121.5, 31.8),
    (124.5, 35.6), (126.8, 40.2), (128.0, 45.2), (128.4, 49.6), (128.2, 52.6),
]
BARREL_BOT = [
    (28, 46), (28.6, 51), (29.6, 54.0), (31.2, 55.6), (33.5, 56.8), (36.5, 58.6), (40.0, 61.6),
    (44.0, 65.2), (48.0, 67.8), (54, 70.0), (62, 71.0), (70, 71.3), (78, 70.8), (86, 69.4),
    (93, 67.6), (99, 65.6), (104.5, 63.4), (109.5, 61.6), (114.5, 59.8), (119.5, 58.0),
    (123.5, 55.8), (126.5, 54.0), (128.2, 52.6),
]
WIDE = 0.9
WIDE_K = [(0.0, 0.84), (12.0, 0.9), (26.0, 0.99), (42.0, 1.08), (64.0, 1.08), (84.0, 1.0),
          (100.0, 0.95)]
BARREL_LEN = 100.45
Profile = namedtuple("Profile", "along top bot")


@cache
def profile():
    outline = catmull(BARREL_TOP, closed=False) + catmull(BARREL_BOT[::-1], closed=False)
    scale = 10
    u0, u1 = BARREL_U0, max(horiz for horiz, _ in BARREL_TOP)
    width = int((u1 - u0) * scale) + 4
    img = Image.new("L", (width, 100 * scale), 0)
    ImageDraw.Draw(img).polygon([((horiz - u0) * scale, vert * scale) for horiz, vert in outline], fill=255)
    mask = np.array(img) > 127
    along, top, bot = [], [], []
    for x in range(width):
        col = np.nonzero(mask[:, x])[0]
        if len(col):
            along.append((x + 0.5) / scale)
            top.append(col[0] / scale)
            bot.append((col[-1] + 1) / scale)
    assert along[-1] == BARREL_LEN, along[-1]
    return Profile(np.array(along), np.array(top), np.array(bot))
