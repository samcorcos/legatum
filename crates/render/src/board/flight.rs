//! How aircraft and drones wait in the air. Each leans on its rod in the wind, in its own time, and its propellers turn
//! too fast to follow: while they do, a soft disc (flight.wgsl) stands in for the blades, which would only jump about on
//! the slow clock.
//!
//! A pack has two bones, the base and all the rest, or one for each of its bodies, as the drones do to strike and fall one by
//! one, or more for what moves on its one body, as the Bomber does. When it arrives it gets a bone for each propeller after
//! those, and a standing clip of its own after its other poses. So the lean meets a strike or a fall as any [`Idle::Own`] does.
//! The jet bombers bring an `idle` of their own, wings and all, and keep it.
//!
//! [`Idle::Own`]: super::idle::Idle
use super::models::{Clip, Stand};
use super::pack::{Level, Model, Pack};
use super::{gpu, relief::smooth};
use crate::noise::hash3;
use glam::{Mat4, Vec3, vec3};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use wgpu::{
    BindGroupLayout, BlendState, Device, Queue, RenderPass, RenderPipeline, VertexBufferLayout,
    VertexStepMode, vertex_attr_array,
};

/// One body on a rod: where the rod holds it, and its propellers.
struct Body {
    held: Vec3,
    /// How far it goes at most, in map units, and how far it banks and pitches, in radians.
    lean: [f32; 3],
    hubs: &'static [Vec3],
}

struct Craft {
    bodies: &'static [Body],
    /// From a hub to a blade's tip.
    reach: f32,
    /// Its propellers lift it, and turn level. The others pull it along.
    lifts: bool,
}

const PLANE: [f32; 3] = [0.5, 0.05, 0.02];
const DRONE: [f32; 3] = [0.6, 0.06, 0.05];

const fn plane(hubs: &'static [Vec3]) -> Body {
    Body {
        held: vec3(0., 0., 20.),
        lean: PLANE,
        hubs,
    }
}

const JET: Craft = Craft {
    bodies: &[plane(&[])],
    reach: 0.,
    lifts: false,
};

static FLEET: [(&str, Craft); 8] = [
    ("jet-fighter", JET),
    ("jet-bomber", JET),
    ("stealth-fighter", JET),
    ("stealth-bomber", JET),
    (
        "biplane",
        Craft {
            // Its upper wing is wide and high over the rod: a full bank would carry the tips too far in each picture.
            bodies: &[Body {
                lean: [0.5, 0.045, 0.02],
                ..plane(&[vec3(0., 6.691, 22.775)])
            }],
            reach: 5.549,
            ..JET
        },
    ),
    (
        "fighter",
        Craft {
            bodies: &[plane(&[vec3(0., 13.222, 22.775)])],
            reach: 5.561,
            ..JET
        },
    ),
    (
        "bomber",
        Craft {
            bodies: &[plane(&[
                vec3(-5.274, 9.1, 22.166),
                vec3(5.274, 9.1, 22.166),
            ])],
            reach: 3.45,
            ..JET
        },
    ),
    (
        "drones",
        Craft {
            bodies: &[
                Body {
                    held: vec3(0.9, 6.8, 21.7),
                    lean: DRONE,
                    hubs: &[
                        vec3(-4.849, 1.451, 23.7),
                        vec3(-4.849, 12.949, 23.7),
                        vec3(6.649, 1.451, 23.7),
                        vec3(6.649, 12.949, 23.7),
                    ],
                },
                Body {
                    held: vec3(7., -4.4, 25.9),
                    lean: DRONE,
                    hubs: &[
                        vec3(1.251, -9.749, 27.9),
                        vec3(1.251, 1.749, 27.9),
                        vec3(12.749, -9.749, 27.9),
                        vec3(12.749, 1.749, 27.9),
                    ],
                },
                Body {
                    held: vec3(-6.9, -4.3, 23.8),
                    lean: DRONE,
                    hubs: &[
                        vec3(-12.649, -9.649, 25.8),
                        vec3(-12.649, 1.849, 25.8),
                        vec3(-1.151, -9.649, 25.8),
                        vec3(-1.151, 1.849, 25.8),
                    ],
                },
            ],
            reach: 3.5,
            lifts: true,
        },
    ),
];

fn craft(pack: &str) -> Option<&'static Craft> {
    let name = pack.strip_prefix("unit-")?;
    FLEET.iter().find(|f| f.0 == name).map(|f| &f.1)
}

/// Whether it waits in the air, by a clip from here or by its own.
pub fn flies(pack: &str) -> bool {
    craft(pack).is_some()
}

/// Blades are thinner than this either side of their hub, and nothing else so near it is.
const THIN: f32 = 0.14;

impl Craft {
    fn hubs(&'static self) -> impl Iterator<Item = (usize, Vec3)> {
        let bodies = self.bodies.iter().enumerate();
        bodies.flat_map(|(k, b)| b.hubs.iter().map(move |h| (k, *h)))
    }

    /// The propeller to which a part of the model belongs whose box is this.
    fn blade(&'static self, [low, high]: [Vec3; 2]) -> Option<usize> {
        self.hubs().position(|(_, hub)| {
            let across = if self.lifts { Vec3::Z } else { Vec3::Y };
            let room = Vec3::splat(self.reach + 0.3) * (Vec3::ONE - across) + THIN * across;
            (low - hub).cmpge(-room).all() && (high - hub).cmple(room).all()
        })
    }
}

/// Bone 0 is the base. Then come the bodies, what else moves on a pack's one body, and the blades of each propeller.
fn bone_of_body(k: usize) -> usize {
    1 + k
}

/// Which part of a level each of its corners belongs to: those that touch are one, across a seam in the paint too.
pub(super) fn parts(places: &[Vec3], order: &[u16]) -> Vec<usize> {
    fn root(up: &mut [usize], mut k: usize) -> usize {
        while up[k] != k {
            up[k] = up[up[k]];
            k = up[k];
        }
        k
    }
    let mut first = BTreeMap::new();
    let mut up: Vec<usize> = (places.iter().enumerate())
        .map(|(k, p)| *first.entry(p.to_array().map(f32::to_bits)).or_insert(k))
        .collect();
    for side in order.as_chunks::<3>().0 {
        let [a, b, c] = side.map(|k| root(&mut up, k.into()));
        up[b] = a;
        let c = root(&mut up, c);
        up[c] = a;
    }
    (0..places.len()).map(|k| root(&mut up, k)).collect()
}

fn read(pose: &[f32]) -> Mat4 {
    let mut m = [0.; 16];
    m[..12].copy_from_slice(&pose[..12]);
    m[15] = 1.;
    Mat4::from_cols_array(&m).transpose()
}

fn write(pose: &mut [f32], m: Mat4) {
    pose[..12].copy_from_slice(&m.transpose().to_cols_array()[..12]);
}

/// Its poses, and seconds from the first to the first again.
const POSES: u16 = 48;
const ROUND: f32 = 11.;

/// How a body leans at a share of its round. `own` keeps the drones of one swarm out of step.
fn lean(body: &Body, share: f32, own: f32) -> Mat4 {
    let t = TAU * (share + own);
    let [far, bank, pitch] = body.lean;
    // Slow, with a smaller, quicker give on top, so that it doesn't rock like a pendulum.
    let side = 0.72 * (2. * t).sin() + 0.28 * (5. * t + 1.3).sin();
    let along = 0.7 * (t + 0.8).sin() + 0.3 * (3. * t + 2.1).sin();
    // It goes over the way it leans.
    Mat4::from_translation(vec3(far * side, 0.6 * far * along, 0.) + body.held)
        * Mat4::from_rotation_y(bank * side)
        * Mat4::from_rotation_x(-pitch * along)
        * Mat4::from_translation(-body.held)
}

/// What a loaded aircraft keeps to place its discs.
pub struct Flight {
    craft: &'static Craft,
    bones: usize,
    /// The bone of its first propeller's blades.
    blades: usize,
    poses: Vec<f32>,
    pub clip: Clip,
}

/// Give an aircraft's pack its bones and its standing clip. `None` for any other, and for one that has its own `idle`. What moves
/// on an aircraft goes round a `watch` clip meanwhile, if the pack has one, and leans with it.
pub fn prepare(name: &str, pack: &mut Pack, clips: &BTreeMap<String, Clip>) -> Option<Flight> {
    let craft = craft(name).filter(|_| !clips.contains_key("idle"))?;
    let count = craft.bodies.len();
    let fits = |had: usize| had == 2 || had == 1 + count || (had > 2 && count == 1);
    let bend = (pack.bend.as_mut()).filter(|b| fits(b.bones as usize))?;
    let had = bend.bones as usize;
    let blades = had.max(bone_of_body(count));
    for level in pack.models.values().flat_map(|m| &m.levels) {
        let corners = level.corners.start as usize..level.corners.end as usize;
        let order = level.indices.start as usize..level.indices.end as usize;
        let places: Vec<Vec3> = (pack.corners[corners.clone()].iter())
            .map(|c| c.position.into())
            .collect();
        let parts = parts(&places, &pack.indices[order]);
        let mut boxes = BTreeMap::new();
        for (part, p) in parts.iter().zip(&places) {
            let whole = boxes.entry(part).or_insert([*p; 2]);
            *whole = [whole[0].min(*p), whole[1].max(*p)];
        }
        for ((part, p), hold) in parts.iter().zip(&places).zip(&mut bend.holds[corners]) {
            let away = |b: &Body| (b.held - *p).truncate().length();
            let near = (0..count).map(|k| (k, away(&craft.bodies[k])));
            let bone = match craft.blade(boxes[part]) {
                Some(hub) => blades + hub,
                // Drones reach over one another, so a pack that says whose a corner is knows better than its place does.
                None if had > 2 => continue,
                None => bone_of_body(near.min_by(|a, b| a.1.total_cmp(&b.1))?.0),
            };
            for held in hold.bones.iter_mut().filter(|b| **b > 0) {
                *held = bone as u8;
            }
        }
    }
    let bones = blades + craft.hubs().count();
    let first = (bend.poses.len() / (12 * had)) as u16;
    let spins = clips
        .get("strike")
        .map_or(0..0, |c| c.first..c.first + c.count);
    let mut poses = vec![0.; (first + POSES) as usize * bones * 12];
    for (row, pose) in poses.chunks_exact_mut(bones * 12).enumerate() {
        let stands = row as u16 >= first;
        let pose_of = |row: usize, bone: usize| read(&bend.poses[(row * had + bone) * 12..]);
        let from = if stands { 0 } else { row };
        write(pose, pose_of(from, 0));
        let bodies: Vec<Mat4> = (craft.bodies.iter().enumerate())
            .map(|(k, body)| {
                let share = (row as f32 - f32::from(first)) / f32::from(POSES);
                let own = 0.37 * k as f32;
                let whole = pose_of(from, bone_of_body(k).min(had - 1));
                if stands {
                    lean(body, share, own) * whole
                } else {
                    whole
                }
            })
            .collect();
        for (k, m) in bodies.iter().enumerate() {
            write(&mut pose[12 * bone_of_body(k)..], *m);
        }
        for bone in bone_of_body(count)..had {
            let m = match clips.get("watch") {
                _ if !stands => pose_of(row, bone),
                None => bodies[0] * pose_of(0, bone),
                Some(watch) => {
                    let share = (row as f32 - f32::from(first)) / f32::from(POSES);
                    let ([a, b], part) = watch.at(share);
                    let part = f32::from(part) / 255.;
                    bodies[0]
                        * (pose_of(a.into(), bone) * (1. - part) + pose_of(b.into(), bone) * part)
                }
            };
            write(&mut pose[12 * bone..], m);
        }
        // The blades of a propeller that turns are drawn into its hub, and its disc shows instead.
        let turns = stands || spins.contains(&(row as u16));
        for (n, (k, hub)) in craft.hubs().enumerate() {
            let size = if turns { 0. } else { 1. };
            let drawn = Mat4::from_translation(hub)
                * Mat4::from_scale(Vec3::splat(size))
                * Mat4::from_translation(-hub);
            write(&mut pose[12 * (blades + n)..], bodies[k] * drawn);
        }
    }
    bend.bones = bones as u32;
    bend.poses.clone_from(&poses);
    Some(Flight {
        craft,
        bones,
        blades,
        poses,
        clip: Clip {
            first,
            count: POSES,
            stride: 0.,
            round: true,
            seconds: ROUND,
        },
    })
}

/// A bomb falls farther than this from its aircraft in a strike, in map units, and nothing that belongs to it goes so far.
const LOOSE: f32 = 8.;

/// The bones that leave the airframe in its strike.
fn loose(pack: &Pack, corners: std::ops::Range<usize>, strike: &Clip) -> Vec<u8> {
    let Some(bend) = &pack.bend else {
        return vec![];
    };
    let at = |row: u16, bone: u32| {
        read(&bend.poses[(u32::from(row) * bend.bones + bone) as usize * 12..])
    };
    (2..bend.bones)
        .filter(|&bone| {
            let own: Vec<Vec3> = (corners.clone())
                .filter(|&k| u32::from(bend.holds[k].bones[0]) == bone)
                .map(|k| pack.corners[k].position.into())
                .collect();
            let middle = own.iter().sum::<Vec3>() / own.len().max(1) as f32;
            let strays = |row| {
                let [part, frame] = [bone, 1].map(|b| at(row, b).transform_point3(middle));
                part.distance(frame) > LOOSE
            };
            !own.is_empty() && (strike.first..strike.first + strike.count).any(strays)
        })
        .map(|bone| bone as u8)
        .collect()
}

/// What of an aircraft flies: the same model without the stone and the rod that hold it up, and without bombs of its own.
/// Those stop a little way under it, where the top of its stone would be, so the page draws the ones that reach the ground.
///
/// Nothing in the pack says which part is which. The stand is whatever hangs together with something on bone 0, and a bomb
/// whatever leaves the airframe in a strike. Each level's triangles are put in order, what stays behind first, so that what
/// flies is one run of them and one stroke to draw. `None` for a piece that never leaves its hex.
pub fn aloft(name: &str, pack: &mut Pack, clips: &BTreeMap<String, Clip>) -> Option<Model> {
    craft(name).filter(|c| !c.lifts)?;
    let mut model = pack.models.get(name.strip_prefix("unit-")?)?.clone();
    for level in &mut model.levels {
        let corners = level.corners.start as usize..level.corners.end as usize;
        let order = level.indices.start as usize..level.indices.end as usize;
        let loose = (clips.get("strike")).map_or(vec![], |c| loose(pack, corners.clone(), c));
        let places: Vec<Vec3> = (pack.corners[corners.clone()].iter())
            .map(|c| c.position.into())
            .collect();
        let parts = parts(&places, &pack.indices[order.clone()]);
        let holds = &pack.bend.as_ref()?.holds[corners];
        let held = |k: usize, by: &dyn Fn(u8) -> bool| {
            let mut own = holds[k].bones.iter().zip(holds[k].shares);
            own.any(|(&bone, share)| share > 0 && by(bone))
        };
        let stand: std::collections::BTreeSet<usize> = (0..places.len())
            .filter(|&k| held(k, &|bone| bone == 0))
            .map(|k| parts[k])
            .collect();
        let stays = |side: &[u16; 3]| {
            stand.contains(&parts[usize::from(side[0])])
                || side
                    .iter()
                    .all(|&k| !held(k.into(), &|bone| !loose.contains(&bone)))
        };
        let sides = pack.indices[order.clone()].as_chunks::<3>().0;
        let (left, flies): (Vec<_>, Vec<_>) = sides.iter().copied().partition(stays);
        let first = level.indices.start + 3 * left.len() as u32;
        pack.indices[order].copy_from_slice([left, flies].concat().as_flattened());
        *level = Level {
            corners: level.corners.clone(),
            indices: first..level.indices.end,
            ..level.clone()
        };
    }
    let whole = model.levels.iter().all(|l| !l.indices.is_empty());
    whole.then_some(model)
}

/// An aircraft on its way through the air, as the page places it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// How high its stand would be over the sea.
    pub height: f32,
    /// Radians, its right wing down.
    pub roll: f32,
    /// From 0 to 1, how much of it shows as it comes and goes.
    pub shown: f32,
}

/// How high over its stone an aircraft is held: it banks about itself, not about its missing stand.
const HELD: f32 = 22.;
/// The most that [`Stand::tip`] can say.
const STEEPEST: f32 = 0.78;

impl Air {
    /// `Stand::tip` tips a boat a little and makes it as much larger. Made as much smaller again, that is a true turn.
    pub fn put(&self, stand: &mut Stand) {
        let roll = self.roll.clamp(-STEEPEST, STEEPEST);
        let (s, c) = stand.turn.sin_cos();
        let aside = HELD * stand.scale * roll.sin();
        stand.at[0] += aside * c;
        stand.at[1] += aside * s;
        // The page projects bombs, tracers and smoke at height + HELD, whatever the wingspan.
        stand.at[2] = self.height + HELD * (1. - stand.scale * roll.cos());
        stand.scale *= roll.cos();
        stand.tip = [c, s].map(|k| (roll.tan() * k * f32::from(i16::MAX)).round() as i16);
        // It turns whole (`leant` in models.wgsl).
        stand.tint[2] = 128;
        stand.tint[3] = crate::board::models::shows(self.shown);
    }
}

/// Device pixels to a map unit where the lean begins to show. Farther off nobody could see it move.
const NEAR: f32 = 0.6;

/// Frames a second it asks of the page's slow clock.
pub fn rate(pixels: f32) -> u8 {
    if pixels > NEAR { 4 } else { 0 }
}

/// The disc of a propeller: its hub and how much of it shows, then two spokes at right angles, each with a number: which way
/// its paint lies, and whether it has the pale tips of an aeroplane's.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Disc {
    hub: [f32; 3],
    shown: f32,
    spoke: [f32; 3],
    turned: f32,
    other: [f32; 3],
    tips: f32,
}

impl Flight {
    /// A bone of a piece that stands so, as `pose` in models.wgsl has it.
    fn bone(&self, k: usize, s: &Stand) -> Mat4 {
        let row = |row: usize| read(&self.poses[(row * self.bones + k) * 12..]);
        let between = |[a, b]: [usize; 2], part: f32| row(a) * (1. - part) + row(b) * part;
        let moving = between(s.rows.map(usize::from), f32::from(s.owner[3]) / 255.);
        let [weight, part, _, count] = s.blend.map(usize::from);
        let end = self.poses.len() / (12 * self.bones);
        let step = part * count;
        let rest = if count > 1 {
            [step >> 8, ((step >> 8) + 1) % count].map(|k| end - count + k)
        } else {
            [0; 2]
        };
        let weight = weight as f32 / 255.;
        moving * (1. - weight) + between(rest, (step & 255) as f32 / 256.) * weight
    }

    /// The discs of a piece that stands so. As much of each shows as is missing of its blades.
    pub fn discs(&self, id: u32, s: &Stand, seconds: f32) -> impl Iterator<Item = Disc> {
        let [east, south] = s.tip.map(|t| f32::from(t) / f32::from(i16::MAX));
        // `tipped` in models.wgsl.
        let grown = (1. + east * east + south * south).sqrt();
        let [a, b, both] = [south * south, east * east, -east * south].map(|v| v / (1. + grown));
        // What stands leans over its rod instead (`leant`).
        let stands = s.tint[2] < 128 && s.tint[2] & 3 == super::lean::FLIES;
        let tipped = Mat4::from_cols(
            vec3(1. + a, both, east).extend(0.),
            vec3(both, 1. + b, south).extend(0.),
            vec3(-east, -south, 1.).extend(0.),
            glam::Vec4::W,
        );
        let there = f32::from(s.tint[3].saturating_sub(128)) / 127.;
        let place = Mat4::from_translation(s.at.into())
            * if stands { Mat4::IDENTITY } else { tipped }
            * Mat4::from_rotation_z(s.turn)
            * Mat4::from_scale(Vec3::splat(s.scale));
        let reach = self.craft.reach;
        let first = self.blades;
        self.craft
            .hubs()
            .enumerate()
            .filter_map(move |(n, (k, hub))| {
                let body = self.bone(bone_of_body(k), s);
                let blades = self.bone(first + n, s);
                let left = blades.x_axis.length() / body.x_axis.length().max(1e-3);
                let shown = there * smooth(0., 1., 1. - left);
                let m = place * body;
                let hub = m.transform_point3(hub);
                let lean = |v: Vec3| {
                    if stands {
                        super::lean::flown(v, s)
                    } else {
                        Vec3::ZERO
                    }
                };
                let foot: Vec3 = s.at.into();
                let turned = |v: Vec3| {
                    let v = m.transform_vector3(v * reach);
                    (v + lean(v)).into()
                };
                let other = if self.craft.lifts { Vec3::Y } else { Vec3::Z };
                // Neighbours turn against each other, as they do on a real drone.
                let way = if n % 2 == 0 { 1. } else { -1. };
                let luck = hash3(id as i32, n as i32, 3645) as f32;
                (shown > 0.01).then(|| Disc {
                    hub: (hub + lean(hub - foot - Vec3::Z * super::lean::ROD * s.scale)).into(),
                    shown,
                    spoke: turned(Vec3::X),
                    turned: TAU * (luck + way * seconds / 9.).fract(),
                    other: turned(other),
                    tips: f32::from(!self.craft.lifts),
                })
            })
    }
}

/// Every disc in view.
pub struct Discs {
    layout: wgpu::PipelineLayout,
    pipe: Option<RenderPipeline>,
    pub list: Vec<Disc>,
    rows: gpu::Rows,
}

impl Discs {
    pub fn new(d: &Device, light: &BindGroupLayout) -> Self {
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("discs"),
            bind_group_layouts: &[Some(light)],
            immediate_size: 0,
        });
        Self {
            layout,
            pipe: None,
            list: Vec::new(),
            rows: Default::default(),
        }
    }

    fn build_pipe(d: &Device, layout: &wgpu::PipelineLayout) -> RenderPipeline {
        let parts = [include_str!("light.wgsl"), include_str!("flight.wgsl")];
        let module = gpu::module(d, "discs", &parts);
        let rows = VertexBufferLayout {
            array_stride: size_of::<Disc>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
        };
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("discs"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("disc"),
                compilation_options: Default::default(),
                buffers: &[Some(rows)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            // What is solid hides it, and it hides nothing.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: gpu::DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: crate::gpu::SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("disc_color"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: gpu::PICTURE,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    pub fn send(&mut self, d: &Device, q: &Queue) {
        self.rows.set(d, q, &self.list);
        if !self.list.is_empty() && self.pipe.is_none() {
            self.pipe = Some(Self::build_pipe(d, &self.layout));
        }
    }

    /// Over everything solid.
    pub fn draw(&self, pass: &mut RenderPass) {
        let (Some(rows), Some(pipe)) = (self.rows.get(), self.pipe.as_ref()) else {
            return;
        };
        pass.set_pipeline(pipe);
        pass.set_vertex_buffer(0, rows.slice(..));
        pass.draw(0..4, 0..self.rows.count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{
        cast,
        pack::{self, Bend},
    };

    fn loaded(piece: &str) -> Option<(Pack, Bend, Flight)> {
        let name = format!("unit-{piece}");
        let mut pack = Pack::read(&pack::files(&name)).unwrap();
        let clips = serde_json::from_value(pack.manifest["clips"].clone()).unwrap_or_default();
        let before = Pack::read(&pack::files(&name)).unwrap().bend;
        let flight = prepare(&name, &mut pack, &clips)?;
        Some((pack, before.unwrap(), flight))
    }

    fn fleet() -> impl Iterator<Item = (&'static str, Pack, Bend, Flight)> {
        (cast::PIECES.into_iter()).filter_map(|p| loaded(p).map(|(a, b, c)| (p, a, b, c)))
    }

    /// Where a corner is in one row.
    fn place(pack: &Pack, bend: &Bend, row: usize, corner: usize) -> Vec3 {
        let p = Vec3::from(pack.corners[corner].position);
        let hold = &bend.holds[corner];
        (hold.bones.iter().zip(hold.shares))
            .map(|(&bone, share)| {
                let at = (row * bend.bones as usize + usize::from(bone)) * 12;
                read(&bend.poses[at..]).transform_point3(p) * f32::from(share) / 255.
            })
            .sum()
    }

    #[test]
    fn each_aircraft_leans_a_little_and_its_stone_never() {
        let mut found = vec![];
        for (piece, pack, before, flight) in fleet() {
            found.push(piece);
            let bend = pack.bend.as_ref().unwrap();
            let first = usize::from(flight.clip.first);
            assert_eq!(
                first,
                before.poses.len() / (12 * before.bones as usize),
                "{piece}"
            );
            let blades = flight.blades;
            let mut farthest = 0_f32;
            for k in (0..pack.corners.len()).step_by(7) {
                let hold = &bend.holds[k];
                let from = place(&pack, bend, 0, k);
                assert!(from.distance(pack.corners[k].position.into()) < 1e-4);
                if hold.bones.iter().any(|&b| usize::from(b) >= blades) {
                    continue;
                }
                // Its strike and its fall are as they were.
                for row in [first / 3, first - 1] {
                    let now = place(&pack, bend, row, k);
                    assert!(
                        now.distance(place(&pack, &before, row, k)) < 1e-4,
                        "{piece}"
                    );
                }
                let mut last = place(&pack, bend, first + usize::from(POSES) - 1, k);
                for row in first..first + usize::from(POSES) {
                    let now = place(&pack, bend, row, k);
                    farthest = farthest.max(now.distance(from));
                    assert!(now.distance(last) < 0.45, "{piece} jumps at {row}");
                    last = now;
                    let stone = from.z < 2.78;
                    assert!(!stone || now == from, "{piece}: its stone moves");
                }
            }
            assert!((0.7..1.8).contains(&farthest), "{piece}: {farthest}");
        }
        assert_eq!(found.len(), 6, "{found:?}");
    }

    /// The drones bring a bone for each body, the Bomber more for its one body.
    #[test]
    fn what_a_pack_moves_itself_goes_as_it_did_and_blades_come_after_it() {
        for (piece, came) in [("bomber", 9), ("drones", 4), ("fighter", 2)] {
            let (pack, before, flight) = loaded(piece).unwrap();
            assert_eq!((before.bones as usize, flight.blades), (came, came));
            let bend = pack.bend.as_ref().unwrap();
            let hubs = flight.craft.hubs().count();
            assert_eq!(bend.bones as usize, came + hubs, "{piece}");
            for row in 0..usize::from(flight.clip.first) {
                let [new, old] = [bend, &before].map(|b| row * b.bones as usize * 12);
                let size = came * 12;
                assert_eq!(
                    bend.poses[new..new + size],
                    before.poses[old..old + size],
                    "{piece} row {row}"
                );
            }
        }
    }

    #[test]
    fn blades_give_way_to_discs_and_nothing_else_does() {
        for (piece, pack, _, flight) in fleet() {
            let bend = pack.bend.as_ref().unwrap();
            let blades = flight.blades;
            let mut counts = vec![];
            for (n, (_, hub)) in flight.craft.hubs().enumerate() {
                for (fine, level) in pack.models[piece].levels.iter().enumerate() {
                    let own: Vec<_> = (level.corners.clone())
                        .map(|k| k as usize)
                        .filter(|&k| {
                            usize::from(bend.holds[k].bones[0]) == blades + n
                                || usize::from(bend.holds[k].bones[1]) == blades + n
                        })
                        .collect();
                    let far = |k: &usize| Vec3::from(pack.corners[*k].position).distance(hub);
                    let tip = own.iter().map(far).fold(0., f32::max);
                    let gap = (tip - flight.craft.reach).abs();
                    assert!(gap < 0.35, "{piece} {n}: {tip}");
                    // Opposite blades: their middle is the hub.
                    let low = own.iter().map(|&k| Vec3::from(pack.corners[k].position));
                    let [low, high] =
                        low.fold([Vec3::MAX, Vec3::MIN], |[a, b], p| [a.min(p), b.max(p)]);
                    let off = ((low + high) / 2.).distance(hub);
                    assert!(piece == "bomber" || off < 0.12, "{piece} {n}: {off}");
                    if fine == 0 {
                        counts.push(own.len());
                    }
                    for k in own {
                        let row = usize::from(flight.clip.first);
                        let shrunk = place(&pack, bend, row, k).distance(hub);
                        assert!(shrunk < 2., "{piece} {n}: {shrunk}");
                    }
                }
            }
            // A stray part near one of them, or a blade's side left behind, would make them differ. The coarser level
            // simplifies some blades more than others.
            let alike = counts.iter().all(|&n| n == counts[0]);
            assert!(alike, "{piece}: {counts:?}");
        }
    }

    /// Whoever rebuilds a pack with its rods elsewhere moves `held` in `FLEET` too.
    #[test]
    fn each_rod_ends_where_its_body_is_held() {
        for (piece, pack, _, flight) in fleet() {
            for level in &pack.models[piece].levels {
                let corners = level.corners.start as usize..level.corners.end as usize;
                let order = level.indices.start as usize..level.indices.end as usize;
                let places: Vec<Vec3> = (pack.corners[corners].iter())
                    .map(|c| c.position.into())
                    .collect();
                let mut rods = BTreeMap::<_, Vec<Vec3>>::new();
                for (part, p) in parts(&places, &pack.indices[order]).iter().zip(&places) {
                    rods.entry(*part).or_default().push(*p);
                }
                let top = |rod: &Vec<Vec3>| {
                    let ends = rod.iter().map(|p| p.z);
                    let [low, high] = ends.fold([f32::MAX, 0.], |[a, b], z| [z.min(a), z.max(b)]);
                    let ring: Vec<_> = rod.iter().filter(|p| p.z > high - 0.05).collect();
                    let middle = ring.iter().copied().sum::<Vec3>() / ring.len() as f32;
                    (low < 4.5 && high > 12.).then_some(middle)
                };
                let tops: Vec<_> = rods.values().filter_map(top).collect();
                assert_eq!(tops.len(), flight.craft.bodies.len(), "{piece}");
                for body in flight.craft.bodies {
                    let near = |t: &&Vec3| {
                        let off = **t - body.held;
                        off.truncate().length() < 1.3 && (0. ..4.).contains(&off.z)
                    };
                    assert!(tops.iter().any(|t| near(&t)), "{piece}: {tops:?}");
                }
            }
        }
    }

    #[test]
    fn discs_come_and_go_with_the_blades_without_a_jump() {
        let (_, _, flight) = loaded("drones").unwrap();
        let shown = |s: &Stand| -> Vec<f32> { flight.discs(1, s, 3.).map(|d| d.shown).collect() };
        let mut stand = Stand::new([0.; 3], 0., true);
        assert!(shown(&stand).is_empty());
        let idle = crate::board::idle::Idle::Own(flight.clip);
        let ([a, b], part) = idle.at(1, 3.);
        (stand.rows, stand.owner[3]) = ([a, b], part);
        assert_eq!(shown(&stand), [1.; 12]);
        // It falls: pose 37 on is the fall, and it leaves its lean as `kept` says.
        let mut last = 1.;
        for step in 0..=30 {
            let share = step as f32 / 100.;
            stand.rows = [37, 38];
            stand.owner[3] = 0;
            stand.blend = idle.under(1, 3., crate::board::idle::kept("fall", share));
            let now = shown(&stand).first().copied().unwrap_or(0.);
            assert!(now <= last && last - now < 0.2, "{last} {now}");
            last = now;
        }
        assert_eq!(last, 0.);
        assert_eq!(
            loaded("jet-fighter")
                .unwrap()
                .2
                .discs(1, &stand, 3.)
                .count(),
            0
        );
        assert!(loaded("foot").is_none());
    }

    #[test]
    fn far_off_it_asks_for_no_frames() {
        assert_eq!([NEAR, 1.25].map(rate), [0, 4]);
    }

    const AIRCRAFT: [&str; 7] = [
        "biplane",
        "fighter",
        "bomber",
        "jet-fighter",
        "jet-bomber",
        "stealth-fighter",
        "stealth-bomber",
    ];

    /// In every aircraft's pack the stand and the bombs are found, and the whole airframe but nothing else flies.
    #[test]
    fn what_flies_is_the_airframe_without_its_stand_or_its_bombs() {
        for piece in AIRCRAFT {
            let name = format!("unit-{piece}");
            let mut pack = Pack::read(&pack::files(&name)).unwrap();
            let clips = serde_json::from_value(pack.manifest["clips"].clone()).unwrap_or_default();
            prepare(&name, &mut pack, &clips);
            let sides = |order: &[u16]| {
                let mut all = order.as_chunks::<3>().0.to_vec();
                all.sort_unstable();
                all
            };
            let before = pack.indices.clone();
            let model = aloft(&name, &mut pack, &clips).unwrap();
            for (whole, flies) in pack.models[piece].levels.iter().zip(&model.levels) {
                let run = whole.indices.start as usize..whole.indices.end as usize;
                assert_eq!(
                    sides(&pack.indices[run.clone()]),
                    sides(&before[run]),
                    "{piece}: a side is lost"
                );
                assert_eq!(flies.indices.end, whole.indices.end, "{piece}");
                assert!(flies.indices.start > whole.indices.start, "{piece}");
                let corners = whole.corners.start as usize..whole.corners.end as usize;
                let loose = clips
                    .get("strike")
                    .map_or(vec![], |c| loose(&pack, corners, c));
                assert_eq!(
                    !loose.is_empty(),
                    piece.ends_with("bomber"),
                    "{piece}: {loose:?}"
                );
                let holds = &pack.bend.as_ref().unwrap().holds;
                let used = |r: std::ops::Range<u32>| {
                    pack.indices[r.start as usize..r.end as usize]
                        .iter()
                        .map(|&k| whole.corners.start as usize + usize::from(k))
                };
                for k in used(flies.indices.clone()) {
                    let hold = &holds[k];
                    let mut own = hold.bones.iter().zip(hold.shares).filter(|h| h.1 > 0);
                    assert!(own.all(|(b, _)| *b != 0 && !loose.contains(b)), "{piece}");
                }
                for k in used(whole.indices.start..flies.indices.start) {
                    let at = Vec3::from(pack.corners[k].position);
                    let stand = at.z < 22.6 && at.truncate().length() < 13.5;
                    assert!(
                        stand || loose.contains(&holds[k].bones[0]),
                        "{piece}: {at} stays behind"
                    );
                }
            }
        }
        let clips = BTreeMap::new();
        for piece in ["foot", "drones"] {
            let name = format!("unit-{piece}");
            let mut pack = Pack::read(&pack::files(&name)).unwrap();
            assert!(aloft(&name, &mut pack, &clips).is_none(), "{piece}");
        }
    }

    /// It keeps its shape and its middle keeps its place however far it banks, and its right wing goes down.
    /// A bank in the air turns a disc whole, a lean on the stand turns it about the end of the rod, and neither does both.
    #[test]
    fn discs_go_with_a_bank_and_with_a_lean() {
        let (_, _, flight) = loaded("bomber").unwrap();
        let level = |mut s: Stand| {
            s.rows = [flight.clip.first; 2];
            s
        };
        let hubs = |s: &Stand| -> Vec<Vec3> {
            (flight.discs(1, s, 0.).map(|d| Vec3::from(d.hub))).collect()
        };
        let mut ground = level(Stand::new([100., 40., 0.], 0.7, true));
        for scale in [1., 1.4, super::super::models::unit_scale("unit-bomber")] {
            ground.scale = scale;
            let mut leans = ground;
            super::super::lean::give(&mut leans, [0.2, -0.1], super::super::lean::FLIES);
            let (still, leant) = (hubs(&ground), hubs(&leans));
            assert!(!still.is_empty() && still.len() == leant.len());
            for (a, b) in still.iter().zip(&leant) {
                let arm = *a - vec3(100., 40., super::super::lean::ROD * ground.scale);
                // `leant` in models.wgsl.
                let tip = leans.tip.map(|t| f32::from(t) / f32::from(i16::MAX));
                let by = vec3(
                    -tip[0] * arm.z,
                    -tip[1] * arm.z,
                    tip[0] * arm.x + tip[1] * arm.y,
                );
                assert!(b.distance(*a + by) < 0.01, "{a} {b}");
            }
        }
        let air = |roll| {
            let mut s = ground;
            let shown = 1.;
            Air {
                height: 62.,
                roll,
                shown,
            }
            .put(&mut s);
            hubs(&s)
        };
        let middle = vec3(100., 40., 62. + HELD);
        for (a, b) in air(0.).iter().zip(&air(0.5)) {
            assert!((a.distance(middle) - b.distance(middle)).abs() < 0.05);
            assert!(a.distance(*b) > 1.);
        }
    }

    #[test]
    fn an_aircraft_banks_about_itself() {
        for (turn, piece) in [
            (0., "unit-foot"),
            (1.1, "unit-fighter"),
            (-2.6, "unit-bomber"),
        ] {
            let size = super::super::models::unit_scale(piece);
            for roll in [0., 0.5, -0.5] {
                let mut stand = Stand::new([100., 40., 0.], turn, true);
                stand.scale = size;
                let air = Air {
                    height: 62.,
                    roll,
                    shown: 1.,
                };
                air.put(&mut stand);
                assert!(!stand.fades());
                let tip = stand.tip.map(|t| f32::from(t) / f32::from(i16::MAX));
                // As models.wgsl puts a corner in its place.
                let put = |p: Vec3| {
                    let p = Mat4::from_rotation_z(stand.turn).transform_vector3(p * stand.scale);
                    let up = p.z + tip[0] * p.x + tip[1] * p.y;
                    let grown = (1. + tip[0] * tip[0] + tip[1] * tip[1]).sqrt();
                    let k = (tip[0] * p.y - tip[1] * p.x) / (1. + grown);
                    let [x, y] = [
                        p.x - tip[0] * p.z - tip[1] * k,
                        p.y - tip[1] * p.z + tip[0] * k,
                    ];
                    vec3(x, y, up) + Vec3::from(stand.at)
                };
                let middle = put(vec3(0., 0., HELD));
                assert!(middle.distance(vec3(100., 40., 62. + HELD)) < 0.02);
                // Its nose is to the south at turn 0, and so its right wing to the west.
                let [right, nose, top] = [-Vec3::X, Vec3::Y, Vec3::Z]
                    .map(|d| put(vec3(0., 0., HELD) + d * 20.) - middle);
                assert!(
                    (right.z + 20. * size * roll.sin()).abs() < 0.02,
                    "{turn} {roll}"
                );
                for side in [right, nose, top] {
                    assert!(
                        (side.length() - 20. * size).abs() < 0.02,
                        "{turn} {roll}: {side}"
                    );
                }
                assert!(right.dot(top).abs() < 0.1 && nose.z.abs() < 0.02);
            }
        }
    }
}
