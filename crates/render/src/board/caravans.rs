//! Loaded caravans on the roads, wherever the seat's own goods travel this turn (`caravans.rs` in the core says which way).
//!
//! A road sends one off so often that thirty Food make three times as many as ten. Each goes at its own steady pace
//! from the sender's town to the receiver's and is gone. They keep to the right, let one coming the other way by, wait
//! behind a slower one and go round a piece that stands on the road. Only the picture knows of them.
use super::{packets::Sight, relief::smooth, scatter};
use crate::noise::{hash3, neighbor_index};
use serde::Deserialize;
use std::collections::BTreeSet;

pub const PACK: &str = "caravans";
/// How often a second they ask to be drawn. At the normal zoom that is about a point each time, and twice as often cost
/// a small graphics card too much for a map nobody touches.
pub const RATE: u8 = 12;
/// The same while a road with goods is in view and nobody is on it, so that the next one sets off. Each such frame passes
/// less than `LEAP`.
pub const WAIT: u8 = 3;
/// The seconds between two that carry one Food. Ten Food send one every 12 seconds.
const OFTEN: f32 = 120.;
/// Most cities send only 1 to 3 Food, and that has to be seen too.
const SELDOM: f32 = 30.;
/// The most on all roads together. With more goods than that every road sends fewer by the same share.
const MOST: f32 = 60.;
/// How much of the busiest stretch of road may be taken. Past that every road sends fewer by the same share, or the first
/// to leave a shared gate would leave no room for the others.
const FULL: f32 = 0.8;
/// How far right of the road's middle one keeps, and how far while another comes by.
const LANE: [f32; 2] = [1.4, 4.2];
/// Between the middles of two that follow each other, past half the length of both.
const GAP: f32 = 4.;
/// The longest a frame may count for: after a pause nobody jumps ahead.
const LEAP: f32 = 0.5;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    /// The tiles of its road, from the sender's town to the receiver's.
    pub path: Vec<u32>,
    /// Food a turn, or as much as leased resources count for.
    pub load: i32,
    /// The sender's, 0 Ancient.
    pub era: u8,
}

impl Route {
    /// Its model, how many units it goes in a second, and half its length.
    pub fn kind(&self) -> (&'static str, f32, f32) {
        match self.era {
            0..=2 => ("packhorse", 7., 7.),
            3..=4 => ("wagon", 7., 13.),
            5..=6 => ("lorry", 11., 11.),
            _ => ("semi", 13., 16.),
        }
    }
}

/// This seat's routes, each along known land from one hex to the next.
pub fn read(json: &str, sight: &Sight) -> Result<Vec<Route>, String> {
    let (seat, routes): (legatum_core::types::PlayerId, Vec<Route>) =
        serde_json::from_str(json).map_err(|e| e.to_string())?;
    if seat != sight.seat {
        return Err("Another seat's caravans".into());
    }
    let [w, h] = sight.size;
    let beside =
        |a: u32, b: u32| (0..6).any(|e| neighbor_index(a as usize, e, w, h) == Some(b as usize));
    for r in &routes {
        if r.load <= 0 || r.path.len() < 2 || r.path.iter().any(|&t| sight.tile(t).is_none()) {
            return Err("A caravan without a load or off the known land".into());
        }
        if !r.path.windows(2).all(|p| beside(p[0], p[1])) {
            return Err("A caravan off its road".into());
        }
    }
    Ok(routes)
}

/// A road's course over the board, and how far along it each place lies.
#[derive(Debug, Default)]
struct Way {
    places: Vec<([f32; 2], f32)>,
    long: f32,
}

impl Way {
    fn new(points: impl IntoIterator<Item = [f32; 2]>) -> Self {
        let mut way = Self::default();
        for p in points {
            let far = way.places.last().map_or(0., |(q, _)| apart(*q, p));
            if far > 0.2 || way.places.is_empty() {
                way.long += far;
                way.places.push((p, way.long));
            }
        }
        way
    }

    fn at(&self, gone: f32) -> [f32; 2] {
        let k = self.places.partition_point(|p| p.1 < gone);
        let (Some(b), Some(a)) = (
            self.places.get(k).or(self.places.last()),
            self.places.get(k.saturating_sub(1)),
        ) else {
            return [0.; 2];
        };
        let t = ((gone - a.1) / (b.1 - a.1).max(0.01)).clamp(0., 1.);
        [0, 1].map(|n| a.0[n] + t * (b.0[n] - a.0[n]))
    }

    /// The place, and the way it goes there. A corner is cut a little, as a cart takes it.
    fn on(&self, gone: f32) -> ([f32; 2], [f32; 2]) {
        let [a, b] = [gone - 4., gone + 4.].map(|s| self.at(s.clamp(0., self.long)));
        let far = apart(a, b).max(0.01);
        (
            [0, 1].map(|n| (a[n] + b[n]) / 2.),
            [0, 1].map(|n| (b[n] - a[n]) / far),
        )
    }
}

fn apart(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[derive(Clone, Copy, Debug)]
struct Walker {
    route: usize,
    gone: f32,
    at: [f32; 2],
    ahead: [f32; 2],
    /// How far right of the road's middle it keeps.
    lane: f32,
}

/// One as the frame shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub at: [f32; 2],
    /// Radians clockwise from the east.
    pub turn: f32,
    pub model: &'static str,
    /// Units it has gone since it set off.
    pub rolled: f32,
    /// It grows as it comes out of the sender's gate and shrinks as it goes in at the receiver's.
    pub scale: f32,
}

#[derive(Default)]
pub struct Caravans {
    routes: Vec<Route>,
    ways: Vec<Way>,
    /// The seconds between two on each route, and until the next.
    every: Vec<f32>,
    next: Vec<f32>,
    out: Vec<Walker>,
    clock: f32,
    /// Whether the roads have to be followed anew, and whether any goods were on them before.
    stale: bool,
    begun: bool,
}

impl Caravans {
    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }

    pub fn set(&mut self, routes: Vec<Route>) {
        if routes == self.routes {
            return;
        }
        // Whoever is on a road that goods still take goes on as before.
        let old = std::mem::replace(&mut self.routes, routes);
        let same = |r: &Route| self.routes.iter().position(|n| n.path == r.path);
        self.out.retain_mut(|w| match same(&old[w.route]) {
            Some(k) => {
                w.route = k;
                true
            }
            None => false,
        });
        let next = std::mem::take(&mut self.next);
        self.next = (self.routes.iter())
            .map(|r| match old.iter().position(|o| o.path == r.path) {
                Some(k) => next.get(k).copied().unwrap_or(-1.),
                None => -1.,
            })
            .collect();
        self.stale = true;
    }

    /// The roads, a town or the land have changed.
    pub fn stir(&mut self) {
        self.stale = true;
    }

    /// Follow every road again, if need be. `course` gives a hex's road from one of its sides to another, or to and from
    /// the middle where it begins and ends.
    pub fn lay(&mut self, course: impl Fn(u32, Option<u32>, Option<u32>) -> Vec<[f32; 2]>) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        let way = |r: &Route| {
            let near = |k: usize| r.path.get(k).copied();
            Way::new((0..r.path.len()).flat_map(|k| {
                let before = k.checked_sub(1).and_then(near);
                course(r.path[k], before, near(k + 1))
            }))
        };
        self.ways = self.routes.iter().map(way).collect();
        self.every = (self.routes.iter())
            .map(|r| (OFTEN / r.load as f32).min(SELDOM))
            .collect();
        let on_road = |((r, w), t): ((&Route, &Way), &f32)| w.long / r.kind().1 / t;
        let all: f32 = (self.routes.iter().zip(&self.ways))
            .zip(&self.every)
            .map(on_road)
            .sum();
        let fewer = (all / MOST).max(self.busiest() / FULL).max(1.);
        self.every.iter_mut().for_each(|t| *t *= fewer);
        for k in 0..self.routes.len() {
            if self.next[k] >= 0. {
                continue;
            }
            let (route, every) = (&self.routes[k], self.every[k]);
            let ends = [route.path[0], route.path[route.path.len() - 1]].map(|t| t as i32);
            // No two roads out of a town send at once.
            let first = every * hash3(ends[0], ends[1], 3389) as f32;
            self.next[k] = first;
            // The first look finds the roads already in use. Later a new road starts from the town.
            if !self.begun {
                let speed = route.kind().1;
                let mut gone = (every - first) * speed;
                while gone < self.ways[k].long {
                    self.out.push(Walker::new(k, gone));
                    gone += every * speed;
                }
            }
        }
        self.begun |= !self.routes.is_empty();
        self.place();
    }

    /// The share of the time that the busiest stretch of road, or the way out of a town, is taken.
    fn busiest(&self) -> f32 {
        let steps =
            |r: &Route| -> BTreeSet<[u32; 2]> { r.path.windows(2).map(|p| [p[0], p[1]]).collect() };
        let steps: Vec<_> = self.routes.iter().map(steps).collect();
        let mut most = 0f32;
        for (k, r) in self.routes.iter().enumerate() {
            let (_, speed, half) = r.kind();
            let ahead = self.ways[k].on(0.).1;
            let mut gate = 0.;
            let mut road = vec![0.; r.path.len() - 1];
            for (j, o) in self.routes.iter().enumerate() {
                let taken = (half + o.kind().2 + GAP) / speed / self.every[j];
                if o.path[0] == r.path[0] && along(self.ways[j].on(0.).1, ahead) >= 0. {
                    gate += taken;
                }
                for (p, sum) in r.path.windows(2).zip(&mut road) {
                    if steps[j].contains(&[p[0], p[1]]) {
                        *sum += taken;
                    }
                }
            }
            most = road.into_iter().fold(most.max(gate), f32::max);
        }
        most
    }

    /// The hexes that goods travel over.
    pub fn tiles(&self) -> impl Iterator<Item = u32> {
        self.routes.iter().flat_map(|r| r.path.iter().copied())
    }

    fn place(&mut self) {
        for w in &mut self.out {
            (w.at, w.ahead) = self.ways[w.route].on(w.gone);
        }
    }

    /// Let the time up to `seconds` pass. A clock at 0 holds everyone still.
    pub fn go(&mut self, seconds: f32) {
        let passed = (seconds - self.clock).clamp(0., LEAP);
        self.clock = seconds;
        if passed == 0. || self.routes.is_empty() {
            return;
        }
        self.next.iter_mut().for_each(|t| *t -= passed);
        // Whoever has waited longest goes first through a shared gate.
        let mut due: Vec<usize> = (0..self.routes.len())
            .filter(|&k| self.next[k] <= 0.)
            .collect();
        due.sort_by(|&a, &b| self.next[a].total_cmp(&self.next[b]));
        for k in due {
            let (_, _, half) = self.routes[k].kind();
            let (at, ahead) = self.ways[k].on(0.);
            let free = |w: &Walker| {
                along(w.ahead, ahead) < 0.
                    || apart(w.at, at) > half + self.routes[w.route].kind().2 + GAP
            };
            if self.out.iter().all(free) {
                self.out.push(Walker::new(k, 0.));
                // One held up makes good the time, but never more than one round of it.
                self.next[k] = (self.next[k] + self.every[k]).max(-self.every[k]);
            }
        }
        self.place();
        let before = self.out.clone();
        for (i, w) in self.out.iter_mut().enumerate() {
            let (_, speed, half) = self.routes[w.route].kind();
            let mut held = false;
            // By a town it keeps well over, for one that comes out or goes in.
            let town = w.gone.min(self.ways[w.route].long - w.gone);
            let wide = LANE[1] - LANE[0];
            let mut lane = LANE[1] - smooth(20., 45., town) * wide;
            for (j, o) in before.iter().enumerate().filter(|(j, _)| *j != i) {
                let to = [o.at[0] - w.at[0], o.at[1] - w.at[1]];
                let far = to[0].hypot(to[1]);
                let room = half + self.routes[o.route].kind().2 + GAP;
                let (front, same) = (along(to, w.ahead), along(o.ahead, w.ahead));
                // Of two side by side the first in the list goes ahead.
                let leads = front > 0.01 || front > -0.01 && j < i;
                held |= same > 0.3 && far < room && leads && far - front.abs() < 4.;
                if same < -0.3 {
                    let near = 1. - smooth(room, 1.6 * room, far);
                    lane = lane.max(LANE[0] + near * wide);
                }
            }
            w.lane += (lane - w.lane).clamp(-4. * passed, 4. * passed);
            if !held {
                w.gone += passed * speed;
            }
        }
        self.out.retain(|w| w.gone < self.ways[w.route].long);
        self.place();
    }

    /// Everyone on the roads, round the pieces that stand there.
    pub fn shown(&self, pieces: &[scatter::Stand]) -> impl Iterator<Item = Shown> {
        self.out.iter().map(move |w| {
            let (route, way) = (&self.routes[w.route], &self.ways[w.route]);
            let place = |gone: f32| {
                let ([x, y], [a, b]) = way.on(gone.clamp(0., way.long));
                let mut side = w.lane;
                for p in pieces {
                    let to = [p.at[0] - x, p.at[1] - y];
                    let (front, across) = (along(to, [a, b]), along(to, [-b, a]));
                    // It bears out well before the stone, so that it never turns sharply.
                    let wide = p.base + 5.;
                    let near = 1. - smooth(0.6 * wide, 2.2 * wide, front.abs());
                    // On the side of the piece it is on already.
                    let clear = if across > side {
                        across - wide
                    } else {
                        across + wide
                    };
                    if (across - side).abs() < wide {
                        side += near * (clear - side);
                    }
                }
                [x - b * side, y + a * side]
            };
            let (at, front) = (place(w.gone), place(w.gone + 2.));
            Shown {
                at,
                turn: (front[1] - at[1]).atan2(front[0] - at[0]),
                model: route.kind().0,
                rolled: w.gone,
                scale: smooth(10., 26., w.gone.min(way.long - w.gone)),
            }
        })
    }
}

impl Walker {
    fn new(route: usize, gone: f32) -> Self {
        Self {
            route,
            gone,
            at: [0.; 2],
            ahead: [1., 0.],
            lane: LANE[1],
        }
    }
}

fn along(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight road east, hex by hex, and a second out of the same town to the south-east.
    fn course(tile: u32, _: Option<u32>, _: Option<u32>) -> Vec<[f32; 2]> {
        let far = (tile % 100) as f32 * 62.;
        let (x, y) = if tile < 100 {
            (far, 0.)
        } else {
            (0.6 * far, 0.8 * far)
        };
        vec![[x, y], [x + 1., y]]
    }

    fn route(from: u32, to: u32, load: i32, era: u8) -> Route {
        let path = if from < to {
            (from..=to).collect()
        } else {
            (to..=from).rev().collect()
        };
        Route { path, load, era }
    }

    fn sent(c: &mut Caravans, seconds: f32) -> Vec<usize> {
        c.lay(course);
        let mut sent = vec![0; c.routes.len()];
        let from = c.clock;
        for k in 1..=(seconds * 24.) as usize {
            c.go(from + k as f32 / 24.);
            for w in c
                .out
                .iter()
                .filter(|w| w.gone < c.routes[w.route].kind().1 / 24. + 1e-3)
            {
                sent[w.route] += 1;
            }
        }
        sent
    }

    #[test]
    fn thirty_food_send_three_for_every_one_that_ten_do() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 6, 30, 0), route(100, 106, 10, 0)]);
        let sent = sent(&mut c, 600.);
        assert!((147..=153).contains(&sent[0]), "{sent:?}");
        assert!((49..=51).contains(&sent[1]), "{sent:?}");
    }

    /// Two branches that leave one town by the same road, whichever is first in the list and whatever travels.
    #[test]
    fn a_busy_branch_leaves_room_for_a_quiet_one() {
        let far = |t: u32| (t % 100) as f32 * 62.;
        let fork = |t: u32, _: Option<u32>, _: Option<u32>| {
            let [x, y] = if t < 100 {
                [far(t), 0.]
            } else {
                [186. + 31. * (t / 100) as f32, 54. * (t / 100) as f32]
            };
            vec![[x, y], [x + 1., y]]
        };
        for era in [0, 3, 5, 7] {
            for busy in [0, 1] {
                let load = |k: usize| if k == busy { 30 } else { 10 };
                let branch = |k: usize, path: Vec<u32>| Route {
                    path,
                    load: load(k),
                    era,
                };
                let mut c = Caravans::default();
                c.set(vec![
                    branch(0, (0..7).collect()),
                    branch(1, vec![0, 1, 2, 3, 103, 204, 304]),
                ]);
                c.lay(fork);
                let mut sent = [0f32; 2];
                for k in 1..=(1200 * RATE as usize) {
                    c.go(k as f32 / RATE as f32);
                    // One that has just set off has gone no farther than one step.
                    for w in &c.out {
                        let step = c.routes[w.route].kind().1 / RATE as f32;
                        sent[w.route] += f32::from(w.gone > 0. && w.gone <= step * 1.001);
                    }
                }
                let share = sent[busy] / sent[1 - busy];
                assert!((2.8..3.2).contains(&share), "era {era}: {sent:?}");
                assert!(sent[1 - busy] > 30., "era {era}: {sent:?}");
            }
        }
    }

    #[test]
    fn a_small_load_is_seen_and_a_great_one_stays_within_bounds() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 6, 1, 0)]);
        assert!(sent(&mut c, 160.)[0] >= 2);
        let mut c = Caravans::default();
        c.set(
            (0..40)
                .map(|k| route(100 * k, 100 * k + 9, 60, 7))
                .collect(),
        );
        c.lay(|t, _, _| vec![[(t % 100) as f32 * 62., (t / 100) as f32 * 50.]]);
        assert!(c.out.len() <= MOST as usize + 40, "{}", c.out.len());
    }

    #[test]
    fn nobody_runs_into_another_on_the_same_road() {
        let mut c = Caravans::default();
        // Horses and faster lorries share a road, and more come the other way.
        c.set(vec![
            route(0, 8, 40, 0),
            route(2, 8, 40, 6),
            route(8, 0, 40, 6),
        ]);
        c.lay(course);
        for k in 1..4000 {
            c.go(k as f32 / 24.);
            if k < 1500 {
                continue;
            }
            for (i, a) in c.out.iter().enumerate() {
                for b in &c.out[i + 1..] {
                    let far = apart(a.at, b.at);
                    let long = c.routes[a.route].kind().2 + c.routes[b.route].kind().2;
                    if along(a.ahead, b.ahead) > 0. {
                        assert!(far > long * 0.9, "{far} of {long} at {k}");
                    } else if far < 4. {
                        assert!(a.lane + b.lane > 7., "{} {}", a.lane, b.lane);
                    }
                }
            }
        }
        assert!(c.out.iter().any(|w| w.route == 0 && w.gone > 400.));
    }

    #[test]
    fn a_new_turn_leaves_those_on_the_road_and_a_lost_road_empties() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 6, 10, 0), route(100, 106, 30, 0)]);
        c.lay(course);
        c.go(0.4);
        let on = |c: &Caravans, k: usize| -> Vec<f32> {
            c.out
                .iter()
                .filter(|w| w.route == k)
                .map(|w| w.gone)
                .collect()
        };
        let before = on(&c, 1);
        assert!(!before.is_empty());
        c.set(vec![route(100, 106, 20, 0), route(200, 203, 30, 0)]);
        c.lay(course);
        assert_eq!(on(&c, 0), before);
        assert!(on(&c, 1).is_empty(), "a new road starts from its town");
        c.set(vec![]);
        c.lay(course);
        assert!(c.out.is_empty());
    }

    #[test]
    fn a_stopped_clock_holds_them_still_and_a_pause_is_no_leap() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 6, 30, 0)]);
        c.lay(course);
        c.go(0.);
        let still: Vec<f32> = c.out.iter().map(|w| w.gone).collect();
        assert!(still.len() > 5, "the first look finds the road in use");
        c.go(0.);
        assert!(c.out.iter().map(|w| w.gone).eq(still.iter().copied()));
        c.go(900.);
        assert!(c.out[0].gone - still[0] <= LEAP * 7. + 0.01);
    }

    #[test]
    fn they_go_round_a_piece_on_the_road_without_a_jump() {
        let mut c = Caravans::default();
        c.set(vec![route(0, 6, 5, 0)]);
        c.lay(course);
        c.out = vec![Walker::new(0, 60.)];
        c.next = vec![1e6];
        c.place();
        let piece = [scatter::Stand {
            at: [186., 0.],
            base: 15.,
            high: 40.,
        }];
        let mut last: Option<Shown> = None;
        for k in 1..800 {
            c.go(k as f32 / 24.);
            let Some(now) = c.shown(&piece).next() else {
                break;
            };
            assert!(
                apart(now.at, piece[0].at) > 15.,
                "{:?} on the stone",
                now.at
            );
            if let Some(last) = last {
                assert!(
                    apart(now.at, last.at) < 0.8,
                    "{:?} to {:?}",
                    last.at,
                    now.at
                );
                assert!((now.turn - last.turn).abs() < 0.12);
            }
            last = Some(now);
        }
    }

    #[test]
    fn a_seat_only_has_its_own_goods_on_land_it_knows() {
        let sight = Sight::read(
            r#"{"format":5,"seat":1,"size":[3,1],"tiles":[["Plains",true,0],["Plains",true,0],null]}"#,
        )
        .unwrap();
        let row = |path: &str, load: i32| format!(r#"{{"path":{path},"load":{load},"era":0}}"#);
        let read = |seat: u8, row: String| read(&format!("[{seat},[{row}]]"), &sight);
        assert_eq!(read(1, row("[0,1]", 3)).unwrap()[0].path, [0, 1]);
        for (seat, bad) in [
            (0, row("[0,1]", 3)),
            (1, row("[0,1]", 0)),
            (1, row("[1,2]", 3)),
            (1, row("[0]", 3)),
            (1, row("[0,0]", 3)),
        ] {
            assert!(read(seat, bad.clone()).is_err(), "{bad}");
        }
    }
}
