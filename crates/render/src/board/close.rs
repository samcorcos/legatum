//! A town seen from close by. From a second, much finer pack each house takes on its beams, tiles and doors, and small things come
//! up round it: yards, awnings, stalls and planting (`plan/fill.rs`). Away from there the town is the one mesh that
//! `Models::build` makes, and the finer pack is not even fetched.
//!
//! There is no moment at which one changes for the other. The lighter town stays, and everything finer starts out hidden just under
//! its surface (`out_of_light.py`). From there it grows with the zoom, one thing after another, each over a range of its own.
//! The lighter town sinks into the finer one, and is left out once nothing of it shows.
//!
//! The finer pack has a model of the same name and outline for each lot, one or more dressings for it (`name+a`, `name+b`) and
//! the pieces of its Walls. A lot that a town repeats has other shapes too (`name~b`), and its list `fill` has what stands in the
//! gaps.
use super::models::{GROWN, Joined, Models};
use super::pack::Model;
use super::pack::Pack;
use super::plan::{self, fill};
use super::relief::smooth;
use super::scatter::from_road;
use super::settling::Kind;
use super::windows;
use super::{Board, Stand, View, built_town, geom, reach, scale, town, towns};
use crate::noise::rnd;
use std::collections::BTreeMap;
use wgpu::Device;

/// Page pixels to a map unit from which a town grows finer, and device pixels below which nobody could tell: on a screen with
/// fewer to a page pixel it all comes later.
const FROM: f32 = 1.6;
const SHARP: f32 = 1.8;
/// From where the finer pack is fetched, so that it is there before anything grows. Play zoom is 1.25.
const ASK: f32 = 1.35;
/// Where the houses and Walls have their whole shape, so that the lighter town need not be drawn from there on.
const HOUSES: f32 = 2.2;
/// What stands on and beside the houses: the first of it starts to come up here, the last there, and each takes so long.
const DRESSING: [f32; 3] = [1.7, 2.3, 0.9];
/// What stands in the gaps between them.
const GAPS: [f32; 3] = [1.8, 2.8, 0.9];
/// Seconds that something takes to catch up if the view is near before it is there.
const RISE: f32 = 0.6;
/// How far growth has come when the lighter town starts to go down into the ground. An awning may stand where the lighter house is
/// solid, so it goes down slowly at first, or all of them would come into sight at once.
const DOWN: f32 = 0.4;
/// Over so many map units a small thing makes way for whoever comes to stand there.
const YIELD: f32 = 3.;

/// The looks that have a finer pack, and that pack.
pub const TOWNS: [(&str, &str); 1] = [("town-ancient", "town-ancient-close")];

/// The finer pack of a look, if it has one.
pub fn pack(town: &str) -> Option<&'static str> {
    TOWNS.iter().find(|own| own.0 == town).map(|own| own.1)
}

/// Whether a pack is one of those.
pub fn is(name: &str) -> bool {
    name.starts_with("town-") && name.ends_with("-close")
}

/// Whether a finer pack has all that a town needs of it. Else it is no pack, and the town stays as it is.
pub fn check(pack: &Pack, lots: Option<&Vec<plan::Lot>>) -> Result<(), String> {
    let lots = lots.ok_or("its town is not here")?;
    pack.grows_from.as_ref().ok_or("it grows out of nothing")?;
    let small = fill::small(pack).ok_or("no list of what stands in the gaps")?;
    // The six sides of the Walls are one mesh, whose indices are 16 bits wide.
    let side = |name| Some(pack.models.get(name)?.levels[0].corners.len());
    if side("wall").max(side("gate")) > Some((1 << 16) / 6) {
        return Err("its Walls have too many corners".into());
    }
    (lots.iter().map(|l| &*l.model))
        .chain(small.iter().map(|s| &*s.model))
        .chain(["wall", "gate"])
        .find(|&name| !pack.models.contains_key(name))
        .map_or(Ok(()), |name| Err(format!("no model {name}")))
}

/// How near a town is, in pixels to a map unit, or none if it is too far off to show more. `zoom` is that of the middle of the
/// view: what stands nearer in a view that leans shows no more for it, or play zoom would. `lived_in` in ground.wgsl goes by the
/// same.
pub fn nearness(page: f32, device: f32, zoom: f32) -> Option<f32> {
    let near = page.min(device * FROM / SHARP).min(zoom);
    (near > FROM).then_some(near)
}

/// How far the lighter town has sunk (`sunk` in models.wgsl) once the finer one has grown so far, or none if it is not needed.
fn sunk(grown: f32) -> Option<f32> {
    let down = ((grown - DOWN) / (1. - DOWN)).max(0.);
    (grown < 1.).then_some(0.5 * (smooth(0., DOWN, grown) + down * down))
}

/// One model as it stands in a town, counted from its middle.
struct Piece {
    model: String,
    /// How much larger it stands than the town's scale.
    large: f32,
    at: [f32; 3],
    turn: f32,
    tint: [u8; 3],
    /// Between which two of [`nearness`] it grows, and how far it has caught up with that since it came, from 0 to 1.
    over: [f32; 2],
    up: f32,
    /// Whether it is a house, and whether it makes way for whoever stands there.
    house: bool,
    yields: bool,
}

impl Piece {
    fn grown(&self, near: f32) -> f32 {
        let [from, to] = self.over;
        ((near - from) / (to - from)).clamp(0., 1.) * self.up
    }
}

/// A town laid out for a near view.
pub struct Closeup {
    pub pack: &'static str,
    scale: f32,
    pieces: Vec<Piece>,
    /// How far its Walls have caught up, and what they were made for: their level and the roads through them.
    ring: f32,
    walls: (u8, u8),
    /// The board's clock when it last grew.
    clock: f32,
    /// Whether the town has changed since it was laid out, and whether the last frame had it near.
    pub stale: bool,
    seen: bool,
}

/// This far inside its own hex a place asks no more for the roads of the next one.
const SHORT: f32 = 12.;
/// How many towns out of view stay laid out, for a player who looks back and forth. The Walls of each take up to 1.4 MB of graphics
/// memory, so all the towns that were ever near would add up to more than the pack.
const AWAY: usize = 8;
/// How many places a step tries for what fills a town's gaps. The largest town has thirty thousand.
const TRIES: usize = 2000;

/// A town on its way: its gaps filled, then all of it laid out, and so many sides of its Walls put together. It shows once it is
/// whole, and grows from then on.
pub struct Coming {
    pub tile: u32,
    look: String,
    pack: &'static str,
    filling: fill::Filling,
    filled: bool,
    made: Option<Closeup>,
    sides: usize,
    walls: Joined,
}

impl Coming {
    /// It grows from now on. Without a clock it is there at once.
    fn whole(self, now: f32) -> Option<(u32, Closeup)> {
        let mut made = self.made?;
        made.clock = now;
        if now <= 0. {
            made.finish();
        }
        Some((self.tile, made))
    }
}

/// What the last frame did for towns that came near: how many places it tried for what fills their gaps, how many towns it laid out,
/// and how many corners of their Walls it put together and sent to the graphics chip.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Work {
    pub tries: usize,
    pub towns: usize,
    pub corners: usize,
    pub sent: usize,
}

/// The pack that holds the finer Walls of a town.
pub fn built_ring(tile: u32) -> String {
    format!("close {tile}")
}

impl Board {
    /// The finer packs of the towns that the view comes near, and how large those show, in device pixels to a map unit.
    pub(super) fn towns_close(&self, density: f32) -> BTreeMap<String, f32> {
        let mut near = BTreeMap::new();
        for (_, look, page) in self.near_towns(ASK) {
            // It grows out of the lighter pack, which has to be here first.
            let fine = pack(&look).filter(|_| self.models.find(&look).is_some());
            if let Some(fine) = fine {
                let most = near.entry(fine.to_string()).or_insert(0f32);
                *most = most.max(page * density);
            }
        }
        near
    }

    /// Forget the towns that are laid out from a finer pack that goes.
    pub(super) fn leave_towns(&mut self, d: &Device, fine: &str) {
        self.coming.take_if(|own| own.pack == fine);
        let own = self.closeups.extract_if(.., |_, own| own.pack == fine);
        let gone: Vec<_> = own.map(|(tile, _)| tile).collect();
        for tile in gone {
            self.models.raze(d, &built_ring(tile));
        }
    }

    /// The towns nearer than so many page pixels to a unit, by tile, the look of each, and how many it shows.
    fn near_towns(&self, from: f32) -> impl Iterator<Item = (u32, String, f32)> + '_ {
        let view = self.view.as_ref().filter(|_| self.shows_close());
        view.into_iter().flat_map(move |view: &View| {
            let (near, sees, w) = (scale(view, 1.), view.sees(), self.size()[0]);
            self.cities.iter().filter_map(move |c| {
                let [x, y] = geom::center(c.tile as i32 % w, c.tile as i32 / w);
                let at = [x, y, self.land.at(x, y)];
                let near = near(at).min(view.zoom);
                (near > from && sees(at, towns::MOST)).then(|| (c.tile, town(c), near))
            })
        })
    }

    /// Lay out the towns that have come near. A town that changed in view keeps its old houses until the dust hides it, and is then
    /// laid out at once, or it would fall back to its lighter look. Where `spread` asks for it the new ones, and those that changed while
    /// they were away, come a step a frame, the nearest first, and none in a frame that took in a pack, nor before their shaders are ready.
    pub(super) fn close_up(&mut self, d: &Device) {
        let (settling, now) = (&self.settling, self.drawn);
        let changed = |tile: u32| !settling.hidden(Kind::Town, tile, now);
        let near: Vec<_> = self.near_towns(FROM).filter(|n| changed(n.0)).collect();
        let look = |tile: u32| self.cities.iter().find(|c| c.tile == tile).map(town);
        let mut back = vec![];
        for (&tile, own) in &mut self.closeups {
            if !changed(tile) {
                continue;
            }
            let seen = near.iter().any(|n| n.0 == tile);
            // Its new age may show no more from close by.
            let other = own.stale && look(tile).and_then(|look| pack(&look)) != Some(own.pack);
            if other || self.spread && own.stale && seen && !own.seen {
                back.push(tile);
            }
            own.seen = seen;
        }
        // One behind its dust waits for that. Of the others the longest away go first.
        let mut away: Vec<_> = (self.closeups.iter())
            .filter(|(tile, own)| changed(**tile) && !own.seen && !back.contains(tile))
            .map(|(&tile, own)| (own.clock, tile))
            .collect();
        away.sort_by(|a, b| b.0.total_cmp(&a.0));
        back.extend(away.iter().skip(AWAY).map(|own| own.1));
        for tile in back {
            self.closeups.remove(&tile);
            self.models.raze(d, &built_ring(tile));
        }
        for (tile, ..) in &near {
            if let Some(own) = self.closeups.get_mut(tile) {
                own.rise(self.drawn);
            }
        }
        self.close_work = Work::default();
        let took = std::mem::take(&mut self.took_in);
        let (mut new, mut stale) = (vec![], vec![]);
        for (tile, look, _) in near {
            let Some(fine) = pack(&look).filter(|fine| self.models.here(fine).is_some()) else {
                continue;
            };
            match self.closeups.get(&tile) {
                Some(own) if !own.stale => {}
                Some(_) => stale.push((tile, look, fine)),
                None => new.push((tile, look, fine)),
            }
        }
        for (tile, look, fine) in stale {
            if let Some(mut coming) = self.begin(tile, &look, fine) {
                while !self.go_on(d, &mut coming) {}
                self.closeups.extend(coming.whole(self.drawn));
            }
        }
        // One that is out of sight again waits for the next time.
        let still = |own: &Coming| new.iter().any(|(tile, ..)| *tile == own.tile);
        self.coming = self.coming.take().filter(still);
        let w = self.size()[0];
        let aim = self.view.as_ref().map_or([0.; 2], |v| v.aim);
        let far = |tile: u32| {
            let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
            (x - aim[0]).hypot(y - aim[1])
        };
        new.sort_by(|a, b| far(a.0).total_cmp(&far(b.0)));
        let mut steps = match (self.spread, took) {
            (false, _) => usize::MAX,
            (true, false) => 1,
            (true, true) => 0,
        };
        if steps == 1 && !new.is_empty() && !self.towns_warmed() {
            steps = 0;
        }
        while steps > 0 {
            steps -= 1;
            let Some(mut coming) = self.coming.take() else {
                // One that cannot be laid out yet does not keep the others waiting.
                let next = |(tile, look, fine): &(u32, String, &'static str)| {
                    self.begin(*tile, look, fine)
                };
                self.coming = new.iter().find_map(next);
                if self.coming.is_none() {
                    new.clear();
                    break;
                }
                continue;
            };
            if self.go_on(d, &mut coming) {
                new.retain(|(tile, ..)| *tile != coming.tile);
                self.closeups.extend(coming.whole(self.drawn));
            } else {
                self.coming = Some(coming);
            }
        }
        self.more_to_come = self.coming.is_some() || !new.is_empty();
    }

    /// A town changed that was still on its way.
    pub(super) fn start_over(&mut self, tile: u32) {
        self.coming.take_if(|own| own.tile == tile);
    }

    /// The first step of a town, which does no more than look what is there.
    fn begin(&self, tile: u32, look: &str, fine: &'static str) -> Option<Coming> {
        let small = fill::small(&self.models.find(fine)?.1.pack)?;
        self.models.find(&built_town(tile))?;
        let filling = self.on_site(tile, look, |plan, site| {
            fill::Filling::new(plan, small, site.scale)
        });
        Some(Coming {
            tile,
            look: look.to_string(),
            pack: fine,
            filling: filling?,
            filled: false,
            made: None,
            sides: 0,
            walls: Joined::default(),
        })
    }

    /// The town that stands somewhere, and its land.
    fn on_site<T>(
        &self,
        tile: u32,
        look: &str,
        go: impl FnOnce(&plan::Plan, &plan::Site) -> T,
    ) -> Option<T> {
        let (town, lots) = (self.towns.get(&tile)?, self.lots.get(look)?);
        let city = self.cities.iter().find(|c| c.tile == tile)?;
        let w = self.size()[0];
        let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
        let site = plan::Site {
            tile: tile as usize,
            scale: plan::scale(lots, towns::houses(look)),
            roads: self.roads[tile as usize],
            walls: (city.walls > 0).then(|| towns::walls(look)),
            room: plan::Room {
                reach: reach(city),
                shut: self.shut(city),
                dry: &|[a, b]| self.land.dry(x + a, y + b),
            },
        };
        Some(go(&town.plan, &site))
    }

    /// The next step of a town, and whether it was the last. The Walls bend to the town, so they are put together for it, a side a
    /// step, and then go to the graphics chip.
    fn go_on(&mut self, d: &Device, coming: &mut Coming) -> bool {
        if !coming.filled {
            let Coming {
                filling,
                tile,
                look,
                ..
            } = &mut *coming;
            let on = self.on_site(*tile, look, |plan, site| filling.go_on(plan, site, TRIES));
            self.close_work.tries += TRIES;
            coming.filled = on.unwrap_or(true);
            return on.is_none();
        }
        let Some(made) = &coming.made else {
            coming.made = self.set_out(coming.tile, &coming.look, coming.pack, &coming.filling);
            self.close_work.towns += 1;
            return coming.made.is_none();
        };
        let (tile, name) = (coming.tile, built_ring(coming.tile));
        let w = self.size()[0];
        let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
        let middle = self.land.at(x, y);
        let ground = |[a, b]: [f32; 2]| self.land.at(x + a, y + b) - middle;
        let (walls, roads) = made.walls;
        let ring = self.towns.get(&tile).and_then(|t| t.plan.walls.as_ref());
        let Some(ring) = ring.filter(|_| towns::ring(walls, roads).next().is_some()) else {
            self.models.raze(d, &name);
            return true;
        };
        let fine = made.pack;
        if let Some(piece) = towns::ring(walls, roads).nth(coming.sides) {
            let before = coming.walls.corners.len();
            (self.models).join(&mut coming.walls, fine, ring, piece, &ground);
            coming.sides += 1;
            self.close_work.corners += coming.walls.corners.len() - before;
            return false;
        }
        self.models.stand_walls(d, &name, fine, &coming.walls);
        self.close_work.sent += coming.walls.corners.len();
        true
    }

    /// Distance from a place (counted from `tile`'s centre) to the nearest road in any neighbouring hex,
    /// measured against the bent, straying road actually drawn there.
    pub(super) fn beyond_roads(&self, tile: u32) -> impl Fn([f32; 2]) -> f32 + use<> {
        let w = self.size()[0];
        let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
        let next: Vec<_> = (0..6)
            .filter_map(|e| self.beside(tile, e))
            .filter(|&t| self.roads[t as usize] != 0)
            .map(|t| {
                let [a, b] = geom::center(t as i32 % w, t as i32 / w);
                let road = self.roads[t as usize];
                ([a - x, b - y], road, self.strays(t as usize))
            })
            .collect();
        move |[a, b]: [f32; 2]| {
            // Well short of the line between two hexes, no road beyond it is near.
            let near = |[i, j]: [f32; 2]| (a * i + b * j) / geom::HEX_W > 0.5 * geom::HEX_W - SHORT;
            let far = (next.iter())
                .filter(|(middle, ..)| near(*middle))
                .map(|([i, j], road, strays)| from_road([a - i, b - j], *road, *strays));
            far.fold(f32::MAX, f32::min)
        }
    }

    /// Where everything in a town stands.
    fn set_out(
        &self,
        tile: u32,
        look: &str,
        fine: &'static str,
        filling: &fill::Filling,
    ) -> Option<Closeup> {
        let own = &self.models.find(fine)?.1.pack;
        self.models.find(&built_town(tile))?;
        let (town, lots) = (self.towns.get(&tile)?, self.lots.get(look)?);
        let city = self.cities.iter().find(|c| c.tile == tile)?;
        let w = self.size()[0];
        let [x, y] = geom::center(tile as i32 % w, tile as i32 / w);
        let middle = self.land.at(x, y);
        let ground = |[a, b]: [f32; 2]| self.land.at(x + a, y + b) - middle;
        let dice = |k: usize, salt: i64| rnd(tile as i64, k as i64, 1300 + salt) as f32;
        // What sets a house apart from others. In an early town that goes by its place, so that it keeps its looks as more come.
        let early = town.plan.early;
        let seed = |k: usize, p: &plan::Place| match early {
            true => {
                p.at.iter()
                    .fold(0, |n, v| 4099 * n + (v * 16.).round() as i64 + 2048)
                    as usize
            }
            false => k,
        };
        // No two walls were plastered from one pit. The lighter town has one shade for all, so this must stay slight.
        let tint = |k: usize| {
            let pale = 128. + 13. * (dice(k, 0) - 0.5);
            let warm = 5. * (dice(k, 1) - 0.5);
            [pale + warm, pale, pale - warm].map(|v| v as u8)
        };
        let old = self.closeups.get(&tile);
        // What changes behind the dust is there at once.
        let dusty = self.settling.town(tile).is_some();
        let stand =
            |k: usize, model: String, p: &plan::Place, stage: Option<[f32; 3]>, yields: bool| {
                let at = [p.at[0], p.at[1], p.foot(&ground)];
                // A house that comes anew, or in another shape, goes on from as far as the others are, as its lighter copy does.
                // What fills a gap comes up by itself.
                let up = old.map_or(0., |old| {
                    let was = old.pieces.iter().find(|o| o.is(&model, at, p.turn));
                    let others = || {
                        if yields && !dusty {
                            0.
                        } else {
                            old.caught_up()
                        }
                    };
                    was.map_or_else(others, |was| was.up)
                });
                let over = stage.map_or([FROM, HOUSES], |[first, last, long]| {
                    let from = first + (last - first) * dice(k, 4);
                    [from, from + long]
                });
                Piece {
                    model,
                    large: p.large,
                    at,
                    turn: p.turn,
                    tint: tint(k),
                    over,
                    up,
                    house: stage.is_none(),
                    yields,
                }
            };
        let cleared = self.cleared.get(&tile).map_or(&[][..], |c| c);
        let mut pieces = vec![];
        for (nth, p) in town.plan.places.iter().enumerate() {
            if cleared.contains(&nth) {
                continue;
            }
            let k = seed(nth, p);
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
            let again = town.plan.places[..nth].iter().any(|o| o.lot == p.lot);
            let mut others = named(&format!("{lot}~"));
            if early {
                // None of an early town is the first for good.
                others.insert(0, lot.clone());
            }
            let model =
                ((again || early).then(|| pick(others, 3)).flatten()).unwrap_or(lot.clone());
            let more = named(&format!("{model}+"));
            pieces.push(stand(k, model, p, None, false));
            if let Some(own) = pick(more, 2) {
                pieces.push(stand(k, own, p, Some(DRESSING), false));
            }
        }
        let beyond = self.beyond_roads(tile);
        for (k, p) in filling.standing(&town.plan, beyond, cleared) {
            let model = filling.model(&p).to_string();
            pieces.push(stand(k + 1000, model, &p, Some(GAPS), true));
        }
        let scale = plan::scale(lots, towns::houses(look));
        let walls = (city.walls, self.roads[tile as usize]);
        let same = old.filter(|old| old.walls == walls);
        Some(Closeup {
            pack: fine,
            scale,
            pieces,
            ring: same.map_or(0., |old| old.ring),
            walls,
            clock: old.map_or(self.drawn, |old| old.clock),
            stale: false,
            seen: true,
        })
    }
}

/// The town that stands somewhere, and what the crowd of a frame knows of it.
pub struct Here<'a> {
    pub at: [f32; 3],
    /// Whether it is in sight now, or only remembered.
    pub live: bool,
    /// [`nearness`].
    pub near: f32,
    /// Its burning roofs and how far the fire has gone (`towns::fires`).
    pub roofs: &'a [[f32; 3]],
    pub burnt: u8,
    /// Whoever stands on the board.
    pub others: &'a [windows::Piece],
}

impl Piece {
    fn is(&self, model: &str, at: [f32; 3], turn: f32) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 0.05;
        let same = near(self.at[0], at[0]) && near(self.at[1], at[1]) && near(self.turn, turn);
        same && self.model == model
    }
}

impl Closeup {
    /// Go on catching up. Without a clock all is there at once, and on one that stands still each frame is a small step.
    fn rise(&mut self, now: f32) {
        let step = match now - self.clock {
            past if past > 0. => (past / RISE).min(1. / 4.),
            _ => 1. / 40.,
        };
        self.clock = now;
        if now <= 0. {
            return self.finish();
        }
        for p in &mut self.pieces {
            p.up = (p.up + step).min(1.);
        }
        self.ring = (self.ring + step).min(1.);
    }

    fn finish(&mut self) {
        self.pieces.iter_mut().for_each(|p| p.up = 1.);
        self.ring = 1.;
    }

    /// How far its houses have caught up.
    fn caught_up(&self) -> f32 {
        let own = self.pieces.iter().filter(|p| p.house);
        own.map(|p| p.up).reduce(f32::min).unwrap_or(0.)
    }

    /// Whether something in it has yet to catch up.
    pub fn rises(&self) -> bool {
        self.ring < 1. || self.pieces.iter().any(|p| p.up < 1.)
    }

    /// How far its Walls have grown.
    pub fn ring(&self, near: f32) -> f32 {
        ((near - FROM) / (HOUSES - FROM)).clamp(0., 1.) * self.ring
    }

    /// How far its lighter copy has sunk, or none once that is hidden.
    pub fn sunk(&self, near: f32) -> Option<f32> {
        let own = self.pieces.iter().filter(|p| p.house);
        let ring = self.ring(near);
        sunk(own.map(|p| p.grown(near)).fold(ring, f32::min))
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
            let Some(model) = own.pack.models.get(&p.model) else {
                continue;
            };
            let at = [x + p.at[0], y + p.at[1], z + p.at[2]];
            let mut grown = p.grown(here.near);
            if p.yields {
                let room = |o: &&windows::Piece| {
                    let far = (o.at[0] - at[0]).hypot(o.at[1] - at[1]);
                    smooth(
                        0.,
                        YIELD,
                        far - o.base - model.radius * self.scale * p.large,
                    )
                };
                grown *= beside.iter().map(room).fold(1., f32::min);
            }
            let grow = (grown * f32::from(GROWN)) as i16;
            if grow == 0 {
                continue;
            }
            // The shader counts fires from the foot of what burns.
            let roofs: Vec<_> = (here.roofs.iter())
                .map(|&[a, b, c]| [a - p.at[0], b - p.at[1], c])
                .collect();
            // Every wall has its own shade of plaster, which comes as it grows.
            let tint = (p.tint).map(|v| (128. + grown * (f32::from(v) - 128.)).round() as u8);
            let mut body = Stand::new(at, p.turn, here.live);
            body.scale = self.scale * p.large;
            body.grow = [grow, 0];
            body.rows = towns::fires(&roofs, here.burnt);
            body.tint[..3].copy_from_slice(&tint);
            stand(pack, model, body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::models::TOWN;
    use crate::board::pack::{self, Pack};
    use crate::board::{packets, scatter::strays};
    use crate::noise;
    use wgpu::{Queue, TextureFormat};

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
            assert_eq!(check(&fine, Some(&lots)), Ok(()));
        }
    }

    #[test]
    fn a_finer_pack_that_lacks_something_is_refused() {
        let [light, fine] = [LOOKS[0], super::pack(LOOKS[0]).unwrap()].map(pack::files);
        let lots = plan::lots(&Pack::read(&light).unwrap()).unwrap();
        let read = || Pack::read(&fine).unwrap();
        assert_eq!(check(&read(), Some(&lots)), Ok(()));
        assert!(check(&read(), None).is_err());
        for name in ["temple", "wall", "gate"] {
            let mut pack = read();
            pack.models.remove(name);
            assert_eq!(check(&pack, Some(&lots)), Err(format!("no model {name}")));
        }
        for name in ["wall", "gate"] {
            let mut pack = read();
            let corners = &mut pack.models.get_mut(name).unwrap().levels[0].corners;
            *corners = 0..(1 << 16) / 6;
            assert_eq!(check(&pack, Some(&lots)), Ok(()));
            let corners = &mut pack.models.get_mut(name).unwrap().levels[0].corners;
            *corners = 0..(1 << 16) / 6 + 1;
            assert!(check(&pack, Some(&lots)).is_err(), "{name}");
        }
        let mut pack = read();
        pack.grows_from = None;
        assert!(check(&pack, Some(&lots)).is_err());
        let mut pack = read();
        pack.manifest.as_object_mut().unwrap().remove("fill");
        assert!(check(&pack, Some(&lots)).is_err());
    }

    /// What the eye sees of a model from above on all sides, as one colour of 0 to 255: the paint of whatever lies foremost, in the
    /// light of a sun that nothing stands before. The ground is left out: under a lighter house the land itself shows.
    fn seen(pack: &Pack, paint: &image::RgbImage, model: &str) -> [f32; 3] {
        const CELL: f32 = 0.12;
        let level = &pack.models[model].levels[0];
        let corners = &pack.corners[level.corners.start as usize..level.corners.end as usize];
        let own = level.indices.start as usize..(level.indices.end - level.under) as usize;
        let light = glam::vec3(-0.73, 0.39, 0.56);
        let (mut sum, mut count) = ([0.; 3], 0.);
        for turn in 0..4 {
            let (s, c) = (turn as f32 * 1.571 + 0.5).sin_cos();
            let (across, eye) = (glam::vec3(-s, c, 0.), glam::vec3(0.64 * c, 0.64 * s, 0.77));
            let up = eye.cross(across);
            let mut front = BTreeMap::<[i32; 2], (f32, [f32; 3])>::new();
            for t in pack.indices[own.clone()].chunks(3) {
                let t = [t[0], t[1], t[2]].map(|i| &corners[i as usize]);
                let at = t.map(|c| glam::Vec3::from(c.position));
                let long = (0..3).map(|k| at[k].distance(at[(k + 1) % 3]));
                let n = (long.fold(0., f32::max) / CELL * 1.5).ceil().max(1.) as i32;
                for (i, j) in (0..=n).flat_map(|i| (0..=n - i).map(move |j| (i, j))) {
                    let share = [n - i - j, i, j].map(|v| v as f32 / n as f32);
                    let mix = |of: &dyn Fn(&pack::Corner) -> f32| -> f32 {
                        (0..3).map(|k| share[k] * of(t[k])).sum()
                    };
                    let p: glam::Vec3 = (0..3).map(|k| share[k] * at[k]).sum();
                    let cell = [p.dot(across), p.dot(up)].map(|v| (v / CELL).round() as i32);
                    let near = p.dot(eye);
                    if p.z < 0.3 || front.get(&cell).is_some_and(|f| f.0 >= near) {
                        continue;
                    }
                    let n = glam::Vec3::from([0, 1, 2].map(|k| mix(&|c| c.normal[k].into())));
                    let open = mix(&|c| f32::from(c.normal[3]) / 127.);
                    let bright = 0.45 * open + n.normalize_or_zero().dot(light).max(0.);
                    let [x, y] = [(0, paint.width()), (1, paint.height())].map(|(k, size)| {
                        let at = mix(&|c| f32::from(c.uv[k]) / 65535.) * size as f32;
                        (at as u32).min(size - 1)
                    });
                    let own = paint.get_pixel(x, y).0;
                    let own = own.map(|v| (f32::from(v) / 255.).powf(2.2) * bright);
                    front.insert(cell, (near, own));
                }
            }
            count += front.len() as f32;
            for (_, own) in front.values() {
                (0..3).for_each(|k| sum[k] += own[k]);
            }
        }
        sum.map(|v| 255. * (v / count).powf(1. / 2.2))
    }

    /// A town that grows finer shows more, and keeps its colour (#5104).
    #[test]
    fn a_finer_town_has_the_colour_of_the_lighter_one() {
        for (look, name) in TOWNS {
            let [light, fine] = [look, name].map(|name| {
                let files = pack::files(name);
                let paint = image::load_from_memory(&files["paint.webp"]).unwrap();
                (Pack::read(&files).unwrap(), paint.to_rgb8())
            });
            let lots = plan::lots(&light.0).unwrap();
            let off = |model: &str| {
                let [a, b] = [&light, &fine].map(|(pack, paint)| seen(pack, paint, model));
                glam::Vec3::from(b) - glam::Vec3::from(a)
            };
            let all = lots.iter().filter(|l| l.house).map(|l| &*l.model);
            let all: Vec<_> = (all.chain(["wall", "gate"]))
                .map(|model| (model, off(model)))
                .collect();
            let (large, houses): (Vec<_>, Vec<_>) = (all.into_iter())
                .partition(|(model, _)| ["wall", "gate", "temple"].contains(model));
            // Two houses may differ a little either way, but all of them together may not.
            let middle = houses.iter().map(|h| h.1).sum::<glam::Vec3>() / houses.len() as f32;
            for (model, off) in large.iter().chain([&("the houses", middle)]) {
                assert!(off.abs().max_element() < 10., "{name}, {model}: {off:.0}");
            }
            for (model, off) in &houses {
                assert!(off.abs().max_element() < 20., "{name}, {model}: {off:.0}");
            }
        }
    }

    #[test]
    fn a_town_grows_bit_by_bit_and_not_at_all_at_play_zoom() {
        assert_eq!(nearness(1.25, 2.5, 1.25), None);
        assert_eq!(nearness(1.6, 3.2, 1.6), None);
        // The near side of a view that leans at play zoom.
        assert_eq!(nearness(1.9, 3.8, 1.25), None);
        // A screen too coarse to show it, and later one that shows it from where the pixels are as small.
        assert_eq!(nearness(1.75, 1.75, 2.), None);
        assert!(nearness(1.85, 1.85, 2.).unwrap() < 1.7);
        // The lighter town starts as it is and goes in before it goes down. Nothing jumps on the way.
        assert_eq!(sunk(0.), Some(0.));
        assert_eq!(sunk(DOWN), Some(0.5));
        assert_eq!(sunk(1.), None);
        let steps: Vec<_> = (0..100).map(|k| sunk(k as f32 / 100.).unwrap()).collect();
        assert!(
            steps
                .windows(2)
                .all(|w| (0. ..0.04).contains(&(w[1] - w[0])))
        );
        assert!(steps[99] > 0.98);
    }

    #[test]
    fn a_late_town_catches_up_as_fast_on_every_screen() {
        let late = || Closeup {
            pack: "",
            scale: 1.,
            pieces: vec![],
            ring: 0.,
            walls: (1, 0),
            clock: 5.,
            stale: false,
            seen: true,
        };
        let frames = |rate: f32| {
            let mut own = late();
            let ready = |n: &i32| {
                own.rise(5. + *n as f32 / rate);
                !own.rises()
            };
            (1..1000).find(ready).unwrap() as f32
        };
        for rate in [30., 60., 120., 240.] {
            assert!((frames(rate) / rate - RISE).abs() < 0.04, "{rate}");
        }
        // On a clock that stands still each picture is a small step.
        let mut own = late();
        (0..39).for_each(|_| own.rise(5.));
        assert!(own.rises());
        (0..2).for_each(|_| own.rise(5.));
        assert!(!own.rises());
    }

    const GRASS: [usize; 2] = [48, 6];
    const PACKS: [&str; 2] = ["town-ancient", "town-ancient-close"];

    fn graphics() -> Option<(Device, Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        Some(pollster::block_on(adapter.request_device(&Default::default())).unwrap())
    }

    /// Flat dry land with large towns, each on a tile and with its Walls.
    fn grass(d: &Device, q: &Queue, hill: Option<usize>, towns: &[(usize, u8)]) -> Board {
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        let [w, h] = GRASS;
        let mut tiles = vec![("Grassland", true, 0); w * h];
        hill.into_iter().for_each(|hill| tiles[hill].0 = "Hills");
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [w, h], "tiles": tiles, "wonders": []});
        board.update(d, &land.to_string()).unwrap();
        let size = [1513u32, 171];
        let dry = [255, 0, 0, 58].repeat((size[0] * size[1]) as usize);
        (board.update_shores(d, q, size, [0, 0, size[0], size[1]], &dry)).unwrap();
        let towns: Vec<_> = (towns.iter())
            .map(|(tile, walls)| serde_json::json!({"tile": tile, "id": tile, "tier": 3, "people": 20, "era": 1, "faction": null, "walls": walls, "approaches": 0}))
            .collect();
        (board.update_cities(&serde_json::json!([0, towns]).to_string())).unwrap();
        board
    }

    fn install(board: &mut Board, d: &Device, q: &Queue, name: &str) {
        (board.install_pack(d, q, name, &pack::files(name), &|_, _, _| Ok(()))).unwrap();
    }

    /// What a picture does for all that is near, as `Board::draw` has it.
    fn frame(board: &mut Board, d: &Device, q: &Queue) {
        let view = *board.view.as_ref().unwrap();
        board.close_units(d, &view, 2., &view.sees());
        board.close_up(d);
        board.warm_close(d, q);
    }

    /// A long pan past many walled towns: those in view stay, of the others only the last few, and one that went comes again the same.
    #[test]
    fn towns_long_out_of_view_give_their_walls_back() {
        let Some((d, q)) = &graphics() else {
            return eprintln!("skipped: no graphics here");
        };
        let towns: Vec<_> = (0..12).map(|k| (98 + 4 * k, 2)).collect();
        for spread in [true, false] {
            let mut board = grass(d, q, None, &towns);
            board.spread = spread;
            install(&mut board, d, q, PACKS[0]);
            // Each time a town comes near, it grows out of its lighter copy, and no frame does much for it.
            let look = |board: &mut Board, tile: usize| {
                let aim = geom::center(tile as i32 % 48, tile as i32 / 48);
                board.set_view(aim, 4.8, 50., 0., [1440., 900.]).unwrap();
                board.prepare(d, q);
                let up = |board: &Board| Some(board.closeups.get(&(tile as u32))?.caught_up());
                let mut was = up(board).unwrap_or(0.);
                for frames in 0.. {
                    assert!(frames < 299, "it never comes");
                    board.drawn += 1. / 60.;
                    frame(board, d, q);
                    let did = board.close_work;
                    let each = [did.tries, did.towns, did.corners, did.sent].map(|v| v > 0);
                    let steps = each.iter().filter(|v| **v).count();
                    assert!(!spread || steps < 2 && did.tries <= TRIES, "{did:?}");
                    let now = up(board);
                    assert!(
                        (0. ..0.05).contains(&(now.unwrap_or(was) - was)),
                        "{was} {now:?}"
                    );
                    was = now.unwrap_or(was);
                    if board.packs_close() == [PACKS[1]] {
                        install(board, d, q, PACKS[1]);
                    } else if !board.more_to_come && was == 1. {
                        break;
                    }
                }
            };
            let walls = |board: &Board, tile: usize| {
                let own = board.models.find(&built_ring(tile as u32));
                own.map_or(0, |own| own.1.bytes())
            };
            let all = |board: &Board, tile: usize| -> Vec<(String, [f32; 3], f32, [u8; 3])> {
                let pieces = board.closeups[&(tile as u32)].pieces.iter();
                (pieces.map(|p| (p.model.clone(), p.at, p.turn, p.tint))).collect()
            };
            look(&mut board, towns[0].0);
            let (first, one) = (all(&board, towns[0].0), walls(&board, towns[0].0));
            assert!((1 << 20..1_400_000).contains(&one), "{one} bytes");
            for (k, (tile, _)) in towns.iter().enumerate() {
                look(&mut board, *tile);
                let seen = board.closeups.values().filter(|own| own.seen).count();
                assert!(board.closeups[&(*tile as u32)].seen);
                assert!(board.closeups.len() <= seen + AWAY);
                let held: u64 = towns.iter().map(|t| walls(&board, t.0)).sum();
                assert!(
                    held <= (seen + AWAY) as u64 * 1_400_000 + 9999,
                    "{held} bytes"
                );
                // The one just left is still there.
                assert!(k == 0 || board.closeups.contains_key(&(towns[k - 1].0 as u32)));
            }
            assert!(!board.closeups.contains_key(&(towns[0].0 as u32)));
            assert!(walls(&board, towns[0].0) < 999);
            // Back again, it comes as it did the first time.
            look(&mut board, towns[0].0);
            assert_eq!(all(&board, towns[0].0), first);
            assert_eq!(walls(&board, towns[0].0), one);
        }
    }

    /// Several towns that come near at once, with their pack or later, never fill one frame. What a frame does for them is counted.
    #[test]
    fn towns_that_come_near_are_laid_out_bit_by_bit() {
        let Some((d, q)) = &graphics() else {
            return eprintln!("skipped: no graphics here");
        };
        let towns = [(100, 2), (102, 0), (104, 2), (149, 2), (198, 2), (200, 0)];
        let aim = geom::center(102 % 48, 102 / 48);
        let to_the_end = |board: &mut Board| {
            let mut frames = vec![];
            while frames.is_empty() || board.more_to_come {
                board.drawn += 1. / 60.;
                frame(board, d, q);
                let there: Vec<u32> = board.closeups.keys().copied().collect();
                frames.push((board.close_work, there));
                assert!(frames.len() < 199, "it never ends: {frames:?}");
            }
            frames
        };
        let [spread, whole] = [true, false].map(|spread| {
            let mut board = grass(d, q, None, &towns);
            board.spread = spread;
            install(&mut board, d, q, PACKS[0]);
            board.set_view(aim, 1.7, 50., 0., [1440., 900.]).unwrap();
            board.prepare(d, q);
            assert!(board.packs_close().is_empty());
            frame(&mut board, d, q);
            assert_eq!(board.packs_close(), [PACKS[1]]);
            install(&mut board, d, q, PACKS[1]);
            assert!(board.packs_close().is_empty() && !board.warmed_close());
            board.prepare(d, q);
            let frames = to_the_end(&mut board);
            (board, frames)
        });
        let (mut board, frames) = spread;
        let side = |name| {
            let own = &board.models.find(PACKS[1]).unwrap().1.pack.models[name];
            own.levels[0].corners.len()
        };
        let side = side("wall").max(side("gate"));
        eprintln!("{} frames, up to {side} corners a step", frames.len());
        assert_eq!(frames[0].0, Work::default(), "with the pack itself");
        // Then a shader a frame, for the picture and for the shadows.
        assert_eq!(frames[1].0, Work::default(), "with its first shader");
        assert_eq!(frames[2].0, Work::default(), "with its second one");
        assert!(frames[3].0 == Work::default() && frames[4].0.tries > 0 && board.warmed_close());
        let small_steps = |frames: &[(Work, Vec<u32>)]| {
            for (did, _) in frames {
                let one = [did.tries, did.towns, did.corners, did.sent].map(|v| v > 0);
                assert!(one.iter().filter(|v| **v).count() < 2, "{did:?}");
                assert!(
                    did.tries <= TRIES && did.towns < 2 && did.corners <= side,
                    "{did:?}"
                );
                assert!(did.sent <= 6 * side, "{did:?}");
            }
            assert_eq!(frames.iter().map(|f| f.0.towns).sum::<usize>(), towns.len());
        };
        small_steps(&frames);
        let first = frames.iter().find(|f| !f.1.is_empty()).unwrap();
        assert_eq!(first.1, [102], "the nearest comes first");
        // In the end all is there, the same as if it had come at once.
        let (whole, at_once) = whole;
        assert_eq!((at_once.len(), at_once[0].0.towns), (1, towns.len()));
        for (tile, walls) in towns {
            let [a, b] = [&board, &whole].map(|b| &b.closeups[&(tile as u32)]);
            let all = |own: &Closeup| -> Vec<(String, [f32; 3], f32, [u8; 3])> {
                let pieces = own.pieces.iter();
                pieces
                    .map(|p| (p.model.clone(), p.at, p.turn, p.tint))
                    .collect()
            };
            assert_eq!(all(a), all(b));
            let ring = [&board, &whole].map(|b| {
                let own = b.models.find(&built_ring(tile as u32));
                own.and_then(|own| own.1.pack.models.get(TOWN).map(|m| (m.radius, m.high)))
            });
            assert_eq!(ring[0], ring[1]);
            assert_eq!(ring[0].is_some(), walls > 0, "{tile}");
        }
        // Towns that change in view are laid out at once. Those that change while they are away come bit by bit again.
        let change = |board: &mut Board| board.closeups.values_mut().for_each(|c| c.stale = true);
        change(&mut board);
        let frames = to_the_end(&mut board);
        assert_eq!((frames.len(), frames[0].0.towns), (1, towns.len()));
        board.set_view(aim, 1.25, 50., 0., [1440., 900.]).unwrap();
        assert_eq!(to_the_end(&mut board)[0].0, Work::default());
        change(&mut board);
        board.set_view(aim, 1.7, 50., 0., [1440., 900.]).unwrap();
        let frames = to_the_end(&mut board);
        small_steps(&frames);
        assert_eq!(frames.last().unwrap().1.len(), towns.len());
        assert!(board.closeups.values().all(|c| !c.stale));
        // Long out of sight the pack goes, and every town that was laid out from it. It comes back as it came first.
        board.set_view(aim, 1.25, 50., 0., [1440., 900.]).unwrap();
        for second in 1..32 {
            board.drawn += 1.;
            frame(&mut board, d, q);
            assert!(second > 29 || board.closeups.len() == towns.len());
        }
        assert!(board.closeups.is_empty() && board.models.here(PACKS[1]).is_none());
        for (tile, _) in towns {
            let ring = board.models.find(&built_ring(tile as u32));
            assert!(ring.is_none_or(|own| own.1.pack.models.is_empty()));
        }
        board.set_view(aim, 1.7, 50., 0., [1440., 900.]).unwrap();
        frame(&mut board, d, q);
        assert_eq!(board.packs_close(), [PACKS[1]]);
        install(&mut board, d, q, PACKS[1]);
        let frames = to_the_end(&mut board);
        small_steps(&frames);
        assert_eq!(frames.last().unwrap().1.len(), towns.len());
    }

    /// A large town reaches into the next hexes. When a road there takes a new bend, both houses and what fills the town's gaps
    /// get off it, and all the rest stays.
    #[test]
    fn a_near_town_gets_off_a_new_bend_in_the_next_hex() {
        let Some((d, q)) = &graphics() else {
            return eprintln!("skipped: no graphics here");
        };
        let [w, h] = GRASS;
        let (mut stood_small, mut stood_houses) = (0, 0);
        for (town, hill, walls) in (0..24).map(|k| (105 + k, 152 + k, [0, 2][k % 2])) {
            let mut board = grass(d, q, Some(hill), &[(town, walls)]);
            // Every way out of the town goes to the middle of the next hex, and the one over the hill straight on or round a bend.
            let mut roads = vec![0u8; w * h];
            roads[town] = 63;
            for e in 0..6 {
                roads[noise::neighbor_index(town, e, w as i32, h as i32).unwrap()] |=
                    1 << ((e + 3) % 6);
            }
            let mut bent = roads.clone();
            (bent[hill], bent[hill + 48]) = (0b100100, 0b100000);
            board.update_roads(&roads).unwrap();
            install(&mut board, d, q, PACKS[0]);
            let [x, y] = geom::center(town as i32 % w as i32, town as i32 / w as i32);
            board.set_view([x, y], 4.8, 50., 0., [1440., 900.]);
            frame(&mut board, d, q);
            install(&mut board, d, q, PACKS[1]);
            // The small things and the houses, each with its place and its tint.
            type Snap = (String, [f32; 3], [u8; 3]);
            let mut stand = |roads: &[u8]| -> (Vec<Snap>, Vec<Snap>, Vec<plan::Place>) {
                board.update_roads(roads).unwrap();
                board.prepare(d, q);
                board.close_up(d);
                let own = &board.closeups[&(town as u32)];
                assert!(!own.stale);
                let small = own
                    .pieces
                    .iter()
                    .filter(|p| p.yields)
                    .map(|p| (p.model.clone(), p.at, p.tint))
                    .collect();
                let houses = own
                    .pieces
                    .iter()
                    .filter(|p| p.house)
                    .map(|p| (p.model.clone(), p.at, p.tint))
                    .collect();
                let cleared = board
                    .cleared
                    .get(&(town as u32))
                    .map_or(&[][..], Vec::as_slice);
                let plan_places = board.towns[&(town as u32)]
                    .plan
                    .places
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| !cleared.contains(k))
                    .map(|(_, p)| *p)
                    .collect();
                (small, houses, plan_places)
            };
            let off = |at: [f32; 3]| {
                let [a, b] = geom::center(hill as i32 % w as i32, hill as i32 / w as i32);
                let strays = strays(hill, bent[hill], true);
                from_road([x + at[0] - a, y + at[1] - b], bent[hill], strays)
            };
            let off_place = |p: &plan::Place| {
                let c = p.corners(0.);
                let mids = [0, 1, 2, 3].map(|i| {
                    let (a, b) = (c[i], c[(i + 1) % 4]);
                    [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
                });
                c.iter()
                    .chain(&mids)
                    .chain([&p.at])
                    .map(|&[px, py]| off([px, py, 0.]))
                    .fold(f32::MAX, f32::min)
            };
            let (before, before_houses, before_plan) = stand(&roads);
            let (after, after_houses, after_plan) = stand(&bent);
            stood_small += before.iter().filter(|p| off(p.1) < 2.).count();
            stood_houses += before_plan.iter().filter(|p| off_place(p) < 3.1).count();
            assert!(after.iter().all(|p| off(p.1) > 3.1));
            assert!(after_plan.iter().all(|p| off_place(p) > 3.1));
            let far = |p: &&(_, [f32; 3], _)| off(p.1) > 12.;
            assert!(before.iter().filter(far).eq(after.iter().filter(far)));
            assert!(
                before_houses
                    .iter()
                    .filter(far)
                    .eq(after_houses.iter().filter(far))
            );
            assert_eq!(stand(&roads), (before, before_houses, before_plan));
        }
        assert!(stood_small > 0, "no small piece stood there");
        assert!(stood_houses > 0, "no house stood there");
    }

    /// Classical cities also clear rendered furniture/planting that stands on a bent road in a neighbouring hex
    /// while keeping every remaining furniture item at its original index.
    #[test]
    fn classical_furniture_gets_off_a_bent_road_in_the_next_hex() {
        let Some((d, q)) = &graphics() else {
            return eprintln!("skipped: no graphics here");
        };
        let [w, h] = GRASS;
        let (town, hill) = (105usize, 152usize);
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        let mut tiles = vec![("Grassland", true, 0); w * h];
        tiles[hill].0 = "Hills";
        let land = serde_json::json!({"format": packets::FORMAT, "seat": 0, "size": [w, h], "tiles": tiles, "wonders": []});
        board.update(d, &land.to_string()).unwrap();
        let size = [1513u32, 171];
        let dry = [255, 0, 0, 58].repeat((size[0] * size[1]) as usize);
        board
            .update_shores(d, q, size, [0, 0, size[0], size[1]], &dry)
            .unwrap();
        let cities = serde_json::json!([0, [{"tile": town, "id": town, "tier": 3, "people": 20, "era": 2, "faction": null, "walls": 0, "approaches": 0}]]);
        board.update_cities(&cities.to_string()).unwrap();
        install(&mut board, d, q, "town-classical-city");

        let mut straight = vec![0u8; w * h];
        straight[town] = 63;
        for e in 0..6 {
            straight[noise::neighbor_index(town, e, w as i32, h as i32).unwrap()] |=
                1 << ((e + 3) % 6);
        }
        let mut bent = straight.clone();
        (bent[hill], bent[hill + 48]) = (0b100100, 0b100000);

        // End-to-end: bending the neighbouring road preserves furniture indices and keeps every piece consistent with beyond_roads.
        board.update_roads(&straight).unwrap();
        board.prepare(d, q);
        let before_furniture = board.towns[&(town as u32)].furniture.clone();
        assert!(!before_furniture.is_empty());
        let straight_beyond = board.beyond_roads(town as u32);

        board.update_roads(&bent).unwrap();
        board.prepare(d, q);
        let bent_beyond = board.beyond_roads(town as u32);
        {
            let own = &board.towns[&(town as u32)];
            assert_eq!(own.furniture, before_furniture);
            let cleared = board
                .cleared
                .get(&(town as u32))
                .map_or(&[][..], Vec::as_slice);
            let base = own.plan.places.len();
            for (i, (_, p)) in own.furniture.iter().enumerate() {
                assert_eq!(
                    cleared.contains(&(base + i)),
                    !p.clear_of(&bent_beyond),
                    "Classical furniture #{i} clearance mismatch"
                );
            }
        }

        // Find a point in the neighbouring Hill hex that is clear of the straight road but hit by the bent road,
        // plus a second point clear of both, and verify make_way + put_together omit only the colliding piece
        // without shifting subsequent furniture indices.
        let (sample_name, sample_place) = before_furniture
            .iter()
            .copied()
            .find(|(name, _)| *name == "olive")
            .unwrap_or(before_furniture[0]);
        let [tx, ty] = geom::center(town as i32 % w as i32, town as i32 / w as i32);
        let [hx, hy] = geom::center(hill as i32 % w as i32, hill as i32 / w as i32);
        let [dx, dy] = [hx - tx, hy - ty];
        let mut on_bend = None;
        let mut far_clear = None;
        for gy in -20..=20 {
            for gx in -20..=20 {
                let mut probe = sample_place;
                probe.at = [dx * 0.68 + gx as f32 * 0.75, dy * 0.68 + gy as f32 * 0.75];
                if on_bend.is_none()
                    && probe.clear_of(&straight_beyond)
                    && !probe.clear_of(&bent_beyond)
                {
                    on_bend = Some(probe);
                }
                if far_clear.is_none()
                    && probe.clear_of(&straight_beyond)
                    && probe.clear_of(&bent_beyond)
                {
                    far_clear = Some(probe);
                }
            }
        }
        let on_bend = on_bend.expect("expected a point hit only by the bent neighbouring road");
        let far_clear = far_clear.expect("expected a point clear of both neighbouring roads");

        let sample_indices = board
            .models
            .find("town-classical-city")
            .unwrap()
            .1
            .pack
            .models[sample_name]
            .levels[0]
            .indices
            .len();
        let town_indices = |b: &Board| {
            b.models
                .find(&built_town(town as u32))
                .unwrap()
                .1
                .pack
                .models["town"]
                .levels[0]
                .indices
                .len()
        };
        let base_indices = town_indices(&board);
        let (base_places, k0, expected_furniture) = {
            let own = board.towns.get_mut(&(town as u32)).unwrap();
            let k0 = own.furniture.len();
            own.furniture.push((sample_name, on_bend));
            own.furniture.push((sample_name, far_clear));
            (own.plan.places.len(), k0, own.furniture.clone())
        };
        let k1 = k0 + 1;

        board.unbuilt.insert(town as u32);
        board.make_way();
        board.put_together(d, town as u32);
        assert_eq!(board.towns[&(town as u32)].furniture, expected_furniture);
        let cleared_bent = &board.cleared[&(town as u32)];
        assert!(cleared_bent.contains(&(base_places + k0)));
        assert!(!cleared_bent.contains(&(base_places + k1)));
        assert_eq!(town_indices(&board), base_indices + sample_indices);

        // Straightening the neighbouring road restores the cleared furniture item cleanly.
        board.roads = straight;
        board.unbuilt.insert(town as u32);
        board.make_way();
        board.put_together(d, town as u32);
        let cleared_straight = &board.cleared[&(town as u32)];
        assert!(!cleared_straight.contains(&(base_places + k0)));
        assert!(!cleared_straight.contains(&(base_places + k1)));
    }
}
