//! The ground an early town has worn bare where no street runs: the path to its temple and the court before that, the way in from
//! its gate, and the yards between its houses inside Walls. Nothing here moves a house.
use super::village::way;
use super::*;
use crate::board::towns;

/// Half as wide as a path.
pub const PATH: f32 = 0.95;
/// A temple this near the next houses has no grass between them and itself.
const NEAR: f32 = 7.5;
/// How dark a path and the court are kept (`towns::ground`). In an early town ground.wgsl shows all below 56 as a path, whole, and all
/// over 87 as the ground beside it. The step from one to the other is wider than a path, since the map has a point only every 1.8 units.
const WALKED: f32 = 20.;
const COURT: f32 = 66.;
/// How far from houses and paths a yard begins.
const EMPTY: f32 = 3.1;

/// A temple and the ground before it.
#[derive(Clone, Debug, PartialEq)]
struct Court {
    temple: Place,
    ground: Place,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Worn {
    tracks: Vec<Vec<[f32; 2]>>,
    courts: Vec<Court>,
}

impl Worn {
    /// How far a place lies from the nearest path, and from the nearest court, less than 0 on it.
    fn off(&self, at: [f32; 2]) -> [f32; 2] {
        let track = self.tracks.iter().map(|t| from_way(at, t) - PATH);
        let court = self.courts.iter().map(|c| {
            let [x, y] = c.ground.outside(at);
            x.hypot(y) - 0.8
        });
        [
            track.fold(f32::MAX, f32::min),
            court.fold(f32::MAX, f32::min),
        ]
    }

    /// Whether what fills the gaps between the houses may stand there.
    pub fn free(&self, at: [f32; 2]) -> bool {
        let [track, court] = self.off(at);
        track > 0. && court > 0.
    }
}

impl Plan {
    /// How far a place lies from the ground that is worn bare round a temple, up to the nearest houses.
    fn round_temple(&self, at: [f32; 2]) -> f32 {
        let own = self.worn.courts.iter().map(|c| {
            let near = c.temple.distance(at);
            if near > NEAR {
                return f32::MAX;
            }
            let others = self.places.iter().filter(|p| p.at != c.temple.at);
            let house = others.map(|p| p.distance(at)).fold(f32::MAX, f32::min);
            near + house - NEAR
        });
        own.fold(f32::MAX, f32::min)
    }

    /// How far a place lies from all of it.
    pub(super) fn off_worn(&self, at: [f32; 2]) -> f32 {
        let [track, court] = self.worn.off(at);
        track.min(court).min(self.round_temple(at))
    }

    /// How dark the ground is there, if it is `dark` round about: paler on a path and before a temple.
    pub(super) fn shade(&self, dark: f32, at: [f32; 2]) -> f32 {
        let [track, court] = self.worn.off(at);
        let dark = COURT + (dark - COURT) * smooth(-0.6, 1.2, court);
        walked(dark, track)
    }

    /// The ground of an early town inside Walls, as `works::yard` keeps that of any other: the lanes between its houses show as paths, and
    /// beside the houses it is darker than their roofs.
    pub fn walled_ground(&self, walls: &Walls, dark: u8, at: [f32; 2]) -> [f32; 4] {
        let out = walls.outside(at);
        let mut shade = f32::from(dark);
        if out < 0. {
            shade += (165. - shade) * (1. - smooth(0.6, 3., self.houses(at)));
            let lanes = self.lanes.iter().map(|l| from_way(at, l));
            let lane = lanes.fold(f32::MAX, f32::min) - PATH;
            shade = self.shade(walked(shade, lane), at);
        }
        let paved = 255. * self.paved(at);
        [self.distance(at), shade, out.abs() * 25., paved]
    }
}

/// How dark the ground is so far from a path, less than 0 on it, if it is `dark` round about.
pub(super) fn walked(dark: f32, off: f32) -> f32 {
    WALKED + (dark - WALKED) * smooth(-1.4, 1.8, off)
}

/// The least costly path from a place, first a little way along `dir` or to either side of that, to one of these: short, and through
/// no house. None where there is no way round them.
fn path(
    from: [f32; 2],
    dir: [f32; 2],
    goals: &[[f32; 2]],
    places: &[Place],
) -> Option<Vec<[f32; 2]>> {
    let mut best = (f32::MAX, None);
    for (aside, step) in [(0., 2.5), (0.6, 2.2), (-0.6, 2.2), (1.2, 2.), (-1.2, 2.)] {
        let [x, y] = turned(dir, aside);
        let first = [from[0] + step * x, from[1] + step * y];
        for goal in goals {
            let [dx, dy] = [goal[0] - first[0], goal[1] - first[1]];
            let long = dx.hypot(dy);
            for bend in [0., -2.5, 2.5, -5., 5., -8., 8., -12., 12.] {
                let mut cost = long + 0.5 * f32::abs(bend) + 2. * f32::abs(aside);
                if cost >= best.0 || long < 0.1 {
                    continue;
                }
                let middle = [0.5 * dx - bend * dy / long, 0.5 * dy + bend * dx / long];
                let middle = [first[0] + middle[0], first[1] + middle[1]];
                let own = way(&[from, first, middle, *goal]);
                for at in own.iter().skip(3) {
                    let off = places.iter().map(|p| p.distance(*at));
                    let off = off.fold(f32::MAX, f32::min);
                    // Close by the walls if it must, but never through them.
                    cost += match off {
                        ..0.1 => f32::MAX,
                        ..1.2 => 7.,
                        _ => 0.,
                    };
                    if cost >= best.0 {
                        break;
                    }
                }
                if cost < best.0 {
                    best = (cost, Some(own));
                }
            }
        }
    }
    best.1
}

/// A point so far before the middle of a temple. Its stair is at its front.
fn before(temple: &Place, far: f32) -> [f32; 2] {
    let [x, y] = turned([0., far], temple.turn);
    [temple.at[0] + x, temple.at[1] + y]
}

/// The path from a temple's stair to one of these, if houses leave it a way.
pub(super) fn from_temple(
    temple: &Place,
    goals: &[[f32; 2]],
    places: &[Place],
) -> Option<Vec<[f32; 2]>> {
    let dir = turned([0., 1.], temple.turn);
    path(before(temple, temple.half[1]), dir, goals, places)
}

/// Wear the paths into a town and, inside its Walls, set out yards where no house stands.
pub fn wear(plan: &mut Plan, lots: &[Lot], site: &Site) {
    let middle = square(site.tile);
    let inside = |at: &[f32; 2]| plan.walls.as_ref().is_none_or(|w| w.outside(*at) < -2.);
    let roads = (0..6).filter(|e| site.roads >> e & 1 == 1);
    let roads = roads.flat_map(|e| way(&road(middle, e)).into_iter().step_by(2));
    let lanes = plan.lanes.iter().flat_map(|l| l.iter().step_by(3).copied());
    let goals: Vec<_> = roads.chain(lanes).chain([middle]).filter(inside).collect();
    let mut worn = Worn::default();
    let temple = plan
        .places
        .iter()
        .find(|p| lots[p.lot].model == "temple")
        .copied();
    if let Some(temple) = temple {
        let half = [temple.half[0] + 0.7, temple.half[1] + 1.9];
        let ground = Place::new(temple.lot, before(&temple, 1.4), temple.turn, half);
        worn.courts.push(Court { temple, ground });
        (worn.tracks).extend(from_temple(&temple, &goals, &plan.places));
    }
    if let Some(walls) = &plan.walls
        && site.roads == 0
    {
        // With no road there is still a gate, and people come in by it.
        let (sin, cos) = (towns::FRONT as f32 * FRAC_PI_3).sin_cos();
        let steps = (0..120).map(|k| [0.5 * k as f32 * cos, 0.5 * k as f32 * sin]);
        if let Some(gate) = steps.take_while(|&at| walls.outside(at) < 0.).last() {
            let far = |at: &[f32; 2]| (at[0] - gate[0]).hypot(at[1] - gate[1]) > 6.;
            let goals: Vec<_> = goals.iter().copied().filter(far).collect();
            worn.tracks
                .extend(path(gate, [-cos, -sin], &goals, &plan.places));
        }
    }
    worn.tracks.retain(|t| t.len() > 1);
    plan.worn = worn;
    if plan.walls.is_some() {
        yards(plan, lots, site);
    }
}

/// Pens, plots and trees on the empty ground inside Walls, each where it has room for itself.
fn yards(plan: &mut Plan, lots: &[Lot], site: &Site) {
    let Some(walls) = plan.walls.clone() else {
        return;
    };
    let dice = |salt: i64, n: usize| rnd(site.tile as i64, n as i64, 2500 + salt) as f32;
    let named = |names: &[&str]| -> Vec<usize> {
        let named = |l: &usize| names.iter().any(|n| lots[*l].model.starts_with(n));
        (0..lots.len())
            .filter(|l| !lots[*l].house)
            .filter(named)
            .collect()
    };
    let (beds, trees) = (named(&["pen", "plot"]), named(&["olive", "date"]));
    if beds.is_empty() || trees.is_empty() {
        return;
    }
    let far = walls
        .towers()
        .iter()
        .map(|[x, y]| x.hypot(*y))
        .fold(0., f32::max);
    let ways: Vec<_> = (0..6)
        .filter(|e| site.roads >> e & 1 == 1)
        .map(|e| road(square(site.tile), e))
        .collect();
    let off_ways = |plan: &Plan, at: [f32; 2]| {
        let lanes = plan.lanes.iter().map(|l| from_way(at, l) - PATH);
        let roads = ways.iter().map(|w| from_way(at, w) - ROAD);
        lanes
            .chain(roads)
            .fold(f32::MAX, f32::min)
            .min(plan.off_worn(at))
    };
    let stand = |plan: &mut Plan, lot: usize, at: [f32; 2], turn: f32, large: f32| {
        let half = lots[lot].half.map(|h| h * site.scale * large);
        let new = Place {
            large,
            ..Place::new(lot, at, turn, half)
        };
        let open = walls.holds(at)
            && new
                .corners(0.)
                .iter()
                .all(|&c| walls.holds(c) && off_ways(plan, c) > 0.2)
            && off_ways(plan, at) > 0.2
            && !plan.places.iter().any(|p| p.meets(&new, 0.5));
        if open {
            plan.places.push(new);
        }
        open
    };
    for k in 0..220 {
        let (a, out) = (dice(0, k) * TAU, far * dice(1, k).sqrt());
        let at = [out * a.cos(), out * a.sin()];
        if walls.outside(at) > -4. || plan.houses(at).min(off_ways(plan, at)) < EMPTY {
            continue;
        }
        let bed = *pick(&beds, dice(2, k));
        let turn = 0.5 * (dice(3, k) - 0.5) + if dice(4, k) < 0.3 { 0.5 * PI } else { 0. };
        if !stand(plan, bed, at, turn, 1. + 0.2 * dice(5, k)) {
            continue;
        }
        // A tree or two at its corners.
        for t in 0..2 {
            let n = 10 * k + t;
            let (b, long) = (dice(6, n) * TAU, 3.4 + 1.2 * dice(7, n));
            let beside = [at[0] + long * b.cos(), at[1] + long * b.sin()];
            let tree = *pick(&trees, dice(8, n));
            stand(
                plan,
                tree,
                beside,
                dice(9, n) * TAU,
                1.4 + 0.6 * dice(10, n),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::pack::{self, Pack};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    /// Large Ancient towns on open ground, with and without roads and Walls.
    fn each(check: impl Fn(&[Lot], &Plan, &Site, &str)) {
        let lots = lots(&Pack::read(&pack::files("town-ancient")).unwrap()).unwrap();
        let open = |_: [f32; 2]| f32::MAX;
        for tile in [3, 39, 43, 77, 99, 512] {
            for (people, walls, roads) in [
                (8, false, 0),
                (13, false, 0b1001),
                (10, true, 0),
                (20, true, 0b10),
            ] {
                let site = Site {
                    tile,
                    scale: scale(&lots, towns::houses("ancient")),
                    roads,
                    walls: walls.then_some(towns::walls("ancient")),
                    room: Room {
                        reach: towns::reach(0, people, walls),
                        shut: 0,
                        dry: &open,
                    },
                };
                let plan = village::plan(&lots, people as u8, towns::ground(0), &site);
                check(
                    &lots,
                    &plan,
                    &site,
                    &format!("{tile}, {people} people, Walls {walls}, roads {roads:b}"),
                );
            }
        }
    }

    #[test]
    fn a_path_leads_from_the_temple_and_the_gate_into_the_town_and_through_no_house() {
        let (want, have) = (AtomicUsize::new(0), AtomicUsize::new(0));
        each(|lots, plan, site, name| {
            let temple = plan.places.iter().any(|p| lots[p.lot].model == "temple");
            assert!(temple, "{name}: no temple");
            let gate = plan.walls.is_some() && site.roads == 0;
            want.fetch_add(1 + usize::from(gate), Relaxed);
            have.fetch_add(plan.worn.tracks.len(), Relaxed);
            if plan.worn.tracks.len() < 1 + usize::from(gate) {
                println!("{name}: a path is missing");
            }
            let middle = square(site.tile);
            let roads = (0..6).filter(|e| site.roads >> e & 1 == 1);
            let roads = roads.map(|e| road(middle, e).to_vec());
            let ways: Vec<_> = plan.lanes.iter().cloned().chain(roads).collect();
            for track in &plan.worn.tracks {
                let end = *track.last().unwrap();
                let off = ways.iter().map(|w| from_way(end, w));
                let off = off.fold(f32::MAX, f32::min);
                let off = off.min((end[0] - middle[0]).hypot(end[1] - middle[1]));
                assert!(off < 1.5, "{name}: a path ends {off} from the next");
                for &at in &track[3..] {
                    let hit =
                        (plan.places.iter()).find(|p| lots[p.lot].house && p.distance(at) <= 0.);
                    assert!(hit.is_none(), "{name}: a path at {at:?} through {hit:?}");
                }
            }
        });
        // Houses may leave no way round them, but that is rare.
        let (want, have) = (want.into_inner(), have.into_inner());
        assert!(have * 20 >= want * 19, "{have} of {want} paths");
    }

    #[test]
    fn nothing_grows_on_worn_ground_or_outside_the_walls() {
        each(|lots, plan, _, name| {
            let Some(walls) = &plan.walls else { return };
            for p in plan.places.iter().filter(|p| !lots[p.lot].house) {
                assert!(walls.holds(p.at), "{name}: {} outside", lots[p.lot].model);
                let [track, _] = plan.worn.off(p.at);
                assert!(
                    lots[p.lot].model == "temple" || track > 0.,
                    "{name}: {} on a path",
                    lots[p.lot].model
                );
            }
        });
    }
}
