//! Tests for the forecast card (`fight`): no hidden math, so every total on "Why?" is the sum of the lines under it,
//! and every number is the core's own.

use crate::fight::{FightCard, Mark, Tone, alongside, fight_card, later_card};
use crate::tests::{city, game_with, hex, unit, view_of};
use legatum_core::diplomacy::RelationState;
use legatum_core::forecast::{
    AttackMode, BattleForecast, CityAssaultForecast, city_fire_outcome, forecast_attack_mode,
    forecast_city_assault,
};
use legatum_core::view::{PlayerView, player_view};
use legatum_core::*;

/// The card of `unit`'s attack on `to`, with the attacks in `orders`, and the forecasts it was made from.
fn card(
    s: &GameState,
    who: UnitId,
    to: Hex,
    mode: AttackMode,
    orders: &[Order],
) -> (FightCard, BattleForecast, Option<CityAssaultForecast>) {
    card_in(&view_of(s.clone(), 0), who, to, mode, orders)
}

fn card_in(
    view: &PlayerView,
    who: UnitId,
    to: Hex,
    mode: AttackMode,
    orders: &[Order],
) -> (FightCard, BattleForecast, Option<CityAssaultForecast>) {
    let f = forecast_attack_mode(view, who, to, mode).expect("an attack the core forecasts");
    let others = alongside(view, orders, who, to);
    let a = forecast_city_assault(view, who, to, mode, &others);
    let u = view.units.iter().find(|u| u.id == who).unwrap();
    let left_out = if a.is_some() { 0 } else { others.len() };
    let card = fight_card(view, u, to, &f, a.as_ref(), left_out);
    adds_up(&card, &f);
    (card, f, a)
}

/// The pillar: the terms sum to the total, the total is the core's, and the parts of a loss sum to the loss.
fn adds_up(card: &FightCard, f: &BattleForecast) {
    for (side, core) in [
        (&card.why.you, &f.attacker_strength),
        (&card.why.them, &f.defender_strength),
    ] {
        let side = side.as_ref().expect("a strength");
        assert_eq!(side.total, core.total);
        assert_eq!(
            side.terms.iter().map(|t| t.value).sum::<i32>(),
            side.total,
            "{side:?}"
        );
        assert!(side.terms[0].base && side.terms[1..].iter().all(|t| !t.base));
        let lines: Vec<_> = side
            .terms
            .iter()
            .map(|t| (t.label.clone(), t.value))
            .collect();
        assert_eq!(
            lines, core.parts,
            "every line of the core's breakdown, in its order"
        );
    }
    let (you, them) = (card.you.as_ref().unwrap(), card.them.as_ref().unwrap());
    assert_eq!((you.hp, them.hp), (f.attacker_hp, f.defender_hp));
    let mine = &card.why.health[0];
    assert_eq!(
        mine.after.unwrap_or(0),
        you.after,
        "the page and the strip agree"
    );
    if !mine.split.is_empty() {
        assert_eq!(
            mine.split.iter().map(|p| p.value).sum::<i32>(),
            mine.hp - mine.after.unwrap_or(0),
            "{:?}",
            mine.split
        );
    }
}

fn note(card: &FightCard, key: &str) -> Option<String> {
    let found = card.why.notes.iter().find(|n| n.key == key);
    found.map(|n| n.text.clone())
}

/// You at War with team 1: its city at (7, 5), with Walls if `walls`, and your Spearman beside it.
fn siege(walls: bool) -> (GameState, UnitId, Hex) {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let to = hex(7, 5);
    let town = city(&mut s, 1, to);
    if walls {
        let c = s.cities.get_mut(&town).unwrap();
        c.buildings.insert(BuildingKind::Walls);
    }
    let soldier = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
    (s, soldier, to)
}

#[test]
fn a_fight_in_the_field_adds_up_on_both_sides() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let (at, to) = (hex(5, 5), hex(5, 5).neighbor(0));
    let soldier = unit(&mut s, 0, UnitKind::Spearman, at);
    let foe = unit(&mut s, 1, UnitKind::Archer, to);
    s.units.get_mut(&soldier).unwrap().hp = 60;
    let (c, f, _) = card(&s, soldier, to, AttackMode::Melee, &[]);
    assert!(
        c.why.you.as_ref().unwrap().terms.len() > 1,
        "wounded: {f:?}"
    );
    let them = c.them.as_ref().unwrap();
    assert_eq!(
        them.hp - them.after,
        f.expected_damage_to_defender.min(f.defender_hp)
    );
    assert!(them.walls.is_none() && them.unit.is_some());
    assert_eq!(c.verb, "Attack");

    // A unit about to fall is lost, on the strip and on the page.
    s.units.get_mut(&foe).unwrap().hp = 5;
    let (c, ..) = card(&s, soldier, to, AttackMode::Melee, &[]);
    assert_eq!((c.mark, c.tone), (Mark::Win, Tone::Good));
    assert!(c.them.as_ref().unwrap().lost);
    assert_eq!(c.why.health[1].after, None);
}

#[test]
fn a_walled_citys_shot_is_part_of_your_loss_when_it_falls_on_you() {
    let (mut s, soldier, to) = siege(true);
    let (c, f, _) = card(&s, soldier, to, AttackMode::Melee, &[]);
    let faction = s.player(PlayerId(0)).faction;
    let fire = city_fire_outcome(&f, faction, UnitKind::Spearman).expect("the city fires");
    let you = c.you.as_ref().unwrap();
    assert_eq!(you.after, fire.hp_after);
    let parts: Vec<_> = c.why.health[0]
        .split
        .iter()
        .map(|p| (p.label, p.value))
        .collect();
    assert_eq!(parts[0], ("City fire", fire.fire));
    let walls = c
        .them
        .as_ref()
        .unwrap()
        .walls
        .as_ref()
        .expect("a Walls bar");
    assert_eq!(walls.hp - walls.after, fire.walls.min(walls.hp));
    assert!(note(&c, "city-fire").unwrap().contains("fires first"));

    // A weaker unit of yours in range draws the shot instead: the card counts the counterattack alone.
    let weak = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(0));
    s.units.get_mut(&weak).unwrap().hp = 40;
    let (c, f, _) = card(&s, soldier, to, AttackMode::Melee, &[]);
    let you = c.you.as_ref().unwrap();
    assert_eq!(you.hp - you.after, f.expected_damage_to_attacker);
    assert!(c.why.health[0].split.is_empty() && note(&c, "city-fire").is_none());
    assert!(note(&c, "city-fire-elsewhere").is_some());
}

#[test]
fn the_other_attacks_on_a_city_count_as_the_core_pools_them() {
    for walls in [false, true] {
        let (mut s, soldier, to) = siege(walls);
        let archer = unit(&mut s, 0, UnitKind::Archer, to.neighbor(2).neighbor(2));
        let mate = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(2));
        let orders = [
            Order::RangedAttack {
                unit: archer,
                target: to,
            },
            Order::MoveUnit { unit: mate, to },
        ];
        let (c, _, a) = card(&s, soldier, to, AttackMode::Melee, &orders);
        let a = a.expect("the pooled fight");
        assert_eq!(a.attacks, 3);
        let them = c.them.as_ref().unwrap();
        assert_eq!(them.after, a.city_hp_after);
        if walls {
            assert_eq!(them.walls.as_ref().unwrap().after, a.walls_hp_after);
        }
        let block = c.why.block.as_ref().expect("the whole fight");
        assert!(block.title.ends_with(": 3 attacks this turn"));
        assert!(
            note(&c, "counter")
                .unwrap()
                .starts_with("1 other unit also attacks")
        );
        assert!(note(&c, "alone").is_none());
    }
}

#[test]
fn other_attacks_on_a_unit_are_said_to_be_left_out() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let to = hex(6, 5);
    let soldier = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(0));
    let mate = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(2));
    unit(&mut s, 1, UnitKind::Spearman, to);
    let orders = [Order::MoveUnit { unit: mate, to }];
    let (c, ..) = card(&s, soldier, to, AttackMode::Melee, &orders);
    assert_eq!(
        c.warn.as_deref(),
        Some("These numbers are for this attack alone.")
    );
    assert!(
        note(&c, "alone")
            .unwrap()
            .ends_with("These numbers are for this attack alone.")
    );
}

#[test]
fn a_shot_takes_no_counterattack_and_an_attack_next_turn_claims_no_fight() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let to = hex(6, 5);
    let archer = unit(&mut s, 0, UnitKind::Archer, to.neighbor(0).neighbor(0));
    unit(&mut s, 1, UnitKind::Spearman, to);
    let (c, ..) = card(&s, archer, to, AttackMode::Ranged, &[]);
    let you = c.you.as_ref().unwrap();
    assert_eq!((you.hp, c.verb), (you.after, "Ranged Attack"));

    let view = view_of(s, 0);
    let u = view.units.iter().find(|u| u.id == archer).unwrap();
    let later = later_card(&view, u, to, 2);
    assert_eq!((later.mark, later.verb), (Mark::Later, "Move"));
    assert!(later.you.is_none() && later.why.you.is_none() && later.why.health.is_empty());
    assert!(later.line.unwrap().contains(" next turn and attacks then."));
}

/// Mid-sentence, a people takes "the" (#2883).
#[test]
fn taking_a_last_city_names_the_people_it_eliminates() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::Switzerland, Faction::Mongols],
        RelationState::War,
    );
    let to = hex(7, 5);
    let town = city(&mut s, 1, to);
    s.cities.get_mut(&town).unwrap().hp = 1;
    let soldier = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
    let (c, ..) = card(&s, soldier, to, AttackMode::Melee, &[]);
    let warn = c.warn.expect("the last city's warning");
    assert!(warn.contains(" eliminates the Mongols. "), "{warn}");

    // Limited wars: they still own it, and a capital scores only once a Peace keeps it.
    s.setup.rule_experiments.limited_wars = true;
    s.cities.get_mut(&town).unwrap().original_capital = true;
    let (c, ..) = card(&s, soldier, to, AttackMode::Melee, &[]);
    assert!(!c.warn.as_ref().is_some_and(|w| w.contains("eliminates")));
    let vp = note(&c, "capital-vp").expect("a capital's point");
    assert!(vp.starts_with("+1 VP if you keep "), "{vp}");
}

/// An ally can show you a unit of an empire you have not met. The attack's card says the plain kind and draws no people's
/// picture, though its forecast counts the War the attack declares (#2805).
#[test]
fn the_card_never_names_a_stranger() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::Switzerland, Faction::Rome],
        RelationState::Peace,
    );
    let to = hex(3, 2);
    let mine = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
    unit(&mut s, 1, UnitKind::Phalangite, to);
    let mut view = view_of(s, 0);
    let mut at_war = view.clone();
    project_wars_on_view(&mut at_war, &[TeamId(1)]);
    let f = forecast_attack_mode(&at_war, mine, to, AttackMode::Melee).expect("a forecast");
    let mut said = |met: &[TeamId]| {
        view.diplomacy.met = met.to_vec();
        let u = view.units.iter().find(|u| u.id == mine).unwrap();
        let c = fight_card(&view, u, to, &f, None, 0);
        let faction = c.them.as_ref().unwrap().unit.unwrap().1;
        (faction, serde_json::to_string(&c).unwrap())
    };
    let (people, card) = said(&[TeamId(1)]);
    assert_eq!(people, Some(Faction::Rome));
    assert!(card.contains("Legionary"), "{card}");
    let (people, card) = said(&[]);
    assert_eq!(people, None);
    assert!(
        card.contains("Phalangite") && !card.contains("Legionary"),
        "{card}"
    );
}

/// The Peace a garrison waits for names only an empire you have met, and reads "the Mongols" (`occupationLockShort`,
/// #2805). The lock is set by hand.
#[test]
fn a_captured_citys_peace_names_only_an_empire_you_have_met() {
    let mut s = game_with(
        &[0, 1, 2],
        &[Faction::Switzerland, Faction::Rome, Faction::Mongols],
        RelationState::War,
    );
    let to = hex(3, 2);
    let taken = city(&mut s, 1, to);
    s.cities.get_mut(&taken).unwrap().hp = 1;
    city(&mut s, 1, hex(9, 6));
    let soldier = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
    let mut view = view_of(s, 0);
    view.cities
        .iter_mut()
        .find(|c| c.id == taken)
        .unwrap()
        .occupation_lock = Some(PlayerId(2));
    let f = forecast_attack_mode(&view, soldier, to, AttackMode::Melee).expect("a forecast");
    let a = forecast_city_assault(&view, soldier, to, AttackMode::Melee, &[]);
    let warn = |view: &PlayerView| {
        let u = view.units.iter().find(|u| u.id == soldier).unwrap();
        fight_card(view, u, to, &f, a.as_ref(), 0).warn.unwrap()
    };
    let line = warn(&view);
    assert!(line.ends_with("until Peace with the Mongols."), "{line}");
    view.diplomacy.met = vec![TeamId(1)];
    view.diplomacy
        .relations
        .retain(|r| r.a != TeamId(2) && r.b != TeamId(2));
    let line = warn(&view);
    assert!(
        line.ends_with("until Peace with an unknown empire."),
        "{line}"
    );
}

/// TS `lastCityWarning` and `capitalFallLine`, in the same words.
#[test]
fn taking_constantinople_says_what_is_kept_and_what_turns_barbarian() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::Switzerland, Faction::Byzantium],
        RelationState::War,
    );
    let to = hex(7, 5);
    let capital = city(&mut s, 1, to);
    let towns = [hex(1, 2), hex(11, 9)].map(|at| city(&mut s, 1, at));
    let c = s.cities.get_mut(&capital).unwrap();
    (c.hp, c.is_capital, c.original_capital) = (1, true, true);
    s.barbarians = Some(Default::default());
    let soldier = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
    let read = |view: &PlayerView| {
        let (c, ..) = card_in(view, soldier, to, AttackMode::Melee, &[]);
        let vp = note(&c, "capital-vp").expect("a capital's point");
        (c.warn.expect("the fall"), vp)
    };
    let name = s.cities[&capital].name.clone();
    let now = format!("+1 VP while you hold {name}");
    let storm = format!("Taking {name} eliminates Byzantium.");
    let hold = format!("Hold {name} to the end of this turn and Byzantium falls.");
    let camps = "but 2 other cities become barbarian camps and raid you.";
    let said = |s: &GameState| read(&view_of(s.clone(), 0));
    assert_eq!(
        said(&s),
        (format!("{storm} You keep it, {camps}"), now.clone())
    );
    // Only the capital in sight.
    let mut fogged = s.clone();
    legatum_core::visibility::update_explored(&mut fogged);
    let fogged = player_view(&fogged, PlayerId(0));
    let hidden = "but 2 cities you have not seen may become barbarian camps and raid you.";
    assert_eq!(read(&fogged).0, format!("{storm} You keep it, {hidden}"));
    s.setup.rule_experiments.limited_wars = true;
    assert_eq!(
        said(&s),
        (format!("{hold} You keep it, {camps}"), now.clone())
    );
    // Every occupier keeps what it holds, even with nothing else left to fall.
    for (town, owner) in towns.iter().zip([0, 0]) {
        let c = s.cities.get_mut(town).unwrap();
        (c.owner, c.occupied_from) = (PlayerId(owner), Some(PlayerId(1)));
    }
    assert_eq!(
        said(&s),
        (
            format!("{hold} You keep it and the 2 cities you occupy."),
            now
        )
    );
    for town in towns {
        s.cities.remove(&town);
    }
    assert_eq!(said(&s).0, format!("{hold} You keep it."));
    s.setup.rule_experiments.limited_wars = false;
    assert_eq!(said(&s).0, format!("{storm} You keep it."));
}
