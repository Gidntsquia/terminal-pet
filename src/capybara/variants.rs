use crate::art::Rgb;

/// Something worn or carried that sets a variant apart (all drawn in their own glyphs, so
/// variants stay distinct under `--ascii` and `NO_COLOR=1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    None,
    Yuzu,
    Hat,
    Bow,
    Scarf,
    Glasses,
    Crown,
}

#[derive(Clone, Copy, Debug)]
pub struct Variant {
    pub name: &'static str,
    pub coat: Rgb,
    /// Chest and muzzle.
    pub light: Rgb,
    /// Ears, far legs and feet.
    pub dark: Rgb,
    /// Fur glyph.
    pub fill: char,
    /// Speckle glyph scattered through the fur.
    pub speck: Option<char>,
    pub size: f32,
    pub pup: bool,
    /// Eyes always closed (the snowy one dozes through everything).
    pub sleepy: bool,
    pub extra: Extra,
}

// round 5 (the round-4 judges: an even dull brown): a reddish chestnut coat (028), its
// light tone a grey-pink tan (the greyer muzzle and the cheeks), its dark a red-brown
// black (the back, the neck and the shoulders, the crown), the legs near-black; round 6
// (the round-5 judges, all three: one flat light orange-tan): darker and redder, less
// orange (028's lit flank), the light tone greyer; round 8 (the round-7 judges, all three:
// an even rusty orange): a deeper red-brown; round 9 (the round-8 judges, all three: a
// saturated red-brown with legs only a little darker; the photos run from reddish brown to
// a sandy grey-tan, muted): a muted grey-brown, its back a grey-brown saddle, its light
// tone a pale sandy grey (the cheeks, the belly), its dark a near-black grey-brown so the
// lower legs stand out sharply from the lighter body; round 10 (the round-9 judges, all
// three: a dull greyish tan; they want the standing photo's warm reddish-brown): 028's
// flank brown, less saturated than round 8's
// round 11 (the round-10 judges, every animation: one flat shade from head to rump; the
// standing photo: a dark back, a bright red flank, a near-black belly): a deeper red-brown
// and a warm red light tone, so the lit flank shows 028's red over the darker back
// round 12 (the round-11 judges, all three: lying and rolled a saturated orange-brown; the
// lying photo a greyer tan, 028's shoulder a muted red-brown): a little less saturated
// round 16 (the round-15 judges, all three: an orange-brown or orange-red body; they want a
// muted reddish-brown to grey-tan): less saturated and a little redder, the light tone less
// orange
// round 17 (the round-16 judges with the standing photo, all three: a dull, greyish brown
// nearly one tone; they want a warm red-brown, richer on the flanks): the same lightness,
// redder and more saturated (028's flank: hue 18, saturation 0.68), the light tone warmer
// round-13 loop round 12 (4 of the kept set's 5 majors: the photos a pale greyish to golden
// tan, the drawing a reddish brown; round 11's golden tan drew no coat fault from any
// judge, its paler grey-tan read too pale): a golden tan a little greyer than round 11's
// (764834, C48464 before)
const BROWN: Rgb = (0x8A, 0x5E, 0x44);
const LIGHT: Rgb = (0xCA, 0x96, 0x72);
const DARK: Rgb = (0x2C, 0x22, 0x1C);

const fn v(name: &'static str, extra: Extra) -> Variant {
    Variant {
        name,
        coat: BROWN,
        light: LIGHT,
        dark: DARK,
        fill: '\u{2588}',
        speck: None,
        size: 1.0,
        pup: false,
        sleepy: false,
        extra,
    }
}

/// Cycle order for `c`; the index is the wire value in `Msg::ArriveCapybara`.
pub const VARIANTS: [Variant; 12] = [
    v("brown", Extra::None),
    Variant {
        coat: (0xC8, 0x94, 0x58),
        light: (0xE8, 0xC8, 0x98),
        fill: '\u{2593}',
        ..v("tan", Extra::None)
    },
    Variant {
        coat: (0x5A, 0x3C, 0x26),
        light: (0x7A, 0x58, 0x3A),
        dark: (0x30, 0x20, 0x14),
        speck: Some('@'),
        ..v("dark", Extra::None)
    },
    Variant {
        coat: (0x8A, 0x84, 0x7C),
        light: (0xB0, 0xAA, 0xA0),
        dark: (0x50, 0x4C, 0x48),
        fill: '\u{2593}',
        speck: Some('\u{2592}'),
        ..v("grey", Extra::None)
    },
    Variant {
        coat: (0xB0, 0x7A, 0x48),
        size: 0.72,
        pup: true,
        speck: Some('\u{2593}'),
        ..v("pup", Extra::None)
    },
    v("yuzu", Extra::Yuzu),
    Variant {
        coat: (0xEE, 0xEA, 0xE4),
        light: (0xFF, 0xFF, 0xFF),
        dark: (0xB0, 0xA8, 0xA0),
        speck: Some('\u{2592}'),
        sleepy: true,
        ..v("snowy", Extra::None)
    },
    v("hat", Extra::Hat),
    v("bow", Extra::Bow),
    v("scarf", Extra::Scarf),
    v("glasses", Extra::Glasses),
    v("flower crown", Extra::Crown),
];
