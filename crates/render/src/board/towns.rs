//! Which solid town stands for a city: by its owner's age and the city's size. No people has buildings of its own.
//! Every pack holds the pieces a city is put together from by its walls and the roads the seat knows: see `pieces`.

/// The first population of each size, as on the 2D map (`cityTier` in `app/src/map/cityArt.ts`).
pub(super) const SIZES: [u32; 4] = [1, 4, 8, 13];

const INDUSTRIAL: usize = 4;

/// The painting each solid town was made from, by age (Ancient first), then size (smallest first). Size is read off the
/// board, so a town still to be made has one of its own size in its place, of the nearest age, and never a larger one.
const LOOKS: [[&str; 4]; 9] = {
    let mut looks = [[
        "modern-town",
        "modern-town",
        "contemporary-city",
        "contemporary-city",
    ]; 9];
    looks[0] = [
        "ancient-hamlet",
        "ancient-town",
        "classical-city",
        "classical-city",
    ];
    looks[1] = looks[0];
    looks[2] = [
        "medieval-town",
        "medieval-town",
        "medieval-metropolis",
        "medieval-metropolis",
    ];
    looks[3] = [
        "renaissance-town",
        "renaissance-town",
        "renaissance-city",
        "renaissance-city",
    ];
    looks[INDUSTRIAL] = [
        "machine-town",
        "machine-town",
        "machine-city",
        "machine-city",
    ];
    looks[INDUSTRIAL + 1] = looks[INDUSTRIAL];
    looks[INDUSTRIAL + 2] = ["modern-town", "modern-town", "modern-city", "modern-city"];
    looks
};

/// The pack to draw for a city. `age` counts from 0, and one past the last is the last.
pub fn look(age: usize, population: u32) -> &'static str {
    LOOKS[age.min(LOOKS.len() - 1)][size(population)]
}

fn size(population: u32) -> usize {
    SIZES
        .iter()
        .rposition(|&from| population >= from)
        .unwrap_or(0)
}

/// How large a city stands: the smallest about as its models are made, the largest close to the sides of its hex. Its
/// Walls grow with its houses.
pub fn scale(population: u32) -> f32 {
    [0.9, 1.05, 1.19, 1.32][size(population)]
}

/// Where that pack lies, under the board's own folder.
pub fn pack(look: &str) -> String {
    format!("town-{look}")
}

/// The hex side of a walled town's one gate when no road reaches it: front right, nearest to the paintings' gates.
const FRONT: usize = 1;
const SIDES: [&str; 6] = ["side0", "side1", "side2", "side3", "side4", "side5"];
const ROADS: [&str; 6] = ["road0", "road1", "road2", "road3", "road4", "road5"];

/// The sides where a ring is open: where a road comes in, or the front.
fn gates(roads: u8) -> u8 {
    match roads & 63 {
        0 => 1 << FRONT,
        roads => roads,
    }
}

fn turn(side: usize) -> f32 {
    side as f32 * std::f32::consts::FRAC_PI_3
}

/// Whether the town's own Walls stand. `walls` is what the host sends:
/// 0 no ring; 1 to 4 Walls; 5 Walls being built; 6 to 8 the Walls of Constantinople at stage 1 to 3 of their building, with
/// no Walls behind them; 9 the Walls of Constantinople; 10 to 12 their three stages again, in front of standing Walls.
fn walled(walls: u8) -> bool {
    matches!(walls, 1..=4 | 10..)
}

/// The models that make up a city, and how far each turns, in radians clockwise from above.
///
/// `roads` is what `update_roads` was told of the city's hex: a bit for each side, from the east clockwise, and only
/// what the seat knows. (A city's own `approaches` stay 0 while it has no walls.) The houses and trees are `town`. Each sixth of the ground is `side0` to `side5`, or `road0` to `road5` where a road comes in: a way paved
/// from the hex side to the square. These stand as they are. Round a walled town goes one `wall` a side, or `gate`
/// where a road comes in, made for the east side and turned 60 degrees for each side after it. `works` adds the other rings.
///
/// Buildings that a city of the same look has only in some ages are a piece too: `early` in the Industrial Age, `late`
/// after it. Two sizes share each look, and its edge tells them apart: `less` at the smaller (gardens, and small houses),
/// `more` at the larger (close houses there instead, and in a city a second landmark). What a pack lacks isn't drawn.
pub fn pieces(
    age: usize,
    population: u32,
    walls: u8,
    roads: u8,
) -> impl Iterator<Item = (&'static str, f32)> {
    let ways = if walls == 0 { roads } else { gates(roads) };
    let sixth = move |side: usize| {
        let road = ways >> side & 1 == 1;
        let ground = if road { ROADS } else { SIDES }[side];
        let wall = if road { "gate" } else { "wall" };
        [
            Some((ground, 0.)),
            walled(walls).then_some((wall, turn(side))),
        ]
    };
    let swap = if age > INDUSTRIAL { "late" } else { "early" };
    let edge = ["less", "more"][size(population) % 2];
    [("town", 0.), (swap, 0.), (edge, 0.)]
        .into_iter()
        .chain((0..6).flat_map(sixth).flatten())
}

/// How wide, east and south, a town's fires lie apart, as on the 2D map.
#[cfg(test)]
const FIRE: [f32; 2] = [28.8, 16.4];

/// Where a city burns, for the shader to blacken what stands there: how far it has burnt, then up to three places, in the
/// page's own order and by its own dice, so that its flames and smoke rise from the black roofs.
pub fn fires(id: u32, burnt: u8) -> [u16; 2] {
    if burnt == 0 {
        return [0; 2];
    }
    let dice = |i: u32| {
        let seed = id.wrapping_mul(97).wrapping_add(5);
        let x = seed
            .wrapping_mul(374_761_393)
            .wrapping_add(i.wrapping_mul(668_265_263)) as i32;
        let x = (x ^ (x as u32 >> 13) as i32).wrapping_mul(1_274_126_177);
        f64::from((x ^ (x as u32 >> 16) as i32) as u32) / 4_294_967_296.
    };
    let all = (0..3).fold(u32::from(burnt.min(4)), |all, i| {
        let [x, y] = [(dice(i * 7 + 1), 31.), (dice(i * 7 + 2), 15.)]
            .map(|(share, most)| (share * most).round() as u32);
        all | (x | y << 5) << (3 + 9 * i)
    });
    [all as u16, (all >> 16) as u16]
}

/// The pack with the rings that no town has as its own.
pub const WORKS: &str = "town-walls";

/// The models from `WORKS` round a city, turned as the town's own ring is. None unless something is being built, or the
/// Walls of Constantinople stand.
pub fn works(age: usize, walls: u8, roads: u8) -> impl Iterator<Item = (&'static str, f32)> {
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
            let first = begun[if gate { 3 } else { side % 3 }];
            [
                matches!(walls, 5..=8).then_some(first),
                outer.map(|o| o[usize::from(gate)]),
            ]
            .map(|name| name.map(|name| (name, turn(side))))
        })
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Packs are not in Git. Where any town is built, all have to be.
    #[test]
    fn every_city_has_its_pack() {
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/public/map-gpu/board");
        let there = |look: &str| built.join(pack(look)).join("manifest.json").is_file();
        if !LOOKS.concat().iter().any(|look| there(look)) {
            return;
        }
        for look in LOOKS.concat() {
            assert!(there(look), "{look} has no pack");
        }
        assert!(built.join(WORKS).join("manifest.json").is_file());
    }

    /// Worked out with the page's `rnd`.
    #[test]
    fn a_town_is_black_where_the_page_draws_its_fires() {
        let page = [
            (14, [[20, 9], [15, 7], [23, 10]]),
            (203, [[23, 13], [6, 8], [22, 14]]),
        ];
        for (id, spots) in page {
            let [low, high] = fires(id, 4).map(u32::from);
            let all = low | high << 16;
            assert_eq!(all & 7, 4);
            for (i, [x, y]) in spots.into_iter().enumerate() {
                let one = all >> (3 + 9 * i);
                assert_eq!([one & 31, one >> 5 & 15], [x, y], "city {id}, fire {i}");
            }
        }
        assert_eq!(fires(14, 0), [0; 2]);
        let shader = include_str!("models.wgsl");
        let [x, y] = FIRE;
        assert!(shader.contains(&format!("const FIRE = vec2f({x},{y});")));
    }

    #[test]
    fn a_small_town_never_shows_as_a_city() {
        let large = ["-city", "-metropolis"];
        for age in 0..12 {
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
        assert!(SIZES.map(scale).is_sorted_by(|a, b| a < b));
    }

    #[test]
    fn every_road_gets_a_gate_and_a_paved_way() {
        for walls in 0..=12 {
            let own = [1, 2, 3, 4, 10, 11, 12].contains(&walls);
            for roads in 0..64u8 {
                let all: Vec<_> = pieces(0, 1, walls, roads).collect();
                assert_eq!(all.len(), if own { 15 } else { 9 });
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
                    assert_eq!(all.contains(&(ROADS[side], 0.)), road);
                    assert_eq!(all.contains(&(SIDES[side], 0.)), !road);
                    assert_eq!(all.contains(&("gate", turn(side))), own && road);
                    assert_eq!(all.contains(&("wall", turn(side))), own && !road);
                    for (name, _) in round.iter().filter(|(_, t)| *t == turn(side)) {
                        assert_eq!(name.ends_with("-gate"), road, "{name}");
                    }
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

    fn read(folder: &Path) -> Option<crate::board::pack::Pack> {
        let files = std::fs::read_dir(folder)
            .ok()?
            .flatten()
            .map(|f| {
                (
                    f.file_name().into_string().unwrap(),
                    std::fs::read(f.path()).unwrap(),
                )
            })
            .collect();
        Some(crate::board::pack::Pack::read(&files).unwrap())
    }

    /// Packs are not in Git, so this reads the ones built on this machine.
    #[test]
    fn a_built_town_reads_and_stays_inside_its_hex() {
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/public/map-gpu/board");
        for (age, look) in (0..9).flat_map(|age| LOOKS[age].map(|look| (age, look))) {
            let folder = built.join(pack(look));
            let Some(pack) = read(&folder) else {
                continue;
            };
            // The Ancient hamlet and town have a pack each.
            let grows = !look.starts_with("ancient");
            for edge in ["less", "more"] {
                assert_eq!(pack.models.contains_key(edge), grows, "{look} {edge}");
            }
            for (name, model) in &pack.models {
                let reach = scale(SIZES[3]) * model.radius;
                assert!(reach < 36. * 0.866, "{look} {name}");
            }
            for (roads, population) in (0..64).flat_map(|roads| SIZES.map(|size| (roads, size))) {
                let triangles = |walls: u8, level: usize| -> usize {
                    pieces(age, population, walls, roads)
                        .filter_map(|(name, _)| pack.models.get(name))
                        .map(|model| model.levels[level].indices.len() / 3)
                        .sum()
                };
                let open = [0, 1].map(|level| triangles(0, level));
                assert!(open[0] <= 12_300 && open[1] <= 2610, "{look} {open:?}");
                let ring = [0, 1].map(|level| triangles(1, level) - open[level]);
                assert!(ring[0] <= 3750 && ring[1] <= 900, "{look} {ring:?}");
            }
        }
    }

    /// Few cities build Walls at once, and one city in a game can have the Walls of Constantinople, so these rings may
    /// cost a little more than a town's own.
    #[test]
    fn a_ring_being_built_is_low_and_stays_inside_its_hex() {
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/public/map-gpu/board");
        let Some(pack) = read(&built.join(WORKS)) else {
            return;
        };
        for (name, model) in &pack.models {
            assert!(scale(SIZES[3]) * model.radius < 36. * 0.866, "{name}");
        }
        for (age, walls, roads) in (0..9)
            .flat_map(|age| (0..=12).flat_map(move |walls| (0..64).map(move |r| (age, walls, r))))
        {
            let ring: Vec<_> = works(age, walls, roads)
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
            .filter_map(|look| Some(read(&built.join(super::pack(look)))?.models["wall"].high));
        assert!(own.into_iter().all(|own| high("great") <= own));
        for (name, model) in &pack.models {
            let begun = name.starts_with("begun") || name.starts_with("poured");
            assert!(!begun || model.high < 0.55 * high("great"), "{name}");
        }
    }
}
