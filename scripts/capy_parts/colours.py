"""The coat's colours as the pet shades them."""


BROWN, LIGHT, DARK = (0x8A, 0x5E, 0x44), (0xCA, 0x96, 0x72), (0x2C, 0x22, 0x1C)
NIGHT = (0x10, 0x10, 0x18)
BG = (0x10, 0x12, 0x18)


def lerp(start, end, frac):
    return tuple(round(x + (y - x) * frac) for x, y in zip(start, end))


def shade(colour, amount):
    return tuple(max(0, min(255, round(x * (1 + amount)))) for x in colour)


def dull(colour, amount):
    lum = 0.30 * colour[0] + 0.59 * colour[1] + 0.11 * colour[2]
    return lerp(colour, tuple(max(0, min(255, round(lum + tint))) for tint in (6, 0, -8)), amount)


BACK_DULL = 0.38
BACK_DARK = 0.48
LEG_DARK = 0.8
LIE_DRY = 0.35


def sandy(colour):
    lum = 0.30 * colour[0] + 0.59 * colour[1] + 0.11 * colour[2]
    grey_tone = tuple(max(0, min(255, round(lum + tint))) for tint in (10, 2, -14))
    return rshade(lerp(colour, grey_tone, 0.55), 0.7)


def lying_of(name):
    if name in ("lie", "tip", "side", "back", "kick", "tipback"):
        return 1.0
    if name in ("liechin", "roll_a", "roll_b", "roll_c", "roll_d", "roll_e", "roll_f"):
        return 1.0
    if len(name) == 6 and name[1:3] == "to" and name[4] == "q":
        amount = int(name[5]) / 8
        return (name[0] == "2") * (1 - amount) + (name[3] == "2") * amount
    return 0.0


def tones(coat=BROWN, light=LIGHT, dark=DARK, dry=0.0):
    table = [rshade(dull(lerp(coat, dark, 0.6), BACK_DULL), -0.25),
         dull(lerp(coat, dark, BACK_DARK), BACK_DULL), coat,
         lerp(coat, light, 0.55), lerp(light, (0xFF, 0xF6, 0xE8), 0.3)]
    table = [lerp(colour, sandy(colour), dry) for colour in table]
    leg = lerp(table[0], lerp(dark, NIGHT, 0.5), LEG_DARK)
    return table + [leg]


def rshade(colour, amount):
    return lerp(colour, (255, 255, 255), amount * 0.18) if amount >= 0 else lerp(colour, (0, 0, 0), -amount * 0.25)


def grey_of(colour):
    lum = 0.30 * colour[0] + 0.59 * colour[1] + 0.11 * colour[2]
    grey_tone = tuple(max(0, min(255, round(lum + tint))) for tint in MUZZLE_TINT)
    return lerp(colour, grey_tone, MUZZLE_MIX)


MUZZLE_TINT = (2, 0, -2)
MUZZLE_MIX = 0.35


def ramp(level, tone):
    keys = [(0.0, tone[5]), (1.0, tone[0]), (3.0, tone[1]), (5.0, tone[2]), (7.0, tone[3]),
            (9.0, tone[4])]
    level = min(max(level, 0.0), 9.0)
    for (low, ca), (high, cb) in zip(keys, keys[1:]):
        if level <= high:
            return lerp(ca, cb, (level - low) / (high - low))
    return keys[-1][1]
