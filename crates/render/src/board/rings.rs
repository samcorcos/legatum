//! The ring of light on the ground round each unit, in its owner's colour (rings.wgsl), and taking the display stone out
//! of the packs that carry one.
//!
//! A pack still holds the round stone its figure was made on. A unit stands on the land itself, so nothing draws the stone,
//! and the figure comes down by the stone's height ([`STONE`]).
use super::flight;
use super::gpu::{self, Draw, Into};
use super::models::Clip;
use super::pack::Pack;
use super::relief::smooth;
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use wgpu::{
    BindGroup, BindGroupLayout, Device, Queue, RenderPass, RenderPipeline, VertexBufferLayout,
    VertexStepMode, vertex_attr_array,
};

/// How thick the stone in every unit pack is, in map units: the height of the soles of the figure on it.
pub const STONE: f32 = 2.772;
/// How far out a unit looks for the highest ground to stand on, as a share of its ring: about where its feet, hooves or
/// wheels are.
pub const FEET: f32 = 0.45;
/// Encoded radius threshold separating subtle squad rings (`(-AO_OFFSET, 0)`) from per-soldier
/// ground contact AO discs (`<= -AO_OFFSET`, radius `-(r + AO_OFFSET)`), matching `rings.wgsl`.
pub const AO_OFFSET: f32 = 500.;
/// Steps round the ring and across it, as in rings.wgsl.
const ROUND: u32 = 64;
const ACROSS: u32 = 6;
/// Over how many rows to either side `lay_on_the_land` evens out how far a part rises.
const EVEN: usize = 5;

/// Leave out the stone, and the rod that holds an aircraft up. Each of their triangles becomes a point, which draws nothing,
/// so every level keeps its place in the pack. In a finer copy both the stone that grows and the coarser one below it go.
pub fn without_stone(name: &str, pack: &mut Pack) {
    // Land works and wonders have parts that move, but neither a stone nor a skin.
    let Some(bend) = pack.bend.as_ref().filter(|_| name.starts_with("unit-")) else {
        return;
    };
    let levels: Vec<_> = (pack.models.values().flat_map(|m| &m.levels))
        .cloned()
        .collect();
    for level in levels {
        let own = level.corners.start as usize..level.corners.end as usize;
        let order = level.indices.start as usize..level.indices.end as usize;
        let (corners, holds) = (&pack.corners[own.clone()], &bend.holds[own]);
        // The full share may stand in any of the four places: the rods of two aircraft have it in the second.
        let held = |k: usize| {
            let h = &holds[k];
            (h.bones.iter().zip(h.shares)).any(|(&bone, share)| bone == 0 && share == 255)
        };
        let low = |k: usize| corners[k].position[2] < STONE + 0.03;
        let mut gone: Vec<bool> = (0..corners.len()).map(|k| held(k) && low(k)).collect();
        if flight::flies(name) {
            let places: Vec<Vec3> = corners.iter().map(|c| c.position.into()).collect();
            let parts = flight::parts(&places, &pack.indices[order.clone()]);
            let stand: BTreeSet<_> = (0..gone.len())
                .filter(|&k| held(k))
                .map(|k| parts[k])
                .collect();
            gone = parts.iter().map(|part| stand.contains(part)).collect();
        }
        for side in pack.indices[order].as_chunks_mut::<3>().0 {
            if side.iter().all(|&k| gone[usize::from(k)]) {
                *side = [side[0]; 3];
            }
        }
    }
}

/// Whoever falls was made to lie partly beside his stone, on the ground at its foot. The land is at the height of its top now, so in the
/// `fall` clips every part of him rises by as much of the stone's height as the share of it that lies outside the stone. A part rises
/// whole, so it keeps its thickness, and the shadow, which has the same poses, goes with it. What lies where the stone was stays.
pub fn lay_on_the_land(name: &str, pack: &mut Pack, clips: &BTreeMap<String, Clip>, radius: f32) {
    // An aircraft falls out of the air, and a boat sinks.
    let Some(bend) = pack.bend.as_mut().filter(|b| !b.holds.is_empty()) else {
        return;
    };
    if !name.starts_with("unit-")
        || name.strip_prefix("unit-").is_some_and(super::cast::boat)
        || flight::flies(name)
    {
        return;
    }
    // The corners of each part, from the finest copy: those that hang mostly on its bone.
    let bones = bend.bones as usize;
    let mut parts = vec![vec![]; bones];
    for level in pack.models.values().filter_map(|m| m.levels.first()) {
        for k in level.corners.start as usize..level.corners.end as usize {
            let (hold, at) = (&bend.holds[k], Vec3::from(pack.corners[k].position));
            let most = (0..4).max_by_key(|&i| hold.shares[i]).unwrap();
            let bone = usize::from(hold.bones[most]);
            if bone < bones && (bone > 0 || at.z > STONE + 0.03) {
                parts[bone].push(at);
            }
        }
    }
    let falls = clips.iter().filter(|(clip, _)| clip.starts_with("fall"));
    for (_, clip) in falls {
        let (first, count) = (usize::from(clip.first), usize::from(clip.count));
        if count < 2 {
            continue;
        }
        let place = |row: usize, bone: usize, at: Vec3| {
            let m = &bend.poses[((first + row) * bones + bone) * 12..][..12];
            let k = |r: usize| Vec3::new(m[r], m[r + 1], m[r + 2]).dot(at) + m[r + 3];
            Vec3::new(k(0), k(4), k(8))
        };
        // How far down to the old ground he comes at all: a tank stays at the height of its stone, and a howitzer as good as does.
        let mut low = STONE;
        for (bone, part) in parts.iter().enumerate() {
            for at in part.iter().map(|&at| place(count - 1, bone, at)) {
                if at.truncate().length() > radius {
                    low = low.min(at.z.max(0.));
                }
            }
        }
        if low > 0.9 * STONE {
            continue;
        }
        let rise: Vec<f32> = (0..count)
            .flat_map(|row| {
                // Nothing rises in the first rows, so that evened out the first of all is still the pose he stood in. A fall of so few rows
                // that they all count as the first is left as it is.
                let share = row.saturating_sub(EVEN) as f32 / (count - 1) as f32;
                let most = (STONE - low) * smooth(0., 0.4, share);
                let beside = |(bone, part): (usize, &Vec<Vec3>)| {
                    let out = |&at: &Vec3| {
                        let far = place(row, bone, at).truncate().length();
                        smooth(-1.5, 1., far - radius)
                    };
                    most * part.iter().map(out).sum::<f32>() / part.len().max(1) as f32
                };
                parts.iter().enumerate().map(beside).collect::<Vec<_>>()
            })
            .collect();
        for row in 0..count {
            for bone in 0..bones {
                // Evened out over the rows next to it, or he would hop as he comes past the edge.
                let near = (0..2 * EVEN + 1).map(|k| (row + k).saturating_sub(EVEN).min(count - 1));
                let up = near.map(|k| rise[k * bones + bone]).sum::<f32>() / (2 * EVEN + 1) as f32;
                bend.poses[((first + row) * bones + bone) * 12 + 11] += up;
            }
        }
    }
}

/// How much of its ring shows: all of it, less as its unit fades, and none once a lost unit lies on the ground.
pub fn shown(clip: Option<&str>, share: f32, fade: f32) -> f32 {
    let falls = if clip == Some("fall") {
        smooth(0.1, 0.8, share)
    } else {
        0.
    };
    (1. - fade) * (1. - falls)
}

/// The ring round one unit (or, when squads are enabled, a subtle outer squad ring or per-soldier ground contact AO disc).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Ring {
    pub at: [f32; 2],
    /// Positive = standard ring, `(-AO_OFFSET, 0)` = subtle translucent squad ring, `<= -AO_OFFSET` = per-soldier contact AO disc.
    pub radius: f32,
    /// It lies on the land, but nowhere lower than this: level with a unit that crosses a bridge.
    pub floor: f32,
    /// The owner's colour, then how much of it shows.
    pub color: [u8; 4],
}

pub struct Rings {
    groups: [BindGroupLayout; 3],
    pipe: Option<RenderPipeline>,
    pub list: Vec<Ring>,
    rows: gpu::Rows,
}

impl Rings {
    pub fn new(light: &BindGroupLayout, ground: &[BindGroupLayout; 2]) -> Self {
        Self {
            groups: [light.clone(), ground[0].clone(), ground[1].clone()],
            pipe: None,
            list: vec![],
            rows: Default::default(),
        }
    }

    fn build_pipe(d: &Device, groups: &[BindGroupLayout; 3]) -> RenderPipeline {
        let parts = [
            include_str!("light.wgsl"),
            include_str!("ground_shared.wgsl"),
            include_str!("rings.wgsl"),
        ];
        let module = gpu::module(d, "rings", &parts);
        let rows = VertexBufferLayout {
            array_stride: size_of::<Ring>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Unorm8x4],
        };
        let draw = Draw {
            module: &module,
            groups: &[&groups[0], &groups[1], &groups[2]],
            vertex: "ring",
            fragment: Some("ring_color"),
            buffers: &[rows],
            strip: false,
        };
        draw.pipeline(d, Into::Over)
    }

    pub fn send(&mut self, d: &Device, q: &Queue) {
        self.rows.set(d, q, &self.list);
        if !self.list.is_empty() && self.pipe.is_none() {
            self.pipe = Some(Self::build_pipe(d, &self.groups));
        }
    }

    /// Over the ground, whose bindings it shares, and behind whatever stands in front of it.
    pub fn draw(&self, pass: &mut RenderPass, ground: &[BindGroup; 2]) {
        let (Some(rows), Some(pipe)) = (self.rows.get(), self.pipe.as_ref()) else {
            return;
        };
        pass.set_pipeline(pipe);
        pass.set_bind_group(1, &ground[0], &[]);
        pass.set_bind_group(2, &ground[1], &[]);
        pass.set_vertex_buffer(0, rows.slice(..));
        pass.draw(0..6 * ROUND * ACROSS, 0..self.rows.count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::pack;

    /// Every unit pack: the stone goes from each level and all of the figure stays, with its feet at the stone's height.
    #[test]
    fn the_stone_goes_and_the_figure_stays() {
        let packs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop");
        let names = std::fs::read_dir(packs).unwrap();
        let names = names.map(|f| f.unwrap().file_name().into_string().unwrap());
        let mut seen = 0;
        for name in names.filter(|n| n.starts_with("unit-")) {
            let mut pack = Pack::read(&pack::files(&name)).unwrap();
            // A finer copy leaves its stone to the lighter one's list.
            let finer = super::super::close_units::light(&name).is_some();
            if !finer {
                let high = pack.manifest["base"]["high"].as_f64().unwrap() as f32;
                assert!((high - STONE).abs() < 1e-4, "{name}: {high}");
            }
            let before = pack.indices.clone();
            without_stone(&name, &mut pack);
            for level in pack.models.values().flat_map(|m| &m.levels) {
                let own = level.indices.start as usize..level.indices.end as usize;
                let sides = before[own.clone()].as_chunks::<3>().0;
                let now = pack.indices[own].as_chunks::<3>().0;
                let gone = sides.iter().zip(now).filter(|(a, b)| a != b).count();
                // The stone is 528 triangles, and 264 or 132 in the lighter levels. A rod adds some.
                // A finer copy has that of the coarser one it grows out of too.
                let most = if finer { 1600 } else { 800 };
                assert!((132..most).contains(&gone), "{name}: {gone}");
                // And it stands as high when it starts to grow as when it is done.
                let own = level.corners.start as usize..level.corners.end as usize;
                let starts = pack.from.get(own.clone()).unwrap_or_default();
                let left = || now.iter().filter(|s| s[0] != s[1]).flatten();
                let lowest = |corners: &[pack::Corner]| {
                    let high = |&k: &u16| corners.get(usize::from(k)).map(|c| c.position[2]);
                    left().filter_map(high).fold(f32::MAX, f32::min)
                };
                let low = lowest(&pack.corners[own]).min(lowest(starts));
                // An aircraft hangs well over its stone, and its rod is gone.
                let least = if flight::flies(&name) {
                    15.
                } else {
                    STONE - 0.35
                };
                assert!(low > least, "{name}: something is left at {low}");
            }
            seen += 1;
        }
        assert!(seen > 40);
    }

    /// Every unit that falls: what lies beside the stone comes up onto the land, during the fall as at its end, and nothing else moves.
    #[test]
    fn the_fallen_lie_on_the_land() {
        let packs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop");
        let names = std::fs::read_dir(packs).unwrap();
        let names = names.map(|f| f.unwrap().file_name().into_string().unwrap());
        let (mut seen, mut wrong) = (0, vec![]);
        for name in names.filter(|n| n.starts_with("unit-")) {
            let mut pack = Pack::named(&name, &pack::files(&name)).unwrap();
            // The finer copy shares the poses laid on the land for its ordinary unit.
            if pack.grows_from.is_some() {
                assert!(pack.manifest.get("clips").is_none());
                assert!(pack.bend.as_ref().unwrap().poses.is_empty());
                continue;
            }
            let clips: BTreeMap<String, Clip> =
                serde_json::from_value(pack.manifest["clips"].clone()).unwrap();
            let radius = pack.manifest["base"]["radius"].as_f64().unwrap() as f32;
            let before = pack.bend.as_ref().unwrap().poses.clone();
            lay_on_the_land(&name, &mut pack, &clips, radius);
            let bend = pack.bend.as_ref().unwrap();
            let bones = bend.bones as usize;
            let level = &pack.models.values().next().unwrap().levels[0];
            let own = level.corners.start as usize..level.corners.end as usize;
            // Where a corner is in a row, or nothing for the stone and for what a wheel or a track carries.
            let place = |poses: &[f32], row: usize, k: usize| {
                let (hold, at) = (&bend.holds[k], Vec3::from(pack.corners[k].position));
                let mut to = Vec3::ZERO;
                for (&bone, &share) in hold.bones.iter().zip(&hold.shares).filter(|h| *h.1 > 0) {
                    let bone = usize::from(bone);
                    if bone >= bones || (bone == 0 && share == 255 && at.z < STONE + 0.03) {
                        return None;
                    }
                    let m = &poses[(row * bones + bone) * 12..][..12];
                    let k = |r: usize| Vec3::new(m[r], m[r + 1], m[r + 2]).dot(at) + m[r + 3];
                    to += Vec3::new(k(0), k(4), k(8)) * f32::from(share) / 255.;
                }
                Some(to)
            };
            let mut moved = vec![false; before.len() / (bones * 12)];
            for (clip, span) in clips.iter().filter(|c| c.0.starts_with("fall")) {
                let rows = usize::from(span.first)..usize::from(span.first + span.count);
                moved[rows.clone()].fill(true);
                // The share of him that is under the land as he lies, and how deep beside the stone.
                let lies = |poses: &[f32]| {
                    let (mut under, mut all, mut deep) = (0, 0, f32::MIN);
                    for k in own.clone() {
                        let row = rows.end - 1;
                        let (Some(was), Some(at)) = (place(&before, row, k), place(poses, row, k))
                        else {
                            continue;
                        };
                        all += 1;
                        under += usize::from(at.z < STONE - 0.05);
                        if was.truncate().length() > radius + 1. {
                            deep = deep.max(STONE - at.z);
                        }
                    }
                    (100. * under as f32 / all as f32, deep)
                };
                let (was, now) = (lies(&before), lies(&bend.poses));
                let up = |row: usize, bone: usize| {
                    let k = (row * bones + bone) * 12 + 11;
                    bend.poses[k] - before[k]
                };
                // A fall starts from the very pose that stood there, or he would jump as he is struck.
                if (0..bones).any(|bone| up(rows.start, bone) != 0.) {
                    wrong.push(format!("{name} {clip}: its first row"));
                }
                let (mut hop, mut most) = (0f32, 0f32);
                for row in rows.clone() {
                    for bone in 0..bones {
                        most = most.max(up(row, bone));
                        assert!(up(row, bone) >= 0., "{name} {clip}");
                        if row + 1 < rows.end {
                            hop = hop.max((up(row + 1, bone) - up(row, bone)).abs());
                        }
                    }
                }
                eprintln!(
                    "{name} {clip}: {:.1}% under the land, now {:.1}%; beside the stone {:.2} deep, now {:.2}; up {most:.2}, {hop:.2} in a row",
                    was.0, now.0, was.1, now.1
                );
                if name
                    .strip_prefix("unit-")
                    .is_some_and(crate::board::cast::boat)
                    || flight::flies(&name)
                {
                    assert_eq!(most, 0., "{name}");
                    seen += 1;
                    continue;
                }
                // A few were made to dip under the old ground too, by about as much as they still do. A part that
                // lies half over the edge comes up half the way.
                let deep = now.1 > (was.1 - STONE).max(0.) + STONE / 2.;
                let hangs = was.1 > 0.1 && now.1 < -0.1;
                if now.0 > 8. || deep || hangs || most > STONE + 0.01 || hop > 0.3 {
                    wrong.push(format!("{name} {clip}"));
                }
                seen += 1;
            }
            // Nothing else moves, and no part turns or slides.
            for (k, (a, b)) in before.iter().zip(&bend.poses).enumerate() {
                assert!(
                    a == b || (k % 12 == 11 && moved[k / (bones * 12)]),
                    "{name}"
                );
            }
        }
        assert!(seen > 45);
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn a_ring_goes_with_its_unit() {
        assert_eq!(shown(None, 0., 0.), 1.);
        assert_eq!(shown(Some("march"), 0.9, 0.), 1.);
        assert_eq!(shown(Some("fall"), 0., 0.), 1.);
        assert_eq!(shown(Some("fall"), 1., 0.), 0.);
        assert_eq!(shown(None, 0., 1.), 0.);
    }

    #[test]
    fn the_shader_has_the_same_numbers() {
        let code = include_str!("rings.wgsl");
        assert!(code.contains(&format!("const ROUND = {ROUND}u;")));
        assert!(code.contains(&format!("const ACROSS_IT = {ACROSS}u;")));
        assert!(code.contains(&format!("const AO_OFFSET = {AO_OFFSET}.;")));
        assert!(code.contains(&format!("const MARGIN = {}.;", super::super::land::MARGIN)));
    }
}
