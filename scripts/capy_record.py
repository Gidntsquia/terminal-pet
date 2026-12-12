#!/usr/bin/env python3
"""Record the capybara's live motion: every 62 ms frame of each animation, as it really runs.

One process and one tmux control client: the pet runs in a 96x22 pane of its own tmux
server (socket `capyrec-<pid>`), and this script asks that one client for the pane's
contents every 62 ms (the game's tick), so the sheets show the real timing: how long each
frame stays, where the body is when the legs change, the in-betweens of every pose change.

Usage (python with Pillow, e.g. plans/r8/venv/bin/python -I):
  capy_record.py [animation ...] [--out DIR] [--size WxH] [--bin PATH] [--breed NAME]
                 [--window A B] [--full] [--ansi DIR]
Animations (all when none is named): walk, getup, liedown, situp, nap, graze, stretch,
soak, roll. Writes DIR/capy-motion-<animation>.png (default plans/stills): the frames in
reading order, each with its time in seconds since the pet started; a frame the same as the
one before is dimmed, so held frames and frame changes are told apart at a glance.
`--window A B` records seconds A..B instead of the animation's own window; `--full` keeps
the whole pane (default: the bank, or the pool too for soak); `--ansi DIR` also keeps the
raw captures.
"""
import os
import re
import subprocess
import sys
import time

from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ansi2png  # noqa: E402

TICK = 0.062
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# animation: (CAPY_IDLE, [(seconds, key)], window start, window end, whole pane width)
ANIMS = {
    "walk": ("walk", [], 0.9, 9.5, False),
    "getup": ("stretch", [], 0.9, 2.2, False),
    "liedown": ("lie", [], 0.9, 2.4, False),
    "situp": ("lie", [], 9.0, 10.8, False),
    "lie": ("lie", [], 2.0, 9.0, False),
    "nap": ("nap", [], 0.9, 6.0, False),
    "graze": ("graze", [], 0.9, 8.0, False),
    "stretch": ("stretch", [], 0.9, 5.0, False),
    "soak": ("soak", [], 9.5, 16.5, True),
    "roll": (None, [(1.5, "Space")], 1.4, 9.0, False),
}


class Client:
    """A tmux control-mode client: commands in, `%begin`..`%end` blocks out."""

    def __init__(self, sock, size, cmd):
        w, h = size
        self.sock = sock
        self.p = subprocess.Popen(
            ["tmux", "-L", sock, "-f", "/dev/null", "-C", "new-session", "-x", str(w),
             "-y", str(h), cmd],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.block()  # the new-session reply
        self.run(f"refresh-client -C {w}x{h}")
        self.run("refresh-client -f no-output")

    def block(self):
        out, on = [], False
        while True:
            line = self.p.stdout.readline()
            if not line:
                raise RuntimeError("tmux control client closed")
            line = line.decode("utf-8", "replace").rstrip("\n")
            if line.startswith("%begin"):
                on, out = True, []
            elif line.startswith(("%end", "%error")) and on:
                return out
            elif on:
                out.append(line)

    def run(self, cmd):
        self.p.stdin.write((cmd + "\n").encode())
        self.p.stdin.flush()
        return self.block()

    def close(self):
        try:
            self.run("kill-server")
        except Exception:
            pass
        try:
            self.p.stdin.close()
            self.p.wait(timeout=3)
        except Exception:
            self.p.kill()
        path = f"/tmp/tmux-{os.getuid()}/{self.sock}"
        if os.path.exists(path):
            os.remove(path)


def record(name, size, binary, breed, window):
    idle, keys, a, b, _ = ANIMS[name]
    if window:
        a, b = window
    env = f"CAPY_IDLE={idle} " if idle else ""
    cmd = f"{env}{binary} --pet capybara --solo --seed 7 --breed {breed}"
    cl = Client(f"capyrec-{os.getpid()}", size, cmd)
    frames = []
    try:
        t0 = time.monotonic()
        keys = sorted(keys)
        n = 0
        while True:
            due = t0 + n * TICK
            now = time.monotonic()
            if now < due:
                time.sleep(due - now)
            t = time.monotonic() - t0
            if t > b:
                break
            while keys and keys[0][0] <= t:
                cl.run(f"send-keys {keys.pop(0)[1]}")
            if t >= a:
                frames.append((t, cl.run("capture-pane -e -p")))
            n += 1
    finally:
        cl.close()
    return frames


SGR = re.compile(r"\x1b\[([0-9;]*)m")


def render(lines, cols):
    """One capture as an image (ansi2png's drawing, at the pane's own width)."""
    img = Image.new("RGB", (cols * ansi2png.CW, len(lines) * ansi2png.CH), ansi2png.BG)
    d = ImageDraw.Draw(img)
    font = ImageFont.truetype(ansi2png.FONT, 16)
    cw, ch_ = ansi2png.CW, ansi2png.CH
    for y, line in enumerate(lines):
        fg, bg, x, pos = ansi2png.FG, None, 0, 0
        while pos < len(line):
            m = SGR.match(line, pos)
            if m:
                p = [int(v) if v else 0 for v in m.group(1).split(";")]
                i = 0
                while i < len(p):
                    if p[i] == 0:
                        fg, bg = ansi2png.FG, None
                    elif p[i] == 39:
                        fg = ansi2png.FG
                    elif p[i] == 49:
                        bg = None
                    elif p[i] in (38, 48) and i + 4 < len(p) and p[i + 1] == 2:
                        c = tuple(p[i + 2:i + 5])
                        if p[i] == 38:
                            fg = c
                        else:
                            bg = c
                        i += 4
                    i += 1
                pos = m.end()
                continue
            c = line[pos]
            pos += 1
            if c == "\x1b":
                continue
            if bg:
                d.rectangle([x * cw, y * ch_, (x + 1) * cw - 1, (y + 1) * ch_ - 1], fill=bg)
            if c != " " and not ansi2png.blocks(d, c, x, y, fg):
                d.text((x * cw, y * ch_), c, font=font, fill=fg)
            x += 1
    return img


def sheet(name, frames, size, full, out):
    w, h = size
    wide = full or ANIMS[name][4]
    # the bank right of the pool, without the key hints' row and the sky's top rows
    x0 = 0 if wide else int(w * 0.25)
    y0, y1 = 2, h - 2
    scale = 0.5
    cw, ch_ = ansi2png.CW, ansi2png.CH
    fw, fh = int((w - x0) * cw * scale), int((y1 - y0) * ch_ * scale)
    per = max(1, min(len(frames), 1900 // (fw + 4)))
    rows = (len(frames) + per - 1) // per
    lab = 14
    img = Image.new("RGB", (per * (fw + 4) + 4, rows * (fh + lab + 4) + 22), (0x20, 0x22, 0x28))
    d = ImageDraw.Draw(img)
    font = ImageFont.truetype(ansi2png.FONT, 11)
    changes, prev = 0, None
    for i, (t, lines) in enumerate(frames):
        body = [SGR.sub("", l)[x0:] for l in lines[y0:y1]]
        same = body == prev
        changes += 0 if same or prev is None else 1
        prev = body
        im = render(lines, w).crop((x0 * cw, y0 * ch_, w * cw, y1 * ch_)).resize((fw, fh), Image.LANCZOS)
        x, y = 4 + (i % per) * (fw + 4), 22 + (i // per) * (fh + lab + 4)
        img.paste(im, (x, y + lab))
        d.text((x, y), f"{t:6.2f}s" + ("" if same else "  *"), font=font,
               fill=(0x80, 0x80, 0x80) if same else (0xF0, 0xD0, 0x60))
    span = frames[-1][0] - frames[0][0] if len(frames) > 1 else 0.0
    d.text((4, 4), f"{name}  {w}x{h}  {len(frames)} frames every {int(TICK * 1000)} ms, "
           f"{frames[0][0]:.2f}-{frames[-1][0]:.2f} s; * = the drawing changed "
           f"({changes} changes, {changes / span if span else 0:.1f}/s)",
           font=font, fill=(0xE0, 0xE0, 0xE0))
    os.makedirs(out, exist_ok=True)
    path = os.path.join(out, f"capy-motion-{name}.png")
    img.save(path)
    return path, changes, span


def main(argv):
    names, out, size, full, window, ansi = [], os.path.join(ROOT, "plans", "stills"), (96, 22), False, None, None
    binary, breed = os.path.join(ROOT, "target", "release", "terminal-pet"), "brown"
    i = 0
    while i < len(argv):
        a = argv[i]
        if a == "--out":
            out, i = argv[i + 1], i + 1
        elif a == "--size":
            size, i = tuple(int(v) for v in argv[i + 1].split("x")), i + 1
        elif a == "--bin":
            binary, i = argv[i + 1], i + 1
        elif a == "--breed":
            breed, i = argv[i + 1], i + 1
        elif a == "--ansi":
            ansi, i = argv[i + 1], i + 1
        elif a == "--window":
            window, i = (float(argv[i + 1]), float(argv[i + 2])), i + 2
        elif a == "--full":
            full = True
        elif a in ANIMS:
            names.append(a)
        else:
            sys.exit(f"unknown argument {a}; animations: {', '.join(ANIMS)}")
        i += 1
    for name in names or list(ANIMS):
        frames = record(name, size, binary, breed, window)
        if not frames:
            sys.exit(f"{name}: no frames captured")
        if ansi:
            os.makedirs(ansi, exist_ok=True)
            for t, lines in frames:
                with open(os.path.join(ansi, f"{name}-{t:07.3f}.ans"), "w", encoding="utf-8") as f:
                    f.write("\n".join(lines) + "\n")
        path, changes, span = sheet(name, frames, size, full, out)
        gaps = [b[0] - a[0] for a, b in zip(frames, frames[1:])]
        print(f"{name}: {len(frames)} frames over {span:.2f} s (longest gap "
              f"{max(gaps, default=0) * 1000:.0f} ms), {changes} changes -> {path}")


if __name__ == "__main__":
    main(sys.argv[1:])
