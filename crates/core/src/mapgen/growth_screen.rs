//! Offline #1013 trial. Only compiled into core's unit test binary.

use super::*;
use crate::{Faction, GameState, IndustryProject, Order, ProductionItem};
use std::{cell::RefCell, collections::BTreeMap};

const SHORTLIST_PER_SEAT: usize = 4;
const OBSERVATION_TURNS: u32 = 40;

struct Pool {
    raw_map: Map,
    chosen: Vec<StartCandidate>,
    seats: Vec<usize>,
    candidates: Vec<StartCandidate>,
}

thread_local! {
    static CAPTURE: RefCell<Capture> = const { RefCell::new(Capture { enabled: false, pool: None }) };
}

struct Capture {
    enabled: bool,
    pool: Option<Pool>,
}

pub(super) fn capture_pool(
    map: &Map,
    chosen: &[StartCandidate],
    seats: &[usize],
    candidates: Vec<StartCandidate>,
) {
    CAPTURE.with_borrow_mut(|capture| {
        if capture.enabled {
            capture.pool = Some(Pool {
                raw_map: map.clone(),
                chosen: chosen.to_vec(),
                seats: seats.to_vec(),
                candidates,
            });
        }
    });
}

fn setup(seed: u64, index: usize) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.width = 48;
    setup.height = 32;
    setup.barbarians = false;
    for (seat, player) in setup.players.iter_mut().enumerate() {
        player.faction = Faction::ALL[(index + seat) % Faction::ALL.len()];
    }
    setup
}

fn population_two(mut state: GameState) -> Vec<u32> {
    let capitals: BTreeMap<_, _> = state
        .cities
        .values()
        .map(|city| (city.owner, city.id))
        .collect();
    let growth = ProductionItem::Project {
        project: IndustryProject::Grow,
    };
    let mut orders = BTreeMap::new();
    if let Some(player) = state.players.iter().find(|p| p.faction == Faction::Egypt) {
        orders.insert(
            player.id,
            vec![Order::SetProduction {
                city: capitals[&player.id],
                item: growth,
            }],
        );
    }
    let mut reached = vec![0; capitals.len()];
    for _ in 0..OBSERVATION_TURNS {
        (state, _) = crate::resolve_turn(&state, &orders);
        orders.clear();
        for (&seat, &city) in &capitals {
            let t = &mut reached[seat.0 as usize];
            if *t == 0 && state.cities[&city].population >= 2 {
                *t = state.turn;
            }
        }
        if !reached.contains(&0) {
            return reached;
        }
    }
    panic!("population 2 not reached by turn {OBSERVATION_TURNS}: {reached:?}");
}

fn extrema(values: &[u32]) -> (u32, u32) {
    (*values.iter().min().unwrap(), *values.iter().max().unwrap())
}

fn growth_rank(turns: &[u32]) -> (u32, u32, u32) {
    let (first, last) = extrema(turns);
    (
        last - first,
        last,
        turns.iter().map(|turn| turn - first).sum(),
    )
}

fn river_growth_gap(mut state: GameState, wet_turns: &[u32]) -> i32 {
    for tile in &mut state.map.tiles {
        tile.river = 0;
    }
    let dry_turns = population_two(state);
    let effects: Vec<_> = dry_turns
        .into_iter()
        .zip(wet_turns)
        .map(|(dry, wet)| dry as i32 - *wet as i32)
        .collect();
    effects.iter().max().unwrap() - effects.iter().min().unwrap()
}

fn coverage(state: &GameState) -> (usize, usize, usize) {
    let mut river_centers = 0;
    let mut river_rings = 0;
    let mut coastal = 0;
    for city in state.cities.values() {
        river_centers += usize::from(
            state
                .map
                .get(city.pos)
                .is_some_and(crate::state::Tile::has_river),
        );
        river_rings += usize::from(city.pos.within(1).iter().any(|&hex| {
            state
                .map
                .get(hex)
                .is_some_and(crate::state::Tile::has_river)
        }));
        coastal += usize::from(ring_water(&state.map, city.pos) > 0);
    }
    (river_centers, river_rings, coastal)
}

fn shortlists(pool: &Pool, setup: &GameSetup) -> Vec<Vec<StartCandidate>> {
    let mut trial = pool.chosen.clone();
    (0..trial.len())
        .map(|slot| {
            let original = trial[slot];
            let mut candidates = Vec::new();
            for &candidate in &pool.candidates {
                if original.hex == candidate.hex {
                    continue;
                }
                trial[slot] = candidate;
                let rank = layout_rank(&trial, &pool.seats, setup);
                let (spread, std::cmp::Reverse(lowest), _) = rank;
                if spread <= START_MAX_QUALITY_SPREAD
                    && lowest >= START_MIN_QUALITY
                    && layout_ok(
                        trial.len(),
                        |j| trial[j].hex,
                        &pool.seats,
                        setup,
                        StartOptions::default(),
                    )
                {
                    candidates.push((rank, candidate));
                }
            }
            trial[slot] = original;
            candidates.sort_by_key(|(rank, candidate)| (*rank, candidate.tie, candidate.hex));
            candidates
                .into_iter()
                .take(SHORTLIST_PER_SEAT)
                .map(|(_, candidate)| candidate)
                .collect()
        })
        .collect()
}

fn summarize(seed: u64, index: usize) {
    let setup = setup(seed, index);
    CAPTURE.with_borrow_mut(|capture| capture.enabled = true);
    let ((map, starts), attempt) = generate_counted(&setup);
    let pool = CAPTURE
        .with_borrow_mut(|capture| {
            capture.enabled = false;
            capture.pool.take()
        })
        .expect("accepted start pool");
    let mut initial_starts = vec![Hex::new(0, 0); pool.seats.len()];
    for (&seat, candidate) in pool.seats.iter().zip(&pool.chosen) {
        initial_starts[seat] = candidate.hex;
    }
    let (replayed_map, replayed_starts) = finish_layout(
        pool.raw_map.clone(),
        initial_starts.clone(),
        &setup,
        StartOptions::default(),
        attempt,
    )
    .expect("captured accepted layout must reproduce");
    assert!(replayed_map == map && replayed_starts == starts);
    let baseline = crate::game::new_game_from_layout(&setup, map, &starts).unwrap();
    let baseline_turns = population_two(baseline.clone());
    let (base_first, base_last) = extrema(&baseline_turns);
    let mut best_rank = growth_rank(&baseline_turns);
    let mut best = None;
    let mut legal_alternatives = 0;

    for (slot, shortlist) in shortlists(&pool, &setup).into_iter().enumerate() {
        for candidate in shortlist {
            let mut trial_starts = initial_starts.clone();
            trial_starts[pool.seats[slot]] = candidate.hex;
            let Some((map, starts)) = finish_layout(
                pool.raw_map.clone(),
                trial_starts,
                &setup,
                StartOptions::default(),
                attempt,
            ) else {
                continue;
            };
            legal_alternatives += 1;
            let trial = crate::game::new_game_from_layout(&setup, map, &starts).unwrap();
            let turns = population_two(trial.clone());
            let (first, last) = extrema(&turns);
            let rank = growth_rank(&turns);
            // A layout must help the slowest capital, without speeding up the fastest one.
            if first >= base_first && last < base_last && rank < best_rank {
                best_rank = rank;
                best = Some((trial, turns));
            }
        }
    }

    let baseline_gap = river_growth_gap(baseline.clone(), &baseline_turns);
    let baseline_coverage = coverage(&baseline);
    let (candidate, turns) = best.unwrap_or((baseline, baseline_turns.clone()));
    let candidate_gap = river_growth_gap(candidate.clone(), &turns);
    let candidate_coverage = coverage(&candidate);
    println!(
        "screen seed={seed} accepted_attempt={attempt} legal_alternatives={legal_alternatives} wet_turns={baseline_turns:?}->{turns:?} actual_gap={}->{} river_gap={baseline_gap}->{candidate_gap} coverage={baseline_coverage:?}->{candidate_coverage:?}",
        base_last - base_first,
        best_rank.0,
    );
}

#[test]
#[ignore = "offline #1013 growth feasibility screen"]
fn river_growth_feasibility() {
    let first = std::env::var("RIVER_SCREEN_FIRST")
        .map_or(73001, |value| value.parse().expect("numeric first seed"));
    let maps = std::env::var("RIVER_SCREEN_MAPS")
        .map_or(4, |value| value.parse().expect("numeric map count"));
    assert!((1..=88).contains(&maps), "request 1 to 88 maps per run");
    for index in 0..maps {
        summarize(first + index as u64, index);
    }
}
