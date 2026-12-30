//! A prize arrives after the turn's supply count, so its owner is counted again (#4056).
use super::*;
use crate::diplomacy::{ActiveResourceDeal, RelationState, SecurityTreaty, TreatyKind};
use crate::industry::{self, ManufacturedGood as Good};
use crate::resources::{self, Resource, SupplyUser};
use crate::rules::battle::{FightKind, Target, plan_fight};

const P2: PlayerId = PlayerId(2);
const PRIZE_TOWN: (i32, i32) = (12, 4);

/// Three empires at Peace, `f` in seat 0 with every technology its units and buildings need.
fn seats(f: Faction, industry: bool) -> (GameState, CityId, CityId) {
    let mut s = test_game(&[(f, 0), (Faction::Rome, 1), (Faction::Athens, 2)]);
    if industry {
        s.setup.industry = true;
        s.setup = industry::apply(&s.setup);
    }
    let capital = found(&mut s, P0, at(4, 4));
    let town = found(&mut s, P0, at(PRIZE_TOWN.0, PRIZE_TOWN.1));
    found(&mut s, P1, at(4, 14));
    found(&mut s, P2, at(12, 14));
    let teams = s.teams();
    let d = s.diplomacy.as_mut().unwrap();
    d.meet_all(&teams);
    for r in &mut d.relations {
        r.state = RelationState::Peace;
    }
    for p in &mut s.players {
        p.techs.extend(TechId::ALL);
        // These waive or change a need.
        p.techs.remove(&TechId::FusionPower);
        p.techs.remove(&TechId::NuclearFission);
        p.gold = 1000;
    }
    (s, capital, town)
}

/// Seat 0's mission `x` in `town` has everything it asks for, so it completes this turn.
fn about_to_finish(s: &mut GameState, x: Slot, town: CityId) {
    let mission = x.mission(s.player(P0).faction);
    begin(s, x, town);
    for d in mission.deeds {
        let c = s.cities.get_mut(&town).unwrap();
        match d {
            Deed::Build(b) => crate::economy::install_building(c, *b),
            Deed::Fortify(n) => (c.walls_level, c.walls_upgrades) = (1, *n),
            _ => {}
        }
    }
    let r = s.player_mut(P0).missions.get_mut(&x.key()).unwrap();
    r.counts = vec![100_000; mission.deeds.len()];
    r.targets.iter_mut().for_each(|t| t.done = true);
}

/// The one mission that hands over `prize` to `f` at this place in its tree.
fn prize_slot(f: Faction, chapter: u8, route: u8, prize: Prize) -> Slot {
    let x = slot(chapter, route);
    assert_eq!(x.mission(f).prize, prize, "the tree changed");
    x
}

fn units(unit: UnitKind, count: u8) -> Prize {
    Prize::Units { unit, count }
}

fn building(building: BuildingKind) -> Prize {
    Prize::Building { building }
}

fn deposit(s: &mut GameState, (col, row): (i32, i32), resource: Resource, improved: bool) {
    let t = s.map.get_mut(at(col, row)).unwrap();
    assert!(t.owner.is_some(), "a deposit on somebody's land");
    t.resource = Some(resource);
    t.improved = improved;
}

/// An unrelated deal between the other two seats.
fn deal(s: &mut GameState, turns_left: u32) {
    let d = s.diplomacy.as_mut().unwrap();
    d.resource_deals.push(ActiveResourceDeal {
        from: P1,
        to: P2,
        resource: Resource::Iron,
        amount: 1,
        turns_left,
    });
}

fn count_now(s: &mut GameState) {
    resources::update_supply(s, &mut Vec::new());
}

fn end_turn(s: &GameState) -> (GameState, Vec<Event>) {
    resolve_turn(s, &BTreeMap::new())
}

fn paid(events: &[Event]) -> Option<Prize> {
    events.iter().find_map(|e| match e {
        Event::MissionCompleted {
            player: P0, prize, ..
        } => *prize,
        _ => None,
    })
}

/// The units seat 0 has now and did not have before, lowest id first.
fn new_units(before: &GameState, after: &GameState) -> Vec<UnitId> {
    after
        .units_of(P0)
        .map(|u| u.id)
        .filter(|id| !before.units.contains_key(id))
        .collect()
}

fn shortages(events: &[Event], p: PlayerId) -> Vec<&Event> {
    events
        .iter()
        .filter(|e| match e {
            Event::SupplyShortage { player, .. }
            | Event::SteelShortage { player, .. }
            | Event::MunitionsShortage { player, .. }
            | Event::MachinesShortage { player, .. }
            | Event::MicrochipsShortage { player, .. } => *player == p,
            _ => false,
        })
        .collect()
}

/// Counting again changes nothing: the records match what the empire has. The turn has moved on,
/// so a user counted only now would also show a later `since`.
fn assert_counted(s: &GameState, p: PlayerId) {
    let mut again = s.clone();
    let mut events = Vec::new();
    resources::update_supply(&mut again, &mut events);
    assert_eq!(again.player(p).supply, s.player(p).supply);
    assert_eq!(again.player(p).industry_supply, s.player(p).industry_supply);
    assert!(shortages(&events, p).is_empty(), "{events:?}");
}

/// `(idle, since)` of one unit's record for a raw resource.
fn raw(s: &GameState, unit: UnitId) -> (bool, u32) {
    let r = s.player(P0).supply.iter();
    let r = r.into_iter().find(|r| r.user == SupplyUser::Unit { unit });
    r.map(|r| (r.idle, r.since)).expect("a supply record")
}

fn good(s: &GameState, unit: UnitId, material: Good) -> (bool, u32) {
    let r = industry::industry_record(s.player(P0), SupplyUser::Unit { unit }, material);
    r.map(|r| (r.idle, r.since)).expect("a supply record")
}

/// The Mongols' Early Tank, in an empire with no Machines and one tank already.
fn tank_prize() -> (GameState, UnitId, CityId) {
    let (mut s, _, town) = seats(Faction::Mongols, true);
    let x = prize_slot(Faction::Mongols, 5, 1, units(UnitKind::EarlyTank, 1));
    about_to_finish(&mut s, x, town);
    let old = crate::game::spawn_unit(&mut s, P0, UnitKind::EarlyTank, at(4, 5));
    count_now(&mut s);
    s.turn += 1;
    (s, old, town)
}

/// The report of #4056: a deal between two other empires decided whether the prize was counted.
#[test]
fn an_unsupplied_prize_fights_the_same_with_or_without_somebody_elses_deal() {
    let (base, old, _) = tank_prize();
    let mut with_deal = base.clone();
    deal(&mut with_deal, 5);
    let fight = |start: &GameState| {
        let (s, events) = end_turn(start);
        assert_eq!(paid(&events), Some(units(UnitKind::EarlyTank, 1)));
        let [tank] = new_units(start, &s)[..] else {
            panic!("one tank")
        };
        assert_eq!(good(&s, tank, Good::Machines), (true, start.turn));
        assert_eq!(good(&s, old, Good::Machines), (true, start.turn - 1));
        assert!(resources::unit_is_unsupplied(&s, &s.units[&tank]));
        assert_eq!(shortages(&events, P0).len(), 1, "{events:?}");
        assert_counted(&s, P0);

        // Next turn it attacks, 25% weaker than the same tank with Machines.
        let mut s = s;
        let relations = &mut s.diplomacy.as_mut().unwrap().relations;
        let r = relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(1)));
        r.unwrap().state = RelationState::War;
        let place = s.units[&tank].pos;
        let mut around = place.neighbors().into_iter();
        let near = around.find(|h| s.city_at(*h).is_none() && s.units_at(*h).next().is_none());
        let foe = crate::game::spawn_unit(&mut s, P1, UnitKind::Infantry, near.unwrap());
        let strength = |s: &GameState| {
            let f = plan_fight(s, tank, Target::Unit(foe), FightKind::Melee);
            f.attacker_strength.total
        };
        let mut supplied = s.clone();
        supplied.player_mut(P0).industry_supply.clear();
        let base = data::unit_stats_for(Faction::Mongols, UnitKind::EarlyTank).strength;
        let forecast = strength(&s);
        assert_eq!(
            strength(&supplied) - forecast,
            resources::unsupplied_penalty(base)
        );
        let attack = Order::MoveUnit {
            unit: tank,
            to: near.unwrap(),
        };
        let (_, events) = resolve_turn(&s, &BTreeMap::from([(P0, vec![attack])]));
        let battle = events
            .into_iter()
            .find(|e| matches!(e, Event::Battle { attacker, .. } if *attacker == tank));
        (forecast, battle.expect("a battle"))
    };
    assert_eq!(fight(&base), fight(&with_deal));
    // Limited wars score after diplomacy instead of before it.
    let limited = |mut s: GameState| {
        s.setup.rule_experiments.limited_wars = true;
        s
    };
    assert_eq!(fight(&limited(base)), fight(&limited(with_deal)));
}

/// The deal that ends this turn, and the one that begins, already counted everybody.
#[test]
fn a_deal_that_ends_or_begins_this_turn_reports_one_shortage() {
    let (mut ending, _, _) = tank_prize();
    deal(&mut ending, 1);

    let (mut s, _, town) = tank_prize();
    s.setup.deals = true;
    // Rome's Iron, and the road to Athens it travels.
    deposit(&mut s, (4, 13), Resource::Iron, true);
    roads::connect(&mut s.map, at(4, 14), &[at(12, 14)]);
    for i in 0..s.map.tiles.len() {
        s.players.iter_mut().for_each(|p| p.explored.set(i));
    }
    let x = slot(5, 1);
    let mission = s.player_mut(P0).missions.remove(&x.key()).unwrap();
    count_now(&mut s);
    let offer = Order::ProposeTreaty {
        to: TeamId(2),
        kind: TreatyKind::Trade,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: vec![crate::diplomacy::ResourceTerm {
            resource: Resource::Iron,
            amount: 1,
        }],
    };
    let (mut beginning, _) = resolve_turn(&s, &BTreeMap::from([(P1, vec![offer])]));
    assert!(beginning.cities.contains_key(&town));
    beginning.player_mut(P0).missions.insert(x.key(), mission);
    let id = beginning.diplomacy.as_ref().unwrap().proposals[0].id;
    let accept = Order::RespondToProposal {
        proposal: id,
        accept: true,
        explanation: None,
    };

    for (start, orders, before, after) in [
        (ending, BTreeMap::new(), 1, 0),
        (beginning, BTreeMap::from([(P2, vec![accept])]), 0, 1),
    ] {
        let deals = |s: &GameState| s.diplomacy.as_ref().unwrap().resource_deals.len();
        let (s, events) = resolve_turn(&start, &orders);
        assert_eq!((deals(&start), deals(&s)), (before, after));
        assert_eq!(paid(&events), Some(units(UnitKind::EarlyTank, 1)));
        assert_eq!(shortages(&events, P0).len(), 1, "{events:?}");
        assert_eq!(
            good(&s, new_units(&start, &s)[0], Good::Machines),
            (true, start.turn)
        );
        assert_counted(&s, P0);
    }
}

/// Without Industry: a unit, a Bank, and a Stock Exchange with the Bank under it.
#[test]
fn a_standard_prize_without_supply_is_idle_at_once() {
    use BuildingKind::{Bank, StockExchange};
    let (mut s, _, town) = seats(Faction::Rome, false);
    let x = prize_slot(Faction::Rome, 4, 1, units(UnitKind::Rifleman, 2));
    about_to_finish(&mut s, x, town);
    count_now(&mut s);
    let (after, events) = end_turn(&s);
    let men = new_units(&s, &after);
    assert_eq!(men.len(), 2);
    for unit in men {
        assert_eq!(raw(&after, unit), (true, s.turn));
        assert!(resources::unit_is_unsupplied(&after, &after.units[&unit]));
    }
    assert_eq!(shortages(&events, P0).len(), 1, "{events:?}");
    assert_counted(&after, P0);

    for (f, x, prize, tiers) in [
        (Faction::Switzerland, slot(3, 1), Bank, vec![Bank]),
        (
            Faction::Celts,
            slot(5, 2),
            StockExchange,
            vec![Bank, StockExchange],
        ),
    ] {
        assert_eq!(x.mission(f).prize, building(prize));
        let (mut s, _, town) = seats(f, false);
        about_to_finish(&mut s, x, town);
        count_now(&mut s);
        let (after, events) = end_turn(&s);
        assert_eq!(paid(&events), Some(building(prize)));
        let player = after.player(P0);
        let idle = resources::idle_tiers(player, &after.cities[&town]);
        let idle: Vec<_> = idle.into_iter().map(|(b, _)| b).collect();
        for tier in tiers {
            assert!(idle.contains(&tier), "{tier:?} works without supply");
        }
        assert_counted(&after, P0);
    }
}

#[test]
fn a_supplied_prize_works_at_once_and_older_users_keep_scarce_supply() {
    let (mut s, _, town) = seats(Faction::Rome, false);
    let x = prize_slot(Faction::Rome, 4, 1, units(UnitKind::Rifleman, 2));
    about_to_finish(&mut s, x, town);
    // Three Coal: enough for both Riflemen, or for one beside two older users.
    deposit(&mut s, (12, 3), Resource::Coal, true);
    assert_eq!(resources::supplied(&s, P0, Resource::Coal), 3);
    for older in [0, 2] {
        let mut s = s.clone();
        let old: Vec<UnitId> = (0..older)
            .map(|i| crate::game::spawn_unit(&mut s, P0, UnitKind::Rifleman, at(3 + i, 5)))
            .collect();
        count_now(&mut s);
        s.turn += 1;
        let (after, events) = end_turn(&s);
        let men = new_units(&s, &after);
        assert_eq!(men.len(), 2);
        for unit in old {
            assert_eq!(raw(&after, unit), (false, s.turn - 1), "the older user");
        }
        assert_eq!(raw(&after, men[0]), (false, s.turn));
        assert_eq!(raw(&after, men[1]), (older == 2, s.turn));
        assert_eq!(shortages(&events, P0).len(), usize::from(older == 2));
        assert_counted(&after, P0);
    }
}

/// Among users new this turn a building comes first: the existing order, now seen at once.
#[test]
fn a_prize_building_goes_before_a_unit_trained_the_same_turn() {
    let (mut s, capital, town) = seats(Faction::Switzerland, false);
    let x = prize_slot(Faction::Switzerland, 3, 1, building(BuildingKind::Bank));
    about_to_finish(&mut s, x, town);
    // Two Niter, one of them in use.
    deposit(&mut s, (12, 3), Resource::Niter, false);
    crate::game::spawn_unit(&mut s, P0, UnitKind::Musketman, at(4, 5));
    let c = s.cities.get_mut(&capital).unwrap();
    c.producing = Some(ProductionItem::Unit {
        unit: UnitKind::Musketman,
    });
    c.production_stored = 1000;
    count_now(&mut s);
    let (after, events) = end_turn(&s);
    let [trained] = new_units(&s, &after)[..] else {
        panic!("one Musketman: {events:?}")
    };
    assert!(resources::idle_tiers(after.player(P0), &after.cities[&town]).is_empty());
    assert_eq!(raw(&after, trained), (true, s.turn));
    assert_eq!(shortages(&events, P0).len(), 1, "{events:?}");
    assert_counted(&after, P0);
}

#[test]
fn a_forge_prize_supplies_steel_at_once() {
    let (mut s, _, town) = seats(Faction::Mongols, true);
    let x = prize_slot(Faction::Mongols, 2, 2, building(BuildingKind::Forge));
    about_to_finish(&mut s, x, town);
    deposit(&mut s, (12, 3), Resource::Iron, true);
    let knight = crate::game::spawn_unit(&mut s, P0, UnitKind::Knight, at(4, 5));
    count_now(&mut s);
    let since = s.turn;
    s.turn += 1;
    assert_eq!(good(&s, knight, Good::Steel), (true, since));
    let (after, events) = end_turn(&s);
    assert_eq!(good(&after, knight, Good::Steel), (false, since));
    assert!(matches!(
        shortages(&events, P0)[..],
        [Event::SteelShortage { idle: 0, .. }]
    ));
    assert_counted(&after, P0);
}

/// Three Combat Drones and Microchips for two of them.
#[test]
fn a_chip_batch_covers_two_of_three_prize_drones() {
    let (mut s, capital, town) = seats(Faction::Athens, true);
    let x = prize_slot(Faction::Athens, 8, 2, units(UnitKind::CombatDrone, 3));
    let third = found(&mut s, P0, at(8, 8));
    let place = |c: &CityId| s.cities[c].pos;
    let (from, to) = (place(&town), [place(&capital), place(&third)]);
    roads::connect(&mut s.map, from, &to);
    about_to_finish(&mut s, x, town);
    for b in [BuildingKind::Factory, BuildingKind::ChipFab] {
        crate::economy::install_building(s.cities.get_mut(&capital).unwrap(), b);
    }
    deposit(&mut s, (4, 3), Resource::Iron, true);
    deposit(&mut s, (3, 4), Resource::Oil, true);
    deposit(&mut s, (5, 4), Resource::Silicon, true);
    count_now(&mut s);
    let mut with_deal = s.clone();
    deal(&mut with_deal, 5);
    for s in [s, with_deal] {
        let (after, events) = end_turn(&s);
        let drones = new_units(&s, &after);
        let seen: Vec<_> = drones
            .iter()
            .map(|u| good(&after, *u, Good::Microchips))
            .collect();
        assert_eq!(seen, [(false, s.turn), (false, s.turn), (true, s.turn)]);
        assert!(matches!(
            shortages(&events, P0)[..],
            [Event::MicrochipsShortage {
                idle: 1,
                supplied: 2,
                used: 3,
                ..
            }]
        ));
        assert_counted(&after, P0);
    }
}

/// Seat `p` is allied with seat 2, whose unit stands on `p`'s only Iron, and has a unit that
/// uses it. The War declared here begins after the turn's supply count.
fn betrayed(s: &mut GameState, p: PlayerId, iron: (i32, i32), user: (i32, i32)) -> Vec<Order> {
    deposit(s, iron, Resource::Iron, true);
    crate::game::spawn_unit(s, p, UnitKind::Phalangite, at(user.0, user.1));
    crate::game::spawn_unit(s, P2, UnitKind::Phalangite, at(iron.0, iron.1));
    let (us, them) = (s.team_of(p), s.team_of(P2));
    let relations = &mut s.diplomacy.as_mut().unwrap().relations;
    let r = relations.iter_mut().find(|r| r.between(us, them)).unwrap();
    r.state = RelationState::Alliance;
    r.security = Some(SecurityTreaty {
        id: 1,
        started_turn: 0,
        protected_until: 0,
        coalition_target: None,
    });
    count_now(s);
    s.turn += 1;
    vec![Order::DeclareWar {
        against: them,
        breach: true,
    }]
}

/// Whether a count now would find `p` short: what a needless recount would have changed.
fn uncounted_war(s: &GameState, p: PlayerId) -> bool {
    assert!(s.at_war(p, P2), "the War has begun");
    let mut again = s.clone();
    let mut events = Vec::new();
    resources::update_supply(&mut again, &mut events);
    !shortages(&events, p).is_empty()
}

/// Seat 0's prize never recounts seat 1, whose new War costs it Iron from the next turn's count.
#[test]
fn a_prize_leaves_every_other_empires_supply_alone() {
    let (mut s, _, town) = seats(Faction::Rome, false);
    let orders = betrayed(&mut s, P1, (4, 13), (3, 14));
    let orders = BTreeMap::from([(P1, orders)]);
    let (without, quiet) = resolve_turn(&s, &orders);
    about_to_finish(&mut s, slot(4, 1), town);
    let (with, events) = resolve_turn(&s, &orders);
    assert_eq!(paid(&events), Some(units(UnitKind::Rifleman, 2)));
    assert_counted(&with, P0);
    assert_eq!(with.player(P1).supply, without.player(P1).supply);
    assert_eq!(shortages(&events, P1), shortages(&quiet, P1));
    assert!(uncounted_war(&with, P1), "a full recount would be seen");
}

/// No free land around the prize town for a second unit.
fn no_room(s: &mut GameState) {
    let town = at(PRIZE_TOWN.0, PRIZE_TOWN.1);
    for h in town.within(2).into_iter().filter(|h| *h != town) {
        s.map.get_mut(h).unwrap().terrain = Terrain::Mountains;
    }
}

/// What is not a new unit or building counts nobody again, not even its owner.
#[test]
fn only_a_real_unit_or_building_recounts_supply() {
    type Change<'a> = &'a dyn Fn(&mut GameState, CityId);
    let cases: [(&str, Faction, Slot, Change, bool); 5] = [
        ("units", Faction::Rome, slot(4, 1), &|_, _| {}, true),
        (
            "Gold for units with no room",
            Faction::Rome,
            slot(4, 1),
            &|s, _| no_room(s),
            false,
        ),
        (
            "Food for the Inca",
            Faction::Inca,
            slot(4, 1),
            &|s, _| no_room(s),
            false,
        ),
        (
            "Gold for a Bank it has",
            Faction::Switzerland,
            slot(3, 1),
            &|s, town| {
                crate::economy::install_building(
                    s.cities.get_mut(&town).unwrap(),
                    BuildingKind::Bank,
                );
            },
            false,
        ),
        (
            "a second go",
            Faction::Rome,
            slot(4, 1),
            &|s, _| {
                let r = s.player_mut(P0).missions.get_mut(&slot(4, 1).key());
                r.unwrap().done = Some(1);
            },
            false,
        ),
    ];
    for (what, f, x, change, recounted) in cases {
        let (mut s, _, town) = seats(f, false);
        about_to_finish(&mut s, x, town);
        change(&mut s, town);
        let orders = betrayed(&mut s, P0, (4, 3), (4, 5));
        let (after, events) = resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
        let done = events
            .iter()
            .any(|e| matches!(e, Event::MissionCompleted { player: P0, .. }));
        assert!(done, "{what}: {events:?}");
        match paid(&events) {
            Some(Prize::Units { .. }) => assert_eq!(what, "units"),
            Some(Prize::Food { .. }) => assert_eq!(what, "Food for the Inca"),
            Some(Prize::Gold { .. }) => assert!(what.starts_with("Gold"), "{what}"),
            Some(Prize::Building { .. }) => panic!("{what}"),
            None => assert_eq!(what, "a second go"),
        }
        assert_eq!(uncounted_war(&after, P0), !recounted, "{what}");
    }
}

/// Rocket Artillery uses two goods, each with its own record.
#[test]
fn a_prize_with_two_needs_gets_both_records() {
    let (mut s, capital, town) = seats(Faction::Inca, true);
    let x = prize_slot(Faction::Inca, 7, 1, units(UnitKind::RocketArtillery, 1));
    about_to_finish(&mut s, x, town);
    // The great deed: a surplus of Food.
    for (col, row) in [(8, 4), (4, 8), (8, 8), (12, 8), (16, 8), (16, 4)] {
        found(&mut s, P0, at(col, row));
    }
    for c in s.cities.values_mut().filter(|c| c.owner == P0) {
        for b in [
            BuildingKind::Granary,
            BuildingKind::Mill,
            BuildingKind::Supermarket,
            BuildingKind::Roadworks,
        ] {
            crate::economy::install_building(c, b);
        }
    }
    crate::economy::install_building(
        s.cities.get_mut(&capital).unwrap(),
        BuildingKind::MunitionsWorks,
    );
    deposit(&mut s, (4, 3), Resource::Niter, true);
    deposit(&mut s, (3, 4), Resource::Coal, true);
    count_now(&mut s);
    assert!(goals::met(&s, P0), "{}", goals::inca_net_food(&s, P0));

    let (after, events) = end_turn(&s);
    let [guns] = new_units(&s, &after)[..] else {
        panic!("one battery: {events:?}")
    };
    assert_eq!(good(&after, guns, Good::Munitions), (false, s.turn));
    assert_eq!(good(&after, guns, Good::Microchips), (true, s.turn));
    assert_eq!(after.player(P0).industry_supply.len(), 2);
    assert_eq!(shortages(&events, P0).len(), 1, "{events:?}");
    assert_counted(&after, P0);

    // No room: Food instead, and nothing to count.
    no_room(&mut s);
    crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, at(12, 4));
    let (after, events) = end_turn(&s);
    assert!(
        matches!(paid(&events), Some(Prize::Food { .. })),
        "{events:?}"
    );
    assert!(after.player(P0).industry_supply.is_empty());
}
