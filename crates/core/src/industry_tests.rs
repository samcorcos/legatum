use crate::data;
use crate::economy;
use crate::experiments::RuleExperiments;
use crate::game::{blank_game, new_game, spawn_unit};
use crate::hex::Hex;
use crate::industry::{self, SupplyKind};
use crate::mapgen;
use crate::resources::{self, Resource};
use crate::roads::{self, RoadLinkStatus};
use crate::rules::test_support::{income, stock};
use crate::rules::{cities, resolve_turn, units};
use crate::state::{City, GameSetup, GameState, Map};
use crate::stockpile::{self, held};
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

fn pairs(costs: &[industry::Cost]) -> Vec<(SupplyKind, i32)> {
    costs.iter().map(|c| (c.kind, c.amount)).collect()
}

fn unit_costs(rules: RuleExperiments, unit: UnitKind) -> Vec<(SupplyKind, i32)> {
    pairs(&industry::unit_costs(rules, unit))
}

fn upgrade_costs(rules: RuleExperiments, from: UnitKind, to: UnitKind) -> Vec<(SupplyKind, i32)> {
    pairs(&industry::upgrade_costs(rules, from, to))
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
                // Small pockets stand alone; the rest group in fields.
                let small = positions.len();
                positions
                    .retain(|&h| map.get(h).unwrap().deposit_size != resources::DepositSize::Small);
                let small = small - positions.len();
                assert!(
                    (1..=target / resources::placement::DEPOSITS_PER_POCKET).contains(&small),
                    "{name} seed {seed}: {small} pockets of {resource:?}"
                );
                let mut fields = 0;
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
                    fields += 1;
                }
                assert_eq!(
                    fields,
                    resources::placement::field_count(
                        map.len(),
                        target - target / resources::placement::DEPOSITS_PER_POCKET
                    ),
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
        Some(Resource::Coal)
    );

    // One deposit of each raw resource.
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 5), Resource::Niter);
    put_deposit(&mut s, p0, c1, Hex::from_offset(5, 4), Resource::Coal);
    put_deposit(&mut s, p0, c1, Hex::from_offset(4, 3), Resource::Oil);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Forge);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);
    stock(&mut s, p0, &[(SupplyKind::Munitions, 30)]);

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
        assert_eq!(stockpile::start_blocker(&s, &s.cities[&c2], item), None);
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

    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    let ind = player_view(&s, p0).industry.unwrap();
    assert_eq!((ind.forge_cities, ind.factory_cities), (vec![c1], vec![c1]));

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
    let short = stockpile::start_blocker(&s, &s.cities[&c1], tank).unwrap();
    assert!(
        short.starts_with("Needs 30 Machines: you have 0."),
        "{short}"
    );
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Machines, 30), (SupplyKind::Oil, 10)],
    );
    assert_eq!(stockpile::start_blocker(&s, &s.cities[&c1], tank), None);
    assert_eq!(economy::buy_blocker(&s, &s.cities[&c1], tank), None);
    assert_eq!(economy::buy_blocker(&s, &s.cities[&c1], fighter), None);
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c2], tank, true).as_deref(),
        Some(industry::NEEDS_WORKING_FACTORY)
    );

    // Chips are a stockpile of their own, and need no local Fab.
    let auto_armour = ProductionItem::Unit {
        unit: UnitKind::AutonomousArmour,
    };
    assert!(
        stockpile::start_blocker(&s, &s.cities[&c2], auto_armour)
            .unwrap()
            .contains("Microchips")
    );
    stock(&mut s, p0, &[(SupplyKind::Microchips, 30)]);
    assert_eq!(
        stockpile::start_blocker(&s, &s.cities[&c2], auto_armour),
        None
    );

    // Losing the Iron deposit doesn't stop the Factory: it is a building, and nothing idles.
    drop_deposits(&mut s, p0, Resource::Iron);
    assert!(industry::city_has_working_factory(&s, &s.cities[&c1]));
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], tank, true),
        None
    );
}

/// Works use up their materials (maintainer, 2026-12-31, #4768): with none left, nothing is made.
#[test]
fn works_stop_when_the_deposits_are_gone_and_the_stock_is_spent() {
    let (mut s, p, c) = fab_empire();
    economy::install_building(s.cities.get_mut(&c).unwrap(), BuildingKind::MunitionsWorks);
    let goods = [
        SupplyKind::Steel,
        SupplyKind::Munitions,
        SupplyKind::Machines,
        SupplyKind::Microchips,
    ];
    let made = |s: &GameState| {
        goods.map(|good| {
            let row = &stockpile::income(s, p)[&good];
            let made = row.parts.iter().filter(|(_, n)| *n > 0);
            made.map(|(_, n)| n).sum::<i32>()
        })
    };
    let raws = [
        (SupplyKind::Iron, 20),
        (SupplyKind::Coal, 20),
        (SupplyKind::Niter, 20),
        (SupplyKind::Silicon, 20),
    ];
    stock(&mut s, p, &raws);
    assert_eq!(made(&s), [3, 3, 3, 3], "each from what the last one made");
    for r in Resource::STRATEGIC {
        drop_deposits(&mut s, p, r);
    }
    assert_eq!(made(&s), [3, 3, 3, 3], "from stock");
    s.player_mut(p).stock.clear();
    let left = stockpile::income(&s, p);
    assert!(goods.iter().all(|good| !left.contains_key(good)));
}

#[test]
fn egyptian_trade_techs_restore_gold_without_resource_upkeep() {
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
        // A Bank needs no ongoing Niter once it is built.
        s.player_mut(p).stock.clear();
        assert_eq!(gold(&s), before + 2);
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

    // Even with Guilds & AssemblyLine researched, Egypt's city yields show zero Production from
    // Workshop/Forge/Factory (no "Guilds: Workshop" or "Assembly Line: Factory" fake lines).
    let y = economy::city_yields(&s, &s.cities[&c1]);
    assert!(
        !y.sources
            .iter()
            .any(|src| src.label.contains("Workshop") || src.label.contains("Factory"))
    );

    // Egypt's Forge and Factory make Steel and Machines, which unlock Tanks and aircraft.
    stock(
        &mut s,
        p0,
        &[
            (SupplyKind::Iron, 20),
            (SupplyKind::Steel, 20),
            (SupplyKind::Oil, 20),
            (SupplyKind::Machines, 30),
        ],
    );
    assert_eq!(income(&s, p0, SupplyKind::Machines), 3);
    // The Forge makes 3 and the Factory uses 2.
    assert_eq!(income(&s, p0, SupplyKind::Steel), 1);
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
    assert_eq!(stockpile::start_blocker(&s, &s.cities[&c1], tank), None);
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], biplane, true),
        None
    );
    assert_eq!(stockpile::start_blocker(&s, &s.cities[&c1], biplane), None);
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
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Steel, 70), (SupplyKind::Coal, 50)],
    );

    // Lay a road through the mountain pass from hub -> frontier.
    assert_eq!(roads::connect(&mut s.map, hub, &[frontier]), 1);
    assert!(s.map.is_road(pass));
    assert!(matches!(
        roads::connected_unblocked(&s, p0, hub, frontier),
        RoadLinkStatus::Connected { ref path } if path.contains(&pass)
    ));

    // c1 is idle with a working Factory; c2 is building a Factory.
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
    assert_eq!(ind.active_corridors.len(), 1);
    assert_eq!(ind.active_corridors[0].from, c1);
    assert_eq!(ind.active_corridors[0].to, c2);
    assert_eq!(ind.active_corridors[0].production, donor_local);
    assert_eq!(ind.active_corridors[0].blocked_at, None);
    let corridor_tiles: Vec<u32> = ind.active_corridors[0]
        .path
        .iter()
        .map(|&h| s.map.index(h).unwrap() as u32)
        .collect();
    let corridor_caravan = view
        .caravans
        .iter()
        .find(|c| c.path == corridor_tiles)
        .expect("active Factory corridor emits a caravan");
    assert!(corridor_caravan.load >= donor_local);

    // Resolving a turn accelerates c2 by donor_local!
    let (after_unblocked, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(
        after_unblocked.cities[&c2].production_stored,
        recip_local + donor_local
    );
    // A corridor uses no Steel. The two Forges make 3 each and the Factory uses 2.
    assert_eq!(held(after_unblocked.player(p0), SupplyKind::Steel), 74);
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
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Steel, 70), (SupplyKind::Coal, 50)],
    );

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
        // Nor does the forecast, when only what comes by road finishes the Factory this turn.
        let works = |s: &GameState| {
            let mut s = s.clone();
            let cost = economy::city_production_cost(&s, &s.cities[&c2], factory_item);
            s.cities.get_mut(&c2).unwrap().production_stored = cost - recip_local - 1;
            let view = crate::view::player_view_detail(&s, p0, &crate::view::public_view(&s), mode);
            let rows = view.stockpiles.clone();
            let machines = rows.iter().find(|r| r.kind == SupplyKind::Machines);
            (machines.unwrap().works.unwrap().standing, rows)
        };
        assert_eq!(works(&s).0, 2, "{mode:?}");
        assert_eq!(works(&with_hidden), works(&s), "{mode:?}");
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
fn a_bought_unit_leaves_the_materials_of_the_build_in_progress_alone() {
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

    let tank = ProductionItem::Unit {
        unit: UnitKind::Tank,
    };
    let cost = economy::city_production_cost(&s, &s.cities[&c1], tank);
    s.cities.get_mut(&c1).unwrap().producing = Some(tank);
    // The Tank in progress has set aside the only 30 Machines.
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Machines, 30), (SupplyKind::Oil, 20)],
    );
    s.cities.get_mut(&c1).unwrap().production_stored = cost - 1;
    let buy = vec![crate::Order::BuyItem {
        city: c1,
        item: tank,
    }];
    assert!(
        economy::buy_blocker(&s, &s.cities[&c1], tank).is_some(),
        "the Tank in progress keeps its Machines"
    );
    let errs = crate::rules::validate_orders(&s, p0, &buy);
    assert!(!errs.is_empty(), "validate_orders must refuse second Tank");
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, buy.clone())]));
    assert_eq!(after.units_of(p0).count(), 1);
    assert_eq!(held(after.player(p0), SupplyKind::Machines), 3, "just made");

    // With 60, the city buys one and finishes the other, and both are paid for.
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Machines, 60), (SupplyKind::Oil, 20)],
    );
    assert!(crate::rules::validate_orders(&s, p0, &buy).is_empty());
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, buy)]));
    assert_eq!(after.units_of(p0).count(), 2);
    assert_eq!(held(after.player(p0), SupplyKind::Machines), 3, "just made");

    // The same holds across cities.
    let auto = ProductionItem::Unit {
        unit: UnitKind::AutonomousArmour,
    };
    let drone = ProductionItem::Unit {
        unit: UnitKind::CombatDrone,
    };
    s.cities.get_mut(&c1).unwrap().producing = Some(auto);
    s.cities.get_mut(&c1).unwrap().production_stored = 0;
    stock(&mut s, p0, &[(SupplyKind::Microchips, 30)]);
    let short = economy::buy_blocker(&s, &s.cities[&c2], drone).unwrap();
    assert!(short.contains("you have 0 free"), "{short}");
    stock(&mut s, p0, &[(SupplyKind::Microchips, 60)]);
    assert_eq!(economy::buy_blocker(&s, &s.cities[&c2], drone), None);
    let orders = vec![crate::Order::BuyItem {
        city: c2,
        item: drone,
    }];
    assert!(crate::rules::validate_orders(&s, p0, &orders).is_empty());
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, orders)]));
    assert_eq!(held(after.player(p0), SupplyKind::Microchips), 30);
    assert_eq!(after.cities[&c1].producing, Some(auto));
    assert_eq!(stockpile::free(&after, p0, SupplyKind::Microchips, None), 0);
}

#[test]
fn two_upgrades_share_one_stockpile_and_the_second_falls_back_to_machines() {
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
    stock(
        &mut s,
        p0,
        &[
            (SupplyKind::Microchips, 30),
            (SupplyKind::Machines, 30),
            (SupplyKind::Oil, 10),
        ],
    );

    // Rocket Artillery already used Microchips, so its upgrade is free and the Cavalry pays.
    let drone_or_mech = spawn_unit(
        &mut s,
        p0,
        UnitKind::RocketArtillery,
        Hex::from_offset(5, 6),
    );
    let cav = spawn_unit(&mut s, p0, UnitKind::Cavalry, Hex::from_offset(10, 6));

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
    assert_eq!(held(after.player(p0), SupplyKind::Microchips), 0);
    assert_eq!(held(after.player(p0), SupplyKind::Machines), 30);

    // The first Cavalry takes the Microchips, so the second Cavalry falls back to a Main Battle Tank.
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
    assert!(after2.player(p0).stock.is_empty());
}

#[test]
fn bomber_build_and_purchase_require_and_reserve_every_material() {
    use industry::SupplyKind::{Machines, Microchips, Munitions, Oil};
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let owner = PlayerId(0);
    let city = CityId(1);
    let rules = s.setup.rule_experiments;
    assert_eq!(
        unit_costs(rules, UnitKind::StealthBomber),
        [(Microchips, 30), (Munitions, 30), (Oil, 10)]
    );
    assert_eq!(
        upgrade_costs(rules, UnitKind::Biplane, UnitKind::Bomber),
        [(Machines, 10), (Munitions, 30)]
    );
    assert_eq!(
        upgrade_costs(rules, UnitKind::Biplane, UnitKind::Fighter),
        [(Machines, 10)]
    );
    s.player_mut(owner).techs.extend(TechId::ALL);
    s.cities
        .insert(city, bare_city(1, owner, Hex::from_offset(5, 6), true, 6));
    claim_ring(&mut s, city);
    for b in [BuildingKind::Factory, BuildingKind::MunitionsWorks] {
        economy::install_building(s.cities.get_mut(&city).unwrap(), b);
    }
    stock(&mut s, owner, &[(Machines, 30), (Munitions, 30), (Oil, 10)]);
    let item = ProductionItem::Unit {
        unit: UnitKind::Bomber,
    };
    for check in [stockpile::start_blocker, stockpile::buy_blocker] {
        assert_eq!(check(&s, &s.cities[&city], item), None);
        for (material, needs) in [(Machines, 30), (Munitions, 30), (Oil, 10)] {
            let mut short = s.clone();
            short.player_mut(owner).stock.insert(material, needs - 1);
            let why = check(&short, &short.cities[&city], item).unwrap();
            let start = format!("Needs {needs} {}: you have {}.", material.name(), needs - 1);
            assert!(why.starts_with(&start), "{why}");
        }
    }
    s.cities.get_mut(&city).unwrap().producing = Some(item);
    for material in [Machines, Munitions, Oil] {
        assert_eq!(stockpile::free(&s, owner, material, None), 0);
    }
    assert_eq!(stockpile::start_blocker(&s, &s.cities[&city], item), None);
    assert!(stockpile::buy_blocker(&s, &s.cities[&city], item).is_some());
}

#[test]
fn aircraft_upgrades_pay_for_new_materials_only_and_need_no_local_factory() {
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
    let plane = s.aircraft[0].id;
    let upgrade = |plane, to| vec![crate::Order::UpgradeAircraft { plane, to }];
    let refusal = |s: &GameState, orders: &[crate::Order]| {
        let errors = crate::rules::validate_orders(s, p0, orders);
        errors.first().map(|e| e.message.clone())
    };

    // A Biplane already paid 20 of the Fighter's 30 Machines. No Factory is needed.
    stock(&mut s, p0, &[(SupplyKind::Machines, 10)]);
    assert_eq!(
        industry::factory_blocker(&s, &s.cities[&c1], UnitKind::Fighter),
        Some(industry::NEEDS_WORKING_FACTORY)
    );
    let to_fighter = upgrade(plane, Some(UnitKind::Fighter));
    assert_eq!(refusal(&s, &to_fighter), None);
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, to_fighter)]));
    assert_eq!(after.aircraft[0].kind, UnitKind::Fighter);

    // The Bomber needs Munitions as well.
    let to_bomber = upgrade(plane, Some(UnitKind::Bomber));
    let why = refusal(&s, &to_bomber).unwrap();
    assert!(why.contains("30 Munitions"), "{why}");
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, to_bomber.clone())]));
    assert_eq!(after.aircraft[0].kind, UnitKind::Biplane);
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Machines, 10), (SupplyKind::Munitions, 30)],
    );
    assert_eq!(refusal(&s, &to_bomber), None);
    let (mut bomber, _) = resolve_turn(&s, &BTreeMap::from([(p0, to_bomber)]));
    assert_eq!(bomber.aircraft[0].kind, UnitKind::Bomber);
    assert_eq!(held(bomber.player(p0), SupplyKind::Munitions), 0);

    // A Jet Bomber pays for its Microchips only.
    let jet = data::unit_stats(UnitKind::JetBomber).requires.unwrap();
    bomber.player_mut(p0).techs.insert(jet);
    bomber
        .player_mut(p0)
        .techs
        .remove(&data::unit_stats(UnitKind::StealthBomber).requires.unwrap());
    let to_jet = upgrade(plane, None);
    assert!(refusal(&bomber, &to_jet).unwrap().contains("Microchips"));
    stock(&mut bomber, p0, &[(SupplyKind::Microchips, 30)]);
    assert_eq!(refusal(&bomber, &to_jet), None);
    let (after, _) = resolve_turn(&bomber, &BTreeMap::from([(p0, to_jet)]));
    assert_eq!(after.aircraft[0].kind, UnitKind::JetBomber);
    assert_eq!(held(after.player(p0), SupplyKind::Microchips), 0);

    // Two planes cannot both spend the same 30 Munitions, in planning or in resolution.
    crate::rules::air::base_new(&mut s, c1, UnitKind::Biplane);
    let second = s.aircraft[1].id;
    s.player_mut(p0).stock.insert(SupplyKind::Machines, 20);
    let both = [plane, second].map(|plane| crate::Order::UpgradeAircraft {
        plane,
        to: Some(UnitKind::Bomber),
    });
    let errors = crate::rules::validate_orders(&s, p0, &both);
    assert_eq!(errors.iter().map(|e| e.index).collect::<Vec<_>>(), [1]);
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, both.to_vec())]));
    let kind = |id| after.aircraft.iter().find(|a| a.id == id).unwrap().kind;
    assert_eq!(
        (kind(plane), kind(second)),
        (UnitKind::Bomber, UnitKind::Biplane)
    );
    assert_eq!(held(after.player(p0), SupplyKind::Munitions), 0);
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
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Steel, 70), (SupplyKind::Coal, 50)],
    );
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

    let donor = v_full
        .cities
        .iter()
        .find(|c| c.id == c1)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    let card = donor
        .options
        .iter()
        .find(|o| Some(o.item) == donor.producing)
        .unwrap();
    assert_eq!(card.yields.total.gold, donor.yields.total.gold);
    assert_eq!(
        v_full.economy.gold_per_turn.total,
        res_full_export.player(p0).gold - s.player(p0).gold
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
fn upgrade_validation_sees_what_earlier_upgrades_spent() {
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
    // One upgrade's worth of Microchips and one of Steel. The Crossbowman, first in the list, takes
    // the Microchips; the Horseman is then planned as Cavalry for the Steel.
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Microchips, 30), (SupplyKind::Steel, 20)],
    );
    let xbow = spawn_unit(&mut s, p0, UnitKind::Crossbowman, Hex::from_offset(5, 6));
    let horse = spawn_unit(&mut s, p0, UnitKind::Horseman, Hex::from_offset(5, 5));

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

    // One Gold short of both: planning refuses the Cavalry, as resolution does.
    let mut s_short = s.clone();
    s_short.player_mut(p0).gold = xbow_cost + cav_cost - 1;
    let errs_short = crate::rules::validate_orders(&s_short, p0, &orders);
    assert_eq!(
        errs_short.len(),
        1,
        "expected the Cavalry upgrade to be refused, got: {errs_short:?}"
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
    assert!(res_ok.player(p0).stock.is_empty());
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
fn an_early_tank_pays_microchips_for_autonomous_armour_or_machines_for_a_main_battle_tank() {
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
    let early = spawn_unit(&mut s, p0, UnitKind::EarlyTank, Hex::from_offset(5, 6));
    let up = vec![crate::Order::UpgradeUnit { unit: early }];
    let card = |s: &GameState| {
        let v = player_view(s, p0);
        v.units.iter().find(|u| u.id == early).unwrap().clone()
    };

    // With 30 Microchips it becomes Autonomous Armour and pays them.
    stock(&mut s, p0, &[(SupplyKind::Microchips, 30)]);
    let ok = card(&s);
    assert_eq!(ok.upgrade_to, Some(UnitKind::AutonomousArmour));
    assert_eq!(ok.upgrade_supply_blocker, None);
    assert_eq!(ok.upgrade_cost, Some(390));
    assert!(crate::rules::validate_orders(&s, p0, &up).is_empty());
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, up.clone())]));
    assert_eq!(after.units[&early].kind, UnitKind::AutonomousArmour);
    assert_eq!(held(after.player(p0), SupplyKind::Microchips), 0);

    // Without them it stops at the Main Battle Tank, for 10 more Machines.
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Microchips, 29), (SupplyKind::Machines, 10)],
    );
    let short = card(&s);
    assert_eq!(short.upgrade_to, Some(UnitKind::MainBattleTank));
    assert_eq!(short.upgrade_supply_blocker, None);
    assert_eq!(
        short.upgrade_held_back.unwrap().supply_need,
        Some(SupplyKind::Microchips)
    );
    assert!(crate::rules::validate_orders(&s, p0, &up).is_empty());
    let (after, _) = resolve_turn(&s, &BTreeMap::from([(p0, up)]));
    assert_eq!(after.units[&early].kind, UnitKind::MainBattleTank);
    assert_eq!(held(after.player(p0), SupplyKind::Microchips), 29);
    assert_eq!(held(after.player(p0), SupplyKind::Machines), 0);
}

fn fab_empire() -> (GameState, PlayerId, CityId) {
    let mut s = industry_sandbox([Faction::Switzerland, Faction::Rome]);
    let p = PlayerId(0);
    s.player_mut(p).techs.extend(TechId::ALL);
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
    (s, p, c)
}

#[test]
fn a_held_back_mounted_upgrade_names_the_material_it_waits_for() {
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
    let horse = spawn_unit(&mut s, p0, UnitKind::Horseman, Hex::from_offset(5, 6));

    // Case 1: Steel only. The Horseman stops at Cavalry and waits for Microchips.
    stock(&mut s, p0, &[(SupplyKind::Steel, 20)]);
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

    // Case 2: Remove AutonomousSystems (newest = MainBattleTank) =>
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
        "the shortage is Machines, not Oil: {:?}",
        u2.upgrade_held_back
    );

    // Case 3: Machines but no Microchips. It becomes a Main Battle Tank, and the hint points at the
    // raw resource behind the chips.
    let mut no_silicon = s.clone();
    stock(
        &mut no_silicon,
        p0,
        &[(SupplyKind::Machines, 30), (SupplyKind::Oil, 10)],
    );
    let v3 = player_view(&no_silicon, p0);
    let u3 = v3.units.iter().find(|u| u.id == horse).unwrap();
    assert_eq!(u3.upgrade_to, Some(UnitKind::MainBattleTank));
    let held = u3
        .upgrade_held_back
        .as_ref()
        .expect("the Autonomous Armour still waits for Microchips");
    assert_eq!(held.to, UnitKind::AutonomousArmour);
    assert_eq!(held.need, Resource::Silicon);

    // Case 4: Microchips take it all the way.
    let mut full = s;
    stock(&mut full, p0, &[(SupplyKind::Microchips, 30)]);
    let v4 = player_view(&full, p0);
    let u4 = v4.units.iter().find(|u| u.id == horse).unwrap();
    assert_eq!(u4.upgrade_to, Some(UnitKind::AutonomousArmour));
    assert_eq!(u4.upgrade_held_back, None);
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
        s.cities.get_mut(&FIELDS).unwrap().producing = None;
        check(&s, &[Factory, HaberBoschPlant], Some(Factory));
        install(&mut s, FIELDS, Workshop);
        s.setup.industry = false;
        s.setup.rule_experiments.industry = false;
        stock(&mut s, OWNER, &[(SupplyKind::Iron, 10)]);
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
    }

    #[test]
    fn a_plants_niter_piles_up_and_pays_for_the_works_once() {
        let mut s = fixture();
        farm_tiles(&mut s);
        // The plant and the Factory it needs burn all the Coal there is, and the plant uses Iron.
        stock(
            &mut s,
            OWNER,
            &[(SupplyKind::Coal, 60), (SupplyKind::Iron, 60)],
        );
        let short = stockpile::start_blocker(&s, &s.cities[&FIELDS], WORKS).unwrap();
        assert!(short.starts_with("Needs 20 Niter: you have 0."), "{short}");
        let buy = Order::BuyItem {
            city: FACTORY,
            item: PLANT,
        };
        assert!(crate::rules::validate_orders(&s, OWNER, std::slice::from_ref(&buy)).is_empty());
        let (mut s, _) = resolve_turn(&s, &BTreeMap::from([(OWNER, vec![buy])]));
        assert!(industry::city_has_working_factory(&s, &s.cities[&FACTORY]));
        assert_eq!(income(&s, OWNER, SupplyKind::Niter), 3);
        assert_eq!(held(s.player(OWNER), SupplyKind::Niter), 3);
        for _ in 0..6 {
            assert!(stockpile::start_blocker(&s, &s.cities[&FIELDS], WORKS).is_some());
            s = resolve_turn(&s, &BTreeMap::new()).0;
        }
        assert_eq!(held(s.player(OWNER), SupplyKind::Niter), 21);
        let order = Order::SetProduction {
            city: FIELDS,
            item: WORKS,
        };
        let (mut s, _) = resolve_turn(&s, &BTreeMap::from([(OWNER, vec![order])]));
        assert_eq!(s.cities[&FIELDS].producing, Some(WORKS));
        assert_eq!(held(s.player(OWNER), SupplyKind::Niter), 24);
        assert_eq!(stockpile::free(&s, OWNER, SupplyKind::Niter, None), 4);
        let cost = economy::city_production_cost(&s, &s.cities[&FIELDS], WORKS);
        s.cities.get_mut(&FIELDS).unwrap().production_stored = cost - 1;
        let (done, _) = resolve_turn(&s, &BTreeMap::new());
        assert!(
            done.cities[&FIELDS]
                .buildings
                .has_building(BuildingKind::FertilizerWorks)
        );
        assert_eq!(held(done.player(OWNER), SupplyKind::Niter), 7);
        let (later, _) = resolve_turn(&done, &BTreeMap::new());
        assert_eq!(
            held(later.player(OWNER), SupplyKind::Niter),
            10,
            "no upkeep"
        );
    }

    #[test]
    fn a_plant_stops_the_citys_steel_from_the_start_and_pays_niter_when_it_stands() {
        let mut s = fixture();
        stock(&mut s, OWNER, &[(SupplyKind::Iron, 20)]);
        let gains = |s: &GameState| {
            (
                income(s, OWNER, SupplyKind::Steel),
                income(s, OWNER, SupplyKind::Niter),
            )
        };
        // The Forge makes 3 and the Factory uses 2.
        assert_eq!(gains(&s), (1, 0));
        s.cities.get_mut(&FACTORY).unwrap().producing = Some(PLANT);
        assert_eq!(gains(&s), (0, 0));
        s.cities.get_mut(&FACTORY).unwrap().producing = None;
        install(&mut s, FACTORY, BuildingKind::HaberBoschPlant);
        assert_eq!(gains(&s), (0, 3));
    }

    #[test]
    fn a_plant_pays_niter_while_its_city_works_and_the_works_never_idle() {
        let mut s = fixture();
        farm_tiles(&mut s);
        install(&mut s, FACTORY, BuildingKind::HaberBoschPlant);
        install(&mut s, FIELDS, BuildingKind::FertilizerWorks);
        for (resistance, niter) in [(0, 3), (1, 0), (0, 3)] {
            s.cities.get_mut(&FACTORY).unwrap().resistance = resistance;
            assert_eq!(income(&s, OWNER, SupplyKind::Niter), niter);
            assert!(resources::building_is_working(
                &s,
                &s.cities[&FIELDS],
                BuildingKind::FertilizerWorks
            ));
        }
        // The plant stops without Iron.
        drop_deposits(&mut s, OWNER, Resource::Iron);
        s.player_mut(OWNER).stock.remove(&SupplyKind::Iron);
        assert_eq!(income(&s, OWNER, SupplyKind::Niter), 0);
    }

    #[test]
    fn captured_plant_only_supplies_new_owner_after_resistance() {
        let mut s = fixture();
        let captor = PlayerId(1);
        s.player_mut(captor).techs.extend(TechId::ALL);
        install(&mut s, FACTORY, BuildingKind::HaberBoschPlant);
        crate::rules::test_support::annex(&mut s, FACTORY, captor);
        assert!(s.cities[&FACTORY].resistance > 0);
        assert_eq!(income(&s, OWNER, SupplyKind::Niter), 0);
        assert_eq!(income(&s, captor, SupplyKind::Niter), 0);
        s.cities.get_mut(&FACTORY).unwrap().resistance = 0;
        assert_eq!(income(&s, captor, SupplyKind::Niter), 3);
        stock(&mut s, captor, &[(SupplyKind::Iron, 20)]);
        assert_eq!(income(&s, captor, SupplyKind::Steel), 0, "ammonia instead");
    }
}

#[test]
fn forge_steel_chain_early_cost_pop_gate_and_indirect_fire_name() {
    let mut s = industry_sandbox([Faction::Germany, Faction::Rome]);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0)
        .techs
        .extend([TechId::BronzeWorking, TechId::Mining, TechId::IronWorking]);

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

    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], forge, true),
        None
    );
    s.cities.get_mut(&c1).unwrap().population = 2;
    assert!(economy::production_blocker(&s, &s.cities[&c1], forge, true).is_some());

    // A Forge turns 2 Iron and 1 Coal into 3 Steel, and the Factory uses 2 of them.
    s.cities.get_mut(&c1).unwrap().population = 6;
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Forge);
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Steel, 50), (SupplyKind::Coal, 52)],
    );
    let gains = |s: &GameState| {
        [SupplyKind::Iron, SupplyKind::Coal, SupplyKind::Steel].map(|kind| income(s, p0, kind))
    };
    assert_eq!(gains(&s), [0, -1, 3], "the Mine brings 2 Iron");
    s.player_mut(p0).techs.insert(TechId::Industrialization);
    let factory = ProductionItem::Building {
        building: BuildingKind::Factory,
    };
    assert_eq!(stockpile::start_blocker(&s, &s.cities[&c1], factory), None);
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::Factory);
    assert_eq!(gains(&s), [0, -2, 1]);
}

#[test]
fn industry_prepares_both_inputs_before_gunpowder_units() {
    use UnitKind::*;
    use industry::SupplyKind::{Machines, Microchips, Munitions, Oil, Steel};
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
        Some(TechId::IronWorking)
    );
    assert_eq!(
        data::building_requires(rules, BuildingKind::MunitionsWorks),
        Some(TechId::Gunpowder)
    );
    assert_eq!(
        unit_costs(standard, Musketman),
        [(industry::SupplyKind::Niter, 10)]
    );
    // Later units cost more of the same good.
    for (unit, costs) in [
        (Crossbowman, vec![(Steel, 10)]),
        (Knight, vec![(Steel, 10)]),
        (Cuirassier, vec![(Steel, 10)]),
        (Cavalry, vec![(Steel, 20)]),
        (Musketman, vec![(Munitions, 10)]),
        (Arquebusier, vec![(Munitions, 10)]),
        (FieldCannon, vec![(Munitions, 20)]),
        (Rifleman, vec![(Munitions, 20)]),
        (Howitzer, vec![(Munitions, 20)]),
        (TrenchInfantry, vec![(Munitions, 20)]),
        (Artillery, vec![(Munitions, 30)]),
        (Infantry, vec![(Munitions, 30)]),
        (EarlyTank, vec![(Machines, 20), (Oil, 10)]),
        (Tank, vec![(Machines, 30), (Oil, 10)]),
        (RocketArtillery, vec![(Microchips, 30), (Munitions, 30)]),
    ] {
        assert_eq!(unit_costs(rules, unit), costs, "{unit:?}");
    }
    assert_eq!(
        upgrade_costs(rules, Crossbowman, Arquebusier),
        [(Munitions, 10)]
    );
    assert!(upgrade_costs(rules, Musketman, Arquebusier).is_empty());
    assert_eq!(upgrade_costs(rules, Musketman, Rifleman), [(Munitions, 10)]);
}

#[test]
fn a_munitions_works_stands_alone_and_uses_no_niter_or_coal() {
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
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&c1], mw, true),
        None
    );
    economy::install_building(s.cities.get_mut(&c1).unwrap(), BuildingKind::MunitionsWorks);

    put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Niter);
    stock(
        &mut s,
        p0,
        &[(SupplyKind::Niter, 10), (SupplyKind::Iron, 10)],
    );
    let recipe = industry::recipe(SupplyKind::Munitions);
    assert_eq!(income(&s, p0, SupplyKind::Munitions), recipe.makes);
    // The deposit brings 1.
    let used = stockpile::amount_of(recipe.uses, SupplyKind::Niter);
    assert_eq!(income(&s, p0, SupplyKind::Niter), 1 - used);
}

#[test]
fn upgrades_pay_only_what_the_old_unit_did_not() {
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

    stock(
        &mut s,
        p0,
        &[
            (SupplyKind::Machines, 20),
            (SupplyKind::Oil, 10),
            (SupplyKind::Munitions, 10),
        ],
    );
    let cav = spawn_unit(&mut s, p0, UnitKind::Cavalry, Hex::from_offset(4, 4));
    let musk1 = spawn_unit(&mut s, p0, UnitKind::Musketman, Hex::from_offset(5, 4));

    // View shows both upgrades cleanly with ONLY their direct manufactured SupplyKind!
    let v = player_view(&s, p0);
    let u_cav = v.units.iter().find(|u| u.id == cav).unwrap();
    assert_eq!(u_cav.upgrade_to, Some(UnitKind::EarlyTank));
    assert_eq!(u_cav.upgrade_supply_blocker, None);
    assert_eq!(
        pairs(&u_cav.upgrade_supply_needs),
        [(SupplyKind::Machines, 20), (SupplyKind::Oil, 10)]
    );

    let u_musk = v.units.iter().find(|u| u.id == musk1).unwrap();
    assert_eq!(u_musk.upgrade_to, Some(UnitKind::Rifleman));
    assert_eq!(u_musk.upgrade_supply_blocker, None);
    // The Musketman already paid 10 of the Rifleman's 20.
    assert_eq!(
        pairs(&u_musk.upgrade_supply_needs),
        [(SupplyKind::Munitions, 10)]
    );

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
    assert!(after.player(p0).stock.is_empty());
}

#[test]
fn steam_power_and_electricity_make_mines_dig_faster() {
    for (faction, times) in [(Faction::Rome, 1), (Faction::Germany, 2)] {
        let mut s = industry_sandbox([faction, Faction::Switzerland]);
        let p0 = PlayerId(0);
        let c1 = CityId(1);
        s.cities
            .insert(c1, bare_city(1, p0, Hex::from_offset(4, 4), true, 4));
        claim_ring(&mut s, c1);
        put_deposit(&mut s, p0, c1, Hex::from_offset(3, 4), Resource::Iron);
        put_deposit(&mut s, p0, c1, Hex::from_offset(5, 4), Resource::Coal);
        put_deposit(&mut s, p0, c1, Hex::from_offset(4, 3), Resource::Oil);
        s.player_mut(p0)
            .techs
            .extend([TechId::Mining, TechId::IronWorking]);
        let revealed = resources::revealed_by(s.setup.rule_experiments, Resource::Oil);
        s.player_mut(p0).techs.extend(revealed);
        let gains = |s: &GameState| {
            [SupplyKind::Iron, SupplyKind::Coal, SupplyKind::Oil].map(|kind| income(s, p0, kind))
        };
        s.player_mut(p0).techs.remove(&TechId::SteamPower);
        assert_eq!(gains(&s), [1, 1, 1].map(|n| n * times));
        s.player_mut(p0).techs.insert(TechId::SteamPower);
        assert_eq!(gains(&s), [2, 2, 1].map(|n| n * times));
        s.player_mut(p0).techs.insert(TechId::Electricity);
        assert_eq!(gains(&s), [3, 3, 2].map(|n| n * times));

        // An unimproved deposit pays nothing.
        s.map.get_mut(Hex::from_offset(3, 4)).unwrap().improved = false;
        assert_eq!(gains(&s)[0], 0);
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

    // Classical Phalangite, Cataphract, and Medieval Pikeman need zero Iron/Steel.
    for u in [
        UnitKind::Phalangite,
        UnitKind::Cataphract,
        UnitKind::Pikeman,
    ] {
        assert_eq!(
            stockpile::start_blocker(&s, &s.cities[&c1], ProductionItem::Unit { unit: u }),
            None
        );
    }
    let phalangite = spawn_unit(&mut s, p0, UnitKind::Phalangite, Hex::from_offset(4, 4));
    let cataphract = spawn_unit(&mut s, p0, UnitKind::Cataphract, Hex::from_offset(4, 5));

    // Horse-mounted units cannot equip Siege even with Steel (#5384).
    stock(&mut s, p0, &[(SupplyKind::Steel, 10)]);
    let mounted_siege = vec![crate::Order::UpgradeSiege { unit: cataphract }];
    let mounted_errs = crate::rules::validate_orders(&s, p0, &mounted_siege);
    assert_eq!(mounted_errs.len(), 1);
    assert!(mounted_errs[0].message.contains("cannot have Siege"));

    // Equipping Siege on a melee unit without a Forge/Steel is blocked for Steel.
    s.player_mut(p0).stock.clear();
    let siege_order = vec![crate::Order::UpgradeSiege { unit: phalangite }];
    assert!(!crate::rules::validate_orders(&s, p0, &siege_order).is_empty());

    // 10 Steel pay for it, once.
    stock(&mut s, p0, &[(SupplyKind::Steel, 10)]);
    assert!(crate::rules::validate_orders(&s, p0, &siege_order).is_empty());
    let (after_siege, _) = resolve_turn(&s, &BTreeMap::from([(p0, siege_order)]));
    assert!(after_siege.units[&phalangite].siege);
    assert!(after_siege.player(p0).stock.is_empty());
    let (later, _) = resolve_turn(&after_siege, &BTreeMap::new());
    assert!(later.units[&phalangite].siege);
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
    stock(&mut s, p0, &[(SupplyKind::Munitions, 10)]);
    let musket_item = ProductionItem::Unit {
        unit: UnitKind::Musketman,
    };
    assert_eq!(
        stockpile::buy_blocker(&s, &s.cities[&c1], musket_item),
        None
    );
    s.cities.get_mut(&c1).unwrap().producing = Some(musket_item);

    assert!(
        stockpile::buy_blocker(&s, &s.cities[&c1], musket_item).is_some(),
        "the Musketman in training keeps its 10 Munitions"
    );
}
