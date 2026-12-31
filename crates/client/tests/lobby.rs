use legatum_client::lobby::{
    FactionChoice, Lobby, LobbyMode, MapSize, MapSizeId, SlotKind, SlotPatch, active_count,
    add_slot, build_setup, new_lobby, notes, problems, remove_slot, set_difficulty, set_map_size,
    set_slot, teams,
};
use legatum_core::*;
use std::collections::BTreeSet;

// ---- lobby helpers ----

fn solo(seed: &str) -> Lobby {
    new_lobby(LobbyMode::Solo, seed.into(), AiDifficulty::Normal)
}

fn host(seed: &str) -> Lobby {
    new_lobby(LobbyMode::Host, seed.into(), AiDifficulty::Normal)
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
            .all(|x| x.difficulty == AiDifficulty::Normal)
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
    assert_eq!(converted.slots[1].difficulty, AiDifficulty::Normal);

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
    let very_easy = set_difficulty(&solo("5"), AiDifficulty::VeryEasy);
    let very_easy_setup = build_setup(&very_easy).unwrap();
    assert!(
        very_easy_setup.players[1..]
            .iter()
            .all(|p| p.difficulty == AiDifficulty::VeryEasy && !p.search)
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
