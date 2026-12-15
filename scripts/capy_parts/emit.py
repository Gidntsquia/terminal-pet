"""Writing the templates to src/capybara_frames.rs."""
import math
import os
import re
import sys

import numpy as np

from base import RU0, RV0, SEAT_TOP, TH, TH_OUT, TW
from head import (
    CHEEK_AT, EAR_AT, EAR_Z, EYE, HEAD_AXIS_V, HEAD_LEN, HEAD_PIVOT, JAW, MOUTH_AT, MUZZLE,
    NOSTRIL,
)
from drawing import head_slices, render
from poses import (
    SIL_STEPS, SOAK_NOSE, STRIDE, WADE_TWEEN, WALK_N, change_shift, changes, poses, tweens,
)


ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
FRAMES = os.path.join(ROOT, "src", "capybara_frames.rs")


def band_ch(band, grey):
    return "." if band < 0 else (chr(ord("a") + int(band)) if grey else str(band))


def rows_of(px, gm):
    ys, xs = np.nonzero(px >= 0)
    y0, y1, x0, x1 = ys.min(), ys.max(), xs.min(), xs.max()
    rows = ["".join(band_ch(band, grey) for band, grey in zip(px[y, x0:x1 + 1], gm[y, x0:x1 + 1]))
            for y in range(y0, y1 + 1)]
    return int(x0 + RU0), int(y0 + RV0), rows


def rs_key(key):
    return "(" + ", ".join(str(x).lower() for x in key) + ")"


def emit():
    out = []
    frames = {}
    greys = {}
    for pose in poses() + changes() + tweens():
        px, hp, gm = render(pose, grey=True)
        frames[pose.name] = (px, hp)
        greys[pose.name] = gm
        if pose.name == "seated":
            continue
        u0, v0, rows = rows_of(px, gm)
        du = change_shift(pose)
        u0 += du
        v0 -= SEAT_TOP
        assert -48 <= v0 and v0 + len(rows) <= TH_OUT + 60, (pose.name, v0, len(rows))
        hp = (hp[0], hp[1], hp[2], hp[3] + du, hp[4] - SEAT_TOP, hp[5])
        turn = ", ".join("PI" if abs(float(x) - math.pi) < 5e-4 else f"{float(x):.3f}"
                      for x in hp)
        body = "\n".join(f'        "{quoted}",' for quoted in rows)
        out.append((pose.key, f"    Tpl {{ key: {rs_key(pose.key)}, head: ({turn}), u0: {u0}, v0: {v0}, "
                    f"rows: &[\n{body}\n    ] }},"))
    out.sort(key=lambda entry: entry[0])
    spx, shp = frames["seated"]
    grid = spx[-RV0 + SEAT_TOP:-RV0 + TH, -RU0:-RU0 + TW]
    ggrid = greys["seated"][-RV0 + SEAT_TOP:-RV0 + TH, -RU0:-RU0 + TW]
    lost = (spx >= 0).sum() - (grid >= 0).sum()
    if lost:
        print(f"warning: {lost} seated pixels fall outside the {TW} x {TH_OUT} grid",
              file=sys.stderr)
    used = np.nonzero((grid >= 0).any(axis=0))[0]
    grid, ggrid = grid[:, :used[-1] + 2], ggrid[:, :used[-1] + 2]
    gw = grid.shape[1]
    seated_rows = ["".join(band_ch(band, grey) for band, grey in zip(row, grow)) for row, grow in zip(grid, ggrid)]
    top = [int(np.nonzero(grid[:, leg_row] >= 0)[0][0]) if (grid[:, leg_row] >= 0).any() else TH_OUT
           for leg_row in range(gw)]
    back = [leg_row for leg_row in range(HEAD_LEN + 4, gw) if top[leg_row] < TH_OUT - 12]
    breath = (back[0], back[0] + (back[-1] - back[0]) * 3 // 4)
    rump_u = back[0] + (back[-1] - back[0]) * 3 // 4
    legs = [leg_row for leg_row in range(gw) if (grid[TH_OUT - 8, leg_row] >= 0)]
    runs = []
    for leg_row in legs:
        if runs and leg_row == runs[-1][1] + 1:
            runs[-1][1] = leg_row
        else:
            runs.append([leg_row, leg_row])
    leg_a = tuple(runs[0]) if runs else (31, 42)
    leg_b = tuple(runs[-1]) if len(runs) > 1 else (46, 62)
    def tops(px):
        tops = {}
        for column in range(px.shape[1]):
            col = np.nonzero(px[:, column] >= 0)[0]
            if len(col):
                tops[RU0 + column] = TH - (RV0 + int(col[0]))
        return tops
    st, so = tops(frames["stand"][0]), tops(frames["soak"][0])
    both = sorted(set(st) & set(so))
    settle = []
    for leg_row in range(0, max(st) + 1):
        near = min(both, key=lambda band: abs(band - leg_row))
        settle.append(float(st[near] - so[near]))
    settle = [sum(settle[max(0, i - 2):i + 3]) / len(settle[max(0, i - 2):i + 3])
              for i in range(len(settle))]
    def pack(items, width=100):
        lines, line = [], "   "
        for it in items:
            if len(line) + len(it) + 2 >= width:
                lines.append(line)
                line = "   "
            line += " " + it + ","
        return lines + [line]

    slices = head_slices()
    consts = f"""
/// The seated capybara (the parts sitting upright, the head at home): `TH` rows of `TW`
/// pixels, the ear tip on row 0 and the feet on row `TH - 1`, the snout in column 0.
pub const SEATED: [&str; {TH_OUT}] = [
{chr(10).join(f'    "{quoted}",' for quoted in seated_rows)}
];
/// The head's pivot (head pixels): the back of the skull where it meets the chest.
pub const HEAD_PIVOT: (i32, i32) = {HEAD_PIVOT};
/// The head as a solid, for a head rolled over with the body: per head column from
/// `HEAD_SLICE0`, its top and bottom rows and its widest half-width across (pixels). It
/// rolls about row `HEAD_AXIS_V`; the ears stand `EAR_Z` out to either side.
pub const HEAD_SLICE0: i32 = {slices[0][0]};
pub const HEAD_SLICES: [(f32, f32, f32); {len(slices)}] = [
{chr(10).join(f'    ({crown:.2f}, {b_:.2f}, {half_w:.2f}),' for _, crown, b_, half_w in slices)}
];
pub const HEAD_AXIS_V: f32 = {HEAD_AXIS_V:.2f};
pub const EAR_Z: f32 = {EAR_Z:.2f};
/// Face features (head pixels): eye, nostril, the dark inside of the ear, cheek, mouth.
pub const EYE: (i32, i32) = {EYE};
pub const NOSTRIL: (i32, i32) = {NOSTRIL};
pub const EAR_AT: (i32, i32) = {EAR_AT};
pub const CHEEK_AT: (i32, i32) = {CHEEK_AT};
pub const MOUTH_AT: (i32, i32) = {MOUTH_AT};
/// The head: columns `0..HEAD_LEN` from the snout, rows down to `JAW`; `MUZZLE` columns
/// of muzzle.
pub const HEAD_LEN: i32 = {HEAD_LEN};
pub const JAW: i32 = {JAW};
pub const MUZZLE: i32 = {MUZZLE};
/// Seated: the back's columns that rise when it breathes in, above row `BREATH_V`.
pub const BREATH_U: (i32, i32) = {breath};
pub const BREATH_V: i32 = {TH_OUT - 30};
/// Seated: the top of the rump, where the bird perches.
pub const RUMP_AT: (i32, i32) = ({rump_u}, {top[rump_u]});
/// Seated: the front leg and the hind foot (columns) and the row they start on.
pub const LEG_A: (i32, i32) = {leg_a};
pub const LEG_B: (i32, i32) = {leg_b};
pub const LEG_ROW: i32 = {TH_OUT - 12};
/// Wading: per template column from the snout, pixels the standing body's top is above
/// the swimming one's back line (each column settles down by that much).
pub const WADE_SETTLE: [f32; {len(settle)}] = [
{chr(10).join(pack(f"{x:.1f}" for x in settle))}
];
/// Template pixels the swimming capybara's nostril is above the water (the water at the
/// mouth line; the settling head stops there).
pub const SOAK_NOSE: f32 = {SOAK_NOSE:.1f};
/// Template pixels the body moves on over one stride, `WALK_N` walk frames (feet planted,
/// not sliding).
pub const STRIDE: f32 = {STRIDE:.2};
pub const WALK_N: i32 = {WALK_N};
/// In-between frames per change of silhouette (the key's step runs 1 to this).
pub const SIL_STEPS: u8 = {SIL_STEPS};
/// How far from standing to swimming the two wading in-betweens are.
pub const WADE_TWEEN: (f32, f32) = {WADE_TWEEN};
"""
    head = """//! The capybara's drawn frames, all generated by `scripts/capy_parts`: one
//! capybara defined once as parts (a barrel that bends and rolls, a box head, four legs
//! with feet) with one band map, posed into every frame. Do not edit by hand: change the
//! parts or a pose there and run
//! `plans/r8/venv/bin/python -I scripts/capy_parts splice`.
//!
//! Each template is a block of fur-tone rows (`0`-`9` dark to light, the same bands as
//! letters `a`-`j` on the grey muzzle, `.` for none) in the seated grid's pixels (ground on row `TH - 1`), at columns `u0..` and rows `v0..`, with
//! where the head went (turn, squash, flip, pivot x, y, roll) so the eye, ear and nostril
//! land on it. The key is (from, to, step, walk frame or -1, stretch quarters, kick, head
//! down thirds, chin up); the step counts sixths of a change of silhouette, or the roll's
//! frames (lie to back 1-5, back to its kick 1, back to lie 1-3). Nothing is blended at run time: the sprite shows one of these.

use std::f32::consts::PI;

/// One drawn frame.
pub struct Tpl {
    pub key: (u8, u8, u8, i8, u8, bool, u8, bool),
    pub head: (f32, f32, f32, f32, f32, f32),
    pub u0: i32,
    pub v0: i32,
    pub rows: &'static [&'static str],
}

#[rustfmt::skip]
pub static TEMPLATES: &[Tpl] = &[
"""
    text = head + "\n".join(entry for _, entry in out) + "\n];\n" + "\n#[rustfmt::skip]" + consts
    imp = "use std::f32::consts::PI;\n\n"
    if not re.search(r"\bPI\b", text.replace(imp, "")):
        text = text.replace(imp, "")
    with open(FRAMES, "w") as out_file:
        out_file.write(text)
    print(f"wrote {FRAMES}: {len(out)} templates + SEATED", file=sys.stderr)
