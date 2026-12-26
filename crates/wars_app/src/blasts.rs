//! What it looks like when something goes off, and what hangs in the air afterwards. Each kind has
//! a shape in colours that no other kind has, so that a player knows from afar what it was.

use wars_art::effects::{Shape, Spray};
use wars_art::palette::{self, Rgb};
use wars_core::BurstKind;
use wars_render::Burst;
use wars_sim::Vector;
use wars_tools::CloudKind;

const WHITE: Rgb = palette::EYE_WHITE;
const BLACK: Rgb = palette::INK;

/// Bits that fly in a bow and fall.
const BITS: Spray = Spray {
    shape: Shape::Chip,
    out: 5.0,
    up: 3.0,
    falls: 9.8,
    life: 1.0,
    ..Spray::STILL
};
const FIRE: Spray = Spray {
    shape: Shape::Fire,
    colors: &[palette::FIRE_HOT, palette::FIRE],
    late: Some(palette::SOOT),
    out: 2.0,
    drag: 2.0,
    life: 0.7,
    ..Spray::STILL
};
const SMOKE: Spray = Spray {
    shape: Shape::Smoke,
    out: 1.8,
    up: 0.5,
    drag: 1.6,
    life: 1.4,
    cover: 0.85,
    ..Spray::STILL
};
const RING: Spray = Spray {
    shape: Shape::Ring,
    colors: &[WHITE],
    life: 0.45,
    cover: 0.9,
    ..Spray::STILL
};
const GROUND_RING: Spray = Spray {
    shape: Shape::GroundRing,
    life: 0.8,
    ..RING
};

const POP: &[Spray] = &[
    Spray {
        count: 4,
        colors: &[WHITE],
        size: [0.25, 0.65],
        life: 0.6,
        ..SMOKE
    },
    Spray {
        shape: Shape::Star,
        count: 7,
        colors: &[palette::MONEY, WHITE, palette::DOOR_RED],
        size: [0.2, 0.14],
        falls: 4.0,
        life: 0.7,
        ..BITS
    },
    Spray {
        size: [0.2, 1.5],
        life: 0.35,
        ..RING
    },
];

const LITTLE_GNOME: &[Spray] = &[
    Spray {
        count: 4,
        size: [0.3, 0.85],
        late: Some(palette::ROOF_BRICK),
        life: 0.5,
        ..FIRE
    },
    Spray {
        count: 8,
        colors: &[palette::DOOR_RED, palette::PIPE_WATER],
        size: [0.2, 0.15],
        life: 0.8,
        ..BITS
    },
];

const STRIKE: &[Spray] = &[
    Spray {
        count: 7,
        size: [0.5, 1.4],
        out: 3.0,
        life: 0.9,
        ..FIRE
    },
    Spray {
        colors: &[palette::FIRE_HOT],
        size: [0.5, 3.6],
        ..RING
    },
    Spray {
        shape: Shape::Pin,
        count: 9,
        colors: &[WHITE],
        size: [0.36, 0.36],
        out: 5.5,
        up: 4.5,
        life: 1.4,
        ..BITS
    },
];

const GONG: &[Spray] = &[
    Spray {
        count: 4,
        colors: &[palette::MONEY],
        size: [0.2, 3.0],
        life: 0.8,
        apart: 0.14,
        ..RING
    },
    Spray {
        shape: Shape::Spark,
        count: 16,
        colors: &[palette::WINDOW_GLASS, WHITE],
        size: [0.22, 0.14],
        falls: 7.0,
        life: 1.1,
        ..BITS
    },
];

const POLLEN: &[Spray] = &[
    Spray {
        count: 7,
        colors: &[palette::MONEY, palette::PIPE_GAS],
        size: [0.4, 1.3],
        ..SMOKE
    },
    Spray {
        shape: Shape::Petal,
        count: 12,
        colors: &[palette::BLOSSOM, WHITE],
        size: [0.2, 0.2],
        up: 2.0,
        falls: 2.0,
        drag: 1.5,
        life: 1.7,
        ..BITS
    },
];

const THUD: &[Spray] = &[
    Spray {
        colors: &[palette::SOIL_TOPSOIL],
        size: [0.5, 3.3],
        ..GROUND_RING
    },
    Spray {
        count: 10,
        colors: &[palette::SOIL_TOPSOIL, palette::ROOT],
        size: [0.25, 0.8],
        out: 7.0,
        flat: true,
        life: 1.1,
        ..SMOKE
    },
    Spray {
        count: 10,
        colors: &[palette::PATH_STONE, palette::SOIL_GRAVEL],
        size: [0.2, 0.2],
        up: 4.5,
        ..BITS
    },
];

const CHORD: &[Spray] = &[
    Spray {
        count: 6,
        colors: &[palette::DUST],
        size: [0.6, 1.7],
        ..SMOKE
    },
    Spray {
        colors: &[palette::PAPER],
        size: [0.4, 3.4],
        life: 0.55,
        ..RING
    },
    Spray {
        shape: Shape::Slab,
        count: 16,
        colors: &[WHITE, BLACK, WHITE],
        size: [0.32, 0.32],
        up: 5.0,
        life: 1.4,
        ..BITS
    },
];

const SPLASH: &[Spray] = &[
    Spray {
        count: 8,
        colors: &[
            palette::PIPE_WATER,
            palette::PIPE_WATER,
            palette::WATER_LIGHT,
        ],
        size: [0.5, 1.2],
        up: 3.0,
        falls: 5.0,
        life: 0.9,
        ..SMOKE
    },
    Spray {
        shape: Shape::Drop,
        count: 18,
        colors: &[palette::PIPE_WATER, palette::WATER_LIGHT],
        size: [0.24, 0.16],
        up: 5.0,
        life: 1.2,
        ..BITS
    },
    Spray {
        colors: &[palette::WATER_LIGHT],
        size: [0.5, 3.4],
        ..GROUND_RING
    },
];

const STINK: &[Spray] = &[
    Spray {
        count: 6,
        colors: &[palette::GAS, palette::GRASS_TIP],
        size: [0.3, 1.1],
        life: 1.6,
        ..SMOKE
    },
    Spray {
        count: 5,
        colors: &[palette::SOIL_SAND],
        size: [0.12, 0.1],
        ..BITS
    },
];

const FOAM: &[Spray] = &[
    Spray {
        count: 5,
        colors: &[WHITE],
        size: [0.4, 1.0],
        ..SMOKE
    },
    Spray {
        shape: Shape::Bubble,
        count: 22,
        colors: &[palette::WATER_LIGHT, WHITE, palette::PIPE_WATER],
        size: [0.12, 0.34],
        out: 3.5,
        up: 1.5,
        falls: -0.5,
        drag: 1.5,
        life: 1.5,
        ..BITS
    },
];

const LIGHTNING: &[Spray] = &[
    Spray {
        shape: Shape::Bolt,
        count: 7,
        colors: &[palette::LIGHTNING],
        size: [1.4, 2.4],
        life: 0.32,
        apart: 0.03,
        ..Spray::STILL
    },
    Spray {
        count: 3,
        colors: &[palette::LIGHTNING],
        size: [0.4, 0.9],
        life: 0.6,
        ..SMOKE
    },
    Spray {
        shape: Shape::Spark,
        count: 10,
        colors: &[WHITE, palette::LIGHTNING],
        size: [0.25, 0.15],
        life: 0.7,
        ..BITS
    },
];

const BACKFIRE: &[Spray] = &[
    Spray {
        count: 6,
        size: [0.4, 1.0],
        ..FIRE
    },
    Spray {
        count: 7,
        colors: &[BLACK, palette::SOOT],
        size: [0.4, 1.3],
        up: 2.4,
        life: 1.8,
        after: 0.15,
        ..SMOKE
    },
    Spray {
        count: 6,
        colors: &[palette::METAL, palette::METAL_DARK],
        size: [0.17, 0.17],
        ..BITS
    },
];

const DUST: &[Spray] = &[
    Spray {
        count: 9,
        colors: &[palette::HAIR_GREY, palette::CONCRETE],
        size: [0.6, 1.7],
        out: 2.8,
        life: 2.0,
        ..SMOKE
    },
    Spray {
        count: 6,
        colors: &[palette::SOIL_GRAVEL, palette::MOLE_FUR_LIGHT],
        size: [0.14, 0.14],
        ..BITS
    },
];

/// Wet and short: it bursts, and then only drops are in the air.
const PAINT: &[Spray] = &[
    Spray {
        count: 5,
        colors: &[palette::MOLE_PINK, palette::BLOSSOM],
        size: [0.25, 0.75],
        out: 2.6,
        drag: 4.0,
        life: 0.4,
        ..SMOKE
    },
    Spray {
        shape: Shape::Drop,
        count: 12,
        colors: &[palette::MOLE_PINK, palette::BLOSSOM],
        size: [0.24, 0.12],
        out: 4.5,
        up: 3.5,
        life: 0.9,
        ..BITS
    },
    Spray {
        colors: &[palette::MOLE_PINK],
        size: [0.3, 1.5],
        life: 0.3,
        ..RING
    },
];

const STAR: Spray = Spray {
    shape: Shape::Star,
    count: 16,
    size: [0.32, 0.2],
    out: 7.0,
    up: 0.5,
    falls: 2.0,
    drag: 1.4,
    life: 1.2,
    ..BITS
};
const GLITTER: Spray = Spray {
    shape: Shape::Spark,
    count: 8,
    colors: &[WHITE],
    size: [0.24, 0.12],
    out: 3.0,
    ..STAR
};
/// Rockets come in threes, so each has its own colours.
const STARS: [&[Spray]; 4] = [
    &[
        Spray {
            colors: &[palette::BLOSSOM, palette::MONEY],
            ..STAR
        },
        GLITTER,
    ],
    &[
        Spray {
            colors: &[palette::PIPE_WATER, WHITE],
            ..STAR
        },
        GLITTER,
    ],
    &[
        Spray {
            colors: &[palette::ACID, palette::MONEY],
            ..STAR
        },
        GLITTER,
    ],
    &[
        Spray {
            colors: &[palette::DOOR_RED, palette::LIGHTNING],
            ..STAR
        },
        GLITTER,
    ],
];

/// What to draw when something goes off here. A flash may come with it.
pub fn blast(kind: BurstKind, at: Vector) -> impl Iterator<Item = Burst> {
    let flash = |color, size| Some(Burst::Flash(color, size));
    let (sprays, flash) = match kind {
        BurstKind::Pop => (POP, None),
        BurstKind::LittleGnome => (LITTLE_GNOME, flash(palette::FIRE_HOT, 0.9)),
        BurstKind::Strike => (STRIKE, flash(palette::FIRE_HOT, 2.4)),
        BurstKind::Gong => (GONG, None),
        BurstKind::Pollen => (POLLEN, None),
        BurstKind::Thud => (THUD, None),
        BurstKind::Chord => (CHORD, None),
        BurstKind::Splash => (SPLASH, None),
        BurstKind::Stink => (STINK, None),
        BurstKind::Stars => (STARS[color(at)], flash(WHITE, 1.2)),
        BurstKind::Backfire => (BACKFIRE, flash(palette::FIRE_HOT, 1.8)),
        BurstKind::Foam => (FOAM, None),
        BurstKind::Lightning => (LIGHTNING, flash(palette::LIGHTNING, 2.4)),
        BurstKind::Dust => (DUST, None),
        BurstKind::Paint => (PAINT, None),
    };
    std::iter::once(Burst::Blast(sprays)).chain(flash)
}

fn color(at: Vector) -> usize {
    let mix = (at.x * 3.1 + at.y * 4.3 + at.z * 5.7).abs();
    mix as usize % STARS.len()
}

/// Gas and other wisps. They are thin, because many of them lie behind each other.
const WISP: Spray = Spray {
    shape: Shape::Smoke,
    out: 0.35,
    up: 0.15,
    life: 1.9,
    cover: 0.7,
    ..Spray::STILL
};
const BUBBLE: Spray = Spray {
    shape: Shape::Bubble,
    out: 0.2,
    life: 1.1,
    ..Spray::STILL
};

/// Pictures of a cloud, and how many steps lie between two breaths of it.
pub fn haze(kind: CloudKind) -> (&'static [Spray], u32) {
    match kind {
        CloudKind::Stink => (
            &[
                Spray {
                    colors: &[palette::GAS, palette::GRASS_TIP],
                    size: [0.5, 1.1],
                    ..WISP
                },
                // Large puffs hide from an eye among them, so these show that you stand in it.
                Spray {
                    colors: &[palette::GAS],
                    size: [0.12, 0.35],
                    ..WISP
                },
            ],
            12,
        ),
        CloudKind::Pollen => (
            &[
                Spray {
                    colors: &[palette::FIRE_HOT, palette::MONEY],
                    size: [0.5, 1.0],
                    cover: 0.7,
                    ..WISP
                },
                Spray {
                    shape: Shape::Petal,
                    count: 2,
                    colors: &[palette::BLOSSOM, palette::MONEY, WHITE],
                    size: [0.13, 0.13],
                    out: 0.5,
                    falls: 0.5,
                    drag: 0.5,
                    life: 1.8,
                    ..Spray::STILL
                },
            ],
            16,
        ),
        CloudKind::Acid => (
            &[
                Spray {
                    count: 2,
                    colors: &[palette::ACID],
                    size: [0.08, 0.28],
                    life: 0.8,
                    ..BUBBLE
                },
                Spray {
                    shape: Shape::Drop,
                    colors: &[palette::ACID],
                    size: [0.13, 0.1],
                    falls: 5.0,
                    life: 0.8,
                    ..Spray::STILL
                },
                Spray {
                    colors: &[palette::ACID],
                    size: [0.25, 0.6],
                    up: 0.6,
                    life: 1.2,
                    ..WISP
                },
            ],
            14,
        ),
        CloudKind::Foam => (
            &[
                Spray {
                    count: 2,
                    colors: &[WHITE, palette::WATER_LIGHT],
                    size: [0.12, 0.32],
                    life: 1.7,
                    ..BUBBLE
                },
                Spray {
                    colors: &[WHITE],
                    size: [0.35, 0.7],
                    up: 0.0,
                    ..WISP
                },
            ],
            16,
        ),
        // From a black sausage. It hides whoever stands in it, so it is thicker than all the others.
        CloudKind::Smoke => (
            &[
                Spray {
                    colors: &[WHITE, palette::HAIR_GREY],
                    size: [1.0, 1.5],
                    out: 0.15,
                    life: 3.2,
                    cover: 0.97,
                    ..WISP
                },
                // Large puffs show only from outside. These pass by an eye in the middle, see also
                // `Frame::smoke`.
                Spray {
                    colors: &[palette::HAIR_GREY, WHITE],
                    size: [0.4, 0.7],
                    out: 0.15,
                    life: 2.0,
                    cover: 0.9,
                    ..WISP
                },
            ],
            15,
        ),
        CloudKind::Embers => (
            &[
                Spray {
                    colors: &[palette::FIRE],
                    late: Some(palette::ROOF_BRICK),
                    size: [0.26, 0.1],
                    out: 0.2,
                    up: 0.6,
                    ..FIRE
                },
                Spray {
                    shape: Shape::Spark,
                    count: 2,
                    colors: &[palette::FIRE],
                    size: [0.3, 0.16],
                    out: 0.5,
                    up: 1.2,
                    ..Spray::STILL
                },
                Spray {
                    colors: &[palette::SOOT],
                    size: [0.12, 0.45],
                    up: 1.0,
                    life: 1.4,
                    cover: 0.3,
                    ..WISP
                },
            ],
            14,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOUDS: [CloudKind; 6] = [
        CloudKind::Stink,
        CloudKind::Pollen,
        CloudKind::Acid,
        CloudKind::Foam,
        CloudKind::Embers,
        CloudKind::Smoke,
    ];

    fn sprays(kind: BurstKind) -> &'static [Spray] {
        let first = blast(kind, Vector::ZERO).next();
        let Some(Burst::Blast(sprays)) = first else {
            panic!("{kind:?} shows nothing");
        };
        sprays
    }

    #[test]
    fn every_blast_has_something_of_its_own() {
        let look = |kind| -> Vec<(Shape, &[Rgb])> {
            let all = sprays(kind).iter();
            all.map(|spray| (spray.shape, spray.colors)).collect()
        };
        for kind in BurstKind::ALL {
            let others: Vec<_> = BurstKind::ALL
                .into_iter()
                .filter(|&other| other != kind)
                .flat_map(look)
                .collect();
            let own = look(kind).iter().any(|part| !others.contains(part));
            assert!(own, "{kind:?} has nothing of its own");
        }
    }

    #[test]
    fn rockets_side_by_side_differ() {
        let seen: Vec<usize> = (0..12).map(|i| color(Vector::X * i as f32 * 0.4)).collect();
        assert!((0..STARS.len()).all(|one| seen.contains(&one)), "{seen:?}");
    }

    #[test]
    fn blasts_and_clouds_leave_room_for_each_other() {
        let count = |all: &[Spray]| all.iter().map(|one| u32::from(one.count)).sum::<u32>();
        for kind in BurstKind::ALL {
            let few = if kind == BurstKind::LittleGnome {
                12
            } else {
                28
            };
            assert!(count(sprays(kind)) <= few, "{kind:?}");
        }
        for kind in CLOUDS {
            let (all, every) = haze(kind);
            let alive: f32 = all
                .iter()
                .map(|one| f32::from(one.count) * one.life * 60.0 / every as f32)
                .sum();
            assert!(alive <= 21.0, "{kind:?} has {alive} sprites");
        }
    }
}
