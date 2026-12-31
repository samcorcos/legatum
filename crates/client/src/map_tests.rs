//! Air overlays, city guards and the routes available to the player.

use crate::intent::{PointerIntent, TapMode, pointer_intent};
use crate::marks::PendingLine;
use crate::tests::{city, game_with, hex, terrain, unit, unit_view, view_of};
use legatum_core::diplomacy::RelationState;
use legatum_core::view::PlayerView;
use legatum_core::*;

/// Your Bomber in its hangar at (3, 5), another city of yours at (9, 5), an enemy Spearman at War at (5, 5) and one of
/// a team at Peace at (3, 7).
fn airbase() -> (PlayerView, UnitId, CityId, CityId) {
    let mut s = game_with(&[0, 1, 2], &[], RelationState::War);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if r.between(TeamId(0), TeamId(2)) {
            r.state = RelationState::Peace;
        }
    }
    let (home, other) = (city(&mut s, 0, hex(3, 5)), city(&mut s, 0, hex(9, 5)));
    unit(&mut s, 1, UnitKind::Spearman, hex(5, 5));
    unit(&mut s, 2, UnitKind::Spearman, hex(3, 7));
    let plane = s.alloc_unit_id();
    s.aircraft.push(legatum_core::state::Aircraft {
        id: plane,
        kind: UnitKind::Bomber,
        city: home,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    (view_of(s, 0), plane, home, other)
}

#[test]
fn a_base_shows_its_rings_and_the_open_pickers_tiles() {
    use crate::air::{AirPick, air_order_line, air_overlay, recon_targets};
    let (v, plane, home, other) = airbase();
    let base = hex(3, 5);
    // Selected with no picker open: the Bomber's ring, nothing to pick.
    let o = air_overlay(&v, home, None, None, None, &[]).expect("a base with an aircraft");
    assert_eq!(o.center, base);
    assert_eq!(o.rings.len(), 1);
    assert!(!o.rings[0].guard && o.rings[0].label.starts_with("Bomber strikes"));
    assert!(o.candidates.is_empty() && o.pick.is_none());
    // A city with no aircraft shows nothing.
    assert!(air_overlay(&v, other, None, None, None, &[]).is_none());
    let open = |what| air_overlay(&v, home, Some(plane), Some(what), None, &[]).unwrap();
    // A strike offers the enemy at War and the team at Peace (a tap asks about War first).
    let strike = open(AirPick::Strike);
    assert_eq!(strike.pick, Some(AirPick::Strike));
    assert!(strike.candidates.contains(&hex(5, 5)) && strike.candidates.contains(&hex(3, 7)));
    assert!(!strike.candidates.contains(&base));
    // A rebase offers your other city; a recon every tile in reach.
    assert_eq!(open(AirPick::Rebase).candidates, vec![hex(9, 5)]);
    assert_eq!(
        open(AirPick::Recon).candidates,
        recon_targets(&v, base, UnitKind::Bomber)
    );
    // A strike ordered: a line from the base in attack ink.
    let order = Order::AirStrike {
        plane,
        target: hex(5, 5),
    };
    let line = PendingLine {
        from: base,
        to: hex(5, 5),
        attack: true,
    };
    assert_eq!(air_order_line(&v, &order), Some(line));
    let rebase = Order::Rebase { plane, to: other };
    assert_eq!(
        air_order_line(&v, &rebase).map(|l| (l.to, l.attack)),
        Some((hex(9, 5), false))
    );
}

/// The selected aircraft stands on its base as a unit, for the map to paint it there.
#[test]
fn a_selected_aircraft_stands_on_its_base() {
    let (v, plane, _, _) = airbase();
    let a = v.aircraft.iter().find(|a| a.id == plane).unwrap();
    let u = crate::air::aircraft_as_unit(&v, a).expect("its base is in view");
    assert_eq!(
        (u.id, u.kind, u.pos, u.owner),
        (plane, a.kind, hex(3, 5), a.owner)
    );
    assert!(u.military);
}

/// A Pikeman of player 0 faces the city of `owner` that player 2 guards (#4590).
/// `with_guard`: how player 0 stands with player 2. Player 1 is player 0's enemy. The guard's empire is allied
/// with `owner`, never with both sides of a War (`diplomacy::end_warring_alliances`).
fn guarded_city(
    owner: u8,
    with_guard: RelationState,
    far: bool,
) -> (GameState, CityId, UnitId, UnitId) {
    let mut s = game_with(
        &[0, 1, 2],
        &[Faction::Rome, Faction::Switzerland, Faction::Athens],
        RelationState::War,
    );
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if r.between(TeamId(0), TeamId(2)) {
            r.state = with_guard;
        } else if owner == 1 && r.between(TeamId(1), TeamId(2)) {
            r.state = RelationState::Alliance;
        }
    }
    for owner in 0..3 {
        city(&mut s, owner, hex(1 + 4 * i32::from(owner), 1));
    }
    let at = hex(5, 6);
    let town = city(&mut s, owner, at);
    s.cities.get_mut(&town).unwrap().hp = 0;
    let guard = unit(&mut s, 2, UnitKind::Spearman, at);
    let from = if far { hex(5, 9) } else { at.neighbor(0) };
    let mine = unit(&mut s, 0, UnitKind::Pikeman, from);
    legatum_core::visibility::reveal_all_to_team(&mut s, PlayerId(0));
    (s, town, guard, mine)
}

#[test]
fn a_guard_that_gives_way_never_asks_for_war() {
    use RelationState::{Alliance, Peace};
    // Your enemy's city, guarded by an empire you are at Peace with; and your own, guarded by your ally.
    for (owner, relation) in [(1, Peace), (0, Alliance)] {
        for far in [false, true] {
            let case = format!("{owner} {relation:?} {far}");
            let (mut s, town, guard, mine) = guarded_city(owner, relation, far);
            let at = s.cities[&town].pos;
            let me = PlayerId(0);
            let v = player_view(&s, me);
            let intent = pointer_intent(&v, Some(unit_view(&v, mine)), at, TapMode::Move);
            assert!(
                matches!(intent, PointerIntent::Move | PointerIntent::Attack),
                "{case}"
            );
            let route = crate::route::player_route(&v, &[], mine, at);
            assert_eq!(route.risk, None, "{case}");
            let order = Order::MoveUnitPath {
                unit: mine,
                to: at,
                path: route.path.unwrap(),
                stop_on_block: false,
            };
            assert_eq!(
                validate_orders(&s, me, std::slice::from_ref(&order)),
                vec![],
                "{case}"
            );
            // The engine does what the click promised, with no War on the guard's empire.
            let mut orders = std::collections::BTreeMap::from([(me, vec![order])]);
            for _ in 0..4 {
                (s, _) = resolve_turn(&s, &orders);
                orders.clear();
            }
            assert_eq!(
                (s.cities[&town].owner, s.units[&mine].pos),
                (me, at),
                "{case}"
            );
            assert_ne!(s.units[&guard].pos, at, "{case}");
            let relations = &s.diplomacy.as_ref().unwrap().relations;
            let kept = relations.iter().find(|r| r.between(TeamId(0), TeamId(2)));
            assert_eq!(kept.unwrap().state, relation, "{case}");
        }
    }
}

#[test]
fn a_guarded_city_at_peace_still_asks_for_war() {
    // Its guard at Peace with you, or your enemy: a move asks about the city either way.
    for with_guard in [RelationState::Peace, RelationState::War] {
        let (mut s, _, _, mine) = guarded_city(1, with_guard, false);
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(1)) {
                r.state = RelationState::Peace;
            }
        }
        let v = player_view(&s, PlayerId(0));
        let at = hex(5, 6);
        assert_eq!(
            pointer_intent(&v, Some(unit_view(&v, mine)), at, TapMode::Move),
            PointerIntent::Peaceful,
            "{with_guard:?}"
        );
        // A shot at a guard at War, from outside the city's closed land, needs no War on the city.
        let archer = s.units.get_mut(&mine).unwrap();
        archer.kind = UnitKind::Archer;
        archer.pos = archer.pos.neighbor(0);
        let v = player_view(&s, PlayerId(0));
        let shoots = crate::unit_orders::shoots_on_tap(&v, unit_view(&v, mine), at);
        assert_eq!(shoots, with_guard == RelationState::War, "{with_guard:?}");
    }
}

#[test]
fn a_guard_that_cannot_take_the_units_tile_keeps_the_city_out_of_reach() {
    let (mut s, town, _, mine) = guarded_city(0, RelationState::Alliance, false);
    let at = s.cities[&town].pos;
    let reaches = |s: &GameState| {
        let v = player_view(s, PlayerId(0));
        crate::reach::reach_tiles(&v, unit_view(&v, mine), None).contains(&v.index(at).unwrap())
    };
    assert!(reaches(&s));
    let from = s.units[&mine].pos;
    terrain(&mut s, from, Terrain::Mountains);
    assert!(!reaches(&s));
    let order = Order::MoveUnit { unit: mine, to: at };
    let errors = validate_orders(&s, PlayerId(0), &[order]);
    assert!(
        errors[0].message.contains("can't change places"),
        "{errors:?}"
    );
}
