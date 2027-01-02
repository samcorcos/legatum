//! Byzantium's Buy a city and the fall of Constantinople, both sides (`byzantium.rs`).
use crate::fixture::{ENEMY, ME, ViewBuilder, off, set_armies};
use crate::scripted::Planner;
use legatum_core::buy_city::{CapitalFallView, CityBuyView};
use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState};
use legatum_core::view::PlayerView;
use legatum_core::{
    Breakdown, CityId, Faction, Order, PlayerId, ProductionItem, TeamId, UnitId, UnitKind,
};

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

fn planner(v: &PlayerView) -> Planner<'_> {
    let mut p = crate::fixture::planner(v, 7);
    p.difficulty = legatum_core::AiDifficulty::Normal;
    p
}

fn normal_byz_planner(v: &PlayerView) -> Planner<'_> {
    let mut p = planner(v);
    p.knobs = crate::knobs::Knobs::for_faction_difficulty(
        Faction::Byzantium,
        legatum_core::AiDifficulty::Normal,
    );
    p.decisions = crate::params::DecisionParams::builtin_for_difficulty(
        Faction::Byzantium,
        legatum_core::AiDifficulty::Normal,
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
        betrayed_teams: Vec::new(),
    });
    v.byzantine_capitals = vec![CapitalFallView {
        player: ME,
        capital: Some(CityId(1)),
        towns: n as i32 - 1,
        unseen: 0,
        camps: true,
        conquests: 0,
        standings: Vec::new(),
        charge: None,
        joiners: Vec::new(),
        others: false,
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

    // Cities we only occupy don't fall with the capital, so they add no guards.
    assert_eq!(pb.byz_capital_riders(cb), 6);
    let mut occupying = empire(7);
    for c in &mut occupying.cities[2..7] {
        c.occupied_from = Some(ENEMY);
    }
    let po = planner(&occupying);
    let co = &occupying.cities[0];
    assert_eq!(po.byz_capital_riders(co), 1);
    assert_eq!(po.byz_capital_wanted_guards(co), 1);

    let mut off_gene = planner(&big);
    off_gene.decisions.byz_capital_guard = 0;
    assert_eq!(off_gene.byz_capital_walls_value(cb), 0);
}

#[test]
fn byzantium_builds_the_walls_of_constantinople_once() {
    // Our original capital: the Walls of Constantinople are its great deed (core refuses them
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
fn a_city_we_only_occupy_does_not_ride_on_the_capital() {
    let mut v = empire(7);
    assert_eq!(planner(&v).byz_capital_riders(&v.cities[0]), 6);
    for c in &mut v.cities[5..7] {
        c.occupied_from = Some(ENEMY);
    }
    let p = planner(&v);
    assert_eq!(p.byz_capital_riders(&v.cities[0]), 4);
    assert_eq!(p.byz_capital_wanted_guards(&v.cities[0]), 2);
}

#[test]
fn rivals_want_the_byzantine_towns_before_the_capital() {
    let byz = PlayerId(3);
    let mut v = ViewBuilder::new(40, 24)
        .city(1, ME, off(4, 4), 3)
        .city(30, byz, off(20, 4), 3)
        .city(31, byz, off(26, 4), 3)
        .build();
    v.players[3].faction = Faction::Byzantium;
    let towns = |v: &mut PlayerView, towns| {
        v.byzantine_capitals = vec![CapitalFallView {
            player: byz,
            capital: Some(CityId(30)),
            towns,
            unseen: 0,
            camps: true,
            conquests: 0,
            standings: Vec::new(),
            charge: None,
            joiners: Vec::new(),
            others: false,
        }];
    };
    towns(&mut v, 3);
    let worth = crate::production::new_city_keep_value;
    let p = planner(&v);
    assert_eq!(p.byz_doomed_towns(&v.cities[1]), 3);
    assert_eq!(
        p.byz_scatter_cost(&v.cities[1]),
        (worth(3) + 2 * worth(1)) / 2
    );
    assert_eq!(p.byz_scatter_cost(&v.cities[2]), 0, "not the capital");
    assert_eq!(p.byz_scatter_cost(&v.cities[0]), 0, "ours");
    // A bigger town becomes a richer camp.
    v.cities[2].population = 9;
    assert_eq!(
        planner(&v).byz_scatter_cost(&v.cities[1]),
        (worth(9) + 2 * worth(1)) / 2
    );
    // Cities we have not seen count at most: their public number.
    v.byzantine_capitals[0].unseen = 1;
    assert_eq!(planner(&v).byz_doomed_towns(&v.cities[1]), 4);
    // With no town left to lose, the capital is an ordinary prize.
    towns(&mut v, 0);
    assert_eq!(planner(&v).byz_scatter_cost(&v.cities[1]), 0);
    // Its fall counts as conquests, so it costs more the nearer the coalition's line (12 points) and
    // the stronger the neighbours who could unite, and never more than the city is worth.
    let cost = |v: &PlayerView| planner(v).byz_conquest_cost(&v.cities[1]);
    assert_eq!(cost(&v), 0, "no points, no cost");
    v.byzantine_capitals[0].conquests = 800;
    assert_eq!(cost(&v), 0, "under the line");
    v.byzantine_capitals[0].conquests = 2000;
    v.byzantine_capitals[0].joiners = vec![v.team_of(PlayerId(2))];
    let alone = cost(&v);
    v.diplomacy.legacy = false;
    set_armies(&mut v, &[(ME, 100), (PlayerId(2), 1000)]);
    let strong = cost(&v);
    assert!(strong >= alone, "{strong} {alone}");
    assert_eq!(strong, crate::production::city_keep_value(&v.cities[1]));
}

/// The game weighs all we gain in a turn once: a Peace we have offered for the turn Constantinople falls can take us
/// over the coalition's line, though neither does alone.
#[test]
fn the_fall_is_weighed_with_a_peace_offered_the_same_turn() {
    use legatum_core::diplomacy::{PeaceProposal, ProposalId, TreatyKind};
    use legatum_core::limited_wars::{
        Claim, ClaimView, LimitedWarsView, Settlement, WarFront, Weariness,
    };
    use legatum_core::position::Standing;
    let (c, d, byz) = (PlayerId(1), PlayerId(2), PlayerId(3));
    let mut v = ViewBuilder::new(40, 24)
        .city(1, ME, off(4, 4), 3)
        .city(20, ME, off(10, 4), 3)
        .city(30, byz, off(20, 4), 3)
        .city(40, d, off(12, 8), 3)
        .build();
    v.players[3].faction = Faction::Byzantium;
    for (i, p) in v.players.iter_mut().enumerate() {
        p.team = TeamId(i as u8);
    }
    v.cities[1].occupied_from = Some(c);
    v.diplomacy.legacy = false;
    set_armies(&mut v, &[(ME, 100), (c, 100), (d, 100), (byz, 100)]);
    let rows = |cities: &[(PlayerId, i32)]| -> Vec<Standing> {
        let row = |(player, cities): &(PlayerId, i32)| Standing {
            player: *player,
            team: v.team_of(*player),
            power: 100,
            army: 100,
            cities: *cities,
        };
        cities.iter().map(row).collect()
    };
    let (known, fallen) = (
        rows(&[(ME, 2), (byz, 1), (c, 3), (d, 4)]),
        rows(&[(ME, 3), (c, 3), (d, 4)]),
    );
    let joiners = vec![v.team_of(d)];
    let front = WarFront {
        enemy: v.team_of(c),
        mine: Weariness::default(),
        theirs: Weariness::default(),
        cities: vec![ClaimView {
            city: CityId(20),
            name: "Bern".into(),
            legal: c,
            holder: ME,
            points: 400,
        }],
        impose: false,
        imposed_on: false,
        last_cities: Vec::new(),
        payments: Vec::new(),
        joiners: joiners.clone(),
        enemy_joiners: Vec::new(),
    };
    v.diplomacy.limited = Some(LimitedWarsView {
        standings: known,
        conquests: Vec::new(),
        target: 1200,
        memory: 20,
        first_target: None,
        wars: vec![front],
        gold_percent: 0,
    });
    v.byzantine_capitals = vec![CapitalFallView {
        player: byz,
        capital: Some(CityId(30)),
        towns: 0,
        unseen: 0,
        camps: true,
        conquests: 800,
        standings: fallen,
        charge: None,
        joiners,
        others: false,
    }];
    let points = |v: &PlayerView| planner(v).points_with_fall(&v.byzantine_capitals[0]);
    let cost = |v: &PlayerView| planner(v).byz_conquest_cost(&v.cities[2]);
    // While the War goes on, the city we hold in it brings nothing: 8 points at 92%.
    assert_eq!(points(&v), [0, 736]);
    assert_eq!(cost(&v), 0, "under the line");
    // We ask to keep it: 4 points at 106%, or all 12 at 106%, over the line of 12.
    let (city, us, them) = (CityId(20), v.team, v.team_of(c));
    v.diplomacy.proposals.push(PeaceProposal {
        explanation: None,
        id: ProposalId(7),
        kind: TreatyKind::Peace,
        from: us,
        to: them,
        proposer: ME,
        created_turn: v.turn,
        respond_by: v.turn + 3,
        relation_version: 1,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
        consents: vec![us],
        settlement: Some(Settlement {
            cities: vec![city],
            claims: vec![Claim {
                city,
                legal: c,
                holder: ME,
            }],
            imposed: false,
            concession: None,
        }),
        needs: vec![them],
        required_teams: Vec::new(),
    });
    assert_eq!(points(&v), [424, 1272]);
    assert!(cost(&v) > 0);
    // A city that burns down this turn counts now, whenever its War ends, and nobody has it after.
    (v.cities[1].population, v.cities[1].razing) = (1, true);
    assert_eq!(points(&v), [368, 1200]);
}

#[test]
fn normal_byzantium_buys_affordable_city_before_banking_and_skips_savings_at_war() {
    // Two profitable buyable cities: city 11 is affordable now (350g, pop 4), city 12 is
    // larger/higher gain (pop 9) but unaffordable now (550g, reachable within bank turns).
    // Normal Byzantium should buy city 11 immediately rather than banking for city 12.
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

    // When only unaffordable city 12 is available and Normal Byzantium is at war, it must NOT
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
        "Normal Byzantium must not lock Gold in city_buy_savings while at war"
    );
}

#[test]
fn normal_byzantium_defers_slow_walls_of_constantinople_early_and_scales_when_ready() {
    let mut v = ViewBuilder::new(20, 12)
        .faction(Faction::Byzantium)
        .city_with_detail(1, ME, off(2, 2), 5)
        .build();
    v.turn = 60;
    let p_early = planner(&v);
    // 35 turns at T60 (> 12 turns and < T150): defer so Constantinople snowballs first.
    assert_eq!(p_early.constantinople_walls_value(&v.cities[0], 35), 0);
    // Once build time drops to <= 12 turns, it scores strongly with duration scaling.
    assert_eq!(
        p_early.constantinople_walls_value(&v.cities[0], 10),
        375 * 10
    );

    // At T150+, even a >12-turn build is no longer deferred.
    let mut v_late = v.clone();
    v_late.turn = 150;
    let p_late = planner(&v_late);
    assert!(p_late.constantinople_walls_value(&v_late.cities[0], 28) > 0);
}

#[test]
fn normal_byzantium_production_chooser_enforces_walls_start_threshold_and_keeps_started_build() {
    use legatum_core::BuildingKind;
    use legatum_core::economy::CityYields;
    use legatum_core::view::ProductionOption;

    let opt = |item: ProductionItem, cost: i32, turns: i32| ProductionOption {
        fertilizer_food: None,
        fertilizer_farms: Vec::new(),
        item,
        cost,
        production_stored: 0,
        production_banked: 0,
        buy_cost: None,
        buy_blocker: None,
        buy_block: None,
        buy_quote: Default::default(),
        yields: CityYields::empty(),
        gain: None,
        turns,
        supply_need: None,
        supply_needs: Vec::new(),
        resource_blocker: None,
        no_room: false,
        improvement: None,
        upkeep: None,
        wonder: None,
        consumes_population: false,
        units: 1,
    };

    let mut v = ViewBuilder::new(20, 12)
        .faction(Faction::Byzantium)
        .city_with_detail(1, ME, off(2, 2), 5)
        .unit(1, ME, UnitKind::Spearman, off(2, 2))
        .build();
    v.turn = 60;
    let d = v.cities[0].detail.as_mut().unwrap();
    // Sole option: deferred unstarted >12-turn WallsOfConstantinople before T150 must score 0
    // on Normal and NOT be selected even with no competing option.
    d.options = vec![opt(
        ProductionItem::Building {
            building: BuildingKind::WallsOfConstantinople,
        },
        600,
        35,
    )];
    let mut p = normal_byz_planner(&v);
    p.plan_cities();
    let chosen = p.orders.iter().find_map(|o| match o {
        Order::SetProduction { item, .. } => Some(*item),
        _ => None,
    });
    assert_eq!(
        chosen, None,
        "Normal Byzantium must not select unstarted >12-turn WallsOfConstantinople before T150 even as sole option"
    );

    // Very Easy/Easy preserve the original fallback (`+ k.military * 2`) when helper returns 0.
    let mut v_late_easy = v.clone();
    v_late_easy.turn = 295;
    let mut p_easy = crate::fixture::planner(&v_late_easy, 7);
    p_easy.difficulty = legatum_core::AiDifficulty::Easy;
    p_easy.plan_cities();
    let chosen_easy = p_easy.orders.iter().find_map(|o| match o {
        Order::SetProduction { item, .. } => Some(*item),
        _ => None,
    });
    assert_eq!(
        chosen_easy,
        Some(ProductionItem::Building {
            building: BuildingKind::WallsOfConstantinople,
        }),
        "Easy Byzantium must preserve legacy fallback when constantinople_walls_value returns 0"
    );

    // Once WallsOfConstantinople is already underway on Normal, the chooser keeps it even if >24 turns remain.
    let mut v_started = v.clone();
    v_started.cities[0].detail.as_mut().unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::WallsOfConstantinople,
    });
    let mut p_started = normal_byz_planner(&v_started);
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
fn normal_byzantium_capital_guard_does_not_reward_delay_and_respects_hangar_cap() {
    use legatum_core::TechId;
    use legatum_core::economy::CityYields;
    use legatum_core::view::{AircraftView, ProductionOption};

    let opt = |item: ProductionItem, cost: i32, turns: i32| ProductionOption {
        fertilizer_food: None,
        fertilizer_farms: Vec::new(),
        item,
        cost,
        production_stored: 0,
        production_banked: 0,
        buy_cost: None,
        buy_blocker: None,
        buy_block: None,
        buy_quote: Default::default(),
        yields: CityYields::empty(),
        gain: None,
        turns,
        supply_need: None,
        supply_needs: Vec::new(),
        resource_blocker: None,
        no_room: false,
        improvement: None,
        upkeep: None,
        wonder: None,
        consumes_population: false,
        units: 1,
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
        towns: 1,
        unseen: 0,
        camps: true,
        conquests: 0,
        standings: Vec::new(),
        charge: None,
        joiners: Vec::new(),
        others: false,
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
            promotions: Vec::new(),
            promotion_choices: None,
            name: None,
            record: Default::default(),
            upgrade_cost: None,
            upgrade_options: Vec::new(),
            resting_heal: Default::default(),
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
fn normal_byzantium_capital_recall_counts_new_reinforcements_once_and_guard_replaces_upgrade() {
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
        towns: 1,
        unseen: 0,
        camps: true,
        conquests: 0,
        standings: Vec::new(),
        charge: None,
        joiners: Vec::new(),
        others: false,
    }];
    let mut p = normal_byz_planner(&v);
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
    u.upgrade_breakdown = Some(breakdown(100).into());
    let mut p2 = normal_byz_planner(&v2);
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
fn normal_byzantium_guard_capital_skips_water_blocked_unit_and_picks_reachable_defender() {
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
    let mut p = normal_byz_planner(&v);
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
fn normal_byzantium_outer_city_garrison_stays_when_barbarian_raider_is_nearby() {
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
        towns: 1,
        unseen: 0,
        camps: true,
        conquests: 0,
        standings: Vec::new(),
        charge: None,
        joiners: Vec::new(),
        others: false,
    }];
    let mut p = normal_byz_planner(&v);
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
fn normal_byzantium_rally_and_guard_skip_occupation_locked_garrison_in_full_orders() {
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
        towns: 1,
        unseen: 0,
        camps: true,
        conquests: 0,
        standings: Vec::new(),
        charge: None,
        joiners: Vec::new(),
        others: false,
    }];
    v.units
        .iter_mut()
        .find(|u| u.id == UnitId(3))
        .unwrap()
        .occupation_lock = Some(ENEMY);

    let mut p = normal_byz_planner(&v);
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
        AiDifficulty::Normal,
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

#[test]
fn byz_collapse_retaliation_prices_stronger_neighbor_and_bomber_threat_only_for_normal_byz() {
    let mut v = ViewBuilder::new(32, 16)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 6), 8)
        .city(2, ME, off(4, 11), 5)
        .city(10, ENEMY, off(14, 6), 8)
        .build();
    v.players.iter_mut().find(|p| p.id == ME).unwrap().army = 200;
    v.players.iter_mut().find(|p| p.id == ENEMY).unwrap().army = 350;
    let normal = normal_byz_planner(&v);
    let loss = normal.byz_collapse_retaliation_loss(2000, v.team_of(ENEMY), &[]);
    assert!(
        loss > 0,
        "stronger nearby neighbor must register collapse risk: {loss}"
    );

    // Easy difficulty control: returns 0.
    let mut easy = Planner::new(
        &v,
        crate::Knobs::for_faction(Faction::Byzantium),
        Faction::Byzantium,
        7,
    );
    easy.difficulty = legatum_core::AiDifficulty::Easy;
    assert_eq!(
        easy.byz_collapse_retaliation_loss(2000, v.team_of(ENEMY), &[]),
        0
    );

    // Rival victory hold control: strategic neighbor check never blocks contesting a hold.
    let mut hold_v = v.clone();
    let enemy_team = hold_v.team_of(ENEMY);
    let hold = Some(legatum_core::view::VictoryHold {
        turns_held: 1,
        turns_needed: 5,
    });
    if let Some(s) = hold_v.standings.iter_mut().find(|s| s.team == enemy_team) {
        s.victory_hold = hold;
    } else {
        hold_v.standings.push(legatum_core::view::TeamStanding {
            team: enemy_team,
            members: vec![ENEMY],
            vp: 10,
            target: 10,
            victory_hold: hold,
            fought: true,
        });
    }
    assert_eq!(
        normal_byz_planner(&hold_v).byz_collapse_retaliation_loss(2000, hold_v.team_of(ENEMY), &[]),
        0
    );
}

#[test]
fn normal_byzantium_skips_obsolete_capital_buys_and_prioritizes_walls_or_air_defence() {
    let mut v = ViewBuilder::new(24, 16)
        .faction(Faction::Byzantium)
        .known_techs(&[
            legatum_core::TechId::Masonry,
            legatum_core::TechId::BronzeWorking,
            legatum_core::TechId::Gunpowder,
            legatum_core::TechId::Rifling,
            legatum_core::TechId::Flight,
            legatum_core::TechId::AirPower,
        ])
        .city(1, ME, off(4, 6), 8)
        .city(2, ME, off(4, 11), 4)
        .walled(1)
        .unit(90, ENEMY, UnitKind::Artillery, off(7, 6))
        .gold(140)
        .build();
    v.research.era = legatum_core::eras::era_of_tech(legatum_core::TechId::AirPower);
    v.players.iter_mut().find(|p| p.id == ME).unwrap().era = v.research.era;
    v.cities[0].walls_max_hp = 100;
    v.cities[0].walls_hp = 60;
    let mut p = normal_byz_planner(&v);
    p.plan_cities();
    assert!(
        !p.orders.iter().any(|o| matches!(
            o,
            Order::BuyItem { item: ProductionItem::Unit { unit }, .. }
                if legatum_core::data::unit_era_tier(*unit) + 1 < v.era_of(ME)
        )),
        "Normal Byzantium must not blow siege Gold on ancient/medieval units: {:?}",
        p.orders
    );
}

#[test]
fn normal_byzantium_air_only_threat_does_not_buy_ground_unit_when_air_def_built() {
    let mut v = ViewBuilder::new(28, 16)
        .faction(Faction::Byzantium)
        .known_techs(&[
            legatum_core::TechId::Masonry,
            legatum_core::TechId::MassMobilisation,
            legatum_core::TechId::Flight,
            legatum_core::TechId::AirPower,
        ])
        .city(1, ME, off(4, 6), 8)
        .city(2, ME, off(4, 11), 4)
        .walled(1)
        .unit(1, ME, UnitKind::Infantry, off(3, 6))
        .unit(2, ME, UnitKind::Infantry, off(5, 6))
        .unit(3, ME, UnitKind::Infantry, off(4, 7))
        .city(10, ENEMY, off(10, 6), 6)
        .gold(2000)
        .build();
    let air_era = legatum_core::eras::era_of_tech(legatum_core::TechId::AirPower);
    v.research.era = air_era;
    for pl in &mut v.players {
        pl.era = air_era;
    }
    // Constantinople has healthy Walls, 3 adjacent defenders (capital center free to buy),
    // no land enemy, a genuinely buyable era-current Infantry, and AirDefence already built.
    v.cities[0].walls_max_hp = 100;
    v.cities[0].walls_hp = 100;
    let d = v.cities[0].detail.as_mut().unwrap();
    d.buildings.push(legatum_core::BuildingKind::AirDefence);
    d.options.retain(|o| {
        o.item
            != ProductionItem::Building {
                building: legatum_core::BuildingKind::AirDefence,
            }
    });
    for opt in &mut d.options {
        if opt.item
            == (ProductionItem::Unit {
                unit: UnitKind::Infantry,
            })
        {
            opt.buy_blocker = None;
            opt.buy_cost = Some(400);
        }
    }
    assert!(
        d.options.iter().any(|o| o.item
            == ProductionItem::Unit {
                unit: UnitKind::Infantry,
            }
            && o.buy_blocker.is_none()),
        "test fixture must expose a buyable era-current Infantry"
    );
    let mut p = normal_byz_planner(&v);
    p.buy_byz_capital_defense();
    assert!(
        p.orders.is_empty(),
        "air-only threat with AirDefence already built and healthy Walls must not buy a ground unit: {:?}",
        p.orders
    );
    // Damaged-Walls control: when Walls drop below 75% and neither Walls repair nor AirDefence
    // is buyable, the defender fallback remains active even with 3 nearby units.
    v.cities[0].walls_hp = 60;
    let d_dmg = v.cities[0].detail.as_mut().unwrap();
    d_dmg.options.retain(|o| {
        !matches!(
            o.item,
            ProductionItem::Building { building }
                if legatum_core::data::building_family(building) == legatum_core::BuildingKind::Walls
                    || building == legatum_core::BuildingKind::UpgradeWalls
        )
    });
    let mut p_dmg = normal_byz_planner(&v);
    p_dmg.buy_byz_capital_defense();
    assert!(
        p_dmg.orders.iter().any(|o| matches!(
            o,
            Order::BuyItem {
                item: ProductionItem::Unit {
                    unit: UnitKind::Infantry,
                },
                ..
            }
        )),
        "damaged Walls with no repair/AirDefence available must preserve the unit fallback: {:?}",
        p_dmg.orders
    );
}

#[test]
fn normal_byzantium_win_plan_preserves_12_turn_city_buy_reserve() {
    let mut v = buyer_view(1000, 600);
    v.economy.gold_per_turn = breakdown(35);
    v.city_buys[0].short_of_gold = 400;
    // Make city 11 clearly profitable (pop 4 + buildings) and give capital a buyable Library.
    v.city_buys[0].buildings_gold = 400;
    if let Some(d) = v.cities[0].detail.as_mut() {
        for opt in &mut d.options {
            if matches!(
                opt.item,
                ProductionItem::Building {
                    building: legatum_core::BuildingKind::Library
                }
            ) {
                opt.buy_cost = Some(160);
                opt.buy_blocker = None;
            }
        }
    }
    let mut p = normal_byz_planner(&v);
    p.plan_city_purchase();
    assert_eq!(
        p.city_buy_savings, 1000,
        "12-turn target (need 400 at +35/t) must be banked by planner"
    );
    let mut mem = crate::search::win_plan::WinPlanMemory::default();
    let allocation = crate::OperationAllocation {
        gold_floor: p.city_buy_savings,
        ..Default::default()
    };
    let orders = crate::search::win_plan::refine_turn(&mut mem, &v, Vec::new(), &allocation);
    assert!(
        !orders.iter().any(|o| matches!(o, Order::BuyItem { .. })),
        "win_plan must honor 12-turn planner BuyCity reserve instead of buying a building: {:?}",
        orders
    );
}

#[test]
fn normal_byzantium_win_plan_overrides_prior_peace_decline_unless_vp_threat() {
    let mut v = ViewBuilder::new(24, 16)
        .faction(Faction::Byzantium)
        .city(1, ME, off(4, 6), 8)
        .city(2, ME, off(4, 11), 4)
        .walled(1)
        .city(10, ENEMY, off(14, 6), 6)
        .build();
    v.turn = 80;
    v.players[ME.0 as usize].cities = 2;
    // Chipped Constantinople Walls (<80%) -> byz_cap_threatened is true.
    v.cities[0].is_capital = true;
    v.cities[0].walls_max_hp = 100;
    v.cities[0].walls_hp = 70;
    let enemy_team = v.team_of(ENEMY);
    let my_team = v.team;
    *v.standings = vec![
        legatum_core::view::TeamStanding {
            team: my_team,
            members: vec![ME],
            vp: 3,
            target: 10,
            victory_hold: None,
            fought: true,
        },
        legatum_core::view::TeamStanding {
            team: enemy_team,
            members: vec![ENEMY],
            vp: 2,
            target: 10,
            victory_hold: None,
            fought: true,
        },
    ];
    let prop_id = legatum_core::diplomacy::ProposalId(42);
    v.diplomacy
        .proposals
        .push(legatum_core::diplomacy::PeaceProposal {
            settlement: None,
            explanation: None,
            id: prop_id,
            kind: legatum_core::diplomacy::TreatyKind::Peace,
            from: enemy_team,
            to: my_team,
            proposer: ENEMY,
            created_turn: 80,
            respond_by: 85,
            relation_version: 1,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![enemy_team],
            needs: vec![my_team],
            required_teams: vec![enemy_team, my_team],
        });
    let prior_decline = vec![Order::RespondToProposal {
        proposal: prop_id,
        accept: false,
        explanation: None,
    }];
    let mut mem = crate::search::win_plan::WinPlanMemory::default();
    let refined = crate::search::win_plan::refine_turn(
        &mut mem,
        &v,
        prior_decline.clone(),
        &crate::OperationAllocation::default(),
    );
    assert!(
        refined.iter().any(|o| matches!(
            o,
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } if *proposal == prop_id
        )),
        "threatened Constantinople must override a prior decline on free non-VP-threat Peace: {:?}",
        refined
    );

    // Control: when proposer is a VP-hold threat, keep the prior decline.
    let mut v_hold = v.clone();
    let es = v_hold
        .standings
        .iter_mut()
        .find(|s| s.team == enemy_team)
        .unwrap();
    es.vp = 10;
    es.victory_hold = Some(legatum_core::view::VictoryHold {
        turns_held: 1,
        turns_needed: 5,
    });
    let mut mem2 = crate::search::win_plan::WinPlanMemory::default();
    let refined_hold = crate::search::win_plan::refine_turn(
        &mut mem2,
        &v_hold,
        prior_decline,
        &crate::OperationAllocation::default(),
    );
    assert!(
        refined_hold.iter().any(|o| matches!(
            o,
            Order::RespondToProposal {
                proposal,
                accept: false,
                ..
            } if *proposal == prop_id
        )),
        "VP-hold rival Peace must remain declined even when Constantinople is threatened: {:?}",
        refined_hold
    );
}

#[test]
fn air_upgrade_respects_byzantium_city_buy_gold_floor() {
    use crate::{Brain, ScriptedBrain};
    use legatum_core::UnitId;

    let mut v = buyer_view(1000, 600);
    v.economy.gold_per_turn = breakdown(35);
    v.city_buys[0].short_of_gold = 400;
    v.city_buys[0].buildings_gold = 400;
    let cap = v.cities[0].id;
    let mut biplane = ViewBuilder::new(24, 16)
        .city(1, ME, off(4, 6), 4)
        .aircraft(300, UnitKind::Biplane, 1)
        .build()
        .aircraft[0]
        .clone();
    biplane.id = UnitId(300);
    biplane.city = cap;
    biplane.upgrade_cost = Some(100);
    biplane.upgrade_options = vec![legatum_core::view::AircraftUpgradeOption {
        via: UnitKind::Fighter,
        to: UnitKind::Fighter,
        cost: 100,
    }];
    v.aircraft.push(biplane);

    // Sanity check: Byzantium's planner genuinely sets a 1000g city-buy reserve here.
    let mut p = normal_byz_planner(&v);
    p.plan_city_purchase();
    assert_eq!(p.city_buy_savings, 1000);

    // 1. Live `Brain::orders` path (`orders_staged` -> `extend_air`): must not spend below 1000g.
    let mut b = ScriptedBrain::with_difficulty(
        Faction::Byzantium,
        1,
        ME,
        legatum_core::AiDifficulty::Normal,
    )
    .with_search(crate::search::SearchConfig::experimental_full());
    let orders = b.orders(&v);
    assert!(
        !orders
            .iter()
            .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
        "orders_staged must pass merged city-buy gold floor into extend_air: {orders:?}"
    );
    assert_eq!(crate::air::planned_gold_spent(&v, &orders), 0);

    // 2. Split `Brain::plan` + `Brain::add_air_orders` path must also enforce the merged floor.
    let mut b2 = ScriptedBrain::with_difficulty(
        Faction::Byzantium,
        1,
        ME,
        legatum_core::AiDifficulty::Normal,
    )
    .with_search(crate::search::SearchConfig::experimental_full());
    let mut split_orders = b2.plan(&v);
    b2.add_air_orders(&v, &mut split_orders);
    assert!(
        !split_orders
            .iter()
            .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
        "add_air_orders must honor cached merged city-buy gold floor: {split_orders:?}"
    );
}

#[test]
fn a_city_bought_for_a_mission_is_worth_more() {
    use legatum_core::missions::{Deed, DeedProgress, MissionView, Slot, Status};
    let mut v = buyer_view(400, 1000);
    let buys = |d: &Deed| matches!(d, Deed::Buy(_));
    let slot = Slot::all()
        .find(|s| s.mission(Faction::Byzantium).deeds.iter().any(buys))
        .expect("Byzantium buys a city for a mission");
    let mut mission = MissionView {
        demand: None,
        targets: Vec::new(),
        travellers: Default::default(),
        gifts_back: Default::default(),
        player: ME,
        chapter: slot.chapter,
        route: slot.route,
        status: Status::Available,
        blocker: None,
        city: None,
        city_name: None,
        since: None,
        prize_given: false,
        prize_use: None,
        muster: None,
        deeds: slot
            .mission(Faction::Byzantium)
            .deeds
            .iter()
            .map(|_| DeedProgress {
                have: 0,
                need: 1,
                done: false,
                now: None,
                saved: None,
                total: None,
            })
            .collect(),
        stand_in: None,
        next: None,
        cities: vec![],
    };
    v.missions = vec![mission.clone()];
    let worth = |v: &PlayerView| normal_byz_planner(v).city_buy_appraisals()[0].value;
    let before = worth(&v);
    mission.status = Status::Active;
    mission.city = Some(CityId(1));
    mission.since = Some(50);
    v.missions = vec![mission];
    assert!(worth(&v) > before);
}

#[test]
fn active_take_mission_target_raises_city_buy_worth() {
    use legatum_core::missions::{DeedProgress, MissionView, Slot, Status, TargetView};

    let mut v = buyer_view(500, 1000);
    let slot = Slot::new(2, 2).unwrap(); // Drive out your hireling: Take River Hold(3)
    assert_eq!(
        slot.mission(Faction::Byzantium).name,
        "Drive out your hireling"
    );
    let target = TargetView {
        city: CityId(11),
        name: "Cologne".into(),
        owner: ENEMY,
        own: false,
        stand_in: false,
        way: None,
        taken: None,
        captor: None,
        ringed: false,
        done: false,
    };
    let mut mission = MissionView {
        demand: None,
        targets: vec![target],
        travellers: Default::default(),
        gifts_back: Default::default(),
        player: ME,
        chapter: slot.chapter,
        route: slot.route,
        status: Status::Available,
        blocker: None,
        city: None,
        city_name: None,
        since: None,
        prize_given: false,
        prize_use: None,
        muster: None,
        deeds: slot
            .mission(Faction::Byzantium)
            .deeds
            .iter()
            .map(|_| DeedProgress {
                have: 0,
                need: 1,
                done: false,
                now: None,
                saved: None,
                total: None,
            })
            .collect(),
        stand_in: None,
        next: None,
        cities: vec![],
    };
    v.missions = vec![mission.clone()];
    let worth = |v: &PlayerView| normal_byz_planner(v).city_buy_appraisals()[0].value;
    let before = worth(&v);
    mission.status = Status::Active;
    mission.city = Some(CityId(1));
    mission.since = Some(50);
    v.missions = vec![mission];
    assert!(worth(&v) > before);
}
