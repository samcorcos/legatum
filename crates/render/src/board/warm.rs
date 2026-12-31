//! Using a frame's shaders before the first frame. A graphics chip may finish a shader only when it is first drawn with, and on
//! GitHub's Macs that held the first frame up for seconds (#4487). There is no list of shaders here: what runs is a frame's own passes
//! ([`Board::run_passes`]) into a tiny picture nobody sees, so a pass added there is covered. Each kind of model is used once as the
//! first pack that has it arrives, if that is before the first frame, and never in a game without one. The small things that only some
//! views show, such as fish, are left out. What a town shows only from close by is used once its pack is here ([`Board::warm_growth`]).
use super::gpu::Picture;
use super::ground::Shown;
use super::models::{Crowd, Stand};
use super::pack::Level;
use super::{Board, light};
use crate::view::View;
use wgpu::{Device, Queue, TextureUsages};

/// The picture's side, in pixels.
const SIDE: u32 = 16;

impl Board {
    /// Use the shaders that every frame draws with. For a board that holds no land yet.
    pub fn warm(&mut self, d: &Device, q: &Queue) {
        let mut encoder = d.create_command_encoder(&Default::default());
        self.ground.warm(d, q, &mut encoder, &self.light.blind);
        q.submit([encoder.finish()]);
        if let Some(view) = View::new([0.; 2], 1., 50., 0., [SIDE as f32; 2]) {
            let sun = light::Sun::over(&view, [-40., -40., 40., 40.]);
            let uniform = self.view_uniform(&view, &sun, 1., 0.);
            q.write_buffer(&self.light.uniform, 0, bytemuck::bytes_of(&uniform));
        }
        let mut shown: [Shown; 2] = Default::default();
        for shown in &mut shown {
            shown.hexes[0].set(d, q, &[[0f32; 2]]);
            shown.open.set(d, q, &[[0f32; 3]]);
        }
        self.run_unseen(d, q, Default::default(), shown);
        // The map's own textures are still to come.
        self.ground.groups = None;
    }

    /// Use the shaders of a pack that has just come, if it is the first to need them and no frame has been drawn yet.
    pub(super) fn warm_pack(&mut self, d: &Device, q: &Queue, name: &str) {
        // The first frame leaves its pictures here.
        if self.finish.targets.is_some() {
            return;
        }
        let Some((pack, own)) = self.models.find(name) else {
            return;
        };
        let mut levels = own.pack.models.values().flat_map(|m| &m.levels);
        let Some(level) = levels.find(|l| !l.indices.is_empty()).cloned() else {
            return;
        };
        if !self.models.first_of_its_way(pack) {
            return;
        }
        self.warm_piece(d, q, pack, &level, Stand::new([0.; 3], 0., true));
    }

    /// Use the shaders of what grows out of a town from close by (`close.rs`), and say whether they were not used before. Its pack
    /// only comes after the first frame, and this in a frame that does nothing else for a town.
    pub(super) fn warm_growth(&mut self, d: &Device, q: &Queue, name: &str) -> bool {
        if self.models.has_grown() {
            return false;
        }
        let Some((pack, own)) = self.models.find(name) else {
            return false;
        };
        let Some(level) = own.pack.models.get("wall").map(|m| m.levels[0].clone()) else {
            return false;
        };
        let mut stand = Stand::new([0.; 3], 0., true);
        stand.grow = [0; 2];
        self.warm_piece(d, q, pack, &level, stand);
        true
    }

    fn warm_piece(&mut self, d: &Device, q: &Queue, pack: usize, level: &Level, stand: Stand) {
        let mut crowds: [Crowd; 2] = Default::default();
        for crowd in &mut crowds {
            crowd.add(pack, level, stand);
            crowd.send(d, q);
        }
        self.run_unseen(d, q, crowds, Default::default());
    }

    /// Run a frame's passes over these rows alone, into a picture of their own. The board's rows and pictures come back after.
    fn run_unseen(&mut self, d: &Device, q: &Queue, crowds: [Crowd; 2], shown: [Shown; 2]) {
        self.ground.bind(d);
        let held = (
            std::mem::replace(&mut self.crowds, crowds),
            std::mem::replace(&mut self.shown, shown),
            self.finish.targets.take(),
        );
        let unseen = Picture {
            label: "unseen",
            size: [SIDE, SIDE, 1],
            mips: 1,
            samples: 1,
            format: self.finish.format,
            usage: TextureUsages::RENDER_ATTACHMENT,
        };
        let unseen = unseen.make(d).create_view(&Default::default());
        let mut encoder = d.create_command_encoder(&Default::default());
        self.run_passes(d, &mut encoder, &unseen, [SIDE; 2]);
        q.submit([encoder.finish()]);
        (self.crowds, self.shown, self.finish.targets) = held;
    }
}
