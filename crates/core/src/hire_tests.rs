use super::*;
use crate::game::{blank_game, new_game, spawn_unit};
use crate::rules::{barbarians, resolve_turn, validate_orders};
use crate::state::{GameSetup, Map};
use UnitKind::{Archer, Scout, Settler, Spearman};

const CELT: PlayerId = PlayerId(0);
const RIVAL: PlayerId = PlayerId(1);

fn at(c: i32, r: i32) -> Hex {
    Hex::from_offset(c, r)
}

fn setup(seed: u64) -> GameSetup {
    let mut setup = GameSetup::standard(seed, [Faction::Celts, Faction::Switzerland]);
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.team = TeamId(i as u8);
        if i > 1 && p.faction == Faction::Celts {
            p.faction = Faction::India;
        }
    }
    setup.barbarians = true;
    setup
}

/// Two empires at War on open grass: the Celtic capital at (8,8), the rival's at (20,8).
fn world() -> GameState {
    let mut setup = setup(7);
    (setup.width, setup.height) = (28, 16);
    setup.players.truncate(2);
    let mut s = blank_game(&setup, Map::new(28, 16, Terrain::Grassland));
    for (p, h) in [(CELT, at(8, 8)), (RIVAL, at(20, 8))] {
        crate::rules::cities::found_city_at(&mut s, p, h, false, false, &mut Vec::new());
        s.player_mut(p).gold = 500;
    }
    crate::visibility::update_explored(&mut s);
    s
}

fn camp(s: &mut GameState, h: Hex) {
    barbarians::raise_rite_camp(s, CELT, h, &mut Vec::new());
    crate::visibility::update_explored(s);
}

fn view(s: &GameState, p: PlayerId) -> Option<Box<HireView>> {
    crate::player_view(s, p).hire
}

fn hire(camp: Hex, unit: UnitKind) -> Order {
    Order::HireUnit { camp, kind: unit }
}

fn turn(s: &GameState, orders: &[(PlayerId, Vec<Order>)]) -> (GameState, Vec<Event>) {
    resolve_turn(s, &orders.iter().cloned().collect())
}

fn errors(s: &GameState, orders: &[Order]) -> Vec<String> {
    let errors = validate_orders(s, CELT, orders);
    errors.into_iter().map(|e| e.message).collect()
}

fn soldiers(s: &GameState) -> Vec<(UnitKind, Hex)> {
    s.units_of(CELT).map(|u| (u.kind, u.pos)).collect()
}

fn hired(events: &[Event]) -> usize {
    (events.iter())
        .filter(|e| matches!(e, Event::SoldierHired { .. }))
        .count()
}

/// The Gold a turn with these orders leaves, against the same turn with none.
fn spent(s: &GameState, next: &GameState) -> i32 {
    turn(s, &[]).0.player(CELT).gold - next.player(CELT).gold
}

#[test]
fn celtic_cities_train_scouts_and_settlers_but_no_soldiers() {
    let mut s = world();
    let city = s.capital_of(CELT).unwrap().id;
    s.cities.get_mut(&city).unwrap().population = 3;
    let can = |s: &GameState, unit| economy::can_produce(s, &s.cities[&city], item(unit));
    assert!(can(&s, Scout) && can(&s, Settler));
    assert!(!can(&s, Spearman) && !can(&s, Archer));
    let buy = Order::BuyItem {
        city,
        item: item(Spearman),
    };
    assert_eq!(errors(&s, &[buy]).len(), 1);
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&city], item(Spearman), true).as_deref(),
        Some(REFUSAL)
    );
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::CeltsCampHire);
    assert!(can(&s, Spearman));
    assert!(view(&s, CELT).is_none());
    assert_eq!(errors(&s, &[hire(at(10, 8), Spearman)]).len(), 1);
}

#[test]
fn a_hired_soldier_appears_beside_the_camp_and_acts_next_turn() {
    let mut s = world();
    let c = at(10, 8);
    camp(&mut s, c);
    assert!(view(&s, CELT).unwrap().upkeep.unwrap().free);
    let orders = vec![hire(c, Spearman)];
    assert!(errors(&s, &orders).is_empty());
    let (next, events) = turn(&s, &[(CELT, orders)]);
    assert_eq!(hired(&events), 1);
    let (kind, pos) = soldiers(&next)[0];
    assert_eq!((kind, pos.distance(c)), (Spearman, 1));
    assert_eq!(spent(&s, &next), price(&s, CELT, Spearman));
    assert_eq!(
        price(&s, CELT, Spearman),
        economy::production_cost(&s, CELT, item(Spearman))
    );
    let to = (pos.neighbors().into_iter())
        .find(|h| next.units_at(*h).next().is_none() && h.distance(c) == 2)
        .unwrap();
    let unit = next.units_of(CELT).next().unwrap().id;
    let (after, _) = turn(&next, &[(CELT, vec![Order::MoveUnit { unit, to }])]);
    assert_eq!(after.units[&unit].pos, to);
}

#[test]
fn a_hired_soldier_takes_the_marked_tile_though_another_frees_up() {
    let mut s = world();
    let c = at(10, 8);
    camp(&mut s, c);
    s.units.retain(|_, u| u.pos == c);
    let first = spawn_tile(&s, CELT, c, Spearman).unwrap();
    let guard = crate::game::spawn_unit(&mut s, CELT, Spearman, first);
    let marked = view(&s, CELT).unwrap().sites[0].soldier_at.unwrap();
    assert_ne!(marked, first);
    let to = (first.neighbors().into_iter())
        .find(|h| h.distance(c) == 2)
        .unwrap();
    let orders = vec![Order::MoveUnit { unit: guard, to }, hire(c, Spearman)];
    let (next, _) = turn(&s, &[(CELT, orders)]);
    assert_eq!(next.units[&guard].pos, to);
    assert!(soldiers(&next).contains(&(Spearman, marked)));
}

#[test]
fn a_camp_hires_within_three_tiles_of_a_city_or_on_its_land_and_once_a_turn() {
    let mut s = world();
    let (near, far) = (at(11, 8), at(12, 8));
    camp(&mut s, near);
    camp(&mut s, far);
    for h in [near, far] {
        let team = s.team_of(CELT);
        s.barbarians
            .as_mut()
            .unwrap()
            .known
            .entry(team)
            .or_default()
            .insert(h);
    }
    assert_eq!(sites(&s, CELT), [near]);
    assert!(errors(&s, &[hire(far, Spearman)])[0].starts_with("Hire at a camp"));
    let twice = [hire(near, Spearman), hire(near, Archer)];
    assert_eq!(
        errors(&s, &twice),
        ["Only one soldier a turn can be hired here"]
    );
    let (next, events) = turn(&s, &[(CELT, twice.to_vec())]);
    assert_eq!((hired(&events), soldiers(&next).len()), (1, 1));
    s.map.get_mut(far).unwrap().owner = Some(CELT);
    assert_eq!(sites(&s, CELT), [near, far]);
    // A second city beside the same camp does not make it hire twice.
    crate::rules::cities::found_city_at(&mut s, CELT, at(11, 11), false, false, &mut Vec::new());
    assert_eq!(sites(&s, CELT), [near, far]);
}

#[test]
fn hires_from_one_treasury_are_paid_in_order() {
    let mut s = world();
    let camps = [at(10, 8), at(6, 8)];
    for c in camps {
        camp(&mut s, c);
    }
    s.player_mut(CELT).gold = price(&s, CELT, Spearman) + 5;
    let orders = camps.map(|c| hire(c, Spearman)).to_vec();
    assert!(errors(&s, &orders)[0].starts_with("Needs "));
    let (next, events) = turn(&s, &[(CELT, orders)]);
    assert_eq!((hired(&events), soldiers(&next).len()), (1, 1));
    assert!(next.player(CELT).gold >= 0);
    // A purchase in a city is paid first, whatever the order of the list.
    let scout = Order::BuyItem {
        city: s.capital_of(CELT).unwrap().id,
        item: item(Scout),
    };
    let home = s.capital_of(CELT).unwrap();
    let scout_gold = economy::buy_cost_for(&s, home, item(Scout)).unwrap();
    s.player_mut(CELT).gold = scout_gold.max(price(&s, CELT, Spearman));
    let orders = [hire(camps[0], Spearman), scout];
    assert!(errors(&s, &orders)[0].starts_with("Needs "));
}

/// The list says when only Gold or materials are missing, since this turn's orders may free both.
#[test]
fn a_soldier_short_of_gold_or_materials_says_so() {
    let mut s = world();
    camp(&mut s, at(8, 6));
    s.player_mut(CELT).techs.extend(crate::TechId::ALL);
    let offers = |s: &GameState| view(s, CELT).unwrap().soldiers;
    let needy = (offers(&s).into_iter())
        .find(|o| !o.costs.is_empty() && o.short)
        .expect("a soldier short of materials");
    assert!(needy.blocker.is_some());
    for cost in &needy.costs {
        s.player_mut(CELT).stock.insert(cost.kind, cost.amount);
    }
    s.player_mut(CELT).gold = needy.gold;
    let now = |s: &GameState| offers(s).into_iter().find(|o| o.unit == needy.unit);
    let ready = now(&s).unwrap();
    assert_eq!((ready.blocker, ready.short), (None, false));
    s.player_mut(CELT).gold -= 1;
    assert!(now(&s).unwrap().short);
}

#[test]
fn a_cleared_camp_gives_everything_back() {
    let mut s = world();
    let c = at(10, 8);
    camp(&mut s, c);
    let guard = s.barbarians.as_ref().unwrap().camps[0].guard.unwrap();
    s.units.remove(&guard);
    let raider = spawn_unit(&mut s, RIVAL, Spearman, at(11, 8));
    let march = Order::MoveUnit {
        unit: raider,
        to: c,
    };
    let (next, events) = turn(
        &s,
        &[
            (CELT, vec![hire(c, Spearman)]),
            (RIVAL, vec![march.clone()]),
        ],
    );
    assert!(next.barbarians.as_ref().unwrap().camp_at(c).is_none());
    assert!(soldiers(&next).is_empty());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player: CELT, reason }
        if reason == "Soldier not hired: the camp is gone"))
    );
    let (without, _) = turn(&s, &[(RIVAL, vec![march])]);
    assert_eq!(next.player(CELT).gold, without.player(CELT).gold);
    assert_eq!(next.player(CELT).stock, without.player(CELT).stock);
}

#[test]
fn a_camp_with_no_free_tile_beside_it_hires_nobody_and_costs_nothing() {
    let mut s = world();
    let c = at(10, 8);
    camp(&mut s, c);
    let scout = s.barbarians.as_ref().unwrap().camps[0].scout.unwrap();
    s.units.remove(&scout);
    for h in c.neighbors() {
        spawn_unit(&mut s, CELT, Spearman, h);
    }
    let (next, events) = turn(&s, &[(CELT, vec![hire(c, Spearman)])]);
    assert_eq!((hired(&events), soldiers(&next).len()), (0, 6));
    assert_eq!(spent(&s, &next), 0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player: CELT, reason }
        if reason == "Soldier not hired: No free tile beside the camp"))
    );
}

#[test]
fn the_capital_hires_only_while_no_camp_can_stand() {
    let mut s = world();
    let home = s.capital_of(CELT).unwrap().pos;
    assert!(sites(&s, CELT).is_empty(), "a camp can still appear");
    for h in home.neighbors() {
        s.map.get_mut(h).unwrap().ruin = true;
    }
    assert!(barbarians::land_camp_sites(&s, CELT).is_empty());
    assert_eq!(sites(&s, CELT), [home]);
    let (next, events) = turn(&s, &[(CELT, vec![hire(home, Spearman)])]);
    assert_eq!(hired(&events), 1);
    assert_eq!(soldiers(&next), [(Spearman, home)]);
    camp(&mut s, at(11, 8));
    assert_eq!(sites(&s, CELT), [at(11, 8)]);
}

#[test]
fn a_camp_appears_on_celtic_land_every_six_turns_away_from_camps_and_rivals() {
    let mut s = world();
    s.turn = barbarians::CAMP_INTERVAL;
    let (next, events) = turn(&s, &[]);
    let camps = &next.barbarians.as_ref().unwrap().camps;
    assert_eq!(camps.len(), 1);
    let pos = camps[0].pos;
    assert_eq!(s.map.get(pos).unwrap().owner, Some(CELT));
    // It is on the map and hires from the very next turn. A team that can't see it hears nothing.
    let seen = |p| crate::player_view(&next, p).barbarian_camps;
    assert_eq!(seen(CELT).iter().map(|c| c.pos).collect::<Vec<_>>(), [pos]);
    assert!(seen(RIVAL).is_empty());
    assert!(errors(&next, &[hire(pos, Spearman)]).is_empty());
    assert_eq!(
        hired(&turn(&next, &[(CELT, vec![hire(pos, Spearman)])]).1),
        1
    );
    let found = |e: &Event| matches!(e, Event::BarbarianCampDiscovered { team, .. } if *team == next.team_of(CELT));
    assert_eq!(events.iter().filter(|e| found(e)).count(), 1);
    assert!(!turn(&next, &[]).1.iter().any(found), "said once");
    // The next one needs land six tiles from this camp.
    let mut later = next.clone();
    later.turn = 2 * barbarians::CAMP_INTERVAL;
    assert!(barbarians::land_camp_sites(&later, CELT).is_empty());
    // A rival city within six tiles keeps camps off, an own one does not.
    let mut close = s.clone();
    crate::rules::cities::found_city_at(
        &mut close,
        RIVAL,
        at(12, 8),
        false,
        false,
        &mut Vec::new(),
    );
    let free = barbarians::land_camp_sites(&close, CELT);
    assert!(free.iter().all(|h| h.distance(at(12, 8)) >= 6));
    assert!(free.len() < barbarians::land_camp_sites(&s, CELT).len());
    // Off the sixth turn, and with the rule ablated off, nothing appears.
    s.turn += 1;
    assert!(turn(&s, &[]).0.barbarians.unwrap().camps.is_empty());
    s.turn -= 1;
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::CeltsCampHire);
    assert!(turn(&s, &[]).0.barbarians.unwrap().camps.is_empty());
}

/// Celtic land reaches a camp at (11,8) whose tiles nobody of theirs sees any more.
fn fogged_camp() -> (GameState, Hex) {
    let mut s = world();
    let c = at(11, 8);
    let scout = spawn_unit(&mut s, CELT, Scout, at(10, 8));
    camp(&mut s, c);
    s.units.remove(&scout);
    for t in 0..s.map.len() {
        s.map.tiles[t].owner = (s.map.tiles[t].owner).filter(|_| s.map.hex_at(t).distance(c) > 2);
    }
    // Forest hides the camp and everything beyond it from the city.
    for h in c.neighbors() {
        s.map.get_mut(h).unwrap().terrain = Terrain::Forest;
    }
    crate::visibility::update_explored(&mut s);
    let seen = crate::visibility::visible_tiles(&s, s.team_of(CELT));
    assert!(!seen.get(s.map.index(c).unwrap()), "in the fog");
    (s, c)
}

#[test]
fn a_camp_cleared_in_the_fog_stays_on_the_list_until_a_hire_fails() {
    let (mut s, c) = fogged_camp();
    let before = view(&s, CELT).unwrap();
    assert_eq!(before.sites[0].at, c);
    s.barbarians.as_mut().unwrap().camps.clear();
    s.units.retain(|_, u| u.owner == CELT || u.pos != c);
    assert_eq!(view(&s, CELT).unwrap().sites, before.sites, "no leak");
    let orders = vec![hire(c, Spearman)];
    assert!(errors(&s, &orders).is_empty());
    let (next, events) = turn(&s, &[(CELT, orders)]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player: CELT, reason }
        if reason == "Soldier not hired: the camp is gone"))
    );
    assert_eq!((hired(&events), spent(&s, &next)), (0, 0));
    assert!(view(&next, CELT).unwrap().sites.iter().all(|s| s.at != c));
    assert!(crate::player_view(&next, CELT).barbarian_camps.is_empty());
}

#[test]
fn an_unseen_unit_never_moves_the_marked_tile() {
    let (mut s, c) = fogged_camp();
    s.units.retain(|_, u| u.owner == CELT || u.pos == c);
    // Only the tiles on the far side, which nobody of theirs sees, can hold a soldier.
    let seen = crate::visibility::visible_tiles(&s, s.team_of(CELT));
    for h in c.neighbors() {
        if seen.get(s.map.index(h).unwrap()) {
            s.map.get_mut(h).unwrap().terrain = Terrain::Mountains;
        }
    }
    let seen = crate::visibility::visible_tiles(&s, s.team_of(CELT));
    let marked = view(&s, CELT).unwrap().sites[0].soldier_at.unwrap();
    assert!(!seen.get(s.map.index(marked).unwrap()));
    spawn_unit(&mut s, RIVAL, Spearman, marked);
    assert_eq!(view(&s, CELT).unwrap().sites[0].soldier_at, Some(marked));
    // The hire still finds another tile.
    let (next, events) = turn(&s, &[(CELT, vec![hire(c, Spearman)])]);
    assert_eq!(hired(&events), 1);
    assert_ne!(soldiers(&next)[0].1, marked);
}

#[test]
fn unseen_camps_and_cities_never_show_in_the_hire_list() {
    let s = world();
    let next_camp = view(&s, CELT).unwrap().next_camp;
    assert!(next_camp.is_some());
    // A rival city and a camp that leave no room for the next camp, neither seen.
    let mut city = s.clone();
    let far = at(13, 8);
    crate::rules::cities::found_city_at(&mut city, RIVAL, far, false, false, &mut Vec::new());
    assert!(
        barbarians::land_camp_sites(&city, CELT).len()
            < barbarians::land_camp_sites(&s, CELT).len()
    );
    assert_eq!(view(&city, CELT).unwrap().next_camp, next_camp);
    let mut camped = s.clone();
    barbarians::raise_rite_camp(&mut camped, CELT, at(11, 8), &mut Vec::new());
    assert!(barbarians::land_camp_sites(&camped, CELT).is_empty());
    let hidden = view(&camped, CELT).unwrap();
    assert_eq!(hidden.next_camp, next_camp);
    // With nowhere else, the capital hires: an unseen camp never leaves the Celts without a soldier.
    let home = camped.capital_of(CELT).unwrap().pos;
    assert_eq!(sites(&camped, CELT), [home]);
    let (_, events) = turn(&camped, &[(CELT, vec![hire(home, Spearman)])]);
    assert_eq!(hired(&events), 1);
}

#[test]
fn a_full_capital_names_itself_when_it_refuses() {
    let mut s = world();
    let home = s.capital_of(CELT).unwrap().pos;
    for h in home.neighbors() {
        s.map.get_mut(h).unwrap().ruin = true;
        spawn_unit(&mut s, CELT, Spearman, h);
    }
    spawn_unit(&mut s, CELT, Spearman, home);
    let (_, events) = turn(&s, &[(CELT, vec![hire(home, Spearman)])]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderFailed { player: CELT, reason }
        if reason == "Soldier not hired: No free tile in or beside the city"))
    );
}

#[test]
fn a_camp_denies_its_tile() {
    let mut s = world();
    let c = at(9, 8);
    let home = s.capital_of(CELT).unwrap().clone();
    assert!(!economy::denied_by_barbarian(&s, c));
    camp(&mut s, c);
    assert!(economy::denied_by_barbarian(&s, c));
    assert_eq!(home.pos.distance(c), 1);
}

#[test]
fn a_hiring_camp_raids_the_neighbours_and_never_the_celts() {
    let mut s = world();
    let c = at(11, 8);
    camp(&mut s, c);
    crate::rules::cities::found_city_at(&mut s, RIVAL, at(15, 8), false, false, &mut Vec::new());
    let mut raided = BTreeSet::new();
    for _ in 0..60 {
        let (next, events) = turn(&s, &[]);
        for e in events {
            if let Event::BarbarianRaidLaunched { owner, .. } = e {
                raided.insert(owner);
            }
        }
        s = next;
    }
    assert_eq!(raided, BTreeSet::from([RIVAL]));
}

#[test]
fn every_celtic_start_has_a_camp_that_can_hire_at_once() {
    for seed in 1..=60 {
        let s = new_game(&setup(seed));
        let home = s.capital_of(CELT).unwrap().pos;
        let here = sites(&s, CELT);
        assert_eq!(here.len(), 1, "seed {seed}");
        let camps = &s.barbarians.as_ref().unwrap().camps;
        // A start with no fitting ground hires in its capital until a camp can stand.
        if let Some(camp) = camps.first() {
            assert_eq!(here, [camp.pos], "seed {seed}");
            assert!((2..=HIRE_RANGE).contains(&camp.pos.distance(home)));
            let orders = vec![hire(camp.pos, Spearman)];
            let mut rich = s.clone();
            rich.player_mut(CELT).gold = 500;
            assert!(errors(&rich, &orders).is_empty(), "seed {seed}");
            assert_eq!(hired(&turn(&rich, &[(CELT, orders)]).1), 1, "seed {seed}");
        }
    }
}

/// A coastal capital with two ways out, both taken by its starting units.
#[test]
fn a_start_with_two_exits_keeps_both_and_still_gets_a_camp() {
    let mut s = world();
    let home = s.capital_of(CELT).unwrap().pos;
    let ring = home.neighbors();
    for h in &ring[2..] {
        s.map.get_mut(*h).unwrap().terrain = Terrain::Ocean;
    }
    spawn_unit(&mut s, CELT, Scout, ring[0]);
    spawn_unit(&mut s, CELT, Spearman, ring[1]);
    barbarians::raise_start_camps(&mut s);
    let here = sites(&s, CELT);
    assert_eq!(here.len(), 1);
    assert!(here[0].distance(home) >= 2);
    let (next, events) = turn(&s, &[(CELT, vec![hire(here[0], Spearman)])]);
    assert_eq!(hired(&events), 1);
    assert_eq!(soldiers(&next).len(), 3);
}

#[test]
fn one_hire_and_two_raids_break_the_tollgates() {
    use crate::missions::{Deed, Slot};
    let slot = Slot::all()
        .find(|s| s.has_great_deed(Faction::Celts))
        .unwrap();
    assert_eq!(
        slot.mission(Faction::Celts).deeds,
        [Deed::GreatDeed, Deed::Raid(2)]
    );
    let mut s = world();
    let c = at(10, 8);
    camp(&mut s, c);
    crate::missions::fixture::begin_great_deed(&mut s, CELT);
    let (next, _) = turn(&s, &[]);
    let counts = |s: &GameState| s.player(CELT).missions[&slot.key()].counts.clone();
    assert_eq!(counts(&next), [0, 0]);
    let (next, _) = turn(&s, &[(CELT, vec![hire(c, Spearman)])]);
    assert_eq!(counts(&next), [1, 0]);
    assert_eq!(
        crate::goals::default_rule(Faction::Celts),
        crate::goals::GoalRule::None
    );
}

#[test]
fn a_raised_camp_survives_borders() {
    let mut s = world();
    let c = at(14, 8);
    camp(&mut s, c);
    s.map.get_mut(c).unwrap().owner = Some(CELT);
    let (mut next, events) = turn(&s, &[]);
    assert!(
        next.barbarians
            .as_ref()
            .unwrap()
            .camps
            .iter()
            .any(|camp| camp.pos == c),
        "raised camp should survive Celtic borders"
    );
    assert!(!events.iter().any(|e| matches!(
        e,
        Event::BarbarianCampCleared { by, unit: None, .. } if *by == CELT
    )));

    next.map.get_mut(c).unwrap().owner = Some(RIVAL);
    let (after_rival, _) = turn(&next, &[]);
    assert!(
        after_rival
            .barbarians
            .as_ref()
            .unwrap()
            .camps
            .iter()
            .any(|camp| camp.pos == c),
        "raised camp should survive rival borders"
    );
}
