//! The frontline defender check (`production.rs::buy_frontline_defender`): a defender it can't
//! buy holds its price back but doesn't end every other purchase (playtest 8.9.17).
use super::*;
use crate::Knobs;
use crate::fixture::{ENEMY, ME, ViewBuilder};
use legatum_core::{CityId, TechId};

const GRANARY: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Granary,
};
const SPEARMAN: ProductionItem = ProductionItem::Unit {
    unit: UnitKind::Spearman,
};

fn tally() -> Tally {
    Tally {
        army: 0,
        rangers: 0,
        scouts: 0,
        heir_pipeline: 0,
        settler_pipeline: 0,
        slow_settlers: 0,
        relay_started: false,
        sites: 0,
    }
}

/// Athens: city 1 has an enemy Spearman two tiles away and no garrison, so the frontline check
/// wants a defender there; city 2, far from it, can buy a Granary for 80. City 1's Spearman is
/// quoted at `soldier` (None: no unit can be bought there).
fn view(gold: i32, spearman: Option<i32>) -> legatum_core::PlayerView {
    let mut view = ViewBuilder::new(32, 20)
        .faction(Faction::Athens)
        .known_techs(&TechId::ALL)
        .gold(gold)
        .city(1, ME, Hex::from_offset(5, 5), 5)
        .city(2, ME, Hex::from_offset(19, 5), 5)
        .unit(50, ENEMY, UnitKind::Spearman, Hex::from_offset(7, 5))
        .build();
    view.economy.gold_per_turn.total = 50;
    let d = view.cities[0].detail.as_mut().unwrap();
    d.options
        .retain(|o| o.item == SPEARMAN && spearman.is_some());
    for o in &mut d.options {
        o.buy_cost = spearman;
        o.buy_block = spearman
            .is_some_and(|cost| cost > gold)
            .then_some(legatum_core::economy::BuyBlock::NotEnoughGold);
    }
    let d = view.cities[1].detail.as_mut().unwrap();
    d.options.retain(|o| o.item == GRANARY);
    for o in &mut d.options {
        o.turns = 10;
        o.buy_cost = Some(80);
        o.buy_block = None;
    }
    view
}

/// Gene `buy_hold` is pinned to 0: these tests are about the frontline defender and what a
/// threatened city does not hold back; buy_hold 3 (default since 2026-10-31) holds Gold from the
/// routine Granary and has its own tests.
fn planner(view: &legatum_core::PlayerView) -> Planner<'_> {
    let mut p = Planner::new(
        view,
        Knobs::for_faction(Faction::Athens),
        Faction::Athens,
        7,
    );
    p.decisions.buy_hold = 0;
    p
}

fn granary_bought(p: &Planner<'_>) -> bool {
    p.orders.contains(&Order::BuyItem {
        city: CityId(2),
        item: GRANARY,
    })
}

#[test]
fn a_threatened_city_that_cannot_buy_a_defender_does_not_stop_other_purchases() {
    // No unit can be bought in the threatened city: the Granary elsewhere is still bought.
    let v = view(200, None);
    let mut p = planner(&v);
    p.plan_buy(&mut tally());
    assert!(granary_bought(&p), "{:?}", p.orders);

    // The threatened city already has this turn's purchase (door defense or a rescue).
    let v = view(200, Some(60));
    let mut p = planner(&v);
    p.orders.push(Order::BuyItem {
        city: CityId(1),
        item: SPEARMAN,
    });
    p.plan_buy(&mut tally());
    assert!(granary_bought(&p), "{:?}", p.orders);
}

#[test]
fn an_unaffordable_defender_keeps_its_price_and_an_affordable_one_is_bought_first() {
    // A 300-Gold Spearman the 200-Gold treasury can't pay: the Granary would spend the Gold
    // the defender needs, so nothing is bought.
    let v = view(200, Some(300));
    let mut p = planner(&v);
    p.plan_buy(&mut tally());
    assert!(p.purchase_orders().is_empty(), "{:?}", p.orders);
    assert_eq!(p.gold_left, 200);

    // Enough for the defender and the Granary: the defender first, and the turn's routine
    // purchases stop there, as before.
    let v = view(400, Some(150));
    let mut p = planner(&v);
    p.plan_buy(&mut tally());
    assert_eq!(
        p.orders,
        vec![Order::BuyItem {
            city: CityId(1),
            item: SPEARMAN,
        }]
    );
}

/// Gene `hoard_at_war` (`scripted.rs::hoard_spent_at_war`): a Swiss saving toward the hoard
/// keeps the whole 5,000 as its purchase reserve, unless its plan fights a war it is in.
#[test]
fn the_swiss_hoard_savings_are_spendable_while_the_plan_fights_a_war() {
    use crate::plan::{Plan, PlanKind};
    let mut v = ViewBuilder::new(32, 20)
        .faction(Faction::Switzerland)
        .known_techs(&TechId::ALL)
        .gold(1_000)
        .city(1, ME, Hex::from_offset(5, 5), 5)
        .city(2, ME, Hex::from_offset(12, 5), 5)
        .city(3, ENEMY, Hex::from_offset(24, 5), 5)
        .build();
    v.turn = 80;
    v.economy.gold_per_turn.total = 50;
    v.players[ME.0 as usize].faction_goal_done = false;
    let enemy = v.team_of(ENEMY);
    let reserve = |gene: i32, plan: Option<PlanKind>| {
        let mut p = Planner::new(
            &v,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p.difficulty = legatum_core::AiDifficulty::Hard;
        p.plan_routing = true;
        p.decisions.hoard_at_war = gene;
        p.decisions.swiss_hoard_any_war = 0;
        p.campaigns.plan.active = plan.map(|kind| Plan {
            kind,
            start_turn: 70,
            review_turn: 90,
            reserve: 0,
            value: 300,
            terms: Vec::new(),
            breach: false,
            misses: 0,
        });
        assert!(p.saving_for_goal());
        p.ordinary_gold_reserve()
    };
    let hoard = legatum_core::goals::SWISS_HOARD_GOLD;
    let contain = || Some(PlanKind::Contain { against: enemy });
    assert_eq!(reserve(0, contain()), hoard, "gene off");
    assert_eq!(reserve(1, None), hoard, "no war plan");
    assert_eq!(
        reserve(1, Some(PlanKind::Economy)),
        hoard,
        "an economy plan"
    );
    assert!(reserve(1, contain()) < hoard, "{}", reserve(1, contain()));
    assert_eq!(reserve(1, contain()), 100);
    assert!(v.at_war(ME, ENEMY));
    let mut p = Planner::new(
        &v,
        Knobs::for_faction(Faction::Switzerland),
        Faction::Switzerland,
        7,
    );
    p.difficulty = legatum_core::AiDifficulty::Hard;
    p.plan_routing = true;
    p.decisions.swiss_hoard_any_war = 1;
    assert_eq!(
        p.ordinary_gold_reserve(),
        100,
        "real war releases a remote hoard"
    );
}

#[test]
fn last_city_at_war_with_one_unit_suppresses_quarry_buy_and_prioritizes_defender() {
    let quarry = ProductionItem::Improvement {
        improvement: legatum_core::ImprovementKind::Quarry,
        tile: Hex::from_offset(6, 5),
    };
    let build_view = |spearman_cost: i32| {
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Germany)
            .known_techs(&[TechId::Masonry])
            .gold(89)
            .city(1, ME, Hex::from_offset(5, 5), 3)
            .city(2, ENEMY, Hex::from_offset(14, 5), 3)
            .unit(1, ME, UnitKind::Spearman, Hex::from_offset(5, 5))
            .unit(50, ENEMY, UnitKind::Spearman, Hex::from_offset(9, 5))
            .build();
        v.turn = 22;
        v.economy.gold_per_turn.total = 2;
        let d = v.cities[0].detail.as_mut().unwrap();
        d.producing = Some(quarry);
        d.turns_to_complete = Some(6);
        let mut spear_opt = d
            .options
            .iter()
            .find(|o| o.item == SPEARMAN)
            .cloned()
            .expect("spearman option");
        spear_opt.turns = 5;
        spear_opt.buy_cost = Some(spearman_cost);
        spear_opt.buy_block =
            (spearman_cost > 89).then_some(legatum_core::economy::BuyBlock::NotEnoughGold);
        let mut quarry_opt = spear_opt.clone();
        quarry_opt.item = quarry;
        quarry_opt.cost = 30;
        quarry_opt.turns = 6;
        quarry_opt.buy_cost = Some(60);
        quarry_opt.buy_block = None;
        quarry_opt.yields.total.production = d.yields.total.production + 2;
        d.options = vec![spear_opt, quarry_opt];
        v
    };

    // Case 1: defender is unaffordable (100 > 89 Gold) — must NOT spend 60 Gold on Quarry,
    // and must switch production to a defender.
    let v_save = build_view(100);
    let mut p_save = Planner::new(
        &v_save,
        Knobs::for_faction(Faction::Germany),
        Faction::Germany,
        7,
    );
    p_save.difficulty = AiDifficulty::Hard;
    p_save.decisions.imminent_city_defense = 1;
    p_save.plan_cities();
    assert!(
        !p_save
            .orders
            .iter()
            .any(|o| matches!(o, Order::BuyItem { item, .. } if *item == quarry)),
        "last city at war with army=1 must not buy Quarry: {:?}",
        p_save.orders
    );
    assert!(
        p_save.orders.iter().any(|o| matches!(
            o,
            Order::SetProduction {
                city: CityId(1),
                item: ProductionItem::Unit { .. }
            }
        )),
        "last city at war should train a defender instead of Quarry: {:?}",
        p_save.orders
    );

    // Case 2: defender is affordable (80 <= 89 Gold) — buys defender instead of Quarry.
    let v_buy = build_view(80);
    let mut p_buy = Planner::new(
        &v_buy,
        Knobs::for_faction(Faction::Germany),
        Faction::Germany,
        7,
    );
    p_buy.difficulty = AiDifficulty::Hard;
    p_buy.decisions.imminent_city_defense = 1;
    p_buy.plan_cities();
    assert!(
        p_buy.orders.contains(&Order::BuyItem {
            city: CityId(1),
            item: SPEARMAN,
        }),
        "last city at war with 89 Gold should buy affordable defender: {:?}",
        p_buy.orders
    );
    assert!(
        !p_buy
            .orders
            .iter()
            .any(|o| matches!(o, Order::BuyItem { item, .. } if *item == quarry)),
        "must not buy Quarry: {:?}",
        p_buy.orders
    );
}

#[test]
fn late_game_city_with_enemy_army_two_turns_away_buys_or_trains_defender() {
    let build_view = |gold: i32| {
        let mut v = ViewBuilder::new(28, 16)
            .faction(Faction::Germany)
            .known_techs(&TechId::ALL)
            .gold(gold)
            .city(1, ME, Hex::from_offset(6, 6), 8)
            .city(2, ME, Hex::from_offset(18, 6), 8)
            .city(3, ENEMY, Hex::from_offset(24, 6), 8)
            // Enemy army 4 hexes away: Riflemen (2 moves) arrive in 2 turns.
            .unit(50, ENEMY, UnitKind::Rifleman, Hex::from_offset(10, 6))
            .unit(51, ENEMY, UnitKind::Rifleman, Hex::from_offset(10, 7))
            .unit(52, ENEMY, UnitKind::FieldCannon, Hex::from_offset(11, 6))
            .build();
        v.turn = 140;
        v.economy.gold_per_turn.total = 40;
        let rifle = ProductionItem::Unit {
            unit: UnitKind::Rifleman,
        };
        let d = v.cities[0].detail.as_mut().unwrap();
        d.producing = Some(GRANARY);
        d.turns_to_complete = Some(8);
        for o in &mut d.options {
            if o.item == rifle {
                o.turns = 4;
                o.buy_cost = Some(300);
                o.buy_block =
                    (gold < 300).then_some(legatum_core::economy::BuyBlock::NotEnoughGold);
            } else if o.item == GRANARY {
                o.turns = 8;
                o.buy_cost = Some(120);
                o.buy_block = None;
            }
        }
        v
    };

    // With 350 Gold (below default buy_hold=3 reserve, enough for a 300-Gold Rifleman):
    // must release held Gold to buy a combat defender rather than holding or buying Granary.
    let v_gold = build_view(350);
    let mut p_gold = Planner::new(
        &v_gold,
        Knobs::for_faction(Faction::Germany),
        Faction::Germany,
        7,
    );
    p_gold.difficulty = AiDifficulty::Hard;
    p_gold.decisions.imminent_city_defense = 1;
    assert_eq!(p_gold.decisions.buy_hold, 3);
    p_gold.plan_cities();
    assert!(
        p_gold.orders.iter().any(|o| matches!(
            o,
            Order::BuyItem {
                city: CityId(1),
                item
            } if is_military_unit(*item)
        )),
        "late-game city 2 turns from enemy army should buy a defender: {:?}",
        p_gold.orders
    );
    assert!(
        !p_gold
            .orders
            .iter()
            .any(|o| matches!(o, Order::BuyItem { item, .. } if *item == GRANARY)),
        "must not buy economic building while threatened: {:?}",
        p_gold.orders
    );

    // With 150 Gold (cannot afford defender, CAN afford 120-Gold Granary):
    // must NOT buy Granary and must switch production to train a combat defender.
    let v_train = build_view(150);
    let mut p_train = Planner::new(
        &v_train,
        Knobs::for_faction(Faction::Germany),
        Faction::Germany,
        7,
    );
    p_train.difficulty = AiDifficulty::Hard;
    p_train.decisions.imminent_city_defense = 1;
    p_train.plan_cities();
    assert!(
        !p_train
            .orders
            .iter()
            .any(|o| matches!(o, Order::BuyItem { item, .. } if *item == GRANARY)),
        "must preserve Gold instead of buying Granary when enemy is 2 turns away: {:?}",
        p_train.orders
    );
    assert!(
        p_train.orders.iter().any(|o| matches!(
            o,
            Order::SetProduction {
                city: CityId(1),
                item
            } if is_military_unit(*item)
        )),
        "must switch production to train a defender when enemy is 2 turns away: {:?}",
        p_train.orders
    );
}

#[test]
fn peaceful_unthreatened_city_still_buys_economic_item_normally() {
    let mut v = ViewBuilder::new(24, 16)
        .faction(Faction::Athens)
        .known_techs(&TechId::ALL)
        .gold(250)
        .city(1, ME, Hex::from_offset(5, 5), 5)
        .city(2, ENEMY, Hex::from_offset(20, 5), 5)
        .build();
    v.diplomacy.legacy = false;
    v.economy.gold_per_turn.total = 40;
    let d = v.cities[0].detail.as_mut().unwrap();
    d.options
        .retain(|o| o.item == GRANARY || o.item == SPEARMAN);
    for o in &mut d.options {
        if o.item == GRANARY {
            o.turns = 10;
            o.buy_cost = Some(80);
            o.buy_block = None;
        } else if o.item == SPEARMAN {
            o.buy_cost = Some(100);
            o.buy_block = None;
        }
    }
    let mut p = planner(&v);
    p.decisions.imminent_city_defense = 1;
    assert!(!p.suppress_economic_buy());
    p.plan_buy(&mut tally());
    assert!(
        p.orders.contains(&Order::BuyItem {
            city: CityId(1),
            item: GRANARY,
        }),
        "peaceful unthreatened city should still buy Granary: {:?}",
        p.orders
    );
}

#[test]
fn imminent_city_defense_default_off_preserves_shipped_behavior() {
    let mut v = ViewBuilder::new(28, 16)
        .faction(Faction::Germany)
        .known_techs(&TechId::ALL)
        .gold(350)
        .city(1, ME, Hex::from_offset(6, 6), 8)
        .city(2, ME, Hex::from_offset(18, 6), 8)
        .city(3, ENEMY, Hex::from_offset(24, 6), 8)
        .unit(50, ENEMY, UnitKind::Rifleman, Hex::from_offset(10, 6))
        .unit(51, ENEMY, UnitKind::Rifleman, Hex::from_offset(10, 7))
        .unit(52, ENEMY, UnitKind::FieldCannon, Hex::from_offset(11, 6))
        .build();
    v.turn = 140;
    v.economy.gold_per_turn.total = 40;
    let rifle = ProductionItem::Unit {
        unit: UnitKind::Rifleman,
    };
    let d = v.cities[0].detail.as_mut().unwrap();
    d.producing = Some(GRANARY);
    d.turns_to_complete = Some(8);
    for o in &mut d.options {
        if o.item == rifle {
            o.turns = 4;
            o.buy_cost = Some(300);
            o.buy_block = None;
        } else if o.item == GRANARY {
            o.turns = 8;
            o.buy_cost = Some(120);
            o.buy_block = None;
        }
    }

    let mut p_off = Planner::new(
        &v,
        Knobs::for_faction(Faction::Germany),
        Faction::Germany,
        7,
    );
    p_off.difficulty = AiDifficulty::Hard;
    assert_eq!(p_off.decisions.imminent_city_defense, 0);
    assert!(!p_off.suppress_economic_buy());
    p_off.buy_ready_defenders();
    p_off.buy_frontline_defender(&mut tally());
    assert!(
        !p_off.orders.iter().any(|o| matches!(
            o,
            Order::BuyItem {
                city: CityId(1),
                item
            } if is_military_unit(*item)
        )),
        "default imminent_city_defense=0 must keep buy_hold=3 reserve intact: {:?}",
        p_off.orders
    );

    let mut p_on = Planner::new(
        &v,
        Knobs::for_faction(Faction::Germany),
        Faction::Germany,
        7,
    );
    p_on.difficulty = AiDifficulty::Hard;
    p_on.decisions.imminent_city_defense = 1;
    assert!(p_on.suppress_economic_buy());
    p_on.buy_ready_defenders();
    p_on.buy_frontline_defender(&mut tally());
    assert!(
        p_on.orders.iter().any(|o| matches!(
            o,
            Order::BuyItem {
                city: CityId(1),
                item
            } if is_military_unit(*item)
        )),
        "imminent_city_defense=1 should release held Gold for a 2-turn threat: {:?}",
        p_on.orders
    );
}
