//! Tests for the forecast card (`fight`): no hidden math, so every total on "Why?" is the sum of the lines under it,
//! and every number is the core's own.

use crate::fight::{FightCard, Mark, Tone, alongside, fight_card};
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
        "both figures of your health agree"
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
    assert!(them.walls.is_none());

    // A unit about to fall is lost.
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
fn a_shot_takes_no_counterattack() {
    let mut s = game_with(&[0, 1], &[], RelationState::War);
    let to = hex(6, 5);
    let archer = unit(&mut s, 0, UnitKind::Archer, to.neighbor(0).neighbor(0));
    unit(&mut s, 1, UnitKind::Spearman, to);
    let (c, ..) = card(&s, archer, to, AttackMode::Ranged, &[]);
    let you = c.you.as_ref().unwrap();
    assert_eq!(you.hp, you.after);
}

/// A captured city is still its owner's, so only the Celts' sack takes a last one. Mid-sentence, a
/// people takes "the" (#2883).
#[test]
fn only_a_sack_of_the_last_city_eliminates_a_people() {
    let last_city = |attacker| {
        let mut s = game_with(&[0, 1], &[attacker, Faction::Mongols], RelationState::War);
        let to = hex(7, 5);
        let town = city(&mut s, 1, to);
        let c = s.cities.get_mut(&town).unwrap();
        (c.hp, c.original_capital) = (1, false);
        let soldier = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
        (s, soldier, to, town)
    };
    let (s, soldier, to, _) = last_city(Faction::Celts);
    let (c, ..) = card(&s, soldier, to, AttackMode::Melee, &[]);
    let warn = note(&c, "last-city").expect("the last city's warning");
    assert!(warn.contains(" eliminates the Mongols. "), "{warn}");

    // A capital scores only once a Peace keeps it.
    let (mut s, soldier, to, town) = last_city(Faction::Switzerland);
    s.cities.get_mut(&town).unwrap().original_capital = true;
    let (c, ..) = card(&s, soldier, to, AttackMode::Melee, &[]);
    assert!(note(&c, "last-city").is_none());
    let vp = note(&c, "capital-vp").expect("a capital's point");
    assert!(vp.starts_with("+1 VP if you keep "), "{vp}");
}

/// A city you free goes back to its owner: no point and no upkeep for you.
#[test]
fn a_city_you_free_for_another_empire_brings_no_point_and_no_upkeep() {
    let lines = |friend: bool| {
        let factions = [Faction::Switzerland, Faction::Mongols, Faction::Rome];
        let mut s = game_with(&[0, 1, 2], &factions, RelationState::War);
        // Past the free ones, so one more costs Gold.
        for (col, row) in [(1, 1), (1, 4), (1, 8), (4, 1), (4, 8), (10, 1)] {
            city(&mut s, 0, hex(col, row));
        }
        if friend {
            let relations = &mut s.diplomacy.as_mut().unwrap().relations;
            let r = relations
                .iter_mut()
                .find(|r| r.between(TeamId(0), TeamId(1)));
            r.unwrap().state = RelationState::Peace;
        }
        let to = hex(7, 5);
        let town = city(&mut s, 1, to);
        let c = s.cities.get_mut(&town).unwrap();
        (c.hp, c.owner, c.occupied_from) = (1, PlayerId(2), Some(PlayerId(1)));
        // Outside its owner's borders, which are closed at Peace.
        s.map.get_mut(to.neighbor(3)).unwrap().owner = None;
        let soldier = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
        let (c, ..) = card(&s, soldier, to, AttackMode::Melee, &[]);
        ["capital-vp", "upkeep"].map(|key| note(&c, key).is_some())
    };
    assert_eq!(
        lines(false),
        [true, true],
        "at War with its owner you may keep it"
    );
    assert_eq!(lines(true), [false, false]);
}

/// Retaking a city that is still yours by law brings its point and its upkeep back this turn.
#[test]
fn a_city_you_retake_brings_its_point_and_upkeep_back_at_once() {
    let factions = [Faction::Switzerland, Faction::Mongols, Faction::Rome];
    let mut s = game_with(&[0, 1, 2], &factions, RelationState::War);
    for (col, row) in [(1, 1), (1, 4), (1, 8), (4, 1), (4, 8), (10, 1)] {
        city(&mut s, 0, hex(col, row));
    }
    let to = hex(7, 5);
    let town = city(&mut s, 1, to);
    let c = s.cities.get_mut(&town).unwrap();
    // The Mongols' capital, yours by an earlier Peace, in Roman hands.
    (c.hp, c.owner, c.occupied_from) = (0, PlayerId(2), Some(PlayerId(0)));
    let name = c.name.clone();
    let soldier = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
    let (c, ..) = card(&s, soldier, to, AttackMode::Melee, &[]);
    assert_eq!(
        note(&c, "capital-vp"),
        Some(format!("+1 VP if you retake {name}"))
    );
    let upkeep = note(&c, "upkeep").expect("its upkeep");
    assert!(upkeep.starts_with("Upkeep rises "), "{upkeep}");
    // As the game does.
    let step = legatum_core::Order::MoveUnit { unit: soldier, to };
    let orders = [(PlayerId(0), vec![step])].into_iter().collect();
    let (after, _) = legatum_core::rules::resolve_turn(&s, &orders);
    let c = &after.cities[&town];
    assert_eq!((c.owner, c.occupied_from), (PlayerId(0), None));
    assert_eq!(
        legatum_core::scoring::capitals_held(&after, PlayerId(0)).len(),
        1
    );
}

/// The city's owner by law is who falls, whoever's army holds it, and only if it is their last.
#[test]
fn sacking_an_occupied_last_city_eliminates_its_rightful_owner() {
    // The Mongols' town is held by Rome; the Mongols' army holds a Roman town, or a second one of
    // theirs is in Roman hands too.
    let warning = |second_town_lost: bool| {
        let factions = [Faction::Celts, Faction::Mongols, Faction::Rome];
        let mut s = game_with(&[0, 1, 2], &factions, RelationState::War);
        let to = hex(7, 5);
        let town = city(&mut s, 1, to);
        let other = city(&mut s, if second_town_lost { 1 } else { 2 }, hex(1, 8));
        let c = s.cities.get_mut(&town).unwrap();
        (c.hp, c.original_capital) = (1, false);
        (c.owner, c.occupied_from) = (PlayerId(2), Some(PlayerId(1)));
        let c = s.cities.get_mut(&other).unwrap();
        (c.owner, c.occupied_from) = if second_town_lost {
            (PlayerId(2), Some(PlayerId(1)))
        } else {
            (PlayerId(1), Some(PlayerId(2)))
        };
        let soldier = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
        let (c, ..) = card(&s, soldier, to, AttackMode::Melee, &[]);
        note(&c, "last-city")
    };
    let warn = warning(false).expect("the Mongols' last city");
    assert!(warn.contains(" eliminates the Mongols. "), "{warn}");
    assert_eq!(warning(true), None, "the Mongols still own the other one");
}

/// An ally can show you a unit of an empire you have not met. The attack's card says the plain kind, though its
/// forecast counts the War the attack declares (#2805).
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
        serde_json::to_string(&c).unwrap()
    };
    let card = said(&[TeamId(1)]);
    assert!(card.contains("Legionary"), "{card}");
    let card = said(&[]);
    assert!(
        card.contains("Phalangite") && !card.contains("Legionary"),
        "{card}"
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
    (s.setup.barbarians, s.barbarians) = (true, Some(Default::default()));
    let soldier = unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
    let read = |view: &PlayerView| {
        let (c, ..) = card_in(view, soldier, to, AttackMode::Melee, &[]);
        let vp = note(&c, "capital-vp").expect("a capital's point");
        (note(&c, "last-city").expect("the fall"), vp)
    };
    let name = s.cities[&capital].name.clone();
    let now = format!("+1 VP while you hold {name}");
    let hold = format!("Hold {name} to the end of this turn and Byzantium falls.");
    let rich = "Bigger cities become richer camps that hire more raiders.";
    let camps = format!("but 2 other cities become barbarian camps and raid you. {rich}");
    let said = |s: &GameState| read(&view_of(s.clone(), 0));
    assert_eq!(
        said(&s),
        (format!("{hold} You keep it, {camps}"), now.clone())
    );
    // Only Byzantium falls like this, so nothing says it before contact (#4553).
    let mut strangers = view_of(s.clone(), 0);
    let mut d = (*strangers.diplomacy).clone();
    d.met.clear();
    d.relations.clear();
    strangers.diplomacy = d.into();
    assert!(crate::fight::capital_fall_of(&strangers, capital).is_none());
    // The point is worded as for any other unmet empire's capital.
    let (_, f, a) = card(&s, soldier, to, AttackMode::Melee, &[]);
    let u = strangers.units.iter().find(|u| u.id == soldier).unwrap();
    let c = fight_card(&strangers, u, to, &f, a.as_ref(), 0);
    assert_eq!(
        note(&c, "capital-vp"),
        Some(format!("+1 VP once {name} is yours"))
    );
    assert!(note(&c, "last-city").is_none());
    // Only the capital in sight.
    let mut fogged = s.clone();
    legatum_core::visibility::update_explored(&mut fogged);
    let fogged = player_view(&fogged, PlayerId(0));
    let hidden = "but 2 cities you have not seen may become barbarian camps and raid you.";
    assert_eq!(
        read(&fogged).0,
        format!("{hold} You keep it, {hidden} {rich}")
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
}
