//! The ground's textures, its stored pages and the meshes that carry them (ground.wgsl).
use super::cliff;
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
    own_layouts: [BindGroupLayout; 2],
    heights: Texture,
    lay: Texture,
    /// Another map's lie of the land, with nothing in it yet.
    blank: bool,
    hexes: Texture,
    shore: Texture,
    grounds: Texture,
    wonders: Texture,
    yards: Texture,
    cliff: Texture,
    ledges: Texture,
    pub store: Texture,
    ready: Texture,
    sheet: Texture,
    marks: Texture,
    /// Where the marks have a line, block by block.
    lines: Texture,
    /// The marks and lines that show are also kept elsewhere.
    shared: bool,
    clamped: wgpu::Sampler,
    repeated: wgpu::Sampler,
    /// Rebuilt when any texture above is replaced. `groups` holds the slimmed shared bindings
    /// for models, fish, afloat and rings; `own_groups` holds the full bindings for ground.wgsl.
    pub groups: Option<[BindGroup; 2]>,
    own_groups: Option<[BindGroup; 2]>,
    /// What only the painting of pages reads: the scanned rock. It is made together with `groups`.
    rock: (BindGroupLayout, Option<BindGroup>),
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
        include_str!("cover.wgsl"),
        include_str!("crag.wgsl"),
        include_str!("water.wgsl"),
        include_str!("wind.wgsl"),
        include_str!("crops.wgsl"),
    ]
    .join("\n")
}

#[cfg(not(target_arch = "wasm32"))]
impl super::Board {
    /// Replace the scan with level stone after drawing, to test where it shows.
    #[doc(hidden)]
    pub fn flatten_hill_stone(&mut self, q: &Queue) {
        let side = cliff::LEDGE as u32;
        gpu::write(
            q,
            &self.ground.ledges,
            [0, 0, side, side],
            &vec![128; 4 * cliff::LEDGE * cliff::LEDGE],
        );
        self.pages.change([f32::MIN, f32::MIN, f32::MAX, f32::MAX]);
    }
}

fn layout_at(d: &Device, entries: &[(u32, wgpu::BindingType)]) -> BindGroupLayout {
    let entries: Vec<_> = entries
        .iter()
        .map(|&(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &entries,
    })
}

fn bind_at(
    d: &Device,
    layout: &BindGroupLayout,
    entries: &[(u32, BindingResource<'_>)],
) -> BindGroup {
    let entries: Vec<_> = entries
        .iter()
        .map(|(binding, r)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: r.clone(),
        })
        .collect();
    d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

impl Ground {
    pub fn new(d: &Device, light: &BindGroupLayout, blind: &BindGroupLayout) -> Self {
        use TextureViewDimension::{D2, D2Array};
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
        // Full bindings for ground.wgsl (14 sampled textures total including light + crops).
        let own_layouts = [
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
        // Slimmed read-only board bindings for models, fish, afloat and rings: keeps exact
        // ground_shared.wgsl binding numbers while omitting the 5 ground-painting-only textures
        // (lay, grounds, wonders, yards, lines) so models.wgsl stays well under WebGPU's 16-texture limit.
        let layouts = [
            layout_at(
                d,
                &[
                    (0, gpu::float(D2)),
                    (2, gpu::INTEGER),
                    (3, gpu::float(D2)),
                    (4, gpu::FILTERING),
                    (6, gpu::FILTERING),
                ],
            ),
            layout_at(
                d,
                &[
                    (0, gpu::float(D2Array)),
                    (1, gpu::INTEGER),
                    (2, gpu::float(D2)),
                ],
            ),
        ];
        let rock = gpu::layout(d, &[gpu::float(D2), gpu::float(D2)]);
        let crops = Crops::new(d, SHEET, PAGE_LEVELS);
        let code = wgsl();
        let module = gpu::module(d, "ground", &[&code]);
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
        let draw = |vertex, fragment, buffers, strip| {
            Draw {
                module: &module,
                groups: &[light, &own_layouts[0], &own_layouts[1], &crops.layout],
                vertex,
                fragment,
                buffers,
                strip,
            }
            .pipeline(d, Into::Picture)
        };
        let (shape, brushes) = ([blind, &own_layouts[0]], [blind, &own_layouts[0], &rock]);
        // The sun's own pass has no picture of the sun to read, and pages are painted without light.
        let unlit = |groups, vertex, fragment, buffers, strip, into| {
            Draw {
                module: &module,
                groups,
                vertex,
                fragment,
                buffers,
                strip,
            }
            .pipeline(d, into)
        };
        let pipes = Pipes {
            // The ground heightfield triangles wind CCW in the left-handed eye projection.
            // Keep ground_sun two-sided so explored-boundary mountain back-slopes still cast shadows.
            ground: Draw {
                module: &module,
                groups: &[light, &own_layouts[0], &own_layouts[1], &crops.layout],
                vertex: "ground",
                fragment: Some("ground_color"),
                buffers: &hexes,
                strip: false,
            }
            .pipeline_culled(d, Into::Picture, wgpu::FrontFace::Ccw),
            ground_sun: unlit(&shape, "ground_sun", None, &hexes, false, Into::Sun),
            skirt: draw("skirt", Some("veil_color"), &edges, true),
            floor: draw("floor_of_fog", Some("veil_color"), &[], true),
        };
        let page = unlit(
            &brushes,
            "page",
            Some("paint_page"),
            &spots,
            true,
            Into::Flat(plain),
        );
        let page_and_crops = Some("paint_page_and_crops");
        let both = Into::Two([plain, crops::FORMAT]);
        let page_and_crops = unlit(&brushes, "page", page_and_crops, &spots, true, both);
        let halver = Halver::new(d);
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
        Self {
            halve: halver.pipeline(d, plain),
            halve_srgb: None,
            find_lines: halver.draws(d, "lines", TextureFormat::R8Unorm),
            halver,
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
            cliff: small("cliff", plain),
            ledges: paint(
                "hill ledges",
                [cliff::LEDGE as u32, cliff::LEDGE as u32, 1],
                1,
                plain,
            ),
            store: paint("stored ground", [1, 1, 1], 1, plain),
            ready: small("page table", TextureFormat::Rgba8Uint),
            sheet: sheet.make(d),
            marks: paint("page marks", [1, 1, 1], 1, plain),
            lines: paint("lines", [1, 1, 1], 1, TextureFormat::R8Unorm),
            shared: false,
            clamped: gpu::sampler(d, AddressMode::ClampToEdge, 8),
            repeated: gpu::sampler(d, AddressMode::Repeat, 8),
            groups: None,
            own_groups: None,
            rock: (rock, None),
            page,
            crops,
            page_and_crops,
            list: Rows::default(),
            meshes: CUTS.map(|n| Mesh::hex(d, n)),
            pipes,
            layouts,
            own_layouts,
        }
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
        self.own_groups = None;
    }

    /// Send the land that has changed, at most so many squares of it, and give back its rectangles.
    pub fn lay(&mut self, d: &Device, q: &Queue, land: &mut Land, most: usize) -> Vec<Rect> {
        if std::mem::take(&mut self.blank) {
            let side = cliff::LEDGE as u32;
            gpu::write(
                q,
                &self.ledges,
                [0, 0, side, side],
                bytemuck::cast_slice(&cliff::ledges()),
            );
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
            let lay = land.lay(*part);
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
            self.own_groups = None;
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
        (self.wonders, self.groups, self.own_groups) = (paint, None, None);
        Ok(())
    }

    /// Take the scanned rock of the high ranges.
    pub fn cliff(&mut self, d: &Device, q: &Queue, pictures: Pictures) -> Result<(), String> {
        let side = cliff::PAINT;
        let paint = Picture {
            label: "cliff",
            size: [side, side, 1],
            mips: side.ilog2() + 1,
            samples: 1,
            format: TextureFormat::Rgba8Unorm,
            usage: PAINT,
        }
        .make(d);
        pictures("paint.webp", [side; 2], paint.as_image_copy())?;
        let mut encoder = d.create_command_encoder(&Default::default());
        self.halver
            .run(d, &mut encoder, &self.halve, &paint, 0, None);
        q.submit([encoder.finish()]);
        (self.cliff, self.groups, self.own_groups) = (paint, None, None);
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
        (self.yards, self.groups, self.own_groups) = (yards, None, None);
    }

    /// One town has reached the same point in its transition as its houses.
    pub fn write_yard(&self, q: &Queue, index: usize, yard: &[[u8; 4]]) {
        let side = super::works::YARD;
        let mut dest = self.yards.as_image_copy();
        dest.origin.z = (super::works::YARDS + index) as u32;
        q.write_texture(
            dest,
            bytemuck::cast_slice(yard),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * side),
                rows_per_image: Some(side),
            },
            wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
        );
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
        // A page that is kept stays as it is.
        if self.shared || [self.marks.width(), self.marks.height()] != size {
            let old = std::mem::replace(&mut self.marks, Self::blank_marks(d, size));
            // Or a browser holds on to its memory until it next tidies up.
            if !self.shared {
                old.destroy();
            }
            self.groups = None;
            self.own_groups = None;
        }
        copy(self.marks.as_image_copy());
        self.read_marks(d, q, texel);
    }

    /// An empty page for [`Self::mark`], or for one that comes in parts.
    pub fn blank_marks(d: &Device, size: [u32; 2]) -> Texture {
        let marks = Picture {
            label: "page marks",
            size: [size[0], size[1], 1],
            mips: size[0].max(size[1]).ilog2() + 1,
            samples: 1,
            format: TextureFormat::Rgba8Unorm,
            usage: PAINT,
        };
        marks.make(d)
    }

    /// The marks that show and the lines found in them, to keep and to [`Self::lay_marks`] again.
    pub fn keep_marks(&mut self) -> [Texture; 2] {
        self.shared = true;
        [self.marks.clone(), self.lines.clone()]
    }

    pub fn lay_marks(&mut self, [marks, lines]: [Texture; 2]) {
        self.drop_own(&[&marks, &lines]);
        (self.marks, self.lines) = (marks, lines);
        self.groups = None;
        self.own_groups = None;
    }

    /// Free the marks that show if nothing keeps them, before others than `next` take their place.
    fn drop_own(&mut self, next: &[&Texture]) {
        for old in [&self.marks, &self.lines] {
            if !self.shared && !next.contains(&old) {
                old.destroy();
            }
        }
        self.shared = true;
    }

    /// Nobody keeps these pages any more. The one that shows is this ground's own again.
    pub fn let_go(&mut self, pages: impl Iterator<Item = Texture>) {
        for page in pages {
            if page != self.marks && page != self.lines {
                page.destroy();
            }
        }
        self.shared = false;
    }

    /// Take a page whose parts are all in, in place of the one that shows.
    pub fn take_marks(&mut self, d: &Device, q: &Queue, marks: Texture, texel: f32) {
        self.drop_own(&[&marks]);
        self.marks = marks;
        self.groups = None;
        self.own_groups = None;
        self.read_marks(d, q, texel);
    }

    fn read_marks(&mut self, d: &Device, q: &Queue, texel: f32) {
        let size = [self.marks.width(), self.marks.height()];
        let mut encoder = d.create_command_encoder(&Default::default());
        self.halver
            .run(d, &mut encoder, &self.halve, &self.marks, 0, None);
        // Look for lines where a texel is 2 to 4 units wide, less than any border.
        let last = self.marks.mip_level_count() - 1;
        let from = ((4. / texel).log2().floor().max(0.) as u32).min(last);
        let blocks = size.map(|s| ((s >> from).max(1) / 8).max(1));
        if self.shared || [self.lines.width(), self.lines.height()] != blocks {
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
            self.own_groups = None;
        }
        let above = BindingResource::TextureView(&gpu::level(&self.marks, 0, from));
        let group = gpu::bind(d, &self.halver.layout, &[above]);
        let to = gpu::level(&self.lines, 0, 0);
        let mut pass = gpu::pass_over(&mut encoder, &to, wgpu::LoadOp::Load);
        pass.set_pipeline(&self.find_lines);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.shared = false;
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
        let cliff = view(&self.cliff);
        let ledges = view(&self.ledges);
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
        let own_store = [
            TextureView(&store),
            TextureView(&ready),
            TextureView(&marks),
            TextureView(&lines),
        ];
        let shared_land = [
            (0, TextureView(&heights)),
            (2, TextureView(&hexes)),
            (3, TextureView(&shore)),
            (4, Sampler(&self.clamped)),
            (6, Sampler(&self.repeated)),
        ];
        let shared_store = [
            (0, TextureView(&store)),
            (1, TextureView(&ready)),
            (2, TextureView(&marks)),
        ];
        self.groups = Some([
            bind_at(d, &self.layouts[0], &shared_land),
            bind_at(d, &self.layouts[1], &shared_store),
        ]);
        self.own_groups = Some([
            gpu::bind(d, &self.own_layouts[0], &land),
            gpu::bind(d, &self.own_layouts[1], &own_store),
        ]);
        self.rock.1 = Some(gpu::bind(
            d,
            &self.rock.0,
            &[TextureView(&cliff), TextureView(&ledges)],
        ));
    }

    /// Paint one page of nothing with every shader that paints pages. A graphics chip may finish a shader only when it is first
    /// drawn with. On GitHub's Macs that held the first frame up for 2 to 4 seconds (#4487), so it is done before there is a map.
    pub fn warm(&mut self, d: &Device, q: &Queue, encoder: &mut CommandEncoder, blind: &BindGroup) {
        self.bind(d);
        self.fill_sheet(d, q, encoder, blind, &[((0, 0, 0), 0)]);
        // The map's own textures are still to come.
        self.groups = None;
        self.own_groups = None;
    }

    /// Paint these pages side by side on the sheet.
    fn fill_sheet(
        &mut self,
        d: &Device,
        q: &Queue,
        encoder: &mut CommandEncoder,
        blind: &BindGroup,
        list: &[(Key, u32)],
    ) {
        let (Some([land, _]), Some(rock)) = (
            self.own_groups.as_ref().filter(|_| self.groups.is_some()),
            &self.rock.1,
        ) else {
            return;
        };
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
                pass.set_bind_group(2, rock, &[]);
                pass.set_vertex_buffer(0, rows.slice(..));
                pass.draw(0..4, mip * count..(mip + 1) * count);
            }
        }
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
        let Some(all) = all else { return };
        if self.groups.is_none() {
            return;
        }
        self.fill_sheet(d, q, encoder, blind, list);
        let across = (SHEET[0] / PAGE) as usize;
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
        let Some([land, store]) = self.own_groups.as_ref().filter(|_| self.groups.is_some()) else {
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

    /// The Empire map and the flat 2D map have one look, written down once.
    #[test]
    fn the_paper_is_the_one_of_the_flat_map() {
        let look = include_str!("../../../../app/src/map/mapLook.json");
        let look: serde_json::Value = serde_json::from_str(look).unwrap();
        let rgb = |c: &serde_json::Value| {
            let hex = c.as_str().unwrap();
            [1, 3, 5].map(|i| f32::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.)
        };
        let wgsl = wgsl();
        let told = |name: &str| -> Vec<f32> {
            let line = wgsl.lines().find(|l| l.starts_with(name)).unwrap();
            let all = line.split_once('(').unwrap().1;
            let all = all.trim_end_matches(");").split(',');
            all.map(|v| v.parse().unwrap()).collect()
        };
        let near = |name: &str, want: &[f32]| {
            let got = told(name);
            let same = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.002);
            assert!(
                same && got.len() == want.len(),
                "{name}{got:?} is not {want:?}"
            );
        };
        let ground = &look["ground"];
        near("const PAPER =", &rgb(&ground["paper"]));
        near("const PAPER_PEN =", &rgb(&ground["coast"]));
        let [coast, ocean] = ["Coast", "Ocean"].map(|k| rgb(&ground["water"][k]));
        near(
            "const PAPER_SEA =",
            &[0, 1, 2].map(|i| (coast[i] + ocean[i]) / 2.),
        );
        let [own, sea] = ["ownWash", "waterWash"].map(|k| look["empire"][k].as_f64().unwrap());
        near("const PAPER_WASH =", &[own as f32, (own * sea) as f32]);
        let pen = format!("let wide = {}/zoom;", ground["coastPx"]);
        assert!(wgsl.contains(&pen), "{pen}");
    }

    /// Apple's compiler refuses the whole shader for a table of a struct that holds a vector (issue 4745). A browser gets by.
    #[test]
    fn tables_hold_plain_numbers_and_vectors_only() {
        let wgsl = wgsl();
        let tables: Vec<_> = wgsl
            .lines()
            .filter(|l| l.starts_with("const "))
            .filter_map(|l| Some(l.split_once("array<")?.1.split([',', '>']).next()?.trim()))
            .collect();
        assert!(tables.len() >= 4, "{tables:?}");
        let plain = ["f32", "i32", "u32", "vec2f", "vec3f", "vec4f"];
        assert!(tables.iter().all(|t| plain.contains(t)), "{tables:?}");
    }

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

    /// Shared read-only board bindings omit the 5 ground-painting-only textures so models.wgsl
    /// stays well under WebGPU's 16 sampled-texture-per-stage limit.
    #[test]
    fn shared_board_shaders_stay_within_slimmed_bindings_and_texture_limit() {
        let shared = [
            ("ground_shared.wgsl", include_str!("ground_shared.wgsl")),
            ("models.wgsl", include_str!("models.wgsl")),
            ("fish.wgsl", include_str!("fish.wgsl")),
            ("afloat.wgsl", include_str!("afloat.wgsl")),
            ("rings.wgsl", include_str!("rings.wgsl")),
        ];
        let allowed_g1 = [0u32, 2, 3, 4, 6];
        let allowed_g2 = [0u32, 1, 2];
        for (file, src) in shared {
            for line in src.lines() {
                let Some(rest) = line.trim().strip_prefix("@group(") else {
                    continue;
                };
                let (g, rest) = rest.split_once(") @binding(").unwrap();
                let (b, _) = rest.split_once(')').unwrap();
                let (g, b): (u32, u32) = (g.parse().unwrap(), b.parse().unwrap());
                if g == 1 {
                    assert!(
                        allowed_g1.contains(&b),
                        "{file} uses @group(1) @binding({b}) outside slimmed shared layout"
                    );
                } else if g == 2 {
                    assert!(
                        allowed_g2.contains(&b),
                        "{file} uses @group(2) @binding({b}) outside slimmed shared layout"
                    );
                }
            }
        }
        // Count every texture binding across light.wgsl + ground_shared.wgsl + models.wgsl.
        let models_all = [
            include_str!("light.wgsl"),
            include_str!("ground_shared.wgsl"),
            include_str!("models.wgsl"),
        ]
        .join("\n");
        let textures = models_all
            .lines()
            .filter(|l| l.trim_start().starts_with("@group(") && l.contains(": texture_"))
            .count();
        assert_eq!(
            textures, 13,
            "models pipeline should sample 13 textures (<= 16 WebGPU default), found {textures}"
        );
    }
}
