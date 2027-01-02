use super::*;
use crate::orders::Order;
use crate::rules::test_support::*;
use crate::rules::{hostile, resolve_turn};
use crate::state::GameSetup;

/// The planner's choice as (goto, shot), the shape these tests were written against.
fn raider_plan(
    s: &GameState,
    sight: &BitSet,
    id: UnitId,
    home: Option<Hex>,
    raid: Option<CityId>,
    claimed: &mut BTreeSet<Hex>,
) -> (Option<Hex>, Option<Hex>) {
    let r = Raider {
        scene: &Scene::new(s, sight, &BTreeSet::new()),
        id,
        home,
        raid,
        gathering: false,
        crowded: false,
        desperate: false,
    };
    match super::raider_plan(s, &r, claimed) {
        Act::Goto(h) => (Some(h), None),
        Act::Shoot(h) => (None, Some(h)),
        Act::Hold | Act::Pillage => (None, None),
    }
}

fn all_seen(s: &GameState) -> BitSet {
    let mut sight = BitSet::new(s.map.tiles.len());
    for i in 0..s.map.tiles.len() {
        sight.set(i);
    }
    sight
}

fn in_fire(s: &GameState, h: Hex) -> bool {
    s.cities
        .values()
        .any(|c| fires(c) && c.pos.distance(h) <= CITY_FIRE_RANGE)
}

/// Two empires at Peace on the 12x10 grassland test map, with barbarians on.
fn peaceful() -> GameState {
    let mut s = game(&[0, 1]);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = crate::diplomacy::RelationState::Peace;
    }
    s.setup.barbarians = true;
    s.barbarians = Some(BarbarianState::default());
    s.players[0].gold = 500;
    s.players[1].gold = 500;
    // Home cities in far corners keep both empires alive (no elimination).
    let a = city(&mut s, 0, hex(0, 9), 1);
    let b = city(&mut s, 1, hex(11, 9), 1);
    for c in [a, b] {
        s.cities.get_mut(&c).unwrap().is_capital = true;
    }
    s
}

/// A camp with its guard and scout, placed directly.
fn add_camp(s: &mut GameState, pos: Hex) -> u32 {
    let mut barb = s.barbarians.take().unwrap();
    let id = barb.next_camp_id;
    barb.next_camp_id += 1;
    barb.last_camp_turn = s.turn;
    let guard = spawn(s, UnitKind::Spearman, pos);
    let scout = place_near(s, pos, true).map(|h| spawn(s, UnitKind::Scout, h));
    barb.camps.push(Camp {
        id,
        pos,
        founded_turn: s.turn,
        guard: Some(guard),
        scout,
        raiders: Vec::new(),
        scout_report: None,
        raid: None,
        next_raid_turn: 0,
        next_spawn_turn: s.turn + 100,
        rite: None,
        plunder: 0,
    });
    s.barbarians = Some(barb);
    id
}

fn camp(s: &GameState, id: u32) -> Option<&Camp> {
    s.barbarians
        .as_ref()
        .unwrap()
        .camps
        .iter()
        .find(|c| c.id == id)
}

fn barbarian_units(s: &GameState) -> Vec<&crate::state::Unit> {
    s.units
        .values()
        .filter(|u| u.owner.is_barbarian())
        .collect()
}

#[test]
fn barbarian_archer_skips_a_visible_target_behind_a_mountain() {
    let mut s = peaceful();
    let ranger = spawn(&mut s, UnitKind::Archer, hex(4, 4));
    unit(&mut s, 0, UnitKind::Spearman, hex(6, 4));
    let mut sight = BitSet::new(s.map.tiles.len());
    sight.set(s.map.index(hex(6, 4)).unwrap());
    s.map.get_mut(hex(5, 4)).unwrap().terrain = Terrain::Mountains;
    assert_eq!(
        raider_plan(&s, &sight, ranger, None, None, &mut BTreeSet::new()).1,
        None
    );
    s.map.get_mut(hex(5, 4)).unwrap().terrain = Terrain::Grassland;
    assert_eq!(
        raider_plan(&s, &sight, ranger, None, None, &mut BTreeSet::new()).1,
        Some(hex(6, 4))
    );
}

#[test]
fn barbarian_howitzer_uses_indirect_fire_after_the_shared_steel_threshold() {
    let mut s = peaceful();
    let ranger = spawn(&mut s, UnitKind::Howitzer, hex(4, 4));
    unit(&mut s, 0, UnitKind::Spearman, hex(6, 4));
    let mut sight = BitSet::new(s.map.tiles.len());
    sight.set(s.map.index(hex(6, 4)).unwrap());
    s.map.get_mut(hex(5, 4)).unwrap().terrain = Terrain::Mountains;
    assert_eq!(
        raider_plan(&s, &sight, ranger, None, None, &mut BTreeSet::new()).1,
        None
    );
    assert!(
        super::super::battle::ranged_target(
            &s,
            PlayerId::BARBARIAN,
            ranger,
            hex(6, 4),
            &mut Some(sight.clone()),
        )
        .is_err()
    );
    s.players[0].techs.insert(TechId::Steel);
    assert_eq!(
        raider_plan(&s, &sight, ranger, None, None, &mut BTreeSet::new()).1,
        Some(hex(6, 4))
    );
    assert!(
        super::super::battle::ranged_target(
            &s,
            PlayerId::BARBARIAN,
            ranger,
            hex(6, 4),
            &mut Some(sight),
        )
        .is_ok()
    );
}

fn run(s: &GameState, orders: &BTreeMap<PlayerId, Vec<Order>>) -> (GameState, Vec<Event>) {
    resolve_turn(s, orders)
}

#[test]
fn barbarians_are_hostile_to_every_team_even_at_peace_and_never_an_empire() {
    let mut s = peaceful();
    add_camp(&mut s, hex(9, 7));
    assert!(
        !hostile(&s, PlayerId(0), PlayerId(1)),
        "empires start at Peace"
    );
    for p in [PlayerId(0), PlayerId(1)] {
        assert!(hostile(&s, p, PlayerId::BARBARIAN));
        assert!(hostile(&s, PlayerId::BARBARIAN, p));
        assert!(s.passage_allowed(PlayerId::BARBARIAN, crate::UnitKind::Spearman, Some(p)));
    }
    assert!(!hostile(&s, PlayerId::BARBARIAN, PlayerId::BARBARIAN));
    assert_eq!(s.team_of(PlayerId::BARBARIAN), TeamId::BARBARIAN);
    assert_eq!(s.players.len(), 2);
    assert!(!s.teams().contains(&TeamId::BARBARIAN));
    let view = crate::player_view(&s, PlayerId(0));
    assert!(view.players.iter().all(|p| !p.id.is_barbarian()));
    assert!(view.standings.iter().all(|t| t.team != TeamId::BARBARIAN));
    assert_eq!(view.team_of(PlayerId::BARBARIAN), TeamId::BARBARIAN);
    assert!(view.at_war(PlayerId(0), PlayerId::BARBARIAN));
    assert!(!view.at_war(PlayerId(0), PlayerId(1)));
}

#[test]
fn barbarians_off_never_spawn_and_old_setups_load_off() {
    let mut setup = GameSetup::all_ai(5);
    assert!(setup.barbarians, "new games default to barbarians on");
    setup.barbarians = false;
    let mut s = crate::new_game(&setup);
    assert!(s.barbarians.is_none());
    let json = serde_json::to_string(&s.setup).unwrap();
    assert!(
        !json.contains("barbarians"),
        "an Off setup serializes as before"
    );
    for _ in 0..30 {
        s = run(&s, &no_orders()).0;
    }
    assert!(barbarian_units(&s).is_empty());
    let mut v: serde_json::Value = serde_json::to_value(&setup).unwrap();
    v.as_object_mut().unwrap().remove("barbarians");
    let old: GameSetup = serde_json::from_value(v).unwrap();
    assert!(
        !old.barbarians,
        "setups from before barbarians load with them off"
    );
}

#[test]
fn first_camps_appear_at_the_grace_turn_in_fog_away_from_cities_and_units() {
    let setup = GameSetup::all_ai(9);
    let mut s = crate::new_game(&setup);
    let first = FIRST_CAMP_TURN;
    let mut spawned_turn = None;
    while s.turn <= first {
        let before = s.clone();
        let (next, events) = run(&s, &no_orders());
        let spawned: Vec<Hex> = events
            .iter()
            .filter_map(|e| match e {
                Event::BarbarianCampSpawned { at, .. } => Some(*at),
                _ => None,
            })
            .collect();
        if !spawned.is_empty() {
            spawned_turn = Some(before.turn);
            assert_eq!(spawned.len(), 1);
            for at in spawned {
                let i = next.map.index(at).unwrap();
                for team in next.teams() {
                    assert!(!visibility::native_visible_tiles(&next, team).get(i));
                }
                assert!(next.map.get(at).unwrap().owner.is_none());
                for c in next.cities.values() {
                    assert!(c.pos.distance(at) >= CAMP_MIN_CITY_DISTANCE);
                }
                for u in next.units.values().filter(|u| !u.owner.is_barbarian()) {
                    assert!(u.pos.distance(at) >= CAMP_MIN_UNIT_DISTANCE);
                }
                // Guard on the camp, scout beside it.
                let here: Vec<_> = next.units_at(at).collect();
                assert_eq!(here.len(), 1);
                assert!(here[0].owner.is_barbarian() && here[0].kind == UnitKind::Spearman);
            }
        }
        s = next;
    }
    assert_eq!(spawned_turn, Some(first));
}

/// A 24x16 grassland map with one city in each far corner, on the first camp turn.
fn open_land() -> GameState {
    let mut setup = GameSetup::all_ai(0);
    setup.players.truncate(2);
    (setup.width, setup.height) = (24, 16);
    let mut s = crate::new_game(&setup);
    s.map = Map::new(24, 16, Terrain::Grassland);
    s.cities.clear();
    s.units.clear();
    s.players[0].faction = Faction::Switzerland;
    s.players[1].faction = Faction::Germany;
    for (p, at) in [(0, hex(0, 0)), (1, hex(23, 15))] {
        let c = city(&mut s, p, at, 1);
        s.cities.get_mut(&c).unwrap().is_capital = true;
    }
    s.turn = FIRST_CAMP_TURN;
    s.barbarians = Some(BarbarianState::default());
    s
}

#[test]
fn a_camp_appears_every_six_turns_until_no_tile_is_six_from_the_rest() {
    let mut s = open_land();
    let mut barb = s.barbarians.take().unwrap();
    let mut counts = Vec::new();
    for turn in FIRST_CAMP_TURN..FIRST_CAMP_TURN + 20 * CAMP_INTERVAL {
        s.turn = turn;
        let before = barb.camps.len();
        spawn_camps(&mut s, &mut barb, &mut Vec::new());
        let new = barb.camps.len() - before;
        assert!(new <= usize::from((turn - FIRST_CAMP_TURN).is_multiple_of(CAMP_INTERVAL)));
        counts.push(barb.camps.len());
    }
    // The old limit for two empires was one camp.
    assert_eq!(counts[0], 1);
    assert_eq!(counts[CAMP_INTERVAL as usize - 1], 1);
    assert_eq!(counts[CAMP_INTERVAL as usize], 2);
    assert!(*counts.last().unwrap() > 3);
    for (i, a) in barb.camps.iter().enumerate() {
        assert!(s.cities.values().all(|c| c.pos.distance(a.pos) >= 6));
        assert!(barb.camps[..i].iter().all(|b| b.pos.distance(a.pos) >= 6));
    }
    // A full map: the wave passes, and the next one is six turns later.
    let last_wave = 19 * CAMP_INTERVAL as usize;
    assert_eq!(counts[last_wave], counts[last_wave - 1]);
    assert_eq!(barb.last_camp_turn, FIRST_CAMP_TURN + 19 * CAMP_INTERVAL);
    barb.camps.clear();
    spawn_camps(&mut s, &mut barb, &mut Vec::new());
    assert!(barb.camps.is_empty());
    s.turn += 1;
    spawn_camps(&mut s, &mut barb, &mut Vec::new());
    assert_eq!(barb.camps.len(), 1);
}

#[test]
fn a_scout_that_sees_a_city_and_gets_home_launches_a_raid() {
    let mut s = peaceful();
    let city_id = city(&mut s, 0, hex(2, 2), 2);
    let camp_id = add_camp(&mut s, hex(8, 2));
    let scout = camp(&s, camp_id).unwrap().scout.unwrap();
    s.units.get_mut(&scout).unwrap().pos = hex(4, 2);
    let (s, events) = run(&s, &no_orders());
    assert!(events.iter().any(|e| matches!(e,
        Event::BarbarianScoutSpotted { city, owner: PlayerId(0), .. } if *city == city_id)));
    assert_eq!(camp(&s, camp_id).unwrap().scout_report, Some(city_id));
    // The scout walks home; the turn after it arrives the raid is launched.
    let mut s = s;
    let mut launched = None;
    for _ in 0..6 {
        let (next, events) = run(&s, &no_orders());
        if let Some(e) = events
            .iter()
            .find(|e| matches!(e, Event::BarbarianRaidLaunched { .. }))
        {
            launched = Some(e.clone());
        }
        s = next;
        if launched.is_some() {
            break;
        }
    }
    let Some(Event::BarbarianRaidLaunched {
        city,
        owner,
        direction,
        ..
    }) = launched
    else {
        panic!("raid launched")
    };
    assert_eq!((city, owner), (city_id, PlayerId(0)));
    assert_eq!(direction, "east");
    // Raiders muster one per turn in the fixed Standard pace: melee, ranged, melee.
    let mut kinds = Vec::new();
    for _ in 0..5 {
        s = run(&s, &no_orders()).0;
    }
    for id in &camp(&s, camp_id).unwrap().raiders {
        kinds.push(s.units[id].kind);
    }
    kinds.sort();
    assert_eq!(
        kinds,
        [UnitKind::Spearman, UnitKind::Spearman, UnitKind::Archer]
    );
    // The raid is visible to the city's owner only.
    let before = crate::player_view(&s, PlayerId(0));
    let raid = Event::BarbarianRaidLaunched {
        camp: camp_id,
        city: city_id,
        owner: PlayerId(0),
        direction: "east".into(),
    };
    let seen = |p: u8| {
        let v = crate::player_view(&s, PlayerId(p));
        !crate::event_visibility::visible_events(std::slice::from_ref(&raid), &v, &v).is_empty()
    };
    assert!(seen(0) && !seen(1));
    drop(before);
}

#[test]
fn killing_the_scout_before_it_gets_home_prevents_the_raid() {
    let mut s = peaceful();
    city(&mut s, 0, hex(2, 2), 2);
    let camp_id = add_camp(&mut s, hex(10, 2));
    let scout = camp(&s, camp_id).unwrap().scout.unwrap();
    s.units.get_mut(&scout).unwrap().pos = hex(4, 2);
    let (mut s, _) = run(&s, &no_orders());
    assert!(camp(&s, camp_id).unwrap().scout_report.is_some());
    let at = s.units[&scout].pos;
    let hunter = unit(&mut s, 0, UnitKind::Spearman, at.neighbors()[0]);
    s.units.get_mut(&scout).unwrap().hp = 1;
    let (mut s, _) = run(
        &s,
        &orders(
            0,
            vec![Order::MoveUnit {
                unit: hunter,
                to: at,
            }],
        ),
    );
    assert!(!s.units.contains_key(&scout), "the scout died");
    // The camp sends a replacement scout at once: it must not inherit the dead scout's report.
    let turn = s.turn;
    let c = s
        .barbarians
        .as_mut()
        .unwrap()
        .camps
        .iter_mut()
        .find(|c| c.id == camp_id)
        .unwrap();
    c.next_spawn_turn = turn;
    for _ in 0..6 {
        let (next, events) = run(&s, &no_orders());
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::BarbarianRaidLaunched { .. }))
        );
        s = next;
    }
    let c = camp(&s, camp_id).unwrap();
    assert!(c.raid.is_none());
    assert!(
        c.scout.is_some_and(|id| id != scout),
        "a replacement scout spawned"
    );
}

#[test]
fn entering_an_undefended_camp_clears_it_for_standard_gold() {
    let mut s = peaceful();
    let camp_id = add_camp(&mut s, hex(6, 5));
    let guard = camp(&s, camp_id).unwrap().guard.unwrap();
    let scout = camp(&s, camp_id).unwrap().scout.unwrap();
    s.units.remove(&guard);
    s.units.remove(&scout);
    let spearman = unit(&mut s, 1, UnitKind::Spearman, hex(4, 5));
    let gold = s.players[1].gold;
    let (next, events) = run(
        &s,
        &orders(
            1,
            vec![Order::MoveUnit {
                unit: spearman,
                to: hex(6, 5),
            }],
        ),
    );
    assert!(camp(&next, camp_id).is_none());
    let reward = CAMP_CLEAR_GOLD;
    assert_eq!(reward, 50);
    assert!(events.contains(&Event::BarbarianCampCleared {
        camp: camp_id,
        at: hex(6, 5),
        by: PlayerId(1),
        unit: Some(spearman),
        gold: reward,
        bombed: false,
        food: None,
    }));
    let paid: i32 = events
        .iter()
        .filter_map(|e| match e {
            Event::BarbarianCampCleared { gold, .. } => Some(*gold),
            _ => None,
        })
        .sum();
    assert_eq!(paid, reward);
    assert!(next.players[1].gold >= gold, "the reward is paid");
    // The clearing team sees the report; the other team cannot see the tile.
    let view = crate::player_view(&next, PlayerId(1));
    assert!(
        view.barbarian_camps.is_empty(),
        "a cleared camp is forgotten"
    );
}

/// Rules 94: a Musketman sent at a camp's guard that an Arquebusier's shot killed first. The
/// attack becomes a move onto the empty tile, which clears the camp.
/// Rules 144: the Inca use no Gold, so a camp's reward comes as the same amount of Food in their
/// city nearest the camp, not "+0 Gold".
#[test]
fn the_inca_clear_a_camp_for_food_in_their_nearest_city() {
    let mut s = peaceful();
    s.players[1].faction = Faction::Inca;
    let camp_id = add_camp(&mut s, hex(6, 5));
    let guard = camp(&s, camp_id).unwrap().guard.unwrap();
    let scout = camp(&s, camp_id).unwrap().scout.unwrap();
    s.units.remove(&guard);
    s.units.remove(&scout);
    let near = city(&mut s, 1, hex(9, 5), 4);
    let spearman = unit(&mut s, 1, UnitKind::Spearman, hex(4, 5));
    let gold = s.players[1].gold;
    let stored = s.cities[&near].food_stored;
    let (next, events) = run(
        &s,
        &orders(
            1,
            vec![Order::MoveUnit {
                unit: spearman,
                to: hex(6, 5),
            }],
        ),
    );
    assert!(camp(&next, camp_id).is_none());
    assert!(events.contains(&Event::BarbarianCampCleared {
        camp: camp_id,
        at: hex(6, 5),
        by: PlayerId(1),
        unit: Some(spearman),
        gold: 0,
        bombed: false,
        food: Some(crate::events::FoodReward {
            city: Some(near),
            food: CAMP_CLEAR_GOLD,
        }),
    }));
    assert_eq!(next.players[1].gold, gold, "no Gold for the Inca");
    let c = &next.cities[&near];
    assert!(
        c.population > 4 || c.food_stored >= stored + CAMP_CLEAR_GOLD,
        "the Food is in the nearest city's store: {c:?}"
    );
}

#[test]
fn an_attack_whose_guard_a_shot_killed_still_clears_the_camp() {
    let mut s = peaceful();
    let at = hex(6, 5);
    let camp_id = add_camp(&mut s, at);
    let guard = camp(&s, camp_id).unwrap().guard.unwrap();
    let scout = camp(&s, camp_id).unwrap().scout.unwrap();
    s.units.remove(&scout);
    s.units.get_mut(&guard).unwrap().hp = 1;
    let archer = unit(&mut s, 1, UnitKind::Archer, hex(6, 3));
    let spearman = unit(&mut s, 1, UnitKind::Spearman, hex(5, 5));
    let (next, events) = run(
        &s,
        &orders(
            1,
            vec![
                Order::RangedAttack {
                    unit: archer,
                    target: at,
                },
                Order::MoveUnit {
                    unit: spearman,
                    to: at,
                },
            ],
        ),
    );
    assert!(
        !next.units.contains_key(&guard),
        "the shot killed the guard"
    );
    assert_eq!(next.units[&spearman].pos, at, "{events:#?}");
    assert!(camp(&next, camp_id).is_none());
    assert!(events.iter().any(|e| matches!(e,
        Event::BarbarianCampCleared { unit: Some(u), .. } if *u == spearman)));
}

#[test]
fn a_guarded_camp_must_be_fought_for() {
    let mut s = peaceful();
    let camp_id = add_camp(&mut s, hex(6, 5));
    let spearman = unit(&mut s, 1, UnitKind::Spearman, hex(5, 5));
    let (next, events) = run(
        &s,
        &orders(
            1,
            vec![Order::MoveUnit {
                unit: spearman,
                to: hex(6, 5),
            }],
        ),
    );
    assert!(events.iter().any(|e| matches!(e, Event::Battle { .. })));
    assert!(
        camp(&next, camp_id).is_some(),
        "the guard survived one attack"
    );
    assert_ne!(next.units[&spearman].pos, hex(6, 5));
}

#[test]
fn borders_growing_over_a_camp_disperse_it_without_gold() {
    let mut s = peaceful();
    let camp_id = add_camp(&mut s, hex(6, 5));
    s.map.get_mut(hex(6, 5)).unwrap().owner = Some(PlayerId(0));
    let gold = s.players[0].gold;
    let (next, events) = run(&s, &no_orders());
    assert!(camp(&next, camp_id).is_none());
    assert!(events.iter().any(|e| matches!(
        e,
        Event::BarbarianCampCleared {
            by: PlayerId(0),
            unit: None,
            gold: 0,
            ..
        }
    )));
    assert!(next.players[0].gold <= gold + 20, "no clearing reward");
}

/// A raid on `city` by a fresh camp at `camp_at`, with one raider at `raider_at`.
fn raid_on(
    s: &mut GameState,
    city: CityId,
    camp_at: Hex,
    kind: UnitKind,
    raider_at: Hex,
) -> (u32, UnitId) {
    let camp_id = add_camp(s, camp_at);
    let raider = spawn(s, kind, raider_at);
    let mut barb = s.barbarians.take().unwrap();
    barb.camps[0].raiders.push(raider);
    barb.camps[0].raid = Some(Raid {
        city,
        to_spawn: 0,
        next_spawn_turn: 0,
        until_turn: 100,
        foe: None,
        paused: 0,
    });
    s.barbarians = Some(barb);
    (camp_id, raider)
}

/// An improved tile owned by `city`.
fn improved(s: &mut GameState, city: CityId, h: Hex, kind: ImprovementKind) {
    let owner = s.cities[&city].owner;
    let t = s.map.get_mut(h).unwrap();
    t.owner = Some(owner);
    t.city = Some(city);
    t.terrain_improvement = Some(kind);
    t.improved = true;
}

#[test]
fn raiders_burn_a_fallen_city_and_carry_the_gold_home() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 3);
    {
        let c = s.cities.get_mut(&c).unwrap();
        c.hp = 0;
        c.is_capital = false;
        c.original_capital = false;
    }
    let (camp_id, raider) = raid_on(&mut s, c, hex(10, 8), UnitKind::Spearman, hex(6, 5));
    let (next, events) = run(&s, &no_orders());
    assert!(!next.cities.contains_key(&c), "the city burns");
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityRazed { city, by, sack_gold: Some(g), .. }
            if *city == c && by.is_barbarian() && *g == 3 * BURN_GOLD_PER_POP
    )));
    let camp = camp(&next, camp_id).unwrap();
    assert!(camp.raid.is_none(), "the raid ends with its prize");
    assert!(next.units.contains_key(&raider));
    // The plunder bought what it could at the end of the turn.
    let price = data::unit_stats(UnitKind::Spearman).cost;
    assert_eq!(
        camp.plunder + price * (camp.raiders.len() as i32 - 1),
        3 * BURN_GOLD_PER_POP
    );
}

#[test]
fn raiders_loot_a_fallen_capital_and_leave_it_standing() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 3);
    s.cities.get_mut(&c).unwrap().is_capital = true;
    s.cities.get_mut(&c).unwrap().hp = 0;
    let (camp_id, raider) = raid_on(&mut s, c, hex(10, 8), UnitKind::Spearman, hex(6, 5));
    let gold = s.players[0].gold;
    let (next, events) = run(&s, &no_orders());
    assert_eq!(
        next.cities[&c].owner,
        PlayerId(0),
        "a capital is never burned"
    );
    assert_eq!(next.cities[&c].population, 2);
    assert_ne!(
        next.units[&raider].pos,
        hex(5, 5),
        "the raider stays outside"
    );
    assert!(events.iter().any(|e| matches!(
        e,
        Event::CityLooted { city, gold: g, population_lost: 1, .. }
            if *city == c && *g == 3 * LOOT_GOLD_PER_POP
    )));
    assert!(next.players[0].gold <= gold - 3 * LOOT_GOLD_PER_POP + 20);
    let b = next.barbarians.as_ref().unwrap();
    assert_eq!(b.looted.get(&c), Some(&(s.turn + LOOT_RESPITE)));
    assert!(camp(&next, camp_id).unwrap().raid.is_none());
    // While the respite lasts, the camp's raids leave it alone.
    let mut t = next.clone();
    t.barbarians.as_mut().unwrap().camps[0].raid = Some(Raid {
        city: c,
        to_spawn: 0,
        next_spawn_turn: 0,
        until_turn: 100,
        foe: None,
        paused: 0,
    });
    let (after, _) = run(&t, &no_orders());
    assert_eq!(after.cities[&c].population, 2);
}

#[test]
fn raiders_attack_an_unwalled_city_but_bleed_a_walled_one_from_outside_its_fire() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 2);
    let (_, raider) = raid_on(&mut s, c, hex(10, 8), UnitKind::Spearman, hex(6, 5));
    let sight = all_seen(&s);
    let plan = |s: &GameState| {
        let r = Raider {
            scene: &Scene::new(s, &sight, &BTreeSet::new()),
            id: raider,
            home: Some(hex(10, 8)),
            raid: Some(c),
            gathering: false,
            crowded: false,
            desperate: false,
        };
        super::raider_plan(s, &r, &mut BTreeSet::new())
    };
    s.cities.get_mut(&c).unwrap().hp = 40;
    assert_eq!(plan(&s), Act::Goto(hex(5, 5)), "no Walls: strike the city");
    // Walls fire within two tiles: the raider walks to an improvement beyond them.
    s.cities
        .get_mut(&c)
        .unwrap()
        .buildings
        .insert(BuildingKind::Walls);
    s.cities.get_mut(&c).unwrap().walls_level = 1;
    improved(&mut s, c, hex(4, 5), ImprovementKind::Mine);
    improved(&mut s, c, hex(2, 5), ImprovementKind::Mine);
    assert!(in_fire(&s, hex(4, 5)));
    assert!(!in_fire(&s, hex(2, 5)));
    assert_eq!(plan(&s), Act::Goto(hex(2, 5)));
    // Standing on a Mine inside the fire, it doesn't stop to pillage; on one outside, it does.
    s.units.get_mut(&raider).unwrap().pos = hex(4, 5);
    assert_ne!(plan(&s), Act::Pillage);
    s.units.get_mut(&raider).unwrap().pos = hex(2, 5);
    assert_eq!(plan(&s), Act::Pillage);
    // With nothing left to take, it waits just outside the Walls' reach.
    s.map.get_mut(hex(2, 5)).unwrap().pillaged = true;
    s.map.get_mut(hex(4, 5)).unwrap().pillaged = true;
    s.units.get_mut(&raider).unwrap().pos = hex(9, 5);
    match plan(&s) {
        Act::Goto(h) => assert_eq!(h.distance(hex(5, 5)), CITY_FIRE_RANGE + 1),
        other => panic!("expected a prowl outside the Walls, got {other:?}"),
    }
}

#[test]
fn a_ranged_raider_closes_in_until_barbarians_can_see_the_city() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 2);
    let (_, raider) = raid_on(&mut s, c, hex(10, 8), UnitKind::RocketArtillery, hex(8, 5));
    assert_eq!(hex(8, 5).distance(hex(5, 5)), 3);
    let mut sight = BitSet::new(s.map.tiles.len());
    let plan = |sight: &BitSet| {
        let r = Raider {
            scene: &Scene::new(&s, sight, &BTreeSet::new()),
            id: raider,
            home: Some(hex(10, 8)),
            raid: Some(c),
            gathering: false,
            crowded: false,
            desperate: false,
        };
        super::raider_plan(&s, &r, &mut BTreeSet::new())
    };
    // Unseen at range 3: no shot that the turn would reject; it closes to the prowl distance.
    match plan(&sight) {
        Act::Goto(h) => assert_eq!(h.distance(hex(5, 5)), RAID_PROWL),
        other => panic!("expected a move toward the city, got {other:?}"),
    }
    // Once barbarians see the city, it shoots from where it stands.
    sight.set(s.map.index(hex(5, 5)).unwrap());
    assert_eq!(plan(&sight), Act::Shoot(hex(5, 5)));
}

#[test]
fn pillage_pays_the_camp_and_a_hurt_raider_falls_back_home() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 2);
    s.cities
        .get_mut(&c)
        .unwrap()
        .buildings
        .insert(BuildingKind::Walls);
    s.cities.get_mut(&c).unwrap().walls_level = 1;
    improved(&mut s, c, hex(2, 5), ImprovementKind::Mine);
    let (camp_id, raider) = raid_on(&mut s, c, hex(9, 2), UnitKind::Spearman, hex(2, 5));
    let (next, events) = run(&s, &no_orders());
    assert!(next.map.get(hex(2, 5)).unwrap().pillaged);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::TilePillaged { raider: r, gold, .. }
            if r.is_barbarian() && *gold == crate::improvements::PILLAGE_GOLD_PER_ERA
    )));
    assert_eq!(
        camp(&next, camp_id).unwrap().plunder,
        crate::improvements::PILLAGE_GOLD_PER_ERA
    );
    // Hurt, it heads for its camp (a Farm underfoot would heal it instead).
    let mut t = next.clone();
    t.units.get_mut(&raider).unwrap().hp = RETREAT_HP - 1;
    let sight = BitSet::new(t.map.tiles.len());
    let r = Raider {
        scene: &Scene::new(&t, &sight, &BTreeSet::new()),
        id: raider,
        home: Some(hex(9, 2)),
        raid: Some(c),
        gathering: false,
        crowded: false,
        desperate: false,
    };
    match super::raider_plan(&t, &r, &mut BTreeSet::new()) {
        Act::Goto(h) => assert_eq!(h.distance(hex(9, 2)), 1),
        other => panic!("expected a retreat, got {other:?}"),
    }
    improved(&mut t, c, hex(2, 5), ImprovementKind::Farm);
    t.map.get_mut(hex(2, 5)).unwrap().pillaged = false;
    let r = Raider {
        scene: &Scene::new(&t, &sight, &BTreeSet::new()),
        id: raider,
        home: Some(hex(9, 2)),
        raid: Some(c),
        gathering: false,
        crowded: false,
        desperate: false,
    };
    assert_eq!(
        super::raider_plan(&t, &r, &mut BTreeSet::new()),
        Act::Pillage
    );
}

#[test]
fn scout_pillage_is_not_ordered_for_a_wounded_orphan() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 2);
    let farm = hex(2, 5);
    improved(&mut s, c, farm, ImprovementKind::Farm);
    let orphan = spawn(&mut s, UnitKind::Scout, farm);
    s.units.get_mut(&orphan).unwrap().hp = RETREAT_HP - 1;

    let (next, events) = run(&s, &no_orders());
    assert!(!next.map.get(farm).unwrap().pillaged);
    assert!(!events.iter().any(|event| matches!(
        event,
        Event::OrderFailed { player, .. } if player.is_barbarian()
    )));

    s.units.get_mut(&orphan).unwrap().kind = UnitKind::Spearman;
    let (next, _) = run(&s, &no_orders());
    assert!(next.map.get(farm).unwrap().pillaged);
    assert!(next.units[&orphan].hp > RETREAT_HP - 1);
}

#[test]
fn scout_pillage_is_not_planned_on_a_healthy_raid() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 2);
    let city = s.cities.get_mut(&c).unwrap();
    city.buildings.insert(BuildingKind::Walls);
    city.walls_level = 1;
    let mine = hex(1, 5);
    improved(&mut s, c, mine, ImprovementKind::Mine);
    let raider = spawn(&mut s, UnitKind::Scout, hex(9, 5));
    let sight = all_seen(&s);
    let plan = |s: &GameState| {
        let r = Raider {
            scene: &Scene::new(s, &sight, &BTreeSet::new()),
            id: raider,
            home: None,
            raid: Some(c),
            gathering: false,
            crowded: false,
            desperate: false,
        };
        super::raider_plan(s, &r, &mut BTreeSet::new())
    };

    assert_ne!(plan(&s), Act::Goto(mine));
    s.units.get_mut(&raider).unwrap().pos = mine;
    assert_ne!(plan(&s), Act::Pillage);

    s.units.get_mut(&raider).unwrap().kind = UnitKind::Spearman;
    assert_eq!(plan(&s), Act::Pillage);
    s.units.get_mut(&raider).unwrap().pos = hex(9, 5);
    assert_eq!(plan(&s), Act::Goto(mine));
}

#[test]
fn plunder_buys_raiders_up_to_the_army_cap() {
    let mut s = peaceful();
    let camp_id = add_camp(&mut s, hex(8, 5));
    let price = data::unit_stats(UnitKind::Spearman).cost;
    s.barbarians.as_mut().unwrap().camps[0].plunder = price * 10;
    let (next, _) = run(&s, &no_orders());
    let camp = camp(&next, camp_id).unwrap();
    assert_eq!(camp.raiders.len(), MAX_ARMY);
    assert_eq!(camp.plunder, price * (10 - MAX_ARMY as i32));
    assert!(
        camp.raiders
            .iter()
            .any(|id| next.units[id].kind == UnitKind::Archer),
        "one ranged unit in the army"
    );
}

#[test]
fn barbarians_never_pillage_the_celts() {
    let mut s = peaceful();
    s.players[0].faction = Faction::Celts;
    let c = city(&mut s, 0, hex(5, 5), 2);
    improved(&mut s, c, hex(4, 5), ImprovementKind::Mine);
    assert!(!pillageable(&s, hex(4, 5)));
    let b = spawn(&mut s, UnitKind::Spearman, hex(4, 5));
    assert!(crate::rules::units::pillage_blocker(&s, PlayerId::BARBARIAN, &s.units[&b]).is_some());
}

#[test]
fn a_raider_does_not_choose_its_own_guard_as_a_prowl_destination() {
    let mut s = peaceful();
    let target = city(&mut s, 0, hex(5, 5), 1);
    let camp_id = add_camp(&mut s, hex(7, 5));
    let guard = camp(&s, camp_id).unwrap().guard.unwrap();
    let raider = spawn(&mut s, UnitKind::Spearman, hex(8, 5));
    let c = &mut s.barbarians.as_mut().unwrap().camps[0];
    c.raiders.push(raider);
    c.raid = Some(Raid {
        city: target,
        to_spawn: 0,
        next_spawn_turn: 0,
        until_turn: 100,
        foe: None,
        paused: 0,
    });
    let sight = BitSet::new(s.map.tiles.len());
    let (destination, shot) = raider_plan(
        &s,
        &sight,
        raider,
        Some(hex(7, 5)),
        Some(target),
        &mut BTreeSet::new(),
    );
    assert_eq!(shot, None);
    assert!(destination.is_some());
    assert_ne!(destination, Some(s.units[&guard].pos));
    let (next, events) = run(&s, &no_orders());
    assert_ne!(next.units[&raider].pos, hex(8, 5));
    assert!(!events.iter().any(
        |event| matches!(event, Event::MoveBlocked { unit, reason, .. }
        if *unit == raider && reason.contains("blocked by Barbarians"))
    ));
}

fn barbarians_goto(s: &mut GameState, id: UnitId, to: Hex) {
    s.units.get_mut(&id).unwrap().goto = Some(to);
}

#[test]
fn raiders_capture_lone_settlers_and_clearing_the_camp_frees_them() {
    let mut s = peaceful();
    let camp_id = add_camp(&mut s, hex(8, 5));
    let raider = spawn(&mut s, UnitKind::Spearman, hex(5, 5));
    s.barbarians.as_mut().unwrap().camps[0].raiders.push(raider);
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(4, 5));
    let (mut s, events) = run(&s, &no_orders());
    assert!(events.iter().any(|e| matches!(
        e,
        Event::SettlerCaptured {
            from: PlayerId(0),
            to: PlayerId::BARBARIAN,
            ..
        }
    )));
    assert!(s.units[&settler].owner.is_barbarian());
    // The captive walks to the camp.
    for _ in 0..6 {
        s = run(&s, &no_orders()).0;
    }
    assert_eq!(s.units[&settler].pos, hex(8, 5));
    // Clear the camp: the guard is gone and a Spearman walks in, freeing the captive.
    if let Some(g) = camp(&s, camp_id).unwrap().guard {
        s.units.remove(&g);
    }
    for id in camp(&s, camp_id).unwrap().raiders.clone() {
        s.units.remove(&id);
    }
    let rescuer = unit(&mut s, 1, UnitKind::Spearman, hex(7, 5));
    let (next, events) = run(
        &s,
        &orders(
            1,
            vec![Order::MoveUnit {
                unit: rescuer,
                to: hex(8, 5),
            }],
        ),
    );
    assert!(camp(&next, camp_id).is_none());
    assert_eq!(next.units[&settler].owner, PlayerId(1));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::SettlerCaptured {
            from: PlayerId::BARBARIAN,
            to: PlayerId(1),
            ..
        }
    )));
}

#[test]
fn camps_show_only_where_seen_and_are_remembered_until_seen_gone() {
    let mut s = peaceful();
    let camp_id = add_camp(&mut s, hex(9, 5));
    crate::visibility::update_explored(&mut s);
    assert!(
        crate::player_view(&s, PlayerId(0))
            .barbarian_camps
            .is_empty()
    );
    let scout = unit(&mut s, 0, UnitKind::Scout, hex(7, 5));
    let before = s.clone();
    crate::visibility::update_explored(&mut s);
    let view = crate::player_view(&s, PlayerId(0));
    assert_eq!(
        view.barbarian_camps,
        [crate::view::BarbarianCampView {
            pos: hex(9, 5),
            visible: true
        }]
    );
    assert!(
        crate::player_view(&s, PlayerId(1))
            .barbarian_camps
            .is_empty()
    );
    let mut events = Vec::new();
    end_of_turn(&before, &mut s, &mut events);
    assert!(events.contains(&Event::BarbarianCampDiscovered {
        camp: camp_id,
        team: TeamId(0),
        at: hex(9, 5),
    }));
    // Walk away: remembered, not visible.
    s.units.get_mut(&scout).unwrap().pos = hex(1, 1);
    crate::visibility::update_explored(&mut s);
    let view = crate::player_view(&s, PlayerId(0));
    assert_eq!(view.barbarian_camps.len(), 1);
    assert!(!view.barbarian_camps[0].visible);
    // Gone while unseen: still remembered. Seen gone: forgotten.
    s.barbarians.as_mut().unwrap().camps.clear();
    crate::visibility::update_explored(&mut s);
    assert_eq!(crate::player_view(&s, PlayerId(0)).barbarian_camps.len(), 1);
    s.units.get_mut(&scout).unwrap().pos = hex(7, 5);
    crate::visibility::update_explored(&mut s);
    assert!(
        crate::player_view(&s, PlayerId(0))
            .barbarian_camps
            .is_empty()
    );
}

#[test]
fn barbarians_heal_only_at_their_camp_and_never_explore_ruins() {
    let mut s = peaceful();
    let id = add_camp(&mut s, hex(6, 5));
    let guard = camp(&s, id).unwrap().guard.unwrap();
    s.units.get_mut(&guard).unwrap().hp = 40;
    s.map.get_mut(hex(3, 3)).unwrap().ruin = true;
    let roamer = spawn(&mut s, UnitKind::Spearman, hex(3, 4));
    s.barbarians.as_mut().unwrap().camps[0].raiders.push(roamer);
    s.units.get_mut(&roamer).unwrap().hp = 40;
    barbarians_goto(&mut s, roamer, hex(3, 3));
    let mut events = Vec::new();
    crate::rules::movement::resolve_movement(&mut s, &mut events);
    assert!(
        s.map.get(hex(3, 3)).unwrap().ruin,
        "barbarians leave ruins alone"
    );
    s.units.get_mut(&roamer).unwrap().acted = false;
    crate::rules::units::heal_and_fortify(&mut s);
    assert_eq!(
        s.units[&guard].hp,
        40 + data::HEAL_FIELD,
        "heals at its camp"
    );
    assert_eq!(s.units[&roamer].hp, 40, "no healing away from the camp");
}

#[test]
fn units_by_era_follow_half_the_living_empires() {
    let mut s = peaceful();
    assert_eq!(unit_kinds(&s), (UnitKind::Spearman, UnitKind::Archer));
    s.players[0].techs.insert(TechId::Feudalism);
    assert_eq!(
        unit_kinds(&s).0,
        UnitKind::Pikeman,
        "one of two empires is half"
    );
    s.players[1].alive = false;
    s.players[0].techs.insert(TechId::Machinery);
    assert_eq!(unit_kinds(&s), (UnitKind::Pikeman, UnitKind::Crossbowman));

    let melee = [
        UnitKind::Pikeman,
        UnitKind::Musketman,
        UnitKind::Rifleman,
        UnitKind::TrenchInfantry,
        UnitKind::Infantry,
        UnitKind::MechanisedInfantry,
    ];
    let ranged = [
        UnitKind::Crossbowman,
        UnitKind::Arquebusier,
        UnitKind::FieldCannon,
        UnitKind::Howitzer,
        UnitKind::Artillery,
        UnitKind::RocketArtillery,
    ];
    for (line, base) in [
        (&melee[..], UnitKind::Spearman),
        (&ranged[..], UnitKind::Archer),
    ] {
        for kind in line {
            let tech = data::design_stats(*kind).requires.expect("unit unlock");
            let mut s = peaceful();
            assert_eq!(
                if base == UnitKind::Spearman {
                    unit_kinds(&s).0
                } else {
                    unit_kinds(&s).1
                },
                base
            );
            s.players[0].techs.insert(tech);
            let selected = if base == UnitKind::Spearman {
                unit_kinds(&s).0
            } else {
                unit_kinds(&s).1
            };
            assert_eq!(selected, *kind, "one of two living empires knows {tech:?}");
            s.players[0].techs.clear();
            s.players[1].techs.insert(tech);
            let selected = if base == UnitKind::Spearman {
                unit_kinds(&s).0
            } else {
                unit_kinds(&s).1
            };
            assert_eq!(selected, *kind, "the other living empire knows {tech:?}");
        }
    }

    let mut s = peaceful();
    for kind in [
        UnitKind::Phalangite,
        UnitKind::CompositeArcher,
        UnitKind::HunterKiller,
        UnitKind::CombatDrone,
    ] {
        s.players[0]
            .techs
            .insert(data::design_stats(kind).requires.expect("unit unlock"));
    }
    assert_eq!(unit_kinds(&s), (UnitKind::Spearman, UnitKind::Archer));
    for kind in [UnitKind::MechanisedInfantry, UnitKind::RocketArtillery] {
        s.players[0]
            .techs
            .insert(data::design_stats(kind).requires.expect("unit unlock"));
    }
    assert_eq!(
        unit_kinds(&s),
        (UnitKind::MechanisedInfantry, UnitKind::RocketArtillery)
    );
}

#[test]
fn modern_camps_and_raids_spawn_the_selected_kinds() {
    let mut s = peaceful();
    for kind in [UnitKind::MechanisedInfantry, UnitKind::RocketArtillery] {
        s.players[0]
            .techs
            .insert(data::design_stats(kind).requires.expect("unit unlock"));
    }
    let city = s.cities.values().next().unwrap().id;
    raise_rite_camp(&mut s, PlayerId(0), hex(4, 4), &mut Vec::new());
    let mut barb = s.barbarians.take().unwrap();
    let guard = barb.camps[0].guard.unwrap();
    assert_eq!(s.units[&guard].kind, UnitKind::MechanisedInfantry);
    assert_eq!(data::unit_stats(s.units[&guard].kind).moves, 3);
    assert!(data::built_in_siege(s.units[&guard].kind));
    assert!(data::built_in_siege(UnitKind::RocketArtillery));
    barb.camps[0].raid = Some(Raid {
        city,
        to_spawn: 2,
        next_spawn_turn: s.turn,
        until_turn: s.turn + RAID_TURNS,
        foe: None,
        paused: 0,
    });
    muster(&mut s, &mut barb, &mut Vec::new());
    let ranged = barb.camps[0].raiders[0];
    assert_eq!(s.units[&ranged].kind, UnitKind::RocketArtillery);
    s.turn += RAID_SPAWN_INTERVAL;
    muster(&mut s, &mut barb, &mut Vec::new());
    let melee = barb.camps[0].raiders[1];
    assert_eq!(s.units[&melee].kind, UnitKind::MechanisedInfantry);
}

#[test]
fn xp_from_barbarians_halves_after_the_first_promotion() {
    assert_eq!(cap_barbarian_xp(0, 6, 30), 6);
    assert_eq!(cap_barbarian_xp(28, 6, 30), 4);
    assert_eq!(cap_barbarian_xp(30, 6, 30), 3);
    assert_eq!(cap_barbarian_xp(45, 5, 30), 2);
    assert_eq!(cap_barbarian_xp(45, 1, 30), 1);
    assert_eq!(cap_barbarian_xp(45, 0, 30), 0);
}

#[test]
fn raid_directions_name_the_compass_point_toward_the_camp() {
    let c = hex(10, 10);
    assert_eq!(direction(c, hex(14, 10)), "east");
    assert_eq!(direction(c, hex(6, 10)), "west");
    assert_eq!(direction(c, hex(10, 4)), "north");
    assert_eq!(direction(c, hex(10, 16)), "south");
    assert_eq!(direction(c, hex(14, 6)), "north-east");
    assert_eq!(direction(c, hex(6, 14)), "south-west");
}

#[test]
fn full_games_with_barbarians_are_deterministic_and_keep_invariants() {
    let setup = GameSetup::all_ai(21);
    let play = || {
        let mut s = crate::new_game(&setup);
        let mut hashes = Vec::new();
        let mut spawned = 0;
        for _ in 0..45 {
            let (next, events) = run(&s, &no_orders());
            spawned += events
                .iter()
                .filter(|e| matches!(e, Event::BarbarianCampSpawned { .. }))
                .count();
            let mut seen = BTreeSet::new();
            for u in next.units.values() {
                assert!(
                    seen.insert((u.pos, is_military(u.kind))),
                    "stacked {:?}",
                    u.pos
                );
                for v in next.units_at(u.pos) {
                    assert!(
                        !hostile(&next, u.owner, v.owner),
                        "enemies share {:?}",
                        u.pos
                    );
                }
            }
            assert!(next.cities.values().all(|c| !c.owner.is_barbarian()));
            hashes.push(next.hash());
            s = next;
        }
        (hashes, spawned, s)
    };
    let (a, spawned, end) = play();
    let (b, _, _) = play();
    assert_eq!(a, b);
    assert!(spawned > 0);
    assert!(!barbarian_units(&end).is_empty());
    let json = serde_json::to_string(&end).unwrap();
    let back: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(back, end);
}

#[test]
fn fighting_barbarians_earns_half_xp_after_the_first_promotion() {
    let first = crate::rules::promotion::threshold(BARBARIAN_XP_MAX_LEVEL).unwrap();
    let mut gains = Vec::new();
    for xp_before in [0, first] {
        let mut s = peaceful();
        add_camp(&mut s, hex(10, 2));
        let spearman = unit(&mut s, 0, UnitKind::Spearman, hex(4, 5));
        s.units.get_mut(&spearman).unwrap().xp = xp_before;
        let raider = spawn(&mut s, UnitKind::Spearman, hex(5, 5));
        s.units.get_mut(&raider).unwrap().hp = 30;
        let (next, events) = run(
            &s,
            &orders(
                0,
                vec![Order::MoveUnit {
                    unit: spearman,
                    to: hex(5, 5),
                }],
            ),
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Battle { attacker, .. } if *attacker == spearman))
        );
        let gain = next.units[&spearman].xp - xp_before;
        assert!(
            gain > 0,
            "expected positive XP gain at xp_before={xp_before}"
        );
        gains.push(gain);
        assert!(
            next.units
                .values()
                .filter(|u| u.owner.is_barbarian())
                .all(|u| u.xp == 0)
        );
    }
    assert_eq!(
        gains[1],
        (gains[0] / 2).max(1),
        "post-promotion barbarian XP should be halved: before={} after={}",
        gains[0],
        gains[1]
    );
}

/// `peaceful()` with player 0 as the Celts.
fn celtic() -> GameState {
    let mut s = peaceful();
    s.players[0].faction = Faction::Celts;
    s
}

#[test]
fn raiders_leave_a_celtic_settler_alone_but_the_rule_is_the_celtic_empire_only() {
    for (faction, captured) in [(Faction::Celts, false), (Faction::Switzerland, true)] {
        let mut s = peaceful();
        s.players[0].faction = faction;
        add_camp(&mut s, hex(8, 5));
        let raider = spawn(&mut s, UnitKind::Spearman, hex(5, 5));
        s.barbarians.as_mut().unwrap().camps[0].raiders.push(raider);
        let settler = unit(&mut s, 0, UnitKind::Settler, hex(4, 5));
        let (next, events) = run(&s, &no_orders());
        assert_eq!(
            next.units[&settler].owner.is_barbarian(),
            captured,
            "{faction:?}"
        );
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, Event::SettlerCaptured { .. })),
            captured
        );
    }
}

#[test]
fn barbarian_units_never_step_onto_or_shoot_celtic_units() {
    let mut s = celtic();
    add_camp(&mut s, hex(9, 8));
    let raider = spawn(&mut s, UnitKind::Spearman, hex(5, 5));
    let ranger = spawn(&mut s, UnitKind::Archer, hex(5, 3));
    let spearman = unit(&mut s, 0, UnitKind::Spearman, hex(6, 5));
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(5, 2));
    let mut sight = BitSet::new(s.map.tiles.len());
    for h in [hex(6, 5), hex(5, 2)] {
        sight.set(s.map.index(h).unwrap());
    }
    let (goto, shot) = raider_plan(&s, &sight, raider, None, None, &mut BTreeSet::new());
    assert_eq!(shot, None);
    assert!(
        goto.is_none_or(|g| g != hex(6, 5)),
        "no attack on the soldier"
    );
    assert_eq!(
        raider_plan(&s, &sight, ranger, None, None, &mut BTreeSet::new()).1,
        None,
        "no shot at a Celtic unit in reach"
    );
    // A forced step into the Celtic unit's tile is blocked, with no fight.
    let mut t = s.clone();
    barbarians_goto(&mut t, raider, hex(6, 5));
    let mut events = Vec::new();
    crate::rules::movement::resolve_movement(&mut t, &mut events);
    assert_eq!(t.units[&raider].pos, hex(5, 5));
    assert!(t.units.contains_key(&spearman) && t.units.contains_key(&archer));
    assert!(!events.iter().any(|e| matches!(e, Event::Battle { .. })));
    // A Celtic unit stepping onto the tile a barbarian also steps onto is no meeting either:
    // the barbarian stays put.
    let mut t = s.clone();
    barbarians_goto(&mut t, raider, hex(6, 4));
    t.units.get_mut(&spearman).unwrap().goto = Some(hex(6, 4));
    let mut events = Vec::new();
    crate::rules::movement::resolve_movement(&mut t, &mut events);
    assert!(!events.iter().any(|e| matches!(e, Event::Battle { .. })));
    assert_eq!(t.units[&raider].pos, hex(5, 5));
    assert_eq!(t.units[&spearman].pos, hex(6, 4));
}

#[test]
fn scouts_report_no_celtic_city_and_raids_never_target_one() {
    let mut s = celtic();
    city(&mut s, 0, hex(2, 2), 2);
    let camp_id = add_camp(&mut s, hex(8, 2));
    let scout = camp(&s, camp_id).unwrap().scout.unwrap();
    s.units.get_mut(&scout).unwrap().pos = hex(4, 2);
    let (mut s, events) = run(&s, &no_orders());
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::BarbarianScoutSpotted { .. }))
    );
    for _ in 0..10 {
        let (next, events) = run(&s, &no_orders());
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::BarbarianRaidLaunched { .. }))
        );
        s = next;
    }
    assert!(camp(&s, camp_id).unwrap().raid.is_none());
}

#[test]
fn the_celts_still_fight_camps_and_collect_the_gold() {
    let mut s = celtic();
    let camp_id = add_camp(&mut s, hex(6, 5));
    let guard = camp(&s, camp_id).unwrap().guard.unwrap();
    let spearman = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let go = orders(
        0,
        vec![Order::MoveUnit {
            unit: spearman,
            to: hex(6, 5),
        }],
    );
    // The Celts attack the guard (the rule is one-sided).
    let (_, events) = run(&s, &go);
    assert!(events.iter().any(|e| matches!(e, Event::Battle { .. })));
    // An undefended natural camp pays the usual Gold to the Celts.
    s.units.remove(&guard);
    if let Some(sc) = camp(&s, camp_id).unwrap().scout {
        s.units.remove(&sc);
    }
    let (next, events) = run(&s, &go);
    assert!(camp(&next, camp_id).is_none());
    assert!(events.contains(&Event::BarbarianCampCleared {
        camp: camp_id,
        at: hex(6, 5),
        by: PlayerId(0),
        unit: Some(spearman),
        gold: CAMP_CLEAR_GOLD,
        bombed: false,
        food: None,
    }));
}

/// `peaceful()` with player 0 as `faction` and a walled city of theirs at (5, 5).
fn walled(faction: Faction) -> (GameState, crate::CityId) {
    let mut s = peaceful();
    s.players[0].faction = faction;
    let c = city(&mut s, 0, hex(5, 5), 2);
    s.cities.get_mut(&c).unwrap().buildings = [crate::BuildingKind::Walls].into_iter().collect();
    (s, c)
}

fn city_fired(events: &[Event]) -> bool {
    events.iter().any(|e| {
        matches!(
            e,
            Event::Battle {
                attacker: crate::events::Attacker::City { .. },
                ..
            }
        )
    })
}

#[test]
fn barbarians_are_hostile_to_the_celts_but_no_threat_to_them() {
    let barb = PlayerId::BARBARIAN;
    for (faction, threat) in [(Faction::Celts, false), (Faction::Switzerland, true)] {
        let mut s = peaceful();
        s.players[0].faction = faction;
        assert!(
            hostile(&s, PlayerId(0), barb),
            "{faction:?}: attacks stay legal"
        );
        assert_eq!(
            crate::rules::is_threat(&s, PlayerId(0), barb),
            threat,
            "{faction:?}"
        );
        let view = crate::view::player_view(&s, PlayerId(0));
        assert_eq!(
            view.is_threat(PlayerId(0), barb),
            threat,
            "{faction:?}: view agrees"
        );
        assert!(view.at_war(PlayerId(0), barb));
    }
    // The rule is about barbarians only: a rival at War is a threat to the Celts, and the
    // barbarians' own view of the Celts is unchanged.
    let mut s = celtic();
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = crate::diplomacy::RelationState::War;
    }
    assert!(crate::rules::is_threat(&s, PlayerId(0), PlayerId(1)));
    assert!(crate::rules::is_threat(&s, barb, PlayerId(0)));
}

#[test]
fn a_celtic_walled_city_does_not_fire_at_barbarians_but_other_cities_do() {
    for (faction, fires) in [(Faction::Celts, false), (Faction::Switzerland, true)] {
        let (mut s, c) = walled(faction);
        let guard = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
        let (_, events) = run(&s, &no_orders());
        assert_eq!(city_fired(&events), fires, "{faction:?}");
        // The shot's forecast (what the UI and AI read) agrees with resolution.
        let view = crate::view::player_view(&s, PlayerId(0));
        let cv = view.cities.iter().find(|v| v.id == c).unwrap();
        assert_eq!(
            crate::forecast::city_strike_target(&view, cv),
            fires.then_some(guard),
            "{faction:?}"
        );
    }
}

#[test]
fn a_celtic_walled_city_still_fires_at_a_rival_beside_a_barbarian() {
    let (mut s, _) = walled(Faction::Celts);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = crate::diplomacy::RelationState::War;
    }
    spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    let rival = unit(&mut s, 1, UnitKind::Spearman, hex(4, 5));
    let (next, events) = run(&s, &no_orders());
    assert!(city_fired(&events));
    assert!(next.units.get(&rival).is_none_or(|u| u.hp < 100));
}

#[test]
fn barbarians_do_not_wake_a_celtic_sleeper_but_do_wake_everyone_else() {
    for (faction, wakes) in [(Faction::Celts, false), (Faction::Switzerland, true)] {
        let mut s = peaceful();
        s.players[0].faction = faction;
        let sleeper = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
        s.units.get_mut(&sleeper).unwrap().standing_order = Some(crate::StandingOrder::Sleep);
        let before = crate::rules::units::sleeping_threats(&s);
        assert!(before[&sleeper].is_empty());
        spawn(&mut s, UnitKind::Spearman, hex(7, 5));
        let mut now = crate::rules::units::sleeping_threats(&s);
        assert_eq!(!now[&sleeper].is_empty(), wakes, "{faction:?}");
        let mut events = Vec::new();
        let mut previous = before;
        crate::rules::units::wake_threatened_sleepers(&mut s, &mut previous, &mut events);
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, Event::UnitAwakened { unit, .. } if *unit == sleeper)),
            wakes,
            "{faction:?}"
        );
        now.clear();
    }
}

#[test]
fn a_celtic_sleeper_still_wakes_for_a_rival_at_war() {
    let mut s = celtic();
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = crate::diplomacy::RelationState::War;
    }
    let sleeper = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    s.units.get_mut(&sleeper).unwrap().standing_order = Some(crate::StandingOrder::Sleep);
    let mut previous = crate::rules::units::sleeping_threats(&s);
    unit(&mut s, 1, UnitKind::Spearman, hex(7, 5));
    let mut events = Vec::new();
    crate::rules::units::wake_threatened_sleepers(&mut s, &mut previous, &mut events);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::UnitAwakened { unit, .. } if *unit == sleeper))
    );
}

#[test]
fn a_manual_celtic_ranged_strike_on_a_barbarian_still_resolves() {
    let mut s = celtic();
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(5, 5));
    let guard = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    let (next, events) = run(
        &s,
        &orders(
            0,
            vec![Order::RangedAttack {
                unit: archer,
                target: hex(6, 5),
            }],
        ),
    );
    assert!(events.iter().any(|e| matches!(e, Event::Battle { .. })));
    assert!(next.units.get(&guard).is_none_or(|u| u.hp < 100));
}

#[test]
fn known_threats_leave_out_barbarians_for_the_celts() {
    for (faction, marked) in [(Faction::Celts, false), (Faction::Switzerland, true)] {
        let mut s = peaceful();
        s.players[0].faction = faction;
        unit(&mut s, 0, UnitKind::Spearman, hex(4, 5));
        spawn(&mut s, UnitKind::Spearman, hex(6, 5));
        let view = crate::view::player_view(&s, PlayerId(0));
        let threats = crate::settlement::known_threats(&view);
        assert_eq!(threats.iter().any(|n| *n > 0), marked, "{faction:?}");
    }
}

#[test]
fn a_barbarian_beside_a_celtic_city_does_not_stop_it_healing() {
    for (faction, heals) in [(Faction::Celts, true), (Faction::Switzerland, false)] {
        let mut s = peaceful();
        s.players[0].faction = faction;
        let c = city(&mut s, 0, hex(5, 5), 2);
        s.cities.get_mut(&c).unwrap().hp = 100;
        spawn(&mut s, UnitKind::Spearman, hex(6, 5));
        let view = crate::view::player_view(&s, PlayerId(0));
        let detail = view
            .cities
            .iter()
            .find(|v| v.id == c)
            .unwrap()
            .detail
            .as_ref();
        assert_eq!(
            detail.is_some_and(|d| d.heal_blocked),
            !heals,
            "{faction:?}: the card's forecast"
        );
        assert_eq!(
            crate::rules::cities::heal_blocked_by_adjacent_enemy(&s, &s.cities[&c]),
            !heals,
            "{faction:?}: resolution"
        );
    }
}

#[test]
fn an_uprising_raids_its_city_and_joins_a_camp_once_the_city_is_gone() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 2);
    let camp_id = add_camp(&mut s, hex(9, 2));
    let raised = raise_uprising(&mut s, c, 3);
    assert_eq!(raised.len(), 3);
    for id in &raised {
        assert!(s.units[id].owner.is_barbarian());
        assert_eq!(s.map.get(s.units[id].pos).unwrap().city, Some(c));
    }
    // An unwalled city: the melee risers strike it.
    let (next, events) = run(&s, &no_orders());
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Battle {
            defender: crate::events::Defender::City { .. },
            ..
        }
    )));
    assert!(
        camp(&next, camp_id).unwrap().raiders.is_empty(),
        "no camp yet"
    );
    // The city gone, the survivors join the nearest camp.
    let mut t = next.clone();
    t.cities.remove(&c);
    let (after, _) = run(&t, &no_orders());
    let alive: Vec<_> = raised
        .iter()
        .filter(|id| after.units.contains_key(id))
        .collect();
    assert!(!alive.is_empty());
    assert!(
        alive
            .iter()
            .all(|id| camp(&after, camp_id).unwrap().raiders.contains(id))
    );
    assert!(after.barbarians.as_ref().unwrap().uprisings.is_empty());
}

#[test]
fn rome_frontier_scout_prefers_visible_roman_city_and_ignores_hidden_ones() {
    // Scout at (5, 5) with UNIT_SIGHT=2: non-Roman city closer at (4, 5) (dist 1) and Roman
    // city visible at (7, 5) (dist 2). Scout prefers spotting the visible Roman city.
    let mut s = peaceful();
    s.players[0].faction = Faction::Rome;
    s.players[1].faction = Faction::Switzerland;
    let camp_id = add_camp(&mut s, hex(5, 2));
    let scout = camp(&s, camp_id).unwrap().scout.unwrap();
    s.units.get_mut(&scout).unwrap().pos = hex(5, 5);
    let _other = city(&mut s, 1, hex(4, 5), 2);
    let rome_city = city(&mut s, 0, hex(7, 5), 2);
    let mut c = camp(&s, camp_id).unwrap().clone();
    let mut events = Vec::new();
    scout_goto(&s, &mut c, scout, &mut events);
    assert_eq!(c.scout_report, Some(rome_city));

    // When RomeBarbarianBonus is turned off, the closer non-Roman city wins.
    let mut off = s.clone();
    off.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::RomeBarbarianBonus);
    let mut c_off = camp(&off, camp_id).unwrap().clone();
    let mut events_off = Vec::new();
    scout_goto(&off, &mut c_off, scout, &mut events_off);
    assert_eq!(c_off.scout_report, Some(_other));

    // A hidden Roman city beyond sight is neither spotted nor homed in on: wandering is
    // identical to a non-Roman seat.
    let mut hidden_rome = peaceful();
    hidden_rome.players[0].faction = Faction::Rome;
    hidden_rome.players[1].faction = Faction::Switzerland;
    let cid = add_camp(&mut hidden_rome, hex(5, 2));
    let sc = camp(&hidden_rome, cid).unwrap().scout.unwrap();
    hidden_rome.units.get_mut(&sc).unwrap().pos = hex(5, 3);
    // Home Roman city is at (0, 9), far outside UNIT_SIGHT=2.
    let mut hidden_other = hidden_rome.clone();
    hidden_other.players[0].faction = Faction::Switzerland;
    let mut c_r = camp(&hidden_rome, cid).unwrap().clone();
    let mut c_o = camp(&hidden_other, cid).unwrap().clone();
    let (mut e_r, mut e_o) = (Vec::new(), Vec::new());
    let goto_r = scout_goto(&hidden_rome, &mut c_r, sc, &mut e_r);
    let goto_o = scout_goto(&hidden_other, &mut c_o, sc, &mut e_o);
    assert_eq!(c_r.scout_report, None);
    assert_eq!(goto_r, goto_o);
}

#[test]
fn rome_frontier_pick_site_weights_once_and_respects_rule_off() {
    // Place Rome at (0, 9) so tiles within 10 hexes are weighted 3x, and compare:
    // (1) single Roman city vs (2) two overlapping Roman cities covering the exact same
    // frontier tiles (must produce identical picks across seeds), and (3) rule_off matches
    // a non-Roman seat identically.
    let mut one_rome = peaceful();
    one_rome.players[0].faction = Faction::Rome;
    one_rome.players[1].faction = Faction::Switzerland;
    let mut two_rome = one_rome.clone();
    city(&mut two_rome, 0, hex(1, 9), 1); // overlaps the exact same frontier region on 12x10
    let mut rule_off = one_rome.clone();
    rule_off
        .setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::RomeBarbarianBonus);
    let mut non_rome = one_rome.clone();
    non_rome.players[0].faction = Faction::Switzerland;

    // Mask out tiles within 4 of (1,9) or outside 10 of (0,9) so one_rome and two_rome share
    // the exact same eligible site set (every eligible site is within 10 of BOTH Roman cities).
    let mut fog = BitSet::new(one_rome.map.tiles.len());
    for h in one_rome.map.hexes() {
        if (h.distance(hex(1, 9)) < CAMP_MIN_CITY_DISTANCE
            || (h.distance(hex(0, 9)) <= ROME_FRONTIER_RANGE)
                != (h.distance(hex(1, 9)) <= ROME_FRONTIER_RANGE))
            && let Some(idx) = one_rome.map.index(h)
        {
            fog.set(idx);
        }
    }
    for id in 0..20u32 {
        for s in [&mut one_rome, &mut two_rome, &mut rule_off, &mut non_rome] {
            s.barbarians.as_mut().unwrap().next_camp_id = id;
        }
        assert_eq!(
            pick_site(&rule_off, rule_off.barbarians.as_ref().unwrap(), &fog),
            pick_site(&non_rome, non_rome.barbarians.as_ref().unwrap(), &fog),
            "rule_off must disable Rome frontier weighting (id={id})"
        );
        // On a 12x10 map, (0,9) and (1,9) both reach the same valid fogged sites (every
        // distance<=10 tile around (0,9) is also within 10 of (1,9) except (10,9)/(11,9),
        // which are within 4 of player 1's city at (11,9) and thus ineligible anyway).
        assert_eq!(
            pick_site(&one_rome, one_rome.barbarians.as_ref().unwrap(), &fog),
            pick_site(&two_rome, two_rome.barbarians.as_ref().unwrap(), &fog),
            "overlapping Roman frontiers must not stack weights (id={id})"
        );
    }
}

#[test]
fn rome_first_wave_guarantees_frontier_camp_and_respects_rule_off() {
    // 24x16 map gives plenty of fogged tiles far outside ROME_FRONTIER_RANGE (10) of Rome at (0, 0).
    let mut setup = GameSetup::all_ai(0);
    setup.players.truncate(2);
    setup.barbarians = true;
    setup.width = 24;
    setup.height = 16;
    let mut base = crate::game::new_game(&setup);
    base.map = crate::state::Map::new(24, 16, crate::types::Terrain::Grassland);
    base.cities.clear();
    base.units.clear();
    base.setup.barbarians = true;
    base.barbarians = Some(BarbarianState::default());
    base.players[0].faction = Faction::Rome;
    base.players[1].faction = Faction::Switzerland;
    let rc = city(&mut base, 0, hex(0, 0), 1);
    let oc = city(&mut base, 1, hex(23, 15), 1);
    base.cities.get_mut(&rc).unwrap().is_capital = true;
    base.cities.get_mut(&oc).unwrap().is_capital = true;
    base.turn = FIRST_CAMP_TURN;

    for seed in 0..25u64 {
        let mut s = base.clone();
        s.setup.seed = seed;
        let mut barb = s.barbarians.take().unwrap();
        let mut events = Vec::new();
        spawn_camps(&mut s, &mut barb, &mut events);
        assert!(
            barb.camps
                .iter()
                .any(|c| c.rite.is_none() && c.pos.distance(hex(0, 0)) <= ROME_FRONTIER_RANGE),
            "seed {seed}: Rome must get a guaranteed first-wave frontier camp"
        );
    }

    // With RomeBarbarianBonus off, at least one seed spawns outside Rome's frontier.
    let mut any_outside = false;
    for seed in 0..40u64 {
        let mut s = base.clone();
        s.setup.seed = seed;
        s.setup
            .rule_experiments
            .faction_rules_off
            .insert(crate::experiments::FactionRule::RomeBarbarianBonus);
        let mut barb = s.barbarians.take().unwrap();
        let mut events = Vec::new();
        spawn_camps(&mut s, &mut barb, &mut events);
        if barb
            .camps
            .iter()
            .all(|c| c.pos.distance(hex(0, 0)) > ROME_FRONTIER_RANGE)
        {
            any_outside = true;
            break;
        }
    }
    assert!(
        any_outside,
        "rule_off should disable the first-wave guarantee"
    );
}

#[test]
fn rome_camp_clear_founds_city_on_legal_site_and_falls_back_to_gold() {
    let run = |faction: Faction,
               kind: UnitKind,
               rule_off: bool,
               rite: Option<PlayerId>,
               tile_owner: Option<PlayerId>,
               nearby_city: bool| {
        let mut s = peaceful();
        s.players[0].faction = faction;
        if rule_off {
            s.setup
                .rule_experiments
                .faction_rules_off
                .insert(crate::experiments::FactionRule::RomeBarbarianBonus);
        }
        let pos = hex(6, 4);
        if let Some(o) = tile_owner {
            s.map.get_mut(pos).unwrap().owner = Some(o);
        }
        if nearby_city {
            city(&mut s, 1, hex(6, 2), 1);
        }
        let cid = add_camp(&mut s, pos);
        s.barbarians
            .as_mut()
            .unwrap()
            .camps
            .iter_mut()
            .find(|c| c.id == cid)
            .unwrap()
            .rite = rite;
        let gold_before = s.players[0].gold;
        let cities_before = s.cities.len();
        let u = unit(&mut s, 0, kind, pos);
        let mut events = Vec::new();
        clear_camps(&mut s, &mut events);
        (
            s.cities.len() - cities_before,
            s.players[0].gold - gold_before,
            s.units.contains_key(&u),
            s.units[&u].xp,
        )
    };

    // Natural camp on a legal site: converts to a pop-1 city instead of 50 Gold; unit survives, no bonus XP.
    assert_eq!(
        run(Faction::Rome, UnitKind::Spearman, false, None, None, false),
        (1, 0, true, 0)
    );
    // Enemy Celtic sack camp on an open unowned tile: also converts to a Roman city.
    assert_eq!(
        run(
            Faction::Rome,
            UnitKind::Spearman,
            false,
            Some(PlayerId(1)),
            None,
            false
        ),
        (1, 0, true, 0)
    );
    // Rival-owned tile (e.g. Call the Wild inside Celtic borders) or too close to a city: 50 Gold, no city.
    assert_eq!(
        run(
            Faction::Rome,
            UnitKind::Spearman,
            false,
            Some(PlayerId(1)),
            Some(PlayerId(1)),
            false
        ),
        (0, CAMP_CLEAR_GOLD, true, 0)
    );
    assert_eq!(
        run(Faction::Rome, UnitKind::Spearman, false, None, None, true),
        (0, CAMP_CLEAR_GOLD, true, 0)
    );
    // Allied rite camp (reward == 0): 0 Gold, no city.
    assert_eq!(
        run(
            Faction::Rome,
            UnitKind::Spearman,
            false,
            Some(PlayerId(0)),
            None,
            false
        ),
        (0, 0, true, 0)
    );
    // Scout, non-Rome, and rule_off: normal 50 Gold, no city.
    assert_eq!(
        run(Faction::Rome, UnitKind::Scout, false, None, None, false),
        (0, CAMP_CLEAR_GOLD, true, 0)
    );
    assert_eq!(
        run(
            Faction::Switzerland,
            UnitKind::Spearman,
            false,
            None,
            None,
            false
        ),
        (0, CAMP_CLEAR_GOLD, true, 0)
    );
    assert_eq!(
        run(Faction::Rome, UnitKind::Spearman, true, None, None, false),
        (0, CAMP_CLEAR_GOLD, true, 0)
    );
}

#[test]
fn rome_frontier_spawns_two_on_opening_wave_and_refreshes_beside_distant_camps() {
    let mut setup = GameSetup::all_ai(0);
    setup.players.truncate(2);
    setup.barbarians = true;
    setup.width = 24;
    setup.height = 16;
    let mut s = crate::game::new_game(&setup);
    s.map = crate::state::Map::new(24, 16, crate::types::Terrain::Grassland);
    s.cities.clear();
    s.units.clear();
    s.players[0].faction = Faction::Rome;
    s.players[1].faction = Faction::Switzerland;
    let rc = city(&mut s, 0, hex(0, 0), 1);
    let oc = city(&mut s, 1, hex(23, 15), 1);
    s.cities.get_mut(&rc).unwrap().is_capital = true;
    s.cities.get_mut(&oc).unwrap().is_capital = true;
    s.turn = FIRST_CAMP_TURN;
    s.barbarians = Some(BarbarianState::default());

    let mut barb = s.barbarians.take().unwrap();
    let mut events = Vec::new();
    spawn_camps(&mut s, &mut barb, &mut events);
    let near = barb
        .camps
        .iter()
        .filter(|c| c.rite.is_none() && c.pos.distance(hex(0, 0)) <= ROME_FRONTIER_RANGE)
        .count();
    assert_eq!(near, ROME_FRONTIER_OPENING_CAMPS);

    // Clear all camps near Rome and place a distant one; on the next wave,
    // Rome still gets 1 replacement camp on its frontier.
    barb.camps.clear();
    s.barbarians = Some(barb);
    add_camp(&mut s, hex(20, 2));
    s.turn = FIRST_CAMP_TURN + CAMP_INTERVAL;
    let mut barb = s.barbarians.take().unwrap();
    barb.last_camp_turn = FIRST_CAMP_TURN;
    spawn_camps(&mut s, &mut barb, &mut events);
    let near_after = barb
        .camps
        .iter()
        .filter(|c| c.rite.is_none() && c.pos.distance(hex(0, 0)) <= ROME_FRONTIER_RANGE)
        .count();
    assert_eq!(near_after, 1);
}

/// A town of `population` at (5,5) scatters to `P0`, whose only city stands in the far corner.
fn scattered(tech: Option<UnitKind>, population: i32) -> GameState {
    let mut s = peaceful();
    if let Some(kind) = tech {
        let tech = data::design_stats(kind).requires.expect("unit unlock");
        s.players[0].techs.insert(tech);
    }
    let town = city(&mut s, 1, hex(5, 5), population);
    scatter_town(&mut s, town, PlayerId(0), &mut Vec::new());
    s
}

/// One turn end for the camps, with nobody moving.
fn camps_turn(s: &mut GameState) -> Vec<Event> {
    let mut events = Vec::new();
    let mut barb = s.barbarians.take().unwrap();
    prune(s, &mut barb);
    muster(s, &mut barb, &mut events);
    s.barbarians = Some(barb);
    s.turn += 1;
    events
}

#[test]
fn a_scattered_town_pays_for_raiders_of_the_day_by_its_population() {
    for tech in [
        None,
        Some(UnitKind::Pikeman),
        Some(UnitKind::Rifleman),
        Some(UnitKind::TrenchInfantry),
    ] {
        for population in [1, 3, 6, 10] {
            let mut s = scattered(tech, population);
            let kind = tech.unwrap_or(UnitKind::Spearman);
            let price = data::unit_stats(kind).cost;
            let camp = &s.barbarians.as_ref().unwrap().camps[0];
            assert_eq!(camp.plunder, population * price);
            // The first of the raid's own three, and all that the plunder pays for up to the cap, with
            // one ranged unit among them. The camp keeps the rest.
            let paid = (population as usize).min(MAX_ARMY - 1);
            camps_turn(&mut s);
            let camp = &s.barbarians.as_ref().unwrap().camps[0];
            assert_eq!(camp.raiders.len(), 1 + paid, "{kind:?} {population}");
            assert_eq!(camp.plunder, (population - paid as i32) * price);
            let melee = |id: &&UnitId| s.units[id].kind == kind;
            assert_eq!(camp.raiders.iter().filter(melee).count(), paid);
        }
    }
}

/// The camp of a town of `population` that raids player 0, and the city it starts on.
fn conquest(population: i32) -> (GameState, CityId) {
    let s = scattered(None, population);
    let home = s.cities_of(PlayerId(0)).next().unwrap().id;
    (s, home)
}

fn first_camp(s: &mut GameState) -> &mut Camp {
    &mut s.barbarians.as_mut().unwrap().camps[0]
}

fn launched(events: &[Event]) -> Vec<CityId> {
    let city = |e: &Event| match e {
        Event::BarbarianRaidLaunched { city, .. } => Some(*city),
        _ => None,
    };
    events.iter().filter_map(city).collect()
}

#[test]
fn a_scattered_camp_replaces_its_dead_and_its_raid_ends_with_its_army() {
    let (mut s, home) = conquest(3);
    let price = data::unit_stats(UnitKind::Spearman).cost;
    first_camp(&mut s).plunder = 6 * price;
    camps_turn(&mut s);
    let camp = first_camp(&mut s);
    assert_eq!((camp.raiders.len(), camp.plunder), (MAX_ARMY, price));
    // A dead raider is replaced at the turn's end.
    let dead = camp.raiders[0];
    s.units.remove(&dead);
    camps_turn(&mut s);
    let camp = first_camp(&mut s);
    assert_eq!((camp.raiders.len(), camp.plunder), (MAX_ARMY, 0));
    assert_eq!(camp.raid.as_ref().unwrap().city, home);
    // Nobody left, nobody still to come and nothing to pay with: the raid is over early.
    camp.raid.as_mut().unwrap().to_spawn = 0;
    let army = std::mem::take(&mut camp.raiders);
    s.units.retain(|id, _| !army.contains(id));
    let now = s.turn;
    camps_turn(&mut s);
    let camp = first_camp(&mut s);
    assert!(camp.raid.is_none());
    assert_eq!(camp.next_raid_turn, now + RAID_COOLDOWN);
}

/// A full army that never dies, one that pillages every turn, and one that always has a raider
/// healing at the camp: none prolongs the raid, announces it again or starts another.
#[test]
fn plunder_never_prolongs_or_restarts_the_raid_on_the_conqueror() {
    let price = data::unit_stats(UnitKind::Spearman).cost;
    for (population, loot, hurt) in [(10, 0, false), (1, price, false), (3, price, true)] {
        let (mut s, home) = conquest(population);
        let founded = s.turn;
        for _ in 0..600 {
            let raider = first_camp(&mut s).raiders.first().copied();
            if let Some(raider) = raider {
                add_plunder(&mut s, raider, hex(5, 5), loot);
                if hurt {
                    s.units.get_mut(&raider).unwrap().hp = RETREAT_HP;
                }
            }
            let now = s.turn;
            assert!(launched(&camps_turn(&mut s)).is_empty(), "turn {now}");
            let raid = first_camp(&mut s).raid.as_ref().map(|r| (r.city, r.foe));
            let on = now < founded + SCATTER_RAID_TURNS;
            assert_eq!(raid, on.then_some((home, Some(PlayerId(0)))), "turn {now}");
        }
        assert!(first_camp(&mut s).plunder >= price, "it still had money");
    }
}

#[test]
fn the_raid_on_the_conqueror_moves_to_its_next_city_and_never_to_the_new_owner() {
    let (mut s, home) = conquest(3);
    let second = city(&mut s, 0, hex(1, 1), 3);
    let last = first_camp(&mut s).raid.as_ref().unwrap().until_turn;
    camps_turn(&mut s);
    s.cities.get_mut(&home).unwrap().owner = PlayerId(1);
    // The raiders have no orders against the new owner's city, even before the camp looks again.
    assert_eq!(first_camp(&mut s).raid.as_ref().unwrap().city, home);
    let orders = |s: &GameState, raids: bool| {
        let mut s = s.clone();
        if !raids {
            first_camp(&mut s).raid = None;
        }
        let plan = plan_turn(&mut s, &mut Vec::new());
        let goto: Vec<Option<Hex>> = s.units.values().map(|u| u.goto).collect();
        (plan.shots, plan.pillage, goto)
    };
    assert_eq!(orders(&s, true), orders(&s, false));
    s.cities.get_mut(&home).unwrap().owner = PlayerId(0);
    assert_ne!(orders(&s, true), orders(&s, false));
    s.cities.get_mut(&home).unwrap().owner = PlayerId(1);
    assert_eq!(launched(&camps_turn(&mut s)), [second]);
    let raid = first_camp(&mut s).raid.clone().unwrap();
    assert_eq!((raid.city, raid.until_turn), (second, last));
    // A looted city is left alone, and with nowhere else to go the raid is over for good.
    let until = s.turn + LOOT_RESPITE;
    let barb = s.barbarians.as_mut().unwrap();
    barb.looted.insert(second, until);
    assert!(launched(&camps_turn(&mut s)).is_empty());
    assert!(first_camp(&mut s).raid.is_none());
    s.barbarians.as_mut().unwrap().looted.clear();
    s.cities.get_mut(&home).unwrap().owner = PlayerId(0);
    assert!(launched(&camps_turn(&mut s)).is_empty());
    assert!(first_camp(&mut s).raid.is_none());
}

/// The last raider dies as the raided city changes hands, with nobody to come and no plunder: the
/// raid is over, and no other city is told of one.
#[test]
fn a_spent_raid_ends_without_announcing_a_new_target() {
    let (mut s, home) = conquest(1);
    city(&mut s, 0, hex(1, 1), 3);
    for _ in 0..6 {
        camps_turn(&mut s);
    }
    let camp = first_camp(&mut s);
    assert_eq!((camp.raid.as_ref().unwrap().to_spawn, camp.plunder), (0, 0));
    let army = std::mem::take(&mut camp.raiders);
    s.units.retain(|id, _| !army.contains(id));
    s.cities.get_mut(&home).unwrap().owner = PlayerId(1);
    assert!(launched(&camps_turn(&mut s)).is_empty());
    assert!(first_camp(&mut s).raid.is_none());
}

/// Burning the conqueror's city or looting its capital doesn't end the raid on its empire.
#[test]
fn a_burnt_city_sends_the_raid_to_the_conquerors_next_one() {
    let (mut s, home) = conquest(3);
    let second = city(&mut s, 0, hex(1, 1), 3);
    camps_turn(&mut s);
    let raider = first_camp(&mut s).raiders[0];
    burn_city(&mut s, home, raider, &mut Vec::new());
    assert_eq!(launched(&camps_turn(&mut s)), [second]);
}

#[test]
fn a_scattered_camp_never_raids_the_celts_and_its_plunder_dies_with_it() {
    let mut s = peaceful();
    s.players[0].faction = Faction::Celts;
    let town = city(&mut s, 1, hex(5, 5), 9);
    scatter_town(&mut s, town, PlayerId(0), &mut Vec::new());
    assert!(camps_turn(&mut s).is_empty());
    let camp = &s.barbarians.as_ref().unwrap().camps[0];
    assert!(camp.raid.is_none());
    // The usual reward for clearing it, whatever it still had to spend.
    let mut s = scattered(None, 10);
    s.units.clear();
    unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let gold = s.players[0].gold;
    clear_camps(&mut s, &mut Vec::new());
    assert!(s.barbarians.as_ref().unwrap().camps.is_empty());
    assert_eq!(s.players[0].gold, gold + CAMP_CLEAR_GOLD);
    // Barbarians off: no camp, so nothing to spend.
    let mut s = peaceful();
    s.setup.barbarians = false;
    s.barbarians = None;
    let town = city(&mut s, 1, hex(5, 5), 9);
    scatter_town(&mut s, town, PlayerId(0), &mut Vec::new());
    assert!(s.barbarians.is_none() && !s.cities.contains_key(&town));
}

/// What barbarian `id` chooses with a camp at (10, 2), seeing the whole map.
fn choice(s: &GameState, id: UnitId) -> Act {
    choice_on(s, id, None, &all_seen(s))
}

fn choice_on(s: &GameState, id: UnitId, raid: Option<CityId>, sight: &BitSet) -> Act {
    let r = Raider {
        scene: &Scene::new(s, sight, &BTreeSet::new()),
        id,
        home: Some(hex(10, 2)),
        raid,
        gathering: false,
        crowded: false,
        desperate: false,
    };
    super::raider_plan(s, &r, &mut BTreeSet::new())
}

#[test]
fn a_kill_pays_the_camp_half_the_units_cost_if_the_raider_lives() {
    let mut s = peaceful();
    let camp_id = add_camp(&mut s, hex(10, 2));
    let raider = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    s.barbarians.as_mut().unwrap().camps[0].raiders.push(raider);
    let prey = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    s.units.get_mut(&prey).unwrap().hp = 10;
    let (next, _) = run(&s, &no_orders());
    assert!(!next.units.contains_key(&prey));
    let half = data::unit_stats(UnitKind::Spearman).cost / 2;
    assert_eq!(camp(&next, camp_id).unwrap().plunder, half);
    assert_eq!(
        next.players[0].gold,
        run(
            &{
                let mut t = s.clone();
                t.units.remove(&prey);
                t
            },
            &no_orders()
        )
        .0
        .players[0]
            .gold,
        "the owner loses the unit, not Gold"
    );
    // Nobody left to carry it: no Gold.
    let mut t = s.clone();
    t.units.remove(&raider);
    strip_fallen(&mut t, UnitKind::Spearman, hex(5, 5), [raider].into_iter());
    assert_eq!(camp(&t, camp_id).unwrap().plunder, 0);
}

#[test]
fn a_raider_never_dies_for_a_kill() {
    let mut s = peaceful();
    let raider = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    let prey = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    s.units.get_mut(&prey).unwrap().hp = 10;
    assert_eq!(choice(&s, raider), Act::Goto(hex(5, 5)));
    s.units.get_mut(&raider).unwrap().hp = 10;
    match choice(&s, raider) {
        Act::Goto(h) => assert_eq!(h.distance(hex(10, 2)), 1, "it goes home"),
        other => panic!("expected a retreat, got {other:?}"),
    }
}

#[test]
fn raiders_leave_an_even_fight_alone_and_attack_together() {
    let mut s = peaceful();
    let a = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    assert_ne!(choice(&s, a), Act::Goto(hex(5, 5)));
    let b = spawn(&mut s, UnitKind::Spearman, hex(5, 4));
    let c = spawn(&mut s, UnitKind::Spearman, hex(4, 5));
    for id in [a, b, c] {
        assert_eq!(choice(&s, id), Act::Goto(hex(5, 5)));
    }
}

#[test]
fn a_hurt_archer_stops_shooting_and_goes_home() {
    let mut s = peaceful();
    let archer = spawn(&mut s, UnitKind::Archer, hex(6, 5));
    unit(&mut s, 0, UnitKind::Horseman, hex(4, 5));
    s.units.get_mut(&archer).unwrap().hp = RETREAT_HP - 1;
    match choice(&s, archer) {
        Act::Goto(h) => assert_eq!(h.distance(hex(10, 2)), 1),
        other => panic!("expected a retreat, got {other:?}"),
    }
}

#[test]
fn a_raider_leaves_a_settler_that_an_army_stands_beside() {
    let mut s = peaceful();
    let raider = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    unit(&mut s, 0, UnitKind::Settler, hex(5, 5));
    assert_eq!(choice(&s, raider), Act::Goto(hex(5, 5)));
    for h in [hex(4, 5), hex(4, 4), hex(4, 6), hex(3, 5)] {
        unit(&mut s, 0, UnitKind::Spearman, h);
    }
    assert_ne!(choice(&s, raider), Act::Goto(hex(5, 5)));
}

#[test]
fn hurt_barbarians_rest_at_camp_until_they_have_recovered() {
    let mut s = peaceful();
    let camp_id = add_camp(&mut s, hex(10, 2));
    let scout = camp(&s, camp_id).unwrap().scout.unwrap();
    s.units.get_mut(&scout).unwrap().pos = hex(6, 4);
    s.units.get_mut(&scout).unwrap().hp = 20;
    let raider = spawn(&mut s, UnitKind::Spearman, hex(9, 2));
    s.units.get_mut(&raider).unwrap().hp = RESTED_HP - 10;
    s.barbarians.as_mut().unwrap().camps[0].raiders.push(raider);
    assert_eq!(choice(&s, raider), Act::Hold, "it stays to heal");
    for _ in 0..4 {
        s = run(&s, &no_orders()).0;
    }
    assert!(
        s.units[&scout].pos.distance(hex(10, 2)) <= 1,
        "it went home"
    );
    assert!(s.units[&scout].hp > 20, "and is healing");
}

fn wall(s: &mut GameState, c: CityId) {
    let c = s.cities.get_mut(&c).unwrap();
    c.buildings.insert(BuildingKind::Walls);
    c.walls_level = 1;
}

#[test]
fn a_resting_raider_finishes_healing_before_it_rejoins_the_raid() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 2);
    wall(&mut s, c);
    improved(&mut s, c, hex(8, 5), ImprovementKind::Mine);
    let sight = all_seen(&s);
    let raider = spawn(&mut s, UnitKind::Spearman, hex(9, 2));
    s.units.get_mut(&raider).unwrap().hp = RETREAT_HP;
    assert_eq!(choice_on(&s, raider, Some(c), &sight), Act::Hold);
    s.units.get_mut(&raider).unwrap().hp = RESTED_HP;
    let go = choice_on(&s, raider, Some(c), &sight);
    assert_eq!(go, Act::Goto(hex(8, 5)));
}

#[test]
fn a_hurt_raider_about_to_die_runs_instead_of_pillaging() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(3, 5), 2);
    improved(&mut s, c, hex(5, 5), ImprovementKind::Farm);
    let raider = spawn(&mut s, UnitKind::Spearman, hex(5, 5));
    s.units.get_mut(&raider).unwrap().hp = 15;
    assert_eq!(choice(&s, raider), Act::Pillage);
    unit(&mut s, 0, UnitKind::Horseman, hex(5, 6));
    assert!(matches!(choice(&s, raider), Act::Goto(h) if h.distance(hex(10, 2)) == 1));
}

#[test]
fn barbarians_plan_only_from_what_they_see() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 2);
    s.cities.get_mut(&c).unwrap().hp = 0;
    improved(&mut s, c, hex(4, 7), ImprovementKind::Mine);
    let raider = spawn(&mut s, UnitKind::Horseman, hex(8, 5));
    assert_eq!(
        choice_on(&s, raider, Some(c), &all_seen(&s)),
        Act::Goto(hex(5, 5))
    );
    // Blind, a fallen city, its garrison and its mine change nothing.
    let blind = BitSet::new(s.map.tiles.len());
    let plan = choice_on(&s, raider, Some(c), &blind);
    assert_ne!(plan, Act::Goto(hex(5, 5)));
    unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    s.cities.get_mut(&c).unwrap().hp = 100;
    s.map.get_mut(hex(4, 7)).unwrap().pillaged = true;
    assert_eq!(choice_on(&s, raider, Some(c), &blind), plan);
}

#[test]
fn raiders_count_the_fire_of_walls() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(4, 5), 3);
    let raider = spawn(&mut s, UnitKind::Spearman, hex(7, 5));
    s.units.get_mut(&raider).unwrap().hp = RETREAT_HP;
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(6, 5));
    let at = s.units[&settler].pos;
    assert_eq!(choice(&s, raider), Act::Goto(at));
    wall(&mut s, c);
    s.cities.get_mut(&c).unwrap().population = 12;
    assert_ne!(choice(&s, raider), Act::Goto(at), "the Walls would kill it");
}

#[test]
fn no_gold_is_carried_off_when_both_sides_die() {
    let mut s = peaceful();
    let camp_id = add_camp(&mut s, hex(10, 2));
    let raider = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    let soldier = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    for id in [raider, soldier] {
        s.units.get_mut(&id).unwrap().hp = 5;
    }
    let order = Order::MoveUnit {
        unit: soldier,
        to: hex(6, 5),
    };
    let (next, _) = run(&s, &orders(0, vec![order]));
    assert!(!next.units.contains_key(&raider) && !next.units.contains_key(&soldier));
    assert_eq!(camp(&next, camp_id).unwrap().plunder, 0);
}

#[test]
fn a_hurt_raider_never_wanders_and_heals_at_any_camp() {
    let mut s = peaceful();
    let raider = spawn(&mut s, UnitKind::Spearman, hex(5, 5));
    s.units.get_mut(&raider).unwrap().hp = 30;
    // A camp whose army is full takes it in to heal all the same.
    add_camp(&mut s, hex(8, 3));
    for h in [hex(9, 5), hex(10, 5), hex(9, 6), hex(10, 6)] {
        let r = spawn(&mut s, UnitKind::Spearman, h);
        s.barbarians.as_mut().unwrap().camps[0].raiders.push(r);
    }
    for _ in 0..6 {
        s = run(&s, &no_orders()).0;
    }
    let u = &s.units[&raider];
    assert!(u.pos.distance(hex(8, 3)) <= 1 && u.hp > 30, "{u:?}");
}

#[test]
fn a_recovered_raider_gives_its_place_at_camp_to_a_hurt_one() {
    let mut s = peaceful();
    add_camp(&mut s, hex(6, 4));
    let scout = s.barbarians.as_mut().unwrap().camps[0]
        .scout
        .take()
        .unwrap();
    s.units.remove(&scout);
    let mut raiders = Vec::new();
    for h in hex(6, 4).ring(1) {
        raiders.push(spawn(&mut s, UnitKind::Spearman, h));
    }
    let hurt = spawn(&mut s, UnitKind::Spearman, hex(9, 4));
    s.units.get_mut(&hurt).unwrap().hp = 20;
    raiders.push(hurt);
    s.barbarians.as_mut().unwrap().camps[0].raiders = raiders;
    for _ in 0..5 {
        s = run(&s, &no_orders()).0;
    }
    assert!(s.units[&hurt].hp > 20, "it found a place to heal");
}

#[test]
fn raiders_set_out_together_and_wait_for_the_wounded() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(2, 5), 2);
    let (camp_id, first) = raid_on(&mut s, c, hex(9, 4), UnitKind::Spearman, hex(9, 5));
    let second = spawn(&mut s, UnitKind::Spearman, hex(8, 4));
    s.units.get_mut(&second).unwrap().hp = RETREAT_HP;
    let raid = &mut s.barbarians.as_mut().unwrap().camps[0];
    raid.raiders.push(second);
    raid.raid.as_mut().unwrap().until_turn = s.turn + 2;
    for _ in 0..3 {
        s = run(&s, &no_orders()).0;
    }
    assert_eq!(s.units[&first].pos, hex(9, 5), "it waits at camp");
    assert!(
        camp(&s, camp_id).unwrap().raid.is_some(),
        "healing keeps the raid alive"
    );
    for _ in 0..3 {
        s = run(&s, &no_orders()).0;
    }
    for id in [first, second] {
        assert!(s.units[&id].pos.distance(hex(9, 4)) > 1, "then both march");
    }
}

#[test]
fn raiders_wait_until_they_are_enough_to_break_a_city() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 4);
    s.cities.get_mut(&c).unwrap().hp = 200;
    let sight = all_seen(&s);
    let a = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    assert_ne!(choice_on(&s, a, Some(c), &sight), Act::Goto(hex(5, 5)));
    for h in [hex(5, 4), hex(4, 5), hex(5, 6)] {
        spawn(&mut s, UnitKind::Spearman, h);
    }
    assert_eq!(choice_on(&s, a, Some(c), &sight), Act::Goto(hex(5, 5)));
}

#[test]
fn with_no_camp_left_a_barbarian_fights_to_the_death() {
    let mut s = peaceful();
    let raider = spawn(&mut s, UnitKind::Spearman, hex(9, 5));
    s.units.get_mut(&raider).unwrap().hp = 15;
    let soldier = unit(&mut s, 0, UnitKind::Spearman, hex(6, 5));
    s.units.get_mut(&soldier).unwrap().fortify = 2;
    // With a camp to live for it would go home; without one it closes in and attacks.
    let mut drew_blood = false;
    for _ in 0..6 {
        s = run(&s, &no_orders()).0;
        drew_blood |= s.units[&soldier].hp < 100;
    }
    assert!(!s.units.contains_key(&raider), "it died fighting");
    assert!(drew_blood);
}

#[test]
fn with_no_camp_left_barbarians_attack_even_a_walled_city_but_never_the_celts() {
    for faction in [Faction::Switzerland, Faction::Celts] {
        let mut s = peaceful();
        s.players[0].faction = faction;
        let c = city(&mut s, 0, hex(5, 5), 3);
        wall(&mut s, c);
        let raider = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
        let (sight, claimed) = (all_seen(&s), &mut BTreeSet::new());
        let r = Raider {
            scene: &Scene::new(&s, &sight, &BTreeSet::new()),
            id: raider,
            home: None,
            raid: Some(c),
            gathering: false,
            crowded: false,
            desperate: true,
        };
        let attacks = super::raider_plan(&s, &r, claimed) == Act::Goto(hex(5, 5));
        assert_eq!(attacks, faction != Faction::Celts, "{faction:?}");
    }
}

#[test]
fn a_killed_garrison_pays_and_so_does_an_attacker_who_dies_to_the_reply() {
    let mut s = peaceful();
    let camp_id = add_camp(&mut s, hex(10, 2));
    let half = kill_gold(UnitKind::Spearman);
    let c = city(&mut s, 0, hex(5, 5), 1);
    s.cities.get_mut(&c).unwrap().hp = 0;
    let garrison = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    s.units.get_mut(&garrison).unwrap().hp = 5;
    let raider = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    let barb = s.barbarians.as_mut().unwrap();
    barb.camps[0].raiders.push(raider);
    barb.camps[0].raid = Some(Raid {
        city: c,
        to_spawn: 0,
        next_spawn_turn: 0,
        until_turn: s.turn + 9,
        foe: None,
        paused: 0,
    });
    let (next, _) = run(&s, &no_orders());
    assert!(!next.units.contains_key(&garrison));
    assert!(camp(&next, camp_id).unwrap().plunder >= half);
    // Barbarians never attack the Celts, but a Celt who dies attacking them is stripped too.
    let mut s = celtic();
    let camp_id = add_camp(&mut s, hex(10, 2));
    let raider = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    s.barbarians.as_mut().unwrap().camps[0].raiders.push(raider);
    let celt = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    s.units.get_mut(&celt).unwrap().hp = 5;
    let order = Order::MoveUnit {
        unit: celt,
        to: hex(6, 5),
    };
    let (next, _) = run(&s, &orders(0, vec![order]));
    assert!(!next.units.contains_key(&celt));
    assert_eq!(camp(&next, camp_id).unwrap().plunder, half);
}

#[test]
fn a_raider_that_never_recovers_cannot_keep_a_raid_alive() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(1, 5), 2);
    wall(&mut s, c);
    let (camp_id, raider) = raid_on(&mut s, c, hex(9, 4), UnitKind::Spearman, hex(9, 5));
    let raid = s.barbarians.as_mut().unwrap().camps[0]
        .raid
        .as_mut()
        .unwrap();
    raid.until_turn = s.turn + RAID_TURNS;
    let limit = RAID_TURNS + RAID_PAUSE_MAX + 1;
    let mut turns = 0;
    while camp(&s, camp_id).unwrap().raid.is_some() {
        s.units.get_mut(&raider).unwrap().hp = 20;
        s = run(&s, &no_orders()).0;
        turns += 1;
        assert!(turns <= limit, "the raid outlived its limit");
    }
    assert!(turns > RAID_TURNS, "healing did pause it");
}

#[test]
fn a_full_camp_makes_room_for_any_hurt_barbarian() {
    // One of the camp's own at 50 health, and one whose camp is gone (every camp's army is full).
    for own in [true, false] {
        let mut s = peaceful();
        add_camp(&mut s, hex(6, 4));
        let scout = s.barbarians.as_mut().unwrap().camps[0]
            .scout
            .take()
            .unwrap();
        s.units.remove(&scout);
        let mut raiders = Vec::new();
        for h in hex(6, 4).ring(1) {
            raiders.push(spawn(&mut s, UnitKind::Spearman, h));
        }
        let hurt = spawn(&mut s, UnitKind::Spearman, hex(8, 4));
        s.units.get_mut(&hurt).unwrap().hp = 50;
        if own {
            raiders.push(hurt);
        }
        s.barbarians.as_mut().unwrap().camps[0].raiders = raiders;
        for _ in 0..5 {
            s = run(&s, &no_orders()).0;
        }
        assert!(
            s.units[&hurt].hp > 50,
            "own {own}: it found a place to heal"
        );
    }
}

#[test]
fn a_healthy_barbarian_without_a_camp_of_its_own_runs_from_certain_death() {
    let mut s = peaceful();
    add_camp(&mut s, hex(10, 2));
    let mut full = Vec::new();
    for h in [hex(9, 7), hex(10, 7), hex(9, 8), hex(10, 8)] {
        full.push(spawn(&mut s, UnitKind::Spearman, h));
    }
    s.barbarians.as_mut().unwrap().camps[0].raiders = full;
    let lone = spawn(&mut s, UnitKind::Spearman, hex(5, 4));
    for h in [hex(4, 4), hex(4, 5), hex(3, 5), hex(4, 3), hex(3, 4)] {
        unit(&mut s, 0, UnitKind::Pikeman, h);
    }
    let from = s.units[&lone].pos.distance(hex(10, 2));
    let mut t = s.clone();
    plan_turn(&mut t, &mut Vec::new());
    let goto = t.units[&lone].goto.expect("it runs");
    assert!(goto.distance(hex(10, 2)) < from);
}

#[test]
fn a_shot_at_a_city_with_nothing_to_loot_is_not_worth_taking() {
    let mut s = peaceful();
    let c = city(&mut s, 0, hex(5, 5), 2);
    let town = s.cities.get_mut(&c).unwrap();
    town.is_capital = true;
    town.hp = 20;
    s.players[0].gold = 0;
    let archer = spawn(&mut s, UnitKind::Archer, hex(7, 5));
    let sight = all_seen(&s);
    assert_ne!(
        choice_on(&s, archer, Some(c), &sight),
        Act::Shoot(hex(5, 5))
    );
    s.players[0].gold = 500;
    assert_eq!(
        choice_on(&s, archer, Some(c), &sight),
        Act::Shoot(hex(5, 5))
    );
}

/// Barbarians weigh a Russian unit at −20%, as the fight will (#5296, #5343).
#[test]
fn barbarians_weigh_russian_soldiers_with_mass_conscription() {
    let mut s = peaceful();
    s.players[0].faction = Faction::Russia;
    let raider = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    let melee = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(4, 5));
    let under = |ablated| {
        let mut s = s.clone();
        if ablated {
            s.setup
                .rule_experiments
                .faction_rules_off
                .insert(crate::experiments::FactionRule::RussiaConscription);
        }
        let (r, at) = (&s.units[&raider], s.units[&raider].pos);
        (
            defence_of(&s, &s.units[&melee]),
            blow(&s, &s.units[&melee], r, at),
            blow(&s, &s.units[&archer], r, at),
        )
    };
    let (off, on) = (under(true), under(false));
    assert!(on.0 < off.0, "a weaker defence");
    assert!(on.1 < off.1, "a weaker melee blow");
    assert!(on.2 < off.2, "a weaker shot");
}

/// An easier AI's units are weaker, and barbarians weigh the strength the fight will use.
#[test]
fn barbarians_weigh_an_easier_ais_weaker_units() {
    use crate::state::AiDifficulty;
    let mut s = peaceful();
    let raider = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    let melee = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(4, 5));
    let at_level = |level| {
        let mut s = s.clone();
        s.setup.players[0].is_human = false;
        s.players[0].is_human = false;
        s.setup.players[0].difficulty = level;
        let (r, at) = (&s.units[&raider], s.units[&raider].pos);
        (
            defence_of(&s, &s.units[&melee]),
            blow(&s, &s.units[&melee], r, at),
            blow(&s, &s.units[&archer], r, at),
        )
    };
    let (normal, very_easy) = (
        at_level(AiDifficulty::Normal),
        at_level(AiDifficulty::VeryEasy),
    );
    let cut = crate::handicap::strength_change(
        crate::handicap::Handicap::of(AiDifficulty::VeryEasy).strength,
        data::unit_stats(UnitKind::Spearman).strength,
    );
    assert!(cut < 0);
    assert_eq!(very_easy.0, normal.0 + cut);
    assert!(very_easy.1 < normal.1, "a weaker melee blow");
    assert!(very_easy.2 < normal.2, "a weaker shot");
}

/// On an easier level barbarians are weaker, and they plan with the strength they will fight with.
#[test]
fn barbarians_plan_with_their_own_weaker_strength_on_an_easier_level() {
    use crate::state::AiDifficulty;
    let mut s = peaceful();
    let raider = spawn(&mut s, UnitKind::Spearman, hex(6, 5));
    let shooter = spawn(&mut s, UnitKind::Archer, hex(7, 5));
    let at_level = |level| {
        let mut s = s.clone();
        s.setup.players[1].is_human = false;
        s.players[1].is_human = false;
        s.setup.players[1].difficulty = level;
        s.setup.players[0].is_human = true;
        s.players[0].is_human = true;
        s
    };
    let strengths = |s: &GameState| {
        let (r, a) = (&s.units[&raider], &s.units[&shooter]);
        [attack_of(s, r), attack_of(s, a), stand(s, r, r.pos)]
    };
    let normal = at_level(AiDifficulty::Normal);
    for level in [AiDifficulty::Easy, AiDifficulty::VeryEasy] {
        let very_easy = at_level(level);
        let cut = |base| {
            let percent = crate::handicap::Handicap::of(level).strength;
            crate::handicap::strength_change(percent, base)
        };
        let (spear, bow) = (
            data::unit_stats(UnitKind::Spearman).strength,
            data::unit_stats(UnitKind::Archer).ranged,
        );
        assert!(cut(spear) < 0 && cut(bow) < 0);
        let before = strengths(&normal);
        assert_eq!(
            strengths(&very_easy),
            [
                before[0] + cut(spear),
                before[1] + cut(bow),
                before[2] + cut(spear)
            ],
            "{level:?}"
        );
    }
}
