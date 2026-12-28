//! Gen 2 Batched Real-Engine Tactical Combat RL Environment Server (`#1122`).
//!
//! Upgrades over Gen 1:
//! - `FEAT_DIM = 24`: adds exact `PlayerView`-only `forecast_attack_mode` combat odds
//!   (`city_melee_win_chance`, `best_enemy_kill_chance`, `expected_city_dmg`, `allies_near_city`).
//! - `NUM_ACTIONS = 12`: adds `Ranged Focus City-First`, `Smart Charge City (odds>=50% or low HP)`,
//!   `High-Ground / Cover Advance`, and `Kill-Confirm Adjacent Enemy`.
//! - Supports `--expert-oracle` mode for Behavior Cloning (BC) warm-start before PPO fine-tuning.

use legatum_ai::search::{SearchBrain, SearchConfig};
use legatum_ai::{Brain, ScriptedBrain};
use legatum_core::kind_set::KindSet;
use legatum_core::{
    AiDifficulty, BuildingKind, CityId, Event, Faction, GameSetup, GameState, Hex, Order, PlayerId,
    TeamId, TechId, Terrain, UnitKind,
    data::{self, FORTIFY_MAX},
    forecast::{AttackMode, forecast_attack_mode},
    game::{blank_game, new_game, spawn_unit},
    los, player_view,
    rules::{is_military, resolve_turn},
    state::{City, Map},
    view::UnitView,
};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::io::{self, Read, Write};

const WIDTH: i32 = 24;
const HEIGHT: i32 = 15;
const CITY_COL: i32 = 12;
const CITY_ROW: i32 = 7;
const LIMIT: u32 = 12;

const MAX_ENTITIES: usize = 16;
const FEAT_DIM: usize = 24;
const MAX_OWN: usize = 8;
const NUM_ACTIONS: usize = 12;

#[derive(Clone, Copy)]
struct ArenaSpec {
    era: u8,
    mix: u8,
    n_attackers: usize,
    walls: bool,
    garrison: usize,
    garrison_ranged: bool,
    ground: u8,
    dist: i32,
    city_hp: i32,
    faction: Faction,
}

fn era_tier(era: u8) -> u8 {
    match era {
        0 => 0,
        1 => 1,
        _ => 3,
    }
}

fn era_melee(era: u8) -> UnitKind {
    match era {
        0 => UnitKind::Spearman,
        1 => UnitKind::Phalangite,
        _ => UnitKind::Musketman,
    }
}

fn era_ranged(era: u8) -> UnitKind {
    match era {
        0 => UnitKind::Archer,
        1 => UnitKind::CompositeArcher,
        _ => UnitKind::Arquebusier,
    }
}

fn era_mounted(era: u8) -> UnitKind {
    match era {
        0 => UnitKind::Horseman,
        1 => UnitKind::Cataphract,
        _ => UnitKind::Cuirassier,
    }
}

fn army_kinds(spec: &ArenaSpec) -> Vec<UnitKind> {
    let (m, r) = (era_melee(spec.era), era_ranged(spec.era));
    match spec.mix {
        0 => vec![m; spec.n_attackers],
        3 => vec![era_mounted(spec.era); spec.n_attackers],
        1 => {
            let nm = spec.n_attackers.div_ceil(2);
            let mut v = vec![m; nm];
            v.extend(vec![r; spec.n_attackers - nm]);
            v
        }
        _ => {
            let mut v = vec![m];
            v.extend(vec![r; spec.n_attackers - 1]);
            v
        }
    }
}

fn spec_from_seed(seed: u64, is_eval: bool) -> ArenaSpec {
    let mut x = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(if is_eval { 0xCAFE_BABE } else { 0x1234_5678 });
    let mut next = || -> u64 {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    };
    let era = (next() % 3) as u8;
    let mix = (next() % 4) as u8;
    let n_attackers = 3 + (next() % 4) as usize;
    let walls = (next() % 3) == 0;
    let garrison = 1 + (next() % 3) as usize;
    let garrison_ranged = (next() % 2) == 0;
    let ground = (next() % 3) as u8;
    let dist = 2 + (next() % 3) as i32;
    let city_hp = if (next() % 2) == 0 { 200 } else { 120 };
    let faction = match next() % 3 {
        0 => Faction::Rome,
        1 => Faction::Sparta,
        _ => Faction::Mongols,
    };
    ArenaSpec {
        era,
        mix,
        n_attackers,
        walls,
        garrison,
        garrison_ranged,
        ground,
        dist,
        city_hp,
        faction,
    }
}

fn passable(map: &Map, h: Hex) -> bool {
    map.move_cost(h).is_some()
}

fn build_arena(spec: &ArenaSpec, seed: u64) -> (GameState, CityId) {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(2);
    setup.width = WIDTH;
    setup.height = HEIGHT;
    setup.legacy_all_war = true;
    setup.barbarians = false;
    setup.players[0].faction = spec.faction;
    setup.players[0].team = TeamId(0);
    setup.players[0].difficulty = AiDifficulty::Hard;
    setup.players[1].faction = Faction::India;
    setup.players[1].team = TeamId(1);
    setup.players[1].difficulty = AiDifficulty::Hard;

    let mut map = Map::new(WIDTH, HEIGHT, Terrain::Plains);
    let centre = Hex::from_offset(CITY_COL, CITY_ROW);
    if spec.ground == 1 {
        for h in centre.within(1) {
            map.get_mut(h).unwrap().terrain = Terrain::Hills;
        }
    } else if spec.ground == 2 {
        for row in 0..HEIGHT {
            map.get_mut(Hex::from_offset(CITY_COL - 1, row))
                .unwrap()
                .terrain = Terrain::Coast;
        }
        for h in centre.neighbors() {
            if h.to_offset().0 == CITY_COL - 1 {
                map.get_mut(h).unwrap().terrain = Terrain::Plains;
            }
        }
    }

    let mut s = blank_game(&setup, map);
    s.player_mut(PlayerId(1)).gold = 250;
    s.player_mut(PlayerId(1)).techs.insert(TechId::Masonry);
    for e in 0..era_tier(spec.era) {
        s.player_mut(PlayerId(1))
            .techs
            .extend(legatum_core::eras::era_techs(e));
        s.player_mut(PlayerId(0))
            .techs
            .extend(legatum_core::eras::era_techs(e));
    }
    for p in &mut s.players {
        for i in 0..s.map.len() {
            p.explored.set(i);
        }
    }

    let id = s.alloc_city_id();
    let mut buildings = KindSet::new();
    if spec.walls {
        buildings.insert(BuildingKind::Walls);
    }
    s.cities.insert(
        id,
        City {
            last_attacked_turn: None,
            id,
            owner: PlayerId(1),
            founder: PlayerId(1),
            name: "Arena".into(),
            pos: centre,
            population: 3,
            food_stored: 0,
            production_stored: 0,
            producing: None,
            production_banked: Vec::new(),
            production_queue: Vec::new(),
            build_automation: None,
            last_auto_pick: None,
            auto_queued: None,
            production_queue_notified: Default::default(),
            wonder_lost: None,
            last_purchase_turn: None,
            bought: None,
            buildings,
            walls_level: u8::from(spec.walls),
            walls_upgrades: 0,
            walls_damage: 0,
            hp: spec.city_hp,
            tiles_claimed: 0,
            grown_tiles: Vec::new(),
            is_capital: false,
            original_capital: false,
            greece_captive_paid: Default::default(),
            occupied_from: None,
            walls_breached_by: None,
            founded_turn: 1,
            resistance: 0,
            razing: false,
            campaign_reinforcement: None,
            province_seat: false,
            province_programme: None,
            province_pattern: Vec::new(),
            province_manual_override: false,
            disposition: legatum_core::CityDisposition::Annexed,
        },
    );
    for h in centre.within(1) {
        if let Some(t) = s.map.get_mut(h) {
            t.owner = Some(PlayerId(1));
            t.city = Some(id);
        }
    }

    for (owner, col) in [(PlayerId(0), 2), (PlayerId(1), WIDTH - 2)] {
        let home = s.alloc_city_id();
        let pos = Hex::from_offset(col, CITY_ROW);
        let mut city = s.cities[&id].clone();
        city.id = home;
        city.owner = owner;
        city.founder = owner;
        city.name = "Home".into();
        city.pos = pos;
        city.hp = data::CITY_HP;
        city.buildings = Default::default();
        city.walls_level = 0;
        city.is_capital = true;
        s.cities.insert(home, city);
        for h in pos.within(1) {
            if let Some(t) = s.map.get_mut(h) {
                t.owner = Some(owner);
                t.city = Some(home);
            }
        }
        let guard = spawn_unit(&mut s, owner, era_melee(spec.era), pos);
        s.units.get_mut(&guard).unwrap().fortify = FORTIFY_MAX;
    }

    let west = Hex::from_offset(CITY_COL - spec.dist, CITY_ROW);
    let mut ring: Vec<Hex> = centre
        .within(spec.dist + 3)
        .into_iter()
        .filter(|h| h.distance(centre) >= spec.dist)
        .filter(|h| passable(&s.map, *h))
        .filter(|h| spec.ground != 2 || h.to_offset().0 <= CITY_COL - 2)
        .collect();
    ring.sort_by_key(|h| (h.distance(centre), h.distance(west), h.q, h.r));
    for (k, kind) in army_kinds(spec).iter().enumerate() {
        spawn_unit(&mut s, PlayerId(0), *kind, ring[k]);
    }

    let def_kind = if spec.garrison_ranged {
        era_ranged(spec.era)
    } else {
        era_melee(spec.era)
    };
    let mut behind: Vec<Hex> = centre
        .ring(1)
        .into_iter()
        .filter(|h| passable(&s.map, *h))
        .collect();
    behind.sort_by_key(|h| (std::cmp::Reverse(h.distance(west)), h.q, h.r));
    for k in 0..spec.garrison {
        let pos = if k == 0 { centre } else { behind[k - 1] };
        let uid = spawn_unit(&mut s, PlayerId(1), def_kind, pos);
        s.units.get_mut(&uid).unwrap().fortify = FORTIFY_MAX;
    }
    (s, id)
}

#[derive(Clone)]
struct RealSnapshot {
    source_match_id: u64,
    turn: u32,
    state: GameState,
    attacker: PlayerId,
    defender: PlayerId,
    city_id: CityId,
}

fn harvest_real_snapshots(target_count: usize, start_seed: u64) -> Vec<RealSnapshot> {
    let games_to_run = (target_count / 2).max(16);
    let mut all: Vec<RealSnapshot> = (0..games_to_run)
        .into_par_iter()
        .flat_map(|gi| {
            let seed = start_seed + gi as u64;
            let mut setup = GameSetup::all_ai(seed);
            setup.players.truncate(6);
            (setup.width, setup.height) = (48, 32);
            let mut factions = Faction::ALL;
            let mut rng =
                legatum_core::rng::Rng::derive(seed, &[legatum_core::rng::purpose::SETUP, 8]);
            for i in (1..factions.len()).rev() {
                let j = rng.range(0, i as i64) as usize;
                factions.swap(i, j);
            }
            for (p, fac) in setup.players.iter_mut().zip(factions) {
                p.faction = fac;
                p.difficulty = AiDifficulty::Hard;
            }
            let mut s = new_game(&setup);
            let mut brains: Vec<ScriptedBrain> = s
                .players
                .iter()
                .map(|p| {
                    ScriptedBrain::with_difficulty(
                        p.faction,
                        seed.wrapping_mul(31).wrapping_add(u64::from(p.id.0)),
                        p.id,
                        AiDifficulty::Hard,
                    )
                })
                .collect();
            let mut found = Vec::new();
            let mut cooldown = 0u32;
            while !s.finished && s.turn <= 180 && found.len() < 4 {
                if s.turn >= 25 && cooldown == 0 {
                    'search: for p in s.players.iter().filter(|p| p.alive) {
                        for c in s.cities.values() {
                            if c.owner == p.id || c.owner.is_barbarian() || !s.at_war(p.id, c.owner)
                            {
                                continue;
                            }
                            let near_att = s
                                .units
                                .values()
                                .filter(|u| {
                                    u.owner == p.id
                                        && is_military(u.kind)
                                        && u.kind != UnitKind::Scout
                                        && !data::is_aircraft(u.kind)
                                        && u.pos.distance(c.pos) <= 3
                                })
                                .count();
                            if near_att >= 2 {
                                found.push(RealSnapshot {
                                    source_match_id: seed,
                                    turn: s.turn,
                                    state: s.clone(),
                                    attacker: p.id,
                                    defender: c.owner,
                                    city_id: c.id,
                                });
                                cooldown = 15;
                                break 'search;
                            }
                        }
                    }
                } else {
                    cooldown = cooldown.saturating_sub(1);
                }
                let mut orders = BTreeMap::new();
                for (p, b) in s.players.iter().zip(brains.iter_mut()) {
                    if p.alive {
                        let v = player_view(&s, p.id);
                        orders.insert(p.id, b.orders(&v));
                    }
                }
                let (next_s, _) = resolve_turn(&s, &orders);
                s = next_s;
            }
            found
        })
        .collect();
    all.truncate(target_count);
    all
}

struct EnvInstance {
    state: GameState,
    source_match_id: u64,
    attacker: PlayerId,
    defender: PlayerId,
    city_id: CityId,
    other_brains: Vec<(PlayerId, ScriptedBrain)>,
    turn_in_ep: u32,
    turns_no_attack: u32,
    init_own_prod: i32,
    init_def_prod: i32,
    prev_own_prod: i32,
    prev_def_prod: i32,
    prev_city_ehp: i32,
    next_seed: u64,
    is_eval: bool,
    is_real: bool,
}

fn at_home(s: &GameState, side: PlayerId, pos: Hex) -> bool {
    s.cities
        .values()
        .any(|c| c.owner == side && c.is_capital && c.pos == pos)
}

fn theater_prod(s: &GameState, side: PlayerId, city_pos: Hex) -> i32 {
    let fac = s.player(side).faction;
    s.units
        .values()
        .filter(|u| {
            u.owner == side
                && is_military(u.kind)
                && u.kind != UnitKind::Scout
                && !data::is_aircraft(u.kind)
                && !at_home(s, side, u.pos)
                && u.pos.distance(city_pos) <= 6
        })
        .map(|u| data::unit_stats_for(fac, u.kind).cost)
        .sum()
}

fn city_effective_hp(s: &GameState, city_id: CityId, attacker: PlayerId) -> i32 {
    let Some(c) = s.cities.get(&city_id) else {
        return 0;
    };
    if c.owner == attacker {
        return 0;
    }
    let walls_hp = if c.walls_level > 0 {
        (200 - c.walls_damage).max(0)
    } else {
        0
    };
    c.hp.max(0) + walls_hp
}

impl EnvInstance {
    fn from_snapshot(snap: &RealSnapshot, seed: u64, is_eval: bool) -> Self {
        let mut state = snap.state.clone();
        state.setup.seed = seed;
        let city_pos = state.cities[&snap.city_id].pos;
        let other_brains: Vec<(PlayerId, ScriptedBrain)> = state
            .players
            .iter()
            .filter(|p| p.alive)
            .map(|p| {
                (
                    p.id,
                    ScriptedBrain::with_difficulty(
                        p.faction,
                        seed.wrapping_add(u64::from(p.id.0) * 131),
                        p.id,
                        AiDifficulty::Hard,
                    ),
                )
            })
            .collect();
        let init_own_prod = theater_prod(&state, snap.attacker, city_pos);
        let init_def_prod = theater_prod(&state, snap.defender, city_pos);
        let prev_city_ehp = city_effective_hp(&state, snap.city_id, snap.attacker);
        Self {
            state,
            source_match_id: snap.source_match_id,
            attacker: snap.attacker,
            defender: snap.defender,
            city_id: snap.city_id,
            other_brains,
            turn_in_ep: 0,
            turns_no_attack: 0,
            init_own_prod,
            init_def_prod,
            prev_own_prod: init_own_prod,
            prev_def_prod: init_def_prod,
            prev_city_ehp,
            next_seed: seed.wrapping_add(1_000_003),
            is_eval,
            is_real: true,
        }
    }

    fn new_synthetic(seed: u64, is_eval: bool) -> Self {
        let spec = spec_from_seed(seed, is_eval);
        let (state, city_id) = build_arena(&spec, seed);
        let city_pos = state.cities[&city_id].pos;
        let other_brains = vec![
            (
                PlayerId(0),
                ScriptedBrain::with_difficulty(
                    spec.faction,
                    seed.wrapping_add(111),
                    PlayerId(0),
                    AiDifficulty::Hard,
                ),
            ),
            (
                PlayerId(1),
                ScriptedBrain::with_difficulty(
                    Faction::India,
                    seed.wrapping_add(777),
                    PlayerId(1),
                    AiDifficulty::Hard,
                ),
            ),
        ];
        let init_own_prod = theater_prod(&state, PlayerId(0), city_pos);
        let init_def_prod = theater_prod(&state, PlayerId(1), city_pos);
        let prev_city_ehp = city_effective_hp(&state, city_id, PlayerId(0));
        Self {
            state,
            source_match_id: seed,
            attacker: PlayerId(0),
            defender: PlayerId(1),
            city_id,
            other_brains,
            turn_in_ep: 0,
            turns_no_attack: 0,
            init_own_prod,
            init_def_prod,
            prev_own_prod: init_own_prod,
            prev_def_prod: init_def_prod,
            prev_city_ehp,
            next_seed: seed.wrapping_add(1_000_003),
            is_eval,
            is_real: false,
        }
    }

    fn reset(&mut self, seed: u64, pool: &[RealSnapshot]) {
        if self.is_real && !pool.is_empty() {
            let idx = (seed as usize) % pool.len();
            *self = Self::from_snapshot(&pool[idx], seed, self.is_eval);
        } else {
            *self = Self::new_synthetic(seed, self.is_eval);
        }
    }

    #[allow(clippy::type_complexity)]
    fn observe(
        &self,
    ) -> (
        [[f32; FEAT_DIM]; MAX_ENTITIES],
        [u8; MAX_ENTITIES],
        [i32; MAX_OWN],
        [[u8; NUM_ACTIONS]; MAX_OWN],
    ) {
        let view = player_view(&self.state, self.attacker);
        let Some(target_city) = self.state.cities.get(&self.city_id) else {
            return (
                [[0.0; FEAT_DIM]; MAX_ENTITIES],
                [0; MAX_ENTITIES],
                [-1; MAX_OWN],
                [[0; NUM_ACTIONS]; MAX_OWN],
            );
        };
        let city_pos = target_city.pos;
        let (cx, cy) = city_pos.to_offset();

        let mut ents = [[0.0f32; FEAT_DIM]; MAX_ENTITIES];
        let mut emask = [0u8; MAX_ENTITIES];
        let mut own_slots = [-1i32; MAX_OWN];
        let mut amasks = [[0u8; NUM_ACTIONS]; MAX_OWN];

        let mut slot = 0usize;
        if let Some(c) = view.cities.iter().find(|c| c.id == self.city_id) {
            let walls_max = c.walls_max_hp;
            let walls_rem = c.walls_hp;
            let tdef = self
                .state
                .map
                .get(c.pos)
                .map_or(0, |t| t.terrain.defense_bonus()) as f32;
            ents[slot] = [
                if c.owner == self.attacker { 1.0 } else { 0.0 },
                if c.owner != self.attacker { 1.0 } else { 0.0 },
                1.0,
                0.0,
                0.0,
                0.0,
                c.hp as f32 / 200.0,
                if c.hp <= 50 { 1.0 } else { 0.0 },
                0.5,
                0.5,
                2.0 / 3.0,
                0.0,
                0.0,
                0.0,
                if c.walls_level > 0 { 1.0 } else { 0.0 },
                if walls_max > 0 {
                    walls_rem as f32 / walls_max as f32
                } else {
                    0.0
                },
                tdef / 6.0,
                0.0,
                0.0,
                self.turn_in_ep as f32 / LIMIT as f32,
                0.0,
                0.0,
                0.0,
                0.0,
            ];
            emask[slot] = 1;
            slot += 1;
        }

        let mut own_units: Vec<&UnitView> = view
            .units
            .iter()
            .filter(|u| {
                u.owner == self.attacker
                    && u.military
                    && u.kind != UnitKind::Scout
                    && !data::is_aircraft(u.kind)
                    && !at_home(&self.state, self.attacker, u.pos)
                    && u.pos.distance(city_pos) <= 6
            })
            .collect();
        own_units.sort_by_key(|u| (u.pos.distance(city_pos), u.id));

        let mut enemy_units: Vec<&UnitView> = view
            .units
            .iter()
            .filter(|u| {
                u.owner != self.attacker
                    && view.at_war(self.attacker, u.owner)
                    && u.military
                    && !at_home(&self.state, u.owner, u.pos)
                    && u.pos.distance(city_pos) <= 6
            })
            .collect();
        enemy_units.sort_by_key(|u| (u.pos.distance(city_pos), u.id));

        let city_low_hp = target_city.hp <= 50;
        let near_allies = own_units
            .iter()
            .filter(|u| u.pos.distance(city_pos) <= 2)
            .count() as f32
            / own_units.len().max(1) as f32;

        let push_unit = |ents: &mut [[f32; FEAT_DIM]; MAX_ENTITIES],
                         emask: &mut [u8; MAX_ENTITIES],
                         slot: &mut usize,
                         u: &UnitView,
                         is_mine: bool| {
            if *slot >= MAX_ENTITIES {
                return false;
            }
            let (ux, uy) = u.pos.to_offset();
            let fac = self.state.player(u.owner).faction;
            let stats = data::unit_stats_for(fac, u.kind);
            let tdef = self
                .state
                .map
                .get(u.pos)
                .map_or(0, |t| t.terrain.defense_bonus()) as f32;
            let dist = u.pos.distance(city_pos) as f32;

            let (city_win, enemy_win, city_dmg) = if is_mine {
                let cw = forecast_attack_mode(&view, u.id, city_pos, AttackMode::Melee)
                    .map_or(0.0, |f| f.win_chance as f32 / 100.0);
                let cd = forecast_attack_mode(
                    &view,
                    u.id,
                    city_pos,
                    if u.ranged > 0 {
                        AttackMode::Ranged
                    } else {
                        AttackMode::Melee
                    },
                )
                .map_or(0.0, |f| f.expected_damage_to_defender as f32 / 100.0);
                let ew = enemy_units
                    .iter()
                    .filter_map(|e| {
                        let mode = if u.ranged > 0 && u.pos.distance(e.pos) <= u.range {
                            AttackMode::Ranged
                        } else if u.pos.distance(e.pos) == 1 {
                            AttackMode::Melee
                        } else {
                            return None;
                        };
                        forecast_attack_mode(&view, u.id, e.pos, mode)
                            .map(|f| f.win_chance as f32 / 100.0)
                    })
                    .fold(0.0f32, f32::max);
                (cw, ew, cd)
            } else {
                (0.0, 0.0, 0.0)
            };

            ents[*slot] = [
                if is_mine { 1.0 } else { 0.0 },
                if is_mine { 0.0 } else { 1.0 },
                0.0,
                (ux - cx) as f32 / 6.0,
                (uy - cy) as f32 / 6.0,
                dist / 6.0,
                u.hp as f32 / 100.0,
                if city_low_hp { 1.0 } else { 0.0 },
                u.strength as f32 / 60.0,
                u.ranged as f32 / 60.0,
                u.range as f32 / 3.0,
                stats.moves as f32 / 4.0,
                if stats.moves >= 3 { 1.0 } else { 0.0 },
                if u.siege { 1.0 } else { 0.0 },
                0.0,
                0.0,
                tdef / 6.0,
                if dist <= 2.0 { 1.0 } else { 0.0 },
                u.fortify as f32 / FORTIFY_MAX as f32,
                stats.cost as f32 / 200.0,
                city_win,
                enemy_win,
                city_dmg,
                near_allies,
            ];
            emask[*slot] = 1;
            *slot += 1;
            true
        };

        for (i, u) in own_units.iter().take(MAX_OWN).enumerate() {
            let s_idx = slot;
            if push_unit(&mut ents, &mut emask, &mut slot, u, true) {
                own_slots[i] = s_idx as i32;
                amasks[i] = [1; NUM_ACTIONS];
                if enemy_units.is_empty() {
                    amasks[i][2] = 0;
                    amasks[i][3] = 0;
                    amasks[i][11] = 0;
                } else if !enemy_units.iter().any(|e| e.ranged > 0) {
                    amasks[i][3] = 0;
                }
                if u.ranged == 0 {
                    amasks[i][7] = 0;
                    amasks[i][8] = 0;
                }
            }
        }

        for e in enemy_units.iter() {
            if !push_unit(&mut ents, &mut emask, &mut slot, e, false) {
                break;
            }
        }

        (ents, emask, own_slots, amasks)
    }

    fn action_to_order(
        &self,
        view: &legatum_core::PlayerView,
        u: &UnitView,
        action: u8,
        enemies: &[&UnitView],
    ) -> Order {
        let city_pos = self.state.cities[&self.city_id].pos;
        let city_hp = self.state.cities[&self.city_id].hp;
        let clear = |from: Hex, to: Hex| {
            los::visible(from, to, |h| self.state.map.get(h).map(|t| t.terrain))
        };
        let step_toward = |target: Hex, prefer_cover: bool| -> Order {
            if let Some(next) = u
                .pos
                .neighbors()
                .into_iter()
                .filter(|h| passable(&self.state.map, *h))
                .min_by_key(|h| {
                    let def = if prefer_cover {
                        self.state
                            .map
                            .get(*h)
                            .map_or(0, |t| t.terrain.defense_bonus())
                    } else {
                        0
                    };
                    (h.distance(target), std::cmp::Reverse(def), h.q, h.r)
                })
            {
                Order::MoveUnit {
                    unit: u.id,
                    to: next,
                }
            } else {
                Order::SkipUnit { unit: u.id }
            }
        };

        match action {
            0 => Order::SkipUnit { unit: u.id },
            1 => {
                if u.ranged > 0 && u.pos.distance(city_pos) <= u.range && clear(u.pos, city_pos) {
                    Order::RangedAttack {
                        unit: u.id,
                        target: city_pos,
                    }
                } else if u.ranged == 0 {
                    Order::MoveUnit {
                        unit: u.id,
                        to: city_pos,
                    }
                } else {
                    step_toward(city_pos, false)
                }
            }
            2 => {
                if let Some(e) = enemies.iter().min_by_key(|e| {
                    (
                        e.pos.distance(u.pos) > u.range.max(1),
                        e.hp,
                        e.pos.distance(u.pos),
                        e.id,
                    )
                }) {
                    if u.ranged > 0 && u.pos.distance(e.pos) <= u.range && clear(u.pos, e.pos) {
                        Order::RangedAttack {
                            unit: u.id,
                            target: e.pos,
                        }
                    } else if u.ranged == 0 {
                        Order::MoveUnit {
                            unit: u.id,
                            to: e.pos,
                        }
                    } else {
                        step_toward(e.pos, false)
                    }
                } else {
                    Order::SkipUnit { unit: u.id }
                }
            }
            3 => {
                if let Some(e) = enemies
                    .iter()
                    .filter(|e| e.ranged > 0)
                    .min_by_key(|e| (e.pos.distance(u.pos), e.hp, e.id))
                {
                    if u.ranged > 0 && u.pos.distance(e.pos) <= u.range && clear(u.pos, e.pos) {
                        Order::RangedAttack {
                            unit: u.id,
                            target: e.pos,
                        }
                    } else if u.ranged == 0 {
                        Order::MoveUnit {
                            unit: u.id,
                            to: e.pos,
                        }
                    } else {
                        step_toward(e.pos, false)
                    }
                } else {
                    Order::SkipUnit { unit: u.id }
                }
            }
            4 => {
                if u.pos.distance(city_pos) <= 3 {
                    Order::SkipUnit { unit: u.id }
                } else {
                    step_toward(city_pos, true)
                }
            }
            5 => {
                let flank = city_pos
                    .neighbors()
                    .into_iter()
                    .filter(|h| passable(&self.state.map, *h))
                    .filter(|h| {
                        !self
                            .state
                            .units_at(*h)
                            .any(|x| x.owner == self.attacker && x.id != u.id)
                    })
                    .min_by_key(|h| (h.distance(u.pos), h.q, h.r));
                if let Some(target) = flank {
                    if target == u.pos {
                        Order::SkipUnit { unit: u.id }
                    } else {
                        step_toward(target, false)
                    }
                } else {
                    Order::SkipUnit { unit: u.id }
                }
            }
            6 => {
                if let Some(safe) = u
                    .pos
                    .neighbors()
                    .into_iter()
                    .filter(|h| passable(&self.state.map, *h))
                    .max_by_key(|h| {
                        (
                            h.distance(city_pos),
                            std::cmp::Reverse(h.q),
                            std::cmp::Reverse(h.r),
                        )
                    })
                {
                    Order::MoveUnit {
                        unit: u.id,
                        to: safe,
                    }
                } else {
                    Order::SkipUnit { unit: u.id }
                }
            }
            7 => {
                // Ranged unit-first
                if u.ranged > 0 {
                    if let Some(e) = enemies
                        .iter()
                        .filter(|e| u.pos.distance(e.pos) <= u.range && clear(u.pos, e.pos))
                        .min_by_key(|e| (e.hp, e.id))
                    {
                        return Order::RangedAttack {
                            unit: u.id,
                            target: e.pos,
                        };
                    }
                    if u.pos.distance(city_pos) <= u.range && clear(u.pos, city_pos) {
                        return Order::RangedAttack {
                            unit: u.id,
                            target: city_pos,
                        };
                    }
                    if let Some(ring2) = city_pos
                        .ring(2)
                        .into_iter()
                        .filter(|h| passable(&self.state.map, *h) && clear(*h, city_pos))
                        .min_by_key(|h| (h.distance(u.pos), h.q, h.r))
                    {
                        return step_toward(ring2, true);
                    }
                }
                Order::SkipUnit { unit: u.id }
            }
            8 => {
                // Ranged city-first (breach walls/HP fast!)
                if u.ranged > 0 {
                    if u.pos.distance(city_pos) <= u.range && clear(u.pos, city_pos) {
                        return Order::RangedAttack {
                            unit: u.id,
                            target: city_pos,
                        };
                    }
                    if let Some(ring2) = city_pos
                        .ring(2)
                        .into_iter()
                        .filter(|h| passable(&self.state.map, *h) && clear(*h, city_pos))
                        .min_by_key(|h| (h.distance(u.pos), h.q, h.r))
                    {
                        return step_toward(ring2, true);
                    }
                }
                Order::SkipUnit { unit: u.id }
            }
            9 => {
                // Smart charge city: attack if melee odds >= 50% or city HP <= 40, else flank/hold
                let good_odds = forecast_attack_mode(view, u.id, city_pos, AttackMode::Melee)
                    .is_some_and(|f| f.win_chance >= 50);
                if u.ranged == 0 && u.pos.distance(city_pos) == 1 && (good_odds || city_hp <= 40) {
                    Order::MoveUnit {
                        unit: u.id,
                        to: city_pos,
                    }
                } else if u.pos.distance(city_pos) > 1 {
                    step_toward(city_pos, true)
                } else {
                    Order::SkipUnit { unit: u.id }
                }
            }
            10 => step_toward(city_pos, true), // High-ground / cover advance
            11 => {
                // Kill-confirm: attack in-range enemy with highest forecast win_chance
                let best = enemies
                    .iter()
                    .filter_map(|e| {
                        let mode = if u.ranged > 0
                            && u.pos.distance(e.pos) <= u.range
                            && clear(u.pos, e.pos)
                        {
                            AttackMode::Ranged
                        } else if u.ranged == 0 && u.pos.distance(e.pos) == 1 {
                            AttackMode::Melee
                        } else {
                            return None;
                        };
                        let f = forecast_attack_mode(view, u.id, e.pos, mode)?;
                        Some((f.win_chance, std::cmp::Reverse(e.hp), e.pos, mode))
                    })
                    .max_by_key(|t| (t.0, t.1));
                match best {
                    Some((_, _, pos, AttackMode::Ranged)) => Order::RangedAttack {
                        unit: u.id,
                        target: pos,
                    },
                    Some((_, _, pos, AttackMode::Melee)) => Order::MoveUnit {
                        unit: u.id,
                        to: pos,
                    },
                    None => Order::SkipUnit { unit: u.id },
                }
            }
            _ => Order::SkipUnit { unit: u.id },
        }
    }

    fn step_with_actions(
        &mut self,
        actions: &[u8; MAX_OWN],
        cap_bonus: f32,
        loss_weight: f32,
        timeout_penalty: f32,
    ) -> (f32, bool, [f32; 6]) {
        let Some(target_city) = self.state.cities.get(&self.city_id) else {
            return (
                0.0,
                true,
                [
                    0.0,
                    self.turn_in_ep as f32,
                    0.0,
                    0.0,
                    self.turns_no_attack as f32,
                    self.source_match_id as f32,
                ],
            );
        };
        let city_pos = target_city.pos;
        let view = player_view(&self.state, self.attacker);
        let mut own_units: Vec<&UnitView> = view
            .units
            .iter()
            .filter(|u| {
                u.owner == self.attacker
                    && u.military
                    && u.kind != UnitKind::Scout
                    && !data::is_aircraft(u.kind)
                    && !at_home(&self.state, self.attacker, u.pos)
                    && u.pos.distance(city_pos) <= 6
            })
            .collect();
        own_units.sort_by_key(|u| (u.pos.distance(city_pos), u.id));
        let enemies: Vec<&UnitView> = view
            .units
            .iter()
            .filter(|u| {
                u.owner != self.attacker
                    && view.at_war(self.attacker, u.owner)
                    && u.military
                    && !at_home(&self.state, u.owner, u.pos)
                    && u.pos.distance(city_pos) <= 6
            })
            .collect();

        let controlled_ids: std::collections::BTreeSet<legatum_core::UnitId> =
            own_units.iter().take(MAX_OWN).map(|u| u.id).collect();
        let mut neural_orders = Vec::new();
        for (i, u) in own_units.iter().take(MAX_OWN).enumerate() {
            neural_orders.push(self.action_to_order(&view, u, actions[i], &enemies));
        }

        let mut all_orders = BTreeMap::new();
        for (pid, brain) in &mut self.other_brains {
            if !self.state.player(*pid).alive {
                continue;
            }
            let pv = player_view(&self.state, *pid);
            let mut orders = brain.orders(&pv);
            if *pid == self.attacker {
                orders.retain(|o| {
                    let uid = match o {
                        Order::MoveUnit { unit, .. }
                        | Order::MoveUnitPath { unit, .. }
                        | Order::SleepUnit { unit, .. }
                        | Order::SkipUnit { unit }
                        | Order::RangedAttack { unit, .. }
                        | Order::UpgradeUnit { unit }
                        | Order::SetAutomation { unit, .. } => Some(*unit),
                        _ => None,
                    };
                    uid.is_none_or(|id| !controlled_ids.contains(&id))
                });
                orders.extend(neural_orders.clone());
            }
            all_orders.insert(*pid, orders);
        }
        let (next_s, events) = resolve_turn(&self.state, &all_orders);
        let attacked_this_turn = events.iter().any(|e| {
            matches!(
                e,
                Event::Battle { attacker_owner, .. } if *attacker_owner == self.attacker
            )
        });
        if !attacked_this_turn {
            self.turns_no_attack += 1;
        }
        self.state = next_s;
        self.turn_in_ep += 1;

        let captured = self
            .state
            .cities
            .get(&self.city_id)
            .is_some_and(|c| c.owner == self.attacker);
        let cur_own_prod = theater_prod(&self.state, self.attacker, city_pos);
        let cur_def_prod = theater_prod(&self.state, self.defender, city_pos);
        let cur_city_ehp = city_effective_hp(&self.state, self.city_id, self.attacker);

        let own_loss_step = (self.prev_own_prod - cur_own_prod).max(0);
        let def_kill_step = (self.prev_def_prod - cur_def_prod).max(0);
        let city_dmg_step = (self.prev_city_ehp - cur_city_ehp).max(0);

        self.prev_own_prod = cur_own_prod;
        self.prev_def_prod = cur_def_prod;
        self.prev_city_ehp = cur_city_ehp;

        let no_attackers = cur_own_prod == 0;
        let done = captured || no_attackers || self.turn_in_ep >= LIMIT;

        let mut reward = 1.5 * (city_dmg_step as f32 / 200.0)
            + 1.0 * (def_kill_step as f32 / 100.0)
            - loss_weight * (own_loss_step as f32 / 100.0)
            - 0.05;
        if captured {
            reward += cap_bonus + 0.25 * (LIMIT.saturating_sub(self.turn_in_ep) as f32);
        } else if no_attackers {
            reward -= 1.5;
        } else if self.turn_in_ep >= LIMIT {
            reward -= timeout_penalty;
        }

        let total_own_loss = (self.init_own_prod - cur_own_prod).max(0) as f32;
        let total_def_kill = (self.init_def_prod - cur_def_prod).max(0) as f32;
        let info = [
            if captured { 1.0 } else { 0.0 },
            self.turn_in_ep as f32,
            total_own_loss,
            total_def_kill,
            self.turns_no_attack as f32,
            self.source_match_id as f32,
        ];
        (reward, done, info)
    }
}

fn eval_baseline_suite(
    n_eval: usize,
    base_seed: u64,
    is_real: bool,
    out_jsonl: Option<&str>,
    out_manifest: Option<&str>,
) {
    let real_pool = if is_real {
        harvest_real_snapshots(n_eval, base_seed)
    } else {
        Vec::new()
    };
    let actual_n = if is_real { real_pool.len() } else { n_eval };
    if let Some(mpath) = out_manifest {
        let mut mf = std::fs::File::create(mpath).expect("create manifest");
        let entries: Vec<serde_json::Value> = if is_real {
            real_pool
                .iter()
                .enumerate()
                .map(|(i, snap)| {
                    serde_json::json!({
                        "idx": i,
                        "source_match_id": snap.source_match_id,
                        "turn": snap.turn,
                        "attacker": snap.attacker.0,
                        "defender": snap.defender.0,
                        "city_id": snap.city_id.0,
                    })
                })
                .collect()
        } else {
            (0..actual_n)
                .map(|i| {
                    serde_json::json!({
                        "idx": i,
                        "source_match_id": base_seed + i as u64,
                    })
                })
                .collect()
        };
        writeln!(mf, "{}", serde_json::to_string_pretty(&entries).unwrap()).unwrap();
    }

    let suite_label = if is_real { "REAL" } else { "SYNTH" };
    let policies: &[&str] = if is_real {
        &["hard", "jt"]
    } else {
        &["hard", "jt", "storm"]
    };
    let mut jsonl_file = out_jsonl.map(|p| std::fs::File::create(p).expect("create jsonl"));

    for &policy in policies {
        let stats: Vec<(usize, u64, bool, u32, i32, i32, u32)> = (0..actual_n)
            .into_par_iter()
            .map(|i| {
                let seed = base_seed + i as u64;
                let (mut s, src_match, attacker, defender, city_id) = if is_real {
                    let snap = &real_pool[i];
                    let mut st = snap.state.clone();
                    st.setup.seed = seed;
                    (
                        st,
                        snap.source_match_id,
                        snap.attacker,
                        snap.defender,
                        snap.city_id,
                    )
                } else {
                    let spec = spec_from_seed(seed, true);
                    let (st, cid) = build_arena(&spec, seed);
                    (st, seed, PlayerId(0), PlayerId(1), cid)
                };
                let city_pos = s.cities[&city_id].pos;
                let mut att_jt = if policy == "jt" {
                    let hard_att = ScriptedBrain::with_difficulty(
                        s.player(attacker).faction,
                        seed.wrapping_add(u64::from(attacker.0) * 131),
                        attacker,
                        AiDifficulty::Hard,
                    );
                    let cfg = SearchConfig {
                        joint_tactics: true,
                        ..Default::default()
                    };
                    Some(SearchBrain::new(hard_att, cfg))
                } else {
                    None
                };
                let mut brains: Vec<(PlayerId, ScriptedBrain)> = s
                    .players
                    .iter()
                    .filter(|p| p.alive)
                    .map(|p| {
                        (
                            p.id,
                            ScriptedBrain::with_difficulty(
                                p.faction,
                                seed.wrapping_add(u64::from(p.id.0) * 131),
                                p.id,
                                AiDifficulty::Hard,
                            ),
                        )
                    })
                    .collect();
                let init_own = theater_prod(&s, attacker, city_pos);
                let init_def = theater_prod(&s, defender, city_pos);
                let mut turns = 0u32;
                let mut turns_no_attack = 0u32;
                for _ in 0..LIMIT {
                    let mut turn_orders = BTreeMap::new();
                    for (pid, brain) in &mut brains {
                        if !s.player(*pid).alive {
                            continue;
                        }
                        if *pid == attacker && policy == "jt" {
                            let v = player_view(&s, attacker);
                            turn_orders.insert(*pid, att_jt.as_mut().unwrap().orders(&v));
                        } else if *pid == attacker && policy == "storm" {
                            let v = player_view(&s, attacker);
                            let cpos = s.cities[&city_id].pos;
                            let clear = |from: Hex, to: Hex| {
                                los::visible(from, to, |h| s.map.get(h).map(|t| t.terrain))
                            };
                            let o = v
                                .units
                                .iter()
                                .filter(|u| {
                                    u.owner == attacker
                                        && u.military
                                        && !at_home(&s, attacker, u.pos)
                                })
                                .map(|u| {
                                    if u.ranged > 0
                                        && u.pos.distance(cpos) <= u.range
                                        && clear(u.pos, cpos)
                                    {
                                        Order::RangedAttack {
                                            unit: u.id,
                                            target: cpos,
                                        }
                                    } else {
                                        Order::MoveUnit {
                                            unit: u.id,
                                            to: cpos,
                                        }
                                    }
                                })
                                .collect();
                            turn_orders.insert(*pid, o);
                        } else {
                            let v = player_view(&s, *pid);
                            turn_orders.insert(*pid, brain.orders(&v));
                        }
                    }
                    let (next_s, events) = resolve_turn(&s, &turn_orders);
                    let attacked = events.iter().any(|e| {
                        matches!(
                            e,
                            Event::Battle { attacker_owner, .. } if *attacker_owner == attacker
                        )
                    });
                    if !attacked {
                        turns_no_attack += 1;
                    }
                    s = next_s;
                    turns += 1;
                    if s.cities.get(&city_id).is_some_and(|c| c.owner == attacker)
                        || theater_prod(&s, attacker, city_pos) == 0
                    {
                        break;
                    }
                }
                let cap = s.cities.get(&city_id).is_some_and(|c| c.owner == attacker);
                let loss = (init_own - theater_prod(&s, attacker, city_pos)).max(0);
                let kill = (init_def - theater_prod(&s, defender, city_pos)).max(0);
                (i, src_match, cap, turns, loss, kill, turns_no_attack)
            })
            .collect();

        if let Some(ref mut jf) = jsonl_file {
            for &(idx, src_match, cap, turns, loss, kill, no_atk) in &stats {
                let declined = u8::from(no_atk == turns);
                writeln!(
                    jf,
                    "{}",
                    serde_json::json!({
                        "suite": suite_label,
                        "policy": policy,
                        "idx": idx,
                        "source_match_id": src_match,
                        "captured": cap,
                        "turns": turns,
                        "own_loss": loss,
                        "enemy_kill": kill,
                        "net_exchange": kill - loss,
                        "turns_no_attack": no_atk,
                        "attacks_declined": declined,
                    })
                )
                .unwrap();
            }
        }

        let caps = stats.iter().filter(|x| x.2).count();
        let cap_pct = 100.0 * caps as f64 / actual_n.max(1) as f64;
        let mean_cap_turn = if caps > 0 {
            stats
                .iter()
                .filter(|x| x.2)
                .map(|x| x.3 as f64)
                .sum::<f64>()
                / caps as f64
        } else {
            0.0
        };
        let mean_loss = stats.iter().map(|x| x.4 as f64).sum::<f64>() / actual_n.max(1) as f64;
        let mean_kill = stats.iter().map(|x| x.5 as f64).sum::<f64>() / actual_n.max(1) as f64;
        let declined_pct =
            100.0 * stats.iter().filter(|x| x.6 == x.3).count() as f64 / actual_n.max(1) as f64;
        println!(
            "BASELINE_{suite_label} {policy}: capture_rate={cap_pct:.2}% ({caps}/{actual_n}), mean_cap_turn={mean_cap_turn:.2}, mean_own_loss={mean_loss:.1}, mean_enemy_kill={mean_kill:.1}, net_exchange={:.1}, declined={declined_pct:.1}%",
            mean_kill - mean_loss
        );
    }
}

fn write_obs<W: Write>(w: &mut W, envs: &[EnvInstance]) -> io::Result<()> {
    let obs: Vec<_> = envs.par_iter().map(|e| e.observe()).collect();
    let mut buf = Vec::with_capacity(
        envs.len()
            * (MAX_ENTITIES * FEAT_DIM * 4 + MAX_ENTITIES + MAX_OWN * 4 + MAX_OWN * NUM_ACTIONS),
    );
    for (ents, emask, own_slots, amasks) in &obs {
        for row in ents {
            for &v in row {
                buf.extend_from_slice(&v.to_le_bytes());
            }
        }
        buf.extend_from_slice(emask);
        for &s in own_slots {
            buf.extend_from_slice(&s.to_le_bytes());
        }
        for row in amasks {
            buf.extend_from_slice(row);
        }
    }
    w.write_all(&buf)?;
    w.flush()
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let arg_val = |k: &str| args.windows(2).find(|w| w[0] == k).map(|w| w[1].clone());

    if args.iter().any(|a| a == "--eval-baselines") {
        let n_eval: usize = arg_val("--n").and_then(|s| s.parse().ok()).unwrap_or(256);
        let seed: u64 = arg_val("--seed")
            .and_then(|s| s.parse().ok())
            .unwrap_or(900_001);
        let is_real = args.iter().any(|a| a == "--real");
        let out_jsonl = arg_val("--out-jsonl");
        let out_manifest = arg_val("--out-manifest");
        eval_baseline_suite(
            n_eval,
            seed,
            is_real,
            out_jsonl.as_deref(),
            out_manifest.as_deref(),
        );
        return Ok(());
    }

    let n_envs: usize = arg_val("--envs").and_then(|s| s.parse().ok()).unwrap_or(64);
    let base_seed: u64 = arg_val("--seed")
        .and_then(|s| s.parse().ok())
        .unwrap_or(100_001);
    let cap_bonus: f32 = arg_val("--capture-bonus")
        .and_then(|s| s.parse().ok())
        .unwrap_or(10.0);
    let loss_weight: f32 = arg_val("--loss-weight")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.5);
    let timeout_penalty: f32 = arg_val("--timeout-penalty")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.5);
    let is_eval = args.iter().any(|a| a == "--eval");
    let is_real = args.iter().any(|a| a == "--real");
    let is_mix = args.iter().any(|a| a == "--mix");

    let real_pool = if is_real {
        harvest_real_snapshots(n_envs, base_seed)
    } else if is_mix {
        harvest_real_snapshots(256, base_seed + 500_000)
    } else {
        Vec::new()
    };

    let mut envs: Vec<EnvInstance> = (0..n_envs)
        .into_par_iter()
        .map(|i| {
            let use_real = (is_real || (is_mix && i % 2 == 0)) && !real_pool.is_empty();
            if use_real {
                EnvInstance::from_snapshot(
                    &real_pool[i % real_pool.len()],
                    base_seed + i as u64,
                    is_eval,
                )
            } else {
                EnvInstance::new_synthetic(base_seed + i as u64, is_eval)
            }
        })
        .collect();

    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    let mut cmd = [0u8; 1];

    while stdin.read_exact(&mut cmd).is_ok() {
        match cmd[0] {
            0 => {
                envs.par_iter_mut().enumerate().for_each(|(i, e)| {
                    if e.is_real && !real_pool.is_empty() {
                        *e = EnvInstance::from_snapshot(
                            &real_pool[i % real_pool.len()],
                            base_seed + i as u64,
                            is_eval,
                        );
                    } else {
                        e.reset(base_seed + i as u64, &real_pool);
                    }
                });
                write_obs(&mut stdout, &envs)?;
            }
            1 => {
                let mut act_buf = vec![0u8; n_envs * MAX_OWN];
                stdin.read_exact(&mut act_buf)?;
                let step_out: Vec<(f32, u8, [f32; 6])> = envs
                    .par_iter_mut()
                    .enumerate()
                    .map(|(i, e)| {
                        let mut a = [0u8; MAX_OWN];
                        a.copy_from_slice(&act_buf[i * MAX_OWN..(i + 1) * MAX_OWN]);
                        let (r, done, info) =
                            e.step_with_actions(&a, cap_bonus, loss_weight, timeout_penalty);
                        if done && !is_eval {
                            let ns = e.next_seed;
                            e.reset(ns, &real_pool);
                        }
                        (r, u8::from(done), info)
                    })
                    .collect();

                let mut meta = Vec::with_capacity(n_envs * (4 + 1 + 24));
                for (r, d, info) in &step_out {
                    meta.extend_from_slice(&r.to_le_bytes());
                    meta.push(*d);
                    for &v in info {
                        meta.extend_from_slice(&v.to_le_bytes());
                    }
                }
                stdout.write_all(&meta)?;
                write_obs(&mut stdout, &envs)?;
            }
            _ => break,
        }
    }
    Ok(())
}
