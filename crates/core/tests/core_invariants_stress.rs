//! Comprehensive adversarial core invariant, fuzz, save/load, permutation, and view privacy
//! stress suite (Issue #3283).
//!
//! Covers areas complementary to `property_fuzz.rs`:
//! 1. Exhaustive all-variant `Order` + `Action` fuzzing (compile-time checked via exhaustive
//!    match) across early-game maps and rich mid/late-game multi-faction states, with extreme
//!    boundary/overflow payloads, stale/wrong-owner IDs, duplicates, and conflicts.
//! 2. Deep state invariant oracle (combining `validation::check_state` with ownership, occupancy,
//!    diplomacy symmetry, hangar, walls, river, and elimination invariants).
//! 3. Save/load JSON round-trip exact identity with multi-turn continuation equivalence across
//!    `GameState`, `state.hash()`, `Vec<Event>`, `PublicView`, and `PlayerView`.
//! 4. Simultaneous-turn order submission permutation invariance (cross-player and within-player
//!    shuffles of independent orders, plus simultaneous cross-player contests).
//! 5. Repeated-run determinism, `player_view` / `public_view` / `ViewCache` / `tactical_view`
//!    consistency, and fog-of-war / unmet-team privacy verification.

use legatum_core::data;
use legatum_core::diplomacy::{
    self, Agreement, ProposalId, RelationState, ResourceTerm, TreatyKind,
};
use legatum_core::economy;
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::orders::Action;
use legatum_core::rng::Rng;
use legatum_core::rules::air;
use legatum_core::state::{Aircraft, Map};
use legatum_core::validation;
use legatum_core::*;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

type Orders = BTreeMap<PlayerId, Vec<Order>>;

const STRESS_STREAM: u64 = 0x5354_5245_5353_3283;

/// Exhaustive classifier for every `Order` and `Action` variant (no wildcard match) so the
/// compiler guarantees new variants cannot be silently missed by this suite.
fn order_tag(order: &Order) -> &'static str {
    match order {
        Order::DeclareWar { .. } => "DeclareWar",
        Order::BreakTreaty { .. } => "BreakTreaty",
        Order::ProposeTreaty { .. } => "ProposeTreaty",
        Order::Coalition { .. } => "Coalition",
        Order::RespondToProposal { .. } => "RespondToProposal",
        Order::WithdrawProposal { .. } => "WithdrawProposal",
        Order::SetAutomation { .. } => "SetAutomation",
        Order::SetAutoFire { .. } => "SetAutoFire",
        Order::MoveUnit { .. } => "MoveUnit",
        Order::MoveUnitPath { .. } => "MoveUnitPath",
        Order::SleepUnit { .. } => "SleepUnit",
        Order::SkipUnit { .. } => "SkipUnit",
        Order::FoundCity { .. } => "FoundCity",
        Order::DisbandUnit { .. } => "DisbandUnit",
        Order::Raze { .. } => "Raze",
        Order::SetProduction { .. } => "SetProduction",
        Order::SetCityAutomation { .. } => "SetCityAutomation",
        Order::SetProductionQueue { .. } => "SetProductionQueue",
        Order::BuyItem { .. } => "BuyItem",
        Order::BuyTile { .. } => "BuyTile",
        Order::SetResearch { .. } => "SetResearch",
        Order::SetResearchQueue { .. } => "SetResearchQueue",
        Order::SetResearchGoal { .. } => "SetResearchGoal",
        Order::SetScienceConversion { .. } => "SetScienceConversion",
        Order::RangedAttack { .. } => "RangedAttack",
        Order::UpgradeUnit { .. } => "UpgradeUnit",
        Order::UpgradeSiege { .. } => "UpgradeSiege",
        Order::RemoveSiege { .. } => "RemoveSiege",
        Order::PromoteUnit { .. } => "PromoteUnit",
        Order::RenameUnit { .. } => "RenameUnit",
        Order::Pillage { .. } => "Pillage",
        Order::AirStrike { .. } => "AirStrike",
        Order::Rebase { .. } => "Rebase",
        Order::AirHeal { .. } => "AirHeal",
        Order::AirRecon { .. } => "AirRecon",
        Order::UpgradeAircraft { .. } => "UpgradeAircraft",
        Order::Action { action } => match action {
            Action::Swarm => "Action::Swarm",
            Action::Sakoku { .. } => "Action::Sakoku",
            Action::Tomb { .. } => "Action::Tomb",
            Action::Broadcast => "Action::Broadcast",
            Action::ChooseFreeTechs { .. } => "Action::ChooseFreeTechs",
            Action::RetireVeteran { .. } => "Action::RetireVeteran",
            Action::PayAgeCard { .. } => "Action::PayAgeCard",
            Action::CallTheWild => "Action::CallTheWild",
            Action::ScorchedEarth => "Action::ScorchedEarth",
        },
        Order::GiveGold { .. } => "GiveGold",
        Order::BuyCity { .. } => "BuyCity",
        Order::PursueMission { .. } => "PursueMission",
        Order::SetProvinceSeat { .. } => "SetProvinceSeat",
        Order::SetProvinceProgramme { .. } => "SetProvinceProgramme",
        Order::SetCityProvinceOverride { .. } => "SetCityProvinceOverride",
        Order::SetCityDisposition { .. } => "SetCityDisposition",
    }
}

const ALL_ORDER_TAGS: &[&str] = &[
    "DeclareWar",
    "BreakTreaty",
    "ProposeTreaty",
    "Coalition",
    "RespondToProposal",
    "WithdrawProposal",
    "SetAutomation",
    "SetAutoFire",
    "MoveUnit",
    "MoveUnitPath",
    "SleepUnit",
    "SkipUnit",
    "FoundCity",
    "DisbandUnit",
    "Raze",
    "SetProduction",
    "SetCityAutomation",
    "SetProductionQueue",
    "BuyItem",
    "BuyTile",
    "SetResearch",
    "SetResearchQueue",
    "SetResearchGoal",
    "SetScienceConversion",
    "RangedAttack",
    "UpgradeUnit",
    "UpgradeSiege",
    "RemoveSiege",
    "PromoteUnit",
    "RenameUnit",
    "Pillage",
    "AirStrike",
    "Rebase",
    "AirHeal",
    "AirRecon",
    "UpgradeAircraft",
    "Action::Swarm",
    "Action::Sakoku",
    "Action::Tomb",
    "Action::Broadcast",
    "Action::ChooseFreeTechs",
    "Action::RetireVeteran",
    "Action::PayAgeCard",
    "Action::CallTheWild",
    "Action::ScorchedEarth",
    "GiveGold",
    "BuyCity",
    "PursueMission",
    "SetProvinceSeat",
    "SetProvinceProgramme",
    "SetCityProvinceOverride",
    "SetCityDisposition",
];

const ALL_PERKS: &[VeteranPerk] = &[
    VeteranPerk::Bulwark,
    VeteranPerk::Shock,
    VeteranPerk::HoldTheLine,
    VeteranPerk::Breacher,
    VeteranPerk::Stalwart,
    VeteranPerk::Vanguard,
    VeteranPerk::Volley,
    VeteranPerk::Siegecraft,
    VeteranPerk::Overwatch,
    VeteranPerk::Deadeye,
    VeteranPerk::FieldBattery,
    VeteranPerk::Bombardment,
    VeteranPerk::Charge,
    VeteranPerk::Raider,
    VeteranPerk::HeavyArmour,
    VeteranPerk::Breakthrough,
    VeteranPerk::Pursuit,
    VeteranPerk::Outflank,
    VeteranPerk::Dogfighter,
    VeteranPerk::DiveBomber,
    VeteranPerk::PrecisionBombing,
    VeteranPerk::GroundCrew,
    VeteranPerk::Ace,
    VeteranPerk::Pathfinder,
];

const ALL_RESOURCES: &[Resource] = &[
    Resource::Wheat,
    Resource::Cattle,
    Resource::Stone,
    Resource::Copper,
    Resource::Fish,
    Resource::Iron,
    Resource::Niter,
    Resource::Coal,
    Resource::Oil,
    Resource::Silicon,
];

const ALL_IMPROVEMENTS: &[ImprovementKind] = &[
    ImprovementKind::Farm,
    ImprovementKind::Pasture,
    ImprovementKind::Quarry,
    ImprovementKind::Mine,
    ImprovementKind::LumberMill,
    ImprovementKind::Aquaculture,
    ImprovementKind::OilWell,
    ImprovementKind::SaltpetreWorks,
    ImprovementKind::QuartzMine,
    ImprovementKind::FishingBoats,
];

const ALL_PROJECTS: &[IndustryProject] = &[
    IndustryProject::Gold,
    IndustryProject::Science,
    IndustryProject::Food,
    IndustryProject::Grow,
];

const ALL_FOCUSES: &[CityBuildFocus] = &[
    CityBuildFocus::Military,
    CityBuildFocus::Economy,
    CityBuildFocus::Gold,
    CityBuildFocus::Science,
    CityBuildFocus::Food,
];

const ALL_TREATIES: &[TreatyKind] = &[
    TreatyKind::Peace,
    TreatyKind::Alliance,
    TreatyKind::OpenBorders,
    TreatyKind::Trade,
];

const ALL_AGREEMENTS: &[Agreement] = &[Agreement::Security, Agreement::OpenBorders];

const ALL_CONVERSIONS: &[ScienceConversion] = &[
    ScienceConversion::Gold,
    ScienceConversion::Food,
    ScienceConversion::Production,
];

fn pick<T: Copy>(rng: &mut Rng, slice: &[T]) -> T {
    slice[rng.range(0, slice.len() as i64 - 1) as usize]
}

fn shuffle<T>(rng: &mut Rng, slice: &mut [T]) {
    if slice.len() <= 1 {
        return;
    }
    for i in (1..slice.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        slice.swap(i, j);
    }
}

fn attempt<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|payload| {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_else(|| "non-string panic".to_owned())
    })
}

/// Deep invariant oracle: runs `validation::check_state` plus structural, occupancy,
/// tile-ownership, walls, aircraft, diplomacy symmetry, river symmetry, and elimination checks.
fn assert_deep_invariants(state: &GameState, context: &str) {
    if let Err(err) = validation::check_state(state) {
        panic!("{context}: validation::check_state failed: {err}");
    }

    // 1. Units: passability, HP/moves/fortify bounds, no same-class stacking, no cross-team tile
    //    sharing, promotions bounds, and living-owner consistency.
    let mut tile_class: BTreeMap<(Hex, bool), UnitId> = BTreeMap::new();
    let mut tile_team: BTreeMap<Hex, TeamId> = BTreeMap::new();
    for (&id, u) in state.units.iter() {
        assert_eq!(id, u.id, "{context}: unit map key/id mismatch");
        assert!(
            id.0 <= state.next_unit_id,
            "{context}: unit id {:?} exceeds next_unit_id {}",
            id,
            state.next_unit_id
        );
        assert!(
            state.unit_step_cost(u, u.pos).is_some(),
            "{context}: unit {:?} ({:?}, owner {:?}) stands on impassable tile {:?}",
            u.id,
            u.kind,
            u.owner,
            u.pos
        );
        assert!(
            (1..=data::UNIT_HP).contains(&u.hp),
            "{context}: unit {:?} hp out of range: {}",
            u.id,
            u.hp
        );
        assert!(
            u.moves_left >= 0,
            "{context}: unit {:?} negative moves_left: {}",
            u.id,
            u.moves_left
        );
        assert!(
            (0..=data::FORTIFY_MAX).contains(&u.fortify),
            "{context}: unit {:?} fortify out of range: {}",
            u.id,
            u.fortify
        );
        assert!(
            u.promotions.len() <= usize::from(legatum_core::rules::promotion::MAX_VETERAN_TIERS),
            "{context}: unit {:?} has too many promotions: {:?}",
            u.id,
            u.promotions
        );
        let unique_perks: BTreeSet<_> = u.promotions.iter().copied().collect();
        assert_eq!(
            unique_perks.len(),
            u.promotions.len(),
            "{context}: unit {:?} has duplicate promotions: {:?}",
            u.id,
            u.promotions
        );
        assert!(
            !data::is_aircraft(u.kind),
            "{context}: aircraft {:?} present in map units",
            u.id
        );
        if u.owner.is_barbarian() {
            assert!(
                state.barbarians.is_some(),
                "{context}: barbarian unit {:?} exists with barbarians off",
                u.id
            );
        } else {
            assert!(
                state.player(u.owner).alive,
                "{context}: dead player {:?} still owns unit {:?}",
                u.owner,
                u.id
            );
        }
        let military = data::unit_stats(u.kind).military;
        if let Some(prev) = tile_class.insert((u.pos, military), u.id) {
            panic!(
                "{context}: same-class stacking at {:?}: {:?} and {:?} (military={military})",
                u.pos, prev, u.id
            );
        }
        let team = state.team_of(u.owner);
        if let Some(prev_team) = tile_team.insert(u.pos, team) {
            assert_eq!(
                prev_team, team,
                "{context}: cross-team tile sharing at {:?}: {:?} vs {:?}",
                u.pos, prev_team, team
            );
        }
    }

    // 2. Aircraft: valid kind, HP bounds, unique IDs disjoint from units, city exists, owner alive,
    //    hangar cap respected.
    let mut aircraft_ids = BTreeSet::new();
    let mut hangar_counts: BTreeMap<CityId, usize> = BTreeMap::new();
    for a in &state.aircraft {
        assert!(
            aircraft_ids.insert(a.id),
            "{context}: duplicate aircraft id {:?}",
            a.id
        );
        assert!(
            !state.units.contains_key(&a.id),
            "{context}: aircraft id {:?} collides with land unit",
            a.id
        );
        assert!(
            a.id.0 <= state.next_unit_id,
            "{context}: aircraft id {:?} exceeds next_unit_id {}",
            a.id,
            state.next_unit_id
        );
        assert!(
            data::is_aircraft(a.kind),
            "{context}: non-aircraft kind {:?} in aircraft list",
            a.kind
        );
        assert!(
            (1..=data::UNIT_HP).contains(&a.hp),
            "{context}: aircraft {:?} hp out of range: {}",
            a.id,
            a.hp
        );
        assert!(
            a.promotions.len() <= usize::from(legatum_core::rules::promotion::MAX_VETERAN_TIERS),
            "{context}: aircraft {:?} has too many promotions: {:?}",
            a.id,
            a.promotions
        );
        let city = state.cities.get(&a.city).unwrap_or_else(|| {
            panic!(
                "{context}: aircraft {:?} in missing city {:?}",
                a.id, a.city
            )
        });
        assert!(
            state.player(city.owner).alive,
            "{context}: aircraft {:?} belongs to dead player {:?}",
            a.id,
            city.owner
        );
        *hangar_counts.entry(a.city).or_default() += 1;
    }
    for (city_id, count) in hangar_counts {
        let owner = state.cities[&city_id].owner;
        let cap = data::air_base_cap(&state.player(owner).techs);
        assert!(
            count <= cap,
            "{context}: city {:?} hangar count {count} exceeds cap {cap}",
            city_id
        );
    }

    // 3. Cities & tile ownership consistency.
    let mut capitals_by_player: BTreeMap<PlayerId, usize> = BTreeMap::new();
    for (&id, c) in state.cities.iter() {
        assert_eq!(id, c.id, "{context}: city map key/id mismatch");
        assert!(
            id.0 <= state.next_city_id,
            "{context}: city id {:?} exceeds next_city_id {}",
            id,
            state.next_city_id
        );
        assert!(
            !c.owner.is_barbarian(),
            "{context}: barbarian owns city {:?}",
            id
        );
        assert!(
            state.player(c.owner).alive,
            "{context}: dead player {:?} owns city {:?}",
            c.owner,
            id
        );
        assert!(
            state.map.move_cost(c.pos).is_some(),
            "{context}: city {:?} stands on impassable tile {:?}",
            id,
            c.pos
        );
        assert!(
            (0..=data::CITY_HP).contains(&c.hp),
            "{context}: city {:?} hp out of range: {}",
            id,
            c.hp
        );
        assert!(
            c.population >= 1,
            "{context}: city {:?} invalid population {}",
            id,
            c.population
        );
        assert!(
            c.walls_upgrades <= data::MAX_WALL_UPGRADES,
            "{context}: city {:?} walls_upgrades {} exceeds max",
            id,
            c.walls_upgrades
        );
        assert!(
            c.walls_damage >= 0 && c.walls_damage <= c.walls_max_hp(),
            "{context}: city {:?} walls_damage {} outside 0..={}",
            id,
            c.walls_damage,
            c.walls_max_hp()
        );
        let tile = state.map.get(c.pos).expect("city pos in map");
        assert_eq!(
            tile.city,
            Some(id),
            "{context}: city {:?} center tile {:?} has city {:?}",
            id,
            c.pos,
            tile.city
        );
        assert_eq!(
            tile.owner,
            Some(c.owner),
            "{context}: city {:?} center tile {:?} has owner {:?}, expected {:?}",
            id,
            c.pos,
            tile.owner,
            c.owner
        );
        let team = state.team_of(c.owner);
        if let Some(prev_team) = tile_team.insert(c.pos, team) {
            assert_eq!(
                prev_team, team,
                "{context}: city {:?} shares tile {:?} with rival team {:?}",
                id, c.pos, prev_team
            );
        }
        if c.is_capital {
            *capitals_by_player.entry(c.owner).or_default() += 1;
        }
    }

    // Tile ownership & river symmetry checks.
    for (idx, tile) in state.map.tiles.iter().enumerate() {
        let hex = state.map.hex_at(idx);
        match (tile.owner, tile.city) {
            (Some(owner), Some(cid)) => {
                let city = state.cities.get(&cid).unwrap_or_else(|| {
                    panic!("{context}: tile {hex:?} points to missing city {cid:?}")
                });
                assert_eq!(
                    city.owner, owner,
                    "{context}: tile {hex:?} owner {owner:?} disagrees with city {cid:?} owner {:?}",
                    city.owner
                );
            }
            (None, None) => {}
            (owner, cid) => {
                panic!("{context}: tile {hex:?} inconsistent owner={owner:?} city={cid:?}");
            }
        }
        if tile.river != 0 {
            for dir in 0..6 {
                if tile.has_river_edge(dir) {
                    let neighbor = hex.neighbor(dir);
                    if let Some(nt) = state.map.get(neighbor) {
                        assert!(
                            nt.has_river_edge((dir + 3) % 6),
                            "{context}: asymmetric river edge between {hex:?} (dir {dir}) and {neighbor:?}"
                        );
                    }
                }
            }
        }
    }

    // 4. Player invariants: living/dead city counts, capital count, no-Gold economy, explored len.
    for p in &state.players {
        assert_eq!(
            p.explored.len(),
            state.map.len(),
            "{context}: player {:?} explored len mismatch",
            p.id
        );
        assert!(
            (0..=validation::MAX_GOLD).contains(&p.gold),
            "{context}: player {:?} gold out of range: {}",
            p.id,
            p.gold
        );
        if data::no_gold_rules(state.setup.rule_experiments.faction_rules_off, p.faction) {
            assert_eq!(
                p.gold, 0,
                "{context}: no-Gold faction {:?} ({:?}) accumulated gold {}",
                p.faction, p.id, p.gold
            );
        }
        let city_count = state.cities_of(p.id).count();
        let cap_count = capitals_by_player.get(&p.id).copied().unwrap_or(0);
        if p.alive {
            assert!(
                city_count >= 1,
                "{context}: living player {:?} has 0 cities",
                p.id
            );
            assert!(
                cap_count <= 1,
                "{context}: living player {:?} has {cap_count} capitals",
                p.id
            );
        } else {
            assert_eq!(
                city_count, 0,
                "{context}: eliminated player {:?} still has {city_count} cities",
                p.id
            );
        }
    }

    // 5. Diplomacy symmetry and consistency.
    if let Some(d) = &state.diplomacy {
        let mut seen_pairs = BTreeSet::new();
        for r in &d.relations {
            assert!(
                r.a < r.b,
                "{context}: diplomacy relation not canonical (a < b): {:?} vs {:?}",
                r.a,
                r.b
            );
            assert!(
                seen_pairs.insert((r.a, r.b)),
                "{context}: duplicate diplomacy relation ({:?}, {:?})",
                r.a,
                r.b
            );
            if r.state == RelationState::Alliance {
                assert!(
                    r.security.is_some(),
                    "{context}: Alliance relation ({:?}, {:?}) missing security treaty",
                    r.a,
                    r.b
                );
            }
        }
        let living_teams: Vec<TeamId> = state
            .players
            .iter()
            .filter(|p| p.alive)
            .map(|p| p.team)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        for (i, &a) in living_teams.iter().enumerate() {
            for &b in &living_teams[i + 1..] {
                assert!(
                    d.relation(a, b).is_some(),
                    "{context}: missing diplomacy relation between living teams {:?} and {:?}",
                    a,
                    b
                );
            }
        }
        if let Some(contacts) = &d.contacts {
            for &(a, b) in contacts {
                assert!(
                    a < b,
                    "{context}: diplomacy contact pair not canonical: ({:?}, {:?})",
                    a,
                    b
                );
            }
        }
        for &(a, b) in &d.open_borders {
            assert!(
                a < b,
                "{context}: open_borders pair not canonical: ({:?}, {:?})",
                a,
                b
            );
            if let Some(r) = d.relation(a, b) {
                assert_eq!(
                    r.state,
                    RelationState::Peace,
                    "{context}: open_borders active for non-Peace pair ({:?}, {:?}): {:?}",
                    a,
                    b,
                    r.state
                );
            }
        }
        let mut proposal_ids = BTreeSet::new();
        for prop in &d.proposals {
            assert!(
                proposal_ids.insert(prop.id),
                "{context}: duplicate proposal id {:?}",
                prop.id
            );
            assert!(
                prop.id.0 <= d.next_proposal_id,
                "{context}: proposal id {:?} exceeds next_proposal_id {}",
                prop.id,
                d.next_proposal_id
            );
            assert_ne!(
                prop.from, prop.to,
                "{context}: self-targeted proposal {:?}",
                prop.id
            );
        }
        for deal in &d.gpt_deals {
            assert!(
                !state.at_war(deal.from, deal.to),
                "{context}: active GPT deal between at-War players {:?} and {:?}",
                deal.from,
                deal.to
            );
            assert!(
                state.player(deal.from).alive && state.player(deal.to).alive,
                "{context}: active GPT deal involves eliminated player ({:?}, {:?})",
                deal.from,
                deal.to
            );
        }
        for deal in &d.resource_deals {
            assert!(
                !state.at_war(deal.from, deal.to),
                "{context}: active resource deal between at-War players {:?} and {:?}",
                deal.from,
                deal.to
            );
            assert!(
                state.player(deal.from).alive && state.player(deal.to).alive,
                "{context}: active resource deal involves eliminated player ({:?}, {:?})",
                deal.from,
                deal.to
            );
        }
    }
}

fn add_city(state: &mut GameState, player: PlayerId, pos: Hex) -> CityId {
    let settler = spawn_unit(state, player, UnitKind::Settler, pos);
    legatum_core::rules::cities::found_city(state, settler, &mut Vec::new())
        .expect("fixture city site")
}

/// Build a standard or all-AI game with deals & barbarians enabled across varied faction rosters.
fn make_early_game(
    seed: u64,
    faction_offset: usize,
    all_ai: bool,
    ai_alliances: bool,
) -> GameState {
    let mut setup = if all_ai {
        GameSetup::all_ai(seed)
    } else {
        let f0 = Faction::ALL[faction_offset % Faction::ALL.len()];
        let f1 = Faction::ALL[(faction_offset + 1) % Faction::ALL.len()];
        GameSetup::standard(seed, [f0, f1])
    };
    // Assign diverse factions across all 8 seats so all 13 factions get exercised across seeds.
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.faction = Faction::ALL[(faction_offset + i) % Faction::ALL.len()];
    }
    setup.deals = true;
    setup.barbarians = true;
    setup.ai_alliances = ai_alliances;
    new_game(&setup)
}

/// Build a rich late-game/mid-game state with 8 diverse factions, all technologies unlocked for
/// some players, aircraft in hangars, promoted veterans (ground & air), captured raze-eligible
/// cities, strategic/bonus resources & improvements, wonders, diplomacy relations (Peace, War,
/// Alliance, Open Borders, proposals, GPT & resource leases), and barbarians enabled.
fn make_rich_midgame(seed: u64, faction_offset: usize) -> GameState {
    let width = 26;
    let height = 20;
    let mut players = Vec::new();
    for i in 0..8u8 {
        players.push(PlayerSetup {
            name: format!("Empire {i}"),
            faction: Faction::ALL[(faction_offset + usize::from(i)) % Faction::ALL.len()],
            team: TeamId(if i < 2 { 0 } else { i - 1 }),
            is_human: i < 2,
            difficulty: AiDifficulty::Normal,
            search: false,
            experimental: false,
        });
    }
    let setup = GameSetup {
        seed,
        width,
        height,
        players,
        turn_limit: Some(250),
        legacy_all_war: false,
        barbarians: true,
        ai_alliances: false,
        deals: true,
        blitz: false,
        industry: false,
        rule_experiments: Default::default(),
    };
    let mut map = Map::new(width, height, Terrain::Grassland);
    let mut rng = Rng::derive(seed, &[0x004d_4944_4741_4d45]);
    // Sprinkle varied terrain, Coast, Mountains, resources, and symmetric rivers.
    for row in 0..height {
        for col in 0..width {
            let h = Hex::from_offset(col, row);
            let tile = map.get_mut(h).unwrap();
            if row == 0 || row == height - 1 || col == 0 || col == width - 1 {
                tile.terrain = if (row + col) % 3 == 0 {
                    Terrain::Ocean
                } else {
                    Terrain::Coast
                };
            } else {
                tile.terrain = match rng.range(0, 12) {
                    0..=5 => Terrain::Grassland,
                    6..=8 => Terrain::Plains,
                    9 => Terrain::Forest,
                    10 => Terrain::Hills,
                    11 => Terrain::Desert,
                    _ => Terrain::Tundra,
                };
            }
        }
    }
    // Add symmetric river edges in the interior.
    for col in 4..20 {
        map.set_river_edge(Hex::from_offset(col, 9), 1);
    }

    // Ensure 8 well-spaced city sites on flat Grassland.
    let anchors: [(i32, i32); 8] = [
        (4, 4),
        (11, 4),
        (18, 4),
        (22, 7),
        (4, 14),
        (11, 14),
        (18, 14),
        (22, 13),
    ];
    for &(col, row) in &anchors {
        let center = Hex::from_offset(col, row);
        for h in center.within(2) {
            if let Some(t) = map.get_mut(h)
                && !matches!(t.terrain, Terrain::Coast | Terrain::Ocean)
            {
                t.terrain = Terrain::Grassland;
            }
        }
    }

    let mut state = blank_game(&setup, map);
    state.turn = 45;
    state.history.first_turn = 1;
    state.history.empires = vec![legatum_core::history::EmpireHistory::default(); 8];

    // Give players techs, gold, pending free techs, cities, resources, improvements, veterans, air.
    let all_techs_count = TechId::ALL.len();
    for (i, &(anchor_col, anchor_row)) in anchors.iter().enumerate() {
        let pid = PlayerId(i as u8);
        let no_gold = data::no_gold_rules(
            state.setup.rule_experiments.faction_rules_off,
            state.player(pid).faction,
        );
        // Unlock most techs for seats 0..6 (so aircraft, modern units, embarkation, siege,
        // improvements all work); leave some unknown so SetResearch/SetResearchQueue/ChooseFreeTechs
        // also have valid targets!
        let unlock_n = if i == 0 {
            all_techs_count
        } else if i < 6 {
            all_techs_count - 4
        } else {
            15
        };
        for &tech in &TechId::ALL[..unlock_n] {
            state.player_mut(pid).techs.insert(tech);
        }
        state.player_mut(pid).gold = if no_gold { 0 } else { 2500 };
        if i == 0 || i == 2 {
            state.player_mut(pid).free_techs_pending = 1;
        }
        let pos = Hex::from_offset(anchor_col, anchor_row);
        let is_sparta = state.player(pid).faction == Faction::Sparta;
        let cap = add_city(&mut state, pid, pos);
        let city = state.cities.get_mut(&cap).unwrap();
        city.population = 5;
        city.buildings.insert(BuildingKind::Granary);
        city.buildings.insert(BuildingKind::Workshop);
        city.buildings.insert(BuildingKind::Walls);
        city.walls_level = 3;
        if is_sparta {
            city.buildings.insert(BuildingKind::Agoge);
        }

        // Place strategic & bonus resources on owned ring tiles and improve them.
        let ring_resources = [
            Resource::Iron,
            Resource::Niter,
            Resource::Coal,
            Resource::Oil,
            Resource::Wheat,
            Resource::Cattle,
        ];
        for (k, h) in pos.neighbors().into_iter().enumerate() {
            if let Some(t) = state.map.get_mut(h)
                && t.owner == Some(pid)
                && t.terrain.is_land()
            {
                t.resource = Some(ring_resources[k % ring_resources.len()]);
                t.improved = true;
            }
        }

        // Spawn diverse land units around the city: melee veteran (promotable/renamable),
        // ranged archer/artillery, mounted unit, settler.
        let mut free_neighbors: Vec<Hex> = pos
            .within(2)
            .into_iter()
            .filter(|&h| {
                h != pos
                    && state.map.move_cost(h).is_some()
                    && state.city_at(h).is_none()
                    && state.units_at(h).next().is_none()
            })
            .collect();
        free_neighbors.sort();

        if let Some(&h0) = free_neighbors.first() {
            let u = spawn_unit(&mut state, pid, UnitKind::Infantry, h0);
            let unit = state.units.get_mut(&u).unwrap();
            unit.xp = 200; // level 3+ eligible for promotions & RenameUnit & RetireVeteran
            unit.hp = 70; // damaged so SleepUnit { until_healed: true } is valid
        }
        if let Some(&h1) = free_neighbors.get(1) {
            let u = spawn_unit(&mut state, pid, UnitKind::Artillery, h1);
            let unit = state.units.get_mut(&u).unwrap();
            unit.xp = 80;
        }
        if let Some(&h2) = free_neighbors.get(2) {
            let u = spawn_unit(&mut state, pid, UnitKind::Horseman, h2);
            let unit = state.units.get_mut(&u).unwrap();
            unit.xp = 40;
        }
        if let Some(&h3) = free_neighbors.get(3) {
            spawn_unit(&mut state, pid, UnitKind::Settler, h3);
        }

        // Add aircraft for players who know AirPower.
        if state.player(pid).techs.contains(&TechId::AirPower) {
            let fighter_id = state.alloc_unit_id();
            state.aircraft.push(Aircraft {
                id: fighter_id,
                kind: UnitKind::Fighter,
                city: cap,
                hp: 80,
                xp: 200,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            let bomber_id = state.alloc_unit_id();
            state.aircraft.push(Aircraft {
                id: bomber_id,
                kind: UnitKind::Bomber,
                city: cap,
                hp: 90,
                xp: 60,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
        }
    }

    // Add a second captured non-capital city for seat 0 (founded by seat 2) so Raze & Rebase work.
    let extra_pos = Hex::from_offset(7, 9);
    if state.city_at(extra_pos).is_none()
        && state
            .cities
            .values()
            .all(|c| c.pos.distance(extra_pos) > data::MIN_CITY_GAP)
    {
        if let Some(t) = state.map.get_mut(extra_pos) {
            t.terrain = Terrain::Grassland;
        }
        let captured = add_city(&mut state, PlayerId(0), extra_pos);
        let c = state.cities.get_mut(&captured).unwrap();
        c.founder = PlayerId(2);
        c.population = 3;
        c.resistance = 0;
        c.is_capital = false;
        c.original_capital = false;
    }

    // Set up varied diplomatic relations: contacts met, some wars, an alliance, open borders,
    // an active GPT deal, and an active resource lease.
    let all_teams = state.teams();
    if let Some(d) = &mut state.diplomacy {
        d.meet_all(&all_teams);
        // Team 0 at War with Team 1 and Team 2; Allied with Team 3; Open Borders with Team 4.
        for r in &mut d.relations {
            if r.between(TeamId(0), TeamId(1)) || r.between(TeamId(0), TeamId(2)) {
                r.state = RelationState::War;
                r.war_id = Some(1);
                r.declarers = vec![TeamId(0)];
            } else if r.between(TeamId(0), TeamId(3)) {
                r.state = RelationState::Alliance;
                r.security = Some(diplomacy::SecurityTreaty {
                    id: 1,
                    started_turn: 30,
                    protected_until: 40,
                    coalition_target: None,
                });
            }
        }
        d.next_treaty_id = 2;
        d.next_war_id = 2;
        d.open_borders.insert(diplomacy::pair(TeamId(0), TeamId(4)));
        if !data::no_gold_rules(
            state.setup.rule_experiments.faction_rules_off,
            state.players[0].faction,
        ) && !data::no_gold_rules(
            state.setup.rule_experiments.faction_rules_off,
            state.players[5].faction,
        ) {
            d.gpt_deals.push(diplomacy::ActiveGptDeal {
                from: PlayerId(0),
                to: PlayerId(5),
                gold_per_turn: 5,
                turns_left: 10,
            });
        }
        d.resource_deals.push(diplomacy::ActiveResourceDeal {
            from: PlayerId(0),
            to: PlayerId(5),
            resource: Resource::Iron,
            amount: 1,
            turns_left: 10,
        });
    }

    legatum_core::resources::update_supply(&mut state, &mut Vec::new());
    legatum_core::visibility::update_explored(&mut state);
    assert_deep_invariants(&state, "make_rich_midgame initial");
    state
}

/// Generate a rich adversarial mix of orders covering EVERY `Order` and `Action` variant:
/// valid actions, boundary/overflow values, stale IDs, foreign IDs, duplicates, and conflicts.
fn generate_exhaustive_fuzz_orders(
    state: &GameState,
    seed: u64,
    step: usize,
    seen_tags: &mut BTreeSet<&'static str>,
) -> Orders {
    let mut all_orders = Orders::new();
    let all_unit_ids: Vec<UnitId> = state.units.keys().copied().collect();
    let all_city_ids: Vec<CityId> = state.cities.keys().copied().collect();
    let all_plane_ids: Vec<UnitId> = state.aircraft.iter().map(|a| a.id).collect();
    let all_teams = state.teams();
    let proposal_ids: Vec<ProposalId> = state
        .diplomacy
        .as_ref()
        .map(|d| {
            d.proposals
                .iter()
                .map(|p| p.id)
                .chain(d.calls.iter().map(|c| c.id))
                .collect()
        })
        .unwrap_or_default();

    let extreme_hexes = [
        Hex::new(0, 0),
        Hex::from_offset(-1, 0),
        Hex::from_offset(state.map.width, state.map.height),
        Hex::new(i32::MIN, i32::MAX),
        Hex::new(i32::MAX, i32::MIN),
        Hex::new(i32::MAX, i32::MAX),
        Hex::new(i32::MIN, i32::MIN),
    ];
    let extreme_ints = [
        i32::MIN,
        i32::MIN + 1,
        -1000,
        -1,
        0,
        1,
        10,
        999,
        1000,
        i32::MAX - 1,
        i32::MAX,
    ];
    let weird_names = [
        "",
        "   ",
        "Vanguard I",
        "A\0B\nC\r\tD",
        "🛡️⚔️🔥LongVeteranNameExceedingThirtyTwoUnicodeScalarValues1234567890",
        "Legio IX Hispana",
    ];

    let pick_hex = |rng: &mut Rng, near: Option<Hex>| -> Hex {
        if rng.chance(25) {
            pick(rng, &extreme_hexes)
        } else if let Some(center) = near
            && state.map.contains(center)
        {
            let ring: Vec<Hex> = center.within(3);
            pick(rng, &ring)
        } else {
            let col = rng.range(0, (state.map.width - 1).max(0) as i64) as i32;
            let row = rng.range(0, (state.map.height - 1).max(0) as i64) as i32;
            Hex::from_offset(col, row)
        }
    };

    let pick_unit = |rng: &mut Rng, own: &[UnitId]| -> UnitId {
        match rng.range(0, 9) {
            0..=5 if !own.is_empty() => pick(rng, own),
            6..=7 if !all_unit_ids.is_empty() => pick(rng, &all_unit_ids),
            8 => UnitId(0),
            _ => UnitId(u32::MAX),
        }
    };

    let pick_city = |rng: &mut Rng, own: &[CityId]| -> CityId {
        match rng.range(0, 9) {
            0..=5 if !own.is_empty() => pick(rng, own),
            6..=7 if !all_city_ids.is_empty() => pick(rng, &all_city_ids),
            8 => CityId(0),
            _ => CityId(u32::MAX),
        }
    };

    let pick_plane = |rng: &mut Rng, own_planes: &[UnitId]| -> UnitId {
        match rng.range(0, 9) {
            0..=5 if !own_planes.is_empty() => pick(rng, own_planes),
            6..=7 if !all_plane_ids.is_empty() => pick(rng, &all_plane_ids),
            8 => UnitId(0),
            _ => UnitId(u32::MAX),
        }
    };

    let pick_team = |rng: &mut Rng| -> TeamId {
        match rng.range(0, 9) {
            0..=7 if !all_teams.is_empty() => pick(rng, &all_teams),
            8 => TeamId(u8::MAX),
            _ => TeamId(99),
        }
    };

    let pick_prod_item = |rng: &mut Rng, near: Option<Hex>| -> ProductionItem {
        match rng.range(0, 4) {
            0 => ProductionItem::Unit {
                unit: pick(rng, &UnitKind::ALL),
            },
            1 => ProductionItem::Building {
                building: pick(rng, &BuildingKind::ALL),
            },
            2 => ProductionItem::Wonder {
                building: pick(rng, &BuildingKind::ALL),
                tile: pick_hex(rng, near),
            },
            3 => ProductionItem::Project {
                project: pick(rng, ALL_PROJECTS),
            },
            _ => ProductionItem::Improvement {
                improvement: pick(rng, ALL_IMPROVEMENTS),
                tile: pick_hex(rng, near),
            },
        }
    };

    for player in &state.players {
        let p = player.id;
        let mut rng = Rng::derive(seed, &[STRESS_STREAM, step as u64, u64::from(p.0)]);
        let own_units: Vec<UnitId> = state.units_of(p).map(|u| u.id).collect();
        let own_cities: Vec<CityId> = state.cities_of(p).map(|c| c.id).collect();
        let own_planes: Vec<UnitId> = state
            .aircraft
            .iter()
            .filter(|a| air::owner_of(state, a) == Some(p))
            .map(|a| a.id)
            .collect();
        let mut list = Vec::new();

        // Emit a guaranteed sweep of EVERY Order and Action variant rotating across players/steps
        // plus random combinations so every turn hits both valid and adversarial branches.
        let sample_unit = pick_unit(&mut rng, &own_units);
        let sample_unit_pos = state.units.get(&sample_unit).map(|u| u.pos);
        let sample_city = pick_city(&mut rng, &own_cities);
        let sample_city_pos = state.cities.get(&sample_city).map(|c| c.pos);
        let sample_plane = pick_plane(&mut rng, &own_planes);
        let sample_prop = if !proposal_ids.is_empty() && rng.chance(70) {
            pick(&mut rng, &proposal_ids)
        } else if rng.chance(50) {
            ProposalId(0)
        } else {
            ProposalId(u32::MAX)
        };

        // 1. Diplomacy variants
        list.push(Order::DeclareWar {
            against: pick_team(&mut rng),
            breach: rng.chance(50),
        });
        list.push(Order::BreakTreaty {
            with: pick_team(&mut rng),
            agreement: pick(&mut rng, ALL_AGREEMENTS),
        });
        let res_count = rng.range(0, 3) as usize;
        let resources: Vec<ResourceTerm> = (0..res_count)
            .map(|_| ResourceTerm {
                resource: pick(&mut rng, ALL_RESOURCES),
                amount: pick(&mut rng, &extreme_ints),
            })
            .collect();
        list.push(Order::ProposeTreaty {
            to: pick_team(&mut rng),
            kind: pick(&mut rng, ALL_TREATIES),
            gold: pick(&mut rng, &extreme_ints),
            gold_per_turn: pick(&mut rng, &extreme_ints),
            food_per_turn: pick(&mut rng, &extreme_ints),
            resources,
        });
        list.push(Order::Coalition {
            against: pick_team(&mut rng),
            join: rng.chance(50),
        });
        list.push(Order::RespondToProposal {
            proposal: sample_prop,
            accept: rng.chance(60),
            explanation: None,
        });
        list.push(Order::WithdrawProposal {
            proposal: sample_prop,
        });

        // 2. Unit free actions & standard actions (including real units + stale/foreign/duplicates)
        for &u_id in own_units.iter().take(4) {
            let pos = state.units[&u_id].pos;
            let choice = rng.range(0, 14);
            match choice {
                0 => list.push(Order::MoveUnit {
                    unit: u_id,
                    to: pick_hex(&mut rng, Some(pos)),
                }),
                1 => {
                    let h1 = pick_hex(&mut rng, Some(pos));
                    let h2 = pick_hex(&mut rng, Some(h1));
                    list.push(Order::MoveUnitPath {
                        unit: u_id,
                        to: h2,
                        path: vec![h1, h2],
                        stop_on_block: rng.chance(50),
                    });
                }
                2 => list.push(Order::SetAutomation {
                    unit: u_id,
                    automation: rng.chance(70).then_some(Automation::Explore),
                    path: vec![pick_hex(&mut rng, Some(pos))],
                    stop_reason: rng.chance(40).then_some(ExploreStopReason::Blocked),
                }),
                3 => list.push(Order::SetAutoFire {
                    unit: u_id,
                    enabled: rng.chance(50),
                    target: rng.chance(50).then(|| pick_hex(&mut rng, Some(pos))),
                }),
                4 => list.push(Order::SleepUnit {
                    unit: u_id,
                    until_healed: rng.chance(50),
                }),
                5 => list.push(Order::SkipUnit { unit: u_id }),
                6 => list.push(Order::FoundCity { unit: u_id }),
                7 => list.push(Order::RangedAttack {
                    unit: u_id,
                    target: pick_hex(&mut rng, Some(pos)),
                }),
                8 => list.push(Order::UpgradeUnit { unit: u_id }),
                9 => list.push(Order::UpgradeSiege { unit: u_id }),
                10 => list.push(Order::Pillage { unit: u_id }),
                11 => list.push(Order::PromoteUnit {
                    unit: u_id,
                    perk: pick(&mut rng, ALL_PERKS),
                }),
                12 => list.push(Order::RenameUnit {
                    unit: u_id,
                    name: weird_names[rng.range(0, weird_names.len() as i64 - 1) as usize].into(),
                }),
                _ => {
                    // Only occasionally disband an own unit so the army survives across turns.
                    if rng.chance(20) {
                        list.push(Order::DisbandUnit { unit: u_id });
                    } else {
                        list.push(Order::SkipUnit { unit: u_id });
                    }
                }
            }
        }
        // Always include explicit adversarial/boundary instances of every unit order variant
        // (targeting random/stale/foreign/duplicate IDs).
        list.push(Order::SetAutomation {
            unit: sample_unit,
            automation: Some(Automation::Explore),
            path: vec![pick_hex(&mut rng, sample_unit_pos)],
            stop_reason: Some(ExploreStopReason::Threatened),
        });
        list.push(Order::SetAutoFire {
            unit: sample_unit,
            enabled: true,
            target: Some(pick_hex(&mut rng, sample_unit_pos)),
        });
        list.push(Order::MoveUnit {
            unit: sample_unit,
            to: pick_hex(&mut rng, sample_unit_pos),
        });
        list.push(Order::MoveUnitPath {
            unit: sample_unit,
            to: pick_hex(&mut rng, sample_unit_pos),
            path: vec![pick_hex(&mut rng, sample_unit_pos)],
            stop_on_block: true,
        });
        list.push(Order::SleepUnit {
            unit: sample_unit,
            until_healed: step.is_multiple_of(2),
        });
        list.push(Order::SkipUnit { unit: sample_unit });
        list.push(Order::FoundCity { unit: sample_unit });
        list.push(Order::DisbandUnit {
            unit: if rng.chance(85) {
                UnitId(u32::MAX)
            } else {
                sample_unit
            },
        });
        list.push(Order::RangedAttack {
            unit: sample_unit,
            target: pick_hex(&mut rng, sample_unit_pos),
        });
        list.push(Order::UpgradeUnit { unit: sample_unit });
        list.push(Order::UpgradeSiege { unit: sample_unit });
        list.push(Order::RemoveSiege { unit: sample_unit });
        list.push(Order::PromoteUnit {
            unit: sample_unit,
            perk: pick(&mut rng, ALL_PERKS),
        });
        list.push(Order::RenameUnit {
            unit: sample_unit,
            name: weird_names[rng.range(0, weird_names.len() as i64 - 1) as usize].into(),
        });
        list.push(Order::Pillage { unit: sample_unit });

        // 3. City & research variants
        list.push(Order::Raze {
            city: sample_city,
            razing: rng.chance(50),
        });
        list.push(Order::PursueMission {
            chapter: 1,
            route: 1,
            city: Some(sample_city),
        });
        list.push(Order::SetProvinceSeat {
            city: sample_city,
            active: rng.chance(50),
        });
        list.push(Order::SetProvinceProgramme {
            seat: sample_city,
            programme: pick(
                &mut rng,
                &[
                    legatum_core::ProvinceProgramme::Develop,
                    legatum_core::ProvinceProgramme::Industrialize,
                    legatum_core::ProvinceProgramme::Fortify,
                ],
            ),
        });
        list.push(Order::SetCityProvinceOverride {
            city: sample_city,
            manual: rng.chance(50),
        });
        list.push(Order::SetCityDisposition {
            city: sample_city,
            disposition: pick(
                &mut rng,
                &[
                    legatum_core::CityDispositionChoice::Annex,
                    legatum_core::CityDispositionChoice::Occupy,
                    legatum_core::CityDispositionChoice::Raze,
                ],
            ),
        });
        list.push(Order::SetProduction {
            city: sample_city,
            item: pick_prod_item(&mut rng, sample_city_pos),
        });
        list.push(Order::SetCityAutomation {
            city: sample_city,
            focus: rng.chance(70).then(|| pick(&mut rng, ALL_FOCUSES)),
            picked: rng
                .chance(50)
                .then(|| pick_prod_item(&mut rng, sample_city_pos)),
        });
        let qlen = rng.range(0, 5) as usize;
        let queue: Vec<ProductionItem> = (0..qlen)
            .map(|_| pick_prod_item(&mut rng, sample_city_pos))
            .collect();
        list.push(Order::SetProductionQueue {
            city: sample_city,
            queue,
        });
        list.push(Order::BuyItem {
            city: sample_city,
            item: pick_prod_item(&mut rng, sample_city_pos),
        });
        list.push(Order::BuyTile {
            city: sample_city,
            tile: pick_hex(&mut rng, sample_city_pos),
        });
        list.push(Order::SetResearch {
            tech: pick(&mut rng, &TechId::ALL),
        });
        let rlen = rng.range(0, 5) as usize;
        let techs: Vec<TechId> = (0..rlen).map(|_| pick(&mut rng, &TechId::ALL)).collect();
        list.push(Order::SetResearchQueue { techs });
        list.push(Order::SetResearchGoal {
            tech: rng.chance(75).then(|| pick(&mut rng, &TechId::ALL)),
        });
        list.push(Order::SetScienceConversion {
            to: pick(&mut rng, ALL_CONVERSIONS),
        });

        // 4. Air variants
        list.push(Order::AirStrike {
            plane: sample_plane,
            target: pick_hex(&mut rng, sample_city_pos),
        });
        list.push(Order::Rebase {
            plane: sample_plane,
            to: pick_city(&mut rng, &own_cities),
        });
        list.push(Order::AirHeal {
            plane: sample_plane,
        });
        list.push(Order::AirRecon {
            plane: sample_plane,
            target: pick_hex(&mut rng, sample_city_pos),
        });
        list.push(Order::UpgradeAircraft {
            plane: sample_plane,
            to: rng.chance(50).then(|| pick(&mut rng, &UnitKind::ALL)),
        });

        // 5. All 9 Action variants + GiveGold + BuyCity
        let actions = [
            Action::Swarm,
            Action::Sakoku {
                close: rng.chance(50),
            },
            Action::Tomb {
                build: rng.chance(50),
            },
            Action::Broadcast,
            Action::ChooseFreeTechs {
                techs: (0..rng.range(0, 3))
                    .map(|_| pick(&mut rng, &TechId::ALL))
                    .collect(),
            },
            Action::RetireVeteran { unit: sample_unit },
            Action::PayAgeCard {
                era: match rng.range(0, 5) {
                    0 => 0,
                    1 => 1,
                    2 => 2,
                    3 => 8,
                    4 => 9,
                    _ => u8::MAX,
                },
                units: if rng.chance(50) {
                    vec![sample_unit]
                } else {
                    Vec::new()
                },
            },
            Action::CallTheWild,
            Action::ScorchedEarth,
        ];
        for action in actions {
            list.push(Order::Action { action });
        }
        let target_player = match rng.range(0, 9) {
            0..=7 => PlayerId(rng.range(0, (state.players.len() - 1) as i64) as u8),
            8 => PlayerId::BARBARIAN,
            _ => PlayerId(100),
        };
        list.push(Order::GiveGold {
            to: target_player,
            amount: pick(&mut rng, &extreme_ints),
        });
        list.push(Order::BuyCity {
            city: pick_city(&mut rng, &own_cities),
        });

        for o in &list {
            seen_tags.insert(order_tag(o));
        }
        all_orders.insert(p, list);
    }

    // Also include invalid/nonexistent PlayerIds to exercise live_orders & validate_orders guards.
    all_orders.insert(
        PlayerId(u8::MAX),
        vec![
            Order::DeclareWar {
                against: TeamId(0),
                breach: true,
            },
            Order::GiveGold {
                to: PlayerId(0),
                amount: i32::MAX,
            },
        ],
    );
    all_orders.insert(PlayerId(99), vec![Order::SkipUnit { unit: UnitId(1) }]);

    all_orders
}

/// 1. Exhaustive all-variant order fuzzing & panic/overflow freedom on both early-game maps
///    (across all 13 factions) and rich mid/late-game states.
#[test]
fn all_order_variants_adversarial_fuzz_and_deep_invariants() {
    let mut seen_tags = BTreeSet::new();
    let mut total_orders_processed = 0usize;

    // Regime A: Early-game generated maps across 3 seeds covering all 13 factions.
    for (i, &seed) in [3283_u64, 3284, 3285].iter().enumerate() {
        let mut state = make_early_game(seed, i * 5, i % 2 == 1, i == 2);
        assert_deep_invariants(&state, &format!("early seed={seed} init"));
        for step in 0..8 {
            let orders = generate_exhaustive_fuzz_orders(&state, seed, step, &mut seen_tags);
            total_orders_processed += orders.values().map(Vec::len).sum::<usize>();

            // Verify every fuzzed Order round-trips through JSON cleanly.
            if step == 0 {
                for (&p, list) in &orders {
                    let json = serde_json::to_string(list).expect("orders serialize");
                    let decoded: Vec<Order> =
                        serde_json::from_str(&json).expect("orders deserialize");
                    assert_eq!(list, &decoded, "order JSON round-trip failed for {p:?}");
                }
            }

            for (&p, list) in &orders {
                let errs = attempt(|| validate_orders(&state, p, list)).unwrap_or_else(|panic| {
                    panic!(
                        "validate_orders panicked: early seed={seed} step={step} player={p:?}: {panic}"
                    )
                });
                assert!(
                    errs.iter().all(|e| e.index < list.len())
                        && errs.windows(2).all(|w| w[0].index < w[1].index),
                    "validate_orders returned unsorted/out-of-bounds indices: early seed={seed} step={step} player={p:?}"
                );
            }

            let (next, _events) =
                attempt(|| resolve_turn(&state, &orders)).unwrap_or_else(|panic| {
                    panic!("resolve_turn panicked: early seed={seed} step={step}: {panic}")
                });
            assert_deep_invariants(&next, &format!("early seed={seed} step={step}"));
            state = next;
        }
    }

    // Regime B: Rich mid/late-game states across 2 faction offsets (covering all 13 factions,
    // aircraft, promotions, razing, treaties, GPT/resource deals, modern techs, wonders).
    for (i, &seed) in [9001_u64, 9002].iter().enumerate() {
        let mut state = make_rich_midgame(seed, i * 6);
        for step in 0..10 {
            let orders = generate_exhaustive_fuzz_orders(&state, seed, step, &mut seen_tags);
            total_orders_processed += orders.values().map(Vec::len).sum::<usize>();

            for (&p, list) in &orders {
                let errs = attempt(|| validate_orders(&state, p, list)).unwrap_or_else(|panic| {
                    panic!(
                        "validate_orders panicked: midgame seed={seed} step={step} player={p:?}: {panic}"
                    )
                });
                assert!(
                    errs.iter().all(|e| e.index < list.len())
                        && errs.windows(2).all(|w| w[0].index < w[1].index),
                    "validate_orders invalid indices: midgame seed={seed} step={step} player={p:?}"
                );
            }

            let (next, _events) =
                attempt(|| resolve_turn(&state, &orders)).unwrap_or_else(|panic| {
                    panic!("resolve_turn panicked: midgame seed={seed} step={step}: {panic}")
                });
            assert_deep_invariants(&next, &format!("midgame seed={seed} step={step}"));
            state = next;
        }
    }

    // Verify every single Order and Action variant was exercised.
    for &tag in ALL_ORDER_TAGS {
        assert!(
            seen_tags.contains(tag),
            "fuzz suite missed Order/Action variant: {tag}"
        );
    }
    assert!(
        total_orders_processed >= 10_000,
        "expected thousands of fuzzed orders, got {total_orders_processed}"
    );
}

/// 2. Targeted extreme numeric, payload, treasury-headroom, and post-victory continuation boundary
///    torture test.
#[test]
fn extreme_numeric_and_payload_boundaries_never_panic_or_overflow() {
    let mut state = make_rich_midgame(7777, 0);
    // Push treasuries & stored yields near MAX_GOLD / MAX_STORED to expose any i32 overflow.
    for p in &mut state.players {
        if !data::no_gold_rules(state.setup.rule_experiments.faction_rules_off, p.faction) {
            p.gold = validation::MAX_GOLD - 5;
        }
        p.science_stored = validation::MAX_STORED - 5;
    }
    for c in state.cities.values_mut() {
        c.food_stored = validation::MAX_STORED - 5;
        c.production_stored = validation::MAX_STORED - 5;
    }
    assert_deep_invariants(&state, "extreme headroom init");

    let p0 = PlayerId(0);
    let u0 = state.units_of(p0).next().unwrap().id;
    let c0 = state.cities_of(p0).next().unwrap().id;
    let plane0 = state
        .aircraft
        .iter()
        .find(|a| air::owner_of(&state, a) == Some(p0))
        .unwrap()
        .id;

    let huge_queue = vec![
        ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        };
        200
    ];
    let huge_techs = vec![TechId::RecursiveAi; 200];
    let huge_path = vec![Hex::new(i32::MAX, i32::MIN); 100];
    let extreme_hex = Hex::new(i32::MIN, i32::MAX);

    let torture_orders = vec![
        Order::GiveGold {
            to: PlayerId(1),
            amount: i32::MAX,
        },
        Order::GiveGold {
            to: PlayerId(1),
            amount: i32::MIN,
        },
        Order::GiveGold {
            to: PlayerId(1),
            amount: 0,
        },
        Order::GiveGold {
            to: PlayerId(1),
            amount: -1,
        },
        Order::GiveGold {
            to: p0,
            amount: 100,
        },
        Order::ProposeTreaty {
            to: TeamId(4),
            kind: TreatyKind::Trade,
            gold: i32::MAX,
            gold_per_turn: i32::MIN,
            food_per_turn: 0,
            resources: vec![
                ResourceTerm {
                    resource: Resource::Iron,
                    amount: i32::MAX,
                },
                ResourceTerm {
                    resource: Resource::Iron,
                    amount: i32::MIN,
                },
                ResourceTerm {
                    resource: Resource::Wheat,
                    amount: 0,
                },
            ],
        },
        Order::ProposeTreaty {
            to: TeamId(4),
            kind: TreatyKind::Alliance,
            gold: i32::MIN,
            gold_per_turn: i32::MAX,
            food_per_turn: 0,
            resources: vec![],
        },
        Order::ProposeTreaty {
            to: TeamId(4),
            kind: TreatyKind::Trade,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: i32::MIN,
            resources: vec![],
        },
        Order::SetProductionQueue {
            city: c0,
            queue: huge_queue,
        },
        Order::SetResearchQueue { techs: huge_techs },
        Order::MoveUnitPath {
            unit: u0,
            to: extreme_hex,
            path: huge_path.clone(),
            stop_on_block: true,
        },
        Order::SetAutomation {
            unit: u0,
            automation: Some(Automation::Explore),
            path: huge_path,
            stop_reason: None,
        },
        Order::BuyTile {
            city: c0,
            tile: extreme_hex,
        },
        Order::BuyItem {
            city: c0,
            item: ProductionItem::Wonder {
                building: BuildingKind::Fab18,
                tile: extreme_hex,
            },
        },
        Order::SetProduction {
            city: c0,
            item: ProductionItem::Improvement {
                improvement: ImprovementKind::Mine,
                tile: extreme_hex,
            },
        },
        Order::AirStrike {
            plane: plane0,
            target: extreme_hex,
        },
        Order::AirRecon {
            plane: plane0,
            target: extreme_hex,
        },
        Order::RenameUnit {
            unit: u0,
            name: "\0\x01\x1f\u{200b}".repeat(200),
        },
        Order::Action {
            action: Action::PayAgeCard {
                era: u8::MAX,
                units: vec![UnitId(u32::MAX); 50],
            },
        },
        Order::Action {
            action: Action::ChooseFreeTechs {
                techs: vec![TechId::Irrigation; 100],
            },
        },
    ];

    let mut orders = Orders::new();
    let p1 = PlayerId(1);
    let c1 = state.cities_of(p1).next().unwrap().id;
    let valid_u0_neighbor = state.units[&u0]
        .pos
        .neighbors()
        .into_iter()
        .find(|&h| state.map.move_cost(h).is_some())
        .unwrap_or(state.units[&u0].pos);
    let mut torture_p0 = torture_orders;
    torture_p0.push(Order::MoveUnitPath {
        unit: u0,
        to: extreme_hex,
        path: vec![valid_u0_neighbor, extreme_hex],
        stop_on_block: true,
    });
    torture_p0.push(Order::SetAutomation {
        unit: u0,
        automation: Some(Automation::Explore),
        path: vec![valid_u0_neighbor, extreme_hex],
        stop_reason: None,
    });
    // Simultaneous multi-player extreme out-of-bounds BuyTile bids directly exercise
    // `defer_contested_tile_buys` -> `tile_price` -> `tile_ring_percent` overflow safety.
    orders.insert(p0, torture_p0.clone());
    orders.insert(
        p1,
        vec![
            Order::BuyTile {
                city: c1,
                tile: extreme_hex,
            },
            Order::BuyTile {
                city: c1,
                tile: Hex::new(i32::MAX, i32::MIN),
            },
        ],
    );
    assert!(legatum_core::rules::cities::tile_ring_percent(i32::MAX) > 0);
    assert_eq!(
        legatum_core::rules::cities::tile_ring_percent(i32::MIN),
        100
    );
    assert!(legatum_core::rules::cities::tile_price(&state.cities[&c0], extreme_hex) >= 0);

    let errs = attempt(|| validate_orders(&state, p0, &torture_p0))
        .expect("validate_orders must not panic on torture payloads");
    assert!(errs.windows(2).all(|w| w[0].index < w[1].index));
    let (next, _) = attempt(|| resolve_turn(&state, &orders))
        .expect("resolve_turn must not panic on torture payloads");
    assert_deep_invariants(&next, "extreme headroom resolved");

    // Also test post-victory continuation ("One more turn") round-trip & resolution.
    let mut won = next;
    won.finished = true;
    won.winner = Some(TeamId(0));
    won.continue_after_victory()
        .expect("living human victor can continue");
    assert!(won.continued_after_victory && !won.finished);
    let (after_continue, _) = resolve_turn(&won, &Orders::new());
    assert!(!after_continue.finished && after_continue.continued_after_victory);
    assert_deep_invariants(&after_continue, "post-victory continuation");
}

/// 3. Save/load JSON round-trip exact identity: periodically serialize mid-game `GameState` to
///    JSON, deserialize it back, verify byte/hash/equality identity, and continue resolving N
///    turns with identical orders on both original and reloaded states; assert bit-for-bit
///    identical states, hashes, events, and player views on every turn.
#[test]
fn save_load_json_roundtrip_exact_identity_and_continuation() {
    let cases = [
        (
            "early_standard",
            make_early_game(5501, 0, false, false),
            5501_u64,
        ),
        (
            "early_all_ai_allied",
            make_early_game(5502, 7, true, true),
            5502_u64,
        ),
        ("rich_midgame", make_rich_midgame(5503, 3), 5503_u64),
    ];

    let mut dummy_tags = BTreeSet::new();
    for (label, mut original, seed) in cases {
        // Advance a few turns first so state accumulates history, tile_memory, proposals, etc.
        for step in 0..3 {
            let orders = generate_exhaustive_fuzz_orders(&original, seed, step, &mut dummy_tags);
            original = resolve_turn(&original, &orders).0;
        }

        // Perform two save/load checkpoints, each followed by 5 turns of parallel resolution.
        for checkpoint in 0..2 {
            let json_str = serde_json::to_string(&original)
                .unwrap_or_else(|e| panic!("{label} cp={checkpoint}: serialize failed: {e}"));
            let json_bytes = serde_json::to_vec(&original).expect("to_vec");
            let mut reloaded: GameState = serde_json::from_str(&json_str)
                .unwrap_or_else(|e| panic!("{label} cp={checkpoint}: deserialize failed: {e}"));

            validation::check_state(&reloaded).unwrap_or_else(|e| {
                panic!("{label} cp={checkpoint}: check_state failed on reloaded: {e}")
            });
            assert_eq!(
                original, reloaded,
                "{label} cp={checkpoint}: GameState mismatch immediately after round-trip"
            );
            assert_eq!(
                original.hash(),
                reloaded.hash(),
                "{label} cp={checkpoint}: hash mismatch immediately after round-trip"
            );
            assert_eq!(
                json_bytes,
                serde_json::to_vec(&reloaded).expect("reloaded to_vec"),
                "{label} cp={checkpoint}: canonical JSON bytes changed after round-trip"
            );

            // Continue resolving 5 turns with identical fuzzed orders on both branches.
            for offset in 0..5 {
                let step = 10 + checkpoint * 10 + offset;
                let orders =
                    generate_exhaustive_fuzz_orders(&original, seed, step, &mut dummy_tags);
                let (orig_next, orig_events) = resolve_turn(&original, &orders);
                let (reload_next, reload_events) = resolve_turn(&reloaded, &orders);

                assert_eq!(
                    orig_next.hash(),
                    reload_next.hash(),
                    "{label} cp={checkpoint} offset={offset}: post-reload state hash diverged"
                );
                assert_eq!(
                    orig_next, reload_next,
                    "{label} cp={checkpoint} offset={offset}: post-reload GameState diverged"
                );
                assert_eq!(
                    orig_events, reload_events,
                    "{label} cp={checkpoint} offset={offset}: post-reload events diverged"
                );
                let orig_pub = public_view(&orig_next);
                let reload_pub = public_view(&reload_next);
                for p in &orig_next.players {
                    assert_eq!(
                        player_view_with(&orig_next, p.id, &orig_pub),
                        player_view_with(&reload_next, p.id, &reload_pub),
                        "{label} cp={checkpoint} offset={offset} player={:?}: post-reload player_view diverged",
                        p.id
                    );
                }

                original = orig_next;
                reloaded = reload_next;
            }
            assert_deep_invariants(
                &original,
                &format!("{label} cp={checkpoint} post-continuation"),
            );
        }
    }
}

/// Build an independent, non-competing multi-player order set where every order operates on a
/// disjoint entity or independent phase (distinct units, distinct cities, distinct diplomacy
/// target teams, single research order per player) so order submission permutation MUST produce
/// a bit-for-bit identical next `GameState` and hash.
fn build_independent_orders(state: &GameState, seed: u64) -> Orders {
    let mut orders = Orders::new();
    let mut rng = Rng::derive(seed, &[0x0050_4552_4d55_5445]);
    let mut used_ranged_targets = BTreeSet::new();

    for player in state.players.iter().filter(|p| p.alive) {
        let p = player.id;
        let view = player_view(state, p);
        let mut list = Vec::new();

        // 1. Disjoint unit orders (at most one main order + one free action per distinct unit).
        for u in state.units_of(p) {
            if legatum_core::rules::occupation::lock(state, u).is_some() {
                list.push(Order::SkipUnit { unit: u.id });
                continue;
            }
            // Free action: promote if eligible for the next tier.
            if let Some(class) = data::unit_class(u.kind)
                && let Some(choices) = legatum_core::rules::promotion::tier_choices(
                    class,
                    (u.promotions.len() + 1) as u8,
                )
                && legatum_core::rules::promotion::check_promote(state, p, u.id, choices[0]).is_ok()
            {
                list.push(Order::PromoteUnit {
                    unit: u.id,
                    perk: choices[0],
                });
            }
            if u.kind == UnitKind::Settler {
                let can_found = state.map.move_cost(u.pos).is_some()
                    && state
                        .map
                        .get(u.pos)
                        .is_some_and(|t| t.wonder.is_none() && t.owner.is_none_or(|o| o == p))
                    && state
                        .cities
                        .values()
                        .all(|c| c.pos.distance(u.pos) > data::MIN_CITY_GAP);
                if can_found {
                    list.push(Order::FoundCity { unit: u.id });
                    continue;
                }
            }
            // Ranged units fire at distinct visible targets so kill-credit/overkill order never
            // depends on list order.
            let stats = state.unit_stats_of(u);
            if stats.range > 0 {
                let target = view
                    .units
                    .iter()
                    .filter(|eu| {
                        eu.military
                            && state.at_war(p, eu.owner)
                            && (1..=stats.range).contains(&u.pos.distance(eu.pos))
                            && !used_ranged_targets.contains(&eu.pos)
                    })
                    .map(|eu| eu.pos)
                    .find(|&pos| {
                        let o = Order::RangedAttack {
                            unit: u.id,
                            target: pos,
                        };
                        validate_orders(state, p, std::slice::from_ref(&o)).is_empty()
                    });
                if let Some(target) = target {
                    used_ranged_targets.insert(target);
                    list.push(Order::RangedAttack { unit: u.id, target });
                    continue;
                }
            }
            // Otherwise pick a valid local move or sleep/skip.
            let neighbors: Vec<Hex> = u
                .pos
                .neighbors()
                .into_iter()
                .filter(|&h| {
                    let o = Order::MoveUnit { unit: u.id, to: h };
                    validate_orders(state, p, std::slice::from_ref(&o)).is_empty()
                })
                .collect();
            if !neighbors.is_empty() && rng.chance(70) {
                list.push(Order::MoveUnit {
                    unit: u.id,
                    to: pick(&mut rng, &neighbors),
                });
            } else if u.hp < data::UNIT_HP
                && validate_orders(
                    state,
                    p,
                    &[Order::SleepUnit {
                        unit: u.id,
                        until_healed: true,
                    }],
                )
                .is_empty()
            {
                list.push(Order::SleepUnit {
                    unit: u.id,
                    until_healed: true,
                });
            } else {
                list.push(Order::SkipUnit { unit: u.id });
            }
        }

        // 2. Disjoint city production & automation orders (non-gold-spending so order doesn't race
        //    on treasury).
        for city in state.cities_of(p) {
            let item = ProductionItem::Project {
                project: if player.faction == Faction::Egypt {
                    IndustryProject::Grow
                } else {
                    IndustryProject::Science
                },
            };
            if validate_orders(
                state,
                p,
                &[Order::SetProduction {
                    city: city.id,
                    item,
                }],
            )
            .is_empty()
            {
                list.push(Order::SetProduction {
                    city: city.id,
                    item,
                });
            }
            if city.founder != p
                && !city.original_capital
                && city.resistance < data::CAPTURE_RESISTANCE_TURNS
            {
                list.push(Order::Raze {
                    city: city.id,
                    razing: true,
                });
            }
        }

        // 3. Single research order & science conversion.
        if let Some(tech) = TechId::ALL
            .into_iter()
            .find(|&t| economy::tech_available(state, p, t))
        {
            list.push(Order::SetResearch { tech });
        }
        if player.techs.len() == TechId::ALL.len()
            && !data::no_gold_rules(
                state.setup.rule_experiments.faction_rules_off,
                player.faction,
            )
        {
            list.push(Order::SetScienceConversion {
                to: ScienceConversion::Production,
            });
        }

        // 4. Air recon on distinct aircraft (non-competing).
        for a in state
            .aircraft
            .iter()
            .filter(|a| air::owner_of(state, a) == Some(p))
        {
            let city_pos = state.cities[&a.city].pos;
            let o = Order::AirRecon {
                plane: a.id,
                target: city_pos,
            };
            if validate_orders(state, p, std::slice::from_ref(&o)).is_empty() {
                list.push(o);
            }
        }

        // 5. Distinct diplomacy declarations against peaceful rivals (only once per team pair).
        if let Some(target_team) = state.teams().into_iter().find(|&t| {
            t != player.team
                && validate_orders(
                    state,
                    p,
                    &[Order::DeclareWar {
                        against: t,
                        breach: false,
                    }],
                )
                .is_empty()
        }) {
            list.push(Order::DeclareWar {
                against: target_team,
                breach: false,
            });
        }

        orders.insert(p, list);
    }
    orders
}

/// 4. Simultaneous-turn order submission permutation invariance:
///    - Reversing/shuffling player insertion order and shuffling independent orders within every
///      player's `Vec<Order>` yields bit-for-bit identical `GameState` and `state.hash()`.
///    - Cross-player simultaneous contests (meeting movement, contested tile buys, simultaneous
///      founding conflicts, simultaneous mutual war declarations) remain invariant under order
///      submission permutations.
#[test]
fn simultaneous_order_submission_permutation_invariance() {
    let states = [
        ("early_game", make_early_game(6101, 2, true, false)),
        ("rich_midgame", make_rich_midgame(6102, 5)),
    ];

    for (label, state) in states {
        let base_orders = build_independent_orders(&state, 6100);
        // Sanity check: every player has multiple orders and all generated orders validate cleanly.
        let total_orders: usize = base_orders.values().map(Vec::len).sum();
        assert!(
            total_orders >= 16,
            "{label}: expected rich independent order set, got {total_orders}"
        );
        for (&p, list) in &base_orders {
            let errs = validate_orders(&state, p, list);
            assert!(
                errs.is_empty(),
                "{label}: independent order baseline for {p:?} had validation errors: {errs:?}"
            );
        }

        let (base_next, _) = resolve_turn(&state, &base_orders);
        assert_deep_invariants(&base_next, &format!("{label} permutation baseline"));

        // Variant A: reverse player insertion order AND reverse each player's order list.
        let reversed: Orders = base_orders
            .iter()
            .rev()
            .map(|(&p, list)| (p, list.iter().rev().cloned().collect()))
            .collect();
        let (rev_next, _) = resolve_turn(&state, &reversed);
        assert_eq!(
            base_next.hash(),
            rev_next.hash(),
            "{label}: reversed order submission changed state hash"
        );
        assert_eq!(
            base_next, rev_next,
            "{label}: reversed order submission changed GameState"
        );

        // Variant B: 5 deterministic Fisher-Yates shuffles of every player's order list.
        for trial in 0..5u64 {
            let mut rng = Rng::derive(6100 + trial, &[0x0053_4855_4646_4c45]);
            let mut player_ids: Vec<PlayerId> = base_orders.keys().copied().collect();
            shuffle(&mut rng, &mut player_ids);
            let mut permuted = Orders::new();
            for p in player_ids {
                let mut list = base_orders[&p].clone();
                shuffle(&mut rng, &mut list);
                let errs = validate_orders(&state, p, &list);
                assert!(
                    errs.is_empty(),
                    "{label} trial={trial}: shuffled valid orders failed validation for {p:?}: {errs:?}"
                );
                permuted.insert(p, list);
            }
            let (perm_next, _) = resolve_turn(&state, &permuted);
            assert_eq!(
                base_next.hash(),
                perm_next.hash(),
                "{label} trial={trial}: shuffled order submission changed state hash"
            );
            assert_eq!(
                base_next, perm_next,
                "{label} trial={trial}: shuffled order submission changed GameState"
            );
        }
    }

    // Cross-player simultaneous contest arena: two players simultaneously declare war,
    // bid on the exact same neutral tile, march onto the exact same contested tile, and attempt
    // to found cities within MIN_CITY_GAP — all interleaved with independent city/research orders.
    let mut arena_setup = GameSetup {
        seed: 6200,
        width: 16,
        height: 12,
        players: vec![
            PlayerSetup {
                name: "A".into(),
                faction: Faction::Switzerland,
                team: TeamId(0),
                is_human: false,
                difficulty: AiDifficulty::Normal,
                search: false,
                experimental: false,
            },
            PlayerSetup {
                name: "B".into(),
                faction: Faction::Germany,
                team: TeamId(1),
                is_human: false,
                difficulty: AiDifficulty::Normal,
                search: false,
                experimental: false,
            },
        ],
        turn_limit: Some(100),
        legacy_all_war: false,
        barbarians: false,
        ai_alliances: false,
        deals: true,
        blitz: false,
        industry: false,
        rule_experiments: Default::default(),
    };
    arena_setup.players[0].is_human = true;
    let mut arena = blank_game(
        &arena_setup,
        Map::new(arena_setup.width, arena_setup.height, Terrain::Grassland),
    );
    arena.players[0].gold = 500;
    arena.players[1].gold = 500;
    let c0 = add_city(&mut arena, PlayerId(0), Hex::from_offset(4, 5));
    let c1 = add_city(&mut arena, PlayerId(1), Hex::from_offset(8, 5));
    let contested_tile = Hex::from_offset(6, 5); // distance 2 from both cities
    let meet_tile = Hex::from_offset(6, 7);
    let u0 = spawn_unit(
        &mut arena,
        PlayerId(0),
        UnitKind::Spearman,
        Hex::from_offset(5, 7),
    );
    let u1 = spawn_unit(
        &mut arena,
        PlayerId(1),
        UnitKind::Spearman,
        Hex::from_offset(7, 7),
    );
    let s0 = spawn_unit(
        &mut arena,
        PlayerId(0),
        UnitKind::Settler,
        Hex::from_offset(5, 9),
    );
    let s1 = spawn_unit(
        &mut arena,
        PlayerId(1),
        UnitKind::Settler,
        Hex::from_offset(7, 9),
    );
    legatum_core::visibility::update_explored(&mut arena);

    let contest_base = Orders::from([
        (
            PlayerId(0),
            vec![
                Order::DeclareWar {
                    against: TeamId(1),
                    breach: false,
                },
                Order::BuyTile {
                    city: c0,
                    tile: contested_tile,
                },
                Order::MoveUnit {
                    unit: u0,
                    to: meet_tile,
                },
                Order::FoundCity { unit: s0 },
                Order::SetResearch {
                    tech: TechId::Irrigation,
                },
            ],
        ),
        (
            PlayerId(1),
            vec![
                Order::DeclareWar {
                    against: TeamId(0),
                    breach: false,
                },
                Order::BuyTile {
                    city: c1,
                    tile: contested_tile,
                },
                Order::MoveUnit {
                    unit: u1,
                    to: meet_tile,
                },
                Order::FoundCity { unit: s1 },
                Order::SetResearch {
                    tech: TechId::BronzeWorking,
                },
            ],
        ),
    ]);
    let (contest_expected, _) = resolve_turn(&arena, &contest_base);
    assert_deep_invariants(&contest_expected, "simultaneous contest baseline");

    let mut rng = Rng::derive(6200, &[0x0043_4f4e_5445_5354]);
    for trial in 0..8 {
        let mut perm = Orders::new();
        for (&p, list) in &contest_base {
            let mut copy = list.clone();
            shuffle(&mut rng, &mut copy);
            perm.insert(p, copy);
        }
        let (got, _) = resolve_turn(&arena, &perm);
        assert_eq!(
            contest_expected.hash(),
            got.hash(),
            "simultaneous contest trial={trial}: order permutation altered outcome"
        );
        assert_eq!(
            contest_expected, got,
            "simultaneous contest trial={trial}: order permutation altered GameState"
        );
    }
}

/// Verify strict fog-of-war, unmet-team, and private-info invariants on `PlayerView`.
fn assert_player_view_privacy_and_consistency(
    state: &GameState,
    p: PlayerId,
    view: &PlayerView,
    context: &str,
) {
    assert_eq!(view.me, p, "{context}: view.me mismatch");
    assert_eq!(view.team, state.team_of(p), "{context}: view.team mismatch");
    assert_eq!(view.turn, state.turn, "{context}: view.turn mismatch");
    assert_eq!(
        view.tiles.len(),
        state.map.len(),
        "{context}: view.tiles len mismatch"
    );
    assert_eq!(view.width, state.map.width);
    assert_eq!(view.height, state.map.height);

    // 1. Unexplored tiles must NEVER leak terrain, ruins, wonders, landmarks, owners, resources,
    //    improvements, roads, rivers, or blocked status.
    for (idx, tv) in view.tiles.iter().enumerate() {
        if !tv.explored {
            assert!(
                !tv.visible,
                "{context}: unexplored tile {idx} marked visible"
            );
            assert!(
                tv.terrain.is_none(),
                "{context}: unexplored tile {idx} leaked terrain {:?}",
                tv.terrain
            );
            assert!(!tv.ruin, "{context}: unexplored tile {idx} leaked ruin");
            assert!(
                tv.wonder.is_none(),
                "{context}: unexplored tile {idx} leaked wonder {:?}",
                tv.wonder
            );
            assert!(
                tv.landmark.is_none(),
                "{context}: unexplored tile {idx} leaked landmark {:?}",
                tv.landmark
            );
            assert!(
                tv.owner.is_none(),
                "{context}: unexplored tile {idx} leaked owner {:?}",
                tv.owner
            );
            assert!(
                tv.resource.is_none(),
                "{context}: unexplored tile {idx} leaked resource {:?}",
                tv.resource
            );
            assert!(
                tv.improvement.is_none(),
                "{context}: unexplored tile {idx} leaked improvement {:?}",
                tv.improvement
            );
            assert_eq!(tv.road, 0, "{context}: unexplored tile {idx} leaked road");
            assert_eq!(tv.river, 0, "{context}: unexplored tile {idx} leaked river");
            assert!(
                !tv.blocked,
                "{context}: unexplored tile {idx} leaked blocked"
            );
        }
    }

    // 2. Visible units: never leak fogged enemy units unless attack-revealed to viewer's team.
    let viewer_team = state.team_of(p);
    for uv in view.units.iter() {
        let unit = state
            .units
            .get(&uv.id)
            .unwrap_or_else(|| panic!("{context}: view listed nonexistent unit {:?}", uv.id));
        assert_eq!(uv.owner, unit.owner);
        assert_eq!(uv.pos, unit.pos);
        if !state.same_team(p, uv.owner) {
            let idx = state.map.index(uv.pos).expect("unit pos on map");
            let on_visible = view.tiles[idx].visible;
            let attack_revealed = unit.attack_revealed_to.contains(&viewer_team);
            assert!(
                on_visible || attack_revealed,
                "{context}: view leaked hidden enemy unit {:?} (owner {:?}) at {:?} (visible={on_visible}, attack_revealed={attack_revealed})",
                uv.id,
                uv.owner,
                uv.pos
            );
        }
    }

    // 3. Cities: rival cities must only appear on explored tiles (or tiles with tile_memory).
    for cv in view.cities.iter() {
        if !state.same_team(p, cv.owner) {
            let idx = state.map.index(cv.pos).expect("city pos on map");
            assert!(
                view.tiles[idx].explored,
                "{context}: view leaked unexplored rival city {:?} at {:?}",
                cv.id, cv.pos
            );
        }
    }

    // 4. Aircraft privacy: `view.aircraft` holds ONLY viewer's team aircraft; `view.air_sightings`
    //    holds ONLY rival aircraft based in currently visible cities.
    for av in &view.aircraft {
        let plane = state
            .aircraft
            .iter()
            .find(|a| a.id == av.id)
            .unwrap_or_else(|| panic!("{context}: view listed nonexistent aircraft {:?}", av.id));
        let owner = air::owner_of(state, plane).expect("aircraft city exists");
        assert!(
            state.same_team(p, owner),
            "{context}: view.aircraft leaked rival aircraft {:?} (owner {:?})",
            av.id,
            owner
        );
    }
    for sighting in &view.air_sightings {
        assert!(
            !state.same_team(p, sighting.owner),
            "{context}: air_sightings listed own-team aircraft"
        );
        let city = state
            .cities
            .get(&sighting.city)
            .expect("sighted hangar city exists");
        let idx = state.map.index(city.pos).expect("city pos in map");
        assert!(
            view.tiles[idx].visible,
            "{context}: air_sightings leaked fogged hangar {:?} at {:?}",
            sighting.city, city.pos
        );
    }

    // 5. Private per-player fields never leak across players.
    assert_eq!(
        view.failed_city_sites,
        state.player(p).failed_city_sites,
        "{context}: failed_city_sites mismatch"
    );

    // 6. While the game is still active, the history shows an unmet empire's VP and nothing else, no
    // city's name, and no map changes; the full map terrain never leaks.
    if !state.finished {
        if let Some(history) = &view.history {
            let is_known = |team: TeamId| {
                team == viewer_team
                    || state.diplomacy.as_ref().is_none_or(|d| {
                        d.met(viewer_team, team)
                            || d.relation(viewer_team, team).is_some_and(|r| {
                                r.state != legatum_core::diplomacy::RelationState::Peace
                                    || r.guarantee_until > 0
                            })
                    })
            };
            for (i, e) in history.empires.iter().enumerate() {
                if !is_known(state.players[i].team) {
                    let only_vp = legatum_core::history::EmpireHistory {
                        vp: e.vp.clone(),
                        ..Default::default()
                    };
                    assert_eq!(
                        *e, only_vp,
                        "{context}: view leaked unmet empire {i}'s history"
                    );
                }
            }
            assert!(
                history.owner_deltas.is_empty() && history.city_events.is_empty(),
                "{context}: view leaked map history while game unfinished"
            );
            for c in &history.chronicle {
                use legatum_core::history::Chronicle;
                if let Chronicle::Captured { by, from, .. } | Chronicle::Razed { by, from, .. } = c
                {
                    for side in [by, from] {
                        assert!(
                            side.is_barbarian() || is_known(state.player(*side).team),
                            "{context}: history told of unmet empire {side:?}"
                        );
                    }
                }
                match c {
                    Chronicle::Founded { city, .. }
                    | Chronicle::Captured { city, .. }
                    | Chronicle::Razed { city, .. } => {
                        assert!(
                            city.is_empty(),
                            "{context}: history named a city during play"
                        );
                    }
                    Chronicle::War { .. } | Chronicle::Eliminated { .. } => {}
                    other => panic!("{context}: history told {other:?} during play"),
                }
            }
        }
        assert!(
            view.replay_terrain.is_empty(),
            "{context}: view leaked replay_terrain while game unfinished"
        );
    }

    // 7. Unmet teams must match ground-truth diplomacy contacts.
    if let Some(d) = &state.diplomacy
        && let Some(contacts) = &d.contacts
    {
        for other in &state.players {
            let other_team = other.team;
            if other_team == viewer_team {
                continue;
            }
            let actually_met = contacts.contains(&diplomacy::pair(viewer_team, other_team));
            let view_met = view.diplomacy.met.contains(&other_team);
            assert_eq!(
                view_met, actually_met,
                "{context}: met status mismatch for team {:?} (view={view_met}, actual={actually_met})",
                other_team
            );
        }
    }
}

/// 5. Determinism across repeated from-scratch runs + `player_view` / `public_view` / `ViewCache`
///    / `tactical_view` consistency and fog-of-war privacy across living and eliminated players.
#[test]
fn determinism_across_repeated_runs_and_view_consistency_and_privacy() {
    let mut dummy_tags = BTreeSet::new();

    // Part A: Repeated from-scratch runs produce bit-for-bit identical states, hashes, JSON,
    // events, and player views.
    for &seed in &[8001_u64, 8002] {
        let mut a = make_early_game(seed, (seed % 7) as usize, seed % 2 == 0, false);
        let mut b = make_early_game(seed, (seed % 7) as usize, seed % 2 == 0, false);
        assert_eq!(a, b, "seed={seed}: new_game non-deterministic");
        assert_eq!(
            a.hash(),
            b.hash(),
            "seed={seed}: new_game hash non-deterministic"
        );

        let mut cache_a = ViewCache::default();
        for step in 0..6 {
            let orders_a = generate_exhaustive_fuzz_orders(&a, seed, step, &mut dummy_tags);
            let orders_b = generate_exhaustive_fuzz_orders(&b, seed, step, &mut dummy_tags);
            assert_eq!(orders_a, orders_b);

            let (na, ea) = resolve_turn(&a, &orders_a);
            let (nb, eb) = resolve_turn(&b, &orders_b);
            assert_eq!(
                na.hash(),
                nb.hash(),
                "seed={seed} step={step}: hash diverged"
            );
            assert_eq!(na, nb, "seed={seed} step={step}: state diverged");
            assert_eq!(ea, eb, "seed={seed} step={step}: events diverged");
            assert_eq!(
                serde_json::to_vec(&na).unwrap(),
                serde_json::to_vec(&nb).unwrap(),
                "seed={seed} step={step}: canonical JSON diverged"
            );

            // Check view consistency, cache equivalence, and fog privacy on every player.
            let pub_v = public_view(&na);
            let tact_pub = tactical_public_view(&na);
            for p in &na.players {
                let v_direct = attempt(|| player_view(&na, p.id))
                    .unwrap_or_else(|e| panic!("player_view panicked: {e}"));
                let v_with = player_view_with(&na, p.id, &pub_v);
                let v_cached =
                    player_view_cached(&na, p.id, &pub_v, ViewDetail::Full, &mut cache_a);
                let _v_decisions =
                    attempt(|| player_view_detail(&na, p.id, &pub_v, ViewDetail::Decisions))
                        .unwrap_or_else(|e| panic!("Decisions view panicked: {e}"));
                let _v_map = attempt(|| player_view_detail(&na, p.id, &pub_v, ViewDetail::Map))
                    .unwrap_or_else(|e| panic!("Map view panicked: {e}"));
                let _v_tactical = attempt(|| tactical_view(&na, p.id, &tact_pub))
                    .unwrap_or_else(|e| panic!("tactical_view panicked: {e}"));

                assert_eq!(
                    v_direct, v_with,
                    "seed={seed} step={step} p={:?}: player_view != player_view_with",
                    p.id
                );
                assert_eq!(
                    v_direct, v_cached,
                    "seed={seed} step={step} p={:?}: player_view != player_view_cached",
                    p.id
                );
                assert_player_view_privacy_and_consistency(
                    &na,
                    p.id,
                    &v_direct,
                    &format!("seed={seed} step={step} p={:?}", p.id),
                );
            }
            a = na;
            b = nb;
        }
    }

    // Part B: Privacy & view safety on a fogged mid-game state with rival aircraft,
    // failed city sites, unmet teams, AND an eliminated player!
    let mut mid = make_rich_midgame(8003, 1);
    // Keep seat 7 unmet from seat 0 and give seat 7 an aircraft in a fogged city so we actively
    // prove rival aircraft & fogged cities don't leak.
    let p7_team = mid.player(PlayerId(7)).team;
    if let Some(d) = &mut mid.diplomacy
        && let Some(contacts) = &mut d.contacts
    {
        contacts.remove(&diplomacy::pair(TeamId(0), p7_team));
    }
    mid.player_mut(PlayerId(0))
        .failed_city_sites
        .insert(Hex::from_offset(5, 5));
    mid.player_mut(PlayerId(2))
        .failed_city_sites
        .insert(Hex::from_offset(19, 5));
    // Eliminate seat 6 cleanly through resolution by removing its city and units.
    let p6 = PlayerId(6);
    let p6_cities: Vec<CityId> = mid.cities_of(p6).map(|c| c.id).collect();
    for cid in p6_cities {
        mid.cities.remove(&cid);
        mid.aircraft.retain(|a| a.city != cid);
        for t in &mut mid.map.tiles {
            if t.city == Some(cid) {
                t.city = None;
                t.owner = None;
            }
        }
    }
    mid.units.retain(|_, u| u.owner != p6);
    let (mid_after, _) = resolve_turn(&mid, &Orders::new());
    assert!(!mid_after.player(p6).alive, "seat 6 must be eliminated");
    assert_deep_invariants(&mid_after, "privacy midgame with eliminated player");

    let pub_v = public_view(&mid_after);
    let tact_pub = tactical_public_view(&mid_after);
    let mut cache = ViewCache::default();
    for p in &mid_after.players {
        let v = attempt(|| player_view(&mid_after, p.id)).unwrap_or_else(|e| {
            panic!(
                "player_view panicked for {:?} (alive={}): {e}",
                p.id, p.alive
            )
        });
        let v_cached = player_view_cached(&mid_after, p.id, &pub_v, ViewDetail::Full, &mut cache);
        assert_eq!(v, v_cached, "midgame cache mismatch for {:?}", p.id);
        let _ = attempt(|| tactical_view(&mid_after, p.id, &tact_pub))
            .unwrap_or_else(|e| panic!("tactical_view panicked for {:?}: {e}", p.id));

        // Verify PlayerView JSON round-trip on rich mid-game state.
        let v_json = serde_json::to_string(&v).expect("PlayerView serialize");
        let v_back: PlayerView = serde_json::from_str(&v_json).expect("PlayerView deserialize");
        assert_eq!(
            v, v_back,
            "PlayerView JSON round-trip mismatch for {:?}",
            p.id
        );

        assert_player_view_privacy_and_consistency(
            &mid_after,
            p.id,
            &v,
            &format!("midgame p={:?} alive={}", p.id, p.alive),
        );
    }
}

/// 6. Active valid execution of advanced mid/late-game mechanics (diplomatic deals with GPT +
///    resource leases, air strikes/recon/rebase/upgrade/promotions/renaming, siege,
///    pillage, gradual razing, gifts, faction rites: Swarm, Tomb, Broadcast + ChooseFreeTechs,
///    RetireVeteran, CallTheWild, ScorchedEarth, Sakoku, ScienceConversion) followed by save/load
///    JSON round-trip and multi-turn continuation equivalence.
#[test]
fn active_execution_of_advanced_mechanics_and_save_load_roundtrip() {
    let width = 26;
    let height = 20;
    let factions = [
        Faction::Aztecs,  // P0 (Team 0): Swarm, Raze, Air, Deals
        Faction::Egypt,   // P1 (Team 0): Tomb, GiveGold teammate
        Faction::Athens,  // P2 (Team 1): Broadcast -> ChooseFreeTechs
        Faction::Sparta,  // P3 (Team 2): RetireVeteran
        Faction::Celts,   // P4 (Team 3): CallTheWild
        Faction::Russia,  // P5 (Team 4): ScorchedEarth
        Faction::India,   // P6 (Team 5): Sakoku (via goal_rule)
        Faction::Germany, // P7 (Team 6): Pillage/Air target
    ];
    let players = factions
        .iter()
        .enumerate()
        .map(|(i, &faction)| PlayerSetup {
            name: format!("Civ{i}"),
            faction,
            team: TeamId(if i < 2 { 0 } else { (i - 1) as u8 }),
            is_human: i < 2,
            difficulty: AiDifficulty::Normal,
            search: false,
            experimental: false,
        })
        .collect();
    let setup = GameSetup {
        seed: 9900,
        width,
        height,
        players,
        turn_limit: Some(300),
        legacy_all_war: false,
        barbarians: true,
        ai_alliances: false,
        deals: true,
        blitz: false,
        industry: false,
        rule_experiments: Default::default(),
    };
    let mut state = blank_game(&setup, Map::new(width, height, Terrain::Grassland));
    state.turn = 60;
    state.history.first_turn = 1;
    state.history.empires = vec![legatum_core::history::EmpireHistory::default(); 8];

    let anchors = [
        (3, 3),
        (10, 3),
        (17, 3),
        (22, 4),
        (3, 15),
        (10, 15),
        (17, 15),
        (22, 14),
    ];
    let mut caps = Vec::new();
    for (i, &(col, row)) in anchors.iter().enumerate() {
        let pid = PlayerId(i as u8);
        let unlock = if i == 0 {
            TechId::ALL.len()
        } else {
            TechId::ALL.len() - 3
        };
        for &t in &TechId::ALL[..unlock] {
            state.player_mut(pid).techs.insert(t);
        }
        state.player_mut(pid).gold = 2000;
        let cap = add_city(&mut state, pid, Hex::from_offset(col, row));
        caps.push(cap);
        let city = state.cities.get_mut(&cap).unwrap();
        city.population = if i == 0 { 35 } else { 6 };
        city.buildings.insert(BuildingKind::Granary);
        city.buildings.insert(BuildingKind::Workshop);
        city.buildings.insert(BuildingKind::Market);
        city.buildings.insert(BuildingKind::Bank);
        if i == 3 {
            city.buildings.insert(BuildingKind::Agoge);
        }
        // Provide abundant strategic resources around capitals for deals/upgrades/siege.
        let res_ring = [
            Resource::Iron,
            Resource::Iron,
            Resource::Niter,
            Resource::Coal,
            Resource::Oil,
            Resource::Silicon,
        ];
        for (k, h) in Hex::from_offset(col, row)
            .neighbors()
            .into_iter()
            .enumerate()
        {
            if let Some(t) = state.map.get_mut(h)
                && t.owner == Some(pid)
            {
                t.resource = Some(res_ring[k % res_ring.len()]);
                t.improved = true;
            }
        }
    }

    // Give India (P6) the Sakoku goal rule so Action::Sakoku executes validly.
    state.player_mut(PlayerId(6)).goal_rule = Some(legatum_core::goals::GoalRule::Sakoku);

    // Give Russia (P5) >= 20 improved tiles across its territory for Action::ScorchedEarth.
    let p5_cap = caps[5];
    let p5_center = state.cities[&p5_cap].pos;
    let mut improved_count = state
        .map
        .tiles
        .iter()
        .filter(|t| t.owner == Some(PlayerId(5)) && t.improved)
        .count();
    for h in p5_center.within(3) {
        if improved_count >= 22 {
            break;
        }
        if h == p5_center {
            continue;
        }
        if let Some(t) = state.map.get_mut(h)
            && t.owner.is_none()
        {
            t.owner = Some(PlayerId(5));
            t.city = Some(p5_cap);
            t.resource = Some(Resource::Wheat);
            t.improved = true;
            improved_count += 1;
        }
    }

    // Give P0 a second captured non-capital city (for Raze + Rebase).
    let p0_captured = add_city(&mut state, PlayerId(0), Hex::from_offset(7, 8));
    {
        let c = state.cities.get_mut(&p0_captured).unwrap();
        c.founder = PlayerId(7);
        c.is_capital = false;
        c.original_capital = false;
        c.population = 3;
        c.resistance = 0;
    }

    // Spawn units for active mechanics:
    // - P0 Spearman in own territory for UpgradeSiege + PromoteUnit (lvl 3) + RenameUnit
    let p0_vet = spawn_unit(
        &mut state,
        PlayerId(0),
        UnitKind::Spearman,
        Hex::from_offset(4, 3),
    );
    state.units.get_mut(&p0_vet).unwrap().xp = 200;
    // - P0 Raider standing on P7's improved resource tile for Pillage
    let p7_pillage_tile = Hex::from_offset(22, 14).neighbor(0);
    let p0_raider = spawn_unit(&mut state, PlayerId(0), UnitKind::Infantry, p7_pillage_tile);
    // - P3 Sparta level-3 veteran standing in its Agoge city for Action::RetireVeteran
    let p3_cap_pos = state.cities[&caps[3]].pos;
    let p3_vet = spawn_unit(&mut state, PlayerId(3), UnitKind::Infantry, p3_cap_pos);
    state.units.get_mut(&p3_vet).unwrap().xp = 200;
    // - P0 Aircraft: Biplane (UpgradeAircraft -> Fighter), Bomber (AirStrike on P7), Fighter (Rebase + AirRecon + lvl-3 air promotions + Rename)
    let p0_biplane = state.alloc_unit_id();
    state.aircraft.push(Aircraft {
        id: p0_biplane,
        kind: UnitKind::Biplane,
        city: caps[0],
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    let p0_bomber = state.alloc_unit_id();
    state.aircraft.push(Aircraft {
        id: p0_bomber,
        kind: UnitKind::StealthBomber,
        city: caps[0],
        hp: 100,
        xp: 200,
        promotions: vec![VeteranPerk::DiveBomber, VeteranPerk::PrecisionBombing],
        name: None,
        record: Default::default(),
    });
    let p0_fighter = state.alloc_unit_id();
    state.aircraft.push(Aircraft {
        id: p0_fighter,
        kind: UnitKind::Fighter,
        city: p0_captured,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });

    // The Trade offer and acceptance need a known route between P0 and P2.
    let trade_route = [state.cities[&caps[0]].pos, state.cities[&caps[2]].pos];
    legatum_core::roads::connect(&mut state.map, trade_route[0], &trade_route[1..]);
    for (i, tile) in state.map.tiles.iter().enumerate() {
        if tile.is_road() {
            state.players[0].explored.set(i);
            state.players[2].explored.set(i);
        }
    }
    // Meet all teams; set Team 0 at War with Team 6 (P7) so Pillage and AirStrike work;
    // keep Team 0 at Peace with Team 1 (P2) for Trade deal (gold + GPT + Iron lease).
    let teams = state.teams();
    if let Some(d) = &mut state.diplomacy {
        d.meet_all(&teams);
        for r in &mut d.relations {
            if r.between(TeamId(0), TeamId(6)) {
                r.state = RelationState::War;
                r.war_id = Some(1);
                r.declarers = vec![TeamId(0)];
            }
        }
        d.next_war_id = 2;
    }
    legatum_core::resources::update_supply(&mut state, &mut Vec::new());
    legatum_core::visibility::update_explored(&mut state);
    assert_deep_invariants(&state, "active_execution init");

    // Turn 1: Execute faction rites, air strike + 3rd air promotion + upgrade + rebase, pillage,
    // siege, raze on, gift, science conversion, and Trade proposal (gold + GPT + Iron).
    let p7_cap = caps[7];
    let p7_pos = state.cities[&p7_cap].pos;
    let turn1_orders = Orders::from([
        (
            PlayerId(0),
            vec![
                Order::Action {
                    action: Action::Swarm,
                },
                Order::PromoteUnit {
                    unit: p0_vet,
                    perk: VeteranPerk::Bulwark,
                },
                Order::RenameUnit {
                    unit: p0_vet,
                    name: "Eagle Guard".into(),
                },
                Order::UpgradeSiege { unit: p0_vet },
                Order::Pillage { unit: p0_raider },
                Order::PromoteUnit {
                    unit: p0_bomber,
                    perk: VeteranPerk::Pathfinder,
                },
                Order::AirStrike {
                    plane: p0_bomber,
                    target: p7_pos,
                },
                Order::UpgradeAircraft {
                    plane: p0_biplane,
                    to: Some(UnitKind::Fighter),
                },
                Order::Rebase {
                    plane: p0_fighter,
                    to: caps[0],
                },
                Order::Raze {
                    city: p0_captured,
                    razing: true,
                },
                Order::SetScienceConversion {
                    to: ScienceConversion::Production,
                },
                Order::GiveGold {
                    to: PlayerId(1),
                    amount: 100,
                },
                Order::ProposeTreaty {
                    to: TeamId(1),
                    kind: TreatyKind::Trade,
                    gold: 50,
                    gold_per_turn: 5,
                    food_per_turn: 0,
                    resources: vec![ResourceTerm {
                        resource: Resource::Iron,
                        amount: 1,
                    }],
                },
            ],
        ),
        (
            PlayerId(1),
            vec![Order::Action {
                action: Action::Tomb { build: true },
            }],
        ),
        (
            PlayerId(2),
            vec![Order::Action {
                action: Action::Broadcast,
            }],
        ),
        (
            PlayerId(3),
            vec![Order::Action {
                action: Action::RetireVeteran { unit: p3_vet },
            }],
        ),
        (
            PlayerId(4),
            vec![Order::Action {
                action: Action::CallTheWild,
            }],
        ),
        (
            PlayerId(5),
            vec![Order::Action {
                action: Action::ScorchedEarth,
            }],
        ),
        (
            PlayerId(6),
            vec![Order::Action {
                action: Action::Sakoku { close: true },
            }],
        ),
    ]);

    for (&p, list) in &turn1_orders {
        let errs = validate_orders(&state, p, list);
        assert!(
            errs.is_empty(),
            "active_execution turn1 expected valid orders for {p:?}, got errors: {errs:?}"
        );
    }
    let (state1, events1) = resolve_turn(&state, &turn1_orders);
    assert_deep_invariants(&state1, "active_execution turn1");

    // Verify all major mechanics actually executed (not silently no-op'd)!
    assert!(
        state1.player(PlayerId(0)).faction_goal_done,
        "Aztec Swarm did not complete"
    );
    assert!(
        state1.player(PlayerId(1)).tomb_work,
        "Egypt Tomb did not start"
    );
    assert!(
        state1.player(PlayerId(2)).faction_goal_done,
        "Athens Broadcast did not complete"
    );
    assert!(
        state1.player(PlayerId(3)).veterans_retired == 1,
        "Sparta RetireVeteran failed"
    );
    assert!(
        state1.player(PlayerId(4)).wild_called_turn.is_some(),
        "Celts CallTheWild failed"
    );
    assert!(
        state1.player(PlayerId(5)).scorched_earth_used,
        "Russia ScorchedEarth failed"
    );
    assert!(
        state1.player(PlayerId(6)).sakoku_turns.is_some(),
        "Sakoku did not close"
    );
    assert!(state1.units[&p0_vet].siege, "UpgradeSiege did not apply");
    assert_eq!(state1.units[&p0_vet].name.as_deref(), Some("Eagle Guard"));
    assert!(
        state1.map.get(p7_pillage_tile).unwrap().pillaged,
        "Pillage did not apply"
    );
    assert!(
        state1
            .aircraft
            .iter()
            .find(|a| a.id == p0_bomber)
            .unwrap()
            .name
            .is_some(),
        "3rd air promotion did not earn nose-art name"
    );
    assert_eq!(
        state1
            .aircraft
            .iter()
            .find(|a| a.id == p0_fighter)
            .unwrap()
            .city,
        caps[0],
        "Rebase did not move fighter"
    );
    assert!(
        events1
            .iter()
            .any(|e| matches!(e, Event::CityRazeTick { .. })),
        "Raze tick did not fire"
    );

    // Turn 2: P2 accepts P0's Trade proposal (activating GPT + resource lease), P1 spends free
    // tech from Athens Broadcast, P0 toggles Raze off and removes the Siege, P1 pauses Tomb, P6 reopens Sakoku.
    let prop_id = state1
        .diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .first()
        .expect("Trade proposal pending")
        .id;
    let p1_missing_tech = TechId::ALL
        .into_iter()
        .find(|&t| economy::tech_available(&state1, PlayerId(1), t))
        .expect("P1 has unknown tech for ChooseFreeTechs");
    let turn2_orders = Orders::from([
        (
            PlayerId(0),
            vec![
                Order::Raze {
                    city: p0_captured,
                    razing: false,
                },
                Order::RemoveSiege { unit: p0_vet },
                Order::AirRecon {
                    plane: p0_fighter,
                    target: Hex::from_offset(6, 5),
                },
            ],
        ),
        (
            PlayerId(1),
            vec![
                Order::Action {
                    action: Action::ChooseFreeTechs {
                        techs: vec![p1_missing_tech],
                    },
                },
                Order::Action {
                    action: Action::Tomb { build: false },
                },
            ],
        ),
        (
            PlayerId(2),
            vec![Order::RespondToProposal {
                proposal: prop_id,
                accept: true,
                explanation: None,
            }],
        ),
        (
            PlayerId(6),
            vec![Order::Action {
                action: Action::Sakoku { close: false },
            }],
        ),
    ]);
    for (&p, list) in &turn2_orders {
        let errs = validate_orders(&state1, p, list);
        assert!(
            errs.is_empty(),
            "active_execution turn2 expected valid orders for {p:?}, got errors: {errs:?}"
        );
    }
    let (mut original, _) = resolve_turn(&state1, &turn2_orders);
    assert_deep_invariants(&original, "active_execution turn2");
    assert!(!original.units[&p0_vet].siege, "RemoveSiege did not apply");
    assert!(
        !original.diplomacy.as_ref().unwrap().gpt_deals.is_empty(),
        "accepted Trade did not activate GPT deal"
    );
    assert!(
        !original
            .diplomacy
            .as_ref()
            .unwrap()
            .resource_deals
            .is_empty(),
        "accepted Trade did not activate resource lease"
    );
    assert!(
        original
            .player(PlayerId(1))
            .techs
            .contains(&p1_missing_tech),
        "ChooseFreeTechs did not grant tech"
    );

    // Save/Load JSON round-trip of this maximally-populated state + 3-turn continuation check!
    let json = serde_json::to_string(&original).expect("serialize active state");
    let mut reloaded: GameState = serde_json::from_str(&json).expect("deserialize active state");
    validation::check_state(&reloaded).expect("reloaded active state passes check_state");
    assert_eq!(original, reloaded);
    assert_eq!(original.hash(), reloaded.hash());

    let mut tags = BTreeSet::new();
    for step in 0..3 {
        let orders = generate_exhaustive_fuzz_orders(&original, 9900, step, &mut tags);
        let (no, eo) = resolve_turn(&original, &orders);
        let (nr, er) = resolve_turn(&reloaded, &orders);
        assert_eq!(
            no.hash(),
            nr.hash(),
            "active round-trip step={step} hash diverged"
        );
        assert_eq!(no, nr, "active round-trip step={step} state diverged");
        assert_eq!(eo, er, "active round-trip step={step} events diverged");
        assert_deep_invariants(&no, &format!("active round-trip step={step}"));
        original = no;
        reloaded = nr;
    }
}
