//! Byzantium's Buy a city and the fall of Constantinople (`buy_city`, rules 85).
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

/// Byzantium with two more cities; the seller (now at War with it) captures the capital.
fn collapse_world(rules_off: &[FactionRule]) -> (GameState, Vec<CityId>) {
    let mut w = world_with(rules_off);
    let a = city(&mut w.s, BYZ, h(3, 9), 4);
    let b = city(&mut w.s, BYZ, h(3, 1), 6);
    for r in &mut w.s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
    (w.s, vec![w.byz_capital, a, b])
}

#[test]
fn taking_byzantiums_capital_takes_every_byzantine_city() {
    let (mut s, cities) = collapse_world(&[]);
    let mut events = Vec::new();
    rules::battle::capture_city(&mut s, cities[0], SELLER, &mut events);
    for c in &cities {
        assert_eq!(s.cities[c].owner, SELLER);
        assert_eq!(
            s.cities[c].resistance,
            data::CAPTURE_RESISTANCE_TURNS,
            "an ordinary capture"
        );
    }
    assert_eq!(
        s.cities[&cities[2]].population, 3,
        "half population, as any capture"
    );
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CapitalFell { player: BYZ, captor: SELLER, cities: c, .. } if c == &cities[1..]
    )));
    let captures = events
        .iter()
        .filter(|e| matches!(e, Event::CityCaptured { .. }))
        .count();
    assert_eq!(captures, 3);
}

#[test]
fn no_refuge_saves_the_empire_since_the_heir_was_retired() {
    let (mut s, cities) = collapse_world(&[]);
    spawn_unit(&mut s, BYZ, UnitKind::HeirToTheThrone, h(3, 1));
    let mut events = Vec::new();
    rules::battle::capture_city(&mut s, cities[0], SELLER, &mut events);
    assert!(cities.iter().all(|c| s.cities[c].owner == SELLER));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CapitalFell { player: BYZ, .. }))
    );
}

#[test]
fn a_celtic_captor_sacks_every_non_capital_byzantine_city() {
    let (mut s, cities) = collapse_world(&[]);
    let mut events = Vec::new();
    rules::battle::capture_city(&mut s, cities[0], THIRD, &mut events);
    assert_eq!(
        s.cities.get(&cities[0]).map(|c| c.owner),
        Some(THIRD),
        "original capital is kept"
    );
    assert!(
        cities[1..].iter().all(|c| !s.cities.contains_key(c)),
        "non-capital cities are burned"
    );
    let razed = events
        .iter()
        .filter(|e| matches!(e, Event::CityRazed { by: THIRD, .. }))
        .count();
    assert_eq!(razed, 2);
}

#[test]
fn switched_off_only_the_capital_falls() {
    let (mut s, cities) = collapse_world(&[FactionRule::ByzantiumCollapse]);
    rules::battle::capture_city(&mut s, cities[0], SELLER, &mut Vec::new());
    assert_eq!(s.cities[&cities[0]].owner, SELLER);
    assert_eq!(s.cities[&cities[1]].owner, BYZ);
    assert_eq!(s.cities[&cities[2]].owner, BYZ);
    assert!(player_view(&s, SELLER).byzantine_capitals.is_empty());
}

#[test]
fn a_collapse_in_battle_is_deterministic_and_leaves_every_city_byzantine_by_law() {
    let (mut s, cities) = collapse_world(&[]);
    s.cities.get_mut(&cities[0]).unwrap().hp = 0;
    let spear = spawn_unit(&mut s, SELLER, UnitKind::Spearman, h(4, 5));
    s.units.get_mut(&spear).unwrap().goto = Some(h(3, 5));
    let (a, ea) = step(&s, &[]);
    let (b, eb) = step(&s, &[]);
    assert_eq!(a.hash(), b.hash());
    assert_eq!(ea, eb);
    assert!(cities.iter().all(|c| a.cities[c].owner == SELLER), "{ea:?}");
    assert!(
        cities
            .iter()
            .all(|c| a.cities[c].occupied_from == Some(BYZ))
    );
    assert!(a.player(BYZ).alive, "its cities are only occupied");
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
