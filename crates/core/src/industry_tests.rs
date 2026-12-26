use crate::data;
use crate::economy;
use crate::experiments::RuleExperiments;
use crate::game::{blank_game, new_game, spawn_unit};
use crate::hex::Hex;
use crate::industry;
use crate::mapgen;
use crate::objectives::{self, Levy};
use crate::resources::{self, Resource};
use crate::roads::{self, RoadLinkStatus};
use crate::rules::{cities, resolve_turn, units};
use crate::state::{City, GameSetup, GameState, Map};
use crate::types::*;
use crate::view::player_view;
use std::collections::{BTreeMap, BTreeSet};

fn make_industry_setup(seed: u64, width: i32, height: i32, players: usize) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.width = width;
    setup.height = height;
    setup.players.truncate(players);
    setup.industry = true;
    industry::apply(&setup)
}

fn bare_city(id: u32, owner: PlayerId, pos: Hex, capital: bool, pop: i32) -> City {
    let mut c = crate::rules::test_support::bare_city(CityId(id), owner, pos, capital);
    c.population = pop;
    c
}

fn claim_ring(state: &mut GameState, city_id: CityId) {
    let (owner, pos) = (state.cities[&city_id].owner, state.cities[&city_id].pos);
    for h in pos.within(1) {
        if let Some(t) = state.map.get_mut(h) {
            t.owner = Some(owner);
            t.city = Some(city_id);
        }
    }
}

fn put_deposit(state: &mut GameState, owner: PlayerId, city_id: CityId, at: Hex, r: Resource) {
    let t = state.map.get_mut(at).expect("on map");
    t.owner = Some(owner);
    t.city = Some(city_id);
    t.resource = Some(r);
    t.improved = true;
}

fn industry_sandbox(factions: [Faction; 2]) -> GameState {
    let mut setup = GameSetup::all_ai(7);
    setup.players.truncate(2);
    for (i, f) in factions.into_iter().enumerate() {
        setup.players[i].faction = f;
        setup.players[i].team = TeamId(i as u8);
    }
    setup.industry = true;
    setup.barbarians = false;
    let setup = industry::apply(&setup);
    let mut state = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
    for p in &mut state.players {
        p.gold = 5000;
    }
    state
}

#[test]
fn industry_mode_apply_and_standard_serialization_unchanged() {
    let standard = GameSetup::all_ai(11);
    assert_eq!(industry::apply(&standard), standard);
    let json = serde_json::to_string(&standard).unwrap();
    assert!(!json.contains("industry"));

    let mut ind = standard.clone();
    ind.industry = true;
    let applied = industry::apply(&ind);
    assert!(applied.industry);
    assert!(applied.rule_experiments.industry);

    let mut exp = RuleExperiments::default();
    exp.apply("industry").unwrap();
    assert!(exp.industry);
    let roundtrip: RuleExperiments =
        serde_json::from_str(&serde_json::to_string(&exp).unwrap()).unwrap();
    assert_eq!(roundtrip, exp);

    // Standard games omit `PlayerView::industry` and keep Egypt's standard skipped techs.
    let s_std = new_game(&standard);
    let v_std = player_view(&s_std, PlayerId(0));
    assert!(v_std.industry.is_none());
    assert!(
        !serde_json::to_string(&v_std)
            .unwrap()
            .contains("\"industry\"")
    );
    let egypt_std_skips: BTreeSet<TechId> =
        data::skipped_techs(RuleExperiments::default(), Faction::Egypt).collect();
    assert!(egypt_std_skips.contains(&TechId::BronzeWorking));
    assert!(egypt_std_skips.contains(&TechId::AssemblyLine));
}

#[test]
fn uneven_coal_and_oil_fields_validate_and_cluster_across_map_sizes() {
    let presets = [
        ("small-2p", 40, 26, 2),
        ("small-4p", 40, 26, 4),
        ("standard-6p", 48, 32, 6),
        ("standard-8p", 48, 32, 8),
        ("large-8p", 60, 40, 8),
    ];
    for (name, w, h, players) in presets {
        for seed in [1u64, 7, 42] {
            let setup = make_industry_setup(seed, w, h, players);
            let (map, starts) = mapgen::generate(&setup);
            mapgen::validate(&map, &starts)
                .unwrap_or_else(|e| panic!("{name} seed {seed}: validate failed: {e}"));
            resources::placement::validate_rivals(&map, &starts, &setup)
                .unwrap_or_else(|e| panic!("{name} seed {seed}: validate_rivals failed: {e}"));

            // Standard vs Industry determinism check on the same seed.
            let (map2, starts2) = mapgen::generate(&setup);
            assert_eq!(map, map2, "{name} seed {seed} must be deterministic");
            assert_eq!(starts, starts2);

            for resource in [Resource::Coal, Resource::Oil] {
                let positions: Vec<Hex> = map
                    .hexes()
                    .filter(|&pos| map.get(pos).unwrap().resource == Some(resource))
                    .collect();
                assert!(
                    positions.len() >= resources::placement::border_minimum(starts.len()),
                    "{name} seed {seed}: too few {resource:?} deposits"
                );
                // At least one tight field cluster exists (deposits within 3 hexes of another,
                // closer than standard uniform SPACING or forming a multi-deposit cluster).
                let clustered = positions
                    .iter()
                    .filter(|&&a| positions.iter().any(|&b| a != b && a.distance(b) <= 3))
                    .count();
                assert!(
                    clustered >= 2,
                    "{name} seed {seed}: expected {resource:?} field clusters, found {clustered} of {}",
                    positions.len()
                );
            }
        }
    }

    // Verify Coal vs Oil fields separate nearest starting teams across standard 8p seeds.
    let mut distinct_team_cases = 0usize;
    for seed in 1u64..=10 {
        let setup = make_industry_setup(seed, 48, 32, 8);
        let (map, starts) = mapgen::generate(&setup);
        let coal_teams: BTreeSet<usize> = map
            .hexes()
            .filter(|&h| map.get(h).unwrap().resource == Some(Resource::Coal))
            .filter_map(|h| resources::placement::nearest_start(&starts, h).map(|(s, _)| s))
            .collect();
        let oil_teams: BTreeSet<usize> = map
            .hexes()
            .filter(|&h| map.get(h).unwrap().resource == Some(Resource::Oil))
            .filter_map(|h| resources::placement::nearest_start(&starts, h).map(|(s, _)| s))
            .collect();
        if oil_teams.difference(&coal_teams).next().is_some() {
            distinct_team_cases += 1;
        }
    }
    assert!(
        distinct_team_cases >= 7,
        "expected Oil fields to prefer starts without Coal fields, got {distinct_team_cases}/10"
    );
}

#[test]
fn building_supply_simplification_and_steel_machines_factory_gate() {
    let mut s = industry_sandbox([Faction::Germany, Faction::Rome]);
    let p0 = PlayerId(0);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);

    let c1 = CityId(1);
    let c2 = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 8));
    s.cities
        .insert(c2, bare_city(2, p0, Hex::from_offset(10, 4), false, 8));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);

    // University, Bank, StockExchange, ResearchLab consume zero strategic supply in industry mode.
    for b in [
        BuildingKind::University,
        BuildingKind::Bank,
        BuildingKind::StockExchange,
        BuildingKind::ResearchLab,
    ] {
        assert_eq!(
            resources::building_need_in(s.setup.rule_experiments, s.player(p0), b),
            None,
            "{b:?} must consume no strategic supply in industry mode"
        );
    }
    assert_eq!(
        resources::building_need_in(s.setup.rule_experiments, s.player(p0), BuildingKind::Forge),
        Some(Resource::Iron)
    );
    assert_eq!(
        resources::building_need_in(
            s.setup.rule_experiments,
            s.player(p0),
            BuildingKind::Factory
        ),
        Some(Resource::Coal)
    );

    // Give 1 Iron deposit and 1 Coal deposit + 1 Oil deposit (Germany doubles deposit supply).
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 4), Resource::Coal);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 3), Resource::Oil);

    // Foot infantry & artillery use Iron, NOT Oil/Machines, and need no Factory!
    for foot in [
        UnitKind::TrenchInfantry,
        UnitKind::Infantry,
        UnitKind::MechanisedInfantry,
        UnitKind::Howitzer,
        UnitKind::Artillery,
        UnitKind::RocketArtillery,
    ] {
        assert_eq!(
            resources::unit_need_in(s.setup.rule_experiments, foot),
            Some(Resource::Iron)
        );
        assert!(!industry::unit_machines_need(foot));
        let item = ProductionItem::Unit { unit: foot };
        assert_eq!(
            economy::production_blocker(&s, &s.cities[&c2], item, true),
            None,
            "{foot:?} should not require a Factory"
        );
        assert_eq!(resources::start_blocker(&s, &s.cities[&c2], item), None);
    }

    // Without a Factory, Armour and Aircraft are refused with "Needs a working Factory".
    for heavy in [
        UnitKind::EarlyTank,
        UnitKind::Tank,
        UnitKind::MainBattleTank,
        UnitKind::Biplane,
        UnitKind::Fighter,
        UnitKind::Bomber,
    ] {
        assert!(industry::unit_machines_need(heavy));
        let item = ProductionItem::Unit { unit: heavy };
        assert_eq!(
            economy::production_blocker(&s, &s.cities[&c1], item, true).as_deref(),
            Some(industry::NEEDS_WORKING_FACTORY)
        );
        assert_eq!(
            economy::buy_blocker(&s, &s.cities[&c1], item).as_deref(),
            Some(industry::NEEDS_WORKING_FACTORY)
        );
    }

    // Install a working Factory in c1 -> 1 Steel, 1 Machines (Oil >= 1).
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    resources::update_supply(&mut s, &mut Vec::new());

    let sum = industry::supply_summary(&s, p0);
    assert_eq!(sum.steel_supply, 1);
    assert_eq!(sum.machines_supply, 1);
    assert_eq!(sum.machines_used, 0);
    assert_eq!(sum.factory_cities, vec![c1]);

    // c1 (with Factory) can build/buy Tank & Fighter; c2 (without Factory) still cannot.
    let tank = ProductionItem::Unit {
        unit: UnitKind::Tank,
    };
    let fighter = ProductionItem::Unit {
        unit: UnitKind::Fighter,
    };
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], tank, true),
        None
    );
    assert_eq!(resources::start_blocker(&s, &s.cities[&c1], tank), None);
    assert_eq!(economy::buy_blocker(&s, &s.cities[&c1], tank), None);
    assert_eq!(economy::buy_blocker(&s, &s.cities[&c1], fighter), None);
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c2], tank, true).as_deref(),
        Some(industry::NEEDS_WORKING_FACTORY)
    );

    // Future AutonomousArmour needs BOTH Machines and Silicon.
    let auto_armour = ProductionItem::Unit {
        unit: UnitKind::AutonomousArmour,
    };
    assert!(resources::start_blocker(&s, &s.cities[&c1], auto_armour).is_some());
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 5), Resource::Silicon);
    assert_eq!(
        resources::start_blocker(&s, &s.cities[&c1], auto_armour),
        None
    );

    // Spawn 2 Tanks on 1 Machines supply: oldest stays supplied, newest goes unsupplied!
    let t1 = spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(6, 4));
    s.turn = 10;
    resources::update_supply(&mut s, &mut Vec::new());
    let t2 = spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(7, 4));
    s.turn = 11;
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(resources::unit_unsupplied(&s, &s.units[&t1]), None);
    assert!(resources::unit_unsupplied(&s, &s.units[&t2]).is_some());

    // Starting a 3rd Tank is blocked for lack of Machines.
    assert!(
        resources::start_blocker(&s, &s.cities[&c1], tank)
            .unwrap()
            .contains("Machines")
    );

    // Cavalry upgrade to EarlyTank respects Machines shortage and holds back cleanly.
    let cav = spawn_unit(&mut s, p0, UnitKind::Cavalry, Hex::from_offset(8, 4));
    assert!(resources::upgrade_blocker(&s, p0, &s.units[&cav], UnitKind::EarlyTank, 0).is_some());
    assert!(units::supplied_upgrade_plan(&s, p0, &s.units[&cav], |_| 0).is_some());

    // Lose the Coal deposit -> Factory goes idle -> Steel=0 -> Machines=0 -> BOTH Tanks unsupplied
    // AND c1 can no longer train Tanks ("Needs a working Factory").
    s.map.get_mut(Hex::from_offset(5, 4)).unwrap().resource = None;
    resources::update_supply(&mut s, &mut Vec::new());
    assert!(resources::unit_unsupplied(&s, &s.units[&t1]).is_some());
    assert!(resources::unit_unsupplied(&s, &s.units[&t2]).is_some());
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], tank, true).as_deref(),
        Some(industry::NEEDS_WORKING_FACTORY)
    );
}

#[test]
fn levy_counts_working_factories_and_shuts_down_industry() {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p0 = PlayerId(0);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);

    let c1 = CityId(1);
    let c2 = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 8));
    s.cities
        .insert(c2, bare_city(2, p0, Hex::from_offset(10, 4), false, 8));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 4), Resource::Coal);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 3), Resource::Oil);

    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c2).unwrap(), BuildingKind::Factory);
    let tank1 = spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(6, 4));
    let tank2 = spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(7, 4));
    resources::update_supply(&mut s, &mut Vec::new());

    // 0 Coal units exist, yet 2 working Factories count toward a Coal Levy!
    assert_eq!(objectives::levy_users(&s, p0, &[Resource::Coal]), 2);
    // 2 Tanks count toward an Oil Levy!
    assert_eq!(objectives::levy_users(&s, p0, &[Resource::Oil]), 2);

    // Paying a Coal Levy zeroes Coal supply -> both Factories go idle -> Steel=0 -> Machines=0 ->
    // both Tanks go unsupplied!
    s.player_mut(p0).levy = Some(Levy {
        until: s.turn + 30,
        resources: vec![Resource::Coal],
    });
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(industry::supply_summary(&s, p0).steel_supply, 0);
    assert_eq!(industry::supply_summary(&s, p0).machines_supply, 0);
    assert!(resources::unit_unsupplied(&s, &s.units[&tank1]).is_some());
    assert!(resources::unit_unsupplied(&s, &s.units[&tank2]).is_some());
}

#[test]
fn egypt_stripped_yield_workshop_line_unlocks_steel_machines_and_tanks() {
    let mut s = industry_sandbox([Faction::Egypt, Faction::Rome]);
    let p0 = PlayerId(0);

    // Egypt does NOT skip BronzeWorking or AssemblyLine in industry mode.
    let skips: BTreeSet<TechId> =
        data::skipped_techs(s.setup.rule_experiments, Faction::Egypt).collect();
    assert!(!skips.contains(&TechId::BronzeWorking));
    assert!(!skips.contains(&TechId::AssemblyLine));

    // Workshop, Forge, Factory grant 0 Production for Egypt in industry mode.
    for b in [
        BuildingKind::Workshop,
        BuildingKind::Forge,
        BuildingKind::Factory,
    ] {
        assert_eq!(
            s.setup
                .rule_experiments
                .building_stats_for(Faction::Egypt, b)
                .yields
                .production,
            0
        );
        assert!(s.setup.rule_experiments.available_to_player(
            Faction::Egypt,
            5,
            ProductionItem::Building { building: b }
        ));
    }

    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);
    let c1 = CityId(1);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 8));
    claim_ring(&mut s, c1);
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 4), Resource::Coal);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 3), Resource::Oil);

    // Egypt can legally build Workshop -> Forge -> Factory (and Highland Park Ford Plant).
    assert_eq!(
        economy::production_blocker(
            &s,
            &s.cities[&c1],
            ProductionItem::Building {
                building: BuildingKind::Workshop
            },
            true
        ),
        None
    );
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    resources::update_supply(&mut s, &mut Vec::new());

    // Even with Guilds & AssemblyLine researched, Egypt's city yields show zero Production from
    // Workshop/Forge/Factory (no "Guilds: Workshop" or "Assembly Line: Factory" fake lines).
    let y = economy::city_yields(&s, &s.cities[&c1]);
    assert!(
        !y.sources
            .iter()
            .any(|src| src.label.contains("Workshop") || src.label.contains("Factory"))
    );

    // Egypt's working Factory provides 1 Steel & 1 Machines, unlocking Tanks & Aircraft!
    let summary = industry::supply_summary(&s, p0);
    assert_eq!(summary.steel_supply, 1);
    assert_eq!(summary.machines_supply, 1);
    let tank = ProductionItem::Unit {
        unit: UnitKind::Tank,
    };
    let biplane = ProductionItem::Unit {
        unit: UnitKind::Biplane,
    };
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], tank, true),
        None
    );
    assert_eq!(resources::start_blocker(&s, &s.cities[&c1], tank), None);
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], biplane, true),
        None
    );
    assert_eq!(resources::start_blocker(&s, &s.cities[&c1], biplane), None);
}

#[test]
fn contestable_road_corridor_accelerates_factory_blocks_at_pass_and_reroutes() {
    let mut s = industry_sandbox([Faction::Germany, Faction::Sparta]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);
    if let Some(d) = s.diplomacy.as_mut() {
        for r in &mut d.relations {
            r.state = crate::diplomacy::RelationState::War;
        }
    }

    // Build a mountain ridge at col 8 with one pass at (8, 6).
    for r in 0..16 {
        if r != 6 {
            s.map.get_mut(Hex::from_offset(8, r)).unwrap().terrain = Terrain::Mountains;
        }
    }
    let pass = Hex::from_offset(8, 6);
    let hub = Hex::from_offset(4, 6);
    let frontier = Hex::from_offset(12, 6);

    let c1 = CityId(1);
    let c2 = CityId(2);
    s.cities.insert(c1, bare_city(1, p0, hub, true, 8));
    s.cities.insert(c2, bare_city(2, p0, frontier, false, 6));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);
    // Give P1 a city so P1 isn't eliminated during turn resolution.
    let enemy_city = CityId(3);
    s.cities.insert(
        enemy_city,
        bare_city(3, p1, Hex::from_offset(20, 6), true, 4),
    );
    claim_ring(&mut s, enemy_city);

    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 6), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 6), Resource::Coal);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c2).unwrap(), BuildingKind::Forge);
    resources::update_supply(&mut s, &mut Vec::new());

    // Lay a road through the mountain pass from hub -> frontier.
    assert_eq!(roads::connect(&mut s.map, hub, &[frontier]), 1);
    assert!(s.map.is_road(pass));
    assert!(matches!(
        roads::connected_unblocked(&s, p0, hub, frontier),
        RoadLinkStatus::Connected { ref path } if path.contains(&pass)
    ));

    // c1 is idle (working Factory, 1 unused Steel); c2 is building a Factory.
    let factory_item = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    s.cities.get_mut(&c2).unwrap().producing = Some(factory_item);
    let donor_local = economy::city_totals(&s, &s.cities[&c1]).production;
    let recip_local = economy::city_totals(&s, &s.cities[&c2]).production;
    assert!(donor_local > 0);

    // PlayerView::industry reports the active corridor.
    let view = player_view(&s, p0);
    let ind = view.industry.as_ref().expect("industry view present");
    assert_eq!(ind.steel_supply, 1);
    assert_eq!(ind.steel_used, 0);
    assert_eq!(ind.active_corridors.len(), 1);
    assert_eq!(ind.active_corridors[0].from, c1);
    assert_eq!(ind.active_corridors[0].to, c2);
    assert_eq!(ind.active_corridors[0].production, donor_local);
    assert_eq!(ind.active_corridors[0].blocked_at, None);

    // Resolving a turn accelerates c2 by donor_local!
    let (after_unblocked, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(
        after_unblocked.cities[&c2].production_stored,
        recip_local + donor_local
    );
    // Donor exported its full production, so it banked 0 locally.
    assert_eq!(after_unblocked.cities[&c1].production_stored, 0);

    // Walls & Wonders are NEVER accelerated by a corridor.
    let mut s_walls = s.clone();
    s_walls.cities.get_mut(&c2).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::Walls,
    });
    assert!(
        player_view(&s_walls, p0)
            .industry
            .unwrap()
            .active_corridors
            .is_empty()
    );

    // Now place an enemy Spartan military unit on the mountain pass -> corridor is BLOCKED!
    spawn_unit(&mut s, p1, UnitKind::Spearman, pass);
    assert_eq!(
        roads::connected_unblocked(&s, p0, hub, frontier),
        RoadLinkStatus::Blocked {
            blockers: vec![pass]
        }
    );
    let view_blocked = player_view(&s, p0);
    let ind_blocked = view_blocked.industry.as_ref().unwrap();
    assert_eq!(ind_blocked.active_corridors.len(), 1);
    assert_eq!(ind_blocked.active_corridors[0].production, 0);
    assert_eq!(ind_blocked.active_corridors[0].blocked_at, Some(pass));

    // Resolving a turn while blocked delays frontier Factory (gets only recip_local) and keeps
    // donor Production local!
    let (after_blocked, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(after_blocked.cities[&c2].production_stored, recip_local);
    assert_eq!(after_blocked.cities[&c1].production_stored, donor_local);

    // Open a second pass at (8, 10) and lay an alternate road through it -> auto-reroutes!
    let alt_pass = Hex::from_offset(8, 10);
    s.map.get_mut(alt_pass).unwrap().terrain = Terrain::Grassland;
    let link_pair = |map: &mut Map, a: Hex, b: Hex| {
        let d = a
            .neighbors()
            .iter()
            .position(|&n| n == b)
            .expect("adjacent hexes");
        map.roaded = true;
        map.get_mut(a).unwrap().road |= roads::NODE | (1 << d);
        map.get_mut(b).unwrap().road |= roads::NODE | (1 << ((d + 3) % 6));
    };
    let link_chain = |map: &mut Map, chain: &[Hex]| {
        for w in chain.windows(2) {
            link_pair(map, w[0], w[1]);
        }
    };
    // Build a southern loop: hub (4,6) -> (4,10) -> (8,10) -> (12,10) -> frontier (12,6).
    let west_leg: Vec<Hex> = (6..=10).map(|r| Hex::from_offset(4, r)).collect();
    let south_leg: Vec<Hex> = (4..=12).map(|c| Hex::from_offset(c, 10)).collect();
    let east_leg: Vec<Hex> = (6..=10).rev().map(|r| Hex::from_offset(12, r)).collect();
    link_chain(&mut s.map, &west_leg);
    link_chain(&mut s.map, &south_leg);
    link_chain(&mut s.map, &east_leg);

    match roads::connected_unblocked(&s, p0, hub, frontier) {
        RoadLinkStatus::Connected { path } => {
            assert!(!path.contains(&pass));
            assert!(path.contains(&alt_pass));
        }
        other => panic!("expected rerouted Connected path, got {other:?}"),
    }
    let view_rerouted = player_view(&s, p0);
    let ind_rerouted = view_rerouted.industry.as_ref().unwrap();
    assert_eq!(ind_rerouted.active_corridors.len(), 1);
    assert_eq!(ind_rerouted.active_corridors[0].blocked_at, None);
    assert_eq!(ind_rerouted.active_corridors[0].production, donor_local);

    // Unused Production stays local when recipient needs less than donor_local.
    s.cities.get_mut(&c2).unwrap().production_stored =
        economy::city_production_cost(&s, &s.cities[&c2], factory_item) - recip_local - 3;
    let mut after_partial = s.clone();
    cities::process_cities(&mut after_partial, &mut Vec::new());
    assert!(
        after_partial.cities[&c2]
            .buildings
            .has_building(BuildingKind::Factory)
    );
    assert_eq!(
        after_partial.cities[&c1].production_stored,
        (donor_local - 3).max(0)
    );
}
