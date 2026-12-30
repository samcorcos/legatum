//! Camp hearths and damaged roofs share a depth-tested pass. Only damaged roofs give off smoke.
//!
//! How it burns follows from the clock alone, so on a stopped clock it stands still. A remembered camp has a cold hearth.
use super::gpu;
use super::relief::smooth;
use std::f32::consts::FRAC_PI_3;
use wgpu::{
    BindGroupLayout, BlendState, Device, Queue, RenderPass, RenderPipeline, VertexBufferLayout,
    VertexStepMode, vertex_attr_array,
};

/// Stands where a town has its fires (`towns::fires`), for the shader to light a camp from its hearth.
pub const CAMP: u16 = 24;
/// Frames a second it asks of the page's slow clock: the water's own.
pub const RATE: u8 = 8;
/// From nothing to all of it between these of the page's pixels to a map unit. Farther off no one could see it burn, and it asks
/// for no frames either.
const NEAR: [f32; 2] = [0.4, 0.7];

/// A camp's middle and turn, or a roof on the board. Kind 0 is a camp, 1 smoke and 2 a burning roof.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Fire {
    middle: [f32; 3],
    turn: f32,
    shown: f32,
    kind: f32,
}

impl Fire {
    /// The fire of a camp in sight where a map unit is so many of the page's pixels. None where it is too small to see.
    pub fn new(middle: [f32; 3], turn: f32, pixels: f32) -> Option<Self> {
        let shown = smooth(NEAR[0], NEAR[1], pixels);
        (shown > 0.).then_some(Self {
            middle,
            turn,
            shown,
            kind: 0.,
        })
    }

    pub fn roof(middle: [f32; 3], burning: bool) -> Self {
        Self {
            middle,
            turn: 0.,
            shown: 1.,
            kind: if burning { 2. } else { 1. },
        }
    }

    /// `Stand::rows` of its camp: the mark, then the side it is turned to and how much of the fire shows.
    pub fn rows(&self) -> [u16; 2] {
        let side = (self.turn / FRAC_PI_3).round() as u16 % 6;
        [CAMP, side | ((self.shown * 255.) as u16) << 3]
    }
}

pub struct Campfires {
    layout: wgpu::PipelineLayout,
    pipe: Option<RenderPipeline>,
    rows: gpu::Rows,
}

impl Campfires {
    pub fn new(d: &Device, light: &BindGroupLayout) -> Self {
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("campfire"),
            bind_group_layouts: &[Some(light)],
            immediate_size: 0,
        });
        Self {
            layout,
            pipe: None,
            rows: Default::default(),
        }
    }

    fn build_pipe(d: &Device, layout: &wgpu::PipelineLayout) -> RenderPipeline {
        let parts = [include_str!("light.wgsl"), include_str!("campfire.wgsl")];
        let module = gpu::module(d, "campfire", &parts);
        let rows = VertexBufferLayout {
            array_stride: size_of::<Fire>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x2],
        };
        let color = wgpu::ColorTargetState {
            format: gpu::PICTURE,
            blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        };
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("campfire"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("campfire"),
                compilation_options: Default::default(),
                buffers: &[Some(rows)],
            },
            primitive: Default::default(),
            // Everything solid is already there and hides it, and it hides nothing itself.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: gpu::DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: super::stir::stencil(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: crate::gpu::SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("campfire_color"),
                compilation_options: Default::default(),
                targets: &[Some(color)],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    pub fn light(&mut self, d: &Device, q: &Queue, fires: &mut [Fire], view: &crate::view::View) {
        // The plumes blend without writing depth. Draw the more distant ones first, also on a turned board.
        if fires.len() > 1 {
            let ahead = view.matrix().row(3).truncate();
            let depth = |fire: &Fire| ahead.dot(fire.middle.into());
            fires.sort_unstable_by(|a, b| depth(b).total_cmp(&depth(a)));
        }
        self.rows.set(d, q, fires);
        if !fires.is_empty() && self.pipe.is_none() {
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
        pass.draw(0..12, 0..self.rows.count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_off_there_is_no_fire() {
        let shown = |pixels| Fire::new([0.; 3], 0., pixels).map(|f| f.shown);
        assert_eq!(shown(NEAR[0]), None);
        assert!(shown(0.5).unwrap() < 0.5);
        assert_eq!(shown(1.25), Some(1.));
    }

    #[test]
    fn a_camp_tells_the_shader_how_it_is_turned() {
        for side in 0..6 {
            let fire = Fire::new([0.; 3], f32::from(side) * FRAC_PI_3, 2.).unwrap();
            assert_eq!(fire.rows(), [CAMP, side | 255 << 3]);
        }
    }

    /// The light on the ground may not fall on the next hex, which the seat may not see.
    #[test]
    fn the_light_on_the_ground_keeps_to_the_camps_own_hex() {
        let shader = include_str!("campfire.wgsl");
        let number = |name: &str| -> f32 {
            let rest = shader.split_once(&format!("const {name} = ")).unwrap().1;
            rest.split_once(';').unwrap().0.parse().unwrap()
        };
        // The hearth lies toward a corner, between two sides.
        let to_side = crate::geom::HEX_W / 2. - number("HEARTH") * FRAC_PI_3.sin();
        assert!(number("GLOW") < to_side, "{to_side}");
    }
}
