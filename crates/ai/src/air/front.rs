//! Where enemy aircraft are known to be, and the own cities a Fighter guard should stand in.
//!
//! Rival hangars are hidden, so the evidence is what this empire has seen: an aircraft in a
//! hangar in sight, or one named in a battle report (`PlayerView::air_sightings`,
//! `air_contacts`). A rival with that evidence is a threat while we are at War with it, or,
//! with no such war, while one of its known cities stands within Bomber reach of one of ours.
use legatum_core::view::CityView;
use legatum_core::{CityId, PlayerId, PlayerView, TechId, UnitKind, data, eras};
use std::collections::BTreeSet;

/// A battle report older than this no longer counts as evidence of aircraft.
const EVIDENCE_TURNS: u32 = 40;

pub(crate) struct Front {
    /// Own cities a guard may stand in, the one nearest the threat first: each is within a
    /// Fighter's guard radius of an own city the threat can strike.
    pub bases: Vec<CityId>,
}

/// How far `rival`'s strike aircraft reach from a city, from what is public or was seen.
fn reach(view: &PlayerView, rival: PlayerId) -> i32 {
    let era = view.era_of(rival);
    let seen = |kind: UnitKind| {
        view.air_sightings
            .iter()
            .any(|a| a.owner == rival && a.kind == kind)
            || view
                .air_contacts
                .iter()
                .any(|a| a.owner == rival && a.kind == Some(kind))
    };
    if era >= eras::LAST_ERA || seen(UnitKind::StealthBomber) {
        data::STEALTH_BOMBER_RANGE
    } else if era >= data::era_index(TechId::JetEngines) - 1 || seen(UnitKind::JetBomber) {
        data::JET_BOMBER_RANGE
    } else {
        data::BOMBER_RANGE
    }
}

fn hostile(view: &PlayerView, p: PlayerId) -> bool {
    !p.is_barbarian() && !view.same_team(view.me, p) && !view.allied(view.me, p)
}

/// The rivals known to base aircraft that threaten us (see the module comment). With
/// `by_era` (`air_front_era`) a rival whose public era is Flight's (2) or Air Power's (1) or
/// later counts as basing aircraft without having been seen to.
fn threats(view: &PlayerView, by_era: u8) -> Vec<PlayerId> {
    let mut seen: BTreeSet<PlayerId> = view.air_sightings.iter().map(|a| a.owner).collect();
    seen.extend(
        view.air_contacts
            .iter()
            .filter(|a| a.turn + EVIDENCE_TURNS >= view.turn)
            .map(|a| a.owner),
    );
    if by_era != 0 {
        // Level 2: from Flight's era on, so Biplanes are there to upgrade when Air Power lands.
        let air_power = eras::era_of_tech(if by_era >= 2 {
            TechId::Flight
        } else {
            TechId::AirPower
        });
        seen.extend(
            view.players
                .iter()
                .filter(|p| p.alive && view.era_of(p.id) >= air_power)
                .map(|p| p.id),
        );
    }
    seen.retain(|p| hostile(view, *p));
    let at_war: Vec<PlayerId> = seen
        .iter()
        .copied()
        .filter(|p| view.at_war(view.me, *p))
        .collect();
    if !at_war.is_empty() {
        return at_war;
    }
    seen.into_iter()
        .filter(|p| {
            let reach = reach(view, *p);
            view.cities.iter().filter(|c| c.owner == *p).any(|c| {
                view.cities
                    .iter()
                    .any(|own| own.owner == view.me && own.pos.distance(c.pos) <= reach)
            })
        })
        .collect()
}

/// A city an enemy ground unit stands beside: a guard based there is lost with it.
fn about_to_fall(view: &PlayerView, city: &CityView) -> bool {
    view.units.iter().any(|u| {
        u.military
            && view.at_war(view.me, u.owner)
            && u.pos.distance(city.pos) <= 1
            && data::unit_class(u.kind) != Some(legatum_core::UnitClass::Air)
            && data::unit_stats(u.kind).ranged == 0
    })
}

/// The guard front, or none without evidence of threatening aircraft.
pub(crate) fn front(view: &PlayerView, by_era: u8) -> Option<Front> {
    let threats = threats(view, by_era);
    if threats.is_empty() {
        return None;
    }
    // Distance from a tile to the nearest known city of a threat, and whether it is in reach.
    let near = |pos: legatum_core::Hex| {
        view.cities
            .iter()
            .filter(|c| threats.contains(&c.owner))
            .map(|c| {
                (
                    c.pos.distance(pos),
                    c.pos.distance(pos) <= reach(view, c.owner),
                )
            })
            .min()
    };
    let own: Vec<&CityView> = view.cities.iter().filter(|c| c.owner == view.me).collect();
    let struck: Vec<legatum_core::Hex> = own
        .iter()
        .filter(|c| near(c.pos).is_some_and(|(_, in_reach)| in_reach))
        .map(|c| c.pos)
        .collect();
    let mut bases: Vec<(i32, CityId)> = own
        .iter()
        .filter(|c| {
            struck
                .iter()
                .any(|t| t.distance(c.pos) <= data::fighter_guard_radius(UnitKind::Fighter))
        })
        .filter(|c| super::can_base_incoming(view, c))
        .filter(|c| !about_to_fall(view, c))
        .filter_map(|c| Some((near(c.pos)?.0, c.id)))
        .collect();
    bases.sort();
    (!bases.is_empty()).then(|| Front {
        bases: bases.into_iter().map(|b| b.1).collect(),
    })
}

/// Prefer the longer guard radius of Fighters to the Biplane on the front.
pub(crate) fn is_guard(kind: UnitKind) -> bool {
    data::is_fighter(kind) && kind != UnitKind::Biplane
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::air::{AirMemory, FrontPolicy, air_orders_with_offense};
    use crate::fixture::{ME, ViewBuilder, off};
    use legatum_core::view::AirSighting;
    use legatum_core::{Faction, Order, UnitId};

    const RIVAL: PlayerId = PlayerId(2);

    /// Two own cities, the second nearer the rival's, which is in Bomber reach of it only.
    fn builder() -> ViewBuilder {
        ViewBuilder::new(40, 16)
            .faction(Faction::India)
            .city(1, ME, off(4, 8), 3)
            .city(2, ME, off(14, 8), 3)
            .city(3, RIVAL, off(20, 8), 3)
    }

    fn seen_bomber(view: &mut PlayerView) {
        view.air_sightings.push(AirSighting {
            owner: RIVAL,
            kind: UnitKind::Bomber,
            city: CityId(3),
        });
    }

    fn orders(view: &PlayerView, policy: FrontPolicy) -> Vec<Order> {
        air_orders_with_offense(view, true, true, &[], 100, true, true, false, policy)
    }

    #[test]
    fn the_front_needs_evidence_of_aircraft_and_ranks_the_nearest_base_first() {
        let mut view = builder().build();
        assert!(front(&view, 0).is_none(), "nothing seen: no front");
        seen_bomber(&mut view);
        let bases = front(&view, 0).expect("a Bomber was seen").bases;
        assert_eq!(bases.first(), Some(&CityId(2)));
        assert!(
            !bases.contains(&CityId(1)),
            "a city no Fighter could guard the struck one from is no base"
        );
    }

    #[test]
    fn with_air_front_era_a_rival_in_air_powers_era_counts_unseen() {
        let view = builder()
            .era_of(2, data::era_index(TechId::AirPower))
            .build();
        assert!(front(&view, 0).is_none());
        assert!(front(&view, 1).is_some());
        let early = builder()
            .era_of(2, data::era_index(TechId::AirPower) - 1)
            .build();
        assert!(front(&early, 1).is_none());
    }

    #[test]
    fn air_front_rebase_moves_a_fighter_from_the_rear_to_the_front_base() {
        let mut view = builder().aircraft(30, UnitKind::Fighter, 1).build();
        seen_bomber(&mut view);
        let rebase = Order::Rebase {
            plane: UnitId(30),
            to: CityId(2),
        };
        let on = FrontPolicy {
            rebase: true,
            ..Default::default()
        };
        assert!(orders(&view, on).contains(&rebase));
        assert!(!orders(&view, FrontPolicy::default()).contains(&rebase));
    }

    #[test]
    fn air_front_hold_keeps_a_fighter_on_guard_but_level_two_strikes_a_besieger() {
        let build = |spearman_x: i32| {
            let mut view = builder()
                .aircraft(30, UnitKind::Fighter, 2)
                .unit(9, RIVAL, UnitKind::Spearman, off(spearman_x, 8))
                .build();
            seen_bomber(&mut view);
            view
        };
        let struck = |view: &PlayerView, hold: u8| {
            orders(
                view,
                FrontPolicy {
                    hold,
                    ..Default::default()
                },
            )
            .iter()
            .any(|o| matches!(o, Order::AirStrike { .. }))
        };
        let beside = build(16);
        let afield = build(17);
        assert!(struck(&afield, 0), "without the gene the Fighter strikes");
        assert!(!struck(&beside, 1) && !struck(&afield, 1));
        assert!(
            struck(&beside, 2),
            "an enemy two tiles from our city is struck"
        );
        assert!(!struck(&afield, 2), "one further out is left alone");
    }

    #[test]
    fn only_a_ready_escort_in_range_opens_a_remembered_target() {
        let target = off(19, 8);
        let mut view = ViewBuilder::new(40, 16)
            .faction(Faction::India)
            .city(1, ME, off(4, 8), 3)
            .city(2, ME, off(14, 8), 3)
            .city(3, RIVAL, target, 3)
            .aircraft(30, UnitKind::Fighter, 2)
            .aircraft(31, UnitKind::Bomber, 2)
            .build();
        let plan = |v: &legatum_core::view::PlayerView, existing: &[Order]| {
            air_orders_with_offense(
                v,
                true,
                true,
                existing,
                100,
                true,
                true,
                false,
                FrontPolicy {
                    avoid: vec![target],
                    ..Default::default()
                },
            )
        };
        let strike = Order::AirStrike {
            plane: UnitId(31),
            target,
        };
        let rest = Order::AirHeal { plane: UnitId(30) };
        assert_eq!(plan(&view, &[]), vec![strike.clone()]);
        assert!(plan(&view, std::slice::from_ref(&rest)).is_empty());
        view.aircraft[0].hp = 50;
        assert_eq!(plan(&view, &[]), vec![rest]);
        view.aircraft[0].hp = 100;
        view.aircraft[0].city = CityId(1);
        assert!(!plan(&view, &[]).contains(&strike));
        view.aircraft[0].city = CityId(2);
        view.cities
            .iter_mut()
            .find(|c| c.id == CityId(3))
            .unwrap()
            .visible = false;
        assert!(!plan(&view, &[]).contains(&strike));
    }

    #[test]
    fn a_fighter_escorts_instead_of_striking_elsewhere_regardless_of_id() {
        for id in [29, 31] {
            let target = off(18, 8);
            let mut view = ViewBuilder::new(40, 16)
                .faction(Faction::India)
                .city(1, ME, off(22, 8), 3)
                .city(2, ME, off(14, 8), 3)
                .city(3, RIVAL, target, 3)
                .aircraft(id, UnitKind::Fighter, 2)
                .aircraft(30, UnitKind::Bomber, 1)
                .unit(9, RIVAL, UnitKind::Spearman, off(12, 8))
                .build();
            let policy = FrontPolicy {
                avoid: vec![target],
                ..Default::default()
            };
            let planned = orders(&view, policy.clone());
            assert_eq!(
                planned,
                vec![Order::AirStrike {
                    plane: UnitId(30),
                    target
                }]
            );
            // With a battery stopping the only Bomber, the Fighter can hit the besieger.
            view.cities
                .iter_mut()
                .find(|c| c.id == CityId(3))
                .unwrap()
                .has_air_defence = true;
            assert!(orders(&view, policy).contains(&Order::AirStrike {
                plane: UnitId(id),
                target: off(12, 8),
            }));
        }
    }

    #[test]
    fn a_strike_that_comes_back_damaged_marks_its_target_as_covered() {
        let target = off(20, 8);
        let view = builder().aircraft(30, UnitKind::Bomber, 2).build();
        let mut memory = AirMemory::default();
        memory.record(
            &view,
            &[Order::AirStrike {
                plane: UnitId(30),
                target,
            }],
        );
        let mut next = view.clone();
        next.turn += 1;
        let mut unhurt = memory.clone();
        unhurt.observe(&next);
        assert!(unhurt.covered(next.turn, 12).is_empty());
        next.aircraft[0].hp = 12;
        memory.observe(&next);
        assert_eq!(memory.covered(next.turn, 12), vec![target]);
        assert!(
            memory.covered(next.turn + 13, 12).is_empty(),
            "the memory fades"
        );
        // The Bomber now leaves that city and everything a Fighter there could guard alone.
        let avoid = FrontPolicy {
            avoid: memory.covered(next.turn, 12),
            ..Default::default()
        };
        next.aircraft[0].hp = 100;
        let strikes = |policy: FrontPolicy| {
            orders(&next, policy)
                .iter()
                .any(|o| matches!(o, Order::AirStrike { .. }))
        };
        assert!(strikes(FrontPolicy::default()));
        assert!(!strikes(avoid));
    }

    #[test]
    fn front_and_front_rebase_skip_occupied_city_until_kept_at_peace() {
        let mut view = builder()
            .aircraft(30, UnitKind::Fighter, 1)
            .aircraft(31, UnitKind::Fighter, 1)
            .build();
        assert!(view.at_war(ME, RIVAL));
        seen_bomber(&mut view);
        view.cities[1].occupied_from = Some(RIVAL);
        view.cities[1].occupation_lock = Some(RIVAL);

        // `front` leaves the occupied city out of guard bases.
        assert!(
            front(&view, 0).is_none(),
            "an occupied front city is not an eligible guard base"
        );
        let on = FrontPolicy {
            rebase: true,
            ..Default::default()
        };
        assert!(
            !orders(&view, on.clone())
                .iter()
                .any(|o| matches!(o, Order::Rebase { to: CityId(2), .. })),
            "neither Fighter may rebase into occupied city 2"
        );

        // `front_rebase` itself refuses an occupied base before reserving a hangar slot.
        let mut direct_orders = Vec::new();
        let mut occupancy = std::collections::BTreeMap::from([(CityId(1), 2usize)]);
        super::super::coverage::front_rebase(
            &view,
            &mut direct_orders,
            &Front {
                bases: vec![CityId(2)],
            },
            &mut occupancy,
            &BTreeSet::new(),
        );
        assert!(direct_orders.is_empty(), "{direct_orders:?}");
        assert_eq!(occupancy.get(&CityId(2)), None);

        // Once kept at Peace, city 2 is ranked first and takes both Fighters.
        view.cities[1].occupied_from = None;
        view.cities[1].occupation_lock = None;
        assert_eq!(
            front(&view, 0).expect("kept front city").bases,
            vec![CityId(2)]
        );
        let after = orders(&view, on);
        assert!(after.contains(&Order::Rebase {
            plane: UnitId(30),
            to: CityId(2),
        }));
        assert!(after.contains(&Order::Rebase {
            plane: UnitId(31),
            to: CityId(2),
        }));
    }
}
