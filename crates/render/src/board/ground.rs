//! The ground's textures, its stored pages and the meshes that carry them (ground.wgsl).
use super::crops::{self, Crops};
use super::gpu::{self, Draw, Halver, Into, Picture, Rows};
use super::land::{Land, Rect};
use super::pack::Pictures;
use super::pages::{self, Key, PAGE, RIM};
use std::ops::Range;
use wgpu::{
    AddressMode, BindGroup, BindGroupLayout, BindingResource, Buffer, BufferUsages, Color,
    CommandEncoder, Device, Extent3d, IndexFormat, LoadOp, Origin3d, Queue, RenderPass,
    RenderPipeline, TexelCopyTextureInfo, Texture, TextureFormat, TextureUsages,
    TextureViewDimension, VertexStepMode, util::DeviceExt, vertex_attr_array,
};

/// A painted ground's side, one texel to a map unit.
const SIDE: u32 = 1024;
/// The names the host installs the paintings by, in the order of `land::open_ground`.
const GROUNDS: [&str; 4] = ["Plains", "Grassland", "Desert", "Tundra"];
/// Pages are painted on a sheet this large, then copied to their places.
const SHEET: [u32; 2] = [2048, 1024];
const PAGE_LEVELS: u32 = 3;
/// Cuts along a hex's side, finest first. Each divides the one before.
const CUTS: [i32; 3] = [24, 12, 6];

const PAINT: TextureUsages = TextureUsages::TEXTURE_BINDING
    .union(TextureUsages::COPY_DST)
    .union(TextureUsages::RENDER_ATTACHMENT);
const DATA: TextureUsages = TextureUsages::TEXTURE_BINDING.union(TextureUsages::COPY_DST);

struct Mesh {
    corners: Buffer,
    order: Buffer,
    count: u32,
}

pub struct Ground {
    halver: Halver,
    halve: RenderPipeline,
    halve_srgb: Option<RenderPipeline>,
    find_lines: RenderPipeline,
    pub layouts: [BindGroupLayout; 2],
    heights: Texture,
    lay: Texture,
    /// Another map's lie of the land, with nothing in it yet.
    blank: bool,
    hexes: Texture,
    shore: Texture,
    grounds: Texture,
    wonders: Texture,
    yards: Texture,
    pub store: Texture,
    ready: Texture,
    sheet: Texture,
    marks: Texture,
    /// Where the marks have a line, block by block.
    lines: Texture,
    clamped: wgpu::Sampler,
    repeated: wgpu::Sampler,
    /// Rebuilt when any texture above is replaced.
    pub groups: Option<[BindGroup; 2]>,
    page: RenderPipeline,
    list: Rows,
    crops: Crops,
    page_and_crops: RenderPipeline,
    meshes: [Mesh; 3],
    pipes: Pipes,
}

struct Pipes {
    ground: RenderPipeline,
    ground_sun: RenderPipeline,
    skirt: RenderPipeline,
    floor: RenderPipeline,
}

/// One frame's hexes at each fineness, then the sides of them that face the unknown, for the eye or for the sun.
#[derive(Default)]
pub struct Shown {
    pub hexes: [Rows; 3],
    pub open: Rows,
}

fn data(d: &Device, label: &str, size: [u32; 2], format: TextureFormat) -> Texture {
    let [w, h] = size;
    let picture = Picture {
        label,
        size: [w, h, 1],
        mips: 1,
        samples: 1,
        format,
        usage: DATA,
    };
    picture.make(d)
}

/// A hex cut into `n` along each side: its corners, and 6 n squared triangles.
fn hex(n: i32) -> (Vec<[f32; 2]>, Vec<u32>) {
    let mut corners = Vec::new();
    let mut at = std::collections::BTreeMap::new();
    // Steps along two of the hex's three axes. The corners of the map's hexes lie due north and south.
    for q in -n..=n {
        for r in (-n).max(-q - n)..=n.min(n - q) {
            at.insert((q, r), corners.len() as u32);
            let (q, r) = (q as f32 / n as f32, r as f32 / n as f32);
            corners.push([31.176_915 * r, 36. * (q + r / 2.)]);
        }
    }
    let mut order = Vec::new();
    for (&(q, r), &a) in &at {
        for pair in [[(q + 1, r), (q, r + 1)], [(q + 1, r - 1), (q + 1, r)]] {
            if let [Some(&b), Some(&c)] = pair.map(|k| at.get(&k)) {
                order.extend([a, b, c]);
            }
        }
    }
    (corners, order)
}

impl Mesh {
    fn hex(d: &Device, n: i32) -> Self {
        let (corners, order) = hex(n);
        let make = |contents, usage| {
            let label = Some("hex");
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label,
                contents,
                usage,
            })
        };
        Self {
            corners: make(bytemuck::cast_slice(&corners), BufferUsages::VERTEX),
            order: make(bytemuck::cast_slice(&order), BufferUsages::INDEX),
            count: order.len() as u32,
        }
    }
}

/// Combined WGSL source for the ground shader module, shared with async pipeline pre-compilation.
pub fn wgsl() -> String {
    [
        include_str!("light.wgsl"),
        include_str!("ground_shared.wgsl"),
        include_str!("ground.wgsl"),
        include_str!("water.wgsl"),
        include_str!("wind.wgsl"),
        include_str!("crops.wgsl"),
    ]
    .join("\n")
}

/// Incremental builder for [`Ground`] so WebGPU can yield between heavy shader/pipeline compilations.
pub struct GroundBuilder {
    light: BindGroupLayout,
    blind: BindGroupLayout,
    pub layouts: [BindGroupLayout; 2],
    crops: Crops,
    halver: Option<Halver>,
    halve: Option<RenderPipeline>,
    find_lines: Option<RenderPipeline>,
    module: Option<wgpu::ShaderModule>,
    ground: Option<RenderPipeline>,
    ground_sun: Option<RenderPipeline>,
    skirt: Option<RenderPipeline>,
    floor: Option<RenderPipeline>,
    page: Option<RenderPipeline>,
    page_and_crops: Option<RenderPipeline>,
    step: usize,
}

impl GroundBuilder {
    pub fn new(d: &Device, light: &BindGroupLayout, blind: &BindGroupLayout) -> Self {
        use TextureViewDimension::{D2, D2Array};
        let layouts = [
            gpu::layout(
                d,
                &[
                    gpu::float(D2),
                    gpu::float(D2),
                    gpu::INTEGER,
                    gpu::float(D2),
                    gpu::FILTERING,
                    gpu::float(D2Array),
                    gpu::FILTERING,
                    gpu::float(D2Array),
                    gpu::float(D2Array),
                ],
            ),
            gpu::layout(
                d,
                &[
                    gpu::float(D2Array),
                    gpu::INTEGER,
                    gpu::float(D2),
                    gpu::float(D2),
                ],
            ),
        ];
        let crops = Crops::new(d, SHEET, PAGE_LEVELS);
        Self {
            light: light.clone(),
            blind: blind.clone(),
            layouts,
            crops,
            halver: None,
            halve: None,
            find_lines: None,
            module: None,
            ground: None,
            ground_sun: None,
            skirt: None,
            floor: None,
            page: None,
            page_and_crops: None,
            step: 0,
        }
    }

    /// Perform one small unit of ground shader/pipeline compilation. Returns true once finished.
    pub fn step(&mut self, d: &Device) -> bool {
        let plain = TextureFormat::Rgba8Unorm;
        let row = |array_stride, step_mode, attributes| wgpu::VertexBufferLayout {
            array_stride,
            step_mode,
            attributes,
        };
        let (each, one) = (VertexStepMode::Vertex, VertexStepMode::Instance);
        let corner = vertex_attr_array![0 => Float32x2];
        let place = vertex_attr_array![1 => Float32x2];
        let edge = vertex_attr_array![1 => Float32x3];
        let spot = vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let hexes = [row(8, each, &corner[..]), row(8, one, &place[..])];
        let edges = [row(12, one, &edge[..])];
        let spots = [row(32, one, &spot[..])];
        match self.step {
            0 => {
                let code = wgsl();
                self.module = Some(gpu::module(d, "ground", &[&code]));
                let halver = Halver::new(d);
                self.halve = Some(halver.pipeline(d, plain));
                self.find_lines = Some(halver.draws(d, "lines", TextureFormat::R8Unorm));
                self.halver = Some(halver);
            }
            1 => {
                let module = self.module.as_ref().unwrap();
                // The ground heightfield triangles wind CCW in the left-handed eye projection.
                self.ground = Some(
                    Draw {
                        module,
                        groups: &[
                            &self.light,
                            &self.layouts[0],
                            &self.layouts[1],
                            &self.crops.layout,
                        ],
                        vertex: "ground",
                        fragment: Some("ground_color"),
                        buffers: &hexes,
                        strip: false,
                    }
                    .pipeline_culled(d, Into::Picture, wgpu::FrontFace::Ccw),
                );
            }
            2 => {
                let module = self.module.as_ref().unwrap();
                // Keep ground_sun two-sided so explored-boundary mountain back-slopes still cast shadows.
                self.ground_sun = Some(
                    Draw {
                        module,
                        groups: &[&self.blind, &self.layouts[0]],
                        vertex: "ground_sun",
                        fragment: None,
                        buffers: &hexes,
                        strip: false,
                    }
                    .pipeline(d, Into::Sun),
                );
                let draw = |vertex, fragment, buffers, strip| {
                    Draw {
                        module,
                        groups: &[
                            &self.light,
                            &self.layouts[0],
                            &self.layouts[1],
                            &self.crops.layout,
                        ],
                        vertex,
                        fragment,
                        buffers,
                        strip,
                    }
                    .pipeline(d, Into::Picture)
                };
                self.skirt = Some(draw("skirt", Some("veil_color"), &edges, true));
                self.floor = Some(draw("floor_of_fog", Some("veil_color"), &[], true));
            }
            3 => {
                let module = self.module.as_ref().unwrap();
                self.page = Some(
                    Draw {
                        module,
                        groups: &[&self.blind, &self.layouts[0]],
                        vertex: "page",
                        fragment: Some("paint_page"),
                        buffers: &spots,
                        strip: true,
                    }
                    .pipeline(d, Into::Flat(plain)),
                );
            }
            4 => {
                let module = self.module.as_ref().unwrap();
                let both = Into::Two([plain, crops::FORMAT]);
                self.page_and_crops = Some(
                    Draw {
                        module,
                        groups: &[&self.blind, &self.layouts[0]],
                        vertex: "page",
                        fragment: Some("paint_page_and_crops"),
                        buffers: &spots,
                        strip: true,
                    }
                    .pipeline(d, both),
                );
            }
            _ => return true,
        }
        self.step += 1;
        self.step >= 5
    }

    pub fn finish(self, d: &Device) -> Ground {
        let paint = |label, size: [u32; 3], mips, format| {
            let picture = Picture {
                label,
                size,
                mips,
                samples: 1,
                format,
                usage: PAINT,
            };
            picture.make(d)
        };
        let plain = TextureFormat::Rgba8Unorm;
        let small = |label, format| data(d, label, [1, 1], format);
        let layers = GROUNDS.len() as u32;
        let sheet = Picture {
            label: "page sheet",
            size: [SHEET[0], SHEET[1], 1],
            mips: PAGE_LEVELS,
            samples: 1,
            format: plain,
            usage: PAINT | TextureUsages::COPY_SRC,
        };
        Ground {
            halve: self.halve.expect("GroundBuilder::step incomplete"),
            halve_srgb: None,
            find_lines: self.find_lines.expect("GroundBuilder::step incomplete"),
            halver: self.halver.expect("GroundBuilder::step incomplete"),
            heights: small("heights", TextureFormat::R16Float),
            lay: small("lie of the land", plain),
            blank: false,
            hexes: small("hexes", TextureFormat::Rgba16Uint),
            shore: small("shores", plain),
            grounds: paint(
                "painted grounds",
                [SIDE, SIDE, layers],
                SIDE.ilog2() + 1,
                TextureFormat::Rgba8UnormSrgb,
            ),
            wonders: small("wonders", TextureFormat::Rgba8UnormSrgb),
            yards: small("yards", TextureFormat::Rgba8Unorm),
            store: paint("stored ground", [1, 1, 1], 1, plain),
            ready: small("page table", TextureFormat::Rgba8Uint),
            sheet: sheet.make(d),
            marks: paint("page marks", [1, 1, 1], 1, plain),
            lines: paint("lines", [1, 1, 1], 1, TextureFormat::R8Unorm),
            clamped: gpu::sampler(d, AddressMode::ClampToEdge, 8),
            repeated: gpu::sampler(d, AddressMode::Repeat, 8),
            groups: None,
            page: self.page.expect("GroundBuilder::step incomplete"),
            crops: self.crops,
            page_and_crops: self.page_and_crops.expect("GroundBuilder::step incomplete"),
            list: Rows::default(),
            meshes: CUTS.map(|n| Mesh::hex(d, n)),
            pipes: Pipes {
                ground: self.ground.expect("GroundBuilder::step incomplete"),
                ground_sun: self.ground_sun.expect("GroundBuilder::step incomplete"),
                skirt: self.skirt.expect("GroundBuilder::step incomplete"),
                floor: self.floor.expect("GroundBuilder::step incomplete"),
            },
            layouts: self.layouts,
        }
    }
}

impl Ground {
    pub fn builder(d: &Device, light: &BindGroupLayout, blind: &BindGroupLayout) -> GroundBuilder {
        GroundBuilder::new(d, light, blind)
    }

    /// Make room for another map, all of it still to come.
    pub fn resize(&mut self, d: &Device, land: &Land, size: [i32; 2]) {
        // The last player's shores are not this one's to see.
        self.shore = data(d, "shores", [1, 1], TextureFormat::Rgba8Unorm);
        // Nor is their paint: a steep place's reading can reach just past its own page, into one not painted yet.
        self.store.destroy();
        let [across, down, deep] = pages::GRID;
        let store = Picture {
            label: "stored ground",
            size: [across * PAGE, down * PAGE, deep],
            mips: PAGE_LEVELS,
            samples: 1,
            format: TextureFormat::Rgba8Unorm,
            usage: PAINT,
        };
        self.store = store.make(d);
        self.crops.resize(d, PAGE_LEVELS);
        let [w, h] = land.grid.map(|v| v as u32);
        self.heights = data(d, "heights", [w, h], TextureFormat::R16Float);
        let lay = Picture {
            label: "lie of the land",
            size: [w, h, 1],
            mips: w.min(h).ilog2().max(1),
            samples: 1,
            format: TextureFormat::Rgba8Unorm,
            usage: PAINT,
        };
        self.lay = lay.make(d);
        self.blank = true;
        let size = size.map(|v| v as u32);
        self.hexes = data(d, "hexes", size, TextureFormat::Rgba16Uint);
        let pages = [w, h].map(|v| ((v as f32 + 2. * 16.) / pages::side(0)).ceil() as u32);
        let table = [pages[0], pages[1] * pages::LEVELS as u32];
        self.ready = data(d, "page table", table, TextureFormat::Rgba8Uint);
        self.groups = None;
    }

    /// Send the land that has changed, at most so many squares of it, and give back its rectangles.
    pub fn lay(&mut self, d: &Device, q: &Queue, land: &mut Land, most: usize) -> Vec<Rect> {
        if std::mem::take(&mut self.blank) {
            // Level ground where nothing is known, so that no slope shows from far off where the known land ends.
            let mut encoder = d.create_command_encoder(&Default::default());
            for level in 0..self.lay.mip_level_count() {
                let flat = Color {
                    r: 0.5,
                    g: 0.5,
                    b: 1.,
                    a: 0.,
                };
                let to = gpu::level(&self.lay, 0, level);
                drop(gpu::pass_over(&mut encoder, &to, LoadOp::Clear(flat)));
            }
            q.submit([encoder.finish()]);
        }
        let mut parts = land.raise(most);
        for &part in &parts {
            let z = rows(part, |i, j| half(land.sample(i, j)));
            let part = part.map(|v| v as u32);
            gpu::write(q, &self.heights, part, bytemuck::cast_slice(&z));
        }
        // A slope reads the heights beside it, so the samples round a new part have a new one too.
        for part in &mut parts {
            let [x, y, w, h] = *part;
            let (left, top) = (x.saturating_sub(1), y.saturating_sub(1));
            let (right, low) = ((x + w + 1).min(land.grid[0]), (y + h + 1).min(land.grid[1]));
            *part = [left, top, right - left, low - top];
            let lay = rows(*part, |i, j| land.lay(i, j));
            let part = part.map(|v| v as u32);
            gpu::write(q, &self.lay, part, bytemuck::cast_slice(&lay));
        }
        let first = |k: usize| parts.iter().map(|s| s[k] as u32).min();
        let last = |k: usize| parts.iter().map(|s| (s[k] + s[k + 2]) as u32).max();
        let (Some(x), Some(y), Some(x1), Some(y1)) = (first(0), first(1), last(0), last(1)) else {
            return vec![];
        };
        // One pass a level over all that changed: a pass for every part would be thousands on a new map.
        let mut encoder = d.create_command_encoder(&Default::default());
        let part = Some([x, y, x1 - x, y1 - y]);
        self.halver
            .run(d, &mut encoder, &self.halve, &self.lay, 0, part);
        q.submit([encoder.finish()]);
        let place =
            |[x, y, w, h]: [usize; 4]| [x, y, x + w, y + h].map(|v| v as f32 - super::land::MARGIN);
        parts.into_iter().map(place).collect()
    }

    pub fn write_hexes(&self, q: &Queue, hexes: &[[u16; 4]]) {
        let all = [0, 0, self.hexes.width(), self.hexes.height()];
        gpu::write(q, &self.hexes, all, bytemuck::cast_slice(hexes));
    }

    pub fn write_shore(
        &mut self,
        d: &Device,
        q: &Queue,
        size: [u32; 2],
        place: [u32; 4],
        bytes: &[u8],
    ) {
        if [self.shore.width(), self.shore.height()] != size {
            self.shore = data(d, "shores", size, TextureFormat::Rgba8Unorm);
            self.groups = None;
        }
        gpu::write(q, &self.shore, place, bytes);
    }

    /// Take one painting. `copy` puts it in the place it is given, [`SIDE`] texels square.
    pub fn install(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        copy: impl FnOnce(TexelCopyTextureInfo),
    ) -> Result<(), &'static str> {
        let layer = GROUNDS
            .iter()
            .position(|g| *g == name)
            .ok_or("Unknown ground")? as u32;
        copy(TexelCopyTextureInfo {
            origin: Origin3d {
                x: 0,
                y: 0,
                z: layer,
            },
            ..self.grounds.as_image_copy()
        });
        let halve = self
            .halve_srgb
            .get_or_insert_with(|| self.halver.pipeline(d, TextureFormat::Rgba8UnormSrgb));
        let mut encoder = d.create_command_encoder(&Default::default());
        self.halver
            .run(d, &mut encoder, halve, &self.grounds, layer, None);
        q.submit([encoder.finish()]);
        Ok(())
    }

    /// Take the natural wonders' own paint, a layer each.
    pub fn wonders(&mut self, d: &Device, q: &Queue, pictures: Pictures) -> Result<(), String> {
        let (side, names) = (super::wonders::PAINT, super::wonders::paints());
        let format = TextureFormat::Rgba8UnormSrgb;
        let count = names.len() as u32;
        let paint = Picture {
            label: "wonders",
            size: [side, side, count],
            mips: 4,
            samples: 1,
            format,
            usage: PAINT,
        }
        .make(d);
        for (z, name) in (0..).zip(&names) {
            let to = wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d { x: 0, y: 0, z },
                ..paint.as_image_copy()
            };
            pictures(name, [side, side], to)?;
        }
        let halve = self
            .halve_srgb
            .get_or_insert_with(|| self.halver.pipeline(d, format));
        let mut encoder = d.create_command_encoder(&Default::default());
        for layer in 0..count {
            self.halver.run(d, &mut encoder, halve, &paint, layer, None);
        }
        q.submit([encoder.finish()]);
        (self.wonders, self.groups) = (paint, None);
        Ok(())
    }

    /// Take the maps of the ground round each land work, a layer each.
    pub fn yards(&mut self, d: &Device, q: &Queue, maps: &[[u8; 4]]) {
        let side = super::works::YARD;
        let size = [side, side, maps.len() as u32 / (side * side)];
        let yards = Picture {
            label: "yards",
            size,
            mips: 1,
            samples: 1,
            format: TextureFormat::Rgba8Unorm,
            usage: DATA,
        }
        .make(d);
        let rows = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * side),
            rows_per_image: Some(side),
        };
        let bytes = bytemuck::cast_slice(maps);
        q.write_texture(yards.as_image_copy(), bytes, rows, yards.size());
        (self.yards, self.groups) = (yards, None);
    }

    /// Take the page's marks, colour already multiplied by cover, each texel so many map units wide. `copy` puts them in
    /// the place it is given.
    pub fn mark(
        &mut self,
        d: &Device,
        q: &Queue,
        size: [u32; 2],
        texel: f32,
        copy: impl FnOnce(TexelCopyTextureInfo),
    ) {
        if [self.marks.width(), self.marks.height()] != size {
            let marks = Picture {
                label: "page marks",
                size: [size[0], size[1], 1],
                mips: size[0].max(size[1]).ilog2() + 1,
                samples: 1,
                format: TextureFormat::Rgba8Unorm,
                usage: PAINT,
            };
            self.marks = marks.make(d);
            self.groups = None;
        }
        copy(self.marks.as_image_copy());
        let mut encoder = d.create_command_encoder(&Default::default());
        self.halver
            .run(d, &mut encoder, &self.halve, &self.marks, 0, None);
        // Look for lines where a texel is 2 to 4 units wide, less than any border.
        let last = self.marks.mip_level_count() - 1;
        let from = ((4. / texel).log2().floor().max(0.) as u32).min(last);
        let blocks = size.map(|s| ((s >> from).max(1) / 8).max(1));
        if [self.lines.width(), self.lines.height()] != blocks {
            let lines = Picture {
                label: "lines",
                size: [blocks[0], blocks[1], 1],
                mips: 1,
                samples: 1,
                format: TextureFormat::R8Unorm,
                usage: PAINT,
            };
            self.lines = lines.make(d);
            self.groups = None;
        }
        let above = BindingResource::TextureView(&gpu::level(&self.marks, 0, from));
        let group = gpu::bind(d, &self.halver.layout, &[above]);
        let to = gpu::level(&self.lines, 0, 0);
        let mut pass = gpu::pass_over(&mut encoder, &to, wgpu::LoadOp::Load);
        pass.set_pipeline(&self.find_lines);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        q.submit([encoder.finish()]);
    }

    /// Build what a frame binds, if a texture has been replaced since the last.
    pub fn bind(&mut self, d: &Device) {
        if self.groups.is_some() {
            return;
        }
        let view = |t: &Texture| t.create_view(&Default::default());
        let [heights, lay, hexes, shore] =
            [&self.heights, &self.lay, &self.hexes, &self.shore].map(view);
        let [ready, marks, lines] = [&self.ready, &self.marks, &self.lines].map(view);
        let [grounds, wonders, yards, store] =
            [&self.grounds, &self.wonders, &self.yards, &self.store].map(gpu::layers);
        use BindingResource::{Sampler, TextureView};
        let land = [
            TextureView(&heights),
            TextureView(&lay),
            TextureView(&hexes),
            TextureView(&shore),
            Sampler(&self.clamped),
            TextureView(&grounds),
            Sampler(&self.repeated),
            TextureView(&wonders),
            TextureView(&yards),
        ];
        let store = [
            TextureView(&store),
            TextureView(&ready),
            TextureView(&marks),
            TextureView(&lines),
        ];
        self.groups = Some([
            gpu::bind(d, &self.layouts[0], &land),
            gpu::bind(d, &self.layouts[1], &store),
        ]);
    }

    /// Paint these pages, then tell the shader where every page lies.
    pub fn paint(
        &mut self,
        d: &Device,
        q: &Queue,
        encoder: &mut CommandEncoder,
        blind: &BindGroup,
        list: &[(Key, u32)],
        all: Option<impl Iterator<Item = (Key, u32)>>,
    ) {
        let Some([land, _]) = &self.groups else {
            return;
        };
        let Some(all) = all else { return };
        let across = (SHEET[0] / PAGE) as usize;
        let spot = |(n, &(k, _)): (usize, &(Key, u32)), mip: u32| {
            let scale = pages::FINEST / (1 << k.0) as f32;
            let [w, h] = SHEET.map(|s| 2. * PAGE as f32 / s as f32);
            let [x, y] = pages::corner(k).map(|v| v - RIM as f32 / scale);
            let (col, row) = ((n % across) as f32, (n / across) as f32);
            let side = PAGE as f32 / scale;
            let own = scale / (1 << mip) as f32;
            [col * w - 1., 1. - row * h, w, -h, x, y, side, own]
        };
        // A page's smaller copies are painted too, each as fine as it is, or the fine strokes would show from far off as fur.
        let spots: Vec<[f32; 8]> = (0..PAGE_LEVELS)
            .flat_map(|mip| list.iter().enumerate().map(move |page| spot(page, mip)))
            .collect();
        self.list.set(d, q, &spots);
        if let Some(rows) = self.list.get() {
            let count = list.len() as u32;
            for mip in 0..PAGE_LEVELS {
                let sheet = gpu::level(&self.sheet, 0, mip);
                let black = LoadOp::Clear(Color::BLACK);
                let mut pass;
                // The mask has no level as fine as the page's first.
                if let Some(level) = mip.checked_sub(crops::FIRST) {
                    let crops = gpu::level(&self.crops.sheet, 0, level);
                    pass = gpu::pass_over_all(encoder, &[&sheet, &crops], black);
                    pass.set_pipeline(&self.page_and_crops);
                } else {
                    pass = gpu::pass_over(encoder, &sheet, black);
                    pass.set_pipeline(&self.page);
                }
                pass.set_bind_group(0, blind, &[]);
                pass.set_bind_group(1, land, &[]);
                pass.set_vertex_buffer(0, rows.slice(..));
                pass.draw(0..4, mip * count..(mip + 1) * count);
            }
        }
        let [gx, gy, _] = pages::GRID;
        let spot = |place: u32| [place % gx, place / gx % gy, place / gx / gy];
        for (n, &(_, place)) in list.iter().enumerate() {
            let [x, y, z] = spot(place);
            let (col, row) = ((n % across) as u32, (n / across) as u32);
            let paint = (0..PAGE_LEVELS).map(|mip| (&self.sheet, &self.store, mip, 0));
            let crops = (crops::FIRST..PAGE_LEVELS)
                .map(|mip| (&self.crops.sheet, &self.crops.store, mip, crops::FIRST));
            for (sheet, store, mip, first) in paint.chain(crops) {
                let (side, mip_level) = (PAGE >> mip, mip - first);
                let at = |texture, [x, y, z]: [u32; 3]| TexelCopyTextureInfo {
                    texture,
                    mip_level,
                    origin: Origin3d {
                        x: x * side,
                        y: y * side,
                        z,
                    },
                    aspect: wgpu::TextureAspect::All,
                };
                encoder.copy_texture_to_texture(
                    at(sheet, [col, row, 0]),
                    at(store, [x, y, z]),
                    Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        let [w, h] = [self.ready.width(), self.ready.height()];
        let block = h / pages::LEVELS as u32;
        let mut table = vec![[0u8; 4]; (w * h) as usize];
        for ((level, x, y), place) in all {
            if (0..w as i32).contains(&x) && (0..block as i32).contains(&y) {
                let [px, py, pz] = spot(place).map(|v| v as u8);
                let row = level as u32 * block + y as u32;
                table[(row * w + x as u32) as usize] = [px, py, pz, 1];
            }
        }
        gpu::write(q, &self.ready, [0, 0, w, h], bytemuck::cast_slice(&table));
    }

    /// Draw the hexes, and for the eye the fog past them.
    pub fn draw(&self, pass: &mut RenderPass, shown: &Shown, sun: bool) {
        let Some([land, store]) = &self.groups else {
            return;
        };
        pass.set_bind_group(1, land, &[]);
        if !sun {
            pass.set_bind_group(2, store, &[]);
            pass.set_bind_group(3, &self.crops.group, &[]);
        }
        pass.set_pipeline(if sun {
            &self.pipes.ground_sun
        } else {
            &self.pipes.ground
        });
        for (mesh, hexes) in self.meshes.iter().zip(&shown.hexes) {
            if let Some(rows) = hexes.get() {
                pass.set_vertex_buffer(0, mesh.corners.slice(..));
                pass.set_vertex_buffer(1, rows.slice(..));
                pass.set_index_buffer(mesh.order.slice(..), IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.count, 0, 0..hexes.count);
            }
        }
        if !sun {
            if let Some(rows) = shown.open.get() {
                pass.set_pipeline(&self.pipes.skirt);
                pass.set_vertex_buffer(0, rows.slice(..));
                pass.draw(0..50, 0..shown.open.count);
            }
            pass.set_pipeline(&self.pipes.floor);
            pass.draw(0..4, 0..1);
        }
    }
}

/// What `of` says of every sample in a part, row by row. Each row is a call of its own for the reason `natural_square` in
/// land.rs is.
fn rows<T>([x, y, w, h]: [usize; 4], of: impl Fn(usize, usize) -> T) -> Vec<T> {
    #[inline(never)]
    fn row<T>(out: &mut Vec<T>, across: Range<usize>, j: usize, of: &impl Fn(usize, usize) -> T) {
        out.extend(across.map(|i| of(i, j)));
    }
    let mut out = Vec::with_capacity(w * h);
    (y..y + h).for_each(|j| row(&mut out, x..x + w, j, &of));
    out
}

/// A height as a half float. Heights run from about -2 to 64, so they are never out of its range.
fn half(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let power = (bits >> 23 & 0xff) as i32 - 112;
    if power <= 0 {
        return sign;
    }
    // The rounding may carry into the power, which is right.
    sign | (((power as u32) << 10 | bits >> 13 & 0x3ff) + (bits >> 12 & 1)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_keep_their_value_as_half_floats() {
        let known = [
            (0., 0),
            (1., 0x3c00),
            (-2., 0xc000),
            (0.5, 0x3800),
            (63.99999, 0x5400),
            (-1.4, 0xbd9a),
        ];
        for (v, bits) in known {
            assert_eq!(half(v), bits, "{v}");
        }
    }

    #[test]
    fn a_cut_hex_fills_the_whole_hex_once() {
        for n in CUTS {
            let (corners, order) = hex(n);
            let mut own: Vec<_> = order.as_chunks::<3>().0.to_vec();
            own.iter_mut().for_each(|t| t.sort_unstable());
            own.sort_unstable();
            own.dedup();
            assert_eq!(own.len() as i32, 6 * n * n);
            let area: f32 = order
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| {
                    let [a, b, c] = t.map(|k| corners[k as usize]);
                    let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                    cross.abs() / 2.
                })
                .sum();
            assert!((area - 62.35383 * 54.).abs() < 1., "{area}");
            let far = corners.iter().map(|c| c[0].abs()).fold(0., f32::max);
            assert!((far - 31.176_915).abs() < 0.001, "{far}");
        }
    }

    #[test]
    fn hex_triangles_wind_consistently_for_backface_culling() {
        for n in CUTS {
            let (corners, order) = hex(n);
            for t in order.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|k| corners[k as usize]);
                // In left-handed (x east, y south) ground coordinates, negative 2D cross product
                // projects CCW in View::matrix for eye-pass backface culling.
                let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                assert!(cross < -1e-3, "n={n} tri={t:?} cross={cross}");
            }
        }
    }
}
