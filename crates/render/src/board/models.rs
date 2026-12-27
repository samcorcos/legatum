//! The packs of solid models, and everything that stands on the board in one frame (models.wgsl).
use super::gpu::{self, Draw, Halver, Into, Picture, Rows};
use super::pack::{Corner, Hold, Level, Pack, Pictures};
use std::collections::BTreeMap;
use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, Buffer, BufferUsages, Device, IndexFormat, Queue,
    RenderPass, RenderPipeline, TextureFormat, TextureSampleType, TextureUsages,
    TextureViewDimension, VertexStepMode, util::DeviceExt, vertex_attr_array,
};

/// One solid thing on the board.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Stand {
    pub at: [f32; 3],
    pub scale: f32,
    /// Radians clockwise from above.
    pub turn: f32,
    /// The two poses it stands between. A model without poses has its fires here instead (`towns::fires`).
    pub rows: [u16; 2],
    /// The owner's colour, then how far it is from the first pose to the second, or for a model without poses how much of
    /// its look it takes from the ground.
    pub owner: [u8; 4],
    /// Multiplies its paint, 128 for no change. Then 255 in sight, 0 for what is only remembered.
    pub tint: [u8; 4],
    /// Standing weight and breath. On the field gun the last three bytes instead
    /// carry the wheel interpolation and its two rows, independent of the crew.
    pub blend: [u8; 4],
}

impl Stand {
    pub fn new(at: [f32; 3], turn: f32, seen: bool) -> Self {
        Self {
            at,
            scale: 1.,
            turn,
            rows: [0; 2],
            blend: [0; 4],
            owner: [128, 128, 128, 0],
            tint: [128, 128, 128, if seen { 255 } else { 0 }],
        }
    }
}

/// Some rows of a pack's poses that play as one movement.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Clip {
    pub first: u16,
    pub count: u16,
    /// Map units it covers in one round, for a march.
    #[serde(default)]
    pub stride: f32,
    #[serde(default, rename = "loop")]
    pub round: bool,
}

impl Clip {
    /// The two poses at a share of the movement, and how far it is between them.
    pub fn at(&self, share: f32) -> ([u16; 2], u8) {
        let count = f32::from(self.count.max(1));
        let step = if self.round {
            share.rem_euclid(1.) * count
        } else {
            share.clamp(0., 1.) * (count - 1.)
        };
        let whole = step.floor();
        let next = if self.round {
            (whole + 1.) % count
        } else {
            (whole + 1.).min(count - 1.)
        };
        let row = |v: f32| self.first + v as u16;
        (
            [row(whole.min(count - 1.)), row(next)],
            ((step - whole) * 255.) as u8,
        )
    }
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Base {
    pub radius: f32,
    /// Which way it faces between orders, as a heading: the side its painting shows.
    #[serde(default)]
    pub rest: f32,
}

pub struct Loaded {
    pub pack: Pack,
    pub clips: BTreeMap<String, Clip>,
    pub idle: Option<[u16; 2]>,
    pub base: Option<Base>,
    corners: Buffer,
    order: Buffer,
    holds: Option<Buffer>,
    group: BindGroup,
}

pub struct Models {
    layout: BindGroupLayout,
    halver: Halver,
    halve: RenderPipeline,
    /// Still, then bending, each for the eye and for the sun.
    pipes: [[RenderPipeline; 2]; 2],
    packs: Vec<Loaded>,
    names: BTreeMap<String, usize>,
}

/// One frame's rows, for the eye or for the sun: for each pack, model level and all that take it.
#[derive(Default)]
pub struct Crowd {
    lists: BTreeMap<(usize, u32), (Level, Vec<Stand>)>,
    draws: Vec<(usize, Level, std::ops::Range<u32>)>,
    rows: Rows,
}

impl Crowd {
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.draws.is_empty()
    }

    pub fn clear(&mut self) {
        self.lists.values_mut().for_each(|l| l.1.clear());
    }

    /// `pack` is its number in [`Models::find`].
    pub fn add(&mut self, pack: usize, level: &Level, stand: Stand) {
        let key = (pack, level.indices.start);
        let list = self
            .lists
            .entry(key)
            .or_insert_with(|| (level.clone(), Vec::new()));
        list.1.push(stand);
    }

    pub fn send(&mut self, d: &Device, q: &Queue) {
        self.draws.clear();
        let mut all: Vec<Stand> = Vec::new();
        for ((pack, _), (level, list)) in &self.lists {
            if !list.is_empty() {
                let from = all.len() as u32;
                all.extend(list);
                self.draws
                    .push((*pack, level.clone(), from..all.len() as u32));
            }
        }
        self.rows.set(d, q, &all);
    }
}

impl Models {
    pub fn new(
        d: &Device,
        light: &BindGroupLayout,
        blind: &BindGroupLayout,
        ground: &[BindGroupLayout; 2],
    ) -> Self {
        let halver = Halver::new(d);
        let numbers = TextureSampleType::Float { filterable: false };
        let layout = gpu::layout(
            d,
            &[
                gpu::float(TextureViewDimension::D2),
                gpu::texture(numbers, TextureViewDimension::D2, false),
            ],
        );
        let parts = [
            include_str!("light.wgsl"),
            include_str!("ground.wgsl"),
            include_str!("models.wgsl"),
        ];
        let module = gpu::module(d, "models", &parts);
        let corner =
            vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm16x2, 3 => Unorm8x4];
        let hold = vertex_attr_array![4 => Uint8x4, 5 => Unorm8x4];
        let stand = vertex_attr_array![6 => Float32x4, 7 => Float32, 8 => Uint16x2, 9 => Unorm8x4, 10 => Unorm8x4, 11 => Uint8x4];
        let row = |array_stride, step_mode, attributes| wgpu::VertexBufferLayout {
            array_stride,
            step_mode,
            attributes,
        };
        let corners = row(
            size_of::<Corner>() as u64,
            VertexStepMode::Vertex,
            &corner[..],
        );
        let holds = row(size_of::<Hold>() as u64, VertexStepMode::Vertex, &hold[..]);
        let stands = row(
            size_of::<Stand>() as u64,
            VertexStepMode::Instance,
            &stand[..],
        );
        let still = [corners.clone(), stands.clone()];
        let bending = [corners, stands, holds];
        let pipe = |vertex, sun: bool, buffers| {
            let draw = Draw {
                module: &module,
                groups: &[
                    if sun { blind } else { light },
                    &ground[0],
                    &ground[1],
                    &layout,
                ],
                vertex,
                fragment: (!sun).then_some("solid_color"),
                buffers,
                strip: false,
            };
            draw.pipeline(d, if sun { Into::Sun } else { Into::Picture })
        };
        Self {
            pipes: [
                [
                    pipe("still", false, &still),
                    pipe("still_sun", true, &still),
                ],
                [
                    pipe("bending", false, &bending),
                    pipe("bending_sun", true, &bending),
                ],
            ],
            halve: halver.pipeline(d, TextureFormat::Rgba8UnormSrgb),
            halver,
            layout,
            packs: Vec::new(),
            names: BTreeMap::new(),
        }
    }

    pub fn install(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        mut pack: Pack,
        pictures: Pictures,
    ) -> Result<(), String> {
        #[derive(serde::Deserialize)]
        struct Moves {
            #[serde(default)]
            clips: BTreeMap<String, Clip>,
            #[serde(default)]
            base: Option<Base>,
        }
        let Moves { clips, base } =
            serde_json::from_value(pack.manifest.clone()).map_err(|e| format!("{name}: {e}"))?;
        let rows = pack
            .bend
            .as_ref()
            .map_or(1, |b| b.poses.len() as u32 / (b.bones * 12));
        if clips
            .values()
            .any(|c| c.count == 0 || u32::from(c.first) + u32::from(c.count) > rows)
        {
            return Err(format!("{name}: a clip without its poses"));
        }
        if let (Some(bend), Some(clip)) = (&mut pack.bend, clips.get("march")) {
            if clip.stride <= 0.
                || clip.first == 0
                || (name == "unit-gun" && u32::from(clip.first) + u32::from(clip.count) > 256)
            {
                return Err(format!("{name}: invalid march"));
            }
            super::march::prepare(name, bend, clip);
        }
        let idle = pack
            .bend
            .as_mut()
            .and_then(|bend| super::idle::prepare(name, bend));
        let rows = rows + if idle.is_some() { 2 } else { 0 };
        let [w, h] = pack.size;
        let paint = Picture {
            label: name,
            size: [w, h, 1],
            mips: w.max(h).ilog2() + 1,
            samples: 1,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_DST
                | TextureUsages::RENDER_ATTACHMENT,
        }
        .make(d);
        pictures("paint.webp", [w, h], paint.as_image_copy())
            .map_err(|e| format!("{name}: {e}"))?;
        let mut encoder = d.create_command_encoder(&Default::default());
        self.halver
            .run(d, &mut encoder, &self.halve, &paint, 0, None);
        q.submit([encoder.finish()]);
        let still = [0f32; 12];
        let (across, numbers) = pack
            .bend
            .as_ref()
            .map_or((3, &still[..]), |b| (b.bones * 3, &b.poses[..]));
        let poses = Picture {
            label: name,
            size: [across, rows, 1],
            mips: 1,
            samples: 1,
            format: TextureFormat::Rgba32Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        }
        .make(d);
        gpu::write(
            q,
            &poses,
            [0, 0, across, rows],
            bytemuck::cast_slice(numbers),
        );
        let make = |contents: &[u8], usage| {
            // A buffer's length counts in fours.
            let mut whole = contents.to_vec();
            whole.resize(contents.len().next_multiple_of(4), 0);
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(name),
                contents: &whole,
                usage,
            })
        };
        let [paint, poses] = [paint, poses].map(|t| t.create_view(&Default::default()));
        let loaded = Loaded {
            idle,
            clips,
            base,
            corners: make(bytemuck::cast_slice(&pack.corners), BufferUsages::VERTEX),
            order: make(bytemuck::cast_slice(&pack.indices), BufferUsages::INDEX),
            holds: pack
                .bend
                .as_ref()
                .map(|b| make(bytemuck::cast_slice(&b.holds), BufferUsages::VERTEX)),
            group: gpu::bind(
                d,
                &self.layout,
                &[
                    BindingResource::TextureView(&paint),
                    BindingResource::TextureView(&poses),
                ],
            ),
            // The graphics chip has the rest.
            pack: Pack {
                corners: vec![],
                indices: vec![],
                bend: None,
                ..pack
            },
        };
        match self.names.get(name) {
            Some(&k) => self.packs[k] = loaded,
            None => {
                self.names.insert(name.into(), self.packs.len());
                self.packs.push(loaded);
            }
        }
        Ok(())
    }

    /// An installed pack and its number.
    pub fn find(&self, name: &str) -> Option<(usize, &Loaded)> {
        self.names.get(name).map(|&k| (k, &self.packs[k]))
    }

    pub fn draw(&self, pass: &mut RenderPass, crowd: &Crowd, sun: bool, ground: &[BindGroup; 2]) {
        let Some(rows) = crowd.rows.get() else { return };
        pass.set_bind_group(1, &ground[0], &[]);
        pass.set_bind_group(2, &ground[1], &[]);
        pass.set_vertex_buffer(1, rows.slice(..));
        for (pack, level, stands) in &crowd.draws {
            let p = &self.packs[*pack];
            pass.set_pipeline(&self.pipes[usize::from(p.holds.is_some())][usize::from(sun)]);
            pass.set_bind_group(3, &p.group, &[]);
            pass.set_vertex_buffer(0, p.corners.slice(..));
            if let Some(holds) = &p.holds {
                pass.set_vertex_buffer(2, holds.slice(..));
            }
            pass.set_index_buffer(p.order.slice(..), IndexFormat::Uint16);
            pass.draw_indexed(
                level.indices.clone(),
                level.corners.start as i32,
                stands.clone(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_march_goes_round_and_a_blow_ends() {
        let march = Clip {
            first: 1,
            count: 48,
            stride: 24.,
            round: true,
        };
        assert_eq!(march.at(0.), ([1, 2], 0));
        assert_eq!(march.at(47.5 / 48.), ([48, 1], 127));
        assert_eq!(march.at(1.), ([1, 2], 0));
        let strike = Clip {
            first: 49,
            count: 61,
            stride: 0.,
            round: false,
        };
        assert_eq!(strike.at(0.), ([49, 50], 0));
        assert_eq!(strike.at(1.), ([109, 109], 0));
        assert_eq!(strike.at(7.), ([109, 109], 0));
    }
}
