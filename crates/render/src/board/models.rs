//! The packs of solid models, and everything that stands on the board in one frame (models.wgsl).
use super::close_units;
use super::flight::{self, Flight};
use super::gpu::{self, Draw, Halver, Into, Picture, Rows};
use super::idle::{self, Idle};
use super::march::{self, Gait};
use super::pack::{Corner, Hold, Level, Model, Pack, Pictures};
use super::plan::{Place, Wings};
use super::walls::Walls;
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
    /// What bends is always in sight and in its own colours. It has the ground it has covered in the first two
    /// (`march::rolled`), for its wheels, and in the third the way it leans (`lean::give`) and
    /// how burnt it is (`lean::char`). From 128 up the third names what does not lean: 128 an aircraft in the air, 129
    /// (`lean::WHOLE`) a boat, or siege gear while it fades, and 254 a caravan. The last says from 128 up to
    /// 254 how much shows of an aircraft that comes or goes (`flight::Air`), of one who fell or goes out of sight, and of a
    /// unit, its gear and its boat as it goes aboard or ashore ([`shows`]).
    pub tint: [u8; 4],
    /// The weight of its standing under a clip, how far through that it is, 0, and which rows hold it: 0 pose zero, 1 the
    /// breath in the last two, more an `idle` clip of so many (`idle::Idle::under`). On the field gun the last three bytes
    /// instead carry the wheel interpolation and its two rows, independent of the crew. A pack that rests where its march left it
    /// has the same there in a shot or a fall, for every bone, and 0 in the first byte of its tint.
    /// What grows has the wind here instead (`wind::give`), and a land work how far its parts are (`works::moved`).
    pub blend: [u8; 4],
    /// How much higher it lies for each unit east and south of its foot, for a boat on the swell (`afloat::ride`), for an
    /// aircraft that banks (`flight::Air`) and for what leans (`lean::give`). A town of tall buildings has its windows here
    /// instead (`windows::Windows::of`).
    pub tip: [i16; 2],
    /// How far it has grown out of its coarser copy (`growing` in models.wgsl), [`GROWN`] for all the way. Then, for a coarser copy that stands
    /// below one that grows, how far it has sunk into itself and into the ground. On a unit, how much of its finer copy has grown at all.
    /// On a rigid work the second number can be negative to mirror it across its local y axis.
    pub grow: [i16; 2],
}

/// All the way, in [`Stand::grow`].
pub const GROWN: i16 = i16::MAX;

impl Stand {
    pub fn new(at: [f32; 3], turn: f32, seen: bool) -> Self {
        Self {
            at,
            scale: 1.,
            turn,
            rows: [0; 2],
            blend: [0; 4],
            tip: [0; 2],
            grow: [GROWN, 0],
            owner: [128, 128, 128, 0],
            tint: [128, 128, 128, if seen { 255 } else { 0 }],
        }
    }

    /// Whether it is only half there.
    pub fn fades(&self) -> bool {
        (128..255).contains(&self.tint[3])
    }
}

/// The last of [`Stand::tint`] for a piece in sight of which this share shows.
pub fn shows(share: f32) -> u8 {
    128 + (127. * share.clamp(0., 1.)).round() as u8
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
    #[serde(default)]
    pub seconds: f32,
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
    pub high: f32,
    #[serde(skip)]
    pub scale: f32,
    pub radius: f32,
    /// Which way it faces between orders, as a heading: the side its painting shows.
    #[serde(default)]
    pub rest: f32,
}

pub(super) fn unit_scale(name: &str) -> f32 {
    static SIZES: std::sync::LazyLock<BTreeMap<String, f32>> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("../../unitScale.json")).unwrap()
    });
    SIZES.get(name).copied().unwrap_or(1.)
}

/// Keep the salvo and its shadow in view even after the launcher leaves the screen.
pub(super) fn unit_extent(piece: &str, clip: Option<&str>) -> f32 {
    if piece == "rockets" && clip == Some("strike") {
        3.
    } else {
        2.
    }
}

impl Base {
    /// Size the whole posed piece with Stand::scale, including any propellers. Narrow the
    /// stone first so its footprint stays the same. Bone zero also holds some aircraft
    /// rods and tank fittings above the stone.
    fn size(&mut self, scale: f32, pack: &mut Pack) {
        self.scale = scale;
        if scale == 1. {
            return;
        }
        // Only the stone touches zero. The foot of a rod can start below its top.
        for level in pack.models.values().flat_map(|m| &m.levels) {
            let corners =
                &mut pack.corners[level.corners.start as usize..level.corners.end as usize];
            let indices = &pack.indices[level.indices.start as usize..level.indices.end as usize];
            let places: Vec<_> = corners
                .iter()
                .map(|c| glam::Vec3::from(c.position))
                .collect();
            let parts = flight::parts(&places, indices);
            let mut stone = vec![false; corners.len()];
            for (p, &part) in places.iter().zip(&parts) {
                stone[part] |= p.z == 0.;
            }
            for (corner, part) in corners.iter_mut().zip(parts) {
                if stone[part] {
                    corner.position[0] /= scale;
                    corner.position[1] /= scale;
                }
            }
        }
    }
}

pub struct Loaded {
    pub pack: Pack,
    pub clips: BTreeMap<String, Clip>,
    pub idle: Option<Idle>,
    pub flight: Option<Flight>,
    /// What of it leaves its stand (`flight::aloft`).
    pub aloft: Option<Model>,
    pub wings: Option<Wings>,
    pub base: Option<Base>,
    pub gait: Option<Gait>,
    /// How many it bends by, before `Gait::mount`.
    pub bones: u32,
    /// Whether it bends by its poses alone ([`Moves::simple`]).
    simple: bool,
    corners: Buffer,
    order: Buffer,
    holds: Option<Buffer>,
    /// Its poses, for a finer copy that bends by them, and the sheets of a pack that may be let go of.
    poses: Option<wgpu::TextureView>,
    paint: Option<wgpu::Texture>,
    material: Option<wgpu::Texture>,
    sheet: wgpu::TextureView,
    material_view: wgpu::TextureView,
    group: BindGroup,
    /// Where its corners start from, if it grows, and how those places hang.
    from: Option<[Option<Buffer>; 2]>,
    /// Its group with the sheet of the pack it grows out of.
    out: Option<BindGroup>,
}

impl Loaded {
    /// How much graphics memory its own corners and their order take.
    #[cfg(test)]
    pub fn bytes(&self) -> u64 {
        let from = self.from.iter().flatten().flatten();
        from.chain([&self.corners, &self.order])
            .map(Buffer::size)
            .sum()
    }

    /// Its place in [`Models::pipes`].
    pub fn way(&self) -> usize {
        match (&self.holds, self.simple) {
            (None, _) => 0,
            (_, false) => 1,
            (_, true) => 2,
        }
    }

    /// Whether it has not been let go of.
    fn here(&self) -> bool {
        !self.pack.models.is_empty()
    }

    fn free(&mut self) {
        // A browser would keep them until it next clears up.
        self.paint.take().inspect(wgpu::Texture::destroy);
        self.material.take().inspect(wgpu::Texture::destroy);
        let from = self.from.take().into_iter().flatten().flatten();
        from.for_each(|b| b.destroy());
    }
}

/// How many ways there are for a pack to stand ([`Loaded::way`]). Each has another for a piece on its way out of its coarser copy.
const WAYS: usize = 3;

/// What a pack's manifest says of its movements, and what is made of it once, as the pack arrives.
#[derive(serde::Deserialize)]
struct Moves {
    #[serde(default)]
    clips: BTreeMap<String, Clip>,
    #[serde(default)]
    base: Option<Base>,
    #[serde(default)]
    gait: Option<Gait>,
    #[serde(skip)]
    idle: Option<Idle>,
    #[serde(skip)]
    flight: Option<Flight>,
    #[serde(skip)]
    aloft: Option<Model>,
}

impl Moves {
    /// Whether nothing of it needs `wheel`, `run` or `hauled` in models.wgsl: it has no wheels or tracks, and never takes the two rows
    /// that `Board::crowd` gives in [`Stand::blend`] to the old gun and to a pack that rests where its march left it.
    fn simple(&self) -> bool {
        match &self.gait {
            Some(gait) => gait.wheels.is_empty() && gait.tracks.is_empty(),
            // The old gun has no idle either: see `read`.
            None => self.idle.is_some(),
        }
    }

    fn read(name: &str, pack: &mut Pack) -> Result<Self, String> {
        let mut moves: Moves =
            serde_json::from_value(pack.manifest.clone()).map_err(|e| format!("{name}: {e}"))?;
        let Moves { clips, gait, .. } = &moves;
        let rows = pack
            .bend
            .as_ref()
            .map_or(1, |b| b.poses.len() as u32 / (b.bones * 12));
        if !apart(clips, rows) {
            return Err(format!("{name}: a clip without poses of its own"));
        }
        if let (Some(bend), Some(clip)) = (&mut pack.bend, clips.get("march")) {
            if clip.stride <= 0.
                || clip.first == 0
                || (gait.is_none() && u32::from(clip.first) + u32::from(clip.count) > 256)
            {
                return Err(format!("{name}: invalid march"));
            }
            match gait {
                None => march::prepare(name, bend, clip),
                Some(gait) => {
                    (gait.check(bend.bones, Some(clip))).map_err(|e| format!("{name}: {e}"))?;
                    gait.plant(bend, clip);
                }
            }
        } else if let Some(gait) = gait {
            let bones = pack.bend.as_ref().map_or(0, |b| b.bones);
            gait.check(bones, None)
                .map_err(|e| format!("{name}: {e}"))?;
        }
        // The map draws the flight from release to the actual target. The two
        // throwers' strike clips also carry their missile a fixed distance
        // (past an adjacent defender). Fold just those rows into the grip.
        let missile = match name {
            "unit-peltast" => Some((19, 28, [-3.6, 9.9, 41.7])),
            "unit-warakaq" => Some((23, 27, [-18.5, 10.8, 42.5])),
            _ => None,
        };
        if let (Some((bone, last, grip)), Some(bend), Some(clip)) =
            (missile, &mut pack.bend, clips.get("strike"))
            && bone < bend.bones as usize
            && clip.count > last
        {
            for row in 24..=last {
                let at = (usize::from(clip.first + row) * bend.bones as usize + bone) * 12;
                let (axes, _) = bend.poses[at..at + 12].as_chunks_mut::<4>();
                for (axis, pos) in axes.iter_mut().zip(grip) {
                    axis.copy_from_slice(&[0., 0., 0., pos]);
                }
            }
        }
        let flight = flight::prepare(name, pack, clips);
        let aloft = flight::aloft(name, pack, clips);
        let idle = match (clips.get("idle"), &mut pack.bend) {
            (None, Some(_)) if flight.is_some() => flight.as_ref().map(|f| Idle::Own(f.clip)),
            // Without a gait, the gun has its wheels where this would go in `Stand::blend`.
            (Some(&clip), Some(_)) if name != "unit-gun" || gait.is_some() => {
                Some(Idle::own(clip, rows).ok_or_else(|| format!("{name}: invalid idle"))?)
            }
            (Some(_), _) => return Err(format!("{name}: invalid idle")),
            // That breath knows only the bones of the first people. It would move a declared foot or axle.
            (None, Some(_)) if gait.is_some() => None,
            (None, Some(bend)) => idle::prepare(name, bend).map(Idle::Breath),
            (None, None) => None,
        };
        (moves.idle, moves.flight, moves.aloft) = (idle, flight, aloft);
        if let Some(base) = &mut moves.base {
            base.size(unit_scale(name), pack);
        }
        Ok(moves)
    }
}

/// How far the finer copy of a unit may differ from it in height and reach, in map units.
const OUTLINE: f32 = 0.35;

/// What of a piece of size 1 lies this low is its foot.
const FOOT: f32 = 0.12;

/// A town put together ([`Models::build`]).
pub const TOWN: &str = "town";

pub struct Models {
    plain: wgpu::TextureView,
    light: BindGroupLayout,
    blind: BindGroupLayout,
    ground: [BindGroupLayout; 2],
    layout: BindGroupLayout,
    halver: Option<Halver>,
    halve: Option<RenderPipeline>,
    halve_linear: Option<RenderPipeline>,
    module: Option<wgpu::ShaderModule>,
    /// Still, bending, then bending by its poses alone, and the same three growing, each for the eye and for the sun.
    pipes: [[Option<RenderPipeline>; 2]; 2 * WAYS],
    /// Still, for the eye, with windows.
    town: Option<RenderPipeline>,
    /// Half there, for the eye: still, then bending, then bending and growing. Each draws the depth of what is nearest, then its colour.
    fading: [Option<[RenderPipeline; 2]>; 3],
    /// The same for the sun, where nothing grows.
    paling: [Option<RenderPipeline>; 2],
    packs: Vec<Loaded>,
    names: BTreeMap<String, usize>,
}

type Bucket = (bool, usize, Level, Vec<Stand>, bool);
type Stroke = (bool, usize, Level, std::ops::Range<u32>, bool, bool);

/// One frame's rows, for the eye or for the sun: for each pack, model level and all that take it. Those half there are apart.
#[derive(Default)]
pub struct Crowd {
    index: BTreeMap<(bool, usize, u32, bool), usize>,
    /// `(fades, pack, level, stands, has_windows)` for each `(fades, pack, indices.start, grows)` key. One that grows has its underlay
    /// among its indices.
    buckets: Vec<Bucket>,
    scratch: Vec<Stand>,
    /// And whether it has windows, and whether it grows.
    draws: Vec<Stroke>,
    rows: Rows,
}

impl Crowd {
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.draws.is_empty()
    }

    /// Of each stroke whether it is half there, and its indices.
    #[cfg(test)]
    pub fn strokes(&self) -> Vec<(bool, std::ops::Range<u32>)> {
        (self.draws.iter())
            .map(|d| (d.0, d.2.indices.clone()))
            .collect()
    }

    /// How many strokes it takes to draw, and how many triangles.
    pub fn work(&self) -> [usize; 2] {
        let triangles = |d: &Stroke| d.2.indices.len() / 3 * d.3.len();
        [self.draws.len(), self.draws.iter().map(triangles).sum()]
    }

    pub fn clear(&mut self) {
        for b in &mut self.buckets {
            b.3.clear();
            b.4 = false;
        }
    }

    /// Resolve a reusable bucket index for `(fades, pack, level)` so tight loops avoid repeated map lookups. It is for what has
    /// grown all the way.
    pub fn slot(&mut self, fades: bool, pack: usize, level: &Level) -> usize {
        let own = Level {
            indices: level.indices.start..level.indices.end - level.under,
            corners: level.corners.clone(),
            under: 0,
            out: level.out,
        };
        self.slot_for(fades, pack, &own, false)
    }

    fn slot_for(&mut self, fades: bool, pack: usize, level: &Level, grows: bool) -> usize {
        let key = (fades, pack, level.indices.start, grows);
        if let Some(&slot) = self.index.get(&key) {
            let bucket = &mut self.buckets[slot];
            // A town built anew has other levels under the same number.
            if bucket.3.is_empty() {
                bucket.2 = level.clone();
            }
            return slot;
        }
        let slot = self.buckets.len();
        self.index.insert(key, slot);
        self.buckets
            .push((fades, pack, level.clone(), Vec::new(), false));
        slot
    }

    /// Append a stand directly into a bucket returned by [`Self::slot`].
    pub fn push(&mut self, slot: usize, stand: Stand) {
        let bucket = &mut self.buckets[slot];
        bucket.4 |= stand.tip != [0; 2];
        bucket.3.push(stand);
    }

    /// `pack` is its number in [`Models::find`].
    pub fn add(&mut self, pack: usize, level: &Level, stand: Stand) {
        let slot = if stand.grow[0] < GROWN {
            self.slot_for(stand.fades(), pack, level, true)
        } else {
            self.slot(stand.fades(), pack, level)
        };
        self.push(slot, stand);
    }

    pub fn send(&mut self, d: &Device, q: &Queue) {
        self.draws.clear();
        self.scratch.clear();
        for (&(.., grows), &slot) in &self.index {
            let (fades, pack, level, list, windows) = &self.buckets[slot];
            if !list.is_empty() {
                let from = self.scratch.len() as u32;
                self.scratch.extend_from_slice(list);
                self.draws.push((
                    *fades,
                    *pack,
                    level.clone(),
                    from..self.scratch.len() as u32,
                    *windows,
                    grows,
                ));
            }
        }
        self.rows.set(d, q, &self.scratch);
    }
}

/// Which of [`Models::fading`] draws what is half there and is drawn this way when whole. What grows and stands still never fades.
fn fades(way: usize) -> usize {
    match way {
        0 => 0,
        1..WAYS => 1,
        _ => 2,
    }
}

/// One [`Stand`] of zeros, for [`Models::warm_growing`].
pub fn nobody(d: &Device) -> Buffer {
    let nobody: Stand = bytemuck::Zeroable::zeroed();
    buffer(
        d,
        "nobody",
        bytemuck::bytes_of(&nobody),
        BufferUsages::VERTEX,
    )
}

/// How many bytes of graphics memory a finer copy takes, as [`buffer`] and `Models::sheet` make it: the corners and what they hang on
/// twice, for where they start.
pub fn weight(pack: &Pack) -> u64 {
    let holds = pack.bend.as_ref().map_or(0, |b| size_of_val(&b.holds[..]));
    let [corners, holds, order] = [
        size_of_val(&pack.corners[..]),
        holds,
        size_of_val(&pack.indices[..]),
    ]
    .map(|n| n.next_multiple_of(4).max(4) as u64);
    let [w, h] = pack.size.map(u64::from);
    let material = pack
        .material
        .map_or(0, |[mw, mh]| u64::from(mw) * u64::from(mh) * 16 / 3);
    order + 2 * (corners + holds) + w * h * 16 / 3 + material
}

fn buffer(d: &Device, name: &str, contents: &[u8], usage: BufferUsages) -> Buffer {
    // A buffer's length counts in fours, and one of a town without a house still has a length.
    let mut whole = contents.to_vec();
    whole.resize(contents.len().next_multiple_of(4).max(4), 0);
    d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(name),
        contents: &whole,
        usage,
    })
}

/// Combined WGSL source for the models shader module, shared with async pipeline pre-compilation.
pub fn wgsl() -> String {
    [
        include_str!("light.wgsl"),
        include_str!("windows.wgsl"),
        include_str!("ground_shared.wgsl"),
        include_str!("wind.wgsl"),
        include_str!("campfire.wgsl"),
        include_str!("models.wgsl"),
    ]
    .join("\n")
}

/// What was put together so far of a model that stands as one: its corners, where they grow from if they do, and its indices.
#[derive(Default)]
pub struct Joined {
    pub corners: Vec<Corner>,
    starting: Vec<Corner>,
    indices: Vec<u16>,
}

impl Models {
    pub fn new(
        d: &Device,
        light: &BindGroupLayout,
        blind: &BindGroupLayout,
        ground: &[BindGroupLayout; 2],
    ) -> Self {
        let numbers = TextureSampleType::Float { filterable: false };
        let layout = gpu::layout(
            d,
            &[
                gpu::float(TextureViewDimension::D2),
                gpu::texture(numbers, TextureViewDimension::D2, false),
                gpu::float(TextureViewDimension::D2),
                gpu::float(TextureViewDimension::D2),
                gpu::float(TextureViewDimension::D2),
            ],
        );
        // 1x1 placeholder bound when a pack has no `material.webp`; width 1 keeps models.wgsl on
        // the legacy `lit` branch so its texel is never sampled.
        let plain = Picture {
            label: "no material",
            size: [1, 1, 1],
            mips: 1,
            samples: 1,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING,
        }
        .make(d)
        .create_view(&Default::default());
        Self {
            plain,
            light: light.clone(),
            blind: blind.clone(),
            ground: [ground[0].clone(), ground[1].clone()],
            layout,
            halver: None,
            halve: None,
            halve_linear: None,
            module: None,
            pipes: Default::default(),
            town: None,
            fading: Default::default(),
            paling: Default::default(),
            packs: Vec::new(),
            names: BTreeMap::new(),
        }
    }

    fn ensure_halve(&mut self, d: &Device, format: TextureFormat) -> (&Halver, &RenderPipeline) {
        let halver = self.halver.get_or_insert_with(|| Halver::new(d));
        let slot = if format == TextureFormat::Rgba8Unorm {
            &mut self.halve_linear
        } else {
            &mut self.halve
        };
        let halve = slot.get_or_insert_with(|| halver.pipeline(d, format));
        (halver, halve)
    }

    fn build_pipe(
        &mut self,
        d: &Device,
        vertex: &'static str,
        fragment: &'static str,
        into: Into,
        bending: bool,
    ) -> RenderPipeline {
        let module = self.module.get_or_insert_with(|| {
            let code = wgsl();
            gpu::module(d, "models", &[&code])
        });
        let corner =
            vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm16x2, 3 => Unorm8x4];
        let hold = vertex_attr_array![4 => Uint8x4, 5 => Unorm8x4];
        let stand = vertex_attr_array![6 => Float32x4, 7 => Float32, 8 => Uint16x2, 9 => Unorm8x4, 10 => Unorm8x4, 11 => Uint8x4, 12 => Snorm16x4];
        let from = vertex_attr_array![13 => Uint32x3, 14 => Uint32x3];
        let from_hold = vertex_attr_array![15 => Uint32x2];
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
        let from = row(
            size_of::<Corner>() as u64,
            VertexStepMode::Vertex,
            &from[..],
        );
        let from_holds = row(
            size_of::<Hold>() as u64,
            VertexStepMode::Vertex,
            &from_hold[..],
        );
        let mut buffers = vec![corners, stands];
        let grows = vertex.starts_with("growing");
        buffers.extend(bending.then_some(holds));
        buffers.extend(grows.then_some(from));
        buffers.extend((grows && bending).then_some(from_holds));
        let buffers = &buffers[..];
        let sun = into == Into::Sun;
        let draw = Draw {
            module,
            groups: &[
                if sun { &self.blind } else { &self.light },
                &self.ground[0],
                &self.ground[1],
                &self.layout,
            ],
            vertex,
            fragment: Some(fragment).filter(|f| !f.is_empty()),
            buffers,
            strip: false,
        };
        draw.pipeline(d, into)
    }

    fn ensure_pipe(&mut self, d: &Device, way: usize, sun: bool) {
        let slot = usize::from(sun);
        if self.pipes[way][slot].is_some() {
            return;
        }
        let (vertex, fragment, into, bending) = match (way, sun) {
            (0, false) => ("still", "solid_color", Into::Picture, false),
            (0, true) => ("still_sun", "", Into::Sun, false),
            (1, false) => ("bending", "solid_color", Into::Picture, true),
            (1, true) => ("bending_sun", "", Into::Sun, true),
            (2, false) => ("bending_simply", "solid_color", Into::Picture, true),
            (2, true) => ("bending_simply_sun", "", Into::Sun, true),
            (3, false) => ("growing_still", "growing_color", Into::Picture, false),
            (3, true) => ("growing_still_sun", "", Into::Sun, false),
            (4, false) => ("growing", "growing_color", Into::Picture, true),
            (5, false) => ("growing_simply", "growing_color", Into::Picture, true),
            // The shadow of what bends comes from its lighter copy.
            _ => unreachable!("way {way} casts no shadow"),
        };
        let built = self.build_pipe(d, vertex, fragment, into, bending);
        self.pipes[way][slot] = Some(built);
    }

    /// The two steps in which one who is half there is drawn. `k` is [`fades`] of the way.
    fn ensure_fading(&mut self, d: &Device, k: usize) {
        if self.fading[k].is_some() {
            return;
        }
        let [vertex, fragment] = [
            ["still_fading", "solid_color"],
            ["bending", "solid_color"],
            ["growing", "growing_color"],
        ][k];
        let steps = [Into::Depth, Into::Fading];
        let built = steps.map(|into| self.build_pipe(d, vertex, fragment, into, k > 0));
        self.fading[k] = Some(built);
    }

    /// Whether a pack is the first whose pieces bend the way its own do, so that no frame has used their shaders yet.
    pub fn first_of_its_way(&self, pack: usize) -> bool {
        self.pipes[self.packs[pack].way()]
            .iter()
            .any(Option::is_none)
    }

    /// Build only the pipelines actually needed by the current frame's crowds.
    pub fn prepare(&mut self, d: &Device, crowds: &[Crowd; 2]) {
        for (sun_idx, crowd) in crowds.iter().enumerate() {
            let sun = sun_idx == 1;
            for &(fading, pack, _, _, windows, grows) in &crowd.draws {
                if fading {
                    let way = self.packs[pack].way();
                    if !sun {
                        self.ensure_fading(d, fades(way + WAYS * usize::from(grows)));
                        continue;
                    }
                    let bends = way > 0;
                    if self.paling[usize::from(bends)].is_none() {
                        let vertex = if bends {
                            "paling_sun"
                        } else {
                            "still_paling_sun"
                        };
                        let built = self.build_pipe(d, vertex, "half_there", Into::Sun, bends);
                        self.paling[usize::from(bends)] = Some(built);
                    }
                    continue;
                }
                let way = self.packs[pack].way() + WAYS * usize::from(grows);
                if windows && !sun && way == 0 {
                    if self.town.is_none() {
                        let built = self.build_pipe(d, "still", "town_color", Into::Picture, false);
                        self.town = Some(built);
                    }
                } else {
                    self.ensure_pipe(d, way, sun);
                }
            }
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
        let moves = Moves::read(name, &mut pack)?;
        super::rings::without_stone(name, &mut pack);
        let radius = moves.base.map_or(0., |b| b.radius);
        super::rings::lay_on_the_land(name, &mut pack, &moves.clips, radius);
        let simple = moves.simple();
        let Moves {
            clips,
            base,
            gait,
            idle,
            flight,
            aloft,
        } = moves;
        // The breath or the lean came after them.
        let rows = (pack.bend.as_ref()).map_or(1, |b| b.poses.len() as u32 / (b.bones * 12));
        let paint = self.sheet(d, q, name, pack.size, pictures)?;
        let material = self.material_sheet(d, q, name, &pack, pictures)?;
        let bones = pack.bend.as_ref().map_or(0, |b| b.bones);
        let mut across = 3;
        if let Some(bend) = &mut pack.bend {
            across *= match &gait {
                Some(gait) => gait.mount(bend).map_err(|e| format!("{name}: {e}"))?,
                None => bend.bones,
            };
        }
        let still = [0f32; 12];
        let numbers = pack.bend.as_ref().map_or(&still[..], |b| &b.poses[..]);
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
        let make = |contents: &[u8], usage| buffer(d, name, contents, usage);
        // A finer copy is let go of again.
        let goes = pack.grows_from.is_some().then(|| paint.clone());
        let goes_material = pack
            .grows_from
            .is_some()
            .then(|| material.clone())
            .flatten();
        let material_view = material.as_ref().map_or_else(
            || self.plain.clone(),
            |m| m.create_view(&Default::default()),
        );
        let [paint, poses] = [paint, poses].map(|t| t.create_view(&Default::default()));
        let (from, out) = self.start(d, name, &pack, &paint, &poses, &material_view)?;
        let loaded = Loaded {
            wings: base
                .filter(|_| aloft.is_some())
                .map(|b| Wings::of(&pack, b)),
            idle,
            flight,
            aloft,
            clips,
            base,
            gait,
            bones,
            simple,
            corners: make(bytemuck::cast_slice(&pack.corners), BufferUsages::VERTEX),
            order: make(bytemuck::cast_slice(&pack.indices), BufferUsages::INDEX),
            holds: pack
                .bend
                .as_ref()
                .filter(|_| pack.round.is_none())
                .map(|b| make(bytemuck::cast_slice(&b.holds), BufferUsages::VERTEX)),
            group: gpu::bind(
                d,
                &self.layout,
                &[
                    BindingResource::TextureView(&paint),
                    BindingResource::TextureView(&poses),
                    BindingResource::TextureView(&paint),
                    BindingResource::TextureView(&material_view),
                    BindingResource::TextureView(&material_view),
                ],
            ),
            poses: Some(poses),
            paint: goes,
            material: goes_material,
            sheet: paint,
            material_view,
            from,
            out,
            pack: Pack { bend: None, ..pack },
        };
        let mut loaded = loaded;
        // The graphics chip has the rest. A town's lots and Walls are still to be put together.
        if !name.starts_with("town-") {
            (loaded.pack.corners, loaded.pack.indices) = Default::default();
            (loaded.pack.from, loaded.pack.from_holds) = Default::default();
        }
        self.put(name, loaded);
        Ok(())
    }

    /// The paint of a pack, with its smaller copies.
    fn sheet(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        size: [u32; 2],
        pictures: Pictures,
    ) -> Result<wgpu::Texture, String> {
        self.sheet_of(
            d,
            q,
            name,
            "paint.webp",
            size,
            TextureFormat::Rgba8UnormSrgb,
            pictures,
        )
    }

    /// Optional packed linear material sheet (`material.webp`: normal.xy, metallic, roughness).
    fn material_sheet(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        pack: &Pack,
        pictures: Pictures,
    ) -> Result<Option<wgpu::Texture>, String> {
        let Some(size) = pack.material else {
            return Ok(None);
        };
        self.sheet_of(
            d,
            q,
            name,
            "material.webp",
            size,
            TextureFormat::Rgba8Unorm,
            pictures,
        )
        .map(Some)
    }

    #[allow(clippy::too_many_arguments)]
    fn sheet_of(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        file: &str,
        [w, h]: [u32; 2],
        format: TextureFormat,
        pictures: Pictures,
    ) -> Result<wgpu::Texture, String> {
        let paint = Picture {
            label: name,
            size: [w, h, 1],
            mips: w.max(h).ilog2() + 1,
            samples: 1,
            format,
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_DST
                | TextureUsages::RENDER_ATTACHMENT,
        }
        .make(d);
        pictures(file, [w, h], paint.as_image_copy()).map_err(|e| format!("{name}: {e}"))?;
        let mut encoder = d.create_command_encoder(&Default::default());
        let (halver, halve) = self.ensure_halve(d, format);
        halver.run(d, &mut encoder, halve, &paint, 0, None);
        q.submit([encoder.finish()]);
        Ok(paint)
    }

    /// The starts of a pack that grows, and its group with the sheet of the pack it grows out of.
    #[allow(clippy::type_complexity)]
    fn start(
        &self,
        d: &Device,
        name: &str,
        pack: &Pack,
        paint: &wgpu::TextureView,
        poses: &wgpu::TextureView,
        material: &wgpu::TextureView,
    ) -> Result<(Option<[Option<Buffer>; 2]>, Option<BindGroup>), String> {
        let Some(light) = &pack.grows_from else {
            return Ok((None, None));
        };
        let light = self.find(light).filter(|(_, l)| l.here());
        let (_, light) = light.ok_or_else(|| format!("{name}: nothing to grow out of"))?;
        let out = gpu::bind(
            d,
            &self.layout,
            &[
                BindingResource::TextureView(paint),
                BindingResource::TextureView(poses),
                BindingResource::TextureView(&light.sheet),
                BindingResource::TextureView(material),
                BindingResource::TextureView(&light.material_view),
            ],
        );
        let make = |contents: &[u8]| buffer(d, name, contents, BufferUsages::VERTEX);
        let holds = &pack.from_holds;
        let from = [
            Some(make(bytemuck::cast_slice(&pack.from))),
            (!holds.is_empty()).then(|| make(bytemuck::cast_slice(holds))),
        ];
        Ok((Some(from), Some(out)))
    }

    /// Whether this can be the finer copy of a unit whose own pack is here, and how many bytes of graphics memory it will take.
    pub fn fits_close(&self, name: &str, pack: &Pack) -> Result<u64, String> {
        let (own, bend) = close_units::light(name)
            .and_then(|own| self.find(own))
            .zip(pack.bend.as_ref())
            .ok_or_else(|| format!("{name}: no unit to bend with"))?;
        let own = own.1;
        let same = |(name, fine): (&String, &Model)| {
            own.pack.models.get(name).is_some_and(|light| {
                (light.high - fine.high).abs() < OUTLINE
                    && (light.radius - fine.radius).abs() < OUTLINE
            })
        };
        if bend.bones != own.bones || !pack.models.iter().all(same) {
            return Err(format!("{name}: not the outline or the bones of its unit"));
        }
        if close_units::light(name).is_some_and(|own| unit_scale(own) != 1.) {
            // Its stone would have to be narrowed as `Base::size` narrows the lighter copy's, and every start on it.
            return Err(format!(
                "{name}: a finer copy of an enlarged unit has no stone yet"
            ));
        }
        // The paint of a track runs by a length on its own sheet.
        if own.gait.as_ref().is_some_and(|g| !g.tracks.is_empty()) {
            return Err(format!("{name}: a finer track has no way to run yet"));
        }
        Ok(weight(pack))
    }

    /// Take in the finer copy of a unit that `fits_close`.
    pub fn install_close(
        &mut self,
        d: &Device,
        q: &Queue,
        name: &str,
        mut pack: Pack,
        pictures: Pictures,
    ) -> Result<(), String> {
        super::rings::without_stone(name, &mut pack);
        let (own, bend) = close_units::light(name)
            .and_then(|own| self.find(own))
            .zip(pack.bend.as_mut())
            .ok_or_else(|| format!("{name}: no unit to bend with"))?;
        let own = own.1;
        if let Some(gait) = &own.gait {
            for holds in [&mut bend.holds, &mut pack.from_holds] {
                gait.hang(holds).map_err(|e| format!("{name}: {e}"))?;
            }
        }
        let (simple, bones) = (own.simple, own.bones);
        let poses = own.poses.clone().ok_or("A unit without poses")?;
        let make = |contents: &[u8], usage| buffer(d, name, contents, usage);
        let corners = make(bytemuck::cast_slice(&pack.corners), BufferUsages::VERTEX);
        let order = make(bytemuck::cast_slice(&pack.indices), BufferUsages::INDEX);
        let holds = make(bytemuck::cast_slice(&bend.holds), BufferUsages::VERTEX);
        let paint = self.sheet(d, q, name, pack.size, pictures)?;
        let material = self.material_sheet(d, q, name, &pack, pictures)?;
        let sheet = paint.create_view(&Default::default());
        let material_view = material.as_ref().map_or_else(
            || self.plain.clone(),
            |m| m.create_view(&Default::default()),
        );
        let (from, out) = self.start(d, name, &pack, &sheet, &poses, &material_view)?;
        let group = gpu::bind(
            d,
            &self.layout,
            &[
                BindingResource::TextureView(&sheet),
                BindingResource::TextureView(&poses),
                BindingResource::TextureView(&sheet),
                BindingResource::TextureView(&material_view),
                BindingResource::TextureView(&material_view),
            ],
        );
        let loaded = Loaded {
            clips: BTreeMap::new(),
            idle: None,
            flight: None,
            aloft: None,
            base: None,
            wings: None,
            gait: None,
            bones,
            simple,
            corners,
            order,
            holds: Some(holds),
            poses: None,
            paint: Some(paint),
            material,
            sheet,
            material_view,
            from,
            out,
            group,
            pack: Pack {
                corners: vec![],
                indices: vec![],
                from: vec![],
                from_holds: vec![],
                bend: None,
                ..pack
            },
        };
        self.put(name, loaded);
        Ok(())
    }

    /// The finer copy of a unit's model at this level, if it is here.
    pub fn close(&self, unit: &str, model: &str, level: usize) -> Option<(usize, &Level)> {
        let (pack, own) = self.find(&format!("{unit}-close"))?;
        let levels = &own.pack.models.get(model)?.levels;
        Some((pack, &levels[level.min(levels.len() - 1)]))
    }

    /// Give back the graphics memory of a finer copy. Its place among the packs stays, for when it comes again.
    pub fn let_go(&mut self, d: &Device, name: &str) {
        let light = self
            .find(name)
            .and_then(|(_, own)| own.pack.grows_from.as_ref());
        let group = (light.and_then(|own| self.find(own))).map(|(_, own)| own.group.clone());
        if let Some((&k, group)) = self.names.get(name).zip(group) {
            let own = &mut self.packs[k];
            own.pack.models.clear();
            (own.pack.corners, own.pack.indices, own.pack.from) = Default::default();
            own.group = group;
            own.out = None;
            own.free();
            let none = || buffer(d, name, &[], BufferUsages::VERTEX);
            std::mem::replace(&mut own.corners, none()).destroy();
            std::mem::replace(&mut own.order, none()).destroy();
            own.holds.replace(none()).inspect(Buffer::destroy);
        }
    }

    fn put(&mut self, name: &str, loaded: Loaded) {
        match self.names.get(name) {
            Some(&k) => self.packs[k] = loaded,
            None => {
                self.names.insert(name.into(), self.packs.len());
                self.packs.push(loaded);
            }
        }
    }

    /// Put a town together as one model named [`TOWN`] in a pack `name` of its own, so that it draws at one stroke however many
    /// houses it has. It keeps the sheet of `from`, the pack its lots and the pieces of its Walls come from. Its measures are
    /// the map's, and its houses stand `scale` times as large as their models. It gives back the corners and indices of the
    /// nearest level. `ground` is how high the land lies at a place from the middle, against the middle itself.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        &mut self,
        d: &Device,
        name: &str,
        from: &str,
        houses: &[(&str, Place)],
        walls: Option<(&Walls, Vec<(&str, usize)>)>,
        scale: f32,
        ground: &dyn Fn([f32; 2]) -> f32,
    ) -> (Vec<Corner>, Vec<u16>) {
        let Some((_, source)) = self.find(from) else {
            return Default::default();
        };
        let pack = &source.pack;
        let (mut corners, mut indices): (Vec<Corner>, Vec<u16>) = Default::default();
        let mut levels = vec![];
        for level in 0..2 {
            let first = [corners.len(), indices.len()];
            let mut put = |model: &str,
                           large: f32,
                           stand: &dyn Fn(&[Corner]) -> Vec<Corner>,
                           foot: &dyn Fn([f32; 2]) -> f32| {
                let Some(model) = pack.models.get(model) else {
                    return;
                };
                let own = &model.levels[level.min(model.levels.len() - 1)];
                let part = |r: &std::ops::Range<u32>| r.start as usize..r.end as usize;
                let base = (corners.len() - first[0]) as u16;
                let mut stood = stand(&pack.corners[part(&own.corners)]);
                reach_down(&mut stood, large, ground, foot);
                corners.extend(stood);
                indices.extend(pack.indices[part(&own.indices)].iter().map(|&i| i + base));
            };
            for (model, place) in houses {
                let foot = place.foot(ground);
                let large = scale * place.large;
                put(model, large, &|own| place.stand(own, scale), &|_| foot);
            }
            if let Some((walls, pieces)) = &walls {
                for &(model, side) in pieces {
                    put(model, walls.scale(), &|own| walls.bend(side, own), &|at| {
                        ground(at).max(0.)
                    });
                }
            }
            let own = Level {
                corners: first[0] as u32..corners.len() as u32,
                indices: first[1] as u32..indices.len() as u32,
                under: 0,
                out: true,
            };
            levels.push(own);
        }
        let nearest: [u32; 2] = [levels[0].corners.end, levels[0].indices.end];
        let mut joined = Joined {
            corners,
            starting: vec![],
            indices,
        };
        self.stand(d, name, from, &joined, levels);
        joined.corners.truncate(nearest[0] as usize);
        joined.indices.truncate(nearest[1] as usize);
        (joined.corners, joined.indices)
    }

    /// Put one piece of a town's Walls to those that are joined already. Its pack `from` has one copy of each.
    pub fn join(
        &self,
        joined: &mut Joined,
        from: &str,
        walls: &Walls,
        (model, side): (&str, usize),
        ground: &dyn Fn([f32; 2]) -> f32,
    ) {
        let Some(pack) = self.find(from).map(|(_, own)| &own.pack) else {
            return;
        };
        let Some(own) = pack.models.get(model).map(|m| &m.levels[0]) else {
            return;
        };
        let part = |r: &std::ops::Range<u32>| r.start as usize..r.end as usize;
        let base = joined.corners.len() as u16;
        let stand = |all: &[Corner]| {
            let mut stood = walls.bend(side, &all[part(&own.corners)]);
            reach_down(&mut stood, walls.scale(), ground, &|at| ground(at).max(0.));
            stood
        };
        joined.corners.extend(stand(&pack.corners));
        if !pack.from.is_empty() {
            joined.starting.extend(stand(&pack.from));
        }
        let indices = &pack.indices[part(&own.indices)];
        joined.indices.extend(indices.iter().map(|&i| i + base));
    }

    /// Let Walls that are joined stand as one model named [`TOWN`] in a pack `name`, as [`Self::build`] does.
    pub fn stand_walls(&mut self, d: &Device, name: &str, from: &str, joined: &Joined) {
        let own = Level {
            corners: 0..joined.corners.len() as u32,
            indices: 0..joined.indices.len() as u32,
            under: 0,
            out: true,
        };
        self.stand(d, name, from, joined, vec![own.clone(), own]);
    }

    fn stand(&mut self, d: &Device, name: &str, from: &str, joined: &Joined, levels: Vec<Level>) {
        let Some((_, source)) = self.find(from) else {
            return;
        };
        let most = |far: &dyn Fn([f32; 3]) -> f32| {
            let all = joined.corners.iter().map(|c| far(c.position));
            all.fold(1., f32::max)
        };
        let [radius, high] = [most(&|[x, y, _]| x.hypot(y)), most(&|[.., z]| z)];
        let model = Model {
            radius,
            high,
            levels,
        };
        let vertices =
            |all: &[Corner]| buffer(d, name, bytemuck::cast_slice(all), BufferUsages::VERTEX);
        let loaded = Loaded {
            pack: Pack {
                models: [(TOWN.into(), model)].into(),
                corners: vec![],
                indices: vec![],
                bend: None,
                from: vec![],
                from_holds: vec![],
                grows_from: None,
                round: None,
                size: source.pack.size,
                material: source.pack.material,
                manifest: Default::default(),
            },
            clips: BTreeMap::new(),
            idle: Default::default(),
            flight: None,
            aloft: None,
            wings: None,
            base: None,
            gait: None,
            bones: 0,
            simple: false,
            corners: vertices(&joined.corners),
            order: buffer(
                d,
                name,
                bytemuck::cast_slice(&joined.indices),
                BufferUsages::INDEX,
            ),
            holds: None,
            poses: None,
            paint: None,
            material: None,
            sheet: source.sheet.clone(),
            material_view: source.material_view.clone(),
            from: (!joined.starting.is_empty()).then(|| [Some(vertices(&joined.starting)), None]),
            out: source.out.clone(),
            group: source.group.clone(),
        };
        self.put(name, loaded);
    }

    /// Set a town aside under another name, as it stands, before it is built anew.
    pub fn set_aside(&mut self, name: &str, aside: &str) {
        let old = self.names.remove(aside);
        if let Some(own) = self.names.remove(name) {
            self.names.insert(aside.into(), own);
        }
        // The place of what was set aside before is free for the new one.
        if let Some(old) = old {
            self.names.insert(name.into(), old);
        }
    }

    /// Let go of what [`Self::build`] made. Its place among the packs stays, for a town built there again.
    pub fn raze(&mut self, d: &Device, name: &str) {
        if let Some(&k) = self.names.get(name) {
            let own = &mut self.packs[k];
            own.pack.models.clear();
            own.corners = buffer(d, name, &[], BufferUsages::VERTEX);
            own.order = buffer(d, name, &[], BufferUsages::INDEX);
            own.from = None;
        }
    }

    /// An installed pack and its number.
    pub fn find(&self, name: &str) -> Option<(usize, &Loaded)> {
        self.names.get(name).map(|&k| (k, &self.packs[k]))
    }

    /// A pack that is here, and has not been let go of.
    pub fn here(&self, name: &str) -> Option<(usize, &Loaded)> {
        self.find(name).filter(|(_, own)| own.here())
    }

    /// Make one more of the pipelines for the finer copies of what stands this `way`, and say whether all are there. A town casts the
    /// shadow of its finer copy, and only a unit fades.
    pub fn ready_to_grow(&mut self, d: &Device, way: usize) -> bool {
        let own = WAYS + way;
        if self.pipes[own][0].is_none() {
            self.ensure_pipe(d, own, false);
        } else if way == 0 {
            self.ensure_pipe(d, own, true);
        } else {
            self.ensure_fading(d, 2);
        }
        if way == 0 {
            self.pipes[own][1].is_some()
        } else {
            self.fading[2].is_some()
        }
    }

    /// Draw with them once, by one corner of the lighter copy that is shrunk to nothing. A graphics chip may finish a shader only when
    /// something is first drawn with it. `nobody` is [`nobody`].
    pub fn warm_growing(
        &self,
        pass: &mut RenderPass,
        name: &str,
        nobody: &Buffer,
        ground: &[BindGroup; 2],
        sun: bool,
    ) {
        let Some((_, own)) = self.find(name) else {
            return;
        };
        let fading = self.fading[2].iter().flatten();
        let fading = fading.filter(|_| own.holds.is_some() && !sun);
        pass.set_bind_group(1, &ground[0], &[]);
        pass.set_bind_group(2, &ground[1], &[]);
        pass.set_bind_group(3, &own.group, &[]);
        let rows = [&own.corners, nobody].into_iter().chain(&own.holds);
        let rows = rows.chain([&own.corners]).chain(&own.holds);
        for (slot, row) in (0..).zip(rows) {
            pass.set_vertex_buffer(slot, row.slice(..));
        }
        let pipes = &self.pipes[WAYS + own.way()][usize::from(sun)];
        for pipe in pipes.iter().chain(fading) {
            pass.set_pipeline(pipe);
            pass.draw(0..3, 0..1);
        }
    }

    pub fn draw(&self, pass: &mut RenderPass, crowd: &Crowd, sun: bool, ground: &[BindGroup; 2]) {
        self.draw_those(pass, crowd, ground, false, |way, windows| {
            // The sun sees every town whole.
            if windows && !sun && way == 0 {
                self.town.as_ref().expect("Models::prepare before draw")
            } else {
                self.pipes[way][usize::from(sun)]
                    .as_ref()
                    .expect("Models::prepare before draw")
            }
        });
        if sun {
            self.draw_those(pass, crowd, ground, true, |way, _| {
                self.paling[usize::from(way > 0)]
                    .as_ref()
                    .expect("Models::prepare before draw")
            });
        }
    }

    /// Those half there, once everything they may cover is drawn. Their depth goes first, so that only what is nearest shows:
    /// laid over one another, a figure, its shield and its stand would add up to nearly solid.
    pub fn draw_fading(&self, pass: &mut RenderPass, crowd: &Crowd, ground: &[BindGroup; 2]) {
        for step in 0..2 {
            self.draw_those(pass, crowd, ground, true, |way, _| {
                &self.fading[fades(way)]
                    .as_ref()
                    .expect("Models::prepare before draw")[step]
            });
        }
    }

    fn draw_those<'a>(
        &self,
        pass: &mut RenderPass,
        crowd: &Crowd,
        ground: &[BindGroup; 2],
        fading: bool,
        pipe: impl Fn(usize, bool) -> &'a RenderPipeline,
    ) {
        let Some(rows) = crowd
            .rows
            .get()
            .filter(|_| crowd.draws.iter().any(|d| d.0 == fading))
        else {
            return;
        };
        pass.set_bind_group(1, &ground[0], &[]);
        pass.set_bind_group(2, &ground[1], &[]);
        pass.set_vertex_buffer(1, rows.slice(..));
        for (_, pack, level, stands, windows, grows) in crowd.draws.iter().filter(|d| d.0 == fading)
        {
            let p = &self.packs[*pack];
            // A boat tips by the numbers that are a town's windows.
            pass.set_pipeline(pipe(p.way() + WAYS * usize::from(*grows), *windows));
            let out = p.out.as_ref().filter(|_| *grows && level.out);
            pass.set_bind_group(3, out.unwrap_or(&p.group), &[]);
            pass.set_vertex_buffer(0, p.corners.slice(..));
            let from = p.from.iter().flatten().filter(|_| *grows);
            for (slot, own) in (2..).zip(p.holds.iter().chain(from.flatten())) {
                pass.set_vertex_buffer(slot, own.slice(..));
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

/// Whether every clip has poses, all of them in the pack and none in another clip.
fn apart(clips: &BTreeMap<String, Clip>, rows: u32) -> bool {
    let mut spans: Vec<_> = clips
        .values()
        .map(|c| (u32::from(c.first), u32::from(c.first) + u32::from(c.count)))
        .collect();
    spans.sort_unstable();
    spans.iter().all(|s| s.0 < s.1 && s.1 <= rows) && spans.windows(2).all(|s| s[0].1 <= s[1].0)
}

/// A town stands as high as its middle, or higher where the land round it rises: `stands` says how much. Where the land falls
/// away, to a river or down the side of a hill, the feet of its houses and Walls go down to it, so that none hangs in the air.
pub(super) fn reach_down(
    stood: &mut [Corner],
    scale: f32,
    ground: &dyn Fn([f32; 2]) -> f32,
    stands: &dyn Fn([f32; 2]) -> f32,
) {
    for c in stood {
        let [x, y, z] = &mut c.position;
        let up = stands([*x, *y]);
        let foot = *z < FOOT * scale;
        *z += up;
        if foot {
            *z += (ground([*x, *y]) - up).min(0.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn feet_go_down_to_the_land_and_nothing_else_moves() {
        let at = |x: f32, z: f32| Corner {
            position: [x, 0., z],
            ..bytemuck::Zeroable::zeroed()
        };
        let mut wall = [at(5., 0.04), at(5., 2.), at(-5., 0.04), at(-5., 2.)];
        let slope = |[x, _]: [f32; 2]| -0.3 * x;
        reach_down(&mut wall, 1.1, &slope, &|_| 0.);
        assert_eq!(wall.map(|c| c.position[2]), [0.04 - 1.5, 2., 0.04, 2.]);
        // A wall climbs with the land.
        let mut wall = [at(5., 0.04), at(5., 2.), at(-5., 0.04), at(-5., 2.)];
        reach_down(&mut wall, 1.1, &slope, &|at| slope(at).max(0.));
        assert_eq!(wall.map(|c| c.position[2]), [0.04 - 1.5, 2., 1.54, 3.5]);
    }

    /// A town built anew keeps its number and its first index, but not how many follow.
    #[test]
    fn a_town_built_anew_draws_with_its_new_levels() {
        let level = |last| Level {
            corners: 0..last,
            indices: 0..last,
            under: 0,
            out: true,
        };
        let mut crowd = Crowd::default();
        crowd.add(7, &level(900), Stand::new([0.; 3], 0., true));
        crowd.clear();
        for _ in 0..2 {
            crowd.add(7, &level(600), Stand::new([0.; 3], 0., true));
        }
        let (_, _, drawn, stands, _) = &crowd.buckets[crowd.index[&(false, 7, 0, false)]];
        assert_eq!((drawn, stands.len()), (&level(600), 2));
    }

    #[test]
    fn slot_and_push_match_add_and_track_windows() {
        let level = |start, end| Level {
            corners: 0..end,
            indices: start..end,
            under: 0,
            out: true,
        };
        let mut crowd = Crowd::default();
        let a = crowd.slot(false, 2, &level(0, 12));
        let b = crowd.slot(false, 1, &level(0, 6));
        crowd.push(a, Stand::new([1., 2., 3.], 0., true));
        let mut windowed = Stand::new([4., 5., 6.], 0., true);
        windowed.tip = [1, 0];
        crowd.push(b, windowed);
        assert_eq!(
            crowd.index.keys().copied().collect::<Vec<_>>(),
            vec![(false, 1, 0, false), (false, 2, 0, false)]
        );
        assert!(crowd.buckets[b].4);
        assert!(!crowd.buckets[a].4);
        crowd.clear();
        assert!(!crowd.buckets[b].4);
        assert!(crowd.buckets[b].3.is_empty());
    }

    #[test]
    fn a_clip_that_shares_the_poses_of_another_is_refused() {
        let clip = |first, count| Clip {
            first,
            count,
            stride: 0.,
            round: true,
            seconds: 7.,
        };
        // The Spearman's pack, whose last clip is his fall.
        let with = |idle| {
            let clips = [
                ("march", clip(1, 48)),
                ("strike", clip(49, 61)),
                ("fall", clip(110, 40)),
                ("idle", idle),
            ];
            clips.map(|(name, clip)| (name.to_owned(), clip)).into()
        };
        assert!(apart(&with(clip(150, 24)), 174));
        // It ends where the shader looks for it, but in the fall.
        assert!(Idle::own(clip(126, 24), 150).is_some());
        assert!(!apart(&with(clip(126, 24)), 150));
        assert!(!apart(&with(clip(149, 25)), 174));
        assert!(!apart(&with(clip(150, 24)), 173));
        assert!(!apart(&with(clip(150, 0)), 174));
    }

    #[test]
    fn only_the_released_missile_leaves_the_thrower() {
        for (name, bone, last) in [("unit-peltast", 19, 28), ("unit-warakaq", 23, 27)] {
            let mut pack = Pack::read(&crate::board::pack::files(name)).unwrap();
            let before = pack.bend.as_ref().unwrap().poses.clone();
            let strike = Moves::read(name, &mut pack).unwrap().clips["strike"];
            let bend = pack.bend.unwrap();
            let held = usize::from(strike.first);
            for row in 0..usize::from(strike.count) {
                for b in 0..bend.bones as usize {
                    let i = ((held + row) * bend.bones as usize + b) * 12;
                    let pose = &bend.poses[i..i + 12];
                    if b == bone && (24..=last).contains(&row) {
                        let (axes, _) = pose.as_chunks::<4>();
                        assert!(axes.iter().all(|a| a[..3] == [0.; 3]));
                    } else {
                        assert_eq!(pose, &before[i..i + 12], "{name} row {row} bone {b}");
                    }
                }
            }
        }
    }

    #[test]
    fn rockets_stay_in_view_for_the_whole_salvo() {
        let pack = Pack::read(&crate::board::pack::files("unit-rockets")).unwrap();
        let model = &pack.models["rockets"];
        let radius = model.radius.hypot(model.high / 2.);
        // wheels.py sends each rocket up to 62 pack units before it vanishes.
        assert!(radius * unit_extent("rockets", Some("strike")) >= 62.);
        assert_eq!(unit_extent("rockets", None), 2.);
        assert_eq!(unit_extent("artillery", Some("strike")), 2.);
    }

    #[test]
    fn each_scaled_piece_exists_and_keeps_its_stone_radius() {
        let sizes: BTreeMap<&str, f32> =
            serde_json::from_str(include_str!("../../unitScale.json")).unwrap();
        for (name, scale) in sizes {
            assert!(
                crate::board::cast::PIECES.contains(&name.strip_prefix("unit-").unwrap()),
                "{name}"
            );
            let mut pack = Pack::read(&crate::board::pack::files(name)).unwrap();
            let original = pack.corners.clone();
            let base = Moves::read(name, &mut pack).unwrap().base.unwrap();
            assert_eq!(base.scale, scale, "{name}");
            assert!(scale > 1., "{name}");
            let mut radius = 0_f32;
            for (corner, before) in pack.corners.iter().zip(&original) {
                let [x, y, z] = corner.position;
                if z == 0. {
                    radius = radius.max(x.hypot(y) * scale);
                }
                // Away from the rim the only corners of the stone are its centres.
                let [a, b, h] = before.position;
                if h > base.high || a.hypot(b) < base.radius - 2.51 {
                    assert_eq!(corner, before, "{name}");
                }
            }
            assert!((radius - base.radius).abs() < 0.001, "{name}: {radius}");
        }
    }

    /// Measure the width of each contact patch along a radius. A trail or spade may reach
    /// past the rim, but at least half a planted foot, wheel or track sits on the stone.
    #[test]
    fn machines_keep_their_footing() {
        for piece in [
            "landship",
            "tank",
            "panzer",
            "main-battle-tank",
            "autonomous-armour",
            "carrier",
            "rockets",
            "walker",
            "gun",
            "artillery",
            "howitzer",
        ] {
            let name = format!("unit-{piece}");
            let pack = Pack::read(&crate::board::pack::files(&name)).unwrap();
            let bend = pack.bend.as_ref().unwrap();
            let level = &pack.models[piece].levels[0];
            let base: Base = serde_json::from_value(pack.manifest["base"].clone()).unwrap();
            let scale = unit_scale(&name);
            for action in ["strike", "march"] {
                let clip: Clip =
                    serde_json::from_value(pack.manifest["clips"][action].clone()).unwrap();
                for row in std::iter::once(0).chain(clip.first..clip.first + clip.count) {
                    let mut contact = BTreeMap::new();
                    for i in level.corners.clone().map(|k| k as usize) {
                        let bone = bend.holds[i].bones[0];
                        let [x, y, z] = pack.corners[i].position;
                        let part = match piece {
                            "walker" if matches!(bone, 6 | 9 | 12 | 15) => bone,
                            "gun" if matches!(bone, 2 | 14 | 20 | 23) => bone,
                            "artillery" | "howitzer" if matches!(bone, 4 | 5) => bone,
                            "carrier" if bone >= 36 => bone,
                            "rockets" if (13..=19).contains(&bone) => bone,
                            // Group the links of each continuous track together.
                            "landship" | "tank" | "panzer" | "main-battle-tank"
                            | "autonomous-armour"
                                if bone != 0 =>
                            {
                                1 + u8::from(x < 0.)
                            }
                            _ => continue,
                        };
                        let at = (u32::from(row) * bend.bones + u32::from(bone)) as usize * 12;
                        let point = |axis: usize| {
                            let m = &bend.poses[at + axis * 4..];
                            x * m[0] + y * m[1] + z * m[2] + m[3]
                        };
                        if point(2) <= base.high + 0.14 {
                            let d = point(0).hypot(point(1)) * scale;
                            let (near, far) = contact.entry(part).or_insert((d, d));
                            *near = near.min(d);
                            *far = far.max(d);
                        }
                    }
                    for (part, (near, far)) in contact {
                        let fits = if action == "march" && row > 0 {
                            far <= base.radius + 5.
                        } else {
                            (near + far) * 0.5 <= base.radius
                        };
                        assert!(fits, "{piece} {action} {row}, part {part}: {near} to {far}");
                    }
                }
            }
        }
    }

    /// A pack on the simple way with a wheel, a track or a belt would leave it standing.
    #[test]
    fn every_pack_bends_the_way_its_parts_need() {
        let packs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/tabletop");
        let mut others = vec![];
        for entry in std::fs::read_dir(packs).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            if close_units::light(&name).is_some()
                || !std::path::Path::new(packs)
                    .join(&name)
                    .join("skin.v")
                    .exists()
            {
                continue;
            }
            let mut pack = Pack::read(&crate::board::pack::files(&name)).unwrap();
            let moves = Moves::read(&name, &mut pack).unwrap();
            if !moves.simple() {
                others.push(name);
                continue;
            }
            let bend = pack.bend.as_mut().unwrap();
            let had = bend.bones;
            assert!(had as usize <= march::WHEEL, "{name}");
            assert_eq!(moves.gait.map_or(Ok(had), |g| g.mount(bend)), Ok(had));
            let bones = bend.holds.iter().flat_map(|h| h.bones);
            assert!(bones.into_iter().all(|b| u32::from(b) < had), "{name}");
        }
        others.sort();
        let expected = [
            "caravans",
            "scholars",
            "unit-artillery",
            "unit-autonomous-armour",
            "unit-carrier",
            "unit-chariot",
            "unit-gun",
            "unit-howitzer",
            "unit-landship",
            "unit-main-battle-tank",
            "unit-panzer",
            "unit-rockets",
            "unit-tank",
        ];
        assert_eq!(others, expected);
        // The gun as it was before it had a gait.
        let mut pack = Pack::read(&crate::board::pack::files("unit-gun")).unwrap();
        let list = pack.manifest.as_object_mut().unwrap();
        list.remove("gait");
        list["clips"].as_object_mut().unwrap().remove("idle");
        assert!(!Moves::read("unit-gun", &mut pack).unwrap().simple());
    }

    /// The fields of `given` that are not in `known`, at any depth.
    fn unknown_fields(given: &Value, known: &Value) -> Vec<String> {
        match (given, known) {
            (Value::Object(given), Value::Object(known)) => (given.iter())
                .flat_map(|(key, value)| match known.get(key) {
                    Some(known) => unknown_fields(value, known),
                    None => vec![key.clone()],
                })
                .collect(),
            (Value::Array(given), Value::Array(known)) => (given.iter().zip(known))
                .flat_map(|(given, known)| unknown_fields(given, known))
                .collect(),
            _ => vec![],
        }
    }

    #[test]
    fn unknown_gait_fields_are_let_through_but_not_in_our_own_packs() {
        let read = |manifest: &Value| -> Value {
            let moves: Moves = serde_json::from_value(manifest.clone()).unwrap();
            serde_json::to_value(moves.gait.unwrap()).unwrap()
        };
        let packs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/tabletop");
        let mut met = [0; 4];
        for entry in std::fs::read_dir(packs).unwrap() {
            let path = entry.unwrap().path().join("manifest.json");
            let Ok(text) = std::fs::read(&path) else {
                continue;
            };
            let mut manifest: Value = serde_json::from_slice(&text).unwrap();
            if manifest.get("gait").is_none() {
                continue;
            }
            let known = read(&manifest);
            let none: [String; 0] = [];
            assert_eq!(unknown_fields(&manifest["gait"], &known), none, "{path:?}");
            // As a later build might write it: something new on the whole, and on each foot, wheel and track.
            let gait = &mut manifest["gait"];
            gait["later"] = 1.into();
            met[0] += 1;
            for (kind, met) in ["feet", "wheels", "tracks"].iter().zip(&mut met[1..]) {
                for part in gait
                    .get_mut(*kind)
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    part["later"] = 1.into();
                    *met += 1;
                }
            }
            assert_eq!(read(&manifest), known, "{path:?}");
            assert!(!unknown_fields(&manifest["gait"], &known).is_empty());
        }
        assert!(met.iter().all(|&n| n > 0), "{met:?}");
    }

    #[test]
    fn a_march_goes_round_and_a_blow_ends() {
        let march = Clip {
            first: 1,
            count: 48,
            stride: 24.,
            round: true,
            seconds: 0.8,
        };
        assert_eq!(march.at(0.), ([1, 2], 0));
        assert_eq!(march.at(47.5 / 48.), ([48, 1], 127));
        assert_eq!(march.at(1.), ([1, 2], 0));
        let strike = Clip {
            first: 49,
            count: 61,
            stride: 0.,
            round: false,
            seconds: 1.,
        };
        assert_eq!(strike.at(0.), ([49, 50], 0));
        assert_eq!(strike.at(1.), ([109, 109], 0));
        assert_eq!(strike.at(7.), ([109, 109], 0));
    }

    /// Intel Gen12 (UHD 770) draws occasional triangles nondeterministically when `Solid` or `Growing` exceeds 6 varying locations.
    #[test]
    fn solid_stays_within_six_varying_locations() {
        let src = include_str!("models.wgsl");
        for name in ["Solid", "Growing"] {
            let (_, after) = src.split_once(&format!("struct {name} {{")).unwrap();
            let count = after
                .split_once('}')
                .unwrap()
                .0
                .matches("@location(")
                .count();
            assert!(
                (1..=6).contains(&count),
                "{name} has {count} @location(...) varyings; keep <= 6 for Intel Gen12 determinism"
            );
        }
    }

    #[test]
    fn weight_counts_optional_material_sheet_memory() {
        let mut pack = Pack::read(&crate::board::pack::files("unit-foot-close")).unwrap();
        let without = weight(&pack);
        pack.material = Some([1024, 512]);
        let with_half = weight(&pack);
        assert_eq!(with_half - without, 1024 * 512 * 16 / 3);
        pack.material = Some(pack.size);
        let with_full = weight(&pack);
        let [w, h] = pack.size.map(u64::from);
        assert_eq!(with_full - without, w * h * 16 / 3);
    }
}
