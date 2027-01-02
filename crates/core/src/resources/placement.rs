//! Seeded resource placement, a mapgen layer that runs after starts are chosen so fairness
//! can be enforced per start, and the placement rules `mapgen::validate` checks.
//!
//! 1. Every start gets `START_BONUS` bonus resources exactly 2 hexes out (ring 1 stays
//!    bare: mapgen balances the founding territory by terrain alone), on flat land and only
//!    Food/Production ones, so every start's quality rises by the same amount (they count in
//!    `mapgen::start_quality`; Copper's bonus Gold and hidden strategic resources do not).
//! 2. Every start gets its early deposits (`GUARANTEES`): one bonus Copper 2 hexes out (inside the
//!    capital's first claims) and one Iron 3–5 hexes out, each nearer to it than to any other
//!    start, preferring its own terrain.
//! 3. Niter, Coal, Oil and Silicon form compact fields on the starting continent,
//!    outside every capital's work radius. The first field's centre is the map's one Vast deposit
//!    of its kind. A quarter of the deposits are Small pockets away from the fields, so an empire
//!    without a field is not locked out. No start is promised one.
//! 4. Extra Copper, Iron and bonus resources fill the map by land share, never within
//!    `CLEAR_RADIUS` of a start, so they can't tilt start quality.
//!
//! One resource per tile, never on water, mountains, start tiles or ruins.

use super::{DepositSize, Resource, is_strategic, stats};
use crate::hex::Hex;
use crate::rng::{Rng, purpose};
use crate::state::{GameSetup, Map};
use crate::types::Terrain;

/// Mapgen random layer. Distinct from the terrain/start/ruin layers (1–7) and left clear of
/// the next few layer numbers other mapgen features may take.
pub const LAYER_RESOURCES: u64 = 20;
pub const START_BONUS: usize = 2;
pub const START_BONUS_RADIUS: i32 = 2;
pub const IRON_MIN_DISTANCE: i32 = 3;
pub const IRON_MAX_DISTANCE: i32 = 5;
pub const COPPER_DISTANCE: i32 = 2;
/// Each start's own deposits: (resource, nearest, farthest hexes out).
pub const GUARANTEES: [(Resource, i32, i32); 2] = [
    (Resource::Copper, COPPER_DISTANCE, COPPER_DISTANCE),
    (Resource::Iron, IRON_MIN_DISTANCE, IRON_MAX_DISTANCE),
];
/// Resources grouped into fields after placing the opening guarantees.
pub const FIELD_RESOURCES: [Resource; 4] = [
    Resource::Niter,
    Resource::Coal,
    Resource::Oil,
    Resource::Silicon,
];
/// Deposits other than a start's own guarantees stay farther than this from every start.
pub const CLEAR_RADIUS: i32 = 3;
/// Minimum spacing for extra Copper, Iron and Fish.
pub const SPACING: i32 = 3;
pub const LAND_TILES_PER_BONUS: usize = 12;
/// Coast tiles per Fish bonus resource, separate from `LAND_TILES_PER_BONUS` so land deposits do not thin.
pub const COAST_TILES_PER_FISH: usize = 18;
/// One of this many field deposits is a Small pocket somewhere else.
pub const DEPOSITS_PER_POCKET: usize = 4;
/// Pockets keep this far from every other deposit of their kind.
pub const POCKET_SPACING: i32 = 5;
/// Land tiles per deposit of each strategic resource, guaranteed ones included.
pub const LAND_TILES_PER_DEPOSIT: usize = 45;
/// Land tiles per Iron deposit, guaranteed ones included (Iron feeds both Forges and Munitions
/// Works from the Classical era on; maintainer, 2027-01-02, #5398).
pub const IRON_LAND_TILES_PER_DEPOSIT: usize = 36;

/// Resources that can guarantee a start's Food/Production without tilting quality.
const START_BONUS_TYPES: [Resource; 3] = [Resource::Wheat, Resource::Cattle, Resource::Stone];

fn free(map: &Map, h: Hex, starts: &[Hex]) -> bool {
    map.get(h).is_some_and(|t| {
        t.terrain.move_cost().is_some() && !t.ruin && t.resource.is_none() && !starts.contains(&h)
    })
}

/// Nearest start (lowest seat on ties) and its distance.
pub fn nearest_start(starts: &[Hex], h: Hex) -> Option<(usize, i32)> {
    starts
        .iter()
        .enumerate()
        .map(|(seat, s)| (seat, s.distance(h)))
        .min_by_key(|&(seat, d)| (d, seat))
}

fn shuffled(hexes: impl IntoIterator<Item = Hex>, rng: &mut Rng) -> Vec<Hex> {
    let mut keyed: Vec<(u64, Hex)> = hexes.into_iter().map(|h| (rng.next_u64(), h)).collect();
    keyed.sort();
    keyed.into_iter().map(|(_, h)| h).collect()
}

fn pick(options: &[Resource], rng: &mut Rng) -> Resource {
    options[rng.range(0, options.len() as i64 - 1) as usize]
}

fn bonus_types(terrain: Terrain) -> Vec<Resource> {
    // Copper is a bonus tile resource, but the start's two Food/Production deposits
    // and the ordinary bonus fill still use Wheat, Cattle and Stone. Copper has
    // its own guaranteed and extra placement pass below.
    START_BONUS_TYPES
        .into_iter()
        .filter(|r| stats(*r).terrains.contains(&terrain))
        .collect()
}

fn set(map: &mut Map, h: Hex, r: Resource) {
    map.get_mut(h).expect("on map").resource = Some(r);
}

fn set_deposit(map: &mut Map, h: Hex, r: Resource, size: DepositSize) {
    set(map, h, r);
    map.get_mut(h).expect("on map").deposit_size = size;
}

fn count(map: &Map, r: Resource) -> Vec<Hex> {
    map.hexes()
        .filter(|&h| map.get(h).unwrap().resource == Some(r))
        .collect()
}

/// Place every resource. `None` if a guarantee can't be met (the attempt is discarded).
pub fn place(
    map: &mut Map,
    starts: &[Hex],
    setup: &GameSetup,
    attempt: u64,
    regions: &[u32],
    home: u32,
) -> Option<()> {
    let stream = |step: u64| {
        Rng::derive(
            setup.seed,
            &[purpose::MAPGEN, attempt, LAYER_RESOURCES, step],
        )
    };
    let land = map.tiles.iter().filter(|t| t.terrain.is_land()).count();

    // 1. Two Food/Production bonus resources 2 hexes from every start.
    let mut rng = stream(1);
    for &s in starts {
        let near: Vec<Hex> = s
            .within(START_BONUS_RADIUS)
            .into_iter()
            .filter(|&h| s.distance(h) == START_BONUS_RADIUS && free(map, h, starts))
            .collect();
        let mut placed = 0;
        for h in shuffled(near.iter().copied(), &mut rng) {
            let options: Vec<Resource> = START_BONUS_TYPES
                .into_iter()
                .filter(|r| stats(*r).terrains.contains(&map.get(h).unwrap().terrain))
                .collect();
            if placed < START_BONUS && !options.is_empty() {
                let r = pick(&options, &mut rng);
                set(map, h, r);
                placed += 1;
            }
        }
        // Rare: no flat land nearby. Stone on hills keeps the promise of two resources.
        for h in shuffled(near, &mut rng) {
            if placed < START_BONUS && free(map, h, starts) {
                let options = bonus_types(map.get(h).unwrap().terrain);
                if !options.is_empty() {
                    let r = pick(&options, &mut rng);
                    set(map, h, r);
                    placed += 1;
                }
            }
        }
        if placed < START_BONUS {
            return None;
        }
    }

    // 2. Each start's own Copper and Iron, nearer to it than to any other start.
    let mut rng = stream(2);
    for (resource, min, max) in GUARANTEES {
        for (seat, &s) in starts.iter().enumerate() {
            let h = guarantee_site(map, starts, seat, s, resource, min, max, &mut rng)?;
            set(map, h, resource);
        }
    }

    // 3. Keep entire fields reachable over land from the starting continent.
    let mut open: Vec<Hex> = map
        .hexes()
        .filter(|&h| {
            regions[map.index(h).unwrap()] == home
                && free(map, h, starts)
                && starts.iter().all(|s| s.distance(h) > CLEAR_RADIUS)
        })
        .collect();
    let mut centres = Vec::new();
    for (step, resource) in FIELD_RESOURCES.into_iter().enumerate() {
        let target = field_target(land, starts.len(), resource);
        let mut rng = stream(10 + step as u64);
        let pockets = target / DEPOSITS_PER_POCKET;
        open = shuffled(open, &mut rng);
        place_fields(
            map,
            starts,
            &setup.players,
            resource,
            target - pockets,
            &mut open,
            &mut centres,
        )?;
        open = shuffled(open, &mut rng);
        place_pockets(map, resource, pockets, &mut open);
    }

    // 4. Extra Copper and Iron on their own terrain away from the starts.
    for (step, (resource, _, _)) in GUARANTEES.into_iter().enumerate() {
        let mut rng = stream(4 + 16 * step as u64);
        let per_deposit = if resource == Resource::Iron {
            IRON_LAND_TILES_PER_DEPOSIT
        } else {
            LAND_TILES_PER_DEPOSIT
        };
        let target = (land / per_deposit).max(starts.len());
        let mut placed = count(map, resource);
        let open: Vec<Hex> = map
            .hexes()
            .filter(|&h| {
                free(map, h, starts)
                    && stats(resource)
                        .terrains
                        .contains(&map.get(h).unwrap().terrain)
                    && starts.iter().all(|s| s.distance(h) > CLEAR_RADIUS)
            })
            .collect();
        for h in shuffled(open, &mut rng) {
            if placed.len() >= target {
                break;
            }
            if placed.iter().all(|i| i.distance(h) >= SPACING) {
                set(map, h, resource);
                if resource == Resource::Iron {
                    let extra = placed.len() - starts.len();
                    map.get_mut(h).expect("on map").deposit_size = extra_iron_size(extra);
                }
                placed.push(h);
            }
        }
    }

    // 5. Extra bonus resources away from the starts, never adjacent to another deposit.
    let mut rng = stream(5);
    let target = (land / LAND_TILES_PER_BONUS).max(START_BONUS * starts.len());
    let mut bonus = map
        .tiles
        .iter()
        .filter(|t| t.resource.is_some_and(|r| START_BONUS_TYPES.contains(&r)))
        .count();
    let open: Vec<Hex> = map
        .hexes()
        .filter(|&h| {
            free(map, h, starts)
                && !bonus_types(map.get(h).unwrap().terrain).is_empty()
                && starts.iter().all(|s| s.distance(h) > CLEAR_RADIUS)
        })
        .collect();
    for h in shuffled(open, &mut rng) {
        if bonus >= target {
            break;
        }
        let lonely = h
            .neighbors()
            .iter()
            .all(|n| map.get(*n).is_none_or(|t| t.resource.is_none()));
        if lonely {
            let r = pick(&bonus_types(map.get(h).unwrap().terrain), &mut rng);
            set(map, h, r);
            bonus += 1;
        }
    }

    // 6. Sparse coastal Fish away from starts, never on a natural wonder, using its own
    //    Coast-based target so land bonus density does not thin.
    let mut rng = stream(6);
    let coast = map
        .tiles
        .iter()
        .filter(|t| t.terrain == Terrain::Coast)
        .count();
    let fish_target = coast / COAST_TILES_PER_FISH;
    let open_coast: Vec<Hex> = map
        .hexes()
        .filter(|&h| {
            map.get(h).is_some_and(|t| {
                t.terrain == Terrain::Coast && !t.ruin && t.resource.is_none() && t.wonder.is_none()
            }) && starts.iter().all(|s| s.distance(h) > CLEAR_RADIUS)
        })
        .collect();
    let mut placed_fish: Vec<Hex> = Vec::new();
    for h in shuffled(open_coast, &mut rng) {
        if placed_fish.len() >= fish_target {
            break;
        }
        if placed_fish.iter().all(|p| p.distance(h) >= SPACING) {
            set(map, h, Resource::Fish);
            placed_fish.push(h);
        }
    }
    Some(())
}

/// The nearest free tile `min`..`max` hexes from start `seat` that is nearer to it than to any
/// other start, facing away from the neighbours, on the resource's own terrain if possible.
#[allow(clippy::too_many_arguments)]
fn guarantee_site(
    map: &Map,
    starts: &[Hex],
    seat: usize,
    s: Hex,
    resource: Resource,
    min: i32,
    max: i32,
    rng: &mut Rng,
) -> Option<Hex> {
    let terrain = stats(resource).terrains;
    let mut candidates: Vec<(i32, std::cmp::Reverse<i32>, bool, u64, Hex)> = s
        .within(max)
        .into_iter()
        .filter(|&h| {
            let d = s.distance(h);
            d >= min && free(map, h, starts) && own_start(starts, seat, h, d)
        })
        .map(|h| {
            // Face away from the neighbours, so a rival's second city is less likely to
            // claim it first; beyond 7 hexes every direction is equally safe.
            let rivals = starts
                .iter()
                .enumerate()
                .filter(|&(i, _)| i != seat)
                .map(|(_, o)| o.distance(h).min(7))
                .min()
                .unwrap_or(7);
            (
                s.distance(h),
                std::cmp::Reverse(rivals),
                !terrain.contains(&map.get(h).unwrap().terrain),
                rng.next_u64(),
                h,
            )
        })
        .collect();
    candidates.sort();
    candidates.first().map(|c| c.4)
}

/// `h`, `d` hexes from start `seat`, is nearer to it than to any other start.
fn own_start(starts: &[Hex], seat: usize, h: Hex, d: i32) -> bool {
    starts
        .iter()
        .enumerate()
        .all(|(i, o)| i == seat || o.distance(h) > d)
}

/// Retain the old map-wide supply budgets without assigning a quota to each start.
/// Oil had two smaller fields on Standard and three on Large. Coal capped at 22.
pub fn field_target(land: usize, starts: usize, resource: Resource) -> usize {
    let budget = (land / LAND_TILES_PER_DEPOSIT).clamp(starts.div_ceil(2), 3 * starts);
    match resource {
        Resource::Oil => budget.min(if land > 900 { 16 } else { 11 }),
        Resource::Coal => budget.min(22),
        _ => budget,
    }
}

pub fn field_count(tiles: usize, target: usize) -> usize {
    let nominal = if tiles <= 1200 { 2 } else { 3 };
    nominal.min((target / 2).max(1))
}

/// The input is shuffled once per resource, so ties use its own seeded order.
/// Prefer room for a whole field within two hexes, then keep different resources
/// apart. On crowded maps relax spacing before giving up a deposit.
fn place_fields(
    map: &mut Map,
    starts: &[Hex],
    players: &[crate::state::PlayerSetup],
    resource: Resource,
    target: usize,
    open: &mut Vec<Hex>,
    centres: &mut Vec<Hex>,
) -> Option<()> {
    let fields = field_count(map.len(), target);
    let terrain = stats(resource).terrains;
    let mut placed: Vec<Hex> = Vec::new();
    let mut available = vec![false; map.len()];
    for &h in open.iter() {
        available[map.index(h).unwrap()] = true;
    }
    for i in 0..fields {
        let size = target / fields + usize::from(i < target % fields);
        let centre = open.iter().copied().min_by_key(|&h| {
            let room = h
                .within_iter(2)
                .filter_map(|x| map.index(x))
                .filter(|&x| available[x])
                .take(size)
                .count();
            // Two nearby allies cannot contest a field with one another.
            let mut nearby = starts
                .iter()
                .zip(players)
                .filter(|(s, _)| s.distance(h) <= 9)
                .map(|(_, player)| player.team);
            let contested = nearby
                .next()
                .is_some_and(|first| nearby.any(|team| team != first));
            (
                room < size,
                placed.iter().any(|p| p.distance(h) < 6),
                centres.iter().any(|p| p.distance(h) < 5),
                starts.iter().any(|s| s.distance(h) < 5),
                !contested,
                !terrain.contains(&map.get(h).unwrap().terrain),
            )
        })?;
        centres.push(centre);
        open.sort_by_key(|&h| {
            (
                h.distance(centre),
                !terrain.contains(&map.get(h).unwrap().terrain),
            )
        });
        if open.len() < size {
            return None;
        }
        for (rank, h) in open.drain(..size).enumerate() {
            available[map.index(h).unwrap()] = false;
            let deposit = match rank {
                0 if i == 0 => DepositSize::Vast,
                0 | 1 => DepositSize::Large,
                _ => DepositSize::Medium,
            };
            set_deposit(map, h, resource, deposit);
            placed.push(h);
        }
    }
    Some(())
}

/// Small deposits on their own terrain, apart from the fields and each other. A crowded map gives up
/// the distance first, then the terrain, as the fields do.
fn place_pockets(map: &mut Map, resource: Resource, pockets: usize, open: &mut Vec<Hex>) {
    let terrain = stats(resource).terrains;
    let mut placed = count(map, resource);
    for _ in 0..pockets {
        let site = (0..open.len()).min_by_key(|&i| {
            (
                !terrain.contains(&map.get(open[i]).unwrap().terrain),
                placed.iter().any(|p| p.distance(open[i]) < POCKET_SPACING),
                i,
            )
        });
        let Some(site) = site else { return };
        let h = open.remove(site);
        set_deposit(map, h, resource, DepositSize::Small);
        placed.push(h);
    }
}

/// Iron beyond each start's own Medium deposit: one Vast, then every size in turn.
fn extra_iron_size(extra: usize) -> DepositSize {
    match extra {
        0 => DepositSize::Vast,
        n if n % 3 == 1 => DepositSize::Large,
        n if n % 3 == 2 => DepositSize::Small,
        _ => DepositSize::Medium,
    }
}

/// Check resource placement independently of faction and team bonuses.
pub fn validate(map: &Map, starts: &[Hex]) -> Result<(), String> {
    for h in map.hexes() {
        let t = map.get(h).unwrap();
        let Some(r) = t.resource else { continue };
        if r == Resource::Fish {
            if t.terrain != Terrain::Coast {
                return Err(format!("{r:?} on {:?} at {h:?}", t.terrain));
            }
            if starts.iter().any(|s| s.distance(h) <= CLEAR_RADIUS) {
                return Err(format!("{r:?} within CLEAR_RADIUS of a start at {h:?}"));
            }
        } else if t.terrain.move_cost().is_none() {
            return Err(format!("{r:?} on {:?} at {h:?}", t.terrain));
        }
        if t.ruin {
            return Err(format!("{r:?} on a ruin at {h:?}"));
        }
        if t.wonder.is_some() {
            return Err(format!("{r:?} on a natural wonder at {h:?}"));
        }
        if starts.contains(&h) {
            return Err(format!("{r:?} on the start {h:?}"));
        }
        // A guaranteed Copper may fall back to another passable land tile when a
        // start has no free Hills at distance two; it keeps its bonus yield.
        if r != Resource::Copper && !is_strategic(r) && !stats(r).terrains.contains(&t.terrain) {
            return Err(format!("{r:?} on {:?} at {h:?}", t.terrain));
        }
    }
    for (seat, &s) in starts.iter().enumerate() {
        let bonus = s
            .within(START_BONUS_RADIUS)
            .into_iter()
            .filter(|&h| {
                map.get(h)
                    .and_then(|t| t.resource)
                    .is_some_and(|r| START_BONUS_TYPES.contains(&r))
            })
            .count();
        if bonus < START_BONUS {
            return Err(format!("start {s:?} has {bonus} bonus resources within 2"));
        }
        for (resource, min, max) in GUARANTEES {
            let found = s.within(max).into_iter().any(|h| {
                let d = s.distance(h);
                d >= min
                    && map.get(h).and_then(|t| t.resource) == Some(resource)
                    && own_start(starts, seat, h, d)
            });
            if !found {
                return Err(format!(
                    "start {s:?} has no {resource:?} {min}–{max} hexes out"
                ));
            }
        }
    }
    for resource in FIELD_RESOURCES {
        let placed = count(map, resource);
        if placed.len() < starts.len().div_ceil(2) {
            return Err(format!("too few {resource:?} deposits"));
        }
        for h in placed {
            if starts.iter().any(|s| s.distance(h) <= CLEAR_RADIUS) {
                return Err(format!(
                    "{resource:?} within CLEAR_RADIUS of a start at {h:?}"
                ));
            }
        }
    }
    Ok(())
}

/// Check the spread in founding quality after placing opening bonuses.
pub fn validate_rivals(map: &Map, starts: &[Hex], setup: &GameSetup) -> Result<(), String> {
    let scores: Vec<i32> = (0..starts.len())
        .map(|seat| crate::mapgen::start_quality(map, starts, setup, seat))
        .collect();
    let (low, high) = (
        scores.iter().copied().min().unwrap_or(0),
        scores.iter().copied().max().unwrap_or(0),
    );
    if high - low > crate::mapgen::START_MAX_QUALITY_SPREAD {
        return Err(format!(
            "start quality spread {} with resources",
            high - low
        ));
    }
    Ok(())
}

#[test]
fn a_field_between_rivals_beats_an_equal_site_between_allies() {
    let mut setup = GameSetup::all_ai(1);
    setup.players.truncate(3);
    setup.players[1].team = setup.players[0].team;
    let at = |x| Hex::from_offset(x, 5);
    let mut map = Map::new(30, 10, Terrain::Plains);
    let mut centres = Vec::new();
    // The opening pair wins a tie by order. Only the second pair is near two teams.
    let mut open = vec![at(8), at(9), at(20), at(21)];
    place_fields(
        &mut map,
        &[at(2), at(14), at(26)],
        &setup.players,
        Resource::Niter,
        2,
        &mut open,
        &mut centres,
    )
    .unwrap();
    assert_eq!(centres, [at(20)]);
}
