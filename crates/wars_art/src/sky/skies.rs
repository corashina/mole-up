//! The skies. Each is composed for a player who stands on the lawn and faces the neighbour's house,
//! which reaches from 32 degrees on the left to 12 degrees on the right.

use super::{Air, Clouds, Daylight, Disc, Heap, Sky, Veil};
use crate::palette::Rgb;

const fn heap(right: f32, far: f32, radius: f32, height: f32) -> Heap {
    Heap {
        at: [right, far],
        radius,
        height,
    }
}

const fn hex(c: u32) -> Rgb {
    Rgb::hex(c)
}

/// Fresh morning with white heaps in deep blue.
pub const SHED: Sky = Sky {
    air: Air {
        top: hex(0x1C62C4),
        middle: hex(0x55A6EA),
        away: hex(0xBFE3F2),
        toward: hex(0xF4F2DC),
        heights: [0.30, 0.15],
        glow: (hex(0xFFF3D0), 0.35, 60.0),
    },
    disc: Disc {
        at: [129.0, 37.0],
        color: (hex(0xFFF6DC), 1.2),
        radius: 2.0,
        moon: false,
    },
    daylight: Daylight {
        from: [129.0, 37.0],
        sun: (hex(0xFFEFC4), 1.55),
        sky: (hex(0xA6C8F2), 0.66),
        ground: (hex(0xA8B08A), 0.42),
        haze: 0.006,
        dark: 0.0,
    },
    clouds: Clouds {
        from: [129.0, 37.0],
        light: (hex(0xFFF4DC), 0.98),
        silver: 1.0,
        tops: (hex(0xBFD9F5), 0.44),
        bellies: (hex(0x9DB8EA), 0.62),
        base: 1.2,
        thickness: 1.7,
        cover: 0.47,
        size: 3.0,
        billows: [1.0, 0.34],
        density: 14.0,
        clear: 60.0,
        heaps: [
            heap(30.0, 10.0, 4.0, 2.5),
            heap(-40.0, 13.0, 4.2, 2.2),
            heap(62.0, 15.0, 4.5, 1.8),
            heap(12.0, 24.0, 6.0, 2.4),
        ],
        wind: [7.0, 3.0],
    },
    veil: Veil {
        much: 0.5,
        height: 9.0,
        length: 30.0,
        turn: 0.5,
    },
    stars: 0.0,
    milky_way: 0.0,
};

/// A burning sunset that lights the clouds from below.
pub const BEACH: Sky = Sky {
    air: Air {
        top: hex(0x35388F),
        middle: hex(0xB565B8),
        away: hex(0xE58FA8),
        toward: hex(0xFFB45E),
        heights: [0.42, 0.25],
        glow: (hex(0xFF8A3C), 0.75, 50.0),
    },
    disc: Disc {
        at: [36.0, 13.0],
        color: (hex(0xFFEBB8), 1.7),
        radius: 2.6,
        moon: false,
    },
    daylight: Daylight {
        from: [36.0, 25.0],
        sun: (hex(0xFFA868), 1.9),
        sky: (hex(0xD0A0E0), 1.05),
        ground: (hex(0xD89A94), 0.72),
        haze: 0.006,
        dark: 0.0,
    },
    clouds: Clouds {
        from: [36.0, -3.0],
        light: (hex(0xFF7A48), 1.6),
        silver: 3.0,
        tops: (hex(0x7A62C4), 0.42),
        bellies: (hex(0xA85C9E), 0.40),
        base: 2.0,
        thickness: 1.1,
        cover: 0.50,
        size: 2.8,
        billows: [0.85, 0.34],
        density: 11.0,
        clear: 70.0,
        heaps: [
            heap(36.0, 10.0, 8.5, -1.6),
            heap(-34.0, 14.0, 5.0, 2.4),
            heap(74.0, 14.0, 4.5, 2.4),
            heap(4.0, 20.0, 5.0, 1.6),
        ],
        wind: [6.0, -2.0],
    },
    veil: Veil {
        much: 0.7,
        height: 9.0,
        length: 26.0,
        turn: -0.5,
    },
    stars: 0.0,
    milky_way: 0.0,
};

/// A giant moon, silver clouds and the Milky Way.
pub const MANSION: Sky = Sky {
    air: Air {
        top: hex(0x060C30),
        middle: hex(0x172B7A),
        away: hex(0x3A4C94),
        toward: hex(0x6B86C4),
        heights: [0.40, 0.20],
        glow: (hex(0xA9C4FF), 0.34, 30.0),
    },
    disc: Disc {
        at: [27.0, 27.0],
        color: (hex(0xFAF4DC), 0.95),
        radius: 5.2,
        moon: true,
    },
    daylight: Daylight {
        from: [27.0, 34.0],
        sun: (hex(0xC9D6FF), 1.15),
        sky: (hex(0x7F8BE8), 1.22),
        ground: (hex(0x6B6EA2), 1.05),
        haze: 0.006,
        dark: 1.0,
    },
    clouds: Clouds {
        from: [27.0, 27.0],
        light: (hex(0xC4D6FF), 1.05),
        silver: 5.0,
        tops: (hex(0x4058A8), 0.34),
        bellies: (hex(0x2A3878), 0.34),
        base: 1.4,
        thickness: 1.2,
        cover: 0.46,
        size: 3.0,
        billows: [0.95, 0.34],
        density: 12.0,
        clear: 60.0,
        heaps: [
            heap(-34.0, 13.0, 4.2, 2.2),
            heap(62.0, 14.0, 4.5, 2.4),
            heap(22.0, 17.0, 4.0, 2.6),
            heap(0.0, 0.0, 1.0, 0.0),
        ],
        wind: [5.0, 3.0],
    },
    veil: Veil {
        much: 0.3,
        height: 9.0,
        length: 30.0,
        turn: 0.4,
    },
    stars: 1.0,
    milky_way: 1.0,
};
