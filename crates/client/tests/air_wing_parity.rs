//! Parity tests for `legatum_client::air` ported from `app/src/airWing.test.ts`.

mod common;

use common::{
    aircraft_view, city_view, game_sized, hex, rel, spawn_aircraft, spawn_city, spawn_unit, view_of,
};
use legatum_client::air::{
    AirPick, AirState, air_defence_spent, air_headline, air_order_line, air_order_plane,
    air_overlay, air_rings, air_state, air_upgrades, aircraft_as_unit, aircraft_needing_orders,
    can_strike, owner_name, peace_strike_text, peace_with, peace_word, peaceful_in_reach,
    peaceful_reason, pending_air_order, picker_tiles, reach, rebase_options, recon_blocker,
    recon_targets, set_air_order, spot_title, spots_in, strike_outcome, strike_range,
    teammate_may_meet_defence, upgrade_effect, war_to_strike,
};
use legatum_client::diplomacy::free_gold;
use legatum_core::buy_city::CityBuyView;
use legatum_core::diplomacy::{DiplomaticAction, RelationState};
use legatum_core::forecast::{BattleForecast, BombardForecast, GarrisonForecast, WallsForecast};
use legatum_core::industry::SupplyKind;
use legatum_core::resources::unit_need;
use legatum_core::stockpile::StockpileView;
use legatum_core::view::{AircraftUpgradeOption, BarbarianCampView, PlayerView};
use legatum_core::*;

const HOME_COL: i32 = 10;
const HOME_ROW: i32 = 10;

/// 22x20 map with Bern at (10, 10) holding a Fighter and Bomber; optional enemy Spearman `tiles` east
/// spotted by a friendly Scout so the enemy unit is genuinely visible in `PlayerView`.
fn wing(tiles_east: Option<i32>, relation: RelationState) -> (PlayerView, CityId, UnitId, UnitId) {
    let mut s = game_sized(
        22,
        20,
        &[0, 0, 1, 2],
        &[
            Faction::Switzerland,
            Faction::India,
            Faction::Athens,
            Faction::Rome,
        ],
        relation,
    );
    let home = hex(HOME_COL, HOME_ROW);
    let city = spawn_city(&mut s, 0, "Bern", home);
    let fighter = spawn_aircraft(&mut s, city, UnitKind::Fighter);
    let bomber = spawn_aircraft(&mut s, city, UnitKind::Bomber);
    if let Some(d) = tiles_east {
        let foe_pos = hex(HOME_COL + d, HOME_ROW);
        spawn_unit(&mut s, 2, UnitKind::Spearman, foe_pos);
        // Friendly Scout one tile north spots the enemy through fog.
        spawn_unit(&mut s, 0, UnitKind::Scout, hex(HOME_COL + d, HOME_ROW - 1));
    }
    (view_of(s, 0), city, fighter, bomber)
}

fn war_action(against: u8, effective_turn: u32, blocked_reason: Option<&str>) -> DiplomaticAction {
    DiplomaticAction {
        order: Order::DeclareWar {
            against: TeamId(against),
            breach: false,
        },
        effective_turn,
        cost: 0,
        upkeep: 0,
        betrayal: false,
        betrayed_teams: Vec::new(),
        new_wars: Vec::new(),
        calls: Vec::new(),
        also_agree: Vec::new(),
        blocked_reason: blocked_reason.map(str::to_string),
    }
}

#[test]
fn fighter_with_nothing_to_strike_provides_air_superiority_and_bomber_is_idle() {
    let (v, city_id, f_id, b_id) = wing(None, RelationState::War);
    let city = city_view(&v, city_id);
    let fighter = aircraft_view(&v, f_id);
    let bomber = aircraft_view(&v, b_id);

    let f_state = air_state(&v, city, fighter, &[], false);
    assert_eq!(
        f_state,
        AirState::Superiority {
            targets: 0,
            held: false
        }
    );
    assert_eq!(
        air_headline(&v, fighter, city, &f_state, &[]),
        "Air Superiority within 5 tiles of Bern"
    );

    let b_state = air_state(&v, city, bomber, &[], false);
    assert_eq!(
        b_state,
        AirState::Idle {
            targets: 0,
            held: false,
            peaceful: None
        }
    );
    assert_eq!(
        air_headline(&v, bomber, city, &b_state, &[]),
        "No targets within 8 tiles"
    );
    assert_eq!(
        air_headline(
            &v,
            bomber,
            city,
            &air_state(&v, city, bomber, &[], true),
            &[]
        ),
        "Waiting this turn"
    );
}

#[test]
fn fighter_reaches_5_tiles_bomber_8_and_teammate_is_never_a_target() {
    let (v5, c5, f5, b5) = wing(Some(5), RelationState::War);
    let sf5 = air_state(&v5, city_view(&v5, c5), aircraft_view(&v5, f5), &[], false);
    assert_eq!(sf5, AirState::Ready { targets: 1 });
    assert_eq!(
        air_headline(&v5, aircraft_view(&v5, f5), city_view(&v5, c5), &sf5, &[]),
        "1 target within 5 tiles"
    );
    assert_eq!(
        air_state(&v5, city_view(&v5, c5), aircraft_view(&v5, b5), &[], false),
        AirState::Ready { targets: 1 }
    );

    let (v6, c6, f6, b6) = wing(Some(6), RelationState::War);
    assert_eq!(
        air_state(&v6, city_view(&v6, c6), aircraft_view(&v6, f6), &[], false),
        AirState::Superiority {
            targets: 0,
            held: false
        }
    );
    let sb6 = air_state(&v6, city_view(&v6, c6), aircraft_view(&v6, b6), &[], false);
    assert_eq!(sb6, AirState::Ready { targets: 1 });
    assert_eq!(
        air_headline(&v6, aircraft_view(&v6, b6), city_view(&v6, c6), &sb6, &[]),
        "1 target within 8 tiles"
    );

    let (v9, c9, _, b9) = wing(Some(9), RelationState::War);
    assert_eq!(
        air_state(&v9, city_view(&v9, c9), aircraft_view(&v9, b9), &[], false),
        AirState::Idle {
            targets: 0,
            held: false,
            peaceful: None
        }
    );

    // Teammate's unit is never a target.
    let mut s_mate = game_sized(
        22,
        20,
        &[0, 0, 1],
        &[Faction::Switzerland, Faction::India, Faction::Athens],
        RelationState::War,
    );
    let mc = spawn_city(&mut s_mate, 0, "Bern", hex(10, 10));
    let mb = spawn_aircraft(&mut s_mate, mc, UnitKind::Bomber);
    spawn_unit(&mut s_mate, 1, UnitKind::Spearman, hex(12, 10));
    let vm = view_of(s_mate, 0);
    assert_eq!(
        air_state(&vm, city_view(&vm, mc), aircraft_view(&vm, mb), &[], false),
        AirState::Idle {
            targets: 0,
            held: false,
            peaceful: None
        }
    );
}

#[test]
fn unmet_empire_shown_via_ally_sight_stays_unnamed() {
    let mut s = game_sized(
        22,
        20,
        &[0, 1, 2, 3],
        &[
            Faction::India,
            Faction::Mongols,
            Faction::Switzerland,
            Faction::Sparta,
        ],
        RelationState::Peace,
    );
    let home = hex(10, 10);
    let city_id = spawn_city(&mut s, 0, "Bern", home);
    let b_id = spawn_aircraft(&mut s, city_id, UnitKind::Bomber);
    spawn_unit(&mut s, 1, UnitKind::Spearman, hex(11, 10));
    spawn_unit(&mut s, 2, UnitKind::Spearman, hex(12, 10));
    spawn_city(&mut s, 2, "Sardis", hex(13, 10));
    spawn_unit(&mut s, 0, UnitKind::Scout, hex(12, 9));
    let mut v = view_of(s, 0);

    v.diplomacy.met = vec![TeamId(1)];
    v.diplomacy.relations.clear();
    v.diplomacy.actions = vec![
        war_action(1, v.turn, None),
        war_action(2, v.turn, None),
        war_action(3, v.turn, None),
    ];
    let (_, peaceful) = spots_in(&v, home, Some(8), &[]);
    let mut names: Vec<&str> = peaceful.iter().map(|s| s.name.as_str()).collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            "Sardis · Unknown\u{a0}empire",
            "Spearman · Mongols",
            "Spearman · Unknown\u{a0}empire",
        ]
    );
    let st = air_state(
        &v,
        city_view(&v, city_id),
        aircraft_view(&v, b_id),
        &[],
        false,
    );
    assert_eq!(
        air_headline(
            &v,
            aircraft_view(&v, b_id),
            city_view(&v, city_id),
            &st,
            &[]
        ),
        "The Mongols and an unknown empire are within reach, but at Peace"
    );

    v.diplomacy.met.clear();
    let (_, p2) = spots_in(&v, home, Some(8), &[]);
    assert_eq!(
        peaceful_reason(&v, &p2, &[]),
        "2 unknown empires are within reach: declare War on one to strike it. You can strike the same turn."
    );
    v.units.retain(|u| u.owner != PlayerId(1));
    let (_, p1) = spots_in(&v, home, Some(8), &[]);
    assert_eq!(
        peaceful_reason(&v, &p1, &[]),
        "An unknown empire is within reach: declare War to strike. You can strike the same turn."
    );
}

#[test]
fn three_or_more_peaceful_empires_are_counted_not_listed() {
    let mut s = game_sized(
        22,
        20,
        &[0, 1, 2, 3],
        &[
            Faction::India,
            Faction::Mongols,
            Faction::Switzerland,
            Faction::Sparta,
        ],
        RelationState::Peace,
    );
    let home = hex(10, 10);
    let c3 = spawn_city(&mut s, 0, "Bern", home);
    let b3 = spawn_aircraft(&mut s, c3, UnitKind::Bomber);
    spawn_unit(&mut s, 1, UnitKind::Spearman, hex(11, 10));
    spawn_unit(&mut s, 2, UnitKind::Spearman, hex(12, 10));
    spawn_unit(&mut s, 3, UnitKind::Spearman, hex(13, 10));
    spawn_unit(&mut s, 0, UnitKind::Scout, hex(12, 9));
    let mut v3 = view_of(s, 0);
    v3.diplomacy.actions = vec![
        war_action(1, v3.turn, None),
        war_action(2, v3.turn, None),
        war_action(3, v3.turn, None),
    ];
    let (_, p3) = spots_in(&v3, home, Some(8), &[]);
    let st3 = air_state(&v3, city_view(&v3, c3), aircraft_view(&v3, b3), &[], false);
    assert_eq!(
        air_headline(&v3, aircraft_view(&v3, b3), city_view(&v3, c3), &st3, &[]),
        "3 empires are within reach, but at Peace"
    );
    assert_eq!(
        peaceful_reason(&v3, &p3, &[]),
        "3 empires are within reach: declare War on one to strike it. You can strike the same turn."
    );
    // All 3 on one team -> no choice of team to declare on.
    for p in &mut v3.players {
        if p.id != v3.me {
            p.team = TeamId(1);
        }
    }
    let (_, p3_same_team) = spots_in(&v3, home, Some(8), &[]);
    assert_eq!(
        peaceful_reason(&v3, &p3_same_team, &[]),
        "3 empires are within reach: declare War to strike. You can strike the same turn."
    );
}

#[test]
fn war_on_ally_next_turn_peace_guarantee_and_allied_wording() {
    let mut s = game_sized(
        22,
        20,
        &[0, 1, 2, 3],
        &[
            Faction::India,
            Faction::Mongols,
            Faction::Switzerland,
            Faction::Sparta,
        ],
        RelationState::Peace,
    );
    let home = hex(10, 10);
    let ca = spawn_city(&mut s, 0, "Bern", home);
    let ba = spawn_aircraft(&mut s, ca, UnitKind::Bomber);
    spawn_unit(&mut s, 1, UnitKind::Spearman, hex(11, 10));
    spawn_unit(&mut s, 2, UnitKind::Spearman, hex(12, 10));
    spawn_unit(&mut s, 0, UnitKind::Scout, hex(11, 9));
    let mut va = view_of(s, 0);
    va.diplomacy.relations = vec![
        rel(0, 1, RelationState::Alliance, 1),
        rel(0, 2, RelationState::Peace, 1),
    ];
    va.diplomacy.actions = vec![
        war_action(1, va.turn + 1, None),
        war_action(2, va.turn, None),
    ];
    let (h, p) = spots_in(&va, home, Some(8), &[]);
    assert!(h.is_empty());
    assert_eq!(peace_word(&va, &p), "not at War");
    assert_eq!(
        peaceful_in_reach(&va, &p),
        "The Mongols and Switzerland are within reach, but not at War with you"
    );
    assert_eq!(
        peaceful_reason(&va, &p, &[]),
        "The Mongols and Switzerland are within reach: declare War on one to strike it. War on an ally starts next turn."
    );
    assert!(can_strike(&va, &h, &p, &[]));

    // Queued war on ally (team 1): only Switzerland left to declare on.
    let queued = [Order::DeclareWar {
        against: TeamId(1),
        breach: false,
    }];
    assert_eq!(
        peaceful_reason(&va, &p, &queued),
        "The Mongols and Switzerland are within reach: declare War on Switzerland to strike. You can strike the same turn."
    );
    assert_eq!(
        peace_strike_text(&va, PlayerId(1), &[]),
        "Declare War, strike next turn"
    );
    assert_eq!(
        peace_strike_text(&va, PlayerId(1), &queued),
        "War starts next turn"
    );
    assert_eq!(
        peace_strike_text(&va, PlayerId(2), &queued),
        "Declare War first"
    );

    // Only ally left -> "allied with you".
    va.units.retain(|u| u.owner != PlayerId(2));
    let (h1, p1) = spots_in(&va, home, Some(8), &[]);
    assert_eq!(peace_word(&va, &p1), "allied");
    assert_eq!(
        air_headline(
            &va,
            aircraft_view(&va, ba),
            city_view(&va, ca),
            &air_state(&va, city_view(&va, ca), aircraft_view(&va, ba), &[], false),
            &[]
        ),
        "The Mongols are within reach, but allied with you"
    );
    assert_eq!(
        peaceful_reason(&va, &p1, &[]),
        "The Mongols are within reach, but allied with you: declare War to strike next turn."
    );
    assert_eq!(
        peaceful_reason(&va, &p1, &queued),
        "The Mongols are within reach, but allied with you: War starts next turn."
    );
    assert!(!can_strike(&va, &h1, &p1, &queued));

    // Peace guarantee blocks War until guarantee_until.
    va.diplomacy.relations[0].state = RelationState::Peace;
    va.diplomacy.relations[0].guarantee_until = va.turn + 6;
    va.diplomacy.actions[0].blocked_reason = Some("Peace is guaranteed".into());
    let (hg, pg) = spots_in(&va, home, Some(8), &[]);
    assert!(!can_strike(&va, &hg, &pg, &[]));
    assert_eq!(
        peaceful_reason(&va, &pg, &[]),
        format!(
            "The Mongols are within reach, but at Peace: you can't declare War before turn {}.",
            va.turn + 6
        )
    );
    assert_eq!(
        peace_strike_text(&va, PlayerId(1), &[]),
        format!("No War before turn {}", va.turn + 6)
    );
    va.diplomacy.relations[0].guarantee_until = va.turn;
    va.players[1].faction = Faction::Athens;
    let (_, pg2) = spots_in(&va, home, Some(8), &[]);
    assert_eq!(
        peaceful_reason(&va, &pg2, &[]),
        "Athens is within reach, but at Peace: you can't declare War now."
    );
    assert_eq!(
        peace_strike_text(&va, PlayerId(1), &[]),
        "Can't declare War now"
    );
    assert_eq!(peace_with(&va, &pg2), vec!["Athens"]);
    assert_eq!(war_to_strike(&va, &pg2, &[]), ": you can't declare War now");
}

#[test]
fn celts_spare_barbarians_and_headline_never_says_no_targets_at_peace() {
    let mut sc = game_sized(
        22,
        20,
        &[0, 1],
        &[Faction::Celts, Faction::Rome],
        RelationState::War,
    );
    let cc = spawn_city(&mut sc, 0, "Bern", hex(10, 10));
    let cf = spawn_aircraft(&mut sc, cc, UnitKind::Fighter);
    let cb = spawn_aircraft(&mut sc, cc, UnitKind::Bomber);
    let u_foe = spawn_unit(&mut sc, 1, UnitKind::Spearman, hex(12, 10));
    spawn_unit(&mut sc, 0, UnitKind::Scout, hex(12, 9));
    let mut vc = view_of(sc, 0);
    vc.units.iter_mut().find(|u| u.id == u_foe).unwrap().owner = PlayerId::BARBARIAN;
    assert_eq!(
        air_state(&vc, city_view(&vc, cc), aircraft_view(&vc, cf), &[], false),
        AirState::Superiority {
            targets: 0,
            held: false
        }
    );
    assert_eq!(
        air_state(&vc, city_view(&vc, cc), aircraft_view(&vc, cb), &[], false),
        AirState::Idle {
            targets: 0,
            held: false,
            peaceful: None
        }
    );

    // At-Peace target headline never says "No targets" (8.9.6 UI review).
    let (vp, cp, _, bp) = wing(Some(2), RelationState::Peace);
    let st = air_state(&vp, city_view(&vp, cp), aircraft_view(&vp, bp), &[], false);
    let hl = air_headline(&vp, aircraft_view(&vp, bp), city_view(&vp, cp), &st, &[]);
    assert!(hl.ends_with(" within reach, but at Peace"), "{hl}");
    assert!(!hl.contains("No targets"), "{hl}");
}

#[test]
fn ordered_strikes_air_defence_priority_and_teammate_ordering() {
    let (mut v, city_id, f_id, b_id) = wing(Some(2), RelationState::War);
    let enemy_hex = hex(HOME_COL + 2, HOME_ROW);
    let strike_f = Order::AirStrike {
        plane: f_id,
        target: enemy_hex,
    };
    let strike_b = Order::AirStrike {
        plane: b_id,
        target: enemy_hex,
    };
    assert_eq!(air_order_plane(&v, &strike_f), Some(f_id));
    assert_eq!(
        pending_air_order(&v, std::slice::from_ref(&strike_f), f_id),
        Some(&strike_f)
    );

    let mut orders = vec![strike_f.clone()];
    let f_ord = air_state(
        &v,
        city_view(&v, city_id),
        aircraft_view(&v, f_id),
        &orders,
        false,
    );
    assert!(matches!(f_ord, AirState::Ordered { .. }));
    assert_eq!(
        air_headline(
            &v,
            aircraft_view(&v, f_id),
            city_view(&v, city_id),
            &f_ord,
            &orders
        ),
        "Striking the Spearman this turn, no Air Superiority"
    );
    let b_ord = air_state(
        &v,
        city_view(&v, city_id),
        aircraft_view(&v, b_id),
        std::slice::from_ref(&strike_b),
        false,
    );
    assert_eq!(
        air_headline(
            &v,
            aircraft_view(&v, b_id),
            city_view(&v, city_id),
            &b_ord,
            std::slice::from_ref(&strike_b)
        ),
        "Striking the Spearman this turn"
    );

    set_air_order(
        &v,
        &mut orders,
        f_id,
        Some(Order::AirRecon {
            plane: f_id,
            target: hex(14, 10),
        }),
    );
    assert_eq!(orders.len(), 1);
    let recon_line = air_order_line(&v, &orders[0]).unwrap();
    assert_eq!(
        (recon_line.from, recon_line.to, recon_line.attack),
        (hex(HOME_COL, HOME_ROW), hex(14, 10), false)
    );
    assert!(air_order_line(&v, &strike_b).unwrap().attack);

    set_air_order(&v, &mut orders, f_id, Some(Order::AirHeal { plane: f_id }));
    assert_eq!(orders, [Order::AirHeal { plane: f_id }]);
    assert!(air_order_line(&v, &orders[0]).is_none());
    let rings = |orders: &[Order]| {
        air_overlay(&v, city_id, None, None, None, orders)
            .unwrap()
            .rings
    };
    assert_eq!(rings(&orders), air_rings(&[UnitKind::Bomber]));
    set_air_order(&v, &mut orders, f_id, None);
    assert_eq!(
        rings(&orders),
        air_rings(&[UnitKind::Fighter, UnitKind::Bomber])
    );

    // City with Air Defence (#2519, #2532).
    let mut s_ad = game_sized(
        22,
        20,
        &[0, 0, 1],
        &[Faction::Switzerland, Faction::India, Faction::Athens],
        RelationState::War,
    );
    let home_c = spawn_city(&mut s_ad, 0, "Bern", hex(10, 10));
    let mate_c = spawn_city(&mut s_ad, 1, "Zurich", hex(10, 12));
    let nicaea_pos = hex(11, 10);
    let nicaea = spawn_city(&mut s_ad, 2, "Nicaea", nicaea_pos);
    s_ad.cities
        .get_mut(&nicaea)
        .unwrap()
        .buildings
        .insert(BuildingKind::AirDefence);
    let mate_id = s_ad.alloc_unit_id();
    let f = spawn_aircraft(&mut s_ad, home_c, UnitKind::Fighter);
    let b = spawn_aircraft(&mut s_ad, home_c, UnitKind::Bomber);
    assert_ne!(mate_id, f);
    assert_ne!(mate_id, b);
    assert!(mate_id < b);
    let mut vad = view_of(s_ad, 0);
    let at_n = |plane: UnitId| Order::AirStrike {
        plane,
        target: nicaea_pos,
    };
    let says = |view: &PlayerView, pid: UnitId, ords: &[Order]| {
        let p = aircraft_view(view, pid);
        let c = city_view(view, home_c);
        air_headline(view, p, c, &air_state(view, c, p, ords, false), ords)
    };
    assert_eq!(
        says(&vad, b, &[at_n(b)]),
        "Striking Nicaea this turn · Air Defence stops the strike"
    );
    assert!(!air_defence_spent(&vad, &[at_n(b)], b, nicaea_pos));
    assert_eq!(
        says(&vad, b, &[at_n(b), at_n(f)]),
        "Striking Nicaea this turn · Air Defence stops your other strike"
    );
    assert!(air_defence_spent(&vad, &[at_n(b), at_n(f)], b, nicaea_pos));
    assert_eq!(
        says(&vad, f, &[at_n(b), at_n(f)]),
        "Striking Nicaea this turn · Air Defence stops the strike"
    );

    let mut mate_plane = aircraft_view(&vad, f).clone();
    mate_plane.id = mate_id;
    mate_plane.owner = PlayerId(1);
    mate_plane.kind = UnitKind::Bomber;
    mate_plane.city = mate_c;
    vad.aircraft.push(mate_plane);
    assert!(teammate_may_meet_defence(&vad, b, nicaea_pos));
    assert_eq!(
        says(&vad, b, &[at_n(b)]),
        "Striking Nicaea this turn · Air Defence may stop it"
    );
    assert_eq!(
        says(&vad, b, &[at_n(b), at_n(f)]),
        "Striking Nicaea this turn · Air Defence stops another strike"
    );

    // StealthBomber ignores Air Defence.
    vad.aircraft.iter_mut().find(|a| a.id == b).unwrap().kind = UnitKind::StealthBomber;
    assert_eq!(says(&vad, b, &[at_n(b)]), "Striking Nicaea this turn");

    // Rebase and Disband headlines; finished game asks nothing.
    let reb = Order::Rebase {
        plane: f_id,
        to: city_id,
    };
    let f_reb = air_state(
        &v,
        city_view(&v, city_id),
        aircraft_view(&v, f_id),
        std::slice::from_ref(&reb),
        false,
    );
    assert_eq!(
        air_headline(
            &v,
            aircraft_view(&v, f_id),
            city_view(&v, city_id),
            &f_reb,
            &[reb]
        ),
        "Moving to Bern this turn"
    );
    let dis = Order::DisbandUnit { unit: b_id };
    assert_eq!(air_order_plane(&v, &dis), Some(b_id));
    let b_dis = air_state(
        &v,
        city_view(&v, city_id),
        aircraft_view(&v, b_id),
        std::slice::from_ref(&dis),
        false,
    );
    assert_eq!(
        air_headline(
            &v,
            aircraft_view(&v, b_id),
            city_view(&v, city_id),
            &b_dis,
            &[dis]
        ),
        "Disbands at turn end"
    );
    v.finished = true;
    assert!(aircraft_needing_orders(&v, &[], &[]).is_empty());
}

#[test]
fn recon_targets_edges_headlines_and_blockers() {
    let (v, city_id, f_id, b_id) = wing(None, RelationState::War);
    let city = city_view(&v, city_id);
    let fighter = aircraft_view(&v, f_id);
    let bomber = aircraft_view(&v, b_id);

    let f_tiles = recon_targets(&v, city.pos, fighter.kind);
    let b_tiles = recon_targets(&v, city.pos, bomber.kind);
    assert_eq!(f_tiles.len(), 3 * 5 * 6);
    assert_eq!(b_tiles.len(), 3 * 8 * 9);
    assert!(
        f_tiles
            .iter()
            .all(|h| (1..=5).contains(&h.distance(city.pos)))
    );
    assert!(
        b_tiles
            .iter()
            .all(|h| (1..=8).contains(&h.distance(city.pos)))
    );

    let overlay = air_overlay(&v, city_id, Some(b_id), Some(AirPick::Recon), None, &[]).unwrap();
    assert_eq!(overlay.pick, Some(AirPick::Recon));
    assert_eq!(overlay.candidates, b_tiles);
    assert_eq!(picker_tiles(&v, city, bomber, AirPick::Recon, &[]), b_tiles);

    // Edge tiles are clipped to the map.
    let edge_tiles = recon_targets(&v, hex(1, 1), UnitKind::Bomber);
    assert!(edge_tiles.len() < 3 * 8 * 9);
    assert!(edge_tiles.iter().all(|h| v.index(*h).is_some()));

    let r_f = Order::AirRecon {
        plane: f_id,
        target: hex(14, 10),
    };
    let r_b = Order::AirRecon {
        plane: b_id,
        target: hex(14, 10),
    };
    assert_eq!(
        air_headline(
            &v,
            fighter,
            city,
            &air_state(&v, city, fighter, std::slice::from_ref(&r_f), false),
            &[r_f]
        ),
        "Scouting with Air Superiority this turn"
    );
    assert_eq!(
        air_headline(
            &v,
            bomber,
            city,
            &air_state(&v, city, bomber, std::slice::from_ref(&r_b), false),
            &[r_b]
        ),
        "Scouting this turn"
    );

    assert_eq!(recon_blocker(&v, city, bomber, &[]), None);
    assert!(
        recon_blocker(
            &v,
            city,
            bomber,
            &[Order::AirStrike {
                plane: b_id,
                target: hex(12, 10),
            }]
        )
        .unwrap()
        .contains("already has an order this turn")
    );
    let mut fin = v.clone();
    fin.finished = true;
    assert!(
        recon_blocker(&fin, city, bomber, &[])
            .unwrap()
            .contains("game is over")
    );
}

#[test]
fn stealth_bomber_map_wide_reach_rings_and_strike_picker() {
    let mut s_st = game_sized(
        40,
        16,
        &[0, 1],
        &[Faction::Switzerland, Faction::Rome],
        RelationState::War,
    );
    let c_st = spawn_city(&mut s_st, 0, "Bern", hex(8, 8));
    let sb_id = spawn_aircraft(&mut s_st, c_st, UnitKind::StealthBomber);
    let _sf_id = spawn_aircraft(&mut s_st, c_st, UnitKind::StealthFighter);
    spawn_unit(&mut s_st, 1, UnitKind::Infantry, hex(35, 8));
    spawn_unit(&mut s_st, 0, UnitKind::Scout, hex(34, 8));
    let v_st = view_of(s_st, 0);

    let ov_st = air_overlay(&v_st, c_st, None, None, None, &[]).unwrap();
    assert_eq!(ov_st.rings.len(), 1);
    assert_eq!(
        (ov_st.rings[0].radius, ov_st.rings[0].label.as_str()),
        (
            7,
            "Stealth Fighter Air Superiority and strikes within 7 tiles"
        )
    );
    let sb = aircraft_view(&v_st, sb_id);
    let c_stv = city_view(&v_st, c_st);
    let st_state = air_state(&v_st, c_stv, sb, &[], false);
    assert_eq!(st_state, AirState::Ready { targets: 1 });
    assert_eq!(
        air_headline(&v_st, sb, c_stv, &st_state, &[]),
        "1 target visible"
    );
    assert_eq!(reach(UnitKind::StealthBomber), None);
    assert_eq!(
        picker_tiles(&v_st, c_stv, sb, AirPick::Strike, &[]),
        vec![hex(35, 8)]
    );
    assert_eq!(
        recon_targets(&v_st, c_stv.pos, UnitKind::StealthBomber).len(),
        40 * 16 - 1
    );
    assert!(air_overlay(&v_st, CityId(999), None, None, None, &[]).is_none());

    // Open strike picker filters by aircraft range (Fighter 5 vs Bomber 8).
    let mut s_pick = game_sized(
        22,
        20,
        &[0, 1],
        &[Faction::Switzerland, Faction::Rome],
        RelationState::War,
    );
    let home = hex(10, 10);
    let cp = spawn_city(&mut s_pick, 0, "Bern", home);
    let fp = spawn_aircraft(&mut s_pick, cp, UnitKind::Fighter);
    let bp = spawn_aircraft(&mut s_pick, cp, UnitKind::Bomber);
    spawn_unit(&mut s_pick, 1, UnitKind::Spearman, hex(12, 10));
    spawn_unit(&mut s_pick, 1, UnitKind::Spearman, hex(17, 10));
    spawn_unit(&mut s_pick, 0, UnitKind::Scout, hex(16, 10));
    let vp = view_of(s_pick, 0);
    let ov_f = air_overlay(&vp, cp, Some(fp), Some(AirPick::Strike), None, &[]).unwrap();
    let ov_b = air_overlay(&vp, cp, Some(bp), Some(AirPick::Strike), None, &[]).unwrap();
    assert_eq!(ov_f.candidates, vec![hex(12, 10)]);
    assert_eq!(ov_b.candidates, vec![hex(12, 10), hex(17, 10)]);
    assert!(
        picker_tiles(
            &vp,
            city_view(&vp, cp),
            aircraft_view(&vp, fp),
            AirPick::Rebase,
            &[]
        )
        .is_empty()
    );
    assert_eq!(air_rings(&[UnitKind::Biplane]).len(), 1);
}

#[test]
fn rebase_options_any_distance_hangar_cap_disband_and_final_turn_raze() {
    let mut s_reb = game_sized(
        64,
        12,
        &[0, 1],
        &[Faction::Switzerland, Faction::Rome],
        RelationState::War,
    );
    let home = spawn_city(&mut s_reb, 0, "Bern", hex(4, 6));
    let dest = spawn_city(&mut s_reb, 0, "Emain Macha", hex(12, 6));
    let far = spawn_city(&mut s_reb, 0, "Distant", hex(60, 6));
    let p1 = spawn_aircraft(&mut s_reb, home, UnitKind::Fighter);
    let p2 = spawn_aircraft(&mut s_reb, home, UnitKind::Bomber);
    let p3 = spawn_aircraft(&mut s_reb, dest, UnitKind::Bomber);
    let _p4 = spawn_aircraft(&mut s_reb, dest, UnitKind::Bomber);
    let mut v_reb = view_of(s_reb, 0);

    let opts = rebase_options(&v_reb, home, &[]);
    assert!(opts.iter().any(|o| o.city == far && o.available));
    let d_opt = opts.iter().find(|o| o.city == dest).unwrap();
    assert_eq!((d_opt.count, d_opt.cap, d_opt.available), (2, 2, false));
    assert_eq!(d_opt.blocker.as_deref(), Some("The hangar is full"));

    // Disbanding an aircraft in the full hangar makes room.
    // Note: rejected-order cases (`app/src/airWing.test.ts:421,437`) are unported because
    // `rebase_options` takes no error list, and `[Order::Rebase { plane: p3, to: home },
    // Order::DisbandUnit { unit: p3 }]` (`app/src/airWing.test.ts:438`, where Rust returns
    // `(1, true)` vs TS `(2, false)` because the first order wins) is tracked in the #3292 /
    // PR #3294 parity gap list (production fix kept separate).
    let disband = [Order::DisbandUnit { unit: p3 }];
    let d_after = rebase_options(&v_reb, home, &disband)
        .into_iter()
        .find(|o| o.city == dest)
        .unwrap();
    assert_eq!((d_after.count, d_after.available), (1, true));

    // Queued rebases count toward destination hangar cap.
    let reb_far = [
        Order::Rebase { plane: p1, to: far },
        Order::Rebase { plane: p2, to: far },
    ];
    let far_full = rebase_options(&v_reb, home, &reb_far)
        .into_iter()
        .find(|o| o.city == far)
        .unwrap();
    assert_eq!((far_full.count, far_full.available), (2, false));

    // Ongoing final-turn raze (pop 1) blocks rebase; multi-turn raze (pop 2) stays available.
    let far_c = v_reb.cities.iter_mut().find(|c| c.id == far).unwrap();
    far_c.razing = true;
    far_c.population = 1;
    let far_razed = rebase_options(&v_reb, home, &[])
        .into_iter()
        .find(|o| o.city == far)
        .unwrap();
    assert!(!far_razed.available);
    assert_eq!(
        far_razed.blocker.as_deref(),
        Some("Distant is razed this turn")
    );
    v_reb
        .cities
        .iter_mut()
        .find(|c| c.id == far)
        .unwrap()
        .population = 2;
    assert!(
        rebase_options(&v_reb, home, &[])
            .into_iter()
            .find(|o| o.city == far)
            .unwrap()
            .available
    );
}

#[test]
fn spots_deduplication_twin_suffix_and_surprise_war_strikes() {
    let mut s = game_sized(
        22,
        20,
        &[0, 1, 2],
        &[Faction::Switzerland, Faction::Athens, Faction::Athens],
        RelationState::War,
    );
    let home = hex(10, 10);
    let home_c = spawn_city(&mut s, 0, "Bern", home);
    let b_id = spawn_aircraft(&mut s, home_c, UnitKind::Bomber);
    spawn_city(&mut s, 1, "Surat", hex(13, 10));
    spawn_unit(&mut s, 1, UnitKind::Rifleman, hex(13, 10));
    spawn_unit(&mut s, 1, UnitKind::Spearman, hex(11, 10));
    spawn_unit(&mut s, 1, UnitKind::Spearman, hex(10, 12));
    spawn_unit(&mut s, 0, UnitKind::Scout, hex(13, 9));
    let mut v = view_of(s, 0);
    v.barbarian_camps.push(BarbarianCampView {
        pos: hex(12, 10),
        visible: true,
    });
    let (hostile, peaceful) = spots_in(&v, home, Some(5), &[]);
    assert!(peaceful.is_empty());
    assert_eq!(hostile.len(), 4);
    let surat = hostile.iter().find(|s| s.city).unwrap();
    assert_eq!(surat.name, "Surat (Rifleman) · Athens · P1");
    assert_eq!(
        spot_title(&surat.name),
        "Surat (Rifleman) ·\u{a0}Athens ·\u{a0}P1"
    );
    assert!(hostile.iter().any(|s| s.camp && s.name == "Barbarian camp"));
    assert_eq!(
        air_state(
            &v,
            city_view(&v, home_c),
            aircraft_view(&v, b_id),
            &[],
            false
        ),
        AirState::Ready { targets: 3 }
    );
    assert_eq!(aircraft_needing_orders(&v, &[], &[]).len(), 1);
    assert!(aircraft_needing_orders(&v, &[], &[b_id]).is_empty());

    // Target at Peace opens immediately on a surprise War declared this turn, not next turn.
    let (mut vp, cp, _, bp) = wing(Some(2), RelationState::Peace);
    vp.diplomacy.actions = vec![war_action(1, vp.turn, None)];
    let declare = [Order::DeclareWar {
        against: TeamId(1),
        breach: false,
    }];
    assert_eq!(
        air_state(&vp, city_view(&vp, cp), aircraft_view(&vp, bp), &[], false),
        AirState::Idle {
            targets: 0,
            held: false,
            peaceful: Some("Athens is within reach, but at Peace".into())
        }
    );
    assert_eq!(
        air_state(
            &vp,
            city_view(&vp, cp),
            aircraft_view(&vp, bp),
            &declare,
            false
        ),
        AirState::Ready { targets: 1 }
    );
    let (h_war, _) = spots_in(&vp, city_view(&vp, cp).pos, Some(5), &declare);
    assert!(h_war[0].surprise);
    // So does a War on their ally that draws them in this turn (#4531).
    let mut drawn = vp.clone();
    drawn.diplomacy.actions = vec![war_action(9, vp.turn, None)];
    drawn.diplomacy.actions[0].new_wars = vec![legatum_core::diplomacy::NewWar {
        team: TeamId(1),
        enemy: vp.team,
    }];
    let on_ally = [Order::DeclareWar {
        against: TeamId(9),
        breach: false,
    }];
    let from = city_view(&drawn, cp).pos;
    assert!(spots_in(&drawn, from, Some(5), &on_ally).0[0].surprise);
    assert!(spots_in(&drawn, from, Some(5), &[]).0.is_empty());
    vp.diplomacy.actions[0].effective_turn = vp.turn + 1;
    assert!(matches!(
        air_state(
            &vp,
            city_view(&vp, cp),
            aircraft_view(&vp, bp),
            &declare,
            false
        ),
        AirState::Idle { targets: 0, .. }
    ));
}

/// A stockpile row: what is held, with nothing coming in.
fn held(kind: SupplyKind, held: i32) -> StockpileView {
    StockpileView {
        kind,
        revealed_by: None,
        revealed: true,
        held,
        set_aside: 0,
        set_aside_by: Vec::new(),
        peace_reserve: 0,
        keep: legatum_core::stockpile::KEPT,
        works_take: 0,
        comes_in: 0,
        income: Default::default(),
        hint: "No more comes in.".into(),
        deposits: Vec::new(),
    }
}

/// The engine pays aircraft upgrades in the ranged phase, before gifts, which wait for combat.
#[test]
fn an_aircraft_upgrade_leaves_less_gold_to_give() {
    let (mut view, _, _, id) = wing(None, RelationState::War);
    view.economy.gold = 1000;
    let plane = view.aircraft.iter_mut().find(|a| a.id == id).unwrap();
    plane.upgrade_options = vec![AircraftUpgradeOption {
        via: UnitKind::JetBomber,
        to: UnitKind::JetBomber,
        cost: 304,
    }];
    let upgrade = Order::UpgradeAircraft {
        plane: id,
        to: None,
    };
    assert_eq!(free_gold(&view, &[]), 1000);
    assert_eq!(free_gold(&view, std::slice::from_ref(&upgrade)), 696);
    // A city bought is paid first. When it leaves too little, the engine refuses the upgrade.
    let city = view.cities[0].id;
    view.city_buys = vec![CityBuyView {
        city,
        buyer: view.me,
        price: 245,
        breakdown: Default::default(),
        blocker: None,
        base_price: Default::default(),
        buildings_gold: Default::default(),
        holds_goal: Default::default(),
        guards: Default::default(),
        short_of_gold: Default::default(),
    }];
    let gift = Order::GiveGold {
        to: PlayerId(1),
        amount: 80,
    };
    let all = [gift, upgrade, Order::BuyCity { city }];
    assert_eq!(free_gold(&view, &all), 1000 - 80 - 304 - 245);
    view.economy.gold = 400;
    assert_eq!(free_gold(&view, &all), 400 - 80 - 245);
}

#[test]
fn bomber_upgrades_cost_the_goods_the_bomber_did_not_use() {
    let (mut view, _, _, id) = wing(None, RelationState::War);
    view.rule_experiments.industry = true;
    view.economy.gold = 500;
    let mut plane = aircraft_view(&view, id).clone();
    plane.kind = UnitKind::Bomber;
    plane.upgrade_options = vec![AircraftUpgradeOption {
        via: UnitKind::JetBomber,
        to: UnitKind::JetBomber,
        cost: 100,
    }];
    let mut row = |chips, munitions| {
        view.stockpiles = vec![
            held(SupplyKind::Microchips, chips),
            held(SupplyKind::Munitions, munitions),
        ]
        .into();
        air_upgrades(&view, &plane, &[]).remove(0)
    };
    // A Bomber already carries Munitions, so only the Microchips are new.
    assert_eq!(row(10, 0).uses.as_deref(), Some("Costs 10 Microchips"));
    assert_eq!(row(10, 0).blocker, None);
    assert_eq!(
        row(9, 0).blocker.as_deref(),
        Some("Needs 10 Microchips: you have 9. No more comes in.")
    );
}

#[test]
fn air_upgrades_gold_and_stockpile_blockers_and_strike_outcomes() {
    let (mut vp, _, _, bp) = wing(None, RelationState::War);
    vp.economy.gold = 100;
    let mut biplane = aircraft_view(&vp, bp).clone();
    biplane.kind = UnitKind::Biplane;
    biplane.upgrade_options = vec![
        AircraftUpgradeOption {
            via: UnitKind::Fighter,
            to: UnitKind::Fighter,
            cost: 80,
        },
        AircraftUpgradeOption {
            via: UnitKind::Bomber,
            to: UnitKind::Bomber,
            cost: 140,
        },
    ];
    let rows = air_upgrades(&vp, &biplane, &[]);
    assert_eq!(rows.len(), 2);
    assert_eq!(
        (
            rows[0].name.as_str(),
            rows[0].cost,
            rows[0].blocker.as_deref()
        ),
        ("Fighter", 80, None)
    );
    assert_eq!(
        rows[1].blocker.as_deref(),
        Some("Not enough Gold: the upgrade costs 140 and you have 100.")
    );
    // An aircraft with an order this turn takes no upgrade.
    assert!(
        air_upgrades(
            &vp,
            &biplane,
            &[Order::AirRecon {
                plane: bp,
                target: hex(12, 10),
            }]
        )
        .is_empty()
    );

    // Resource transition (JetFighter -> StealthFighter) takes 10 of the new material.
    if let Some(new_res) =
        unit_need(UnitKind::StealthFighter).filter(|r| Some(*r) != unit_need(UnitKind::JetFighter))
    {
        let kind = SupplyKind::from_resource(new_res).unwrap();
        vp.stockpiles = vec![held(kind, 9)].into();
        let mut jet = biplane.clone();
        jet.kind = UnitKind::JetFighter;
        jet.upgrade_options = vec![AircraftUpgradeOption {
            via: UnitKind::StealthFighter,
            to: UnitKind::StealthFighter,
            cost: 50,
        }];
        let jet_rows = air_upgrades(&vp, &jet, &[]);
        assert_eq!(
            jet_rows[0].blocker.as_deref(),
            Some(
                format!(
                    "Needs 10 {}: you have 9. No more comes in.",
                    legatum_core::resources::name(new_res)
                )
                .as_str()
            )
        );
    }

    assert_eq!(
        upgrade_effect(UnitKind::StealthFighter),
        "Intercepts Stealth Bombers"
    );
    assert!(upgrade_effect(UnitKind::StealthBomber).contains("anywhere on the map"));
    assert_eq!(strike_range(UnitKind::Fighter), 5);
    assert_eq!(strike_range(UnitKind::Bomber), 8);
    assert_eq!(owner_name(&vp, PlayerId(0)), "You");
    assert_eq!(owner_name(&vp, PlayerId::BARBARIAN), "Barbarians");
    assert!(aircraft_as_unit(&vp, &biplane).is_some());

    // strike_outcome variants.
    let base_f = BattleForecast {
        attacker_strength: Default::default(),
        defender_strength: Default::default(),
        win_chance: 0,
        loss_chance: 0,
        expected_damage_to_attacker: 0,
        expected_damage_to_defender: 35,
        attacker_hp: 100,
        defender_hp: 100,
        ranged: true,
        city_strike: None,
        garrison: None,
        walls: None,
        sack_gold: None,
        air_defence: None,
        bombard: None,
        spill: None,
        liberated_to: None,
        garrison_at_risk: false,
        city_hp_percent: Some(100),
    };
    assert_eq!(strike_outcome(&base_f, false, "Walls"), "−35 health");
    assert_eq!(
        strike_outcome(
            &BattleForecast {
                win_chance: 100,
                ..base_f.clone()
            },
            false,
            "Walls"
        ),
        "Destroys it"
    );
    assert_eq!(
        strike_outcome(
            &BattleForecast {
                win_chance: 100,
                garrison: Some(GarrisonForecast {
                    unit: UnitId(1),
                    owner: PlayerId(2),
                    kind: UnitKind::Spearman,
                    hp: 50,
                    shielded: false,
                }),
                ..base_f.clone()
            },
            true,
            "Walls"
        ),
        "Destroys the garrison"
    );
    assert_eq!(
        strike_outcome(
            &BattleForecast {
                walls: Some(WallsForecast {
                    tier: 1,
                    covered: 0,
                    percent: 100,
                    built_in: false,
                    hp: 100,
                    max_hp: 100,
                    expected_damage: 20,
                    break_chance: 0,
                }),
                ..base_f.clone()
            },
            true,
            "Alpine Redoubt"
        ),
        "−20 Alpine Redoubt · −15 city health"
    );
    assert_eq!(
        strike_outcome(
            &BattleForecast {
                bombard: Some(BombardForecast {
                    camp: true,
                    population: 0,
                    population_lost: 0,
                }),
                ..base_f.clone()
            },
            false,
            "Walls"
        ),
        "Destroys the camp (no Gold)"
    );
    assert_eq!(
        strike_outcome(
            &BattleForecast {
                spill: Some(BombardForecast {
                    camp: false,
                    population: 3,
                    population_lost: 1,
                }),
                ..base_f
            },
            true,
            "Walls"
        ),
        "Destroys the garrison · −1 population"
    );
}

/// A freed city at 1 population can hold a guard of a third empire. The city is no target, but its guard is one while it
/// is at War with you (core `bombard::garrisoned`).
#[test]
fn a_third_empires_guard_in_a_city_at_one_population_is_its_own_target() {
    for state in [RelationState::War, RelationState::Peace] {
        let mut s = game_sized(
            22,
            20,
            &[0, 1, 2],
            &[Faction::Switzerland, Faction::India, Faction::Athens],
            RelationState::War,
        );
        let home = hex(10, 10);
        let bern = spawn_city(&mut s, 0, "Bern", home);
        let bomber = spawn_aircraft(&mut s, bern, UnitKind::Bomber);
        let at = hex(13, 10);
        let surat = spawn_city(&mut s, 1, "Surat", at);
        let c = s.cities.get_mut(&surat).unwrap();
        (c.hp, c.population) = (0, 1);
        spawn_unit(&mut s, 2, UnitKind::Rifleman, at);
        spawn_unit(&mut s, 0, UnitKind::Scout, hex(13, 9));
        let mut v = view_of(s, 0);
        v.diplomacy.relations = vec![rel(0, 1, RelationState::War, 1), rel(0, 2, state, 1)];
        let (hostile, peaceful) = spots_in(&v, home, Some(8), &[]);
        let at_war = state == RelationState::War;
        let (listed, empty) = if at_war {
            (&hostile, &peaceful)
        } else {
            (&peaceful, &hostile)
        };
        assert!(empty.is_empty(), "{state:?}");
        assert_eq!(listed.len(), 1, "{state:?}");
        assert_eq!(listed[0].name, "Rifleman · Athens");
        assert_eq!(
            (listed[0].at, listed[0].owner, listed[0].city),
            (at, PlayerId(2), false)
        );
        let plane = air_state(
            &v,
            city_view(&v, bern),
            aircraft_view(&v, bomber),
            &[],
            false,
        );
        if at_war {
            assert_eq!(plane, AirState::Ready { targets: 1 });
        } else {
            assert!(matches!(plane, AirState::Idle { targets: 0, .. }));
        }
        // With that guard inside, no card calls the city undefended.
        let words = |v: &PlayerView| legatum_client::look::city_words(v, &[], None)[0].exposed;
        assert_eq!(words(&v), None, "{state:?}");
        v.units.retain(|u| u.pos != at);
        assert!(words(&v).is_some_and(|line| line.starts_with("Undefended")));
    }
}
