"""The coat's colours as the pet shades them."""


BROWN, LIGHT, DARK = (0x8A, 0x5E, 0x44), (0xCA, 0x96, 0x72), (0x2C, 0x22, 0x1C)
NIGHT = (0x10, 0x10, 0x18)
BG = (0x10, 0x12, 0x18)


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def shade(c, k):
    return tuple(max(0, min(255, round(x * (1 + k)))) for x in c)


def dull(c, k):
    lum = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2]
    return lerp(c, tuple(max(0, min(255, round(lum + d))) for d in (6, 0, -8)), k)


BACK_DULL = 0.38
BACK_DARK = 0.48
LEG_DARK = 0.8
LIE_DRY = 0.35


def sandy(c):
    lum = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2]
    g = tuple(max(0, min(255, round(lum + d))) for d in (10, 2, -14))
    return rshade(lerp(c, g, 0.55), 0.7)


def lying_of(name):
    if name in ("lie", "tip", "side", "back", "kick", "tipback"):
        return 1.0
    if name in ("liechin", "roll_a", "roll_b", "roll_c", "roll_d", "roll_e", "roll_f"):
        return 1.0
    if len(name) == 6 and name[1:3] == "to" and name[4] == "q":
        k = int(name[5]) / 8
        return (name[0] == "2") * (1 - k) + (name[3] == "2") * k
    return 0.0


def tones(coat=BROWN, light=LIGHT, dark=DARK, dry=0.0):
    t = [rshade(dull(lerp(coat, dark, 0.6), BACK_DULL), -0.25),
         dull(lerp(coat, dark, BACK_DARK), BACK_DULL), coat,
         lerp(coat, light, 0.55), lerp(light, (0xFF, 0xF6, 0xE8), 0.3)]
    t = [lerp(c, sandy(c), dry) for c in t]
    leg = lerp(t[0], lerp(dark, NIGHT, 0.5), LEG_DARK)
    return t + [leg]


def rshade(c, k):
    return lerp(c, (255, 255, 255), k * 0.18) if k >= 0 else lerp(c, (0, 0, 0), -k * 0.25)


def grey_of(c):
    lum = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2]
    g = tuple(max(0, min(255, round(lum + d))) for d in MUZZLE_TINT)
    return lerp(c, g, MUZZLE_MIX)


MUZZLE_TINT = (2, 0, -2)
MUZZLE_MIX = 0.35


def ramp(m, tone):
    keys = [(0.0, tone[5]), (1.0, tone[0]), (3.0, tone[1]), (5.0, tone[2]), (7.0, tone[3]),
            (9.0, tone[4])]
    m = min(max(m, 0.0), 9.0)
    for (a, ca), (b, cb) in zip(keys, keys[1:]):
        if m <= b:
            return lerp(ca, cb, (m - a) / (b - a))
    return keys[-1][1]
