use super::*;
use crate::fixture::{ENEMY, ME, ViewBuilder, off, planner};
use crate::{Brain, ScriptedBrain};
use legatum_core::hire::{HireSite, HireView};
use legatum_core::{Event, Faction, GameSetup, new_game, player_view, resolve_turn};
use std::collections::BTreeMap;

fn offer(unit: UnitKind, gold: i32) -> HireOption {
    HireOption {
        unit,
        gold,
        costs: Vec::new(),
        blocker: None,
        short: false,
    }
}

fn celts(gold: i32, sites: &[Hex]) -> PlayerView {
    let mut v = ViewBuilder::new(30, 24)
        .faction(Faction::Celts)
        .city(1, ME, off(5, 5), 4)
        .city(2, ENEMY, off(24, 12), 4)
        .gold(gold)
        .build();
    let site = |at: &Hex| HireSite {
        at: *at,
        capital: false,
        soldier_at: at.neighbors().first().copied(),
    };
    v.hire = Some(Box::new(HireView {
        sites: sites.iter().map(site).collect(),
        soldiers: vec![offer(UnitKind::Spearman, 40), offer(UnitKind::Archer, 40)],
        next_camp: None,
        upkeep: None,
    }));
    v
}

fn hires(v: &PlayerView) -> (usize, i32, i32) {
    let mut p = planner(v, 7);
    p.hire_soldiers();
    (p.orders.len(), p.gold_left, p.hire_reserve())
}

#[test]
fn it_hires_one_at_each_camp_within_its_gold_and_saves_for_the_next() {
    let (a, b) = (off(5, 7), off(8, 5));
    assert_eq!(hires(&celts(200, &[a])).0, 1);
    assert_eq!(hires(&celts(200, &[a, b])).0, 2);
    assert_eq!(hires(&celts(60, &[a, b])).0, 1, "the Gold pays for one");
    assert_eq!(
        hires(&celts(20, &[a])),
        (0, 20, 40),
        "and waits for the next"
    );
    assert_eq!(
        hires(&celts(20, &[])),
        (0, 20, 0),
        "nowhere to hire, nothing to save for"
    );
}

/// With no army it takes the soldier it can pay for, and doesn't wait for the one it would rather have.
#[test]
fn in_danger_it_hires_the_soldier_it_can_afford() {
    let mut v = celts(100, &[off(5, 7)]);
    let soldiers = &mut v.hire.as_mut().unwrap().soldiers;
    soldiers[0] = offer(UnitKind::Phalangite, 132);
    soldiers[1] = offer(UnitKind::Archer, 80);
    let mut p = planner(&v, 7);
    p.hire_soldiers();
    assert!(
        matches!(
            p.orders[..],
            [Order::HireUnit {
                kind: UnitKind::Archer,
                ..
            }]
        ),
        "{:?}",
        p.orders
    );
}

#[test]
fn it_mixes_mounted_units_into_the_army() {
    let camps = [off(5, 7), off(8, 5), off(3, 5)];
    let mut v = celts(500, &camps);
    (v.hire.as_mut().unwrap().soldiers).push(offer(UnitKind::Horseman, 40));
    let mut p = planner(&v, 7);
    for (i, kind) in [UnitKind::Spearman, UnitKind::Archer, UnitKind::Horseman]
        .into_iter()
        .enumerate()
    {
        assert_eq!(p.next_soldier(|_| true).map(|o| o.unit), Some(kind));
        p.orders.push(Order::HireUnit {
            camp: camps[i],
            kind,
        });
    }
}

#[test]
fn its_camps_are_spared_and_a_rival_clears_them() {
    let camp = off(5, 7);
    let mut v = celts(0, &[camp]);
    v.barbarian_camps = vec![legatum_core::view::BarbarianCampView {
        pos: camp,
        visible: true,
    }];
    assert!(planner(&v, 7).hires_at(camp));
    assert!(!arms_a_rival(&v, camp));
    let mut guards_view = ViewBuilder { view: v.clone() }
        .unit(
            52,
            legatum_core::PlayerId::BARBARIAN,
            UnitKind::Spearman,
            camp,
        )
        .unit(
            53,
            legatum_core::PlayerId::BARBARIAN,
            UnitKind::Spearman,
            off(12, 6),
        )
        .build();
    guards_view
        .barbarian_camps
        .push(legatum_core::view::BarbarianCampView {
            pos: off(12, 6),
            visible: true,
        });
    let mut p = planner(&guards_view, 7);
    p.spare_own_camp_guards();
    assert_eq!(
        p.ctx.enemy_units.iter().map(|u| u.id.0).collect::<Vec<_>>(),
        vec![53],
        "the hire camp's guard is spared; other camps stay targets"
    );
    let mut rival = ViewBuilder::new(30, 24)
        .city(1, ME, off(20, 12), 4)
        .city(2, ENEMY, off(5, 5), 4)
        .build();
    let celt = rival.players.iter_mut().find(|p| p.id == ENEMY).unwrap();
    celt.faction = Faction::Celts;
    assert!(arms_a_rival(&rival, camp));
    assert!(!arms_a_rival(&rival, off(12, 12)), "too far to hire at");
    rival
        .rule_experiments
        .faction_rules_off
        .insert(legatum_core::experiments::FactionRule::CeltsCampHire);
    assert!(!arms_a_rival(&rival, camp));
}

/// Real games: the AI Celts never end up without an army, and every hire is legal.
#[test]
fn the_celts_keep_an_army_by_hiring() {
    for seed in [3, 11] {
        let mut setup = GameSetup::standard(seed, [Faction::Celts, Faction::Rome]);
        setup.players.truncate(3);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.faction = [Faction::Celts, Faction::Rome, Faction::Athens][i];
            p.team = legatum_core::TeamId(i as u8);
        }
        let mut state = new_game(&setup);
        let mut brains: Vec<_> = (state.players.iter())
            .map(|p| ScriptedBrain::new(p.faction, seed, p.id))
            .collect();
        let mut hired = 0;
        for _ in 0..60 {
            let mut all = BTreeMap::new();
            for p in state.players.iter().filter(|p| p.alive) {
                let view = player_view(&state, p.id);
                let orders = brains[p.id.0 as usize].orders(&view);
                let refused = legatum_core::validate_orders(&state, p.id, &orders);
                assert!(refused.is_empty(), "turn {}: {refused:?}", state.turn);
                all.insert(p.id, orders);
            }
            let (next, events) = resolve_turn(&state, &all);
            hired += (events.iter())
                .filter(|e| matches!(e, Event::SoldierHired { .. }))
                .count();
            state = next;
        }
        let army = state.units_of(ME).filter(|u| is_soldier(u.kind)).count();
        println!("seed {seed}: hired {hired}, army {army}");
        assert!(hired >= 3, "seed {seed}: {hired} hired");
        assert!(
            army >= 2 || !state.player(ME).alive,
            "seed {seed}: {army} soldiers left"
        );
    }
}

#[test]
fn conquest_city_with_hire_sites_and_walled_rival_does_not_recurse() {
    let mut v = ViewBuilder::new(20, 12)
        .faction(Faction::Celts)
        .city(1, ME, off(3, 5), 2)
        .city(3, ME, off(3, 9), 2)
        .city(2, ENEMY, off(9, 5), 2)
        .unit(1, ME, UnitKind::Spearman, off(7, 5))
        .unit(2, ME, UnitKind::Spearman, off(8, 5))
        .unit(3, ME, UnitKind::Archer, off(8, 6))
        .build();
    v.research.known.push(legatum_core::TechId::Mathematics);
    let enemy_city = v.cities.iter_mut().find(|c| c.id.0 == 2).unwrap();
    enemy_city.walls = true;
    enemy_city.walls_level = 1;
    v.hire = Some(Box::new(HireView {
        sites: vec![HireSite {
            at: off(2, 5),
            capital: false,
            soldier_at: Some(off(2, 6)),
        }],
        soldiers: vec![offer(UnitKind::Spearman, 40)],
        next_camp: None,
        upkeep: None,
    }));
    let mut p = planner(&v, 7);
    p.difficulty = legatum_core::AiDifficulty::Normal;
    p.decisions.conquest_walled_forecast = 1;
    let _ = p.conquest_city();
}
