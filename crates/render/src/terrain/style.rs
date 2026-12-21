//! The default map style's numbers the land painter uses: `ATLAS` in `app/src/map/style.ts` (lengths in mockup
//! pixels, hex radius 27, scaled to world units by [`K`]), the bold border look `c` (`borderVariant.ts`'s default) and
//! the seat border colours. Colours are straight-alpha RGBA in 0..1.

use legatum_core::types::{Faction, Terrain};

/// Mockup pixels (hex radius 27) to world units (`grid.ts` `K`).
pub const K: f64 = 36.0 / 27.0;

/// A straight-alpha colour, 0..1 per channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    /// `#rrggbb`, opaque.
    pub const fn hex(rgb: u32) -> Rgba {
        Rgba::hexa(rgb, 1.0)
    }
    /// `rgba(r,g,b,a)` from a hex and an alpha.
    pub const fn hexa(rgb: u32, a: f32) -> Rgba {
        Rgba {
            r: ((rgb >> 16) & 255) as f32 / 255.0,
            g: ((rgb >> 8) & 255) as f32 / 255.0,
            b: (rgb & 255) as f32 / 255.0,
            a,
        }
    }
    /// The 0..255 channels (`hexToRgb`).
    pub fn bytes(self) -> [u8; 3] {
        [
            (self.r * 255.0).round() as u8,
            (self.g * 255.0).round() as u8,
            (self.b * 255.0).round() as u8,
        ]
    }
    pub fn with_alpha(self, a: f32) -> Rgba {
        Rgba { a, ..self }
    }
    pub fn skia(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba(self.r, self.g, self.b, self.a)
            .unwrap_or(tiny_skia::Color::BLACK)
    }
}

/// `ATLAS.pal`: each terrain's land colour.
pub fn pal(t: Terrain) -> u32 {
    match t {
        Terrain::Ocean => 0x93b6bf,
        Terrain::Coast => 0xb4cfd1,
        Terrain::Grassland => 0xb3bf85,
        Terrain::Plains => 0xd8cb93,
        Terrain::Forest => 0x8ea473,
        Terrain::Hills => 0xcdb283,
        Terrain::Desert => 0xe8d4a0,
        Terrain::Tundra => 0xd9dcd2,
        Terrain::Mountains => 0xc2b194,
    }
}

pub const DEEP: Rgba = Rgba::hex(0x8fb1ba);
pub const SHALLOW: Rgba = Rgba::hex(0xbcd6d6);
pub const SEA_MOTTLE: f32 = 0.22;
pub const LIGHT: Rgba = Rgba::hex(0xfffbea);
pub const SHADOW: Rgba = Rgba::hex(0x4a3920);
pub const RELIEF: f32 = 0.32;
pub const GRAIN: f32 = 0.1;
pub const MOTTLE: f32 = 0.35;
/// Land colour blend blur (mockup px).
pub const BLEND: f64 = 5.0;
/// `tree.dark`, `hill.line` and the range wash `ROCK` (terrain.ts): the organic underlay's colours.
pub const TREE_DARK: Rgba = Rgba::hex(0x5b7649);
pub const HILL_LINE: Rgba = Rgba::hex(0x7c6547);
pub const ROCK: Rgba = Rgba::hex(0xa39c8c);
pub const GRID: Rgba = Rgba::hexa(0x46341c, 0.14);
pub const GRID_WATER: Rgba = Rgba::hexa(0x28505a, 0.1);
/// `gridArt`: a pale casing under an ink core over forest, hill and mountain art; widths in CSS px.
pub const GRID_ART_LIGHT: Rgba = Rgba::hexa(0xf6eeda, 0.42);
pub const GRID_ART_DARK: Rgba = Rgba::hexa(0x2c2010, 0.46);
pub const GRID_ART_CASING: f64 = 2.6;
pub const GRID_ART_CORE: f64 = 1.0;
pub const COAST: Rgba = Rgba::hex(0x3c4745);
pub const COAST_WIDTH: f64 = 1.1;
pub const WAVE_LINE: Rgba = Rgba::hex(0x557f89);
pub const WAVE_ALPHA: f64 = 0.7;
pub const UNEXPLORED: Rgba = Rgba::hex(0xebe2cb);
pub const UNEXPLORED_EDGE: Rgba = Rgba::hexa(0x3c2d19, 0.55);
pub const UNEXPLORED_BLUR: f64 = 1.5;
/// `unexploredPattern: 'hatch'` in `unexploredInk`.
pub const UNEXPLORED_INK: Rgba = Rgba::hexa(0x6e5532, 0.14);
pub const FOG_DESAT: f32 = 0.2;
pub const FOG_TINT: Rgba = Rgba::hex(0xf5eedb);
pub const FOG_ALPHA: f32 = 0.34;
pub const FOG_HATCH: Rgba = Rgba::hexa(0x78603c, 0.3);
pub const FOG_HATCH_ALPHA: f32 = 0.45;
pub const FOG_EDGE: Rgba = Rgba::hexa(0x3c2d19, 0.25);
/// How strongly remembered (fogged) glyphs, trees and pieces show (`fog.glyph`).
pub const FOG_GLYPH: f32 = 0.75;
/// The snow marks on tundra (`snow`).
pub const SNOW: Rgba = Rgba::hexa(0xffffff, 0.7);
/// `tone.ink`.
pub const INK: Rgba = Rgba::hex(0x2b2419);

/// One bold border look (`BorderSpec`): widths in world px with floors in CSS px.
#[derive(Clone, Copy, Debug)]
pub struct BorderSpec {
    pub tint: f32,
    pub band: f64,
    pub band_min: f64,
    pub band_alpha: f32,
    pub line: f64,
    pub line_min: f64,
    pub ink: f64,
    pub ink_min: f64,
    pub ink_alpha: f32,
    pub outer: f64,
    pub outer_min: f64,
    pub outer_mix: f64,
    pub shared: f64,
}

/// Border look `c`, the default (`DEFAULT_BORDER_VARIANT`): a clear tint, a bold seat line with an ink edge, and a
/// heavier ink rule where two empires meet.
pub const BORDER_C: BorderSpec = BorderSpec {
    tint: 0.18,
    band: 14.0,
    band_min: 6.0,
    band_alpha: 0.5,
    line: 3.4,
    line_min: 2.6,
    ink: 1.1,
    ink_min: 1.0,
    ink_alpha: 0.9,
    outer: 0.0,
    outer_min: 0.0,
    outer_mix: 0.0,
    shared: 1.9,
};

/// `ATLAS.seat.border`: each faction's border colour.
pub fn seat_border(f: Faction) -> u32 {
    match f {
        Faction::Athens => 0x4f93ff,
        Faction::Celts => 0x37c095,
        Faction::Sparta => 0xb7000f,
        Faction::Mongols => 0xbd8625,
        Faction::Byzantium => 0x7e3298,
        Faction::Egypt => 0x329664,
        Faction::Rome => 0x8c4b46,
        Faction::India => 0xf255a7,
        Faction::Aztecs => 0xc1c21c,
        Faction::Germany => 0x727272,
        Faction::Switzerland => 0x065a66,
        Faction::Russia => 0x0c2050,
        Faction::Inca => 0x520a2c,
    }
}

/// `mapBorderColor` when the owner has no seat faction (barbarians, unknown ids).
pub const NO_SEAT_BORDER: u32 = 0x888888;
