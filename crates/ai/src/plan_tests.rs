//! Goal-driven plans (`plan.rs`) and Settler risk, end to end where the rule lives in core.

use crate::fixture::{ENEMY, ME, ViewBuilder, off};
use crate::plan::{BlockReason, Plan, PlanEvent, PlanKind};
use crate::{Brain, Knobs, ScriptedBrain};
use legatum_core::state::GameSetup;
use legatum_core::{
    AiDifficulty, CityId, Event, GameState, Hex, Order, PlayerId, ProductionItem, UnitKind,
    game::spawn_unit, new_game, player_view, resolve_turn,
};
use std::collections::BTreeMap;

const RIVAL: PlayerId = PlayerId(1);

/// A few turns of an all-AI game, so capitals stand.
fn early_game(seed: u64) -> GameState {
    let mut state = {
        let mut setup = GameSetup::all_ai(seed);
        // These tactical fixtures keep their original roster as new factions join the lobby.
        let roster = [
            legatum_core::Faction::Switzerland,
            legatum_core::Faction::India,
            legatum_core::Faction::Byzantium,
            legatum_core::Faction::Germany,
            legatum_core::Faction::Celts,
            legatum_core::Faction::Mongols,
            legatum_core::Faction::Sparta,
            legatum_core::Faction::Athens,
        ];
        for (i, player) in setup.players.iter_mut().enumerate() {
            player.faction = roster[(seed as usize % roster.len() + i) % roster.len()];
        }
        new_game(&setup)
    };
    let mut brains: Vec<ScriptedBrain> = state
        .players
        .iter()
        .map(|p| ScriptedBrain::with_difficulty(p.faction, seed, p.id, AiDifficulty::Easy))
        .collect();
    for _ in 0..4 {
        let orders: BTreeMap<_, _> = brains
            .iter_mut()
            .map(|b| (b.player, b.orders(&player_view(&state, b.player))))
            .collect();
        state = resolve_turn(&state, &orders).0;
    }
    state
}

/// Give `player` `vp` from finished missions: the early ones for good, the rest held in its
/// capital.
fn give_current_vp(state: &mut GameState, player: PlayerId, vp: u32) {
    use legatum_core::missions::{HELD_FROM, Slot};
    let early = Slot::all().filter(|s| s.chapter < HELD_FROM).count() as u32;
    legatum_core::missions::fixture::score(state, player, vp.min(early));
    let record = state
        .player(player)
        .missions
        .values()
        .next()
        .expect("a finished mission")
        .clone();
    for slot in Slot::all()
        .filter(|s| s.held())
        .take(vp.saturating_sub(early) as usize)
    {
        state
            .player_mut(player)
            .missions
            .insert(slot.key(), record.clone());
    }
}

/// An unowned land tile and a neighbour, far from every city and unit.
fn open_ground(state: &GameState) -> (Hex, Hex) {
    let clear = |h: Hex| {
        state.map.get(h).is_some_and(|t| {
            t.owner.is_none() && t.terrain.is_land() && t.terrain.move_cost().is_some()
        }) && state.cities.values().all(|c| c.pos.distance(h) > 4)
            && state.units.values().all(|u| u.pos.distance(h) > 4)
    };
    state
        .map
        .hexes()
        .filter(|h| clear(*h))
        .find_map(|h| {
            h.neighbors()
                .into_iter()
                .find(|n| clear(*n))
                .map(|n| (h, n))
        })
        .expect("open ground")
}

fn normal(state: &GameState, player: PlayerId) -> ScriptedBrain {
    ScriptedBrain::with_difficulty(
        state.player(player).faction,
        711,
        player,
        AiDifficulty::Normal,
    )
}

#[test]
fn normal_snipes_an_exposed_settler_with_a_surprise_war_and_then_seeks_peace() {
    let mut state = early_game(711);
    let (site, beside) = open_ground(&state);
    let settler = spawn_unit(&mut state, RIVAL, UnitKind::Settler, site);
    let spearman = spawn_unit(&mut state, ME, UnitKind::Spearman, beside);
    let rival = state.player(RIVAL).team;
    let view = player_view(&state, ME);
    assert!(!view.at_war(ME, RIVAL));
    let mut brain = normal(&state, ME);
    let orders = brain.orders(&view);
    assert!(
        orders.contains(&Order::DeclareWar {
            against: rival,
            breach: false
        }),
        "{orders:?}"
    );
    assert!(orders.contains(&Order::MoveUnit {
        unit: spearman,
        to: site
    }));
    let snipe = brain.plan_events().iter().rev().find_map(|e| match e {
        PlanEvent::Switch { to, terms, .. } => Some((to.clone(), terms.clone())),
        PlanEvent::BlockedExpense { .. } => None,
    });
    let (kind, terms) = snipe.expect("a plan switch");
    assert!(matches!(kind, PlanKind::Snipe { settler: s, .. } if s == settler));
    assert!(
        terms
            .iter()
            .any(|(name, v)| name == "a city and its denial" && *v > 0)
    );
    // Core resolves the surprise war before movement: the step pins and captures it.
    let (next, events) = resolve_turn(&state, &BTreeMap::from([(ME, orders)]));
    assert!(events.iter().any(
        |e| matches!(e, Event::SettlerCaptured { unit, to, .. } if *unit == settler && *to == ME)
    ));
    assert_eq!(next.units[&settler].owner, ME);
    // The next plan ends the snipe for its reason and wants peace with the victim.
    let view = player_view(&next, ME);
    let _ = brain.orders(&view);
    let last = brain.plan_events().last().cloned();
    assert!(
        matches!(
            last,
            Some(PlanEvent::Switch {
                reason: crate::plan::PlanReason::SettlerTaken,
                ..
            })
        ),
        "{last:?}"
    );
}

#[test]
fn a_guarded_settler_is_not_sniped_and_easy_difficulty_never_plans() {
    let mut state = early_game(711);
    let (site, beside) = open_ground(&state);
    spawn_unit(&mut state, RIVAL, UnitKind::Settler, site);
    spawn_unit(&mut state, ME, UnitKind::Spearman, beside);
    let guard = site
        .neighbors()
        .into_iter()
        .find(|h| *h != beside && state.map.get(*h).is_some_and(|t| t.terrain.is_land()))
        .unwrap();
    let unguarded = state.clone();
    spawn_unit(&mut state, RIVAL, UnitKind::Spearman, guard);
    let orders = normal(&state, ME).orders(&player_view(&state, ME));
    assert!(!orders.iter().any(|o| matches!(o, Order::DeclareWar { .. })));
    let mut easy =
        ScriptedBrain::with_difficulty(unguarded.player(ME).faction, 711, ME, AiDifficulty::Easy);
    let orders = easy.orders(&player_view(&unguarded, ME));
    assert!(!orders.iter().any(|o| matches!(o, Order::DeclareWar { .. })));
    assert!(easy.plan_events().is_empty());
}

#[test]
fn plan_memory_defaults_in_old_saves_and_round_trips() {
    let old: crate::CampaignMemory =
        serde_json::from_str(r#"{"active":null,"paused":null,"held_capture":null,"events":[]}"#)
            .unwrap();
    assert!(old.plan.active.is_none() && old.plan.events.is_empty() && old.captured_from.is_none());
    let old_held: crate::CampaignMemory =
        serde_json::from_str(r#"{"active":null,"paused":null,"held_capture":[2,[1]],"events":[]}"#)
            .unwrap();
    assert_eq!(
        old_held.held_capture,
        Some((CityId(2), vec![legatum_core::UnitId(1)]))
    );
    assert_eq!(old_held.captured_from, None);
    let mut memory = crate::CampaignMemory::default();
    memory.plan.active = Some(Plan {
        kind: PlanKind::Campaign {
            against: legatum_core::TeamId(2),
            target: CityId(9),
        },
        start_turn: 4,
        review_turn: 14,
        reserve: 30,
        value: 120,
        terms: vec![("capture at 70%".into(), 150)],
        breach: false,
        misses: 0,
    });
    memory.plan.events.push(PlanEvent::BlockedExpense {
        turn: 4,
        city: CityId(1),
        item: ProductionItem::Unit {
            unit: UnitKind::Spearman,
        },
        cost: 40,
        reason: BlockReason::PlanReserve,
    });
    let json = serde_json::to_string(&memory).unwrap();
    assert!(json.contains(r#""kind":"blocked_expense""#));
    assert_eq!(
        serde_json::from_str::<crate::CampaignMemory>(&json).unwrap(),
        memory
    );
}

#[test]
fn the_plan_reserve_withdraws_discretionary_purchases_and_logs_them() {
    let item = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let view = ViewBuilder::new(20, 12)
        .city_with_detail(1, ME, Hex::new(4, 5), 3)
        .producing(1, item, 40)
        .gold(60)
        .build();
    let mut p = crate::scripted::Planner::new(
        &view,
        Knobs::for_faction(view.faction_of(ME)),
        view.faction_of(ME),
        7,
    );
    p.plan_routing = true;
    p.campaigns.plan.active = Some(Plan {
        kind: PlanKind::Economy,
        start_turn: 1,
        review_turn: 10,
        reserve: 50,
        value: 0,
        terms: Vec::new(),
        breach: false,
        misses: 0,
    });
    let buy = Order::BuyItem {
        city: CityId(1),
        item,
    };
    p.orders.push(buy.clone());
    p.gold_left = 20;
    // Emergency defense is protected; an ordinary purchase is not.
    p.veto_plan_reserve(std::slice::from_ref(&buy));
    assert!(p.orders.contains(&buy));
    p.veto_plan_reserve(&[]);
    assert!(!p.orders.contains(&buy));
    assert_eq!(p.gold_left, 60);
    assert_eq!(p.campaigns.plan.blocked_expenses, 1);
    assert!(matches!(
        p.campaigns.plan.events[..],
        [PlanEvent::BlockedExpense {
            reason: BlockReason::PlanReserve,
            cost: 40,
            ..
        }]
    ));
}

#[test]
fn settler_trip_risk_prices_who_can_reach_the_route() {
    let from = Hex::new(4, 6);
    let to = Hex::new(12, 6);
    let base = ViewBuilder::new(30, 14)
        .city_with_detail(1, ME, Hex::new(2, 6), 3)
        .unit(1, ME, UnitKind::Settler, from);
    let quiet = base.build();
    let mut p = crate::scripted::Planner::new(
        &quiet,
        Knobs::for_faction(quiet.faction_of(ME)),
        quiet.faction_of(ME),
        7,
    );
    p.difficulty = AiDifficulty::Normal;
    assert_eq!(p.settler_trip_risk(from, to), 0);
    // An enemy (legacy fixtures are at war with everyone) beside the route prices it high;
    // the same unit far off the route doesn't count.
    let near = ViewBuilder::new(30, 14)
        .city_with_detail(1, ME, Hex::new(2, 6), 3)
        .unit(1, ME, UnitKind::Settler, from)
        .unit(50, ENEMY, UnitKind::Spearman, Hex::new(8, 9))
        .build();
    let mut p = crate::scripted::Planner::new(
        &near,
        Knobs::for_faction(near.faction_of(ME)),
        near.faction_of(ME),
        7,
    );
    p.difficulty = AiDifficulty::Normal;
    assert!(p.settler_trip_risk(from, to) >= p.decisions.settler_risk_escort);
    let far = ViewBuilder::new(30, 14)
        .city_with_detail(1, ME, Hex::new(2, 6), 3)
        .unit(1, ME, UnitKind::Settler, from)
        .unit(50, ENEMY, UnitKind::Spearman, Hex::new(25, 12))
        .build();
    let mut p = crate::scripted::Planner::new(
        &far,
        Knobs::for_faction(far.faction_of(ME)),
        far.faction_of(ME),
        7,
    );
    p.difficulty = AiDifficulty::Normal;
    assert_eq!(p.settler_trip_risk(from, to), 0);
}

/// A Hold plan (Normal+Search) on an empty, threatened city: the nearest unit that can arrive
/// this turn moves in; with none in reach, a defender is bought.
#[test]
fn a_hold_plan_garrisons_its_city_by_moving_or_buying() {
    let home = Hex::new(8, 6);
    let hold = |v: &legatum_core::PlayerView| {
        let mut p = crate::scripted::Planner::new(
            v,
            Knobs::for_faction(v.faction_of(ME)),
            v.faction_of(ME),
            7,
        );
        p.difficulty = AiDifficulty::Normal;
        p.plan_routing = true;
        p.campaigns.plan.active = Some(Plan {
            kind: PlanKind::Hold { city: CityId(1) },
            start_turn: v.turn,
            review_turn: v.turn + 10,
            reserve: 0,
            value: 0,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        p.execute_hold();
        p.orders
    };
    let v = ViewBuilder::new(20, 14)
        .city(1, ME, home, 3)
        .unit(5, ME, UnitKind::Spearman, Hex::new(9, 6))
        .unit(9, ENEMY, UnitKind::Spearman, Hex::new(11, 6))
        .build();
    assert!(
        hold(&v)
            .iter()
            .any(|o| matches!(o, Order::MoveUnit { unit, to } if unit.0 == 5 && *to == home)),
        "{:?}",
        hold(&v)
    );
    let mut far = ViewBuilder::new(20, 14)
        .city(1, ME, home, 3)
        .unit(9, ENEMY, UnitKind::Spearman, Hex::new(11, 6))
        .build();
    far.economy.gold = 500;
    for o in &mut far.cities[0].detail.as_mut().unwrap().options {
        if matches!(o.item, ProductionItem::Unit { .. }) {
            o.buy_cost = Some(2 * o.cost);
        }
    }
    let orders = hold(&far);
    assert!(
        orders.iter().any(|o| matches!(
            o,
            Order::BuyItem {
                city: CityId(1),
                item: ProductionItem::Unit { .. }
            }
        )),
        "{orders:?}"
    );
}

#[test]
fn normal_goes_to_war_against_a_rival_counting_down_to_victory() {
    let mut state = early_game(711);
    let rival = state.player(RIVAL).team;
    // Our army stands near the rival's capital, so a war can reach it.
    let capital = state.cities_of(RIVAL).next().expect("rival capital").pos;
    let near: Vec<Hex> = capital
        .ring(2)
        .into_iter()
        .filter(|h| {
            state
                .map
                .get(*h)
                .is_some_and(|t| t.terrain.is_land() && t.terrain.move_cost().is_some())
                && state.units.values().all(|u| u.pos != *h)
        })
        .take(3)
        .collect();
    for h in &near {
        spawn_unit(&mut state, ME, UnitKind::Spearman, *h);
    }
    // The opening is played by AIs, so the rival's Spearman may be out, with a march queued. Keep
    // it home: a capital left to one Archer is itself a reason for war.
    for u in state.units.values_mut() {
        if u.owner == RIVAL && u.kind == UnitKind::Spearman {
            u.pos = capital;
            u.goto = None;
        }
    }
    spawn_unit(&mut state, RIVAL, UnitKind::Archer, capital);
    // One quiet turn, so our soldiers have seen the capital.
    state = resolve_turn(&state, &BTreeMap::new()).0;
    let declares = |state: &GameState| {
        let view = player_view(state, ME);
        let mut brain = normal(state, ME);
        let orders = brain.orders(&view);
        orders.contains(&Order::DeclareWar {
            against: rival,
            breach: false,
        })
    };
    assert!(!declares(&state), "no reason for war at turn 5");
    // Past the current 10-VP target.
    give_current_vp(&mut state, RIVAL, 11);
    assert_eq!(legatum_core::scoring::team_vp(&state, rival), 11);
    state.vp_holds.insert(rival, 2);
    state.fought.insert(rival);
    assert!(
        declares(&state),
        "a holder two turns into its countdown is fought"
    );
}

/// Playtest 8.4: a 7-VP leader was never fought before its hold, and a containment war did
/// nothing. Normal now contains the strict leader at 70% of its target and marches on it.
#[test]
fn normal_contains_a_runaway_leader_before_its_hold_and_marches_on_it() {
    let mut state = early_game(715);
    // Clear the Celts' starting barbarian camp so its guard does not chase the test's spotter
    // Scout out of sight of the leader's capital.
    state.barbarians = None;
    state.units.retain(|_, u| !u.owner.is_barbarian());
    let rival = state.player(RIVAL).team;
    let capital = state.cities_of(RIVAL).next().expect("rival capital").pos;
    let open = |state: &GameState, h: Hex| {
        state.map.get(h).is_some_and(|t| {
            t.terrain.is_land() && t.terrain.move_cost().is_some() && t.owner.is_none()
        }) && state.units.values().all(|u| u.pos != h)
            && state.cities.values().all(|c| c.pos.distance(h) > 1)
    };
    // A Scout that has seen the capital, and a field army six hexes out.
    let scout_at = capital
        .ring(2)
        .into_iter()
        .find(|h| open(&state, *h))
        .expect("scout tile");
    spawn_unit(&mut state, ME, UnitKind::Scout, scout_at);
    let army: Vec<Hex> = capital
        .ring(7)
        .into_iter()
        .filter(|h| open(&state, *h))
        .take(3)
        .collect();
    assert_eq!(army.len(), 3);
    for h in &army {
        spawn_unit(&mut state, ME, UnitKind::Spearman, *h);
    }
    state = resolve_turn(&state, &BTreeMap::new()).0;
    // The rival leads on 7 of 10.
    give_current_vp(&mut state, RIVAL, 7);
    assert_eq!(legatum_core::scoring::team_vp(&state, rival), 7);
    // A treasury that funds the war.
    state.player_mut(ME).gold = 400;
    let declaration = Order::DeclareWar {
        against: rival,
        breach: false,
    };
    let mut off = normal(&state, ME);
    off.decisions.contain_leader_percent = 0;
    off.decisions.contain_share = 0;
    off.decisions.vp_race = 0;
    off.decisions.vp_denial = 0;
    off.decisions.vp_hold_break = 0;
    off.decisions.vp_peace = 0;
    assert!(
        !off.orders(&player_view(&state, ME)).contains(&declaration),
        "the old pricing leaves a 7-VP leader alone"
    );
    let mut brain = normal(&state, ME);
    // The fixture's Scout is the army's eyes on the leader's capital. With `scout_find` it would
    // go exploring for the three rivals this four-empire lobby has not met, and the army would
    // march on a city it no longer sees; this test is about the containment war.
    brain.decisions.scout_find = 0;
    let orders = brain.orders(&player_view(&state, ME));
    assert!(
        orders.contains(&declaration),
        "{orders:?} {:?}",
        brain.plan_events()
    );
    assert!(matches!(
        brain.plan_events().last(),
        Some(PlanEvent::Switch {
            to: PlanKind::Contain { against },
            ..
        }) if *against == rival
    ));
    // At war, the field army marches on the leader's city.
    let mut orders_map = BTreeMap::new();
    orders_map.insert(ME, orders);
    state = resolve_turn(&state, &orders_map).0;
    assert!(state.teams_at_war(state.player(ME).team, rival));
    let orders = brain.orders(&player_view(&state, ME));
    let closer = orders
        .iter()
        .filter(|o| match o {
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } => {
                state.units.get(unit).is_some_and(|u| {
                    u.kind == UnitKind::Spearman && to.distance(capital) < u.pos.distance(capital)
                })
            }
            _ => false,
        })
        .count();
    // The new seeded map can put two Spearmen behind terrain while one still advances.
    assert!(closer >= 1, "the army marches: {orders:?}");
}

/// Helper for urgent-front `choose_plan` filter tests: 3 empires (ME=0, HOLDER=1, THIRD=2) on a
/// flat Grassland map with `recent_other_campaign` against `THIRD` active, a strong field army
/// beside `HOLDER`'s capital, and optional `THIRD` city/VP/hold/terrain knobs.
fn urgent_front_scenario(
    holder_vp: u32,
    holder_hold: Option<(u32, u32)>,
    wall_off_holder: bool,
    third_city_near: Option<Hex>,
) -> (GameState, CityId) {
    use legatum_core::game::blank_game;
    use legatum_core::state::Map;
    use legatum_core::{Faction, TeamId, Terrain};

    let mut setup = GameSetup::all_ai(715);
    setup.width = 24;
    setup.height = 14;
    setup.players.truncate(3);
    setup.players[0].faction = Faction::Mongols;
    setup.players[1].faction = Faction::Athens;
    setup.players[2].faction = Faction::Celts;
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.team = TeamId(i as u8);
    }
    let mut s = blank_game(&setup, Map::new(24, 14, Terrain::Grassland));
    s.turn = 80;
    let mut capitals = Vec::new();
    for (p, at) in [
        (ME, Hex::from_offset(4, 7)),
        (RIVAL, Hex::from_offset(10, 7)),
        (
            PlayerId(2),
            third_city_near.unwrap_or(Hex::from_offset(20, 7)),
        ),
    ] {
        let settler = spawn_unit(&mut s, p, UnitKind::Settler, at);
        let city = legatum_core::rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        capitals.push(city);
    }
    // Give ME a second city and a solid economy/treasury so war costs don't drown out plans.
    let settler2 = spawn_unit(&mut s, ME, UnitKind::Settler, Hex::from_offset(2, 4));
    legatum_core::rules::cities::found_city(&mut s, settler2, &mut vec![]).unwrap();
    // Give RIVAL a second city so conquering its capital is a high-value Campaign.
    let rival_s2 = spawn_unit(&mut s, RIVAL, UnitKind::Settler, Hex::from_offset(14, 4));
    legatum_core::rules::cities::found_city(&mut s, rival_s2, &mut vec![]).unwrap();
    // Field army right outside RIVAL's capital at (10, 7).
    for pos in [
        Hex::from_offset(7, 6),
        Hex::from_offset(7, 7),
        Hex::from_offset(7, 8),
        Hex::from_offset(8, 6),
        Hex::from_offset(8, 8),
    ] {
        spawn_unit(&mut s, ME, UnitKind::Pikeman, pos);
    }
    spawn_unit(&mut s, ME, UnitKind::Crossbowman, Hex::from_offset(6, 7));
    if wall_off_holder {
        // Impassable mountain barrier separating ME's army from RIVAL's land.
        for r in 0..14 {
            let h = Hex::from_offset(9, r);
            if s.city_at(h).is_none() && s.units.values().all(|u| u.pos != h) {
                s.map.get_mut(h).unwrap().terrain = Terrain::Mountains;
            }
        }
    }
    s.players[0].gold = 600;
    s.players[1].gold = 100;
    s.players[2].gold = 100;
    if holder_vp > 0 {
        give_current_vp(&mut s, RIVAL, holder_vp);
    }
    if let Some((turns_held, _)) = holder_hold {
        s.vp_holds.insert(TeamId(1), turns_held);
        s.fought.insert(TeamId(1));
    }
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    legatum_core::visibility::update_explored(&mut s);
    for i in 0..s.map.len() {
        s.players[0].explored.set(i);
    }
    (s, capitals[2])
}

fn planner_with_recent_other_campaign<'a>(
    view: &'a legatum_core::PlayerView,
    other_team: legatum_core::TeamId,
    other_city: CityId,
) -> crate::scripted::Planner<'a> {
    use crate::plan::PlanReason;
    let mut p = crate::scripted::Planner::new(
        view,
        Knobs::for_faction(legatum_core::Faction::Mongols),
        legatum_core::Faction::Mongols,
        7,
    );
    p.difficulty = AiDifficulty::Normal;
    p.plan_routing = true;
    p.campaigns.plan.events.push(PlanEvent::Switch {
        turn: view.turn.saturating_sub(2),
        from: None,
        to: PlanKind::Campaign {
            against: other_team,
            target: other_city,
        },
        value: 300,
        chance: 2000,
        reason: PlanReason::Start,
        terms: Vec::new(),
    });
    p
}

#[test]
fn urgent_front_keeps_top_campaign_against_holder_despite_recent_other_campaign() {
    use legatum_core::TeamId;
    let (s, third_city) = urgent_front_scenario(10, Some((2, 10)), false, None);
    let view = player_view(&s, ME);
    let mut p = planner_with_recent_other_campaign(&view, TeamId(2), third_city);
    let candidates = p.plan_candidates();
    let top = candidates.iter().max_by_key(|c| c.value).expect("top");
    assert!(
        matches!(top.kind, PlanKind::Campaign { against, .. } if against == TeamId(1)),
        "expected Campaign on holder to rank first, got {top:?} among {candidates:?}"
    );
    p.choose_plan();
    let active = p.campaigns.plan.active.expect("active plan");
    assert_eq!(
        active.kind.war_target(),
        Some(TeamId(1)),
        "War plan against holder must survive recent_other_campaign: {active:?}"
    );
}

#[test]
fn urgent_front_does_not_pit_campaign_and_contain_against_same_holder() {
    use legatum_core::TeamId;
    let (s, third_city) = urgent_front_scenario(10, Some((2, 10)), false, None);
    let view = player_view(&s, ME);
    // Find the exact `contain_share` where Contain and Campaign on the same holder sit strictly
    // within 100 of each other while staying >= 100 above every non-Team-1 candidate.
    let mut found = false;
    for share in (20..=2000).step_by(20) {
        let mut p = planner_with_recent_other_campaign(&view, TeamId(2), third_city);
        p.decisions.contain_share = share;
        let candidates = p.plan_candidates();
        let top = candidates.iter().max_by_key(|c| c.value).expect("top");
        let second_same = candidates
            .iter()
            .filter(|c| c.kind != top.kind && c.kind.war_target() == Some(TeamId(1)))
            .map(|c| c.value)
            .max();
        let best_other = candidates
            .iter()
            .filter(|c| c.kind.war_target() != Some(TeamId(1)))
            .map(|c| c.value)
            .max()
            .unwrap_or(0);
        if top.kind.war_target() == Some(TeamId(1))
            && second_same.is_some_and(|v2| top.value - v2 < 100)
            && top.value >= best_other + 100
        {
            p.choose_plan();
            let active = p.campaigns.plan.active.expect("active plan");
            assert_eq!(
                active.kind.war_target(),
                Some(TeamId(1)),
                "Campaign and Contain on same holder within 100 must still be urgent (share={share}): {active:?}"
            );
            found = true;
            break;
        }
    }
    assert!(
        found,
        "must construct a holder position where Campaign and Contain are within 100 of each other"
    );
}

#[test]
fn urgent_front_still_filters_campaign_against_non_contender() {
    use legatum_core::TeamId;
    // Same position as holder test, except RIVAL is only at 3 of 10 VP and has no Hold, while
    // Team 2 leads on 5 VP so RIVAL fails every branch of the race test.
    let (mut s, third_city) = urgent_front_scenario(3, None, false, None);
    give_current_vp(&mut s, PlayerId(2), 5);
    let view = player_view(&s, ME);
    let mut p = planner_with_recent_other_campaign(&view, TeamId(2), third_city);
    let candidates = p.plan_candidates();
    let top = candidates.iter().max_by_key(|c| c.value).expect("top");
    assert!(
        matches!(top.kind, PlanKind::Campaign { against, .. } if against == TeamId(1))
            && top.value >= 100,
        "expected Campaign on 3-VP rival to be a strong top candidate before filtering: {top:?}"
    );
    p.choose_plan();
    let active = p.campaigns.plan.active.expect("active plan");
    assert_ne!(
        active.kind.war_target(),
        Some(TeamId(1)),
        "non-contender Campaign must still be filtered by recent_other_campaign: {active:?}"
    );
}

#[test]
fn urgent_front_requires_reachable_war_force_by_hold_deadline() {
    use legatum_core::TeamId;
    let (s, third_city) = urgent_front_scenario(10, Some((8, 10)), true, None);
    let view = player_view(&s, ME);
    let mut p = planner_with_recent_other_campaign(&view, TeamId(2), third_city);
    assert!(
        !p.reachable_war_force_by(TeamId(1), 2),
        "walled-off army must not be reachable within hold deadline"
    );
    let candidates = p.plan_candidates();
    assert!(
        candidates
            .iter()
            .any(|c| c.kind.war_target() == Some(TeamId(1)) && c.value >= 100),
        "holder candidate must exist before reachable_war_force_by check: {candidates:?}"
    );
    p.choose_plan();
    let active = p.campaigns.plan.active.expect("active plan");
    assert_ne!(
        active.kind.war_target(),
        Some(TeamId(1)),
        "unreachable holder must not pass urgent_front: {active:?}"
    );
}

#[test]
fn urgent_front_requires_margin_over_third_empire_war_plan() {
    use legatum_core::game::blank_game;
    use legatum_core::state::Map;
    use legatum_core::{Faction, TeamId, Terrain};

    // Two symmetric Victory Holders (Team 1 and Team 2) at equal distance from our army:
    // Team 1 has 1 extra turn on its hold so it ranks first, but Team 2's War plan sits strictly
    // within 100 of Team 1's, so `urgent_front` must NOT fire for Team 1.
    let mut setup = GameSetup::all_ai(715);
    setup.width = 24;
    setup.height = 16;
    setup.players.truncate(3);
    setup.players[0].faction = Faction::Mongols;
    setup.players[1].faction = Faction::Athens;
    setup.players[2].faction = Faction::Athens;
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.team = TeamId(i as u8);
    }
    let mut s = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
    s.turn = 80;
    let mut capitals = Vec::new();
    for (p, at) in [
        (ME, Hex::from_offset(4, 8)),
        (RIVAL, Hex::from_offset(10, 5)),
        (PlayerId(2), Hex::from_offset(10, 11)),
    ] {
        let settler = spawn_unit(&mut s, p, UnitKind::Settler, at);
        let city = legatum_core::rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        capitals.push(city);
    }
    let s_me2 = spawn_unit(&mut s, ME, UnitKind::Settler, Hex::from_offset(2, 4));
    legatum_core::rules::cities::found_city(&mut s, s_me2, &mut vec![]).unwrap();
    for pos in [
        Hex::from_offset(7, 7),
        Hex::from_offset(7, 8),
        Hex::from_offset(7, 9),
        Hex::from_offset(8, 7),
        Hex::from_offset(8, 9),
    ] {
        spawn_unit(&mut s, ME, UnitKind::Pikeman, pos);
    }
    spawn_unit(&mut s, ME, UnitKind::Crossbowman, Hex::from_offset(6, 8));
    s.players[0].gold = 600;
    give_current_vp(&mut s, RIVAL, 10);
    give_current_vp(&mut s, PlayerId(2), 10);
    s.vp_holds.insert(TeamId(1), 1);
    s.fought.insert(TeamId(1));
    s.vp_holds.insert(TeamId(2), 1);
    s.fought.insert(TeamId(2));
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    legatum_core::visibility::update_explored(&mut s);
    for i in 0..s.map.len() {
        s.players[0].explored.set(i);
    }

    let view = player_view(&s, ME);
    let probe = planner_with_recent_other_campaign(&view, TeamId(2), capitals[2]);
    let candidates = probe.plan_candidates();
    let top = candidates.iter().max_by_key(|c| c.value).expect("top");
    let top_team = top.kind.war_target().expect("top War target");
    let (other_team, other_city) = if top_team == TeamId(1) {
        (TeamId(2), capitals[2])
    } else {
        (TeamId(1), capitals[1])
    };
    let best_other = candidates
        .iter()
        .filter(|c| c.kind.war_target() == Some(other_team))
        .map(|c| c.value)
        .max()
        .expect("third-empire War candidate");
    assert!(
        top.value >= 100 && top.value < best_other + 100,
        "third-empire War candidate must sit within 100 of top (top={}, other={})",
        top.value,
        best_other
    );
    let mut p = planner_with_recent_other_campaign(&view, other_team, other_city);
    p.choose_plan();
    let active = p.campaigns.plan.active.expect("active plan");
    assert_ne!(
        active.kind.war_target(),
        Some(top_team),
        "third-empire War plan within 100 must prevent urgent_front on {top_team:?}: {active:?}"
    );
}

#[test]
fn era_terms_reward_a_lead_and_charge_a_deficit_toward_a_war_target() {
    use legatum_core::TeamId;
    let rival_team = TeamId(2);
    let terms = |my_era: u8, their_era: u8, first: bool, deficit: bool| {
        let mut view = ViewBuilder::new(16, 16)
            .city(1, ME, Hex::from_offset(4, 4), 3)
            .era_of(2, their_era)
            .build();
        view.research.era = my_era;
        if first {
            view.research.era_firsts.push((my_era, ME));
        }
        let p = crate::scripted::Planner::new(
            &view,
            Knobs::for_faction(legatum_core::Faction::Switzerland),
            legatum_core::Faction::Switzerland,
            1,
        );
        let mut terms = Vec::new();
        p.era_terms(rival_team, deficit, &mut terms);
        terms
    };
    // Level: nothing.
    assert!(terms(2, 2, false, true).is_empty());
    // One era ahead is a window; the first into the era is worth a little more.
    let ahead = terms(2, 1, false, true);
    let first = terms(2, 1, true, true);
    assert_eq!(ahead[0].0, "era lead");
    assert!(
        ahead[0].1 > 0 && first[0].1 > ahead[0].1,
        "{ahead:?} {first:?}"
    );
    // The lead is capped at two eras.
    assert_eq!(terms(4, 0, false, true)[0].1, terms(2, 0, false, true)[0].1);
    // Behind is a threat for a campaign but not for containment.
    let behind = terms(1, 3, false, true);
    assert_eq!(behind[0].0, "era deficit");
    assert!(behind[0].1 < 0);
    assert!(terms(1, 3, false, false).is_empty());
}

/// Idea 24d: under VP v2 population and territory are 0 for every team, so a projection that
/// moves them for the capturer alone handed it a 100% share of both. A lost
/// city moves only the city count.
#[test]
fn a_lost_city_does_not_swing_unread_facts() {
    use legatum_core::{Faction, TeamId};
    let view = ViewBuilder::new(16, 16)
        .city(1, ME, Hex::from_offset(4, 4), 3)
        .city(2, ME, Hex::from_offset(6, 4), 2)
        .city(3, ENEMY, Hex::from_offset(12, 4), 4)
        .build();
    // Isolate the guard's behavior on the older public-information view, where neither
    // population nor territory could be read. Current WinFacts reconstructs both from
    // observed cities and tiles.
    let mut facts = crate::winchance::WinFacts::of(&view).refined();
    for team in &mut facts.teams {
        team.population = 0;
        team.territory = 0;
    }
    assert!(!facts.extent_known());
    let p = crate::scripted::Planner::new(
        &view,
        Knobs::for_faction(Faction::Mongols),
        Faction::Mongols,
        1,
    );
    let lost = p.city_lost(&facts, TeamId(2));
    assert!(
        lost.chance() < facts.chance(),
        "losing a city still costs something"
    );
    assert!(!lost.extent_known(), "the unread facts stay unread");
}

/// Idea 24a, 24b: a rival city out of sight for longer than the gene's turns is stale (and
/// priced aged); one in sight, one not yet old, and one first noted just now are not.
#[test]
fn a_rival_city_not_seen_for_a_long_time_is_stale_and_priced_aged() {
    use legatum_core::Faction;
    let mut view = ViewBuilder::new(16, 16)
        .city(1, ME, Hex::from_offset(4, 4), 3)
        .city(2, ENEMY, Hex::from_offset(12, 4), 3)
        .city(3, ENEMY, Hex::from_offset(12, 8), 3)
        .city(4, ENEMY, Hex::from_offset(12, 12), 3)
        .era_of(2, 4)
        .build();
    view.turn = 120;
    for id in [2, 3] {
        view.cities
            .iter_mut()
            .find(|c| c.id == CityId(id))
            .unwrap()
            .visible = false;
    }
    let mut p = crate::scripted::Planner::new(
        &view,
        Knobs::for_faction(Faction::Mongols),
        Faction::Mongols,
        1,
    );
    p.decisions.stale_intel = 15;
    p.campaigns.city_seen.insert(CityId(2), 48);
    p.campaigns.city_seen.insert(CityId(3), 112);
    let city = |id: u32| view.cities.iter().find(|c| c.id == CityId(id)).unwrap();
    assert!(p.stale_city(city(2)), "seen 72 turns ago");
    assert!(!p.stale_city(city(3)), "seen 8 turns ago");
    assert!(!p.stale_city(city(4)), "in sight");
    let aged = p.aged_city(city(2)).expect("stale");
    assert!(aged.walls && aged.population > 3 && aged.strength > city(2).strength);
    assert!(p.aged_city(city(3)).is_none());
    p.decisions.stale_intel = 0;
    assert!(!p.stale_city(city(2)), "the gene is off");
}

/// Idea 24a: a new war on a stale picture is not offered; the same city in sight is.
#[test]
fn no_new_campaign_is_offered_on_a_stale_picture() {
    use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState};
    use legatum_core::{Faction, TeamId};
    let near = Hex::from_offset(8, 4);
    let build = |visible: bool| {
        let mut view = ViewBuilder::new(16, 16)
            .city(1, ME, Hex::from_offset(4, 4), 3)
            .city(2, ENEMY, near, 3)
            .unit(10, ME, UnitKind::Spearman, Hex::from_offset(6, 4))
            .unit(11, ME, UnitKind::Spearman, Hex::from_offset(6, 5))
            .unit(12, ME, UnitKind::Archer, Hex::from_offset(5, 4))
            .build();
        view.turn = 120;
        view.diplomacy.legacy = false;
        view.diplomacy.relations.push(Relation {
            a: TeamId(0),
            b: TeamId(2),
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: Vec::new(),
        });
        view.diplomacy.actions.push(DiplomaticAction {
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against: TeamId(2),
                breach: false,
            },
            effective_turn: view.turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
        });
        view.cities
            .iter_mut()
            .find(|c| c.id == CityId(2))
            .unwrap()
            .visible = visible;
        view
    };
    let outlook = |view: &legatum_core::PlayerView, gene: i32| {
        let mut p = crate::scripted::Planner::new(
            view,
            Knobs::for_faction(Faction::Mongols),
            Faction::Mongols,
            1,
        );
        p.decisions.stale_intel = gene;
        p.campaigns.city_seen.insert(CityId(2), 48);
        let city = view.cities.iter().find(|c| c.id == CityId(2)).unwrap();
        let _ = TeamId(2);
        p.campaign_outlook(city).is_some()
    };
    let hidden = build(false);
    let seen = build(true);
    assert!(outlook(&seen, 0), "the fixture offers a campaign in sight");
    assert_eq!(
        outlook(&seen, 15),
        outlook(&seen, 0),
        "in sight it is priced as before"
    );
    assert!(
        !outlook(&hidden, 15),
        "a 72-turn-old picture cannot open a war"
    );
}

/// Gene `settler_stalk`: a Scout closes on an exposed rival Settler at Peace that is beyond
/// this turn's snipe reach, without declaring; at 0 it does not.
#[test]
fn a_scout_stalks_an_exposed_rival_settler_without_declaring() {
    use legatum_core::diplomacy::DiplomaticAction;

    let mut view = ViewBuilder::new(32, 24)
        .city(1, ME, Hex::new(2, 8), 3)
        .city(2, ENEMY, Hex::new(26, 18), 3)
        .unit(1, ME, UnitKind::Scout, Hex::new(6, 8))
        .unit(50, ENEMY, UnitKind::Settler, Hex::new(13, 8))
        .build();
    view.diplomacy.legacy = false;
    let rival_team = view.team_of(ENEMY);
    view.diplomacy.actions.push(DiplomaticAction {
        new_wars: Vec::new(),
        calls: Vec::new(),
        also_agree: Vec::new(),
        order: Order::DeclareWar {
            against: rival_team,
            breach: false,
        },
        effective_turn: view.turn,
        cost: 0,
        blocked_reason: None,
        upkeep: 0,
        betrayal: false,
        betrayed_teams: Vec::new(),
    });
    for gene in [0, 3] {
        let mut p = crate::scripted::Planner::new(
            &view,
            Knobs::for_faction(view.faction_of(ME)),
            view.faction_of(ME),
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions.settler_stalk = gene;
        p.stalk_settlers();
        let moved = p.orders.iter().find_map(|o| match o {
            Order::MoveUnit { unit, to } if *unit == legatum_core::UnitId(1) => Some(*to),
            _ => None,
        });
        assert!(
            !p.orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { .. }))
        );
        if gene == 0 {
            assert_eq!(moved, None);
        } else {
            assert_eq!(moved.map(|to| to.distance(Hex::new(13, 8))), Some(1));
        }
    }
}

/// A view where ME may declare a surprise war on ENEMY (the snipe and stalk tests).
fn declarable(mut view: legatum_core::PlayerView) -> legatum_core::PlayerView {
    use legatum_core::diplomacy::DiplomaticAction;
    view.diplomacy.legacy = false;
    let rival_team = view.team_of(ENEMY);
    view.diplomacy.actions.push(DiplomaticAction {
        new_wars: Vec::new(),
        calls: Vec::new(),
        also_agree: Vec::new(),
        order: Order::DeclareWar {
            against: rival_team,
            breach: false,
        },
        effective_turn: view.turn,
        cost: 0,
        blocked_reason: None,
        upkeep: 0,
        betrayal: false,
        betrayed_teams: Vec::new(),
    });
    view
}

/// 8.9.24 Swiss review (Normal declared with a Scout three hexes off and took nothing):
/// with `settler_stalk` on, the Snipe pairs a Settler only with a unit beside it; with
/// `settler_stalk` off, the Scout two moves away is paired.
#[test]
fn a_snipe_declares_only_from_the_next_hex() {
    let far = declarable(
        ViewBuilder::new(32, 24)
            .city(1, ME, Hex::new(2, 8), 3)
            .city(2, ENEMY, Hex::new(26, 18), 3)
            .unit(1, ME, UnitKind::Scout, Hex::new(10, 8))
            .unit(50, ENEMY, UnitKind::Settler, Hex::new(13, 8))
            .build(),
    );
    let near = declarable(
        ViewBuilder::new(32, 24)
            .city(1, ME, Hex::new(2, 8), 3)
            .city(2, ENEMY, Hex::new(26, 18), 3)
            .unit(1, ME, UnitKind::Scout, Hex::new(10, 8))
            .unit(2, ME, UnitKind::Spearman, Hex::new(12, 8))
            .unit(50, ENEMY, UnitKind::Settler, Hex::new(13, 8))
            .build(),
    );
    let pair = |view: &legatum_core::PlayerView, stalk: i32| {
        let mut p = crate::scripted::Planner::new(
            view,
            Knobs::for_faction(view.faction_of(ME)),
            view.faction_of(ME),
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions.settler_stalk = stalk;
        p.snipe_targets().first().map(|(u, _)| u.id.0)
    };
    assert_eq!(pair(&far, 0), Some(1));
    assert_eq!(pair(&far, 3), None);
    assert_eq!(pair(&near, 3), Some(2));
}

/// A quiet city's garrison stalks a Settler it reaches this turn, onto the side of it away
/// from the owner's city; with `settler_stalk` off, the garrison stays.
#[test]
fn a_quiet_garrison_stalks_a_settler_from_ahead() {
    let settler = Hex::new(12, 8);
    let view = declarable(
        ViewBuilder::new(32, 24)
            .city(1, ME, Hex::new(12, 11), 3)
            .city(2, ENEMY, Hex::new(6, 8), 3)
            .unit(1, ME, UnitKind::Spearman, Hex::new(12, 11))
            .unit(50, ENEMY, UnitKind::Settler, settler)
            .build(),
    );
    for stalk in [0, 3] {
        let mut p = crate::scripted::Planner::new(
            &view,
            Knobs::for_faction(view.faction_of(ME)),
            view.faction_of(ME),
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions.settler_stalk = stalk;
        p.stalk_settlers();
        let moved = p.orders.iter().find_map(|o| match o {
            Order::MoveUnit { unit, to } if *unit == legatum_core::UnitId(1) => Some(*to),
            _ => None,
        });
        if stalk == 0 {
            assert_eq!(moved, None);
        } else {
            let to = moved.expect("the garrison stalks");
            assert_eq!(to.distance(settler), 1);
            assert!(
                to.distance(Hex::new(6, 8)) > settler.distance(Hex::new(6, 8)),
                "{to:?} is ahead of the Settler"
            );
        }
    }
}

#[test]
fn economy_plan_lock_holds_during_rival_vp_hold() {
    let mut view = ViewBuilder::new(28, 16)
        .faction(legatum_core::Faction::Celts)
        .city(1, ME, Hex::new(3, 6), 6)
        .city(2, ENEMY, Hex::new(11, 6), 8)
        .walled(2)
        .unit(10, ME, UnitKind::Spearman, Hex::new(5, 6))
        .unit(11, ME, UnitKind::Spearman, Hex::new(5, 7))
        .unit(12, ME, UnitKind::Archer, Hex::new(4, 6))
        .unit(13, ME, UnitKind::Spearman, Hex::new(6, 6))
        .unit(20, ENEMY, UnitKind::Spearman, Hex::new(11, 6))
        .gold(200)
        .build();
    view.turn = 144;
    view.diplomacy.legacy = false;
    let rival = view.team_of(ENEMY);
    view.diplomacy.met.push(rival);
    view.diplomacy
        .relations
        .push(legatum_core::diplomacy::Relation {
            a: view.team,
            b: rival,
            state: legatum_core::diplomacy::RelationState::Peace,
            effective_turn: 10,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: Vec::new(),
        });
    view.diplomacy
        .actions
        .push(legatum_core::diplomacy::DiplomaticAction {
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against: rival,
                breach: false,
            },
            effective_turn: view.turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
        });
    crate::fixture::set_armies(&mut view, &[(ME, 870), (ENEMY, 700)]);

    let choose = |with_hold: bool| {
        let mut v = view.clone();
        v.standings = [
            (v.team, ME, 4, None),
            (
                rival,
                ENEMY,
                if with_hold { 10 } else { 5 },
                with_hold.then_some(legatum_core::view::VictoryHold {
                    turns_held: 4,
                    turns_needed: 10,
                }),
            ),
        ]
        .map(
            |(team, member, vp, victory_hold)| legatum_core::view::TeamStanding {
                team,
                members: vec![member],
                vp,
                target: 10,
                victory_hold,
                fought: true,
            },
        )
        .to_vec()
        .into();
        let mut p = crate::scripted::Planner::new(
            &v,
            Knobs::for_faction(legatum_core::Faction::Celts),
            legatum_core::Faction::Celts,
            7,
        );
        p.difficulty = AiDifficulty::Normal;
        p.plan_routing = true;
        p.campaigns.plan.active = Some(Plan {
            kind: PlanKind::Economy,
            start_turn: 79,
            review_turn: 159,
            reserve: 0,
            value: 0,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        p.choose_plan();
        p.campaigns.plan.active.expect("active plan").kind
    };

    assert_eq!(
        choose(true),
        PlanKind::Economy,
        "an active rival VP hold keeps the Economy review_turn lock"
    );
    assert_eq!(
        choose(false),
        PlanKind::Economy,
        "without a rival VP hold, Economy keeps its review_turn lock"
    );
}

#[test]
fn ally_deterrence_defensive_allies_joining_exempts_hold_and_diplomatic_target_separately() {
    let ally_player = legatum_core::PlayerId(3);
    let mut view = ViewBuilder::new(40, 30)
        .faction(legatum_core::Faction::Switzerland)
        .city(1, ME, off(4, 8), 3)
        .city(2, ENEMY, off(10, 8), 3)
        .city(3, ally_player, off(8, 12), 3)
        .unit(1, ME, UnitKind::Spearman, off(5, 8))
        .unit(2, ally_player, UnitKind::Spearman, off(6, 10))
        .build();
    let me = view.team;
    let rival = view.team_of(ENEMY);
    let ally = view.team_of(ally_player);
    view.diplomacy.legacy = false;
    view.diplomacy
        .actions
        .push(legatum_core::diplomacy::DiplomaticAction {
            new_wars: vec![legatum_core::diplomacy::NewWar {
                team: ally,
                enemy: me,
            }],
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against: rival,
                breach: false,
            },
            effective_turn: view.turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
        });
    let set_standings = |v: &mut legatum_core::PlayerView,
                         rival_vp: u32,
                         hold: Option<legatum_core::view::VictoryHold>| {
        v.standings = [
            (me, ME, 2, None),
            (rival, ENEMY, rival_vp, hold),
            (ally, ally_player, 2, None),
        ]
        .map(
            |(team, member, vp, victory_hold)| legatum_core::view::TeamStanding {
                team,
                members: vec![member],
                vp,
                target: 10,
                victory_hold,
                fought: true,
            },
        )
        .to_vec()
        .into();
    };
    fn make_planner(
        v: &legatum_core::PlayerView,
        diff: AiDifficulty,
        gene: i32,
    ) -> crate::scripted::Planner<'_> {
        let mut p = crate::scripted::Planner::new(
            v,
            Knobs::for_faction(legatum_core::Faction::Switzerland),
            legatum_core::Faction::Switzerland,
            7,
        );
        p.difficulty = diff;
        p.decisions.ally_deterrence = gene;
        p
    }

    // Ordinary non-leader rival: returns `[ally]` on Normal with gene on; empty when off or Easy.
    set_standings(&mut view, 3, None);
    assert_eq!(
        make_planner(&view, AiDifficulty::Normal, 1).defensive_allies_joining(rival),
        vec![ally]
    );
    assert!(
        make_planner(&view, AiDifficulty::Normal, 0)
            .defensive_allies_joining(rival)
            .is_empty()
    );
    assert!(
        make_planner(&view, AiDifficulty::Easy, 1)
            .defensive_allies_joining(rival)
            .is_empty()
    );

    // Victory hold ONLY (ally is diplomatic_target() with an earlier hold, so
    // diplomatic_target() != Some(rival)): the rival_hold_of exemption alone clears defenders.
    let mut hold_only = view.clone();
    hold_only.standings = [
        (me, ME, 2, None),
        (
            rival,
            ENEMY,
            10,
            Some(legatum_core::view::VictoryHold {
                turns_held: 2,
                turns_needed: 10,
            }),
        ),
        (
            ally,
            ally_player,
            10,
            Some(legatum_core::view::VictoryHold {
                turns_held: 6,
                turns_needed: 10,
            }),
        ),
    ]
    .map(
        |(team, member, vp, victory_hold)| legatum_core::view::TeamStanding {
            team,
            members: vec![member],
            vp,
            target: 10,
            victory_hold,
            fought: true,
        },
    )
    .to_vec()
    .into();
    let p_hold = make_planner(&hold_only, AiDifficulty::Normal, 1);
    assert_ne!(
        p_hold.diplomatic_target(),
        Some(rival),
        "fixture must test rival_hold_of independently of diplomatic_target()"
    );
    assert!(crate::hold::rival_hold_of(&hold_only, rival).is_some());
    assert!(
        p_hold.defensive_allies_joining(rival).is_empty(),
        "victory holder must be exempt from ally_deterrence"
    );

    // diplomatic_target() ONLY (8/10 VP, NO victory_hold): leader exemption alone clears defenders.
    let mut lead_only = view.clone();
    set_standings(&mut lead_only, 8, None);
    let p_lead = make_planner(&lead_only, AiDifficulty::Normal, 1);
    assert_eq!(p_lead.diplomatic_target(), Some(rival));
    assert!(crate::hold::rival_hold_of(&lead_only, rival).is_none());
    assert!(
        p_lead.defensive_allies_joining(rival).is_empty(),
        "diplomatic_target() must be exempt from ally_deterrence"
    );
}

#[test]
fn ally_deterrence_new_war_terms_prices_near_ally_and_omits_distant_ally() {
    let ally_player = legatum_core::PlayerId(3);
    let make_view = |ally_city: legatum_core::Hex, ally_units: &[legatum_core::Hex]| {
        let mut b = ViewBuilder::new(40, 30)
            .faction(legatum_core::Faction::Switzerland)
            .city(1, ME, off(4, 8), 3)
            .city(2, ENEMY, off(10, 8), 3)
            .city(3, ally_player, ally_city, 3)
            .unit(1, ME, UnitKind::Spearman, off(1, 20));
        for (i, &at) in ally_units.iter().enumerate() {
            b = b.unit(2 + i as u32, ally_player, UnitKind::Spearman, at);
        }
        let mut v = b.build();
        let me = v.team;
        let rival = v.team_of(ENEMY);
        let ally = v.team_of(ally_player);
        v.diplomacy.legacy = false;
        v.standings = [(me, ME, 2), (rival, ENEMY, 3), (ally, ally_player, 2)]
            .map(|(team, member, vp)| legatum_core::view::TeamStanding {
                team,
                members: vec![member],
                vp,
                target: 10,
                victory_hold: None,
                fought: true,
            })
            .to_vec()
            .into();
        v.diplomacy
            .actions
            .push(legatum_core::diplomacy::DiplomaticAction {
                new_wars: vec![legatum_core::diplomacy::NewWar {
                    team: ally,
                    enemy: me,
                }],
                calls: Vec::new(),
                also_agree: Vec::new(),
                order: Order::DeclareWar {
                    against: rival,
                    breach: false,
                },
                effective_turn: v.turn,
                cost: 0,
                blocked_reason: None,
                upkeep: 0,
                betrayal: false,
                betrayed_teams: Vec::new(),
            });
        v
    };

    // Near ally (distance 6 <= 8 -> 100% reach): defensive allies term = -5000 * 4 * 100 / 10_000 = -200.
    let near = make_view(off(6, 12), &[off(5, 8), off(4, 9), off(5, 9), off(3, 8)]);
    let rival = near.team_of(ENEMY);
    let mut p_near = crate::scripted::Planner::new(
        &near,
        Knobs::for_faction(legatum_core::Faction::Switzerland),
        legatum_core::Faction::Switzerland,
        7,
    );
    p_near.difficulty = AiDifficulty::Normal;
    p_near.decisions.ally_deterrence = 1;
    let mut near_terms = Vec::new();
    p_near.new_war_terms(rival, 5000, &mut near_terms);
    assert_eq!(
        near_terms
            .iter()
            .find(|(label, _)| label == "defensive allies")
            .map(|(_, val)| *val),
        Some(-200),
        "near defensive ally must emit scaled 'defensive allies' term: {near_terms:?}"
    );
    assert!(
        p_near.war_retaliation_permille(rival, &[]) > p_near.retaliation_permille(rival, &[]),
        "near defensive ally army must raise war_retaliation_permille"
    );

    // Mid-range ally (distance 12 -> 50% reach): term scales to -100.
    let mid = make_view(off(16, 8), &[off(16, 9)]);
    let mut p_mid = crate::scripted::Planner::new(
        &mid,
        Knobs::for_faction(legatum_core::Faction::Switzerland),
        legatum_core::Faction::Switzerland,
        7,
    );
    p_mid.difficulty = AiDifficulty::Normal;
    p_mid.decisions.ally_deterrence = 1;
    let mut mid_terms = Vec::new();
    p_mid.new_war_terms(rival, 5000, &mut mid_terms);
    assert_eq!(
        mid_terms
            .iter()
            .find(|(label, _)| label == "defensive allies")
            .map(|(_, val)| *val),
        Some(-100),
        "mid-range defensive ally must scale by helper_reach_percent: {mid_terms:?}"
    );

    // Distant ally (> 16 hexes -> 0% reach): 'defensive allies' term is omitted.
    let far = make_view(off(36, 26), &[off(36, 25)]);
    let mut p_far = crate::scripted::Planner::new(
        &far,
        Knobs::for_faction(legatum_core::Faction::Switzerland),
        legatum_core::Faction::Switzerland,
        7,
    );
    p_far.difficulty = AiDifficulty::Normal;
    p_far.decisions.ally_deterrence = 1;
    let mut far_terms = Vec::new();
    p_far.new_war_terms(rival, 5000, &mut far_terms);
    assert!(
        !far_terms
            .iter()
            .any(|(label, _)| label == "defensive allies"),
        "distant defensive ally (>16 hexes) must omit 'defensive allies' term: {far_terms:?}"
    );
}

/// Helper for R3 Lane B1 arrival-aware defensive-ally deterrence tests.
fn make_arrival_view(
    my_faction: legatum_core::Faction,
    ally_faction: legatum_core::Faction,
    customize: impl FnOnce(ViewBuilder) -> ViewBuilder,
) -> legatum_core::PlayerView {
    let ally_player = legatum_core::PlayerId(3);
    let b = ViewBuilder::new(40, 30)
        .faction(my_faction)
        .city(1, ME, off(4, 15), 3)
        .city(2, ENEMY, off(28, 15), 3)
        .unit(1, ME, UnitKind::Spearman, off(1, 25));
    let mut v = customize(b).build();
    for p in v.players.iter_mut() {
        if p.id == ENEMY {
            p.faction = legatum_core::Faction::Athens;
        } else if p.id == ally_player {
            p.faction = ally_faction;
        }
    }
    let me = v.team;
    let rival = v.team_of(ENEMY);
    let ally = v.team_of(ally_player);
    v.diplomacy.legacy = false;
    v.diplomacy.met = vec![rival, ally];
    v.diplomacy.relations = vec![legatum_core::diplomacy::Relation {
        a: rival,
        b: ally,
        state: legatum_core::diplomacy::RelationState::Alliance,
        effective_turn: 5,
        guarantee_until: 0,
        version: 2,
        security: None,
        war_id: None,
        declarers: Vec::new(),
    }];
    v.standings = [(me, ME, 2), (rival, ENEMY, 3), (ally, ally_player, 2)]
        .map(|(team, member, vp)| legatum_core::view::TeamStanding {
            team,
            members: vec![member],
            vp,
            target: 10,
            victory_hold: None,
            fought: true,
        })
        .to_vec()
        .into();
    v.diplomacy
        .actions
        .push(legatum_core::diplomacy::DiplomaticAction {
            betrayed_teams: Vec::new(),
            new_wars: vec![legatum_core::diplomacy::NewWar {
                team: ally,
                enemy: me,
            }],
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against: rival,
                breach: false,
            },
            effective_turn: v.turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
        });
    crate::fixture::set_armies(&mut v, &[(ME, 100), (ENEMY, 100), (ally_player, 100)]);
    v
}

fn make_normal_arrival_planner(
    v: &legatum_core::PlayerView,
    faction: legatum_core::Faction,
) -> crate::scripted::Planner<'_> {
    let mut p = crate::scripted::Planner::new(v, Knobs::for_faction(faction), faction, 7);
    p.difficulty = AiDifficulty::Normal;
    p.decisions.ally_deterrence = 1;
    p
}

#[test]
fn arrival_deterrence_lone_scout_gives_zero_arrival() {
    let ally_player = legatum_core::PlayerId(3);
    // Ally has a distant city (>14 hexes) and only a Scout 4 hexes from our city.
    let v = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            b.city(3, ally_player, off(32, 15), 3)
                .unit(2, ally_player, UnitKind::Scout, off(8, 15))
        },
    );
    let rival = v.team_of(ENEMY);
    let ally = v.team_of(ally_player);
    let p = make_normal_arrival_planner(&v, legatum_core::Faction::Rome);
    assert_eq!(p.defender_arrival_reach(ally), 0);
    assert_eq!(
        p.war_retaliation_permille(rival, &[]),
        p.retaliation_permille(rival, &[]),
        "lone Scout must contribute 0 arrival permille"
    );
}

#[test]
fn arrival_deterrence_terrain_and_border_connectivity() {
    let ally_player = legatum_core::PlayerId(3);
    let neutral_player = legatum_core::PlayerId(4);
    let neutral_team = legatum_core::TeamId(4);

    // 1. Mountain wall separating ally staging city (dist 8) from our city:
    //    - Non-Swiss ally (Rome) is blocked even when WE are Switzerland -> 0 arrival.
    //    - Swiss ally (Alpine Passes) crosses Mountains -> positive staging arrival (60%).
    let mountain_wall = |b: ViewBuilder| -> ViewBuilder {
        let mut b = b.city(3, ally_player, off(12, 15), 3);
        for row in 0..30 {
            b = b.terrain(off(9, row), legatum_core::Terrain::Mountains);
        }
        b
    };
    let v_non_swiss = make_arrival_view(
        legatum_core::Faction::Switzerland,
        legatum_core::Faction::Rome,
        mountain_wall,
    );
    let rival = v_non_swiss.team_of(ENEMY);
    let ally = v_non_swiss.team_of(ally_player);
    let p_non_swiss = make_normal_arrival_planner(&v_non_swiss, legatum_core::Faction::Switzerland);
    assert_eq!(
        p_non_swiss.defender_arrival_reach(ally),
        0,
        "non-Swiss ally behind Mountains must have 0 arrival reach even if we are Swiss"
    );
    assert_eq!(
        p_non_swiss.war_retaliation_permille(rival, &[]),
        p_non_swiss.retaliation_permille(rival, &[])
    );

    let v_swiss = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Switzerland,
        mountain_wall,
    );
    let p_swiss = make_normal_arrival_planner(&v_swiss, legatum_core::Faction::Rome);
    assert_eq!(
        p_swiss.defender_arrival_reach(ally),
        60,
        "Swiss ally behind Mountains must cross Alpine Passes at conservative 60% staging reach"
    );
    assert_eq!(p_swiss.war_retaliation_permille(rival, &[]), 60);

    // 2. Water channel (Coast) separating ally staging city -> 0 arrival even for Switzerland.
    let v_water = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Switzerland,
        |b| {
            let mut b = b.city(3, ally_player, off(12, 15), 3);
            for row in 0..30 {
                b = b.terrain(off(9, row), legatum_core::Terrain::Coast);
            }
            b
        },
    );
    let p_water = make_normal_arrival_planner(&v_water, legatum_core::Faction::Rome);
    assert_eq!(
        p_water.defender_arrival_reach(ally),
        0,
        "water-blocked staging city must give 0 arrival reach"
    );
    assert_eq!(p_water.war_retaliation_permille(rival, &[]), 0);

    // 3. Disconnected outpost behind unexplored fog band -> 0 arrival.
    let mut v_fog = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| b.city(3, ally_player, off(12, 15), 3),
    );
    let w = v_fog.width as usize;
    for row in 0..30usize {
        v_fog.tiles[row * w + 9].explored = false;
        v_fog.tiles[row * w + 9].visible = false;
    }
    let p_fog = make_normal_arrival_planner(&v_fog, legatum_core::Faction::Rome);
    assert_eq!(
        p_fog.defender_arrival_reach(ally),
        0,
        "fog-disconnected outpost must give 0 arrival reach"
    );
    assert_eq!(p_fog.war_retaliation_permille(rival, &[]), 0);

    // 4. Closed neutral third-party borders blocking land corridor -> 0 arrival.
    let mut v_neutral = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            let mut b = b.city(3, ally_player, off(12, 15), 3);
            for row in 0..30 {
                b = b.owner(off(9, row), neutral_player);
            }
            b
        },
    );
    let mut p4 = v_neutral.players[3].clone();
    p4.id = neutral_player;
    p4.team = neutral_team;
    p4.faction = legatum_core::Faction::India;
    v_neutral.players.push(p4);
    let p_neutral = make_normal_arrival_planner(&v_neutral, legatum_core::Faction::Rome);
    assert_eq!(
        p_neutral.defender_arrival_reach(ally),
        0,
        "closed neutral borders must block arrival reach"
    );
    assert_eq!(p_neutral.war_retaliation_permille(rival, &[]), 0);
}

#[test]
fn arrival_deterrence_staging_city_vs_combat_unit_and_no_double_count() {
    let ally_player = legatum_core::PlayerId(3);

    // 1. Open land bare staging city at dist 8 -> conservative 60% reach -> 60 permille.
    let v_city = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| b.city(3, ally_player, off(12, 15), 3),
    );
    let rival = v_city.team_of(ENEMY);
    let ally = v_city.team_of(ally_player);
    let p_city = make_normal_arrival_planner(&v_city, legatum_core::Faction::Rome);
    assert_eq!(p_city.defender_arrival_reach(ally), 60);
    assert_eq!(p_city.war_retaliation_permille(rival, &[]), 60);

    // 2. Reachable non-scout combat unit at dist 10 (7..=14 band) -> full distance-scaled curve
    //    (100 * (16 - 10) / 8 = 75 > 60 bare city).
    let v_unit10 = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            b.city(3, ally_player, off(24, 15), 3).unit(
                2,
                ally_player,
                UnitKind::Spearman,
                off(14, 15),
            )
        },
    );
    let p_unit10 = make_normal_arrival_planner(&v_unit10, legatum_core::Faction::Rome);
    assert_eq!(p_unit10.defender_arrival_reach(ally), 75);
    assert_eq!(p_unit10.war_retaliation_permille(rival, &[]), 75);
    assert!(
        p_unit10.war_retaliation_permille(rival, &[]) > p_city.war_retaliation_permille(rival, &[]),
        "reachable combat unit at dist 10 must outscore conservative bare staging city at dist 8"
    );

    // 3. Reachable non-scout combat unit at dist 8 inside ally borders -> full 100% reach -> 100.
    let v_unit8 = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            b.city(3, ally_player, off(12, 15), 3).unit(
                2,
                ally_player,
                UnitKind::Spearman,
                off(12, 15),
            )
        },
    );
    let p_unit8 = make_normal_arrival_planner(&v_unit8, legatum_core::Faction::Rome);
    assert_eq!(p_unit8.defender_arrival_reach(ally), 100);
    assert_eq!(p_unit8.war_retaliation_permille(rival, &[]), 100);

    // 4. Never double-counts units already <= 6 hexes: when visible retaliation >= raw_arrival,
    //    war_retaliation_permille equals base + visible exactly (0 extra arrival added).
    let v_close = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            b.city(3, ally_player, off(12, 15), 3)
                .unit(2, ally_player, UnitKind::Spearman, off(5, 15))
                .unit(3, ally_player, UnitKind::Spearman, off(4, 16))
                .unit(4, ally_player, UnitKind::Spearman, off(5, 16))
                .unit(5, ally_player, UnitKind::Spearman, off(3, 15))
        },
    );
    let p_close = make_normal_arrival_planner(&v_close, legatum_core::Faction::Rome);
    let visible = p_close.retaliation_permille(ally, &[]);
    assert!(
        visible > 100,
        "close ally army must produce strong visible retaliation ({visible})"
    );
    assert_eq!(
        p_close.war_retaliation_permille(rival, &[]),
        p_close.retaliation_permille(rival, &[]) + visible,
        "units already <=6 hexes must never be double-counted on top of visible retaliation"
    );

    // 5. Committing own units away reduces our_home (floored at 20% of our_total), raising arrival.
    let v_commit = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            b.city(3, ally_player, off(12, 15), 3).unit(
                2,
                ally_player,
                UnitKind::Spearman,
                off(12, 15),
            )
        },
    );
    let p_commit = make_normal_arrival_planner(&v_commit, legatum_core::Faction::Rome);
    let uncommitted = p_commit.war_retaliation_permille(rival, &[]);
    let committed = p_commit.war_retaliation_permille(rival, &[legatum_core::UnitId(1)]);
    assert!(
        committed > uncommitted,
        "committing home units away must raise arrival permille ({committed} vs {uncommitted})"
    );
}

#[test]
fn arrival_deterrence_expanded_leader_exemptions_tested_individually() {
    let ally_player = legatum_core::PlayerId(3);
    let base = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            b.city(3, ally_player, off(12, 15), 3).unit(
                2,
                ally_player,
                UnitKind::Spearman,
                off(12, 15),
            )
        },
    );
    let me = base.team;
    let rival = base.team_of(ENEMY);
    let ally = base.team_of(ally_player);

    // Sanity: ordinary non-leader rival has `[ally]` joining and positive arrival permille.
    let p_base = make_normal_arrival_planner(&base, legatum_core::Faction::Rome);
    assert_eq!(p_base.defensive_allies_joining(rival), vec![ally]);
    assert_eq!(p_base.war_retaliation_permille(rival, &[]), 100);

    // 1. contain_leader() ONLY: rival at 3/10 VP (strict VP leader with public economic
    //    runaway signs `lead_percent = 90` -> `economic_signs = 22 >= 20`, so
    //    `contain_leader_percent` drops to 30%), NOT diplomatic_target(), NOT rival_hold_of,
    //    NOT urgent_vp_contender (<40%), NOT within NEAR_VICTORY_VP (3 + 2 < 10).
    let mut v_contain = base.clone();
    for p in v_contain.players.iter_mut() {
        if p.id == ENEMY {
            p.lead_percent = 90;
        }
    }
    let p_contain = make_normal_arrival_planner(&v_contain, legatum_core::Faction::Rome);
    assert_eq!(p_contain.contain_leader(), Some(rival));
    assert_ne!(p_contain.diplomatic_target(), Some(rival));
    assert!(crate::hold::rival_hold_of(&v_contain, rival).is_none());
    assert!(
        v_contain
            .standings
            .iter()
            .find(|s| s.team == rival)
            .is_some_and(|s| s.vp * 5 < s.target * 2
                && s.vp + legatum_core::scoring::NEAR_VICTORY_VP < s.target)
    );
    assert!(
        p_contain.defensive_allies_joining(rival).is_empty(),
        "contain_leader() alone must exempt rival from defensive-ally deterrence"
    );
    assert_eq!(p_contain.war_retaliation_permille(rival, &[]), 0);

    // 2. urgent_vp_contender() ONLY: ME leads 6/10, rival is 5/10 (>=40% and within 2 of highest),
    //    ally is 2/10. Rival is NOT diplomatic_target, NOT hold, NOT contain_leader (ME leads),
    //    NOT near_victory (5 + 2 < 10).
    let mut v_urgent = base.clone();
    v_urgent.standings = [(me, ME, 6), (rival, ENEMY, 5), (ally, ally_player, 2)]
        .map(|(team, member, vp)| legatum_core::view::TeamStanding {
            team,
            members: vec![member],
            vp,
            target: 10,
            victory_hold: None,
            fought: true,
        })
        .to_vec()
        .into();
    let p_urgent = make_normal_arrival_planner(&v_urgent, legatum_core::Faction::Rome);
    assert_ne!(p_urgent.diplomatic_target(), Some(rival));
    assert!(crate::hold::rival_hold_of(&v_urgent, rival).is_none());
    assert_ne!(p_urgent.contain_leader(), Some(rival));
    assert!(
        p_urgent.defensive_allies_joining(rival).is_empty(),
        "urgent_vp_contender() alone must exempt rival from defensive-ally deterrence"
    );
    assert_eq!(p_urgent.war_retaliation_permille(rival, &[]), 0);

    // 3. NEAR_VICTORY_VP ONLY: ally leads 9/10 on a VictoryHold (so ally is diplomatic_target,
    //    contain_leader, AND urgent_vp_contender), while rival is 8/10 with NO hold (8 + 2 >= 10).
    let mut v_near = base.clone();
    v_near.standings = [
        (me, ME, 8, None),
        (rival, ENEMY, 8, None),
        (
            ally,
            ally_player,
            9,
            Some(legatum_core::view::VictoryHold {
                turns_held: 2,
                turns_needed: 10,
            }),
        ),
    ]
    .map(
        |(team, member, vp, victory_hold)| legatum_core::view::TeamStanding {
            team,
            members: vec![member],
            vp,
            target: 10,
            victory_hold,
            fought: true,
        },
    )
    .to_vec()
    .into();
    let p_near = make_normal_arrival_planner(&v_near, legatum_core::Faction::Rome);
    assert_ne!(p_near.diplomatic_target(), Some(rival));
    assert!(crate::hold::rival_hold_of(&v_near, rival).is_none());
    assert_ne!(p_near.contain_leader(), Some(rival));
    assert!(
        p_near.defensive_allies_joining(rival).is_empty(),
        "NEAR_VICTORY_VP alone must exempt rival from defensive-ally deterrence"
    );
    assert_eq!(p_near.war_retaliation_permille(rival, &[]), 0);
}

#[test]
fn arrival_deterrence_unmet_defender_gives_zero_arrival() {
    let ally_player = legatum_core::PlayerId(3);
    let mut v = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            b.city(3, ally_player, off(12, 15), 3).unit(
                2,
                ally_player,
                UnitKind::Spearman,
                off(12, 15),
            )
        },
    );
    let rival = v.team_of(ENEMY);
    let ally = v.team_of(ally_player);
    crate::fixture::set_armies(&mut v, &[(ME, 100), (ENEMY, 100), (ally_player, 500)]);

    // Remove `ally` from met teams (#4157: never inspect unmet defender's army/wars).
    v.diplomacy.met.retain(|&t| t != ally);
    let p_unmet = make_normal_arrival_planner(&v, legatum_core::Faction::Rome);
    assert_eq!(p_unmet.defender_arrival_reach(ally), 0);
    assert_eq!(
        p_unmet.war_retaliation_permille(rival, &[]),
        p_unmet.retaliation_permille(rival, &[]),
        "unmet defensive ally must contribute 0 arrival permille"
    );

    // Once met, arrival deterrence activates immediately.
    v.diplomacy.met.push(ally);
    let p_met = make_normal_arrival_planner(&v, legatum_core::Faction::Rome);
    assert_eq!(p_met.defender_arrival_reach(ally), 100);
    assert_eq!(p_met.war_retaliation_permille(rival, &[]), 200);
}

#[test]
fn arrival_deterrence_two_allies_cap_250_and_d_wars_divisor() {
    let ally1_player = legatum_core::PlayerId(3);
    let ally2_player = legatum_core::PlayerId(4);
    let ally2_team = legatum_core::TeamId(4);

    // 1. Two strong paper allies each producing raw_arrival = 200 (visible = 0):
    //    aggregate additional arrival must cap at +250 (not +400).
    let mut v = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            b.city(3, ally1_player, off(12, 15), 3).unit(
                2,
                ally1_player,
                UnitKind::Spearman,
                off(12, 15),
            )
        },
    );
    let rival = v.team_of(ENEMY);
    let ally1 = v.team_of(ally1_player);
    let mut p4 = v.players[3].clone();
    p4.id = ally2_player;
    p4.team = ally2_team;
    p4.faction = legatum_core::Faction::Celts;
    p4.army = 400;
    v.players.push(p4);
    let mut ally2_city = v
        .cities
        .iter()
        .find(|c| c.owner == ally1_player)
        .unwrap()
        .clone();
    ally2_city.id = CityId(4);
    ally2_city.owner = ally2_player;
    ally2_city.pos = off(12, 18);
    v.cities.push(ally2_city);
    let mut ally2_unit = v
        .units
        .iter()
        .find(|u| u.owner == ally1_player)
        .unwrap()
        .clone();
    ally2_unit.id = legatum_core::UnitId(3);
    ally2_unit.owner = ally2_player;
    ally2_unit.pos = off(12, 18);
    v.units.push(ally2_unit);
    crate::fixture::set_armies(&mut v, &[(ME, 100), (ENEMY, 100), (ally1_player, 400)]);
    v.diplomacy.met.push(ally2_team);
    v.standings.push(legatum_core::view::TeamStanding {
        team: ally2_team,
        members: vec![ally2_player],
        vp: 2,
        target: 10,
        victory_hold: None,
        fought: true,
    });
    v.diplomacy.actions[0]
        .new_wars
        .push(legatum_core::diplomacy::NewWar {
            team: ally2_team,
            enemy: v.team,
        });
    let p_cap = make_normal_arrival_planner(&v, legatum_core::Faction::Rome);
    assert_eq!(
        p_cap.war_retaliation_permille(rival, &[]),
        250,
        "two strong paper allies must stay capped at +250 aggregate additional arrival permille"
    );

    // 2. d_wars discount `1 + min(d_wars, 2)` counting only living met enemies.
    let mut v_wars = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            b.city(3, ally1_player, off(12, 15), 3).unit(
                2,
                ally1_player,
                UnitKind::Spearman,
                off(12, 15),
            )
        },
    );
    crate::fixture::set_armies(&mut v_wars, &[(ME, 100), (ENEMY, 100), (ally1_player, 180)]);
    for (idx, tid) in [(4u8, 4u8), (5, 5), (6, 6)] {
        let mut p = v_wars.players[3].clone();
        p.id = legatum_core::PlayerId(idx);
        p.team = legatum_core::TeamId(tid);
        p.faction = legatum_core::Faction::India;
        p.army = 100;
        v_wars.players.push(p);
        v_wars.standings.push(legatum_core::view::TeamStanding {
            team: legatum_core::TeamId(tid),
            members: vec![legatum_core::PlayerId(idx)],
            vp: 2,
            target: 10,
            victory_hold: None,
            fought: true,
        });
    }
    let add_war = |view: &mut legatum_core::PlayerView, other: legatum_core::TeamId| {
        view.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: ally1,
                b: other,
                state: legatum_core::diplomacy::RelationState::War,
                effective_turn: 10,
                guarantee_until: 0,
                version: 2,
                security: None,
                war_id: Some(other.0 as u32),
                declarers: vec![ally1],
            });
    };

    // 0 wars -> 180 / 1 = 180.
    assert_eq!(
        make_normal_arrival_planner(&v_wars, legatum_core::Faction::Rome)
            .war_retaliation_permille(rival, &[]),
        180
    );

    // 1 UNMET living war -> NOT counted (#4157), still 180.
    add_war(&mut v_wars, legatum_core::TeamId(4));
    assert_eq!(
        make_normal_arrival_planner(&v_wars, legatum_core::Faction::Rome)
            .war_retaliation_permille(rival, &[]),
        180,
        "unmet enemy war must not discount defender army"
    );

    // Meet Team 4 -> 1 met war -> 180 / 2 = 90.
    v_wars.diplomacy.met.push(legatum_core::TeamId(4));
    assert_eq!(
        make_normal_arrival_planner(&v_wars, legatum_core::Faction::Rome)
            .war_retaliation_permille(rival, &[]),
        90
    );

    // 2 met wars -> 180 / 3 = 60.
    v_wars.diplomacy.met.push(legatum_core::TeamId(5));
    add_war(&mut v_wars, legatum_core::TeamId(5));
    assert_eq!(
        make_normal_arrival_planner(&v_wars, legatum_core::Faction::Rome)
            .war_retaliation_permille(rival, &[]),
        60
    );

    // 3 met wars -> divisor capped at 1 + min(3, 2) = 3 -> still 60.
    v_wars.diplomacy.met.push(legatum_core::TeamId(6));
    add_war(&mut v_wars, legatum_core::TeamId(6));
    assert_eq!(
        make_normal_arrival_planner(&v_wars, legatum_core::Faction::Rome)
            .war_retaliation_permille(rival, &[]),
        60
    );
}

#[test]
fn arrival_deterrence_keeps_direct_retaliation_permille_unchanged() {
    let ally_player = legatum_core::PlayerId(3);
    let v = make_arrival_view(
        legatum_core::Faction::Rome,
        legatum_core::Faction::Rome,
        |b| {
            b.city(3, ally_player, off(12, 15), 3).unit(
                2,
                ally_player,
                UnitKind::Spearman,
                off(12, 15),
            )
        },
    );
    let rival = v.team_of(ENEMY);
    let p_on = make_normal_arrival_planner(&v, legatum_core::Faction::Rome);
    let mut p_off = make_normal_arrival_planner(&v, legatum_core::Faction::Rome);
    p_off.decisions.ally_deterrence = 0;

    // Direct retaliation_permille (used by contain_candidates, peace_would_be_broken,
    // quiet_candidate) stays 0 regardless of rival's defensive ally.
    assert_eq!(p_on.retaliation_permille(rival, &[]), 0);
    assert_eq!(p_off.retaliation_permille(rival, &[]), 0);
    assert_eq!(p_on.war_retaliation_permille(rival, &[]), 100);
    assert_eq!(p_off.war_retaliation_permille(rival, &[]), 0);
    assert_eq!(
        p_on.peace_would_be_broken(rival),
        p_off.peace_would_be_broken(rival),
        "peace_would_be_broken must stay unaffected by defensive-ally arrival deterrence"
    );
}

#[test]
fn d1_active_rival_hold_penalizes_discretionary_side_war_and_preserves_holders_wars_defense_and_decisive_captures()
 {
    use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState};
    use legatum_core::view::{TeamStanding, VictoryHold};

    let rival_a = ENEMY; // PlayerId(2), Team 2 (non-holder side-war target)
    let holder_1 = legatum_core::PlayerId(3); // PlayerId(3), Team 3 (Hold holder #1)
    let holder_2 = legatum_core::PlayerId(4); // PlayerId(4), Team 4 (Hold holder #2)

    let build_view = || {
        let mut v = ViewBuilder::new(30, 20)
            .faction(legatum_core::Faction::Rome)
            .city(1, ME, off(4, 8), 4)
            .city(2, rival_a, off(10, 8), 3)
            .city(3, holder_1, off(24, 4), 4)
            .unit(10, ME, UnitKind::Spearman, off(7, 8))
            .unit(11, ME, UnitKind::Spearman, off(8, 8))
            .unit(12, ME, UnitKind::Spearman, off(8, 9))
            .unit(13, ME, UnitKind::Archer, off(7, 9))
            .build();
        let mut p4 = v.players[3].clone();
        p4.id = holder_2;
        p4.team = legatum_core::TeamId(4);
        p4.name = "P4".into();
        p4.cities = 1;
        v.players.push(p4);
        let mut c4 = v.cities[2].clone();
        c4.id = CityId(4);
        c4.owner = holder_2;
        c4.pos = off(24, 15);
        v.cities.push(c4);
        v.turn = 140;
        v.diplomacy.legacy = false;
        let (me_t, a_t, h1_t, h2_t) = (
            v.team,
            v.team_of(rival_a),
            v.team_of(holder_1),
            v.team_of(holder_2),
        );
        v.diplomacy.met = vec![a_t, h1_t, h2_t];
        v.diplomacy.relations = vec![
            Relation {
                a: me_t,
                b: a_t,
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: me_t,
                b: h1_t,
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: me_t,
                b: h2_t,
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
        ];
        v.diplomacy.actions = vec![a_t, h1_t, h2_t]
            .into_iter()
            .map(|against| DiplomaticAction {
                order: Order::DeclareWar {
                    against,
                    breach: false,
                },
                effective_turn: v.turn,
                cost: 0,
                upkeep: 0,
                betrayal: false,
                betrayed_teams: Vec::new(),
                blocked_reason: None,
                new_wars: Vec::new(),
                calls: Vec::new(),
                also_agree: Vec::new(),
            })
            .collect();
        v.standings = vec![
            TeamStanding {
                team: me_t,
                members: vec![ME],
                vp: 4,
                target: 10,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: a_t,
                members: vec![rival_a],
                vp: 4,
                target: 10,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: h1_t,
                members: vec![holder_1],
                vp: 10,
                target: 10,
                victory_hold: Some(VictoryHold {
                    turns_held: 2,
                    turns_needed: 10,
                }),
                fought: true,
            },
            TeamStanding {
                team: h2_t,
                members: vec![holder_2],
                vp: 10,
                target: 10,
                victory_hold: Some(VictoryHold {
                    turns_held: 2,
                    turns_needed: 10,
                }),
                fought: true,
            },
        ]
        .into();
        v
    };

    fn make_planner<'a>(
        v: &'a legatum_core::PlayerView,
        diff: AiDifficulty,
    ) -> crate::scripted::Planner<'a> {
        let mut p = crate::scripted::Planner::new(
            v,
            Knobs::for_faction(legatum_core::Faction::Rome),
            legatum_core::Faction::Rome,
            7,
        );
        p.difficulty = diff;
        p
    }

    let v = build_view();
    let (a_t, h1_t, h2_t) = (v.team_of(rival_a), v.team_of(holder_1), v.team_of(holder_2));
    let p_normal = make_planner(&v, AiDifficulty::Normal);

    // 1. Discretionary side war against non-holder gets bounded -500 in new_war_terms.
    assert_eq!(
        p_normal.imminent_victory_side_war_penalty(a_t),
        Some((
            "rival hold side war",
            -crate::plan::RIVAL_HOLD_SIDE_WAR_PENALTY
        ))
    );
    let mut terms = Vec::new();
    p_normal.new_war_terms(a_t, 500, &mut terms);
    assert!(
        terms.iter().any(|(k, val)| k == "rival hold side war"
            && *val == -crate::plan::RIVAL_HOLD_SIDE_WAR_PENALTY),
        "new_war_terms must include bounded rival-hold side-war penalty: {terms:?}"
    );

    // 2. Normal-only: Easy and Very Easy get zero penalty.
    assert_eq!(
        make_planner(&v, AiDifficulty::Easy).imminent_victory_side_war_penalty(a_t),
        None
    );
    assert_eq!(
        make_planner(&v, AiDifficulty::VeryEasy).imminent_victory_side_war_penalty(a_t),
        None
    );

    // 3. Attacks against EVERY rival Hold holder are preserved (zero penalty for both holders).
    assert_eq!(p_normal.imminent_victory_side_war_penalty(h1_t), None);
    assert_eq!(p_normal.imminent_victory_side_war_penalty(h2_t), None);

    // 4. Existing war is preserved (zero penalty).
    let mut v_war = build_view();
    v_war.diplomacy.relations[0].state = RelationState::War;
    assert_eq!(
        make_planner(&v_war, AiDifficulty::Normal).imminent_victory_side_war_penalty(a_t),
        None
    );

    // 5. Credible defensive necessity (2 non-Scout units staging inside our borders <= 3 hexes
    //    of our city) is preserved (zero penalty).
    let mut v_def = build_view();
    for pos in [off(5, 8), off(5, 9)] {
        if let Some(idx) = v_def.index(pos) {
            v_def.tiles[idx].owner = Some(ME);
        }
    }
    let v_def = ViewBuilder { view: v_def }
        .unit(30, rival_a, UnitKind::Spearman, off(5, 8))
        .unit(31, rival_a, UnitKind::Spearman, off(5, 9))
        .build();
    let p_def = make_planner(&v_def, AiDifficulty::Normal);
    assert!(p_def.defensive_war_necessity(a_t));
    assert_eq!(p_def.imminent_victory_side_war_penalty(a_t), None);

    // 6. Bounded penalty (not hard veto): a routine side-war campaign on non-capital city is
    //    pushed below 0, while a decisive own-Hold closeout capital capture still clears > 0.
    let mut v_routine = build_view();
    // Make rival_a's city a non-capital pop-2 town; our VP is 4/10 (far from own Hold).
    v_routine.cities[1].is_capital = false;
    v_routine.cities[1].population = 2;
    let p_routine = make_planner(&v_routine, AiDifficulty::Normal);
    let routine_cand = p_routine
        .plan_candidates()
        .into_iter()
        .find(|c| matches!(c.kind, PlanKind::Campaign { against, .. } if against == a_t));
    assert!(
        routine_cand.as_ref().is_none_or(|c| c.value < 0),
        "routine side war during active rival Hold must be discouraged below 0: {routine_cand:?}"
    );

    let mut v_decisive = build_view();
    // Our team is at 9/10 VP and rival_a's city is an unwalled capital whose capture puts us at
    // 10/10 (own-Hold closeout): bounded -500 must NOT block a winning closeout!
    v_decisive.standings[0].vp = 9;
    v_decisive.cities[1].is_capital = true;
    v_decisive.cities[1].hp = 40;
    let p_decisive = make_planner(&v_decisive, AiDifficulty::Normal);
    let decisive_cand = p_decisive
        .plan_candidates()
        .into_iter()
        .find(|c| matches!(c.kind, PlanKind::Campaign { against, .. } if against == a_t))
        .expect("decisive own-Hold closeout campaign candidate should exist");
    assert!(
        decisive_cand
            .terms
            .iter()
            .any(|(k, val)| k == "rival hold side war"
                && *val == -crate::plan::RIVAL_HOLD_SIDE_WAR_PENALTY),
        "bounded penalty term should still be accounted for: {:?}",
        decisive_cand.terms
    );
    assert!(
        decisive_cand.value > 0,
        "decisive own-Hold closeout capture must still clear the bounded -500 penalty: {decisive_cand:?}"
    );
}

#[test]
fn d1_below_hold_paper_war_earns_zero_immunity_while_observable_leader_fighter_gets_bounded_penalty()
 {
    use legatum_core::diplomacy::pact::PactView;
    use legatum_core::diplomacy::{Relation, RelationState};
    use legatum_core::view::TeamStanding;

    let fighter = ENEMY; // PlayerId(2), Team 2
    let leader = legatum_core::PlayerId(3); // PlayerId(3), Team 3 (9/10 VP, pre-Hold)

    let build_base = || {
        let mut v = ViewBuilder::new(32, 20)
            .faction(legatum_core::Faction::Rome)
            .city(1, ME, off(3, 8), 4)
            .city(2, fighter, off(10, 8), 4)
            .city(3, leader, off(24, 8), 4)
            .unit(10, ME, UnitKind::Spearman, off(6, 8))
            .build();
        v.turn = 160;
        v.diplomacy.legacy = false;
        let (me_t, f_t, l_t) = (v.team, v.team_of(fighter), v.team_of(leader));
        v.diplomacy.met = vec![f_t, l_t];
        v.diplomacy.relations = vec![
            Relation {
                a: me_t,
                b: f_t,
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: me_t,
                b: l_t,
                state: RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            },
            Relation {
                a: f_t,
                b: l_t,
                state: RelationState::War,
                effective_turn: 150,
                guarantee_until: 0,
                version: 2,
                security: None,
                war_id: Some(7),
                declarers: vec![f_t],
            },
        ];
        // Even with coalition pact membership, paper war alone must grant ZERO immunity!
        v.diplomacy.pact = Some(PactView {
            betrayal_through: None,
            target: l_t,
            members: vec![f_t],
            launched: Some(150),
            strength: 100,
            target_strength: 200,
            launch_percent: 100,
            conquest: None,
            neighbour: true,
            join_blocked: None,
            parts: Vec::new(),
        });
        v.standings = vec![
            TeamStanding {
                team: me_t,
                members: vec![ME],
                vp: 4,
                target: 10,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: f_t,
                members: vec![fighter],
                vp: 4,
                target: 10,
                victory_hold: None,
                fought: true,
            },
            TeamStanding {
                team: l_t,
                members: vec![leader],
                vp: 9,
                target: 10,
                victory_hold: None,
                fought: true,
            },
        ]
        .into();
        v
    };

    fn make_normal<'a>(v: &'a legatum_core::PlayerView) -> crate::scripted::Planner<'a> {
        let mut p = crate::scripted::Planner::new(
            v,
            Knobs::for_faction(legatum_core::Faction::Rome),
            legatum_core::Faction::Rome,
            7,
        );
        p.difficulty = AiDifficulty::Normal;
        p
    }

    // 1. Paper-war negative control: formal War + pact against 9-VP leader with zero fighting or
    //    combat deployment near leader -> ZERO immunity / penalty!
    let v_paper = build_base();
    let (f_t, l_t) = (v_paper.team_of(fighter), v_paper.team_of(leader));
    assert!(!make_normal(&v_paper).observably_fighting_leader(f_t, l_t));
    assert_eq!(
        make_normal(&v_paper).imminent_victory_side_war_penalty(f_t),
        None,
        "paper war + pact membership alone must earn ZERO immunity below Hold"
    );

    // 2. Scout-only negative control: a Scout next to the leader's city earns ZERO immunity.
    let v_scout = ViewBuilder { view: build_base() }
        .unit(20, fighter, UnitKind::Scout, off(23, 8))
        .unit(21, fighter, UnitKind::Scout, off(23, 9))
        .build();
    assert_eq!(
        make_normal(&v_scout).imminent_victory_side_war_penalty(f_t),
        None,
        "Scouts alone must earn ZERO immunity below Hold"
    );

    // 3. Single undamaged Spearman sitting 5 hexes away with no battle damage earns ZERO immunity.
    let v_one_clean = ViewBuilder { view: build_base() }
        .unit(20, fighter, UnitKind::Spearman, off(20, 8))
        .build();
    assert_eq!(
        make_normal(&v_one_clean).imminent_victory_side_war_penalty(f_t),
        None,
        "single undamaged token unit with no battle damage must earn ZERO immunity"
    );

    // 4. Positive control (meaningful combat deployment: >= 2 non-Scout combat units pressing
    //    leader's city) -> smaller bounded penalty (-200).
    let v_deploy = ViewBuilder { view: build_base() }
        .unit(20, fighter, UnitKind::Spearman, off(21, 8))
        .unit(21, fighter, UnitKind::Archer, off(21, 9))
        .build();
    assert!(make_normal(&v_deploy).observably_fighting_leader(f_t, l_t));
    assert_eq!(
        make_normal(&v_deploy).imminent_victory_side_war_penalty(f_t),
        Some((
            "side war on leader fighter",
            -crate::plan::IMMINENT_LEADER_FIGHTER_SIDE_WAR_PENALTY
        ))
    );
    let mut terms = Vec::new();
    make_normal(&v_deploy).new_war_terms(f_t, 1000, &mut terms);
    assert!(
        terms
            .iter()
            .any(|(k, val)| k == "side war on leader fighter"
                && *val == -crate::plan::IMMINENT_LEADER_FIGHTER_SIDE_WAR_PENALTY),
        "new_war_terms must apply bounded -200 against observable leader fighter: {terms:?}"
    );

    // 5. Positive control (observable battle damage: 1 wounded combat unit near leader city, or
    //    1 combat unit beside a visibly damaged leader city) -> bounded -200.
    let mut v_wounded = ViewBuilder { view: build_base() }
        .unit(20, fighter, UnitKind::Spearman, off(22, 8))
        .build();
    v_wounded
        .units
        .iter_mut()
        .find(|u| u.id == legatum_core::UnitId(20))
        .unwrap()
        .hp = 65;
    assert_eq!(
        make_normal(&v_wounded).imminent_victory_side_war_penalty(f_t),
        Some((
            "side war on leader fighter",
            -crate::plan::IMMINENT_LEADER_FIGHTER_SIDE_WAR_PENALTY
        ))
    );

    let mut v_damaged_city = ViewBuilder { view: build_base() }
        .unit(20, fighter, UnitKind::Spearman, off(22, 8))
        .build();
    let lc = v_damaged_city
        .cities
        .iter_mut()
        .find(|c| c.owner == leader)
        .unwrap();
    lc.visible = true;
    lc.hp = lc.max_hp - 40;
    assert_eq!(
        make_normal(&v_damaged_city).imminent_victory_side_war_penalty(f_t),
        Some((
            "side war on leader fighter",
            -crate::plan::IMMINENT_LEADER_FIGHTER_SIDE_WAR_PENALTY
        ))
    );

    // 6. #4157 contact-safety negative control: unmet leader must yield ZERO penalty.
    let mut v_unmet = v_deploy.clone();
    v_unmet.diplomacy.met.retain(|&t| t != l_t);
    assert_eq!(
        make_normal(&v_unmet).imminent_victory_side_war_penalty(f_t),
        None,
        "unmet 9-VP leader must not trigger side-war penalty (#4157)"
    );

    // 7. Never shield a 9-VP leader itself (even if fighting another 9-VP rival).
    assert_eq!(
        make_normal(&v_deploy).imminent_victory_side_war_penalty(l_t),
        None
    );
    let mut v_both_9 = v_deploy.clone();
    v_both_9
        .standings
        .iter_mut()
        .find(|s| s.team == f_t)
        .unwrap()
        .vp = 9;
    assert_eq!(
        make_normal(&v_both_9).imminent_victory_side_war_penalty(f_t),
        None,
        "a rival that is itself 1 VP short of victory must never be shielded"
    );
}

fn make_rel(
    a: legatum_core::TeamId,
    b: legatum_core::TeamId,
    state: legatum_core::diplomacy::RelationState,
    turn: u32,
) -> legatum_core::diplomacy::Relation {
    let at_war = state == legatum_core::diplomacy::RelationState::War;
    legatum_core::diplomacy::Relation {
        a,
        b,
        state,
        effective_turn: turn,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: at_war.then_some(1),
        declarers: if at_war { vec![a] } else { Vec::new() },
    }
}

fn make_decl_action(
    against: legatum_core::TeamId,
    turn: u32,
) -> legatum_core::diplomacy::DiplomaticAction {
    legatum_core::diplomacy::DiplomaticAction {
        order: Order::DeclareWar {
            against,
            breach: false,
        },
        effective_turn: turn,
        cost: 0,
        upkeep: 0,
        betrayal: false,
        new_wars: Vec::new(),
        calls: Vec::new(),
        also_agree: Vec::new(),
        blocked_reason: None,
        betrayed_teams: Vec::new(),
    }
}

fn make_standing(
    team: legatum_core::TeamId,
    member: legatum_core::PlayerId,
    vp: u32,
) -> legatum_core::view::TeamStanding {
    legatum_core::view::TeamStanding {
        team,
        members: vec![member],
        vp,
        target: 10,
        victory_hold: None,
        fought: true,
    }
}

fn make_runaway_planner<'a>(
    v: &'a legatum_core::PlayerView,
    faction: legatum_core::Faction,
    diff: AiDifficulty,
) -> crate::scripted::Planner<'a> {
    let mut p = crate::scripted::Planner::new(v, Knobs::for_faction(faction), faction, 7);
    p.difficulty = diff;
    p
}

#[test]
fn reachable_coalition_target_side_war_penalty_uses_strike_reach_proxy_and_no_paper_war_bonus() {
    use legatum_core::diplomacy::{Betrayal, RelationState, SecurityTreaty};

    let rival = ENEMY; // PlayerId(2), Team 2
    let leader = legatum_core::PlayerId(3); // PlayerId(3), Team 3

    let build = |leader_vp: u32, leader_pos: legatum_core::Hex| {
        let mut v = ViewBuilder::new(32, 20)
            .faction(legatum_core::Faction::Rome)
            .city(1, ME, off(4, 8), 4)
            .city(2, rival, off(10, 8), 4)
            .city(3, leader, leader_pos, 4)
            .unit(10, ME, UnitKind::Spearman, off(6, 8))
            .build();
        v.turn = 180;
        v.diplomacy.legacy = false;
        let (me_t, r_t, l_t) = (v.team, v.team_of(rival), v.team_of(leader));
        v.diplomacy.met = vec![r_t, l_t];
        v.diplomacy.relations = vec![
            make_rel(me_t, r_t, RelationState::Peace, 1),
            make_rel(me_t, l_t, RelationState::Peace, 1),
            make_rel(r_t, l_t, RelationState::Peace, 1),
        ];
        v.standings = vec![
            make_standing(me_t, ME, 4),
            make_standing(r_t, rival, 4),
            make_standing(l_t, leader, leader_vp),
        ]
        .into();
        v
    };
    fn normal<'a>(v: &'a legatum_core::PlayerView) -> crate::scripted::Planner<'a> {
        make_runaway_planner(v, legatum_core::Faction::Rome, AiDifficulty::Normal)
    }
    let v8 = build(8, off(12, 8));
    let (r_t, l_t) = (v8.team_of(rival), v8.team_of(leader));

    // Smoothly rising diversion cost at full reach (dist <= 8).
    for (vp, want) in [(6, -200), (8, -320), (9, -380)] {
        assert_eq!(
            normal(&build(vp, off(12, 8))).imminent_victory_side_war_penalty(r_t),
            Some(("runaway side war", want))
        );
    }

    // Strike-reach proxy (helper_reach_percent > 0 && can_strike_war_target): partial reach,
    // distant inherited War, impassable Mountain barrier, and Scout-only all handled cleanly.
    assert_eq!(
        normal(&build(8, off(18, 8))).imminent_victory_side_war_penalty(r_t),
        Some(("runaway side war", -160))
    );
    let mut v8_far_war = build(8, off(22, 8));
    v8_far_war.diplomacy.relations[1].state = RelationState::War;
    assert_eq!(
        normal(&v8_far_war).imminent_victory_side_war_penalty(r_t),
        None
    );

    let mut v8_wall = build(8, off(12, 8));
    for y in 0..20 {
        let idx = v8_wall.index(off(11, y)).unwrap();
        v8_wall.tiles[idx].terrain = Some(legatum_core::Terrain::Mountains);
    }
    assert_eq!(
        normal(&v8_wall).imminent_victory_side_war_penalty(r_t),
        None
    );

    let mut v8_scout = build(8, off(12, 8));
    v8_scout.units[0].kind = UnitKind::Scout;
    assert_eq!(
        normal(&v8_scout).imminent_victory_side_war_penalty(r_t),
        None
    );

    // No paper-war reward: empty-army rival costs the same at Peace and in name-only War.
    for vp in [8, 9] {
        let mut v_paper = build(vp, off(12, 8));
        let at_peace = normal(&v_paper).imminent_victory_side_war_penalty(r_t);
        v_paper.diplomacy.relations[2].state = RelationState::War;
        assert_eq!(
            normal(&v_paper).imminent_victory_side_war_penalty(r_t),
            at_peace
        );
    }

    // Simultaneous verified fighter + diversion takes the larger cost once (max, not sum).
    let with_deployed_rival = |leader_x: i32| {
        let mut v = ViewBuilder {
            view: build(9, off(leader_x, 8)),
        }
        .unit(20, rival, UnitKind::Spearman, off(leader_x - 1, 8))
        .unit(21, rival, UnitKind::Spearman, off(leader_x - 1, 9))
        .build();
        v.diplomacy.relations[2].state = RelationState::War;
        v
    };
    assert_eq!(
        normal(&with_deployed_rival(12)).imminent_victory_side_war_penalty(r_t),
        Some(("runaway side war", -380)),
        "full-reach diversion (-380) outweighs verified fighter (-200) without summing to -580"
    );
    assert_eq!(
        normal(&with_deployed_rival(18)).imminent_victory_side_war_penalty(r_t),
        Some((
            "side war on leader fighter",
            -crate::plan::IMMINENT_LEADER_FIGHTER_SIDE_WAR_PENALTY
        )),
        "verified fighter (-200) outweighs partial-reach diversion (-190) without summing to -390"
    );

    // Betrayal does not exempt reachable diversion, and does not disturb #4382 on a 9/10 tie.
    let mut v8_betray = build(8, off(12, 8));
    v8_betray.diplomacy.betrayals.push(Betrayal {
        by: r_t,
        against: v8_betray.team,
        turn: 170,
        until: 200,
    });
    assert_eq!(
        normal(&v8_betray).imminent_victory_side_war_penalty(r_t),
        Some(("runaway side war", -320))
    );

    let mut v_tie = with_deployed_rival(22);
    let extra_id = legatum_core::PlayerId(4);
    let extra_t = legatum_core::TeamId(4);
    let mut extra_pub = v_tie.players[0].clone();
    extra_pub.id = extra_id;
    extra_pub.team = extra_t;
    extra_pub.name = "Tied".into();
    extra_pub.vp = 9;
    v_tie.players.push(extra_pub);
    v_tie.standings.push(make_standing(extra_t, extra_id, 9));
    v_tie.diplomacy.betrayals.push(Betrayal {
        by: r_t,
        against: v_tie.team,
        turn: 170,
        until: 200,
    });
    assert_eq!(
        legatum_core::diplomacy::coalition::target_view(&v_tie),
        None
    );
    assert_eq!(
        normal(&v_tie).imminent_victory_side_war_penalty(r_t),
        Some((
            "side war on leader fighter",
            -crate::plan::IMMINENT_LEADER_FIGHTER_SIDE_WAR_PENALTY
        ))
    );

    // Direct alliance exemptions (planner allied to leader; victim allied to leader) and guards.
    let mut v8_we_allied = v8.clone();
    v8_we_allied.diplomacy.relations[1].state = RelationState::Alliance;
    v8_we_allied.diplomacy.relations[1].security = Some(SecurityTreaty {
        id: 1,
        started_turn: 175,
        protected_until: 190,
        coalition_target: None,
    });
    assert_eq!(
        normal(&v8_we_allied).imminent_victory_side_war_penalty(r_t),
        None
    );

    let mut v8_vic_allied = v8.clone();
    v8_vic_allied.diplomacy.relations[2].state = RelationState::Alliance;
    assert_eq!(
        normal(&v8_vic_allied).imminent_victory_side_war_penalty(r_t),
        None
    );

    assert_eq!(normal(&v8).imminent_victory_side_war_penalty(l_t), None);
    let mut v8_unmet = v8.clone();
    v8_unmet.diplomacy.met.retain(|&t| t != l_t);
    assert_eq!(
        normal(&v8_unmet).imminent_victory_side_war_penalty(r_t),
        None
    );
    assert_eq!(
        make_runaway_planner(&v8, legatum_core::Faction::Rome, AiDifficulty::Easy)
            .imminent_victory_side_war_penalty(r_t),
        None
    );

    // Bounded: a high-value capital capture at 8/10 VP stays competitive (positive candidate score)
    // even while carrying the -380 diversion term against a strict 9/10 leader.
    let mut v_cap = ViewBuilder {
        view: build(9, off(12, 8)),
    }
    .unit(11, ME, UnitKind::Spearman, off(8, 8))
    .unit(12, ME, UnitKind::Spearman, off(9, 8))
    .unit(13, ME, UnitKind::Spearman, off(9, 9))
    .build();
    v_cap.standings[0].vp = 8;
    v_cap.cities[1].is_capital = true;
    v_cap.cities[1].hp = 40;
    v_cap.diplomacy.actions.push(make_decl_action(r_t, 180));
    let cap = normal(&v_cap)
        .plan_candidates()
        .into_iter()
        .find(|c| matches!(c.kind, PlanKind::Campaign { against, .. } if against == r_t))
        .expect("capital capture candidate should exist");
    assert!(
        cap.terms
            .iter()
            .any(|(k, v)| k == "runaway side war" && *v == -380)
    );
    assert!(
        cap.value > 0,
        "high-value capital capture should keep a positive candidate score: {cap:?}"
    );
}

#[test]
fn coalition_target_boundary_plan_choices_on_consecutive_turns() {
    use legatum_core::diplomacy::RelationState;

    let rival = ENEMY; // Team 2
    let leader = legatum_core::PlayerId(3); // Team 3

    let make_view = |turn: u32, rival_vp: u32, leader_vp: u32, at_war_rival: bool| {
        let mut v = ViewBuilder::new(32, 20)
            .faction(legatum_core::Faction::Athens)
            .city(1, ME, off(2, 8), 8)
            .city(11, ME, off(2, 12), 8)
            .city(12, ME, off(2, 4), 8)
            .city(13, ME, off(2, 16), 8)
            .city(2, rival, off(13, 8), 1)
            .city(21, rival, off(16, 14), 8)
            .city(22, rival, off(16, 2), 8)
            .city(23, rival, off(16, 18), 8)
            .city(3, leader, off(10, 12), 8)
            .city(31, leader, off(18, 12), 8)
            .city(32, leader, off(18, 6), 8)
            .unit(10, ME, UnitKind::Spearman, off(5, 8))
            .unit(11, ME, UnitKind::Spearman, off(6, 8))
            .unit(12, ME, UnitKind::Spearman, off(6, 9))
            .unit(13, ME, UnitKind::Archer, off(5, 9))
            .unit(20, rival, UnitKind::Spearman, off(5, 12))
            .unit(21, rival, UnitKind::Archer, off(6, 12))
            .unit(30, leader, UnitKind::Spearman, off(10, 13))
            .unit(31, leader, UnitKind::Spearman, off(11, 12))
            .unit(32, leader, UnitKind::Spearman, off(11, 13))
            .unit(33, leader, UnitKind::Spearman, off(9, 12))
            .build();
        v.turn = turn;
        v.diplomacy.legacy = false;
        let (me_t, r_t, l_t) = (v.team, v.team_of(rival), v.team_of(leader));
        v.diplomacy.met = vec![r_t, l_t];
        v.diplomacy.relations = vec![
            make_rel(
                me_t,
                r_t,
                if at_war_rival {
                    RelationState::War
                } else {
                    RelationState::Peace
                },
                if at_war_rival { 181 } else { 1 },
            ),
            make_rel(me_t, l_t, RelationState::Peace, 1),
            make_rel(r_t, l_t, RelationState::Peace, 1),
        ];
        if !at_war_rival {
            v.diplomacy.actions.push(make_decl_action(r_t, turn));
        }
        v.diplomacy.actions.push(make_decl_action(l_t, turn));
        v.standings = vec![
            make_standing(me_t, ME, 4),
            make_standing(r_t, rival, rival_vp),
            make_standing(l_t, leader, leader_vp),
        ]
        .into();
        v
    };

    let cand_score = |v: &legatum_core::PlayerView| {
        make_runaway_planner(v, legatum_core::Faction::Athens, AiDifficulty::Normal)
            .plan_candidates()
            .into_iter()
            .find(|c| matches!(c.kind, PlanKind::Campaign { against, .. } if against == v.team_of(rival)))
            .expect("borderline rival Campaign candidate should exist")
            .value
    };
    let on_val = cand_score(&make_view(180, 4, 6, false));
    let off_val = cand_score(&make_view(181, 5, 6, false));
    assert!(
        on_val < -80 && off_val > 80,
        "fixture must straddle 2*switch_margin=80 across 6/10 vs 4/10 and 6/10 vs 5/10: on={on_val}, off={off_val}"
    );

    // Step across T180 (6 vs 4, -200) -> T181 (6 vs 5, 0) -> T182 (6 vs 4) -> T183 (6 vs 5).
    // T180 holds Economy with no war declaration; T181 switches to Campaign and declares on rival;
    // once at War (with stale DeclareWar removed), the new-war penalty is None and T182/T183 keep
    // a war plan without reverting to Economy.
    let mut brain = crate::ScriptedBrain::with_difficulty(
        legatum_core::Faction::Athens,
        7,
        ME,
        AiDifficulty::Normal,
    );
    let mut at_war = false;
    let mut first_decl_turn = None;
    let mut plans = Vec::new();
    for (turn, r_vp, l_vp) in [(180, 4, 6), (181, 5, 6), (182, 4, 6), (183, 5, 6)] {
        let v = make_view(turn, r_vp, l_vp, at_war);
        if at_war {
            assert_eq!(
                make_runaway_planner(&v, legatum_core::Faction::Athens, AiDifficulty::Normal)
                    .imminent_victory_side_war_penalty(v.team_of(rival)),
                None
            );
        }
        let orders = brain.orders(&v);
        if orders
            .iter()
            .any(|o| matches!(o, Order::DeclareWar { against, .. } if *against == v.team_of(rival)))
        {
            first_decl_turn.get_or_insert(turn);
            at_war = true;
        }
        plans.push(brain.campaigns.plan.active.as_ref().map(|p| p.kind.clone()));
    }
    assert_eq!(
        first_decl_turn,
        Some(181),
        "war must be declared on the T181 6-vs-5 turn"
    );
    assert_eq!(plans[0], Some(PlanKind::Economy));
    assert!(matches!(
        plans[1],
        Some(PlanKind::Campaign { against, .. }) if against == legatum_core::TeamId(2)
    ));
    assert!(
        matches!(
            plans[2],
            Some(PlanKind::Hold { .. } | PlanKind::Campaign { .. })
        ) && plans[2] == plans[3],
        "after T181 declares war, T182 (6 vs 4) and T183 (6 vs 5) must stay on a stable war plan: {plans:?}"
    );
}

#[test]
fn peaceful_campaign_scoring_keeps_active_urgent_and_immediate_wars() {
    use crate::search::{SearchConfig, SearchHook};
    use legatum_core::{Faction, diplomacy::RelationState};
    let mut v = ViewBuilder::new(24, 16)
        .city(1, ME, off(2, 8), 6)
        .city(2, ENEMY, off(13, 8), 1)
        .unit(10, ME, UnitKind::Spearman, off(5, 8))
        .unit(11, ME, UnitKind::Spearman, off(6, 8))
        .unit(12, ME, UnitKind::Spearman, off(6, 9))
        .unit(13, ME, UnitKind::Archer, off(5, 9))
        .build();
    v.turn = 25;
    let team = v.team_of(ENEMY);
    crate::fixture::set_armies(&mut v, &[(ME, 80), (ENEMY, 160)]);
    v.diplomacy.legacy = false;
    v.diplomacy.met = vec![team];
    v.diplomacy.actions.push(make_decl_action(team, v.turn));
    v.diplomacy.relations = vec![make_rel(v.team, team, RelationState::Peace, 1)];
    v.standings = vec![make_standing(v.team, ME, 1), make_standing(team, ENEMY, 1)].into();
    let brain = ScriptedBrain::with_difficulty(Faction::Athens, 7, ME, AiDifficulty::Normal);
    let offered = |view: &legatum_core::PlayerView, win_plan| {
        let mut p = make_runaway_planner(view, Faction::Athens, AiDifficulty::Normal);
        p.campaigns.plan.fronts = true;
        p.search = Some(SearchHook {
            brain: &brain,
            config: SearchConfig {
                win_plan,
                ..SearchConfig::fast_normal()
            },
            oracle: None,
        });
        p.plan_candidates()
            .iter()
            .any(|c| matches!(c.kind, PlanKind::Campaign { against, .. } if against == team))
    };
    assert!(offered(&v, false));
    assert!(!offered(&v, true));
    v.standings[1].vp = 9;
    assert!(offered(&v, true));
    v.standings[1].vp = 1;
    let mut war = v.clone();
    war.diplomacy.relations = vec![make_rel(v.team, team, RelationState::War, 1)];
    war.diplomacy.actions.clear();
    assert!(offered(&war, true));
    v.cities[1].pos = off(7, 8);
    assert!(crate::search::win_plan::peaceful_war_veto(
        &v,
        brain.win_plan
    )(team));
    assert!(offered(&v, true));
}
