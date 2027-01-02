//! Which solid town stands for a city: by its owner's age and the city's size. No people has buildings of its own.
//! Every pack holds the lots a city is laid out from (`plan.rs`), and the pieces of its Walls.
use super::plan::{Kind, Lot};

/// The first population of each size, as on the 2D map (`cityTier` in `app/src/map/cityArt.ts`).
pub(super) const SIZES: [u32; 4] = [1, 4, 8, 13];

pub const MEDIEVAL: usize = 2;
const INDUSTRIAL: usize = 4;

/// The look of each age, Ancient first, then of each size, smallest first. A late age has one for every size: its streets hold
/// more and higher buildings in a larger city. The older towns were each made from a painting. There size is read off the
/// board, so a town still to be made has one of its own size in its place, of the nearest age, and never a larger one.
const LOOKS: [[&str; 4]; 9] = [
    ["ancient"; 4],
    [
        "ancient-town",
        "ancient-town",
        "classical-city",
        "classical-city",
    ],
    ["medieval-metropolis"; 4],
    [
        "renaissance-town",
        "renaissance-town",
        "renaissance-city",
        "renaissance-city",
    ],
    ["machine"; 4],
    ["machine"; 4],
    ["world-war"; 4],
    ["modern"; 4],
    ["future"; 4],
];

/// The pack to draw for a city. `age` counts from 0, and one past the last is the last.
pub fn look(age: usize, population: u32) -> &'static str {
    LOOKS[age.min(LOOKS.len() - 1)][size(population)]
}

/// How large the houses of a look stand, against [`super::plan`]'s ordinary house. An Ancient town shows a few houses that tell its
/// age, not a map of all it had (`docs/design/decisions/2026-12/31-3d-fewer-larger-houses.md`). One number for villages and
/// cities, so that no house shrinks as its town grows.
pub fn houses(look: &str) -> f32 {
    if matches!(
        look.trim_start_matches("town-"),
        "ancient" | "classical-city" | "medieval-metropolis"
    ) {
        1.5
    } else {
        1.
    }
}

pub fn size(population: u32) -> usize {
    SIZES
        .iter()
        .rposition(|&from| population >= from)
        .unwrap_or(0)
}

/// The furthest a city goes from the middle of its hex: the smallest stays well inside, the largest goes past every side. Walls
/// go round the houses, so they take a little more. Past [`MOST`] a city would meet the roads and the pieces of the hexes round
/// it.
pub fn reach(age: usize, population: u32, walled: bool) -> f32 {
    let era = [0, 0, 0, 0, 1, 1, 2, 3, 4][age.min(8)];
    REACH[era][size(population)][usize::from(walled)]
}

/// That by age: up to the Renaissance, the Industrial and Machine Ages the Electronic Age, the Modern and the
/// Future. The page keeps the same table (`TOWN_REACH` in app/src/map/tableMarks.ts).
const REACH: [[[f32; 2]; 4]; 5] = [
    [[22., 29.], [28., 35.], [38., 44.], [47., 51.]],
    [[22., 29.], [28., 35.], [38., 44.], [49., 53.]],
    [[22., 29.], [28., 35.], [40., 46.], [51., 55.]],
    [[22., 29.], [28., 35.], [41., 47.], [54., 57.]],
    [[22., 29.], [28., 35.], [42., 48.], [57., 60.]],
];

/// The furthest any city goes.
pub const MOST: f32 = 60.;

/// How large the Walls of a city stand against their models: they keep their proportion to its houses.
pub fn walls(look: &str) -> f32 {
    1.1 * houses(look)
}

/// Where that pack lies, under the board's own folder.
pub fn pack(look: &str) -> String {
    format!("town-{look}")
}

/// The hex side of a walled town's one gate when no road reaches it: front right, nearest to the paintings' gates.
pub(super) const FRONT: usize = 1;

/// The sides where a ring is open: where a road comes in, or the front.
fn gates(roads: u8) -> u8 {
    match roads & 63 {
        0 => 1 << FRONT,
        roads => roads,
    }
}

/// Whether the town's own Walls stand. `walls` is what the host sends:
/// 0 no ring; 1 to 4 Walls; 5 Walls being built; 6 to 8 the Walls of Constantinople at stage 1 to 3 of their building, with
/// no Walls behind them; 9 the Walls of Constantinople; 10 to 12 their three stages again, in front of standing Walls.
pub fn walled(walls: u8) -> bool {
    matches!(walls, 1..=4 | 10..)
}

/// The lots a city of this age and size has, as places in its pack's list: those of `town`, and those that a city of the same
/// look has only in some ages: where two ages share it, `early` in the first and `late` in the second. An Industrial city has no
/// gasworks yet. Two sizes share each look, and its edge tells
/// them apart: `less` at the smaller (gardens, and small houses), `more` at the larger (close houses there instead, and in a
/// city a second landmark).
pub fn chosen(lots: &[Lot], age: usize, population: u32) -> Vec<usize> {
    let swap = if age == 1 || age > INDUSTRIAL {
        "late"
    } else {
        "early"
    };
    let edge = ["less", "more"][size(population) % 2];
    // A late city has one of the landmarks for its size.
    let peak = format!("peak-{}", size(population));
    (0..lots.len())
        .filter(|&k| ["town", swap, edge].contains(&lots[k].part.as_str()))
        .filter(|&k| lots[k].kind != Some(Kind::Peak) || lots[k].model.starts_with(&peak))
        // The smallest Ancient town has no temple yet.
        .filter(|&k| size(population) > 0 || lots[k].model != "temple")
        .collect()
}

/// The models of a town's own Walls and the side each stands on, counted from the east clockwise: a `wall`, or a `gate`
/// where a road comes in.
///
/// `roads` is what `update_roads` was told of the city's hex: a bit for each side, from the east clockwise, and only what the
/// seat knows. (A city's own `approaches` stay 0 while it has no walls.)
pub fn ring(walls: u8, roads: u8) -> impl Iterator<Item = (&'static str, usize)> {
    let sides = if walled(walls) { 0..6 } else { 0..0 };
    sides.map(move |side| {
        let gate = gates(roads) >> side & 1 == 1;
        (if gate { "gate" } else { "wall" }, side)
    })
}

/// The beaten earth or paving under a town, for ground.wgsl's `worn`: lower is paler, and from 230 it is paved.
pub fn ground(age: usize) -> u8 {
    [125, 80, 100, 70, 150, 170, 236, 242, 248][age.min(8)]
}

/// Pick separated houses on either flank and at the back, away from the gate where the garrison stands.
/// Use the same positions and scale as the houses. Damage changes never move the first fire.
pub fn roofs(
    houses: &[(&str, super::plan::Place)],
    lots: &[Lot],
    scale: f32,
    ground: &dyn Fn([f32; 2]) -> f32,
) -> Vec<[f32; 3]> {
    let candidates = houses.iter().filter_map(|(_, p)| {
        let [a, b, z] = lots[p.lot].roof?;
        let scale = scale * p.large;
        let [x, y] = p.over([a, b], scale);
        Some(([x, y, z * scale], p))
    });
    let mut roofs = Vec::new();
    for [a, b] in [[-17., -2.], [17., -2.], [0., -13.]] {
        let apart = |&[x, y, _]: &[f32; 3]| {
            roofs
                .iter()
                .all(|&[u, v, _]: &[f32; 3]| (x - u).hypot(y - v) > 7.)
        };
        let distance = |&[x, y, _]: &[f32; 3]| (x - a).hypot(y - b);
        if let Some(([x, y, z], place)) = candidates
            .clone()
            .filter(|(at, _)| apart(at))
            .min_by(|p, q| distance(&p.0).total_cmp(&distance(&q.0)))
        {
            roofs.push([x, y, z + place.foot(ground)]);
        }
    }
    roofs
}

/// Smoke alone, then one to three burning roofs. The same slice feeds the soot, light and rising plumes.
pub fn damaged(roofs: &[[f32; 3]], burnt: u8) -> &[[f32; 3]] {
    let count = [0, 1, 1, 2, 3][usize::from(burnt.min(4))];
    &roofs[..count.min(roofs.len())]
}

/// The shader gets five bits east and four south per roof, within the town's hex.
pub fn fires(roofs: &[[f32; 3]], burnt: u8) -> [u16; 2] {
    if roofs.is_empty() {
        return [0; 2];
    }
    let mut all = if burnt == 1 {
        1
    } else {
        roofs.len() as u32 + 1
    };
    for (i, &[x, y, _]) in roofs.iter().enumerate() {
        let pack = |v: f32, max: f32| ((v / 60. + 0.5).clamp(0., 1.) * max).round() as u32;
        all |= (pack(x, 31.) | pack(y, 15.) << 5) << (3 + 9 * i);
    }
    [all as u16, (all >> 16) as u16]
}

/// The pack with the rings that no town has as its own.
pub const WORKS: &str = "town-walls";

/// The models from `WORKS` round a city, by side as in [`ring`]. None unless something is being built, or the
/// Walls of Constantinople stand.
pub fn works(age: usize, walls: u8, roads: u8) -> impl Iterator<Item = (&'static str, usize)> {
    /// Building starts at the first two and is furthest on at the third, so that no two sides beside each other match.
    const BEGUN: [&str; 4] = ["begun-a", "begun-b", "begun-c", "begun-gate"];
    const POURED: [&str; 4] = ["poured-a", "poured-b", "poured-c", "poured-gate"];
    let begun = if age < INDUSTRIAL { BEGUN } else { POURED };
    let outer = match walls {
        6 | 10 => Some(["outer1", "outer1-gate"]),
        7 | 11 => Some(["outer2", "outer2-gate"]),
        8 | 12 => Some(["outer3", "outer3-gate"]),
        9 => Some(["great", "great-gate"]),
        _ => None,
    };
    (0..6)
        .flat_map(move |side| {
            let gate = gates(roads) >> side & 1 == 1;
            let first = match age {
                0 => ["begun-mud", "begun-mud-gate"][usize::from(gate)],
                1 => ["begun-stone", "begun-stone-gate"][usize::from(gate)],
                _ => begun[if gate { 3 } else { side % 3 }],
            };
            [
                matches!(walls, 5..=8).then_some(first),
                outer.map(|o| o[usize::from(gate)]),
            ]
            .map(|name| name.map(|name| (name, side)))
        })
        .flatten()
}

/// Join raised sections and their timber staging to the low courses in the same mesh.
pub fn works_at(
    tile: u32,
    age: usize,
    walls: u8,
    roads: u8,
) -> impl Iterator<Item = (&'static str, usize)> {
    // Each pattern has three or four scaffolds. The road opening falls between
    // the two possible positions on each stretch, so it never displaces one.
    let layout = (crate::noise::rnd(tile as i64, 0, 5060) * 48.) as usize;
    let pattern = [0b010101, 0b011011, 0b100101, 0b101110][layout % 4];
    let staging = if age == 0 {
        ["scaffold-mud-b", "scaffold-mud-c"]
    } else {
        ["scaffold-stone-b", "scaffold-stone-c"]
    };
    let sides = (0..6).filter_map(move |side| {
        let k = (side + layout / 4) % 6;
        (age < 2 && matches!(walls, 5..=8) && pattern >> k & 1 != 0)
            .then_some((staging[(k + layout / 24) % 2], side))
    });
    works(age, walls, roads).chain(sides)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_and_fire_share_the_roofs_that_turn_black() {
        let roofs = [[-13., 2., 4.], [15., -4., 3.], [3., -17., 5.]];
        for (burnt, count) in [(0, 0), (1, 1), (2, 1), (3, 2), (4, 3)] {
            let places = damaged(&roofs, burnt);
            assert_eq!(places.len(), count);
            let [low, high] = fires(places, burnt).map(u32::from);
            let all = low | high << 16;
            assert_eq!(all & 7, u32::from(burnt));
            for (i, &[x, y, _]) in places.iter().enumerate() {
                let one = all >> (3 + 9 * i);
                assert!(((one & 31) as f32 / 31. * 60. - 30. - x).abs() < 1.);
                assert!(((one >> 5 & 15) as f32 / 15. * 60. - 30. - y).abs() <= 2.);
            }
        }
        assert_eq!(fires(&[], 4), [0; 2]);
        assert_eq!(fires(&roofs[..1], 4), fires(&roofs[..1], 2));
    }

    #[test]
    fn the_hamlets_trees_are_not_roofs() {
        let lots = crate::board::plan::lots(&read(&pack(look(0, 1)))).unwrap();
        assert!(lots.iter().filter(|lot| lot.roof.is_some()).count() >= 3);
        assert!(lots.iter().any(|lot| lot.roof.is_none()));
    }

    #[test]
    fn a_small_town_never_shows_as_a_city() {
        let large = ["-city", "-metropolis"];
        for age in 0..4 {
            if age == MEDIEVAL {
                // All sizes share one pack. Check the buildings that actually stand.
                use crate::board::plan::{self, Room, Site};
                let name = look(age, 1);
                let lots = plan::lots(&read(&pack(name))).unwrap();
                let buildings = |people| {
                    let site = Site {
                        tile: 6,
                        roads: 0,
                        walls: None,
                        scale: plan::scale(&lots, houses(name)),
                        room: Room {
                            reach: reach(age, people, false),
                            shut: 0,
                            dry: &|_| f32::MAX,
                        },
                    };
                    plan::medieval::plan(&lots, &site, size(people))
                        .places
                        .len()
                };
                let city = buildings(8);
                for population in 0..8 {
                    assert_eq!(look(age, population), name);
                    assert!(buildings(population) < city);
                }
                continue;
            }
            for population in 0..8 {
                let look = look(age, population);
                assert!(
                    !large.iter().any(|end| look.ends_with(end)),
                    "age {age}, population {population}"
                );
            }
        }
    }

    #[test]
    fn a_city_changes_size_where_the_2d_map_does() {
        let sizes = [0, 3, 4, 7, 8, 12, 13, 30].map(size);
        assert_eq!(sizes, [0, 0, 1, 1, 2, 2, 3, 3]);
        assert!((0..9).all(|age| {
            SIZES
                .map(|p| reach(age, p, false))
                .is_sorted_by(|a, b| a < b)
        }));
    }

    #[test]
    fn every_road_gets_a_gate() {
        for walls in 0..=12 {
            let own = [1, 2, 3, 4, 10, 11, 12].contains(&walls);
            for roads in 0..64u8 {
                let all: Vec<_> = ring(walls, roads).collect();
                assert_eq!(all.len(), if own { 6 } else { 0 });
                let round: Vec<_> = works(0, walls, roads).collect();
                assert_eq!(
                    round.len(),
                    [0, 6, 12, 6][match walls {
                        0..=4 => 0,
                        5 => 1,
                        6..=8 => 2,
                        _ => 3,
                    }]
                );
                for side in 0..6 {
                    let road = roads >> side & 1 == 1 || walls > 0 && roads == 0 && side == FRONT;
                    assert_eq!(all.contains(&("gate", side)), own && road);
                    assert_eq!(all.contains(&("wall", side)), own && !road);
                    for (name, _) in round.iter().filter(|(_, s)| *s == side) {
                        assert_eq!(name.ends_with("-gate"), road, "{name}");
                    }
                }
            }
        }
    }

    #[test]
    fn roads_leave_scaffolds_in_place_and_the_opening_clear() {
        let pack = read(WORKS);
        for age in 0..2 {
            for tile in 0..48 {
                let staged = |roads| works_at(tile, age, 5, roads).skip(6).collect::<Vec<_>>();
                let fixed = staged(0);
                assert!((3..=4).contains(&fixed.len()));
                for roads in 0..64 {
                    assert_eq!(fixed, staged(roads));
                }
            }
        }
        // Even a triangle whose corners are clear could bridge the road.
        for (name, model) in &pack.models {
            if !matches!(name.as_str(), "begun-mud-gate" | "begun-stone-gate")
                && !name.starts_with("scaffold-")
            {
                continue;
            }
            for level in &model.levels {
                let points =
                    &pack.corners[level.corners.start as usize..level.corners.end as usize];
                let indices =
                    &pack.indices[level.indices.start as usize..level.indices.end as usize];
                for triangle in indices.as_chunks::<3>().0 {
                    let along = |i: u16| {
                        let [x, y, _] = points[usize::from(i)].position;
                        y.atan2(x) * 20.5
                    };
                    let sign = along(triangle[0]).signum();
                    assert!(triangle.iter().all(|&i| along(i) * sign >= 2.19), "{name}");
                }
            }
        }
    }

    #[test]
    fn a_ring_shows_what_stands_and_what_is_being_built() {
        let kinds = |age, walls| {
            let mut kinds: Vec<_> = works(age, walls, 0)
                .map(|(name, _)| name.split('-').next().unwrap())
                .collect();
            kinds.sort();
            kinds.dedup();
            kinds
        };
        assert!((0..=4).all(|walls| kinds(0, walls).is_empty()));
        assert_eq!(kinds(0, 5), ["begun"]);
        assert_eq!(kinds(INDUSTRIAL, 5), ["poured"]);
        assert_eq!(kinds(0, 7), ["begun", "outer2"]);
        assert_eq!(kinds(0, 9), ["great"]);
        assert_eq!(kinds(0, 12), ["outer3"]);
    }

    fn read(name: &str) -> crate::board::pack::Pack {
        crate::board::pack::Pack::read(&crate::board::pack::files(name)).unwrap()
    }

    #[test]
    fn every_town_has_a_pack() {
        for (age, look) in (0..9).flat_map(|age| LOOKS[age].map(|look| (age, look))) {
            let pack = read(&pack(look));
            if look == "classical-city" {
                super::super::plan::classical::check_pack(look, &pack);
                continue;
            }
            // The small Classical towns are alike but for how many houses they have. The late ages build on streets.
            let grows = look != "ancient-town" && age < INDUSTRIAL;
            let lots = crate::board::plan::lots(&pack).unwrap();
            if age >= INDUSTRIAL {
                for size in 0..4 {
                    let own = lots
                        .iter()
                        .filter(|l| l.model.starts_with(&format!("peak-{size}")));
                    assert!(own.count() > 1, "{look} {size}");
                }
                continue;
            }
            for edge in ["less", "more"] {
                assert_eq!(lots.iter().any(|l| l.part == edge), grows, "{look} {edge}");
            }
            for (roads, population) in (0..64).flat_map(|roads| SIZES.map(|size| (roads, size))) {
                let triangles = |walls: u8, level: usize| -> usize {
                    let own = chosen(&lots, age, population).into_iter();
                    own.map(|k| lots[k].model.as_str())
                        .chain(ring(walls, roads).map(|(name, _)| name))
                        .map(|name| &pack.models[name].levels)
                        .map(|levels| levels[level.min(levels.len() - 1)].indices.len() / 3)
                        .sum()
                };
                let open = [0, 1].map(|level| triangles(0, level));
                assert!(open[0] <= 12_300 && open[1] <= 3700, "{look} {open:?}");
                let ring = [0, 1].map(|level| triangles(1, level) - open[level]);
                assert!(ring[0] <= 3750 && ring[1] <= 900, "{look} {ring:?}");
            }
        }
    }

    /// Few cities build Walls at once, and one city in a game can have the Walls of Constantinople, so these rings may
    /// cost a little more than a town's own.
    #[test]
    fn a_ring_being_built_is_low() {
        let pack = read(WORKS);
        for (age, walls, roads) in (0..9)
            .flat_map(|age| (0..=12).flat_map(move |walls| (0..64).map(move |r| (age, walls, r))))
        {
            let ring: Vec<_> = works_at(0, age, walls, roads)
                .map(|(name, _)| &pack.models[name])
                .collect();
            let [near, far] = [0, 1]
                .map(|l| -> usize { ring.iter().map(|m| m.levels[l].indices.len() / 3).sum() });
            assert!(near <= 5000 && far <= 2400, "{walls} {near} {far}");
        }
        let high = |name: &str| pack.models[name].high;
        // The Walls of Constantinople stand out by their two lines and many towers, not by height.
        let own = LOOKS
            .concat()
            .into_iter()
            .map(|look| read(&super::pack(look)).models["wall"].high);
        assert!(own.into_iter().all(|own| high("great") <= own));
        for (name, model) in &pack.models {
            let begun = name.starts_with("begun") || name.starts_with("poured");
            assert!(!begun || model.high < 0.55 * high("great"), "{name}");
        }
    }
}
