//! A friend's soldier guarding a freed city (#4138) defends it like the owner's own soldier
//! against anyone it is at War with, and steps aside for everyone else. The AI's estimates must
//! give both the same answer (#4387).
use crate::fixture::{ENEMY, MATE, ME, ViewBuilder, planner};
use crate::purchase_defense::{city_attacks, city_risk_with, purchased_defender};
use legatum_core::diplomacy::{DiplomacyState, RelationState};
use legatum_core::view::UnitView;
use legatum_core::{Faction, Hex, PlayerId, PlayerView, TeamId, Terrain, UnitKind};

const ALLY: PlayerId = PlayerId(3);
const CITY: Hex = Hex::new(8, 8);

/// Treaties between the three teams: those listed, and War everywhere else.
fn treaties(v: &mut PlayerView, listed: &[(PlayerId, PlayerId, RelationState)]) {
    let mut d = DiplomacyState::new(v.players.iter().map(|p| p.team));
    for r in &mut d.relations {
        r.state = listed
            .iter()
            .map(|&(a, b, state)| (v.team_of(a), v.team_of(b), state))
            .find(|&(a, b, _)| (r.a, r.b) == (a, b) || (r.a, r.b) == (b, a))
            .map_or(RelationState::War, |(_, _, state)| state);
    }
    v.diplomacy.legacy = false;
    v.diplomacy.relations = d.relations;
}

/// Our city with a guard of `owner` in it (if any) and the attackers beside it. We and `ALLY`
/// are Allied; the guard's empire stands to the attackers' as `ally_and_enemy`.
fn attacked(
    city_hp: i32,
    guard: Option<(PlayerId, UnitKind, i32)>,
    attackers: &[UnitKind],
    ally_and_enemy: RelationState,
) -> PlayerView {
    let mut b = ViewBuilder::new(24, 18).city(1, ME, CITY, 3);
    if let Some((owner, kind, hp)) = guard {
        b = b.unit_hp(10, owner, kind, CITY, hp);
    }
    for (i, kind) in attackers.iter().enumerate() {
        b = b.unit(50 + i as u32, ENEMY, *kind, CITY.neighbor(i));
    }
    let mut v = b.build();
    v.cities[0].hp = city_hp;
    treaties(
        &mut v,
        &[
            (ME, ALLY, RelationState::Alliance),
            (ALLY, ENEMY, ally_and_enemy),
        ],
    );
    v
}

/// The whole forecast as text, so every field is compared.
fn risk(v: &PlayerView, defender: Option<UnitView>) -> String {
    let attacks = city_attacks(v, &v.cities[0], &|_, _| true);
    assert!(!attacks.is_empty());
    format!("{:?}", city_risk_with(v, &v.cities[0], defender, &attacks))
}

#[test]
fn a_city_holds_behind_an_allys_guard_as_behind_its_own() {
    use UnitKind::*;
    let pikes = &[Pikeman, Pikeman];
    let own = attacked(0, Some((ME, Spearman, 100)), pikes, RelationState::War);
    assert!(risk(&own, None).contains("falls: false"));
    let empty = attacked(0, None, pikes, RelationState::War);
    assert!(risk(&empty, None).contains("falls: true"));
    for city_hp in [0, 1, 60, 200] {
        for kind in [Spearman, Archer] {
            for hp in [1, 40, 100] {
                for attackers in [
                    &pikes[..],
                    &[Archer, Archer, Horseman],
                    &[Horseman, Spearman, Pikeman],
                ] {
                    let view = |owner| {
                        attacked(
                            city_hp,
                            Some((owner, kind, hp)),
                            attackers,
                            RelationState::War,
                        )
                    };
                    let (own, ally) = (view(ME), view(ALLY));
                    let case = format!("city {city_hp}, {kind:?} {hp}, {attackers:?}");
                    assert_eq!(risk(&ally, None), risk(&own, None), "{case}");
                    // A defender bought or sent in takes the place of whoever is there.
                    let bought = |v: &PlayerView| {
                        Some(purchased_defender(v, &v.cities[0], UnitKind::Spearman))
                    };
                    assert_eq!(
                        risk(&ally, bought(&ally)),
                        risk(&own, bought(&own)),
                        "{case}, relieved"
                    );
                }
            }
        }
    }
}

#[test]
fn a_guard_the_attacker_may_not_fight_leaves_the_city_empty() {
    use UnitKind::*;
    for city_hp in [0, 40, 200] {
        for attackers in [&[Pikeman, Pikeman][..], &[Archer, Horseman]] {
            for kind in [Spearman, Archer] {
                let guard = Some((ALLY, kind, 100));
                let peace = attacked(city_hp, guard, attackers, RelationState::Peace);
                let empty = attacked(city_hp, None, attackers, RelationState::Peace);
                assert_eq!(
                    risk(&peace, None),
                    risk(&empty, None),
                    "{city_hp} {attackers:?}"
                );
            }
        }
    }
    // Barbarians never fight the Celts, so a Celtic guard steps aside for them too.
    for (faction, falls) in [(Faction::Celts, true), (Faction::Switzerland, false)] {
        let guard = Some((ALLY, Spearman, 100));
        let mut v = attacked(0, guard, &[Pikeman], RelationState::War);
        v.players[3].faction = faction;
        v.units[1].owner = PlayerId::BARBARIAN;
        assert!(
            risk(&v, None).contains(&format!("falls: {falls}")),
            "{faction:?}"
        );
    }
}

/// Our fallen city, `ALLY`'s Spearman in it, an enemy Pikeman (id 51) beside it, and an attacker
/// of `MATE`, moved to a team of its own at Peace with `ALLY` only.
fn mixed(other: u32, kind: UnitKind, at: Hex) -> PlayerView {
    let mut v = ViewBuilder::new(24, 18)
        .city(1, ME, CITY, 3)
        .unit(10, ALLY, UnitKind::Spearman, CITY)
        .unit(51, ENEMY, UnitKind::Pikeman, CITY.neighbor(0))
        .unit(other, MATE, kind, at)
        .build();
    v.cities[0].hp = 0;
    v.players[MATE.0 as usize].team = TeamId(1);
    treaties(
        &mut v,
        &[
            (ME, ALLY, RelationState::Alliance),
            (ALLY, MATE, RelationState::Peace),
        ],
    );
    v
}

#[test]
fn a_guard_leaves_before_the_fight_whatever_order_the_attackers_come_in() {
    for other in [50, 52] {
        let mut v = mixed(other, UnitKind::Pikeman, CITY.neighbor(3));
        // Weak enough for the enemy to kill, had it stayed.
        v.units.iter_mut().find(|u| u.id.0 == 10).unwrap().hp = 1;
        let r = risk(&v, None);
        assert!(
            r.contains("falls: true") && r.contains("garrison_lost: false"),
            "{other}: {r}"
        );
    }
}

#[test]
fn a_blocked_shot_does_not_move_the_guard() {
    let from = Hex::new(CITY.q + 2, CITY.r);
    let open = mixed(50, UnitKind::Archer, from);
    assert!(
        risk(&open, None).contains("falls: true"),
        "a legal shot moves it out"
    );
    let mut blocked = open;
    let ridge = blocked.index(Hex::new(CITY.q + 1, CITY.r)).unwrap();
    blocked.tiles[ridge].terrain = Some(Terrain::Mountains);
    // The Pikeman stands elsewhere, so only the Archer's line is in question.
    blocked.units.iter_mut().find(|u| u.id.0 == 51).unwrap().pos = CITY.neighbor(3);
    let r = risk(&blocked, None);
    assert!(r.contains("falls: false"), "{r}");
}

#[test]
fn a_rivals_city_is_no_softer_for_being_held_by_its_ally() {
    let held = |guard: Option<PlayerId>, state| {
        let mut b = ViewBuilder::new(24, 18)
            .city(1, ME, Hex::new(3, 8), 3)
            .city(2, ENEMY, CITY, 3);
        if let Some(owner) = guard {
            b = b.unit(10, owner, UnitKind::Spearman, CITY);
        }
        let mut v = b.build();
        treaties(&mut v, &[(ME, ALLY, state)]);
        let mut rivals = crate::opponents::OpponentAssessments::default();
        rivals.update(&v);
        (
            planner(&v, 7).public_softness(&v.cities[1]),
            rivals.rivals[&ENEMY].cities[0].garrison_strength,
        )
    };
    let own = held(Some(ENEMY), RelationState::War);
    let empty = held(None, RelationState::War);
    assert_ne!(own, empty);
    assert_eq!(held(Some(ALLY), RelationState::War), own);
    assert_eq!(held(Some(ALLY), RelationState::Peace), empty);
}
