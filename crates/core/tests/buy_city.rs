//! Byzantium's Buy a city and the fall of Constantinople (`buy_city`).
use legatum_core::buy_city;
use legatum_core::diplomacy::RelationState;
use legatum_core::experiments::FactionRule;
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::{City, Map};
use legatum_core::*;
use std::collections::BTreeMap;

const BYZ: PlayerId = PlayerId(0);
const SELLER: PlayerId = PlayerId(1);
const THIRD: PlayerId = PlayerId(2);

fn h(c: i32, r: i32) -> Hex {
    Hex::from_offset(c, r)
}

/// Insert a city owning its radius-1 tiles (not a capital).
fn city(s: &mut GameState, owner: PlayerId, at: Hex, pop: i32) -> CityId {
    let id = s.alloc_city_id();
    s.cities.insert(
        id,
        City {
            last_attacked_turn: None,
            id,
            owner,
            founder: owner,
            name: format!("City {}", id.0),
            pos: at,
            population: pop,
            food_stored: 0,
            production_stored: 7,
            producing: None,
            bought: None,
            production_queue: Vec::new(),
            build_automation: None,
            last_auto_pick: None,
            auto_queued: None,
            production_banked: Vec::new(),
            production_queue_notified: Default::default(),
            last_purchase_turn: None,
            buildings: Default::default(),
            walls_level: 0,
            walls_upgrades: 0,
            walls_damage: 0,
            hp: data::CITY_HP,
            grown_tiles: Vec::new(),
            tiles_claimed: 0,
            is_capital: false,
            original_capital: false,
            greece_captive_paid: Default::default(),
            occupied_from: None,
            walls_breached_by: None,
            founded_turn: 1,
            resistance: 0,
            razing: false,
            province_seat: false,
            province_programme: None,
            province_pattern: Vec::new(),
            province_manual_override: false,
            disposition: legatum_core::CityDisposition::Annexed,
        },
    );
    for t in at.within(1) {
        if let Some(tile) = s.map.get_mut(t) {
            tile.owner = Some(owner);
            tile.city = Some(id);
        }
    }
    id
}

fn capital(s: &mut GameState, owner: PlayerId, at: Hex, pop: i32) -> CityId {
    let id = city(s, owner, at, pop);
    let c = s.cities.get_mut(&id).unwrap();
    c.is_capital = true;
    c.original_capital = true;
    id
}

struct World {
    s: GameState,
    byz_capital: CityId,
    seller_capital: CityId,
    /// The seller's city next to Byzantium's land.
    target: CityId,
    /// A seller city far from Byzantium.
    far: CityId,
}

/// Byzantium (0), Switzerland (1, the seller) and the Celts (2), one per team, all met, at Peace.
/// Byzantium's capital at (3,5); the seller's target city at (6,5), touching it.
fn world_with(rules_off: &[FactionRule]) -> World {
    let mut setup = GameSetup::all_ai(11);
    setup.width = 24;
    setup.height = 14;
    setup.players.truncate(3);
    setup.players[0].faction = Faction::Byzantium;
    setup.players[1].faction = Faction::Switzerland;
    setup.players[2].faction = Faction::Celts;
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.team = TeamId(i as u8);
    }
    for rule in rules_off {
        setup.rule_experiments.faction_rules_off.insert(*rule);
    }
    let mut s = blank_game(&setup, Map::new(24, 14, Terrain::Grassland));
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::Peace;
    }
    let byz_capital = capital(&mut s, BYZ, h(3, 5), 5);
    let target = city(&mut s, SELLER, h(6, 5), 4);
    let seller_capital = capital(&mut s, SELLER, h(12, 5), 5);
    let far = city(&mut s, SELLER, h(16, 10), 3);
    capital(&mut s, THIRD, h(20, 2), 3);
    s.player_mut(BYZ).gold = 3000;
    s.player_mut(SELLER).gold = 100;
    World {
        s,
        byz_capital,
        seller_capital,
        target,
        far,
    }
}

fn world() -> World {
    world_with(&[])
}

fn buy(city: CityId) -> Order {
    Order::BuyCity { city }
}

fn errors(s: &GameState, p: PlayerId, orders: &[Order]) -> Vec<String> {
    validate_orders(s, p, orders)
        .into_iter()
        .map(|e| e.message)
        .collect()
}

fn step(s: &GameState, orders: &[(PlayerId, Vec<Order>)]) -> (GameState, Vec<Event>) {
    resolve_turn(s, &orders.iter().cloned().collect::<BTreeMap<_, _>>())
}

#[test]
fn buying_a_touching_rival_city_completes_at_end_of_turn_and_pays_the_seller() {
    let w = world();
    let price = buy_city::price(&w.s, BYZ, w.target);
    assert!(errors(&w.s, BYZ, &[buy(w.target)]).is_empty());

    let (next, events) = step(&w.s, &[(BYZ, vec![buy(w.target)])]);
    assert_eq!(next.cities[&w.target].owner, BYZ);
    assert_eq!(
        next.cities[&w.target].population, 4,
        "no capture population loss"
    );
    assert_eq!(
        next.cities[&w.target].resistance, 0,
        "no capture resistance"
    );
    assert_eq!(next.player(BYZ).cities_bought, 1);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityBought { city, buyer: BYZ, seller: SELLER, paid }
            if *city == w.target && *paid == price
    )));
    // Seller received the full price (plus their turn income); buyer paid it.
    assert!(next.player(SELLER).gold >= 100 + price);
    assert!(next.player(BYZ).gold <= 3000 - price + 50);
    // No CityCaptured event: this is a peaceful purchase.
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CityCaptured { .. }))
    );
}

#[test]
fn each_city_bought_raises_future_prices_by_prior_purchase_percent() {
    let mut w = world();
    let first = buy_city::price(&w.s, BYZ, w.target);
    let b0 = buy_city::price_breakdown(&w.s, BYZ, &w.s.cities[&w.target]);
    assert_eq!(b0.parts.iter().map(|(_, v)| *v).sum::<i32>(), first);

    w.s.player_mut(BYZ).cities_bought = 1;
    let second = buy_city::price(&w.s, BYZ, w.target);
    assert_eq!(
        second,
        first + first * buy_city::PRIOR_PURCHASE_PERCENT / 100
    );
    let b1 = buy_city::price_breakdown(&w.s, BYZ, &w.s.cities[&w.target]);
    assert_eq!(b1.parts.iter().map(|(_, v)| *v).sum::<i32>(), second);
    assert!(
        b1.parts
            .iter()
            .any(|(l, _)| l.contains("Previous city bought (1)"))
    );

    w.s.player_mut(BYZ).cities_bought = 2;
    let third = buy_city::price(&w.s, BYZ, w.target);
    assert_eq!(
        third,
        first + first * (2 * buy_city::PRIOR_PURCHASE_PERCENT) / 100
    );
}

#[test]
fn price_scales_with_population_buildings_walls_and_defenders() {
    let mut w = world();
    let base = buy_city::price(&w.s, BYZ, w.target);

    w.s.cities.get_mut(&w.target).unwrap().population += 2;
    assert_eq!(
        buy_city::price(&w.s, BYZ, w.target),
        base + 2 * buy_city::PER_POP
    );

    w.s.cities.get_mut(&w.target).unwrap().walls_level = 2;
    let with_walls = buy_city::price(&w.s, BYZ, w.target);
    assert!(with_walls > base + 2 * buy_city::PER_POP);

    spawn_unit(&mut w.s, SELLER, UnitKind::Spearman, h(6, 5));
    let with_guard = buy_city::price(&w.s, BYZ, w.target);
    assert!(with_guard > with_walls);
}

#[test]
fn same_turn_war_declaration_prevents_the_purchase() {
    let w = world();
    let (next, events) = step(
        &w.s,
        &[
            (BYZ, vec![buy(w.target)]),
            (
                SELLER,
                vec![Order::DeclareWar {
                    against: TeamId(0),
                    breach: false,
                }],
            ),
        ],
    );
    assert_eq!(next.cities[&w.target].owner, SELLER);
    assert_eq!(next.player(BYZ).cities_bought, 0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player: BYZ, .. }))
    );
}

#[test]
fn same_turn_guard_arrival_does_not_raise_quoted_price() {
    let mut w = world();
    let quoted = buy_city::price(&w.s, BYZ, w.target);
    // A seller Spearman starts 2 hexes away (not yet guarding) and walks adjacent on the same turn.
    let guard = spawn_unit(&mut w.s, SELLER, UnitKind::Spearman, h(8, 5));
    assert_eq!(buy_city::price(&w.s, BYZ, w.target), quoted);
    let (next, events) = step(
        &w.s,
        &[
            (BYZ, vec![buy(w.target)]),
            (
                SELLER,
                vec![Order::MoveUnit {
                    unit: guard,
                    to: h(7, 5),
                }],
            ),
        ],
    );
    assert_eq!(next.cities[&w.target].owner, BYZ);
    assert_eq!(next.player(BYZ).cities_bought, 1);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityBought {
            city,
            buyer: BYZ,
            seller: SELLER,
            paid,
        } if *city == w.target && *paid == quoted
    )));
}

#[test]
fn blockers_enforce_capitals_borders_war_gold_one_per_turn_and_rule_toggle() {
    let mut w = world();
    assert!(!errors(&w.s, BYZ, &[buy(w.seller_capital)]).is_empty());
    assert!(!errors(&w.s, BYZ, &[buy(w.far)]).is_empty());
    assert!(!errors(&w.s, SELLER, &[buy(w.target)]).is_empty());
    // One purchase per turn.
    let second = city(&mut w.s, SELLER, h(6, 7), 2);
    assert_eq!(errors(&w.s, BYZ, &[buy(w.target), buy(second)]).len(), 1);
    // Insufficient Gold.
    w.s.player_mut(BYZ).gold = 10;
    assert!(!errors(&w.s, BYZ, &[buy(w.target)]).is_empty());
    // Rule off.
    let off = world_with(&[FactionRule::ByzantiumBuyCity]);
    assert!(!errors(&off.s, BYZ, &[buy(off.target)]).is_empty());
}

#[test]
fn seller_units_relocate_peacefully_when_city_is_bought() {
    let mut w = world();
    let spear = spawn_unit(&mut w.s, SELLER, UnitKind::Spearman, h(6, 5));
    let (next, _) = step(&w.s, &[(BYZ, vec![buy(w.target)])]);
    assert_eq!(next.cities[&w.target].owner, BYZ);
    assert_ne!(next.units[&spear].pos, h(6, 5));
}

#[test]
fn order_json_roundtrips_cleanly() {
    let w = world();
    let raw = format!(r#"{{"type":"BuyCity","city":{}}}"#, w.target.0);
    let parsed: Order = serde_json::from_str(&raw).unwrap();
    assert_eq!(parsed, Order::BuyCity { city: w.target });
    assert_eq!(serde_json::to_string(&parsed).unwrap(), raw);
}

// The fall of Constantinople.

/// Byzantium with two more cities, at War with everyone, everyone at War with everyone, and the
/// capital about to fall: `SELLER`'s Spearman at (4,5) walks in this turn. Barbarians are on.
fn collapse_world(rules_off: &[FactionRule]) -> (GameState, Vec<CityId>) {
    let mut w = world_with(rules_off);
    w.s.setup.barbarians = true;
    w.s.barbarians = Some(Default::default());
    let a = city(&mut w.s, BYZ, h(3, 10), 4);
    let b = city(&mut w.s, BYZ, h(3, 1), 6);
    for r in &mut w.s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
    storm(&mut w.s, w.byz_capital, SELLER, h(4, 5));
    (w.s, vec![w.byz_capital, a, b])
}

/// `city` stands open and a Spearman of `by` at `from` walks into it this turn.
fn storm(s: &mut GameState, city: CityId, by: PlayerId, from: Hex) -> UnitId {
    s.cities.get_mut(&city).unwrap().hp = 0;
    let unit = spawn_unit(s, by, UnitKind::Spearman, from);
    s.units.get_mut(&unit).unwrap().goto = Some(s.cities[&city].pos);
    unit
}

fn camps(s: &GameState) -> Vec<Hex> {
    let mut all: Vec<Hex> = s
        .barbarians
        .iter()
        .flat_map(|b| b.camps.iter().map(|c| c.pos))
        .collect();
    all.sort();
    all
}

fn sorted(mut all: Vec<Hex>) -> Vec<Hex> {
    all.sort();
    all
}

#[test]
fn the_other_towns_become_camps_that_raid_the_conqueror() {
    let (s, cities) = collapse_world(&[]);
    assert_eq!(player_view(&s, SELLER).byzantine_capitals[0].towns, 2);
    let (next, events) = step(&s, &[]);
    assert_eq!(next.cities[&cities[0]].owner, SELLER);
    assert!(cities[1..].iter().all(|c| !next.cities.contains_key(c)));
    assert!(!next.player(BYZ).alive);
    assert_eq!(camps(&next), sorted(vec![h(3, 10), h(3, 1)]));
    for camp in &next.barbarians.as_ref().unwrap().camps {
        let raid = camp.raid.as_ref().expect("it raids at once");
        assert_eq!(raid.city, cities[0], "the conqueror's nearest city");
        assert_eq!(camp.raiders.len() + usize::from(raid.to_spawn), 3);
        assert!(!camp.raiders.is_empty(), "the first raider is out");
        assert_eq!(camp.rite, None);
        let guard = camp.guard.expect("a guard");
        assert_eq!(next.units[&guard].pos, camp.pos);
    }
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CapitalFell { player: BYZ, captor: SELLER, cities: c, .. } if c == &cities[1..]
    )));
    let count = |f: &dyn Fn(&Event) -> bool| events.iter().filter(|e| f(e)).count();
    assert_eq!(count(&|e| matches!(e, Event::CityCaptured { .. })), 1);
    assert_eq!(
        count(&|e| matches!(
            e,
            Event::CityRazed { from: BYZ, by, camp: Some(at), at: ruins, sack_gold: None, .. }
                if by.is_barbarian() && at == ruins
        )),
        2
    );
    assert_eq!(
        count(&|e| matches!(e, Event::BarbarianRaidLaunched { owner: SELLER, .. })),
        2
    );
    assert_eq!(count(&|e| matches!(e, Event::PlayerEliminated { .. })), 1);
    let (again, same) = step(&s, &[]);
    assert_eq!((next.hash(), events), (again.hash(), same));
}

#[test]
fn a_towns_garrison_is_the_first_of_its_raiders_and_the_field_army_turns_rebel() {
    let (mut s, cities) = collapse_world(&[]);
    let garrison = spawn_unit(&mut s, BYZ, UnitKind::Spearman, h(3, 10));
    s.units.get_mut(&garrison).unwrap().xp = 7;
    let field = spawn_unit(&mut s, BYZ, UnitKind::Archer, h(8, 12));
    let scout = spawn_unit(&mut s, BYZ, UnitKind::Scout, h(3, 1));
    let settler = spawn_unit(&mut s, BYZ, UnitKind::Settler, h(3, 1));
    let (next, _) = step(&s, &[]);
    let state = next.barbarians.as_ref().unwrap();
    let camp = state.camps.iter().find(|c| c.pos == h(3, 10)).unwrap();
    assert_eq!(camp.raiders[0], garrison);
    assert_eq!(next.units[&garrison].xp, 7, "the same soldiers");
    assert!(next.units[&garrison].owner.is_barbarian());
    let raid = camp.raid.as_ref().unwrap();
    assert_eq!(camp.raiders.len() + usize::from(raid.to_spawn), 3);
    assert!(next.units[&field].owner.is_barbarian());
    assert_eq!(state.uprisings.get(&field), Some(&cities[0]));
    assert!(!next.units.contains_key(&scout) && !next.units.contains_key(&settler));
}

#[test]
fn aircraft_are_lost_with_the_towns() {
    let (mut s, cities) = collapse_world(&[]);
    let id = s.alloc_unit_id();
    s.aircraft.push(legatum_core::state::Aircraft {
        id,
        kind: UnitKind::Fighter,
        city: cities[1],
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    let (next, events) = step(&s, &[]);
    assert!(next.aircraft.is_empty());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::UnitDestroyed { unit, .. } if *unit == id))
    );
}

#[test]
fn a_town_entered_the_same_turn_is_its_captors_whatever_the_unit_ids() {
    for town_first in [false, true] {
        let (mut s, cities) = collapse_world(&[]);
        if town_first {
            // The same two marches with the ids the other way round.
            s.units.retain(|_, u| u.owner != SELLER);
            storm(&mut s, cities[1], THIRD, h(4, 10));
            storm(&mut s, cities[0], SELLER, h(4, 5));
        } else {
            storm(&mut s, cities[1], THIRD, h(4, 10));
        }
        // Rome keeps what it takes: only the Celts would sack it.
        s.player_mut(THIRD).faction = Faction::Rome;
        let (next, events) = step(&s, &[]);
        assert_eq!(next.cities[&cities[0]].owner, SELLER, "{town_first}");
        assert_eq!(next.cities[&cities[1]].owner, THIRD, "{town_first}");
        assert_eq!(camps(&next), vec![h(3, 1)], "{town_first}");
        assert!(events.iter().any(
            |e| matches!(e, Event::CapitalFell { cities: lost, .. } if lost[..] == cities[2..])
        ));
        let raids = &next.barbarians.as_ref().unwrap().camps[0].raid;
        assert_eq!(raids.as_ref().unwrap().city, cities[0], "{town_first}");
    }
}

#[test]
fn every_army_keeps_the_towns_it_already_holds() {
    let (mut s, cities) = collapse_world(&[]);
    s.player_mut(THIRD).faction = Faction::Rome;
    rules::battle::capture_city(&mut s, cities[1], THIRD, &mut Vec::new());
    rules::battle::capture_city(&mut s, cities[2], SELLER, &mut Vec::new());
    let (next, _) = step(&s, &[]);
    assert_eq!(next.cities[&cities[1]].owner, THIRD);
    assert_eq!(next.cities[&cities[2]].owner, SELLER);
    assert!(camps(&next).is_empty());
    assert!(!next.player(BYZ).alive);
}

#[test]
fn the_celts_keep_constantinople_and_barbarians_send_them_no_raid() {
    let (mut s, cities) = collapse_world(&[]);
    s.units.retain(|_, u| u.owner != SELLER);
    storm(&mut s, cities[0], THIRD, h(4, 5));
    let gold = s.player(THIRD).gold;
    let (next, events) = step(&s, &[]);
    assert_eq!(next.cities[&cities[0]].owner, THIRD);
    assert_eq!(camps(&next).len(), 2);
    assert!(
        next.barbarians
            .as_ref()
            .unwrap()
            .camps
            .iter()
            .all(|c| c.raid.is_none())
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::BarbarianRaidLaunched { .. }))
    );
    // Nothing was sacked: no Gold per population for the lost towns (6 Gold a turn is upkeep).
    assert!(next.player(THIRD).gold < gold + 60);
}

#[test]
fn rome_founds_cities_on_the_camps_it_clears() {
    let (mut s, _) = collapse_world(&[]);
    s.player_mut(SELLER).faction = Faction::Rome;
    let (mut next, _) = step(&s, &[]);
    for camp in next.barbarians.as_ref().unwrap().camps.clone() {
        next.units.retain(|_, u| u.pos != camp.pos);
        spawn_unit(&mut next, SELLER, UnitKind::Spearman, camp.pos);
    }
    let before = next.cities_of(SELLER).count();
    let gold = next.player(SELLER).gold;
    rules::barbarians::clear_camps(&mut next, &mut Vec::new());
    assert!(camps(&next).is_empty());
    assert_eq!(next.cities_of(SELLER).count(), before + 2);
    assert!(
        next.cities_of(SELLER)
            .filter(|c| c.founder == SELLER)
            .filter(|c| [h(3, 1), h(3, 10)].contains(&c.pos))
            .all(|c| c.population == 1)
    );
    assert_eq!(next.player(SELLER).gold, gold, "a city, not the Gold");
}

#[test]
fn anyone_else_clears_a_camp_for_the_ordinary_gold() {
    let (s, _) = collapse_world(&[]);
    let (mut next, _) = step(&s, &[]);
    for camp in next.barbarians.as_ref().unwrap().camps.clone() {
        next.units.retain(|_, u| u.pos != camp.pos);
        spawn_unit(&mut next, SELLER, UnitKind::Spearman, camp.pos);
    }
    let gold = next.player(SELLER).gold;
    rules::barbarians::clear_camps(&mut next, &mut Vec::new());
    assert_eq!(next.player(SELLER).gold, gold + 2 * 50);
}

#[test]
fn another_peoples_first_capital_goes_home_or_to_the_conqueror() {
    for founder_alive in [true, false] {
        let (mut s, cities) = collapse_world(&[]);
        let celtic = s.cities_of(THIRD).next().unwrap().id;
        rules::battle::capture_city(&mut s, celtic, BYZ, &mut Vec::new());
        if founder_alive {
            city(&mut s, THIRD, h(20, 11), 2);
        } else {
            s.player_mut(THIRD).alive = false;
        }
        let (next, events) = step(&s, &[]);
        let owner = if founder_alive { THIRD } else { SELLER };
        assert_eq!(next.cities[&celtic].owner, owner, "{founder_alive}");
        assert_eq!(next.cities[&celtic].is_capital, founder_alive);
        assert_eq!(next.cities[&celtic].occupied_from, None);
        assert_eq!(camps(&next).len(), 2, "{founder_alive}");
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, Event::WarSettled { returned, .. } if returned.len() == 1)),
            founder_alive
        );
        // The conqueror holds two rivals' first capitals only when nobody is left to take one back.
        let held = 1 + usize::from(!founder_alive);
        assert_eq!(
            next.cities_of(SELLER)
                .filter(|c| c.original_capital && c.founder != SELLER)
                .count(),
            held
        );
        assert_eq!(next.cities[&cities[0]].owner, SELLER);
    }
}

#[test]
fn founding_a_city_that_turn_does_not_save_byzantium() {
    let (mut s, _) = collapse_world(&[]);
    let settler = spawn_unit(&mut s, BYZ, UnitKind::Settler, h(9, 11));
    let found = Order::FoundCity { unit: settler };
    let (next, _) = step(&s, &[(BYZ, vec![found.clone()])]);
    assert!(!next.player(BYZ).alive);
    assert_eq!(next.cities_of(BYZ).count(), 0);
    // The same order works on any other turn.
    s.units.retain(|_, u| u.owner != SELLER);
    let (next, _) = step(&s, &[(BYZ, vec![found])]);
    assert_eq!(next.cities_of(BYZ).count(), 4);
}

/// The captor enters with 1 health and a third empire's Archer shoots it there. With Limited wars
/// on, the city goes back to Byzantium the same turn (#4111), so nothing falls.
#[test]
fn a_capital_returned_the_same_turn_does_not_fall() {
    for limited in [true, false] {
        let (mut s, cities) = collapse_world(&[]);
        s.setup.rule_experiments.limited_wars = limited;
        for u in s.units.values_mut().filter(|u| u.owner == SELLER) {
            u.hp = 1;
        }
        let archer = spawn_unit(&mut s, THIRD, UnitKind::Archer, h(2, 5));
        let shot = Order::RangedAttack {
            unit: archer,
            target: s.cities[&cities[0]].pos,
        };
        let (next, events) = step(&s, &[(THIRD, vec![shot])]);
        let has = |f: fn(&Event) -> bool| events.iter().any(f);
        assert!(
            has(|e| matches!(e, Event::CityCaptured { .. })),
            "{events:#?}"
        );
        assert_eq!(has(|e| matches!(e, Event::CityLiberated { .. })), limited);
        assert_eq!(has(|e| matches!(e, Event::CapitalFell { .. })), !limited);
        assert_eq!(next.player(BYZ).alive, limited);
        assert_eq!(next.cities_of(BYZ).count(), if limited { 3 } else { 0 });
        assert_eq!(
            next.capital_of(BYZ).map(|c| c.id),
            limited.then_some(cities[0])
        );
    }
}

#[test]
fn a_teammate_survives_the_fall_and_its_units_keep_a_town_from_becoming_a_camp() {
    let (mut s, cities) = collapse_world(&[]);
    s.player_mut(THIRD).team = s.team_of(BYZ);
    let ally = spawn_unit(&mut s, THIRD, UnitKind::Spearman, h(3, 10));
    let settler = spawn_unit(&mut s, THIRD, UnitKind::Settler, h(3, 1));
    let (next, _) = step(&s, &[]);
    assert!(next.player(THIRD).alive && !next.player(BYZ).alive);
    assert!(cities[1..].iter().all(|c| !next.cities.contains_key(c)));
    assert_eq!(next.units[&ally].owner, THIRD);
    assert_eq!(next.units[&settler].owner, THIRD);
    assert!(camps(&next).is_empty());
}

#[test]
fn with_barbarians_off_the_towns_are_simply_gone() {
    let (mut s, cities) = collapse_world(&[]);
    s.setup.barbarians = false;
    s.barbarians = None;
    let (next, events) = step(&s, &[]);
    assert!(cities[1..].iter().all(|c| !next.cities.contains_key(c)));
    assert!(next.barbarians.is_none());
    assert!(next.units.values().all(|u| !u.owner.is_barbarian()));
    assert!(
        events
            .iter()
            .all(|e| !matches!(e, Event::CityRazed { camp: Some(_), .. }))
    );
}

#[test]
fn switched_off_only_the_capital_falls() {
    let (s, cities) = collapse_world(&[FactionRule::ByzantiumCollapse]);
    let (next, _) = step(&s, &[]);
    assert_eq!(next.cities[&cities[0]].owner, SELLER);
    assert_eq!(next.cities[&cities[1]].owner, BYZ);
    assert_eq!(next.cities[&cities[2]].owner, BYZ);
    assert!(player_view(&next, SELLER).byzantine_capitals.is_empty());
}

#[test]
fn two_byzantiums_fall_apart_from_each_other() {
    let (mut s, cities) = collapse_world(&[]);
    s.player_mut(THIRD).faction = Faction::Byzantium;
    let other = city(&mut s, THIRD, h(20, 11), 4);
    let theirs = s.capital_of(THIRD).unwrap().id;
    let (next, _) = step(&s, &[]);
    assert!(!next.player(BYZ).alive && next.player(THIRD).alive);
    assert_eq!(next.cities[&other].owner, THIRD);
    // Each takes the other's capital: only the first to fall does.
    s.units.retain(|_, u| u.owner != SELLER);
    storm(&mut s, cities[0], THIRD, h(4, 5));
    storm(&mut s, theirs, BYZ, h(19, 2));
    let (next, events) = step(&s, &[]);
    let fell = |e: &&Event| matches!(e, Event::CapitalFell { .. });
    assert_eq!(events.iter().filter(fell).count(), 1);
    assert_ne!(next.player(BYZ).alive, next.player(THIRD).alive);
}

#[test]
fn a_lost_town_beyond_sight_is_not_shown_but_the_fall_is_public() {
    let (s, cities) = collapse_world(&[]);
    let (next, events) = step(&s, &[]);
    let (before, after) = (player_view(&s, THIRD), player_view(&next, THIRD));
    let told = serde_json::to_string(&legatum_core::event_visibility::visible_events(
        &events, &before, &after,
    ))
    .unwrap();
    assert!(told.contains("CapitalFell"));
    assert!(!told.contains("CityRazed"), "{told}");
    // The conqueror is credited for the capital, not barbarians for the last town.
    let (before, after) = (player_view(&s, SELLER), player_view(&next, SELLER));
    let told: serde_json::Value = serde_json::to_value(
        legatum_core::event_visibility::visible_events(&events, &before, &after),
    )
    .unwrap();
    let decisive: Vec<_> = told
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["decisive"] == serde_json::json!(true))
        .collect();
    assert_eq!(decisive.len(), 1);
    assert_eq!(decisive[0]["type"], "CityCaptured");
    assert_eq!(decisive[0]["city"], serde_json::json!(cities[0].0));
}

#[test]
fn exact_gold_purchase_succeeds_under_negative_net_income() {
    let mut w = world();
    let (s, target) = (&mut w.s, w.target);
    // Spawn enough units to push Byzantium into negative net Gold per turn.
    let mut placed = 0;
    for q in 0..10 {
        for r in 0..10 {
            if placed >= 24 {
                break;
            }
            let pos = h(q, r);
            if s.map.get(pos).is_some()
                && s.city_at(pos).is_none()
                && s.units_at(pos).next().is_none()
            {
                spawn_unit(s, BYZ, UnitKind::Spearman, pos);
                placed += 1;
            }
        }
    }
    let cost = buy_city::price(s, BYZ, target);
    s.player_mut(BYZ).gold = cost;
    let seller_before = s.player(SELLER).gold;
    let order = Order::BuyCity { city: target };
    assert!(
        rules::validate_orders(s, BYZ, std::slice::from_ref(&order)).is_empty(),
        "validated at exact quoted price"
    );
    let (next, events) = step(s, &[(BYZ, vec![order])]);
    assert_eq!(next.cities[&target].owner, BYZ, "{events:?}");
    assert_eq!(next.player(BYZ).cities_bought, 1);
    assert!(
        next.player(SELLER).gold >= seller_before + cost,
        "seller received the full quoted price"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::CityBought {
                city,
                buyer: BYZ,
                seller: SELLER,
                paid,
            } if *city == target && *paid == cost
        )),
        "expected CityBought at {cost}: {events:?}"
    );
}

#[test]
fn two_byzantium_seats_cannot_buy_the_same_city_twice() {
    let mut w = world();
    let (s, target) = (&mut w.s, w.target);
    // Make THIRD (seat 2) a second Byzantium bordering the same target city.
    s.player_mut(THIRD).faction = Faction::Byzantium;
    let _third_cap = capital(s, THIRD, h(8, 5), 4);
    let cost0 = buy_city::price(s, BYZ, target);
    let cost2 = buy_city::price(s, THIRD, target);
    s.player_mut(BYZ).gold = cost0;
    s.player_mut(THIRD).gold = cost2;
    let seller_before = s.player(SELLER).gold;
    let third_before = s.player(THIRD).gold;

    let order = Order::BuyCity { city: target };
    let (next, events) = step(s, &[(BYZ, vec![order.clone()]), (THIRD, vec![order])]);

    assert_eq!(next.cities[&target].owner, BYZ, "{events:?}");
    assert_eq!(next.player(BYZ).cities_bought, 1);
    assert_eq!(next.player(THIRD).cities_bought, 0);
    assert!(
        next.player(SELLER).gold >= seller_before + cost0,
        "original seller received payment from seat 0"
    );
    assert!(
        next.player(THIRD).gold >= third_before,
        "second Byzantium was refunded in full"
    );
    let bought_count = events
        .iter()
        .filter(|e| matches!(e, Event::CityBought { city, .. } if *city == target))
        .count();
    assert_eq!(bought_count, 1, "city bought only once: {events:?}");
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::OrderFailed { player: THIRD, reason }
            if reason.contains("changed hands this turn")
        )),
        "expected OrderFailed for seat 2: {events:?}"
    );
}
