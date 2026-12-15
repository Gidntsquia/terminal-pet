use crate::art::Rgb;

/// Coat markings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pat {
    Plain,
    /// White face mask, chest and belly.
    Husky,
    Dalmatian,
    /// Dark saddle, white chest and tail tip.
    Beagle,
    Shepherd,
    /// White chest and socks.
    Corgi,
    Poodle,
    /// Mottled cattle dog: speckled back, cream chest and legs.
    Heeler,
    /// Long floppy ears and a long muzzle.
    Dachshund,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tail {
    Plume,
    Straight,
    Curl,
    Stub,
    Pom,
    Bushy,
}

#[derive(Clone, Copy, Debug)]
pub struct Breed {
    pub name: &'static str,
    pub coat: Rgb,
    /// Saddle, spots, ears or mask.
    pub dark: Rgb,
    /// Muzzle, chest and socks.
    pub light: Rgb,
    pub nose: Rgb,
    pub eye: Rgb,
    pub pat: Pat,
    /// Leg length factor (the corgi is 0.5).
    pub leg: f32,
    /// Overall size factor.
    pub size: f32,
    pub ears_up: bool,
    pub tail: Tail,
}

const NOSE: Rgb = (0x1A, 0x14, 0x14);
const BROWN: Rgb = (0x3A, 0x24, 0x14);

const fn b(name: &'static str, coat: Rgb, dark: Rgb, light: Rgb, pat: Pat) -> Breed {
    Breed {
        name,
        coat,
        dark,
        light,
        nose: NOSE,
        eye: (0x24, 0x14, 0x0C),
        pat,
        leg: 1.0,
        size: 1.0,
        ears_up: false,
        tail: Tail::Straight,
    }
}

/// Cycle order for `c`.
pub const BREEDS: [Breed; 11] = [
    Breed {
        tail: Tail::Plume,
        ..b(
            "golden",
            (0xD8, 0xA0, 0x48),
            (0xB8, 0x78, 0x28),
            (0xF0, 0xD0, 0x90),
            Pat::Plain,
        )
    },
    Breed {
        eye: (0xD8, 0xB0, 0x50),
        ..b(
            "lab",
            (0x2A, 0x2A, 0x32),
            (0x1E, 0x1E, 0x24),
            (0x44, 0x44, 0x50),
            Pat::Plain,
        )
    },
    Breed {
        ears_up: true,
        tail: Tail::Curl,
        eye: (0x50, 0xA8, 0xE8),
        size: 1.05,
        ..b(
            "husky",
            (0x78, 0x80, 0x90),
            (0x3C, 0x40, 0x4C),
            (0xF4, 0xF4, 0xFA),
            Pat::Husky,
        )
    },
    Breed {
        ears_up: true,
        tail: Tail::Stub,
        leg: 0.5,
        size: 0.95,
        ..b(
            "corgi",
            (0xD8, 0x84, 0x3C),
            (0xB0, 0x60, 0x24),
            (0xF8, 0xEC, 0xDC),
            Pat::Corgi,
        )
    },
    Breed {
        ..b(
            "dalmatian",
            (0xF2, 0xF2, 0xF4),
            (0x20, 0x20, 0x26),
            (0xFF, 0xFF, 0xFF),
            Pat::Dalmatian,
        )
    },
    Breed {
        size: 0.9,
        ..b(
            "beagle",
            (0xB8, 0x78, 0x40),
            BROWN,
            (0xFA, 0xF4, 0xE8),
            Pat::Beagle,
        )
    },
    Breed {
        tail: Tail::Pom,
        size: 1.0,
        ..b(
            "poodle",
            (0xF6, 0xF6, 0xFA),
            (0xDC, 0xDC, 0xE8),
            (0xFF, 0xFF, 0xFF),
            Pat::Poodle,
        )
    },
    Breed {
        ears_up: true,
        tail: Tail::Bushy,
        size: 1.1,
        ..b(
            "german shepherd",
            (0xC4, 0x8C, 0x4C),
            (0x24, 0x20, 0x20),
            (0xE0, 0xB8, 0x80),
            Pat::Shepherd,
        )
    },
    // the hot dog
    Breed {
        leg: 0.4,
        size: 1.0,
        tail: Tail::Straight,
        ..b(
            "dachshund",
            (0x9A, 0x4E, 0x2A),
            (0x5A, 0x2A, 0x16),
            (0xC8, 0x82, 0x50),
            Pat::Dachshund,
        )
    },
    // Bluey and Bingo, the Heeler sisters
    Breed {
        ears_up: true,
        tail: Tail::Bushy,
        size: 1.0,
        eye: (0x24, 0x14, 0x0C),
        ..b(
            "bluey",
            (0x5C, 0x7C, 0xB0),
            (0x32, 0x4A, 0x78),
            (0xF0, 0xD4, 0xA0),
            Pat::Heeler,
        )
    },
    Breed {
        ears_up: true,
        tail: Tail::Bushy,
        size: 0.92,
        ..b(
            "bingo",
            (0xD0, 0x6A, 0x38),
            (0xA0, 0x48, 0x20),
            (0xF4, 0xDC, 0xB0),
            Pat::Heeler,
        )
    },
];
