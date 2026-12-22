//! Colours, kept in step with the web map's palette (`app/src/map/style.ts`, `app/src/theme.ts`).

use legatum_core::types::{Faction, Terrain};

pub type Rgba = [u8; 4];

pub const fn hex(rgb: u32) -> Rgba {
    [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]
}

pub const UNEXPLORED: Rgba = hex(0xebe2cb);
pub const RIVER: Rgba = hex(0x6f9fb8);
pub const INK: Rgba = hex(0x2b2418);
pub const PAPER: Rgba = hex(0xf7f1e1);
pub const BARBARIAN: Rgba = hex(0xb3261e);
pub const UNKNOWN_OWNER: Rgba = hex(0x888888);
pub const BACKGROUND: Rgba = hex(0xd9cfb4);
/// The screen's dark edge at its darkest (`ATLAS.vignetteColor` at `ATLAS.vignette`, 0.28).
pub const VIGNETTE: Rgba = [0x5a, 0x45, 0x26, 71];

pub fn terrain(t: Terrain) -> Rgba {
    hex(match t {
        Terrain::Ocean => 0x93b6bf,
        Terrain::Coast => 0xb4cfd1,
        Terrain::Grassland => 0xb3bf85,
        Terrain::Plains => 0xd8cb93,
        Terrain::Forest => 0x8ea473,
        Terrain::Hills => 0xcdb283,
        Terrain::Desert => 0xe8d4a0,
        Terrain::Tundra => 0xd9dcd2,
        Terrain::Mountains => 0xc2b194,
    })
}

/// A faction's map colour (`FACTION_PALETTE[f].color`).
pub fn faction(f: Faction) -> Rgba {
    hex(match f {
        Faction::Sparta => 0xe5534b,
        Faction::Athens => 0x4aa8ff,
        Faction::Byzantium => 0xa97ff0,
        Faction::Celts => 0x3fd6a4,
        Faction::Mongols => 0xf2a63b,
        Faction::India => 0xe86fb8,
        Faction::Aztecs => 0xb9d24a,
        Faction::Germany => 0xd8dde3,
        Faction::Switzerland => 0x1fa3a8,
        Faction::Egypt => 0x3aa774,
        Faction::Rome => 0xb87f67,
        Faction::Russia => 0x5c70e6,
        Faction::Inca => 0xc43b78,
    })
}

/// Remembered terrain in fog: desaturated 20%, then a parchment tint at 34% (`ATLAS.fog`).
pub fn fogged(c: Rgba) -> Rgba {
    let grey = (c[0] as f32 * 0.299 + c[1] as f32 * 0.587 + c[2] as f32 * 0.114).round();
    let tint = hex(0xf5eedb);
    let mut out = c;
    for i in 0..3 {
        let desat = c[i] as f32 * 0.8 + grey * 0.2;
        out[i] = (desat * 0.66 + tint[i] as f32 * 0.34).round() as u8;
    }
    out
}

/// `c` with alpha `a` (0..255).
pub const fn alpha(c: Rgba, a: u8) -> Rgba {
    [c[0], c[1], c[2], a]
}

/// `c` darkened by `amount` (0 = unchanged, 1 = black).
pub fn darken(c: Rgba, amount: f32) -> Rgba {
    let k = 1.0 - amount;
    [
        (c[0] as f32 * k) as u8,
        (c[1] as f32 * k) as u8,
        (c[2] as f32 * k) as u8,
        c[3],
    ]
}
