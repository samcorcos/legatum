use legatum_core::experiments::{FactionRule, FactionRuleSet};
use legatum_core::*;
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn test_game(factions: &[(Faction, u8)]) -> GameState {
    let setup = GameSetup {
        seed: 42,
        width: 18,
        height: 14,
        players: factions
            .iter()
            .enumerate()
            .map(|(i, &(faction, team))| PlayerSetup {
                name: format!("P{i}"),
                faction,
                team: TeamId(team),
                is_human: true,
                difficulty: AiDifficulty::Normal,
                search: false,
                experimental: false,
            })
            .collect(),
        rule_experiments: Default::default(),
        turn_limit: None,
        legacy_all_war: true,
        barbarians: false,
        ai_alliances: false,
        deals: false,
        industry: false,
    };
    let mut s = new_game(&setup);
    s.units.clear();
    s.cities.clear();
    for t in &mut s.map.tiles {
        t.terrain = Terrain::Grassland;
        t.resource = None;
        t.owner = None;
        t.city = None;
        t.improved = false;
        t.terrain_improvement = None;
        t.pillaged = false;
        t.road = 0;
        t.ruin = false;
        t.river = 0;
    }
    s
}

fn found(s: &mut GameState, owner: PlayerId, pos: Hex, pop: i32) -> CityId {
    let settler = game::spawn_unit(s, owner, UnitKind::Settler, pos);
    let mut ev = Vec::new();
    let id = rules::cities::found_city(s, settler, &mut ev).expect("found city");
    s.cities.get_mut(&id).unwrap().population = pop;
    id
}

fn step(s: GameState, orders: BTreeMap<PlayerId, Vec<Order>>) -> (GameState, Vec<Event>) {
    resolve_turn(&s, &orders)
}

#[test]
fn mass_conscription_cuts_land_military_cost_by_75_percent_and_leaves_scouts_and_aircraft_alone() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c_ru = found(&mut s, P0, Hex::from_offset(4, 4), 3);
    let _c_de = found(&mut s, P1, Hex::from_offset(12, 10), 3);

    // Check Ancient land military before unlocking later eras (obsolete units aren't buyable).
    for kind in [UnitKind::Spearman, UnitKind::Archer, UnitKind::Horseman] {
        let item = ProductionItem::Unit { unit: kind };
        let base = data::unit_stats(kind).cost;
        let ru_prod = economy::production_cost(&s, P0, item);
        assert_eq!(ru_prod, base * 25 / 100, "{kind:?} should cost 25% Prod");
        let ru_buy = economy::buy_cost_for(&s, &s.cities[&c_ru], item).unwrap();
        assert_eq!(
            ru_buy,
            (base * 25 / 100) * 2,
            "{kind:?} should cost 25% Gold"
        );
        assert!(economy::consumes_population(&s, P0, item));
    }

    // Check ordinary Cavalry (Industrial) and modern units with all techs except discounts.
    for tech in TechId::ALL {
        s.player_mut(P0).techs.insert(tech);
        s.player_mut(P1).techs.insert(tech);
    }
    s.player_mut(P0).techs.remove(&TechId::MilitaryScience);
    s.player_mut(P1).techs.remove(&TechId::MilitaryScience);
    s.player_mut(P0).techs.remove(&TechId::Banking);
    s.player_mut(P1).techs.remove(&TechId::Banking);

    let cav = ProductionItem::Unit {
        unit: UnitKind::Cavalry,
    };
    assert_eq!(
        economy::production_cost(&s, P0, cav),
        data::unit_stats(UnitKind::Cavalry).cost * 25 / 100
    );
    assert!(economy::consumes_population(&s, P0, cav));

    for kind in [UnitKind::Scout, UnitKind::Biplane, UnitKind::Fighter] {
        let item = ProductionItem::Unit { unit: kind };
        let base = data::unit_stats(kind).cost;
        assert_eq!(
            economy::production_cost(&s, P0, item),
            base,
            "{kind:?} Prod unchanged"
        );
        assert!(!economy::consumes_population(&s, P0, item));
    }
}

#[test]
fn mass_conscription_requires_pop_2_consumes_pop_on_train_and_buy_and_banks_on_pop_1() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c = found(&mut s, P0, Hex::from_offset(4, 4), 1);
    let _c_de = found(&mut s, P1, Hex::from_offset(12, 10), 2);
    s.player_mut(P0).gold = 500;

    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let scout = ProductionItem::Unit {
        unit: UnitKind::Scout,
    };

    // At pop 1: Spearman blocked for both production and purchase; Scout allowed.
    assert!(economy::production_blocker(&s, &s.cities[&c], spear, true).is_some());
    assert!(economy::buy_blocker(&s, &s.cities[&c], spear).is_some());
    assert!(economy::production_blocker(&s, &s.cities[&c], scout, true).is_none());
    assert!(economy::buy_blocker(&s, &s.cities[&c], scout).is_none());

    // Set pop 3 and advance one quiet turn so territory claims its 2 grown tiles.
    s.cities.get_mut(&c).unwrap().population = 3;
    s.cities.get_mut(&c).unwrap().food_stored = 0;
    let mut empty = BTreeMap::new();
    empty.insert(P0, vec![]);
    empty.insert(P1, vec![]);
    let (mut s, _) = step(s, empty.clone());
    assert_eq!(s.cities[&c].population, 3);
    assert_eq!(s.cities[&c].grown_tiles.len(), 2);

    // Buying a Spearman consumes 1 pop (3 -> 2) and releases 1 grown tile via settle_territory.
    s.cities.get_mut(&c).unwrap().food_stored = 0;
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::BuyItem {
            city: c,
            item: spear,
        }],
    );
    orders.insert(P1, vec![]);
    let (mut s, _) = step(s, orders);
    assert_eq!(s.cities[&c].population, 2);
    assert_eq!(s.cities[&c].grown_tiles.len(), 1);
    assert_eq!(
        s.units_of(P0)
            .filter(|u| u.kind == UnitKind::Spearman)
            .count(),
        1
    );

    // Training a Spearman to completion consumes 1 pop (2 -> 1) and releases the last grown tile.
    let cost = economy::production_cost(&s, P0, spear);
    s.cities.get_mut(&c).unwrap().producing = Some(spear);
    s.cities.get_mut(&c).unwrap().production_stored = cost;
    s.cities.get_mut(&c).unwrap().food_stored = 0;
    let (mut s, _) = step(s, empty.clone());
    assert_eq!(s.cities[&c].population, 1);
    assert_eq!(s.cities[&c].grown_tiles.len(), 0);
    assert_eq!(
        s.units_of(P0)
            .filter(|u| u.kind == UnitKind::Spearman)
            .count(),
        2
    );

    // If a city falls to pop 1 while training a land military unit, its progress is banked and
    // production clears so the city asks for a new build.
    s.cities.get_mut(&c).unwrap().population = 1;
    s.cities.get_mut(&c).unwrap().producing = Some(spear);
    s.cities.get_mut(&c).unwrap().production_stored = 10;
    s.cities.get_mut(&c).unwrap().food_stored = 0;
    let (s, events) = step(s, empty);
    assert_eq!(s.cities[&c].producing, None);
    assert_eq!(s.cities[&c].banked(spear), 10);
    assert!(
        events.iter().any(
            |e| matches!(e, Event::OrderFailed { player, reason } if *player == P0 && reason.contains("stays banked"))
        ),
        "expected banked notice, got {events:?}"
    );
}

#[test]
fn zemstvo_replaces_mill_with_4_food_and_1_prod_and_respects_ablation() {
    assert_eq!(
        data::building_name_for(Faction::Russia, BuildingKind::Mill),
        "Zemstvo"
    );
    let stats = data::building_stats_for(Faction::Russia, BuildingKind::Mill);
    assert_eq!(stats.cost, data::building_stats(BuildingKind::Mill).cost);
    assert_eq!(stats.yields, Yields::new(4, 1, 0, 0));

    let off = FactionRuleSet::from_iter([FactionRule::RussiaZemstvo]);
    let ablated = data::building_stats_for_rules(off, Faction::Russia, BuildingKind::Mill);
    assert_eq!(ablated.yields, Yields::new(3, 0, 0, 0));
}

#[test]
fn russia_ablation_switches_work() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    let c = found(&mut s, P0, Hex::from_offset(4, 4), 1);
    let _c_de = found(&mut s, P1, Hex::from_offset(12, 10), 2);
    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };

    s.setup.rule_experiments.faction_rules_off =
        FactionRuleSet::from_iter([FactionRule::RussiaConscription]);
    assert_eq!(
        economy::production_cost(&s, P0, spear),
        data::unit_stats(UnitKind::Spearman).cost
    );
    assert!(economy::production_blocker(&s, &s.cities[&c], spear, true).is_none());
}

#[test]
fn conscription_purchase_only_shrinks_and_never_claims_new_tiles_on_underclaimed_city() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    // Pop 4 city with 0 grown tiles (under-claimed, e.g. boxed in earlier and now surrounded by free land).
    let c = found(&mut s, P0, Hex::from_offset(5, 5), 4);
    let _c_de = found(&mut s, P1, Hex::from_offset(14, 10), 2);
    s.player_mut(P0).gold = 500;
    assert_eq!(s.cities[&c].grown_tiles.len(), 0);

    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let mut events = Vec::new();
    rules::cities::apply_city_orders(
        &mut s,
        P0,
        &[Order::BuyItem {
            city: c,
            item: spear,
        }],
        &mut events,
    );
    // Population dropped 4 -> 3, and NO new tile was claimed early during purchase resolution.
    assert_eq!(s.cities[&c].population, 3);
    assert_eq!(s.cities[&c].grown_tiles.len(), 0);
}

#[test]
fn research_unlock_preview_reflects_mass_conscription_cost_and_pop_gate() {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Germany, 1)]);
    // City 1: pop 1 (cannot train land military conscripts).
    let pop1 = found(&mut s, P0, Hex::from_offset(3, 3), 1);
    // City 2: pop 2 (can train land military conscripts).
    let pop2 = found(&mut s, P0, Hex::from_offset(9, 4), 2);
    let _c_de = found(&mut s, P1, Hex::from_offset(14, 10), 2);

    let unlocks = legatum_core::research::tech_unlocks(&s, P0);
    let comp = unlocks
        .iter()
        .find(|u| {
            u.tech == TechId::Engineering
                && u.item
                    == ProductionItem::Unit {
                        unit: UnitKind::CompositeArcher,
                    }
        })
        .expect("Engineering should unlock Composite Archer");

    // Mass Conscription halves Composite Archer's listed cost (90 -> 45) and appears in breakdown.
    let expected_cost = economy::production_cost(
        &s,
        P0,
        ProductionItem::Unit {
            unit: UnitKind::CompositeArcher,
        },
    );
    assert_eq!(comp.cost, expected_cost);
    assert_eq!(comp.cost_breakdown.total, expected_cost);
    assert!(
        comp.cost_breakdown
            .parts
            .iter()
            .any(|(label, amount)| label.contains("Mass Conscription") && *amount < 0),
        "expected Mass Conscription discount line in breakdown, got {:?}",
        comp.cost_breakdown
    );
    assert_eq!(comp.min_population, 2);

    // Pop-1 Russian city is blocked and has no build_turns ETA; pop-2 Russian city is eligible.
    let c1 = comp.cities.iter().find(|c| c.city == pop1).unwrap();
    assert_eq!(c1.blocker.as_deref(), Some("Needs population 2"));
    assert_eq!(c1.build_turns, None);

    let c2 = comp.cities.iter().find(|c| c.city == pop2).unwrap();
    assert_eq!(c2.blocker, None);
    assert!(c2.build_turns.is_some());

    // With Military Science researched and Rifling pending, stacked -50% + -10% discounts
    // in `cost_breakdown` must sum to the exact headline cost (290 -> 145 -> 130).
    s.player_mut(P0).techs.insert(TechId::MilitaryScience);
    let unlocks_ms = legatum_core::research::tech_unlocks(&s, P0);
    let rifle = unlocks_ms
        .iter()
        .find(|u| {
            u.tech == TechId::Rifling
                && u.item
                    == ProductionItem::Unit {
                        unit: UnitKind::Rifleman,
                    }
        })
        .expect("Rifling should unlock Rifleman");
    let expected_rifle = economy::production_cost(
        &s,
        P0,
        ProductionItem::Unit {
            unit: UnitKind::Rifleman,
        },
    );
    assert_eq!(rifle.cost, expected_rifle);
    assert_eq!(rifle.cost_breakdown.total, expected_rifle);
    assert!(
        rifle
            .cost_breakdown
            .parts
            .iter()
            .any(|(label, amount)| label.contains("Mass Conscription") && *amount < 0),
        "expected Mass Conscription line in Rifleman breakdown, got {:?}",
        rifle.cost_breakdown
    );
    assert!(
        rifle
            .cost_breakdown
            .parts
            .iter()
            .any(|(label, amount)| label.contains("Military Science") && *amount < 0),
        "expected Military Science line in Rifleman breakdown, got {:?}",
        rifle.cost_breakdown
    );
}

#[test]
fn russia_capital_starts_at_population_2_and_can_queue_a_spearman_on_turn_1() {
    let spear = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let mut setup = GameSetup::standard(77, [Faction::Russia, Faction::Rome]);
    let s = new_game(&setup);
    let capital = |s: &GameState, p: PlayerId| s.capital_of(p).expect("capital").id;
    let ru = capital(&s, P0);
    let ro = capital(&s, P1);
    // Russia's capital is population 2 with its second tile claimed, as if it had grown.
    assert_eq!(s.cities[&ru].population, 2);
    assert_eq!(s.cities[&ru].grown_tiles.len(), 1);
    assert_eq!(s.cities[&ru].food_stored, 0);
    // Other factions still start at 1.
    assert_eq!(s.cities[&ro].population, 1);
    assert!(s.cities[&ro].grown_tiles.is_empty());
    // Mass Conscription's population gate is met on turn 1: a Spearman can be queued.
    assert!(economy::production_blocker(&s, &s.cities[&ru], spear, true).is_none());
    let mut orders = BTreeMap::new();
    orders.insert(
        P0,
        vec![Order::SetProduction {
            city: ru,
            item: spear,
        }],
    );
    orders.insert(P1, vec![]);
    let (next, events) = step(s, orders);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player, .. } if *player == P0)),
        "{events:?}"
    );
    assert_eq!(next.cities[&ru].producing, Some(spear));

    // Ablated: the ordinary population-1 start, and the Spearman is blocked.
    setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::RussiaStartPopulation);
    let off = new_game(&setup);
    let ru = capital(&off, P0);
    assert_eq!(off.cities[&ru].population, 1);
    assert!(off.cities[&ru].grown_tiles.is_empty());
    assert!(economy::production_blocker(&off, &off.cities[&ru], spear, true).is_some());
}

/// Mass Conscription (#5296, #5343): soldiers cost 75% less and fight at −20%.
#[test]
fn mass_conscription_makes_soldiers_cheaper_and_weaker() {
    let spearman = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let scout = ProductionItem::Unit {
        unit: UnitKind::Scout,
    };
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Rome, 1)]);
    let id = found(&mut s, P0, Hex::from_offset(5, 5), 2);
    let listed = legatum_core::data::item_cost(spearman);
    let cost = listed * 25 / 100;
    assert_eq!(economy::production_cost(&s, P0, spearman), cost);
    assert!(economy::consumes_population(&s, P0, spearman));
    let quote = economy::buy_quote(&s, &s.cities[&id], spearman).expect("a price");
    let text = format!("{quote:?}");
    assert!(text.contains("−75%"), "{text}");
    let b = legatum_core::combat::unit_attack_strength_for_rules(
        s.setup.rule_experiments.faction_rules_off,
        Faction::Russia,
        Faction::Russia,
        UnitKind::Spearman,
        100,
        0,
    );
    assert_eq!(b.total, 16);
    assert_eq!(
        economy::production_cost(&s, P0, scout),
        legatum_core::data::item_cost(scout)
    );
    assert_eq!(economy::production_cost(&s, P1, spearman), listed);
}

const CONSCRIPT: ProductionItem = ProductionItem::Unit {
    unit: UnitKind::Musketman,
};

/// A Russian city of `pop` at (5, 5) that knows Pike and Shot and has the materials for many soldiers.
fn conscripts_game(ablated: bool, pop: i32) -> (GameState, CityId) {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Rome, 1)]);
    if ablated {
        s.setup
            .rule_experiments
            .faction_rules_off
            .insert(FactionRule::RussiaConscript);
    }
    s.setup.rule_experiments.industry = true;
    let city = found(&mut s, P0, Hex::from_offset(5, 5), pop);
    found(&mut s, P1, Hex::from_offset(14, 10), 2);
    let needs = data::unit_requires(s.setup.rule_experiments, UnitKind::Musketman);
    s.player_mut(P0).techs.extend(needs);
    s.player_mut(P0).gold = 5000;
    for cost in industry::unit_costs(s.setup.rule_experiments, UnitKind::Musketman) {
        s.player_mut(P0).stock.insert(cost.kind, cost.amount * 2);
    }
    (s, city)
}

fn orders(mine: Vec<Order>) -> BTreeMap<PlayerId, Vec<Order>> {
    BTreeMap::from([(P0, mine), (P1, vec![])])
}

fn muskets(s: &GameState) -> Vec<Hex> {
    s.units_of(P0)
        .filter(|u| u.kind == UnitKind::Musketman)
        .map(|u| u.pos)
        .collect()
}

/// Fill every tile around `s`'s city but `free` of them, and the city itself.
fn crowd(s: &mut GameState, city: CityId, free: usize) {
    let pos = s.cities[&city].pos;
    let mut tiles = pos.neighbors().to_vec();
    tiles.sort();
    for tile in std::iter::once(pos).chain(tiles.into_iter().skip(free)) {
        game::spawn_unit(s, P0, UnitKind::Spearman, tile);
    }
}

#[test]
fn one_purchase_gives_two_conscripts_for_one_price_and_two_population() {
    for (ablated, units) in [(true, 1), (false, 2)] {
        let (s, c) = conscripts_game(ablated, 5);
        let price = economy::buy_cost_for(&s, &s.cities[&c], CONSCRIPT).expect("a price");
        let view = player_view(&s, P0);
        let detail = view
            .cities
            .iter()
            .find(|v| v.id == c)
            .unwrap()
            .detail
            .as_ref();
        let option = detail
            .unwrap()
            .options
            .iter()
            .find(|o| o.item == CONSCRIPT)
            .expect("offered");
        assert_eq!(option.units, units);
        let one = industry::unit_costs(s.setup.rule_experiments, UnitKind::Musketman);
        assert!(!one.is_empty());
        for (need, one) in option.supply_needs.iter().zip(&one) {
            assert_eq!((need.kind, need.amount), (one.kind, one.amount * units));
        }
        let gold = s.player(P0).gold;
        let mut after = s.clone();
        rules::cities::apply_city_orders(
            &mut after,
            P0,
            &[Order::BuyItem {
                city: c,
                item: CONSCRIPT,
            }],
            &mut Vec::new(),
        );
        // The city first, then the first free tile beside it, as two units bought in turn.
        let pos = s.cities[&c].pos;
        let mut beside = pos.neighbors().to_vec();
        beside.sort();
        let both = [pos, beside[0]];
        assert_eq!(muskets(&after), both[..units as usize]);
        assert_eq!(after.cities[&c].population, 5 - units);
        assert_eq!(gold - after.player(P0).gold, price);
        for need in &option.supply_needs {
            let left = after.player(P0).stock.get(&need.kind).copied().unwrap_or(0);
            assert_eq!(
                s.player(P0).stock[&need.kind] - left,
                need.amount,
                "{:?}",
                need.kind
            );
        }
        // The upkeep shown counts every unit of the build.
        let shown = option.upkeep.as_ref().expect("upkeep").gold_per_turn_after;
        let paid = economy::upkeep(&after, P0) - economy::upkeep(&s, P0);
        assert_eq!(view.economy.gold_per_turn.total - shown, paid);
    }
}

#[test]
fn one_build_gives_two_conscripts_and_needs_population_3() {
    for (ablated, units) in [(true, 1), (false, 2)] {
        let (mut s, c) = conscripts_game(ablated, 3);
        let cost = economy::production_cost(&s, P0, CONSCRIPT);
        let city = s.cities.get_mut(&c).unwrap();
        city.producing = Some(CONSCRIPT);
        city.production_stored = cost;
        city.food_stored = 0;
        let next = player_view(&s, P0);
        let (after, events) = step(s, orders(vec![]));
        assert_eq!(muskets(&after).len(), units, "{events:?}");
        assert_eq!(after.cities[&c].population, 3 - units as i32);
        let detail = next
            .cities
            .iter()
            .find(|v| v.id == c)
            .unwrap()
            .detail
            .as_ref();
        let mut previews = detail
            .unwrap()
            .options
            .iter()
            .filter_map(|o| o.upkeep.as_ref());
        let free = previews.next().expect("a unit with upkeep").free_slots_left;
        let counted = data::FREE_MILITARY_UNITS - free;
        assert_eq!(counted, units as i32, "both are in the upkeep forecast");
    }
    // At 2 it takes too many people; the ordinary soldier still trains.
    let (s, c) = conscripts_game(false, 2);
    let city = &s.cities[&c];
    let words = "Conscript needs population 3 (Mass Conscription; currently 2)";
    assert_eq!(
        economy::buy_blocker(&s, city, CONSCRIPT).as_deref(),
        Some(words)
    );
    assert_eq!(
        economy::production_blocker(&s, city, CONSCRIPT, true).as_deref(),
        Some(words)
    );
    let spearman = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    assert!(economy::production_blocker(&s, city, spearman, true).is_none());
    let (s, c) = conscripts_game(true, 2);
    assert!(economy::production_blocker(&s, &s.cities[&c], CONSCRIPT, true).is_none());
}

#[test]
fn conscripts_wait_until_both_have_room_and_materials() {
    let refusal = |s: &GameState, c: CityId| economy::buy_blocker(s, &s.cities[&c], CONSCRIPT);
    // Room for one: refused in the words one unit gets with no room at all.
    let (mut full, c) = conscripts_game(true, 5);
    crowd(&mut full, c, 0);
    let no_room = refusal(&full, c).expect("no room");
    let (mut s, c) = conscripts_game(false, 5);
    crowd(&mut s, c, 1);
    assert_eq!(refusal(&s, c), Some(no_room));
    let cost = economy::production_cost(&s, P0, CONSCRIPT);
    let city = s.cities.get_mut(&c).unwrap();
    city.producing = Some(CONSCRIPT);
    city.production_stored = cost;
    let (after, _) = step(s.clone(), orders(vec![]));
    assert!(muskets(&after).is_empty());
    assert!(after.cities[&c].population >= 5);
    assert!(
        after.cities[&c].production_stored >= cost,
        "progress is kept"
    );
    // A second tile frees up, and both step out.
    let pos = after.cities[&c].pos;
    let mut after = after;
    let blocker = after.units_of(P0).find(|u| u.pos != pos).unwrap().id;
    after.units.remove(&blocker);
    let (after, _) = step(after, orders(vec![]));
    assert_eq!(muskets(&after).len(), 2);

    // Materials for one are not enough for two.
    let (mut s, c) = conscripts_game(false, 5);
    for held in s.player_mut(P0).stock.values_mut() {
        *held /= 2;
    }
    let blocked = refusal(&s, c).expect("short of materials");
    assert!(blocked.starts_with("Needs "), "{blocked}");
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(FactionRule::RussiaConscript);
    assert_eq!(refusal(&s, c), None);
}

#[test]
fn russia_trains_ordinary_cavalry_and_upgrades_stay_one_for_one() {
    let (on, _) = conscripts_game(false, 5);
    let (off, _) = conscripts_game(true, 5);
    let (on, off) = (on.setup.rule_experiments, off.setup.rule_experiments);
    let name = |rules: &experiments::RuleExperiments, kind| rules.unit_name(Faction::Russia, kind);
    assert_eq!(name(&on, UnitKind::Musketman), "Conscript");
    assert_eq!(name(&on, UnitKind::Cavalry), "Cavalry");
    assert_eq!(name(&off, UnitKind::Musketman), "Musketman");
    assert_eq!(name(&off, UnitKind::Cavalry), "Cavalry");
    assert!(data::is_conscript_rules(
        on.faction_rules_off,
        Faction::Russia,
        UnitKind::Musketman
    ));
    assert!(!data::is_conscript_rules(
        off.faction_rules_off,
        Faction::Russia,
        UnitKind::Musketman
    ));
    assert!(!data::is_conscript_rules(
        on.faction_rules_off,
        Faction::Rome,
        UnitKind::Musketman
    ));
    assert_eq!(
        on.unit_name(Faction::Rome, UnitKind::Musketman),
        "Musketman"
    );
    for (from, to) in [
        (UnitKind::Pikeman, UnitKind::Musketman),
        (UnitKind::Musketman, UnitKind::Rifleman),
    ] {
        assert_eq!(data::unit_stats(from).upgrades_to, Some(to));
        assert_eq!(
            industry::upgrade_costs(on, from, to),
            industry::upgrade_costs(off, from, to)
        );
    }
}
