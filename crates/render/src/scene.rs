//! Turns a player's view of the game into triangles. Pure CPU work, no GPU: built once per view
//! change (a turn, a move), then drawn every frame by [`crate::gpu::MapRenderer`] with only the
//! camera changing.

use crate::art::{AtlasLayout, ground_layer};
use crate::forest::{TREE_H, build_forest};
use crate::geom::{self, HEX_SIZE};
use crate::palette::{self, Rgba};
use legatum_core::hex::Hex;
use legatum_core::types::{Faction, PlayerId, Terrain};
use legatum_core::view::PlayerView;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 2],
    /// Flat colour, or the tint a texture is multiplied by (sRGB bytes, straight alpha).
    pub color: [u8; 4],
    /// Atlas coordinates, for sprites.
    pub uv: [f32; 2],
    /// [kind, ground layer, fogged, 0]; kinds are [`FLAT`], [`GROUND`], [`SPRITE`].
    pub style: [u8; 4],
}

/// A plain colour.
pub const FLAT: u8 = 0;
/// A ground texture, sampled in world space.
pub const GROUND: u8 = 1;
/// An atlas sprite.
pub const SPRITE: u8 = 2;
/// A relief patch (hills and mountains), drawn by the renderer from its own textures.
pub const RELIEF: u8 = 3;

/// Indexed triangles in world pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// The style new shapes get (see [`Vertex::style`]).
    pub style: [u8; 4],
    /// How many indices draw before the relief (the land); the rest stands on it.
    pub relief_at: u32,
}

impl Mesh {
    fn base(&self) -> u32 {
        self.vertices.len() as u32
    }

    /// A filled convex polygon (a fan from its first point).
    pub fn polygon(&mut self, pts: &[[f32; 2]], color: Rgba) {
        let b = self.base();
        let style = self.style;
        self.vertices.extend(pts.iter().map(|&pos| Vertex {
            pos,
            color,
            uv: [0.0; 2],
            style,
        }));
        for i in 1..pts.len().saturating_sub(1) as u32 {
            self.indices.extend([b, b + i, b + i + 1]);
        }
    }

    /// A regular polygon of `sides` around `c`, first corner at `start` radians.
    pub fn regular(&mut self, c: [f32; 2], radius: f32, sides: usize, start: f32, color: Rgba) {
        let pts: Vec<[f32; 2]> = (0..sides)
            .map(|i| {
                let a = start + i as f32 * std::f32::consts::TAU / sides as f32;
                [c[0] + radius * a.cos(), c[1] + radius * a.sin()]
            })
            .collect();
        self.polygon(&pts, color);
    }

    pub fn circle(&mut self, c: [f32; 2], radius: f32, color: Rgba) {
        self.regular(c, radius, 24, 0.0, color);
    }

    /// A thick segment from `a` to `b`, `width` wide.
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, color: Rgba) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
        self.polygon(
            &[
                [a[0] + nx, a[1] + ny],
                [b[0] + nx, b[1] + ny],
                [b[0] - nx, b[1] - ny],
                [a[0] - nx, a[1] - ny],
            ],
            color,
        );
    }

    /// A ring (annulus) of `sides` segments.
    pub fn ring(&mut self, c: [f32; 2], radius: f32, width: f32, color: Rgba) {
        let sides = 32u32;
        let b = self.base();
        let (r0, r1) = (radius - width / 2.0, radius + width / 2.0);
        for i in 0..sides {
            let a = i as f32 * std::f32::consts::TAU / sides as f32;
            let (s, co) = a.sin_cos();
            let style = self.style;
            for r in [r0, r1] {
                let pos = [c[0] + r * co, c[1] + r * s];
                self.vertices.push(Vertex {
                    pos,
                    color,
                    uv: [0.0; 2],
                    style,
                });
            }
        }
        for i in 0..sides {
            let j = (i + 1) % sides;
            let (a0, a1, b0, b1) = (b + 2 * i, b + 2 * i + 1, b + 2 * j, b + 2 * j + 1);
            self.indices.extend([a0, a1, b1, a0, b1, b0]);
        }
    }
}

impl Mesh {
    /// A `w` x `h` sprite from the atlas rectangle `uv`, its bottom centre at `foot`.
    pub fn sprite(&mut self, foot: [f32; 2], w: f32, h: f32, uv: [f32; 4], fogged: bool) {
        let b = self.base();
        let style = [SPRITE, 0, fogged as u8, 0];
        let color = [255; 4];
        let (x0, x1, y0, y1) = (foot[0] - w / 2.0, foot[0] + w / 2.0, foot[1] - h, foot[1]);
        for (pos, uv) in [
            ([x0, y0], [uv[0], uv[1]]),
            ([x1, y0], [uv[2], uv[1]]),
            ([x1, y1], [uv[2], uv[3]]),
            ([x0, y1], [uv[0], uv[3]]),
        ] {
            self.vertices.push(Vertex {
                pos,
                color,
                uv,
                style,
            });
        }
        self.indices.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
}

/// Each seat's colour: its faction's, with a repeated faction moved to a free one so no two empires
/// share a colour (`colorFactions` in `app/src/theme.ts`).
pub fn seat_colors(factions: &[Faction]) -> Vec<Rgba> {
    let mut free = Faction::ALL.iter().filter(|f| !factions.contains(f));
    let mut seen = Vec::new();
    factions
        .iter()
        .map(|&f| {
            let f = if seen.contains(&f) {
                free.next().copied().unwrap_or(f)
            } else {
                seen.push(f);
                f
            };
            palette::faction(f)
        })
        .collect()
}

/// Colours for the empires in a view, by player id.
pub struct Owners(Vec<Rgba>);

impl Owners {
    pub fn of(view: &PlayerView) -> Self {
        let mut players: Vec<_> = view.players.iter().map(|p| (p.id.0, p.faction)).collect();
        players.sort_by_key(|p| p.0);
        let colors = seat_colors(&players.iter().map(|p| p.1).collect::<Vec<_>>());
        let mut by_id = vec![palette::UNKNOWN_OWNER; 256];
        for (&(id, _), c) in players.iter().zip(colors) {
            by_id[id as usize] = c;
        }
        by_id[PlayerId::BARBARIAN.0 as usize] = palette::BARBARIAN;
        Owners(by_id)
    }

    pub fn color(&self, p: PlayerId) -> Rgba {
        self.0[p.0 as usize]
    }
}

/// Everything drawn for one view, in paint order, in flat colours.
pub fn build(view: &PlayerView) -> Mesh {
    build_with(view, None)
}

/// Everything drawn for one view, in paint order; with `art`, painted ground and feature sprites.
pub fn build_with(view: &PlayerView, art: Option<&AtlasLayout>) -> Mesh {
    let mut m = Mesh::default();
    let owners = Owners::of(view);
    let (w, h) = (view.width, view.height);
    let tile = |c: i32, r: i32| {
        (c >= 0 && r >= 0 && c < w && r < h).then(|| &view.tiles[(r * w + c) as usize])
    };
    let corners: [[f32; 2]; 6] = std::array::from_fn(geom::corner_dir);
    // A hair over the true size so neighbouring hexes leave no hairline gaps.
    let fill = HEX_SIZE + 0.5;

    // Terrain: unexplored parchment, remembered terrain faded, seen terrain in full colour.
    for r in 0..h {
        for c in 0..w {
            let t = tile(c, r).expect("in bounds");
            let color = match (t.explored, t.terrain) {
                (true, Some(terrain)) if t.visible => palette::terrain(terrain),
                (true, Some(terrain)) => palette::fogged(palette::terrain(terrain)),
                _ => palette::UNEXPLORED,
            };
            let ctr = geom::center(c, r);
            let pts = corners.map(|d| [ctr[0] + d[0] * fill, ctr[1] + d[1] * fill]);
            match (art, t.terrain.filter(|_| t.explored)) {
                (Some(_), Some(terrain)) => {
                    m.style = [GROUND, ground_layer(terrain), !t.visible as u8, 0];
                    m.polygon(&pts, ground_tint(terrain));
                    m.style = [FLAT, 0, 0, 0];
                }
                _ => m.polygon(&pts, color),
            }
        }
    }

    m.relief_at = m.indices.len() as u32;

    // Rivers along hex edges.
    for r in 0..h {
        for c in 0..w {
            let t = tile(c, r).expect("in bounds");
            if t.river == 0 || !t.explored {
                continue;
            }
            let ctr = geom::center(c, r);
            for dir in 0..6 {
                if t.river & (1 << dir) == 0 {
                    continue;
                }
                let (a, b) = geom::edge_corners(dir);
                let pa = [
                    ctr[0] + corners[a][0] * HEX_SIZE,
                    ctr[1] + corners[a][1] * HEX_SIZE,
                ];
                let pb = [
                    ctr[0] + corners[b][0] * HEX_SIZE,
                    ctr[1] + corners[b][1] * HEX_SIZE,
                ];
                m.line(pa, pb, 5.0, palette::RIVER);
            }
        }
    }

    // Woods: painted trees scattered as one continuous wood (forest.rs, as the web map's forest.ts).
    if let Some(art) = art {
        let terrain_at = |i: usize| {
            view.tiles
                .get(i)
                .filter(|t| t.explored)
                .and_then(|t| t.terrain)
        };
        let city_tiles: Vec<usize> = view
            .cities
            .iter()
            .map(|c| {
                let (cc, rr) = c.pos.to_offset();
                (rr * w + cc) as usize
            })
            .collect();
        let is_city = |i: usize| city_tiles.contains(&i);
        for tree in build_forest(w, h, &terrain_at, &is_city) {
            let Some(uv) = art.trees.get(tree.group).and_then(|g| g.get(tree.sprite)) else {
                continue;
            };
            let fogged = !view.tiles[tree.tile].visible;
            let hgt = (TREE_H * tree.scale) as f32;
            let (x, y) = (tree.x as f32, tree.y as f32);
            // A soft shadow on the ground, down and to the right of the light.
            let shadow = [x + hgt * 0.12, y + hgt * 0.02];
            let pts: Vec<[f32; 2]> = (0..12)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 12.0;
                    [
                        shadow[0] + hgt * 0.34 * a.cos(),
                        shadow[1] + hgt * 0.11 * a.sin(),
                    ]
                })
                .collect();
            m.polygon(&pts, [46, 52, 30, 51]);
            let uv = if tree.flip {
                [uv[2], uv[1], uv[0], uv[3]]
            } else {
                *uv
            };
            // The sprites' trunks stand about one texel above the bottom edge.
            m.sprite([x, y + hgt * 0.02], hgt, hgt, uv, fogged);
        }
    }

    // Borders: a band inside each owned tile along edges where the owner changes.
    for r in 0..h {
        for c in 0..w {
            let t = tile(c, r).expect("in bounds");
            let Some(owner) = t.owner.filter(|_| t.explored) else {
                continue;
            };
            let here = Hex::from_offset(c, r);
            let ctr = geom::center(c, r);
            let color = owners.color(owner);
            for dir in 0..6 {
                let (nc, nr) = here.neighbor(dir).to_offset();
                if tile(nc, nr).and_then(|n| n.owner) == Some(owner) {
                    continue;
                }
                let (a, b) = geom::edge_corners(dir);
                let (outer, inner) = (HEX_SIZE, HEX_SIZE - 5.0);
                let p = |k: usize, s: f32| [ctr[0] + corners[k][0] * s, ctr[1] + corners[k][1] * s];
                m.polygon(&[p(a, outer), p(b, outer), p(b, inner), p(a, inner)], color);
            }
        }
    }

    // Cities: a parchment hexagon ringed in ink, the owner's colour inside.
    for city in view.cities.iter() {
        let ctr = geom::hex_center(city.pos);
        let color = owners.color(city.owner);
        let start = -std::f32::consts::FRAC_PI_2;
        m.regular(ctr, 21.0, 6, start, palette::INK);
        m.regular(ctr, 18.5, 6, start, palette::PAPER);
        m.regular(ctr, 14.0, 6, start, color);
        if city.is_capital {
            m.regular(ctr, 5.0, 4, start, palette::PAPER);
        }
    }

    // Units: tokens in the owner's colour; a stack fans out, and a unit in a city sits below it.
    let mut stacks: Vec<(Hex, usize)> = Vec::new();
    let city_at = |h: Hex| view.cities.iter().any(|c| c.pos == h);
    for unit in view.units.iter() {
        let n = match stacks.iter_mut().find(|s| s.0 == unit.pos) {
            Some(s) => {
                s.1 += 1;
                s.1 - 1
            }
            None => {
                stacks.push((unit.pos, 1));
                0
            }
        };
        let mut ctr = geom::hex_center(unit.pos);
        if city_at(unit.pos) {
            ctr[1] += 16.0;
        }
        ctr[0] += n as f32 * 9.0;
        ctr[1] -= n as f32 * 3.0;
        let color = owners.color(unit.owner);
        m.circle(ctr, 13.0, palette::INK);
        m.circle(ctr, 11.0, color);
        if unit.owner == view.me && unit.needs_orders {
            m.circle(ctr, 3.5, palette::PAPER);
        }
    }
    m
}

/// What a ground texture is multiplied by for each terrain: white leaves the painting as it is; woods, downs and
/// mountains darken or cool their ground a little so they read apart from open land.
fn ground_tint(t: Terrain) -> Rgba {
    palette::hex(match t {
        Terrain::Forest => 0xc9d6b8,
        Terrain::Hills => 0xe6d8bc,
        Terrain::Mountains => 0xd6d2cc,
        _ => 0xffffff,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_factions_get_free_colours() {
        let c = seat_colors(&[Faction::Rome, Faction::Rome, Faction::Sparta]);
        assert_eq!(c[0], palette::faction(Faction::Rome));
        assert_ne!(c[1], c[0]);
        assert_ne!(c[1], c[2]);
    }

    #[test]
    fn polygon_fans_into_triangles() {
        let mut m = Mesh::default();
        m.regular([0.0, 0.0], 10.0, 6, 0.0, palette::INK);
        assert_eq!(m.vertices.len(), 6);
        assert_eq!(m.indices.len(), 12);
    }
}
