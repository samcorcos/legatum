use crate::data;
use crate::economy;
use crate::experiments::RuleExperiments;
use crate::game::{blank_game, new_game, spawn_unit};
use crate::hex::Hex;
use crate::industry;
use crate::mapgen;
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

/// Takes every deposit of `r` off `owner`'s land.
fn drop_deposits(state: &mut GameState, owner: PlayerId, r: Resource) {
    for t in &mut state.map.tiles {
        if t.owner == Some(owner) && t.resource == Some(r) {
            t.resource = None;
        }
    }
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
    assert!(!egypt_std_skips.contains(&TechId::AssemblyLine));
}

#[test]
fn late_resources_form_reachable_fields_across_map_sizes() {
    let presets = [
        ("small-2p", 40, 26, 2),
        ("small-4p", 40, 26, 4),
        ("standard-2p", 48, 32, 2),
        ("standard-6p", 48, 32, 6),
        ("standard-8p", 48, 32, 8),
        ("teammates", 48, 32, 8),
        ("large-2p", 60, 40, 2),
        ("large-8p", 60, 40, 8),
    ];
    for (name, w, h, players) in presets {
        for seed in [0u64, 1, 7, 9, 42] {
            let mut setup = make_industry_setup(seed, w, h, players);
            if name == "teammates" {
                for player in &mut setup.players[..2] {
                    player.is_human = true;
                    player.team = TeamId(0);
                }
            }
            let (map, starts) = mapgen::generate(&setup);
            mapgen::validate(&map, &starts)
                .unwrap_or_else(|e| panic!("{name} seed {seed}: validate failed: {e}"));
            resources::placement::validate_rivals(&map, &starts, &setup)
                .unwrap_or_else(|e| panic!("{name} seed {seed}: validate_rivals failed: {e}"));

            // Determinism check on the same seed.
            let (map2, starts2) = mapgen::generate(&setup);
            assert_eq!(map, map2, "{name} seed {seed} must be deterministic");
            assert_eq!(starts, starts2);

            let land = map.tiles.iter().filter(|t| t.terrain.is_land()).count();
            let (regions, _) = mapgen::components(&map, |t| t.move_cost().is_some());
            let home = regions[map.index(starts[0]).unwrap()];
            for resource in resources::placement::FIELD_RESOURCES {
                let mut positions: Vec<_> = map
                    .hexes()
                    .filter(|&h| map.get(h).unwrap().resource == Some(resource))
                    .collect();
                let target = resources::placement::field_target(land, starts.len(), resource);
                assert_eq!(positions.len(), target);
                assert!(
                    positions
                        .iter()
                        .all(|&h| regions[map.index(h).unwrap()] == home)
                );
                let mut pockets = 0;
                while let Some(h) = positions.pop() {
                    let mut stack = vec![h];
                    let mut size = 0;
                    while let Some(tile) = stack.pop() {
                        size += 1;
                        positions.retain(|&other| {
                            if tile.distance(other) > 3 {
                                return true;
                            }
                            stack.push(other);
                            false
                        });
                    }
                    assert!(size >= 2, "{name} seed {seed}: isolated {resource:?}");
                    pockets += 1;
                }
                assert_eq!(
                    pockets,
                    if w == 40 { 2 } else { 3 },
                    "{name} seed {seed}: {resource:?}"
                );
            }
        }
    }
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
        None
    );

    // Give 1 Iron deposit, 1 Niter deposit, 1 Coal deposit, and 1 Oil deposit (Germany doubles).
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 5), Resource::Niter);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 4), Resource::Coal);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 3), Resource::Oil);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Forge);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);
    resources::update_supply(&mut s, &mut Vec::new());

    // Infantry and artillery need Munitions but no Factory.
    for non_factory in [
        UnitKind::TrenchInfantry,
        UnitKind::Infantry,
        UnitKind::Howitzer,
        UnitKind::Artillery,
    ] {
        assert!(!industry::unit_machines_need(non_factory));
        let item = ProductionItem::Unit { unit: non_factory };
        assert_eq!(
            economy::production_blocker(&s, &s.cities[&c2], item, true),
            None,
            "{non_factory:?} should not require a Factory"
        );
        assert_eq!(resources::start_blocker(&s, &s.cities[&c2], item), None);
    }
    // MechanisedInfantry and HunterKiller require Machines + a working Factory in Industry mode.
    assert!(industry::unit_machines_need(UnitKind::MechanisedInfantry));
    assert!(industry::unit_machines_need(UnitKind::HunterKiller));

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

    // A Fab turns the empire's Machines and Silicon into Microchips.
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::ChipFab);
    let auto_armour = ProductionItem::Unit {
        unit: UnitKind::AutonomousArmour,
    };
    assert!(resources::start_blocker(&s, &s.cities[&c1], auto_armour).is_some());
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 5), Resource::Silicon);
    assert_eq!(
        resources::start_blocker(&s, &s.cities[&c1], auto_armour),
        None
    );

    // Spawn 2 Tanks on 1 Steel (working Factory) and plentiful Oil: oldest stays supplied, newest
    // goes unsupplied specifically for Steel (NOT Oil)!
    let t1 = spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(6, 4));
    s.turn = 10;
    resources::update_supply(&mut s, &mut Vec::new());
    let t2 = spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(7, 4));
    s.turn = 11;
    resources::update_supply(&mut s, &mut Vec::new());
    assert!(!resources::unit_is_unsupplied(&s, &s.units[&t1]));
    assert!(resources::unit_unsupplied_steel(&s, &s.units[&t2]));
    assert_eq!(resources::unit_unsupplied(&s, &s.units[&t2]), None);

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

    // Lose the Iron deposit -> Forge & Factory go idle -> Steel=0 -> Machines=0 -> BOTH Tanks
    // unsupplied for Machines (not Oil) AND c1 can no longer train Tanks ("Needs a working Factory").
    s.map.get_mut(Hex::from_offset(3, 4)).unwrap().resource = None;
    resources::update_supply(&mut s, &mut Vec::new());
    assert!(resources::unit_unsupplied_steel(&s, &s.units[&t1]));
    assert!(resources::unit_unsupplied_steel(&s, &s.units[&t2]));
    assert_eq!(
        resources::unit_unsupplied_manufactured(&s, &s.units[&t1]).map(|(g, _)| g),
        Some(industry::ManufacturedGood::Machines)
    );
    assert_eq!(resources::unit_unsupplied(&s, &s.units[&t1]), None);
    assert_eq!(resources::unit_unsupplied(&s, &s.units[&t2]), None);
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], tank, true).as_deref(),
        Some(industry::NEEDS_WORKING_FACTORY)
    );
}

#[test]
fn losing_iron_shuts_down_industry_but_not_munitions() {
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
    put_deposit(&mut s, p0, c2, Hex::from_offset(9, 4), Resource::Niter);

    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c2).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);
    let tank1 = spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(6, 4));
    let tank2 = spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(7, 4));
    let rifle = spawn_unit(&mut s, p0, UnitKind::Rifleman, Hex::from_offset(8, 4));
    resources::update_supply(&mut s, &mut Vec::new());

    // No Iron -> both Forges/Factories go idle -> Steel=0 -> Machines=0 -> both Tanks go
    // unsupplied for Machines while Rifleman stays supplied!
    drop_deposits(&mut s, p0, Resource::Iron);
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(industry::supply_summary(&s, p0).steel_supply, 0);
    assert_eq!(industry::supply_summary(&s, p0).machines_supply, 0);
    assert!(resources::unit_unsupplied_steel(&s, &s.units[&tank1]));
    assert!(resources::unit_unsupplied_steel(&s, &s.units[&tank2]));
    assert!(!resources::unit_is_unsupplied(&s, &s.units[&rifle]));
    assert_eq!(resources::unit_unsupplied(&s, &s.units[&tank1]), None);
    assert_eq!(resources::unit_unsupplied(&s, &s.units[&tank2]), None);
}

#[test]
fn egyptian_trade_techs_restore_only_the_gold_of_working_tiers() {
    use crate::experiments::FactionRule;
    use BuildingKind::{Bank, Market};
    let p = PlayerId(0);
    let id = CityId(1);
    for industry in [false, true] {
        let mut s = industry_sandbox([Faction::Egypt, Faction::Rome]);
        s.setup.industry = industry;
        s.setup.rule_experiments.industry = industry;
        let rules = s.setup.rule_experiments;
        let mut c = bare_city(1, p, Hex::from_offset(4, 4), true, 8);
        economy::install_building(&mut c, Bank);
        s.cities.insert(id, c);
        claim_ring(&mut s, id);
        let gold = |s: &GameState| economy::city_yields(s, &s.cities[&id]).total.gold;
        let before = gold(&s);
        for (tech, building, base, label) in [
            (TechId::Guilds, Market, 2, "+1 Gold per Market family"),
            (TechId::AssemblyLine, Bank, 3, "+1 Gold per Bank family"),
        ] {
            assert_eq!(
                rules
                    .building_stats_for(Faction::Egypt, building)
                    .yields
                    .gold,
                base
            );
            assert_eq!(
                data::tech_card_effects_in(rules, Faction::Egypt, tech),
                [label]
            );
            let mut off = rules;
            off.faction_rules_off.insert(FactionRule::EgyptNile);
            assert_eq!(
                off.building_stats_for(Faction::Egypt, building).yields.gold,
                base + 1
            );
            assert!(!data::tech_card_effects_in(off, Faction::Egypt, tech).contains(&label));
            let old = gold(&s);
            s.player_mut(p).techs.insert(tech);
            assert_eq!(gold(&s), old + 1);
        }
        if !industry {
            s.player_mut(p).supply.push(resources::SupplyRecord {
                user: resources::SupplyUser::Building {
                    city: id,
                    building: Bank,
                },
                resource: Resource::Niter,
                since: 1,
                idle: true,
            });
            assert_eq!(gold(&s), before + 1 - 3);
        }
        let unlocks = crate::research::tech_unlocks(&s, p);
        for building in data::GREAT_WORKS {
            let item = ProductionItem::Building { building };
            assert_eq!(
                unlocks.iter().any(|u| u.item == item),
                crate::missions::wonder_verdict(Faction::Egypt, building, |_| true).is_none()
                    && rules.available_to_player(Faction::Egypt, s.era_of(p), item),
                "{building:?}"
            );
        }
    }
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

    // Egypt can legally build Workshop -> Forge -> Factory.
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

    // PlayerView::industry reports the active corridor (both c1's Factory-Forge and c2's Forge
    // supply 1 Steel each -> steel_supply == 2).
    let view = player_view(&s, p0);
    let ind = view.industry.as_ref().expect("industry view present");
    assert_eq!(ind.steel_supply, 2);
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
    for i in 0..s.map.len() {
        s.player_mut(p0).explored.set(i);
    }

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

#[test]
fn corridor_view_never_leaks_hidden_blockers_or_switches_route_in_fog() {
    let mut s = industry_sandbox([Faction::Germany, Faction::Sparta]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    // Techs through Industrial only (before Flight/Satellites), so the pass is in fog of war.
    for t in TechId::ALL {
        if crate::eras::era_of_tech(t) <= 4 {
            s.player_mut(p0).techs.insert(t);
        }
    }
    if let Some(d) = s.diplomacy.as_mut() {
        for r in &mut d.relations {
            r.state = crate::diplomacy::RelationState::War;
        }
    }
    for r in 0..16 {
        if r != 6 && r != 10 {
            s.map.get_mut(Hex::from_offset(8, r)).unwrap().terrain = Terrain::Mountains;
        }
    }
    let pass = Hex::from_offset(8, 6);
    let alt_pass = Hex::from_offset(8, 10);
    let hub = Hex::from_offset(4, 6);
    let frontier = Hex::from_offset(12, 6);

    let c1 = CityId(1);
    let c2 = CityId(2);
    let enemy_city = CityId(3);
    s.cities.insert(c1, bare_city(1, p0, hub, true, 8));
    s.cities.insert(c2, bare_city(2, p0, frontier, false, 6));
    s.cities.insert(
        enemy_city,
        bare_city(3, p1, Hex::from_offset(20, 6), true, 4),
    );
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);
    claim_ring(&mut s, enemy_city);

    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 6), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 6), Resource::Coal);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c2).unwrap(), BuildingKind::Forge);
    resources::update_supply(&mut s, &mut Vec::new());

    // Mark the map explored for p0 (known roads, but pass is NOT currently visible!).
    for i in 0..s.map.len() {
        s.player_mut(p0).explored.set(i);
    }
    assert_eq!(roads::connect(&mut s.map, hub, &[frontier]), 1);
    assert!(s.map.is_road(pass));
    let factory_item = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    s.cities.get_mut(&c2).unwrap().producing = Some(factory_item);
    let donor_local = economy::city_totals(&s, &s.cities[&c1]).production;
    let recip_local = economy::city_totals(&s, &s.cities[&c2]).production;

    // Case 1: single road through fogged pass. Compare views without vs with hidden Spearman.
    let mut with_hidden = s.clone();
    let hidden = spawn_unit(&mut with_hidden, p1, UnitKind::Spearman, pass);
    for mode in [
        crate::view::ViewDetail::Full,
        crate::view::ViewDetail::Decisions,
    ] {
        let v_clean = crate::view::player_view_detail(&s, p0, &crate::view::public_view(&s), mode);
        let v_hidden = crate::view::player_view_detail(
            &with_hidden,
            p0,
            &crate::view::public_view(&with_hidden),
            mode,
        );
        let pass_idx = s.map.index(pass).unwrap();
        assert!(!v_hidden.tiles[pass_idx].visible);
        assert!(!v_hidden.units.iter().any(|u| u.id == hidden));
        assert_eq!(
            v_hidden.industry.as_ref().unwrap().active_corridors,
            v_clean.industry.as_ref().unwrap().active_corridors,
            "{mode:?} view leaked hidden blocker at pass"
        );
    }
    // Turn resolution STILL performs true interdiction!
    let (resolved, _) = resolve_turn(&with_hidden, &BTreeMap::new());
    assert_eq!(resolved.cities[&c2].production_stored, recip_local);
    assert_eq!(resolved.cities[&c1].production_stored, donor_local);

    // Case 2: add an alternate southern loop. In fog, PlayerView must NOT reroute around the
    // hidden blocker (which would reveal it); resolution DOES reroute through alt_pass!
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
    let west_leg: Vec<Hex> = (6..=10).map(|r| Hex::from_offset(4, r)).collect();
    let south_leg: Vec<Hex> = (4..=12).map(|c| Hex::from_offset(c, 10)).collect();
    let east_leg: Vec<Hex> = (6..=10).rev().map(|r| Hex::from_offset(12, r)).collect();
    for state in [&mut s, &mut with_hidden] {
        link_chain(&mut state.map, &west_leg);
        link_chain(&mut state.map, &south_leg);
        link_chain(&mut state.map, &east_leg);
    }
    for mode in [
        crate::view::ViewDetail::Full,
        crate::view::ViewDetail::Decisions,
    ] {
        let v_clean = crate::view::player_view_detail(&s, p0, &crate::view::public_view(&s), mode);
        let v_hidden = crate::view::player_view_detail(
            &with_hidden,
            p0,
            &crate::view::public_view(&with_hidden),
            mode,
        );
        assert_eq!(
            v_hidden.industry.as_ref().unwrap().active_corridors,
            v_clean.industry.as_ref().unwrap().active_corridors,
            "{mode:?} view switched corridor route around a hidden blocker"
        );
        assert!(
            v_hidden.industry.as_ref().unwrap().active_corridors[0]
                .path
                .contains(&pass)
        );
    }
    assert!(matches!(
        roads::connected_unblocked(&with_hidden, p0, hub, frontier),
        RoadLinkStatus::Connected { ref path } if path.contains(&alt_pass) && !path.contains(&pass)
    ));
}

#[test]
fn buy_item_preserves_active_machines_and_shares_held_fab_batch() {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);

    let c1 = CityId(1);
    let c2 = CityId(2);
    let enemy = CityId(3);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(5, 6), true, 6));
    s.cities
        .insert(c2, bare_city(2, p0, Hex::from_offset(10, 6), false, 6));
    s.cities
        .insert(enemy, bare_city(3, p1, Hex::from_offset(18, 6), true, 6));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);
    claim_ring(&mut s, enemy);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 6), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(6, 6), Resource::Coal);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 5), Resource::Oil);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 7), Resource::Silicon);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    resources::update_supply(&mut s, &mut Vec::new());

    // 1 working Factory => 1 Machines. Train Tank at cost - 1, then try to BuyItem Tank.
    let tank = ProductionItem::Unit {
        unit: UnitKind::Tank,
    };
    let cost = economy::city_production_cost(&s, &s.cities[&c1], tank);
    s.cities.get_mut(&c1).unwrap().producing = Some(tank);
    s.cities.get_mut(&c1).unwrap().production_stored = cost - 1;
    let buy = vec![crate::Order::BuyItem {
        city: c1,
        item: tank,
    }];
    assert!(
        economy::buy_blocker(&s, &s.cities[&c1], tank).is_some(),
        "buy_blocker must preserve active Tank reservation"
    );
    let errs = crate::rules::validate_orders(&s, p0, &buy);
    assert!(!errs.is_empty(), "validate_orders must refuse second Tank");
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, buy)]));
    assert_eq!(after.units_of(p0).count(), 1);
    assert_eq!(
        resources::unit_unsupplied(&after, after.units_of(p0).next().unwrap()),
        None
    );

    // A Fab runs only for committed units. The second chip can be used in another city.
    s.player_mut(p0).techs.remove(&TechId::NuclearFission);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::ChipFab);
    let auto = ProductionItem::Unit {
        unit: UnitKind::AutonomousArmour,
    };
    let drone = ProductionItem::Unit {
        unit: UnitKind::CombatDrone,
    };
    s.cities.get_mut(&c1).unwrap().producing = Some(auto);
    s.cities.get_mut(&c1).unwrap().production_stored = 0;
    let held = industry::supply_summary(&s, p0);
    assert_eq!(
        (
            held.microchips_reserved,
            held.microchips_spare(),
            held.machines_reserved
        ),
        (1, 1, 1)
    );
    assert_eq!(resources::spare(&s, p0, Resource::Silicon, None), 2);
    assert_eq!(resources::spare(&s, p0, Resource::Oil, None), 1);
    assert_eq!(resources::spare(&s, p0, Resource::Oil, Some(c1)), 3);
    assert_eq!(economy::buy_blocker(&s, &s.cities[&c2], drone), None);
    let orders = vec![crate::Order::BuyItem {
        city: c2,
        item: drone,
    }];
    assert!(crate::rules::validate_orders(&s, p0, &orders).is_empty());
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
    let used = industry::supply_summary(&after, p0);
    assert_eq!(
        (
            used.microchips_used,
            used.microchips_reserved,
            used.machines_used,
            used.machines_reserved
        ),
        (1, 1, 1, 0)
    );
    assert_eq!(resources::spare(&after, p0, Resource::Oil, Some(c1)), 1);
    assert_eq!(
        resources::start_blocker(&after, &after.cities[&c1], auto),
        None
    );
    assert!(
        resources::buy_blocker(&after, &after.cities[&c1], auto)
            .unwrap()
            .contains("Chip Fab")
    );
}

#[test]
fn multi_upgrade_shares_chip_pair_then_falls_back_to_machines() {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);

    let c1 = CityId(1);
    let c2 = CityId(2);
    let enemy = CityId(3);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(5, 6), true, 5));
    s.cities
        .insert(c2, bare_city(2, p0, Hex::from_offset(10, 6), false, 5));
    s.cities
        .insert(enemy, bare_city(3, p1, Hex::from_offset(18, 6), true, 5));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);
    claim_ring(&mut s, enemy);
    for id in [c1, c2] {
        economy::install_building(s.cities.get_mut(&id).unwrap(), BuildingKind::Factory);
    }
    for (x, y, r) in [
        (4, 6, Resource::Iron),
        (6, 6, Resource::Coal),
        (5, 5, Resource::Oil),
        (5, 7, Resource::Silicon),
    ] {
        put_deposit(&mut s, p0, c1, Hex::from_offset(x, y), r);
    }
    resources::update_supply(&mut s, &mut Vec::new());

    // Upgrading rockets retains one chip. A Cavalry can use the second.
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::ChipFab);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 5), Resource::Niter);
    let drone_or_mech = spawn_unit(
        &mut s,
        p0,
        UnitKind::RocketArtillery,
        Hex::from_offset(5, 6),
    );
    let cav = spawn_unit(&mut s, p0, UnitKind::Cavalry, Hex::from_offset(10, 6));
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(industry::microchips_spare(&s, p0, None), 1);

    s.player_mut(p0).gold = 2000;
    let orders = vec![
        crate::Order::UpgradeUnit {
            unit: drone_or_mech,
        },
        crate::Order::UpgradeUnit { unit: cav },
    ];
    let errors = crate::rules::validate_orders(&s, p0, &orders);
    assert!(
        errors.is_empty(),
        "validation must match resolution fallback form & cost: {errors:?}"
    );
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
    assert_eq!(after.units[&drone_or_mech].kind, UnitKind::CombatDrone);
    assert_eq!(after.units[&cav].kind, UnitKind::AutonomousArmour);
    assert_eq!(industry::supply_summary(&after, p0).machines_used, 1);

    // With only one chip free, the second Cavalry falls back to a Main Battle Tank.
    let mut s2 = s.clone();
    s2.player_mut(p0).gold = 2000;
    let cav2 = spawn_unit(&mut s2, p0, UnitKind::Cavalry, Hex::from_offset(9, 6));
    let rev = vec![
        crate::Order::UpgradeUnit { unit: cav },
        crate::Order::UpgradeUnit { unit: cav2 },
    ];
    let rev_errs = crate::rules::validate_orders(&s2, p0, &rev);
    assert!(rev_errs.is_empty(), "rev_errs: {rev_errs:?}");
    let (after2, _) = resolve_turn(&s2, &BTreeMap::from([(p0, rev)]));
    assert_eq!(after2.units[&cav].kind, UnitKind::AutonomousArmour);
    assert_eq!(after2.units[&cav2].kind, UnitKind::MainBattleTank);
}

#[test]
fn bomber_build_and_purchase_require_and_reserve_both_materials() {
    use industry::SupplyKind::{Microchips, Munitions};
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let owner = PlayerId(0);
    let city = CityId(1);
    let rules = s.setup.rule_experiments;
    assert_eq!(
        industry::unit_supply_kinds(rules, UnitKind::StealthBomber),
        [Microchips, Munitions]
    );
    assert_eq!(
        industry::upgrade_supply_needs(rules, UnitKind::Biplane, UnitKind::Bomber),
        [Munitions]
    );
    assert!(industry::upgrade_supply_needs(rules, UnitKind::Biplane, UnitKind::Fighter).is_empty());
    s.player_mut(owner).techs.extend(TechId::ALL);
    s.cities
        .insert(city, bare_city(1, owner, Hex::from_offset(5, 6), true, 6));
    claim_ring(&mut s, city);
    for b in [BuildingKind::Factory, BuildingKind::MunitionsWorks] {
        economy::install_building(s.cities.get_mut(&city).unwrap(), b);
    }
    for (x, r) in [
        (3, Resource::Iron),
        (4, Resource::Niter),
        (6, Resource::Coal),
        (7, Resource::Oil),
    ] {
        put_deposit(&mut s, owner, city, Hex::from_offset(x, 6), r);
    }
    resources::update_supply(&mut s, &mut Vec::new());
    let item = ProductionItem::Unit {
        unit: UnitKind::Bomber,
    };
    for check in [resources::start_blocker, resources::buy_blocker] {
        assert_eq!(check(&s, &s.cities[&city], item), None);
        for (resource, material) in [
            (Resource::Oil, "Machines"),
            (Resource::Coal, "Munitions"),
            (Resource::Niter, "Munitions"),
        ] {
            let mut short = s.clone();
            drop_deposits(&mut short, owner, resource);
            assert!(
                check(&short, &short.cities[&city], item)
                    .unwrap()
                    .contains(material)
            );
        }
    }
    s.cities.get_mut(&city).unwrap().producing = Some(item);
    let held = industry::supply_summary(&s, owner);
    assert_eq!((held.machines_reserved, held.munitions_reserved), (1, 1));
    assert_eq!(resources::start_blocker(&s, &s.cities[&city], item), None);
    assert!(resources::buy_blocker(&s, &s.cities[&city], item).is_some());
}

#[test]
fn air_upgrade_keeps_empire_machines_without_a_local_factory() {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);
    s.player_mut(p0)
        .techs
        .remove(&data::unit_stats(UnitKind::JetFighter).requires.unwrap());
    s.player_mut(p0)
        .techs
        .remove(&data::unit_stats(UnitKind::JetBomber).requires.unwrap());

    let c1 = CityId(1);
    let enemy = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(5, 6), true, 5));
    s.cities
        .insert(enemy, bare_city(2, p1, Hex::from_offset(18, 6), true, 5));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, enemy);
    crate::rules::air::base_new(&mut s, c1, UnitKind::Biplane);
    resources::update_supply(&mut s, &mut Vec::new());
    let plane = s.aircraft[0].id;

    // 0 working Factories, 0 Machines: Biplane -> Fighter and Biplane -> Bomber both refused!
    for to in [UnitKind::Fighter, UnitKind::Bomber] {
        let orders = vec![crate::Order::UpgradeAircraft {
            plane,
            to: Some(to),
        }];
        assert!(
            crate::rules::validate_orders(&s, p0, &orders)[0]
                .message
                .contains("Machines"),
            "Biplane -> {to:?} must name the missing supply"
        );
        let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
        assert_eq!(after.aircraft[0].kind, UnitKind::Biplane);
    }

    // Add a working Factory in c1, but still 0 Oil (0 Machines): still refused!
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 6), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(6, 6), Resource::Coal);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    resources::update_supply(&mut s, &mut Vec::new());
    let to_fighter = vec![crate::Order::UpgradeAircraft {
        plane,
        to: Some(UnitKind::Fighter),
    }];
    assert!(
        !crate::rules::validate_orders(&s, p0, &to_fighter).is_empty(),
        "Biplane -> Fighter must be refused with 0 Oil / 0 Machines"
    );
    let (after_no_oil, _) = resolve_turn(&s, &BTreeMap::from([(p0, to_fighter.clone())]));
    assert_eq!(after_no_oil.aircraft[0].kind, UnitKind::Biplane);

    // Add Oil -> 1 working Factory + 1 Machine -> Biplane is supplied and upgrades cleanly!
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 5), Resource::Oil);
    resources::update_supply(&mut s, &mut Vec::new());
    let base = CityId(3);
    s.cities
        .insert(base, bare_city(3, p0, Hex::from_offset(10, 6), false, 5));
    claim_ring(&mut s, base);
    s.aircraft[0].city = base;
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(
        industry::factory_blocker(&s, &s.cities[&base], UnitKind::Fighter),
        Some(industry::NEEDS_WORKING_FACTORY)
    );
    let to_bomber = vec![crate::Order::UpgradeAircraft {
        plane,
        to: Some(UnitKind::Bomber),
    }];
    assert!(
        crate::rules::validate_orders(&s, p0, &to_bomber)[0]
            .message
            .contains("Munitions")
    );
    let mut armed = s.clone();
    put_deposit(&mut armed, p0, c1, Hex::from_offset(5, 7), Resource::Niter);
    economy::install_building(
        armed.cities.get_mut(&c1).unwrap(),
        BuildingKind::MunitionsWorks,
    );
    resources::update_supply(&mut armed, &mut Vec::new());
    assert!(crate::rules::validate_orders(&armed, p0, &to_bomber).is_empty());
    let (mut bomber, _) = resolve_turn(&armed, &BTreeMap::from([(p0, to_bomber)]));
    assert_eq!(bomber.aircraft[0].kind, UnitKind::Bomber);
    let summary = industry::supply_summary(&bomber, p0);
    assert_eq!((summary.machines_used, summary.munitions_used), (1, 1));
    for r in [Resource::Oil, Resource::Niter, Resource::Coal] {
        assert_eq!(resources::in_use(&bomber, p0, r), 1);
    }
    let jet = data::unit_stats(UnitKind::JetBomber).requires.unwrap();
    bomber.player_mut(p0).techs.insert(jet);
    bomber
        .player_mut(p0)
        .techs
        .remove(&data::unit_stats(UnitKind::StealthBomber).requires.unwrap());
    let upgrade = vec![crate::Order::UpgradeAircraft { plane, to: None }];
    assert!(
        crate::rules::validate_orders(&bomber, p0, &upgrade)[0]
            .message
            .contains("Chip Fab")
    );
    economy::install_building(bomber.cities.get_mut(&c1).unwrap(), BuildingKind::ChipFab);
    put_deposit(
        &mut bomber,
        p0,
        c1,
        Hex::from_offset(8, 6),
        Resource::Silicon,
    );
    resources::update_supply(&mut bomber, &mut Vec::new());
    assert!(crate::rules::validate_orders(&bomber, p0, &upgrade).is_empty());
    let (after_jet, _) = resolve_turn(&bomber, &BTreeMap::from([(p0, upgrade)]));
    assert_eq!(after_jet.aircraft[0].kind, UnitKind::JetBomber);
    let after = industry::supply_summary(&after_jet, p0);
    assert_eq!(
        (
            after.machines_used,
            after.microchips_used,
            after.munitions_used
        ),
        (1, 1, 1)
    );
    let ammo = |state: &GameState| {
        state
            .player(p0)
            .industry_supply
            .iter()
            .find(|r| r.material == industry::ManufacturedGood::Munitions)
            .unwrap()
            .since
    };
    assert_eq!(ammo(&after_jet), ammo(&bomber));

    let mut crowded = s.clone();
    crate::rules::air::base_new(&mut crowded, base, UnitKind::Biplane);
    resources::update_supply(&mut crowded, &mut Vec::new());
    let idle = crate::Order::UpgradeAircraft {
        plane: crowded.aircraft[1].id,
        to: Some(UnitKind::Bomber),
    };
    assert!(
        crate::rules::validate_orders(&crowded, p0, &[idle])[0]
            .message
            .contains("Machines")
    );
    assert!(crate::rules::validate_orders(&s, p0, &to_fighter).is_empty());
    let (after_ok, _) = resolve_turn(&s, &BTreeMap::from([(p0, to_fighter)]));
    assert_eq!(after_ok.aircraft[0].kind, UnitKind::Fighter);
}

#[test]
fn corridor_project_conserves_output_and_forecasts_transfer() {
    let mut s = industry_sandbox([Faction::Germany, Faction::Sparta]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);

    let hub = Hex::from_offset(4, 6);
    let frontier = Hex::from_offset(10, 6);
    let c1 = CityId(1);
    let c2 = CityId(2);
    let enemy = CityId(3);
    s.cities.insert(c1, bare_city(1, p0, hub, true, 8));
    s.cities.insert(c2, bare_city(2, p0, frontier, false, 6));
    s.cities
        .insert(enemy, bare_city(3, p1, Hex::from_offset(20, 6), true, 4));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);
    claim_ring(&mut s, enemy);
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 6), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 6), Resource::Coal);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c2).unwrap(), BuildingKind::Forge);
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(roads::connect(&mut s.map, hub, &[frontier]), 1);

    let factory_item = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    s.cities.get_mut(&c1).unwrap().producing = Some(ProductionItem::Project {
        project: IndustryProject::Gold,
    });
    s.cities.get_mut(&c2).unwrap().producing = Some(factory_item);
    let donor_local = economy::city_totals(&s, &s.cities[&c1]).production;
    let recip_local = economy::city_totals(&s, &s.cities[&c2]).production;
    let pct = s
        .setup
        .rule_experiments
        .project_percent(Faction::Germany, IndustryProject::Gold);
    let full_project_gold = donor_local * pct / 100;
    assert!(full_project_gold > 0);

    // Baseline: no corridor export (c2 idle) => donor gets full project Gold.
    let mut no_export = s.clone();
    no_export.cities.get_mut(&c2).unwrap().producing = None;
    let (res_no_export, _) = resolve_turn(&no_export, &BTreeMap::new());
    // Full export: donor exports 100% of donor_local => project Gold drops by full_project_gold!
    let (res_full_export, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(
        res_full_export.cities[&c2].production_stored,
        recip_local + donor_local
    );
    assert_eq!(
        res_no_export.player(p0).gold - res_full_export.player(p0).gold,
        full_project_gold,
        "full corridor export must convert 0 Production into project Gold"
    );
    // PlayerView economy forecast matches conserved Gold too!
    let v_full = player_view(&s, p0);
    let v_none = player_view(&no_export, p0);
    assert_eq!(
        v_none.economy.gold_per_turn.total - v_full.economy.gold_per_turn.total,
        full_project_gold
    );

    // Partial export: recipient needs only 5 beyond recip_local => donor retains (donor_local - 5)
    // and converts only that retained Production into project Gold!
    let mut partial = s.clone();
    let cost = economy::city_production_cost(&partial, &partial.cities[&c2], factory_item);
    partial.cities.get_mut(&c2).unwrap().production_stored = cost - recip_local - 5;
    let expected_retained_gold = (donor_local - 5).max(0) * pct / 100;
    let (res_partial, _) = resolve_turn(&partial, &BTreeMap::new());
    assert!(
        res_partial.cities[&c2]
            .buildings
            .has_building(BuildingKind::Factory)
    );
    assert_eq!(
        res_partial.player(p0).gold - res_full_export.player(p0).gold,
        expected_retained_gold,
        "partial corridor export must convert only retained Production into project Gold"
    );

    // Turn-to-complete forecast: with an idle donor and remaining = recip_local + 1,
    // PlayerView forecasts 1 turn (matching resolution completing the Factory this turn)!
    s.cities.get_mut(&c1).unwrap().producing = None;
    s.cities.get_mut(&c2).unwrap().production_stored = cost - recip_local - 1;
    let v_forecast = player_view(&s, p0);
    let c2_detail = v_forecast
        .cities
        .iter()
        .find(|c| c.id == c2)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    assert_eq!(c2_detail.turns_to_complete, Some(1));
    assert_eq!(
        c2_detail
            .options
            .iter()
            .find(|o| o.item == factory_item)
            .unwrap()
            .turns,
        1
    );
    let (after_one, _) = resolve_turn(&s, &BTreeMap::new());
    assert!(
        after_one.cities[&c2]
            .buildings
            .has_building(BuildingKind::Factory)
    );
}

#[test]
fn chip_oil_shortage_never_blames_silicon() {
    let mut s = industry_sandbox([Faction::Egypt, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);

    let c1 = CityId(1);
    let enemy = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(5, 6), true, 8));
    s.cities
        .insert(enemy, bare_city(2, p1, Hex::from_offset(17, 6), true, 8));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, enemy);
    for (x, y, r) in [
        (4, 6, Resource::Iron),
        (6, 6, Resource::Coal),
        (5, 5, Resource::Oil),
        (5, 7, Resource::Silicon),
    ] {
        put_deposit(&mut s, p0, c1, Hex::from_offset(x, y), r);
    }
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::ChipFab);
    let tank = spawn_unit(
        &mut s,
        p0,
        UnitKind::AutonomousArmour,
        Hex::from_offset(5, 6),
    );
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(resources::unit_unsupplied(&s, &s.units[&tank]), None);

    // Lose the Oil while Silicon supply is plentiful (3+ Silicon).
    drop_deposits(&mut s, p0, Resource::Oil);
    let mut events = Vec::new();
    resources::update_supply(&mut s, &mut events);

    // Exact shortage cause: Microchips (no Oil), NEVER Silicon!
    assert_eq!(resources::unit_unsupplied(&s, &s.units[&tank]), None);
    assert_eq!(
        resources::unit_unsupplied_manufactured(&s, &s.units[&tank]).map(|(g, _)| g),
        Some(industry::ManufacturedGood::Microchips)
    );
    assert!(
        !events.iter().any(|e| matches!(
            e,
            crate::Event::SupplyShortage {
                resource: Resource::Silicon,
                ..
            }
        )),
        "Losing Oil must never emit a Silicon SupplyShortage: {events:?}"
    );
    assert!(events.iter().any(|e| matches!(
        e,
        crate::Event::MicrochipsShortage {
            idle: 1,
            supplied: 0,
            used: 1,
            ..
        }
    )));

    let v = player_view(&s, p0);
    let uv = v.units.iter().find(|u| u.id == tank).unwrap();
    assert_eq!(uv.unsupplied, None);
    assert_eq!(
        uv.unsupplied_manufactured,
        Some(industry::ManufacturedGood::Microchips)
    );
    let silicon_view = v
        .supply
        .iter()
        .find(|sv| sv.resource == Resource::Silicon)
        .unwrap();
    assert!(
        silicon_view.idle.is_empty(),
        "Silicon SupplyView must not mark AutonomousArmour idle: {silicon_view:?}"
    );

    // Combat breakdown preserves the -25% penalty and blames Microchips, never Silicon.
    let mut b = Breakdown::default();
    resources::add_unsupplied_with_industry(
        &mut b,
        Faction::Egypt,
        UnitKind::AutonomousArmour,
        false,
        uv.unsupplied,
        uv.unsupplied_manufactured.map(|g| (g, None)),
    );
    assert!(b.total < 0);
    assert!(b.parts.iter().all(|(label, _)| !label.contains("Silicon")));
    assert!(
        b.parts
            .iter()
            .any(|(label, _)| label.contains("Microchips"))
    );
    assert!(uv.unsupplied_steel);
}

#[test]
fn steel_only_shortage_reports_steel_and_never_blames_oil() {
    let mut s = industry_sandbox([Faction::Egypt, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);

    let c1 = CityId(1);
    let enemy = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(5, 6), true, 8));
    s.cities
        .insert(enemy, bare_city(2, p1, Hex::from_offset(17, 6), true, 8));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, enemy);
    for (x, y, r) in [
        (4, 6, Resource::Iron),
        (6, 6, Resource::Coal),
        (5, 5, Resource::Oil),
        (5, 7, Resource::Silicon),
    ] {
        put_deposit(&mut s, p0, c1, Hex::from_offset(x, y), r);
    }
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    let tank = spawn_unit(&mut s, p0, UnitKind::MainBattleTank, Hex::from_offset(5, 6));
    resources::update_supply(&mut s, &mut Vec::new());
    assert!(!resources::unit_is_unsupplied(&s, &s.units[&tank]));

    // Remove ONLY Iron: Forge & Factory go idle (Steel = 0 -> Machines = 0), while Oil and
    // Silicon remain plentiful!
    s.map.get_mut(Hex::from_offset(4, 6)).unwrap().resource = None;
    let mut events = Vec::new();
    resources::update_supply(&mut s, &mut events);

    // Must report MachinesShortage + Iron SupplyShortage, NEVER an Oil or Silicon SupplyShortage!
    assert!(
        !events.iter().any(|e| matches!(
            e,
            crate::Event::SupplyShortage {
                resource: Resource::Oil | Resource::Silicon,
                ..
            }
        )),
        "Steel/Iron loss must never emit an Oil or Silicon SupplyShortage: {events:?}"
    );
    assert!(events.iter().any(|e| matches!(
        e,
        crate::Event::SupplyShortage {
            resource: Resource::Iron,
            idle: 1,
            supplied: 0,
            used: 1,
            ..
        }
    )));
    assert!(events.iter().any(|e| matches!(
        e,
        crate::Event::MachinesShortage {
            player,
            idle: 1,
            supplied: 0,
            used: 1,
        } if *player == p0
    )));

    // Unit is unsupplied for Machines (NOT Oil or Silicon), keeping the exact -25% strength penalty.
    assert_eq!(resources::unit_unsupplied(&s, &s.units[&tank]), None);
    assert_eq!(
        resources::unit_unsupplied_manufactured(&s, &s.units[&tank]).map(|(g, _)| g),
        Some(industry::ManufacturedGood::Machines)
    );
    assert!(resources::unit_unsupplied_steel(&s, &s.units[&tank]));
    assert!(resources::unit_is_unsupplied(&s, &s.units[&tank]));

    let v = player_view(&s, p0);
    let uv = v.units.iter().find(|u| u.id == tank).unwrap();
    assert_eq!(uv.unsupplied, None);
    assert_eq!(
        uv.unsupplied_manufactured,
        Some(industry::ManufacturedGood::Machines)
    );
    assert!(uv.unsupplied_steel);
    assert!(uv.unsupplied_loss.is_some_and(|loss| loss > 0));
    let oil_view = v
        .supply
        .iter()
        .find(|sv| sv.resource == Resource::Oil)
        .unwrap();
    assert_eq!(oil_view.supplied.total, 3);
    assert_eq!(oil_view.used.total, 1);
    assert_eq!(oil_view.spare, 2);
    assert!(oil_view.idle.is_empty());

    // Combat breakdown explains missing Machines and preserves the -25% penalty.
    let mut b = Breakdown::default();
    resources::add_unsupplied_with_industry(
        &mut b,
        Faction::Egypt,
        UnitKind::MainBattleTank,
        false,
        uv.unsupplied,
        uv.unsupplied_manufactured.map(|g| (g, None)),
    );
    assert_eq!(
        b.total,
        -resources::unsupplied_penalty(
            data::unit_stats_for(Faction::Egypt, UnitKind::MainBattleTank).strength
        )
    );
    assert!(b.parts.iter().any(|(label, _)| label.contains("Machines")));
    assert!(
        b.parts
            .iter()
            .all(|(label, _)| !label.contains("Oil") && !label.contains("Silicon"))
    );

    // Restoring Iron restores Steel/Machines and clears the shortage cleanly.
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 6), Resource::Iron);
    let mut restored = Vec::new();
    resources::update_supply(&mut s, &mut restored);
    assert!(!resources::unit_is_unsupplied(&s, &s.units[&tank]));
    assert!(restored.iter().any(|e| matches!(
        e,
        crate::Event::MachinesShortage {
            player,
            idle: 0,
            supplied: 1,
            used: 1,
        } if *player == p0
    )));
}

#[test]
fn upgrade_validation_credits_resources_released_by_earlier_upgrades() {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);

    let c1 = CityId(1);
    let enemy = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(5, 6), true, 6));
    s.cities
        .insert(enemy, bare_city(2, p1, Hex::from_offset(18, 6), true, 6));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, enemy);
    for (x, y, r) in [
        (4, 6, Resource::Iron),
        (6, 6, Resource::Coal),
        (5, 7, Resource::Silicon),
    ] {
        put_deposit(&mut s, p0, c1, Hex::from_offset(x, y), r);
    }

    // A running Fab and Crossbowman each hold one Steel. Joining that batch
    // releases the Crossbowman's Steel for a Cavalry in the same order list.
    let c2 = CityId(3);
    s.cities
        .insert(c2, bare_city(3, p0, Hex::from_offset(10, 6), false, 6));
    claim_ring(&mut s, c2);
    economy::install_building(s.cities.get_mut(&c2).unwrap(), BuildingKind::Forge);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::ChipFab);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 5), Resource::Oil);
    let xbow = spawn_unit(&mut s, p0, UnitKind::Crossbowman, Hex::from_offset(5, 6));
    let horse = spawn_unit(&mut s, p0, UnitKind::Horseman, Hex::from_offset(5, 5));
    spawn_unit(&mut s, p0, UnitKind::CombatDrone, Hex::from_offset(10, 6));
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(industry::supply_summary(&s, p0).steel_spare(), 0);
    assert_eq!(industry::microchips_spare(&s, p0, None), 1);

    let orders = vec![
        crate::Order::UpgradeUnit { unit: xbow },
        crate::Order::UpgradeUnit { unit: horse },
    ];
    let xbow_cost = units::upgrade_plan(&s, p0, UnitKind::Crossbowman)
        .expect("xbow upgrade plan")
        .2
        .total;
    let cav_cost = units::upgrade_plan_for(
        s.player(p0).faction,
        s.setup.rule_experiments,
        &[
            TechId::Horsemanship,
            TechId::Chivalry,
            TechId::Banking,
            TechId::Metallurgy,
            TechId::MilitaryScience,
        ]
        .into_iter()
        .collect(),
        UnitKind::Horseman,
        None,
    )
    .expect("horse->cavalry plan")
    .2
    .total;

    // Below xbow_cost + cav_cost: first upgrade frees 1 Steel, so the second targets Cavalry (not
    // cheap Cataphract) and MUST be refused by validation just as resolution refuses it!
    let mut s_short = s.clone();
    s_short.player_mut(p0).gold = xbow_cost + cav_cost - 1;
    let errs_short = crate::rules::validate_orders(&s_short, p0, &orders);
    assert_eq!(
        errs_short.len(),
        1,
        "expected validation refusal for freed-Steel Cavalry upgrade, got: {errs_short:?}"
    );
    assert_eq!(errs_short[0].index, 1);
    let (res_short, _) = resolve_turn(&s_short, &BTreeMap::from([(p0, orders.clone())]));
    assert_eq!(res_short.units[&xbow].kind, UnitKind::CombatDrone);
    assert_eq!(res_short.units[&horse].kind, UnitKind::Horseman);

    // At exact xbow_cost + cav_cost: validation accepts both AND resolution upgrades to
    // CombatDrone + Cavalry with identical final forms and prices!
    let mut s_ok = s.clone();
    s_ok.player_mut(p0).gold = xbow_cost + cav_cost;
    let errs_ok = crate::rules::validate_orders(&s_ok, p0, &orders);
    assert!(
        errs_ok.is_empty(),
        "expected both upgrades to validate at exact Gold: {errs_ok:?}"
    );
    let (res_ok, ev_ok) = resolve_turn(&s_ok, &BTreeMap::from([(p0, orders)]));
    assert_eq!(res_ok.units[&xbow].kind, UnitKind::CombatDrone);
    assert_eq!(res_ok.units[&horse].kind, UnitKind::Cavalry);
    let upgraded_prices: Vec<(UnitId, UnitKind, i32)> = ev_ok
        .iter()
        .filter_map(|e| match *e {
            crate::Event::UnitUpgraded { unit, to, gold, .. } => Some((unit, to, gold)),
            _ => None,
        })
        .collect();
    assert_eq!(
        upgraded_prices,
        vec![
            (xbow, UnitKind::CombatDrone, xbow_cost),
            (horse, UnitKind::Cavalry, cav_cost),
        ]
    );
}

#[test]
fn ground_armour_upgrade_checks_existing_machine_allocation() {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);

    let c1 = CityId(1);
    let enemy = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(5, 6), true, 8));
    s.cities
        .insert(enemy, bare_city(2, p1, Hex::from_offset(17, 6), true, 8));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, enemy);
    for (x, y, r) in [
        (4, 6, Resource::Iron),
        (6, 6, Resource::Coal),
        (5, 5, Resource::Oil),
        (5, 7, Resource::Silicon),
    ] {
        put_deposit(&mut s, p0, c1, Hex::from_offset(x, y), r);
    }
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::ChipFab);
    let early = spawn_unit(&mut s, p0, UnitKind::EarlyTank, Hex::from_offset(5, 6));
    resources::update_supply(&mut s, &mut Vec::new());

    // (a) Control: 1 Machine in use, 0 spare; EarlyTank is supplied -> upgrades cleanly to
    // AutonomousArmour without requiring a second Machine!
    assert_eq!(industry::supply_summary(&s, p0).machines_supply, 1);
    assert_eq!(industry::machines_spare(&s, p0, None), 0);
    let v_ok = player_view(&s, p0);
    let uv_ok = v_ok.units.iter().find(|u| u.id == early).unwrap();
    assert_eq!(uv_ok.upgrade_to, Some(UnitKind::AutonomousArmour));
    assert_eq!(uv_ok.upgrade_supply_blocker, None);
    assert_eq!(uv_ok.upgrade_cost, Some(260));
    let up = vec![crate::Order::UpgradeUnit { unit: early }];
    assert!(crate::rules::validate_orders(&s, p0, &up).is_empty());
    let (res_ok, _) = resolve_turn(&s, &BTreeMap::from([(p0, up.clone())]));
    assert_eq!(res_ok.units[&early].kind, UnitKind::AutonomousArmour);

    // (b) Iron removed (0 working Forges/Factories -> 0 Steel -> 0 Machines): refused in view,
    // validation, and resolution!
    let mut no_iron = s.clone();
    no_iron
        .map
        .get_mut(Hex::from_offset(4, 6))
        .unwrap()
        .resource = None;
    resources::update_supply(&mut no_iron, &mut Vec::new());
    let v_no_iron = player_view(&no_iron, p0);
    let uv_no_iron = v_no_iron.units.iter().find(|u| u.id == early).unwrap();
    assert_eq!(
        uv_no_iron.unsupplied_manufactured,
        Some(industry::ManufacturedGood::Machines)
    );
    assert!(uv_no_iron.unsupplied_steel);
    assert!(uv_no_iron.upgrade_supply_blocker.is_some());
    assert_eq!(uv_no_iron.upgrade_cost, None);
    assert!(!crate::rules::validate_orders(&no_iron, p0, &up).is_empty());
    let (res_no_iron, _) = resolve_turn(&no_iron, &BTreeMap::from([(p0, up.clone())]));
    assert_eq!(res_no_iron.units[&early].kind, UnitKind::EarlyTank);

    // (c) No Oil (0 Oil -> 0 Machines): refused in view, validation, and resolution!
    let mut no_oil = s.clone();
    drop_deposits(&mut no_oil, p0, Resource::Oil);
    resources::update_supply(&mut no_oil, &mut Vec::new());
    let v_oil = player_view(&no_oil, p0);
    let uv_oil = v_oil.units.iter().find(|u| u.id == early).unwrap();
    assert_eq!(uv_oil.unsupplied, None);
    assert_eq!(
        uv_oil.unsupplied_manufactured,
        Some(industry::ManufacturedGood::Machines)
    );
    assert!(uv_oil.upgrade_supply_blocker.is_some());
    assert_eq!(uv_oil.upgrade_cost, None);
    assert!(!crate::rules::validate_orders(&no_oil, p0, &up).is_empty());
    let (res_oil, _) = resolve_turn(&no_oil, &BTreeMap::from([(p0, up)]));
    assert_eq!(res_oil.units[&early].kind, UnitKind::EarlyTank);
}

#[test]
fn partial_restoration_preserves_remaining_shortage_and_emits_only_restored_event() {
    let mut s = industry_sandbox([Faction::Egypt, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);

    let c1 = CityId(1);
    let enemy = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(5, 6), true, 8));
    s.cities
        .insert(enemy, bare_city(2, p1, Hex::from_offset(17, 6), true, 8));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, enemy);
    for (x, y, r) in [
        (4, 6, Resource::Iron),
        (6, 6, Resource::Coal),
        (5, 5, Resource::Oil),
        (5, 7, Resource::Silicon),
    ] {
        put_deposit(&mut s, p0, c1, Hex::from_offset(x, y), r);
    }
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::ChipFab);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 5), Resource::Niter);
    let rocket = spawn_unit(
        &mut s,
        p0,
        UnitKind::RocketArtillery,
        Hex::from_offset(5, 6),
    );
    resources::update_supply(&mut s, &mut Vec::new());
    assert!(!resources::unit_is_unsupplied(&s, &s.units[&rocket]));
    drop_deposits(&mut s, p0, Resource::Silicon);
    drop_deposits(&mut s, p0, Resource::Niter);
    let mut events = Vec::new();
    resources::update_supply(&mut s, &mut events);
    use industry::ManufacturedGood::{Microchips, Munitions};
    let v = player_view(&s, p0);
    let u = v.units.iter().find(|u| u.id == rocket).unwrap();
    assert_eq!(
        (u.unsupplied_manufactured, u.also_unsupplied),
        (Some(Microchips), Some(Munitions))
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, crate::Event::MunitionsShortage { idle: 1, .. }))
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, crate::Event::MicrochipsShortage { idle: 1, .. }))
    );
    for (resource, remaining) in [
        (Resource::Niter, Microchips),
        (Resource::Silicon, Munitions),
    ] {
        let mut partial = s.clone();
        put_deposit(&mut partial, p0, c1, Hex::from_offset(4, 5), resource);
        events.clear();
        resources::update_supply(&mut partial, &mut events);
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, crate::Event::MunitionsShortage { idle: 0, .. })),
            resource == Resource::Niter
        );
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, crate::Event::MicrochipsShortage { idle: 0, .. })),
            resource == Resource::Silicon
        );
        let v2 = player_view(&partial, p0);
        let u2 = v2.units.iter().find(|u| u.id == rocket).unwrap();
        assert_eq!(
            (u2.unsupplied_manufactured, u2.also_unsupplied),
            (Some(remaining), None)
        );
        assert_eq!(u2.unsupplied_loss, u.unsupplied_loss);
        assert!(u2.unsupplied_loss.is_some());
    }
}

fn fab_empire() -> (GameState, PlayerId, CityId) {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p = PlayerId(0);
    s.player_mut(p).techs.extend(TechId::ALL);
    s.player_mut(p).techs.remove(&TechId::NuclearFission);
    s.player_mut(p).techs.remove(&TechId::FusionPower);
    let c = CityId(1);
    s.cities
        .insert(c, bare_city(1, p, Hex::from_offset(5, 6), true, 8));
    claim_ring(&mut s, c);
    for b in [BuildingKind::Factory, BuildingKind::ChipFab] {
        economy::install_building(s.cities.get_mut(&c).unwrap(), b);
    }
    for (x, r) in [
        (4, Resource::Iron),
        (6, Resource::Oil),
        (7, Resource::Silicon),
    ] {
        put_deposit(&mut s, p, c, Hex::from_offset(x, 6), r);
    }
    resources::update_supply(&mut s, &mut Vec::new());
    (s, p, c)
}

#[test]
fn fab_batches_share_inputs_and_fission_only_waives_the_extra_oil() {
    let (mut s, p, c) = fab_empire();
    let c2 = CityId(2);
    s.cities
        .insert(c2, bare_city(2, p, Hex::from_offset(10, 6), false, 8));
    claim_ring(&mut s, c2);
    for b in [BuildingKind::Factory, BuildingKind::ChipFab] {
        economy::install_building(s.cities.get_mut(&c2).unwrap(), b);
    }
    resources::update_supply(&mut s, &mut Vec::new());
    let item = ProductionItem::Unit {
        unit: UnitKind::CombatDrone,
    };
    for n in 0..=2 {
        let batches = i32::from(n > 0);
        let sum = industry::supply_summary(&s, p);
        assert_eq!(
            (
                sum.microchips_supply,
                sum.microchips_used,
                sum.machines_used
            ),
            (2, n, batches)
        );
        assert_eq!(resources::in_use(&s, p, Resource::Silicon), batches);
        assert_eq!(resources::in_use(&s, p, Resource::Oil), 2 * batches);
        if n < 2 {
            assert_eq!(resources::start_blocker(&s, &s.cities[&c], item), None);
            spawn_unit(&mut s, p, UnitKind::CombatDrone, Hex::from_offset(5 + n, 6));
            resources::update_supply(&mut s, &mut Vec::new());
        }
    }
    assert!(
        resources::start_blocker(&s, &s.cities[&c], item)
            .unwrap()
            .contains("extra Oil")
    );
    s.player_mut(p).techs.insert(TechId::NuclearFission);
    assert_eq!(resources::in_use(&s, p, Resource::Oil), 1);
    assert_eq!(resources::start_blocker(&s, &s.cities[&c], item), None);
    s.cities.get_mut(&c).unwrap().producing = Some(item);
    let sum = industry::supply_summary(&s, p);
    assert_eq!(
        (
            sum.microchips_supply,
            sum.microchips_reserved,
            sum.machines_reserved
        ),
        (4, 1, 1)
    );
    assert_eq!(resources::spare(&s, p, Resource::Oil, None), 1);
    assert_eq!(resources::spare(&s, p, Resource::Silicon, None), 1);
    drop_deposits(&mut s, p, Resource::Oil);
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(industry::supply_summary(&s, p).microchips_supply, 0);
    assert!(s.units_of(p).all(|u| resources::unit_is_unsupplied(&s, u)));
}

#[test]
fn a_plant_reclaims_steel_only_when_replacing_the_last_chip_order() {
    let (mut s, p, c) = fab_empire();
    for unit in [UnitKind::Tank, UnitKind::JetFighter] {
        s.cities.get_mut(&c).unwrap().producing = Some(ProductionItem::Unit { unit });
        assert_eq!(industry::plant_blocker(&s, &s.cities[&c]), None);
        assert!(industry::plant_check(&s, &s.cities[&c], false).is_some());
    }
    spawn_unit(&mut s, p, UnitKind::CombatDrone, Hex::from_offset(6, 6));
    resources::update_supply(&mut s, &mut Vec::new());
    assert!(industry::plant_blocker(&s, &s.cities[&c]).is_some());
}

#[test]
fn fab_competes_with_tanks_by_seniority_and_shares_with_aircraft() {
    for tank_first in [true, false] {
        let (mut s, p, c) = fab_empire();
        let mut tank = None;
        if tank_first {
            tank = Some(spawn_unit(
                &mut s,
                p,
                UnitKind::Tank,
                Hex::from_offset(5, 6),
            ));
        } else {
            crate::rules::air::base_new(&mut s, c, UnitKind::JetFighter);
        }
        resources::update_supply(&mut s, &mut Vec::new());
        s.turn += 1;
        if tank_first {
            crate::rules::air::base_new(&mut s, c, UnitKind::JetFighter);
        }
        let tank =
            tank.unwrap_or_else(|| spawn_unit(&mut s, p, UnitKind::Tank, Hex::from_offset(5, 6)));
        resources::update_supply(&mut s, &mut Vec::new());
        let build = ProductionItem::Unit {
            unit: UnitKind::CombatDrone,
        };
        assert_eq!(
            resources::start_blocker(&s, &s.cities[&c], build).is_some(),
            tank_first
        );
        let drone = spawn_unit(&mut s, p, UnitKind::CombatDrone, Hex::from_offset(6, 6));
        assert!(resources::start_blocker(&s, &s.cities[&c], build).is_some());
        resources::update_supply(&mut s, &mut Vec::new());
        assert_eq!(
            resources::aircraft_is_unsupplied(&s, &s.aircraft[0]),
            tank_first
        );
        assert_eq!(
            resources::unit_is_unsupplied(&s, &s.units[&drone]),
            tank_first
        );
        assert_eq!(
            resources::unit_is_unsupplied(&s, &s.units[&tank]),
            !tank_first
        );
        assert_eq!(
            industry::supply_summary(&s, p).microchips_supply,
            if tank_first { 0 } else { 2 }
        );

        // A missing batch input leaves the Machine for the Tank.
        drop_deposits(&mut s, p, Resource::Silicon);
        resources::update_supply(&mut s, &mut Vec::new());
        assert!(!resources::unit_is_unsupplied(&s, &s.units[&tank]));
        assert!(resources::aircraft_is_unsupplied(&s, &s.aircraft[0]));
        put_deposit(&mut s, p, c, Hex::from_offset(7, 6), Resource::Silicon);
        resources::update_supply(&mut s, &mut Vec::new());
        assert_eq!(
            resources::unit_is_unsupplied(&s, &s.units[&tank]),
            !tank_first
        );
    }
}

#[test]
fn mounted_upgrade_held_back_omits_false_raw_resource_blame_when_machines_short_and_keeps_silicon_case()
 {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).gold = 5_000;
    s.player_mut(p0).techs.extend(TechId::ALL);
    s.player_mut(p0).techs.remove(&TechId::FusionPower);

    let c1 = CityId(1);
    let enemy = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(5, 6), true, 8));
    s.cities
        .insert(enemy, bare_city(2, p1, Hex::from_offset(17, 6), true, 8));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, enemy);
    for (x, y, r) in [
        (4, 6, Resource::Iron),
        (6, 6, Resource::Niter),
        (5, 5, Resource::Coal),
        (5, 7, Resource::Oil),
        (4, 5, Resource::Silicon),
    ] {
        put_deposit(&mut s, p0, c1, Hex::from_offset(x, y), r);
    }
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::ChipFab);
    let horse = spawn_unit(&mut s, p0, UnitKind::Horseman, Hex::from_offset(5, 6));
    resources::update_supply(&mut s, &mut Vec::new());

    // Case 1: Working Forge (1 Steel) + all raw resources (3 Oil & 3 Silicon), but no Factory =>
    // Horseman stops at Cavalry and must NOT emit UpgradeHeldBack blaming Silicon.
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Forge);
    resources::update_supply(&mut s, &mut Vec::new());
    let v1 = player_view(&s, p0);
    let u1 = v1.units.iter().find(|u| u.id == horse).unwrap();
    assert_eq!(u1.upgrade_to, Some(UnitKind::Cavalry));
    assert_eq!(u1.upgrade_cost, Some(268));
    assert_eq!(
        u1.upgrade_held_back.as_ref().and_then(|h| h.supply_need),
        Some(industry::SupplyKind::Microchips),
        "newest armour needs Microchips in upgrade_held_back: {:?}",
        u1.upgrade_held_back
    );

    // Case 2: Remove AutonomousSystems (newest = MainBattleTank) with 3 spare Oil and no Factory =>
    // Horseman stops at Cavalry and upgrade_held_back names Machines (NOT Oil).
    let mut no_auto = s.clone();
    no_auto
        .player_mut(p0)
        .techs
        .remove(&TechId::AutonomousSystems);
    let v2 = player_view(&no_auto, p0);
    let u2 = v2.units.iter().find(|u| u.id == horse).unwrap();
    assert_eq!(u2.upgrade_to, Some(UnitKind::Cavalry));
    assert_eq!(
        u2.upgrade_held_back.as_ref().and_then(|h| h.supply_need),
        Some(industry::SupplyKind::Machines),
        "missing Factory must name Machines (not Oil) in upgrade_held_back: {:?}",
        u2.upgrade_held_back
    );

    // Case 3: Add a working Factory + remove Silicon (0 Silicon, 1 Steel, 3 Oil) =>
    // Horseman upgrades to MainBattleTank and genuine Silicon held-back hint is preserved!
    let mut no_silicon = s.clone();
    economy::install_building(
        no_silicon.cities.get_mut(&c1).unwrap(),
        BuildingKind::Factory,
    );
    no_silicon
        .map
        .get_mut(Hex::from_offset(4, 5))
        .unwrap()
        .resource = None;
    resources::update_supply(&mut no_silicon, &mut Vec::new());
    let v3 = player_view(&no_silicon, p0);
    let u3 = v3.units.iter().find(|u| u.id == horse).unwrap();
    assert_eq!(u3.upgrade_to, Some(UnitKind::MainBattleTank));
    let held = u3.upgrade_held_back.as_ref().expect(
        "genuine Silicon shortage with spare Machines must still populate upgrade_held_back",
    );
    assert_eq!(held.to, UnitKind::AutonomousArmour);
    assert_eq!(held.need, Resource::Silicon);

    // Case 4: Working Factory + spare Oil + spare Silicon => upgrades all the way to AutonomousArmour.
    let mut full = s;
    economy::install_building(full.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    resources::update_supply(&mut full, &mut Vec::new());
    let v4 = player_view(&full, p0);
    let u4 = v4.units.iter().find(|u| u.id == horse).unwrap();
    assert_eq!(u4.upgrade_to, Some(UnitKind::AutonomousArmour));
    assert_eq!(u4.upgrade_held_back, None);
}

#[test]
fn standard_mode_validation_matches_resolution_when_disband_frees_iron_for_upgrade() {
    // Standard game (`industry = false`): two Phalangites occupy the empire's only 2 Iron while a
    // Spearman stands in home territory with Mathematics and enough Gold.
    let mut setup = GameSetup::standard(42, [Faction::Rome, Faction::Byzantium]);
    setup.players.truncate(2);
    let mut s = blank_game(&setup, Map::new(24, 14, Terrain::Grassland));
    assert!(!s.setup.industry);
    assert!(!s.setup.rule_experiments.industry);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).gold = 500;
    s.player_mut(p0).techs.insert(TechId::IronWorking);
    s.player_mut(p0).techs.insert(TechId::Mathematics);

    let c1 = CityId(1);
    let enemy = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(5, 6), true, 4));
    s.cities
        .insert(enemy, bare_city(2, p1, Hex::from_offset(17, 6), true, 4));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, enemy);
    // Unimproved Iron deposit grants 2 Iron supply total.
    let iron_hex = Hex::from_offset(4, 6);
    s.map.get_mut(iron_hex).unwrap().resource = Some(Resource::Iron);
    s.map.get_mut(iron_hex).unwrap().improved = false;

    let ph1 = spawn_unit(&mut s, p0, UnitKind::Phalangite, Hex::from_offset(4, 6));
    let _ph2 = spawn_unit(&mut s, p0, UnitKind::Phalangite, Hex::from_offset(6, 6));
    let spear = spawn_unit(&mut s, p0, UnitKind::Spearman, Hex::from_offset(5, 6));
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(resources::supplied(&s, p0, Resource::Iron), 2);
    assert_eq!(resources::spare(&s, p0, Resource::Iron, None), 0);

    // 1. Upgrade alone: rejected by both validation and resolution.
    let alone = vec![crate::Order::UpgradeUnit { unit: spear }];
    assert!(!crate::rules::validate_orders(&s, p0, &alone).is_empty());
    let (after_alone, _) = resolve_turn(&s, &BTreeMap::from([(p0, alone)]));
    assert_eq!(after_alone.units[&spear].kind, UnitKind::Spearman);

    // 2. Upgrade before Disband: rejected by validation and fails in resolution (order-list order).
    let up_first = vec![
        crate::Order::UpgradeUnit { unit: spear },
        crate::Order::DisbandUnit { unit: ph1 },
    ];
    let errs = crate::rules::validate_orders(&s, p0, &up_first);
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].index, 0);
    let (after_up_first, _) = resolve_turn(&s, &BTreeMap::from([(p0, up_first)]));
    assert!(!after_up_first.units.contains_key(&ph1));
    assert_eq!(after_up_first.units[&spear].kind, UnitKind::Spearman);

    // 3. Disband before Upgrade: accepted by validation and succeeds in resolution identically.
    let disband_first = vec![
        crate::Order::DisbandUnit { unit: ph1 },
        crate::Order::UpgradeUnit { unit: spear },
    ];
    assert!(
        crate::rules::validate_orders(&s, p0, &disband_first).is_empty(),
        "DisbandUnit before UpgradeUnit must validate when it frees the required Iron"
    );
    let (after_disband_first, _) = resolve_turn(&s, &BTreeMap::from([(p0, disband_first)]));
    assert!(!after_disband_first.units.contains_key(&ph1));
    assert_eq!(after_disband_first.units[&spear].kind, UnitKind::Phalangite);
}

mod nitrogen {
    use super::*;
    use crate::Order;

    const OWNER: PlayerId = PlayerId(0);
    const FACTORY: CityId = CityId(1);
    const FIELDS: CityId = CityId(2);
    const WORKS: ProductionItem = ProductionItem::Building {
        building: BuildingKind::FertilizerWorks,
    };
    const PLANT: ProductionItem = ProductionItem::Building {
        building: BuildingKind::HaberBoschPlant,
    };
    const TANK: ProductionItem = ProductionItem::Unit {
        unit: UnitKind::Tank,
    };

    fn fixture() -> GameState {
        let mut s = industry_sandbox([Faction::Germany, Faction::Rome]);
        s.player_mut(OWNER).techs.extend(TechId::ALL);
        s.player_mut(OWNER).techs.remove(&TechId::FusionPower);
        for (id, col, building) in [
            (FACTORY, 4, BuildingKind::Factory),
            (FIELDS, 10, BuildingKind::Mill),
        ] {
            let mut c = bare_city(id.0, OWNER, Hex::from_offset(col, 4), id == FACTORY, 8);
            economy::install_building(&mut c, building);
            s.cities.insert(id, c);
            claim_ring(&mut s, id);
        }
        let rival = CityId(3);
        s.cities.insert(
            rival,
            bare_city(3, PlayerId(1), Hex::from_offset(17, 4), true, 8),
        );
        claim_ring(&mut s, rival);
        s.next_city_id = 4;
        for (x, y, resource) in [
            (3, 4, Resource::Iron),
            (5, 4, Resource::Coal),
            (4, 3, Resource::Oil),
        ] {
            put_deposit(&mut s, OWNER, FACTORY, Hex::from_offset(x, y), resource);
        }
        resources::update_supply(&mut s, &mut vec![]);
        s
    }

    fn farm_tiles(s: &mut GameState) -> [Hex; 6] {
        let fields = s.cities[&FIELDS].pos.neighbors();
        for h in fields {
            s.map.get_mut(h).unwrap().improved = true;
        }
        s.map.get_mut(fields[0]).unwrap().resource = Some(Resource::Wheat);
        fields
    }

    fn install(s: &mut GameState, city: CityId, building: BuildingKind) {
        economy::install_building(s.cities.get_mut(&city).unwrap(), building);
        resources::update_supply(s, &mut vec![]);
    }

    #[test]
    fn upgrade_preview_matches_queue_validation() {
        use BuildingKind::*;
        let item = |building| ProductionItem::Building { building };
        let check = |s: &GameState, path: &[BuildingKind], blocked: Option<BuildingKind>| {
            let view = crate::view::player_view(s, OWNER);
            let detail = view
                .cities
                .iter()
                .find(|c| c.id == FIELDS)
                .unwrap()
                .detail
                .as_ref()
                .unwrap();
            let queue: Vec<_> = path.iter().copied().map(item).collect();
            let choice = detail
                .unavailable
                .iter()
                .find(|u| Some(&u.item) == queue.last())
                .unwrap();
            let refusal = crate::rules::cities::validate_city_order(
                s,
                OWNER,
                &Order::SetProductionQueue {
                    city: FIELDS,
                    queue,
                },
            )
            .err();
            let preview = choice.queue_blocker.as_ref();
            assert_eq!(preview.map(|b| b.item), blocked.map(item), "{path:?}");
            assert_eq!(
                preview.is_some(),
                refusal.is_some(),
                "{path:?}: {refusal:?}"
            );
            if let Some(b) = preview {
                assert!(refusal.unwrap().contains(&b.reason));
            }
        };
        let mut s = fixture();
        install(&mut s, FIELDS, Granary);
        for farm in [None, Some(true), Some(false)] {
            if let Some(pillaged) = farm {
                for tile in farm_tiles(&mut s) {
                    s.map.get_mut(tile).unwrap().pillaged = pillaged;
                }
            }
            for producing in [None, Some(item(Mill))] {
                s.cities.get_mut(&FIELDS).unwrap().producing = producing;
                check(
                    &s,
                    &[Mill, FertilizerWorks],
                    (farm != Some(false)).then_some(FertilizerWorks),
                );
            }
        }
        let c = s.cities.get_mut(&FIELDS).unwrap();
        c.producing = None;
        c.buildings.remove(&Granary);
        check(&s, &[Granary, Mill, FertilizerWorks], None);
        check(&s, &[Walls, UpgradeWalls], None);
        install(&mut s, FIELDS, Forge);
        let c = s.cities.get_mut(&FIELDS).unwrap();
        c.producing = Some(item(Factory));
        c.population = 5;
        check(&s, &[Factory, HaberBoschPlant], None);
        let mut idle = s.clone();
        idle.map.get_mut(Hex::from_offset(3, 4)).unwrap().resource = None;
        resources::update_supply(&mut idle, &mut vec![]);
        check(&idle, &[Factory, HaberBoschPlant], Some(HaberBoschPlant));
        s.cities.get_mut(&FIELDS).unwrap().producing = None;
        check(&s, &[Factory, HaberBoschPlant], Some(Factory));
        install(&mut s, FIELDS, Workshop);
        s.setup.industry = false;
        s.setup.rule_experiments.industry = false;
        for (population, blocked) in [(3, Some(Forge)), (4, Some(Factory)), (6, None)] {
            s.cities.get_mut(&FIELDS).unwrap().population = population;
            check(&s, &[Forge, Factory], blocked);
        }
    }

    #[test]
    fn industrial_buildings_require_their_tech_and_local_infrastructure() {
        let mut s = fixture();
        assert!(economy::production_blocker(&s, &s.cities[&FIELDS], WORKS, true).is_some());
        assert!(economy::production_blocker(&s, &s.cities[&FIELDS], PLANT, true).is_some());
        farm_tiles(&mut s);
        install(&mut s, FIELDS, BuildingKind::Granary);
        assert!(economy::production_blocker(&s, &s.cities[&FIELDS], WORKS, true).is_some());
        install(&mut s, FIELDS, BuildingKind::Supermarket);
        for (id, item, tech) in [
            (FIELDS, WORKS, TechId::Industrialization),
            (FACTORY, PLANT, TechId::MassMobilisation),
        ] {
            assert_eq!(
                economy::production_blocker(&s, &s.cities[&id], item, true),
                None
            );
            s.player_mut(OWNER).techs.remove(&tech);
            assert!(economy::production_blocker(&s, &s.cities[&id], item, true).is_some());
            s.player_mut(OWNER).techs.insert(tech);
        }
        s.setup.industry = false;
        s.setup.rule_experiments.industry = false;
        for (id, item) in [(FIELDS, WORKS), (FACTORY, PLANT)] {
            assert!(economy::production_blocker(&s, &s.cities[&id], item, true).is_some());
            assert!(economy::buy_blocker(&s, &s.cities[&id], item).is_some());
        }
    }

    #[test]
    fn works_add_two_food_to_every_working_farm_above_existing_yield() {
        let mut s = fixture();
        let tiles = farm_tiles(&mut s);
        install(&mut s, FACTORY, BuildingKind::HaberBoschPlant);
        let food = |s: &GameState| economy::city_yields(s, &s.cities[&FIELDS]).total.food;
        let mut fertilized = s.clone();
        install(&mut fertilized, FIELDS, BuildingKind::FertilizerWorks);
        for (index, pillaged, bonus) in
            [(5, true, 10), (4, true, 8), (5, false, 10), (4, false, 12)]
        {
            for state in [&mut s, &mut fertilized] {
                state.map.get_mut(tiles[index]).unwrap().pillaged = pillaged;
            }
            assert_eq!(food(&fertilized) - food(&s), bonus);
        }
        for h in tiles {
            fertilized.map.get_mut(h).unwrap().pillaged = true;
        }
        assert_eq!(
            resources::spare(&fertilized, OWNER, Resource::Niter, None),
            1
        );
    }

    #[test]
    fn buying_plant_then_building_works_commits_both_resources() {
        let mut s = fixture();
        farm_tiles(&mut s);
        assert!(resources::start_blocker(&s, &s.cities[&FIELDS], WORKS).is_some());
        let buy = Order::BuyItem {
            city: FACTORY,
            item: PLANT,
        };
        assert!(crate::rules::validate_orders(&s, OWNER, std::slice::from_ref(&buy)).is_empty());
        let (s, _) = resolve_turn(&s, &BTreeMap::from([(OWNER, vec![buy])]));
        assert_eq!(industry::supply_summary(&s, OWNER).steel_supply, 0);
        assert!(industry::city_has_working_factory(&s, &s.cities[&FACTORY]));
        assert_eq!(resources::supplied(&s, OWNER, Resource::Niter), 2);
        assert_eq!(resources::exportable_spare(&s, OWNER, Resource::Niter), 0);
        let order = Order::SetProduction {
            city: FIELDS,
            item: WORKS,
        };
        let (mut s, _) = resolve_turn(&s, &BTreeMap::from([(OWNER, vec![order])]));
        assert_eq!(s.cities[&FIELDS].producing, Some(WORKS));
        assert_eq!(resources::spare(&s, OWNER, Resource::Niter, None), 1);
        let cost = economy::city_production_cost(&s, &s.cities[&FIELDS], WORKS);
        s.cities.get_mut(&FIELDS).unwrap().production_stored = cost - 1;
        let (done, _) = resolve_turn(&s, &BTreeMap::new());
        assert_eq!(resources::in_use(&done, OWNER, Resource::Niter), 1);
        assert_eq!(resources::spare(&done, OWNER, Resource::Niter, None), 1);
    }

    #[test]
    fn conversion_cannot_double_spend_steel() {
        let mut s = fixture();
        s.cities.get_mut(&FACTORY).unwrap().producing = Some(TANK);
        assert!(economy::buy_blocker(&s, &s.cities[&FACTORY], PLANT).is_some());
        s.cities.get_mut(&FACTORY).unwrap().producing = Some(PLANT);
        assert!(economy::buy_blocker(&s, &s.cities[&FACTORY], TANK).is_some());
        assert_eq!(resources::supplied(&s, OWNER, Resource::Niter), 0);
        s.cities.get_mut(&FACTORY).unwrap().producing = None;
        spawn_unit(&mut s, OWNER, UnitKind::Tank, Hex::from_offset(7, 4));
        resources::update_supply(&mut s, &mut vec![]);
        assert!(economy::buy_blocker(&s, &s.cities[&FACTORY], PLANT).is_some());
        let convert = Order::SetProduction {
            city: FACTORY,
            item: PLANT,
        };
        assert!(!crate::rules::validate_orders(&s, OWNER, &[convert]).is_empty());
    }

    #[test]
    fn nitrogen_supply_tracks_factory_inputs_in_one_update() {
        let mut s = fixture();
        farm_tiles(&mut s);
        install(&mut s, FACTORY, BuildingKind::HaberBoschPlant);
        install(&mut s, FIELDS, BuildingKind::FertilizerWorks);
        let check = |s: &mut GameState, active: bool| {
            resources::update_supply(s, &mut vec![]);
            assert_eq!(
                resources::supplied(s, OWNER, Resource::Niter),
                if active { 2 } else { 0 }
            );
            assert_eq!(
                resources::building_is_working(
                    s,
                    &s.cities[&FIELDS],
                    BuildingKind::FertilizerWorks
                ),
                active
            );
            assert!(resources::building_is_working(
                s,
                &s.cities[&FIELDS],
                BuildingKind::Mill
            ));
        };
        check(&mut s, true);
        s.cities.get_mut(&FACTORY).unwrap().resistance = 1;
        check(&mut s, false);
        s.cities.get_mut(&FACTORY).unwrap().resistance = 0;
        check(&mut s, true);
        // Removing Iron idles the underlying Forge & Factory, stopping Haber-Bosch; restoring Iron
        // resumes synthetic Niter.
        s.map.get_mut(Hex::from_offset(3, 4)).unwrap().resource = None;
        {
            let mut lost = s.clone();
            let mut events = Vec::new();
            resources::update_supply(&mut lost, &mut events);
            assert!(
                events.iter().any(|e| matches!(
                    e,
                    crate::Event::SupplyShortage {
                        resource: Resource::Niter,
                        reason: Some(crate::events::ShortageReason::NoDeposit),
                        ..
                    }
                )),
                "{events:?}"
            );
        }
        check(&mut s, false);
        put_deposit(
            &mut s,
            OWNER,
            FACTORY,
            Hex::from_offset(3, 4),
            Resource::Iron,
        );
        check(&mut s, true);
    }

    #[test]
    fn synthetic_niter_covers_local_works_but_only_deposits_can_be_leased() {
        let mut s = fixture();
        install(&mut s, FACTORY, BuildingKind::HaberBoschPlant);
        install(&mut s, FIELDS, BuildingKind::FertilizerWorks);
        resources::update_supply(&mut s, &mut vec![]);
        let niter = Resource::Niter;
        assert_eq!(resources::spare(&s, OWNER, niter, None), 1);
        assert_eq!(resources::exportable_spare(&s, OWNER, niter), 0);
        put_deposit(&mut s, OWNER, FACTORY, Hex::from_offset(4, 5), niter);
        resources::update_supply(&mut s, &mut vec![]);
        let exports = resources::exportable_spare_all(&s, &[]);
        // The improved deposit gets Germany's supply bonus. The plant's excess stays domestic.
        let mined = resources::deposit_supply(
            s.player(OWNER).faction,
            s.setup.rule_experiments.faction_rules_off,
            true,
        );
        assert_eq!(resources::spare(&s, OWNER, niter, None), mined + 1);
        assert_eq!(exports[&OWNER][niter as usize], mined);
        assert_eq!(
            resources::exportable_spare_visible(&s, OWNER, niter, OWNER),
            mined
        );
    }

    #[test]
    fn lease_expiry_idles_works_until_domestic_synthesis() {
        let mut s = fixture();
        farm_tiles(&mut s);
        let seller = PlayerId(1);
        put_deposit(
            &mut s,
            seller,
            CityId(3),
            Hex::from_offset(16, 4),
            Resource::Niter,
        );
        s.player_mut(seller).techs.insert(TechId::Gunpowder);
        // Keep the lease deliverable until expiry.
        crate::roads::connect(
            &mut s.map,
            s.cities[&FIELDS].pos,
            &[s.cities[&CityId(3)].pos],
        );
        let deals = s.diplomacy.as_mut().unwrap();
        for r in &mut deals.relations {
            r.state = crate::diplomacy::RelationState::Peace;
        }
        deals
            .resource_deals
            .push(crate::diplomacy::ActiveResourceDeal {
                from: seller,
                to: OWNER,
                resource: Resource::Niter,
                amount: 1,
                turns_left: 1,
            });
        install(&mut s, FIELDS, BuildingKind::FertilizerWorks);
        let works = |s: &GameState| {
            resources::building_is_working(s, &s.cities[&FIELDS], BuildingKind::FertilizerWorks)
        };
        assert!(works(&s));
        assert_eq!(resources::spare(&s, OWNER, Resource::Niter, None), 0);
        let (mut expired, _) = resolve_turn(&s, &BTreeMap::new());
        assert!(!works(&expired));
        let food = |s: &GameState| economy::city_yields(s, &s.cities[&FIELDS]).total.food;
        let before = food(&expired);
        install(&mut expired, FACTORY, BuildingKind::HaberBoschPlant);
        assert!(works(&expired));
        assert_eq!(food(&expired) - before, 12);
    }

    #[test]
    fn a_garrison_protects_deposits_but_cannot_run_an_outpost_ammonia_plant() {
        use crate::provinces::CityDisposition::{Annexed, Occupied, Pending};

        let mut s = fixture();
        s.setup.rule_experiments.provinces = true;
        let pos = s.cities[&FIELDS].pos;
        spawn_unit(&mut s, OWNER, UnitKind::Spearman, pos);
        put_deposit(&mut s, OWNER, FIELDS, pos.neighbors()[0], Resource::Coal);
        let coal = resources::supplied(&s, OWNER, Resource::Coal);
        install(&mut s, FIELDS, BuildingKind::Factory);
        install(&mut s, FIELDS, BuildingKind::HaberBoschPlant);
        install(&mut s, FACTORY, BuildingKind::Mill);
        install(&mut s, FACTORY, BuildingKind::FertilizerWorks);
        for (disposition, niter) in [(Annexed, 2), (Pending, 0), (Occupied, 0), (Annexed, 2)] {
            s.cities.get_mut(&FIELDS).unwrap().disposition = disposition;
            resources::update_supply(&mut s, &mut vec![]);
            assert_eq!(resources::supplied(&s, OWNER, Resource::Coal), coal);
            assert_eq!(resources::supplied(&s, OWNER, Resource::Niter), niter);
            assert_eq!(industry::supply_summary(&s, OWNER).steel_supply, 1);
            assert_eq!(
                resources::building_is_working(
                    &s,
                    &s.cities[&FACTORY],
                    BuildingKind::FertilizerWorks
                ),
                niter > 0
            );
        }
    }

    #[test]
    fn captured_plant_only_supplies_new_owner_after_resistance() {
        let mut s = fixture();
        let captor = PlayerId(1);
        s.player_mut(captor).techs.extend(TechId::ALL);
        install(&mut s, FACTORY, BuildingKind::HaberBoschPlant);
        crate::rules::battle::capture_city(&mut s, FACTORY, captor, &mut vec![]);
        resources::update_supply(&mut s, &mut vec![]);
        assert!(s.cities[&FACTORY].resistance > 0);
        assert_eq!(resources::supplied(&s, OWNER, Resource::Niter), 0);
        assert_eq!(resources::supplied(&s, captor, Resource::Niter), 0);
        s.cities.get_mut(&FACTORY).unwrap().resistance = 0;
        resources::update_supply(&mut s, &mut vec![]);
        assert_eq!(resources::supplied(&s, captor, Resource::Niter), 2);
        assert_eq!(industry::supply_summary(&s, captor).steel_supply, 0);
    }
}

#[test]
fn forge_steel_chain_early_cost_pop_gate_and_indirect_fire_name() {
    let mut s = industry_sandbox([Faction::Germany, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.insert(TechId::BronzeWorking);
    s.player_mut(p0).techs.insert(TechId::IronWorking);

    // Industry Forge costs 180 Prod and needs population 3 (not 320 / pop 4).
    let rules = s.setup.rule_experiments;
    assert_eq!(
        rules
            .building_stats_for(Faction::Rome, BuildingKind::Forge)
            .cost,
        industry::INDUSTRY_FORGE_COST
    );
    assert_eq!(
        rules
            .building_stats_for(Faction::Germany, BuildingKind::Forge)
            .cost,
        industry::INDUSTRY_FORGE_COST
    );
    assert_eq!(rules.building_min_population(BuildingKind::Forge), 3);
    assert_eq!(
        RuleExperiments::default().building_min_population(BuildingKind::Forge),
        4
    );

    // Tech display name: Machine Age `Steel` displays as "Indirect Fire" in Industry mode only.
    assert_eq!(data::tech_name_in(rules, TechId::Steel), "Indirect Fire");
    assert_eq!(
        data::tech_name_in(RuleExperiments::default(), TechId::Steel),
        "Steel"
    );

    // A pop-3 Workshop city with 1 Iron can build a Forge in Industry mode; pop-2 cannot.
    let c1 = CityId(1);
    let c2 = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 3));
    s.cities
        .insert(c2, bare_city(2, p1, Hex::from_offset(16, 4), true, 4));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Workshop);
    resources::update_supply(&mut s, &mut Vec::new());

    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], forge, true),
        None
    );
    s.cities.get_mut(&c1).unwrap().population = 2;
    assert!(economy::production_blocker(&s, &s.cities[&c1], forge, true).is_some());

    // Working Forge supplies 1 Steel; upgrading to Factory retains that 1 Steel and needs NO Coal.
    s.cities.get_mut(&c1).unwrap().population = 6;
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Forge);
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(industry::supply_summary(&s, p0).steel_supply, 1);
    assert_eq!(resources::in_use(&s, p0, Resource::Iron), 1);

    s.player_mut(p0).techs.insert(TechId::Industrialization);
    let factory = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    assert_eq!(resources::start_blocker(&s, &s.cities[&c1], factory), None);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(industry::supply_summary(&s, p0).steel_supply, 1);
    assert_eq!(resources::in_use(&s, p0, Resource::Coal), 0);
}

#[test]
fn industry_prepares_both_inputs_before_gunpowder_units() {
    use UnitKind::*;
    use industry::SupplyKind::{Microchips, Munitions, Steel};
    let standard = RuleExperiments::default();
    let rules = RuleExperiments {
        industry: true,
        ..standard
    };
    assert_eq!(
        resources::revealed_by(standard, Resource::Coal),
        Some(TechId::Industrialization)
    );
    assert_eq!(
        resources::revealed_by(rules, Resource::Coal),
        Some(TechId::Machinery)
    );
    assert_eq!(
        data::building_requires(rules, BuildingKind::MunitionsWorks),
        Some(TechId::Gunpowder)
    );
    assert_eq!(
        industry::unit_supply_kinds(standard, Musketman),
        [industry::SupplyKind::Niter]
    );
    for unit in [Crossbowman, Knight, Cuirassier, Cavalry] {
        assert_eq!(
            industry::unit_supply_kinds(rules, unit),
            [Steel],
            "{unit:?}"
        );
    }
    for unit in [
        Musketman,
        Arquebusier,
        Rifleman,
        TrenchInfantry,
        Infantry,
        FieldCannon,
        Howitzer,
        Artillery,
    ] {
        assert_eq!(
            industry::unit_supply_kinds(rules, unit),
            [Munitions],
            "{unit:?}"
        );
        assert_eq!(
            resources::unit_supply_resources_in(rules, unit)
                .into_iter()
                .flatten()
                .collect::<Vec<_>>(),
            [Resource::Niter, Resource::Coal]
        );
    }
    assert_eq!(
        industry::unit_supply_kinds(rules, RocketArtillery),
        [Microchips, Munitions]
    );
    assert_eq!(
        industry::upgrade_supply_needs(rules, Crossbowman, Arquebusier),
        [Munitions]
    );
    assert!(industry::upgrade_supply_needs(rules, Arquebusier, FieldCannon).is_empty());
}

#[test]
fn munitions_works_independent_chain_and_coal_shortage_never_strands_niter() {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend([
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Gunpowder,
        TechId::Machinery,
        TechId::Rifling,
    ]);
    let c1 = CityId(1);
    let c2 = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 4));
    s.cities
        .insert(c2, bare_city(2, p1, Hex::from_offset(16, 4), true, 4));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);

    // Munitions Works is independent (requires NO Workshop/Forge/Factory) at pop 4, cost 200.
    let mw = ProductionItem::Building {
        building: BuildingKind::MunitionsWorks,
    };
    assert_eq!(
        s.setup
            .rule_experiments
            .building_stats_for(Faction::Switzerland, BuildingKind::MunitionsWorks)
            .cost,
        200
    );
    // The building itself is unlocked, but both order paths require supply.
    let reason = resources::start_blocker(&s, &s.cities[&c1], mw).unwrap();
    assert!(reason.contains("Niter") && reason.contains("Coal"));
    assert_eq!(
        resources::buy_blocker(&s, &s.cities[&c1], mw),
        Some(reason.clone())
    );
    let v = player_view(&s, p0);
    let card = v
        .cities
        .iter()
        .find(|c| c.id == c1)
        .unwrap()
        .detail
        .as_ref()
        .unwrap()
        .options
        .iter()
        .find(|o| o.item == mw)
        .unwrap();
    assert_eq!(card.resource_blocker.as_deref(), Some(reason.as_str()));
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], mw, true),
        None
    );
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);

    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Niter);
    let rifle = spawn_unit(&mut s, p0, UnitKind::Rifleman, Hex::from_offset(5, 4));
    let gun = spawn_unit(&mut s, p0, UnitKind::FieldCannon, Hex::from_offset(6, 4));
    resources::update_supply(&mut s, &mut Vec::new());
    s.turn += 1;
    economy::install_building(
        s.cities.get_mut(&c1).unwrap(),
        BuildingKind::FertilizerWorks,
    );
    let musket = spawn_unit(&mut s, p0, UnitKind::Musketman, Hex::from_offset(7, 4));
    resources::update_supply(&mut s, &mut Vec::new());
    let shortage = |s: &GameState, id| resources::unit_unsupplied_manufactured(s, &s.units[&id]);
    for id in [rifle, gun, musket] {
        assert_eq!(
            shortage(&s, id),
            Some((
                industry::ManufacturedGood::Munitions,
                Some(industry::SupplyBottleneck::Coal)
            ))
        );
    }
    assert_eq!(industry::supply_summary(&s, p0).direct_niter_used, 1);
    assert!(
        !s.player(p0)
            .supply
            .iter()
            .any(|r| r.resource == Resource::Niter && r.idle)
    );

    // One Works covers the two oldest users. The third cannot take another pair of inputs.
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 3), Resource::Coal);
    let mut ev = Vec::new();
    resources::update_supply(&mut s, &mut ev);
    assert_eq!(shortage(&s, rifle), None);
    assert_eq!(shortage(&s, gun), None);
    assert_eq!(
        shortage(&s, musket),
        Some((
            industry::ManufacturedGood::Munitions,
            Some(industry::SupplyBottleneck::MunitionsWorks)
        ))
    );
    assert!(ev.iter().any(|e| matches!(e,
        crate::Event::MunitionsShortage { player, idle: 1, supplied: 2, used: 3 } if *player == p0
    )));
}

#[test]
fn oil_starved_tank_never_strands_steel_needed_by_knight() {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend(TechId::ALL);

    let c1 = CityId(1);
    let c2 = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 8));
    s.cities
        .insert(c2, bare_city(2, p1, Hex::from_offset(16, 4), true, 8));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);

    // Tank is older than Knight, but there is 0 Oil: Tank goes idle for Machines and MUST NOT
    // strand the 1 Steel that the newer Knight needs!
    s.turn = 1;
    let tank = spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(5, 4));
    resources::update_supply(&mut s, &mut Vec::new());
    s.turn = 2;
    let knight = spawn_unit(&mut s, p0, UnitKind::Knight, Hex::from_offset(6, 4));
    resources::update_supply(&mut s, &mut Vec::new());

    assert_eq!(
        resources::unit_unsupplied_manufactured(&s, &s.units[&tank]).map(|(g, _)| g),
        Some(industry::ManufacturedGood::Machines)
    );
    assert!(!resources::unit_is_unsupplied(&s, &s.units[&knight]));
}

#[test]
fn atomic_upgrades_reuse_steel_and_munitions_without_deadlock() {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend([
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Chivalry,
        TechId::Gunpowder,
        TechId::Metallurgy,
        TechId::Industrialization,
        TechId::Machinery,
        TechId::MilitaryScience,
        TechId::Rifling,
        TechId::Combustion,
        TechId::Automobile,
    ]);
    let c1 = CityId(1);
    let c2 = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 8));
    s.cities
        .insert(c2, bare_city(2, p1, Hex::from_offset(16, 4), true, 8));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);

    // 1 Forge/Factory (1 Steel), 1 MunitionsWorks, 1 unimproved Niter (2 supply), 1 Coal, 1 Oil.
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 4), Resource::Coal);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 3), Resource::Oil);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 5), Resource::Niter);
    s.map.get_mut(Hex::from_offset(4, 5)).unwrap().improved = false;
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);

    // Fill BOTH Niter slots (2 Musketmen -> 0 spare Niter) and the 1 Steel slot (1 Cavalry -> 0
    // spare Steel).
    let cav = spawn_unit(&mut s, p0, UnitKind::Cavalry, Hex::from_offset(4, 4));
    let musk1 = spawn_unit(&mut s, p0, UnitKind::Musketman, Hex::from_offset(5, 4));
    let _musk2 = spawn_unit(&mut s, p0, UnitKind::Musketman, Hex::from_offset(3, 4));
    resources::update_supply(&mut s, &mut Vec::new());

    assert_eq!(industry::supply_summary(&s, p0).steel_spare(), 0);
    assert_eq!(resources::spare(&s, p0, Resource::Niter, None), 0);

    // View shows both upgrades cleanly with ONLY their direct manufactured SupplyKind!
    let v = player_view(&s, p0);
    let u_cav = v.units.iter().find(|u| u.id == cav).unwrap();
    assert_eq!(u_cav.upgrade_to, Some(UnitKind::EarlyTank));
    assert_eq!(u_cav.upgrade_supply_blocker, None);
    assert_eq!(
        u_cav.upgrade_supply_needs,
        vec![industry::SupplyKind::Machines]
    );

    let u_musk = v.units.iter().find(|u| u.id == musk1).unwrap();
    assert_eq!(u_musk.upgrade_to, Some(UnitKind::Rifleman));
    assert_eq!(u_musk.upgrade_supply_blocker, None);
    // The Rifleman keeps the Musketman's Munitions. No second allocation is needed.
    assert!(u_musk.upgrade_supply_needs.is_empty());

    // Both upgrades validate and resolve atomically in the same turn with zero shortages!
    let orders = vec![
        crate::Order::UpgradeUnit { unit: cav },
        crate::Order::UpgradeUnit { unit: musk1 },
    ];
    let errs = crate::rules::validate_orders(&s, p0, &orders);
    assert!(
        errs.is_empty(),
        "expected atomic upgrades to validate: {errs:?}"
    );
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
    assert_eq!(after.units[&cav].kind, UnitKind::EarlyTank);
    assert_eq!(after.units[&musk1].kind, UnitKind::Rifleman);
    assert!(!resources::unit_is_unsupplied(&after, &after.units[&cav]));
    assert!(!resources::unit_is_unsupplied(&after, &after.units[&musk1]));
}

#[test]
fn steam_power_iron_mine_yield_bonus_in_industry_mode() {
    for (faction, expected_before, expected_after) in [
        (Faction::Rome, 3, 5),     // 2 base + 1 mine -> +2 Steam Power = 5
        (Faction::Germany, 6, 10), // doubled for Germany
    ] {
        let mut s = industry_sandbox([faction, Faction::Switzerland]);
        let p0 = PlayerId(0);
        s.player_mut(p0).techs.insert(TechId::IronWorking);
        let c1 = CityId(1);
        s.cities
            .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 4));
        claim_ring(&mut s, c1);
        put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
        assert_eq!(resources::supplied(&s, p0, Resource::Iron), expected_before);

        s.player_mut(p0).techs.insert(TechId::SteamPower);
        assert_eq!(resources::supplied(&s, p0, Resource::Iron), expected_after);

        // Unimproved Iron deposit does NOT receive the Steam Power Mine bonus.
        s.map.get_mut(Hex::from_offset(3, 4)).unwrap().improved = false;
        let expected_unimproved = if faction == Faction::Germany { 4 } else { 2 };
        assert_eq!(
            resources::supplied(&s, p0, Resource::Iron),
            expected_unimproved
        );
    }
}

#[test]
fn classical_units_are_free_and_siege_uses_steel_until_industrial() {
    let mut s = industry_sandbox([Faction::Mongols, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.extend([
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Horsemanship,
        TechId::Mathematics,
        TechId::Feudalism,
    ]);
    let c1 = CityId(1);
    let c2 = CityId(2);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 4));
    s.cities
        .insert(c2, bare_city(2, p1, Hex::from_offset(16, 4), true, 4));
    claim_ring(&mut s, c1);
    claim_ring(&mut s, c2);

    // Classical Phalangite, Cataphract (Keshig), and Medieval Pikeman need zero Iron/Steel.
    for u in [
        UnitKind::Phalangite,
        UnitKind::Cataphract,
        UnitKind::Pikeman,
    ] {
        assert_eq!(
            resources::start_blocker(&s, &s.cities[&c1], ProductionItem::Unit { unit: u }),
            None
        );
    }
    let keshig = spawn_unit(&mut s, p0, UnitKind::Cataphract, Hex::from_offset(4, 4));
    resources::update_supply(&mut s, &mut Vec::new());
    assert!(!resources::unit_is_unsupplied(&s, &s.units[&keshig]));
    assert_eq!(resources::in_use(&s, p0, Resource::Iron), 0);

    // Equipping Siege without a Forge/Steel is blocked for Steel.
    let siege_order = vec![crate::Order::UpgradeSiege { unit: keshig }];
    assert!(!crate::rules::validate_orders(&s, p0, &siege_order).is_empty());

    // Add 1 Iron + working Forge -> Siege validates and consumes 1 Steel!
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Forge);
    resources::update_supply(&mut s, &mut Vec::new());
    assert!(crate::rules::validate_orders(&s, p0, &siege_order).is_empty());
    let (after_siege, _) = resolve_turn(&s, &BTreeMap::from([(p0, siege_order)]));
    assert!(after_siege.units[&keshig].siege);
    assert_eq!(
        industry::supply_summary(&after_siege, p0).steel_direct_used,
        1
    );
    assert_eq!(industry::supply_summary(&after_siege, p0).steel_spare(), 0);
}

#[test]
fn only_a_supplied_musketman_can_reuse_its_munitions_on_upgrade() {
    let mut s = industry_sandbox([Faction::Rome, Faction::Athens]);
    let p0 = PlayerId(0);
    s.player_mut(p0)
        .techs
        .extend([TechId::Gunpowder, TechId::Machinery, TechId::Rifling]);
    s.player_mut(p0).gold = 2000;
    let c1 = CityId(1);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 5));
    claim_ring(&mut s, c1);
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Coal);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);

    let musket = spawn_unit(&mut s, p0, UnitKind::Musketman, Hex::from_offset(4, 4));
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(
        resources::unit_unsupplied_manufactured(&s, &s.units[&musket]),
        Some((
            industry::ManufacturedGood::Munitions,
            Some(industry::SupplyBottleneck::Niter)
        ))
    );

    // 1. Zero Niter: Musketman MUST NOT upgrade to Rifleman using phantom Niter.
    let up = vec![crate::orders::Order::UpgradeUnit { unit: musket }];
    assert!(
        !crate::rules::validate_orders(&s, p0, &up).is_empty(),
        "idle Musketman with 0 Niter must not upgrade to Rifleman"
    );

    // Two users keep their allocations even when a third is short.
    let niter_hex = Hex::from_offset(5, 4);
    put_deposit(&mut s, p0, c1, niter_hex, Resource::Niter);
    s.map.get_mut(niter_hex).unwrap().improved = false;
    let _m2 = spawn_unit(&mut s, p0, UnitKind::Musketman, Hex::from_offset(4, 5));
    let m3 = spawn_unit(&mut s, p0, UnitKind::Musketman, Hex::from_offset(3, 5));
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(resources::supplied(&s, p0, Resource::Niter), 2);
    assert!(crate::rules::validate_orders(&s, p0, &up).is_empty());
    assert!(
        !crate::rules::validate_orders(&s, p0, &[crate::Order::UpgradeUnit { unit: m3 }])
            .is_empty()
    );

    // With exactly enough supply, the upgrade still reuses its allocation.
    s.units.remove(&m3);
    resources::update_supply(&mut s, &mut Vec::new());
    assert!(crate::rules::validate_orders(&s, p0, &up).is_empty());

    // Losing the deposit also takes away the oldest user's allocation.
    drop_deposits(&mut s, p0, Resource::Niter);
    resources::update_supply(&mut s, &mut Vec::new());
    assert!(
        !crate::rules::validate_orders(&s, p0, &up).is_empty(),
        "no Niter must refuse Musketman -> Rifleman upgrade"
    );
}

#[test]
fn contested_niter_munitions_supply_matches_hud_and_events() {
    let mut s = industry_sandbox([Faction::Rome, Faction::Athens]);
    let p0 = PlayerId(0);
    s.player_mut(p0)
        .techs
        .extend([TechId::Gunpowder, TechId::Machinery, TechId::Rifling]);
    let c1 = CityId(1);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 5));
    claim_ring(&mut s, c1);
    let niter_hex = Hex::from_offset(3, 4);
    let coal_hex = Hex::from_offset(5, 4);
    put_deposit(&mut s, p0, c1, niter_hex, Resource::Niter);
    s.map.get_mut(niter_hex).unwrap().improved = false; // 2 Niter
    put_deposit(&mut s, p0, c1, coal_hex, Resource::Coal);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);

    // Older Rifleman (turn 1), then younger FertilizerWorks & Musketman (turn 5).
    s.turn = 1;
    let rifle = spawn_unit(&mut s, p0, UnitKind::Rifleman, Hex::from_offset(4, 4));
    resources::update_supply(&mut s, &mut Vec::new());

    s.turn = 5;
    economy::install_building(
        s.cities.get_mut(&c1).unwrap(),
        BuildingKind::FertilizerWorks,
    );
    let musket = spawn_unit(&mut s, p0, UnitKind::Musketman, Hex::from_offset(4, 5));

    // Drop Coal, update, then restore Coal to trigger seniority contention on Niter.
    s.map.get_mut(coal_hex).unwrap().resource = None;
    resources::update_supply(&mut s, &mut Vec::new());
    s.map.get_mut(coal_hex).unwrap().resource = Some(Resource::Coal);
    let mut ev = Vec::new();
    resources::update_supply(&mut s, &mut ev);

    // Rifleman recovers (covered!), FertilizerWorks stays covered, Musketman goes idle.
    assert_eq!(
        resources::unit_unsupplied_manufactured(&s, &s.units[&rifle]),
        None
    );
    assert_eq!(
        resources::unit_unsupplied_manufactured(&s, &s.units[&musket]),
        Some((
            industry::ManufacturedGood::Munitions,
            Some(industry::SupplyBottleneck::Niter)
        ))
    );
    let sum = industry::supply_summary(&s, p0);
    assert_eq!(
        sum.munitions_supply, 1,
        "covered Rifleman must show 1 Munitions supplied"
    );
    assert_eq!(sum.munitions_used, 2);
    assert_eq!(sum.niter_for_munitions, 1);
    assert!(
        sum.munitions_spare() <= 0,
        "new Munitions build must stay blocked while Musketman is idle"
    );

    assert!(ev.iter().any(|e| matches!(e,
        crate::Event::MunitionsShortage { player, idle: 1, supplied: 1, used: 2 } if *player == p0
    )));
    assert_eq!(resources::in_use(&s, p0, Resource::Niter), 3);
}

#[test]
fn industry_buy_musket_preserves_active_munitions_reservation() {
    let mut s = industry_sandbox([Faction::Rome, Faction::Athens]);
    let p0 = PlayerId(0);
    s.player_mut(p0)
        .techs
        .extend([TechId::Machinery, TechId::Gunpowder, TechId::PikeAndShot]);
    s.player_mut(p0).gold = 5000;
    let c1 = CityId(1);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 5));
    claim_ring(&mut s, c1);
    let niter_hex = Hex::from_offset(3, 4);
    put_deposit(&mut s, p0, c1, niter_hex, Resource::Niter);
    s.map.get_mut(niter_hex).unwrap().improved = false; // 2 Niter

    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 4), Resource::Coal);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);
    let _standing = spawn_unit(&mut s, p0, UnitKind::Musketman, Hex::from_offset(4, 5));
    let musket_item = ProductionItem::Unit {
        unit: UnitKind::Musketman,
    };
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(
        resources::buy_blocker(&s, &s.cities[&c1], musket_item),
        None
    );
    s.cities.get_mut(&c1).unwrap().producing = Some(musket_item);
    resources::update_supply(&mut s, &mut Vec::new());

    assert_eq!(resources::spare(&s, p0, Resource::Niter, None), 0);
    assert!(
        resources::buy_blocker(&s, &s.cities[&c1], musket_item).is_some(),
        "buying Musketman while training Musketman at 0 spare Niter must be refused"
    );
}

#[test]
fn industry_knight_body_and_siege_steel_shortages_stay_distinct_and_remove_siege_transfers_steel() {
    let mut s = industry_sandbox([Faction::Rome, Faction::Athens]);
    let p0 = PlayerId(0);
    s.player_mut(p0).techs.extend([
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Horsemanship,
        TechId::Mathematics,
        TechId::Chivalry,
    ]);
    s.player_mut(p0).gold = 2000;
    let c1 = CityId(1);
    s.cities
        .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 5));
    claim_ring(&mut s, c1);
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Forge);

    // 1 Steel total: Knight body (turn 1) is covered, while Siege (turn 2) is idle!
    s.turn = 1;
    let knight = spawn_unit(&mut s, p0, UnitKind::Knight, Hex::from_offset(4, 4));
    resources::update_supply(&mut s, &mut Vec::new());
    s.turn = 2;
    s.units.get_mut(&knight).unwrap().siege = true;
    resources::update_supply(&mut s, &mut Vec::new());

    let view = crate::view::player_view(&s, p0);
    let kv = view.units.iter().find(|u| u.id == knight).unwrap();
    assert_eq!(
        kv.unsupplied_manufactured, None,
        "covered Knight body must NOT be flagged idle when only its Siege is short"
    );
    assert!(
        kv.unsupplied_siege_steel,
        "idle Siege Steel must be flagged separately"
    );
    assert!(kv.unsupplied_steel);

    // Transfer Siege Steel between two Spearmen: RemoveSiege(A), UpgradeSiege(B) succeeds; reverse fails.
    s.units.remove(&knight);
    let a = spawn_unit(&mut s, p0, UnitKind::Spearman, Hex::from_offset(4, 4));
    let b = spawn_unit(&mut s, p0, UnitKind::Spearman, Hex::from_offset(4, 5));
    s.units.get_mut(&a).unwrap().siege = true;
    resources::update_supply(&mut s, &mut Vec::new());
    let transfer = vec![
        crate::orders::Order::RemoveSiege { unit: a },
        crate::orders::Order::UpgradeSiege { unit: b },
    ];
    assert!(crate::rules::validate_orders(&s, p0, &transfer).is_empty());
    let reverse = vec![
        crate::orders::Order::UpgradeSiege { unit: b },
        crate::orders::Order::RemoveSiege { unit: a },
    ];
    assert!(!crate::rules::validate_orders(&s, p0, &reverse).is_empty());
}

#[test]
fn processors_need_spare_delivered_inputs_at_start_and_purchase() {
    let mut setup = make_industry_setup(9101, 20, 20, 2);
    setup.deals = true;
    setup.players[0].faction = Faction::Germany;
    setup.players[1].faction = Faction::Rome;
    let mut s = blank_game(&setup, Map::new(20, 20, Terrain::Grassland));
    let (owner, seller) = (PlayerId(0), PlayerId(1));
    let (city, other) = (CityId(1), CityId(2));
    for p in &mut s.players {
        p.techs = TechId::ALL.into_iter().collect();
        p.techs.remove(&TechId::NuclearFission);
    }
    for (id, player, col) in [(city, owner, 3), (other, seller, 7)] {
        s.cities.insert(
            id,
            bare_city(id.0, player, Hex::from_offset(col, 4), true, 8),
        );
        claim_ring(&mut s, id);
    }
    crate::roads::connect(&mut s.map, s.cities[&city].pos, &[s.cities[&other].pos]);
    let d = s.diplomacy.as_mut().unwrap();
    d.meet(TeamId(0), TeamId(1));
    for r in &mut d.relations {
        r.state = crate::diplomacy::RelationState::Peace;
    }
    for (x, y, r) in [
        (3, 5, Resource::Iron),
        (2, 4, Resource::Coal),
        (4, 4, Resource::Silicon),
    ] {
        put_deposit(&mut s, owner, city, Hex::from_offset(x, y), r);
    }
    for b in [
        BuildingKind::Workshop,
        BuildingKind::Forge,
        BuildingKind::Factory,
    ] {
        economy::install_building(s.cities.get_mut(&city).unwrap(), b);
    }
    let works = ProductionItem::Building {
        building: BuildingKind::MunitionsWorks,
    };
    let fab = ProductionItem::Building {
        building: BuildingKind::ChipFab,
    };
    let check = |s: &GameState, item, allowed| {
        assert_eq!(
            resources::start_blocker(s, &s.cities[&city], item).is_none(),
            allowed,
            "start {item:?}"
        );
        assert_eq!(
            resources::buy_blocker(s, &s.cities[&city], item).is_none(),
            allowed,
            "buy {item:?}"
        );
    };
    check(&s, works, false);
    check(&s, fab, false);
    for (x, resource) in [(7, Resource::Niter), (6, Resource::Oil)] {
        put_deposit(&mut s, seller, other, Hex::from_offset(x, 5), resource);
        s.diplomacy
            .as_mut()
            .unwrap()
            .resource_deals
            .push(crate::diplomacy::ActiveResourceDeal {
                from: seller,
                to: owner,
                resource,
                amount: 1,
                turns_left: 6,
            });
    }
    resources::update_supply(&mut s, &mut Vec::new());
    check(&s, works, true);
    check(&s, fab, false);
    s.player_mut(owner).techs.insert(TechId::NuclearFission);
    check(&s, fab, true);
    let second = CityId(3);
    s.cities.insert(
        second,
        bare_city(3, owner, Hex::from_offset(3, 10), false, 8),
    );
    for item in [works, fab] {
        s.cities.get_mut(&second).unwrap().producing = Some(item);
        check(&s, item, false);
        assert!(resources::buy_blocker(&s, &s.cities[&second], item).is_none());
    }
    s.cities.get_mut(&second).unwrap().producing = None;
    s.cities.get_mut(&city).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::FertilizerWorks,
    });
    assert!(resources::start_blocker(&s, &s.cities[&city], works).is_none());
    assert!(resources::buy_blocker(&s, &s.cities[&city], works).is_some());
    s.cities.get_mut(&city).unwrap().producing = Some(fab);
    s.diplomacy.as_mut().unwrap().resource_deals.clear();
    assert!(resources::buy_blocker(&s, &s.cities[&city], fab).is_some());
}

#[test]
fn atomic_lease_renewal_and_five_turn_expiry_warning_in_industry() {
    let mut setup = make_industry_setup(9101, 20, 20, 2);
    setup.deals = true;
    setup.players[0].faction = Faction::Germany;
    setup.players[1].faction = Faction::Rome;
    let mut s = blank_game(&setup, Map::new(20, 20, Terrain::Grassland));
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    for p in &mut s.players {
        p.techs = TechId::ALL.into_iter().collect();
        p.gold = 1000;
    }
    let c0 = CityId(1);
    let c1 = CityId(2);
    s.cities
        .insert(c0, bare_city(1, p0, Hex::from_offset(3, 4), true, 8));
    s.cities
        .insert(c1, bare_city(2, p1, Hex::from_offset(7, 4), true, 8));
    s.next_city_id = 3;
    claim_ring(&mut s, c0);
    claim_ring(&mut s, c1);
    // Connect both cities by road (East = dir 0, West = dir 3, NODE = 1 << 6) and give direct sight.
    s.map.roaded = true;
    for col in 3..7 {
        let a = Hex::from_offset(col, 4);
        let b = Hex::from_offset(col + 1, 4);
        s.map.get_mut(a).unwrap().road |= (1 << 6) | (1 << 0);
        s.map.get_mut(b).unwrap().road |= (1 << 6) | (1 << 3);
    }
    spawn_unit(&mut s, p0, UnitKind::Scout, Hex::from_offset(6, 3));
    spawn_unit(&mut s, p1, UnitKind::Scout, Hex::from_offset(4, 3));
    s.cities.get_mut(&c0).unwrap().buildings = [
        BuildingKind::Workshop,
        BuildingKind::Forge,
        BuildingKind::Factory,
    ]
    .into_iter()
    .collect();
    // P0 has Iron for Forge -> Steel, zero domestic Oil, and 1 Tank demanding 1 Machines (1 Oil).
    put_deposit(&mut s, p0, c0, Hex::from_offset(3, 5), Resource::Iron);
    spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(3, 3));

    // P1 (Rome) has 1 unimproved Oil deposit (3 Oil in Industry) and leases all 3 Oil to P0 with 6 turns left.
    put_deposit(&mut s, p1, c1, Hex::from_offset(7, 5), Resource::Oil);

    let d = s.diplomacy.as_mut().unwrap();
    d.meet(TeamId(0), TeamId(1));
    d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
        from: p1,
        to: p0,
        resource: Resource::Oil,
        amount: 3,
        turns_left: 6,
    });
    resources::update_supply(&mut s, &mut Vec::new());
    crate::visibility::update_explored(&mut s);
    let v1_before = player_view(&s, p1);

    // 1. Advancing one turn decrements turns_left 6 -> 5 and emits team-private ResourceLeaseExpiring.
    let (s, events) = resolve_turn(&s, &BTreeMap::new());
    assert!(
        events.iter().any(|e| matches!(
            e,
            crate::Event::ResourceLeaseExpiring {
                player,
                from,
                resource: Resource::Oil,
                amount: 3,
                turns_left: 5,
            } if *player == p0 && *from == p1
        )),
        "expected ResourceLeaseExpiring at 5 turns left, got {events:?}"
    );
    // Verify team-privacy: P1 must NOT see P0's private ResourceLeaseExpiring event.
    let v1_after = player_view(&s, p1);
    let vis_p1 = crate::event_visibility::visible_events(&events, &v1_before, &v1_after);
    assert!(
        !vis_p1.iter().any(|ve| matches!(
            ve,
            crate::event_visibility::VisibleEvent::Complete(
                crate::Event::ResourceLeaseExpiring { .. }
            )
        )),
        "ResourceLeaseExpiring must be strictly team-private"
    );

    // 2. Rome has 0 ordinary exportable_spare Oil, yet renewable_exportable_spare for P0 is 3!
    assert_eq!(resources::exportable_spare(&s, p1, Resource::Oil), 0);
    assert_eq!(
        resources::renewable_exportable_spare(&s, p1, p0, Resource::Oil, None),
        3
    );
    let v0 = player_view(&s, p0);
    assert_eq!(
        v0.diplomacy
            .renewable_import_spare
            .get(&p1)
            .and_then(|m| m.get(&Resource::Oil)),
        Some(&3)
    );
    let v1 = player_view(&s, p1);
    assert_eq!(
        v1.diplomacy
            .renewable_export_credit
            .get(&p0)
            .and_then(|m| m.get(&Resource::Oil)),
        Some(&3)
    );

    // 3. P0 proposes renewing 3 Oil for 150 Gold (allowed even though Rome's ordinary spare is 0!).
    let propose = crate::orders::Order::ProposeTreaty {
        to: TeamId(1),
        kind: crate::diplomacy::TreatyKind::Trade,
        gold: 150,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: vec![crate::diplomacy::ResourceTerm {
            resource: Resource::Oil,
            amount: -3,
        }],
    };
    let prop_errs = crate::rules::validate_orders(&s, p0, std::slice::from_ref(&propose));
    assert!(
        prop_errs.is_empty(),
        "renewal proposal must validate cleanly despite 0 ordinary seller spare: {prop_errs:?}"
    );
    let mut o1 = BTreeMap::new();
    o1.insert(p0, vec![propose]);
    let (s, _) = resolve_turn(&s, &o1);
    let prop_id = s.diplomacy.as_ref().unwrap().proposals[0].id;

    // 4. Rome accepts the renewal; atomic replacement swaps the expiring 3 Oil lease for a fresh 30-turn lease.
    let accept = crate::orders::Order::RespondToProposal {
        proposal: prop_id,
        accept: true,
        explanation: None,
    };
    let acc_errs = crate::rules::validate_orders(&s, p1, std::slice::from_ref(&accept));
    assert!(
        acc_errs.is_empty(),
        "seller acceptance of atomic renewal must validate cleanly: {acc_errs:?}"
    );
    let mut o2 = BTreeMap::new();
    o2.insert(p1, vec![accept]);
    let (s, _) = resolve_turn(&s, &o2);
    let deals = &s.diplomacy.as_ref().unwrap().resource_deals;
    assert_eq!(
        deals.len(),
        1,
        "expiring lease must be replaced, not doubled: {deals:?}"
    );
    assert_eq!(deals[0].amount, 3);
    assert_eq!(deals[0].turns_left, crate::diplomacy::RESOURCE_DEAL_TURNS);
    assert_eq!(resources::supplied(&s, p0, Resource::Oil), 3);
}

#[test]
fn ordinary_spare_funds_extra_purchase_and_six_to_five_boundary_never_replaces() {
    let mut setup = make_industry_setup(9102, 20, 20, 2);
    setup.deals = true;
    setup.players[0].faction = Faction::Germany;
    setup.players[1].faction = Faction::Rome;
    let mut base = blank_game(&setup, Map::new(20, 20, Terrain::Grassland));
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    for p in &mut base.players {
        p.techs = TechId::ALL.into_iter().collect();
        p.gold = 1000;
    }
    let c0 = CityId(1);
    let c1 = CityId(2);
    base.cities
        .insert(c0, bare_city(1, p0, Hex::from_offset(3, 4), true, 8));
    base.cities
        .insert(c1, bare_city(2, p1, Hex::from_offset(7, 4), true, 8));
    base.next_city_id = 3;
    claim_ring(&mut base, c0);
    claim_ring(&mut base, c1);
    base.map.roaded = true;
    for col in 3..7 {
        let a = Hex::from_offset(col, 4);
        let b = Hex::from_offset(col + 1, 4);
        base.map.get_mut(a).unwrap().road |= (1 << 6) | (1 << 0);
        base.map.get_mut(b).unwrap().road |= (1 << 6) | (1 << 3);
    }
    spawn_unit(&mut base, p0, UnitKind::Scout, Hex::from_offset(6, 3));
    spawn_unit(&mut base, p1, UnitKind::Scout, Hex::from_offset(4, 3));
    // Rome has 1 Oil deposit (= 3 Oil in Industry with all techs) -> plenty of ordinary spare!
    put_deposit(&mut base, p1, c1, Hex::from_offset(7, 5), Resource::Oil);
    base.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(1));
    crate::visibility::update_explored(&mut base);

    // Case A (Opus #1): Lease at 5 turns left, seller has 2 ordinary spare. Buying 1 more must
    // fund from ordinary spare first (supply goes 1 -> 2, leaving the expiring lease intact).
    let mut s_spare = base.clone();
    s_spare
        .diplomacy
        .as_mut()
        .unwrap()
        .resource_deals
        .push(crate::diplomacy::ActiveResourceDeal {
            from: p1,
            to: p0,
            resource: Resource::Oil,
            amount: 1,
            turns_left: 5,
        });
    resources::update_supply(&mut s_spare, &mut Vec::new());
    let prop_order = crate::orders::Order::ProposeTreaty {
        to: TeamId(1),
        kind: crate::diplomacy::TreatyKind::Trade,
        gold: 150,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: vec![crate::diplomacy::ResourceTerm {
            resource: Resource::Oil,
            amount: -1,
        }],
    };
    let mut o1 = BTreeMap::new();
    o1.insert(p0, vec![prop_order.clone()]);
    let (s_spare, _) = resolve_turn(&s_spare, &o1);
    let pid = s_spare.diplomacy.as_ref().unwrap().proposals[0].id;
    let mut o2 = BTreeMap::new();
    o2.insert(
        p1,
        vec![crate::orders::Order::RespondToProposal {
            proposal: pid,
            accept: true,
            explanation: None,
        }],
    );
    let (s_spare, _) = resolve_turn(&s_spare, &o2);
    let deals = &s_spare.diplomacy.as_ref().unwrap().resource_deals;
    assert_eq!(
        deals.len(),
        2,
        "buying extra Oil when seller has ordinary spare must keep expiring lease: {deals:?}"
    );
    assert_eq!(resources::supplied(&s_spare, p0, Resource::Oil), 2);

    // Case B (Astra #1): Lease starts at 7 -> 6 when accepted, ticking 6 -> 5 at the resolution
    // boundary. Neither party saw a renewable lease, so resolution must keep 1x5 AND add 1x30.
    let mut s_bdy = base.clone();
    s_bdy
        .diplomacy
        .as_mut()
        .unwrap()
        .resource_deals
        .push(crate::diplomacy::ActiveResourceDeal {
            from: p1,
            to: p0,
            resource: Resource::Oil,
            amount: 1,
            turns_left: 7,
        });
    resources::update_supply(&mut s_bdy, &mut Vec::new());
    let mut ob1 = BTreeMap::new();
    ob1.insert(p0, vec![prop_order]);
    let (s_bdy, _) = resolve_turn(&s_bdy, &ob1);
    assert_eq!(
        s_bdy.diplomacy.as_ref().unwrap().resource_deals[0].turns_left,
        6
    );
    let pid2 = s_bdy.diplomacy.as_ref().unwrap().proposals[0].id;
    let mut ob2 = BTreeMap::new();
    ob2.insert(
        p1,
        vec![crate::orders::Order::RespondToProposal {
            proposal: pid2,
            accept: true,
            explanation: None,
        }],
    );
    let (s_bdy, _) = resolve_turn(&s_bdy, &ob2);
    let deals_bdy = &s_bdy.diplomacy.as_ref().unwrap().resource_deals;
    assert_eq!(
        deals_bdy.len(),
        2,
        "6 -> 5 boundary lease must never be consumed: {deals_bdy:?}"
    );
    assert!(deals_bdy.iter().any(|d| d.turns_left == 5 && d.amount == 1));
    assert!(
        deals_bdy
            .iter()
            .any(|d| d.turns_left == crate::diplomacy::RESOURCE_DEAL_TURNS && d.amount == 1)
    );
}

#[test]
fn expiring_lease_warnings_ignore_undelivered_and_catch_multi_lease_shortage() {
    let mut setup = make_industry_setup(9103, 20, 20, 3);
    setup.deals = true;
    let mut base = blank_game(&setup, Map::new(20, 20, Terrain::Grassland));
    let (p0, p1, p2) = (PlayerId(0), PlayerId(1), PlayerId(2));
    for p in &mut base.players {
        p.techs = TechId::ALL.into_iter().collect();
    }
    let (c0, c1, c2) = (CityId(1), CityId(2), CityId(3));
    base.cities
        .insert(c0, bare_city(1, p0, Hex::from_offset(3, 4), true, 8));
    base.cities
        .insert(c1, bare_city(2, p1, Hex::from_offset(7, 4), true, 8));
    base.cities
        .insert(c2, bare_city(3, p2, Hex::from_offset(11, 4), true, 8));
    base.next_city_id = 4;
    claim_ring(&mut base, c0);
    claim_ring(&mut base, c1);
    claim_ring(&mut base, c2);
    base.map.roaded = true;
    for col in 3..11 {
        let a = Hex::from_offset(col, 4);
        let b = Hex::from_offset(col + 1, 4);
        base.map.get_mut(a).unwrap().road |= (1 << 6) | (1 << 0);
        base.map.get_mut(b).unwrap().road |= (1 << 6) | (1 << 3);
    }
    base.cities.get_mut(&c0).unwrap().buildings = [
        BuildingKind::Workshop,
        BuildingKind::Forge,
        BuildingKind::Factory,
    ]
    .into_iter()
    .collect();
    put_deposit(&mut base, p0, c0, Hex::from_offset(3, 5), Resource::Iron);
    base.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(1));
    base.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(2));

    // Case A (Astra #2): Buyer has 3 domestic Oil + 1 Tank, seller has 0 deposits (non-delivering
    // 3-Oil contract at 6 turns). Advancing must NOT emit a false shortage warning.
    let mut s_empty = base.clone();
    put_deposit(&mut s_empty, p0, c0, Hex::from_offset(4, 5), Resource::Oil);
    spawn_unit(&mut s_empty, p0, UnitKind::Tank, Hex::from_offset(3, 3));
    s_empty
        .diplomacy
        .as_mut()
        .unwrap()
        .resource_deals
        .push(crate::diplomacy::ActiveResourceDeal {
            from: p1,
            to: p0,
            resource: Resource::Oil,
            amount: 3,
            turns_left: 6,
        });
    resources::update_supply(&mut s_empty, &mut Vec::new());
    let (_, ev_empty) = resolve_turn(&s_empty, &BTreeMap::new());
    assert!(
        !ev_empty
            .iter()
            .any(|e| matches!(e, crate::Event::ResourceLeaseExpiring { .. })),
        "non-delivering lease must not emit false expiry warning: {ev_empty:?}"
    );

    // Case B (Opus #3): Demand 2 Oil, zero domestic Oil, two delivering 2-Oil leases at 7 and 9
    // turns left. When the second lease reaches 5 turns left (first is at 3), letting both lapse
    // leaves 0 < 2, so ResourceLeaseExpiring MUST fire!
    let mut s_multi = base.clone();
    let c0b = CityId(4);
    s_multi
        .cities
        .insert(c0b, bare_city(4, p0, Hex::from_offset(3, 8), false, 8));
    s_multi.next_city_id = 5;
    claim_ring(&mut s_multi, c0b);
    s_multi.cities.get_mut(&c0b).unwrap().buildings = [
        BuildingKind::Workshop,
        BuildingKind::Forge,
        BuildingKind::Factory,
    ]
    .into_iter()
    .collect();
    put_deposit(
        &mut s_multi,
        p0,
        c0b,
        Hex::from_offset(3, 9),
        Resource::Iron,
    );
    put_deposit(&mut s_multi, p1, c1, Hex::from_offset(7, 5), Resource::Oil);
    put_deposit(&mut s_multi, p2, c2, Hex::from_offset(11, 5), Resource::Oil);
    spawn_unit(&mut s_multi, p0, UnitKind::Tank, Hex::from_offset(3, 3));
    spawn_unit(&mut s_multi, p0, UnitKind::Tank, Hex::from_offset(3, 7));
    {
        let d = s_multi.diplomacy.as_mut().unwrap();
        d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
            from: p1,
            to: p0,
            resource: Resource::Oil,
            amount: 2,
            turns_left: 7,
        });
        d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
            from: p2,
            to: p0,
            resource: Resource::Oil,
            amount: 2,
            turns_left: 9,
        });
    }
    resources::update_supply(&mut s_multi, &mut Vec::new());
    let mut saw_warning = false;
    let mut cur = s_multi;
    for _ in 0..4 {
        let (next, evs) = resolve_turn(&cur, &BTreeMap::new());
        if evs.iter().any(|e| {
            matches!(
                e,
                crate::Event::ResourceLeaseExpiring {
                    player,
                    resource: Resource::Oil,
                    turns_left: 5,
                    ..
                } if *player == p0
            )
        }) {
            saw_warning = true;
        }
        cur = next;
    }
    assert!(
        saw_warning,
        "staggered leases expiring within the 5-turn window must warn before shortage hits"
    );
}

#[test]
fn concurrent_renewable_and_ordinary_acceptances_both_succeed_in_either_buyer_order() {
    for swap_buyers in [false, true] {
        let mut setup = make_industry_setup(9104 + u64::from(swap_buyers), 20, 20, 3);
        setup.deals = true;
        setup.players[0].faction = Faction::Germany;
        setup.players[1].faction = Faction::Rome;
        setup.players[2].faction = Faction::Athens;
        let mut s = blank_game(&setup, Map::new(20, 20, Terrain::Grassland));
        let (seller, renew_buyer, new_buyer) = if swap_buyers {
            (PlayerId(1), PlayerId(2), PlayerId(0))
        } else {
            (PlayerId(1), PlayerId(0), PlayerId(2))
        };
        let (renew_team, new_team) = (s.team_of(renew_buyer), s.team_of(new_buyer));
        for p in &mut s.players {
            p.techs = TechId::ALL.into_iter().collect();
            p.gold = 1000;
        }
        let (c0, c1, c2) = (CityId(1), CityId(2), CityId(3));
        s.cities.insert(
            c0,
            bare_city(1, PlayerId(0), Hex::from_offset(3, 4), true, 8),
        );
        s.cities.insert(
            c1,
            bare_city(2, PlayerId(1), Hex::from_offset(7, 4), true, 8),
        );
        s.cities.insert(
            c2,
            bare_city(3, PlayerId(2), Hex::from_offset(11, 4), true, 8),
        );
        s.next_city_id = 4;
        claim_ring(&mut s, c0);
        claim_ring(&mut s, c1);
        claim_ring(&mut s, c2);
        s.map.roaded = true;
        for col in 3..11 {
            let a = Hex::from_offset(col, 4);
            let b = Hex::from_offset(col + 1, 4);
            s.map.get_mut(a).unwrap().road |= (1 << 6) | (1 << 0);
            s.map.get_mut(b).unwrap().road |= (1 << 6) | (1 << 3);
        }
        spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, Hex::from_offset(6, 3));
        spawn_unit(&mut s, PlayerId(1), UnitKind::Scout, Hex::from_offset(4, 3));
        spawn_unit(
            &mut s,
            PlayerId(1),
            UnitKind::Scout,
            Hex::from_offset(10, 3),
        );
        spawn_unit(&mut s, PlayerId(2), UnitKind::Scout, Hex::from_offset(8, 3));
        // Seller (Rome) has 3 Oil total and an existing 2-Oil expiring lease (turns_left = 5)
        // to `renew_buyer`, leaving 1 ordinary spare Oil for `new_buyer`.
        put_deposit(&mut s, seller, c1, Hex::from_offset(7, 5), Resource::Oil);
        {
            let d = s.diplomacy.as_mut().unwrap();
            d.meet(TeamId(0), TeamId(1));
            d.meet(TeamId(1), TeamId(2));
            d.meet(TeamId(0), TeamId(2));
            d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
                from: seller,
                to: renew_buyer,
                resource: Resource::Oil,
                amount: 2,
                turns_left: 5,
            });
        }
        resources::update_supply(&mut s, &mut Vec::new());
        crate::visibility::update_explored(&mut s);

        let mut o1 = BTreeMap::new();
        o1.insert(
            renew_buyer,
            vec![crate::orders::Order::ProposeTreaty {
                to: TeamId(1),
                kind: crate::diplomacy::TreatyKind::Trade,
                gold: 150,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![crate::diplomacy::ResourceTerm {
                    resource: Resource::Oil,
                    amount: -2,
                }],
            }],
        );
        o1.insert(
            new_buyer,
            vec![crate::orders::Order::ProposeTreaty {
                to: TeamId(1),
                kind: crate::diplomacy::TreatyKind::Trade,
                gold: 150,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![crate::diplomacy::ResourceTerm {
                    resource: Resource::Oil,
                    amount: -1,
                }],
            }],
        );
        let (s, _) = resolve_turn(&s, &o1);
        let proposals = &s.diplomacy.as_ref().unwrap().proposals;
        let pid_renew = proposals.iter().find(|p| p.from == renew_team).unwrap().id;
        let pid_new = proposals.iter().find(|p| p.from == new_team).unwrap().id;
        let accepts = vec![
            crate::orders::Order::RespondToProposal {
                proposal: pid_renew,
                accept: true,
                explanation: None,
            },
            crate::orders::Order::RespondToProposal {
                proposal: pid_new,
                accept: true,
                explanation: None,
            },
        ];
        assert!(
            crate::rules::validate_orders(&s, seller, &accepts).is_empty(),
            "both concurrent accepts must validate (swap_buyers={swap_buyers})"
        );
        let mut o2 = BTreeMap::new();
        o2.insert(seller, accepts);
        let (s, events) = resolve_turn(&s, &o2);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, crate::Event::ProposalInvalidated { .. })),
            "neither validated concurrent accept may be invalidated (swap_buyers={swap_buyers}): {events:?}"
        );
        assert_eq!(resources::supplied(&s, renew_buyer, Resource::Oil), 2);
        assert_eq!(resources::supplied(&s, new_buyer, Resource::Oil), 1);
    }
}

#[test]
fn failed_concurrent_purchase_never_trims_renewing_buyers_expiring_lease_in_either_order() {
    for (swap_buyers, fail_by_war) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut setup = make_industry_setup(9124, 20, 20, 3);
        setup.deals = true;
        setup.players[0].faction = Faction::Germany;
        setup.players[1].faction = Faction::Rome;
        setup.players[2].faction = Faction::Athens;
        let mut s = blank_game(&setup, Map::new(20, 20, Terrain::Grassland));
        let (seller, renew_buyer, new_buyer) = if swap_buyers {
            (PlayerId(1), PlayerId(2), PlayerId(0))
        } else {
            (PlayerId(1), PlayerId(0), PlayerId(2))
        };
        let (renew_team, new_team) = (s.team_of(renew_buyer), s.team_of(new_buyer));
        for p in &mut s.players {
            p.techs = TechId::ALL.into_iter().collect();
            p.gold = 1000;
        }
        let (c0, c1, c2) = (CityId(1), CityId(2), CityId(3));
        s.cities.insert(
            c0,
            bare_city(1, PlayerId(0), Hex::from_offset(3, 4), true, 8),
        );
        s.cities.insert(
            c1,
            bare_city(2, PlayerId(1), Hex::from_offset(7, 4), true, 8),
        );
        s.cities.insert(
            c2,
            bare_city(3, PlayerId(2), Hex::from_offset(11, 4), true, 8),
        );
        s.next_city_id = 4;
        claim_ring(&mut s, c0);
        claim_ring(&mut s, c1);
        claim_ring(&mut s, c2);
        s.map.roaded = true;
        for col in 3..11 {
            let a = Hex::from_offset(col, 4);
            let b = Hex::from_offset(col + 1, 4);
            s.map.get_mut(a).unwrap().road |= (1 << 6) | (1 << 0);
            s.map.get_mut(b).unwrap().road |= (1 << 6) | (1 << 3);
        }
        spawn_unit(&mut s, PlayerId(0), UnitKind::Scout, Hex::from_offset(6, 3));
        spawn_unit(&mut s, PlayerId(1), UnitKind::Scout, Hex::from_offset(4, 3));
        spawn_unit(
            &mut s,
            PlayerId(1),
            UnitKind::Scout,
            Hex::from_offset(10, 3),
        );
        spawn_unit(&mut s, PlayerId(2), UnitKind::Scout, Hex::from_offset(8, 3));
        // Seller (Rome) has 3 Oil total: 2 leased to `renew_buyer` (turns_left = 5) and 1 spare.
        put_deposit(&mut s, seller, c1, Hex::from_offset(7, 5), Resource::Oil);
        {
            let d = s.diplomacy.as_mut().unwrap();
            d.meet(TeamId(0), TeamId(1));
            d.meet(TeamId(1), TeamId(2));
            d.meet(TeamId(0), TeamId(2));
            d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
                from: seller,
                to: renew_buyer,
                resource: Resource::Oil,
                amount: 2,
                turns_left: 5,
            });
        }
        resources::update_supply(&mut s, &mut Vec::new());
        crate::visibility::update_explored(&mut s);

        let mut o1 = BTreeMap::new();
        o1.insert(
            renew_buyer,
            vec![crate::orders::Order::ProposeTreaty {
                to: TeamId(1),
                kind: crate::diplomacy::TreatyKind::Trade,
                gold: 150,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![crate::diplomacy::ResourceTerm {
                    resource: Resource::Oil,
                    amount: -2,
                }],
            }],
        );
        o1.insert(
            new_buyer,
            vec![crate::orders::Order::ProposeTreaty {
                to: TeamId(1),
                kind: crate::diplomacy::TreatyKind::Trade,
                gold: 150,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![crate::diplomacy::ResourceTerm {
                    resource: Resource::Oil,
                    amount: -1,
                }],
            }],
        );
        let (mut s, _) = resolve_turn(&s, &o1);
        if !fail_by_war {
            s.player_mut(new_buyer).gold = 0;
        }
        let proposals = &s.diplomacy.as_ref().unwrap().proposals;
        let pid_renew = proposals.iter().find(|p| p.from == renew_team).unwrap().id;
        let pid_new = proposals.iter().find(|p| p.from == new_team).unwrap().id;
        let accepts = vec![
            crate::orders::Order::RespondToProposal {
                proposal: pid_renew,
                accept: true,
                explanation: None,
            },
            crate::orders::Order::RespondToProposal {
                proposal: pid_new,
                accept: true,
                explanation: None,
            },
        ];
        assert!(
            crate::rules::validate_orders(&s, seller, &accepts).is_empty(),
            "both accepts validate before boundary failure (swap_buyers={swap_buyers}, fail_by_war={fail_by_war})"
        );
        let mut o2 = BTreeMap::new();
        o2.insert(seller, accepts);
        if fail_by_war {
            o2.insert(
                new_buyer,
                vec![crate::orders::Order::DeclareWar {
                    against: TeamId(1),
                    breach: false,
                }],
            );
        }
        let (s, events) = resolve_turn(&s, &o2);
        assert!(
            events.iter().any(|e| matches!(
                e,
                crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_new
            )),
            "failed concurrent purchase must be invalidated (swap_buyers={swap_buyers}, fail_by_war={fail_by_war}): {events:?}"
        );
        assert_eq!(
            resources::supplied(&s, new_buyer, Resource::Oil),
            0,
            "failed buyer must get 0 Oil (swap_buyers={swap_buyers}, fail_by_war={fail_by_war})"
        );
        assert_eq!(
            resources::supplied(&s, renew_buyer, Resource::Oil),
            3,
            "renewing buyer must keep 1 spare + 2 new = 3 Oil regardless of order when other deal fails (swap_buyers={swap_buyers}, fail_by_war={fail_by_war})"
        );
    }
}

#[test]
fn reclaim_rolls_back_intervening_export_in_both_orders() {
    for swap_last_two in [false, true] {
        let mut setup = make_industry_setup(9125, 24, 20, 4);
        setup.deals = true;
        setup.players[0].faction = Faction::Egypt;
        setup.players[1].faction = Faction::Athens;
        setup.players[2].faction = Faction::Sparta;
        setup.players[3].faction = Faction::Rome;
        let mut s = blank_game(&setup, Map::new(24, 20, Terrain::Grassland));
        // B = PlayerId(0) (buyer from A and supplier to C), A = PlayerId(3) (supplier to B and D).
        // Swapping C and D swaps the proposal ID order of B->C and A->D.
        let (b, a) = (PlayerId(0), PlayerId(3));
        let (c, d_buyer) = if swap_last_two {
            (PlayerId(2), PlayerId(1))
        } else {
            (PlayerId(1), PlayerId(2))
        };
        let (team_a, team_b, team_c, team_d) =
            (s.team_of(a), s.team_of(b), s.team_of(c), s.team_of(d_buyer));
        for p in &mut s.players {
            p.techs = TechId::ALL.into_iter().collect();
            p.gold = 2000;
        }
        let c0 = CityId(1);
        let c1 = CityId(2);
        let c2 = CityId(3);
        let c3 = CityId(4);
        s.cities.insert(
            c0,
            bare_city(1, PlayerId(0), Hex::from_offset(3, 4), true, 8),
        );
        s.cities.insert(
            c1,
            bare_city(2, PlayerId(1), Hex::from_offset(7, 4), true, 8),
        );
        s.cities.insert(
            c2,
            bare_city(3, PlayerId(2), Hex::from_offset(11, 4), true, 8),
        );
        s.cities.insert(
            c3,
            bare_city(4, PlayerId(3), Hex::from_offset(15, 4), true, 8),
        );
        s.next_city_id = 5;
        for cid in [c0, c1, c2, c3] {
            claim_ring(&mut s, cid);
        }
        s.map.roaded = true;
        for col in 3..15 {
            let h1 = Hex::from_offset(col, 4);
            let h2 = Hex::from_offset(col + 1, 4);
            s.map.get_mut(h1).unwrap().road |= (1 << 6) | (1 << 0);
            s.map.get_mut(h2).unwrap().road |= (1 << 6) | (1 << 3);
        }
        // B has 3 Iron + 3 Factories (extra cities) or 3 Oil demand via 3 Tanks + 3 Factories.
        // Simpler: B has 3 cities with Forge+Factory, 3 Iron, 1 Oil deposit (= 3 Oil), and 3 Tanks.
        let b2 = CityId(5);
        let b3 = CityId(6);
        s.cities
            .insert(b2, bare_city(5, b, Hex::from_offset(3, 8), false, 8));
        s.cities
            .insert(b3, bare_city(6, b, Hex::from_offset(3, 12), false, 8));
        s.next_city_id = 7;
        claim_ring(&mut s, b2);
        claim_ring(&mut s, b3);
        for cid in [c0, b2, b3] {
            s.cities.get_mut(&cid).unwrap().buildings = [
                BuildingKind::Workshop,
                BuildingKind::Forge,
                BuildingKind::Factory,
            ]
            .into_iter()
            .collect();
        }
        put_deposit(&mut s, b, c0, Hex::from_offset(2, 4), Resource::Iron);
        put_deposit(&mut s, b, b2, Hex::from_offset(2, 8), Resource::Iron);
        put_deposit(&mut s, b, b3, Hex::from_offset(2, 12), Resource::Iron);
        put_deposit(&mut s, b, c0, Hex::from_offset(3, 5), Resource::Oil);
        for row in [3, 7, 11] {
            spawn_unit(&mut s, b, UnitKind::Tank, Hex::from_offset(2, row));
        }
        // A has 1 Oil deposit (= 3 Oil) and 0 Oil demand; D has 1 Oil deposit (= 3 Oil) for its expiring 1-Oil lease.
        put_deposit(&mut s, a, c3, Hex::from_offset(15, 5), Resource::Oil);
        let d_city = if d_buyer == PlayerId(1) { c1 } else { c2 };
        let d_hex = if d_buyer == PlayerId(1) {
            Hex::from_offset(7, 5)
        } else {
            Hex::from_offset(11, 5)
        };
        put_deposit(&mut s, d_buyer, d_city, d_hex, Resource::Oil);
        // Place Scouts along the road corridor (distinct hexes, distance 1 from row 4) so all four empires see the full road network.
        for pid in [PlayerId(0), PlayerId(1), PlayerId(2), PlayerId(3)] {
            let row = if pid.0 < 2 { 3 } else { 5 };
            let col_off = (pid.0 % 2) as i32;
            for base_col in [3, 6, 9, 12, 14] {
                spawn_unit(
                    &mut s,
                    pid,
                    UnitKind::Scout,
                    Hex::from_offset(base_col + col_off, row),
                );
            }
        }
        {
            let d = s.diplomacy.as_mut().unwrap();
            for ti in 0..4u8 {
                for tj in (ti + 1)..4u8 {
                    d.meet(TeamId(ti), TeamId(tj));
                }
            }
            // Before proposal turn: A leases 2 Oil to B (5 turns left -> 4 at acceptance planning),
            // D leases 1 Oil to B (2 turns left -> 1 at acceptance planning, expires at accept boundary).
            d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
                from: a,
                to: b,
                resource: Resource::Oil,
                amount: 2,
                turns_left: 5,
            });
            d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
                from: d_buyer,
                to: b,
                resource: Resource::Oil,
                amount: 1,
                turns_left: 2,
            });
        }
        resources::update_supply(&mut s, &mut Vec::new());
        crate::visibility::update_explored(&mut s);

        let mut o1 = BTreeMap::new();
        o1.insert(
            b,
            vec![crate::orders::Order::ProposeTreaty {
                to: team_a,
                kind: crate::diplomacy::TreatyKind::Trade,
                gold: 100,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![crate::diplomacy::ResourceTerm {
                    resource: Resource::Oil,
                    amount: -2,
                }],
            }],
        );
        o1.insert(
            c,
            vec![crate::orders::Order::ProposeTreaty {
                to: team_b,
                kind: crate::diplomacy::TreatyKind::Trade,
                gold: 100,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![crate::diplomacy::ResourceTerm {
                    resource: Resource::Oil,
                    amount: -3,
                }],
            }],
        );
        o1.insert(
            d_buyer,
            vec![crate::orders::Order::ProposeTreaty {
                to: team_a,
                kind: crate::diplomacy::TreatyKind::Trade,
                gold: 100,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![crate::diplomacy::ResourceTerm {
                    resource: Resource::Oil,
                    amount: -1,
                }],
            }],
        );
        for (&proposer, ord) in &o1 {
            let errs = crate::rules::validate_orders(&s, proposer, ord);
            assert!(
                errs.is_empty(),
                "proposal turn order for {proposer:?} failed validation (swap_last_two={swap_last_two}): {errs:?}"
            );
        }
        let (s, events1) = resolve_turn(&s, &o1);
        assert_eq!(
            resources::in_use(&s, b, Resource::Oil),
            3,
            "B must have 3 Oil in use from 3 Factories + 3 Tanks"
        );
        assert_eq!(
            resources::exportable_spare(&s, b, Resource::Oil),
            3,
            "B must have 3 exportable Oil at planning time (3 own + 3 imported - 3 used)"
        );
        let proposals = &s.diplomacy.as_ref().unwrap().proposals;
        let pid_ab = proposals
            .iter()
            .find(|p| p.from == team_b && p.to == team_a)
            .unwrap_or_else(|| {
                panic!("missing A->B proposal; proposals={proposals:?} events1={events1:?}")
            })
            .id;
        let pid_bc = proposals
            .iter()
            .find(|p| p.from == team_c && p.to == team_b)
            .unwrap()
            .id;
        let pid_ad = proposals
            .iter()
            .find(|p| p.from == team_d && p.to == team_a)
            .unwrap()
            .id;

        let a_accepts = vec![
            crate::orders::Order::RespondToProposal {
                proposal: pid_ab,
                accept: true,
                explanation: None,
            },
            crate::orders::Order::RespondToProposal {
                proposal: pid_ad,
                accept: true,
                explanation: None,
            },
        ];
        let b_accepts = vec![crate::orders::Order::RespondToProposal {
            proposal: pid_bc,
            accept: true,
            explanation: None,
        }];
        let a_errs = crate::rules::validate_orders(&s, a, &a_accepts);
        assert!(
            a_errs.is_empty(),
            "A accepts B and D must validate (swap_last_two={swap_last_two}): {a_errs:?}"
        );
        let b_errs = crate::rules::validate_orders(&s, b, &b_accepts);
        assert!(
            b_errs.is_empty(),
            "B accepts C must validate (swap_last_two={swap_last_two}): {b_errs:?}"
        );

        let mut o2 = BTreeMap::new();
        o2.insert(a, a_accepts);
        o2.insert(b, b_accepts);
        let (s, events) = resolve_turn(&s, &o2);

        // In BOTH orders: A->B (2 Oil) and A->D (1 Oil) settle, B->C (3 Oil) is invalidated,
        // and B's 3 Tanks remain fully supplied (3 own + 2 imported = 5 >= 3).
        assert!(
            events.iter().any(|e| matches!(
                e,
                crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bc
            )),
            "intervening export B->C must be invalidated when A->D reclaims B's expiring import (swap_last_two={swap_last_two}): {events:?}"
        );
        assert_eq!(
            resources::supplied(&s, c, Resource::Oil),
            0,
            "C must receive 0 Oil (swap_last_two={swap_last_two})"
        );
        assert_eq!(
            resources::supplied(&s, d_buyer, Resource::Oil),
            4,
            "D keeps 3 own + 1 from A = 4 Oil (swap_last_two={swap_last_two})"
        );
        assert_eq!(
            resources::supplied(&s, b, Resource::Oil),
            5,
            "B keeps 3 own + 2 from A = 5 Oil covering all 3 Tanks (swap_last_two={swap_last_two})"
        );
        assert!(
            s.units
                .values()
                .filter(|u| u.owner == b && u.kind == UnitKind::Tank)
                .all(|u| !resources::unit_is_unsupplied(&s, u)),
            "all 3 of B's Tanks must remain supplied (swap_last_two={swap_last_two})"
        );
    }
}

#[test]
fn reclaim_rollback_preserves_valid_renewal_in_both_orders() {
    for d_first in [false, true] {
        let mut setup = make_industry_setup(9126, 24, 20, 4);
        setup.deals = true;
        setup.players[0].faction = Faction::Egypt;
        setup.players[1].faction = Faction::Athens;
        setup.players[2].faction = Faction::Sparta;
        setup.players[3].faction = Faction::Rome;
        let mut s = blank_game(&setup, Map::new(24, 20, Terrain::Grassland));
        let (b, a) = (PlayerId(0), PlayerId(3));
        let (c, d_buyer) = if d_first {
            (PlayerId(2), PlayerId(1))
        } else {
            (PlayerId(1), PlayerId(2))
        };
        let (team_a, team_b, team_c, team_d) =
            (s.team_of(a), s.team_of(b), s.team_of(c), s.team_of(d_buyer));
        for p in &mut s.players {
            p.techs = TechId::ALL.into_iter().collect();
            p.gold = 2000;
        }
        let (c0, c1, c2, c3) = (CityId(1), CityId(2), CityId(3), CityId(4));
        s.cities.insert(
            c0,
            bare_city(1, PlayerId(0), Hex::from_offset(3, 4), true, 8),
        );
        s.cities.insert(
            c1,
            bare_city(2, PlayerId(1), Hex::from_offset(7, 4), true, 8),
        );
        s.cities.insert(
            c2,
            bare_city(3, PlayerId(2), Hex::from_offset(11, 4), true, 8),
        );
        s.cities.insert(
            c3,
            bare_city(4, PlayerId(3), Hex::from_offset(15, 4), true, 8),
        );
        let (b2, b3) = (CityId(5), CityId(6));
        s.cities
            .insert(b2, bare_city(5, b, Hex::from_offset(3, 8), false, 8));
        s.cities
            .insert(b3, bare_city(6, b, Hex::from_offset(3, 12), false, 8));
        s.next_city_id = 7;
        for cid in [c0, c1, c2, c3, b2, b3] {
            claim_ring(&mut s, cid);
        }
        s.map.roaded = true;
        for col in 3..15 {
            let h1 = Hex::from_offset(col, 4);
            let h2 = Hex::from_offset(col + 1, 4);
            s.map.get_mut(h1).unwrap().road |= (1 << 6) | (1 << 0);
            s.map.get_mut(h2).unwrap().road |= (1 << 6) | (1 << 3);
        }
        for cid in [c0, b2, b3] {
            s.cities.get_mut(&cid).unwrap().buildings = [
                BuildingKind::Workshop,
                BuildingKind::Forge,
                BuildingKind::Factory,
            ]
            .into_iter()
            .collect();
        }
        put_deposit(&mut s, b, c0, Hex::from_offset(2, 4), Resource::Iron);
        put_deposit(&mut s, b, b2, Hex::from_offset(2, 8), Resource::Iron);
        put_deposit(&mut s, b, b3, Hex::from_offset(2, 12), Resource::Iron);
        put_deposit(&mut s, b, c0, Hex::from_offset(3, 5), Resource::Oil);
        for row in [3, 7, 11] {
            spawn_unit(&mut s, b, UnitKind::Tank, Hex::from_offset(2, row));
        }
        put_deposit(&mut s, a, c3, Hex::from_offset(15, 5), Resource::Oil);
        let d_city = if d_buyer == PlayerId(1) { c1 } else { c2 };
        let d_hex = if d_buyer == PlayerId(1) {
            Hex::from_offset(7, 5)
        } else {
            Hex::from_offset(11, 5)
        };
        put_deposit(&mut s, d_buyer, d_city, d_hex, Resource::Oil);
        for pid in [PlayerId(0), PlayerId(1), PlayerId(2), PlayerId(3)] {
            let row = if pid.0 < 2 { 3 } else { 5 };
            let col_off = (pid.0 % 2) as i32;
            for base_col in [3, 6, 9, 12, 14] {
                spawn_unit(
                    &mut s,
                    pid,
                    UnitKind::Scout,
                    Hex::from_offset(base_col + col_off, row),
                );
            }
        }
        {
            let d = s.diplomacy.as_mut().unwrap();
            for ti in 0..4u8 {
                for tj in (ti + 1)..4u8 {
                    d.meet(TeamId(ti), TeamId(tj));
                }
            }
            // A leases 2 Oil to B (5t -> 4t at acceptance); D leases 1 Oil to B (2t -> 1t, expires at accept boundary);
            // B leases 1 Oil to D (5t -> 4t at acceptance, renewed by D).
            d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
                from: a,
                to: b,
                resource: Resource::Oil,
                amount: 2,
                turns_left: 5,
            });
            d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
                from: d_buyer,
                to: b,
                resource: Resource::Oil,
                amount: 1,
                turns_left: 2,
            });
            d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
                from: b,
                to: d_buyer,
                resource: Resource::Oil,
                amount: 1,
                turns_left: 5,
            });
        }
        resources::update_supply(&mut s, &mut Vec::new());
        crate::visibility::update_explored(&mut s);

        let mut o1 = BTreeMap::new();
        o1.insert(
            b,
            vec![crate::orders::Order::ProposeTreaty {
                to: team_a,
                kind: crate::diplomacy::TreatyKind::Trade,
                gold: 100,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![crate::diplomacy::ResourceTerm {
                    resource: Resource::Oil,
                    amount: -2,
                }],
            }],
        );
        o1.insert(
            c,
            vec![crate::orders::Order::ProposeTreaty {
                to: team_b,
                kind: crate::diplomacy::TreatyKind::Trade,
                gold: 100,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![crate::diplomacy::ResourceTerm {
                    resource: Resource::Oil,
                    amount: -2,
                }],
            }],
        );
        // D asks B to renew its 1-Oil lease BEFORE asking A for 1 Oil.
        o1.insert(
            d_buyer,
            vec![
                crate::orders::Order::ProposeTreaty {
                    to: team_b,
                    kind: crate::diplomacy::TreatyKind::Trade,
                    gold: 100,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: vec![crate::diplomacy::ResourceTerm {
                        resource: Resource::Oil,
                        amount: -1,
                    }],
                },
                crate::orders::Order::ProposeTreaty {
                    to: team_a,
                    kind: crate::diplomacy::TreatyKind::Trade,
                    gold: 100,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: vec![crate::diplomacy::ResourceTerm {
                        resource: Resource::Oil,
                        amount: -1,
                    }],
                },
            ],
        );
        for (&proposer, ord) in &o1 {
            let errs = crate::rules::validate_orders(&s, proposer, ord);
            assert!(
                errs.is_empty(),
                "o1 failed for {proposer:?} (d_first={d_first}): {errs:?}"
            );
        }
        let (s, _) = resolve_turn(&s, &o1);
        let proposals = &s.diplomacy.as_ref().unwrap().proposals;
        let pid_ab = proposals
            .iter()
            .find(|p| p.from == team_b && p.to == team_a)
            .unwrap()
            .id;
        let pid_bc = proposals
            .iter()
            .find(|p| p.from == team_c && p.to == team_b)
            .unwrap()
            .id;
        let pid_bd = proposals
            .iter()
            .find(|p| p.from == team_d && p.to == team_b)
            .unwrap()
            .id;
        let pid_ad = proposals
            .iter()
            .find(|p| p.from == team_d && p.to == team_a)
            .unwrap()
            .id;

        let a_accepts = vec![
            crate::orders::Order::RespondToProposal {
                proposal: pid_ab,
                accept: true,
                explanation: None,
            },
            crate::orders::Order::RespondToProposal {
                proposal: pid_ad,
                accept: true,
                explanation: None,
            },
        ];
        let b_accepts = vec![
            crate::orders::Order::RespondToProposal {
                proposal: pid_bc,
                accept: true,
                explanation: None,
            },
            crate::orders::Order::RespondToProposal {
                proposal: pid_bd,
                accept: true,
                explanation: None,
            },
        ];
        assert!(
            crate::rules::validate_orders(&s, a, &a_accepts).is_empty(),
            "A accepts must validate (d_first={d_first})"
        );
        assert!(
            crate::rules::validate_orders(&s, b, &b_accepts).is_empty(),
            "B accepts must validate (d_first={d_first})"
        );
        let mut o2 = BTreeMap::new();
        o2.insert(a, a_accepts);
        o2.insert(b, b_accepts);
        let (s, events) = resolve_turn(&s, &o2);

        // In BOTH orders: ONLY B->C is cancelled; D's renewal (B->D) stands, A->B and A->D stand,
        // and B's 3 Tanks stay supplied.
        assert!(
            events.iter().any(|e| matches!(
                e,
                crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bc
            )),
            "B->C must be invalidated (d_first={d_first}): {events:?}"
        );
        assert!(
            !events.iter().any(|e| matches!(
                e,
                crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bd
            )),
            "D's valid renewal B->D must NOT be invalidated (d_first={d_first}): {events:?}"
        );
        assert!(
            s.diplomacy
                .as_ref()
                .unwrap()
                .resource_deals
                .iter()
                .any(|deal| deal.from == b
                    && deal.to == d_buyer
                    && deal.amount == 1
                    && deal.turns_left == 30),
            "B->D 30-turn renewal must be active (d_first={d_first})"
        );
        assert_eq!(resources::supplied(&s, c, Resource::Oil), 0);
        assert!(
            s.units
                .values()
                .filter(|u| u.owner == b && u.kind == UnitKind::Tank)
                .all(|u| !resources::unit_is_unsupplied(&s, u)),
            "all 3 of B's Tanks must stay supplied (d_first={d_first})"
        );
    }
}

#[test]
fn reclaim_rollback_preserves_smaller_ordinary_export_after_larger_sale_cancelled() {
    let mut setup = make_industry_setup(9127, 24, 24, 5);
    setup.deals = true;
    setup.players[0].faction = Faction::Egypt; // B: buyer from A, sells 3 to C1 then 1 to C2
    setup.players[1].faction = Faction::Athens; // C1: asks B for 3 Oil
    setup.players[2].faction = Faction::Sparta; // C2: asks B for 1 Oil
    setup.players[3].faction = Faction::Byzantium; // D: asks A for 2 Oil (reclaims 2 from B)
    setup.players[4].faction = Faction::Rome; // A: owns 6 Oil, leases 4 expiring to B
    let mut s = blank_game(&setup, Map::new(24, 24, Terrain::Grassland));
    let (b, c1_p, c2_p, d_buyer, a) = (
        PlayerId(0),
        PlayerId(1),
        PlayerId(2),
        PlayerId(3),
        PlayerId(4),
    );
    let (team_b, team_c1, team_c2, team_d, team_a) = (
        s.team_of(b),
        s.team_of(c1_p),
        s.team_of(c2_p),
        s.team_of(d_buyer),
        s.team_of(a),
    );
    for p in &mut s.players {
        p.techs = TechId::ALL.into_iter().collect();
        p.gold = 2000;
    }
    let c0 = CityId(1);
    let c1 = CityId(2);
    let c2 = CityId(3);
    let c3 = CityId(4);
    let c4 = CityId(5);
    s.cities
        .insert(c0, bare_city(1, b, Hex::from_offset(3, 4), true, 8));
    s.cities
        .insert(c1, bare_city(2, c1_p, Hex::from_offset(7, 4), true, 8));
    s.cities
        .insert(c2, bare_city(3, c2_p, Hex::from_offset(11, 4), true, 8));
    s.cities
        .insert(c3, bare_city(4, d_buyer, Hex::from_offset(15, 4), true, 8));
    s.cities
        .insert(c4, bare_city(5, a, Hex::from_offset(19, 4), true, 8));
    // B has 6 cities with Forge+Factory, 6 Iron, 2 Oil deposits (= 6 Oil), and 8 Tanks (needs 8 Oil).
    // With 4 expiring from A + 2 expiring from D (expiring at accept boundary), B imports 6 ->
    // 6 own + 6 imported - 8 used = 4 exportable at planning time.
    // At boundary: D's 2-Oil lease expires; A->B renews 4 using A's 2 spare + 2 replaced (leaving 2 old + 4 new = 6 imported for B);
    // B->C1 (3) and B->C2 (1) both settle (4 exported); then A->D (2) reclaims 2 from B -> B has 6 own - 4 exp + 4 imp - 8 used = -2 (2 short!).
    // Removing B->C2 (1) still leaves B 1 short, so B->C1 (3) is also blocked; re-admitting B->C2 (1) succeeds (6 - 1 + 4 - 8 = +1 >= 0)!
    let mut next_cid = 6u32;
    let mut b_cities = vec![c0];
    for row in [8, 12, 16, 20] {
        let cid = CityId(next_cid);
        next_cid += 1;
        s.cities
            .insert(cid, bare_city(cid.0, b, Hex::from_offset(3, row), false, 8));
        b_cities.push(cid);
    }
    for row in [8, 12, 16] {
        let cid = CityId(next_cid);
        next_cid += 1;
        s.cities
            .insert(cid, bare_city(cid.0, b, Hex::from_offset(7, row), false, 8));
        b_cities.push(cid);
    }
    s.next_city_id = next_cid;
    for cid in [c0, c1, c2, c3, c4]
        .into_iter()
        .chain(b_cities.iter().copied().skip(1))
    {
        claim_ring(&mut s, cid);
    }
    s.map.roaded = true;
    for col in 3..19 {
        let h1 = Hex::from_offset(col, 4);
        let h2 = Hex::from_offset(col + 1, 4);
        s.map.get_mut(h1).unwrap().road |= (1 << 6) | (1 << 0);
        s.map.get_mut(h2).unwrap().road |= (1 << 6) | (1 << 3);
    }
    for &cid in &b_cities {
        s.cities.get_mut(&cid).unwrap().buildings = [
            BuildingKind::Workshop,
            BuildingKind::Forge,
            BuildingKind::Factory,
        ]
        .into_iter()
        .collect();
        let (col, row) = s.cities[&cid].pos.to_offset();
        put_deposit(
            &mut s,
            b,
            cid,
            Hex::from_offset(col - 1, row),
            Resource::Iron,
        );
        spawn_unit(
            &mut s,
            b,
            UnitKind::Tank,
            Hex::from_offset(col - 1, row - 1),
        );
    }
    // B owns 2 Oil deposits (= 6 Oil).
    put_deposit(
        &mut s,
        b,
        b_cities[1],
        Hex::from_offset(3, 9),
        Resource::Oil,
    );
    put_deposit(
        &mut s,
        b,
        b_cities[2],
        Hex::from_offset(3, 13),
        Resource::Oil,
    );
    // A owns 2 Oil deposits (= 6 Oil), 0 demand.
    put_deposit(&mut s, a, c4, Hex::from_offset(19, 5), Resource::Oil);
    put_deposit(&mut s, a, c4, Hex::from_offset(20, 4), Resource::Oil);
    // D owns 1 Oil deposit (= 3 Oil) for its expiring 2-Oil lease to B.
    put_deposit(&mut s, d_buyer, c3, Hex::from_offset(15, 5), Resource::Oil);
    // Scouts along road for all 5 players (distinct hexes, sight covers cols 3..=19 on row 4).
    for (pid, row, col_off) in [
        (b, 3, 0),
        (c1_p, 3, 1),
        (c2_p, 5, 0),
        (d_buyer, 5, 1),
        (a, 2, 0),
    ] {
        for base_col in [3, 6, 9, 12, 15, 18] {
            spawn_unit(
                &mut s,
                pid,
                UnitKind::Scout,
                Hex::from_offset(base_col + col_off, row),
            );
        }
    }
    {
        let d = s.diplomacy.as_mut().unwrap();
        for ti in 0..5u8 {
            for tj in (ti + 1)..5u8 {
                d.meet(TeamId(ti), TeamId(tj));
            }
        }
        d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
            from: a,
            to: b,
            resource: Resource::Oil,
            amount: 4,
            turns_left: 5,
        });
        d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
            from: d_buyer,
            to: b,
            resource: Resource::Oil,
            amount: 2,
            turns_left: 2,
        });
    }
    resources::update_supply(&mut s, &mut Vec::new());
    crate::visibility::update_explored(&mut s);

    let mut o1 = BTreeMap::new();
    o1.insert(
        b,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_a,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -4,
            }],
        }],
    );
    o1.insert(
        c1_p,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_b,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -3,
            }],
        }],
    );
    o1.insert(
        c2_p,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_b,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -1,
            }],
        }],
    );
    o1.insert(
        d_buyer,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_a,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -2,
            }],
        }],
    );
    for (&proposer, ord) in &o1 {
        let errs = crate::rules::validate_orders(&s, proposer, ord);
        assert!(errs.is_empty(), "o1 failed for {proposer:?}: {errs:?}");
    }
    let (s, _) = resolve_turn(&s, &o1);
    assert_eq!(resources::in_use(&s, b, Resource::Oil), 8);
    assert_eq!(resources::exportable_spare(&s, b, Resource::Oil), 4);

    let proposals = &s.diplomacy.as_ref().unwrap().proposals;
    let pid_ab = proposals
        .iter()
        .find(|p| p.from == team_b && p.to == team_a)
        .unwrap()
        .id;
    let pid_bc1 = proposals
        .iter()
        .find(|p| p.from == team_c1 && p.to == team_b)
        .unwrap()
        .id;
    let pid_bc2 = proposals
        .iter()
        .find(|p| p.from == team_c2 && p.to == team_b)
        .unwrap()
        .id;
    let pid_ad = proposals
        .iter()
        .find(|p| p.from == team_d && p.to == team_a)
        .unwrap()
        .id;

    let a_accepts = vec![
        crate::orders::Order::RespondToProposal {
            proposal: pid_ab,
            accept: true,
            explanation: None,
        },
        crate::orders::Order::RespondToProposal {
            proposal: pid_ad,
            accept: true,
            explanation: None,
        },
    ];
    let b_accepts = vec![
        crate::orders::Order::RespondToProposal {
            proposal: pid_bc1,
            accept: true,
            explanation: None,
        },
        crate::orders::Order::RespondToProposal {
            proposal: pid_bc2,
            accept: true,
            explanation: None,
        },
    ];
    assert!(crate::rules::validate_orders(&s, a, &a_accepts).is_empty());
    assert!(crate::rules::validate_orders(&s, b, &b_accepts).is_empty());

    let mut o2 = BTreeMap::new();
    o2.insert(a, a_accepts);
    o2.insert(b, b_accepts);
    let (s, events) = resolve_turn(&s, &o2);

    assert!(
        events.iter().any(|e| matches!(
            e,
            crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bc1
        )),
        "larger export B->C1 (3 Oil) must be invalidated: {events:?}"
    );
    assert!(
        !events.iter().any(|e| matches!(
            e,
            crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bc2
        )),
        "smaller export B->C2 (1 Oil) must be re-admitted and stand: {events:?}"
    );
    assert_eq!(resources::supplied(&s, c1_p, Resource::Oil), 0);
    assert_eq!(resources::supplied(&s, c2_p, Resource::Oil), 1);
    assert_eq!(resources::supplied(&s, d_buyer, Resource::Oil), 5);
    assert_eq!(resources::supplied(&s, b, Resource::Oil), 9);
    assert!(
        s.units
            .values()
            .filter(|u| u.owner == b && u.kind == UnitKind::Tank)
            .all(|u| !resources::unit_is_unsupplied(&s, u)),
        "all 8 of B's Tanks must stay supplied"
    );
}

#[test]
fn reclaim_readmission_preserves_acceptance_order_across_retries() {
    // B owns 6 Oil, uses 8, imports 3 from A (renewable) and 4 from D (expires at accept boundary).
    // Proposal order: A->B renew 3, B->C1 sell 3, B->C2 sell 1, B->C3 sell 1, A->D sell 3.
    // B's export cap is 4 after A->B settles and 1 after A->D reclaims 3:
    // Pass 1 blocks C2 (C3 failed ordinary supply); Pass 2 blocks C3; Pass 3 blocks C1.
    // Re-admission MUST try in frozen acceptance sort_key order [C1, C2, C3], so C2 gets the 1 Oil
    // and C1 & C3 are invalidated.
    let mut setup = make_industry_setup(9128, 28, 24, 6);
    setup.deals = true;
    setup.players[0].faction = Faction::Egypt; // B
    setup.players[1].faction = Faction::Athens; // C1
    setup.players[2].faction = Faction::Sparta; // C2
    setup.players[3].faction = Faction::Byzantium; // C3
    setup.players[4].faction = Faction::Celts; // D
    setup.players[5].faction = Faction::Rome; // A
    let mut s = blank_game(&setup, Map::new(28, 24, Terrain::Grassland));
    let (b, c1_p, c2_p, c3_p, d_buyer, a) = (
        PlayerId(0),
        PlayerId(1),
        PlayerId(2),
        PlayerId(3),
        PlayerId(4),
        PlayerId(5),
    );
    let (team_b, team_c1, team_c2, team_c3, team_d, team_a) = (
        s.team_of(b),
        s.team_of(c1_p),
        s.team_of(c2_p),
        s.team_of(c3_p),
        s.team_of(d_buyer),
        s.team_of(a),
    );
    for p in &mut s.players {
        p.techs = TechId::ALL.into_iter().collect();
        p.gold = 2000;
    }
    let c0 = CityId(1);
    let c1 = CityId(2);
    let c2 = CityId(3);
    let c3 = CityId(4);
    let c4 = CityId(5);
    let c5 = CityId(6);
    s.cities
        .insert(c0, bare_city(1, b, Hex::from_offset(3, 4), true, 8));
    s.cities
        .insert(c1, bare_city(2, c1_p, Hex::from_offset(7, 4), true, 8));
    s.cities
        .insert(c2, bare_city(3, c2_p, Hex::from_offset(11, 4), true, 8));
    s.cities
        .insert(c3, bare_city(4, c3_p, Hex::from_offset(15, 4), true, 8));
    s.cities
        .insert(c4, bare_city(5, d_buyer, Hex::from_offset(19, 4), true, 8));
    s.cities
        .insert(c5, bare_city(6, a, Hex::from_offset(23, 4), true, 8));
    let mut next_cid = 7u32;
    let mut b_cities = vec![c0];
    for row in [8, 12, 16, 20] {
        let cid = CityId(next_cid);
        next_cid += 1;
        s.cities
            .insert(cid, bare_city(cid.0, b, Hex::from_offset(3, row), false, 8));
        b_cities.push(cid);
    }
    for row in [8, 12, 16] {
        let cid = CityId(next_cid);
        next_cid += 1;
        s.cities
            .insert(cid, bare_city(cid.0, b, Hex::from_offset(7, row), false, 8));
        b_cities.push(cid);
    }
    s.next_city_id = next_cid;
    for cid in [c0, c1, c2, c3, c4, c5]
        .into_iter()
        .chain(b_cities.iter().copied().skip(1))
    {
        claim_ring(&mut s, cid);
    }
    s.map.roaded = true;
    for col in 3..23 {
        let h1 = Hex::from_offset(col, 4);
        let h2 = Hex::from_offset(col + 1, 4);
        s.map.get_mut(h1).unwrap().road |= (1 << 6) | (1 << 0);
        s.map.get_mut(h2).unwrap().road |= (1 << 6) | (1 << 3);
    }
    for &cid in &b_cities {
        s.cities.get_mut(&cid).unwrap().buildings = [
            BuildingKind::Workshop,
            BuildingKind::Forge,
            BuildingKind::Factory,
        ]
        .into_iter()
        .collect();
        let (col, row) = s.cities[&cid].pos.to_offset();
        put_deposit(
            &mut s,
            b,
            cid,
            Hex::from_offset(col - 1, row),
            Resource::Iron,
        );
        spawn_unit(
            &mut s,
            b,
            UnitKind::Tank,
            Hex::from_offset(col - 1, row - 1),
        );
    }
    // B owns 2 Oil deposits (= 6 Oil), A owns 2 (= 6 Oil), D owns 2 (= 6 Oil).
    put_deposit(
        &mut s,
        b,
        b_cities[1],
        Hex::from_offset(3, 9),
        Resource::Oil,
    );
    put_deposit(
        &mut s,
        b,
        b_cities[2],
        Hex::from_offset(3, 13),
        Resource::Oil,
    );
    put_deposit(&mut s, a, c5, Hex::from_offset(23, 5), Resource::Oil);
    put_deposit(&mut s, a, c5, Hex::from_offset(24, 4), Resource::Oil);
    put_deposit(&mut s, d_buyer, c4, Hex::from_offset(19, 5), Resource::Oil);
    put_deposit(&mut s, d_buyer, c4, Hex::from_offset(19, 3), Resource::Oil);
    // Scouts along road for all 6 players (distinct hexes, sight covers cols 3..=23 on row 4).
    for (pid, row, col_off) in [
        (b, 3, 0),
        (c1_p, 3, 1),
        (c2_p, 5, 0),
        (c3_p, 5, 1),
        (d_buyer, 2, 0),
        (a, 2, 1),
    ] {
        for base_col in [3, 6, 9, 12, 15, 18, 21] {
            spawn_unit(
                &mut s,
                pid,
                UnitKind::Scout,
                Hex::from_offset(base_col + col_off, row),
            );
        }
    }
    {
        let d = s.diplomacy.as_mut().unwrap();
        for ti in 0..6u8 {
            for tj in (ti + 1)..6u8 {
                d.meet(TeamId(ti), TeamId(tj));
            }
        }
        d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
            from: a,
            to: b,
            resource: Resource::Oil,
            amount: 3,
            turns_left: 5,
        });
        d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
            from: d_buyer,
            to: b,
            resource: Resource::Oil,
            amount: 4,
            turns_left: 2,
        });
    }
    resources::update_supply(&mut s, &mut Vec::new());
    crate::visibility::update_explored(&mut s);

    let mut o1 = BTreeMap::new();
    o1.insert(
        b,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_a,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -3,
            }],
        }],
    );
    o1.insert(
        c1_p,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_b,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -3,
            }],
        }],
    );
    o1.insert(
        c2_p,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_b,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -1,
            }],
        }],
    );
    o1.insert(
        c3_p,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_b,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -1,
            }],
        }],
    );
    o1.insert(
        d_buyer,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_a,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -3,
            }],
        }],
    );
    for (&proposer, ord) in &o1 {
        let errs = crate::rules::validate_orders(&s, proposer, ord);
        assert!(errs.is_empty(), "o1 failed for {proposer:?}: {errs:?}");
    }
    let (s, _) = resolve_turn(&s, &o1);
    assert_eq!(resources::in_use(&s, b, Resource::Oil), 8);
    assert_eq!(resources::exportable_spare(&s, b, Resource::Oil), 5);

    let proposals = &s.diplomacy.as_ref().unwrap().proposals;
    let pid_ab = proposals
        .iter()
        .find(|p| p.from == team_b && p.to == team_a)
        .unwrap()
        .id;
    let pid_bc1 = proposals
        .iter()
        .find(|p| p.from == team_c1 && p.to == team_b)
        .unwrap()
        .id;
    let pid_bc2 = proposals
        .iter()
        .find(|p| p.from == team_c2 && p.to == team_b)
        .unwrap()
        .id;
    let pid_bc3 = proposals
        .iter()
        .find(|p| p.from == team_c3 && p.to == team_b)
        .unwrap()
        .id;
    let pid_ad = proposals
        .iter()
        .find(|p| p.from == team_d && p.to == team_a)
        .unwrap()
        .id;

    let a_accepts = vec![
        crate::orders::Order::RespondToProposal {
            proposal: pid_ab,
            accept: true,
            explanation: None,
        },
        crate::orders::Order::RespondToProposal {
            proposal: pid_ad,
            accept: true,
            explanation: None,
        },
    ];
    let b_accepts = vec![
        crate::orders::Order::RespondToProposal {
            proposal: pid_bc1,
            accept: true,
            explanation: None,
        },
        crate::orders::Order::RespondToProposal {
            proposal: pid_bc2,
            accept: true,
            explanation: None,
        },
        crate::orders::Order::RespondToProposal {
            proposal: pid_bc3,
            accept: true,
            explanation: None,
        },
    ];
    assert!(crate::rules::validate_orders(&s, a, &a_accepts).is_empty());
    assert!(crate::rules::validate_orders(&s, b, &b_accepts).is_empty());

    let mut o2 = BTreeMap::new();
    o2.insert(a, a_accepts);
    o2.insert(b, b_accepts);
    let (s, events) = resolve_turn(&s, &o2);

    assert!(
        events.iter().any(|e| matches!(
            e,
            crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bc1
        )),
        "C1 (3 Oil) must be invalidated: {events:?}"
    );
    assert!(
        !events.iter().any(|e| matches!(
            e,
            crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bc2
        )),
        "earlier buyer C2 (1 Oil) must stand over later buyer C3: {events:?}"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bc3
        )),
        "later buyer C3 (1 Oil) must be invalidated: {events:?}"
    );
    assert_eq!(resources::supplied(&s, c1_p, Resource::Oil), 0);
    assert_eq!(resources::supplied(&s, c2_p, Resource::Oil), 1);
    assert_eq!(resources::supplied(&s, c3_p, Resource::Oil), 0);
    assert_eq!(resources::supplied(&s, d_buyer, Resource::Oil), 9);
    assert_eq!(resources::supplied(&s, b, Resource::Oil), 8);
    assert!(
        s.units
            .values()
            .filter(|u| u.owner == b && u.kind == UnitKind::Tank)
            .all(|u| !resources::unit_is_unsupplied(&s, u)),
        "all 8 of B's Tanks must stay supplied"
    );
}

#[test]
fn later_buyer_cannot_displace_earlier_buyer_when_spare_is_restored_at_pass_end() {
    // Astra Round 7 variant: B owns 6 Oil, uses 8, imports 3 from A (renewable) and 5 from D
    // (expires at accept boundary). A and D own 6 Oil each with zero demand.
    // Proposal order: A->B renew 3, B->C1 sell 3, B->C2 sell 1, B->C3 sell 2, A->D sell 2.
    // During settlement: A->B replaces 3 expiring, B has 1 spare -> C1 (3) fails, C2 (1) stands,
    // C3 (2) fails, A->D (2) stands; then A's leftover 1 spare restores 1 expiring unit to B.
    // Final Oil for (C1, C2, C3, D, B) must be (0, 1, 0, 8, 9), preserving frozen priority.
    let mut setup = make_industry_setup(9129, 28, 24, 6);
    setup.deals = true;
    setup.players[0].faction = Faction::Egypt; // B
    setup.players[1].faction = Faction::Athens; // C1
    setup.players[2].faction = Faction::Sparta; // C2
    setup.players[3].faction = Faction::Byzantium; // C3
    setup.players[4].faction = Faction::Celts; // D
    setup.players[5].faction = Faction::Rome; // A
    let mut s = blank_game(&setup, Map::new(28, 24, Terrain::Grassland));
    let (b, c1_p, c2_p, c3_p, d_buyer, a) = (
        PlayerId(0),
        PlayerId(1),
        PlayerId(2),
        PlayerId(3),
        PlayerId(4),
        PlayerId(5),
    );
    let (team_b, team_c1, team_c2, team_c3, team_d, team_a) = (
        s.team_of(b),
        s.team_of(c1_p),
        s.team_of(c2_p),
        s.team_of(c3_p),
        s.team_of(d_buyer),
        s.team_of(a),
    );
    for p in &mut s.players {
        p.techs = TechId::ALL.into_iter().collect();
        p.gold = 2000;
    }
    let (c0, c1, c2, c3, c4, c5) = (
        CityId(1),
        CityId(2),
        CityId(3),
        CityId(4),
        CityId(5),
        CityId(6),
    );
    s.cities
        .insert(c0, bare_city(1, b, Hex::from_offset(3, 4), true, 8));
    s.cities
        .insert(c1, bare_city(2, c1_p, Hex::from_offset(7, 4), true, 8));
    s.cities
        .insert(c2, bare_city(3, c2_p, Hex::from_offset(11, 4), true, 8));
    s.cities
        .insert(c3, bare_city(4, c3_p, Hex::from_offset(15, 4), true, 8));
    s.cities
        .insert(c4, bare_city(5, d_buyer, Hex::from_offset(19, 4), true, 8));
    s.cities
        .insert(c5, bare_city(6, a, Hex::from_offset(23, 4), true, 8));
    let mut next_cid = 7u32;
    let mut b_cities = vec![c0];
    for row in [8, 12, 16, 20] {
        let cid = CityId(next_cid);
        next_cid += 1;
        s.cities
            .insert(cid, bare_city(cid.0, b, Hex::from_offset(3, row), false, 8));
        b_cities.push(cid);
    }
    for row in [8, 12, 16] {
        let cid = CityId(next_cid);
        next_cid += 1;
        s.cities
            .insert(cid, bare_city(cid.0, b, Hex::from_offset(7, row), false, 8));
        b_cities.push(cid);
    }
    s.next_city_id = next_cid;
    for cid in [c0, c1, c2, c3, c4, c5]
        .into_iter()
        .chain(b_cities.iter().copied().skip(1))
    {
        claim_ring(&mut s, cid);
    }
    s.map.roaded = true;
    for col in 3..23 {
        let h1 = Hex::from_offset(col, 4);
        let h2 = Hex::from_offset(col + 1, 4);
        s.map.get_mut(h1).unwrap().road |= (1 << 6) | (1 << 0);
        s.map.get_mut(h2).unwrap().road |= (1 << 6) | (1 << 3);
    }
    for &cid in &b_cities {
        s.cities.get_mut(&cid).unwrap().buildings = [
            BuildingKind::Workshop,
            BuildingKind::Forge,
            BuildingKind::Factory,
        ]
        .into_iter()
        .collect();
        let (col, row) = s.cities[&cid].pos.to_offset();
        put_deposit(
            &mut s,
            b,
            cid,
            Hex::from_offset(col - 1, row),
            Resource::Iron,
        );
        spawn_unit(
            &mut s,
            b,
            UnitKind::Tank,
            Hex::from_offset(col - 1, row - 1),
        );
    }
    put_deposit(
        &mut s,
        b,
        b_cities[1],
        Hex::from_offset(3, 9),
        Resource::Oil,
    );
    put_deposit(
        &mut s,
        b,
        b_cities[2],
        Hex::from_offset(3, 13),
        Resource::Oil,
    );
    put_deposit(&mut s, a, c5, Hex::from_offset(23, 5), Resource::Oil);
    put_deposit(&mut s, a, c5, Hex::from_offset(24, 4), Resource::Oil);
    put_deposit(&mut s, d_buyer, c4, Hex::from_offset(19, 5), Resource::Oil);
    put_deposit(&mut s, d_buyer, c4, Hex::from_offset(19, 3), Resource::Oil);
    for (pid, row, col_off) in [
        (b, 3, 0),
        (c1_p, 3, 1),
        (c2_p, 5, 0),
        (c3_p, 5, 1),
        (d_buyer, 2, 0),
        (a, 2, 1),
    ] {
        for base_col in [3, 6, 9, 12, 15, 18, 21] {
            spawn_unit(
                &mut s,
                pid,
                UnitKind::Scout,
                Hex::from_offset(base_col + col_off, row),
            );
        }
    }
    {
        let d = s.diplomacy.as_mut().unwrap();
        for ti in 0..6u8 {
            for tj in (ti + 1)..6u8 {
                d.meet(TeamId(ti), TeamId(tj));
            }
        }
        d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
            from: a,
            to: b,
            resource: Resource::Oil,
            amount: 3,
            turns_left: 5,
        });
        d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
            from: d_buyer,
            to: b,
            resource: Resource::Oil,
            amount: 5,
            turns_left: 2,
        });
    }
    resources::update_supply(&mut s, &mut Vec::new());
    crate::visibility::update_explored(&mut s);

    let mut o1 = BTreeMap::new();
    o1.insert(
        b,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_a,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -3,
            }],
        }],
    );
    o1.insert(
        c1_p,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_b,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -3,
            }],
        }],
    );
    o1.insert(
        c2_p,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_b,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -1,
            }],
        }],
    );
    o1.insert(
        c3_p,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_b,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -2,
            }],
        }],
    );
    o1.insert(
        d_buyer,
        vec![crate::orders::Order::ProposeTreaty {
            to: team_a,
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -2,
            }],
        }],
    );
    for (&proposer, ord) in &o1 {
        let errs = crate::rules::validate_orders(&s, proposer, ord);
        assert!(errs.is_empty(), "o1 failed for {proposer:?}: {errs:?}");
    }
    let (s, _) = resolve_turn(&s, &o1);
    assert_eq!(resources::in_use(&s, b, Resource::Oil), 8);
    assert_eq!(resources::exportable_spare(&s, b, Resource::Oil), 6);

    let proposals = &s.diplomacy.as_ref().unwrap().proposals;
    let pid_ab = proposals
        .iter()
        .find(|p| p.from == team_b && p.to == team_a)
        .unwrap()
        .id;
    let pid_bc1 = proposals
        .iter()
        .find(|p| p.from == team_c1 && p.to == team_b)
        .unwrap()
        .id;
    let pid_bc2 = proposals
        .iter()
        .find(|p| p.from == team_c2 && p.to == team_b)
        .unwrap()
        .id;
    let pid_bc3 = proposals
        .iter()
        .find(|p| p.from == team_c3 && p.to == team_b)
        .unwrap()
        .id;
    let pid_ad = proposals
        .iter()
        .find(|p| p.from == team_d && p.to == team_a)
        .unwrap()
        .id;

    let a_accepts = vec![
        crate::orders::Order::RespondToProposal {
            proposal: pid_ab,
            accept: true,
            explanation: None,
        },
        crate::orders::Order::RespondToProposal {
            proposal: pid_ad,
            accept: true,
            explanation: None,
        },
    ];
    let b_accepts = vec![
        crate::orders::Order::RespondToProposal {
            proposal: pid_bc1,
            accept: true,
            explanation: None,
        },
        crate::orders::Order::RespondToProposal {
            proposal: pid_bc2,
            accept: true,
            explanation: None,
        },
        crate::orders::Order::RespondToProposal {
            proposal: pid_bc3,
            accept: true,
            explanation: None,
        },
    ];
    assert!(crate::rules::validate_orders(&s, a, &a_accepts).is_empty());
    assert!(crate::rules::validate_orders(&s, b, &b_accepts).is_empty());

    let mut o2 = BTreeMap::new();
    o2.insert(a, a_accepts);
    o2.insert(b, b_accepts);
    let (s, events) = resolve_turn(&s, &o2);

    assert!(events.iter().any(|e| matches!(
        e,
        crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bc1
    )));
    assert!(!events.iter().any(|e| matches!(
        e,
        crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bc2
    )));
    assert!(events.iter().any(|e| matches!(
        e,
        crate::Event::ProposalInvalidated { proposal, .. } if proposal.id == pid_bc3
    )));
    assert_eq!(resources::supplied(&s, c1_p, Resource::Oil), 0);
    assert_eq!(resources::supplied(&s, c2_p, Resource::Oil), 1);
    assert_eq!(resources::supplied(&s, c3_p, Resource::Oil), 0);
    assert_eq!(resources::supplied(&s, d_buyer, Resource::Oil), 8);
    assert_eq!(resources::supplied(&s, b, Resource::Oil), 9);
    assert!(
        s.units
            .values()
            .filter(|u| u.owner == b && u.kind == UnitKind::Tank)
            .all(|u| !resources::unit_is_unsupplied(&s, u)),
        "all 8 of B's Tanks must stay supplied"
    );
}

#[test]
fn restored_expiring_lease_preserves_delivery_seniority_across_buyers() {
    // Astra Round 8 regression: A has 6 Oil (2 deposits), no domestic demand, and existing
    // outgoing rows in insertion order: B (2 Oil, 5t -> 4t after tick), C (2 Oil, 13t -> 12t).
    // Accepting A->B for 2 restores both old B units from spare in place, keeping row order
    // [B4, C12, B30] (never [C12, B4, B30]). Losing one 3-Oil deposit must then deliver 2 Oil
    // to senior buyer B and 1 Oil to C.
    let mut setup = make_industry_setup(9130, 20, 20, 3);
    setup.deals = true;
    setup.players[0].faction = Faction::Rome; // A (supplier)
    setup.players[1].faction = Faction::Egypt; // B (senior buyer)
    setup.players[2].faction = Faction::Athens; // C (junior buyer)
    let mut s = blank_game(&setup, Map::new(20, 20, Terrain::Grassland));
    let (a, b, c) = (PlayerId(0), PlayerId(1), PlayerId(2));
    for p in &mut s.players {
        p.techs = TechId::ALL.into_iter().collect();
        p.gold = 2000;
    }
    let (c0, c1, c2) = (CityId(1), CityId(2), CityId(3));
    s.cities
        .insert(c0, bare_city(1, a, Hex::from_offset(3, 4), true, 8));
    s.cities
        .insert(c1, bare_city(2, b, Hex::from_offset(7, 4), true, 8));
    s.cities
        .insert(c2, bare_city(3, c, Hex::from_offset(11, 4), true, 8));
    s.next_city_id = 4;
    for cid in [c0, c1, c2] {
        claim_ring(&mut s, cid);
    }
    s.map.roaded = true;
    for col in 3..11 {
        let h1 = Hex::from_offset(col, 4);
        let h2 = Hex::from_offset(col + 1, 4);
        s.map.get_mut(h1).unwrap().road |= (1 << 6) | (1 << 0);
        s.map.get_mut(h2).unwrap().road |= (1 << 6) | (1 << 3);
    }
    let dep1 = Hex::from_offset(3, 5);
    let dep2 = Hex::from_offset(2, 4);
    put_deposit(&mut s, a, c0, dep1, Resource::Oil);
    put_deposit(&mut s, a, c0, dep2, Resource::Oil);
    for (pid, row, col_off) in [(a, 3, 0), (b, 3, 1), (c, 5, 0)] {
        for base_col in [3, 6, 9] {
            spawn_unit(
                &mut s,
                pid,
                UnitKind::Scout,
                Hex::from_offset(base_col + col_off, row),
            );
        }
    }
    {
        let d = s.diplomacy.as_mut().unwrap();
        d.meet(TeamId(0), TeamId(1));
        d.meet(TeamId(0), TeamId(2));
        d.meet(TeamId(1), TeamId(2));
        // Before proposal turn: 6t -> 5t at acceptance planning -> 4t after accept boundary tick;
        // 14t -> 13t at acceptance planning -> 12t after accept boundary tick.
        d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
            from: a,
            to: b,
            resource: Resource::Oil,
            amount: 2,
            turns_left: 6,
        });
        d.resource_deals.push(crate::diplomacy::ActiveResourceDeal {
            from: a,
            to: c,
            resource: Resource::Oil,
            amount: 2,
            turns_left: 14,
        });
    }
    resources::update_supply(&mut s, &mut Vec::new());
    crate::visibility::update_explored(&mut s);

    let mut o1 = BTreeMap::new();
    o1.insert(
        b,
        vec![crate::orders::Order::ProposeTreaty {
            to: TeamId(0),
            kind: crate::diplomacy::TreatyKind::Trade,
            gold: 100,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: vec![crate::diplomacy::ResourceTerm {
                resource: Resource::Oil,
                amount: -2,
            }],
        }],
    );
    let (s, _) = resolve_turn(&s, &o1);
    let pid = s.diplomacy.as_ref().unwrap().proposals[0].id;
    let mut o2 = BTreeMap::new();
    o2.insert(
        a,
        vec![crate::orders::Order::RespondToProposal {
            proposal: pid,
            accept: true,
            explanation: None,
        }],
    );
    let (mut s, _) = resolve_turn(&s, &o2);

    let rows: Vec<(PlayerId, i32, u32)> = s
        .diplomacy
        .as_ref()
        .unwrap()
        .resource_deals
        .iter()
        .map(|deal| (deal.to, deal.amount, deal.turns_left))
        .collect();
    assert_eq!(
        rows,
        vec![(b, 2, 4), (c, 2, 12), (b, 2, 30)],
        "restored expiring lease must stay in its original row ahead of C's junior lease"
    );

    // Lose one 3-Oil deposit: A now has 3 Oil total -> senior B gets 2, junior C gets 1.
    s.map.get_mut(dep2).unwrap().resource = None;
    resources::update_supply(&mut s, &mut Vec::new());
    assert_eq!(
        resources::supplied(&s, b, Resource::Oil),
        2,
        "senior buyer B must keep 2 Oil after deposit loss"
    );
    assert_eq!(
        resources::supplied(&s, c, Resource::Oil),
        1,
        "junior buyer C must receive the remaining 1 Oil after deposit loss"
    );
}
