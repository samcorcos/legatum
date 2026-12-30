//! Parity tests for `legatum_client::{lobby, deals, diplomacy, rel, path, reach, enemy_reach}`
//! ported from `app/src/lobby.test.ts`, `app/src/lobbySeats.test.ts`, `app/src/deals.test.ts`,
//! `app/src/diplomacy.test.ts`, and `app/src/enemyReach.test.ts`.

mod common;

use common::{alliance_rel, game_sized, game_with, hex, proposal, spawn_unit, unit_view, view_of};
use legatum_client::deals::{
    Forecast, clamp_gold, clamp_gpt, clamp_resource, free_exportable_resource, free_gpt,
    gpt_for_viewer, mutually_revealed_resources, offer_gold_forecast, offer_gpt_forecast,
    offer_resources_forecast, their_exportable_resource, with_deal_terms,
};
use legatum_client::diplomacy::{
    borders_open, can_gift_to, empire_name, ends_offers, free_gold, gift_recipient,
    gold_for_viewer, queue_diplomacy, queued_war_teams, war_declaration, with_queued_wars,
};
use legatum_client::enemy_reach::{EnemyReach, is_threat};
use legatum_client::lobby::{
    FactionChoice, Lobby, LobbyMode, MapSize, MapSizeId, SlotKind, SlotPatch, active_count,
    add_slot, blitz_lines, build_setup, new_lobby, notes, opponents_summary, problems, remove_slot,
    set_difficulty, set_map_size, set_slot, shared_teams, sheet_teams, team_label, teams,
    watching_all,
};
use legatum_client::reach::reach_tiles;
use legatum_client::rel::{allied_owner, at_war, can_enter, relation_with};
use legatum_client::route::preview_route;
use legatum_core::diplomacy::{
    Agreement, DiplomaticAction, NewWar, RelationState, ResourceTerm, TreatyKind,
};
use legatum_core::resources::Resource;
use legatum_core::view::PlayerView;
use legatum_core::*;
use std::collections::{BTreeMap, BTreeSet};

// ---- lobby helpers ----

fn solo(seed: &str) -> Lobby {
    new_lobby(LobbyMode::Solo, seed.into(), AiDifficulty::Hard)
}

fn host(seed: &str) -> Lobby {
    new_lobby(LobbyMode::Host, seed.into(), AiDifficulty::Hard)
}

fn patch_kind(kind: SlotKind) -> SlotPatch {
    SlotPatch {
        kind: Some(kind),
        ..Default::default()
    }
}

fn patch_team(team: u32) -> SlotPatch {
    SlotPatch {
        team: Some(team),
        ..Default::default()
    }
}

fn patch_faction(faction: FactionChoice) -> SlotPatch {
    SlotPatch {
        faction: Some(faction),
        ..Default::default()
    }
}

fn patch_name(name: &str) -> SlotPatch {
    SlotPatch {
        name: Some(name.into()),
        ..Default::default()
    }
}

fn retag(mut l: Lobby, f: impl Fn(usize) -> u32) -> Lobby {
    for _ in 0..8 {
        if l.slots.len() >= 8 {
            break;
        }
        l = add_slot(&l);
    }
    assert_eq!(l.slots.len(), 8);
    for i in 0..l.slots.len() {
        l = set_slot(&l, i, &patch_team(f(i)));
    }
    l
}

fn four_teams(l: Lobby) -> Lobby {
    retag(l, |i| (i % 4) as u32)
}

fn coop(l: Lobby) -> Lobby {
    retag(l, |i| if i < 2 { 0 } else { (i - 1) as u32 })
}

// ---- lobby.test.ts parity ----

#[test]
fn lobby_defaults_solo_host_teams_and_turn_limit() {
    let s = solo("42");
    assert_eq!(s.map_size, MapSize::Id(MapSizeId::Standard));
    assert_eq!(
        s.slots.iter().map(|x| x.kind).collect::<Vec<_>>(),
        vec![
            SlotKind::You,
            SlotKind::Ai,
            SlotKind::Ai,
            SlotKind::Ai,
            SlotKind::Ai,
            SlotKind::Ai
        ]
    );
    assert!(
        s.slots[1..]
            .iter()
            .all(|x| x.difficulty == AiDifficulty::Hard)
    );
    let setup = build_setup(&s).unwrap();
    assert_eq!(setup.players.len(), 6);
    assert_eq!(setup.players.iter().filter(|p| p.is_human).count(), 1);
    assert_eq!(
        setup
            .players
            .iter()
            .map(|p| p.team)
            .collect::<BTreeSet<_>>()
            .len(),
        6
    );
    assert!(teams(&s).iter().all(|t| t.target == 10));
    assert_eq!(
        (setup.width, setup.height, setup.turn_limit),
        (48, 32, None)
    );
    assert!(problems(&s).is_empty());

    // Host defaults to free-for-all; co-op is opt-in.
    let h = host("42");
    assert_eq!(
        h.slots.iter().map(|x| x.kind).collect::<Vec<_>>(),
        vec![
            SlotKind::You,
            SlotKind::Human,
            SlotKind::Ai,
            SlotKind::Ai,
            SlotKind::Ai,
            SlotKind::Ai
        ]
    );
    assert!(teams(&h).iter().all(|t| t.target == 10));
    assert_eq!(build_setup(&h).unwrap().turn_limit, None);
    let converted = set_slot(&h, 1, &patch_kind(SlotKind::Ai));
    assert_eq!(converted.slots[1].difficulty, AiDifficulty::Hard);

    let together = coop(h);
    let ts = teams(&together);
    assert_eq!(ts[0].slots, vec![0, 1]);
    assert_eq!(ts[0].target, 20);
    assert!(ts[1..].iter().all(|t| t.target == 10));
    assert!(problems(&together).is_empty());

    // Four teams of two; team of three needs 30 VP.
    let mut ft = four_teams(solo("1"));
    assert_eq!(
        teams(&ft).iter().map(|t| t.slots.len()).collect::<Vec<_>>(),
        vec![2, 2, 2, 2]
    );
    assert_eq!(teams(&ft)[0].slots, vec![0, 4]);
    ft = set_slot(&ft, 1, &patch_team(0));
    assert_eq!(teams(&ft)[0].target, 30);
}

#[test]
fn lobby_player_ordering_closed_seats_validation_and_host_stability() {
    // Humans come first in build_setup player order.
    let mut l = host("9");
    l = set_slot(&l, 1, &patch_kind(SlotKind::Ai));
    l = set_slot(&l, 5, &patch_kind(SlotKind::Human));
    assert_eq!(l.slots[5].name, "Player 6");
    let setup = build_setup(&l).unwrap();
    assert_eq!(
        setup.players[..2]
            .iter()
            .map(|p| p.is_human)
            .collect::<Vec<_>>(),
        vec![true, true]
    );
    assert!(setup.players[2..].iter().all(|p| !p.is_human));

    // Closed seats left out; Small recommended for 4 empires on Standard.
    let mut c = solo("5");
    c = set_slot(&c, 5, &patch_kind(SlotKind::Closed));
    c = set_slot(&c, 4, &patch_kind(SlotKind::Closed));
    assert!(notes(&c)[0].contains("Small is recommended"));
    c.map_size = MapSize::Id(MapSizeId::Small);
    assert!(notes(&c).is_empty());
    let cs = build_setup(&c).unwrap();
    assert_eq!(cs.players.len(), 4);
    assert_eq!((cs.width, cs.height, cs.turn_limit), (40, 26, None));

    // Validation blocks: one team, bad seed, fewer than 2 empires, empty human name.
    let mut one_team = solo("5");
    for i in 1..one_team.slots.len() {
        one_team = set_slot(&one_team, i, &patch_team(0));
    }
    assert!(problems(&one_team).join(" ").contains("one team"));
    assert!(problems(&solo("abc")).join(" ").contains("seed"));
    let mut two = solo("5");
    for _ in 0..8 {
        if two.slots.len() <= 2 {
            break;
        }
        let last = two.slots.len() - 1;
        two = remove_slot(&two, last);
    }
    assert_eq!(two.slots.len(), 2);
    assert_eq!(remove_slot(&two, 1).slots.len(), 2);
    two = set_slot(&two, 1, &patch_kind(SlotKind::Closed));
    assert!(problems(&two).join(" ").contains("two empires"));
    let blank_name = set_slot(&solo("5"), 0, &patch_name("   "));
    assert!(problems(&blank_name).join(" ").contains("name"));

    // Host allows 1-8 humans and closes removed seats stably without shifting ids.
    let mut h = host("5");
    h = set_slot(&h, 1, &patch_name("Alice"));
    h = set_slot(&h, 2, &patch_kind(SlotKind::Human));
    h = set_slot(&h, 2, &patch_name("Bob"));
    let removed = remove_slot(&h, 1);
    assert_eq!(removed.slots.len(), h.slots.len());
    assert_eq!(removed.slots[1].kind, SlotKind::Closed);
    assert_eq!(removed.slots[2], h.slots[2]);
    assert_eq!(
        build_setup(&removed).unwrap().players[..2]
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Player 1", "Bob"]
    );

    let mut all_humans = host("5");
    for _ in 0..8 {
        if all_humans.slots.len() >= 8 {
            break;
        }
        all_humans = add_slot(&all_humans);
    }
    assert_eq!(all_humans.slots.len(), 8);
    for i in 1..8 {
        all_humans = set_slot(&all_humans, i, &patch_kind(SlotKind::Human));
    }
    assert!(problems(&all_humans).is_empty());
    assert_eq!(
        build_setup(&all_humans)
            .unwrap()
            .players
            .iter()
            .filter(|p| p.is_human)
            .count(),
        8
    );

    // Difficulty applies to all AIs and never enables search.
    let easy = set_difficulty(&solo("5"), AiDifficulty::Easy);
    let easy_setup = build_setup(&easy).unwrap();
    assert!(
        easy_setup.players[1..]
            .iter()
            .all(|p| p.difficulty == AiDifficulty::Easy && !p.search)
    );
}

#[test]
fn lobby_random_factions_deterministic_and_skip_beta_while_manual_beta_allowed() {
    let a: Vec<Faction> = build_setup(&solo("123"))
        .unwrap()
        .players
        .iter()
        .map(|p| p.faction)
        .collect();
    let b: Vec<Faction> = build_setup(&solo("123"))
        .unwrap()
        .players
        .iter()
        .map(|p| p.faction)
        .collect();
    assert_eq!(a, b);

    // Across 80 seeds, all-Random 8-seat lobbies never draw Russia or Inca.
    for seed in 1..=80 {
        let mut full = add_slot(&add_slot(&solo(&seed.to_string())));
        for i in 0..full.slots.len() {
            full = set_slot(&full, i, &patch_faction(FactionChoice::Random));
        }
        let picked: Vec<Faction> = build_setup(&full)
            .unwrap()
            .players
            .iter()
            .map(|p| p.faction)
            .collect();
        assert!(
            !picked.contains(&Faction::Russia),
            "seed {seed} drew Russia"
        );
        assert!(!picked.contains(&Faction::Inca), "seed {seed} drew Inca");
    }

    // Manual beta picks work on both human and AI seats while Random AIs skip beta.
    let mut manual = set_slot(
        &solo("7"),
        0,
        &patch_faction(FactionChoice::Is(Faction::Russia)),
    );
    manual = set_slot(&manual, 1, &patch_faction(FactionChoice::Is(Faction::Inca)));
    assert!(problems(&manual).is_empty());
    let setup = build_setup(&manual).unwrap();
    assert_eq!(setup.players[0].faction, Faction::Russia);
    assert_eq!(setup.players[1].faction, Faction::Inca);
    assert!(
        setup.players[2..]
            .iter()
            .all(|p| p.faction != Faction::Russia && p.faction != Faction::Inca)
    );
}

#[test]
fn lobby_set_map_size_snapping_customised_seats_humans_and_host_rooms() {
    let full = || add_slot(&add_slot(&solo("1")));

    // Small trims default 6 to 4 from bottom.
    let small = set_map_size(&solo("1"), MapSizeId::Small);
    assert_eq!(small.map_size, MapSize::Id(MapSizeId::Small));
    assert_eq!(
        small
            .slots
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Player 1", "AI 2", "AI 3", "AI 4"]
    );
    assert!(notes(&small).is_empty() && problems(&small).is_empty());

    // Small -> Standard raises 4 (and 3) to Standard default 6.
    let std = set_map_size(&small, MapSizeId::Standard);
    assert_eq!(active_count(&std), 6);
    assert!(
        std.slots[4..]
            .iter()
            .all(|s| s.kind == SlotKind::Ai && s.faction == FactionChoice::Random)
    );
    assert_eq!(
        active_count(&set_map_size(&remove_slot(&small, 3), MapSizeId::Standard)),
        6
    );

    // Untouched AI seats reset to size defaults; Large -> Standard returns to 6; Small -> Large raises to 8.
    assert_eq!(active_count(&set_map_size(&full(), MapSizeId::Standard)), 6);
    let five = remove_slot(&solo("1"), 5);
    assert_eq!(active_count(&set_map_size(&five, MapSizeId::Standard)), 6);
    assert_eq!(active_count(&set_map_size(&five, MapSizeId::Small)), 4);
    let large = set_map_size(&small, MapSizeId::Large);
    assert_eq!(active_count(&large), 8);
    assert_eq!(active_count(&set_map_size(&large, MapSizeId::Standard)), 6);

    // Customised seats keep in-range counts and resist trimming.
    let named = set_slot(&full(), 1, &patch_name("Boudica"));
    assert_eq!(active_count(&set_map_size(&named, MapSizeId::Standard)), 8);
    let chosen = set_slot(&five, 2, &patch_faction(FactionChoice::Is(Faction::Celts)));
    assert_eq!(active_count(&set_map_size(&chosen, MapSizeId::Standard)), 5);

    let mut all_custom = full();
    for i in 1..8 {
        all_custom = if i % 2 == 1 {
            set_slot(
                &all_custom,
                i,
                &patch_faction(FactionChoice::Is(Faction::Celts)),
            )
        } else {
            set_slot(&all_custom, i, &patch_name("Rival"))
        };
    }
    let custom_small = set_map_size(&all_custom, MapSizeId::Small);
    assert_eq!(active_count(&custom_small), 8);
    assert_eq!(notes(&custom_small).len(), 1);

    // One uncustomised seat among customised ones is the only one trimmed.
    let mut one_default = full();
    for i in 1..8 {
        if i != 5 {
            one_default = set_slot(
                &one_default,
                i,
                &patch_faction(FactionChoice::Is(Faction::Celts)),
            );
        }
    }
    assert_eq!(
        active_count(&set_map_size(&one_default, MapSizeId::Small)),
        7
    );

    // Never removes human seats; preserves at least two teams.
    let mut h_four = coop(host("1"));
    h_four = set_slot(&h_four, 7, &patch_kind(SlotKind::Human));
    h_four = set_slot(&h_four, 6, &patch_kind(SlotKind::Human));
    let h_small = set_map_size(&h_four, MapSizeId::Small);
    assert_eq!(active_count(&h_small), 4);
    assert_eq!(
        h_small
            .slots
            .iter()
            .filter(|s| matches!(s.kind, SlotKind::You | SlotKind::Human))
            .count(),
        4
    );

    let mut two_teams = full();
    for i in 1..8 {
        two_teams = set_slot(&two_teams, i, &patch_team(if i < 4 { 0 } else { 1 }));
    }
    let two_small = set_map_size(&two_teams, MapSizeId::Small);
    assert_eq!(active_count(&two_small), 4);
    assert_eq!(teams(&two_small).len(), 2);
    assert!(problems(&two_small).is_empty());

    // Host rooms close trimmed AI seats without shifting ids, and reopen them on raising.
    let mut hr = set_map_size(&host("1"), MapSizeId::Large);
    assert_eq!(hr.slots.len(), 8);
    hr = set_slot(&hr, 1, &patch_kind(SlotKind::Human));
    let hr_small = set_map_size(&hr, MapSizeId::Small);
    assert_eq!(hr_small.slots.len(), 8);
    assert!(
        hr_small.slots[4..]
            .iter()
            .all(|s| s.kind == SlotKind::Closed)
    );
    let hr_back = set_map_size(&hr_small, MapSizeId::Standard);
    assert_eq!(active_count(&hr_back), 6);
    assert_eq!(
        (hr_back.slots[4].kind, hr_back.slots[5].kind),
        (SlotKind::Ai, SlotKind::Ai)
    );

    // Player can still add beyond Small afterwards -> notes warns.
    let over = add_slot(&set_map_size(&solo("1"), MapSizeId::Small));
    assert_eq!(notes(&over).len(), 1);

    // Every MapSizeId default sits within its [min, max].
    for size in MapSizeId::ALL {
        let (_, _, min, max, def) = size.spec();
        assert!((min..=max).contains(&def), "{size:?}");
    }
}

#[test]
fn lobby_seats_team_labels_watching_sheet_teams_and_opponents_summary() {
    let l = solo("1");
    assert!(!shared_teams(&l));
    assert!(!watching_all(&l));
    assert_eq!(opponents_summary(&l), "5 random peoples");
    assert_eq!(blitz_lines().len(), 2);

    // Team labels numbered 1, 2, 3 in order of first appearance with no gaps.
    let mut gapped = l.clone();
    for (i, t) in [5u32, 2, 5, 9].into_iter().enumerate() {
        gapped.slots[i].team = t;
    }
    assert_eq!([5, 2, 9].map(|t| team_label(&gapped, t)), [1, 2, 3]);
    assert!(shared_teams(&gapped));

    // Watching mode flips true when seat 0 becomes AI.
    let watch = set_slot(&l, 0, &patch_kind(SlotKind::Ai));
    assert!(watching_all(&watch));

    // sheet_teams: lone seat gets only in-use teams; shared seat also gets one new team.
    let alone_opts = sheet_teams(&l, 1);
    assert_eq!(alone_opts.len(), l.slots.len());
    assert!(alone_opts.iter().all(|(_, is_new)| !is_new));

    let shared = set_slot(&l, 1, &patch_team(0));
    let shared_opts = sheet_teams(&shared, 1);
    assert_eq!(shared_opts.iter().filter(|(_, n)| *n).count(), 1);
    let (new_team, is_new) = *shared_opts.last().unwrap();
    assert!(is_new);
    assert!(shared.slots.iter().all(|s| s.team != new_team));

    let named_opp = set_slot(
        &set_slot(
            &shared,
            1,
            &patch_faction(FactionChoice::Is(Faction::Sparta)),
        ),
        2,
        &patch_faction(FactionChoice::Is(Faction::Rome)),
    );
    assert_eq!(
        opponents_summary(&named_opp),
        "Sparta, Rome and 3 random · 5 teams"
    );
}

// ---- deals.test.ts parity ----

fn deals_view(gold: i32, gpt: i32) -> PlayerView {
    let s = game_with(
        &[0, 1, 2],
        &[Faction::Rome, Faction::Sparta, Faction::Egypt],
        RelationState::Peace,
    );
    let mut v = view_of(s, 0);
    v.economy.gold = gold;
    v.economy.gold_per_turn.total = gpt;
    v.diplomacy.commercial_partners = vec![PlayerId(1), PlayerId(2)];
    v
}

#[test]
fn deals_clamping_with_deal_terms_gold_and_gpt_forecasts() {
    assert_eq!((clamp_gold(1500), clamp_gold(-1500)), (999, -999));
    assert_eq!((clamp_gpt(1500), clamp_gpt(-1500)), (999, -999));
    assert_eq!((clamp_resource(150), clamp_resource(-150)), (99, -99));

    let base = Order::ProposeTreaty {
        to: TeamId(1),
        kind: TreatyKind::Peace,
        gold: 40,
        gold_per_turn: 10,
        food_per_turn: 0,
        resources: vec![ResourceTerm {
            resource: Resource::Iron,
            amount: 1,
        }],
    };
    assert_eq!(
        with_deal_terms(
            &base,
            0,
            0,
            0,
            &[ResourceTerm {
                resource: Resource::Iron,
                amount: 0
            }]
        ),
        Order::ProposeTreaty {
            to: TeamId(1),
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        }
    );

    // Gold forecast & queued treasury deductions.
    let v = deals_view(120, 10);
    assert_eq!(offer_gold_forecast(&v, 0, &[]), None);
    assert_eq!(
        offer_gold_forecast(&v, 40, &[]),
        Some(Forecast {
            tone: "cost",
            text: "You pay 40 Gold when they accept.".into(),
            error: None,
        })
    );
    assert_eq!(
        offer_gold_forecast(
            &v,
            40,
            &[Order::GiveGold {
                to: PlayerId(1),
                amount: 100
            }]
        ),
        Some(Forecast {
            tone: "cost",
            text: "You pay 40 Gold when they accept.".into(),
            error: Some("You have 20 Gold, so offer at most 20.".into()),
        })
    );
    assert_eq!(
        offer_gold_forecast(
            &v,
            40,
            &[Order::ProposeTreaty {
                to: TeamId(2),
                kind: TreatyKind::OpenBorders,
                gold: 100,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: Vec::new(),
            }]
        )
        .unwrap()
        .error
        .as_deref(),
        Some("You have 20 Gold, so offer at most 20.")
    );
    assert_eq!(
        free_gold(
            &v,
            &[
                Order::ProposeTreaty {
                    to: TeamId(2),
                    kind: TreatyKind::OpenBorders,
                    gold: -100,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                },
                Order::GiveGold {
                    to: PlayerId(1),
                    amount: 30,
                },
            ]
        ),
        90
    );
    assert_eq!(
        offer_gold_forecast(&v, -40, &[]),
        Some(Forecast {
            tone: "gain",
            text: "They pay you 40 Gold when they accept.".into(),
            error: None,
        })
    );

    // GPT forecast & solvency cap.
    assert_eq!(offer_gpt_forecast(&v, 0, &[]), None);
    assert_eq!(
        offer_gpt_forecast(&v, 6, &[]),
        Some(Forecast {
            tone: "cost",
            text:
                "You pay 6 Gold a turn for 30 turns (180 total). You have 10 Gold a turn to spare."
                    .into(),
            error: None,
        })
    );
    assert_eq!(
        offer_gpt_forecast(&v, 12, &[]),
        Some(Forecast {
            tone: "cost",
            text: "You pay 12 Gold a turn for 30 turns (360 total).".into(),
            error: Some("You have 10 Gold a turn to spare, so offer at most 10.".into()),
        })
    );
    let zero_gpt = deals_view(120, 0);
    assert_eq!(
        offer_gpt_forecast(&zero_gpt, 5, &[])
            .unwrap()
            .error
            .as_deref(),
        Some("You have no spare Gold income to promise.")
    );
    assert_eq!(
        free_gpt(
            &v,
            &[Order::ProposeTreaty {
                to: TeamId(2),
                kind: TreatyKind::OpenBorders,
                gold: 0,
                gold_per_turn: 6,
                food_per_turn: 0,
                resources: Vec::new(),
            }]
        ),
        4
    );
    assert_eq!(
        offer_gpt_forecast(&v, -8, &[]),
        Some(Forecast {
            tone: "gain",
            text: "They pay you 8 Gold a turn for 30 turns (240 total).".into(),
            error: None,
        })
    );

    // Viewer sign convention for Gold & GPT.
    let mut inc = proposal(1, TreatyKind::Peace, 1, 0, 1, 8);
    inc.gold = 40;
    inc.gold_per_turn = 10;
    assert_eq!(
        (gold_for_viewer(&v, &inc), gpt_for_viewer(&v, &inc)),
        (40, 10)
    );
    let mut out = proposal(2, TreatyKind::Peace, 0, 1, 0, 8);
    out.gold = 40;
    out.gold_per_turn = 10;
    assert_eq!(
        (gold_for_viewer(&v, &out), gpt_for_viewer(&v, &out)),
        (-40, -10)
    );
}

#[test]
fn deals_strategic_resource_leases_open_proposals_and_inca_gifts() {
    let mut v = deals_view(100, 12);
    v.diplomacy.spare_supply.insert(
        PlayerId(0),
        BTreeMap::from([(Resource::Iron, 2), (Resource::Niter, 1)]),
    );
    v.diplomacy.spare_supply.insert(
        PlayerId(1),
        BTreeMap::from([(Resource::Iron, 0), (Resource::Niter, 3)]),
    );
    v.diplomacy
        .spare_supply
        .insert(PlayerId(2), BTreeMap::from([(Resource::Iron, 1)]));

    assert_eq!(
        mutually_revealed_resources(&v, TeamId(1), &[]),
        vec![Resource::Iron, Resource::Niter]
    );
    assert_eq!(
        mutually_revealed_resources(&v, TeamId(2), &[]),
        vec![Resource::Iron]
    );
    assert_eq!(
        their_exportable_resource(&v, TeamId(1), Resource::Niter, &[]),
        3
    );
    assert_eq!(free_exportable_resource(&v, &[], Resource::Iron), 2);
    assert_eq!(
        free_exportable_resource(
            &v,
            &[Order::ProposeTreaty {
                to: TeamId(2),
                kind: TreatyKind::Trade,
                gold: 0,
                gold_per_turn: 0,
                food_per_turn: 0,
                resources: vec![ResourceTerm {
                    resource: Resource::Iron,
                    amount: 1,
                }],
            }],
            Resource::Iron
        ),
        1
    );
    assert_eq!(
        offer_resources_forecast(
            &v,
            TeamId(1),
            &[ResourceTerm {
                resource: Resource::Iron,
                amount: 1,
            }],
            &[]
        ),
        vec![Forecast {
            tone: "cost",
            text: "You supply 1 Iron for 30 turns. You have 2 spare.".into(),
            error: None,
        }]
    );
    assert_eq!(
        offer_resources_forecast(
            &v,
            TeamId(1),
            &[ResourceTerm {
                resource: Resource::Iron,
                amount: 3,
            }],
            &[]
        )[0]
        .error
        .as_deref(),
        Some("You have 2 spare Iron, so offer at most 2.")
    );
    assert_eq!(
        offer_resources_forecast(
            &v,
            TeamId(1),
            &[ResourceTerm {
                resource: Resource::Niter,
                amount: -2,
            }],
            &[]
        ),
        vec![Forecast {
            tone: "gain",
            text: "They supply 2 Niter for 30 turns.".into(),
            error: None,
        }]
    );
    assert_eq!(
        offer_resources_forecast(
            &v,
            TeamId(1),
            &[ResourceTerm {
                resource: Resource::Niter,
                amount: -5,
            }],
            &[]
        )[0]
        .error
        .as_deref(),
        Some("They have 3 spare Niter, so ask for at most 3.")
    );

    // Open outgoing proposal pledge + multi-seat single-recipient rule.
    let s_team = game_with(
        &[0, 1, 1],
        &[Faction::Rome, Faction::Sparta, Faction::Egypt],
        RelationState::Peace,
    );
    let mut tv = view_of(s_team, 0);
    tv.diplomacy.commercial_partners = vec![PlayerId(1), PlayerId(2)];
    let mut open_prop = proposal(7, TreatyKind::Trade, 0, 2, 0, 7);
    open_prop.resources = vec![ResourceTerm {
        resource: Resource::Iron,
        amount: 1,
    }];
    tv.diplomacy.proposals.push(open_prop);
    tv.diplomacy
        .spare_supply
        .insert(PlayerId(0), BTreeMap::from([(Resource::Iron, 1)]));
    tv.diplomacy
        .spare_supply
        .insert(PlayerId(1), BTreeMap::from([(Resource::Iron, 1)]));
    tv.diplomacy
        .spare_supply
        .insert(PlayerId(2), BTreeMap::from([(Resource::Niter, 2)]));

    assert_eq!(free_exportable_resource(&tv, &[], Resource::Iron), 0);
    assert_eq!(
        offer_resources_forecast(
            &tv,
            TeamId(1),
            &[ResourceTerm {
                resource: Resource::Iron,
                amount: 1,
            }],
            &[]
        )[0]
        .error
        .as_deref(),
        Some("Your spare Iron is already pledged in an open offer.")
    );
    assert_eq!(
        mutually_revealed_resources(&tv, TeamId(1), &[]),
        vec![Resource::Iron, Resource::Niter]
    );
    let bundle = offer_resources_forecast(
        &tv,
        TeamId(1),
        &[
            ResourceTerm {
                resource: Resource::Iron,
                amount: -1,
            },
            ResourceTerm {
                resource: Resource::Niter,
                amount: -1,
            },
        ],
        &[],
    );
    assert!(
        bundle.iter().any(|f| f
            .error
            .as_deref()
            .is_some_and(|e| e.contains("No single empire on that team"))),
        "{bundle:?}"
    );

    // Mixed Inca team gift recipient & pure Inca blocked.
    let s_inca = game_with(
        &[0, 1, 1, 2],
        &[
            Faction::Rome,
            Faction::Inca,
            Faction::Switzerland,
            Faction::Inca,
        ],
        RelationState::Peace,
    );
    let iv = view_of(s_inca, 0);
    assert_eq!(gift_recipient(&iv, TeamId(1)), Some(PlayerId(2)));
    assert!(can_gift_to(&iv, TeamId(1)));
    assert_eq!(gift_recipient(&iv, TeamId(2)), None);
    assert!(!can_gift_to(&iv, TeamId(2)));
    let mut inca_viewer = iv;
    inca_viewer.me = PlayerId(3);
    inca_viewer.team = TeamId(2);
    assert!(!can_gift_to(&inca_viewer, TeamId(1)));
}

// ---- diplomacy.test.ts & enemyReach.test.ts parity ----

#[test]
fn diplomacy_relations_open_borders_truce_queue_path_and_queued_wars() {
    let mut s = game_sized(
        7,
        7,
        &[0, 0, 1, 2],
        &[
            Faction::India,
            Faction::Egypt,
            Faction::Sparta,
            Faction::Mongols,
        ],
        RelationState::Peace,
    );
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if r.between(TeamId(0), TeamId(2)) {
            r.state = RelationState::War;
        }
    }
    let mut v = view_of(s, 0);

    // Relation state per owner (Peace, War, Alliance, Barbarian, own team).
    assert_eq!(relation_with(&v, TeamId(1)), Some(RelationState::Peace));
    assert_eq!(relation_with(&v, TeamId(2)), Some(RelationState::War));
    assert!(!at_war(&v, PlayerId(2)));
    assert!(at_war(&v, PlayerId(3)));
    assert!(at_war(&v, PlayerId::BARBARIAN));
    assert!(!at_war(&v, PlayerId(0)));
    assert!(!at_war(&v, PlayerId(1)));

    // Open Borders allows land entry, never enemy city entry.
    assert!(!borders_open(&v, TeamId(1)));
    assert!(!can_enter(&v, UnitKind::Spearman, Some(PlayerId(2)), false));
    v.diplomacy.open_borders.push((TeamId(0), TeamId(1)));
    assert!(borders_open(&v, TeamId(1)));
    assert!(can_enter(&v, UnitKind::Spearman, Some(PlayerId(2)), false));
    assert!(!can_enter(&v, UnitKind::Spearman, Some(PlayerId(2)), true));
    v.diplomacy.open_borders.clear();

    // Alliance badge & team naming.
    v.diplomacy
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(0), TeamId(1)))
        .unwrap()
        .state = RelationState::Alliance;
    assert!(allied_owner(&v, PlayerId(2)));
    assert_eq!(empire_name(&v, TeamId(1)), "Sparta");
    assert_eq!(empire_name(&v, TeamId(2)), "Mongols");
    v.players[3].team = TeamId(1);
    assert_eq!(empire_name(&v, TeamId(1)), "Sparta & Mongols");
    v.players[3].team = TeamId(2);

    // Truce reason when an allied former enemy cannot be betrayed yet.
    let mut v_truce = v.clone();
    let r01 = v_truce
        .diplomacy
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(0), TeamId(1)))
        .unwrap();
    *r01 = alliance_rel(0, 1, 2, 12);
    r01.guarantee_until = 11;
    v_truce.diplomacy.actions = vec![
        DiplomaticAction {
            order: Order::DeclareWar {
                against: TeamId(1),
                breach: false,
            },
            effective_turn: 3,
            cost: 0,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            blocked_reason: Some("Leave the Alliance first".into()),
        },
        DiplomaticAction {
            order: Order::DeclareWar {
                against: TeamId(1),
                breach: true,
            },
            effective_turn: 3,
            cost: 0,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            blocked_reason: Some(
                "Peace with Athens holds through turn 10; earliest War: turn 11".into(),
            ),
        },
    ];
    assert_eq!(
        war_declaration(&v_truce, TeamId(1)).unwrap_err(),
        "Peace with Athens holds through turn 10; earliest War: turn 11"
    );

    // queue_diplomacy replaces orders for the same pair and keeps military + other teams' orders.
    let initial = vec![
        Order::SleepUnit {
            unit: UnitId(7),
            until_healed: false,
        },
        Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        },
        Order::DeclareWar {
            against: TeamId(2),
            breach: false,
        },
    ];
    let peace = Order::ProposeTreaty {
        to: TeamId(1),
        kind: TreatyKind::Peace,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    };
    assert_eq!(
        queue_diplomacy(&v, &initial, peace.clone()),
        vec![initial[0].clone(), initial[2].clone(), peace]
    );
    assert!(!ends_offers(&Order::BreakTreaty {
        with: TeamId(1),
        agreement: Agreement::OpenBorders,
    }));
    assert!(ends_offers(&Order::BreakTreaty {
        with: TeamId(1),
        agreement: Agreement::Security,
    }));

    // Closed territory and neutral occupants excluded from path and reach; stranded unit may only decrease exit distance.
    let mut sp = game_sized(
        7,
        7,
        &[0, 1],
        &[Faction::India, Faction::Rome],
        RelationState::Peace,
    );
    let from = hex(2, 3);
    let to = hex(3, 3);
    let my_u = spawn_unit(&mut sp, 0, UnitKind::Spearman, from);
    let mut vp = view_of(sp, 0);
    let to_idx = vp.index(to).unwrap();
    vp.tiles[to_idx].owner = Some(PlayerId(1));
    assert!(preview_route(&vp, &[], my_u, to).steps.is_empty());
    assert!(!reach_tiles(&vp, unit_view(&vp, my_u), None).contains(&to_idx));

    // Neutral occupant on open tile blocks path and reach.
    vp.tiles[to_idx].owner = None;
    let mut neutral = unit_view(&vp, my_u).clone();
    neutral.id = UnitId(99);
    neutral.owner = PlayerId(1);
    neutral.pos = to;
    vp.units.push(neutral);
    assert!(preview_route(&vp, &[], my_u, to).steps.is_empty());
    assert!(!reach_tiles(&vp, unit_view(&vp, my_u), None).contains(&to_idx));
    vp.units.retain(|u| u.id != UnitId(99));

    // Stranded inside 5x5 foreign territory: stepping closer to exit is allowed, deeper is blocked.
    for row in 1..6 {
        for col in 1..6 {
            let idx = vp.index(hex(col, row)).unwrap();
            vp.tiles[idx].owner = Some(PlayerId(1));
        }
    }
    let center = hex(3, 3);
    let edge = hex(2, 3);
    vp.units.iter_mut().find(|u| u.id == my_u).unwrap().pos = center;
    assert!(!preview_route(&vp, &[], my_u, edge).steps.is_empty());
    vp.units.iter_mut().find(|u| u.id == my_u).unwrap().pos = edge;
    assert!(preview_route(&vp, &[], my_u, center).steps.is_empty());
    assert!(!preview_route(&vp, &[], my_u, hex(0, 3)).steps.is_empty());

    // #2099: War declared this turn projects surprise war + defending allies without mutating view.
    let mut sw = game_with(
        &[0, 1, 2],
        &[Faction::India, Faction::Sparta, Faction::Rome],
        RelationState::Peace,
    );
    sw.turn = 4;
    let mut vw = view_of(sw, 0);
    vw.diplomacy.actions = vec![DiplomaticAction {
        order: Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        },
        effective_turn: 4,
        cost: 0,
        upkeep: 0,
        betrayal: false,
        betrayed_teams: Vec::new(),
        new_wars: vec![NewWar {
            team: TeamId(2),
            enemy: TeamId(0),
        }],
        calls: Vec::new(),
        also_agree: Vec::new(),
        blocked_reason: None,
    }];
    assert!(queued_war_teams(&vw, &[]).is_empty());
    let declare = [Order::DeclareWar {
        against: TeamId(1),
        breach: false,
    }];
    assert_eq!(queued_war_teams(&vw, &declare), vec![TeamId(1), TeamId(2)]);
    assert!(!at_war(&vw, PlayerId(1)));
    let projected = with_queued_wars(&vw, &declare).unwrap();
    assert!(at_war(&projected, PlayerId(1)));
    assert!(at_war(&projected, PlayerId(2)));
    assert!(!at_war(&vw, PlayerId(1)));
    // Next-turn breach is NOT projected.
    vw.diplomacy.actions[0].effective_turn = 5;
    assert!(queued_war_teams(&vw, &declare).is_empty());
    assert!(with_queued_wars(&vw, &declare).is_none());
}

#[test]
fn enemy_reach_counts_coast_turn_start_move_and_celts_spare_barbarians() {
    let make_view = |terrain: Terrain| {
        let mut s = game_sized(
            10,
            6,
            &[0, 1],
            &[Faction::Switzerland, Faction::Rome],
            RelationState::War,
        );
        s.map.get_mut(hex(2, 2)).unwrap().terrain = terrain;
        spawn_unit(&mut s, 1, UnitKind::Spearman, hex(2, 2));
        // Friendly Scout spots enemy Spearman.
        spawn_unit(&mut s, 0, UnitKind::Scout, hex(2, 1));
        view_of(s, 0)
    };
    let target = hex(5, 2);

    // On land (2 moves): cannot strike distance-3 target on round 3.
    let land = make_view(Terrain::Plains);
    let land_reach = EnemyReach::new(&land);
    assert!(land_reach.any());
    assert!(!land_reach.threatened(target, 2, true));

    // Embarked on Coast (2 + 1 = 3 moves): takes 2 steps and strikes on round 3.
    let coast = make_view(Terrain::Coast);
    let coast_reach = EnemyReach::new(&coast);
    assert!(coast_reach.threatened(target, 2, true));

    // Celts spare barbarians in `is_threat`, while non-Celts treat them as threats.
    assert!(is_threat(&land, PlayerId::BARBARIAN));
    let mut celts = land;
    celts.players[0].faction = Faction::Celts;
    assert!(!is_threat(&celts, PlayerId::BARBARIAN));
    assert!(is_threat(&celts, PlayerId(1)));
}

#[test]
fn alpine_enemy_reach_uses_the_movers_faction_on_a_mountain_road() {
    let mut s = game_sized(
        10,
        6,
        &[0, 1],
        &[Faction::Rome, Faction::Switzerland],
        RelationState::War,
    );
    let peak = s.map.get_mut(hex(3, 2)).unwrap();
    peak.terrain = Terrain::Mountains;
    peak.road = legatum_core::roads::NODE;
    spawn_unit(&mut s, 1, UnitKind::Spearman, hex(2, 2));
    spawn_unit(&mut s, 0, UnitKind::Scout, hex(2, 1));
    let mut view = view_of(s, 0);
    assert!(EnemyReach::new(&view).threatened(hex(4, 2), 1, true));
    assert!(EnemyReach::new(&view).threatened_for(hex(3, 2), 1, true, false));
    view.players[1].faction = Faction::Rome;
    assert!(!EnemyReach::new(&view).threatened_for(hex(3, 2), 1, true, false));
    assert!(EnemyReach::new(&view).threatened_for(hex(3, 2), 1, true, true));
    assert!(!EnemyReach::new(&view).threatened(hex(4, 2), 1, true));
}
