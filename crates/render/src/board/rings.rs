//! The ring of light on the ground round each unit, in its owner's colour (rings.wgsl), and taking the display stone out
//! of the packs that carry one.
//!
//! A pack still holds the round stone its figure was made on. A unit stands on the land itself, so nothing draws the stone,
//! and the figure comes down by the stone's height ([`STONE`]).
use super::flight;
use super::gpu::{self, Draw, Into};
use super::pack::Pack;
use super::relief::smooth;
use glam::Vec3;
use std::collections::BTreeSet;
use wgpu::{
    BindGroup, BindGroupLayout, Device, Queue, RenderPass, RenderPipeline, VertexBufferLayout,
    VertexStepMode, vertex_attr_array,
};

/// How thick the stone in every unit pack is, in map units: the height of the soles of the figure on it.
pub const STONE: f32 = 2.772;
/// How far out a unit looks for the highest ground to stand on, as a share of its ring: about where its feet, hooves or
/// wheels are.
pub const FEET: f32 = 0.45;
/// Steps round the ring and across it, as in rings.wgsl.
const ROUND: u32 = 64;
const ACROSS: u32 = 6;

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

/// How much of its ring shows: all of it, less as its unit fades, and none once a lost unit lies on the ground.
pub fn shown(clip: Option<&str>, share: f32, fade: f32) -> f32 {
    let falls = if clip == Some("fall") {
        smooth(0.1, 0.8, share)
    } else {
        0.
    };
    (1. - fade) * (1. - falls)
}

/// The ring round one unit.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Ring {
    pub at: [f32; 2],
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
        assert!(code.contains(&format!("const MARGIN = {}.;", super::super::land::MARGIN)));
    }
}
