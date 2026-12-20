//! The paintings the land painter fills with, at full size, from the web build's `terrain/` folder: the open-ground
//! textures (`groundTerrain.ts`: grassland and desert "variety" paintings, plains, tundra), the ocean and coast
//! watercolours, the improvement grounds (farm, irrigated farm, pasture) and the rock detail (`detailFrom` of
//! `library/rock/rock-512.webp`). Stored premultiplied, as a canvas pattern samples them.

use std::path::Path;

use legatum_core::types::Terrain;

use super::raster::Image;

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
}

fn load(path: &Path) -> Result<Image, String> {
    let img = image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    Ok(Image::from_straight(w as usize, h as usize, img.as_raw()))
}

impl TerrainArt {
    /// Load from the web build's `terrain/` folder (`app/public/terrain`).
    pub fn load(terrain: &Path) -> Result<TerrainArt, String> {
        let g = terrain.join("ground");
        let rock = image::open(terrain.join("library/rock/rock-512.webp"))
            .map_err(|e| format!("rock: {e}"))?
            .to_rgba8();
        let rock = if rock.dimensions() == (512, 512) {
            rock
        } else {
            image::imageops::resize(&rock, 512, 512, image::imageops::FilterType::Triangle)
        };
        let detail = crate::art::detail_from(rock.into_raw());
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
