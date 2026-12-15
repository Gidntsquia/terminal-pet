//! Capybara looks: coat colours and what each one wears.
use crate::art::Rgb;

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
    pub light: Rgb,
    pub dark: Rgb,
    pub fill: char,
    pub speck: Option<char>,
    pub size: f32,
    pub pup: bool,
    pub sleepy: bool,
    pub extra: Extra,
}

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
