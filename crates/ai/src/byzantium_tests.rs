//! Byzantium's Buy a city and the fall of Constantinople, both sides (`byzantium.rs`).
use crate::fixture::{ENEMY, ME, ViewBuilder, off};
use crate::scripted::Planner;
use legatum_core::buy_city::{CapitalFallView, CityBuyView};
use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState};
use legatum_core::view::PlayerView;
use legatum_core::{Breakdown, CityId, Faction, Order, PlayerId, ProductionItem, UnitId, UnitKind};

fn peace(v: &mut PlayerView, a: PlayerId, b: PlayerId) {
    v.diplomacy.legacy = false;
    let (a, b) = (v.team_of(a), v.team_of(b));
    v.diplomacy.relations.push(Relation {
        a,
        b,
        state: RelationState::Peace,
        effective_turn: 1,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: None,
        declarers: Vec::new(),
    });
}

fn breakdown(price: i32) -> Breakdown {
    let mut b = Breakdown::default();
    b.add("Base price", price);
    b
}

fn buy(city: u32, buyer: PlayerId, price: i32, blocker: Option<&str>) -> CityBuyView {
    CityBuyView {
        city: CityId(city),
        buyer,
        price,
        breakdown: breakdown(price),
        blocker: blocker.map(Into::into),
        base_price: price,
        buildings_gold: 0,
        holds_goal: false,
        guards: 0,
        short_of_gold: 0,
    }
}

/// Byzantium (me) at turn 60 with its capital and a second city, a rival city of population 4
/// next to its land for `price`, and `gold` in the treasury.
fn buyer_view(price: i32, gold: i32) -> PlayerView {
    let mut v = ViewBuilder::new(40, 24)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 4), 4)
        .city(2, ME, off(10, 4), 3)
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .unit(2, ME, UnitKind::Spearman, off(10, 4))
        .city(10, ENEMY, off(30, 18), 5)
        .city(11, ENEMY, off(14, 4), 4)
        .build();
    v.turn = 60;
    peace(&mut v, ME, ENEMY);
    v.economy.gold = gold;
    v.economy.gold_per_turn = breakdown(20);
    v.players[ENEMY.0 as usize].gold = 0;
    let blocker = (gold < price).then(|| format!("Needs {price} Gold: you have {gold}"));
    let mut row = buy(11, ME, price, blocker.as_deref());
    row.short_of_gold = (price - gold).max(0);
    v.city_buys = vec![row];
    v
}

fn rival_unit(v: &mut PlayerView, id: u32, col: i32) {
    v.units.push(
        ViewBuilder::new(40, 24)
            .unit(id, ENEMY, UnitKind::Spearman, off(col, 4))
            .build()
            .units[0]
            .clone(),
    );
}

fn planner(v: &PlayerView) -> Planner<'_> {
    let mut p = crate::fixture::planner(v, 7);
    p.difficulty = legatum_core::AiDifficulty::Hard;
    p
}

fn hard_byz_planner(v: &PlayerView) -> Planner<'_> {
    let mut p = planner(v);
    p.knobs = crate::knobs::Knobs::for_faction_difficulty(
        Faction::Byzantium,
        legatum_core::AiDifficulty::Hard,
    );
    p.decisions = crate::params::DecisionParams::builtin_for_difficulty(
        Faction::Byzantium,
        legatum_core::AiDifficulty::Hard,
    );
    p
}

fn buys(p: &Planner<'_>) -> Vec<CityId> {
    p.orders
        .iter()
        .filter_map(|o| match o {
            Order::BuyCity { city } => Some(*city),
            _ => None,
        })
        .collect()
}

#[test]
fn byzantium_buys_a_cheap_undefended_city_and_gene_zero_never_buys() {
    let v = buyer_view(390, 600);
    let mut p = planner(&v);
    p.plan_city_purchase();
    assert_eq!(buys(&p), vec![CityId(11)]);
    assert_eq!(
        p.gold_left,
        600 - 390,
        "the price is taken from this turn's Gold"
    );

    let mut p = planner(&v);
    p.decisions.buy_city_value = 0;
    p.plan_city_purchase();
    assert!(buys(&p).is_empty());
}

#[test]
fn byzantium_banks_toward_a_purchase_income_pays_within_bank_turns() {
    // 390 Gold at 20 a turn: 100 now leaves too many turns; 300 does not.
    let far = buyer_view(390, 100);
    let mut p = planner(&far);
    p.plan_city_purchase();
    assert_eq!(p.city_buy_savings, 0);

    let near = buyer_view(390, 300);
    let mut p = planner(&near);
    p.plan_city_purchase();
    assert!(buys(&p).is_empty(), "{:?}", p.orders);
    assert_eq!(p.city_buy_savings, 390);
    assert!(
        p.gold_reserve() >= p.city_buy_savings,
        "routine purchases leave the banked Gold"
    );
}

#[test]
fn byzantium_skips_a_city_that_costs_more_than_it_is_worth() {
    let dear = buyer_view(5000, 6000);
    let mut p = planner(&dear);
    p.plan_city_purchase();
    assert!(buys(&p).is_empty());
}

/// Byzantium (me) with `n` cities, the first its capital, and a rival Spearman at Peace five
/// hexes from the capital.
fn empire(n: u32) -> PlayerView {
    let mut b = ViewBuilder::new(48, 24).faction(Faction::Byzantium);
    for i in 0..n {
        b = b.city(i + 1, ME, off(4 + 6 * i as i32, 4), 3);
    }
    let mut v = b
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .unit(90, ENEMY, UnitKind::Spearman, off(4, 9))
        .city(20, ENEMY, off(30, 20), 3)
        .build();
    peace(&mut v, ME, ENEMY);
    let enemy_team = v.team_of(ENEMY);
    v.diplomacy.actions.push(DiplomaticAction {
        new_wars: Vec::new(),
        calls: Vec::new(),
        also_agree: Vec::new(),
        order: Order::DeclareWar {
            against: enemy_team,
            breach: false,
        },
        effective_turn: v.turn,
        cost: 0,
        blocked_reason: None,
        upkeep: 0,
        betrayal: false,
    });
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
    }];
    v
}

#[test]
fn the_capital_guard_grows_with_the_empire() {
    let small = empire(2);
    let big = empire(7);
    let (ps, pb) = (planner(&small), planner(&big));
    let (cs, cb) = (&small.cities[0], &big.cities[0]);
    assert!(pb.capital_pressed(cb));
    assert_eq!(ps.byz_capital_wanted_guards(cs), 1);
    assert_eq!(pb.byz_capital_wanted_guards(cb), 3);
    // One guard stands in each: the small empire is content, the big one wants two more.
    assert_eq!(ps.byz_capital_garrison_value(cs), 0);
    assert_eq!(pb.byz_capital_garrison_value(cb), 1200 + 400 * 6);
    assert!(pb.byz_capital_walls_value(cb) > ps.byz_capital_walls_value(cs));
    assert!(ps.byz_capital_walls_value(cs) > 0);
    // Another city is not the capital.
    assert_eq!(pb.byz_capital_walls_value(&big.cities[1]), 0);

    let mut off_gene = planner(&big);
    off_gene.decisions.byz_capital_guard = 0;
    assert_eq!(off_gene.byz_capital_walls_value(cb), 0);
}

#[test]
fn byzantium_builds_the_walls_of_constantinople_and_rivals_value_breaching_them() {
    // Our original capital: the Walls of Constantinople are the goal's 2 VP (core refuses them
    // anywhere else, so the option only appears there).
    let v = empire(3);
    let p = planner(&v);
    let capital = &v.cities[0];
    assert_eq!(p.constantinople_walls_value(capital, 8), 2 * 1500);
    // Built already, or finishing too late to score: nothing.
    let mut built = capital.clone();
    built.constantinople_walls = true;
    assert_eq!(p.constantinople_walls_value(&built, 8), 0);
    assert_eq!(p.constantinople_walls_value(capital, -1), 0);
    // Our own walls are nothing to deny.
    assert_eq!(p.constantinople_walls_denial(&built), 0);

    // A rival of a Byzantium whose capital stands behind the Walls: taking the city ends the
    // goal, so the capture is worth the goal's VP on top of the collapse.
    let byz = PlayerId(3);
    let mut r = ViewBuilder::new(40, 24)
        .city(1, ME, off(4, 4), 3)
        .city(30, byz, off(20, 4), 3)
        .build();
    r.players[3].faction = Faction::Byzantium;
    r.cities[1].constantinople_walls = true;
    let rival = planner(&r);
    assert_eq!(rival.constantinople_walls_denial(&r.cities[1]), 2 * 100);
    assert_eq!(rival.capture_goal_swing(&r.cities[1]).1, 2);
    r.cities[1].constantinople_walls = false;
    assert_eq!(planner(&r).constantinople_walls_denial(&r.cities[1]), 0);
}

#[test]
fn a_city_touching_byzantium_wants_a_defender_in_peace() {
    let mut v = ViewBuilder::new(40, 24)
        .faction(Faction::Athens)
        .city(1, ME, off(4, 4), 3)
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .city_with_detail(5, ME, off(12, 4), 3)
        .city(20, ENEMY, off(18, 4), 3)
        .build();
    peace(&mut v, ME, ENEMY);
    v.city_buys = vec![buy(5, ENEMY, 330, None)];
    let p = planner(&v);
    assert_eq!(p.byz_border_guard_value(&v.cities[1]), 2200 * 30 / 100);
    assert_eq!(p.byz_border_guard_value(&v.cities[0]), 0, "not touching");
}

#[test]
fn rivals_value_a_byzantine_capital_as_every_byzantine_city() {
    let byz = PlayerId(3);
    let mut v = ViewBuilder::new(40, 24)
        .city(1, ME, off(4, 4), 3)
        .city(30, byz, off(20, 4), 3)
        .city(31, byz, off(26, 4), 3)
        .city(32, byz, off(26, 10), 3)
        .build();
    v.players[3].faction = Faction::Byzantium;
    v.players[3].cities = 4; // one unseen
    v.byzantine_capitals = vec![CapitalFallView {
        player: byz,
        capital: Some(CityId(30)),
    }];
    let p = planner(&v);
    assert_eq!(p.byz_collapse_cities(&v.cities[1]).len(), 3);
    let value = p.byz_collapse_value(&v.cities[1]);
    assert_eq!(
        value,
        2 * crate::production::city_keep_value(&v.cities[2])
            + crate::production::new_city_keep_value(1)
    );
    assert_eq!(p.byz_collapse_value(&v.cities[2]), 0, "not the capital");

    let mut p = planner(&v);
    p.decisions.byz_capital_target = 0;
    assert_eq!(p.byz_collapse_value(&v.cities[1]), 0);
}

fn existential_planner(v: &PlayerView) -> Planner<'_> {
    let mut p = planner(v);
    p.decisions.byz_capital_existential = 1;
    p
}

#[test]
fn existential_defense_flags_obsolete_two_unit_garrison_against_higher_era_siege_approach() {
    // 5-city Byzantine empire (Renaissance, era 4) at war with an Industrial rival (era 5)
    // approaching Constantinople from 8 hexes away with a Siege-equipped Rifleman.
    // Two obsolete/wounded Renaissance-or-earlier units stand beside Constantinople.
    let mut b = ViewBuilder::new(48, 24).faction(Faction::Byzantium);
    for i in 0..5 {
        b = b.city(i + 1, ME, off(4 + 5 * i as i32, 4), 4);
    }
    let mut v = b
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .unit(2, ME, UnitKind::Spearman, off(5, 4))
        .unit(3, ME, UnitKind::Musketman, off(10, 4)) // nearby reinforcement (not sole garrison)
        .unit(4, ME, UnitKind::Spearman, off(9, 4)) // garrison of city 2
        .unit(90, ENEMY, UnitKind::Rifleman, off(4, 12)) // 8 hexes south of Constantinople
        .city(20, ENEMY, off(30, 20), 5)
        .build();
    v.players[ME.0 as usize].era = 4;
    v.players[ENEMY.0 as usize].era = 5;
    v.units.iter_mut().find(|u| u.id == UnitId(1)).unwrap().hp = 50;
    v.units
        .iter_mut()
        .find(|u| u.id == UnitId(90))
        .unwrap()
        .siege = true;
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
    }];

    // Legacy byz_capital_guard (gene 0): 8 hexes is outside CAPITAL_REACH (6), and 2 bodies
    // would satisfy byz_capital_wanted_guards (= 2 for 5 cities).
    let legacy = planner(&v);
    assert!(!legacy.byz_capital_pressed(&v.cities[0]));
    assert_eq!(legacy.byz_capital_garrison_value(&v.cities[0]), 0);

    // Existential defense (gene 1): detects the approaching higher-era Siege threat at dist 8,
    // recognizes that 2 obsolete/wounded Spearmen are outgunned, and prioritizes capital &
    // nearby-city reinforcement production plus recalling unit 3.
    let mut p = existential_planner(&v);
    let threat = p.byz_capital_threat(&v.cities[0]);
    assert!(threat.threatened, "{threat:?}");
    assert!(threat.defense_shortfall > 0, "{threat:?}");
    assert!(p.byz_capital_pressed(&v.cities[0]));
    assert!(p.byz_capital_garrison_value(&v.cities[0]) > 0);
    assert!(p.byz_capital_walls_value(&v.cities[0]) > 0);
    assert!(p.byz_capital_reinforce_value(&v.cities[1]) > 0);

    let army: Vec<_> = p
        .ctx
        .own_units
        .iter()
        .copied()
        .filter(|u| u.military && u.kind != UnitKind::Scout)
        .collect();
    p.secure_capital(&army);
    assert!(
        p.orders.iter().any(|o| matches!(
            o,
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if *unit == UnitId(3) && to.distance(off(4, 4)) <= 1
        )),
        "expected nearby reinforcement unit 3 to move toward Constantinople, got {:?}",
        p.orders
    );
}

#[test]
fn existential_defense_prioritizes_capital_defender_upgrade_and_emergency_buy() {
    let mut v = ViewBuilder::new(40, 24)
        .faction(Faction::Byzantium)
        .city_with_detail(1, ME, off(4, 4), 5)
        .city(2, ME, off(12, 4), 4)
        .city(3, ME, off(18, 4), 4)
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .unit(90, ENEMY, UnitKind::Rifleman, off(4, 11))
        .city(20, ENEMY, off(30, 18), 5)
        .build();
    v.turn = 80;
    v.economy.gold = 300;
    v.economy.gold_per_turn = breakdown(20);
    v.players[ME.0 as usize].era = 4;
    v.players[ENEMY.0 as usize].era = 5;
    v.units
        .iter_mut()
        .find(|u| u.id == UnitId(90))
        .unwrap()
        .siege = true;
    // Make the capital's Spearman upgradeable to Phalangite (resource-free) for 100 Gold.
    let guard = v.units.iter_mut().find(|u| u.id == UnitId(1)).unwrap();
    guard.upgrade_cost = Some(100);
    guard.upgrade_to = Some(UnitKind::Phalangite);
    guard.upgrade_breakdown = Some(breakdown(100));
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
    }];
    // Also add a tempting buyable rival city to verify city purchase is deferred.
    v.city_buys = vec![buy(20, ME, 200, None)];

    let mut p = existential_planner(&v);
    p.decisions.modernization_upgrade = 100;
    assert!(p.byz_capital_defender_upgrade(&v.units[0]));
    p.plan_city_purchase();
    assert!(
        buys(&p).is_empty(),
        "must not spend Gold buying a rival city while Constantinople is existentially threatened"
    );

    p.plan_modernization();
    assert!(
        p.orders.contains(&Order::UpgradeUnit { unit: UnitId(1) }),
        "expected capital defender upgrade, got {:?}",
        p.orders
    );

    // After upgrade, remaining Gold (200) buys emergency defense in Constantinople.
    let mut v2 = v.clone();
    v2.economy.gold = 250;
    if let Some(d) = v2.cities[0].detail.as_mut() {
        for o in &mut d.options {
            if matches!(
                o.item,
                ProductionItem::Unit {
                    unit: UnitKind::Spearman
                }
            ) {
                o.buy_cost = Some(120);
                o.buy_blocker = None;
            }
        }
    }
    let mut p2 = existential_planner(&v2);
    p2.buy_byz_capital_defense();
    assert!(
        p2.orders
            .iter()
            .any(|o| matches!(o, Order::BuyItem { city, .. } if *city == CityId(1))),
        "expected emergency defense purchase in Constantinople, got {:?}",
        p2.orders
    );
}

#[test]
fn existential_stake_scales_with_dependent_empire_cities_and_population() {
    let small = empire(2);
    let big = empire(6);
    let mut rich_small = empire(2);
    rich_small.cities[1].population = 10;

    let ps = existential_planner(&small);
    let pb = existential_planner(&big);
    let pr = existential_planner(&rich_small);

    let s_small = ps.byz_capital_existential_stake(&small.cities[0]);
    let s_big = pb.byz_capital_existential_stake(&big.cities[0]);
    let s_rich = pr.byz_capital_existential_stake(&rich_small.cities[0]);

    assert!(s_small > 0);
    assert!(
        s_big > s_small,
        "more dependent cities must raise existential stake: {s_big} > {s_small}"
    );
    assert!(
        s_rich > s_small,
        "larger dependent city population must raise existential stake: {s_rich} > {s_small}"
    );
}

#[test]
fn safe_capital_with_no_approaching_threat_preserves_normal_expansion_and_city_buys() {
    let mut v = buyer_view(390, 600);
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
    }];
    // Place a distant enemy unit far away (not approaching Constantinople).
    rival_unit(&mut v, 95, 35);

    let mut p = existential_planner(&v);
    let threat = p.byz_capital_threat(&v.cities[0]);
    assert!(!threat.threatened, "{threat:?}");
    assert_eq!(p.byz_capital_garrison_value(&v.cities[0]), 0);
    assert_eq!(p.byz_capital_walls_value(&v.cities[0]), 0);
    assert_eq!(p.byz_capital_reinforce_value(&v.cities[1]), 0);
    assert!(p.byz_capital_under_existential_threat().is_none());

    // Normal city purchase still runs when Constantinople is secure.
    p.plan_city_purchase();
    assert_eq!(buys(&p), vec![CityId(11)]);
}

#[test]
fn pillar_six_unseen_enemies_behind_fog_do_not_trigger_existential_defense() {
    let mut v = ViewBuilder::new(40, 24)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 4), 5)
        .city(2, ME, off(10, 4), 4)
        .city(3, ME, off(16, 4), 4)
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .city(20, ENEMY, off(30, 18), 5)
        .build();
    // Huge public era/army gap, but NO enemy units in PlayerView::units or threat_observations.
    v.players[ME.0 as usize].era = 4;
    v.players[ENEMY.0 as usize].era = 6;
    v.players[ENEMY.0 as usize].army = 2000;
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
    }];

    let p = existential_planner(&v);
    assert!(
        !p.byz_capital_threat(&v.cities[0]).threatened,
        "unseen enemies behind fog must never trigger existential defense"
    );
    assert!(p.byz_capital_under_existential_threat().is_none());

    // Once an enemy unit is legitimately remembered in observed_threats (on a fogged tile)
    // within approach range, existential defense reacts using only that remembered observation.
    let mut remembered = v.clone();
    remembered.turn = 80;
    let obs_pos = off(4, 11);
    if let Some(i) = remembered.index(obs_pos) {
        remembered.tiles[i].visible = false;
    }
    remembered
        .observed_threats
        .push(legatum_core::state::ThreatObservation {
            unit: UnitId(99),
            owner: ENEMY,
            kind: UnitKind::Rifleman,
            pos: obs_pos,
            seen_turn: 79,
        });
    let pr = existential_planner(&remembered);
    let threat = pr.byz_capital_threat(&remembered.cities[0]);
    assert!(
        threat.threatened && threat.defense_shortfall > 0,
        "legitimately remembered approaching threat should trigger defense: {threat:?}"
    );
}

#[test]
fn existential_recall_counts_distance_two_incrementally_and_calls_farther_spare() {
    let mut v = ViewBuilder::new(40, 24)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 4), 5)
        .city(2, ME, off(12, 4), 4)
        .unit(1, ME, UnitKind::Spearman, off(4, 4))
        .unit(2, ME, UnitKind::Spearman, off(6, 4)) // distance 2: value 80, credited 60
        .unit(3, ME, UnitKind::Spearman, off(8, 4)) // distance 4: spare reinforcement
        .unit(90, ENEMY, UnitKind::Spearman, off(4, 9)) // distance 5 enemy
        .city(20, ENEMY, off(30, 18), 5)
        .build();
    for (id, strength) in [(1, 20), (2, 40), (3, 40), (90, 40)] {
        let u = v.units.iter_mut().find(|u| u.id == UnitId(id)).unwrap();
        u.strength = strength;
        u.hp = 100;
        u.max_moves = 2;
    }
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
    }];

    let mut p = existential_planner(&v);
    let threat = p.byz_capital_threat(&v.cities[0]);
    assert!(threat.threatened, "{threat:?}");
    assert_eq!(threat.local_defense, 80, "{threat:?}");
    assert_eq!(threat.required_defense, 130, "{threat:?}");
    assert_eq!(threat.defense_shortfall, 50, "{threat:?}");

    let army: Vec<_> = p
        .ctx
        .own_units
        .iter()
        .copied()
        .filter(|u| u.military && u.kind != UnitKind::Scout)
        .collect();
    p.secure_capital(&army);

    let moved_to_ring = |id: u32| {
        p.orders.iter().any(|o| {
            matches!(
                o,
                Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                    if *unit == UnitId(id) && to.distance(off(4, 4)) <= 1
            )
        })
    };
    assert!(
        moved_to_ring(2),
        "expected distance-2 defender unit 2 to move into the capital ring, got {:?}",
        p.orders
    );
    assert!(
        moved_to_ring(3),
        "expected farther spare unit 3 to also be recalled since unit 2 only adds +20 incremental defense, got {:?}",
        p.orders
    );
}

#[test]
fn hard_byzantium_buys_affordable_city_before_banking_and_skips_savings_at_war() {
    // Two profitable buyable cities: city 11 is affordable now (350g, pop 4), city 12 is
    // larger/higher gain (pop 9) but unaffordable now (550g, reachable within bank turns).
    // Hard Byzantium should buy city 11 immediately rather than banking for city 12.
    let mut v = ViewBuilder::new(20, 12)
        .faction(Faction::Byzantium)
        .city(1, ME, off(2, 2), 6)
        .city(11, ENEMY, off(8, 2), 4)
        .city(12, ENEMY, off(14, 2), 9)
        .build();
    v.turn = 60;
    peace(&mut v, ME, ENEMY);
    v.economy.gold = 400;
    v.economy.gold_per_turn = breakdown(40);
    let mut expensive = buy(12, ME, 550, Some("Needs 550 Gold: you have 400"));
    expensive.short_of_gold = 150;
    v.city_buys = vec![buy(11, ME, 350, None), expensive.clone()];
    let mut p = planner(&v);
    p.plan_city_purchase();
    assert_eq!(buys(&p), vec![CityId(11)]);

    // When only unaffordable city 12 is available and Hard Byzantium is at war, it must NOT
    // freeze Gold in `city_buy_savings` (so modernization upgrades stay unlocked).
    let mut v_war = ViewBuilder::new(20, 12)
        .faction(Faction::Byzantium)
        .city(1, ME, off(2, 2), 6)
        .city(12, ENEMY, off(14, 2), 9)
        .build();
    v_war.turn = 60;
    v_war.economy.gold = 400;
    v_war.economy.gold_per_turn = breakdown(40);
    v_war.city_buys = vec![expensive];
    let mut p_war = planner(&v_war);
    p_war.plan_city_purchase();
    assert!(buys(&p_war).is_empty());
    assert_eq!(
        p_war.city_buy_savings, 0,
        "Hard Byzantium must not lock Gold in city_buy_savings while at war"
    );
}

#[test]
fn hard_byzantium_defers_slow_walls_of_constantinople_early_and_scales_when_ready() {
    let mut v = ViewBuilder::new(20, 12)
        .faction(Faction::Byzantium)
        .city_with_detail(1, ME, off(2, 2), 5)
        .build();
    v.turn = 60;
    let p_early = planner(&v);
    // 35 turns at T60 (> 24 turns and < T95): defer so Constantinople snowballs first.
    assert_eq!(p_early.constantinople_walls_value(&v.cities[0], 35), 0);
    // Once build time drops to <= 24 turns, it scores strongly with duration scaling.
    assert_eq!(
        p_early.constantinople_walls_value(&v.cities[0], 20),
        375 * 20
    );

    // At T95+, even a >24-turn build is no longer deferred.
    let mut v_late = v.clone();
    v_late.turn = 95;
    let p_late = planner(&v_late);
    assert!(p_late.constantinople_walls_value(&v_late.cities[0], 28) > 0);
}

#[test]
fn hard_byzantium_production_chooser_enforces_walls_start_threshold_and_keeps_started_build() {
    use legatum_core::BuildingKind;
    use legatum_core::economy::CityYields;
    use legatum_core::view::ProductionOption;

    let opt = |item: ProductionItem, cost: i32, turns: i32| ProductionOption {
        item,
        cost,
        production_stored: 0,
        production_banked: 0,
        buy_cost: None,
        buy_blocker: None,
        buy_block: None,
        buy_quote: Default::default(),
        yields: CityYields::empty(),
        turns,
        supply_need: None,
        resource_blocker: None,
        improvement: None,
        upkeep: None,
        wonder: None,
    };

    let mut v = ViewBuilder::new(20, 12)
        .faction(Faction::Byzantium)
        .city_with_detail(1, ME, off(2, 2), 5)
        .unit(1, ME, UnitKind::Spearman, off(2, 2))
        .build();
    v.turn = 60;
    let d = v.cities[0].detail.as_mut().unwrap();
    // Sole option: deferred unstarted >24-turn WallsOfConstantinople before T95 must score 0
    // on Hard and NOT be selected even with no competing option.
    d.options = vec![opt(
        ProductionItem::Building {
            building: BuildingKind::WallsOfConstantinople,
        },
        600,
        35,
    )];
    let mut p = hard_byz_planner(&v);
    p.plan_cities();
    let chosen = p.orders.iter().find_map(|o| match o {
        Order::SetProduction { item, .. } => Some(*item),
        _ => None,
    });
    assert_eq!(
        chosen, None,
        "Hard Byzantium must not select unstarted >24-turn WallsOfConstantinople before T95 even as sole option"
    );

    // Easy/Normal preserve the original fallback (`+ k.military * 2`) when helper returns 0.
    let mut v_late_normal = v.clone();
    v_late_normal.turn = 295;
    let mut p_normal = crate::fixture::planner(&v_late_normal, 7);
    p_normal.difficulty = legatum_core::AiDifficulty::Normal;
    p_normal.plan_cities();
    let chosen_normal = p_normal.orders.iter().find_map(|o| match o {
        Order::SetProduction { item, .. } => Some(*item),
        _ => None,
    });
    assert_eq!(
        chosen_normal,
        Some(ProductionItem::Building {
            building: BuildingKind::WallsOfConstantinople,
        }),
        "Normal Byzantium must preserve legacy fallback when constantinople_walls_value returns 0"
    );

    // Once WallsOfConstantinople is already underway on Hard, the chooser keeps it even if >24 turns remain.
    let mut v_started = v.clone();
    v_started.cities[0].detail.as_mut().unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::WallsOfConstantinople,
    });
    let mut p_started = hard_byz_planner(&v_started);
    p_started.plan_cities();
    let chosen_started = p_started.orders.iter().find_map(|o| match o {
        Order::SetProduction { item, .. } => Some(*item),
        _ => None,
    });
    assert!(
        chosen_started.is_none()
            || chosen_started
                == Some(ProductionItem::Building {
                    building: BuildingKind::WallsOfConstantinople,
                }),
        "already-started WallsOfConstantinople must not be interrupted, got {chosen_started:?}"
    );
}

#[test]
fn hard_byzantium_capital_guard_does_not_reward_delay_and_respects_hangar_cap() {
    use legatum_core::TechId;
    use legatum_core::economy::CityYields;
    use legatum_core::view::{AircraftView, ProductionOption};

    let opt = |item: ProductionItem, cost: i32, turns: i32| ProductionOption {
        item,
        cost,
        production_stored: 0,
        production_banked: 0,
        buy_cost: None,
        buy_blocker: None,
        buy_block: None,
        buy_quote: Default::default(),
        yields: CityYields::empty(),
        turns,
        supply_need: None,
        resource_blocker: None,
        improvement: None,
        upkeep: None,
        wonder: None,
    };

    // Part 1: Two modern defenders (both >= 70% of reference value) with different build times,
    // plus an obsolete Spearman (< 70%). The faster modern defender must win (no delay reward),
    // and the obsolete defender must not receive the capital guard bonus.
    let mut v = ViewBuilder::new(24, 16)
        .faction(Faction::Byzantium)
        .city_with_detail(1, ME, off(4, 4), 8)
        .city(2, ME, off(10, 4), 5)
        .city(3, ME, off(16, 4), 5)
        .unit(90, ENEMY, UnitKind::Infantry, off(4, 8))
        .city(20, ENEMY, off(20, 12), 5)
        .build();
    v.turn = 140;
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
    }];
    let d = v.cities[0].detail.as_mut().unwrap();
    d.options = vec![
        opt(
            ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
            40,
            1,
        ),
        opt(
            ProductionItem::Unit {
                unit: UnitKind::Infantry,
            },
            120,
            2,
        ),
        opt(
            ProductionItem::Unit {
                unit: UnitKind::Tank,
            },
            600,
            12,
        ),
    ];
    let mut p = planner(&v);
    p.plan_cities();
    let chosen = p.orders.iter().find_map(|o| match o {
        Order::SetProduction { item, .. } => Some(*item),
        _ => None,
    });
    assert_eq!(
        chosen,
        Some(ProductionItem::Unit {
            unit: UnitKind::Infantry,
        }),
        "capital guard must prefer faster modern Infantry over 12-turn FieldGun and obsolete Spearman"
    );

    // Part 2: Full capital hangar (3 Bombers) must NOT pick a Fighter even when rival has Flight.
    let mut v_air = ViewBuilder::new(24, 16)
        .faction(Faction::Byzantium)
        .city_with_detail(1, ME, off(4, 4), 8)
        .unit(1, ME, UnitKind::Infantry, off(4, 4))
        .city(20, ENEMY, off(14, 4), 5)
        .build();
    v_air.turn = 160;
    v_air.players[ENEMY.0 as usize].era = legatum_core::eras::era_of_tech(TechId::Flight);
    v_air.aircraft = (101..=100 + legatum_core::data::AIR_BASE_CAP as u32)
        .map(|i| AircraftView {
            id: UnitId(i),
            owner: ME,
            kind: UnitKind::Bomber,
            city: CityId(1),
            hp: 100,
            level: 0,
            xp: 0,
            xp_next: None,
            upgrade_cost: None,
            upgrade_options: Vec::new(),
            unsupplied: None,
        })
        .collect();
    let d_air = v_air.cities[0].detail.as_mut().unwrap();
    d_air.options = vec![
        opt(
            ProductionItem::Unit {
                unit: UnitKind::Fighter,
            },
            160,
            4,
        ),
        opt(
            ProductionItem::Building {
                building: legatum_core::BuildingKind::Granary,
            },
            60,
            2,
        ),
    ];
    let mut p_air = planner(&v_air);
    p_air.plan_cities();
    let chosen_air = p_air.orders.iter().find_map(|o| match o {
        Order::SetProduction { item, .. } => Some(*item),
        _ => None,
    });
    assert_eq!(
        chosen_air,
        Some(ProductionItem::Building {
            building: legatum_core::BuildingKind::Granary,
        }),
        "full capital hangar must not choose Fighter over Granary"
    );
}

#[test]
fn hard_byzantium_capital_recall_counts_new_reinforcements_once_and_guard_replaces_upgrade() {
    // Case 1: Occupied capital with 1 defender inside (dist 0), 1 defender on ring 2 (dist 2),
    // 2 close enemies (target_defenders = 3, local_defenders = 2, need = 1), and 1 spare at dist 4.
    // The ring-2 unit is already counted in local_defenders, so the dist-4 spare MUST be recalled.
    let mut v = ViewBuilder::new(24, 16)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 4), 6)
        .city(2, ME, off(14, 4), 4)
        .unit(1, ME, UnitKind::Pikeman, off(4, 4))
        .unit(2, ME, UnitKind::Pikeman, off(6, 4)) // ring 2
        .unit(3, ME, UnitKind::Pikeman, off(8, 4)) // dist 4 spare
        .unit(90, ENEMY, UnitKind::Musketman, off(4, 7))
        .unit(91, ENEMY, UnitKind::Musketman, off(5, 7))
        .city(20, ENEMY, off(20, 12), 5)
        .build();
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
    }];
    let mut p = hard_byz_planner(&v);
    let army: Vec<_> = p
        .ctx
        .own_units
        .iter()
        .copied()
        .filter(|u| u.military && u.kind != UnitKind::Scout)
        .collect();
    p.secure_capital(&army);
    assert!(
        p.orders.iter().any(|o| matches!(
            o,
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if *unit == UnitId(3) && to.distance(off(4, 4)) <= 1
        )),
        "expected dist-4 spare unit 3 to be recalled rather than ring-2 unit 2 consuming the slot, got {:?}",
        p.orders
    );

    // Case 2: Empty threatened capital with a nearby upgradable unit (dist 1) that already
    // received Order::UpgradeUnit. guard_capital must replace UpgradeUnit with MoveUnit so the
    // unit has only a single order (no duplicate rejected by core).
    let mut v2 = ViewBuilder::new(24, 16)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 4), 6)
        .unit(1, ME, UnitKind::Spearman, off(5, 4))
        .unit(90, ENEMY, UnitKind::Musketman, off(4, 7))
        .city(20, ENEMY, off(20, 12), 5)
        .build();
    v2.economy.gold = 200;
    let u = v2.units.iter_mut().find(|u| u.id == UnitId(1)).unwrap();
    u.upgrade_cost = Some(100);
    u.upgrade_to = Some(UnitKind::Phalangite);
    u.upgrade_breakdown = Some(breakdown(100));
    let mut p2 = hard_byz_planner(&v2);
    p2.orders.push(Order::UpgradeUnit { unit: UnitId(1) });
    p2.guard_capital();
    let unit1_orders: Vec<_> = p2
        .orders
        .iter()
        .filter(|o| legatum_core::rules::units::order_unit(o) == Some(UnitId(1)))
        .collect();
    assert_eq!(
        unit1_orders,
        vec![&Order::MoveUnit {
            unit: UnitId(1),
            to: off(4, 4),
        }],
        "guard_capital must replace UpgradeUnit so unit 1 has exactly one order"
    );
}

#[test]
fn hard_byzantium_guard_capital_skips_water_blocked_unit_and_picks_reachable_defender() {
    use legatum_core::Terrain;

    // Empty threatened capital at (4, 4); impassable Ocean at (5, 4) and surrounding (6, 4) so
    // closer unit 1 at (6, 4) (dist 2, with existing UpgradeUnit) cannot reach (4, 4), while
    // farther unit 2 at (1, 4) (dist 3) has a clear land route into (4, 4).
    let mut b = ViewBuilder::new(16, 12)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 4), 6)
        .unit(1, ME, UnitKind::Spearman, off(6, 4))
        .unit(2, ME, UnitKind::Pikeman, off(1, 4))
        .unit(90, ENEMY, UnitKind::Musketman, off(4, 7))
        .city(20, ENEMY, off(12, 9), 5);
    for h in off(6, 4).ring(1) {
        b = b.terrain(h, Terrain::Ocean);
    }
    let v = b.build();
    let mut p = hard_byz_planner(&v);
    p.orders.push(Order::UpgradeUnit { unit: UnitId(1) });
    p.guard_capital();
    assert!(
        p.orders.contains(&Order::UpgradeUnit { unit: UnitId(1) }),
        "water-blocked unit 1 must keep its UpgradeUnit order, got {:?}",
        p.orders
    );
    assert!(
        p.orders.contains(&Order::MoveUnit {
            unit: UnitId(2),
            to: off(4, 4),
        }),
        "reachable land unit 2 must be chosen to guard the empty capital, got {:?}",
        p.orders
    );
}

#[test]
fn hard_byzantium_outer_city_garrison_stays_when_barbarian_raider_is_nearby() {
    // Constantinople under real siege (2 close enemies, allow_outer = true), outer city 2 at
    // (10, 4) has a lone garrison (unit 2) with a visible barbarian raider adjacent at (11, 4).
    // Unit 2 must NOT be pulled away to leave city 2 undefended against the raider.
    let mut v = ViewBuilder::new(24, 16)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 4), 6)
        .city(2, ME, off(10, 4), 4)
        .unit(1, ME, UnitKind::Pikeman, off(4, 4))
        .unit(2, ME, UnitKind::Pikeman, off(10, 4))
        .unit(90, ENEMY, UnitKind::Musketman, off(4, 7))
        .unit(91, ENEMY, UnitKind::Musketman, off(5, 7))
        .unit(92, PlayerId::BARBARIAN, UnitKind::Spearman, off(11, 4))
        .city(20, ENEMY, off(20, 12), 5)
        .build();
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
    }];
    let mut p = hard_byz_planner(&v);
    let army: Vec<_> = p
        .ctx
        .own_units
        .iter()
        .copied()
        .filter(|u| u.military && u.kind != UnitKind::Scout)
        .collect();
    p.secure_capital(&army);
    assert!(
        !p.orders
            .iter()
            .any(|o| legatum_core::rules::units::order_unit(o) == Some(UnitId(2))),
        "lone outer-city garrison unit 2 must not be recalled while a barbarian raider threatens city 2, got {:?}",
        p.orders
    );
}

#[test]
fn hard_byzantium_rally_and_guard_skip_occupation_locked_garrison_in_full_orders() {
    use crate::Brain;
    use legatum_core::AiDifficulty;

    // Case 1 (rally): Constantinople at (4, 4) under siege by 2 close enemies (target = 3,
    // local_defenders = 2 from unit 1 inside + unit 2 on ring 2, need = 1). Unit 3 at (7, 4)
    // (dist 3) is occupation-locked in captured city 2; legal unit 4 at (9, 4) (dist 5) is free.
    // Full filtered order list must skip locked unit 3 and recall legal unit 4.
    let mut v = ViewBuilder::new(24, 16)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 4), 6)
        .city(2, ME, off(7, 4), 4)
        .unit(1, ME, UnitKind::Pikeman, off(4, 4))
        .unit(2, ME, UnitKind::Pikeman, off(6, 4))
        .unit(3, ME, UnitKind::Pikeman, off(7, 4))
        .unit(4, ME, UnitKind::Pikeman, off(9, 4))
        .unit(90, ENEMY, UnitKind::Musketman, off(4, 7))
        .unit(91, ENEMY, UnitKind::Musketman, off(5, 7))
        .city(20, ENEMY, off(20, 12), 5)
        .build();
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
    }];
    v.units
        .iter_mut()
        .find(|u| u.id == UnitId(3))
        .unwrap()
        .occupation_lock = Some(ENEMY);

    let mut p = hard_byz_planner(&v);
    let army: Vec<_> = p
        .ctx
        .own_units
        .iter()
        .copied()
        .filter(|u| u.military && u.kind != UnitKind::Scout)
        .collect();
    p.secure_capital(&army);
    crate::drop_leaving_orders_of_locked_units(&v, &mut p.orders);
    assert!(
        !p.orders
            .iter()
            .any(|o| legatum_core::rules::units::order_unit(o) == Some(UnitId(3))),
        "occupation-locked unit 3 must not be ordered to leave city 2, got {:?}",
        p.orders
    );
    assert!(
        p.orders.iter().any(|o| matches!(
            o,
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if *unit == UnitId(4) && to.distance(off(4, 4)) <= 1
        )),
        "legal spare unit 4 must be recalled when nearer unit 3 is occupation-locked, got {:?}",
        p.orders
    );

    // Case 2 (guard_capital via full Brain::orders): empty threatened capital at (4, 4),
    // closer unit 1 at (5, 4) (dist 1) is occupation-locked, farther unit 2 at (2, 4) (dist 2)
    // is free. Full Brain::orders must NOT select locked unit 1 and MUST move legal unit 2 into
    // Constantinople.
    let mut v2 = ViewBuilder::new(24, 16)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 4), 6)
        .city(2, ME, off(5, 4), 4)
        .unit(1, ME, UnitKind::Pikeman, off(5, 4))
        .unit(2, ME, UnitKind::Pikeman, off(2, 4))
        .unit(90, ENEMY, UnitKind::Musketman, off(4, 7))
        .city(20, ENEMY, off(20, 12), 5)
        .build();
    v2.units
        .iter_mut()
        .find(|u| u.id == UnitId(1))
        .unwrap()
        .occupation_lock = Some(ENEMY);
    let mut brain = crate::scripted::ScriptedBrain::with_difficulty(
        Faction::Byzantium,
        7,
        ME,
        AiDifficulty::Hard,
    );
    let full_orders = brain.orders(&v2);
    assert!(
        !full_orders.iter().any(|o| matches!(
            o,
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if *unit == UnitId(1) && *to != off(5, 4)
        )),
        "full Brain::orders must not move occupation-locked unit 1, got {full_orders:?}"
    );
    assert!(
        full_orders.iter().any(|o| matches!(
            o,
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                if *unit == UnitId(2) && *to == off(4, 4)
        )),
        "full Brain::orders must move legal unit 2 into the empty capital, got {full_orders:?}"
    );
}
