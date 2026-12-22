//! The paintings the land painter fills with, at full size, from the web build's `terrain/` folder: the open-ground
//! textures (`groundTerrain.ts`: grassland and desert "variety" paintings, plains, tundra), the ocean and coast
//! watercolours, the improvement grounds (farm, irrigated farm, pasture) and the rock detail (`detailFrom` of
//! `library/rock/rock-512.webp`). Stored premultiplied, as a canvas pattern samples them.
//!
//! And the sprites drawn over the land, from the same files the web map loads: the ground accents
//! (`groundTerrain.ts`), the tree library (`forest.ts`), the loose improvement pieces (`millPieces.ts`,
//! `minePieces.ts` and its siblings) and the town art (`cityArt.ts`, [`super::towns::CityArt`]).

use std::path::Path;

use legatum_core::types::Terrain;
use rayon::prelude::*;

use super::raster::Image;
use super::sprite::Sprite;
use super::towns::CityArt;
use crate::files;
use crate::noise::HEX_SIZE;

/// A loose piece: its sprite and its drawn size in world units (foot at the bottom centre).
pub struct Piece {
    pub sprite: Sprite,
    pub w: f64,
    pub h: f64,
}

/// One improvement's three piece sets (`MINE_SETS` and its siblings), in the web's key order.
pub struct PieceSets {
    pub a: Vec<Piece>,
    pub b: Vec<Piece>,
    pub c: Vec<Piece>,
}

/// The sprites drawn over the painted land.
pub struct Library {
    /// Tree sprites by group ([`crate::forest::GROUPS`]): the 64 px set and the 128 px set.
    pub trees_small: Vec<Vec<Sprite>>,
    pub trees_large: Vec<Vec<Sprite>>,
    /// The ground accents: a lone tree on grassland and plains, a dune on desert.
    pub accent_tree: Sprite,
    pub accent_dune: Sprite,
    pub logs: Vec<Piece>,
    pub sawmills: Vec<Piece>,
    /// works, heap, detail.
    pub mine: PieceSets,
    /// cut, block, work.
    pub quarry: PieceSets,
    /// pen, shelter, detail.
    pub pasture: PieceSets,
    /// bed, shed, detail.
    pub saltpetre: PieceSets,
    /// rig, tank, detail.
    pub oil: PieceSets,
    /// heap, shed, detail.
    pub quartz: PieceSets,
}

/// The towns' world height of an ordinary house (`TOWN_HOUSE_WORLD`).
const TOWN_HOUSE_WORLD: f64 = 8.8;

fn sprite(path: &Path) -> Result<Sprite, String> {
    let img = files::image(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    Ok(Sprite::from_straight(w as usize, h as usize, img.as_raw()))
}

/// `n` numbered sprites `<stem>-01.png`..., each sized by `size(w, h)` (world units).
fn pieces(
    dir: &Path,
    stem: &str,
    n: usize,
    size: impl Fn(f64, f64) -> (f64, f64) + Sync,
) -> Result<Vec<Piece>, String> {
    (1..=n)
        .into_par_iter()
        .map(|k| {
            let sp = sprite(&dir.join(format!("{stem}-{k:02}.png")))?;
            let (w, h) = size(sp.w as f64, sp.h as f64);
            Ok(Piece { sprite: sp, w, h })
        })
        .collect()
}

/// A piece sheet cut at one scale: `house_px` sprite pixels are a town house tall; each set has its own factor.
fn sheet(dir: &Path, sets: [(&str, f64); 3], house_px: f64) -> Result<PieceSets, String> {
    let wpp = TOWN_HOUSE_WORLD / house_px;
    let load =
        |(stem, k): (&str, f64)| pieces(dir, stem, 4, move |w, h| (w * wpp * k, h * wpp * k));
    Ok(PieceSets {
        a: load(sets[0])?,
        b: load(sets[1])?,
        c: load(sets[2])?,
    })
}

impl Library {
    pub fn load(terrain: &Path) -> Result<Library, String> {
        let lib = terrain.join("library");
        let trees = lib.join("trees");
        let mut small = Vec::new();
        let mut large = Vec::new();
        for (group, count) in crate::forest::GROUPS {
            let names: Vec<String> = (1..=count).map(|k| format!("{group}-{k:02}.png")).collect();
            small.push(
                names
                    .par_iter()
                    .map(|n| sprite(&trees.join(n)))
                    .collect::<Result<Vec<_>, _>>()?,
            );
            large.push(
                names
                    .par_iter()
                    .map(|n| sprite(&trees.join("128").join(n)))
                    .collect::<Result<Vec<_>, _>>()?,
            );
        }
        let width = |wd: f64| move |w: f64, h: f64| (wd, wd * h / w);
        let mill = lib.join("mill");
        Ok(Library {
            trees_small: small,
            trees_large: large,
            accent_tree: sprite(&terrain.join("ground/plains/256/tree-no-patch.png"))?,
            accent_dune: sprite(&terrain.join("ground/desert/256/desert-1.png"))?,
            logs: pieces(&mill, "logs", 8, width(HEX_SIZE * 0.22))?,
            sawmills: pieces(&mill, "sawmill", 3, width(HEX_SIZE * 0.4))?,
            mine: sheet(
                &lib.join("mine"),
                [("works", 1.0), ("heap", 1.5), ("detail", 1.0)],
                150.0,
            )?,
            quarry: sheet(
                &lib.join("quarry"),
                [("cut", 1.35), ("block", 1.0), ("work", 1.0)],
                142.0,
            )?,
            pasture: sheet(
                &lib.join("pasture"),
                [("pen", 1.45), ("shelter", 0.72), ("detail", 0.78)],
                152.0,
            )?,
            saltpetre: sheet(
                &lib.join("saltpetre"),
                [("bed", 1.25), ("shed", 1.0), ("detail", 0.85)],
                155.0,
            )?,
            oil: sheet(
                &lib.join("oil"),
                [("rig", 1.0), ("tank", 0.85), ("detail", 0.78)],
                152.0,
            )?,
            quartz: sheet(
                &lib.join("quartz"),
                [("heap", 0.96), ("shed", 0.94), ("detail", 0.78)],
                166.0,
            )?,
        })
    }
}

pub struct TerrainArt {
    pub grassland: Image,
    pub plains: Image,
    pub desert: Image,
    pub tundra: Image,
    pub ocean: Image,
    pub coast: Image,
    pub farm: Image,
    pub irrigated_farm: Image,
    pub pasture: Image,
    /// `detailFrom(rock-512, 512)`: tiled every `512 / ROCK_DETAIL_TEXELS` world px.
    pub rock_detail: Image,
    /// The sprites over the land.
    pub library: Library,
    /// The town art, when its folder is found (see [`CityArt::locate`]); without it towns are not drawn.
    pub cities: Option<CityArt>,
    /// The art of the static layers over the land ([`super::overlay`]).
    pub overlay: super::overlay::OverlayArt,
    /// The art of the units and city banners ([`crate::pieces`]).
    pub pieces: crate::pieces::PieceArt,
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

fn load(path: &Path) -> Result<Image, String> {
    let img = files::image(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    Ok(Image::from_straight(w as usize, h as usize, img.as_raw()))
}

impl TerrainArt {
    /// Load from the web build's `terrain/` folder (`app/public/terrain`); the town art from beside it
    /// ([`CityArt::locate`]).
    pub fn load(terrain: &Path) -> Result<TerrainArt, String> {
        let g = terrain.join("ground");
        let rock = files::image(&terrain.join("library/rock/rock-512.webp"))
            .map_err(|e| format!("rock: {e}"))?
            .to_rgba8();
        let rock = if rock.dimensions() == (512, 512) {
            rock
        } else {
            image::imageops::resize(&rock, 512, 512, image::imageops::FilterType::Triangle)
        };
        let detail = detail_from(rock.into_raw());
        Ok(TerrainArt {
            grassland: load(&g.join("grassland/texture-variety-1024.webp"))?,
            plains: load(&g.join("plains/texture-1024.webp"))?,
            desert: load(&g.join("desert/texture-variety-1024.webp"))?,
            tundra: load(&g.join("tundra/texture-1024.webp"))?,
            ocean: load(&g.join("ocean/texture-1024.webp"))?,
            coast: load(&g.join("coast/texture-1024.webp"))?,
            farm: load(&g.join("improvements/farm-512.webp"))?,
            irrigated_farm: load(&g.join("improvements/irrigated-farm-512.webp"))?,
            pasture: load(&g.join("improvements/pasture-512.webp"))?,
            rock_detail: Image::from_straight(512, 512, &detail),
            library: Library::load(terrain)?,
            cities: CityArt::locate(terrain),
            overlay: super::overlay::OverlayArt::locate(terrain),
            pieces: crate::pieces::PieceArt::locate(terrain),
        })
    }

    /// The painted ground of an open-ground kind.
    pub fn ground(&self, t: Terrain) -> Option<&Image> {
        match t {
            Terrain::Grassland => Some(&self.grassland),
            Terrain::Plains => Some(&self.plains),
            Terrain::Desert => Some(&self.desert),
            Terrain::Tundra => Some(&self.tundra),
            _ => None,
        }
    }
}
