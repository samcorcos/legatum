//! A town seen from close by. Its houses are drawn from a second, much finer pack, each as one of many standing in its place,
//! and small things grow into view round them: yards, awnings, stalls and planting (`plan/fill.rs`). Away from there the
//! town is the one mesh that `Models::build` makes, and the finer pack is not even fetched.
//!
//! The finer pack has a model of the same name and outline for each lot, one or more dressings for it (`name+a`, `name+b`) and
//! the pieces of its Walls. A lot that a town repeats has other shapes too (`name~b`), and its list `fill` has what stands in the
//! gaps.
use super::models::Models;
use super::pack::Model;
use super::plan::{self, fill};
use super::relief::smooth;
use super::windows;
use super::{Board, Stand, View, built_town, geom, reach, scale, town, towns};
use crate::noise::rnd;
use wgpu::Device;

/// Page pixels to a map unit from which a town shows its finer models, and at which all of its small things have grown up.
const FROM: f32 = 1.7;
const GROWN: f32 = 2.3;
/// Device pixels to a map unit below which nobody could tell. A picture drawn at a lower density stays with the lighter models.
const SHARP: f32 = 2.2;
/// Seconds the small things of a town take to come up if the view is near before their pack is here.
const RISE: f32 = 0.6;

/// The finer pack of a look, if it has one.
pub fn pack(town: &str) -> Option<&'static str> {
    (town == "town-ancient").then_some("town-ancient-close")
}

/// Whether a pack is one of those.
pub fn is(name: &str) -> bool {
    name.ends_with("-close")
}

/// How much of its small things a town shows, or none if it is too far off for its finer models.
pub fn shown(page: f32, device: f32) -> Option<f32> {
    (page > FROM && device > SHARP).then(|| smooth(FROM, GROWN, page))
}

/// One model as it stands in a town, counted from its middle.
struct Piece {
    model: String,
    at: [f32; 3],
    turn: f32,
    tint: [u8; 3],
    /// Whether it comes up out of the ground as the view nears, and whether it makes way for whoever stands there.
    grows: bool,
    yields: bool,
}

/// A town laid out for a near view.
pub struct Closeup {
    pack: &'static str,
    scale: f32,
    pieces: Vec<Piece>,
    /// How far its small things have come up since their pack came, from 0 to 1, and the board's clock then.
    pub up: f32,
    clock: f32,
    /// Whether the town has changed since it was laid out.
    pub stale: bool,
}

/// The pack that holds the finer Walls of a town.
pub fn built_ring(tile: u32) -> String {
    format!("close {tile}")
}

impl Board {
    /// The finer packs that the view asks for now. They come after everything a first picture needs.
    pub fn packs_close(&self) -> Vec<String> {
        let mut names: Vec<_> = (self.near_towns())
            .filter_map(|(_, look)| pack(&look))
            .filter(|name| self.models.find(name).is_none())
            .map(String::from)
            .chain(self.close_units.wanted().iter().cloned())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// The towns near enough to show more, by tile, and the look of each.
    fn near_towns(&self) -> impl Iterator<Item = (u32, String)> + '_ {
        let view = self.view.as_ref().filter(|_| self.close_ups);
        view.into_iter().flat_map(move |view: &View| {
            let (near, sees, w) = (scale(view, 1.), view.sees(), self.size()[0]);
            self.cities.iter().filter_map(move |c| {
                let [x, y] = geom::center(c.tile as i32 % w, c.tile as i32 / w);
                let at = [x, y, self.land.at(x, y)];
                (near(at) > FROM && sees(at, towns::MOST)).then(|| (c.tile, town(c)))
            })
        })
    }

    /// Lay out the towns that have come near.
    pub(super) fn close_up(&mut self, d: &Device) {
        let near: Vec<_> = self.near_towns().collect();
        for (tile, _) in &near {
            if let Some(own) = self.closeups.get_mut(tile) {
                own.rise(self.drawn);
            }
        }
        let new: Vec<_> = (near.into_iter())
            .filter(|(tile, _)| self.closeups.get(tile).is_none_or(|own| own.stale))
            .filter_map(|(tile, look)| Some((tile, look.clone(), pack(&look)?)))
            .collect();
        for (tile, look, fine) in new {
            let made = self.set_out(tile, &look, fine);
            let Some(mut made) = made else { continue };
            if self.drawn <= 0. {
                made.up = 1.;
            }
            self.closeups.insert(tile, made);
            // The Walls bend to the town, so they are put together for it.
            let w = self.size()[0];
            let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
            let middle = self.land.at(x, y);
            let ground = |[a, b]: [f32; 2]| self.land.at(x + a, y + b) - middle;
            let city = self.cities.iter().find(|c| c.tile == tile);
            let ring = city.zip(self.towns[&tile].plan.walls.as_ref());
            let ring = ring.map(|(city, walls)| {
                let roads = self.roads[tile as usize];
                (walls, towns::ring(city.walls, roads).collect::<Vec<_>>())
            });
            match ring.filter(|(_, pieces)| !pieces.is_empty()) {
                Some(ring) => {
                    let name = built_ring(tile);
                    (self.models).build(d, &name, fine, &[], Some(ring), 1., &ground, None);
                }
                None => self.models.raze(d, &built_ring(tile)),
            }
        }
    }

    fn set_out(&self, tile: u32, look: &str, fine: &'static str) -> Option<Closeup> {
        let own = &self.models.find(fine)?.1.pack;
        self.models.find(&built_town(tile))?;
        let (town, lots) = (self.towns.get(&tile)?, self.lots.get(look)?);
        let city = self.cities.iter().find(|c| c.tile == tile)?;
        let small = fill::small(own)?;
        let w = self.size()[0];
        let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
        let middle = self.land.at(x, y);
        let ground = |[a, b]: [f32; 2]| self.land.at(x + a, y + b) - middle;
        let site = plan::Site {
            tile: tile as usize,
            scale: plan::scale(lots),
            roads: self.roads[tile as usize],
            walled: city.walls > 0,
            room: plan::Room {
                reach: reach(city),
                shut: self.shut(city),
                dry: &|[a, b]| self.land.dry(x + a, y + b),
            },
        };
        let dice = |k: usize, salt: i64| rnd(tile as i64, k as i64, 1300 + salt) as f32;
        // No two walls were plastered from one pit.
        let tint = |k: usize| {
            let pale = 128. + 26. * (dice(k, 0) - 0.5);
            let warm = 9. * (dice(k, 1) - 0.5);
            [pale + warm, pale, pale - warm].map(|v| v as u8)
        };
        let stand = |k: usize, model: String, p: &plan::Place, grows, yields| Piece {
            model,
            at: [p.at[0], p.at[1], p.foot(&ground)],
            turn: p.turn,
            tint: tint(k),
            grows,
            yields,
        };
        let cleared = self.cleared.get(&tile).map_or(&[][..], |c| c);
        let mut pieces = vec![];
        for (k, p) in town.plan.places.iter().enumerate() {
            if cleared.contains(&k) {
                continue;
            }
            let lot = &lots[p.lot].model;
            let named = |of: &str| -> Vec<String> {
                let names = ('a'..='f').map(|c| format!("{of}{c}"));
                names.filter(|m| own.models.contains_key(m)).collect()
            };
            let pick = |mut from: Vec<String>, salt| {
                let n = (dice(k, salt) * from.len() as f32) as usize;
                (n < from.len()).then(|| from.swap_remove(n))
            };
            // The first of its kind is the thing itself: one shrine, and then the large houses of its outline.
            let again = town.plan.places[..k].iter().any(|o| o.lot == p.lot);
            let model = (again.then(|| pick(named(&format!("{lot}~")), 3)).flatten())
                .unwrap_or(lot.clone());
            let more = named(&format!("{model}+"));
            pieces.push(stand(k, model, p, false, false));
            if let Some(own) = pick(more, 2) {
                pieces.push(stand(k, own, p, true, false));
            }
        }
        for (k, p) in fill::fill(&town.plan, &small, &site).iter().enumerate() {
            let model = small[p.lot].model.clone();
            pieces.push(stand(k + 1000, model, p, true, true));
        }
        let scale = site.scale;
        let old = self.closeups.get(&tile);
        Some(Closeup {
            pack: fine,
            scale,
            pieces,
            up: old.map_or(0., |old| old.up),
            clock: old.map_or(self.drawn, |old| old.clock),
            stale: false,
        })
    }
}

/// The town that stands somewhere, and what the crowd of a frame knows of it.
pub struct Here<'a> {
    pub at: [f32; 3],
    /// Whether it is in sight now, or only remembered.
    pub live: bool,
    /// How much of its small things shows ([`shown`]).
    pub grown: f32,
    /// Its burning roofs and how far the fire has gone (`towns::fires`).
    pub roofs: &'a [[f32; 3]],
    pub burnt: u8,
    /// Whoever stands on the board.
    pub others: &'a [windows::Piece],
}

impl Closeup {
    /// Go on coming up. Without a clock they stand there at once, and on one that stands still each frame is a small step.
    fn rise(&mut self, now: f32) {
        let step = ((now - self.clock) / RISE).max(1. / 40.);
        self.up = if now <= 0. {
            1.
        } else {
            (self.up + step).min(1.)
        };
        self.clock = now;
    }

    /// Hand every piece to `stand`, with its model.
    pub fn each(&self, models: &Models, here: &Here, mut stand: impl FnMut(usize, &Model, Stand)) {
        let Some((pack, own)) = models.find(self.pack) else {
            return;
        };
        let [x, y, z] = here.at;
        let beside: Vec<_> = (here.others.iter())
            .filter(|o| (o.at[0] - x).hypot(o.at[1] - y) < towns::MOST + o.base)
            .collect();
        for p in &self.pieces {
            let share = if p.grows { here.grown } else { 1. };
            let Some(model) = own.pack.models.get(&p.model).filter(|_| share > 0.02) else {
                continue;
            };
            let at = [x + p.at[0], y + p.at[1], z + p.at[2]];
            let under = |o: &&&windows::Piece| {
                (o.at[0] - at[0]).hypot(o.at[1] - at[1]) < o.base + model.radius * self.scale
            };
            if p.yields && beside.iter().any(|o| under(&o)) {
                continue;
            }
            // The shader counts fires from the foot of what burns.
            let roofs: Vec<_> = (here.roofs.iter())
                .map(|&[a, b, c]| [a - p.at[0], b - p.at[1], c])
                .collect();
            // Every wall has its own shade of plaster. It comes with the small things, so that nothing changes at once.
            let tint = p
                .tint
                .map(|v| (128. + here.grown * (f32::from(v) - 128.)) as u8);
            let mut body = Stand::new(at, p.turn, here.live);
            body.scale = self.scale * share;
            body.rows = towns::fires(&roofs, here.burnt);
            body.tint[..3].copy_from_slice(&tint);
            stand(pack, model, body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::pack::{self, Pack};

    const LOOKS: [&str; 1] = ["town-ancient"];

    #[test]
    fn a_finer_pack_has_every_house_of_its_town() {
        for look in LOOKS {
            let name = super::pack(look).unwrap();
            assert!(is(name) && !is(look));
            let [light, fine] = [look, name].map(|name| Pack::read(&pack::files(name)).unwrap());
            let lots = plan::lots(&light).unwrap();
            for lot in &lots {
                let [a, b] = [&light, &fine].map(|p| &p.models[&lot.model]);
                assert!((a.high - b.high).abs() < 0.35, "{}", lot.model);
            }
            for name in fine.models.keys() {
                let [own, letter] = [
                    name.split(['+', '~']).next(),
                    name.split(['+', '~']).next_back(),
                ];
                if name.contains(['+', '~']) {
                    assert!(lots.iter().any(|l| Some(&*l.model) == own), "{name}");
                    assert!(letter.is_some_and(|l| "abcdef".contains(l)), "{name}");
                }
            }
            for piece in fill::small(&fine).unwrap() {
                assert!(fine.models.contains_key(&piece.model), "{}", piece.model);
            }
            // The six sides are one mesh, whose indices are 16 bits wide.
            let side = |name: &str| fine.models[name].levels[0].corners.len();
            assert!(6 * side("wall").max(side("gate")) < 1 << 16);
        }
    }

    #[test]
    fn small_things_grow_up_as_the_view_nears_and_never_show_at_play_zoom() {
        assert_eq!(shown(1.25, 2.5), None);
        assert_eq!(shown(1.6, 3.2), None);
        // A picture too coarse to show them.
        assert_eq!(shown(2., 2.), None);
        let [near, nearer] = [1.75, 2.].map(|z| shown(z, 2. * z).unwrap());
        assert!(near < 0.1 && near < nearer && nearer < 1.);
        assert_eq!(shown(2.4, 4.8), Some(1.));
    }
}
