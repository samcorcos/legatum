//! Early warning from sentries, the value of a fresh sighting, and composition counters.

use crate::Brain;
use crate::fixture::{ENEMY, ME, ViewBuilder};
use legatum_core::diplomacy::{DiplomaticAction, Relation, RelationState};
use legatum_core::{AiDifficulty, Hex, Order, PlayerView, TeamId, UnitId, UnitKind};

fn approach() -> PlayerView {
    let mut view = ViewBuilder::new(32, 16)
        .city(1, ME, Hex::new(6, 6), 3)
        .city(2, ENEMY, Hex::new(12, 6), 3)
        .unit(1, ME, UnitKind::Scout, Hex::new(9, 6))
        .unit(2, ME, UnitKind::Spearman, Hex::new(5, 6))
        .terrain(Hex::new(11, 6), legatum_core::Terrain::Hills)
        .build();
    view.players[ME.0 as usize].cities = 1;
    view.players[ENEMY.0 as usize].faction = legatum_core::Faction::Sparta;
    view.players[ENEMY.0 as usize].cities = 1;
    crate::fixture::set_armies(&mut view, &[(ME, 20), (ENEMY, 200)]);
    view.diplomacy.legacy = false;
    view.diplomacy.met.push(TeamId(2));
    view.diplomacy.relations.push(Relation {
        a: TeamId(0),
        b: TeamId(2),
        state: RelationState::Peace,
        effective_turn: 1,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: None,
        declarers: vec![],
    });
    view.diplomacy.actions.push(DiplomaticAction {
        new_wars: vec![],
        calls: vec![],
        also_agree: vec![],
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
    view
}

#[test]
fn held_shot_stepin_keeps_a_doomed_unit_out_of_its_fallen_city() {
    let mut view = ViewBuilder::new(32, 16)
        .city(1, ME, Hex::new(6, 6), 3)
        .unit(1, ME, UnitKind::Horseman, Hex::new(7, 6))
        .unit(2, ENEMY, UnitKind::Archer, Hex::new(8, 6))
        .unit(3, ENEMY, UnitKind::Archer, Hex::new(8, 7))
        .unit(4, ENEMY, UnitKind::Archer, Hex::new(8, 5))
        .unit(5, ENEMY, UnitKind::Horseman, Hex::new(9, 6))
        .unit(6, ENEMY, UnitKind::Horseman, Hex::new(9, 7))
        .build();
    view.cities.iter_mut().find(|c| c.id.0 == 1).unwrap().hp = 0;
    let city = view.cities.iter().find(|c| c.id.0 == 1).unwrap().clone();
    let u = view.units.iter().find(|u| u.id == UnitId(1)).unwrap();
    let mut p = crate::fixture::planner(&view, 7);
    p.difficulty = AiDifficulty::Normal;
    assert!(
        !p.can_defend_at(u, city.pos),
        "the fixture must be a death trap"
    );
    assert!(!p.may_close_into(u, &city, city.pos));
    assert!(
        p.may_close_into(u, &city, Hex::new(7, 6)),
        "other tiles stay open"
    );
    let mut standing = city.clone();
    standing.hp = 50;
    assert!(
        p.may_close_into(u, &standing, standing.pos),
        "a city with HP left still accepts relief"
    );
}

/// `approach()` with the land beyond column 16 unexplored and every explored tile more than
/// one hex from home turned to Desert (the sentry hill stays), so no good city site is known.
fn approach_without_sites() -> PlayerView {
    let mut view = ViewBuilder { view: approach() }
        .unexplored_from_col(16)
        .build();
    let home = Hex::new(6, 6);
    for i in 0..view.tiles.len() {
        let h = Hex::from_offset(i as i32 % view.width, i as i32 / view.width);
        let t = &mut view.tiles[i];
        if t.explored && h.distance(home) > 1 && h != Hex::new(11, 6) {
            t.terrain = Some(legatum_core::Terrain::Desert);
        }
    }
    view
}

/// Mongols 8.9.73.1 review: the Swiss sent their only Scout to stand by his capital on T7 and
/// kept it there to T63; nobody else explored, no city site was ever seen and no Settler was
/// ever trained. A small empire that knows no good site sends its Scout to the frontier first;
/// once a site is known, the sentry goes back on duty.
#[test]
fn a_scout_explores_for_sites_before_standing_sentry() {
    let barren = approach_without_sites();
    let fertile = ViewBuilder { view: approach() }
        .unexplored_from_col(16)
        .build();
    let scout_move = |view: &PlayerView| {
        let mut b = crate::fixture::brain(view, 7, AiDifficulty::Normal);
        b.plan(view).into_iter().find_map(|o| match o {
            Order::MoveUnit {
                unit: UnitId(1),
                to,
            } => Some(to),
            _ => None,
        })
    };
    let mut p = crate::fixture::planner(&barren, 7);
    p.difficulty = AiDifficulty::Normal;
    assert_eq!(
        p.count_good_sites(1),
        0,
        "the fixture must know no good site"
    );
    let post = scout_move(&fertile).expect("with good sites known the Scout takes a sentry post");
    let explore = scout_move(&barren).expect("with no known site the Scout explores");
    assert_ne!(explore, post, "the Scout should not take the sentry post");
}

fn passive_sentry_recon_view() -> PlayerView {
    let mut view = ViewBuilder::new(28, 16)
        .unexplored_from_col(18)
        .city(1, ME, Hex::new(4, 4), 4)
        .city(2, ME, Hex::new(4, 10), 4)
        .city(3, ME, Hex::new(8, 4), 4)
        .city(4, ME, Hex::new(8, 10), 4)
        .city(5, ENEMY, Hex::new(12, 6), 3)
        .unit(1, ME, UnitKind::Scout, Hex::new(10, 6))
        .build();
    let rival2 = legatum_core::PlayerId(3);
    view.players[ME.0 as usize].cities = 4;
    view.players[ENEMY.0 as usize].faction = legatum_core::Faction::Sparta;
    view.players[ENEMY.0 as usize].cities = 1;
    view.players[rival2.0 as usize].faction = legatum_core::Faction::Egypt;
    view.players[rival2.0 as usize].cities = 3;
    crate::fixture::set_armies(&mut view, &[(ME, 400), (ENEMY, 100), (rival2, 50)]);
    view.diplomacy.legacy = false;
    view.diplomacy.met.push(TeamId(2));
    view.diplomacy.met.push(TeamId(3));
    view.diplomacy.relations.push(Relation {
        a: TeamId(0),
        b: TeamId(2),
        state: RelationState::Peace,
        effective_turn: 1,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: None,
        declarers: vec![],
    });
    view.diplomacy.relations.push(Relation {
        a: TeamId(0),
        b: TeamId(3),
        state: RelationState::Peace,
        effective_turn: 1,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: None,
        declarers: vec![],
    });
    view
}

fn plan_recon_scout(v: &PlayerView) -> Order {
    let mut b = crate::fixture::brain(v, 7, AiDifficulty::Normal);
    b.decisions.sentry = 1;
    b.plan(v)
        .into_iter()
        .find(|o| {
            matches!(
                o,
                Order::MoveUnit {
                    unit: UnitId(1),
                    ..
                } | Order::SkipUnit { unit: UnitId(1) }
            )
        })
        .expect("Scout must receive an order")
}

/// Issue #524: a Normal empire's passive sentry holds its post next to a peaceful
/// `aggressive_neighbor` even while another rival still has unknown city locations.
#[test]
fn passive_sentry_holds_its_post_while_rival_cities_are_unknown() {
    let view = passive_sentry_recon_view();
    assert_eq!(
        plan_recon_scout(&view),
        Order::SkipUnit { unit: UnitId(1) },
        "passive sentry holds its post"
    );
}

// Seed 7102: the two grassland tiles north of Trebizond are in sight range,
// but the hills between them and the city block both lines of sight.
fn trebizond_order(kind: UnitKind, start: Hex, hills: bool, west_open: bool) -> Option<Hex> {
    use legatum_core::{CityId, Faction, Terrain};
    let city = Hex::new(15, 13);
    let mut b = ViewBuilder::new(48, 32)
        .faction(Faction::Russia)
        .city(1, ME, Hex::new(13, 8), 3)
        .city(2, ME, Hex::new(18, 7), 3)
        .city(3, ENEMY, city, 3)
        .unit(1, ME, kind, start);
    for h in city.ring(2) {
        if h != Hex::new(16, 11) && h != Hex::new(17, 11) {
            b = b.terrain(h, Terrain::Mountains);
        }
    }
    if west_open {
        b = b.terrain(Hex::new(14, 12), Terrain::Hills);
    }
    if hills {
        b = b
            .terrain(Hex::new(15, 12), Terrain::Hills)
            .terrain(Hex::new(16, 12), Terrain::Hills);
    }
    let mut v = b.build();
    v.diplomacy = approach().diplomacy;
    v.cities[2].visible = false;
    let i = v.index(city).unwrap();
    v.tiles[i].visible = false;
    v.turn = 150;
    let mut p = crate::fixture::planner(&v, 7102);
    p.difficulty = AiDifficulty::Normal;
    p.decisions.conquest_enabled = 1;
    p.decisions.stale_intel = 5;
    p.campaigns.city_seen.insert(CityId(3), 100);
    assert_eq!(p.choose_conquest_city(false), Some(CityId(3)));
    p.refresh_stale_nominee();
    match p.orders.as_slice() {
        [
            Order::MoveUnit {
                unit: UnitId(1),
                to,
            },
        ] => Some(*to),
        [] => None,
        orders => panic!("unexpected orders {orders:?}"),
    }
}

#[test]
fn horseman_refreshes_from_a_tile_with_sight() {
    assert_eq!(
        trebizond_order(UnitKind::Horseman, Hex::new(17, 11), true, true),
        Some(Hex::new(14, 12))
    );
}

#[test]
fn scout_refreshes_from_a_tile_with_sight() {
    assert_eq!(
        trebizond_order(UnitKind::Scout, Hex::new(16, 11), true, true),
        Some(Hex::new(14, 12))
    );
}

#[test]
fn no_sighting_post_leaves_the_scout_free_for_other_work() {
    assert_eq!(
        trebizond_order(UnitKind::Scout, Hex::new(16, 11), true, false),
        None
    );
}

#[test]
fn open_ground_keeps_the_nearest_sighting_post() {
    assert_eq!(
        trebizond_order(UnitKind::Horseman, Hex::new(18, 11), false, true),
        Some(Hex::new(17, 11))
    );
}
