//! An empire's orders can only move its own units, run its own cities and spend its own Gold.
//! Every order that names another empire's unit or city, or asks for another empire's Gold, must
//! leave the turn exactly as if it had not been sent: for a rival and for a teammate alike. The
//! online host trusts this, since a guest's orders reach `resolve_turn` even when validation
//! refused them.
use super::test_support::*;
use super::*;
use crate::orders::Action;
use crate::types::*;

fn foreign_orders(s: &GameState, victim: PlayerId) -> Vec<Order> {
    let mut os = Vec::new();
    let target = hex(5, 5);
    for u in s.units.values().filter(|u| u.owner == victim) {
        let unit = u.id;
        os.extend([
            Order::MoveUnit { unit, to: target },
            Order::MoveUnitPath {
                unit,
                to: u.pos.neighbors()[0],
                path: vec![u.pos.neighbors()[0]],
                stop_on_block: false,
            },
            Order::SleepUnit {
                unit,
                until_healed: false,
            },
            Order::SkipUnit { unit },
            Order::FoundCity { unit },
            Order::DisbandUnit { unit },
            Order::RangedAttack { unit, target },
            Order::UpgradeUnit { unit },
            Order::UpgradeSiege { unit },
            Order::RemoveSiege { unit },
            Order::PromoteUnit {
                unit,
                perk: VeteranPerk::Bulwark,
            },
            Order::RenameUnit {
                unit,
                name: "Hijacked".into(),
            },
            Order::Pillage { unit },
            Order::SetAutomation {
                unit,
                automation: Some(Automation::Explore),
                path: Vec::new(),
                stop_reason: None,
            },
            Order::SetAutoFire {
                unit,
                enabled: true,
                target: None,
            },
            Order::AirStrike {
                plane: unit,
                target,
            },
            Order::AirHeal { plane: unit },
            Order::AirRecon {
                plane: unit,
                target,
            },
            Order::UpgradeAircraft {
                plane: unit,
                to: None,
            },
            Order::Action {
                action: Action::RetireVeteran { unit },
            },
        ]);
    }
    for c in s.cities.values().filter(|c| c.owner == victim) {
        let city = c.id;
        let item = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        os.extend([
            Order::SetProduction { city, item },
            Order::SetProductionQueue {
                city,
                queue: vec![item, item],
            },
            Order::SetCityAutomation {
                city,
                focus: Some(CityBuildFocus::Military),
                picked: None,
            },
            Order::BuyItem { city, item },
            Order::BuyTile {
                city,
                tile: c.pos.neighbors()[0].neighbors()[0],
            },
            Order::Raze { city, razing: true },
        ]);
        for u in s.units.values().filter(|u| u.owner != victim) {
            os.push(Order::Rebase {
                plane: u.id,
                to: city,
            });
        }
    }
    // Gold only ever moves from the giver.
    for amount in [-1_000, -1, 0, i32::MIN] {
        os.push(Order::GiveGold { to: victim, amount });
    }
    os
}

fn assert_no_effect(teams: &[u8]) {
    let mut s = game(teams);
    let (me, victim) = (PlayerId(0), PlayerId(1));
    for p in [me, victim] {
        know_eras_before(&mut s, p, 4);
        s.player_mut(p).gold = 5_000;
    }
    city(&mut s, 0, hex(2, 2), 3);
    let theirs = city(&mut s, 1, hex(8, 6), 3);
    s.cities.get_mut(&theirs).unwrap().is_capital = true;
    for (kind, at) in [
        (UnitKind::Spearman, hex(7, 5)),
        (UnitKind::Archer, hex(8, 7)),
        (UnitKind::Settler, hex(9, 4)),
        (UnitKind::Scout, hex(6, 7)),
        (UnitKind::Fighter, hex(8, 6)),
    ] {
        unit(&mut s, 1, kind, at);
    }
    unit(&mut s, 0, UnitKind::Fighter, hex(2, 2));
    let hostile = foreign_orders(&s, victim);
    assert!(
        hostile.len() > 40,
        "the fixture names the victim's units and city"
    );

    let mut quiet = BTreeMap::new();
    quiet.insert(me, Vec::new());
    quiet.insert(victim, Vec::new());
    let mut attack = quiet.clone();
    attack.insert(me, hostile.clone());
    let (expected, _) = resolve_turn(&s, &quiet);
    let (got, events) = resolve_turn(&s, &attack);
    for (id, u) in &expected.units {
        assert_eq!(
            got.units.get(id),
            Some(u),
            "unit {id:?} changed ({teams:?})"
        );
    }
    assert_eq!(got.units.len(), expected.units.len(), "units ({teams:?})");
    for (id, c) in &expected.cities {
        assert_eq!(
            got.cities.get(id),
            Some(c),
            "city {id:?} changed ({teams:?})"
        );
    }
    assert_eq!(
        got.player(victim).gold,
        expected.player(victim).gold,
        "victim Gold ({teams:?})"
    );
    assert_eq!(
        got.player(me).gold,
        expected.player(me).gold,
        "my Gold ({teams:?})"
    );
    assert_eq!(got.hash(), expected.hash(), "the whole state ({teams:?})");
    assert!(
        events.iter().all(|e| match e {
            Event::OrderFailed { player, .. } => *player == me,
            _ => true,
        }),
        "refusals go to the sender only"
    );
    // Validation refuses each of them too, so the sender's screen says so.
    let errors = validate_orders(&s, me, &hostile);
    let refused: BTreeSet<usize> = errors.iter().map(|e| e.index).collect();
    let missing: Vec<_> = (0..hostile.len())
        .filter(|i| !refused.contains(i))
        .map(|i| &hostile[i])
        .collect();
    assert!(
        missing.is_empty(),
        "validation accepted foreign orders ({teams:?}): {missing:?}"
    );
}

#[test]
fn orders_for_a_rivals_units_and_cities_change_nothing() {
    assert_no_effect(&[0, 1]);
}

#[test]
fn orders_for_a_teammates_units_and_cities_change_nothing() {
    assert_no_effect(&[0, 0]);
}
