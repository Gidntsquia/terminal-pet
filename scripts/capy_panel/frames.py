"""Captured frames turned into the coded strips and photo sheets a judge sees."""
import os
import subprocess

from PIL import Image
from PIL import ImageOps

from common import ANIMS, COUNTS, FRAMES, NAMES, PANEL_DIR, PY, REF, ROOT, run


def frames_in(folder):
    out = {}
    for name in NAMES:
        fs = []
        i = 0
        while True:
            hit = [os.path.join(folder, f"{name}-{i}{ext}") for ext in (".ans", ".png")]
            hit = [found for found in hit if os.path.exists(found)]
            if not hit:
                break
            fs.append(hit[0])
            i += 1
        if fs:
            out[name] = fs
    return out


def capture(ans):
    os.makedirs(ans, exist_ok=True)
    for entry in os.listdir(ans):
        os.remove(os.path.join(ans, entry))
    env = dict(os.environ, CAPY_PANEL=ans, CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "2"))
    env.pop("CARGO_HOME", None)
    env.pop("CARGO_NET_OFFLINE", None)
    done = subprocess.run(["cargo", "test", "--lib", "dump_panel", "--", "--quiet"], cwd=ROOT,
                       env=env, text=True, capture_output=True)
    if done.returncode:
        return f"cargo test dump_panel failed: {(done.stderr or done.stdout)[-600:]}"
    got = frames_in(ans)
    for name, count in COUNTS.items():
        if len(got.get(name, [])) != count:
            return f"capture has {len(got.get(name, []))} {name} frames, not {count}"
    return None


def strip(out, title, files, code=None, cols=5, prefix=""):
    os.makedirs(os.path.dirname(out), exist_ok=True)
    cmd = [PY, "-I", FRAMES, "strip", out, title, "--cols", str(cols), "--prefix", prefix]
    if code:
        cmd += ["--code", code]
    run(cmd + files)


def fit(img, width, height):
    img = img.copy()
    img.thumbnail((width, height), Image.LANCZOS)
    return img


def photo_sheets():
    pd = os.path.join(PANEL_DIR, "photos")
    os.makedirs(pd, exist_ok=True)
    paths = {count: os.path.join(pd, f"{count}.png") for count in ("standing", "lying", "swimming", "sitting")}
    if all(os.path.exists(plate) for plate in paths.values()):
        return paths
    white = (255, 255, 255)
    standing = Image.open(os.path.join(REF, "standing_side.jpg")).convert("RGB").crop((1750, 2250, 5700, 4520))
    standing = fit(ImageOps.mirror(standing), 1480, 900)
    plates = []
    for count in (1, 3, 5, 7):
        im = Image.open(os.path.join(REF, f"plate746-{count}.jpg")).convert("RGB")
        im = im.crop((int(im.width * 0.08), int(im.height * 0.04), im.width, int(im.height * 0.96)))
        plates.append(fit(ImageOps.mirror(im), 362, 320))
    ph = max(plate.height for plate in plates)
    sheet = Image.new("RGB", (1500, standing.height + ph + 30), white)
    sheet.paste(standing, ((1500 - standing.width) // 2, 10))
    for i, plate in enumerate(plates):
        sheet.paste(plate, (10 + i * 372, standing.height + 20))
    sheet.save(paths["standing"])
    kil = Image.open(os.path.join(REF, "kilby.jpg")).convert("RGB").crop((950, 450, 4600, 2600))
    kil = fit(kil, 1400, 820)
    slp = fit(Image.open(os.path.join(REF, "sleeping.jpg")).convert("RGB"), 1400, 640)
    sheet = Image.new("RGB", (1420, kil.height + slp.height + 30), white)
    sheet.paste(kil, ((1420 - kil.width) // 2, 10))
    sheet.paste(slp, ((1420 - slp.width) // 2, kil.height + 20))
    sheet.save(paths["lying"])
    swim = Image.open(os.path.join(REF, "055.jpg")).convert("RGB").crop((600, 1300, 6400, 4000))
    fit(ImageOps.mirror(swim), 1400, 700).save(paths["swimming"])
    sit = Image.open(os.path.join(REF, "sitting_sideways.jpg")).convert("RGB").crop((180, 50, 820, 620))
    sit = ImageOps.mirror(sit)
    sit.resize((sit.width * 2, sit.height * 2), Image.LANCZOS).save(paths["sitting"])
    return paths


def new_code(rng, used):
    while True:
        code = "".join(rng.choice("ABCDEFGHJKLMNPQRSTUVWXYZ") for _ in range(4))
        if code not in used:
            used.add(code)
            return code


def pictures(frames, jd, blind_i, rng):
    os.makedirs(jd, exist_ok=True)
    used = set()
    walk = frames["walk"]
    code = new_code(rng, used)
    out = [(None, os.path.join(jd, "blind.png"), code)]
    run([PY, "-I", FRAMES, "frame", walk[blind_i % len(walk)], out[0][1], code])
    for name, _, cols, _, _ in ANIMS:
        if name not in frames:
            continue
        code = new_code(rng, used)
        path = os.path.join(jd, f"{name}.png")
        strip(path, " ", frames[name], code, cols)
        out.append((name, path, code))
    return out
