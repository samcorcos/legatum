//! The sprites the map draws over the painted land, read from the same files the web map loads
//! (`app/public/terrain`): the tree sprites of the terrain library (`forest.ts`), packed into one atlas. Decoded and
//! prepared on the CPU (premultiplied alpha, mip levels); [`crate::gpu::MapRenderer::set_art`] uploads them. The
//! land's own paintings are [`crate::terrain::TerrainArt`].

use std::path::Path;

/// Sprite cells in the atlas: 128-pixel sprites with a 4-pixel clear margin, so mip levels do not bleed.
const CELL: u32 = 136;
const SPRITE: u32 = 128;
const ATLAS_COLS: u32 = 7;

/// An RGBA8 image with premultiplied alpha and its mip chain (level 0 first).
#[derive(Clone, Debug)]
pub struct Mipped {
    pub width: u32,
    pub height: u32,
    pub levels: Vec<Vec<u8>>,
}

/// Where each sprite sits in the atlas, as UV rectangles.
#[derive(Clone, Debug, Default)]
pub struct AtlasLayout {
    /// Tree sprites by group and number ([`crate::forest::GROUPS`]).
    pub trees: Vec<Vec<[f32; 4]>>,
}

pub struct ArtSet {
    pub atlas: Mipped,
    pub layout: AtlasLayout,
}

fn decode(path: &Path) -> Result<image::RgbaImage, String> {
    image::open(path)
        .map(|i| i.to_rgba8())
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// A premultiplied copy of straight-alpha RGBA bytes.
pub fn premultiplied(rgba: &[u8]) -> Vec<u8> {
    let mut out = rgba.to_vec();
    for p in out.chunks_mut(4) {
        let a = p[3] as u32;
        for c in p.iter_mut().take(3) {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
    out
}

fn premultiply(img: &mut image::RgbaImage) {
    for p in img.pixels_mut() {
        let a = p[3] as u32;
        for c in 0..3 {
            p[c] = ((p[c] as u32 * a + 127) / 255) as u8;
        }
    }
}

/// Halve an RGBA8 image (2x2 box filter), down to `min_side`.
pub fn mips(base: Vec<u8>, width: u32, height: u32, min_side: u32) -> Mipped {
    let mut levels = vec![base];
    let (mut w, mut h) = (width, height);
    while w.min(h) / 2 >= min_side.max(1) {
        let prev = levels.last().expect("level 0");
        let (nw, nh) = (w / 2, h / 2);
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let at = |dx: u32, dy: u32| {
                        prev[(((2 * y + dy) * w + 2 * x + dx) * 4 + c) as usize] as u32
                    };
                    next[((y * nw + x) * 4 + c) as usize] =
                        ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                }
            }
        }
        levels.push(next);
        (w, h) = (nw, nh);
    }
    Mipped {
        width,
        height,
        levels,
    }
}

/// Flatten the rock painting toward its mean luminance and brighten it, so multiplied over the relief it adds
/// strata and grit without darkening the rock (`detailFrom` in terrain.ts).
pub fn detail_from(mut px: Vec<u8>) -> Vec<u8> {
    let lum = |p: &[u8]| p[0] as f64 * 0.3 + p[1] as f64 * 0.59 + p[2] as f64 * 0.11;
    let n = px.len() / 4;
    let mean = px.chunks(4).map(lum).sum::<f64>() / n as f64;
    for p in px.chunks_mut(4) {
        let l = lum(p);
        for c in p.iter_mut().take(3) {
            let v = l + (*c as f64 - l) * 0.3;
            // A `Uint8ClampedArray` store rounds half to even.
            *c = (230.0 * (v / mean).powf(1.6)).min(255.0).round_ties_even() as u8;
        }
    }
    px
}

impl ArtSet {
    /// Load from the web build's `terrain/` folder.
    pub fn load(terrain: &Path) -> Result<ArtSet, String> {
        let trees = terrain.join("library").join("trees").join("128");
        let mut sets = Vec::new();
        for (group, count) in crate::forest::GROUPS {
            let mut set = Vec::new();
            for k in 1..=count {
                set.push(decode(&trees.join(format!("{group}-{k:02}.png")))?);
            }
            sets.push(set);
        }
        let count: u32 = sets.iter().map(|s| s.len() as u32).sum();
        let rows = count.div_ceil(ATLAS_COLS).max(1);
        let (aw, ah) = (
            (ATLAS_COLS * CELL).next_power_of_two(),
            (rows * CELL).next_power_of_two(),
        );
        let mut atlas = image::RgbaImage::new(aw, ah);
        let mut layout = AtlasLayout::default();
        let mut slot = 0u32;
        for (set, sprites) in sets.into_iter().enumerate() {
            for mut sprite in sprites {
                if sprite.dimensions() != (SPRITE, SPRITE) {
                    sprite = image::imageops::resize(
                        &sprite,
                        SPRITE,
                        SPRITE,
                        image::imageops::FilterType::Triangle,
                    );
                }
                premultiply(&mut sprite);
                let (x, y) = (
                    (slot % ATLAS_COLS) * CELL + 4,
                    (slot / ATLAS_COLS) * CELL + 4,
                );
                image::imageops::replace(&mut atlas, &sprite, x as i64, y as i64);
                let uv = [
                    x as f32 / aw as f32,
                    y as f32 / ah as f32,
                    (x + SPRITE) as f32 / aw as f32,
                    (y + SPRITE) as f32 / ah as f32,
                ];
                if layout.trees.len() <= set {
                    layout.trees.push(Vec::new());
                }
                layout.trees[set].push(uv);
                slot += 1;
            }
        }
        // Stop at 8 pixels: below that, neighbouring cells would blend.
        let atlas = mips(atlas.into_raw(), aw, ah, aw.min(ah) / 16);
        Ok(ArtSet { atlas, layout })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_levels_halve_and_average() {
        let m = mips(
            vec![
                0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 0,
            ],
            2,
            2,
            1,
        );
        assert_eq!(m.levels.len(), 2);
        assert_eq!(m.levels[1], vec![128, 128, 128, 128]);
    }

    #[test]
    fn the_web_builds_terrain_art_loads() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/public/terrain");
        let art = ArtSet::load(&dir).expect("terrain art");
        let counts: Vec<usize> = art.layout.trees.iter().map(Vec::len).collect();
        assert_eq!(counts, crate::forest::GROUPS.map(|g| g.1).to_vec());
    }
}
