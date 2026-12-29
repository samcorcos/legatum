//! Parity tests for `legatum_client::report` ported from `app/src/format.test.ts`
//! (and the report section of `app/src/airWing.test.ts` / `app/src/deals.test.ts`).

mod common;

use common::{
    alliance_rel, breakdown, complete, game_with, hex, proposal, rel, spawn_aircraft, spawn_city,
    spawn_unit, view_of,
};
use legatum_client::report::{
    Category, ReportLine, Tone, UNKNOWN_EMPIRE, age_name, cap, format_events, plural_unit,
    thousands, with_article, with_the, wonder_lost_refund,
};
use legatum_core::diplomacy::{Betrayal, ProposalId, RelationState, TreatyKind, WarCall};
use legatum_core::event_visibility::{SpatialEvent, VisibleEvent};
use legatum_core::events::{Attacker, Defender, PursuitOutcome, TileContestRule};
use legatum_core::objectives::{Family, Levy, Objective};
use legatum_core::resources::{Resource, SupplyView};
use legatum_core::rules::movement::{
    ENEMIES_IN_THE_WAY, MOVE_STOPPED_PREFIX, OUTMATCHED_PREFIX, PEACE_BLOCK_PREFIX,
};
use legatum_core::view::{BarbarianCampView, EraView, ObjectiveView, PlayerView};
use legatum_core::*;

const PEACE_CITY_REASON: &str = "at Peace: foreign city occupied";

/// Standard 4-player fixture mirroring `format.test.ts`:
/// - P0 (team 0, Switzerland): viewer ("You")
/// - P1 (team 0, India): teammate ("India")
/// - P2 (team 1, Mongols): rival
/// - P3 (team 2, Rome): rival
///
/// With city id 1 ("Tithe Station") at (2, 2), unit 7 (Spearman, P0), unit 9 (Scout, P2).
fn base_view(factions: [Faction; 4], teams: [u8; 4]) -> (PlayerView, CityId, UnitId, UnitId) {
    let mut s = game_with(&teams, &factions, RelationState::War);
    let c = spawn_city(&mut s, 0, "Tithe Station", hex(2, 2));
    let u_me = spawn_unit(&mut s, 0, UnitKind::Spearman, hex(1, 1));
    let u_foe = spawn_unit(&mut s, 2, UnitKind::Scout, hex(3, 1));
    (view_of(s, 0), c, u_me, u_foe)
}

fn format_one(after: &PlayerView, event: Event) -> ReportLine {
    let lines = format_events(None, after, &complete(vec![event]));
    assert_eq!(lines.len(), 1, "expected 1 line, got: {lines:?}");
    lines.into_iter().next().unwrap()
}

fn sample_battle(attacker: UnitId, defender_unit: UnitId, at: Hex) -> Event {
    Event::Battle {
        attacker: Attacker::Unit(attacker),
        attacker_owner: PlayerId(0),
        defender: Defender::Unit {
            unit: defender_unit,
            owner: PlayerId(2),
            unit_kind: UnitKind::Scout,
        },
        at,
        attacker_at: None,
        attacker_strength: breakdown(20, &[("Spearman", 20)]),
        defender_strength: breakdown(8, &[("Scout", 5), ("Hills terrain", 5), ("Wounded", -2)]),
        damage_to_attacker: 12,
        damage_to_defender: 55,
        attacker_roll: 104,
        defender_roll: 96,
        attacker_hp_after: 88,
        defender_hp_after: 0,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
    }
}

#[test]
fn plural_people_verbs_and_possessives_agree() {
    let (v, city, _, _) = base_view(
        [
            Faction::Switzerland,
            Faction::India,
            Faction::Mongols,
            Faction::Rome,
        ],
        [0, 0, 1, 2],
    );
    let raze = |owner: u8| Event::CityRazeTick {
        city,
        owner: PlayerId(owner),
        from: PlayerId(0),
        at: hex(2, 2),
        population_left: 2,
        gold: 0,
    };
    assert!(
        format_one(&v, raze(2))
            .text
            .starts_with("The Mongols are razing")
    );
    assert!(format_one(&v, raze(3)).text.contains("Rome is razing"));

    assert_eq!(
        format_one(
            &v,
            Event::CapitalLost {
                player: PlayerId(2),
                capital: city,
                name: "Karakorum".into()
            }
        )
        .text,
        "The Mongols no longer hold the original capital Karakorum: −1 VP"
    );
    assert_eq!(
        format_one(
            &v,
            Event::CapitalLost {
                player: PlayerId(3),
                capital: city,
                name: "Roma".into()
            }
        )
        .text,
        "Rome no longer holds the original capital Roma: −1 VP"
    );
    assert_eq!(
        format_one(
            &v,
            Event::CapitalLost {
                player: PlayerId(0),
                capital: city,
                name: "Roma".into()
            }
        )
        .text,
        "You no longer hold the original capital Roma: −1 VP"
    );

    // WarJoined with plural and singular allies.
    let mut s = game_with(
        &[0, 1, 2, 3],
        &[
            Faction::Switzerland,
            Faction::Mongols,
            Faction::Athens,
            Faction::Sparta,
        ],
        RelationState::War,
    );
    // Turn 12 resolved, so `after.turn` is 13.
    s.turn = 13;
    let mut v2 = view_of(s, 0);
    v2.diplomacy.met.push(TeamId(4));
    let mut war = rel(2, 3, RelationState::War, 12);
    war.declarers = vec![TeamId(2)];
    assert!(
        format_one(
            &v2,
            Event::WarJoined {
                team: TeamId(2),
                ally: TeamId(1),
                relation: war.clone(),
            }
        )
        .text
        .contains("Athens joined the Mongols' war on Sparta")
    );
    let mut war2 = rel(1, 3, RelationState::War, 12);
    war2.declarers = vec![TeamId(1)];
    assert!(
        format_one(
            &v2,
            Event::WarJoined {
                team: TeamId(1),
                ally: TeamId(4),
                relation: war2,
            }
        )
        .text
        .contains("The Mongols joined Team 4's war on Sparta")
    );
}

#[test]
fn plural_peoples_take_the_in_diplomacy_and_victory_lines() {
    let s = game_with(
        &[0, 1, 2, 3, 4, 4],
        &[
            Faction::Switzerland,
            Faction::Mongols,
            Faction::Rome,
            Faction::Inca,
            Faction::Celts,
            Faction::Rome,
        ],
        RelationState::Peace,
    );
    let mut v = view_of(s, 0);
    // Keep team 2 as pure Rome and team 4 as Celts & Rome without twin seat suffix.
    v.players[2].name = "Rome".into();
    v.players[5].name = "Rome".into();

    let call = WarCall {
        id: ProposalId(1),
        ally: TeamId(1),
        team: TeamId(0),
        target: TeamId(3),
        created_turn: 7,
        respond_by: 9,
        alliance_version: 1,
        war_version: 1,
    };
    assert_eq!(
        format_one(&v, Event::CallToArms { call: call.clone() }).text,
        "The Mongols call you to arms against the Inca · answer by turn 9"
    );
    assert_eq!(
        format_one(
            &v,
            Event::CallToArms {
                call: WarCall {
                    ally: TeamId(2),
                    ..call.clone()
                }
            }
        )
        .text,
        "Rome calls you to arms against the Inca · answer by turn 9"
    );
    assert_eq!(
        format_one(
            &v,
            Event::CallToArms {
                call: WarCall {
                    ally: TeamId(4),
                    ..call
                }
            }
        )
        .text,
        "The Celts and Rome call you to arms against the Inca · answer by turn 9"
    );
    assert!(
        format_one(
            &v,
            Event::GameWon {
                team: TeamId(1),
                reason: String::new()
            }
        )
        .text
        .starts_with("The Mongols win")
    );
    assert!(
        format_one(
            &v,
            Event::GameWon {
                team: TeamId(2),
                reason: String::new()
            }
        )
        .text
        .starts_with("Rome wins")
    );
    assert!(
        format_one(
            &v,
            Event::VictoryHoldBroken {
                team: TeamId(3),
                vp: 9,
                target: 10,
                turns_held: 1,
            }
        )
        .text
        .starts_with("The Inca's hold on 10 VP")
    );
    let peace = rel(0, 1, RelationState::Peace, 5);
    assert_eq!(
        format_one(
            &v,
            Event::PeaceEstablished {
                relation: peace.clone()
            }
        )
        .text,
        "Peace: you and the Mongols · begins turn 5"
    );
    assert_eq!(
        format_one(
            &v,
            Event::PeaceEstablished {
                relation: rel(4, 3, RelationState::Peace, 5)
            }
        )
        .text,
        "Peace: the Celts and Rome, and the Inca · begins turn 5"
    );
    let mut offer = proposal(7, TreatyKind::Trade, 1, 2, 1, 4);
    offer.gold = 40;
    assert!(
        format_one(&v, Event::ProposalCreated { proposal: offer })
            .text
            .contains("from the Mongols to Rome · the Mongols offer 40 Gold")
    );
}

#[test]
fn plural_peoples_take_the_in_city_unit_and_elimination_lines() {
    let (mut v, city, u_me, _) = base_view(
        [
            Faction::Switzerland,
            Faction::Mongols,
            Faction::Inca,
            Faction::Rome,
        ],
        [0, 1, 2, 3],
    );
    v.cities.iter_mut().find(|c| c.id == city).unwrap().founder = Some(PlayerId(1));
    assert!(
        format_one(
            &v,
            Event::CityCaptured {
                city,
                from: PlayerId(1),
                to: PlayerId(0),
                bounty: None,
                walled: false,
            }
        )
        .text
        .starts_with("You captured Tithe Station from the Mongols")
    );
    assert!(
        format_one(
            &v,
            Event::CityCaptured {
                city,
                from: PlayerId(0),
                to: PlayerId(2),
                bounty: None,
                walled: false,
            }
        )
        .text
        .starts_with("The Inca captured Tithe Station from you")
    );
    assert!(
        format_one(
            &v,
            Event::UnitDestroyed {
                unit: u_me,
                owner: PlayerId(1),
                unit_kind: UnitKind::Spearman,
                at: hex(2, 2),
                unit_name: None,
            }
        )
        .text
        .starts_with("The Mongols' Spearman was destroyed")
    );
    assert_eq!(
        format_one(
            &v,
            Event::CityFounded {
                city,
                owner: PlayerId(3),
                name: "Roma".into(),
                at: hex(2, 2),
                veteran: false,
            }
        )
        .text,
        "Rome founded Roma"
    );

    // Elimination: plural vs singular verb and rebels agreement.
    assert_eq!(
        format_one(
            &v,
            Event::PlayerEliminated {
                player: PlayerId(1),
                rebels: 0
            }
        )
        .text,
        "The Mongols have been eliminated"
    );
    assert_eq!(
        format_one(
            &v,
            Event::PlayerEliminated {
                player: PlayerId(3),
                rebels: 0
            }
        )
        .text,
        "Rome has been eliminated"
    );
    assert_eq!(
        format_one(
            &v,
            Event::PlayerEliminated {
                player: PlayerId(3),
                rebels: 3
            }
        )
        .text,
        "Rome has been eliminated and 3 of its units became barbarian rebels"
    );
    assert_eq!(
        format_one(
            &v,
            Event::PlayerEliminated {
                player: PlayerId(1),
                rebels: 1
            }
        )
        .text,
        "The Mongols have been eliminated and 1 of their units became a barbarian rebel"
    );

    // WonderRaceLost for the player's own city reports the Gold refund.
    let lost = format_one(
        &v,
        Event::WonderRaceLost {
            city,
            owner: PlayerId(0),
            winner: PlayerId(3),
            building: BuildingKind::GreatLibrary,
            production: 30,
            gold: 15,
            active: true,
        },
    );
    assert!(
        lost.text.contains(". You got 15 Gold back"),
        "{}",
        lost.text
    );
}

#[test]
fn city_captures_retook_bounty_athens_and_tiles_reassigned() {
    let (mut v, city, _, _) = base_view(
        [
            Faction::Switzerland,
            Faction::India,
            Faction::Athens,
            Faction::Rome,
        ],
        [0, 0, 1, 2],
    );
    // Retaken by founder (P0 founded Tithe Station).
    let home = format_one(
        &v,
        Event::CityCaptured {
            city,
            from: PlayerId(2),
            to: PlayerId(0),
            bounty: None,
            walled: false,
        },
    );
    assert_eq!(
        home.text,
        "You retook Tithe Station from Athens with its full population"
    );

    // Founded by rival -> no "full population".
    v.cities.iter_mut().find(|c| c.id == city).unwrap().founder = Some(PlayerId(2));
    let taken = format_one(
        &v,
        Event::CityCaptured {
            city,
            from: PlayerId(2),
            to: PlayerId(0),
            bounty: None,
            walled: false,
        },
    );
    assert!(!taken.text.contains("full population"), "{}", taken.text);

    // Swiss bounty Gold.
    let bounty = format_one(
        &v,
        Event::CityCaptured {
            city,
            from: PlayerId(2),
            to: PlayerId(0),
            bounty: Some(168),
            walled: false,
        },
    );
    assert!(bounty.text.contains("168 Gold"), "{}", bounty.text);

    // Athens capture reward.
    v.cities.iter_mut().find(|c| c.id == city).unwrap().name = "Delphi".into();
    let athens = format_one(
        &v,
        Event::AthensCityCaptured {
            city,
            from: PlayerId(2),
            to: PlayerId(0),
        },
    );
    assert_eq!(athens.category, Category::Science);
    assert_eq!(athens.tone, Tone::Good);
    assert_eq!(
        athens.text,
        "Captured Delphi from Athens: you gain one free technology. Choose it."
    );

    // TilesReassigned.
    let mut s = game_with(
        &[0, 1],
        &[Faction::Sparta, Faction::Rome],
        RelationState::War,
    );
    let from = spawn_city(&mut s, 0, "Shizuoka", hex(2, 2));
    let to = spawn_city(&mut s, 0, "Sparta Colony 11", hex(7, 2));
    let mut v2 = view_of(s, 0);
    v2.diplomacy.met.push(TeamId(4));
    let handoff = format_one(
        &v2,
        Event::TilesReassigned {
            from,
            to,
            owner: PlayerId(0),
            tiles: vec![hex(4, 2), hex(5, 2)],
        },
    );
    assert_eq!(handoff.category, Category::Cities);
    assert_eq!(handoff.tone, Tone::Good);
    assert_eq!(handoff.at, Some(hex(4, 2)));
    assert_eq!(
        handoff.text,
        "Sparta Colony 11 took over 2 tiles from Shizuoka so it can work them"
    );
}

#[test]
fn faction_specific_names_in_production_purchases_and_losses() {
    let cases: &[(Faction, ProductionItem, &str)] = &[
        (
            Faction::Athens,
            ProductionItem::Building {
                building: BuildingKind::Library,
            },
            "Lyceum",
        ),
        (
            Faction::Germany,
            ProductionItem::Building {
                building: BuildingKind::Forge,
            },
            "Ruhr Foundry",
        ),
        (
            Faction::India,
            ProductionItem::Building {
                building: BuildingKind::Market,
            },
            "Revenue Office",
        ),
        (
            Faction::Mongols,
            ProductionItem::Unit {
                unit: UnitKind::Cataphract,
            },
            "Keshig",
        ),
        (
            Faction::Mongols,
            ProductionItem::Unit {
                unit: UnitKind::Horseman,
            },
            "Horseman",
        ),
        (
            Faction::Sparta,
            ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
            "Spartan Hoplite",
        ),
        (
            Faction::Byzantium,
            ProductionItem::Unit {
                unit: UnitKind::Pikeman,
            },
            "Tagmatic Soldier",
        ),
    ];

    for (faction, item, expected_name) in cases {
        let (v, city, _, u_foe) = base_view(
            [
                Faction::Switzerland,
                Faction::Switzerland,
                *faction,
                Faction::Rome,
            ],
            [0, 0, 1, 2],
        );
        let events = vec![
            Event::ProductionCompleted {
                city,
                owner: PlayerId(2),
                item: *item,
            },
            Event::ItemBought {
                city,
                owner: PlayerId(2),
                item: *item,
                gold: 80,
            },
            match *item {
                ProductionItem::Unit { unit } => Event::UnitDestroyed {
                    unit: u_foe,
                    owner: PlayerId(2),
                    unit_kind: unit,
                    at: hex(2, 2),
                    unit_name: None,
                },
                ProductionItem::Building { building } => Event::BuildingDismantled {
                    city,
                    owner: PlayerId(2),
                    building,
                    reason: "captured duplicate".into(),
                },
                _ => unreachable!(),
            },
        ];
        for e in events {
            let line = format_one(&v, e);
            assert!(
                line.text.contains(expected_name),
                "faction {faction:?} expected {expected_name:?} in {:?}",
                line.text
            );
        }
    }
}

#[test]
fn improvement_named_by_bearing_and_walls_upgrade_vs_repair() {
    let (v, city, _, _) = base_view(
        [
            Faction::Rome,
            Faction::India,
            Faction::Sparta,
            Faction::Athens,
        ],
        [0, 0, 1, 2],
    );
    let tile = hex(2, 2).neighbor(0);
    let mine = ProductionItem::Improvement {
        improvement: ImprovementKind::Mine,
        tile,
    };
    let done = format_one(
        &v,
        Event::ProductionCompleted {
            city,
            owner: PlayerId(0),
            item: mine,
        },
    );
    assert!(
        done.text
            .starts_with("Tithe Station completed Mine, 1\u{a0}tile\u{a0}"),
        "{}",
        done.text
    );
    assert!(
        !done.text.contains(',') || done.text.matches(',').count() == 1,
        "no coordinate comma: {}",
        done.text
    );
    let bought = format_one(
        &v,
        Event::ItemBought {
            city,
            owner: PlayerId(0),
            item: mine,
            gold: 80,
        },
    );
    assert!(
        bought.text.contains("bought Mine, 1\u{a0}tile\u{a0}")
            && bought.text.ends_with(" for 80 Gold"),
        "{}",
        bought.text
    );

    // UpgradeWalls: 0 -> 1 fortifies (+10%), 5 -> 5 repairs.
    let mut before = v.clone();
    let mut after = v.clone();
    // Use Athens (standard "Walls" name) for player 0.
    before.players[0].faction = Faction::Athens;
    after.players[0].faction = Faction::Athens;
    before
        .cities
        .iter_mut()
        .find(|c| c.id == city)
        .unwrap()
        .walls_upgrades = 0;
    after
        .cities
        .iter_mut()
        .find(|c| c.id == city)
        .unwrap()
        .walls_upgrades = 1;
    let item = ProductionItem::Building {
        building: BuildingKind::UpgradeWalls,
    };
    let fortified = format_events(
        Some(&before),
        &after,
        &complete(vec![Event::ProductionCompleted {
            city,
            owner: PlayerId(0),
            item,
        }]),
    );
    assert_eq!(
        fortified[0].text,
        "Tithe Station fortified its Walls (+10%)"
    );
    let bought_upgrade = format_events(
        Some(&before),
        &after,
        &complete(vec![Event::ItemBought {
            city,
            owner: PlayerId(0),
            item,
            gold: 480,
        }]),
    );
    assert_eq!(
        bought_upgrade[0].text,
        "Tithe Station bought Upgrade Walls (+10%) for 480 Gold"
    );

    before
        .cities
        .iter_mut()
        .find(|c| c.id == city)
        .unwrap()
        .walls_upgrades = 5;
    after
        .cities
        .iter_mut()
        .find(|c| c.id == city)
        .unwrap()
        .walls_upgrades = 5;
    let repaired = format_events(
        Some(&before),
        &after,
        &complete(vec![Event::ProductionCompleted {
            city,
            owner: PlayerId(0),
            item,
        }]),
    );
    assert_eq!(repaired[0].text, "Tithe Station repaired its Walls");
}

#[test]
fn victory_reports_reasons_plural_verbs_team_and_draw() {
    let s = game_with(
        &[0, 1, 2],
        &[Faction::Switzerland, Faction::India, Faction::Mongols],
        RelationState::War,
    );
    let v = view_of(s, 0);

    for (reason, expected) in [
        (
            "AI 2 held 13 of 12 VP for 7 turns",
            "India wins by holding 13 of 12 VP for 7 turns",
        ),
        (
            "AI 2 is the last team standing",
            "India wins as the last team standing",
        ),
        (
            "AI 2 holds the last capital: every rival's capital has fallen",
            "India wins by holding the last capital",
        ),
        (
            "AI 2 has the most VP (8) at the turn limit",
            "India wins with the most VP (8) at the turn limit",
        ),
        (
            "AI 2 held 10 of 10 VP for 10 turns in another mode",
            "India wins",
        ),
    ] {
        let line = format_one(
            &v,
            Event::GameWon {
                team: TeamId(1),
                reason: reason.into(),
            },
        );
        assert_eq!(line.text, expected);
        assert_eq!(line.tone, Tone::Bad);
    }

    // Plural people verb agreement.
    assert_eq!(
        format_one(
            &v,
            Event::GameWon {
                team: TeamId(2),
                reason: "AI 3 is the last team standing".into(),
            }
        )
        .text,
        "The Mongols win as the last team standing"
    );

    // Solo viewer vs 2-player team viewer.
    assert_eq!(
        format_one(
            &v,
            Event::GameWon {
                team: TeamId(0),
                reason: "Player 1 held 10 of 10 VP for 10 turns".into(),
            }
        )
        .text,
        "You win by holding 10 of 10 VP for 10 turns"
    );
    let s_coop = game_with(
        &[0, 0, 1],
        &[Faction::Switzerland, Faction::India, Faction::Rome],
        RelationState::War,
    );
    let v_coop = view_of(s_coop, 0);
    assert_eq!(
        format_one(
            &v_coop,
            Event::GameWon {
                team: TeamId(0),
                reason: "Ana B. & Ben is the last team standing".into(),
            }
        )
        .text,
        "Your team wins as the last team standing"
    );

    // Draw.
    assert_eq!(
        format_one(
            &v,
            Event::GameDrawn {
                reason: "tied at the turn limit".into()
            }
        )
        .text,
        "The game ends in a draw: tied at the turn limit"
    );
}

#[test]
fn alliance_treaty_betrayal_and_tile_buy_reports() {
    let (mut v, city, _, _) = base_view(
        [
            Faction::Switzerland,
            Faction::India,
            Faction::Sparta,
            Faction::Rome,
        ],
        [0, 0, 1, 2],
    );
    let relation = alliance_rel(0, 1, 3, 13);
    assert_eq!(
        format_one(
            &v,
            Event::TreatyActivated {
                relation: relation.clone()
            }
        )
        .text,
        "Alliance with Sparta signed · begins turn 3"
    );
    assert_eq!(
        format_one(
            &v,
            Event::TreatyActivated {
                relation: alliance_rel(1, 2, 3, 13)
            }
        )
        .text,
        "Alliance between Sparta and Rome signed · begins turn 3"
    );

    // TreatyPayment.
    let payment = Event::TreatyPayment {
        player: PlayerId(0),
        gold: 30,
        cause: "Alliance breach".into(),
        treaty_id: Some(7),
        effective_turn: 3,
    };
    let mine = format_one(&v, payment.clone());
    assert_eq!(mine.text, "Paid 30 Gold: Alliance breach");
    assert_eq!(mine.category, Category::Economy);
    assert_eq!(mine.tone, Tone::Bad);
    assert_eq!(mine.players, vec![PlayerId(0)]);
    let mate = format_one(
        &v,
        Event::TreatyPayment {
            player: PlayerId(1),
            gold: 60,
            cause: "Alliance breach".into(),
            treaty_id: Some(7),
            effective_turn: 3,
        },
    );
    assert_eq!(mate.text, "India paid 60 Gold: Alliance breach");
    assert_eq!(mate.tone, Tone::Bad);

    // TreatyEnded: who left (with an active Alliance in view so it says "Alliance").
    let mut v_allied = v.clone();
    v_allied.diplomacy.relations.push(relation.clone());
    let ended = |reason: &str| Event::TreatyEnded {
        treaty_id: 7,
        a: TeamId(0),
        b: TeamId(1),
        effective_turn: 20,
        reason: reason.into(),
    };
    let they_left = format_one(&v_allied, ended("P2 left the Alliance"));
    assert_eq!(
        they_left.text,
        "Sparta left the Alliance with you · turn 20"
    );
    assert_eq!(they_left.tone, Tone::Bad);
    let you_left = format_one(&v_allied, ended("P0 & P1 left the Alliance"));
    assert_eq!(you_left.text, "You left the Alliance with Sparta · turn 20");
    assert_eq!(you_left.tone, Tone::Neutral);
    assert_eq!(
        format_one(&v_allied, ended("Team eliminated")).text,
        "Alliance with Sparta ended turn 20: Team eliminated"
    );

    // TreatyBreached.
    let breach = Event::TreatyBreached {
        treaty_id: 7,
        by: TeamId(0),
        with: TeamId(1),
        player: PlayerId(0),
        cost: 60,
        effective_turn: 8,
    };
    let b_mine = format_one(&v, breach);
    assert_eq!(
        b_mine.text,
        "You broke the Alliance with Sparta early · 60 Gold · turn 8"
    );
    assert_eq!(b_mine.tone, Tone::Bad);
    let b_against = format_one(
        &v,
        Event::TreatyBreached {
            treaty_id: 7,
            by: TeamId(1),
            with: TeamId(0),
            player: PlayerId(2),
            cost: 60,
            effective_turn: 8,
        },
    );
    assert_eq!(
        b_against.text,
        "Sparta broke the Alliance with you early · 60 Gold · turn 8"
    );
    assert_eq!(b_against.tone, Tone::Bad);
    let b_other = format_one(
        &v,
        Event::TreatyBreached {
            treaty_id: 7,
            by: TeamId(1),
            with: TeamId(2),
            player: PlayerId(2),
            cost: 60,
            effective_turn: 8,
        },
    );
    assert_eq!(b_other.tone, Tone::Neutral);

    // AllianceBetrayed.
    let on_you = format_one(
        &v,
        Event::AllianceBetrayed {
            betrayal: Betrayal {
                by: TeamId(1),
                against: TeamId(0),
                turn: 52,
                until: 72,
            },
        },
    );
    assert_eq!(
        on_you.text,
        "Sparta betrayed you: you won't ally with them until turn 72"
    );
    assert_eq!(
        (on_you.category, on_you.tone, on_you.weight),
        (Category::Diplomacy, Tone::Bad, 2)
    );
    assert_eq!(
        format_one(
            &v,
            Event::AllianceBetrayed {
                betrayal: Betrayal {
                    by: TeamId(0),
                    against: TeamId(1),
                    turn: 52,
                    until: 72,
                },
            }
        )
        .text,
        "You betrayed Sparta: Sparta won't ally with you until turn 72"
    );
    let others = format_one(
        &v,
        Event::AllianceBetrayed {
            betrayal: Betrayal {
                by: TeamId(1),
                against: TeamId(2),
                turn: 52,
                until: 72,
            },
        },
    );
    assert_eq!(
        others.text,
        "Sparta betrayed Rome: Rome won't ally with them until turn 72"
    );
    assert_eq!(others.tone, Tone::Neutral);

    // TileBought & TileBuyLost.
    let bought = format_one(
        &v,
        Event::TileBought {
            city,
            owner: PlayerId(0),
            tile: hex(3, 2),
            gold: 40,
        },
    );
    assert_eq!(bought.text, "Tithe Station bought a tile for 40 Gold");
    assert_eq!(
        (bought.category, bought.tone, bought.at),
        (Category::Economy, Tone::Neutral, Some(hex(3, 2)))
    );
    assert_eq!(
        format_one(
            &v,
            Event::TileBought {
                city,
                owner: PlayerId(2),
                tile: hex(3, 2),
                gold: 40,
            }
        )
        .text,
        "Sparta's city Tithe Station bought a tile for 40 Gold"
    );

    let lost = |rule: TileContestRule| Event::TileBuyLost {
        city,
        owner: PlayerId(0),
        tile: hex(3, 2),
        winner: PlayerId(2),
        winner_city: CityId(9),
        rule,
    };
    let closer = format_one(&v, lost(TileContestRule::Closer));
    assert_eq!(
        closer.text,
        "Your tile purchase near Tithe Station failed: Sparta bought it the same turn, and its city is closer."
    );
    assert_eq!(
        (closer.category, closer.tone, closer.weight),
        (Category::Economy, Tone::Bad, 2)
    );
    assert!(
        format_one(&v, lost(TileContestRule::Larger))
            .text
            .ends_with("and its city is just as close but larger.")
    );
    assert!(
        format_one(&v, lost(TileContestRule::Older))
            .text
            .ends_with("and its city is just as close and as large, but older.")
    );
    assert!(
        format_one(&v, lost(TileContestRule::Draw))
            .text
            .ends_with("and a random draw broke an exact tie.")
    );
    // Teammate's loss to you.
    v.cities.iter_mut().find(|c| c.id == city).unwrap().owner = PlayerId(1);
    let mate_lost = format_one(
        &v,
        Event::TileBuyLost {
            city,
            owner: PlayerId(1),
            tile: hex(3, 2),
            winner: PlayerId(0),
            winner_city: CityId(9),
            rule: TileContestRule::Closer,
        },
    );
    assert!(
        mate_lost
            .text
            .ends_with("tile purchase near Tithe Station failed: you bought it the same turn, and your city is closer."),
        "{}",
        mate_lost.text
    );
}

#[test]
fn combined_assault_split_counterattack_and_city_garrison_capture() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::Sparta, Faction::India],
        RelationState::War,
    );
    let at = hex(2, 2);
    let city = spawn_city(&mut s, 1, "Tessitura", at);
    let u1 = spawn_unit(&mut s, 0, UnitKind::Spearman, hex(1, 2));
    let u2 = spawn_unit(&mut s, 0, UnitKind::Spearman, hex(2, 1));
    let u3 = spawn_unit(&mut s, 0, UnitKind::Spearman, hex(3, 1));
    let pike = spawn_unit(&mut s, 0, UnitKind::Pikeman, hex(3, 2));
    let def = spawn_unit(&mut s, 1, UnitKind::Spearman, at);
    let v = view_of(s, 0);

    let assault =
        |attackers: &[UnitId], taken: &[i32], hp_after: i32, defender: Defender| -> Vec<Event> {
            attackers
                .iter()
                .zip(taken)
                .map(|(&a, &dmg)| Event::Battle {
                    attacker: Attacker::Unit(a),
                    attacker_owner: PlayerId(0),
                    defender: defender.clone(),
                    at,
                    attacker_at: None,
                    attacker_strength: breakdown(20, &[("Spearman", 20)]),
                    defender_strength: breakdown(20, &[("Spearman", 20)]),
                    damage_to_attacker: dmg,
                    damage_to_defender: 15,
                    attacker_roll: 100,
                    defender_roll: 100,
                    attacker_hp_after: 100 - dmg,
                    defender_hp_after: hp_after,
                    ranged: false,
                    air_strike: false,
                    meeting: false,
                    defender_leaving: false,
                })
                .collect()
        };

    let spearman_def = Defender::Unit {
        unit: def,
        owner: PlayerId(1),
        unit_kind: UnitKind::Spearman,
    };

    // 3 Spartan Hoplites destroy defender; UnitDestroyed folds in.
    let mut events = assault(&[u1, u2, u3], &[7, 7, 7], 0, spearman_def.clone());
    events.push(Event::UnitDestroyed {
        unit: def,
        owner: PlayerId(1),
        unit_kind: UnitKind::Spearman,
        at,
        unit_name: None,
    });
    let lines = format_events(None, &v, &complete(events));
    assert_eq!(lines.len(), 1);
    assert_eq!(
        lines[0].text,
        "India's Spearman was destroyed at Tessitura in a combined assault by your 3 Spartan Hoplites; the attackers shared its counterattack: −7 each"
    );
    assert_eq!(lines[0].tone, Tone::Good);

    // Uneven remainder (−11, −10) and defender held.
    let held = format_events(
        None,
        &v,
        &complete(assault(&[u1, pike], &[11, 10], 12, spearman_def)),
    );
    assert_eq!(held.len(), 1);
    assert_eq!(
        held[0].text,
        "India's Spearman held at Tessitura (12 health left) against a combined assault by your Spartan Hoplite and Pikeman; the attackers shared its counterattack: −11, −10"
    );

    // City + garrison captured in one combined line.
    let city_def = Defender::City {
        city,
        owner: PlayerId(1),
    };
    let mut cap_events = assault(&[u1, u2, u3], &[5, 5, 5], 0, city_def);
    cap_events.push(Event::UnitDestroyed {
        unit: def,
        owner: PlayerId(1),
        unit_kind: UnitKind::Spearman,
        at,
        unit_name: None,
    });
    cap_events.push(Event::CityCaptured {
        city,
        from: PlayerId(1),
        to: PlayerId(0),
        bounty: None,
        walled: false,
    });
    let cap_lines = format_events(None, &v, &complete(cap_events));
    assert_eq!(cap_lines.len(), 1);
    assert_eq!(
        cap_lines[0].text,
        "Tessitura fell to a combined assault by your 3 Spartan Hoplites; its garrison was destroyed and the city captured. The attackers shared its counterattack: −5 each"
    );

    // Lone attacker keeps its regular battle line.
    let lone = format_events(None, &v, &complete(vec![sample_battle(u1, def, hex(5, 5))]));
    assert!(!lone[0].text.contains("combined"));
}

#[test]
fn lost_goal_return_rules() {
    let (v, _, _, _) = base_view(
        [
            Faction::Germany,
            Faction::India,
            Faction::Inca,
            Faction::Rome,
        ],
        [0, 0, 1, 2],
    );
    assert!(
        format_one(
            &v,
            Event::FactionGoalLost {
                player: PlayerId(0),
                faction: Faction::Germany,
                vp: 2,
            }
        )
        .text
        .ends_with(" until you have a Ruhr Foundry in every city again (at least 4 cities)")
    );
    assert!(
        format_one(
            &v,
            Event::FactionGoalLost {
                player: PlayerId(2),
                faction: Faction::Inca,
                vp: 2,
            }
        )
        .text
        .ends_with(" until they make at least 100 surplus Food a turn again")
    );
}

#[test]
fn never_exposes_camelcase_identifiers_in_player_facing_messages() {
    let (v, city, u_me, _) = base_view(
        [
            Faction::Switzerland,
            Faction::India,
            Faction::Sparta,
            Faction::Rome,
        ],
        [0, 0, 1, 2],
    );
    let has_camel = |s: &str| {
        s.as_bytes()
            .windows(2)
            .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase())
    };
    let at = hex(1, 1);
    for unit in UnitKind::ALL {
        for e in [
            Event::ProductionCompleted {
                city,
                owner: PlayerId(0),
                item: ProductionItem::Unit { unit },
            },
            Event::UnitDestroyed {
                unit: u_me,
                owner: PlayerId(0),
                unit_kind: unit,
                at,
                unit_name: None,
            },
            Event::UnitUpgraded {
                unit: u_me,
                owner: PlayerId(0),
                to: unit,
                gold: 40,
            },
            Event::UnitPromoted {
                unit: u_me,
                owner: PlayerId(0),
                unit_kind: unit,
                level: 2,
                healed: 0,
                at,
            },
        ] {
            let line = format_one(&v, e);
            assert!(!has_camel(&line.text), "CamelCase in {:?}", line.text);
        }
    }
    for building in BuildingKind::ALL {
        let line = format_one(
            &v,
            Event::ProductionCompleted {
                city,
                owner: PlayerId(0),
                item: ProductionItem::Building { building },
            },
        );
        assert!(!has_camel(&line.text), "CamelCase in {:?}", line.text);
    }
    for tech in TechId::ALL {
        let line = format_one(
            &v,
            Event::TechResearched {
                player: PlayerId(0),
                tech,
            },
        );
        assert!(!has_camel(&line.text), "CamelCase in {:?}", line.text);
    }
}

#[test]
fn promotions_disbands_and_move_blocked_variants() {
    let (mut v, city, u_me, u_foe) = base_view(
        [
            Faction::Sparta,
            Faction::India,
            Faction::Mongols,
            Faction::Rome,
        ],
        [0, 0, 1, 2],
    );
    v.cities.iter_mut().find(|c| c.id == city).unwrap().name = "Bern".into();
    // Promotion with and without heal.
    let promo = format_one(
        &v,
        Event::UnitPromoted {
            unit: u_me,
            owner: PlayerId(0),
            unit_kind: UnitKind::Musketman,
            level: 3,
            healed: 0,
            at: hex(4, 2),
        },
    );
    assert_eq!(
        promo.text,
        "Your Musketman was promoted to level 3 (+30% strength)"
    );
    assert_eq!(
        (promo.category, promo.tone, promo.at),
        (Category::Combat, Tone::Good, Some(hex(4, 2)))
    );
    let promo_heal = format_one(
        &v,
        Event::UnitPromoted {
            unit: u_me,
            owner: PlayerId(0),
            unit_kind: UnitKind::Musketman,
            level: 3,
            healed: 11,
            at: hex(4, 2),
        },
    );
    assert_eq!(
        promo_heal.text,
        "Your Musketman was promoted to level 3 (+30% strength, +11 health)"
    );

    // Disbands: bankruptcy vs by order.
    let bankrupt = format_one(
        &v,
        Event::UnitDisbanded {
            unit: u_me,
            owner: PlayerId(0),
            reason: "Treasury ran dry, 3 Gold short of upkeep".into(),
        },
    );
    assert_eq!(
        bankrupt.text,
        "Your Spartan Hoplite was disbanded: Treasury ran dry, 3 Gold short of upkeep"
    );
    assert_eq!(bankrupt.tone, Tone::Bad);
    assert_eq!(
        format_one(
            &v,
            Event::UnitDisbanded {
                unit: u_me,
                owner: PlayerId(0),
                reason: "Disbanded by order".into(),
            }
        )
        .text,
        "Your Spartan Hoplite was disbanded"
    );

    // MoveBlocked: stopped with seat rename & coordinate stripping vs ordinary block,
    // plus supported defence when moving into own city.
    let support_stopped = format_one(
        &v,
        Event::MoveBlocked {
            unit: u_me,
            owner: PlayerId(0),
            at: hex(1, 1),
            toward: hex(2, 2),
            reason: format!("{MOVE_STOPPED_PREFIX}blocked by P3's Scout at 2,2"),
        },
    );
    assert_eq!(
        (support_stopped.category, support_stopped.tone),
        (Category::Orders, Tone::Neutral)
    );
    assert_eq!(
        support_stopped.text,
        "Your Spartan Hoplite stayed beside Bern: nobody attacked it. Needs orders"
    );

    let stopped = format_one(
        &v,
        Event::MoveBlocked {
            unit: u_me,
            owner: PlayerId(0),
            at: hex(1, 1),
            toward: hex(3, 2),
            reason: format!("{MOVE_STOPPED_PREFIX}blocked by P3's Scout at 3,2"),
        },
    );
    assert_eq!(stopped.category, Category::Orders);
    assert_eq!(stopped.tone, Tone::Bad);
    assert_eq!(
        stopped.text,
        "Your Spartan Hoplite stopped and needs orders: blocked by Rome's Scout 1 tile E of Bern"
    );
    let strip_coords = format_one(
        &v,
        Event::MoveBlocked {
            unit: u_me,
            owner: PlayerId(0),
            at: hex(1, 1),
            toward: hex(0, 2),
            reason: format!("{MOVE_STOPPED_PREFIX}blocked at 32,18"),
        },
    );
    assert_eq!(
        strip_coords.text,
        "Your Spartan Hoplite stopped and needs orders: blocked 2 tiles W of Bern"
    );
    let ordinary = format_one(
        &v,
        Event::MoveBlocked {
            unit: u_me,
            owner: PlayerId(0),
            at: hex(1, 1),
            toward: hex(2, 1),
            reason: "enemy in the way".into(),
        },
    );
    assert_eq!(ordinary.category, Category::Movement);

    // ENEMIES_IN_THE_WAY: city, near city, rival, and no known city.
    let blocked_city = format_one(
        &v,
        Event::MoveBlocked {
            unit: u_me,
            owner: PlayerId(0),
            at: hex(1, 1),
            toward: hex(2, 2),
            reason: ENEMIES_IN_THE_WAY.into(),
        },
    );
    assert_eq!(
        (
            blocked_city.category,
            blocked_city.weight,
            blocked_city.tone
        ),
        (Category::Orders, 2, Tone::Neutral)
    );
    assert_eq!(
        blocked_city.text,
        "Your Spartan Hoplite held: enemies block the way to Bern. Needs orders."
    );
    let blocked_near = format_one(
        &v,
        Event::MoveBlocked {
            unit: u_me,
            owner: PlayerId(0),
            at: hex(1, 1),
            toward: hex(4, 2),
            reason: ENEMIES_IN_THE_WAY.into(),
        },
    );
    assert_eq!(
        blocked_near.text,
        "Your Spartan Hoplite held: enemies block the way to its target, 2 tiles E of Bern. Needs orders."
    );
    let rival_blocked = format_one(
        &v,
        Event::MoveBlocked {
            unit: u_foe,
            owner: PlayerId(2),
            at: hex(1, 1),
            toward: hex(2, 2),
            reason: ENEMIES_IN_THE_WAY.into(),
        },
    );
    assert_eq!(rival_blocked.weight, 0);

    // Outrider escape and civilian shelter.
    for reason in [
        "The Swiss Horseman rode away before your Spearman reached it.",
        "The Swiss Settler took shelter in a city before your Spearman reached it.",
    ] {
        let line = format_one(
            &v,
            Event::MoveBlocked {
                unit: u_me,
                owner: PlayerId(0),
                at: hex(1, 1),
                toward: hex(2, 1),
                reason: reason.into(),
            },
        );
        assert_eq!(
            (line.category, line.tone, line.weight),
            (Category::Orders, Tone::Bad, 2)
        );
        assert_eq!(line.text, reason);
    }

    // Peace block (unit, city, teammate) + Bounce + Outmatched (with true minus).
    let peace_unit = format_one(
        &v,
        Event::MoveBlocked {
            unit: u_me,
            owner: PlayerId(0),
            at: hex(1, 1),
            toward: hex(0, 2),
            reason: format!("{PEACE_BLOCK_PREFIX}P3's Scout"),
        },
    );
    assert_eq!(
        peace_unit.text,
        "Your Spartan Hoplite couldn't enter the tile 2 tiles W of Bern: Rome's Scout is there and you're at Peace"
    );
    let peace_city = format_one(
        &v,
        Event::MoveBlocked {
            unit: u_me,
            owner: PlayerId(0),
            at: hex(1, 1),
            toward: hex(2, 2),
            reason: PEACE_CITY_REASON.into(),
        },
    );
    assert_eq!(
        peace_city.text,
        "Your Spartan Hoplite couldn't enter Bern: you're at Peace with its owner"
    );
    let mate_peace = format_one(
        &v,
        Event::MoveBlocked {
            unit: UnitId(99),
            owner: PlayerId(1),
            at: hex(1, 1),
            toward: hex(2, 2),
            reason: PEACE_CITY_REASON.into(),
        },
    );
    assert!(
        mate_peace
            .text
            .contains("couldn't enter Bern: they're at Peace with its owner"),
        "{}",
        mate_peace.text
    );
    assert_eq!(
        format_one(
            &v,
            Event::Bounce {
                units: vec![u_me, u_foe],
                tile: hex(0, 2),
            }
        )
        .text,
        "2 units tried to enter the tile 2 tiles W of Bern at once, so all stayed where they were"
    );
    let outmatched = format_one(
        &v,
        Event::MoveBlocked {
            unit: u_me,
            owner: PlayerId(0),
            at: hex(1, 1),
            toward: hex(2, 2),
            reason: format!(
                "{OUTMATCHED_PREFIX}P3's Hoplite is stronger (22 against -3) and moved in"
            ),
        },
    );
    assert_eq!(
        outmatched.text,
        "Your Spartan Hoplite couldn't enter Bern: Rome's Hoplite is stronger (22 against −3) and moved in"
    );
}

#[test]
fn pursuit_outcomes_order_failed_and_fog_crossings() {
    let (mut v, _, u_me, u_foe) = base_view(
        [
            Faction::Switzerland,
            Faction::India,
            Faction::Rome,
            Faction::Sparta,
        ],
        [0, 0, 1, 2],
    );
    // Remove cities so place() returns None -> "at this tile".
    v.cities.clear();
    let pursuit = |outcome: PursuitOutcome, target_at: Option<Hex>| Event::AttackPursuit {
        unit: u_me,
        owner: PlayerId(0),
        at: hex(1, 1),
        target: u_foe,
        target_owner: PlayerId(2),
        target_kind: UnitKind::Scout,
        target_at,
        outcome,
    };
    assert_eq!(
        format_one(&v, pursuit(PursuitOutcome::Followed, Some(hex(3, 1)))).text,
        "Rome's Scout slipped away; your Spearman followed but couldn't reach it this turn. Needs orders."
    );
    assert_eq!(
        format_one(&v, pursuit(PursuitOutcome::OutOfReach, Some(hex(4, 1)))).text,
        "Your Spearman couldn't reach Rome's Scout at this tile this turn. Needs orders."
    );
    assert_eq!(
        format_one(&v, pursuit(PursuitOutcome::LostSight, None)).text,
        "Rome's Scout slipped away; your Spearman lost sight of it and needs orders"
    );
    assert_eq!(
        format_one(&v, pursuit(PursuitOutcome::Attacked, Some(hex(3, 1)))).text,
        "Rome's Scout slipped away; your Spearman followed and attacked it at this tile"
    );
    assert_eq!(
        format_one(&v, pursuit(PursuitOutcome::AwaitingWar, Some(hex(2, 1)))).text,
        "Your Spearman will attack Rome's Scout at this tile when War starts next turn"
    );
    assert!(
        format_events(
            None,
            &v,
            &complete(vec![pursuit(PursuitOutcome::TargetGone, None)])
        )
        .is_empty()
    );

    // OrderFailed plain reason.
    let failed = format_one(
        &v,
        Event::OrderFailed {
            player: PlayerId(0),
            reason: "The game ended before diplomacy could activate".into(),
        },
    );
    assert_eq!(
        failed.text,
        "Order failed: The game ended before diplomacy could activate"
    );
    assert_eq!(failed.tone, Tone::Bad);

    // Fog crossings via SpatialEvent.
    let fog_events = vec![
        VisibleEvent::Complete(Event::UnitMoved {
            unit: u_foe,
            owner: PlayerId(2),
            from: hex(6, 5),
            to: hex(7, 5),
        }),
        VisibleEvent::Spatial(SpatialEvent::UnitMoved {
            unit: u_foe,
            owner: PlayerId(2),
            from: Some(hex(7, 5)),
            to: None,
        }),
        VisibleEvent::Spatial(SpatialEvent::UnitMoved {
            unit: u_foe,
            owner: PlayerId(2),
            from: None,
            to: Some(hex(5, 7)),
        }),
        VisibleEvent::Spatial(SpatialEvent::MoveBlocked {
            unit: u_foe,
            owner: PlayerId(2),
            at: None,
            toward: Some(hex(5, 7)),
            reason: "movement blocked".into(),
        }),
    ];
    let lines = format_events(None, &v, &fog_events);
    let texts: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(
        texts,
        vec![
            "Rome's Scout moved 1 tile, now at this tile",
            "Rome's Scout left sight at this tile",
            "Rome's Scout entered sight at this tile",
            "Rome's Scout was blocked beyond sight",
        ]
    );
    assert_eq!(lines[1].at, Some(hex(7, 5)));
    assert_eq!(lines[3].at, None);
}

#[test]
fn battles_city_shots_retreat_and_city_reinforced() {
    let (mut v, city, u_me, u_foe) = base_view(
        [
            Faction::Switzerland,
            Faction::India,
            Faction::Rome,
            Faction::Sparta,
        ],
        [0, 0, 1, 2],
    );
    let mut before = v.clone();
    before.units.iter_mut().find(|u| u.id == u_foe).unwrap().hp = 55;
    before.cities.clear();
    let mut no_city = v.clone();
    no_city.cities.clear();

    // Melee kill with HP before known.
    let battle = sample_battle(u_me, u_foe, hex(3, 1));
    let l = &format_events(Some(&before), &no_city, &complete(vec![battle.clone()]))[0];
    assert_eq!(l.category, Category::Combat);
    assert_eq!(
        l.text,
        "Your Spearman attacked Rome's Scout at this tile: the Scout −55 health, your Spearman −12 health. The Scout was destroyed."
    );
    assert_eq!((l.tone, l.weight, l.at), (Tone::Good, 2, Some(hex(3, 1))));

    // Ranged and meeting verbs.
    let mut ranged = battle.clone();
    if let Event::Battle {
        ranged: r,
        defender_hp_after,
        ..
    } = &mut ranged
    {
        *r = true;
        *defender_hp_after = 40;
    }
    assert!(format_one(&no_city, ranged).text.contains("bombarded"));
    let mut meeting = battle;
    if let Event::Battle {
        meeting: m,
        defender_hp_after,
        ..
    } = &mut meeting
    {
        *m = true;
        *defender_hp_after = 40;
    }
    assert!(format_one(&no_city, meeting).text.contains("clashed with"));

    // City shot: own, rival, destroyed.
    let shot = |atk_owner: u8, def: Defender, hp_after: i32| Event::Battle {
        attacker: Attacker::City { city },
        attacker_owner: PlayerId(atk_owner),
        defender: def,
        at: hex(3, 1),
        attacker_at: None,
        attacker_strength: breakdown(16, &[("City", 10), ("Population", 6)]),
        defender_strength: breakdown(8, &[("Scout", 5)]),
        damage_to_attacker: 0,
        damage_to_defender: 14,
        attacker_roll: 100,
        defender_roll: 0,
        attacker_hp_after: 200,
        defender_hp_after: hp_after,
        ranged: true,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
    };
    let mine = format_one(
        &v,
        shot(
            0,
            Defender::Unit {
                unit: u_foe,
                owner: PlayerId(2),
                unit_kind: UnitKind::Scout,
            },
            66,
        ),
    );
    assert!(
        mine.text
            .starts_with("Tithe Station fired on Rome's Scout "),
        "{}",
        mine.text
    );
    assert!(mine.text.ends_with(": −14 health (66 left)"));
    assert_eq!(mine.tone, Tone::Good);
    let theirs = format_one(
        &v,
        shot(
            2,
            Defender::Unit {
                unit: u_me,
                owner: PlayerId(0),
                unit_kind: UnitKind::Spearman,
            },
            66,
        ),
    );
    assert!(
        theirs
            .text
            .starts_with("Rome's city Tithe Station fired on your Spearman "),
        "{}",
        theirs.text
    );
    assert_eq!(theirs.tone, Tone::Bad);
    assert!(
        format_one(
            &v,
            shot(
                0,
                Defender::Unit {
                    unit: u_foe,
                    owner: PlayerId(2),
                    unit_kind: UnitKind::Scout,
                },
                0,
            )
        )
        .text
        .ends_with(": −14 health, destroyed")
    );

    // Surviving defender at a barbarian camp -> "Needs orders."
    let mut with_camp = v.clone();
    with_camp
        .cities
        .iter_mut()
        .find(|c| c.id == city)
        .unwrap()
        .name = "Levy Reach".into();
    let camp_hex = hex(3, 1);
    with_camp.barbarian_camps.push(BarbarianCampView {
        pos: camp_hex,
        visible: true,
    });
    let barb_fight = Event::Battle {
        attacker: Attacker::Unit(u_me),
        attacker_owner: PlayerId(0),
        defender: Defender::Unit {
            unit: u_foe,
            owner: PlayerId::BARBARIAN,
            unit_kind: UnitKind::Spearman,
        },
        at: camp_hex,
        attacker_at: None,
        attacker_strength: breakdown(20, &[]),
        defender_strength: breakdown(20, &[]),
        damage_to_attacker: 32,
        damage_to_defender: 20,
        attacker_roll: 100,
        defender_roll: 100,
        attacker_hp_after: 68,
        defender_hp_after: 80,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
    };
    let camp_line = format_one(&with_camp, barb_fight);
    assert!(
        camp_line.text.contains("at the camp ")
            && camp_line
                .text
                .ends_with("your Spearman −32 health (68 health left). Needs orders."),
        "{}",
        camp_line.text
    );

    // G21: hit while pulling back (own reached/stopped, theirs got away / took tile / stopped).
    let leaving_own = Event::Battle {
        attacker: Attacker::Unit(u_foe),
        attacker_owner: PlayerId(2),
        defender: Defender::Unit {
            unit: u_me,
            owner: PlayerId(0),
            unit_kind: UnitKind::Archer,
        },
        at: hex(3, 1),
        attacker_at: None,
        attacker_strength: breakdown(20, &[]),
        defender_strength: breakdown(10, &[]),
        damage_to_attacker: 20,
        damage_to_defender: 38,
        attacker_roll: 100,
        defender_roll: 100,
        attacker_hp_after: 80,
        defender_hp_after: 20,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: true,
    };
    let moved_own = Event::UnitMoved {
        unit: u_me,
        owner: PlayerId(0),
        from: hex(3, 1),
        to: hex(2, 2),
    };
    let r_own = format_events(None, &v, &complete(vec![leaving_own.clone(), moved_own]));
    assert_eq!(
        r_own[0].text,
        "Your Archer was hit by Rome's Scout from out of sight while pulling back (−38 health) and reached Tithe Station"
    );
    assert_eq!((r_own[0].at, r_own[0].tone), (Some(hex(2, 2)), Tone::Bad));

    let mut leaving_with_from = leaving_own;
    if let Event::Battle { attacker_at, .. } = &mut leaving_with_from {
        *attacker_at = Some(hex(4, 1));
    }
    assert_eq!(
        format_one(&v, leaving_with_from).text,
        "Your Archer was hit by Rome's Scout from 1 tile E while pulling back (−38 health) and was stopped"
    );

    let leaving_foe = Event::Battle {
        attacker: Attacker::Unit(u_me),
        attacker_owner: PlayerId(0),
        defender: Defender::Unit {
            unit: u_foe,
            owner: PlayerId(2),
            unit_kind: UnitKind::Archer,
        },
        at: hex(3, 1),
        attacker_at: None,
        attacker_strength: breakdown(20, &[]),
        defender_strength: breakdown(10, &[]),
        damage_to_attacker: 20,
        damage_to_defender: 38,
        attacker_roll: 100,
        defender_roll: 100,
        attacker_hp_after: 80,
        defender_hp_after: 20,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: true,
    };
    let foe_moved = Event::UnitMoved {
        unit: u_foe,
        owner: PlayerId(2),
        from: hex(3, 1),
        to: hex(3, 0),
    };
    let me_adv = Event::UnitMoved {
        unit: u_me,
        owner: PlayerId(0),
        from: hex(2, 1),
        to: hex(3, 1),
    };
    assert_eq!(
        format_events(
            None,
            &v,
            &complete(vec![leaving_foe.clone(), foe_moved.clone()])
        )[0]
        .text,
        "Your Spearman hit the retreating Archer (−38 health). The Archer got away with 20 health."
    );
    assert_eq!(
        format_events(
            None,
            &v,
            &complete(vec![leaving_foe.clone(), foe_moved, me_adv])
        )[0]
        .text,
        "Your Spearman hit the retreating Archer (−38 health) and took its tile. The Archer got away with 20 health."
    );
    assert_eq!(
        format_events(None, &v, &complete(vec![leaving_foe]))[0].text,
        "Your Spearman hit the retreating Archer (−38 health). The Archer was stopped and has 20 health left."
    );

    // CityReinforced: held, destroyed, city fell, rival.
    let own_reinf = Event::CityReinforced {
        unit: u_me,
        owner: PlayerId(0),
        unit_kind: UnitKind::Spearman,
        city,
        at: hex(2, 2),
    };
    let held = format_one(&v, own_reinf.clone());
    assert_eq!(
        held.text,
        "Your Spearman reached Tithe Station first and held it"
    );
    assert_eq!(
        (held.category, held.tone, held.weight),
        (Category::Combat, Tone::Good, 2)
    );
    let lost = format_events(
        None,
        &v,
        &complete(vec![
            own_reinf.clone(),
            Event::UnitDestroyed {
                unit: u_me,
                owner: PlayerId(0),
                unit_kind: UnitKind::Spearman,
                at: hex(2, 2),
                unit_name: None,
            },
        ]),
    );
    assert_eq!(
        lost[0].text,
        "Your Spearman reached Tithe Station first and fought as its garrison until it was destroyed"
    );
    assert_eq!(lost[0].tone, Tone::Bad);
    let fell = format_events(
        None,
        &v,
        &complete(vec![
            own_reinf,
            Event::CityCaptured {
                city,
                from: PlayerId(0),
                to: PlayerId(2),
                bounty: None,
                walled: false,
            },
        ]),
    );
    assert_eq!(
        fell[0].text,
        "Your Spearman reached Tithe Station first and fought as its garrison, but the city fell"
    );
    v.units.clear();
    let rival_reinf = format_one(
        &v,
        Event::CityReinforced {
            unit: u_foe,
            owner: PlayerId(2),
            unit_kind: UnitKind::Spearman,
            city,
            at: hex(2, 2),
        },
    );
    assert_eq!(rival_reinf.tone, Tone::Neutral);
    assert!(rival_reinf.text.contains("reached Tithe Station first"));
}

#[test]
fn surprise_war_alliance_war_joined_and_era_world_ages() {
    let mut s = game_with(
        &[0, 1, 2],
        &[Faction::India, Faction::Athens, Faction::Mongols],
        RelationState::Peace,
    );
    // Turn 12 resolved, so `after.turn` is 13.
    s.turn = 13;
    let mut v = view_of(s, 0);
    v.cities.clear();
    let mut surprise = rel(0, 2, RelationState::War, 12);
    surprise.declarers = vec![TeamId(2)];
    let lines = format_events(
        None,
        &v,
        &complete(vec![
            Event::WarDeclared {
                relation: surprise.clone(),
            },
            Event::SettlerCaptured {
                unit: UnitId(5),
                from: PlayerId(0),
                to: PlayerId(2),
                at: hex(4, 4),
            },
        ]),
    );
    assert_eq!(lines[0].category, Category::Diplomacy);
    assert_eq!(lines[0].tone, Tone::Bad);
    assert_eq!(
        lines[0].text,
        "The Mongols declared war and captured your Settler at this tile"
    );

    // War declared as declarer: this turn vs next turn.
    let mut v_decl = v.clone();
    v_decl.me = PlayerId(2);
    v_decl.team = TeamId(2);
    v_decl.diplomacy.met.push(TeamId(0));
    assert_eq!(
        format_one(
            &v_decl,
            Event::WarDeclared {
                relation: surprise.clone()
            }
        )
        .text,
        "War: India and you · started this turn"
    );
    let mut breach_war = surprise;
    breach_war.effective_turn = 13;
    assert!(
        format_one(
            &v_decl,
            Event::WarDeclared {
                relation: breach_war
            }
        )
        .text
        .contains("begins turn 13")
    );

    // War joined through newly signed Alliance.
    let alliance = rel(1, 2, RelationState::Alliance, 12);
    let mut war = rel(0, 2, RelationState::War, 12);
    war.declarers = vec![TeamId(0)];
    let joined_lines = format_events(
        None,
        &v,
        &complete(vec![
            Event::TreatyActivated { relation: alliance },
            Event::WarJoined {
                team: TeamId(2),
                ally: TeamId(1),
                relation: war,
            },
        ]),
    );
    assert_eq!(
        joined_lines[1].text,
        "The Mongols allied with Athens and joined its war against you"
    );

    // World Ages & Era events.
    v.eras = vec![EraView {
        era: 2,
        name: "Classical".into(),
        entered_by: Vec::new(),
        scored_by: Vec::new(),
        objectives: vec![
            ObjectiveView {
                slot: 0,
                family: Family::Fight,
                name: "Breach".into(),
                text: "capture a city with Walls".into(),
                target: 1,
                vp: 1,
                price: None,
                next_price: None,
                objective: Objective::Breach,
            },
            ObjectiveView {
                slot: 1,
                family: Family::Pay,
                name: "Tribute".into(),
                text: "pay 320 Gold".into(),
                target: 320,
                vp: 1,
                price: None,
                next_price: None,
                objective: Objective::Tribute,
            },
        ],
    }]
    .into();
    let entered = format_one(
        &v,
        Event::EraEntered {
            player: PlayerId(0),
            era: 2,
            first: false,
        },
    );
    assert_eq!(entered.text, "You entered the Classical era");
    assert_eq!(
        (entered.tone, entered.category),
        (Tone::Good, Category::Victory)
    );

    // Unlisted era falls back to core ERA_NAMES under Science.
    let medieval = format_one(
        &v,
        Event::EraEntered {
            player: PlayerId(1),
            era: 3,
            first: true,
        },
    );
    assert_eq!(medieval.text, "Athens entered the Medieval era first");
    assert_eq!((medieval.category, medieval.weight), (Category::Science, 2));

    // EraEntered(first: true) folds into AgeBegan.
    let age_folded = format_events(
        None,
        &v,
        &complete(vec![
            Event::EraEntered {
                player: PlayerId(1),
                era: 2,
                first: true,
            },
            Event::AgeBegan {
                era: 2,
                first: PlayerId(1),
            },
        ]),
    );
    assert_eq!(age_folded.len(), 1);
    assert_eq!(
        age_folded[0].text,
        "The Classical Age began: Athens entered the Classical era first. Its card is open to every empire."
    );
    // EraEntered(first: false) stays separate from AgeBegan.
    let age_sep = format_events(
        None,
        &v,
        &complete(vec![
            Event::EraEntered {
                player: PlayerId(1),
                era: 2,
                first: false,
            },
            Event::AgeBegan {
                era: 2,
                first: PlayerId(0),
            },
        ]),
    );
    assert_eq!(age_sep.len(), 2);
    assert_eq!(age_sep[0].text, "Athens entered the Classical era");
    assert_eq!(
        age_sep[1].text,
        "The Classical Age began: You entered the Classical era first. Its card is open to every empire."
    );

    // EraObjectiveScored with/without how, TreatiseBegun, LevyEnded.
    assert_eq!(
        format_one(
            &v,
            Event::EraObjectiveScored {
                player: PlayerId(0),
                era: 2,
                slot: 1,
                objective: "Tribute: pay 320 Gold".into(),
                vp: 1,
                how: "Paid 320 Gold".into(),
            }
        )
        .text,
        "You scored the Classical Age with Tribute: +1 VP (paid 320 Gold)"
    );
    assert_eq!(
        format_one(
            &v,
            Event::EraObjectiveScored {
                player: PlayerId(1),
                era: 2,
                slot: 1,
                objective: "Levy: give up every strategic resource for 30 turns".into(),
                vp: 2,
                how: "Gave up every strategic resource for 30 turns".into(),
            }
        )
        .text,
        "Athens scored the Classical Age with Levy: +2 VP (gave up every strategic resource for 30 turns)"
    );
    assert_eq!(
        format_one(
            &v,
            Event::EraObjectiveScored {
                player: PlayerId(1),
                era: 2,
                slot: 0,
                objective: "Breach: capture a city with Walls".into(),
                vp: 1,
                how: String::new(),
            }
        )
        .text,
        "Athens scored the Classical Age with Breach: +1 VP"
    );
    assert_eq!(
        format_one(
            &v,
            Event::TreatiseBegun {
                player: PlayerId(1),
                era: 2,
                price: 360,
                paid: 120,
            }
        )
        .text,
        "Athens began the Treatise of the Classical Age: 120 of 360 Science paid. Its research waits until the rest is paid."
    );
    assert_eq!(
        format_one(
            &v,
            Event::TreatiseBegun {
                player: PlayerId(0),
                era: 2,
                price: 360,
                paid: 120,
            }
        )
        .text,
        "You began the Treatise of the Classical Age: 120 of 360 Science paid. Your research waits until the rest is paid."
    );
    assert_eq!(
        format_one(
            &v,
            Event::LevyEnded {
                player: PlayerId(1)
            }
        )
        .text,
        "Athens' Levy ended. Its strategic resources supply its units again."
    );
    let own_levy = format_one(
        &v,
        Event::LevyEnded {
            player: PlayerId(0),
        },
    );
    assert_eq!(
        own_levy.text,
        "Your Levy ended. Your strategic resources supply your units again."
    );
    assert_eq!(own_levy.tone, Tone::Good);
}

#[test]
fn city_growth_veteran_named_moves_collapsed_and_research_queue() {
    let (mut v, city, u_me, u_foe) = base_view(
        [
            Faction::Switzerland,
            Faction::India,
            Faction::Rome,
            Faction::Sparta,
        ],
        [0, 0, 1, 2],
    );
    let grew = format_one(
        &v,
        Event::CityGrew {
            city,
            owner: PlayerId(0),
            population: 3,
        },
    );
    assert_eq!(grew.text, "Tithe Station grew to 3 population");
    assert_eq!(grew.at, Some(hex(2, 2)));
    let researched = format_one(
        &v,
        Event::TechResearched {
            player: PlayerId(0),
            tech: TechId::Philosophy,
        },
    );
    assert!(
        researched.text.starts_with("You researched Philosophy"),
        "{}",
        researched.text
    );

    // Research queue advanced / finished.
    assert_eq!(
        format_one(
            &v,
            Event::ResearchQueueAdvanced {
                player: PlayerId(0),
                next: Some(TechId::Writing),
            }
        )
        .text,
        "Next research: Writing"
    );
    assert_eq!(
        format_one(
            &v,
            Event::ResearchQueueAdvanced {
                player: PlayerId(0),
                next: None,
            }
        )
        .text,
        "Research queue finished: choose next"
    );

    // Fallen named veteran & collapsed multi-step moves.
    v.cities.clear();
    let fallen = format_one(
        &v,
        Event::UnitDestroyed {
            unit: u_me,
            owner: PlayerId(0),
            unit_kind: UnitKind::Spearman,
            at: hex(2, 2),
            unit_name: Some("1st Legio".into()),
        },
    );
    assert_eq!(
        fallen.text,
        "1st Legio (your Spearman) was destroyed at this tile"
    );
    assert_eq!(fallen.tone, Tone::Bad);

    let moves = format_events(
        None,
        &v,
        &complete(vec![
            Event::UnitMoved {
                unit: u_foe,
                owner: PlayerId(2),
                from: hex(0, 0),
                to: hex(1, 0),
            },
            Event::UnitMoved {
                unit: u_me,
                owner: PlayerId(0),
                from: hex(5, 5),
                to: hex(5, 4),
            },
            Event::UnitMoved {
                unit: u_foe,
                owner: PlayerId(2),
                from: hex(1, 0),
                to: hex(2, 0),
            },
            Event::UnitMoved {
                unit: u_foe,
                owner: PlayerId(2),
                from: hex(2, 0),
                to: hex(2, 1),
            },
        ]),
    );
    assert_eq!(moves.len(), 2);
    assert_eq!(
        moves[0].text,
        "Rome's Scout moved 3 tiles, now at this tile"
    );
}

#[test]
fn diplomacy_proposals_deals_and_open_borders_report_lines() {
    let s = game_with(
        &[0, 1, 2, 3],
        &[
            Faction::Mongols,
            Faction::Byzantium,
            Faction::Sparta,
            Faction::Athens,
        ],
        RelationState::War,
    );
    let mut peace_prop = proposal(17, TreatyKind::Peace, 1, 0, 1, 88);
    peace_prop.relation_version = 2;
    peace_prop.required_teams = vec![TeamId(0), TeamId(1)];

    let cases = [
        (
            0u8,
            "Peace offer from Byzantium · answer by turn 88",
            "Peace with Byzantium",
            "your war with Byzantium",
        ),
        (
            1,
            "Peace offer to the Mongols · they answer by turn 88",
            "Peace with the Mongols",
            "your war with the Mongols",
        ),
        (
            2,
            "Peace offer from Byzantium to the Mongols · answer due by turn 88",
            "Peace offer from Byzantium to the Mongols",
            "the war between Byzantium and the Mongols",
        ),
        (
            3,
            "Peace offer from Byzantium to the Mongols · answer due by turn 88",
            "Peace offer from Byzantium to the Mongols",
            "the war between Byzantium and the Mongols",
        ),
    ];
    for (viewer, created_text, offer_text, war_text) in cases {
        let v = view_of(s.clone(), viewer);
        let created = format_one(
            &v,
            Event::ProposalCreated {
                proposal: peace_prop.clone(),
            },
        );
        let accepted = format_one(
            &v,
            Event::ProposalAccepted {
                proposal: peace_prop.clone(),
                effective_turn: 87,
            },
        );
        assert_eq!(created.text, created_text);
        assert!(accepted.text.contains(offer_text), "{}", accepted.text);
        assert!(
            accepted.text.contains(&format!("ended {war_text}")),
            "{}",
            accepted.text
        );
    }

    // Deals & Open Borders lines (from deals.test.ts).
    let v0 = view_of(s, 0);
    let mut ob_prop = proposal(3, TreatyKind::OpenBorders, 2, 0, 2, 6);
    ob_prop.gold = -40;
    let deal_lines = format_events(
        None,
        &v0,
        &complete(vec![
            Event::ProposalAccepted {
                proposal: ob_prop.clone(),
                effective_turn: 6,
            },
            Event::GoldGiven {
                from: PlayerId(0),
                to: PlayerId(2),
                amount: 40,
            },
            Event::BordersOpened {
                a: TeamId(0),
                b: TeamId(2),
                effective_turn: 6,
            },
        ]),
    );
    assert!(
        deal_lines
            .iter()
            .any(|l| l.text == "You gave Sparta 40 Gold for Open Borders"),
        "{deal_lines:?}"
    );
    assert!(
        deal_lines
            .iter()
            .any(|l| l.text == "Open Borders with Sparta begin."),
        "{deal_lines:?}"
    );

    // Plain gift and closed borders.
    let plain = format_events(
        None,
        &v0,
        &complete(vec![
            Event::GoldGiven {
                from: PlayerId(2),
                to: PlayerId(0),
                amount: 25,
            },
            Event::BordersClosed {
                a: TeamId(0),
                b: TeamId(2),
                effective_turn: 9,
                reason: "Sparta closed the borders".into(),
            },
        ]),
    );
    assert_eq!(plain[0].text, "Sparta gave you 25 Gold");
    assert_eq!(plain[1].text, "Sparta closed the borders.");
    assert_eq!(
        format_one(
            &v0,
            Event::BordersClosed {
                a: TeamId(0),
                b: TeamId(2),
                effective_turn: 9,
                reason: "They went to War".into(),
            }
        )
        .text,
        "Open Borders with Sparta end: War."
    );

    // ProposalCreated with Gold: incoming asks Gold, observer names sides.
    assert!(
        format_one(
            &v0,
            Event::ProposalCreated {
                proposal: ob_prop.clone()
            }
        )
        .text
        .contains("they ask 40 Gold")
    );
    let mut foreign_prop = ob_prop;
    foreign_prop.from = TeamId(2);
    foreign_prop.to = TeamId(3);
    let foreign_ask = format_one(
        &v0,
        Event::ProposalCreated {
            proposal: foreign_prop,
        },
    );
    assert!(
        foreign_ask
            .text
            .contains(" · Sparta asks 40 Gold · answer due by turn 6"),
        "{}",
        foreign_ask.text
    );
}

#[test]
fn seat_renaming_twin_factions_regex_chars_and_unique_subject() {
    let mut s = game_with(
        &[0, 1, 2, 3],
        &[
            Faction::India,
            Faction::Mongols,
            Faction::Celts,
            Faction::Celts,
        ],
        RelationState::Peace,
    );
    s.players[0].name = "Player 1".into();
    s.players[1].name = "AI 2".into();
    s.players[2].name = "A.[3]+ (Kin)".into();
    s.players[3].name = "AI 4".into();
    let mut v = view_of(s, 0);
    v.cities.clear();

    // Twin Celts show seat suffix.
    assert_eq!(
        format_one(
            &v,
            Event::CityFounded {
                city: CityId(4),
                owner: PlayerId(3),
                name: "Cairnhold".into(),
                at: hex(1, 1),
                veteran: false,
            }
        )
        .text,
        "The Celts · AI 4 founded Cairnhold"
    );

    // ProposalInvalidated leading subject rename (including regex metacharacters).
    let inv = |reason: &str| {
        format_one(
            &v,
            Event::ProposalInvalidated {
                proposal: proposal(1, TreatyKind::Alliance, 1, 0, 1, 11),
                effective_turn: 11,
                reason: reason.into(),
            },
        )
        .text
    };
    assert!(inv("Player 1 were eliminated").contains("ended: you were eliminated"));
    assert!(inv("AI 2 was eliminated").contains("ended: the Mongols were eliminated"));
    assert!(
        inv("A.[3]+ (Kin) were eliminated")
            .contains("ended: the Celts · A.[3]+ (Kin) were eliminated")
    );
    for unchanged in [
        "Relationship changed",
        "Unknown was eliminated",
        "A team was eliminated",
        "Player 100 was eliminated",
        "The report said Player 1 was eliminated",
    ] {
        assert!(
            inv(unchanged).contains(&format!("ended: {unchanged}")),
            "should not rename: {unchanged}"
        );
    }
    assert_eq!(
        format_one(
            &v,
            Event::OrderFailed {
                player: PlayerId(0),
                reason: "Player 1 was eliminated".into(),
            }
        )
        .text,
        "Order failed: you were eliminated"
    );

    // Duplicate seat name is NOT renamed.
    let mut dup = v.clone();
    dup.players[0].name = "Alex".into();
    dup.players[1].name = "Alex".into();
    assert_eq!(
        format_one(
            &dup,
            Event::OrderFailed {
                player: PlayerId(0),
                reason: "Alex was eliminated".into(),
            }
        )
        .text,
        "Order failed: Alex was eliminated"
    );
}

#[test]
fn camp_distance_unit_id_renaming_city_production_failures_and_supply() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::India, Faction::Rome],
        RelationState::War,
    );
    let city = spawn_city(&mut s, 0, "Brasslock", hex(1, 1));
    let settler = spawn_unit(&mut s, 0, UnitKind::Settler, hex(2, 1));
    let mut v = view_of(s, 0);

    // Nearest known city even when far away (axial coordinates match TS {q, r}).
    v.cities.iter_mut().find(|c| c.id == city).unwrap().pos = Hex::new(1, 1);
    assert_eq!(
        format_one(
            &v,
            Event::BarbarianCampDiscovered {
                camp: 0,
                team: TeamId(0),
                at: Hex::new(3, 1),
            }
        )
        .text,
        "Barbarian camp sighted 2 tiles E of Brasslock"
    );
    assert_eq!(
        format_one(
            &v,
            Event::BarbarianCampSpawned {
                camp: 0,
                at: Hex::new(30, 20),
            }
        )
        .text,
        "A barbarian camp appeared 48 tiles SE of Brasslock"
    );
    v.cities.iter_mut().find(|c| c.id == city).unwrap().pos = hex(1, 1);

    // Unit id replacement in OrderFailed.
    let sid = settler.0;
    assert_eq!(
        format_one(
            &v,
            Event::OrderFailed {
                player: PlayerId(0),
                reason: format!(
                    "Settler {sid} could not found a city: Too close to Brasslock (1 hex; cities need at least 4)"
                ),
            }
        )
        .text,
        "Your Settler 1 tile E of Brasslock could not found a city: Too close to Brasslock (1 hex; cities need at least 4)"
    );
    assert_eq!(
        format_one(
            &v,
            Event::OrderFailed {
                player: PlayerId(0),
                reason: format!(
                    "Settler {sid}: another city is being founded within 3 hexes; neither is founded."
                ),
            }
        )
        .text,
        "Your Settler 1 tile E of Brasslock: another city is being founded within 3 hexes; neither is founded."
    );
    assert_eq!(
        format_one(
            &v,
            Event::OrderFailed {
                player: PlayerId(0),
                reason: format!("Ranged attack by unit {sid} failed: no target"),
            }
        )
        .text,
        "Order failed: Ranged attack by your Settler 1 tile E of Brasslock failed: no target"
    );

    // City production refusal / skip / waiting as Category::Cities.
    v.cities.iter_mut().find(|c| c.id == city).unwrap().name = "Hymnal".into();
    let stopped = format_one(
        &v,
        Event::OrderFailed {
            player: PlayerId(0),
            reason: "Hymnal can no longer produce Settler: Settler needs population 2 (currently 1); its 38 Production stays banked".into(),
        },
    );
    assert_eq!(
        (stopped.category, stopped.tone, stopped.at),
        (Category::Cities, Tone::Bad, Some(hex(1, 1)))
    );
    assert_eq!(
        stopped.text,
        "Hymnal can no longer build Settler: it needs 2 population and the city has 1. Its 38 Production is kept for the Settler. Choose a new build."
    );
    assert_eq!(
        format_one(
            &v,
            Event::OrderFailed {
                player: PlayerId(0),
                reason: "Hymnal skipped queued Settler: Settler needs population 2 (currently 1)"
                    .into(),
            }
        )
        .text,
        "Hymnal dropped Settler from its plan: it needs 2 population and the city has 1."
    );
    assert_eq!(
        format_one(
            &v,
            Event::OrderFailed {
                player: PlayerId(0),
                reason: "Hymnal skipped queued Spearman: No room for the new unit: move a unit away from the city; kept in queue".into(),
            }
        )
        .text,
        "Hymnal's queued Spearman is waiting: no room for the new unit. It stays in the queue and starts by itself once it can."
    );
    assert_eq!(
        format_one(
            &v,
            Event::OrderFailed {
                player: PlayerId(0),
                reason: "Hymnal skipped queued Pikeman: No Iron to spare: all 6 of your Iron are in use. Bring another Iron deposit inside your borders, or build a Mine on one for +1 Iron; kept in queue".into(),
            }
        )
        .text,
        "Hymnal's queued Pikeman is waiting: all 6 of your Iron are in use. Bring another Iron deposit inside your borders, or build a Mine on one for +1 Iron. It stays in the queue and starts by itself once it can."
    );

    // Supply events: found, no deposit, shortage, levy shortage, restored, last user gone.
    let found = format_one(
        &v,
        Event::ResourcesRevealed {
            player: PlayerId(0),
            resource: Resource::Iron,
            city: Some(city),
            sources: 1,
            supply: 2,
        },
    );
    assert_eq!(found.text, "Iron found near Hymnal: +2 Iron supply");
    assert_eq!(found.icon, "resource-iron");
    assert_eq!(
        format_one(
            &v,
            Event::ResourcesRevealed {
                player: PlayerId(0),
                resource: Resource::Iron,
                city: None,
                sources: 0,
                supply: 0,
            }
        )
        .text,
        "Iron Working reveals Iron: you have no Iron deposit inside your borders yet. Bring one inside to get Iron."
    );
    let short = format_one(
        &v,
        Event::SupplyShortage {
            reason: None,
            player: PlayerId(0),
            resource: Resource::Iron,
            idle: 2,
            supplied: 6,
            used: 8,
        },
    );
    assert_eq!(
        short.text,
        "Short of Iron: 2 buildings or units are idle. You have 6 Iron and need 8. Bring another Iron deposit inside your borders, or build a Mine on one for +1 Iron."
    );
    assert_eq!(
        (short.tone, short.category, short.icon.as_str()),
        (Tone::Bad, Category::Economy, "resource-iron")
    );
    assert_eq!(
        format_one(
            &v,
            Event::SupplyShortage {
                reason: Some(legatum_core::events::ShortageReason::NoDeposit),
                player: PlayerId(0),
                resource: Resource::Coal,
                idle: 1,
                supplied: 0,
                used: 1,
            }
        )
        .text,
        "Short of Coal: 1 building or unit is idle. You have no Coal and need 1. Bring a Coal deposit inside your borders."
    );
    // The live Levy ends later than the one in this report.
    let mut levy_v = v.clone();
    levy_v
        .players
        .iter_mut()
        .find(|p| p.id == PlayerId(0))
        .unwrap()
        .levy = Some(Levy {
        until: 200,
        resources: vec![Resource::Coal],
    });
    levy_v.supply.retain(|s| s.resource != Resource::Coal);
    levy_v.supply.push(SupplyView {
        resource: Resource::Coal,
        revealed_by: None,
        revealed: true,
        supplied: breakdown(2, &[("Coal near Hymnal", 2)]),
        deposits: Vec::new(),
        used: breakdown(2, &[("Factory in Hymnal", 2)]),
        idle: Vec::new(),
        undelivered: Vec::new(),
        held: Vec::new(),
        spare: 0,
    });
    assert_eq!(
        format_one(
            &levy_v,
            Event::SupplyShortage {
                reason: Some(legatum_core::events::ShortageReason::Levy { free_turn: 170 }),
                player: PlayerId(0),
                resource: Resource::Coal,
                idle: 2,
                supplied: 0,
                used: 2,
            }
        )
        .text,
        "Short of Coal: 2 buildings or units are idle, because the Levy takes all your Coal until turn 170."
    );
    use legatum_core::events::ShortageReason::{InactiveDeposits, LeasedOut, Undelivered};
    for (reason, suffix) in [
        (None, ". 0 Coal available, 2 needed."),
        (
            Some(Undelivered),
            " (2 needed). Your delivery did not arrive.",
        ),
        (Some(LeasedOut), " (2 needed). All your Coal is leased out."),
        (
            Some(InactiveDeposits),
            " (2 needed). Your Coal deposits give no supply now.",
        ),
    ] {
        let line = format_one(
            &levy_v,
            Event::SupplyShortage {
                player: PlayerId(0),
                resource: Resource::Coal,
                idle: 2,
                supplied: 0,
                used: 2,
                reason,
            },
        );
        assert_eq!(
            line.text,
            format!("Short of Coal: 2 buildings or units are idle{suffix}")
        );
    }
    let restored = format_one(
        &v,
        Event::SupplyShortage {
            reason: None,
            player: PlayerId(0),
            resource: Resource::Iron,
            idle: 0,
            supplied: 8,
            used: 8,
        },
    );
    assert_eq!(restored.text, "Iron supply restored");
    assert_eq!(restored.tone, Tone::Good);
    let steel_short = format_one(
        &v,
        Event::SteelShortage {
            player: PlayerId(0),
            idle: 1,
            supplied: 0,
            used: 1,
        },
    );
    assert_eq!(
        steel_short.text,
        "Short of Steel. Build or restore a Forge for +1 Steel."
    );
    assert_eq!(steel_short.tone, Tone::Bad);
    let steel_restored = format_one(
        &v,
        Event::SteelShortage {
            player: PlayerId(0),
            idle: 0,
            supplied: 1,
            used: 1,
        },
    );
    assert_eq!(steel_restored.text, "Steel supply restored");
    assert_eq!(steel_restored.tone, Tone::Good);
    let munitions_short = format_one(
        &v,
        Event::MunitionsShortage {
            player: PlayerId(0),
            idle: 1,
            supplied: 0,
            used: 1,
        },
    );
    assert_eq!(
        munitions_short.text,
        "Short of Munitions. Build a Munitions Works and secure Niter and Coal."
    );
    assert_eq!(munitions_short.tone, Tone::Bad);
    let machines_short = format_one(
        &v,
        Event::MachinesShortage {
            player: PlayerId(0),
            idle: 1,
            supplied: 0,
            used: 1,
        },
    );
    assert_eq!(
        machines_short.text,
        "Short of Machines. Build a working Factory and secure Steel and Oil."
    );
    assert_eq!(machines_short.tone, Tone::Bad);
    let expiring = format_one(
        &v,
        Event::ResourceLeaseExpiring {
            player: PlayerId(0),
            from: PlayerId(1),
            resource: Resource::Oil,
            amount: 2,
            turns_left: 5,
        },
    );
    assert_eq!(
        expiring.text,
        "Your 2 Oil lease from Rome ends in 5 turns. Renew it to keep your supply."
    );
    assert_eq!(expiring.tone, Tone::Bad);
    let mut ind_v = v.clone();
    ind_v.rule_experiments.industry = true;
    let oil_reveal = format_one(
        &ind_v,
        Event::ResourcesRevealed {
            player: PlayerId(0),
            resource: Resource::Oil,
            city: None,
            sources: 0,
            supply: 0,
        },
    );
    assert_eq!(
        oil_reveal.text,
        "Combustion reveals Oil: you have no Oil deposit inside your borders yet. Without Oil, your Factories cannot make Machines for armour or aircraft. Trade for Oil or claim a deposit."
    );
    assert_eq!(
        format_one(
            &levy_v,
            Event::SupplyShortage {
                reason: None,
                player: PlayerId(0),
                resource: Resource::Coal,
                idle: 0,
                supplied: 0,
                used: 0,
            }
        )
        .text,
        "No building or unit uses Coal any more"
    );
}

#[test]
fn faction_goals_walls_sakoku_diwan_yam_raze_and_royal_tomb() {
    let (mut v, city, _, _) = base_view(
        [
            Faction::India,
            Faction::Byzantium,
            Faction::Rome,
            Faction::Sparta,
        ],
        [0, 0, 1, 2],
    );

    // Byzantium Walls of Constantinople.
    let got_byz = |p: u8, again: bool| Event::FactionGoalCompleted {
        player: PlayerId(p),
        faction: Faction::Byzantium,
        vp: 2,
        again,
    };
    let lost_byz = |p: u8| Event::FactionGoalLost {
        player: PlayerId(p),
        faction: Faction::Byzantium,
        vp: 2,
    };
    let built = format_one(&v, got_byz(1, false));
    assert_eq!(
        (built.text.as_str(), built.tone),
        (
            "Byzantium built the Walls of Constantinople (+2 VP while they stand)",
            Tone::Good
        )
    );
    assert_eq!(
        format_one(&v, got_byz(1, true)).text,
        "Byzantium rebuilt the Walls of Constantinople (+2 VP while they stand)"
    );
    let byz_lost_mate = format_one(&v, lost_byz(1));
    assert_eq!(
        byz_lost_mate.text,
        "Byzantium lost the Walls of Constantinople (−2 VP): they were destroyed when the city fell. Retake it and rebuild them to score again"
    );
    assert_eq!(byz_lost_mate.tone, Tone::Bad);
    let byz_lost_foe = format_one(&v, lost_byz(2));
    assert_eq!(
        byz_lost_foe.text,
        "Rome lost the Walls of Constantinople (−2 VP): they were destroyed when the city fell"
    );
    assert_eq!(byz_lost_foe.tone, Tone::Good);

    // Legacy Sakoku: FactionGoalLost folds into SakokuReopened.
    let sakoku = format_events(
        None,
        &v,
        &complete(vec![
            Event::FactionGoalLost {
                player: PlayerId(0),
                faction: Faction::India,
                vp: 2,
            },
            Event::SakokuReopened {
                player: PlayerId(0),
                turns: 40,
            },
        ]),
    );
    assert_eq!(sakoku.len(), 1);
    assert!(
        sakoku[0]
            .text
            .contains("You reopened the country after 40 turns closed")
    );

    // Imperial Diwan built vs transferred with city.
    let diwan_built = format_events(
        None,
        &v,
        &complete(vec![
            Event::ProductionCompleted {
                city,
                owner: PlayerId(0),
                item: ProductionItem::Building {
                    building: BuildingKind::ImperialDiwan,
                },
            },
            Event::FactionGoalCompleted {
                player: PlayerId(0),
                faction: Faction::India,
                vp: 2,
                again: false,
            },
        ]),
    );
    assert!(
        diwan_built
            .iter()
            .any(|l| l.category == Category::Victory
                && l.text.contains("built the Imperial Diwan in"))
    );
    let diwan_cap = format_events(
        None,
        &v,
        &complete(vec![
            Event::CityCaptured {
                city,
                from: PlayerId(2),
                to: PlayerId(0),
                bounty: None,
                walled: false,
            },
            Event::FactionGoalLost {
                player: PlayerId(2),
                faction: Faction::India,
                vp: 2,
            },
            Event::FactionGoalCompleted {
                player: PlayerId(0),
                faction: Faction::India,
                vp: 2,
                again: false,
            },
        ]),
    );
    let diwan_vic: Vec<_> = diwan_cap
        .iter()
        .filter(|l| l.category == Category::Victory)
        .collect();
    assert_eq!(diwan_vic.len(), 1);
    assert!(diwan_vic[0].text.contains("took the Imperial Diwan in"));

    // Mongols Yam Relay Station.
    let got_yam = |p: u8, again: bool| Event::FactionGoalCompleted {
        player: PlayerId(p),
        faction: Faction::Mongols,
        vp: 2,
        again,
    };
    let lost_yam = |p: u8| Event::FactionGoalLost {
        player: PlayerId(p),
        faction: Faction::Mongols,
        vp: 2,
    };
    let built_yam = |owner: u8| Event::ProductionCompleted {
        city,
        owner: PlayerId(owner),
        item: ProductionItem::Building {
            building: BuildingKind::YamRelayStation,
        },
    };
    let taken = |from: u8, to: u8| Event::CityCaptured {
        city,
        from: PlayerId(from),
        to: PlayerId(to),
        bounty: None,
        walled: false,
    };
    let vic = |evs: Vec<Event>| -> Vec<(String, Tone)> {
        format_events(None, &v, &complete(evs))
            .into_iter()
            .filter(|l| l.category == Category::Victory)
            .map(|l| (l.text, l.tone))
            .collect()
    };
    assert_eq!(
        vic(vec![built_yam(0), got_yam(0, false)]),
        vec![(
            "You built the Yam Relay Station in Tithe Station: every empire may cross your land at Peace now (+2 VP)".into(),
            Tone::Good
        )]
    );
    assert_eq!(
        vic(vec![taken(2, 0), lost_yam(2), got_yam(0, false)]),
        vec![(
            "You took the Yam Relay Station in Tithe Station from Rome: the open road is yours now, and every empire crosses your land at Peace (+2 VP)".into(),
            Tone::Good
        )]
    );
    assert_eq!(
        vic(vec![taken(0, 2), lost_yam(0), got_yam(2, false)]),
        vec![(
            "Rome took the Yam Relay Station in Tithe Station from you: the open road and the points went with the city. Retake it to get them back (−2 VP)".into(),
            Tone::Bad
        )]
    );
    assert_eq!(
        vic(vec![taken(255, 0), got_yam(0, true)])[0].0,
        "You took the Yam Relay Station back from the barbarians in Tithe Station (+2 VP)"
    );
    let razed_yam = Event::CityRazed {
        city,
        from: PlayerId(0),
        by: PlayerId(3),
        at: hex(2, 2),
        original_capital: false,
        sack_gold: None,
        camp: None,
        ordered: false,
        bombed: false,
        prize: false,
        walled: false,
    };
    assert_eq!(
        vic(vec![razed_yam, lost_yam(0)]),
        vec![(
            "Your Yam Relay Station is gone: its city was sacked, and the open road with it. It can be built again (−2 VP)".into(),
            Tone::Bad
        )]
    );

    // Celtic sack, ordered raze, warband camp, and gradual raze ticks.
    v.cities.clear();
    assert_eq!(
        format_one(
            &v,
            Event::CityRazed {
                city,
                from: PlayerId(2),
                by: PlayerId(0),
                at: hex(2, 2),
                original_capital: false,
                sack_gold: Some(180),
                camp: Some(hex(3, 2)),
                ordered: false,
                bombed: false,
                prize: false,
                walled: false,
            }
        )
        .text,
        "You sacked Rome's city at this tile and carried off 180 Gold and raised a warband camp near the ruins"
    );
    assert_eq!(
        format_one(
            &v,
            Event::CityRazed {
                city,
                from: PlayerId(2),
                by: PlayerId(0),
                at: hex(2, 2),
                original_capital: false,
                sack_gold: Some(30),
                camp: None,
                ordered: true,
                bombed: false,
                prize: false,
                walled: false,
            }
        )
        .text,
        "You razed at this tile and gained 30 Gold"
    );
    let tick_own = format_one(
        &v,
        Event::CityRazeTick {
            city,
            owner: PlayerId(0),
            from: PlayerId(2),
            at: hex(2, 2),
            population_left: 2,
            gold: 10,
        },
    );
    assert!(
        tick_own.text.contains("You are razing")
            && tick_own
                .text
                .contains("−1 population (2 left, 2 turns left) (+10 Gold)"),
        "{}",
        tick_own.text
    );
    let tick_no_gold = format_one(
        &v,
        Event::CityRazeTick {
            city,
            owner: PlayerId(0),
            from: PlayerId(2),
            at: hex(2, 2),
            population_left: 1,
            gold: 0,
        },
    );
    assert!(
        tick_no_gold
            .text
            .contains("−1 population (1 left, 1 turn left)")
    );
    assert!(!tick_no_gold.text.contains("Gold"));

    // Royal Tomb emblem & unmet Egypt hiding.
    let mut s_egypt = game_with(
        &[0, 1, 2],
        &[Faction::India, Faction::Egypt, Faction::Rome],
        RelationState::Peace,
    );
    let tomb_city = spawn_city(&mut s_egypt, 1, "Tithe Station", hex(2, 2));
    let mut v_egypt = view_of(s_egypt, 0);
    let tomb_stands = format_one(
        &v_egypt,
        Event::FactionGoalCompleted {
            player: PlayerId(1),
            faction: Faction::Egypt,
            vp: 2,
            again: false,
        },
    );
    assert_eq!(tomb_stands.icon, "emblem-tomb");

    let lost_tomb = Event::FactionGoalLost {
        player: PlayerId(1),
        faction: Faction::Egypt,
        vp: 2,
    };
    let razed_tomb = Event::CityRazed {
        city: tomb_city,
        from: PlayerId(1),
        by: PlayerId(2),
        at: hex(2, 2),
        original_capital: false,
        sack_gold: None,
        camp: None,
        ordered: false,
        bombed: false,
        prize: false,
        walled: false,
    };
    assert!(
        format_one(&v_egypt, lost_tomb.clone())
            .text
            .starts_with("Egypt lost Egypt's Royal Tomb: ")
    );
    assert_eq!(
        format_events(
            None,
            &v_egypt,
            &complete(vec![lost_tomb.clone(), razed_tomb.clone()])
        )[0]
        .text,
        "Egypt's Royal Tomb is gone: Tithe Station was razed. Egypt may build another"
    );
    // Unmet Egypt stays unnamed.
    v_egypt.diplomacy.met.retain(|t| *t != TeamId(1));
    v_egypt
        .diplomacy
        .relations
        .retain(|r| !r.between(TeamId(0), TeamId(1)));
    assert!(
        format_one(&v_egypt, lost_tomb.clone())
            .text
            .starts_with("An unknown empire lost the Royal Tomb: ")
    );
    assert_eq!(
        format_events(None, &v_egypt, &complete(vec![lost_tomb, razed_tomb]))[0].text,
        "The Royal Tomb is gone: Tithe Station was razed. Its empire may build another"
    );
}

#[test]
fn unit_upgrades_before_after_factions_unknown_and_aircraft() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::Switzerland, Faction::Rome],
        RelationState::War,
    );
    let c = spawn_city(&mut s, 0, "Bern", hex(2, 2));
    let u = spawn_unit(&mut s, 0, UnitKind::Spearman, hex(1, 1));
    let plane = spawn_aircraft(&mut s, c, UnitKind::Biplane);
    let before = view_of(s.clone(), 0);
    s.units.get_mut(&u).unwrap().kind = UnitKind::Rifleman;
    s.aircraft[0].kind = UnitKind::Fighter;
    let after = view_of(s, 0);

    let up_ev = Event::UnitUpgraded {
        unit: u,
        owner: PlayerId(0),
        to: UnitKind::Rifleman,
        gold: 210,
    };
    assert_eq!(
        format_events(Some(&before), &after, &complete(vec![up_ev.clone()]))[0].text,
        "Your Spearman upgraded to Rifleman for 210 Gold"
    );
    // Unknown earlier view -> "Your unit".
    assert_eq!(
        format_events(None, &after, &complete(vec![up_ev]))[0].text,
        "Your unit upgraded to Rifleman for 210 Gold"
    );
    // Aircraft upgrade.
    assert_eq!(
        format_events(
            Some(&before),
            &after,
            &complete(vec![Event::UnitUpgraded {
                unit: plane,
                owner: PlayerId(0),
                to: UnitKind::Fighter,
                gold: 210,
            }])
        )[0]
        .text,
        "Your Biplane upgraded to Fighter for 210 Gold"
    );

    // Faction-specific names on both sides (Sparta Spearman -> Pikeman).
    let mut sp = game_with(
        &[0, 1],
        &[Faction::Sparta, Faction::Rome],
        RelationState::War,
    );
    let su = spawn_unit(&mut sp, 0, UnitKind::Spearman, hex(1, 1));
    let sp_before = view_of(sp.clone(), 0);
    sp.units.get_mut(&su).unwrap().kind = UnitKind::Pikeman;
    let sp_after = view_of(sp, 0);
    assert_eq!(
        format_events(
            Some(&sp_before),
            &sp_after,
            &complete(vec![Event::UnitUpgraded {
                unit: su,
                owner: PlayerId(0),
                to: UnitKind::Pikeman,
                gold: 210,
            }])
        )[0]
        .text,
        "Your Spartan Hoplite upgraded to Pikeman for 210 Gold"
    );
}

#[test]
fn air_strike_volleys_bombardment_losses_and_single_death_rules() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::Switzerland, Faction::Rome],
        RelationState::War,
    );
    let base_city = spawn_city(&mut s, 0, "Bern", hex(0, 0));
    let foe_city = spawn_city(&mut s, 1, "Tithe Station", hex(2, 2));
    let bombers: Vec<UnitId> = (0..6)
        .map(|_| spawn_aircraft(&mut s, base_city, UnitKind::Bomber))
        .collect();
    let tank = spawn_unit(&mut s, 1, UnitKind::Tank, hex(2, 2));
    let mut before = view_of(s.clone(), 0);
    let mut after = before.clone();
    before.units.iter_mut().find(|u| u.id == tank).unwrap().hp = 32;
    before.cities.clear();
    after.cities.clear();

    let strike = |a: UnitId, damage: i32, hp_after: i32| Event::Battle {
        attacker: Attacker::Unit(a),
        attacker_owner: PlayerId(0),
        defender: Defender::Unit {
            unit: tank,
            owner: PlayerId(1),
            unit_kind: UnitKind::Tank,
        },
        at: Hex::new(2, 2),
        attacker_at: Some(Hex::new(0, 0)),
        attacker_strength: breakdown(90, &[]),
        defender_strength: breakdown(50, &[]),
        damage_to_attacker: 0,
        damage_to_defender: damage,
        attacker_roll: 0,
        defender_roll: 0,
        attacker_hp_after: 100,
        defender_hp_after: hp_after,
        ranged: true,
        air_strike: true,
        meeting: false,
        defender_leaving: false,
    };

    // 6 Bombers vs 32-HP Tank -> capped at −32 health, single destruction line.
    let damages = [222, 155, 108, 95, 88, 74];
    let mut evs: Vec<Event> = bombers
        .iter()
        .zip(damages)
        .map(|(&b, d)| strike(b, d, 0))
        .collect();
    evs.push(Event::UnitDestroyed {
        unit: tank,
        owner: PlayerId(1),
        unit_kind: UnitKind::Tank,
        at: hex(2, 2),
        unit_name: None,
    });
    let volley = format_events(Some(&before), &after, &complete(evs));
    assert_eq!(volley.len(), 1);
    assert_eq!(
        volley[0].text,
        "Your 6 Bombers struck Rome's Tank at this tile: −32 health, destroyed"
    );

    // Unknown starting HP omits overkill damage.
    let unknown = format_events(
        None,
        &after,
        &complete(vec![strike(bombers[0], 222, 0), strike(bombers[1], 155, 0)]),
    );
    assert_eq!(
        unknown[0].text,
        "Your 2 Bombers struck Rome's Tank at this tile: destroyed"
    );

    // Same-turn UnitUpgraded makes turn-start HP stale -> omits HP debit on volley & single hit.
    let upgraded_volley = format_events(
        Some(&before),
        &after,
        &complete(vec![
            Event::UnitUpgraded {
                unit: tank,
                owner: PlayerId(1),
                to: UnitKind::Tank,
                gold: 100,
            },
            strike(bombers[0], 222, 0),
            strike(bombers[1], 155, 0),
        ]),
    );
    let combat: Vec<_> = upgraded_volley
        .iter()
        .filter(|l| l.category == Category::Combat)
        .collect();
    assert_eq!(combat.len(), 1);
    assert_eq!(
        combat[0].text,
        "Your 2 Bombers struck Rome's Tank at this tile: destroyed"
    );

    let single_up = format_events(
        Some(&before),
        &after,
        &complete(vec![
            Event::UnitUpgraded {
                unit: tank,
                owner: PlayerId(1),
                to: UnitKind::Tank,
                gold: 100,
            },
            strike(bombers[0], 222, 0),
        ]),
    );
    let single_combat: Vec<_> = single_up
        .iter()
        .filter(|l| l.category == Category::Combat)
        .collect();
    assert_eq!(
        single_combat[0].text,
        "Your Bomber bombarded Rome's Tank at this tile, from 4 tiles NW: destroyed"
    );

    // City volley: fell to 0 health vs already 0 vs unknown.
    let mut city_before = view_of(s.clone(), 0);
    city_before.cities.retain(|c| c.id == foe_city);
    let mut city_after = city_before.clone();
    let city_strike = |a: UnitId, damage: i32| Event::Battle {
        attacker: Attacker::Unit(a),
        attacker_owner: PlayerId(0),
        defender: Defender::City {
            city: foe_city,
            owner: PlayerId(1),
        },
        at: hex(2, 2),
        attacker_at: Some(hex(0, 0)),
        attacker_strength: breakdown(90, &[]),
        defender_strength: breakdown(40, &[]),
        damage_to_attacker: 0,
        damage_to_defender: damage,
        attacker_roll: 0,
        defender_roll: 0,
        attacker_hp_after: 100,
        defender_hp_after: 0,
        ranged: true,
        air_strike: true,
        meeting: false,
        defender_leaving: false,
    };
    city_before.cities[0].hp = 5;
    city_after.cities[0].hp = 0;
    let fell = format_events(
        Some(&city_before),
        &city_after,
        &complete(vec![
            city_strike(bombers[0], 60),
            city_strike(bombers[1], 50),
        ]),
    );
    assert_eq!(
        fell[0].text,
        "Your 2 Bombers struck Rome's city Tithe Station: 110 total damage, the city fell to 0 health"
    );
    city_before.cities[0].hp = 0;
    let already_zero = format_events(
        Some(&city_before),
        &city_after,
        &complete(vec![
            city_strike(bombers[0], 40),
            city_strike(bombers[1], 35),
        ]),
    );
    assert_eq!(
        already_zero[0].text,
        "Your 2 Bombers struck Rome's city Tithe Station: 75 total damage (0 health left)"
    );
    let unknown_city = format_events(
        None,
        &city_after,
        &complete(vec![
            city_strike(bombers[0], 40),
            city_strike(bombers[1], 35),
        ]),
    );
    assert_eq!(
        unknown_city[0].text,
        "Your 2 Bombers struck Rome's city Tithe Station: 75 total damage (0 health left)"
    );

    // CityBombarded overkill & folding into bombed CityRazed; non-bombed sack stays separate.
    let surv_bomb = format_one(
        &city_after,
        Event::CityBombarded {
            city: foe_city,
            owner: PlayerId(1),
            by: PlayerId(0),
            at: hex(2, 2),
            population_lost: 1,
            population_left: 2,
            overkill: 1,
        },
    );
    assert_eq!(
        surv_bomb.text,
        "Rome's city Tithe Station lost 1 population to your air strikes spilling past its garrison: 2 left"
    );
    let fatal_bomb = format_events(
        None,
        &city_after,
        &complete(vec![
            Event::CityBombarded {
                city: foe_city,
                owner: PlayerId(1),
                by: PlayerId(0),
                at: hex(2, 2),
                population_lost: 1,
                population_left: 0,
                overkill: 1,
            },
            Event::CityRazed {
                city: foe_city,
                from: PlayerId(1),
                by: PlayerId(0),
                at: hex(2, 2),
                original_capital: false,
                sack_gold: None,
                camp: None,
                ordered: false,
                bombed: true,
                prize: false,
                walled: false,
            },
        ]),
    );
    assert_eq!(fatal_bomb.len(), 1);
    assert_eq!(
        fatal_bomb[0].text,
        "You destroyed Rome's city Tithe Station: its last population killed by air strikes spilling past its garrison"
    );
    let separate_sack = format_events(
        None,
        &city_after,
        &complete(vec![
            Event::CityBombarded {
                city: foe_city,
                owner: PlayerId(1),
                by: PlayerId(0),
                at: hex(2, 2),
                population_lost: 1,
                population_left: 1,
                overkill: 0,
            },
            Event::CityRazed {
                city: foe_city,
                from: PlayerId(1),
                by: PlayerId(0),
                at: hex(2, 2),
                original_capital: false,
                sack_gold: Some(100),
                camp: None,
                ordered: false,
                bombed: false,
                prize: false,
                walled: false,
            },
        ]),
    );
    assert_eq!(separate_sack.len(), 2);

    // #2097: enemy air strike destroying own unit -> single Losses line; unseen keeps UnitDestroyed under Losses.
    let my_scout = UnitId(99);
    let air_kill = Event::Battle {
        attacker: Attacker::Unit(UnitId(500)),
        attacker_owner: PlayerId(1),
        defender: Defender::Unit {
            unit: my_scout,
            owner: PlayerId(0),
            unit_kind: UnitKind::Scout,
        },
        at: hex(2, 2),
        attacker_at: None,
        attacker_strength: breakdown(60, &[]),
        defender_strength: breakdown(10, &[]),
        damage_to_attacker: 0,
        damage_to_defender: 100,
        attacker_roll: 0,
        defender_roll: 0,
        attacker_hp_after: 100,
        defender_hp_after: 0,
        ranged: true,
        air_strike: true,
        meeting: false,
        defender_leaving: false,
    };
    let scout_dead = Event::UnitDestroyed {
        unit: my_scout,
        owner: PlayerId(0),
        unit_kind: UnitKind::Scout,
        at: hex(2, 2),
        unit_name: None,
    };
    let loss_lines = format_events(None, &after, &complete(vec![air_kill, scout_dead.clone()]));
    assert_eq!(loss_lines.len(), 1);
    assert_eq!(
        (loss_lines[0].category, loss_lines[0].weight),
        (Category::Losses, 2)
    );
    assert_eq!(
        loss_lines[0].text,
        "Rome's air strike destroyed your Scout at this tile (from out of sight)."
    );
    let unseen = format_one(&after, scout_dead);
    assert_eq!((unseen.category, unseen.weight), (Category::Losses, 2));

    // #2153: single death and tile per fight.
    let mut agra_s = game_with(
        &[0, 1],
        &[Faction::Switzerland, Faction::Rome],
        RelationState::War,
    );
    spawn_city(&mut agra_s, 0, "Agra", hex(2, 2));
    let atk_tile = hex(6, 2);
    let def_tile = hex(7, 2);
    let my_pike = spawn_unit(&mut agra_s, 0, UnitKind::Pikeman, atk_tile);
    let foe_spear = spawn_unit(&mut agra_s, 1, UnitKind::Spearman, def_tile);
    let v_agra = view_of(agra_s, 0);

    let fight_lose = Event::Battle {
        attacker: Attacker::Unit(my_pike),
        attacker_owner: PlayerId(0),
        attacker_at: Some(atk_tile),
        defender: Defender::Unit {
            unit: foe_spear,
            owner: PlayerId(1),
            unit_kind: UnitKind::Spearman,
        },
        at: def_tile,
        attacker_strength: breakdown(20, &[]),
        defender_strength: breakdown(35, &[]),
        damage_to_attacker: 40,
        damage_to_defender: 20,
        attacker_roll: 0,
        defender_roll: 0,
        attacker_hp_after: 0,
        defender_hp_after: 80,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
    };
    // Named veteran attacker falls -> 2 lines, battle drops duplicate "was destroyed", death uses battle tile.
    let named_fall = format_events(
        None,
        &v_agra,
        &complete(vec![
            fight_lose.clone(),
            Event::UnitDestroyed {
                unit: my_pike,
                owner: PlayerId(0),
                unit_kind: UnitKind::Pikeman,
                at: atk_tile,
                unit_name: Some("1st Legio".into()),
            },
        ]),
    );
    assert_eq!(named_fall.len(), 2);
    assert!(!named_fall[0].text.contains("was destroyed"));
    assert!(named_fall[0].text.contains("5 tiles E of Agra"));
    assert!(named_fall[1].text.contains("1st Legio"));
    assert!(named_fall[1].text.contains("5 tiles E of Agra"));
    assert_eq!(named_fall[1].at, Some(def_tile));

    // Unnamed own attacker falls -> 1 line, keeps death sentence (Switzerland Pikeman = Reisläufer).
    let unnamed_fall = format_events(
        None,
        &v_agra,
        &complete(vec![
            fight_lose,
            Event::UnitDestroyed {
                unit: my_pike,
                owner: PlayerId(0),
                unit_kind: UnitKind::Pikeman,
                at: atk_tile,
                unit_name: None,
            },
        ]),
    );
    assert_eq!(unnamed_fall.len(), 1);
    assert!(
        unnamed_fall[0]
            .text
            .ends_with("Your Reisläufer was destroyed."),
        "{}",
        unnamed_fall[0].text
    );

    // Rival unit dies in melee with UnitDestroyed following -> drops duplicate death sentence on battle line.
    let fight_win = Event::Battle {
        attacker: Attacker::Unit(my_pike),
        attacker_owner: PlayerId(0),
        attacker_at: Some(atk_tile),
        defender: Defender::Unit {
            unit: foe_spear,
            owner: PlayerId(1),
            unit_kind: UnitKind::Scout,
        },
        at: def_tile,
        attacker_strength: breakdown(35, &[]),
        defender_strength: breakdown(10, &[]),
        damage_to_attacker: 12,
        damage_to_defender: 55,
        attacker_roll: 0,
        defender_roll: 0,
        attacker_hp_after: 88,
        defender_hp_after: 0,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
    };
    let rival_fall = format_events(
        None,
        &v_agra,
        &complete(vec![
            fight_win,
            Event::UnitDestroyed {
                unit: foe_spear,
                owner: PlayerId(1),
                unit_kind: UnitKind::Scout,
                at: def_tile,
                unit_name: None,
            },
        ]),
    );
    assert_eq!(rival_fall.len(), 2);
    assert!(!rival_fall[0].text.contains("was destroyed"));
    assert!(rival_fall[1].text.contains("was destroyed"));
    assert!(rival_fall[1].text.contains("5 tiles E of Agra"));

    // Fallen named veteran in combined assault preserves name in single line.
    let c_fight = |attacker: UnitId, hp_after: i32| Event::Battle {
        attacker: Attacker::Unit(attacker),
        attacker_owner: PlayerId(1),
        attacker_at: Some(def_tile),
        defender: Defender::Unit {
            unit: my_pike,
            owner: PlayerId(0),
            unit_kind: UnitKind::Pikeman,
        },
        at: atk_tile,
        attacker_strength: breakdown(20, &[]),
        defender_strength: breakdown(10, &[]),
        damage_to_attacker: 15,
        damage_to_defender: 60,
        attacker_roll: 0,
        defender_roll: 0,
        attacker_hp_after: 85,
        defender_hp_after: hp_after,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
    };
    let vet_assault = format_events(
        None,
        &v_agra,
        &complete(vec![
            c_fight(UnitId(201), 40),
            c_fight(UnitId(202), 0),
            Event::UnitDestroyed {
                unit: my_pike,
                owner: PlayerId(0),
                unit_kind: UnitKind::Pikeman,
                at: atk_tile,
                unit_name: Some("1 Gold".into()),
            },
        ]),
    );
    assert_eq!(vet_assault.len(), 1);
    assert!(
        vet_assault[0]
            .text
            .contains("1 Gold (your Reisläufer) was destroyed")
            && vet_assault[0].text.contains("combined assault"),
        "{}",
        vet_assault[0].text
    );
}

#[test]
fn interception_report_lines_and_helper_formatters() {
    let mut s = game_with(
        &[0, 1],
        &[Faction::Switzerland, Faction::Athens],
        RelationState::War,
    );
    let bern = spawn_city(&mut s, 0, "Bern", hex(4, 4));
    let my_bomber = spawn_aircraft(&mut s, bern, UnitKind::Bomber);
    let foe_city = spawn_city(&mut s, 1, "Athens", hex(9, 4));
    let foe_bomber = spawn_aircraft(&mut s, foe_city, UnitKind::Bomber);
    let mut v = view_of(s, 0);
    // Make enemy bomber visible in view (as when player saw its kind).
    let mut visible_foe = v.aircraft[0].clone();
    visible_foe.id = foe_bomber;
    visible_foe.owner = PlayerId(1);
    visible_foe.city = foe_city;
    v.aircraft.push(visible_foe);

    let duel = |striker: UnitId, striker_owner: u8, fighter_owner: u8| Event::Battle {
        attacker: Attacker::Unit(striker),
        attacker_owner: PlayerId(striker_owner),
        defender: Defender::Unit {
            unit: UnitId(77),
            owner: PlayerId(fighter_owner),
            unit_kind: UnitKind::Fighter,
        },
        at: hex(4, 4),
        attacker_at: None,
        attacker_strength: breakdown(36, &[("Bomber", 36)]),
        defender_strength: breakdown(58, &[("Fighter", 58)]),
        damage_to_attacker: 21,
        damage_to_defender: 12,
        attacker_roll: 90,
        defender_roll: 100,
        attacker_hp_after: 79,
        defender_hp_after: 88,
        ranged: false,
        air_strike: true,
        meeting: false,
        defender_leaving: false,
    };

    let raid = [duel(foe_bomber, 1, 0)];
    let plan = legatum_client::combat_fx::build_combat_plan(&raid, None, &v, false).unwrap();
    assert!(plan.intercepts[0].fighter_hit);
    assert!(!plan.intercepts[0].dogfight);

    let own_guard = format_one(&v, duel(foe_bomber, 1, 0));
    assert_eq!(
        own_guard.text,
        "Your Fighter from Bern intercepted Athens' Bomber: the strike did not land."
    );
    assert_eq!(own_guard.tone, Tone::Good);

    let own_raider = format_one(&v, duel(my_bomber, 0, 1));
    assert_eq!(
        own_raider.text,
        "Your Bomber was intercepted by Athens' Fighter from Bern: the strike did not land."
    );
    assert_eq!(own_raider.tone, Tone::Bad);

    // Unseen striker -> "air strike".
    let unseen = format_one(&v, duel(UnitId(999), 1, 0));
    assert_eq!(
        unseen.text,
        "Your Fighter from Bern intercepted Athens' air strike: the strike did not land."
    );

    // Mobile fighters meet over the raid tile. An escort duel says nothing about whether the Bomber got through.
    let mut over_bern = duel(UnitId(999), 1, 0);
    if let Event::Battle {
        meeting,
        damage_to_attacker,
        damage_to_defender,
        ..
    } = &mut over_bern
    {
        *meeting = true;
        *damage_to_attacker = 50;
        *damage_to_defender = 50;
    }
    let events = std::slice::from_ref(&over_bern);
    let plan = legatum_client::combat_fx::build_combat_plan(events, None, &v, false).unwrap();
    assert!(plan.intercepts[0].dogfight);
    assert_eq!(plan.intercepts[0].striker, UnitKind::Fighter);
    assert_eq!(plan.intercepts[0].meet_hex, hex(4, 4));
    assert_eq!(
        legatum_client::combat_fx::battle_cues(events, &v)[0].text,
        "Dogfight"
    );
    let escort = format_one(&v, over_bern.clone());
    assert_eq!(escort.tone, Tone::Neutral);
    assert_eq!(
        escort.text,
        "Athens' Fighter fought your Fighter in a dogfight."
    );
    for (attacker_hp, defender_hp, tone) in [
        (0, 40, Tone::Good),
        (40, 0, Tone::Bad),
        (0, 0, Tone::Neutral),
    ] {
        let mut loss = over_bern.clone();
        if let Event::Battle {
            attacker_hp_after,
            defender_hp_after,
            ..
        } = &mut loss
        {
            *attacker_hp_after = attacker_hp;
            *defender_hp_after = defender_hp;
        }
        let report = format_one(&v, loss);
        assert_eq!(report.tone, tone);
        assert!(report.text.contains("shot down"));
    }
    if let Event::Battle {
        damage_to_defender, ..
    } = &mut over_bern
    {
        *damage_to_defender = 0;
    }
    let stopped = format_one(&v, over_bern);
    assert_eq!(
        stopped.text,
        "Your Fighter intercepted Athens' air strike: the strike did not land."
    );

    // Public helper utilities in `report`.
    assert_eq!(UNKNOWN_EMPIRE, "an unknown empire");
    assert_eq!(cap("the Celts"), "The Celts");
    assert_eq!(age_name("Classical"), "Classical Age");
    assert_eq!(age_name("Machine Age"), "Machine Age");
    assert_eq!(thousands(1234567), "1,234,567");
    assert_eq!(thousands(-4200), "-4,200");
    assert_eq!(with_article("Archer"), "an Archer");
    assert_eq!(with_article("Scout"), "a Scout");
    assert_eq!(plural_unit("Spearman"), "Spearmen");
    assert_eq!(plural_unit("Infantry"), "Infantry");
    assert_eq!(plural_unit("Cavalry"), "Cavalry");
    assert_eq!(plural_unit("Galley"), "Galleys");
    assert_eq!(with_the("Celts"), "the Celts");
    assert_eq!(with_the("Mongols & Rome"), "the Mongols and Rome");
    assert_eq!(wonder_lost_refund(0, 0, "Bern", None), None);
    assert_eq!(
        wonder_lost_refund(1200, 600, "Bern", None).as_deref(),
        Some("You got 600 Gold back, half the 1,200 Production Bern had put into it.")
    );
    assert_eq!(
        wonder_lost_refund(1200, 0, "Thebes", Some(Faction::Egypt)).as_deref(),
        Some("The 1,200 Food Thebes had put into it is lost.")
    );

    // `ReportLine::short` keeps a long line's first sentence and opens the rest under it.
    let long = format_one(
        &v,
        Event::OrderFailed {
            player: PlayerId(0),
            reason: "Bern can no longer produce Settler: Settler needs population 2 (currently 1); its 38 Production stays banked".into(),
        },
    );
    let (head, tail) = long.short();
    assert_eq!(
        head,
        "Bern can no longer build Settler: it needs 2 population and the city has 1."
    );
    assert_eq!(
        tail,
        Some("Its 38 Production is kept for the Settler. Choose a new build.")
    );
}
