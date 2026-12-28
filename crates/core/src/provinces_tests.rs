//! Unit and integration tests for Industry (Beta) Slice 2: Provinces, standing programmes,
//! paid Pattern blueprint, opt-in manual override, and Annex/Occupy/Raze conquest disposition (#3333).

use crate::events::Event;
use crate::game::{blank_game, spawn_unit};
use crate::hex::Hex;
use crate::orders::Order;
use crate::provinces::{
    self, CityDisposition, CityDispositionChoice, PROVINCE_RADIUS, ProvinceProgramme,
};
use crate::resources::Resource;
use crate::rules::battle;
use crate::state::{GameSetup, GameState, Map};
use crate::types::*;
use crate::{economy, improvements, player_view, resolve_turn, validate_orders};
use std::collections::BTreeMap;

fn test_state(provinces_on: bool) -> GameState {
    let mut setup = GameSetup::all_ai(7);
    setup.width = 36;
    setup.height = 24;
    setup.barbarians = false;
    setup.rule_experiments.provinces = provinces_on;
    setup.rule_experiments.start_met = true;
    setup.players.truncate(2);
    setup.players[0].faction = Faction::Switzerland;
    setup.players[1].faction = Faction::Germany;
    let mut s = blank_game(&setup, Map::new(36, 24, Terrain::Grassland));
    // Keep a distant capital for Player 1 so single-player tests do not trigger instant
    // last-empire-standing victory (`state.finished = true`) on turn 1.
    add_city(&mut s, PlayerId(1), Hex::from_offset(33, 21), 3);
    s
}

fn add_city(s: &mut GameState, owner: PlayerId, at: Hex, pop: i32) -> CityId {
    let id = s.alloc_city_id();
    let first = !s.cities.values().any(|c| c.founder == owner);
    s.cities.insert(
        id,
        crate::state::City {
            population: pop,
            food_stored: 0,
            production_stored: 0,
            ..crate::rules::test_support::bare_city(id, owner, at, first)
        },
    );
    for h in at.within(1) {
        if let Some(t) = s.map.get_mut(h)
            && (h == at || t.owner.is_none())
        {
            t.owner = Some(owner);
            t.city = Some(id);
        }
    }
    id
}

fn orders_for(p: PlayerId, list: Vec<Order>) -> BTreeMap<PlayerId, Vec<Order>> {
    BTreeMap::from([(p, list)])
}

#[test]
fn standard_games_without_provinces_are_completely_unchanged() {
    let mut s = test_state(false);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.insert(TechId::Feudalism);
    s.player_mut(p0).techs.insert(TechId::Engineering);
    let c0 = add_city(&mut s, p0, Hex::from_offset(6, 6), 3);
    let c1 = add_city(&mut s, p0, Hex::from_offset(10, 6), 2);
    let _cap1 = add_city(&mut s, p1, Hex::from_offset(26, 6), 3);
    let enemy_town = add_city(&mut s, p1, Hex::from_offset(20, 6), 2);

    // Completing Roadworks with Feudalism does NOT auto-seat when provinces == false.
    s.cities.get_mut(&c0).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::Roadworks,
    });
    s.cities.get_mut(&c0).unwrap().production_stored = 500;
    let (mut s, events) = resolve_turn(&s, &BTreeMap::new());
    assert!(!s.cities[&c0].province_seat);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::ProvinceFormed { .. }))
    );

    // Province orders are refused cleanly.
    let errs = validate_orders(
        &s,
        p0,
        &[
            Order::SetProvinceSeat {
                city: c0,
                active: true,
            },
            Order::SetProvinceProgramme {
                seat: c0,
                programme: ProvinceProgramme::Industrialize,
            },
            Order::SetCityProvinceOverride {
                city: c1,
                manual: true,
            },
            Order::SetCityDisposition {
                city: c1,
                disposition: CityDispositionChoice::Annex,
            },
        ],
    );
    assert_eq!(errs.len(), 4);

    // Capturing a non-capital city keeps Annexed (never Pending) when provinces == false.
    let mut cap_events = Vec::new();
    battle::capture_city(&mut s, enemy_town, p0, &mut cap_events);
    assert_eq!(s.cities[&enemy_town].disposition, CityDisposition::Annexed);

    // Serialized City and PlayerView omit all new province/disposition keys.
    let city_json = serde_json::to_value(&s.cities[&c0]).unwrap();
    for key in [
        "province_seat",
        "province_programme",
        "province_pattern",
        "province_manual_override",
        "disposition",
    ] {
        assert!(city_json.get(key).is_none(), "unexpected key {key}");
    }
    let view = player_view(&s, p0);
    let view_json = serde_json::to_value(&view).unwrap();
    assert!(view_json.get("provinces").is_none());
    let detail_json = serde_json::to_value(
        view.cities
            .iter()
            .find(|c| c.id == c0)
            .unwrap()
            .detail
            .as_ref()
            .unwrap(),
    )
    .unwrap();
    for key in [
        "disposition",
        "province_seat",
        "province_of",
        "province_manual_override",
        "annex_remaining_production",
    ] {
        assert!(
            detail_json.get(key).is_none(),
            "unexpected detail key {key}"
        );
    }
}

#[test]
fn feudalism_and_roadworks_form_seat_members_join_and_pattern_auto_schedules_paid_builds() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    s.player_mut(p0).faction = Faction::Switzerland;
    s.player_mut(p0).techs.insert(TechId::Engineering);
    s.player_mut(p0).techs.insert(TechId::Currency);
    s.player_mut(p0).techs.insert(TechId::Writing);
    s.player_mut(p0).techs.insert(TechId::Feudalism);

    let seat = add_city(&mut s, p0, Hex::from_offset(10, 10), 4);
    let near = add_city(&mut s, p0, Hex::from_offset(15, 10), 2); // distance 5 <= 6
    let far = add_city(&mut s, p0, Hex::from_offset(18, 10), 2); // distance 8 > 6, <= 10 with Railways
    assert_eq!(s.cities[&seat].pos.distance(s.cities[&near].pos), 5);
    assert_eq!(s.cities[&seat].pos.distance(s.cities[&far].pos), 8);

    // Seed Seat with Granary, Market, and a World Wonder (Wonder must be excluded from Pattern).
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Granary);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Market);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::GreatLibrary);

    // Complete Roadworks in seat -> auto-seats and emits ProvinceFormed!
    s.cities.get_mut(&seat).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::Roadworks,
    });
    s.cities.get_mut(&seat).unwrap().production_stored = 500;
    let gold_before = s.player(p0).gold;
    let (s, events) = resolve_turn(&s, &BTreeMap::new());

    assert!(s.cities[&seat].province_seat);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ProvinceFormed { owner, seat: id, .. } if *owner == p0 && *id == seat
    )));
    // Pattern has Granary and Market, NOT GreatLibrary and NOT Roadworks.
    assert!(
        s.cities[&seat]
            .province_pattern
            .contains(&BuildingKind::Granary)
    );
    assert!(
        s.cities[&seat]
            .province_pattern
            .contains(&BuildingKind::Market)
    );
    assert!(
        !s.cities[&seat]
            .province_pattern
            .contains(&BuildingKind::GreatLibrary)
    );
    assert!(
        !s.cities[&seat]
            .province_pattern
            .contains(&BuildingKind::Roadworks)
    );

    // Near city joined and automatically scheduled Granary (cheapest missing Pattern building);
    // far city is out of range (distance 8 > 6) and stays idle.
    assert_eq!(provinces::governing_seat(&s, &s.cities[&near]), Some(seat));
    assert_eq!(provinces::governing_seat(&s, &s.cities[&far]), None);
    assert_eq!(
        s.cities[&near].producing,
        Some(ProductionItem::Building {
            building: BuildingKind::Granary
        })
    );
    assert_eq!(s.cities[&far].producing, None);

    // Verify PlayerView::provinces and CityDetail expose accurate forecasts.
    let view = player_view(&s, p0);
    assert_eq!(view.provinces.len(), 1);
    let pv = &view.provinces[0];
    assert_eq!(pv.seat, seat);
    assert_eq!(pv.programme, ProvinceProgramme::Develop);
    assert_eq!(pv.members, vec![near]);
    assert!(pv.remaining_pattern_production > 0);
    assert!(pv.estimated_turns.is_some_and(|t| t > 0));
    let near_detail = view
        .cities
        .iter()
        .find(|c| c.id == near)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    assert_eq!(near_detail.province_of, Some(seat));
    assert!(!near_detail.province_seat);
    assert_eq!(
        near_detail.annex_remaining_production,
        Some(pv.remaining_pattern_production)
    );

    // Run turns with ZERO manual orders: near city completes Granary AND Market using paid local Production!
    let mut cur = s;
    for _ in 0..45 {
        cur = resolve_turn(&cur, &BTreeMap::new()).0;
    }
    assert!(
        cur.cities[&near]
            .buildings
            .has_building(BuildingKind::Granary)
    );
    assert!(
        cur.cities[&near]
            .buildings
            .has_building(BuildingKind::Market)
    );
    // Paid with local Production, never spent Gold (Gold actually rose from city income!).
    assert!(cur.player(p0).gold >= gold_before);

    // Learning Railways expands range from 6 to 10 so `far` (distance 8) joins and starts building!
    // (`far` banked up to IDLE_PRODUCTION_CAP = 60 while idle, so it completes Granary on the
    // very turn it joins and immediately advances to Market!)
    cur.player_mut(p0).techs.insert(TechId::Railways);
    assert_eq!(
        provinces::governing_seat(&cur, &cur.cities[&far]),
        Some(seat)
    );
    let (cur, _) = resolve_turn(&cur, &BTreeMap::new());
    assert!(
        cur.cities[&far]
            .buildings
            .has_building(BuildingKind::Granary)
    );
    assert_eq!(
        cur.cities[&far].producing,
        Some(ProductionItem::Building {
            building: BuildingKind::Market
        })
    );
}

#[test]
fn learning_feudalism_auto_seats_existing_roadworks_and_respects_radius_and_ties() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    s.player_mut(p0).techs.insert(TechId::Engineering);
    let c1 = add_city(&mut s, p0, Hex::from_offset(6, 6), 3);
    let c2 = add_city(&mut s, p0, Hex::from_offset(10, 6), 3); // within 6 of c1
    let c3 = add_city(&mut s, p0, Hex::from_offset(18, 6), 3); // distance 12 from c1 -> own Seat!
    let mid = add_city(&mut s, p0, Hex::from_offset(12, 6), 2); // distance 6 from c1, 6 from c3 (tie -> c1!)
    for cid in [c1, c2, c3] {
        s.cities
            .get_mut(&cid)
            .unwrap()
            .buildings
            .insert(BuildingKind::Roadworks);
    }

    let mut events = Vec::new();
    crate::eras::learn(&mut s, p0, TechId::Feudalism, &mut events);
    assert!(s.cities[&c1].province_seat);
    assert!(
        !s.cities[&c2].province_seat,
        "c2 is within PROVINCE_RADIUS ({PROVINCE_RADIUS}) of c1 so it should not auto-seat"
    );
    assert!(
        s.cities[&c3].province_seat,
        "c3 is outside c1's range so it auto-seats"
    );
    assert_eq!(
        provinces::governing_seat(&s, &s.cities[&mid]),
        Some(c1),
        "equidistant tie breaks by lowest CityId"
    );
}

#[test]
fn manual_override_protects_member_city_build_and_queue_from_province() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    s.player_mut(p0).techs.insert(TechId::Feudalism);
    s.player_mut(p0).techs.insert(TechId::Engineering);
    s.player_mut(p0).techs.insert(TechId::Currency);
    let _cap = add_city(&mut s, p0, Hex::from_offset(2, 2), 3);
    let seat = add_city(&mut s, p0, Hex::from_offset(10, 10), 3);
    let member = add_city(&mut s, p0, Hex::from_offset(13, 10), 3);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Granary);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Market);

    // Form seat, enable manual override on member, and manually build a Spearman.
    let spearman = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let (s, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![
                Order::SetProvinceSeat {
                    city: seat,
                    active: true,
                },
                Order::SetCityProvinceOverride {
                    city: member,
                    manual: true,
                },
                Order::SetProduction {
                    city: member,
                    item: spearman,
                },
            ],
        ),
    );
    assert!(s.cities[&member].province_manual_override);
    assert_eq!(s.cities[&member].producing, Some(spearman));
    let view = player_view(&s, p0);
    assert_eq!(view.provinces[0].manual_overrides, vec![member]);

    // Run until Spearman completes (80 Prod / 3 Prod/turn = 27 turns): province must NEVER overwrite!
    let mut cur = s;
    for _ in 0..35 {
        cur = resolve_turn(&cur, &BTreeMap::new()).0;
    }
    assert_eq!(cur.cities[&member].producing, None);
    assert!(
        !cur.cities[&member]
            .buildings
            .has_building(BuildingKind::Granary)
    );

    // Releasing manual override returns member to provincial coordination.
    let (cur, _) = resolve_turn(
        &cur,
        &orders_for(
            p0,
            vec![Order::SetCityProvinceOverride {
                city: member,
                manual: false,
            }],
        ),
    );
    assert!(!cur.cities[&member].province_manual_override);
    assert_eq!(
        cur.cities[&member].producing,
        Some(ProductionItem::Building {
            building: BuildingKind::Granary
        })
    );
}

#[test]
fn conquest_pending_occupy_annex_raze_and_garrisoned_supply_work_end_to_end() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).faction = Faction::Switzerland;
    s.player_mut(p1).faction = Faction::Germany;
    for tech in [
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Engineering,
        TechId::Feudalism,
        TechId::Currency,
    ] {
        s.player_mut(p0).techs.insert(tech);
        s.player_mut(p1).techs.insert(tech);
    }

    // Give p0 6 cities (past free upkeep cap of 5) so any additional Annexed city raises upkeep!
    let mut p0_cities = Vec::new();
    for k in 0..6 {
        let cid = add_city(&mut s, p0, Hex::from_offset(4 + k * 4, 4), 2);
        p0_cities.push(cid);
    }
    let seat = p0_cities[0];
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Granary);
    let (mut s, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetProvinceSeat {
                city: seat,
                active: true,
            }],
        ),
    );
    let upkeep_with_6 = economy::city_upkeep(&s, p0);
    assert!(upkeep_with_6 > 0);

    // p1 already has its original capital from test_state; locate it and add a non-capital Iron outpost.
    let p1_cap = s.capital_of(p1).unwrap().id;
    let outpost_pos = Hex::from_offset(8, 8); // distance 4 from p0's seat at (4,4)
    let outpost = add_city(&mut s, p1, outpost_pos, 3);
    s.cities
        .get_mut(&outpost)
        .unwrap()
        .buildings
        .insert(BuildingKind::Forge);
    s.cities
        .get_mut(&outpost)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    // Put an Iron deposit in outpost's territory.
    let iron_hex = Hex::from_offset(9, 8);
    s.map.get_mut(iron_hex).unwrap().terrain = Terrain::Hills;
    s.map.get_mut(iron_hex).unwrap().resource = Some(Resource::Iron);
    s.map.get_mut(iron_hex).unwrap().improved = true;
    s.map.get_mut(iron_hex).unwrap().owner = Some(p1);
    s.map.get_mut(iron_hex).unwrap().city = Some(outpost);

    // Put p0 and p1 at War and capture `outpost`.
    let pair = crate::diplomacy::pair(s.team_of(p0), s.team_of(p1));
    if let Some(d) = &mut s.diplomacy
        && let Some(r) = d.relations.iter_mut().find(|r| (r.a, r.b) == pair)
    {
        r.state = crate::diplomacy::RelationState::War;
    }
    let mut cap_events = Vec::new();
    battle::capture_city(&mut s, outpost, p0, &mut cap_events);
    assert_eq!(s.cities[&outpost].disposition, CityDisposition::Pending);
    assert_eq!(s.cities[&outpost].occupied_from, Some(p1));
    // Tick resistance down once (as end of capture turn does).
    s.cities.get_mut(&outpost).unwrap().resistance -= 1;

    // 1. Choose Occupy:
    let (mut s, events) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetCityDisposition {
                city: outpost,
                disposition: CityDispositionChoice::Occupy,
            }],
        ),
    );
    assert_eq!(s.cities[&outpost].disposition, CityDisposition::Occupied);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityDispositionSet {
            owner,
            city,
            disposition: CityDispositionChoice::Occupy
        } if *owner == p0 && *city == outpost
    )));
    // Zero yields, zero city upkeep, dormant Forge consumes 0 Iron!
    s.cities.get_mut(&outpost).unwrap().resistance = 0;
    assert_eq!(
        economy::city_yields(&s, &s.cities[&outpost]).total,
        Yields::ZERO
    );
    assert_eq!(
        economy::city_upkeep(&s, p0),
        upkeep_with_6,
        "Occupied outpost waives city upkeep"
    );
    assert_eq!(
        crate::resources::in_use(&s, p0, Resource::Iron),
        0,
        "dormant Forge in Occupied outpost consumes 0 Iron"
    );
    // Ungarrisoned: Iron deposit supplies 0!
    assert!(!provinces::city_garrisoned(&s, &s.cities[&outpost]));
    assert_eq!(
        crate::resources::supplied(&s, p0, Resource::Iron),
        0,
        "ungarrisoned Occupied outpost supplies 0 Iron"
    );
    // Garrisoned by a friendly military unit: Iron deposit supplies 3 (2 base + 1 Mine)!
    let guard = spawn_unit(&mut s, p0, UnitKind::Spearman, outpost_pos);
    assert!(provinces::city_garrisoned(&s, &s.cities[&outpost]));
    assert_eq!(
        crate::resources::supplied(&s, p0, Resource::Iron),
        3,
        "garrisoned Occupied outpost supplies Iron deposit"
    );
    // Removing garrison immediately cuts supply back to 0!
    s.units.get_mut(&guard).unwrap().pos = Hex::from_offset(7, 8);
    assert_eq!(
        crate::resources::supplied(&s, p0, Resource::Iron),
        0,
        "un-garrisoning Occupied outpost cuts supply back to 0"
    );

    // Occupied outpost has 0 growth across turns.
    let pop_before = s.cities[&outpost].population;
    let (s, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(s.cities[&outpost].population, pop_before);
    assert_eq!(s.cities[&outpost].food_stored, 0);

    // 2. Switch Occupied -> Annex while STILL at war (occupation::city_freeze active):
    let (mut s, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetCityDisposition {
                city: outpost,
                disposition: CityDispositionChoice::Annex,
            }],
        ),
    );
    assert_eq!(s.cities[&outpost].disposition, CityDisposition::Annexed);
    // Upkeep now reflects 7 Annexed cities, and Forge now consumes 1 Iron.
    assert!(economy::city_upkeep(&s, p0) > upkeep_with_6);
    assert_eq!(crate::resources::in_use(&s, p0, Resource::Iron), 1);
    // While occupation::city_freeze is active, province does NOT start construction yet.
    assert!(crate::rules::occupation::city_freeze(&s, &s.cities[&outpost]).is_some());
    assert_eq!(s.cities[&outpost].producing, None);

    // End war (Peace): occupation_freeze clears and province auto-schedules Granary from Seat's Pattern!
    let pair = crate::diplomacy::pair(s.team_of(p0), s.team_of(p1));
    if let Some(d) = &mut s.diplomacy
        && let Some(r) = d.relations.iter_mut().find(|r| (r.a, r.b) == pair)
    {
        r.state = crate::diplomacy::RelationState::Peace;
    }
    let (s, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(
        s.cities[&outpost].producing,
        Some(ProductionItem::Building {
            building: BuildingKind::Granary
        }),
        "once peace clears occupation freeze, Annexed member starts Seat's Pattern build"
    );

    // 3. Original capital capture is Annexed (not Pending) and Raze refuses original capitals.
    let mut s = s;
    let mut ev2 = Vec::new();
    battle::capture_city(&mut s, p1_cap, p0, &mut ev2);
    assert_eq!(s.cities[&p1_cap].disposition, CityDisposition::Annexed);
    s.cities.get_mut(&p1_cap).unwrap().resistance = 0;
    let raze_cap_errs = validate_orders(
        &s,
        p0,
        &[Order::SetCityDisposition {
            city: p1_cap,
            disposition: CityDispositionChoice::Raze,
        }],
    );
    assert_eq!(raze_cap_errs.len(), 1);
    assert!(raze_cap_errs[0].message.contains("original capital"));

    // 4. Raze works on a captured non-capital via SetCityDisposition::Raze.
    let raze_target = add_city(&mut s, p1, Hex::from_offset(24, 16), 1);
    let mut ev3 = Vec::new();
    battle::capture_city(&mut s, raze_target, p0, &mut ev3);
    assert_eq!(s.cities[&raze_target].disposition, CityDisposition::Pending);
    s.cities.get_mut(&raze_target).unwrap().resistance -= 1;
    let (s, raze_events) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetCityDisposition {
                city: raze_target,
                disposition: CityDispositionChoice::Raze,
            }],
        ),
    );
    assert!(!s.cities.contains_key(&raze_target));
    assert!(raze_events.iter().any(
        |e| matches!(e, Event::CityRazed { city, ordered: true, .. } if *city == raze_target)
    ));
}

#[test]
fn celts_still_sack_non_capitals_and_never_enter_pending() {
    let mut s = test_state(true);
    let celts = PlayerId(0);
    let victim = PlayerId(1);
    s.player_mut(celts).faction = Faction::Celts;
    s.player_mut(victim).faction = Faction::India;
    let _c_cap = add_city(&mut s, celts, Hex::from_offset(5, 5), 2);
    let v_cap = s.capital_of(victim).unwrap().id;
    let v_town = add_city(&mut s, victim, Hex::from_offset(15, 5), 2);

    let mut events = Vec::new();
    battle::capture_city(&mut s, v_town, celts, &mut events);
    assert!(
        !s.cities.contains_key(&v_town),
        "Celts still compulsorily sack non-capitals"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CityRazed { city, ordered: false, .. } if *city == v_town))
    );

    // Original capital is kept as Annexed (not sacked, not Pending).
    battle::capture_city(&mut s, v_cap, celts, &mut events);
    assert!(s.cities.contains_key(&v_cap));
    assert_eq!(s.cities[&v_cap].disposition, CityDisposition::Annexed);
}

#[test]
fn russia_scorched_earth_improvements_are_paid_never_rebuilt_free() {
    let mut s = test_state(true);
    let russia = PlayerId(0);
    s.player_mut(russia).faction = Faction::Russia;
    for tech in [
        TechId::Irrigation,
        TechId::BronzeWorking,
        TechId::Engineering,
        TechId::Feudalism,
    ] {
        s.player_mut(russia).techs.insert(tech);
    }
    let seat = add_city(&mut s, russia, Hex::from_offset(8, 8), 3);
    let member = add_city(&mut s, russia, Hex::from_offset(12, 8), 3);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);

    // Improve 20+ tiles across extra cities so Scorched Earth is legal.
    let mut improved_count = 0;
    let extra1 = add_city(&mut s, russia, Hex::from_offset(20, 8), 3);
    let extra2 = add_city(&mut s, russia, Hex::from_offset(26, 8), 3);
    for cid in [seat, member, extra1, extra2] {
        let pos = s.cities[&cid].pos;
        for h in pos.within(1) {
            if h != pos
                && let Some(t) = s.map.get_mut(h)
            {
                t.owner = Some(russia);
                t.city = Some(cid);
                t.terrain = Terrain::Grassland;
                t.improved = true;
                t.terrain_improvement = Some(ImprovementKind::Farm);
                improved_count += 1;
            }
        }
    }
    assert!(improved_count >= 20);

    // Form seat and enact Scorched Earth.
    let (s, events) = resolve_turn(
        &s,
        &orders_for(
            russia,
            vec![
                Order::SetProvinceSeat {
                    city: seat,
                    active: true,
                },
                Order::Action {
                    action: crate::orders::Action::ScorchedEarth,
                },
            ],
        ),
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ScorchedEarth { .. }))
    );

    // After 1 turn: improvements are NOT instantly rebuilt for free! Member scheduled ONE paid
    // Farm (30 Production cost) and has NOT finished all 6 tiles for free.
    let member_improved_after_1 = s.cities[&member]
        .pos
        .within(1)
        .into_iter()
        .filter(|&h| h != s.cities[&member].pos && s.map.get(h).is_some_and(|t| t.improved))
        .count();
    assert_eq!(
        member_improved_after_1, 0,
        "Scorched Earth improvements must NOT be rebuilt for free on the same turn"
    );
    assert!(matches!(
        s.cities[&member].producing,
        Some(ProductionItem::Improvement {
            improvement: ImprovementKind::Farm,
            ..
        })
    ));
    assert!(
        s.cities[&member].production_stored < improvements::base_cost(ImprovementKind::Farm),
        "improvement progress is paid from real local Production"
    );
}

#[test]
fn programmes_industrialize_fortify_and_mongols_no_walls_safety() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    s.player_mut(p0).faction = Faction::Switzerland;
    for tech in [
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Masonry,
        TechId::Engineering,
        TechId::Feudalism,
    ] {
        s.player_mut(p0).techs.insert(tech);
    }
    let seat = add_city(&mut s, p0, Hex::from_offset(8, 8), 3);
    let member = add_city(&mut s, p0, Hex::from_offset(12, 8), 3);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Granary);

    // Industrialize chooses Workshop before Pattern's Granary.
    let (mut s, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![
                Order::SetProvinceSeat {
                    city: seat,
                    active: true,
                },
                Order::SetProvinceProgramme {
                    seat,
                    programme: ProvinceProgramme::Industrialize,
                },
            ],
        ),
    );
    assert_eq!(
        s.cities[&member].producing,
        Some(ProductionItem::Building {
            building: BuildingKind::Workshop
        })
    );

    // Switch to Fortify and clear member's producing -> chooses Walls!
    s.cities.get_mut(&member).unwrap().producing = None;
    let (mut s, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetProvinceProgramme {
                seat,
                programme: ProvinceProgramme::Fortify,
            }],
        ),
    );
    assert_eq!(
        s.cities[&member].producing,
        Some(ProductionItem::Building {
            building: BuildingKind::Walls
        })
    );

    // Mongols under Fortify NEVER schedule Walls (falls through to Pattern's Granary).
    s.player_mut(p0).faction = Faction::Mongols;
    s.cities.get_mut(&member).unwrap().producing = None;
    assert_eq!(
        provinces::choose_city_build(&s, &s.cities[&member]),
        Some(ProductionItem::Building {
            building: BuildingKind::Granary
        })
    );
}

#[test]
fn losing_seat_pauses_coordination_and_preserves_active_builds() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.insert(TechId::Feudalism);
    s.player_mut(p0).techs.insert(TechId::Engineering);
    let _cap = add_city(&mut s, p0, Hex::from_offset(2, 2), 3);
    let seat = add_city(&mut s, p0, Hex::from_offset(10, 10), 3);
    let member = add_city(&mut s, p0, Hex::from_offset(13, 10), 3);
    let _enemy = add_city(&mut s, p1, Hex::from_offset(25, 8), 3);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Granary);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Market);
    s.player_mut(p0).techs.insert(TechId::Currency);

    let (mut s, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetProvinceSeat {
                city: seat,
                active: true,
            }],
        ),
    );
    assert_eq!(
        s.cities[&member].producing,
        Some(ProductionItem::Building {
            building: BuildingKind::Granary
        })
    );

    // Retire or capture the Seat: active Granary build continues, but once finished no Market auto-starts!
    let mut ev = Vec::new();
    battle::capture_city(&mut s, seat, p1, &mut ev);
    assert!(!s.cities[&seat].province_seat);
    assert_eq!(provinces::governing_seat(&s, &s.cities[&member]), None);
    assert_eq!(
        s.cities[&member].producing,
        Some(ProductionItem::Building {
            building: BuildingKind::Granary
        })
    );
    let mut cur = s;
    for _ in 0..25 {
        cur = resolve_turn(&cur, &BTreeMap::new()).0;
    }
    assert!(
        cur.cities[&member]
            .buildings
            .has_building(BuildingKind::Granary)
    );
    assert!(
        !cur.cities[&member]
            .buildings
            .has_building(BuildingKind::Market),
        "losing the Seat paused provincial coordination after active build finished"
    );
    assert_eq!(cur.cities[&member].producing, None);
}

#[test]
fn egypt_nile_grow_and_byzantium_buy_city_and_constantinople_walls_safety() {
    // 1. Egypt Nile: skips 0-Production improvements and never overwrites active Grow project.
    let mut s = test_state(true);
    let egypt = PlayerId(0);
    s.player_mut(egypt).faction = Faction::Egypt;
    for tech in [
        TechId::BronzeWorking,
        TechId::Engineering,
        TechId::Feudalism,
    ] {
        s.player_mut(egypt).techs.insert(tech);
    }
    let seat = add_city(&mut s, egypt, Hex::from_offset(8, 8), 3);
    let member = add_city(&mut s, egypt, Hex::from_offset(11, 8), 2);
    // Surround member with bare Hills (Mine gives 0 Production to Nile Egypt -> must be skipped!).
    for h in s.cities[&member].pos.within(1) {
        if h != s.cities[&member].pos {
            s.map.get_mut(h).unwrap().terrain = Terrain::Hills;
        }
    }
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    s.cities.get_mut(&seat).unwrap().province_seat = true;
    s.cities.get_mut(&seat).unwrap().province_programme = Some(ProvinceProgramme::Develop);

    // No legal build for Egypt on bare Hills with empty Pattern (Mine gives nothing to Nile Egypt).
    assert_eq!(provinces::choose_city_build(&s, &s.cities[&member]), None);

    // Active Grow project is respected and never overwritten even when Pattern has Granary.
    s.cities
        .get_mut(&seat)
        .unwrap()
        .province_pattern
        .push(BuildingKind::Granary);
    let grow = ProductionItem::Project {
        project: IndustryProject::Grow,
    };
    s.cities.get_mut(&member).unwrap().producing = Some(grow);
    let (s, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(s.cities[&member].producing, Some(grow));

    // 2. Byzantium: WallsOfConstantinople is never added to Pattern; bought city transfers Annexed.
    let mut s2 = test_state(true);
    let byz = PlayerId(0);
    let seller = PlayerId(1);
    s2.player_mut(byz).faction = Faction::Byzantium;
    s2.player_mut(byz).techs.insert(TechId::Engineering);
    s2.player_mut(byz).techs.insert(TechId::Feudalism);
    let byz_cap = add_city(&mut s2, byz, Hex::from_offset(8, 8), 4);
    s2.cities
        .get_mut(&byz_cap)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    s2.cities
        .get_mut(&byz_cap)
        .unwrap()
        .buildings
        .insert(BuildingKind::WallsOfConstantinople);
    s2.cities
        .get_mut(&byz_cap)
        .unwrap()
        .buildings
        .insert(BuildingKind::Granary);
    let pattern = provinces::seed_pattern(&s2.cities[&byz_cap]);
    assert!(pattern.contains(&BuildingKind::Granary));
    assert!(!pattern.contains(&BuildingKind::WallsOfConstantinople));

    let sold = add_city(&mut s2, seller, Hex::from_offset(12, 8), 2);
    s2.cities.get_mut(&sold).unwrap().province_seat = true;
    let mut ev = Vec::new();
    crate::buy_city::transfer_city(&mut s2, sold, byz, &mut ev);
    assert_eq!(s2.cities[&sold].owner, byz);
    assert!(!s2.cities[&sold].province_seat);
    assert_eq!(s2.cities[&sold].disposition, CityDisposition::Annexed);
}

#[test]
fn view_cache_invalidates_across_occupy_and_annex_full_and_decisions() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    let _p0_cap = add_city(&mut s, p0, Hex::from_offset(4, 4), 3);
    let town = add_city(&mut s, p1, Hex::from_offset(10, 8), 3);

    // Capture town -> Pending, then resolve Occupy and let it settle for two peaceful turns with 0 resistance.
    let mut ev = Vec::new();
    battle::capture_city(&mut s, town, p0, &mut ev);
    s.cities.get_mut(&town).unwrap().resistance = 0;
    s.cities.get_mut(&town).unwrap().occupied_from = None;
    let (mut s, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetCityDisposition {
                city: town,
                disposition: CityDispositionChoice::Occupy,
            }],
        ),
    );
    for _ in 0..2 {
        s = resolve_turn(&s, &BTreeMap::new()).0;
    }
    assert_eq!(s.cities[&town].disposition, CityDisposition::Occupied);
    assert_eq!(s.cities[&town].resistance, 0);

    // Populate persistent ViewCaches for both Full and Decisions views while Occupied.
    let mut full_cache = crate::yields_cache::ViewCache::default();
    let mut dec_cache = crate::yields_cache::ViewCache::default();
    let pub_occ = crate::view::public_view(&s);
    let occ_full = crate::view::player_view_cached(
        &s,
        p0,
        &pub_occ,
        crate::view::ViewDetail::Full,
        &mut full_cache,
    );
    let occ_full_fresh =
        crate::view::player_view_detail(&s, p0, &pub_occ, crate::view::ViewDetail::Full);
    assert_eq!(occ_full, occ_full_fresh);
    let occ_dec = crate::view::player_view_cached(
        &s,
        p0,
        &pub_occ,
        crate::view::ViewDetail::Decisions,
        &mut dec_cache,
    );
    let occ_dec_fresh =
        crate::view::player_view_detail(&s, p0, &pub_occ, crate::view::ViewDetail::Decisions);
    assert_eq!(occ_dec, occ_dec_fresh);
    let occ_y = occ_full
        .cities
        .iter()
        .find(|c| c.id == town)
        .unwrap()
        .detail
        .as_ref()
        .unwrap()
        .yields
        .total;
    assert_eq!(occ_y, Yields::ZERO);

    // Now Annex and reuse the SAME persistent ViewCaches for both Full and Decisions views!
    let (s_annex, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetCityDisposition {
                city: town,
                disposition: CityDispositionChoice::Annex,
            }],
        ),
    );
    assert_eq!(s_annex.cities[&town].disposition, CityDisposition::Annexed);

    let pub_annex = crate::view::public_view(&s_annex);
    let annex_full = crate::view::player_view_cached(
        &s_annex,
        p0,
        &pub_annex,
        crate::view::ViewDetail::Full,
        &mut full_cache,
    );
    let annex_full_fresh =
        crate::view::player_view_detail(&s_annex, p0, &pub_annex, crate::view::ViewDetail::Full);
    assert_eq!(annex_full, annex_full_fresh);
    let annex_dec = crate::view::player_view_cached(
        &s_annex,
        p0,
        &pub_annex,
        crate::view::ViewDetail::Decisions,
        &mut dec_cache,
    );
    let annex_dec_fresh = crate::view::player_view_detail(
        &s_annex,
        p0,
        &pub_annex,
        crate::view::ViewDetail::Decisions,
    );
    assert_eq!(annex_dec, annex_dec_fresh);

    let annex_y = annex_full
        .cities
        .iter()
        .find(|c| c.id == town)
        .unwrap()
        .detail
        .as_ref()
        .unwrap()
        .yields
        .total;
    assert!(
        annex_y.food > 0 && annex_y.production > 0,
        "cached yields must refresh immediately on Annex, got {annex_y:?}"
    );
}

#[test]
fn pending_loophole_closed_no_choice_auto_resolves_and_redundant_transitions_rejected() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.insert(TechId::IronWorking);
    let p0_cap = add_city(&mut s, p0, Hex::from_offset(4, 4), 3);
    let town = add_city(&mut s, p1, Hex::from_offset(10, 8), 4);
    let iron_hex = Hex::from_offset(11, 8);
    s.map.get_mut(iron_hex).unwrap().terrain = Terrain::Hills;
    s.map.get_mut(iron_hex).unwrap().resource = Some(Resource::Iron);
    s.map.get_mut(iron_hex).unwrap().improved = true;
    s.map.get_mut(iron_hex).unwrap().owner = Some(p1);
    s.map.get_mut(iron_hex).unwrap().city = Some(town);

    // Redundant Annex on own original capital is refused and emits no CityDispositionSet event.
    let cap_errs = validate_orders(
        &s,
        p0,
        &[Order::SetCityDisposition {
            city: p0_cap,
            disposition: CityDispositionChoice::Annex,
        }],
    );
    assert_eq!(cap_errs.len(), 1);
    assert!(cap_errs[0].message.contains("already Annexed"));
    let (_, cap_events) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetCityDisposition {
                city: p0_cap,
                disposition: CityDispositionChoice::Annex,
            }],
        ),
    );
    assert!(
        !cap_events
            .iter()
            .any(|e| matches!(e, Event::CityDispositionSet { .. }))
    );

    // Capture town -> Pending. Even with resistance = 0 and peace, Pending behaves like an
    // unannexed outpost (0 yields, 0 growth, 0 unguarded deposit supply).
    let mut ev = Vec::new();
    battle::capture_city(&mut s, town, p0, &mut ev);
    s.cities.get_mut(&town).unwrap().resistance = 0;
    s.cities.get_mut(&town).unwrap().occupied_from = None;
    assert_eq!(s.cities[&town].disposition, CityDisposition::Pending);
    assert_eq!(
        economy::city_yields(&s, &s.cities[&town]).total,
        Yields::ZERO
    );
    assert_eq!(crate::resources::supplied(&s, p0, Resource::Iron), 0);

    // Skipped / disconnected turn (empty orders): auto-resolves Pending -> Occupied cleanly!
    let (mut s_after, events) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(s_after.cities[&town].disposition, CityDisposition::Occupied);
    assert_eq!(s_after.cities[&town].population, 2);
    assert_eq!(s_after.cities[&town].production_stored, 0);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityDispositionSet {
            owner,
            city,
            disposition: CityDispositionChoice::Occupy
        } if *owner == p0 && *city == town
    )));

    // Redundant Occupy on an already Occupied town is refused and emits no event!
    let occ_errs = validate_orders(
        &s_after,
        p0,
        &[Order::SetCityDisposition {
            city: town,
            disposition: CityDispositionChoice::Occupy,
        }],
    );
    assert_eq!(occ_errs.len(), 1);
    assert!(occ_errs[0].message.contains("already Occupied"));
    let (s_repeat, repeat_events) = resolve_turn(
        &s_after,
        &orders_for(
            p0,
            vec![Order::SetCityDisposition {
                city: town,
                disposition: CityDispositionChoice::Occupy,
            }],
        ),
    );
    assert!(
        !repeat_events
            .iter()
            .any(|e| matches!(e, Event::CityDispositionSet { .. }))
    );
    // Over 4 more empty turns it never grows or banks production.
    s_after = s_repeat;
    for _ in 0..4 {
        s_after = resolve_turn(&s_after, &BTreeMap::new()).0;
    }
    assert_eq!(s_after.cities[&town].disposition, CityDisposition::Occupied);
    assert_eq!(s_after.cities[&town].population, 2);
    assert_eq!(s_after.cities[&town].production_stored, 0);

    // Wartime freeze case: Pending capture while at war also auto-resolves to Occupied on a skipped turn.
    let town2 = add_city(&mut s, p1, Hex::from_offset(14, 10), 2);
    let pair = crate::diplomacy::pair(s.team_of(p0), s.team_of(p1));
    if let Some(d) = &mut s.diplomacy
        && let Some(r) = d.relations.iter_mut().find(|r| (r.a, r.b) == pair)
    {
        r.state = crate::diplomacy::RelationState::War;
    }
    battle::capture_city(&mut s, town2, p0, &mut ev);
    assert_eq!(s.cities[&town2].disposition, CityDisposition::Pending);
    assert!(crate::rules::occupation::city_freeze(&s, &s.cities[&town2]).is_some());
    let (s_war, _) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(s_war.cities[&town2].disposition, CityDisposition::Occupied);
}

#[test]
fn outpost_owner_only_garrison_supply_reason_and_inca_imperial_granaries() {
    // 3-player game where p0 and p2 are teammates, p1 is the enemy.
    let mut setup = GameSetup::all_ai(77);
    setup.width = 32;
    setup.height = 24;
    setup.barbarians = false;
    setup.rule_experiments.provinces = true;
    setup.rule_experiments.start_met = true;
    setup.players.truncate(3);
    setup.players[0].faction = Faction::Inca;
    setup.players[0].team = TeamId(0);
    setup.players[1].faction = Faction::Germany;
    setup.players[1].team = TeamId(1);
    setup.players[2].faction = Faction::Switzerland;
    setup.players[2].team = TeamId(0);
    let mut s = blank_game(&setup, Map::new(32, 24, Terrain::Grassland));
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    let ally = PlayerId(2);
    let _p0_cap = add_city(&mut s, p0, Hex::from_offset(4, 4), 2);
    let _p1_cap = add_city(&mut s, p1, Hex::from_offset(28, 20), 2);
    let _ally_cap = add_city(&mut s, ally, Hex::from_offset(4, 20), 2);
    s.player_mut(p0).techs.insert(TechId::IronWorking);
    s.player_mut(p0).techs.insert(TechId::Engineering);

    let net_food_before = crate::goals::inca_net_food(&s, p0);
    let outpost_pos = Hex::from_offset(14, 12);
    let outpost = add_city(&mut s, p1, outpost_pos, 2);
    s.cities
        .get_mut(&outpost)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    // Centre Iron deposit on the outpost tile itself.
    s.map.get_mut(outpost_pos).unwrap().terrain = Terrain::Hills;
    s.map.get_mut(outpost_pos).unwrap().resource = Some(Resource::Iron);
    s.map.get_mut(outpost_pos).unwrap().owner = Some(p1);
    s.map.get_mut(outpost_pos).unwrap().city = Some(outpost);

    let mut ev = Vec::new();
    battle::capture_city(&mut s, outpost, p0, &mut ev);
    s.cities.get_mut(&outpost).unwrap().resistance = 0;
    s.cities.get_mut(&outpost).unwrap().occupied_from = None;
    s.cities.get_mut(&outpost).unwrap().disposition = CityDisposition::Occupied;

    // 1. Teammate's Spearman alone does NOT activate outpost Iron supply or Roadworks hub!
    let _ally_guard = spawn_unit(&mut s, ally, UnitKind::Spearman, outpost_pos);
    assert!(
        !provinces::city_garrisoned(&s, &s.cities[&outpost]),
        "teammate's unit must NOT count as the outpost owner's garrison"
    );
    assert!(!provinces::road_hub_active(&s, &s.cities[&outpost]));
    assert_eq!(crate::resources::supplied(&s, p0, Resource::Iron), 0);

    // 2. SupplyView distinguishes unguarded outpost from "enemy on tile"!
    let v = player_view(&s, p0);
    let iron_view = v
        .supply
        .iter()
        .find(|sv| sv.resource == Resource::Iron)
        .unwrap();
    let dep = iron_view
        .deposits
        .iter()
        .find(|d| d.hex == outpost_pos)
        .unwrap();
    assert!(!dep.blocked, "no enemy is on the deposit");
    assert!(dep.unguarded_outpost);
    assert_eq!(dep.supply, 0);
    assert!(
        iron_view
            .supplied
            .parts
            .iter()
            .any(|(label, val)| label.contains("outpost needs garrison") && *val == 0),
        "expected 'outpost needs garrison', got {:?}",
        iron_view.supplied.parts
    );
    assert!(
        !iron_view
            .supplied
            .parts
            .iter()
            .any(|(label, _)| label.contains("enemy on tile")),
        "must never report 'enemy on tile' for an unguarded outpost"
    );

    // 3. Inca Imperial Granaries: Occupied pop-2 town contributes 0 net Food (not -4)!
    assert_eq!(
        crate::goals::inca_net_food(&s, p0),
        net_food_before,
        "Occupied outpost must contribute 0 net Food to Inca Imperial Granaries"
    );

    // 4. Owner's own Spearman activates both centre Iron (+3) and road hub!
    s.units.clear();
    let _own_guard = spawn_unit(&mut s, p0, UnitKind::Spearman, outpost_pos);
    assert!(provinces::city_garrisoned(&s, &s.cities[&outpost]));
    assert!(provinces::road_hub_active(&s, &s.cities[&outpost]));
    assert_eq!(crate::resources::supplied(&s, p0, Resource::Iron), 3);
}

#[test]
fn occupied_outpost_blocks_military_services_but_allows_outgoing_evacuation() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).faction = Faction::Inca;
    s.player_mut(p0).gold = 2000;
    for tech in [
        TechId::IronWorking,
        TechId::Mathematics,
        TechId::Feudalism,
        TechId::Combustion,
        TechId::AirPower,
        TechId::Electronics,
        TechId::JetEngines,
        TechId::StealthTechnology,
    ] {
        s.player_mut(p0).techs.insert(tech);
    }
    let home = add_city(&mut s, p0, Hex::from_offset(4, 4), 4);
    let outpost_pos = Hex::from_offset(10, 8);
    let outpost = add_city(&mut s, p1, outpost_pos, 1);

    // Give p0 Iron, Oil, and Silicon deposits at home so supply is not the blocker.
    for (idx, res) in [Resource::Iron, Resource::Oil, Resource::Silicon]
        .into_iter()
        .enumerate()
    {
        let h = Hex::from_offset(4 + idx as i32 + 1, 4);
        let t = s.map.get_mut(h).unwrap();
        t.owner = Some(p0);
        t.city = Some(home);
        t.resource = Some(res);
        t.improved = true;
    }

    // Capture outpost and set it to Occupied.
    let mut ev = Vec::new();
    battle::capture_city(&mut s, outpost, p0, &mut ev);
    s.cities.get_mut(&outpost).unwrap().resistance = 0;
    s.cities.get_mut(&outpost).unwrap().occupied_from = None;
    s.cities.get_mut(&outpost).unwrap().disposition = CityDisposition::Occupied;

    // 1. Incoming Fighter rebase INTO Occupied outpost is refused (validation + resolution).
    let home_fighter = crate::state::Aircraft {
        id: UnitId(500),
        kind: UnitKind::Fighter,
        city: home,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    };
    s.aircraft.push(home_fighter);
    let rebase_errs = validate_orders(
        &s,
        p0,
        &[Order::Rebase {
            plane: UnitId(500),
            to: outpost,
        }],
    );
    assert_eq!(rebase_errs.len(), 1);
    assert!(rebase_errs[0].message.contains("occupied outpost"));

    // 2. Aircraft already based in an Occupied outpost cannot upgrade (validation + preview),
    //    yet CAN evacuate (rebase OUT to an Annexed city) even on a final raze tick!
    let outpost_fighter = crate::state::Aircraft {
        id: UnitId(501),
        kind: UnitKind::Fighter,
        city: outpost,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    };
    s.aircraft.push(outpost_fighter);
    let air_up_errs = validate_orders(
        &s,
        p0,
        &[Order::UpgradeAircraft {
            plane: UnitId(501),
            to: None,
        }],
    );
    assert_eq!(air_up_errs.len(), 1);
    assert!(air_up_errs[0].message.contains("occupied outpost"));
    let v = player_view(&s, p0);
    let plane_view = v.aircraft.iter().find(|a| a.id == UnitId(501)).unwrap();
    assert_eq!(plane_view.upgrade_cost, None);
    assert!(plane_view.upgrade_options.is_empty());

    // 3. Free Inca land unit upgrade (Spearman -> Pikeman) and Siege equip are blocked inside
    //    the Occupied outpost (validation + view preview)!
    let spear = spawn_unit(&mut s, p0, UnitKind::Spearman, outpost_pos);
    let up_errs = validate_orders(&s, p0, &[Order::UpgradeUnit { unit: spear }]);
    assert_eq!(up_errs.len(), 1);
    assert!(up_errs[0].message.contains("occupied outpost"));
    let siege_errs = validate_orders(&s, p0, &[Order::UpgradeSiege { unit: spear }]);
    assert_eq!(siege_errs.len(), 1);
    assert!(siege_errs[0].message.contains("occupied outpost"));
    let v_unit = player_view(&s, p0);
    assert_eq!(
        v_unit
            .units
            .iter()
            .find(|u| u.id == spear)
            .unwrap()
            .upgrade_cost,
        None
    );

    // 4. Outgoing aircraft evacuation before a final raze tick succeeds!
    let (s_evac, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Raze,
                },
                Order::Rebase {
                    plane: UnitId(501),
                    to: home,
                },
            ],
        ),
    );
    assert!(!s_evac.cities.contains_key(&outpost));
    assert!(
        s_evac
            .aircraft
            .iter()
            .any(|a| a.id == UnitId(501) && a.city == home),
        "outgoing evacuation before final raze tick must succeed"
    );
}

#[test]
fn explicit_empty_queue_honored_and_manual_override_eta_separated() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    s.player_mut(p0).techs.insert(TechId::Feudalism);
    s.player_mut(p0).techs.insert(TechId::Engineering);
    let seat = add_city(&mut s, p0, Hex::from_offset(8, 8), 3);
    let member = add_city(&mut s, p0, Hex::from_offset(12, 8), 3);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Granary);

    let (s, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetProvinceSeat {
                city: seat,
                active: true,
            }],
        ),
    );
    assert_eq!(
        s.cities[&member].producing,
        Some(ProductionItem::Building {
            building: BuildingKind::Granary
        })
    );

    // 1. Explicit legal empty SetProductionQueue on a member is NOT replaced by Granary
    //    and spends 0 Production on Granary across both scheduling calls!
    let banked_before = s.cities[&member].production_stored;
    let (s_cleared, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetProductionQueue {
                city: member,
                queue: Vec::new(),
            }],
        ),
    );
    assert_eq!(
        s_cleared.cities[&member].producing, None,
        "explicit empty SetProductionQueue must remain empty through end of turn"
    );
    assert_eq!(
        s_cleared.cities[&member].banked(ProductionItem::Building {
            building: BuildingKind::Granary
        }),
        banked_before,
        "explicit empty queue must not spend Production on an auto-scheduled Granary"
    );

    // 2. Manual override on the sole member keeps remaining_pattern_production > 0,
    //    while estimated_turns becomes None (no automatic schedule to finish it)!
    let (s_over, _) = resolve_turn(
        &s_cleared,
        &orders_for(
            p0,
            vec![Order::SetCityProvinceOverride {
                city: member,
                manual: true,
            }],
        ),
    );
    let v = player_view(&s_over, p0);
    let pv = v.provinces.iter().find(|p| p.seat == seat).unwrap();
    assert!(pv.remaining_pattern_production > 0);
    assert_eq!(
        pv.estimated_turns, None,
        "sole member on manual override must report estimated_turns = None"
    );
    assert_eq!(pv.manual_overrides, vec![member]);
}

#[test]
fn province_eta_credits_unassigned_production_once_and_excludes_razing_members() {
    let mut s = test_state(true);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    s.player_mut(p0).techs.insert(TechId::Feudalism);
    s.player_mut(p0).techs.insert(TechId::Engineering);
    s.player_mut(p0).techs.insert(TechId::Currency);
    let seat = add_city(&mut s, p0, Hex::from_offset(8, 8), 3);
    let member = add_city(&mut s, p0, Hex::from_offset(12, 8), 2);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Roadworks);
    s.cities
        .get_mut(&seat)
        .unwrap()
        .buildings
        .insert(BuildingKind::Granary);

    let (mut s, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetProvinceSeat {
                city: seat,
                active: true,
            }],
        ),
    );

    // 1. Give member 49 unassigned Production + explicit empty queue: next turn it banks to >=50
    //    (50-Prod Granary), so province forecast must say 0 remaining & 1 turn (NOT 50 / 17t)!
    {
        let m = s.cities.get_mut(&member).unwrap();
        m.producing = None;
        m.production_banked.clear();
        m.production_stored = 49;
    }
    let v_before = player_view(&s, p0);
    let pv_before = v_before.provinces.iter().find(|p| p.seat == seat).unwrap();
    assert_eq!(pv_before.remaining_pattern_production, 1);
    assert_eq!(pv_before.estimated_turns, Some(1));

    let (s_idle, _) = resolve_turn(
        &s,
        &orders_for(
            p0,
            vec![Order::SetProductionQueue {
                city: member,
                queue: Vec::new(),
            }],
        ),
    );
    assert_eq!(s_idle.cities[&member].producing, None);
    assert!(s_idle.cities[&member].production_stored >= 50);
    let v_idle = player_view(&s_idle, p0);
    let pv_idle = v_idle.provinces.iter().find(|p| p.seat == seat).unwrap();
    assert_eq!(pv_idle.remaining_pattern_production, 0);
    assert_eq!(
        pv_idle.estimated_turns,
        Some(1),
        "stored >= cost still needs 1 turn to complete, never 17 turns"
    );

    // On the next turn with no manual order, Granary actually completes in 1 turn!
    let (s_done, _) = resolve_turn(&s_idle, &BTreeMap::new());
    assert!(
        s_done.cities[&member]
            .buildings
            .has_building(BuildingKind::Granary),
        "Granary must finish in 1 turn matching the forecast"
    );

    // 2. Unassigned Production is credited ONCE across multiple missing Pattern buildings and
    //    respects 1-completion-per-turn!
    let mut s_two = s.clone();
    s_two
        .cities
        .get_mut(&seat)
        .unwrap()
        .province_pattern
        .push(BuildingKind::Market);
    {
        let m = s_two.cities.get_mut(&member).unwrap();
        m.producing = None;
        m.production_banked.clear();
        m.production_stored = 49;
    }
    let granary_cost = economy::city_production_cost(
        &s_two,
        &s_two.cities[&member],
        ProductionItem::Building {
            building: BuildingKind::Granary,
        },
    );
    let market_cost = economy::city_production_cost(
        &s_two,
        &s_two.cities[&member],
        ProductionItem::Building {
            building: BuildingKind::Market,
        },
    );
    let v_two = player_view(&s_two, p0);
    let pv_two = v_two.provinces.iter().find(|p| p.seat == seat).unwrap();
    assert_eq!(
        pv_two.remaining_pattern_production,
        (granary_cost + market_cost - 49).max(0),
        "unassigned 49 Production must be credited once across Granary + Market"
    );
    // With huge overflow (200 stored > Granary + Market), 1-completion-per-turn requires 2 turns!
    s_two.cities.get_mut(&member).unwrap().production_stored = 200;
    let v_big = player_view(&s_two, p0);
    let pv_big = v_big.provinces.iter().find(|p| p.seat == seat).unwrap();
    assert_eq!(pv_big.remaining_pattern_production, 0);
    assert_eq!(
        pv_big.estimated_turns,
        Some(2),
        "two missing buildings must take at least 2 turns under 1-completion-per-turn"
    );

    // 3. Razing a captured Occupied town (pop 3 -> pop 2 after tick) excludes it from provincial
    //    membership and ETA (never emits a 17-turn forecast while choose_city_build is None)!
    let mut s_raze = s_done;
    let raze_town = add_city(&mut s_raze, p1, Hex::from_offset(10, 10), 6);
    let mut ev = Vec::new();
    battle::capture_city(&mut s_raze, raze_town, p0, &mut ev);
    s_raze.cities.get_mut(&raze_town).unwrap().resistance = 0;
    s_raze.cities.get_mut(&raze_town).unwrap().occupied_from = None;
    s_raze.cities.get_mut(&raze_town).unwrap().disposition = CityDisposition::Occupied;
    let (s_razing, _) = resolve_turn(
        &s_raze,
        &orders_for(
            p0,
            vec![Order::SetCityDisposition {
                city: raze_town,
                disposition: CityDispositionChoice::Raze,
            }],
        ),
    );
    assert!(s_razing.cities[&raze_town].razing);
    assert_eq!(s_razing.cities[&raze_town].population, 2);
    assert_eq!(
        provinces::choose_city_build(&s_razing, &s_razing.cities[&raze_town]),
        None
    );
    assert_eq!(
        provinces::governing_seat(&s_razing, &s_razing.cities[&raze_town]),
        None
    );
    let v_raze = player_view(&s_razing, p0);
    let pv_raze = v_raze.provinces.iter().find(|p| p.seat == seat).unwrap();
    assert!(!pv_raze.members.contains(&raze_town));
    assert_eq!(pv_raze.remaining_pattern_production, 0);
    assert_eq!(pv_raze.estimated_turns, Some(0));
}

#[test]
fn industry_and_provinces_dormant_outpost_factory_does_not_supply_steel() {
    let mut s = test_state(true);
    s.setup.industry = true;
    s.setup.rule_experiments.industry = true;
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    for tech in [
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Industrialization,
        TechId::Combustion,
        TechId::Flight,
        TechId::Steel,
    ] {
        s.player_mut(p0).techs.insert(tech);
    }
    let cap = add_city(&mut s, p0, Hex::from_offset(4, 4), 4);
    let outpost = add_city(&mut s, p1, Hex::from_offset(10, 8), 4);
    for (offset, terrain, res) in [
        ((5, 4), Terrain::Hills, Resource::Iron),
        ((5, 5), Terrain::Hills, Resource::Coal),
        ((4, 3), Terrain::Plains, Resource::Oil),
    ] {
        let h = Hex::from_offset(offset.0, offset.1);
        let t = s.map.get_mut(h).unwrap();
        t.terrain = terrain;
        t.resource = Some(res);
        t.improved = true;
        t.owner = Some(p0);
        t.city = Some(cap);
    }
    {
        let c = s.cities.get_mut(&outpost).unwrap();
        c.buildings.insert(BuildingKind::Workshop);
        c.buildings.insert(BuildingKind::Forge);
        c.buildings.insert(BuildingKind::Factory);
    }
    let tank = crate::game::spawn_unit(&mut s, p0, UnitKind::Tank, Hex::from_offset(6, 4));
    let fighter = s.alloc_unit_id();
    s.aircraft.push(crate::state::Aircraft {
        id: fighter,
        kind: UnitKind::Fighter,
        city: cap,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });

    let mut ev = Vec::new();
    battle::capture_city(&mut s, outpost, p0, &mut ev);
    s.cities.get_mut(&outpost).unwrap().resistance = 0;
    s.cities.get_mut(&outpost).unwrap().occupied_from = None;
    s.cities.get_mut(&outpost).unwrap().disposition = CityDisposition::Occupied;

    // Resolve a full turn while the Factory outpost is Occupied (dormant):
    // it must not count as working, uses 0 Coal, supplies 0 Steel, emits SteelShortage(idle=2),
    // and marks both the Tank and Fighter Steel-unsupplied (without fabricating a false Oil shortage).
    let (s_still_occ, turn_ev) = resolve_turn(&s, &BTreeMap::new());
    assert!(
        !crate::industry::city_has_working_factory(&s_still_occ, &s_still_occ.cities[&outpost]),
        "dormant Factory in an Occupied outpost must not count as working"
    );
    assert_eq!(
        crate::industry::supply_summary(&s_still_occ, p0).steel_supply,
        0
    );
    assert_eq!(
        crate::resources::in_use(&s_still_occ, p0, Resource::Iron),
        0
    );
    assert!(
        s_still_occ
            .player(p0)
            .industry_supply
            .iter()
            .any(|r| r.user == crate::resources::SupplyUser::Unit { unit: tank } && r.idle)
    );
    assert!(
        s_still_occ
            .player(p0)
            .industry_supply
            .iter()
            .any(|r| r.user == crate::resources::SupplyUser::Unit { unit: fighter } && r.idle)
    );
    assert!(crate::resources::unit_unsupplied_steel(
        &s_still_occ,
        &s_still_occ.units[&tank]
    ));
    assert!(crate::resources::unit_is_unsupplied(
        &s_still_occ,
        &s_still_occ.units[&tank]
    ));
    assert_eq!(
        crate::resources::unit_unsupplied(&s_still_occ, &s_still_occ.units[&tank]),
        None
    );
    let fighter_ref = s_still_occ
        .aircraft
        .iter()
        .find(|a| a.id == fighter)
        .unwrap();
    assert!(crate::resources::aircraft_unsupplied_steel(
        &s_still_occ,
        fighter_ref
    ));
    assert_eq!(
        crate::resources::aircraft_unsupplied(&s_still_occ, fighter_ref),
        None
    );
    assert!(
        turn_ev.iter().any(|e| matches!(
            e,
            Event::MachinesShortage {
                player,
                idle: 2,
                supplied: 0,
                used: 2,
            } if *player == p0
        )),
        "expected MachinesShortage(idle=2, supplied=0, used=2), got {turn_ev:?}"
    );

    // Annexing the outpost wakes its Forge + Factory (1 Iron used, 1 Steel & 1 Machines supplied):
    // the older Tank is restored immediately while the newer Fighter remains Machines-short.
    let (mut s_annex, annex_ev) = resolve_turn(
        &s_still_occ,
        &orders_for(
            p0,
            vec![Order::SetCityDisposition {
                city: outpost,
                disposition: CityDispositionChoice::Annex,
            }],
        ),
    );
    assert!(crate::industry::city_has_working_factory(
        &s_annex,
        &s_annex.cities[&outpost]
    ));
    assert_eq!(
        crate::industry::supply_summary(&s_annex, p0).steel_supply,
        1
    );
    assert_eq!(crate::resources::in_use(&s_annex, p0, Resource::Iron), 1);
    assert!(
        !s_annex
            .player(p0)
            .industry_supply
            .iter()
            .any(|r| r.user == crate::resources::SupplyUser::Unit { unit: tank } && r.idle)
    );
    assert!(!crate::resources::unit_unsupplied_steel(
        &s_annex,
        &s_annex.units[&tank]
    ));
    assert!(!crate::resources::unit_is_unsupplied(
        &s_annex,
        &s_annex.units[&tank]
    ));
    assert!(
        s_annex
            .player(p0)
            .industry_supply
            .iter()
            .any(|r| r.user == crate::resources::SupplyUser::Unit { unit: fighter } && r.idle)
    );
    let fighter_mid = s_annex.aircraft.iter().find(|a| a.id == fighter).unwrap();
    assert!(crate::resources::aircraft_unsupplied_steel(
        &s_annex,
        fighter_mid
    ));
    assert!(
        annex_ev.iter().any(|e| matches!(
            e,
            Event::MachinesShortage {
                player,
                idle: 1,
                supplied: 1,
                used: 2,
            } if *player == p0
        )),
        "expected MachinesShortage(idle=1, supplied=1, used=2), got {annex_ev:?}"
    );

    // Adding a second working Factory on the capital restores the Fighter as well (0 Machines idle).
    {
        let c = s_annex.cities.get_mut(&cap).unwrap();
        c.buildings.insert(BuildingKind::Workshop);
        c.buildings.insert(BuildingKind::Forge);
        c.buildings.insert(BuildingKind::Factory);
    }
    let mut ev2 = Vec::new();
    crate::resources::update_supply(&mut s_annex, &mut ev2);
    assert_eq!(
        crate::industry::supply_summary(&s_annex, p0).steel_supply,
        2
    );
    assert!(s_annex.player(p0).industry_supply.iter().all(|r| !r.idle));
    let fighter_after = s_annex.aircraft.iter().find(|a| a.id == fighter).unwrap();
    assert!(!crate::resources::aircraft_unsupplied_steel(
        &s_annex,
        fighter_after
    ));
    assert!(
        ev2.iter().any(|e| matches!(
            e,
            Event::MachinesShortage {
                player,
                idle: 0,
                supplied: 2,
                used: 2,
            } if *player == p0
        )),
        "expected MachinesShortage(idle=0, supplied=2, used=2) once 2 Factories cover Tank + Fighter, got {ev2:?}"
    );
}
