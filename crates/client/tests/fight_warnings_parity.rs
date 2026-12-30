//! Parity tests for `legatum_client::fight` (plus `plan` / `look` / core combat helpers)
//! ported from `app/src/ui/forecastWarnings.test.ts`.

mod common;

use common::{
    breakdown, city_view, game_with, hex, spawn_aircraft, spawn_city, spawn_unit, unit_view,
    view_of,
};
use legatum_client::fight::{
    FightCard, Mark, Tone, alongside, fight_card, later_card, later_line, walls_name,
};
use legatum_client::plan::{Decision, pending_decisions};
use legatum_core::combat::{damage, wall_damage_percent};
use legatum_core::data::{built_in_siege, siege_cover};
use legatum_core::diplomacy::RelationState;
use legatum_core::forecast::{
    AlongsideAttack, AssaultGarrison, AttackMode, BattleForecast, BombardForecast,
    CityAssaultForecast, CityFireOutcome, CityStrikeForecast, GarrisonForecast, WallsForecast,
    city_fire_outcome, forecast_attack_mode, primitive_odds,
};
use legatum_core::kind_set::KindSet;
use legatum_core::view::PlayerView;
use legatum_core::*;

fn note<'a>(card: &'a FightCard, key: &str) -> Option<&'a str> {
    card.why
        .notes
        .iter()
        .find(|n| n.key == key)
        .map(|n| n.text.as_str())
}

fn note_tone(card: &FightCard, key: &str) -> Option<Tone> {
    card.why.notes.iter().find(|n| n.key == key).map(|n| n.tone)
}

fn sample_forecast() -> BattleForecast {
    BattleForecast {
        attacker_strength: breakdown(20, &[("Spearman", 20)]),
        defender_strength: breakdown(20, &[("Spearman", 20)]),
        win_chance: 0,
        loss_chance: 0,
        expected_damage_to_attacker: 30,
        expected_damage_to_defender: 30,
        attacker_hp: 100,
        defender_hp: 100,
        ranged: false,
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
    }
}

/// Switzerland (you) at War with Rome (team 1); enemy city at (6, 5), own unit beside it at (5, 5).
fn city_fixture(
    my_faction: Faction,
    foe_faction: Faction,
    city_name: &str,
    unit_kind: UnitKind,
) -> (PlayerView, UnitId, CityId, Hex) {
    let mut s = game_with(&[0, 1], &[my_faction, foe_faction], RelationState::War);
    let to = hex(6, 5);
    let c = spawn_city(&mut s, 1, city_name, to);
    let u = spawn_unit(&mut s, 0, unit_kind, to.neighbor(3));
    (view_of(s, 0), u, c, to)
}

#[test]
fn city_entry_rules_distinguish_melee_ranged_and_keshig() {
    // Archer (ranged-only) cannot capture cities.
    let (v, u, _, to) = city_fixture(Faction::India, Faction::Rome, "Roma", UnitKind::Archer);
    let f = BattleForecast {
        ranged: true,
        expected_damage_to_attacker: 0,
        ..sample_forecast()
    };
    let card = fight_card(&v, unit_view(&v, u), to, &f, None, 0);
    assert!(
        card.why
            .rules
            .iter()
            .any(|r| r == "Ranged units can't capture cities; move a melee unit in to take it."),
        "{:?}",
        card.why.rules
    );

    // Spearman melee attack explains capture requirement.
    let (v, u, _, to) = city_fixture(Faction::India, Faction::Rome, "Roma", UnitKind::Spearman);
    let card = fight_card(&v, unit_view(&v, u), to, &sample_forecast(), None, 0);
    assert!(
        card.why
            .rules
            .iter()
            .any(|r| r.contains("clear every enemy unit")),
        "{:?}",
        card.why.rules
    );

    // Mongols Keshig (Cataphract): melee captures, ranged shot says charge to capture.
    let (v, u, _, to) = city_fixture(
        Faction::Mongols,
        Faction::Rome,
        "Roma",
        UnitKind::Cataphract,
    );
    let melee = fight_card(&v, unit_view(&v, u), to, &sample_forecast(), None, 0);
    assert!(
        melee
            .why
            .rules
            .iter()
            .any(|r| r.contains("clear every enemy unit")),
        "{:?}",
        melee.why.rules
    );
    let ranged_f = BattleForecast {
        ranged: true,
        expected_damage_to_attacker: 0,
        ..sample_forecast()
    };
    let shot = fight_card(&v, unit_view(&v, u), to, &ranged_f, None, 0);
    assert!(
        shot.why
            .rules
            .iter()
            .any(|r| r == "A shot can't take a city. Charge it to capture it."),
        "{:?}",
        shot.why.rules
    );
}

#[test]
fn attacker_loss_risk_marks_certain_death_and_silent_for_ranged() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::India, Faction::Rome],
        RelationState::War,
    );
    let to = hex(6, 5);
    let u = spawn_unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
    spawn_unit(&mut s, 1, UnitKind::Spearman, to);
    let v = view_of(s, 0);

    // Surviving melee: no loss mark, no risk warning.
    let survive = fight_card(&v, unit_view(&v, u), to, &sample_forecast(), None, 0);
    assert_eq!(survive.mark, Mark::Survive);
    assert!(survive.warn.is_none());

    // Exact fatal melee: Mark::Loss, title says destroyed.
    let fatal = BattleForecast {
        loss_chance: 100,
        attacker_hp: 30,
        ..sample_forecast()
    };
    let dead = fight_card(&v, unit_view(&v, u), to, &fatal, None, 0);
    assert_eq!((dead.mark, dead.tone), (Mark::Loss, Tone::Bad));
    assert_eq!(dead.title, "Your Spearman will be destroyed");
    assert!(dead.you.as_ref().unwrap().lost);

    // Mutual destruction on field fight.
    let mutual = BattleForecast {
        win_chance: 100,
        loss_chance: 100,
        attacker_hp: 30,
        defender_hp: 30,
        ..sample_forecast()
    };
    let both_dead = fight_card(&v, unit_view(&v, u), to, &mutual, None, 0);
    assert_eq!(both_dead.title, "Both units will be destroyed");

    // Ranged attack at 1 HP takes no counterattack risk.
    let ranged = BattleForecast {
        ranged: true,
        loss_chance: 0,
        attacker_hp: 1,
        expected_damage_to_attacker: 0,
        ..sample_forecast()
    };
    let safe_shot = fight_card(&v, unit_view(&v, u), to, &ranged, None, 0);
    assert_ne!(safe_shot.mark, Mark::Loss);
    assert!(safe_shot.warn.is_none());
}

#[test]
fn walled_city_fire_folded_into_forecast_sparta_oath_and_ranged() {
    let fire_dmg = damage(26, 20, 100);
    let odds = primitive_odds(20, 26, 100, 200, true, 100);
    let f = BattleForecast {
        attacker_strength: breakdown(20, &[("Spearman", 20)]),
        defender_strength: breakdown(26, &[("City", 26)]),
        win_chance: odds.win,
        loss_chance: odds.loss,
        expected_damage_to_attacker: odds.exp_to_atk,
        expected_damage_to_defender: odds.exp_to_def,
        attacker_hp: 100,
        defender_hp: 200,
        ranged: false,
        city_strike: Some(CityStrikeForecast {
            city: CityId(1),
            damage: fire_dmg,
            city_strength: breakdown(26, &[]),
            attacker_defense: breakdown(20, &[]),
        }),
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

    // Takes city shot first, then fights at wounded strength.
    let out: CityFireOutcome = city_fire_outcome(&f, Faction::India, UnitKind::Spearman).unwrap();
    assert_eq!(out.fire, fire_dmg);
    assert!(out.attack > f.expected_damage_to_attacker);
    assert!(out.dealt < f.expected_damage_to_defender);
    assert_eq!(out.hp_after, 100 - out.fire - out.attack);
    assert_eq!((out.win, out.loss, out.can_die), (0, 0, false));

    // Fatal city shot destroys attacker before melee.
    let low_hp = BattleForecast {
        attacker_hp: 30,
        ..f.clone()
    };
    let lethal = city_fire_outcome(&low_hp, Faction::India, UnitKind::Spearman).unwrap();
    assert!(lethal.can_die);
    assert!(lethal.loss > 0);
    assert!(lethal.hp_after >= 0);

    // Ranged strike leaves damage alone (same snapshot as city fire).
    let ranged_odds = primitive_odds(20, 26, 100, 200, false, 100);
    let ranged = BattleForecast {
        ranged: true,
        expected_damage_to_attacker: 0,
        expected_damage_to_defender: ranged_odds.exp_to_def,
        ..f.clone()
    };
    let ranged_out = city_fire_outcome(&ranged, Faction::India, UnitKind::Archer).unwrap();
    assert_eq!(ranged_out.dealt, ranged.expected_damage_to_defender);
    assert_eq!(ranged_out.attack, 0);
    assert_eq!(ranged_out.hp_after, 100 - ranged_out.fire);

    // Standing Walls bar takes half-damage ranged hit; city health takes 0.
    let walled = BattleForecast {
        walls: Some(WallsForecast {
            tier: 1,
            covered: 0,
            percent: 50,
            built_in: false,
            hp: 100,
            max_hp: 100,
            expected_damage: 0,
            break_chance: 0,
        }),
        ..ranged
    };
    let w_out = city_fire_outcome(&walled, Faction::India, UnitKind::Archer).unwrap();
    assert_eq!(
        w_out.walls,
        primitive_odds(20, 26, 100, 200, false, 50).exp_to_def
    );
    assert_eq!(w_out.dealt, 0);

    // Sparta line infantry ignores wounds -> deals more damage than India after city fire.
    let sparta = city_fire_outcome(&f, Faction::Sparta, UnitKind::Spearman).unwrap();
    assert!(sparta.dealt > out.dealt);

    // Without city_strike, returns None.
    assert!(
        city_fire_outcome(
            &BattleForecast {
                city_strike: None,
                ..f
            },
            Faction::India,
            UnitKind::Spearman
        )
        .is_none()
    );
}

#[test]
fn city_shot_targets_weakest_unit_by_hp_then_id() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::India, Faction::Rome],
        RelationState::War,
    );
    let to = hex(6, 5);
    let c = spawn_city(&mut s, 1, "Redoubt", to);
    s.cities
        .get_mut(&c)
        .unwrap()
        .buildings
        .insert(BuildingKind::Walls);
    let u_first = spawn_unit(&mut s, 0, UnitKind::Spearman, to.neighbor(0));
    let u_second = spawn_unit(&mut s, 0, UnitKind::Spearman, to.neighbor(1));
    s.units.get_mut(&u_first).unwrap().hp = 80;
    s.units.get_mut(&u_second).unwrap().hp = 80;
    let v = view_of(s.clone(), 0);
    // Equal HP: lower id (`u_first`) draws city fire; `u_second` sees city-fire-elsewhere.
    let f1 = forecast_attack_mode(&v, u_first, to, AttackMode::Melee).unwrap();
    let f2 = forecast_attack_mode(&v, u_second, to, AttackMode::Melee).unwrap();
    let c1 = fight_card(&v, unit_view(&v, u_first), to, &f1, None, 0);
    let c2 = fight_card(&v, unit_view(&v, u_second), to, &f2, None, 0);
    assert!(note(&c1, "city-fire").is_some());
    assert!(note(&c2, "city-fire-elsewhere").is_some());

    // Lower HP overrides higher id: `u_second` at 40 HP now draws city fire.
    s.units.get_mut(&u_second).unwrap().hp = 40;
    let v2 = view_of(s, 0);
    let f1 = forecast_attack_mode(&v2, u_first, to, AttackMode::Melee).unwrap();
    let f2 = forecast_attack_mode(&v2, u_second, to, AttackMode::Melee).unwrap();
    let c1 = fight_card(&v2, unit_view(&v2, u_first), to, &f1, None, 0);
    let c2 = fight_card(&v2, unit_view(&v2, u_second), to, &f2, None, 0);
    assert!(note(&c1, "city-fire-elsewhere").is_some());
    assert!(note(&c2, "city-fire").is_some());
}

#[test]
fn garrisoned_city_shielded_and_exposed_headlines_and_win_labels() {
    let (mut v, u, c, to) =
        city_fixture(Faction::India, Faction::Rome, "Epoch", UnitKind::Spearman);
    let base = BattleForecast {
        attacker_strength: breakdown(20, &[("Spearman", 20)]),
        defender_strength: breakdown(16, &[("City", 16)]),
        expected_damage_to_attacker: 25,
        expected_damage_to_defender: 34,
        defender_hp: 200,
        ..sample_forecast()
    };

    // Shielded garrison: city takes damage first, then garrison.
    let shielded = BattleForecast {
        garrison: Some(GarrisonForecast {
            unit: UnitId(99),
            owner: PlayerId(1),
            kind: UnitKind::Archer,
            hp: 100,
            shielded: true,
        }),
        ..base.clone()
    };
    let melee = fight_card(&v, unit_view(&v, u), to, &shielded, None, 0);
    assert_eq!(
        note(&melee, "garrison"),
        Some(
            "Epoch takes damage first, then its Archer garrison. A melee attacker captures if the garrison falls."
        )
    );
    let shot = fight_card(
        &v,
        unit_view(&v, u),
        to,
        &BattleForecast {
            ranged: true,
            expected_damage_to_attacker: 0,
            ..shielded.clone()
        },
        None,
        0,
    );
    assert_eq!(
        note(&shot, "garrison"),
        Some("Epoch takes damage first, then its Archer garrison.")
    );
    // Win chance 100 on shielded garrison drops city to 0 health, not capture.
    let drop_city = fight_card(
        &v,
        unit_view(&v, u),
        to,
        &BattleForecast {
            win_chance: 100,
            ..shielded
        },
        None,
        0,
    );
    assert_eq!(drop_city.title, "You will drop Epoch to 0 health");

    // Exposed garrison (city at 0 HP): melee captures on kill, shot hits garrison.
    v.cities.iter_mut().find(|x| x.id == c).unwrap().hp = 0;
    let exposed = BattleForecast {
        defender_hp: 60,
        garrison: Some(GarrisonForecast {
            unit: UnitId(99),
            owner: PlayerId(1),
            kind: UnitKind::Spearman,
            hp: 60,
            shielded: false,
        }),
        ..base
    };
    let exp_melee = fight_card(&v, unit_view(&v, u), to, &exposed, None, 0);
    assert_eq!(
        note(&exp_melee, "garrison"),
        Some(
            "Epoch has fallen: you fight its Spearman garrison (60 health), and destroying it captures the city."
        )
    );
    let exp_shot = fight_card(
        &v,
        unit_view(&v, u),
        to,
        &BattleForecast {
            ranged: true,
            expected_damage_to_attacker: 0,
            ..exposed.clone()
        },
        None,
        0,
    );
    assert_eq!(
        note(&exp_shot, "garrison"),
        Some("Epoch has fallen: this shot hits its Spearman garrison (60 health).")
    );
    let exp_win = fight_card(
        &v,
        unit_view(&v, u),
        to,
        &BattleForecast {
            win_chance: 100,
            ..exposed
        },
        None,
        0,
    );
    assert_eq!(exp_win.title, "You will capture Epoch");
}

#[test]
fn walls_absorption_split_and_pooled_walls_and_garrison_whole_fight() {
    // Switzerland enemy -> "Alpine Redoubt".
    let (mut v, u, c, to) = city_fixture(
        Faction::India,
        Faction::Switzerland,
        "Larissa",
        UnitKind::Archer,
    );
    assert_eq!(walls_name(&v, city_view(&v, c)), "Alpine Redoubt");
    v.cities.iter_mut().find(|x| x.id == c).unwrap().hp = 150;

    let f = BattleForecast {
        ranged: true,
        expected_damage_to_attacker: 0,
        expected_damage_to_defender: 24,
        defender_hp: 150,
        walls: Some(WallsForecast {
            tier: 1,
            covered: 0,
            percent: 80,
            built_in: false,
            hp: 60,
            max_hp: 100,
            expected_damage: 24,
            break_chance: 0,
        }),
        ..sample_forecast()
    };
    // All 24 absorbed by Walls -> city health stays 150.
    let m = fight_card(&v, unit_view(&v, u), to, &f, None, 0);
    assert_eq!(m.numbers.walls, 24);
    assert_eq!(m.them.as_ref().unwrap().after, 150);
    assert!(
        m.why
            .detail
            .text
            .contains("Larissa's Alpine Redoubt loses 24 health"),
        "{}",
        m.why.detail.text
    );
    assert!(!m.why.detail.text.contains("city loses"));

    // 30 dealt -> 24 to Walls, 6 to city health (150 -> 144).
    let through = fight_card(
        &v,
        unit_view(&v, u),
        to,
        &BattleForecast {
            expected_damage_to_defender: 30,
            ..f.clone()
        },
        None,
        0,
    );
    assert_eq!(through.them.as_ref().unwrap().after, 144);
    assert!(
        through
            .why
            .detail
            .text
            .contains("Larissa's Alpine Redoubt loses 24 health and the city loses 6 health"),
        "{}",
        through.why.detail.text
    );

    // Pooled walls across 2 attacks (32 walls lost vs 16 alone).
    let pooled_assault = CityAssaultForecast {
        attacks: 2,
        city_hp: 150,
        city_hp_after: 150,
        walls_hp: 100,
        walls_hp_after: 68,
        walls_break_chance: 0,
        capture_chance: 0,
        can_capture: true,
        city_destroyed: false,
        liberated_to: None,
        garrison_at_risk: false,
        sack_gold: None,
        garrison: None,
        supporters: Vec::new(),
        shares: Vec::new(),
        reply: 0,
    };
    let alone_assault = CityAssaultForecast {
        attacks: 1,
        walls_hp_after: 84,
        ..pooled_assault.clone()
    };
    let f_half = BattleForecast {
        ranged: false,
        expected_damage_to_defender: 16,
        walls: Some(WallsForecast {
            tier: 1,
            covered: 0,
            percent: 50,
            built_in: false,
            hp: 100,
            max_hp: 100,
            expected_damage: 16,
            break_chance: 0,
        }),
        ..sample_forecast()
    };
    let c_alone = fight_card(&v, unit_view(&v, u), to, &f_half, Some(&alone_assault), 0);
    assert_eq!(c_alone.numbers.walls, 16);
    assert!(
        c_alone
            .why
            .detail
            .text
            .contains("Alpine Redoubt loses 16 health")
    );
    let c_both = fight_card(&v, unit_view(&v, u), to, &f_half, Some(&pooled_assault), 0);
    assert_eq!(c_both.numbers.walls, 32);
    assert!(
        c_both
            .why
            .detail
            .text
            .ends_with("Your attacks take 32 health from the Alpine Redoubt."),
        "{}",
        c_both.why.detail.text
    );

    // T187 Lugano: headline follows the whole fight (city drops to 0, garrison holds -> NOT a win).
    let (mut vl, ul, cl, tol) =
        city_fixture(Faction::India, Faction::Rome, "Lugano", UnitKind::Spearman);
    vl.cities.iter_mut().find(|x| x.id == cl).unwrap().hp = 5;
    let f_lug = BattleForecast {
        win_chance: 100,
        expected_damage_to_attacker: 21,
        expected_damage_to_defender: 5,
        defender_hp: 5,
        garrison: Some(GarrisonForecast {
            unit: UnitId(99),
            owner: PlayerId(1),
            kind: UnitKind::Spearman,
            hp: 100,
            shielded: true,
        }),
        ..sample_forecast()
    };
    let held_garrison = CityAssaultForecast {
        attacks: 2,
        city_hp: 40,
        city_hp_after: 0,
        walls_hp: 0,
        walls_hp_after: 0,
        walls_break_chance: 0,
        capture_chance: 0,
        can_capture: true,
        city_destroyed: false,
        liberated_to: None,
        garrison_at_risk: false,
        sack_gold: None,
        garrison: Some(AssaultGarrison {
            unit: UnitId(99),
            owner: PlayerId(1),
            kind: UnitKind::Spearman,
            hp: 100,
            hp_after: 61,
            destroyed_chance: 0,
            carried: 31,
        }),
        supporters: Vec::new(),
        shares: Vec::new(),
        reply: 10,
    };
    let card_held = fight_card(
        &vl,
        unit_view(&vl, ul),
        tol,
        &f_lug,
        Some(&held_garrison),
        0,
    );
    assert_eq!(card_held.mark, Mark::Survive);
    assert_eq!(card_held.numbers.win, 0);
    let block = card_held.why.block.as_ref().unwrap();
    assert_eq!(
        block.title,
        "The whole fight at Lugano: 2 attacks this turn"
    );
    assert_eq!(
        block.result.text,
        "Lugano is not captured this turn: its Spearman garrison survives with 61 health."
    );
    assert_eq!(block.result.tone, Tone::Bad);
    // Carried damage note shows total loss + carried portion.
    let g_row = block
        .rows
        .iter()
        .find(|r| r.label == "Spearman garrison")
        .unwrap();
    assert_eq!(
        g_row.note.as_deref(),
        Some("−39 health, 31 of it from the hit that emptied the city")
    );

    // Untouched garrison says "takes no damage", not "survives with 100 health" (#2696).
    let mut untouched = held_garrison.clone();
    untouched.garrison.as_mut().unwrap().hp_after = 100;
    untouched.garrison.as_mut().unwrap().carried = 0;
    let card_untouched = fight_card(&vl, unit_view(&vl, ul), tol, &f_lug, Some(&untouched), 0);
    assert_eq!(
        card_untouched.why.block.as_ref().unwrap().result.text,
        "Lugano is not captured this turn: its Spearman garrison takes no damage."
    );

    // Captured & Homecoming & Celtic Sack.
    let mut fallen = held_garrison.clone();
    fallen.capture_chance = 100;
    fallen.garrison.as_mut().unwrap().hp_after = 0;
    fallen.garrison.as_mut().unwrap().destroyed_chance = 100;
    fallen.garrison.as_mut().unwrap().carried = 100;
    let card_taken = fight_card(&vl, unit_view(&vl, ul), tol, &f_lug, Some(&fallen), 0);
    assert_eq!((card_taken.mark, card_taken.numbers.win), (Mark::Win, 100));
    assert_eq!(
        card_taken.why.block.as_ref().unwrap().result.text,
        "Lugano is captured this turn."
    );
    assert_eq!(
        card_taken
            .why
            .block
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .find(|r| r.label == "Spearman garrison")
            .unwrap()
            .note
            .as_deref(),
        Some("−100 health, from the hit that emptied the city; destroyed")
    );

    // Homecoming (you founded Lugano).
    vl.cities.iter_mut().find(|x| x.id == cl).unwrap().founder = Some(PlayerId(0));
    let card_home = fight_card(&vl, unit_view(&vl, ul), tol, &f_lug, Some(&fallen), 0);
    assert_eq!(
        card_home.why.block.as_ref().unwrap().result.text,
        "Lugano is captured this turn, with its full population."
    );
    assert_eq!(
        card_home.line.as_deref(),
        Some("It keeps its full population (you founded it).")
    );

    // A friend's city goes back to them: no upkeep, VP or homecoming.
    let mut s3 = game_with(
        &[0, 1, 2],
        &[Faction::India, Faction::Rome, Faction::Switzerland],
        RelationState::War,
    );
    s3.setup.rule_experiments.limited_wars = true;
    for r in &mut s3.diplomacy.as_mut().unwrap().relations {
        if (r.a, r.b) == (TeamId(0), TeamId(2)) {
            r.state = RelationState::Alliance;
        }
    }
    let c3 = spawn_city(&mut s3, 1, "Lugano", tol);
    s3.cities.get_mut(&c3).unwrap().occupied_from = Some(PlayerId(2));
    let u3 = spawn_unit(&mut s3, 0, UnitKind::Spearman, tol.neighbor(3));
    let v3 = view_of(s3, 0);
    let mut freed = fallen.clone();
    freed.liberated_to = Some(PlayerId(2));
    let card_freed = fight_card(&v3, unit_view(&v3, u3), tol, &f_lug, Some(&freed), 0);
    assert_eq!(card_freed.title, "You will free Lugano");
    assert_eq!(
        card_freed.why.block.as_ref().unwrap().result.text,
        "You free Lugano. It returns to Switzerland."
    );
    assert_eq!(
        card_freed.line.as_deref(),
        Some("It returns to Switzerland.")
    );
    assert!(note(&card_freed, "upkeep").is_none() && note(&card_freed, "capital-vp").is_none());

    // Celtic sack.
    vl.cities.iter_mut().find(|x| x.id == cl).unwrap().founder = Some(PlayerId(1));
    let f_sack = BattleForecast {
        sack_gold: Some(180),
        ..f_lug
    };
    let old = fight_card(&vl, unit_view(&vl, ul), tol, &f_sack, Some(&fallen), 0);
    assert!(old.line.is_none() && note(&old, "sack").is_none());
    let pending = fight_card(&vl, unit_view(&vl, ul), tol, &f_sack, None, 1);
    assert!(pending.line.is_none() && note(&pending, "sack").is_none());
    fallen.sack_gold = Some(120);
    let card_sack = fight_card(&vl, unit_view(&vl, ul), tol, &f_sack, Some(&fallen), 0);
    assert_eq!(card_sack.title, "You will sack Lugano");
    assert_eq!(
        card_sack.line.as_deref(),
        Some("The city burns: +120 Gold.")
    );
    assert_eq!(
        card_sack.why.block.as_ref().unwrap().result.text,
        "Lugano is sacked this turn."
    );
    let mut held_garrison = held_garrison;
    held_garrison.sack_gold = Some(120);
    let card_sack_held = fight_card(
        &vl,
        unit_view(&vl, ul),
        tol,
        &f_sack,
        Some(&held_garrison),
        0,
    );
    assert_eq!(
        card_sack_held.why.block.as_ref().unwrap().result.text,
        "Lugano is not sacked this turn: its Spearman garrison survives with 61 health."
    );

    assert_eq!(note_tone(&card_sack_held, "sack"), Some(Tone::Plain));
    assert_eq!(
        note(&card_sack_held, "sack"),
        Some("If you take the city, it burns for +120 Gold (60 per population).")
    );
    assert!(card_sack_held.line.is_none() && note(&card_sack_held, "upkeep").is_none());
    // The shot has no individual reward. The assault supplies it for both selections.
    vl.players
        .iter_mut()
        .find(|p| p.id == vl.me)
        .unwrap()
        .faction = Faction::Celts;
    vl.cities
        .iter_mut()
        .find(|x| x.id == cl)
        .unwrap()
        .original_capital = false;
    let shot = BattleForecast {
        ranged: true,
        sack_gold: None,
        ..f_sack
    };
    let card_shot = fight_card(&vl, unit_view(&vl, ul), tol, &shot, Some(&fallen), 0);
    assert_eq!(card_shot.line, card_sack.line);
    assert_eq!(note(&card_shot, "sack"), note(&card_sack, "sack"));
    assert_eq!(
        card_shot.why.block.as_ref().unwrap().result.text,
        "Lugano is sacked this turn."
    );
}

#[test]
fn walls_line_siege_cover_tech_hints_and_built_in_siege() {
    let (mut v, u, _, to) = city_fixture(
        Faction::India,
        Faction::Athens,
        "Athens",
        UnitKind::Spearman,
    );
    let wall_note = |view: &PlayerView, walls: WallsForecast, dealt: i32| {
        let f = BattleForecast {
            expected_damage_to_defender: dealt,
            walls: Some(walls),
            ..sample_forecast()
        };
        let c = fight_card(view, unit_view(view, u), to, &f, None, 0);
        (
            note(&c, "walls").map(str::to_string),
            note_tone(&c, "walls"),
        )
    };

    // No Siege tech researched: no "or 36 with Siege".
    v.research.known.clear();
    assert_eq!(
        wall_note(
            &v,
            WallsForecast {
                tier: 1,
                covered: 0,
                percent: 50,
                built_in: false,
                hp: 100,
                max_hp: 100,
                expected_damage: 18,
                break_chance: 0,
            },
            18
        ),
        (
            Some("Level I Walls halve this hit.".into()),
            Some(Tone::Plain)
        )
    );

    // With Mathematics researched (siege_tier >= 1): shows "18 damage, or 36 with Siege".
    v.research.known.push(TechId::Mathematics);
    assert_eq!(
        wall_note(
            &v,
            WallsForecast {
                tier: 1,
                covered: 0,
                percent: 50,
                built_in: false,
                hp: 100,
                max_hp: 100,
                expected_damage: 18,
                break_chance: 0,
            },
            18
        ),
        (
            Some("Level I Walls halve this hit: 18 damage, or 36 with Siege.".into()),
            Some(Tone::Plain)
        )
    );

    // 100% uncovered -> air strike note.
    assert_eq!(
        wall_note(
            &v,
            WallsForecast {
                tier: 1,
                covered: 0,
                percent: 100,
                built_in: false,
                hp: 100,
                max_hp: 100,
                expected_damage: 18,
                break_chance: 0,
            },
            18
        ),
        (
            Some("Athens's Walls don't halve air strikes.".into()),
            Some(Tone::Plain)
        )
    );

    // Partial Siege cover (tier 2, covered 1 -> 75%): names Machinery; if breaking, drops tech hint (#2539).
    assert_eq!(
        wall_note(
            &v,
            WallsForecast {
                tier: 2,
                covered: 1,
                percent: 75,
                built_in: false,
                hp: 150,
                max_hp: 150,
                expected_damage: 27,
                break_chance: 0,
            },
            27
        ),
        (
            Some("Level II Walls: Siege does full damage only up to level I, so 75% damage to them. Machinery reaches level II.".into()),
            Some(Tone::Plain)
        )
    );
    assert_eq!(
        wall_note(
            &v,
            WallsForecast {
                tier: 2,
                covered: 1,
                percent: 75,
                built_in: false,
                hp: 20,
                max_hp: 150,
                expected_damage: 27,
                break_chance: 100,
            },
            27
        ),
        (
            Some("Level II Walls: Siege does full damage only up to level I, so 75% damage to them. This hit breaks them.".into()),
            Some(Tone::Plain)
        )
    );

    // Full Siege cover & built-in Industrial Siege -> Tone::Good.
    assert_eq!(
        wall_note(
            &v,
            WallsForecast {
                tier: 1,
                covered: 1,
                percent: 100,
                built_in: false,
                hp: 100,
                max_hp: 100,
                expected_damage: 36,
                break_chance: 0,
            },
            36
        ),
        (
            Some("Level I Walls: Siege does full damage to them.".into()),
            Some(Tone::Good)
        )
    );
    assert_eq!(
        wall_note(
            &v,
            WallsForecast {
                tier: 1,
                covered: 4,
                percent: 100,
                built_in: true,
                hp: 100,
                max_hp: 100,
                expected_damage: 36,
                break_chance: 0,
            },
            36
        ),
        (
            Some("Level I Walls: built-in Siege does full damage to them.".into()),
            Some(Tone::Good)
        )
    );

    // Core `built_in_siege`, `siege_cover`, and `wall_damage_percent` parity.
    for kind in [
        UnitKind::Rifleman,
        UnitKind::Cavalry,
        UnitKind::FieldCannon,
        UnitKind::Infantry,
        UnitKind::Tank,
        UnitKind::Artillery,
    ] {
        assert!(built_in_siege(kind), "{kind:?}");
        let expected_cover = if matches!(
            kind,
            UnitKind::Infantry | UnitKind::Tank | UnitKind::Artillery
        ) {
            6
        } else {
            4
        };
        assert_eq!(siege_cover(kind, None), expected_cover, "{kind:?}");
        assert_eq!(wall_damage_percent(3, siege_cover(kind, None), false), 100);
    }
    let three_techs: KindSet<TechId> = [TechId::Mathematics, TechId::Machinery, TechId::Metallurgy]
        .into_iter()
        .collect();
    let two_techs: KindSet<TechId> = [TechId::Mathematics, TechId::Machinery]
        .into_iter()
        .collect();
    for kind in [
        UnitKind::Spearman,
        UnitKind::Musketman,
        UnitKind::Arquebusier,
        UnitKind::Cuirassier,
    ] {
        assert!(!built_in_siege(kind), "{kind:?}");
        assert_eq!(siege_cover(kind, None), 0);
        assert_eq!(siege_cover(kind, Some(&two_techs)), 2);
    }
    assert!(!built_in_siege(UnitKind::Bomber));
    assert_eq!(siege_cover(UnitKind::Bomber, Some(&three_techs)), 0);
    assert!(!built_in_siege(UnitKind::Scout));
}

#[test]
fn occupation_lock_last_city_rebel_warning_and_frozen_city_decisions() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::India, Faction::Inca],
        RelationState::War,
    );
    let my_city = spawn_city(&mut s, 0, "Agra", hex(1, 1));
    let to = hex(6, 5);
    let enemy_city = spawn_city(&mut s, 1, "Lastholt", to);
    let second_enemy = spawn_city(&mut s, 1, "Cusco", hex(10, 5));
    let attacker = spawn_unit(&mut s, 0, UnitKind::Spearman, to.neighbor(3));
    let mut v = view_of(s, 0);

    // Frozen own city is never offered in pending_decisions.
    assert!(
        pending_decisions(&v, &[])
            .iter()
            .any(|d| matches!(d, Decision::City { id, .. } if *id == my_city))
    );
    v.cities
        .iter_mut()
        .find(|c| c.id == my_city)
        .unwrap()
        .occupation_lock = Some(PlayerId(1));
    assert!(
        !pending_decisions(&v, &[])
            .iter()
            .any(|d| matches!(d, Decision::City { id, .. } if *id == my_city))
    );

    // Capture forecast warns of occupation lock when rival has >= 2 cities.
    v.cities
        .iter_mut()
        .find(|c| c.id == enemy_city)
        .unwrap()
        .occupation_lock = Some(PlayerId(1));
    let f_cap = BattleForecast {
        win_chance: 100,
        expected_damage_to_attacker: 0,
        expected_damage_to_defender: 0,
        defender_hp: 0,
        ..sample_forecast()
    };
    let taken = CityAssaultForecast {
        attacks: 1,
        city_hp: 0,
        city_hp_after: 0,
        walls_hp: 0,
        walls_hp_after: 0,
        walls_break_chance: 0,
        capture_chance: 100,
        can_capture: true,
        city_destroyed: false,
        liberated_to: None,
        garrison_at_risk: false,
        sack_gold: None,
        garrison: None,
        supporters: Vec::new(),
        shares: Vec::new(),
        reply: 0,
    };
    let locked = fight_card(&v, unit_view(&v, attacker), to, &f_cap, Some(&taken), 0);
    assert_eq!(
        note(&locked, "lock"),
        Some("Your Spearman stays as Lastholt's garrison until Peace.")
    );
    assert_eq!(
        locked.warn.as_deref(),
        Some("Your unit stays in Lastholt as its garrison until Peace with the Inca.")
    );
    assert!(note(&locked, "last-city").is_none());

    // Not shown if capture_chance == 0, !can_capture, or assault is None.
    assert!(
        note(
            &fight_card(
                &v,
                unit_view(&v, attacker),
                to,
                &f_cap,
                Some(&CityAssaultForecast {
                    capture_chance: 0,
                    ..taken.clone()
                }),
                0
            ),
            "lock"
        )
        .is_none()
    );
    assert!(
        note(
            &fight_card(
                &v,
                unit_view(&v, attacker),
                to,
                &f_cap,
                Some(&CityAssaultForecast {
                    can_capture: false,
                    ..taken.clone()
                }),
                0
            ),
            "lock"
        )
        .is_none()
    );
    assert!(
        note(
            &fight_card(&v, unit_view(&v, attacker), to, &f_cap, None, 0),
            "lock"
        )
        .is_none()
    );

    // Last city (cities == 1): elimination warning replaces occupation lock warning!
    v.players[1].cities = 1;
    let last_card = fight_card(&v, unit_view(&v, attacker), to, &f_cap, Some(&taken), 0);
    assert_eq!(
        note(&last_card, "last-city"),
        Some(
            "Taking Lastholt eliminates the Inca. Their army turns barbarian and raids the cities taken from them."
        )
    );
    assert!(note(&last_card, "lock").is_none());

    // Unmet rival stays unnamed (#2805).
    let mut unmet = v.clone();
    unmet.diplomacy.met.clear();
    unmet.diplomacy.relations.clear();
    let unmet_card = fight_card(
        &unmet,
        unit_view(&unmet, attacker),
        to,
        &f_cap,
        Some(&taken),
        0,
    );
    assert_eq!(
        note(&unmet_card, "last-city"),
        Some(
            "Taking Lastholt eliminates an unknown empire. Their army turns barbarian and raids the cities taken from them."
        )
    );

    // Celts viewer: rebel army leaves the Celts alone.
    v.players[0].faction = Faction::Celts;
    let celts_card = fight_card(&v, unit_view(&v, attacker), to, &f_cap, Some(&taken), 0);
    assert_eq!(
        note(&celts_card, "last-city"),
        Some(
            "Taking Lastholt eliminates the Inca. Their army turns barbarian, but leaves the Celts alone."
        )
    );

    // unit_look (rival unit) occupation lock line names met people with "the" and hides unmet.
    // Use a distinct third player (Rome, PlayerId(2)) as the garrison owner and keep Rome known,
    // varying only whether the viewer knows the occupation opponent (Inca, PlayerId(1)), so
    // looking up the unit owner by mistake fails both assertions.
    // Note: when `occupation_lock == Some(view.me)`, Rust `look::unit_look` currently names the
    // viewer's faction ("India") rather than lowercase "you" (TS #2104 parity gap, documented in PR).
    let mut s_lock = game_with(
        &[0, 1, 2],
        &[Faction::India, Faction::Inca, Faction::Rome],
        RelationState::War,
    );
    let _agra = spawn_city(&mut s_lock, 2, "Agra", hex(1, 1));
    let _viewer_scout = spawn_unit(&mut s_lock, 0, UnitKind::Scout, hex(2, 1));
    let held_id = spawn_unit(&mut s_lock, 2, UnitKind::Spearman, hex(1, 1));
    let mut locked_v = view_of(s_lock, 0);
    let held = locked_v.units.iter_mut().find(|u| u.id == held_id).unwrap();
    assert_eq!(held.owner, PlayerId(2));
    held.occupation_lock = Some(PlayerId(1));
    let look_met = legatum_client::look::unit_look(&locked_v, held_id).unwrap();
    assert!(
        look_met
            .lines
            .iter()
            .any(|l| l.text == "Stays as Agra's garrison until Peace with the Inca."),
        "{:?}",
        look_met.lines
    );
    let mut look_unmet_v = locked_v.clone();
    look_unmet_v.diplomacy.met.retain(|&t| t != TeamId(1));
    look_unmet_v
        .diplomacy
        .relations
        .retain(|r| r.a != TeamId(1) && r.b != TeamId(1));
    assert!(look_unmet_v.diplomacy.met.contains(&TeamId(2)));
    assert!(!look_unmet_v.diplomacy.met.contains(&TeamId(1)));
    let look_unmet = legatum_client::look::unit_look(&look_unmet_v, held_id).unwrap();
    assert!(
        look_unmet
            .lines
            .iter()
            .any(|l| l.text == "Stays as Agra's garrison until Peace with an unknown empire."),
        "{:?}",
        look_unmet.lines
    );
    let _ = second_enemy;
}

#[test]
fn pooled_city_shared_counterattack_and_city_fire_health_split() {
    let (mut v, u, c, to) = city_fixture(
        Faction::India,
        Faction::Rome,
        "Ambracia",
        UnitKind::Spearman,
    );
    v.cities.iter_mut().find(|x| x.id == c).unwrap().walls = true;

    let fire_dmg = damage(26, 20, 100);
    let f = BattleForecast {
        attacker_strength: breakdown(20, &[("Spearman", 20)]),
        defender_strength: breakdown(26, &[("City", 26)]),
        expected_damage_to_attacker: fire_dmg,
        expected_damage_to_defender: damage(20, 26, 100),
        attacker_hp: 100,
        defender_hp: 200,
        city_strike: Some(CityStrikeForecast {
            city: c,
            damage: fire_dmg,
            city_strength: breakdown(26, &[]),
            attacker_defense: breakdown(20, &[]),
        }),
        ..sample_forecast()
    };
    let fire = city_fire_outcome(&f, Faction::India, UnitKind::Spearman).unwrap();
    let make_assault = |reply: i32| CityAssaultForecast {
        attacks: 2,
        city_hp: 200,
        city_hp_after: 150,
        walls_hp: 0,
        walls_hp_after: 0,
        walls_break_chance: 0,
        capture_chance: 0,
        can_capture: true,
        city_destroyed: false,
        liberated_to: None,
        garrison_at_risk: false,
        sack_gold: None,
        garrison: None,
        supporters: Vec::new(),
        shares: vec![
            legatum_core::forecast::AssaultShare {
                unit: u,
                kind: UnitKind::Spearman,
                air: false,
                ranged: false,
                walls: 0,
                city_hp: 25,
                defenders: 0,
                population: 0,
                intercepted: false,
            },
            legatum_core::forecast::AssaultShare {
                unit: UnitId(999),
                kind: UnitKind::Spearman,
                air: false,
                ranged: false,
                walls: 0,
                city_hp: 25,
                defenders: 0,
                population: 0,
                intercepted: false,
            },
        ],
        reply,
    };

    // Shared reply 17 after city fire: health split sums exactly to total loss.
    let a17 = make_assault(17);
    let card17 = fight_card(&v, unit_view(&v, u), to, &f, Some(&a17), 0);
    assert_eq!(card17.you.as_ref().unwrap().after, 100 - fire.fire - 17);
    assert_eq!(
        note(&card17, "counter"),
        Some(
            format!(
                "1 other unit also attacks, so you share the counterattack: 17 health, not {}.",
                fire.attack
            )
            .as_str()
        )
    );
    let split17: Vec<(&str, i32)> = card17.why.health[0]
        .split
        .iter()
        .map(|p| (p.label, p.value))
        .collect();
    assert_eq!(
        split17,
        vec![("City fire", fire.fire), ("Counterattack", 17)]
    );

    // Lethal combined fire + reply -> Mark::Loss.
    let a_dead = make_assault(100 - fire.fire);
    let card_dead = fight_card(&v, unit_view(&v, u), to, &f, Some(&a_dead), 0);
    assert_eq!(card_dead.mark, Mark::Loss);
    assert_eq!(card_dead.you.as_ref().unwrap().after, 0);

    // Reply >= full counter omits "not N".
    let a_more = make_assault(fire.attack + 5);
    let card_more = fight_card(&v, unit_view(&v, u), to, &f, Some(&a_more), 0);
    assert_eq!(
        note(&card_more, "counter"),
        Some(
            format!(
                "1 other unit also attacks, so you share the counterattack: {} health.",
                fire.attack + 5
            )
            .as_str()
        )
    );

    // Reply == 0 omits counter note and puts only City fire in split (#2114 review).
    let a_zero = make_assault(0);
    let card_zero = fight_card(&v, unit_view(&v, u), to, &f, Some(&a_zero), 0);
    assert!(note(&card_zero, "counter").is_none());
    let split0: Vec<(&str, i32)> = card_zero.why.health[0]
        .split
        .iter()
        .map(|p| (p.label, p.value))
        .collect();
    assert_eq!(split0, vec![("City fire", fire.fire)]);
}

#[test]
fn bombard_outrider_era_fortify_upkeep_later_and_alongside() {
    // Bombard empty camp & pop kill & city destruction (rules 141).
    let (mut v, u, c, to) = city_fixture(Faction::India, Faction::Rome, "Roma", UnitKind::Archer);
    let b_camp = fight_card(
        &v,
        unit_view(&v, u),
        to,
        &BattleForecast {
            ranged: true,
            bombard: Some(BombardForecast {
                camp: true,
                population: 0,
                population_lost: 0,
                destroys: true,
            }),
            ..sample_forecast()
        },
        None,
        0,
    );
    assert_eq!(
        (b_camp.mark, b_camp.verb, b_camp.title.as_str()),
        (Mark::Bombard, "Bombard", "Destroys the camp")
    );
    let b_pop = fight_card(
        &v,
        unit_view(&v, u),
        to,
        &BattleForecast {
            ranged: true,
            bombard: Some(BombardForecast {
                camp: false,
                population: 3,
                population_lost: 1,
                destroys: false,
            }),
            ..sample_forecast()
        },
        None,
        0,
    );
    assert_eq!(b_pop.title, "Kills 1 population");
    assert_eq!(
        b_pop.line.as_deref(),
        Some("Roma has 3 population; it will have 2.")
    );
    let b_dest = fight_card(
        &v,
        unit_view(&v, u),
        to,
        &BattleForecast {
            ranged: true,
            bombard: Some(BombardForecast {
                camp: false,
                population: 1,
                population_lost: 1,
                destroys: true,
            }),
            ..sample_forecast()
        },
        None,
        0,
    );
    assert_eq!(b_dest.title, "Destroys Roma");

    // Capital VP, city-heal stop, upkeep, no-city-fire notes.
    v.added_city_upkeep = 3;
    v.cities.iter_mut().find(|x| x.id == c).unwrap().hp = 120;
    let mut s_melee = game_with(
        &[0, 1],
        &[Faction::India, Faction::Rome],
        RelationState::War,
    );
    spawn_city(&mut s_melee, 0, "Agra", hex(1, 1));
    let roma = spawn_city(&mut s_melee, 1, "Roma", to);
    s_melee.cities.get_mut(&roma).unwrap().hp = 120;
    let spear = spawn_unit(&mut s_melee, 0, UnitKind::Spearman, to.neighbor(3));
    let mut vm = view_of(s_melee, 0);
    vm.added_city_upkeep = 3;
    let cm = fight_card(&vm, unit_view(&vm, spear), to, &sample_forecast(), None, 0);
    assert_eq!(note(&cm, "capital-vp"), Some("+1 VP while you hold Roma"));
    assert!(
        note(&cm, "upkeep")
            .unwrap()
            .contains("upkeep rises 3 Gold a turn (your 2nd city)")
    );
    assert!(note(&cm, "city-heal").unwrap().contains("stops its +"));
    assert!(
        note(&cm, "no-city-fire")
            .unwrap()
            .contains("cannot fire back")
    );

    // Field fight: outrider (at distance 2, Horseman can ride away), era outclass, and fortified archer.
    let mut sf = game_with(
        &[0, 1],
        &[Faction::India, Faction::Rome],
        RelationState::War,
    );
    let my_u = spawn_unit(&mut sf, 0, UnitKind::Spearman, hex(4, 5));
    let foe_h = hex(6, 5);
    spawn_unit(&mut sf, 1, UnitKind::Horseman, foe_h);
    let vf = view_of(sf, 0);
    let f_out = BattleForecast {
        attacker_strength: breakdown(20, &[("Spearman", 20)]),
        defender_strength: breakdown(24, &[("Horseman", 24)]),
        ..sample_forecast()
    };
    let c_out = fight_card(&vf, unit_view(&vf, my_u), foe_h, &f_out, None, 0);
    assert_eq!(
        note(&c_out, "outrider"),
        Some("If the Horseman moves this turn, it gets away.")
    );

    // Era outclass (Musketman outclasses Spearman) + fortified ranged defender (FieldCannon).
    let mut sf2 = game_with(
        &[0, 1],
        &[Faction::India, Faction::Rome],
        RelationState::War,
    );
    let my_s = spawn_unit(&mut sf2, 0, UnitKind::Spearman, hex(5, 5));
    spawn_unit(&mut sf2, 1, UnitKind::FieldCannon, foe_h);
    let vf2 = view_of(sf2, 0);
    let f_fort = BattleForecast {
        attacker_strength: breakdown(20, &[("Spearman", 20)]),
        defender_strength: breakdown(44, &[("Field Cannon", 40), ("Fortified", 4)]),
        defender_hp: 25,
        ..sample_forecast()
    };
    let c_fort = fight_card(&vf2, unit_view(&vf2, my_s), foe_h, &f_fort, None, 0);
    assert!(note(&c_fort, "era").unwrap().contains("newer"));
    assert!(
        note(&c_fort, "fortify")
            .unwrap()
            .contains("stays fortified (+4 strength)")
    );

    // later_card / later_line (2 turns vs 3 turns, city vs unit).
    assert_eq!(
        later_line(&vm, unit_view(&vm, spear), to, 2),
        "Your Spearman reaches Roma next turn and attacks then. This turn it only moves."
    );
    assert_eq!(
        later_line(&vf, unit_view(&vf, my_u), foe_h, 3),
        "Your Spearman reaches the enemy Horseman in 3 turns and attacks then. This turn it only moves."
    );
    let lc = later_card(&vm, unit_view(&vm, spear), to, 2);
    assert_eq!(
        (lc.mark, lc.verb, lc.title.as_str()),
        (Mark::Later, "Move", "No attack this turn")
    );

    // alongside: gathers ranged, air, and melee reaching this turn; skips self and distant melee.
    let mut sa = game_with(
        &[0, 1],
        &[Faction::India, Faction::Rome],
        RelationState::War,
    );
    let home = spawn_city(&mut sa, 0, "Agra", hex(1, 1));
    spawn_city(&mut sa, 1, "Roma", hex(6, 5));
    let u1 = spawn_unit(&mut sa, 0, UnitKind::Spearman, hex(5, 5));
    let u2 = spawn_unit(&mut sa, 0, UnitKind::Spearman, hex(5, 4));
    let u_far = spawn_unit(&mut sa, 0, UnitKind::Spearman, hex(1, 5));
    let arch = spawn_unit(&mut sa, 0, UnitKind::Archer, hex(4, 5));
    let plane = spawn_aircraft(&mut sa, home, UnitKind::Bomber);
    let va = view_of(sa, 0);
    let orders = [
        Order::MoveUnit {
            unit: u1,
            to: hex(6, 5),
        },
        Order::MoveUnit {
            unit: u2,
            to: hex(6, 5),
        },
        Order::MoveUnit {
            unit: u_far,
            to: hex(6, 5),
        },
        Order::RangedAttack {
            unit: arch,
            target: hex(6, 5),
        },
        Order::AirStrike {
            plane,
            target: hex(6, 5),
        },
    ];
    let others = alongside(&va, &orders, u1, hex(6, 5));
    assert_eq!(
        others,
        vec![
            AlongsideAttack {
                unit: u2,
                mode: AttackMode::Melee
            },
            AlongsideAttack {
                unit: arch,
                mode: AttackMode::Ranged
            },
            AlongsideAttack {
                unit: plane,
                mode: AttackMode::Ranged
            },
        ]
    );
}
