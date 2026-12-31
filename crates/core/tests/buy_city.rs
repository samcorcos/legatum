//! Byzantium's Buy a city and the fall of Constantinople (`buy_city`).
use legatum_core::buy_city;
use legatum_core::diplomacy::{Relation, RelationState};
use legatum_core::experiments::FactionRule;
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::{City, Map};
use legatum_core::*;
use std::collections::{BTreeMap, BTreeSet};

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
            governor_pick: None,
            forge_declined: false,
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

/// `team`'s remembered conquest points before their weight.
fn usual(s: &GameState, team: TeamId) -> i32 {
    let all = s.diplomacy.iter().flat_map(|d| &d.limited.conquests);
    let of = all.filter(|c| c.team == team);
    of.map(|c| c.cities + c.payments).sum()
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
    // It has seen neither town, so it is told only how many there are.
    let shown = &player_view(&s, SELLER).byzantine_capitals[0];
    assert_eq!((shown.towns, shown.unseen, shown.camps), (0, 2, true));
    let (next, events) = step(&s, &[]);
    assert_eq!(next.cities[&cities[0]].owner, SELLER);
    assert!(cities[1..].iter().all(|c| !next.cities.contains_key(c)));
    assert!(!next.player(BYZ).alive);
    assert_eq!(camps(&next), sorted(vec![h(3, 10), h(3, 1)]));
    for camp in &next.barbarians.as_ref().unwrap().camps {
        let raid = camp.raid.as_ref().expect("it raids at once");
        assert_eq!(raid.city, cities[0], "the conqueror's nearest city");
        // The first of its three raiders, and one for each of the town's population, up to six in
        // all. The other two follow when there is room.
        let town = (s.cities.values().find(|c| c.pos == camp.pos)).unwrap();
        let army = (1 + town.population as usize).min(6);
        assert_eq!((camp.raiders.len(), raid.to_spawn), (army, 2));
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
    // The garrison and one more of the raid's three, and four hired by a town of 4.
    let raid = camp.raid.as_ref().unwrap();
    assert_eq!((camp.raiders.len(), raid.to_spawn), (6, 1));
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
        // A Peace gave it to Byzantium.
        s.cities.get_mut(&celtic).unwrap().occupied_from = None;
        if founder_alive {
            city(&mut s, THIRD, h(20, 11), 2);
        } else {
            s.player_mut(THIRD).alive = false;
        }
        let shown = player_view(&s, SELLER).byzantine_capitals[0].conquests;
        let (next, events) = step(&s, &[]);
        // Only a first capital nobody is left to take back counts, and the forecast says so.
        let points = usual(&next, next.team_of(SELLER));
        let expected = if founder_alive { 800 } else { 1600 };
        assert_eq!((shown, points), (expected, expected), "{founder_alive}");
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

/// The captor enters with 1 health and a third empire's Archer shoots it there. The city goes back
/// to Byzantium the same turn (#4111), so nothing falls.
#[test]
fn a_capital_returned_the_same_turn_does_not_fall() {
    let (mut s, cities) = collapse_world(&[]);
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
    assert!(has(|e| matches!(e, Event::CityLiberated { .. })));
    assert!(!has(|e| matches!(e, Event::CapitalFell { .. })));
    assert!(next.player(BYZ).alive);
    assert_eq!(next.cities_of(BYZ).count(), 3);
    assert_eq!(next.capital_of(BYZ).map(|c| c.id), Some(cities[0]));
}

#[test]
fn a_teammate_survives_the_fall_and_its_units_leave_the_towns_that_become_camps() {
    let (mut s, cities) = collapse_world(&[]);
    s.player_mut(THIRD).team = s.team_of(BYZ);
    let ally = spawn_unit(&mut s, THIRD, UnitKind::Spearman, h(3, 10));
    let settler = spawn_unit(&mut s, THIRD, UnitKind::Settler, h(3, 1));
    let (next, _) = step(&s, &[]);
    assert!(next.player(THIRD).alive && !next.player(BYZ).alive);
    assert!(cities[1..].iter().all(|c| !next.cities.contains_key(c)));
    // They leave as they would a city that is sold, so they stop no camp and no raid.
    for unit in [ally, settler] {
        assert_eq!(next.units[&unit].owner, THIRD);
        assert!(
            !cities[1..]
                .iter()
                .any(|c| next.units[&unit].pos == s.cities[c].pos)
        );
    }
    assert_eq!(camps(&next).len(), 2);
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
    let (mut s, _) = collapse_world(&[]);
    s.player_mut(THIRD).faction = Faction::Byzantium;
    let other = city(&mut s, THIRD, h(20, 11), 4);
    let (next, _) = step(&s, &[]);
    assert!(!next.player(BYZ).alive && next.player(THIRD).alive);
    assert_eq!(next.cities[&other].owner, THIRD);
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
        .filter(|e| e["decisive"] == serde_json::json!([BYZ.0]))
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

/// Two Byzantiums at War, each with one town and an army beside the other's capital. `first`
/// names whose army is made first, so whose moves first.
fn reciprocal(first: PlayerId) -> (GameState, [CityId; 4]) {
    let (mut s, cities) = collapse_world(&[]);
    s.player_mut(THIRD).faction = Faction::Byzantium;
    let other = city(&mut s, THIRD, h(20, 11), 4);
    let theirs = s.capital_of(THIRD).unwrap().id;
    s.units.retain(|_, u| u.owner != SELLER);
    let mut armies = [(cities[0], THIRD, h(4, 5)), (theirs, BYZ, h(19, 2))];
    if first == BYZ {
        armies.reverse();
    }
    for (capital, by, from) in armies {
        storm(&mut s, capital, by, from);
    }
    (s, [cities[0], cities[1], theirs, other])
}

#[test]
fn byzantiums_that_take_each_others_capital_both_stand_whatever_the_unit_ids() {
    for first in [BYZ, THIRD] {
        let (s, [ours, town, theirs, other]) = reciprocal(first);
        let (next, events) = step(&s, &[]);
        let tag = format!("first {first:?}");
        assert!(
            !events.iter().any(|e| matches!(
                e,
                Event::CapitalFell { .. } | Event::PlayerEliminated { .. }
            )),
            "{tag}"
        );
        for (city, owner) in [(ours, BYZ), (town, BYZ), (theirs, THIRD), (other, THIRD)] {
            let c = &next.cities[&city];
            assert_eq!((c.owner, c.occupied_from), (owner, None), "{tag}");
        }
        assert_eq!(next.capital_of(BYZ).map(|c| c.id), Some(ours), "{tag}");
        assert_eq!(next.capital_of(THIRD).map(|c| c.id), Some(theirs), "{tag}");
        for team in [BYZ, THIRD].map(|p| s.team_of(p)) {
            assert_eq!(usual(&next, team), 0, "{tag}");
        }
    }
}

/// `THIRD`'s Byzantium takes ours while `SELLER` takes its own capital: both fall to `SELLER`.
#[test]
fn a_fallen_byzantiums_conquest_passes_to_its_own_conqueror() {
    for first in [BYZ, THIRD] {
        let (mut s, [ours, _, theirs, _]) = reciprocal(first);
        for u in s.units.values_mut().filter(|u| u.owner == BYZ) {
            u.owner = SELLER;
        }
        let (next, events) = step(&s, &[]);
        let tag = format!("first {first:?}");
        let fell: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::CapitalFell { player, captor, .. } => Some((*player, *captor)),
                _ => None,
            })
            .collect();
        assert_eq!(fell, [(BYZ, SELLER), (THIRD, SELLER)], "{tag}");
        let out = |e: &&Event| matches!(e, Event::PlayerEliminated { .. });
        assert_eq!(events.iter().filter(out).count(), 2, "{tag}");
        for capital in [ours, theirs] {
            let c = &next.cities[&capital];
            assert_eq!((c.owner, c.occupied_from), (SELLER, None), "{tag}");
        }
        assert_eq!(camps(&next).len(), 3, "{tag}");
        let points = usual(&next, s.team_of(SELLER));
        assert_eq!(points, 1600, "{tag}");
    }
}

/// `SELLER` storms the capital and `THIRD` storms it from them the same turn.
#[test]
fn a_capital_that_changes_hands_twice_falls_to_the_army_that_holds_it() {
    let (mut s, cities) = collapse_world(&[]);
    s.player_mut(THIRD).faction = Faction::Athens;
    for u in s.units.values_mut().filter(|u| u.owner == SELLER) {
        u.hp = 1;
    }
    let late = spawn_unit(&mut s, THIRD, UnitKind::Spearman, h(1, 5));
    s.units.get_mut(&late).unwrap().goto = Some(s.cities[&cities[0]].pos);
    let (next, events) = step(&s, &[]);
    let takers: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::CityCaptured { city, to, .. } if *city == cities[0] => Some(*to),
            _ => None,
        })
        .collect();
    assert_eq!(takers, [SELLER, THIRD]);
    assert_eq!(next.cities[&cities[0]].owner, THIRD);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CapitalFell {
            captor: THIRD,
            player: BYZ,
            ..
        }
    )));
    let raided: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::BarbarianRaidLaunched { owner, .. } => Some(*owner),
            _ => None,
        })
        .collect();
    assert_eq!(raided, [THIRD, THIRD]);
}

/// The capital falls to `SELLER`, and `by`'s Spearman takes it back the same turn.
fn won_back(by: PlayerId) -> (GameState, Vec<CityId>, Vec<Event>) {
    let (mut s, cities) = collapse_world(&[]);
    s.player_mut(THIRD).faction = Faction::Athens;
    if by == THIRD {
        s.player_mut(THIRD).team = s.team_of(BYZ);
    }
    for u in s.units.values_mut().filter(|u| u.owner == SELLER) {
        u.hp = 1;
    }
    let late = spawn_unit(&mut s, by, UnitKind::Spearman, h(1, 5));
    s.units.get_mut(&late).unwrap().goto = Some(s.cities[&cities[0]].pos);
    let (next, events) = step(&s, &[]);
    let taken = |e: &&Event| matches!(e, Event::CityCaptured { city, .. } if *city == cities[0]);
    // A teammate frees the city, which is no capture (#4135).
    let freed = usize::from(by != BYZ);
    assert_eq!(
        events.iter().filter(taken).count(),
        2 - freed,
        "{events:#?}"
    );
    (next, cities, events)
}

fn fell(events: &[Event]) -> Vec<(PlayerId, PlayerId)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::CapitalFell { player, captor, .. } => Some((*player, *captor)),
            _ => None,
        })
        .collect()
}

/// Byzantium, or its teammate, holds the capital again when the turn ends: it does not fall, the
/// city is still its capital, and losing it later still ends the empire.
#[test]
fn a_capital_won_back_the_same_turn_is_still_the_capital() {
    for by in [BYZ, THIRD] {
        let tag = format!("by {by:?}");
        let (mut next, cities, events) = won_back(by);
        assert_eq!(fell(&events), [], "{tag}");
        assert!(next.player(BYZ).alive, "{tag}");
        for city in &cities {
            let c = &next.cities[city];
            assert_eq!((c.owner, c.occupied_from), (BYZ, None), "{tag}");
        }
        assert_eq!(camps(&next), [], "{tag}");
        assert_eq!(next.capital_of(BYZ).map(|c| c.id), Some(cities[0]), "{tag}");
        for viewer in [BYZ, SELLER, THIRD] {
            let shown = player_view(&next, viewer).byzantine_capitals;
            assert_eq!(shown[0].capital, Some(cities[0]), "{tag}, {viewer:?}");
        }
        next.units.clear();
        storm(&mut next, cities[0], SELLER, h(4, 5));
        let (last, events) = step(&next, &[]);
        assert_eq!(fell(&events), [(BYZ, SELLER)], "{tag}");
        assert!(!last.player(BYZ).alive, "{tag}");
        assert_eq!(camps(&last).len(), 2, "{tag}");
    }
}

/// `THIRD`'s Byzantium takes ours while our teammate `SELLER` takes `THIRD`'s: our capital comes
/// home from the teammate that would inherit it, and only `THIRD` falls.
#[test]
fn a_conquest_that_passes_to_a_teammate_goes_home_instead() {
    for first in [BYZ, THIRD] {
        let (mut s, [ours, town, theirs, other]) = reciprocal(first);
        s.player_mut(SELLER).team = s.team_of(BYZ);
        for u in s.units.values_mut().filter(|u| u.owner == BYZ) {
            u.owner = SELLER;
        }
        let (next, events) = step(&s, &[]);
        let tag = format!("first {first:?}");
        assert_eq!(fell(&events), [(THIRD, SELLER)], "{tag}");
        let out: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::PlayerEliminated { player, .. } => Some(*player),
                _ => None,
            })
            .collect();
        assert_eq!(out, [THIRD], "{tag}");
        for (city, owner) in [(ours, BYZ), (town, BYZ), (theirs, SELLER)] {
            let c = &next.cities[&city];
            assert_eq!((c.owner, c.occupied_from), (owner, None), "{tag}");
        }
        assert_eq!(next.capital_of(BYZ).map(|c| c.id), Some(ours), "{tag}");
        // Only the enemy's town becomes a camp.
        assert_eq!(camps(&next), [s.cities[&other].pos], "{tag}");
        let points = usual(&next, s.team_of(SELLER));
        assert_eq!(points, 800, "{tag}");
    }
}

fn ally(s: &mut GameState, a: PlayerId, b: PlayerId) {
    let (a, b) = (s.team_of(a), s.team_of(b));
    let relations = &mut s.diplomacy.as_mut().unwrap().relations;
    let ours = |r: &&mut Relation| (r.a, r.b) == (a.min(b), a.max(b));
    relations.iter_mut().find(ours).unwrap().state = RelationState::Alliance;
}

/// `SELLER` storms the capital and Byzantium's ally takes it from them the same turn. That frees
/// it (#4135), even from a Celtic ally that would sack it.
#[test]
fn an_ally_rescues_the_capital() {
    for friend in [Faction::Athens, Faction::Celts] {
        let (mut s, cities) = collapse_world(&[]);
        s.player_mut(THIRD).faction = friend;
        ally(&mut s, BYZ, THIRD);
        // Not an original capital, so the Celts may sack it.
        s.cities.get_mut(&cities[0]).unwrap().original_capital = false;
        for u in s.units.values_mut().filter(|u| u.owner == SELLER) {
            u.hp = 1;
        }
        let late = spawn_unit(&mut s, THIRD, UnitKind::Spearman, h(1, 5));
        s.units.get_mut(&late).unwrap().goto = Some(s.cities[&cities[0]].pos);
        let (mut next, events) = step(&s, &[]);
        assert_eq!(fell(&events), [], "{friend:?}: {events:#?}");
        assert!(next.player(BYZ).alive, "{friend:?}");
        for city in &cities {
            let c = &next.cities[city];
            assert_eq!((c.owner, c.occupied_from), (BYZ, None), "{friend:?}");
        }
        assert_eq!(next.capital_of(BYZ).map(|c| c.id), Some(cities[0]));
        assert_eq!(camps(&next), [], "{friend:?}");
        let freed: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::CityLiberated { from, to, by, .. } => Some((*from, *to, *by)),
                _ => None,
            })
            .collect();
        assert_eq!(freed, [(SELLER, BYZ, Some(THIRD))], "{friend:?}");
        assert_eq!(usual(&next, s.team_of(THIRD)), 0);
        // It is still the capital: losing it later ends the empire.
        next.units.clear();
        storm(&mut next, cities[0], SELLER, h(4, 5));
        let (last, events) = step(&next, &[]);
        assert_eq!(fell(&events), [(BYZ, SELLER)], "{friend:?}");
        assert!(!last.player(BYZ).alive, "{friend:?}");
    }
}

/// Only a battle between two teams lets them win (`scoring::has_fought`): the siege counts for both
/// sides and outlives Byzantium, while walking into a fallen capital and the raids do not.
#[test]
fn a_siege_counts_as_fighting_and_the_raids_do_not() {
    let (mut s, cities) = collapse_world(&[]);
    s.cities.get_mut(&cities[0]).unwrap().hp = 1;
    let both = BTreeSet::from([s.team_of(BYZ), s.team_of(SELLER)]);
    for _ in 0..5 {
        s = step(&s, &[]).0;
        assert_eq!(s.fought, both);
        if !s.player(BYZ).alive {
            break;
        }
        let to = s.cities[&cities[0]].pos;
        for u in s.units.values_mut().filter(|u| u.owner == SELLER) {
            u.goto = Some(to);
        }
    }
    assert!(!s.player(BYZ).alive, "the siege ends in the fall");

    let (s, _) = collapse_world(&[]);
    let (mut s, events) = step(&s, &[]);
    assert_eq!(fell(&events), [(BYZ, SELLER)]);
    assert!(s.fought.is_empty(), "walked in");
    let raided = (0..10).any(|_| {
        let (next, events) = step(&s, &[]);
        s = next;
        events.iter().any(
            |e| matches!(e, Event::Battle { attacker_owner, .. } if attacker_owner.is_barbarian()),
        )
    });
    assert!(raided && s.fought.is_empty());
}

/// Rescuing Constantinople counts for the rescuer and the army it drives out, not for Byzantium.
#[test]
fn a_rescue_counts_as_fighting_for_the_two_that_fought() {
    let (mut s, cities) = collapse_world(&[]);
    ally(&mut s, BYZ, THIRD);
    for u in s.units.values_mut().filter(|u| u.owner == SELLER) {
        u.hp = 1;
    }
    let late = spawn_unit(&mut s, THIRD, UnitKind::Spearman, h(1, 5));
    s.units.get_mut(&late).unwrap().goto = Some(s.cities[&cities[0]].pos);
    let (next, events) = step(&s, &[]);
    assert_eq!(fell(&events), []);
    assert_eq!(next.cities[&cities[0]].owner, BYZ);
    let fought = BTreeSet::from([s.team_of(SELLER), s.team_of(THIRD)]);
    assert_eq!(next.fought, fought);
}

/// `THIRD`'s Byzantium takes ours while our ally `SELLER` takes `THIRD`'s, and so inherits ours.
/// Ours goes home and only `THIRD` falls.
#[test]
fn a_conquest_that_passes_to_an_ally_goes_home_instead() {
    for first in [BYZ, THIRD] {
        let (mut s, [ours, town, theirs, other]) = reciprocal(first);
        ally(&mut s, BYZ, SELLER);
        for u in s.units.values_mut().filter(|u| u.owner == BYZ) {
            u.owner = SELLER;
        }
        let (next, events) = step(&s, &[]);
        assert_eq!(fell(&events), [(THIRD, SELLER)], "first {first:?}");
        assert!(next.player(BYZ).alive && !next.player(THIRD).alive);
        assert_eq!(next.cities[&theirs].owner, SELLER);
        for city in [ours, town] {
            let c = &next.cities[&city];
            assert_eq!((c.owner, c.occupied_from), (BYZ, None), "first {first:?}");
        }
        assert_eq!(next.capital_of(BYZ).map(|c| c.id), Some(ours));
        assert_eq!(camps(&next), [s.cities[&other].pos], "first {first:?}");
        let points = usual(&next, s.team_of(SELLER));
        assert_eq!(points, 800, "only THIRD's capital");
    }
}

/// Three Byzantiums, each holding the next one's capital: nobody is left standing to conquer
/// them, so every capital goes home.
#[test]
fn a_closed_loop_of_byzantiums_all_stand() {
    for reverse in [false, true] {
        let (mut s, [ours, _, theirs, _]) = reciprocal(BYZ);
        s.player_mut(SELLER).faction = Faction::Byzantium;
        let last = s.capital_of(SELLER).unwrap().id;
        s.units.clear();
        let mut armies = [
            (ours, THIRD, h(4, 5)),
            (theirs, SELLER, h(19, 2)),
            (last, BYZ, h(13, 5)),
        ];
        if reverse {
            armies.reverse();
        }
        for (capital, by, from) in armies {
            storm(&mut s, capital, by, from);
        }
        let (next, events) = step(&s, &[]);
        let tag = format!("reverse {reverse}");
        assert_eq!(fell(&events), [], "{tag}");
        for (p, capital) in [(BYZ, ours), (THIRD, theirs), (SELLER, last)] {
            assert_eq!(next.capital_of(p).map(|c| c.id), Some(capital), "{tag}");
        }
    }
}

/// The final blows in `viewer`'s report of the turn from `s` to `next`: the empire each ended, the
/// city and who struck it.
fn decisive(
    s: &GameState,
    next: &GameState,
    events: &[Event],
    viewer: PlayerId,
) -> Vec<(PlayerId, CityId, PlayerId)> {
    use legatum_core::event_visibility::{event_visibility_view, visible_events};
    let (before, after) = (
        event_visibility_view(s, viewer),
        event_visibility_view(next, viewer),
    );
    let mut blows = Vec::new();
    for e in visible_events(events, &before, &after) {
        let json = serde_json::to_value(&e).unwrap();
        for fallen in json["decisive"].as_array().into_iter().flatten() {
            let (city, by) = match e.as_event().unwrap() {
                Event::CityCaptured { city, to, .. } => (*city, *to),
                Event::CityRazed { city, by, .. } => (*city, *by),
                other => panic!("{other:?}"),
            };
            blows.push((PlayerId(fallen.as_u64().unwrap() as u8), city, by));
        }
    }
    blows.sort();
    blows
}

/// Only the conqueror's own capture is the final blow, not that of an army that lost the capital
/// again.
#[test]
fn the_final_blow_is_the_capture_by_the_army_that_keeps_the_capital() {
    let (mut s, cities) = collapse_world(&[]);
    s.player_mut(THIRD).faction = Faction::Athens;
    for u in s.units.values_mut().filter(|u| u.owner == SELLER) {
        u.hp = 1;
    }
    let late = spawn_unit(&mut s, THIRD, UnitKind::Spearman, h(1, 5));
    s.units.get_mut(&late).unwrap().goto = Some(s.cities[&cities[0]].pos);
    let (next, events) = step(&s, &[]);
    assert_eq!(fell(&events), [(BYZ, THIRD)]);
    let blow = |viewer| decisive(&s, &next, &events, viewer);
    assert_eq!(blow(THIRD), [(BYZ, cities[0], THIRD)]);
    assert_eq!(blow(SELLER), []);

    // The conqueror of a Byzantium that had just conquered another ended both.
    let (mut s, [ours, _, theirs, _]) = reciprocal(THIRD);
    for u in s.units.values_mut().filter(|u| u.owner == BYZ) {
        u.owner = SELLER;
    }
    let (next, events) = step(&s, &[]);
    let blows = decisive(&s, &next, &events, SELLER);
    let both = [(BYZ, ours, SELLER), (THIRD, theirs, SELLER)];
    assert_eq!(blows, both);
}

/// The Celts sack a capital that is not an original one. The enemy's sack ends Byzantium. A
/// Celtic teammate frees the city instead of sacking it.
#[test]
fn a_sacked_capital_falls_only_to_an_enemy() {
    for friend in [false, true] {
        for late_first in [false, true] {
            let tag = format!("friend {friend}, late first {late_first}");
            let (mut s, cities) = collapse_world(&[]);
            // Original capitals are never sacked.
            s.cities.get_mut(&cities[0]).unwrap().original_capital = false;
            if friend {
                s.player_mut(THIRD).team = s.team_of(BYZ);
            }
            s.units.clear();
            let armies = [(SELLER, h(4, 5), 1), (THIRD, h(1, 5), 100)];
            let order = if late_first { [1, 0] } else { [0, 1] };
            for (by, from, hp) in order.map(|i| armies[i]) {
                let unit = storm(&mut s, cities[0], by, from);
                s.units.get_mut(&unit).unwrap().hp = hp;
            }
            let (next, events) = step(&s, &[]);
            let sacked = events.iter().any(
                |e| matches!(e, Event::CityRazed { city, by: THIRD, .. } if *city == cities[0]),
            );

            assert_eq!(sacked, !friend, "{tag}");
            assert_eq!(next.cities.contains_key(&cities[0]), !sacked, "{tag}");
            assert_eq!(next.player(BYZ).alive, friend, "{tag}");
            let falls = if friend { vec![] } else { vec![(BYZ, THIRD)] };
            assert_eq!(fell(&events), falls, "{tag}");
            assert_eq!(camps(&next).len(), if friend { 0 } else { 3 });
        }
    }
}

/// A flat world of one empire per seat, all met and at War across teams, each with an original
/// capital at `HOMES`.
fn empires(seats: &[(Faction, u8)]) -> GameState {
    let mut setup = GameSetup::all_ai(11);
    (setup.width, setup.height) = (24, 14);
    setup.players.truncate(seats.len());
    for (p, (faction, team)) in setup.players.iter_mut().zip(seats) {
        (p.faction, p.team) = (*faction, TeamId(*team));
    }
    let mut s = blank_game(&setup, Map::new(24, 14, Terrain::Grassland));
    s.barbarians = Some(Default::default());
    let teams = s.teams();
    let d = s.diplomacy.as_mut().unwrap();
    d.meet_all(&teams);
    for r in &mut d.relations {
        r.state = RelationState::War;
    }
    for (i, (c, r)) in HOMES.iter().enumerate().take(seats.len()) {
        capital(&mut s, PlayerId(i as u8), h(*c, *r), 5);
    }
    s
}
const HOMES: [(i32, i32); 4] = [(3, 3), (12, 3), (20, 3), (3, 10)];
const TOWNS: [(i32, i32); 4] = [(12, 10), (20, 10), (8, 6), (16, 6)];

/// The Swiss take Constantinople and lose it to Athens, while the Celts sack the only Swiss city.
/// The Swiss never owned Constantinople, so the Celts ended them, whoever struck first.
#[test]
fn each_empire_that_falls_was_ended_by_one_team() {
    let (byz, swiss, athens, celts) = (PlayerId(0), PlayerId(1), PlayerId(2), PlayerId(3));
    for celts_first in [false, true] {
        let mut s = empires(&[
            (Faction::Byzantium, 0),
            (Faction::Switzerland, 1),
            (Faction::Athens, 2),
            (Faction::Celts, 3),
        ]);
        let [ours, theirs] = [byz, swiss].map(|p| s.capital_of(p).unwrap().id);
        // From next door it arrives before Athens, from three tiles away after it.
        let march = if celts_first { h(13, 3) } else { h(15, 3) };
        let rider = spawn_unit(&mut s, celts, UnitKind::Horseman, march);
        let c = s.cities.get_mut(&theirs).unwrap();
        // Not an original capital, so the Celts sack it.
        (c.hp, c.original_capital) = (0, false);
        s.units.get_mut(&rider).unwrap().goto = Some(h(12, 3));
        let swiss_army = storm(&mut s, ours, swiss, h(4, 3));
        s.units.get_mut(&swiss_army).unwrap().hp = 1;
        storm(&mut s, ours, athens, h(1, 3));
        let (next, events) = step(&s, &[]);
        let blows = |p| decisive(&s, &next, &events, p);
        let sacked = events
            .iter()
            .position(|e| matches!(e, Event::CityRazed { by, .. } if *by == celts));
        let taken = events
            .iter()
            .position(|e| matches!(e, Event::CityCaptured { to, .. } if *to == athens));
        assert!(!next.player(byz).alive && !next.player(swiss).alive);
        assert_eq!(sacked < taken, celts_first);
        assert_eq!(blows(athens), [(byz, ours, athens)]);
        assert_eq!(blows(celts), [(swiss, theirs, celts)]);
        assert_eq!((blows(byz), blows(swiss)), (vec![], vec![]));
    }
}

/// `city` belongs to its owner by law, and an army of `by` holds it from an earlier turn, with a
/// garrison of `hp` when that is above 0.
fn occupy(s: &mut GameState, city: CityId, by: PlayerId, hp: i32) {
    let c = s.cities.get_mut(&city).unwrap();
    (c.occupied_from, c.owner, c.is_capital) = (Some(c.owner), by, false);
    let pos = c.pos;
    if hp > 0 {
        let garrison = spawn_unit(s, by, UnitKind::Spearman, pos);
        s.units.get_mut(&garrison).unwrap().hp = hp;
    }
}

/// Athens holds the last town the Swiss own by law, and the Swiss take Constantinople
/// and lose it to Athens. When the Celts then destroy that town, they ended the Swiss, not Athens.
#[test]
fn an_empire_is_ended_by_whoever_destroys_its_last_legal_city() {
    let (byz, swiss, athens, celts) = (PlayerId(0), PlayerId(1), PlayerId(2), PlayerId(3));
    for sacked in [false, true] {
        for reversed in [false, true] {
            for late in [false, true] {
                let mut s = empires(&[
                    (Faction::Byzantium, 0),
                    (Faction::Switzerland, 1),
                    (Faction::Athens, 2),
                    (Faction::Celts, 3),
                ]);
                let ours = s.capital_of(byz).unwrap().id;
                let first = s.capital_of(swiss).unwrap().id;
                s.cities.remove(&first);
                for t in &mut s.map.tiles {
                    t.city = t.city.filter(|c| *c != first);
                }
                let town = city(&mut s, swiss, h(12, 10), 1);
                occupy(&mut s, town, athens, 1);
                s.cities.get_mut(&town).unwrap().hp = 0;
                let mut armies = vec![(swiss, h(4, 3), 1), (athens, h(1, 3), 100)];
                if reversed {
                    armies.reverse();
                }
                for (by, from, hp) in armies {
                    let unit = storm(&mut s, ours, by, from);
                    s.units.get_mut(&unit).unwrap().hp = hp;
                }
                if sacked {
                    let from = if late { h(15, 10) } else { h(13, 10) };
                    let rider = spawn_unit(&mut s, celts, UnitKind::Horseman, from);
                    s.units.get_mut(&rider).unwrap().goto = Some(h(12, 10));
                }
                let (next, events) = step(&s, &[]);
                let tag = format!("sacked {sacked}, reversed {reversed}, late {late}");
                assert_eq!(next.player(swiss).alive, !sacked, "{tag}");
                assert_eq!(next.cities.contains_key(&town), !sacked, "{tag}");
                let blows = |p| decisive(&s, &next, &events, p);
                assert_eq!(blows(athens), [(byz, ours, athens)], "{tag}");
                let theirs = if sacked {
                    vec![(swiss, town, celts)]
                } else {
                    vec![]
                };
                assert_eq!(blows(celts), theirs, "{tag}");
                // Whose town it was by law stays out of every report.
                for p in [byz, swiss, athens, celts] {
                    let (before, after) = (player_view(&s, p), player_view(&next, p));
                    let told =
                        legatum_core::event_visibility::visible_events(&events, &before, &after);
                    assert!(
                        !serde_json::to_string(&told)
                            .unwrap()
                            .contains("\"legal\":1")
                    );
                }
            }
        }
    }
}

/// Who ended each empire, worked out from the turn's captures and sacks alone: replay who holds
/// each city and whose it is by law. A Byzantium falls to whoever holds its capital when armies
/// stop, or on to that one's own conqueror. Anyone else ends when the last city it owns goes.
fn expected_blows(
    s: &GameState,
    next: &GameState,
    events: &[Event],
) -> BTreeMap<PlayerId, (CityId, PlayerId)> {
    let mut holder: BTreeMap<CityId, PlayerId> =
        s.cities.values().map(|c| (c.id, c.owner)).collect();
    let mut law: BTreeMap<CityId, PlayerId> = (s.cities.values())
        .map(|c| (c.id, c.occupied_from.unwrap_or(c.owner)))
        .collect();
    let mut sacked: BTreeMap<CityId, PlayerId> = BTreeMap::new();
    let mut last: BTreeMap<PlayerId, (CityId, PlayerId)> = BTreeMap::new();
    let mut armies_stopped = None;
    for e in events {
        let was = law.clone();
        let mut blow = None;
        match e {
            Event::CapitalFell { .. } if armies_stopped.is_none() => {
                armies_stopped = Some((holder.clone(), sacked.clone()));
            }
            Event::CityCaptured { city, to, .. } => {
                blow = Some((*city, *to));
                let home = law[city];
                let freed = s.same_team(*to, home);
                holder.insert(*city, if freed { home } else { *to });
            }
            Event::CityLiberated { city, to, .. } => {
                holder.insert(*city, *to);
                law.insert(*city, *to);
            }
            Event::CityRazed { city, by, .. } => {
                blow = Some((*city, *by));
                holder.remove(city);
                law.remove(city);
                sacked.insert(*city, *by);
            }
            _ => {}
        }
        // Whoever owned the city and has none left was ended by this, unless it gains another.
        if let Some((city, by)) = blow
            && let Some(loser) = was.get(&city)
            && law.get(&city) != Some(loser)
            && !law.values().any(|p| p == loser)
        {
            last.insert(*loser, (city, by));
        }
    }
    let (holder, sacked) = armies_stopped.unwrap_or((holder, sacked));
    let taker = |p: PlayerId| {
        let capital = s.capital_of(p)?.id;
        let by = *holder.get(&capital).or(sacked.get(&capital))?;
        (s.player(p).faction == Faction::Byzantium && !s.same_team(by, p)).then_some((capital, by))
    };
    let mut ended = BTreeMap::new();
    for p in s.players.iter().map(|p| p.id) {
        if let Some((capital, mut by)) = taker(p) {
            while let Some((_, next)) = taker(by) {
                by = next;
            }
            ended.insert(p, (capital, by));
        } else if !next.player(p).alive {
            ended.extend(last.get(&p).map(|blow| (p, *blow)));
        }
    }
    ended
}

/// Random small wars around one or more Byzantiums: every outcome keeps the same promises.
#[test]
fn every_way_constantinople_can_fall_keeps_the_same_promises() {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for seed in 1..=800u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut roll = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 32) as usize % n
        };
        let n = 2 + roll(3);
        let mut seats: Vec<(Faction, u8)> = Vec::new();
        for i in 0..n {
            let faction = [
                Faction::Byzantium,
                Faction::Byzantium,
                Faction::Celts,
                Faction::Celts,
                Faction::Switzerland,
                Faction::Athens,
            ][if i == 0 { 0 } else { roll(6) }];
            seats.push((faction, roll(n) as u8));
        }
        // Half the wars give the first Byzantium a Celtic partner and a capital that can be sacked.
        let partner = seed % 2 == 0;
        if partner {
            seats[1] = (Faction::Celts, seats[0].1);
        }
        let mut base = empires(&seats);
        for (c, r) in TOWNS {
            if roll(2) == 0 {
                city(
                    &mut base,
                    PlayerId(roll(n) as u8),
                    h(c, r),
                    1 + roll(5) as i32,
                );
            }
        }
        // Some towns are already occupied, by a garrison that may be about to die.
        let mut occupied = Vec::new();
        for c in base.cities.values().filter(|c| !c.is_capital) {
            let by = PlayerId(roll(n) as u8);
            if roll(3) > 0 && !base.same_team(by, c.owner) {
                occupied.push((c.id, by, [0, 1, 1, 100][roll(4)]));
            }
        }
        // An empire with a town may have lost its first capital long ago.
        for p in 1..n as u8 {
            let owned: Vec<_> = base.cities_of(PlayerId(p)).map(|c| c.id).collect();
            if seats[usize::from(p)].0 != Faction::Byzantium && owned.len() > 1 && roll(3) > 0 {
                base.cities.remove(&owned[0]);
                for t in &mut base.map.tiles {
                    t.city = t.city.filter(|c| *c != owned[0]);
                }
            }
        }
        for c in base.cities.values_mut().filter(|c| c.is_capital) {
            c.original_capital = roll(2) == 0 && !(partner && c.owner == BYZ);
        }
        // Up to four armies near each city, some about to die, some arriving after the others.
        let mut armies = Vec::new();
        // Often one weak army takes Constantinople and another takes it from them.
        if roll(3) > 0 {
            let ours = base.capital_of(BYZ).unwrap().id;
            let second = if partner && roll(2) == 0 { 1 } else { roll(n) };
            armies.push((ours, PlayerId(roll(n) as u8), h(4, 3), 1));
            armies.push((ours, PlayerId(second as u8), h(1, 3), 100));
        }
        for c in base.cities.values() {
            let mut from: Vec<Hex> = c.pos.within(2);
            from.retain(|at| {
                base.city_at(*at).is_none() && !armies.iter().any(|(_, _, used, _)| used == at)
            });
            for _ in 0..roll(5) {
                let at = from.remove(roll(from.len()));
                armies.push((c.id, PlayerId(roll(n) as u8), at, [1, 1, 40, 100][roll(4)]));
            }
        }
        for reversed in [false, true] {
            let tag = format!("seed {seed}, reversed {reversed}, {seats:?}");
            let mut s = base.clone();
            for (town, by, hp) in &occupied {
                occupy(&mut s, *town, *by, *hp);
            }
            let mut order = armies.clone();
            if reversed {
                order.reverse();
            }
            for (target, by, at, hp) in order {
                let unit = storm(&mut s, target, by, at);
                s.units.get_mut(&unit).unwrap().hp = hp;
            }
            let run = || std::panic::catch_unwind(|| step(&s, &[]));
            let (next, events) = run().unwrap_or_else(|_| panic!("panicked: {tag}"));
            let again = run().unwrap();
            assert!(
                again == (next.clone(), events.clone()),
                "not repeatable: {tag}"
            );

            let falls = fell(&events);
            let expected = expected_blows(&s, &next, &events);
            let credited: BTreeMap<_, _> = (expected.iter())
                .filter(|(p, (_, by))| !by.is_barbarian() && !s.same_team(**p, *by))
                .collect();
            // Every seat's report, with the reader's team.
            let ended = next.players.iter().any(|p| !p.alive);
            let marks: Vec<_> = (s.players.iter().filter(|_| ended))
                .flat_map(|v| {
                    let blows = decisive(&s, &next, &events, v.id);
                    blows.into_iter().map(|b| (v.team, b))
                })
                .collect();
            for p in &s.players {
                let conquered: Vec<_> = falls.iter().filter(|f| f.0 == p.id).collect();
                let out = events
                    .iter()
                    .filter(
                        |e| matches!(e, Event::PlayerEliminated { player, .. } if *player == p.id),
                    )
                    .count();
                let now = next.player(p.id);
                assert_eq!(out, usize::from(!now.alive), "told once: {tag}");
                let blows: Vec<_> = marks.iter().filter(|(_, b)| b.0 == p.id).collect();
                // Everyone on the team that ended it is told so, of that one blow, and nobody else.
                let due: Vec<_> = (credited.get(&p.id).into_iter())
                    .flat_map(|(city, by)| {
                        let mates = s.players.iter().filter(|v| s.same_team(v.id, *by));
                        mates.map(|v| (v.team, (p.id, *city, *by)))
                    })
                    .collect();
                assert_eq!(blows, due.iter().collect::<Vec<_>>(), "{:?}, {tag}", p.id);
                let captor = conquered.first().map(|f| f.1);
                if captor.is_some() {
                    let conqueror = expected.get(&p.id).map(|b| b.1);
                    assert_eq!(captor, conqueror, "{:?}, {tag}", p.id);
                }
                let relay = p.faction != Faction::Byzantium
                    && events.iter().any(|e| {
                        matches!(e, Event::CityCaptured { city, from, .. }
                                if *from == p.id && s.cities[city].owner != p.id)
                    });
                if out == 1 && relay {
                    *seen.entry("ended after losing a conquest").or_default() += 1;
                }
                if out == 1 && captor.is_none() {
                    *seen.entry("ended by law").or_default() += 1;
                }
                if out == 1 {
                    *seen.entry("eliminated").or_default() += 1;
                }
                if p.faction != Faction::Byzantium {
                    assert_eq!(conquered.len(), 0, "{tag}");
                    continue;
                }
                let old = s.capital_of(p.id).unwrap().id;
                if let [(_, captor)] = conquered[..] {
                    *seen.entry("fell").or_default() += 1;
                    assert!(!now.alive, "{tag}");
                    assert!(!s.same_team(*captor, p.id), "fell to a partner: {tag}");
                    assert!(next.cities.values().all(|c| c.owner != p.id), "{tag}");
                    if let Some(c) = next.cities.get(&old) {
                        assert_eq!((c.owner, c.is_capital), (*captor, false), "{tag}");
                    }
                    continue;
                }
                assert_eq!(conquered.len(), 0, "falls once: {tag}");
                match next.cities.get(&old) {
                    Some(c) => {
                        assert!(now.alive && c.is_capital, "lost its capital: {tag}");
                        assert_eq!((c.owner, c.occupied_from), (p.id, None), "{tag}");
                        let taken = events
                            .iter()
                            .any(|e| matches!(e, Event::CityCaptured { city, .. } if *city == old));
                        *seen
                            .entry(if taken { "came home" } else { "held" })
                            .or_default() += 1;
                    }
                    None => panic!("stands without its capital: {tag}"),
                }
            }
        }
    }
    for (outcome, least) in [
        ("eliminated", 10),
        ("fell", 10),
        ("came home", 10),
        ("held", 10),
        ("ended by law", 10),
        ("ended after losing a conquest", 1),
    ] {
        assert!(
            seen.get(outcome).is_some_and(|n| *n >= least),
            "{outcome}: {seen:?}"
        );
    }
}

/// An allied pair storms Byzantium together: one takes the capital, the other a town.
#[test]
fn allies_each_keep_what_they_take_whatever_the_unit_ids() {
    for capital_first in [true, false] {
        let (mut s, cities) = collapse_world(&[]);
        s.player_mut(THIRD).faction = Faction::Athens;
        s.player_mut(THIRD).team = s.team_of(SELLER);
        s.units.clear();
        let mut armies = [(cities[0], SELLER, h(4, 5)), (cities[1], THIRD, h(4, 10))];
        if !capital_first {
            armies.reverse();
        }
        for (city, by, from) in armies {
            storm(&mut s, city, by, from);
        }
        let (next, _) = step(&s, &[]);
        let tag = format!("capital first {capital_first}");
        assert!(!next.player(BYZ).alive, "{tag}");
        for (city, owner) in [(cities[0], SELLER), (cities[1], THIRD)] {
            let c = &next.cities[&city];
            assert_eq!((c.owner, c.occupied_from), (owner, None), "{tag}");
        }
        assert_eq!(camps(&next).len(), 1, "{tag}");
    }
}

/// A town whose garrison falls the turn the capital does is Byzantium's again
/// (#4111), so nobody holds it and it becomes a camp.
#[test]
fn a_town_returned_the_same_turn_becomes_a_camp() {
    let (mut s, cities) = collapse_world(&[]);
    let c = s.cities.get_mut(&cities[1]).unwrap();
    (c.owner, c.occupied_from, c.hp) = (THIRD, Some(BYZ), 0);
    let guard = spawn_unit(&mut s, THIRD, UnitKind::Spearman, h(3, 10));
    s.units.get_mut(&guard).unwrap().hp = 1;
    let archer = spawn_unit(&mut s, BYZ, UnitKind::Archer, h(3, 12));
    let shot = Order::RangedAttack {
        unit: archer,
        target: h(3, 10),
    };
    let (next, events) = step(&s, &[(BYZ, vec![shot])]);
    let home = |e: &Event| matches!(e, Event::CityLiberated { city, .. } if *city == cities[1]);
    assert!(events.iter().any(home), "{events:#?}");
    assert!(!next.cities.contains_key(&cities[1]));
    assert_eq!(camps(&next).len(), 2);
}

/// Whether Byzantium owns or only occupies a town the viewer has not seen decides what becomes of
/// it, so the stakes a rival is shown must not change with it. Every known empire's lawful number
/// of cities is public (`LimitedWarsView::standings`), so what the fall adds to it is compared.
#[test]
fn the_stakes_never_tell_what_an_unseen_town_is() {
    let (mut s, cities) = collapse_world(&[]);
    let hidden = city(&mut s, BYZ, h(20, 11), 4);
    let shown = |s: &GameState, p| {
        let view = player_view(s, p);
        let public = view::public_view(s);
        for detail in [view::ViewDetail::Decisions, view::ViewDetail::Map] {
            let light = view::player_view_detail(s, p, &public, detail);
            assert_eq!(light.byzantine_capitals, view.byzantine_capitals);
        }
        let mut stakes = view.byzantine_capitals;
        let known = view.diplomacy.limited.clone().unwrap().standings;
        for f in stakes.iter().filter(|f| f.charge.is_some()) {
            let public = conquest_charge::charge(&f.standings, view.team, f.conquests, 0);
            assert_eq!(f.charge, Some(public));
        }
        for r in stakes.iter_mut().flat_map(|f| &mut f.standings) {
            r.cities -= known.iter().find(|k| k.player == r.player).unwrap().cities;
        }
        // The weight follows from those public numbers, as just checked.
        for c in stakes.iter_mut().filter_map(|f| f.charge.as_mut()) {
            (c.position, c.points) = (position::position(&[], TeamId(0)), 0);
        }
        stakes
    };
    let owned = (shown(&s, SELLER), shown(&s, BYZ));
    s.cities.get_mut(&hidden).unwrap().occupied_from = Some(THIRD);
    let occupied = (shown(&s, SELLER), shown(&s, BYZ));
    assert_eq!(owned.0, occupied.0);
    assert_eq!((owned.1[0].towns, occupied.1[0].towns), (3, 2));
    assert_eq!(owned.1[0].capital, Some(cities[0]));

    // At the edge of reach, where a hidden city that goes home would bring its owner near.
    let (mut s, _) = collapse_world(&[]);
    let keep = s.capital_of(SELLER).unwrap().id;
    s.cities.retain(|id, c| c.owner != SELLER || *id == keep);
    s.cities.get_mut(&keep).unwrap().pos = h(6, 5);
    let third = s.capital_of(THIRD).unwrap().id;
    s.cities.get_mut(&third).unwrap().pos = h(22, 5);
    let hidden = city(&mut s, BYZ, h(12, 10), 4);
    let owned = shown(&s, SELLER);
    s.cities.get_mut(&hidden).unwrap().occupied_from = Some(THIRD);
    assert_eq!(owned, shown(&s, SELLER));
    assert!(owned[0].joiners.is_empty() && owned[0].others);
}

/// Provinces take in what the conqueror keeps and drop what is lost. A campaign is not told of a
/// Peace that never was: the planner says the city was taken.
#[test]
fn provinces_and_campaigns_follow_the_fall() {
    let mut s = empires(&[(Faction::Byzantium, 0), (Faction::Switzerland, 1)]);
    let swiss = SELLER;
    let rules = &mut s.setup.rule_experiments;
    (rules.provinces, rules.campaigns) = (true, true);
    let [ours, theirs] = [BYZ, swiss].map(|p| s.capital_of(p).unwrap().id);
    let held = city(&mut s, BYZ, h(12, 10), 3);
    let lost = city(&mut s, BYZ, h(8, 6), 3);
    occupy(&mut s, held, swiss, 100);
    for i in 0..s.map.len() {
        s.players[1].explored.set(i);
    }
    spawn_unit(&mut s, BYZ, UnitKind::Spearman, h(14, 10));
    let orders = [(held, h(12, 12)), (lost, h(10, 6)), (ours, h(5, 5))].map(|(city, at)| {
        let member = spawn_unit(&mut s, swiss, UnitKind::Archer, at);
        Order::SetCampaign {
            city,
            members: vec![member],
        }
    });
    let (groups, wrong) = legatum_core::campaigns::edited(&player_view(&s, swiss), &orders);
    assert!(wrong.is_empty(), "{wrong:?}");
    s.player_mut(swiss).campaigns = groups;
    // Everybody's cities are sorted into provinces first.
    let (mut s, _) = step(&s, &[]);
    assert!(s.player(BYZ).provinces.hand_run.contains(&lost));
    storm(&mut s, ours, swiss, h(4, 3));
    let (next, _) = step(&s, &[]);
    assert!(!next.player(BYZ).alive);
    assert!(next.player(BYZ).provinces.is_empty());
    assert!(!next.cities.contains_key(&lost));
    let mut run = next.player(swiss).provinces.hand_run.clone();
    run.sort();
    assert_eq!(run, [ours, theirs, held]);
    let groups = &next.player(swiss).campaigns;
    let kept: Vec<_> = groups.iter().map(|g| g.city).collect();
    assert_eq!(kept, [held, lost, ours]);
    for g in groups {
        assert_eq!(g.stopped, None, "{}", g.name);
    }
}

/// Byzantium and its teammate can order a unit into the capital that arrives after the enemy and
/// wins it back. The same order from an ally is refused, as the Guide says.
#[test]
fn a_rescue_can_be_ordered_by_byzantium_or_a_teammate_but_not_an_ally() {
    for friend in ["own", "teammate", "ally"] {
        let (mut s, cities) = collapse_world(&[]);
        let by = if friend == "own" { BYZ } else { THIRD };
        match friend {
            "teammate" => s.player_mut(THIRD).team = s.team_of(BYZ),
            "ally" => ally(&mut s, BYZ, THIRD),
            _ => {}
        }
        for u in s.units.values_mut().filter(|u| u.owner == SELLER) {
            u.hp = 1;
        }
        let unit = spawn_unit(&mut s, by, UnitKind::Spearman, h(1, 5));
        let to = s.cities[&cities[0]].pos;
        let orders = vec![Order::MoveUnit { unit, to }];
        let refused = legatum_core::validate_orders(&s, by, &orders);
        if friend == "ally" {
            assert!(refused[0].message.contains("can't stop there"));
            continue;
        }
        assert!(refused.is_empty(), "{friend}: {refused:?}");
        let (next, events) = step(&s, &[(by, orders)]);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::CityCaptured { to: SELLER, .. }))
        );
        assert!(next.player(BYZ).alive, "{friend}");
        assert_eq!(next.cities[&cities[0]].owner, BYZ, "{friend}");
    }
}

/// Sam, 2026-12-30: "the cities you were occupying that now change hands to you should still cause
/// the same amount of anger from other civs and coalition building against you."
#[test]
fn the_fall_angers_neighbours_as_much_as_a_peace_for_the_same_cities() {
    let points = |s: &GameState, p| usual(s, s.team_of(p));
    let (mut s, [capital, a, b]) = {
        let (s, c) = collapse_world(&[]);
        (s, [c[0], c[1], c[2]])
    };
    s.player_mut(THIRD).faction = Faction::Athens;
    occupy(&mut s, a, SELLER, 0);
    // The order that could take the capital says it first: 8 for an original capital, 4 for the town.
    let shown = player_view(&s, SELLER).byzantine_capitals[0].clone();
    assert_eq!(shown.conquests, 1200);
    let (next, _) = step(&s, &[]);
    assert!(!next.player(BYZ).alive);
    assert_eq!(points(&next, SELLER), shown.conquests);
    // Once: neither the capture nor the next turn adds to it.
    let (later, _) = step(&next, &[]);
    assert_eq!(points(&later, SELLER), shown.conquests);

    // The same two cities by a Peace, in a game without the fall.
    let (mut peace, _) = collapse_world(&[FactionRule::ByzantiumCollapse]);
    peace.units.clear();
    for c in [capital, a, b] {
        occupy(&mut peace, c, SELLER, 0);
    }
    let terms = Order::ProposeSettlement {
        to: peace.team_of(BYZ),
        cities: vec![capital, a],
        impose: true,
        concession: None,
    };
    // One turn for the War to be on the books.
    let (peace, _) = step(&peace, &[]);
    let (peace, _) = step(&peace, &[(SELLER, vec![terms])]);
    assert_eq!(peace.cities[&a].occupied_from, None);
    assert_eq!(points(&peace, SELLER), points(&next, SELLER));

    // Another army pays for the town it keeps, on the same terms, and the captor doesn't.
    occupy(&mut s, b, THIRD, 0);
    assert_eq!(
        player_view(&s, SELLER).byzantine_capitals[0].conquests,
        shown.conquests
    );
    let (next, _) = step(&s, &[]);
    assert_eq!(next.cities[&b].owner, THIRD);
    assert_eq!((points(&next, SELLER), points(&next, THIRD)), (1200, 400));

    // Towns that turn barbarian cost nobody anything.
    let (s, _) = collapse_world(&[]);
    let (next, _) = step(&s, &[]);
    assert_eq!(camps(&next).len(), 2);
    assert_eq!((points(&next, SELLER), points(&next, THIRD)), (800, 0));
}

#[test]
fn the_forecast_of_the_fall_names_who_may_unite_and_byzantium_sees_none() {
    let (mut s, _) = collapse_world(&[]);
    // One turn for the War to be on the books, its army still beside the capital.
    s.units.values_mut().for_each(|u| u.goto = None);
    let (s, _) = step(&s, &[]);
    let (byz, third) = (s.team_of(BYZ), s.team_of(THIRD));
    let shown = |s: &GameState, p| player_view(s, p).byzantine_capitals[0].clone();
    // In reach and met, as the Peace table lists them. Byzantium itself will be gone.
    let front = player_view(&s, SELLER).diplomacy.limited.clone().unwrap();
    let war = front.wars.iter().find(|w| w.enemy == byz).unwrap();
    assert!(!shown(&s, SELLER).joiners.contains(&byz));
    assert_eq!(shown(&s, SELLER).joiners, war.joiners);
    let own = shown(&s, BYZ);
    assert_eq!((own.conquests, own.joiners), (0, vec![]));
    // An ally of the conqueror can't.
    let mut friends = s.clone();
    ally(&mut friends, SELLER, THIRD);
    assert!(!shown(&friends, SELLER).joiners.contains(&third));
}

/// The forecast works out reach from the cities each empire holds after the fall, so it agrees
/// with the next turn's position.
#[test]
fn who_may_unite_is_counted_from_the_cities_held_after_the_fall() {
    use legatum_core::diplomacy::pact::reach_percent;
    let moved = |s: &mut GameState, id: CityId, at: Hex| {
        s.cities.get_mut(&id).unwrap().pos = at;
    };
    // `base` is the attacker's only city before the fall, `other` the third empire's.
    let world = |base: Hex, other: Hex| {
        let (mut s, cities) = collapse_world(&[]);
        let keep = s.capital_of(SELLER).unwrap().id;
        s.cities.retain(|id, c| c.owner != SELLER || *id == keep);
        let third = s.capital_of(THIRD).unwrap().id;
        moved(&mut s, keep, base);
        moved(&mut s, third, other);
        (s, cities)
    };
    let check = |s: &GameState, listed: bool, why: &str| {
        let mut s = s.clone();
        see_all(&mut s, SELLER);
        let s = &s;
        let fall = player_view(s, SELLER).byzantine_capitals[0].clone();
        assert!(!fall.others, "{why}: nothing is hidden");
        let shown = fall.joiners;
        let (next, _) = step(s, &[]);
        assert!(!next.player(BYZ).alive, "{why}");
        let (team, third) = (next.team_of(SELLER), next.team_of(THIRD));
        assert_eq!(reach_percent(&next, third, team) > 0, listed, "{why}");
        assert_eq!(shown, if listed { vec![third] } else { vec![] }, "{why}");
    };
    // Constantinople brings a distant attacker next to a third empire.
    check(&world(h(21, 5), h(0, 5)).0, true, "the capital is near");
    check(&world(h(6, 5), h(22, 5)).0, false, "all too far");
    // A teammate that outlives Byzantium is judged by its own cities, not by the towns that burn.
    for (at, near) in [(h(22, 5), false), (h(12, 5), true)] {
        let (mut s, cities) = world(h(6, 5), at);
        let byz = s.team_of(BYZ);
        s.player_mut(THIRD).team = byz;
        assert!(s.cities.contains_key(&cities[1]), "a Byzantine town");
        check(&s, near, "the teammate");
    }
    // A city Byzantium only occupied goes home, and brings its owner into reach.
    let (mut s, cities) = world(h(6, 5), h(22, 5));
    let town = s.cities.get_mut(&cities[1]).unwrap();
    (town.founder, town.occupied_from) = (THIRD, Some(THIRD));
    check(&s, true, "the returned city");
    // Another people's first capital goes back to its founder.
    let (mut s, cities) = world(h(6, 5), h(22, 5));
    let town = s.cities.get_mut(&cities[1]).unwrap();
    (town.founder, town.original_capital) = (THIRD, true);
    check(&s, true, "the returned capital");
    // The Celts sack a capital that isn't an original one, so it brings them no nearer.
    let (mut s, cities) = world(h(21, 5), h(0, 5));
    s.player_mut(SELLER).faction = Faction::Celts;
    s.player_mut(THIRD).faction = Faction::Athens;
    s.cities.get_mut(&cities[0]).unwrap().original_capital = false;
    check(&s, false, "the sacked capital");
}

fn see_all(s: &mut GameState, p: PlayerId) {
    for i in 0..s.map.len() {
        s.player_mut(p).explored.set(i);
    }
}

/// A random position where `SELLER` can take Constantinople this turn: who holds, founded and
/// occupies each city, who lives, who has met whom, and the treaties all vary.
fn random_fall(seed: u64) -> GameState {
    let mut rng = rng::Rng::derive(seed, &[0x4641_4c4c]);
    let mut pick = |n: usize| rng.range(0, n as i64 - 1) as usize;
    let spots: Vec<Hex> = (0..5)
        .flat_map(|c| (0..3).map(move |r| h(2 + 9 * c, 2 + 5 * r)))
        .collect();
    let mut setup = GameSetup::all_ai(11);
    (setup.width, setup.height) = (48, 15);
    setup.players.truncate(5);
    let captor = [Faction::Switzerland, Faction::Celts, Faction::Mongols][pick(3)];
    let kinds = [
        Faction::Byzantium,
        captor,
        Faction::Athens,
        Faction::India,
        Faction::Germany,
    ];
    for (i, p) in setup.players.iter_mut().enumerate() {
        (p.faction, p.team) = (kinds[i], TeamId(i as u8));
    }
    // Sometimes a teammate for Byzantium, or for the conqueror.
    match pick(4) {
        0 => setup.players[4].team = TeamId(0),
        1 => setup.players[4].team = TeamId(1),
        _ => {}
    }
    let mut s = blank_game(&setup, Map::new(48, 15, Terrain::Grassland));
    (s.setup.barbarians, s.barbarians) = (true, Some(Default::default()));
    let mut free = spots;
    let mut spot = |pick: &mut dyn FnMut(usize) -> usize| free.swap_remove(pick(free.len()));
    let fallen = PlayerId(3);
    let gone = pick(2) == 0;
    let teams = s.teams();
    let d = s.diplomacy.as_mut().unwrap();
    d.contacts = Some(Default::default());
    for (i, a) in teams.iter().enumerate() {
        for b in &teams[i + 1..] {
            // Byzantium and its conqueror are at War, so they have met.
            if (a.0, b.0) == (0, 1) || pick(5) > 0 {
                d.meet(*a, *b);
            }
        }
    }
    for r in &mut d.relations {
        let states = [
            RelationState::War,
            RelationState::War,
            RelationState::Alliance,
        ];
        // Whoever occupies a city below is at War with its owner.
        r.state = if r.a.0 == 0 || !d.contacts.as_ref().unwrap().contains(&(r.a, r.b)) {
            RelationState::War
        } else {
            states[pick(3)]
        };
    }
    for i in 0..5u8 {
        let at = spot(&mut pick);
        let id = capital(&mut s, PlayerId(i), at, 5);
        if i == 0 && pick(3) == 0 {
            s.cities.get_mut(&id).unwrap().original_capital = false;
        }
    }
    let home = s.capital_of(fallen).unwrap().id;
    if gone {
        // Its first capital passed to Byzantium or to someone else for good.
        s.player_mut(fallen).alive = false;
        let c = s.cities.get_mut(&home).unwrap();
        (c.owner, c.is_capital) = ([BYZ, BYZ, SELLER, THIRD][pick(4)], false);
    } else if pick(2) == 0 {
        // Byzantium took it in a Peace, or only occupies it.
        let at = spot(&mut pick);
        city(&mut s, fallen, at, 3);
        let c = s.cities.get_mut(&home).unwrap();
        (c.owner, c.is_capital) = (BYZ, false);
        c.occupied_from = (pick(2) == 0).then_some(fallen);
    }
    for _ in 0..4 {
        let at = spot(&mut pick);
        match pick(5) {
            // Byzantine, and perhaps in another army's hands.
            0 | 1 => {
                let id = city(&mut s, BYZ, at, 3);
                match pick(4) {
                    0 => occupy(&mut s, id, SELLER, 100),
                    1 => occupy(&mut s, id, THIRD, 100),
                    _ => {}
                }
            }
            // Occupied by Byzantium.
            2 => {
                let id = city(&mut s, THIRD, at, 3);
                occupy(&mut s, id, BYZ, 100);
            }
            _ => {
                city(&mut s, [SELLER, THIRD][pick(2)], at, 3);
            }
        }
    }
    for id in s.cities.keys().copied().collect::<Vec<_>>() {
        for t in s.cities[&id].pos.within(1) {
            let owner = s.cities[&id].owner;
            if let Some(tile) = s.map.get_mut(t) {
                tile.owner = Some(owner);
            }
        }
    }
    let target = s.capital_of(BYZ).unwrap().clone();
    let from = Hex::new(target.pos.q + 1, target.pos.r);
    storm(&mut s, target.id, SELLER, from);
    s
}

/// With the whole map in view, the forecast is the next turn's position: the points charged and
/// exactly the teams that could then unite.
#[test]
fn the_forecast_of_a_random_fall_matches_the_next_turn() {
    use legatum_core::diplomacy::pact::reach_percent;
    let (mut falls, mut listed, mut unlisted, mut most) = (0, 0, 0, 0);
    for seed in 0..400 {
        let mut s = random_fall(seed);
        see_all(&mut s, SELLER);
        let shown = player_view(&s, SELLER).byzantine_capitals[0].clone();
        let (next, _) = step(&s, &[]);
        if next.player(BYZ).alive {
            continue;
        }
        falls += 1;
        let team = next.team_of(SELLER);
        let points = usual(&next, team);
        assert_eq!(shown.conquests, points, "seed {seed}");
        // And as much as they count.
        assert_eq!(
            shown.charge.unwrap().points,
            limited_wars::conquest_points(&next, team),
            "seed {seed}"
        );
        assert!(!shown.others, "seed {seed}: nothing is hidden");
        let d = s.diplomacy.as_ref().unwrap();
        let could: Vec<TeamId> = (next.teams().into_iter())
            .filter(|t| *t != team && next.players.iter().any(|p| p.team == *t && p.alive))
            .filter(|t| d.met(*t, team))
            .filter(|t| d.relation(*t, team).unwrap().state != RelationState::Alliance)
            .collect();
        let near: Vec<TeamId> = (could.iter().copied())
            .filter(|t| reach_percent(&next, *t, team) > 0)
            .collect();
        assert_eq!(shown.joiners, near, "seed {seed}");
        (listed, unlisted) = (listed + near.len(), unlisted + could.len() - near.len());
        most = most.max(points);
    }
    // The cases that matter all came up.
    assert!(falls > 300 && listed > 100 && unlisted > 30 && most >= 2000);
}

/// Nothing hidden shows through: when a change to unseen cities leaves the rest of the view as it
/// was, the stakes stay the same too. The AI plans from this same view.
#[test]
fn hidden_facts_never_change_the_forecast_of_the_fall() {
    let split = |s: &GameState| {
        let mut view = player_view(s, SELLER);
        let falls = std::mem::take(&mut view.byzantine_capitals);
        (falls, serde_json::to_value(view).unwrap())
    };
    let (mut compared, mut uncertain) = (0, 0);
    for seed in 0..150 {
        let mut s = random_fall(seed);
        let mut rng = rng::Rng::derive(seed, &[0x4849_4445]);
        // The viewer has seen Constantinople and about half of the other cities.
        let capital = s.capital_of(BYZ).unwrap().id;
        for c in s.cities.values().cloned().collect::<Vec<_>>() {
            if c.id == capital || c.owner == SELLER || rng.range(0, 1) == 0 {
                let at = s.map.index(c.pos).unwrap();
                s.player_mut(SELLER).explored.set(at);
            }
        }
        // Half of them with the Peace table open on the War.
        if seed % 2 == 0 {
            s.units.values_mut().for_each(|u| u.goto = None);
            s = step(&s, &[]).0;
        }
        let seen: BTreeSet<CityId> = (player_view(&s, SELLER).cities.iter())
            .map(|c| c.id)
            .collect();
        let hidden: Vec<CityId> = (s.cities.keys().copied())
            .filter(|c| !seen.contains(c))
            .collect();
        let before = split(&s);
        for id in hidden {
            for change in 0..5 {
                let mut other = s.clone();
                let row = rng.range(0, 14) as i32;
                let c = other.cities.get_mut(&id).unwrap();
                match change {
                    0 => c.occupied_from = Some(THIRD),
                    1 => c.occupied_from = None,
                    // Who founded a first capital is public: the chronicle and its holder's VP.
                    2 if !c.original_capital => c.founder = THIRD,
                    2 => continue,
                    3 => c.original_capital = !c.original_capital,
                    _ => c.pos = h(rng.range(0, 47) as i32, row),
                }
                let after = split(&other);
                if before.1 == after.1 {
                    assert_eq!(before.0, after.0, "seed {seed}, change {change}");
                    compared += 1;
                    uncertain += usize::from(before.0[0].others);
                }
            }
        }
    }
    assert!(compared > 300 && uncertain > 100, "{compared} {uncertain}");
}

/// A Celtic rite raises warband camps with barbarians off. The lost towns still leave none.
#[test]
fn a_warband_camp_does_not_bring_back_barbarians_that_are_off() {
    let (mut s, cities) = collapse_world(&[]);
    s.setup.barbarians = false;
    assert!(s.barbarians.is_some());
    assert!(!player_view(&s, SELLER).byzantine_capitals[0].camps);
    let (next, events) = step(&s, &[]);
    assert!(!next.player(BYZ).alive && camps(&next).is_empty());
    assert!(cities[1..].iter().all(|c| !next.cities.contains_key(c)));
    let fell = |e: &Event| matches!(e, Event::CapitalFell { camps: false, .. });
    assert!(events.iter().any(fell));
}
