//! The tabletop: one seat's known land as a real board, seen from wherever the player looks.
//!
//! The host sends rows of what the seat sees (`packets`) and the paintings, and asks for frames. Nothing here knows of a
//! hex the seat has not explored, so nothing drawn can tell of one.

mod finish;
mod gpu;
mod ground;
pub mod land;
mod light;
pub mod pack;
pub mod packets;
mod pages;
pub mod peaks;
mod relief;
mod scatter;
pub mod wonders;

use crate::{geom, noise, view::View};
use glam::Mat4;
use legatum_core::types::Terrain;
use packets::Sight;
use std::collections::BTreeMap;
use wgpu::{
    BindGroup, BindingResource, BufferUsages, Color, Device, LoadOp, Operations, Queue, StoreOp,
    TextureFormat, TextureUsages, TextureView,
};

/// `Board` in light.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    view: [f32; 16],
    sun_view: [f32; 16],
    back: [f32; 16],
    eye: [f32; 3],
    seconds: f32,
    sun: [f32; 3],
    shadow_texel: f32,
    reach: [f32; 4],
    marks: [f32; 4],
    lamp: [f32; 4],
    planks: [f32; 4],
}

struct Light {
    uniform: wgpu::Buffer,
    /// With the sun's picture, and without it, for the pass that makes it.
    lit: BindGroup,
    blind: BindGroup,
    dark: TextureView,
    casters: light::Casters,
}
pub struct Board {
    land: land::Land,
    pages: pages::Pages,
    ground: ground::Ground,
    finish: finish::Finish,
    light: Light,
    view: Option<View>,
    /// Left, top, width and height of the page's marks.
    marks: [f32; 4],
    /// Where the lamp over the table hangs, as the middle of the land it lights and how far that reaches, and where it is
    /// going: over the known land.
    lamp: [[f32; 4]; 2],
    /// Where that middle was when the seat's land first came. The table's planks are laid out from there, or they would
    /// tell how far off the map's edges lie.
    planks: [f32; 2],
    /// The six road edges of each hex.
    roads: Vec<u8>,
    /// Whether the ground of the natural wonders is here.
    shaped: bool,
    /// The clock at the last frame.
    drawn: f32,
    /// Whether the land has changed since it was last settled.
    unsettled: bool,
    hexes_changed: bool,
    shown: [ground::Shown; 2],
}

/// Squares of land that [`Board::get_ready`] works out at a time.
const STEP: usize = 400;

/// The lamp a frame later, on its way from the first place to the second: most of the way in two seconds, however far it is.
/// On a stopped clock it goes at sixty frames a second.
fn glide([from, to]: [[f32; 4]; 2], passed: f32) -> [f32; 4] {
    let passed = if passed > 0. {
        passed.min(0.1)
    } else {
        1. / 60.
    };
    let share = 1. - (-passed / 0.9).exp();
    let next = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share);
    let there = (0..4).all(|i| (to[i] - next[i]).abs() < 0.5);
    if there { to } else { next }
}

impl Board {
    pub fn new(d: &Device, format: TextureFormat) -> Self {
        let uniform = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("board"),
            size: size_of::<Uniform>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let board = gpu::uniform(uniform.size());
        let flat = wgpu::TextureViewDimension::D2;
        let sun = gpu::texture(wgpu::TextureSampleType::Depth, flat, false);
        let lit = gpu::layout(
            d,
            &[board, sun, gpu::COMPARING, gpu::float(flat), gpu::FILTERING],
        );
        let blind = gpu::layout(d, &[board]);
        let picture = gpu::Picture {
            label: "sun",
            size: [light::SIDE, light::SIDE, 1],
            mips: 1,
            samples: 1,
            format: gpu::DEPTH,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        };
        let dark = picture.make(d).create_view(&Default::default());
        let casters = light::Casters::new(d, &blind, &dark);
        let whole = uniform.as_entire_binding();
        let resources = [
            whole.clone(),
            BindingResource::TextureView(&dark),
            BindingResource::Sampler(&gpu::comparing(d)),
            BindingResource::TextureView(&casters.maps[1]),
            BindingResource::Sampler(&gpu::sampler(d, wgpu::AddressMode::ClampToEdge, 1)),
        ];
        let ground = ground::Ground::new(d, &lit, &blind);
        Self {
            ground,
            finish: finish::Finish::new(d, &lit, format),
            light: Light {
                lit: gpu::bind(d, &lit, &resources),
                blind: gpu::bind(d, &blind, &[whole]),
                uniform,
                dark,
                casters,
            },
            land: Default::default(),
            pages: Default::default(),
            view: None,
            marks: [0.; 4],
            lamp: [[0.; 4]; 2],
            planks: [0.; 2],
            roads: vec![],
            shaped: false,
            drawn: 0.,
            unsettled: false,
            hexes_changed: false,
            shown: Default::default(),
        }
    }

    fn size(&self) -> [i32; 2] {
        self.land.sight.as_ref().map_or([0; 2], |s| s.size)
    }

    fn sight(&self) -> Result<&Sight, String> {
        self.land.sight.as_ref().ok_or_else(|| "No land yet".into())
    }

    // ---- what the seat sees

    /// The seat's land. Another map or seat starts the board over.
    pub fn update(&mut self, d: &Device, json: &str) -> Result<(), String> {
        let sight = Sight::read(json)?;
        let size = sight.size;
        self.lamp[1] = sight.middle();
        let (changed, another) = self.land.see(sight);
        if another {
            self.lamp[0] = self.lamp[1];
            self.planks = [self.lamp[0][0], self.lamp[0][1]];
            self.pages.clear();
            self.ground.resize(d, &self.land, size);
            self.roads = vec![0; (size[0] * size[1]) as usize];
        }
        self.hexes_changed |= another || !changed.is_empty();
        for (tile, new) in changed {
            // A wood beside it may take the new land's ground.
            let reach = if new { 100. } else { 40. };
            self.pages.change(land::around(tile, size[0], reach));
        }
        self.unsettled = true;
        Ok(())
    }

    /// One rectangle of the painted map's shores and rivers.
    pub fn update_shores(
        &mut self,
        d: &Device,
        q: &Queue,
        size: [u32; 2],
        place: [u32; 4],
        texels: &[u8],
    ) -> Result<(), &'static str> {
        let part = self.land.shores(size, place, texels)?;
        self.ground.write_shore(d, q, size, place, texels);
        self.pages.change(part);
        self.unsettled = true;
        Ok(())
    }

    /// The six edges each hex's road leaves by, a bit for each, from the east clockwise.
    pub fn update_roads(&mut self, edges: &[u8]) -> Result<(), String> {
        let sight = self.sight()?;
        let known = |(i, e): (usize, &u8)| *e == 0 || sight.tile(i as u32).is_some();
        if edges.len() != sight.tiles.len() || !edges.iter().enumerate().all(known) {
            return Err("Roads off the known land".into());
        }
        if edges != self.roads {
            let width = self.size()[0];
            for tile in (0..edges.len()).filter(|&i| edges[i] != self.roads[i]) {
                self.pages.change(land::around(tile as u32, width, 40.));
            }
            self.hexes_changed = true;
            self.land.pave(edges);
            self.roads = edges.to_vec();
            self.unsettled = true;
        }
        Ok(())
    }

    // ---- paintings

    /// One of the 2D map's painted grounds, 1024 texels square.
    pub fn install_ground(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        copy: impl FnOnce(wgpu::TexelCopyTextureInfo),
    ) -> Result<(), &'static str> {
        self.ground.install(d, q, name, copy)?;
        self.pages.change([f32::MIN, f32::MIN, f32::MAX, f32::MAX]);
        Ok(())
    }

    /// Lay the page's marks over a rectangle of the board. `copy` puts the picture, of `texels`, in the place it is given.
    pub fn install_page(
        &mut self,
        d: &Device,
        q: &Queue,
        texels: [u32; 2],
        [left, top]: [f32; 2],
        [width, height]: [f32; 2],
        copy: impl FnOnce(wgpu::TexelCopyTextureInfo),
    ) -> Result<(), &'static str> {
        let limit = d.limits().max_texture_dimension_2d;
        let marks = [left, top, width, height];
        let sound = marks.iter().all(|v| v.is_finite()) && width > 0. && height > 0.;
        if !sound || texels.iter().any(|t| !(1..=limit).contains(t)) {
            return Err("Invalid page");
        }
        self.ground.mark(d, q, texels, copy);
        self.marks = marks;
        Ok(())
    }

    /// The packs this board needs and has not got, by folder name.
    pub fn packs_wanted(&self) -> Vec<String> {
        let any = self.land.sight.iter().any(|s| !s.wonders.is_empty());
        let wonders = any && !self.shaped;
        wonders.then(|| "wonders".into()).into_iter().collect()
    }

    /// The ground of the natural wonders.
    pub fn install_pack(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        files: &BTreeMap<String, Vec<u8>>,
        pictures: pack::Pictures,
    ) -> Result<(), String> {
        if name != "wonders" {
            return Err(format!("{name}: not a pack of this board"));
        }
        let pack = pack::Pack::read(files).map_err(|e| format!("{name}: {e}"))?;
        let shapes = wonders::Shapes::read(&pack, files)?;
        self.ground.wonders(d, q, pictures)?;
        for tile in self.land.shape(shapes) {
            self.pages.change(land::around(tile, self.size()[0], 44.));
        }
        self.shaped = true;
        self.hexes_changed = true;
        Ok(())
    }

    // ---- the view

    /// Where the next frames are seen from. None, and nothing changed, for numbers no view can have.
    pub fn set_view(
        &mut self,
        aim: [f32; 2],
        zoom: f32,
        lean: f32,
        turn: f32,
        size: [f32; 2],
    ) -> Option<Mat4> {
        let view = View::new(aim, zoom, lean, turn, size)?;
        self.view = Some(view);
        Some(view.matrix())
    }

    pub fn view(&self) -> Option<&View> {
        self.view.as_ref()
    }

    /// The height of the drawn ground. Land this seat does not know is the bare table, at 0.
    pub fn ground(&self, x: f32, y: f32) -> f32 {
        self.land.at(x, y)
    }

    /// The first ground under a point of the screen, and its tile, row by row.
    pub fn pick(&self, screen: [f32; 2]) -> Option<([f32; 2], u32)> {
        let size = self.size();
        let pick = self.view?.pick(screen, size, |x, y| self.ground(x, y))?;
        let [col, row] = pick.tile;
        Some((pick.at, (row * size[0] + col) as u32))
    }

    // ---- a frame

    /// Whether the last frame left ground to paint, so that another should follow though nothing moves.
    pub fn painting(&self) -> bool {
        self.pages.waiting()
    }

    /// Whether the lamp is still on its way to land that has come to be known, so the next frame looks a little different.
    pub fn gliding(&self) -> bool {
        self.lamp[0] != self.lamp[1]
    }

    /// Do a small part of what the next frame would have to do first, and say whether it is all done. A whole new map is too
    /// much for one frame, so the host asks until it is, before it shows the board.
    pub fn get_ready(&mut self, d: &Device, q: &Queue) -> bool {
        self.lay(d, q, STEP);
        self.land.raised() && {
            self.follow(q);
            true
        }
    }

    fn lay(&mut self, d: &Device, q: &Queue, most: usize) {
        if std::mem::take(&mut self.unsettled) {
            for [x0, y0, x1, y1] in self.land.settle(BTreeMap::new()) {
                // The paint looks at the ground a little way round it.
                self.pages.change([x0 - 8., y0 - 8., x1 + 8., y1 + 8.]);
            }
        }
        self.ground.lay(d, q, &mut self.land, most);
    }

    /// Settle everything the packets have changed. A frame does it too, and so does whoever asks for heights first.
    pub fn prepare(&mut self, d: &Device, q: &Queue) {
        self.lay(d, q, usize::MAX);
        self.follow(q);
    }

    /// Tell the ground what lies on each hex.
    fn follow(&mut self, q: &Queue) {
        let Some(sight) = &self.land.sight else {
            return;
        };
        if std::mem::take(&mut self.hexes_changed) {
            let hex = |i: usize| match sight.tiles[i] {
                Some((terrain, live, _)) => {
                    let ground = land::open_ground(sight, i as u32).map_or(255, |k| k as u8);
                    let wonder = self.land.wonders.on(sight, i as u32);
                    let kind = match terrain {
                        _ if wonder.is_some() => 0,
                        Terrain::Forest => 1,
                        Terrain::Hills => 2,
                        Terrain::Mountains => 3,
                        _ => 0,
                    };
                    let kind = kind + 16 * wonder.map_or(0, |k| k as u8 + 1);
                    [1 + u8::from(live), ground, kind, self.roads[i] & 63]
                }
                None => [0, 255, 0, 0],
            };
            let hexes: Vec<_> = (0..sight.tiles.len()).map(hex).collect();
            self.ground.write_hexes(q, &hexes);
        }
    }

    /// Draw one frame, `size` device pixels across and down, seen as [`Self::set_view`] last said.
    pub fn draw(
        &mut self,
        d: &Device,
        q: &Queue,
        screen: &TextureView,
        size: [u32; 2],
        seconds: f32,
    ) {
        let Some(view) = self.view else { return };
        self.prepare(d, q);
        self.ground.bind(d);
        let density = size[0] as f32 / view.size[0];
        let [w, h] = self.size();
        let bounds = [
            -40.,
            -44.,
            geom::HEX_W * w as f32 + 8.,
            geom::ROW_H * h as f32 - 10.,
        ];
        let (sees, sun) = (view.sees(), light::Sun::over(&view, bounds));
        let passed = seconds - std::mem::replace(&mut self.drawn, seconds);
        self.lamp[0] = glide(self.lamp, passed);
        self.hexes(d, q, &view, density, &sees, &sun.sees());
        let uniform = Uniform {
            view: view.matrix().to_cols_array(),
            sun_view: sun.view.to_cols_array(),
            back: view.matrix().inverse().to_cols_array(),
            eye: view.eye_at(),
            seconds,
            sun: light::SUN.into(),
            shadow_texel: sun.texel(),
            reach: [
                1. / sun.reach.x,
                1. / sun.reach.y,
                sun.reach.z,
                view.depth() * density,
            ],
            marks: self.marks,
            lamp: self.lamp[0],
            planks: [self.planks[0], self.planks[1], 0., 0.],
        };
        q.write_buffer(&self.light.uniform, 0, bytemuck::bytes_of(&uniform));
        let mut encoder = d.create_command_encoder(&Default::default());
        let list = self.wanted_pages(&view, density, bounds, &sees);
        let all = self.pages.moved().then(|| self.pages.places());
        self.ground
            .paint(d, q, &mut encoder, &self.light.blind, &list, all);
        if self.ground.groups.is_none() {
            return;
        }
        let targets = self.finish.targets(d, size);
        for sun in [true, false] {
            let color = wgpu::RenderPassColorAttachment {
                view: &targets.color,
                depth_slice: None,
                resolve_target: Some(&targets.picture),
                ops: Operations {
                    load: LoadOp::Clear(Color {
                        r: 0.05,
                        g: 0.03,
                        b: 0.02,
                        a: 1.,
                    }),
                    store: StoreOp::Discard,
                },
            };
            let colors = [Some(color)];
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if sun { "sun" } else { "board" }),
                color_attachments: if sun { &[] } else { &colors },
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: if sun {
                        &self.light.dark
                    } else {
                        &targets.depth
                    },
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(
                0,
                if sun {
                    &self.light.blind
                } else {
                    &self.light.lit
                },
                &[],
            );
            self.ground
                .draw(&mut pass, &self.shown[usize::from(sun)], sun);
            drop(pass);
            if sun {
                self.light.casters.find(&mut encoder, &self.light.blind);
            }
        }
        self.finish.draw(&mut encoder, &self.light.lit, screen);
        q.submit([encoder.finish()]);
    }

    fn wanted_pages(
        &mut self,
        view: &View,
        density: f32,
        bounds: land::Rect,
        sees: &impl Fn([f32; 3], f32) -> bool,
    ) -> Vec<(pages::Key, u32)> {
        let Some(sight) = &self.land.sight else {
            return vec![];
        };
        let [w, h] = sight.size;
        // A slope that faces the eye shows its paint larger than flat ground does.
        let steep = (0..w * h).filter_map(|i| {
            let more = match sight.tile(i as u32)?.0 {
                Terrain::Mountains => 2.2,
                Terrain::Hills => 0.8,
                _ => return None,
            };
            let at = geom::center(i % w, i / w);
            sees([at[0], at[1], 10.], 45.).then_some((at, more))
        });
        let bare = |[x0, y0, x1, y1]: land::Rect| {
            let row = |y: f32| (y / geom::ROW_H) as i32;
            let col = |x: f32| (x / geom::HEX_W) as i32;
            let near = |r: i32, c: i32| {
                let [x, y] = geom::center(c, r);
                x + 40. > x0 && x - 40. < x1 && y + 40. > y0 && y - 40. < y1
            };
            let mut hexes = ((row(y0) - 1).max(0)..=(row(y1) + 1).min(h - 1)).flat_map(|r| {
                ((col(x0) - 2).max(0)..=(col(x1) + 1).min(w - 1)).map(move |c| (r, c))
            });
            !hexes.any(|(r, c)| near(r, c) && sight.tile((r * w + c) as u32).is_some())
        };
        self.pages.next(view, density, bounds, steep, bare)
    }

    /// The hexes in sight, each as fine as its land and its size on the screen ask for, and the sides they show.
    fn hexes(
        &mut self,
        d: &Device,
        q: &Queue,
        view: &View,
        density: f32,
        sees: &impl Fn([f32; 3], f32) -> bool,
        sunlit: &impl Fn([f32; 3], f32) -> bool,
    ) {
        let Some(sight) = &self.land.sight else {
            return;
        };
        let [w, h] = sight.size;
        let near = scale(view, density);
        /// The hexes at each of three finenesses, and the cut sides of the board.
        type Lists = ([Vec<[f32; 2]>; 3], Vec<[f32; 3]>);
        let mut lists: [Lists; 2] = Default::default();
        for i in 0..w * h {
            let Some((terrain, ..)) = sight.tile(i as u32) else {
                continue;
            };
            let at = geom::center(i % w, i / w);
            let middle = [at[0], at[1], 12.];
            let shown = [sees(middle, 60.), sunlit(middle, 60.)];
            if shown == [false; 2] {
                continue;
            }
            let finer = |a, b| {
                let px = near(middle);
                if px > a {
                    0
                } else if px > b {
                    1
                } else {
                    2
                }
            };
            let cut = match terrain {
                Terrain::Mountains => finer(1.9, 0.9),
                Terrain::Hills => finer(3.6, 1.1),
                Terrain::Ocean | Terrain::Coast => 2,
                _ => finer(7., 2.),
            };
            let next = |e| noise::neighbor_index(i as usize, e, w, h);
            let open = |e: &usize| next(*e).is_none_or(|n| sight.tiles[n].is_none());
            let sides: Vec<_> = (0..6)
                .filter(open)
                .map(|e| [at[0], at[1], e as f32 * std::f32::consts::FRAC_PI_3])
                .collect();
            for (list, _) in lists.iter_mut().zip(shown).filter(|(_, shown)| *shown) {
                list.0[cut].push(at);
                list.1.extend(&sides);
            }
        }
        for (shown, (hexes, cuts)) in self.shown.iter_mut().zip(lists) {
            for (rows, list) in shown.hexes.iter_mut().zip(hexes) {
                rows.set(d, q, &list);
            }
            shown.cuts.set(d, q, &cuts);
        }
    }
}

/// Device pixels to a map unit at a place on the board.
fn scale(view: &View, density: f32) -> impl Fn([f32; 3]) -> f32 + use<> {
    let (eye, depth) = (glam::Vec3::from(view.eye_at()), view.depth() * density);
    move |at| depth / eye.distance(at.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamp_glides_to_new_land_and_comes_to_rest() {
        let to = [500., -120., 300., 90.];
        // A sharp screen, a slow one, and a stopped clock.
        for (passed, frames) in [(1. / 60., 480), (0.05, 160), (0., 480)] {
            let mut at = [0.; 4];
            for n in 0..frames {
                let next = glide([at, to], passed);
                let step = (next[0] - at[0]) / to[0];
                assert!((0. ..0.06).contains(&step), "frame {n} jumps by {step}");
                at = next;
            }
            assert_eq!(at, to);
        }
    }
}
