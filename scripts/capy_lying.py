#!/usr/bin/env python3
"""Edit the lying template (TPL="3, 3, 0" in the environment edits the soaking one) (key (2, 2, 0, ...)) of src/capybara_frames.rs in place.

    capy_lying.py OP [args]     OP: shorten K | tall_head C0 C1 DROP | raise_nose ...
Each round of the round-9 lying loop is one call, committed before the judge runs.
"""
import os
import re
import sys

PATH = "src/capybara_frames.rs"
text = open(PATH).read()
m = re.search(r"(Tpl \{ key: \(" + os.environ.get("TPL", "2, 2, 0") + r", -1, 0, false, false, false\)[^\n]*rows: &\[\n)((?:        \"[^\n]*\",\n)+)", text)
head, body = m.group(1), m.group(2)
rows = [r.strip().rstrip(",").strip('"') for r in body.splitlines()]
W = max(len(r) for r in rows)
rows = [r.ljust(W, ".") for r in rows]


def put(new):
    out = "".join(f'        "{r}",\n' for r in new)
    open(PATH, "w").write(text[:m.start(2)] + out + text[m.end(2):])


op = sys.argv[1]
args = [int(a) if a.lstrip('-').isdigit() else 0 for a in sys.argv[2:]]
if op == "shorten":  # drop every K-th column from column C0 on (a shorter barrel)
    k, c0 = args
    put(["".join(ch for i, ch in enumerate(r) if i < c0 or (i - c0) % k != k - 1) for r in rows])
elif op == "tone":  # tones in A (digits, e.g. 123) -> B in columns c0..c1, rows r0..r1
    a, b, c0, c1, r0, r1 = sys.argv[2], sys.argv[3], *args[2:]
    put([(r[:c0] + "".join(b if ch in a else ch for ch in r[c0:c1]) + r[c1:]) if r0 <= j < r1 else r
         for j, r in enumerate(rows)])
elif op == "poly":  # fill empty pixels inside the polygon X1 Y1 X2 Y2 ... with tone T (last arg)
    tone, pts = str(args[-1]), list(zip(args[0:-1:2], args[1:-1:2]))

    def inside(x, y):
        c = False
        for (x1, y1), (x2, y2) in zip(pts, pts[1:] + pts[:1]):
            if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
                c = not c
        return c

    if tone == "0":  # erase
        put(["".join("." if inside(i + 0.5, j + 0.5) else ch for i, ch in enumerate(r))
             for j, r in enumerate(rows)])
    else:
        put(["".join(tone if ch == "." and inside(i + 0.5, j + 0.5) else ch for i, ch in enumerate(r))
             for j, r in enumerate(rows)])
else:
    sys.exit("unknown op")
