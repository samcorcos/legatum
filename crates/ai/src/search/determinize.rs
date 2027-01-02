//! Determinization: a full `GameState` built only from one seat's `PlayerView`, so rollouts
//! never read hidden state (pillar 6).
//!
//! What the seat knows is copied exactly: its own empire (treasury, research, cities with
//! their production, units with their orders), every tile it has explored, every city and
//! unit it sees or remembers, public diplomacy and great works. What it
//! doesn't know is sampled from public facts and the map-generation prior, the same way for
//! every candidate (common random numbers):
//! - unexplored terrain, ruins and resources come from a map generated with the sample seed;
//! - a rival's unseen cities (its public city count) are placed on unseen land near what we
//!   know of it, sized from observed cities;
//! - unseen rival units: remembered sightings stay where they were last seen; wartime rivals
//!   and the top threat place a weighted share of the remaining public army toward a front,
//!   and the rest is garrisoned at cities;
//! - rival treasuries are public; rivals know our technologies, plus those the view says they make
//!   cheaper for us (`TechOption::cheaper_from`);
//! - rival cities hold no buildings beyond the Walls levels we've seen;
//! - an empire we have not met plays a people drawn from those we have not met, and its public VP
//!   come from missions of that people. Its other numbers are the view's guesses
//!   (`legatum_core::view::unmet`).

use crate::winchance::WinFacts;
use legatum_core::bitset::BitSet;
use legatum_core::data;
use legatum_core::diplomacy::{DiplomacyState, RelationState, pair};
use legatum_core::flat_map::FlatMap;
use legatum_core::history::Chronicle;
use legatum_core::kind_set::KindSet;
use legatum_core::limited_wars::{self, Conquest, LimitedWars, Stormed, WarToll};
use legatum_core::rng::Rng;
use legatum_core::rules::barbarians::{BarbarianState, Camp};
use legatum_core::state::{City, CityMemory, Map, TileMemory, Unit};
use legatum_core::view::{CityView, PlayerPublic, UnitView};
use legatum_core::{
    BuildingKind, CityId, Faction, GameSetup, GameState, Hex, PlayerId, PlayerSetup, PlayerView,
    TeamId, TechId, UnitId, UnitKind, game, mapgen,
};
use std::collections::BTreeSet;

/// RNG stream for determinization draws.
const STREAM: u64 = 0x5EA4_C401;

/// RNG stream for the peoples of empires we have not met.
const PEOPLES_STREAM: u64 = 0x5EA4_C402;

/// Stands for the city of a lost mission when the view does not say which it was. No city has it.
const UNKNOWN_CITY: CityId = CityId(u32::MAX);

/// A map-generation sample: terrain for unexplored tiles and plausible start positions.
pub struct Prior {
    pub map: Map,
    pub starts: Vec<Hex>,
}

/// What the Wars have cost, rebuilt from what the seat is told.
/// `state` holds the sampled cities. Another two teams' War is known only by when it began.
fn war_record(state: &GameState, view: &PlayerView) -> LimitedWars {
    let mut record = LimitedWars::default();
    let Some(known) = view.diplomacy.limited.as_ref() else {
        return record;
    };
    let wars = (view.diplomacy.relations.iter()).filter(|r| r.state == RelationState::War);
    for (a, b, began) in wars.map(|r| (r.a, r.b, r.effective_turn)) {
        let mut toll = WarToll {
            a,
            b,
            since: began,
            units_lost: [0; 2],
            cities_destroyed: [0; 2],
        };
        let front = known
            .wars
            .iter()
            .find(|w| pair(view.team, w.enemy) == (a, b));
        if let Some(w) = front {
            let sides = if a == view.team {
                [&w.mine, &w.theirs]
            } else {
                [&w.theirs, &w.mine]
            };
            let count = |n: i32| u32::try_from(n).unwrap_or(0);
            let held = limited_wars::occupations(state, a, b);
            toll.since = view.turn - count(sides[0].turns / limited_wars::WEARY_PER_TURN);
            toll.units_lost = sides.map(|s| count(s.units / limited_wars::WEARY_PER_UNIT));
            // The weariness counts cities held as well as destroyed; the map says which are held.
            for (i, team) in [a, b].into_iter().enumerate() {
                let taken = held.iter().filter(|c| state.team_of(c.legal) == team);
                toll.cities_destroyed[i] = count(sides[i].cities / limited_wars::WEARY_PER_CITY)
                    .saturating_sub(taken.count() as u32);
            }
        }
        record.tolls.push(toll);
    }
    record.tolls.sort_by_key(|t| (t.a, t.b));
    // The view says when its own team's conquests are forgotten, and which of another team's are in
    // the next two turns; the rest of those count as new.
    for c in &known.conquests {
        if !c.earned.is_empty() {
            record.conquests.extend(c.earned.iter().cloned());
            continue;
        }
        let forgotten_on = |turn: u32| turn.saturating_sub(limited_wars::CONQUEST_TURNS);
        for (turn, points) in [
            (forgotten_on(view.turn + 1), c.points - c.at_signing),
            (forgotten_on(view.turn + 2), c.at_signing - c.at_answer),
            (view.turn, c.at_answer),
        ] {
            if points > 0 {
                record.conquests.push(Conquest::plain(c.team, turn, points));
            }
        }
    }
    // A city held now was halved when it fell: taking it back costs no more people.
    record.stormed = (state.cities.values())
        .filter(|c| c.occupied_from.is_some())
        .map(|c| Stormed {
            city: c.id,
            by: state.team_of(c.owner),
        })
        .collect();
    record
}

/// The sampled planet for unexplored tiles: a fresh map of the same size and setup.
pub fn prior_map(view: &PlayerView, seed: u64) -> Prior {
    let (map, starts) = mapgen::generate(&setup_for(view, seed));
    Prior { map, starts }
}

/// A people for each empire we have not met, drawn from those no empire we know plays.
fn drawn_peoples(view: &PlayerView, seed: u64) -> Vec<(PlayerId, Faction)> {
    let mut left: Vec<Faction> = Faction::ALL
        .into_iter()
        .filter(|f| !view.players.iter().any(|p| !p.unmet && p.faction == *f))
        .collect();
    let mut rng = Rng::derive(seed, &[PEOPLES_STREAM, view.me.0 as u64]);
    view.players
        .iter()
        .filter(|p| p.unmet)
        .map(|p| {
            if left.is_empty() {
                left = Faction::ALL.to_vec();
            }
            let pick = rng.range(0, left.len() as i64 - 1) as usize;
            (p.id, left.swap_remove(pick))
        })
        .collect()
}

pub(crate) fn setup_for(view: &PlayerView, seed: u64) -> GameSetup {
    let drawn = drawn_peoples(view, seed);
    let people = |p: &PlayerPublic| {
        drawn
            .iter()
            .find(|(id, _)| *id == p.id)
            .map_or(p.faction, |(_, f)| *f)
    };
    GameSetup {
        rule_experiments: view.rule_experiments,
        seed,
        width: view.width,
        height: view.height,
        players: view
            .players
            .iter()
            .map(|p| PlayerSetup {
                name: p.name.clone(),
                faction: people(p),
                team: p.team,
                is_human: p.is_human,
                // Public, and it sets the seat's handicap (`legatum_core::handicap`).
                difficulty: p.difficulty,
                // Rollout seats are plain scripted Normal: search never nests.
                search: false,
                experimental: false,
            })
            .collect(),
        turn_limit: view.turn_limit,
        legacy_all_war: view.diplomacy.legacy,
        ai_alliances: false,
        // Lobby settings aren't in the view; barbarian camps are on in every current game.
        barbarians: !view.diplomacy.legacy,
        deals: false,
        industry: false,
    }
}

/// A full state consistent with `view`, unknowns drawn with `seed` over `prior`.
pub fn determinize(view: &PlayerView, prior: &Prior, seed: u64) -> GameState {
    determinize_with(
        view,
        prior,
        seed,
        crate::DecisionParams::default().fog_army_forward_percent,
        None,
    )
}

pub(crate) fn determinize_with(
    view: &PlayerView,
    prior: &Prior,
    seed: u64,
    forward_percent: i32,
    top_threat: Option<PlayerId>,
) -> GameState {
    let setup = setup_for(view, seed);
    let mut rng = Rng::derive(seed, &[STREAM, view.turn as u64, view.me.0 as u64]);
    let me = view.me;
    let team = view.team;
    let n = (view.width * view.height) as usize;

    // Terrain: what we've explored, else the prior.
    let mut map = prior.map.clone();
    // Unknown landmarks must not create speculative discovery payouts in rollouts.
    // Reapply only the wonders this seat has actually charted below.
    // Nor may a wonder somebody built be known before it is seen.
    for tile in &mut map.tiles {
        tile.wonder = None;
        tile.landmark = None;
    }
    let my_techs: KindSet<TechId> = view.research.known.iter().copied().collect();
    let mut any_road = false;
    for (i, t) in view.tiles.iter().enumerate().take(n) {
        let tile = &mut map.tiles[i];
        if let Some(terrain) = t.terrain {
            tile.terrain = terrain;
            tile.river = t.river;
            tile.road = t.road;
            if t.road != 0 {
                any_road = true;
            }
            tile.ruin = t.ruin;
            tile.wonder = t.wonder;
            // Who built it decides whose missions and prizes it counts for, whoever holds it now.
            tile.landmark = t.landmark;
            tile.owner = t.owner;
            if t.resource.is_some()
                || legatum_core::resources::visible_resource(
                    view.rule_experiments,
                    tile,
                    true,
                    &my_techs,
                )
                .is_some()
            {
                tile.resource = t.resource;
            }
            tile.emptied = t.emptied;
            if t.emptied.is_some() {
                // What the sampled map had under land we know is worked out.
                tile.resource = None;
                tile.deposit_size = Default::default();
                tile.dug = 0;
            }
            if let Some(ground) = t.ground {
                tile.deposit_size = ground.size;
                tile.dug = ground.size.holds() - ground.left;
            }
            tile.improved = t.improvement.is_some();
            tile.pillaged = t.improvement.is_some_and(|imp| imp.pillaged);
        } else {
            tile.owner = None;
            tile.improved = false;
            tile.pillaged = false;
        }
        tile.city = None;
    }
    if any_road {
        map.roaded = true;
    }
    // Keep sampled river edges symmetric across the fog boundary: whenever an explored tile
    // borders an unexplored tile, the known side's river bit governs both sides of the shared
    // edge, and a known river edge never points into sampled water.
    for (ai, t) in view.tiles.iter().enumerate().take(n) {
        if t.terrain.is_none() {
            continue;
        }
        let a = map.hex_at(ai);
        let known_mask = map.tiles[ai].river;
        for (dir, b) in a.neighbors().into_iter().enumerate() {
            let Some(bi) = map.index(b) else {
                continue;
            };
            if view.tiles[bi].terrain.is_some() {
                continue;
            }
            let opp_bit = 1u8 << ((dir + 3) % 6);
            if (known_mask & (1u8 << dir)) != 0 {
                map.tiles[bi].river |= opp_bit;
                if !map.tiles[bi].terrain.is_land() {
                    map.tiles[bi].terrain = legatum_core::Terrain::Plains;
                }
            } else {
                map.tiles[bi].river &= !opp_bit;
            }
        }
    }

    let mut state = game::blank_game(&setup, map);
    // An explored wonder has already had its global first-sighting reward in the real game.
    for (i, tile) in view.tiles.iter().enumerate() {
        if tile.wonder.is_some() {
            state.wonders_discovered.insert(state.map.hex_at(i));
        }
    }
    state.turn = view.turn;
    if let Some(exp) = view.map_expansion {
        let start = legatum_core::visibility::printing_press_start_from_view(
            view.turn,
            exp.radius,
            exp.turns_to_next_ring,
        );
        state.printing_press_start.insert(team, start);
    }
    if !view.air_contacts.is_empty() {
        state.air_contacts.insert(me, view.air_contacts.clone());
    }
    state.fought = view
        .standings
        .iter()
        .filter(|s| s.fought)
        .map(|s| s.team)
        .collect();
    state.winner = view.winner;
    state.finished = view.finished;
    state.continued_after_victory = view.continued_after_victory;
    // A held victory target also stops the war clock.
    state.vp_holds = (view.standings.iter())
        .filter_map(|s| Some((s.team, s.victory_hold.as_ref()?.turns_held)))
        .collect();
    for p in &view.players {
        let player = state.player_mut(p.id);
        player.alive = p.alive;
        player.faction_goal_done = p.faction_goal_done;
    }
    let history = legatum_core::data::SCIENCE_HISTORY_TURNS;
    for p in &view.players {
        let sum = view.advancement_of(p.id);
        let each = sum / history as i32;
        let mut h = vec![each; history];
        if let Some(last) = h.last_mut() {
            *last += sum - each * history as i32;
        }
        state.player_mut(p.id).science_history = h;
    }

    // Our own empire, exactly.
    {
        let player = state.player_mut(me);
        player.gold = view.economy.gold;
        player.military_purchases = view.economy.military_purchases;
        player.cities_bought = view.cities_bought;
        player.science_stored = view.research.progress;
        player.researching = view
            .research
            .current
            .filter(|tech| !view.research.known.contains(tech));
        // Recursive AI under way again is shown in the queue, but it is a known technology.
        player.research_queue = (view.research.queue.iter().copied())
            .filter(|tech| !view.research.known.contains(tech))
            .collect();
        player.science_conversion = view.research.science_conversion;
        if let Some(again) = &view.research.again {
            player.recursive_ai = legatum_core::recursive_ai::Repeats {
                done: again.percent / legatum_core::recursive_ai::PERCENT - 1,
                under_way: again.under_way,
            };
        }
        player.techs = my_techs.clone();
        player.failed_city_sites = view.failed_city_sites.clone();
        player.observed_threats = view.observed_threats.clone();
        player.stock = view
            .stockpiles
            .iter()
            .filter(|s| s.held > 0)
            .map(|s| (s.kind, s.held))
            .collect();
        player.provinces = legatum_core::provinces::Provinces {
            hand_run: view.provinces.hand_run.clone(),
            provinces: view.provinces.provinces.clone(),
            next_id: (view.provinces.provinces.iter())
                .map(|p| p.id + 1)
                .max()
                .unwrap_or(u32::from(view.provinces.free_choice)),
            offer: view.provinces.offer,
        };
        // Raise the Warbands' wait is our own: a rollout must not re-raise before it ends.
        player.wild_called_turn = view.actions.wild.as_ref().and_then(|w| w.called_turn);
    }

    // Rival treasuries (public) and technology, from public facts.
    for p in view.players.iter().filter(|p| p.team != team) {
        let player = state.player_mut(p.id);
        player.gold = p.gold.max(0);
        player.techs = my_techs.clone();
        player.settlers_trained = (p.cities as i32 - 1).max(0);
        // Only what it could sell, of what both know, is public. What its builds hold is not.
        player.stock = view
            .diplomacy
            .spare_supply
            .get(&p.id)
            .into_iter()
            .flatten()
            .filter(|&(_, &n)| n > 0)
            .map(|(&kind, &n)| (kind, n))
            .collect();
    }
    // Teammates share our research view only through what's public: treat like rivals.
    // The view names every empire that makes a technology cheaper for us, so those know it, and of its
    // requirements what we know and what their people skip. It names any other they have.
    let rules = view.rule_experiments;
    for option in &view.research.catalog {
        for &giver in &option.cheaper_from {
            let player = state.player_mut(giver);
            let faction = player.faction;
            let mut path = legatum_core::eras::research_path(rules, &player.techs, option.tech);
            path.retain(|&t| {
                t == option.tech || my_techs.contains(&t) || data::tech_skipped(rules, faction, t)
            });
            player.techs.extend(path);
        }
    }

    // Cities: our own with full detail, every other city we see or remember.
    let mut cities: FlatMap<CityId, City> = FlatMap::new();
    for c in &view.cities {
        cities.insert(c.id, city_from_view(c, view.turn, view.me));
    }
    // An invented city never takes the id of one a mission names, which may be razed.
    let named = view.missions.iter().filter_map(|m| m.city);
    let mut next_city = view
        .cities
        .iter()
        .map(|c| c.id)
        .chain(named)
        .map(|id| id.0 + 1)
        .max()
        .unwrap_or(0);
    let first_unseen = CityId(next_city);
    // Unseen rival cities, by public count.
    let seen: Vec<bool> = view.tiles.iter().map(|t| t.visible).collect();
    let (width, height) = (view.width, view.height);
    let visible_tile = |h: Hex| -> bool {
        let (c, r) = h.to_offset();
        c >= 0 && r >= 0 && c < width && r < height && seen[(r * width + c) as usize]
    };
    for p in view.players.iter().filter(|p| p.alive && p.team != team) {
        let known: Vec<Hex> = cities
            .values()
            .filter(|c| c.owner == p.id)
            .map(|c| c.pos)
            .collect();
        let missing = (p.cities as usize).saturating_sub(known.len());
        if missing == 0 {
            continue;
        }
        let known_pop: i32 = cities
            .values()
            .filter(|c| c.owner == p.id)
            .map(|c| c.population)
            .sum();
        let pop_each = (known_pop / known.len().max(1) as i32).max(1);
        let anchors: Vec<Hex> = known
            .iter()
            .copied()
            .chain(view.units.iter().filter(|u| u.owner == p.id).map(|u| u.pos))
            .chain(
                view.observed_threats
                    .iter()
                    .filter(|o| o.owner == p.id)
                    .map(|o| o.pos),
            )
            .chain(
                view.tiles
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.owner == Some(p.id))
                    .map(|(i, _)| state.map.hex_at(i)),
            )
            .collect();
        for k in 0..missing {
            let Some(pos) = city_site(&state, &cities, &anchors, &visible_tile, view, &mut rng)
            else {
                break;
            };
            let id = CityId(next_city);
            next_city += 1;
            let capital = known.is_empty() && k == 0;
            cities.insert(
                id,
                City {
                    last_attacked_turn: None,
                    id,
                    owner: p.id,
                    founder: p.id,
                    name: format!("Unseen {}", id.0),
                    pos,
                    population: pop_each,
                    food_stored: 0,
                    production_stored: 0,
                    producing: None,
                    production_banked: Vec::new(),
                    walls_fraction: 0,
                    production_queue: Vec::new(),
                    production_queue_notified: BTreeSet::new(),
                    last_purchase_turn: None,
                    bought: None,
                    buildings: KindSet::new(),
                    walls_level: 0,
                    walls_upgrades: 0,
                    walls_damage: 0,
                    hp: data::CITY_HP,
                    tiles_claimed: 0,
                    grown_tiles: Vec::new(),
                    is_capital: capital,
                    original_capital: false,
                    greece_captive_paid: Default::default(),
                    occupied_from: None,
                    walls_breached_by: None,
                    founded_turn: 1,
                    resistance: 0,
                    razing: false,
                    governor_pick: None,
                    forge_declined: false,
                },
            );
        }
    }
    state.next_city_id = next_city;
    place_unseen_capitals(&mut state, &mut cities, view, first_unseen);

    // Finished missions score in a rollout too. Work under way is left out: it restarts there.
    for m in &view.missions {
        use legatum_core::missions::{Slot, Status};
        let Some(slot) = Slot::new(m.chapter, m.route) else {
            continue;
        };
        if !matches!(m.status, Status::Scored | Status::Lost) {
            continue;
        }
        // A scoring mission's city stands and is held. When we don't know which it is, we haven't
        // seen it, so an invented city stands for it. A lost one's may be razed or anywhere: tied
        // to a city its empire holds, the next turn would give the VP back.
        let scoring = m.status == Status::Scored;
        let city = m.city.or_else(|| {
            let seen = |id| view.cities.iter().any(|c| c.id == id);
            cities
                .values()
                .filter(|c| scoring && c.owner == m.player)
                .map(|c| c.id)
                .min_by_key(|&id| (seen(id), id))
        });
        let name = m.city_name.clone().unwrap_or_default();
        let record = finished_mission(city.unwrap_or(UNKNOWN_CITY), name, m.since, scoring, view);
        state
            .player_mut(m.player)
            .missions
            .insert(slot.key(), record);
    }
    // Of an empire we have not met we know the VP, not what they came from: the first missions of its
    // tree stand for them, in a city of its own.
    for p in view.players.iter().filter(|p| p.unmet && p.alive) {
        let Some(home) = cities
            .values()
            .filter(|c| c.owner == p.id)
            .map(|c| c.id)
            .min()
        else {
            continue;
        };
        let mut left = p.vp;
        for slot in legatum_core::missions::Slot::all() {
            if slot.vp() == 0 || slot.vp() > left {
                continue;
            }
            left -= slot.vp();
            let record = finished_mission(home, String::new(), Some(view.turn), true, view);
            state.player_mut(p.id).missions.insert(slot.key(), record);
        }
    }

    // Territory: our own cities' lists; every other known owned tile goes to its owner's
    // nearest city, and an unseen city claims its unowned surroundings by population.
    for c in view.cities.iter().filter(|c| c.owner == me) {
        if let Some(d) = &c.detail {
            for h in &d.territory {
                if let Some(t) = state.map.get_mut(*h) {
                    t.owner = Some(me);
                    t.city = Some(c.id);
                }
            }
        }
    }
    for i in 0..n {
        let h = state.map.hex_at(i);
        let Some(owner) = state.map.tiles[i].owner else {
            continue;
        };
        if state.map.tiles[i].city.is_some() {
            continue;
        }
        let nearest = cities
            .values()
            .filter(|c| c.owner == owner)
            .min_by_key(|c| (c.pos.distance(h), c.id))
            .map(|c| c.id);
        match nearest {
            Some(id) => state.map.tiles[i].city = Some(id),
            None => state.map.tiles[i].owner = None,
        }
    }
    for c in cities.values() {
        if state.map.get(c.pos).is_some_and(|t| t.city.is_none()) {
            let t = state.map.get_mut(c.pos).expect("city tile");
            t.owner = Some(c.owner);
            t.city = Some(c.id);
        }
    }
    let unseen: Vec<(CityId, PlayerId, Hex, i32)> = cities
        .values()
        .filter(|c| c.name.starts_with("Unseen "))
        .map(|c| (c.id, c.owner, c.pos, c.population))
        .collect();
    for (id, owner, pos, pop) in unseen {
        let mut claim: Vec<Hex> = pos.within(2);
        claim.sort_by_key(|h| (h.distance(pos), *h));
        let mut left = 6 + pop;
        for h in claim {
            if left == 0 {
                break;
            }
            if let Some(t) = state.map.get_mut(h)
                && t.owner.is_none()
                && !visible_tile(h)
            {
                t.owner = Some(owner);
                t.city = Some(id);
                left -= 1;
            }
        }
    }
    for c in cities.values_mut() {
        let owned = state
            .map
            .tiles
            .iter()
            .filter(|t| t.city == Some(c.id))
            .count() as i32;
        c.tiles_claimed = (owned - 7).max(0);
    }
    state.cities = cities;

    // Units: ours exactly, every visible unit as seen, then remembered sightings.
    let mut occupied: BTreeSet<Hex> = BTreeSet::new();
    for u in &view.units {
        state.units.insert(u.id, unit_from_view(u, view));
        occupied.insert(u.pos);
    }
    let mut next_unit = view.units.iter().map(|u| u.id.0 + 1).max().unwrap_or(0);
    let city_owner = |s: &GameState, h: Hex| s.city_at(h).map(|c| c.owner);
    for o in view.observed_threats.iter() {
        next_unit = next_unit.max(o.unit.0 + 1);
        if state.units.contains_key(&o.unit)
            || occupied.contains(&o.pos)
            || visible_tile(o.pos)
            || !o.owner.is_barbarian() && !state.player(o.owner).alive
            || state.map.move_cost(o.pos).is_none()
            || city_owner(&state, o.pos).is_some_and(|c| c != o.owner)
        {
            continue;
        }
        let unit = fresh_unit(&state, o.unit, o.owner, o.kind, o.pos);
        state.units.insert(o.unit, unit);
        occupied.insert(o.pos);
    }
    // A surviving rival that has lost every city must still have a Settler somewhere.
    // Model one hidden survivor near known positions or the sampled start.
    for p in view
        .players
        .iter()
        .filter(|p| p.alive && p.team != team && p.cities == 0)
    {
        if view
            .units
            .iter()
            .any(|u| u.owner == p.id && u.kind == UnitKind::Settler)
        {
            continue;
        }
        let anchors: Vec<Hex> = view
            .units
            .iter()
            .filter(|u| u.owner == p.id)
            .map(|u| u.pos)
            .collect();
        let start = prior
            .starts
            .get(p.id.0 as usize)
            .copied()
            .filter(|h| {
                anchors.is_empty()
                    && !visible_tile(*h)
                    && !occupied.contains(h)
                    && state.map.move_cost(*h).is_some()
            })
            .or_else(|| {
                city_site(
                    &state,
                    &state.cities,
                    &anchors,
                    &visible_tile,
                    view,
                    &mut rng,
                )
            });
        let Some(start) = start else {
            continue;
        };
        let mut spots = vec![start];
        let mut ring: Vec<Hex> = start.within(2);
        ring.sort_by_key(|h| (h.distance(start), *h));
        spots.extend(ring);
        let mut left = 1;
        for h in spots {
            if left == 0 {
                break;
            }
            if occupied.contains(&h) || visible_tile(h) || state.map.move_cost(h).is_none() {
                continue;
            }
            let id = UnitId(next_unit);
            next_unit += 1;
            state
                .units
                .insert(id, fresh_unit(&state, id, p.id, UnitKind::Settler, h));
            occupied.insert(h);
            left -= 1;
        }
    }
    // The rest of each rival's public army: a share of an active threat is plausibly
    // forward in fog, with the remainder at its cities (or its Settlers). Only the
    // observer's public army strength, diplomacy and sight determine this prior.
    for p in view.players.iter().filter(|p| p.alive && p.team != team) {
        let army = view.army_of(p.id);
        let placed: i32 = state
            .units
            .values()
            .filter(|u| u.owner == p.id)
            .map(|u| army_value(&state, u))
            .sum();
        let mut gap = army - placed;
        let mut kinds: Vec<UnitKind> = state
            .units
            .values()
            .filter(|u| u.owner == p.id && data::unit_stats(u.kind).military)
            .filter(|u| u.kind != UnitKind::Scout)
            .map(|u| u.kind)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if kinds.is_empty() {
            kinds.push(UnitKind::Spearman);
        }
        let mut spots: Vec<Hex> = Vec::new();
        let mut homes: Vec<&City> = state.cities.values().filter(|c| c.owner == p.id).collect();
        homes.sort_by_key(|c| (!c.is_capital, std::cmp::Reverse(c.population), c.id));
        let mut home_hexes: Vec<Hex> = homes.iter().map(|c| c.pos).collect();
        if home_hexes.is_empty() {
            home_hexes = state
                .units
                .values()
                .filter(|u| u.owner == p.id && u.kind == UnitKind::Settler)
                .map(|u| u.pos)
                .collect();
        }
        for ring in 0..=2 {
            for c in &home_hexes {
                let mut ring_hexes = if ring == 0 { vec![*c] } else { c.ring(ring) };
                ring_hexes.sort();
                spots.extend(ring_hexes);
            }
        }
        let front = if view.at_war(me, p.id) || top_threat == Some(p.id) {
            view.cities
                .iter()
                .filter(|c| c.owner == me)
                .min_by_key(|c| {
                    (
                        home_hexes
                            .iter()
                            .map(|h| h.distance(c.pos))
                            .min()
                            .unwrap_or(i32::MAX),
                        c.id,
                    )
                })
                .map(|c| c.pos)
        } else {
            let opponents: BTreeSet<_> = view
                .diplomacy
                .relations
                .iter()
                .filter(|r| r.state == legatum_core::diplomacy::RelationState::War)
                .filter_map(|r| {
                    if r.a == p.team {
                        Some(r.b)
                    } else if r.b == p.team {
                        Some(r.a)
                    } else {
                        None
                    }
                })
                .collect();
            view.cities
                .iter()
                .filter(|c| opponents.contains(&view.team_of(c.owner)))
                .min_by_key(|c| {
                    (
                        home_hexes
                            .iter()
                            .map(|h| h.distance(c.pos))
                            .min()
                            .unwrap_or(i32::MAX),
                        c.id,
                    )
                })
                .map(|c| c.pos)
        };
        let mut forward_spots: Vec<Hex> = if forward_percent > 0 {
            front.map_or_else(Vec::new, |target| {
                let mut candidates: Vec<_> = (0..state.map.tiles.len())
                    .map(|i| state.map.hex_at(i))
                    .filter(|h| {
                        !visible_tile(*h)
                            && state.map.move_cost(*h).is_some()
                            && !occupied.contains(h)
                            && city_owner(&state, *h).is_none_or(|o| o == p.id)
                            && home_hexes
                                .iter()
                                .any(|home| h.distance(*home) <= home.distance(target))
                    })
                    .collect();
                candidates.sort_by_key(|h| {
                    (
                        h.distance(target),
                        home_hexes
                            .iter()
                            .map(|home| home.distance(*h))
                            .min()
                            .unwrap_or(i32::MAX),
                        *h,
                    )
                });
                candidates
            })
        } else {
            Vec::new()
        };
        // A seed-dependent tie rotation gives the two rollout samples different legal
        // positions without biasing them away from the front.
        if forward_spots.len() > 1 {
            let first_distance = front
                .map(|target| forward_spots[0].distance(target))
                .unwrap_or(0);
            let tied = forward_spots
                .iter()
                .take_while(|h| front.is_some_and(|target| h.distance(target) == first_distance))
                .count();
            if tied > 1 {
                forward_spots[..tied].rotate_left(rng.range(0, tied as i64 - 1) as usize);
            }
        }
        let mut forward_gap = gap.max(0) * forward_percent.clamp(0, 100) / 100;
        let mut k = 0usize;
        for (h, forward) in forward_spots
            .into_iter()
            .map(|h| (h, true))
            .chain(spots.into_iter().map(|h| (h, false)))
        {
            if forward && forward_gap <= 0 {
                continue;
            }
            let kind = kinds[k % kinds.len()];
            let id = UnitId(next_unit);
            let unit = fresh_unit(&state, id, p.id, kind, h);
            // Unknown troops carry no inferred XP. Price the reconstructed unit itself,
            // rather than a newly trained Spartan (whose known starting level is one).
            let value = army_value(&state, &unit);
            if gap * 2 < value || value <= 0 {
                break;
            }
            if occupied.contains(&h)
                || visible_tile(h)
                || state.map.move_cost(h).is_none()
                || city_owner(&state, h).is_some_and(|c| c != p.id)
            {
                continue;
            }
            next_unit += 1;
            state.units.insert(id, unit);
            occupied.insert(h);
            gap -= value;
            if forward {
                forward_gap -= value;
            }
            k += 1;
        }
    }
    state.next_unit_id = next_unit;

    // Settler costs: invert our quoted Settler price for the number already trained.
    if let Some(cost) = view
        .cities
        .iter()
        .filter_map(|c| c.detail.as_ref())
        .flat_map(|d| {
            d.options
                .iter()
                .map(|o| (o.item, o.cost))
                .chain(d.unavailable.iter().map(|o| (o.item, o.cost)))
        })
        .find(|(item, _)| {
            matches!(
                item,
                legatum_core::ProductionItem::Unit {
                    unit: UnitKind::Settler
                }
            )
        })
    {
        let (item, cost) = cost;
        for trained in 0..40 {
            state.player_mut(me).settlers_trained = trained;
            if legatum_core::economy::production_cost(&state, me, item) >= cost {
                break;
            }
        }
    }

    // Diplomacy, as public.
    if !view.diplomacy.legacy {
        let d = &view.diplomacy;
        let teams: BTreeSet<TeamId> = view.players.iter().map(|p| p.team).collect();
        let mut s = DiplomacyState::new(teams.iter().copied());
        s.relations = d.relations.clone();
        // These are view-only fields: the state derives them from the Alliances.
        s.proposals = d
            .proposals
            .iter()
            .map(|p| legatum_core::diplomacy::PeaceProposal {
                needs: Vec::new(),
                required_teams: Vec::new(),
                ..p.clone()
            })
            .collect();
        s.replies = d.replies.clone();
        s.betrayals = d.betrayals.clone();
        s.superseded = d.superseded.clone();
        s.peace_cooldowns = d.peace_cooldowns.clone();
        s.gpt_deals = d.gpt_deals.clone();
        s.food_deals = d.food_deals.clone();
        s.concessions = d.concessions.clone();
        // The rules the game runs under: this team's open calls are public to it, the others' unknown.
        s.calls = d.calls.clone();
        s.next_proposal_id = d
            .proposals
            .iter()
            .map(|p| p.id.0 + 1)
            .chain(d.calls.iter().map(|c| c.id.0 + 1))
            .max()
            .unwrap_or(0)
            .max(
                d.replies
                    .iter()
                    .map(|r| r.proposal.id.0 + 1)
                    .max()
                    .unwrap_or(0),
            )
            + 1000;
        s.next_war_id = d
            .relations
            .iter()
            .filter_map(|r| r.war_id)
            .map(|w| w + 1)
            .max()
            .unwrap_or(0)
            + 1000;
        s.next_treaty_id = 1_000_000;
        let mut met = BTreeSet::new();
        for (i, a) in teams.iter().enumerate() {
            for b in teams.iter().skip(i + 1) {
                let pair = (*a.min(b), *a.max(b));
                if (*a != team && *b != team) || d.met.contains(if *a == team { b } else { a }) {
                    met.insert(pair);
                }
            }
        }
        s.contacts = Some(met);
        s.limited = war_record(&state, view);
        state.diplomacy = Some(s);
    }

    // Barbarian camps we know of.
    if setup.barbarians {
        let mut barb = BarbarianState::default();
        for (i, camp) in view.barbarian_camps.iter().enumerate() {
            let guard = state
                .units
                .values()
                .find(|u| u.pos == camp.pos && u.owner.is_barbarian())
                .map(|u| u.id);
            barb.camps.push(Camp {
                id: i as u32,
                pos: camp.pos,
                founded_turn: 1,
                guard,
                scout: None,
                raiders: Vec::new(),
                scout_report: None,
                raid: None,
                next_raid_turn: view.turn,
                next_spawn_turn: view.turn + 10,
                rite: None,
                plunder: 0,
            });
        }
        barb.next_camp_id = barb.camps.len() as u32;
        barb.last_camp_turn = view.turn;
        barb.known
            .insert(team, view.barbarian_camps.iter().map(|c| c.pos).collect());
        state.barbarians = Some(barb);
    }

    // What we've explored and remember; rivals know the land around their own cities.
    let memories: Vec<Option<CityMemory>> = (0..n)
        .map(|i| {
            let h = state.map.hex_at(i);
            view.cities
                .iter()
                .find(|c| c.pos == h)
                .map(|c| memory_of(c, &state))
        })
        .collect();
    {
        let tiles = &view.tiles;
        let map_tiles = state.map.tiles.clone();
        let player = state.player_mut(me);
        player.explored = BitSet::new(n);
        player.tile_memory = vec![None; n];
        for (i, t) in tiles.iter().enumerate().take(n) {
            if t.explored {
                player.explored.set(i);
                player.tile_memory[i] = Some(TileMemory {
                    owner: t.owner,
                    ruin: t.ruin,
                    improved: t.improvement.is_some(),
                    terrain_improvement: t.improvement.and_then(|imp| {
                        let is_res = t
                            .resource
                            .is_some_and(|r| legatum_core::improvements::kind_for(r) == imp.kind);
                        (!is_res).then_some(imp.kind)
                    }),
                    pillaged: t.improvement.is_some_and(|imp| imp.pillaged),
                    city: memories[i].clone(),
                });
            }
        }
        let _ = map_tiles;
    }
    let rival_ids: Vec<PlayerId> = view
        .players
        .iter()
        .filter(|p| p.team != team)
        .map(|p| p.id)
        .collect();
    for id in rival_ids {
        let homes: Vec<Hex> = state.cities_of(id).map(|c| c.pos).collect();
        let mut explored = BitSet::new(n);
        let mut memory = vec![None; n];
        for h in homes {
            for x in h.within(6) {
                if let Some(i) = state.map.index(x) {
                    explored.set(i);
                    let tile = &state.map.tiles[i];
                    memory[i] = Some(TileMemory {
                        owner: tile.owner,
                        ruin: tile.ruin,
                        improved: tile.improved,
                        terrain_improvement: tile.terrain_improvement,
                        pillaged: tile.pillaged,
                        city: state.city_at(x).map(CityMemory::from),
                    });
                }
            }
        }
        let player = state.player_mut(id);
        player.explored = explored;
        player.tile_memory = memory;
    }
    grant_known_sight(&mut state, view);
    legatum_core::visibility::update_explored(&mut state);
    state
}

/// The record of a finished mission in a determinized state.
fn finished_mission(
    city: CityId,
    city_name: String,
    since: Option<u32>,
    scoring: bool,
    view: &PlayerView,
) -> legatum_core::missions::MissionRecord {
    legatum_core::missions::MissionRecord {
        fires: Default::default(),
        city,
        city_name,
        started: since.unwrap_or(view.turn),
        base_population: 0,
        base_gold: 0,
        active: false,
        done: since,
        scoring,
        counts: Vec::new(),
        ran: None,
        auto: false,
        cut_off: false,
        targets: Vec::new(),
        demand: None,
        travellers: Default::default(),
        gifts: Default::default(),
        done_in: None,
    }
}

/// Keep in sight, for this turn only, each rival unit the view shows on a visible tile that nothing
/// rebuilt here sees, such as one that attacked us from the fog. Uses the rules' own one-tile,
/// one-turn sight (`visibility::settle_attack_reveals`), so a playout can return fire and then loses it.
pub(crate) fn grant_known_sight(state: &mut GameState, view: &PlayerView) {
    let team = state.team_of(view.me);
    let Some(last_turn) = state.turn.checked_sub(1) else {
        return;
    };
    let mut seen = None;
    for u in &view.units {
        if view.team_of(u.owner) == team || !view.tile(u.pos).is_some_and(|t| t.visible) {
            continue;
        }
        let Some(pos) = state.units.get(&u.id).map(|unit| unit.pos) else {
            continue;
        };
        let seen = seen.get_or_insert_with(|| legatum_core::visibility::visible_tiles(state, team));
        if state.map.index(pos).is_some_and(|i| !seen.get(i)) {
            let unit = state.units.get_mut(&u.id).expect("unit from the view");
            unit.attack_revealed_to = [team].into();
            unit.attack_revealed_turn = Some(last_turn);
            unit.attack_revealed_at = Some(pos);
        }
    }
}

fn memory_of(c: &CityView, state: &GameState) -> CityMemory {
    let live = state.cities.get(&c.id);
    CityMemory {
        id: c.id,
        owner: c.owner,
        name: c.name.clone(),
        population: live.map_or(c.population, |l| l.population),
        hp: c.hp,
        walls: c.walls,
        walls_level: c.walls_level,
        walls_upgrades: c.walls_upgrades,
        walls_damage: (c.walls_max_hp - c.walls_hp).max(0),
        citadel: c.citadel,
        star_fort: c.star_fort,
        has_workshop: c.has_workshop,
        has_forge: c.has_forge,
        has_air_defence: c.has_air_defence,
        walls_breached_by: live.and_then(|l| l.walls_breached_by),
        constantinople_walls: c.constantinople_walls,
        is_capital: c.is_capital,
        razing: c.razing,
    }
}

/// Whose original capital stands is public, and a capitals victory turns on it. One we have not
/// seen is an unseen city of its founder's, else one an enemy of theirs holds.
fn place_unseen_capitals(
    state: &mut GameState,
    cities: &mut FlatMap<CityId, City>,
    view: &PlayerView,
    first_unseen: CityId,
) {
    for p in view.players.iter().filter(|p| p.alive) {
        if !p.capital_stands {
            // With no founding on record, an empire counts as not having had a capital yet.
            state.history.chronicle.push(Chronicle::Founded {
                turn: 1,
                player: p.id,
                city: String::new(),
            });
            continue;
        }
        let known = cities.values().any(|c| {
            c.original_capital
                && c.founder == p.id
                && view.team_of(c.occupied_from.unwrap_or(c.owner)) == p.team
        });
        if known {
            continue;
        }
        let free = |c: &&City| c.id >= first_unseen && !c.original_capital;
        let site = (cities.values().filter(free))
            .find(|c| c.owner == p.id)
            .or_else(|| (cities.values().filter(free)).find(|c| view.at_war(p.id, c.owner)))
            .map(|c| c.id);
        let seated = cities.values().any(|c| c.owner == p.id && c.is_capital);
        if let Some(c) = site.and_then(|id| cities.get_mut(&id)) {
            c.original_capital = true;
            c.founder = p.id;
            if c.owner == p.id {
                c.is_capital |= !seated;
            } else {
                c.occupied_from = Some(p.id);
                c.is_capital = false;
            }
        }
    }
}

pub(crate) fn city_from_view(c: &CityView, turn: u32, me: PlayerId) -> City {
    let mut buildings: KindSet<BuildingKind> = KindSet::new();
    if c.walls {
        buildings.insert(BuildingKind::Walls);
    }
    if c.has_forge {
        buildings.insert(BuildingKind::Forge);
    } else if c.has_workshop {
        buildings.insert(BuildingKind::Workshop);
    }
    if c.has_air_defence {
        buildings.insert(BuildingKind::AirDefence);
    }
    if c.constantinople_walls {
        buildings.insert(BuildingKind::WallsOfConstantinople);
    }
    let mut city = City {
        last_attacked_turn: None,
        id: c.id,
        owner: c.owner,
        founder: c.founder.unwrap_or(c.owner),
        name: c.name.clone(),
        pos: c.pos,
        population: c.population.max(1),
        food_stored: 0,
        production_stored: 0,
        producing: None,
        production_banked: Vec::new(),
        walls_fraction: 0,
        production_queue: Vec::new(),
        production_queue_notified: BTreeSet::new(),
        last_purchase_turn: None,
        bought: None,
        buildings,
        walls_level: c.walls_level,
        walls_upgrades: c.walls_upgrades,
        walls_damage: (c.walls_max_hp - c.walls_hp).max(0),
        hp: c.hp,
        tiles_claimed: 0,
        grown_tiles: Vec::new(),
        is_capital: c.is_capital,
        original_capital: c.original_capital,
        greece_captive_paid: if !c.greece_captive_tech && c.owner != me {
            [me].into_iter().collect()
        } else {
            Default::default()
        },
        occupied_from: c
            .occupied_from
            .or((c.owner == me).then_some(c.occupation_lock).flatten())
            .or(c.freed_for),
        walls_breached_by: c.walls_breached.then_some(me),
        founded_turn: 1,
        resistance: 0,
        razing: c.razing,
        governor_pick: (c.detail.as_ref())
            .filter(|d| d.governed)
            .and_then(|d| d.producing),
        forge_declined: false,
    };
    if let Some(d) = &c.detail {
        city.food_stored = d.food_stored;
        city.production_stored = d.production_stored;
        city.producing = d.producing;
        city.production_banked = d.production_banked.clone();
        city.production_queue = d.production_queue.clone();
        city.buildings = d.buildings.iter().copied().collect();

        city.resistance = d.resistance;
        let mut grown: Vec<Hex> = d
            .territory
            .iter()
            .copied()
            .filter(|h| h.distance(c.pos) >= 2)
            .collect();
        grown.sort_by_key(|h| (h.distance(c.pos), *h));
        grown.truncate((c.population - 1).max(0) as usize);
        city.grown_tiles = grown;
        city.founded_turn = turn.saturating_sub(1).max(1);
    }
    city
}

pub(crate) fn unit_from_view(u: &UnitView, view: &PlayerView) -> Unit {
    let faction = if u.owner.is_barbarian() {
        legatum_core::Faction::India
    } else {
        view.faction_of(u.owner)
    };
    let xp = u.xp.unwrap_or_else(|| {
        legatum_core::rules::promotion::threshold_for(faction, u.level).unwrap_or(0)
    });
    Unit {
        id: u.id,
        owner: u.owner,
        kind: u.kind,
        pos: u.pos,
        hp: u.hp,
        moves_left: u.moves_left,
        goto: u.goto,
        path: u.path.clone(),
        path_stop_on_block: false,
        automation: u.automation,
        standing_order: u.standing_order,
        needs_orders: u.needs_orders,
        blocked_turns: 0,
        attack_target: u.attack_target,
        siege: u.siege,
        xp,
        promotions: u.promotions.clone(),
        name: u.name.clone(),
        record: u.record.clone().unwrap_or_default(),
        fortify: u.fortify,
        acted: false,
        created_turn: u.created_turn.unwrap_or(1),
        attack_revealed_to: BTreeSet::new(),
        attack_revealed_turn: None,
        attack_revealed_at: None,
    }
}

pub(crate) fn fresh_unit(
    state: &GameState,
    id: UnitId,
    owner: PlayerId,
    kind: UnitKind,
    pos: Hex,
) -> Unit {
    Unit {
        id,
        owner,
        kind,
        pos,
        hp: data::UNIT_HP,
        moves_left: state.unit_moves_for(owner, kind),
        goto: None,
        path: Vec::new(),
        path_stop_on_block: false,
        automation: None,
        standing_order: None,
        needs_orders: false,
        blocked_turns: 0,
        attack_target: None,
        siege: false,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
        fortify: 0,
        acted: false,
        created_turn: 1,
        attack_revealed_to: BTreeSet::new(),
        attack_revealed_turn: None,
        attack_revealed_at: None,
    }
}

/// A unit's share of the Strongest Army title.
fn army_value(state: &GameState, u: &Unit) -> i32 {
    legatum_core::army::unit_value(state, u)
}

/// An unseen site for a rival city: land we can't see, at least four hexes from every city,
/// as close as possible to what we know of its owner (anywhere unseen if nothing).
fn city_site(
    state: &GameState,
    cities: &FlatMap<CityId, City>,
    anchors: &[Hex],
    visible: &impl Fn(Hex) -> bool,
    view: &PlayerView,
    rng: &mut Rng,
) -> Option<Hex> {
    let mine: Vec<Hex> = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me)
        .map(|c| c.pos)
        .collect();
    let mut best: Vec<(i32, Hex)> = Vec::new();
    for i in 0..state.map.len() {
        let h = state.map.hex_at(i);
        let tile = &state.map.tiles[i];
        if tile.terrain.move_cost().is_none()
            || visible(h)
            || tile
                .owner
                .is_some_and(|o| anchors.is_empty() || state.player(o).team == view.team)
            || cities.values().any(|c| c.pos.distance(h) < 4)
        {
            continue;
        }
        let score = if anchors.is_empty() {
            // Nothing known: anywhere unseen, away from our own cities.
            -mine
                .iter()
                .map(|m| m.distance(h).min(12))
                .min()
                .unwrap_or(12)
        } else {
            anchors.iter().map(|a| a.distance(h)).min().unwrap_or(0)
        };
        best.push((score, h));
    }
    best.sort();
    let top = best.first()?.0;
    let ties: Vec<Hex> = best
        .iter()
        .take_while(|(s, _)| *s <= top + 1)
        .map(|(_, h)| *h)
        .collect();
    Some(ties[rng.range(0, ties.len() as i64 - 1) as usize])
}

/// The seat's chance to win in `state`, scored from its own view (a finished game is
/// 10,000 for a win and 0 otherwise).
pub fn chance_in(state: &GameState, me: PlayerId) -> i32 {
    chance_in_with(
        state,
        me,
        &crate::DecisionParams::builtin_for(state.player(me).faction),
    )
}

/// Search leaf using the same relative-position genes as the live plan scorer.
pub fn chance_in_with(state: &GameState, me: PlayerId, decisions: &crate::DecisionParams) -> i32 {
    let team = state.team_of(me);
    if state.finished {
        return if state.winner == Some(team) {
            10_000
        } else {
            0
        };
    }
    if !state
        .team_members(team)
        .iter()
        .any(|p| state.player(*p).alive)
    {
        return 0;
    }
    WinFacts::of(&legatum_core::ai_view(state, me))
        .with_relative(decisions)
        .search_chance()
}

/// Economy buildings a determinized rival city may be given, cheapest first.
const ECONOMY_BUILDINGS: [BuildingKind; 5] = [
    BuildingKind::Workshop,
    BuildingKind::Market,
    BuildingKind::Forge,
    BuildingKind::Bank,
    BuildingKind::Factory,
];

/// Give rival cities economy buildings (only those their sampled technology allows) until
/// each rival's economy value reaches its public value. Without this the
/// determinized rivals hold no buildings and run 20-40% under their real economy mid-game.
pub fn calibrate_economy(state: &mut GameState, view: &PlayerView) {
    for p in view
        .players
        .iter()
        .filter(|p| p.alive && p.team != view.team)
    {
        let target = view.economy_of(p.id);
        let techs = state.player(p.id).techs.clone();
        let faction = state.player(p.id).faction;
        let allowed: Vec<BuildingKind> = ECONOMY_BUILDINGS
            .into_iter()
            .filter(|b| {
                state
                    .setup
                    .rule_experiments
                    .building_stats_for(faction, *b)
                    .requires
                    .is_none_or(|t| techs.contains(&t))
            })
            .collect();
        for _ in 0..64 {
            let now = legatum_core::scoring::economy_value(state, p.id);
            if now >= target {
                break;
            }
            // The city with the fewest buildings (largest first on ties) that can take one.
            let pick = state
                .cities
                .values()
                .filter(|c| c.owner == p.id)
                .filter_map(|c| {
                    allowed
                        .iter()
                        .find(|b| !c.buildings.contains(b))
                        .map(|b| (c.buildings.len(), std::cmp::Reverse(c.population), c.id, *b))
                })
                .min();
            let Some((_, _, id, building)) = pick else {
                break;
            };
            if let Some(c) = state.cities.get_mut(&id) {
                c.buildings.insert(building);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::{AiDifficulty, GameSetup, Hex, PlayerId, Terrain, handicap, view};

    /// The sampled map may have put Silicon under land whose Iron we saw run out.
    #[test]
    fn land_known_to_be_worked_out_holds_nothing_in_a_sample() {
        use legatum_core::resources::{DepositSize, Resource};
        let mut real = game::new_game(&GameSetup::all_ai(42));
        let me = real.players[0].id;
        let at = view::player_view(&real, me)
            .tiles
            .iter()
            .position(|t| t.explored && t.resource.is_none())
            .unwrap();
        real.map.tiles[at].emptied = Some(Resource::Iron);
        real.players[0].techs.extend(legatum_core::TechId::ALL);
        let pv = view::player_view(&real, me);
        let mut prior = prior_map(&pv, 7);
        prior.map.tiles[at].resource = Some(Resource::Silicon);
        prior.map.tiles[at].deposit_size = DepositSize::Vast;
        let tile = &determinize(&pv, &prior, 7).map.tiles[at];
        assert_eq!((tile.resource, tile.emptied), (None, Some(Resource::Iron)));
        assert_eq!((tile.deposit_size, tile.dug), (DepositSize::Medium, 0));
    }

    /// A battle plan must reckon with the strengths its own turn will use.
    #[test]
    fn determinize_keeps_every_seats_handicap() {
        let mut setup = GameSetup::all_ai(42);
        let levels = [
            AiDifficulty::VeryEasy,
            AiDifficulty::Easy,
            AiDifficulty::Normal,
        ];
        for (p, level) in setup.players.iter_mut().zip(levels.into_iter().cycle()) {
            p.difficulty = level;
        }
        setup.players[3].is_human = true;
        let real = game::new_game(&setup);
        for me in &real.players {
            let pv = view::player_view(&real, me.id);
            let sampled = determinize(&pv, &prior_map(&pv, 7), 7);
            for p in &real.players {
                assert_eq!(handicap::of(&sampled, p.id), handicap::of(&real, p.id));
            }
            let barbarians = PlayerId::BARBARIAN;
            assert_eq!(
                handicap::of(&sampled, barbarians),
                handicap::of(&real, barbarians)
            );
        }
        assert_eq!(handicap::of(&real, PlayerId(3)), handicap::Handicap::NONE);
        assert_ne!(
            handicap::of(&real, PlayerId(0)),
            handicap::of(&real, PlayerId(1))
        );
    }

    /// The search's own empire finishes Recursive AI again, then converts as the player chose.
    #[test]
    fn a_repeat_of_recursive_ai_ends_in_the_conversion_the_player_chose() {
        let mut real = game::new_game(&GameSetup::all_ai(42));
        real.setup.rule_experiments.industry = true;
        let me = PlayerId(0);
        let cost = legatum_core::recursive_ai::cost(real.setup.rule_experiments);
        let player = real.player_mut(me);
        player.techs.extend(legatum_core::TechId::ALL);
        player.science_conversion = legatum_core::ScienceConversion::Production;
        player.recursive_ai = legatum_core::recursive_ai::Repeats {
            done: 1,
            under_way: true,
        };
        player.science_stored = cost;
        let prior = Prior {
            map: real.map.clone(),
            starts: Vec::new(),
        };
        let state = determinize(&view::player_view(&real, me), &prior, 1);
        let mine = state.player(me);
        assert!(mine.research_queue.is_empty());
        assert_eq!(mine.recursive_ai, real.player(me).recursive_ai);
        assert_eq!(legatum_core::validation::check_state(&state), Ok(()));
        let (next, _) = legatum_core::resolve_turn(&state, &Default::default());
        let mine = next.player(me);
        assert_eq!(
            (mine.recursive_ai.done, mine.recursive_ai.under_way),
            (2, false)
        );
        assert_eq!(
            mine.science_conversion,
            legatum_core::ScienceConversion::Production
        );
    }

    #[test]
    fn determinize_keeps_fog_boundary_river_edges_symmetric_for_wet_and_dry_known_sides() {
        let setup = GameSetup::all_ai(42);
        let mut prior_state = game::new_game(&setup);
        let mut real = prior_state.clone();

        let known_wet = Hex::new(5, 5);
        let hidden_from_wet = Hex::new(6, 5);
        let wet_dir = known_wet.direction_to(hidden_from_wet).unwrap();
        let wet_opp = (wet_dir + 3) % 6;

        let known_dry = Hex::new(5, 6);
        let hidden_from_dry = Hex::new(6, 6);
        let dry_dir = known_dry.direction_to(hidden_from_dry).unwrap();
        let dry_opp = (dry_dir + 3) % 6;

        // Real world: known_wet has a river edge toward hidden_from_wet; known_dry has none.
        real.map.get_mut(known_wet).unwrap().terrain = Terrain::Plains;
        real.map.get_mut(known_wet).unwrap().river = 1 << wet_dir;
        real.map.get_mut(hidden_from_wet).unwrap().terrain = Terrain::Plains;
        real.map.get_mut(hidden_from_wet).unwrap().river = 1 << wet_opp;
        real.map.get_mut(known_dry).unwrap().terrain = Terrain::Plains;
        real.map.get_mut(known_dry).unwrap().river = 0;
        real.map.get_mut(hidden_from_dry).unwrap().terrain = Terrain::Plains;
        real.map.get_mut(hidden_from_dry).unwrap().river = 0;

        // Prior disagrees on both hidden neighbors: sampled Coast with no river next to known_wet,
        // and a phantom river edge next to known_dry.
        prior_state.map.get_mut(hidden_from_wet).unwrap().terrain = Terrain::Coast;
        prior_state.map.get_mut(hidden_from_wet).unwrap().river = 0;
        prior_state.map.get_mut(hidden_from_dry).unwrap().terrain = Terrain::Plains;
        prior_state.map.get_mut(hidden_from_dry).unwrap().river = 1 << dry_opp;
        let prior = Prior {
            map: prior_state.map,
            starts: Vec::new(),
        };

        let mut pv = view::player_view(&real, PlayerId(0));
        // Mark known_* as explored and hidden_* as unexplored.
        for h in [known_wet, known_dry] {
            let i = pv.index(h).unwrap();
            pv.tiles[i].explored = true;
            pv.tiles[i].terrain = Some(Terrain::Plains);
            pv.tiles[i].river = real.map.get(h).unwrap().river;
        }
        for h in [hidden_from_wet, hidden_from_dry] {
            let i = pv.index(h).unwrap();
            pv.tiles[i].explored = false;
            pv.tiles[i].terrain = None;
            pv.tiles[i].river = 0;
        }

        let sampled = determinize(&pv, &prior, 99);

        // Wet known side: hidden neighbor must have the matching opposite bit and land terrain.
        let sw = sampled.map.get(known_wet).unwrap();
        let shw = sampled.map.get(hidden_from_wet).unwrap();
        assert_ne!(sw.river & (1 << wet_dir), 0);
        assert_ne!(
            shw.river & (1 << wet_opp),
            0,
            "hidden neighbor must mirror wet known river edge"
        );
        assert!(
            shw.terrain.is_land(),
            "known river edge must not point into sampled water"
        );

        // Dry known side: hidden neighbor must have its phantom opposite river bit cleared.
        let sd = sampled.map.get(known_dry).unwrap();
        let shd = sampled.map.get(hidden_from_dry).unwrap();
        assert_eq!(sd.river & (1 << dry_dir), 0);
        assert_eq!(
            shd.river & (1 << dry_opp),
            0,
            "hidden neighbor must clear phantom river bit across dry known edge"
        );
    }

    #[test]
    fn determinize_preserves_observed_river_bridges_and_roaded_flag() {
        let setup = GameSetup::all_ai(43);
        let prior_state = game::new_game(&setup);
        let mut real = prior_state.clone();
        let a = Hex::new(4, 4);
        let b = Hex::new(5, 4);
        let dir = a.direction_to(b).unwrap();
        real.map.get_mut(a).unwrap().terrain = Terrain::Plains;
        real.map.get_mut(b).unwrap().terrain = Terrain::Plains;
        real.map.set_river_edge(a, dir);
        real.map.get_mut(a).unwrap().road = 1 << dir;
        real.map.get_mut(b).unwrap().road = 1 << ((dir + 3) % 6);
        real.map.roaded = true;
        assert_eq!(real.map.step_cost(a, b), Some(1));

        let prior = Prior {
            map: prior_state.map,
            starts: Vec::new(),
        };
        assert!(!prior.map.has_roads());

        let mut pv = view::player_view(&real, PlayerId(0));
        for h in [a, b] {
            let i = pv.index(h).unwrap();
            let rt = real.map.get(h).unwrap();
            pv.tiles[i].explored = true;
            pv.tiles[i].visible = true;
            pv.tiles[i].terrain = Some(rt.terrain);
            pv.tiles[i].river = rt.river;
            pv.tiles[i].road = rt.road;
        }

        let sampled = determinize(&pv, &prior, 101);
        assert!(
            sampled.map.has_roads(),
            "sampled map must set roaded when observed roads are copied"
        );
        assert!(
            sampled.map.is_bridged(a, b),
            "sampled map must preserve observed two-sided river bridge"
        );
        assert_eq!(
            sampled.map.step_cost(a, b),
            real.map.step_cost(a, b),
            "sampled crossing cost across an observed bridge must match the real map"
        );
    }

    /// A wonder stays its builder's in a sampled state, whoever holds the city, so the search knows
    /// it can't be built twice and what retaking it is worth.
    #[test]
    fn determinize_keeps_the_wonders_seen_and_who_built_them() {
        use legatum_core::landmarks::{self, Landmark};
        let (me, rival) = (PlayerId(0), PlayerId(1));
        let mut real = game::new_game(&GameSetup::all_ai(42));
        let [mine, theirs] = [me, rival].map(|p| real.cities_of(p).next().unwrap().id);
        let site = |s: &GameState, c: CityId, i: usize| s.cities[&c].pos.neighbors()[i];
        // Mine, one I built that the rival holds now, and one of the rival's that I never saw.
        let (home, lost, unseen) = (
            site(&real, mine, 0),
            site(&real, theirs, 0),
            site(&real, theirs, 3),
        );
        for (tile, owner, city, of, building) in [
            (home, me, mine, me, BuildingKind::GreatLibrary),
            (lost, rival, theirs, me, BuildingKind::MaribDam),
            (unseen, rival, theirs, rival, BuildingKind::GrandCanal),
        ] {
            let t = real.map.get_mut(tile).unwrap();
            (t.owner, t.city) = (Some(owner), Some(city));
            t.landmark = Some(Landmark { building, city, of });
        }
        let i = real.map.index(lost).unwrap();
        real.player_mut(me).explored.set(i);
        let pv = view::player_view(&real, me);
        assert!(!pv.tiles[pv.index(unseen).unwrap()].explored);
        // The sampled land starts from a map that has the hidden wonder: it must not leak.
        let prior = Prior {
            map: real.map.clone(),
            starts: Vec::new(),
        };
        let sampled = determinize(&pv, &prior, 7);
        for (tile, owner) in [(home, me), (lost, rival)] {
            let (t, was) = (sampled.map.get(tile).unwrap(), real.map.get(tile).unwrap());
            assert_eq!((t.landmark, t.owner), (was.landmark, Some(owner)));
        }
        assert!(landmarks::built(&sampled, me, BuildingKind::GreatLibrary));
        assert!(landmarks::built(&sampled, me, BuildingKind::MaribDam));
        assert_eq!(sampled.map.get(unseen).unwrap().landmark, None);
        assert!(!landmarks::built(&sampled, rival, BuildingKind::GrandCanal));
        assert_eq!(legatum_core::validation::check_state(&sampled), Ok(()));
    }

    /// A state sampled from a view that shows one of the rival's two cities, and a finished mission
    /// whose city it does not name.
    fn unnamed_mission(status: legatum_core::missions::Status) -> GameState {
        use crate::fixture::{ENEMY, ME, ViewBuilder, off};
        use legatum_core::missions::MissionView;
        let mut v = ViewBuilder::new(24, 12)
            .city(1, ME, off(3, 3), 5)
            .city(2, ENEMY, off(12, 3), 4)
            .build();
        // The east, where the rival's other city can be, is out of sight.
        for (i, t) in v.tiles.iter_mut().enumerate() {
            t.visible = i % 24 < 15;
        }
        v.players.iter_mut().find(|p| p.id == ENEMY).unwrap().cities = 2;
        v.missions.push(MissionView {
            demand: None,
            targets: Vec::new(),
            travellers: Default::default(),
            gifts_back: Default::default(),
            player: ENEMY,
            chapter: 4,
            route: 1,
            status,
            blocker: None,
            city: None,
            city_name: None,
            since: Some(3),
            prize_given: false,
            prize_use: None,
            muster: None,
            deeds: vec![],
            stand_in: None,
            next: None,
            cities: vec![],
        });
        let prior = Prior {
            map: Map::new(24, 12, Terrain::Grassland),
            starts: Vec::new(),
        };
        determinize(&v, &prior, 7)
    }

    fn rivals_record(s: &GameState) -> &legatum_core::missions::MissionRecord {
        let slot = legatum_core::missions::Slot::new(4, 1).unwrap();
        &s.player(crate::fixture::ENEMY).missions[&slot.key()]
    }

    /// A lost mission stays lost through a rollout's turns: we don't know its city, so nothing
    /// says the rival has it back.
    #[test]
    fn a_rivals_lost_mission_in_an_unknown_city_stays_lost() {
        let mut s = unnamed_mission(legatum_core::missions::Status::Lost);
        for _ in 0..2 {
            s = legatum_core::resolve_turn(&s, &Default::default()).0;
            assert!(!rivals_record(&s).scoring, "the lost VP came back");
        }
    }

    /// A scoring mission in an unknown city is tied to one we have not seen, and keeps scoring.
    #[test]
    fn a_rivals_mission_in_an_unknown_city_is_not_moved_to_one_we_see() {
        let mut s = unnamed_mission(legatum_core::missions::Status::Scored);
        let city = rivals_record(&s).city;
        assert_ne!(city, CityId(2));
        assert_eq!(s.cities[&city].owner, crate::fixture::ENEMY);
        for _ in 0..2 {
            s = legatum_core::resolve_turn(&s, &Default::default()).0;
            assert!(rivals_record(&s).scoring);
        }
    }

    const WRITING: TechId = TechId::Writing;

    /// Three empires at Peace, joined by roads. The first, whose view is sampled, lacks Writing.
    fn joined_empires() -> GameState {
        let s = crate::fixture::peaceful_deals_game(3);
        assert!((s.players.iter()).all(|p| !p.techs.contains(&WRITING)));
        s
    }

    fn price(v: &PlayerView, tech: TechId) -> &view::TechOption {
        let mut listed = v.research.catalog.iter();
        listed.find(|o| o.tech == tech).expect("every technology")
    }

    /// The view of the first empire, and the view it has of the state sampled from it.
    fn sampled(real: &GameState) -> (PlayerView, GameState, PlayerView) {
        let me = PlayerId(0);
        let pv = view::player_view(real, me);
        let state = determinize(&pv, &prior_map(&pv, 7), 7);
        let again = view::player_view(&state, me);
        (pv, state, again)
    }

    /// The search pays what the player would (#4797).
    #[test]
    fn a_sampled_technology_costs_what_the_view_says() {
        let mut real = joined_empires();
        let (undiscounted, _, _) = sampled(&real);
        for givers in 1..=2 {
            real.player_mut(PlayerId(givers)).techs.insert(WRITING);
            let (pv, _, again) = sampled(&real);
            let (shown, paid) = (price(&pv, WRITING), price(&again, WRITING));
            assert_eq!(shown.cheaper_from.len(), givers as usize);
            assert!(shown.cost.total < price(&undiscounted, WRITING).cost.total);
            assert_eq!(paid.cost.total, shown.cost.total);
            assert_eq!(paid.cheaper_from, shown.cheaper_from);
        }
    }

    /// The public count says how many others know a technology, never which. An empire no road joins
    /// is not given it, and with nobody to make anything cheaper every rival knows what we know.
    #[test]
    fn a_sampled_rival_knows_only_what_the_view_names() {
        let mut real = joined_empires();
        let (pv, state, again) = sampled(&real);
        for rival in [PlayerId(1), PlayerId(2)] {
            assert_eq!(state.player(rival).techs, real.player(PlayerId(0)).techs);
        }
        assert_eq!(price(&again, WRITING).cost, price(&pv, WRITING).cost);

        // Both rivals know Writing. The road to the second is gone.
        let far = real.cities_of(PlayerId(2)).next().unwrap().pos;
        real.map.get_mut(far).unwrap().road = 0;
        for rival in [PlayerId(1), PlayerId(2)] {
            real.player_mut(rival).techs.insert(WRITING);
        }
        let (pv, state, again) = sampled(&real);
        assert_eq!(price(&pv, WRITING).known_by, 2);
        assert_eq!(price(&pv, WRITING).cheaper_from, [PlayerId(1)]);
        assert!(state.player(PlayerId(1)).techs.contains(&WRITING));
        assert!(!state.player(PlayerId(2)).techs.contains(&WRITING));
        assert_eq!(price(&again, WRITING).cost, price(&pv, WRITING).cost);
    }

    /// A later technology comes with its requirements: the view names those we lack, and a teammate
    /// also gets those we know. One the view doesn't name is not made up.
    #[test]
    fn a_sampled_empire_has_what_its_technologies_require() {
        use legatum_core::eras;
        let (me, other, late) = (PlayerId(0), PlayerId(1), TechId::Engineering);
        for teammate in [false, true] {
            let mut real = joined_empires();
            if teammate {
                let team = real.team_of(me);
                real.player_mut(other).team = team;
                real.setup.players[1].team = team;
            }
            let rules = real.setup.rule_experiments;
            let path = eras::research_path(rules, &real.player(other).techs, late);
            assert!(path.len() > 1);
            real.player_mut(other).techs.extend(path.iter().copied());
            let (pv, state, again) = sampled(&real);
            for tech in &path {
                assert_eq!(price(&pv, *tech).cheaper_from, [other]);
                assert_eq!(price(&again, *tech).cost, price(&pv, *tech).cost);
            }
            let techs = &state.player(other).techs;
            assert!(
                (path.iter()).all(|t| eras::missing_prerequisites(rules, techs, *t).is_empty())
            );

            let mut pv = pv;
            let unnamed = path[0];
            let listed = pv.research.catalog.iter_mut().find(|o| o.tech == unnamed);
            listed.unwrap().cheaper_from.clear();
            let state = determinize(&pv, &prior_map(&pv, 7), 7);
            assert!(!state.player(other).techs.contains(&unnamed));
        }
    }

    /// Egypt starts with Bronze Working, which its people skip, so the view never names Egypt for it.
    /// A sampled Egypt that knows Iron Working has it too, and still makes only Iron Working cheaper.
    #[test]
    fn a_sampled_rival_has_the_requirements_its_people_skip() {
        use legatum_core::economy;
        let (bronze, iron) = (TechId::BronzeWorking, TechId::IronWorking);
        let mut real = joined_empires();
        for p in &mut real.players {
            p.techs.remove(&bronze);
            p.techs.remove(&iron);
        }
        let egypt = PlayerId(1);
        real.setup.players[1].faction = Faction::Egypt;
        real.player_mut(egypt).faction = Faction::Egypt;
        let rules = real.setup.rule_experiments;
        assert!(data::tech_skipped(rules, Faction::Egypt, bronze));
        real.player_mut(egypt).techs.extend([bronze, iron]);

        let (pv, state, again) = sampled(&real);
        assert_eq!(price(&pv, iron).cheaper_from, [egypt]);
        assert!(price(&pv, bronze).cheaper_from.is_empty());
        assert!(state.player(egypt).techs.contains(&iron));
        assert!(!economy::tech_available(&state, egypt, bronze));
        for tech in [bronze, iron] {
            assert_eq!(price(&again, tech).cost, price(&pv, tech).cost);
            assert_eq!(
                price(&again, tech).cheaper_from,
                price(&pv, tech).cheaper_from
            );
        }
    }

    /// A search world keeps the exact Printing Press radius and next-ring countdown,
    /// without restarting the clock when resolving rollout turns.
    #[test]
    fn determinize_preserves_printing_press_radius_and_next_ring_turn() {
        let mut real = game::new_game(&GameSetup::all_ai(42));
        let me = PlayerId(0);
        let team = real.team_of(me);
        real.turn = 108;
        real.player_mut(me).techs.insert(TechId::PrintingPress);
        real.printing_press_start.insert(team, 100);

        let pv = view::player_view(&real, me);
        assert_eq!(
            pv.map_expansion,
            Some(legatum_core::view::MapExpansionView {
                radius: 6,
                turns_to_next_ring: 3,
            })
        );
        let sampled = determinize(&pv, &prior_map(&pv, 7), 7);
        assert_eq!(sampled.printing_press_start.get(&team), Some(&100));
        let sampled_view = view::player_view(&sampled, me);
        assert_eq!(sampled_view.map_expansion, pv.map_expansion);

        // Resolving 3 turns (108, 109, 110 -> planning turn 111) advances radius 6 -> 7 on turn 110.
        let mut cur = sampled;
        for expected_next in [2, 1] {
            cur = legatum_core::resolve_turn(&cur, &Default::default()).0;
            assert_eq!(cur.printing_press_start.get(&team), Some(&100));
            assert_eq!(
                view::player_view(&cur, me).map_expansion,
                Some(legatum_core::view::MapExpansionView {
                    radius: 6,
                    turns_to_next_ring: expected_next,
                })
            );
        }
        cur = legatum_core::resolve_turn(&cur, &Default::default()).0;
        assert_eq!(
            view::player_view(&cur, me).map_expansion,
            Some(legatum_core::view::MapExpansionView {
                radius: 7,
                turns_to_next_ring: 5,
            })
        );
    }
}
