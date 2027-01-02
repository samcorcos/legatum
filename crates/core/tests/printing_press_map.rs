use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::{GameSetup, GameState, Map};
use legatum_core::view::{
    ViewDetail, ai_view, guest::hide_unmet_for_guest, player_view, player_view_detail, public_view,
};
use legatum_core::{
    BuildingKind, CityId, Faction, Hex, ImprovementKind, PlayerId, PlayerSetup, TeamId, TechId,
    Terrain, UnitKind, resolve_turn,
};
use std::collections::BTreeMap;

fn setup_two(f0: Faction, f1: Faction, width: i32, height: i32) -> GameSetup {
    let mut setup = GameSetup::standard(7, [f0, f1]);
    setup.width = width;
    setup.height = height;
    setup.barbarians = false;
    setup.players.truncate(2);
    setup.players[0].team = TeamId(0);
    setup.players[1].team = TeamId(1);
    setup
}

fn add_city(state: &mut GameState, owner: PlayerId, pos: Hex, pop: i32) -> CityId {
    let id = state.alloc_city_id();
    let mut city = legatum_core::state::City {
        last_attacked_turn: None,
        id,
        owner,
        founder: owner,
        name: format!("City{}", id.0),
        pos,
        population: pop,
        food_stored: 0,
        production_stored: 0,
        producing: None,
        production_banked: Vec::new(),
        production_queue: Vec::new(),
        production_queue_notified: Default::default(),
        last_purchase_turn: None,
        bought: None,
        buildings: Default::default(),
        walls_fraction: 0,
        walls_level: 0,
        walls_upgrades: 0,
        walls_damage: 0,
        walls_breached_by: None,
        hp: legatum_core::data::CITY_HP,
        tiles_claimed: 0,
        grown_tiles: Vec::new(),
        is_capital: state.cities_of(owner).next().is_none(),
        original_capital: state.cities_of(owner).next().is_none(),
        greece_captive_paid: Default::default(),
        occupied_from: None,
        founded_turn: 1,
        resistance: 0,
        razing: false,
        governor_pick: None,
        forge_declined: false,
    };
    city.buildings.insert(BuildingKind::Walls);
    city.walls_level = 1;
    state.cities.insert(id, city);
    for h in pos.within(1) {
        if let Some(t) = state.map.get_mut(h) {
            t.owner = Some(owner);
            t.city = Some(id);
        }
    }
    id
}

/// 1. Moving, adding or removing a hidden rival unit in the Printing Press rings changes
///    neither the view nor diplomatic contact. Also checks already-explored ruins stay last-seen.
#[test]
fn hidden_rival_unit_in_rings_changes_neither_view_nor_contact() {
    let setup = setup_two(Faction::India, Faction::Germany, 30, 16);
    let mut base = blank_game(&setup, Map::new(30, 16, Terrain::Grassland));
    add_city(&mut base, PlayerId(0), Hex::from_offset(4, 8), 3);
    add_city(&mut base, PlayerId(1), Hex::from_offset(25, 8), 3);
    base.player_mut(PlayerId(0))
        .techs
        .insert(TechId::PrintingPress);

    // Place a ruin 4 hexes from Player 0's city (inside Printing Press radius 5, outside sight 3).
    // Explore it once beforehand so it is already in tile_memory, then clear the live ruin.
    let ruin_hex = Hex::from_offset(9, 8);
    base.map.get_mut(ruin_hex).unwrap().ruin = true;
    legatum_core::visibility::reveal_map(&mut base, PlayerId(0), ruin_hex, 0);
    base.map.get_mut(ruin_hex).unwrap().ruin = false;
    legatum_core::visibility::update_explored(&mut base);

    // Tile inside Printing Press radius 5 from Player 0's border (col 5 -> col 10), outside sight (col 4+3=7).
    let ring_a = Hex::from_offset(9, 8);
    let ring_b = Hex::from_offset(10, 8);

    let (without_unit, _) = resolve_turn(&base, &BTreeMap::new());
    let mut with_unit_a = base.clone();
    spawn_unit(&mut with_unit_a, PlayerId(1), UnitKind::Spearman, ring_a);
    let (after_a, _) = resolve_turn(&with_unit_a, &BTreeMap::new());

    let mut with_unit_b = base.clone();
    spawn_unit(&mut with_unit_b, PlayerId(1), UnitKind::Spearman, ring_b);
    let (after_b, _) = resolve_turn(&with_unit_b, &BTreeMap::new());

    // Team 0 must NOT have met Team 1 in any case.
    assert!(
        !without_unit
            .diplomacy
            .as_ref()
            .unwrap()
            .met(TeamId(0), TeamId(1))
    );
    assert!(
        !after_a
            .diplomacy
            .as_ref()
            .unwrap()
            .met(TeamId(0), TeamId(1))
    );
    assert!(
        !after_b
            .diplomacy
            .as_ref()
            .unwrap()
            .met(TeamId(0), TeamId(1))
    );

    // Views for Team 0 must be identical whether the hidden unit is absent, at ring_a, or at ring_b.
    let v0 = player_view(&without_unit, PlayerId(0));
    let va = player_view(&after_a, PlayerId(0));
    let vb = player_view(&after_b, PlayerId(0));
    assert!(v0.tile(ring_a).unwrap().explored);
    assert!(!v0.tile(ring_a).unwrap().visible);
    assert!(v0.tile(ring_b).unwrap().explored);
    assert!(!v0.tile(ring_b).unwrap().visible);
    // Already-explored ruin must NOT have been refreshed by Printing Press.
    assert!(v0.tile(ruin_hex).unwrap().ruin);
    assert_eq!(v0.tiles, va.tiles);
    assert_eq!(v0.tiles, vb.tiles);
    assert_eq!(v0.units, va.units);
    assert_eq!(v0.units, vb.units);
    assert_eq!(v0.diplomacy.met, va.diplomacy.met);
    assert_eq!(v0.diplomacy.met, vb.diplomacy.met);
}

/// 2. Pillaging a fogged improvement changes nothing in the view, while live improvements and
///    live city population show for met empires with Printing Press (and Works/HP stay hidden).
#[test]
fn fogged_pillage_stays_last_seen_while_met_improvement_and_population_are_live() {
    let setup = setup_two(Faction::India, Faction::Germany, 28, 16);
    let mut state = blank_game(&setup, Map::new(28, 16, Terrain::Grassland));
    add_city(&mut state, PlayerId(0), Hex::from_offset(3, 8), 3);
    let rival_pos = Hex::from_offset(20, 8);
    let rival_city = add_city(&mut state, PlayerId(1), rival_pos, 4);
    let farm_hex = Hex::from_offset(21, 8);
    let new_mine_hex = Hex::from_offset(19, 8);
    state.map.get_mut(new_mine_hex).unwrap().terrain = Terrain::Hills;

    // Farm is built and observed live by a Scout of Player 0 (which also establishes contact).
    {
        let t = state.map.get_mut(farm_hex).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Farm);
        t.pillaged = false;
    }
    let scout = spawn_unit(
        &mut state,
        PlayerId(0),
        UnitKind::Scout,
        Hex::from_offset(19, 8),
    );
    legatum_core::visibility::update_explored(&mut state);
    assert!(state.diplomacy.as_ref().unwrap().met(TeamId(0), TeamId(1)));

    // Move scout far away so rival city and tiles return to fog.
    state.units.get_mut(&scout).unwrap().pos = Hex::from_offset(3, 8);
    state
        .player_mut(PlayerId(0))
        .techs
        .insert(TechId::PrintingPress);
    legatum_core::visibility::update_explored(&mut state);

    let before = player_view(&state, PlayerId(0));
    assert!(!before.tile(farm_hex).unwrap().visible);
    assert!(before.tile(farm_hex).unwrap().explored);
    assert_eq!(
        before
            .tile(farm_hex)
            .unwrap()
            .improvement
            .map(|i| (i.kind, i.pillaged)),
        Some((ImprovementKind::Farm, false))
    );

    // Now pillage the fogged Farm! The view must NOT change at all.
    state.map.get_mut(farm_hex).unwrap().pillaged = true;
    let after_pillage = player_view(&state, PlayerId(0));
    assert_eq!(
        before.tile(farm_hex).unwrap().improvement,
        after_pillage.tile(farm_hex).unwrap().improvement,
        "pillaging a fogged improvement must not leak through Printing Press"
    );

    // Build a new Mine in fog, grow the rival city from 4 -> 9, damage city HP & Walls,
    // and add a MunitionsWorks (city building — must stay private).
    {
        let t = state.map.get_mut(new_mine_hex).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Mine);
        t.pillaged = true; // even if built & pillaged in fog, pillage stays last-seen (false)
    }
    {
        let c = state.cities.get_mut(&rival_city).unwrap();
        c.population = 9;
        c.hp = 80;
        c.walls_damage = 40;
        c.buildings.insert(BuildingKind::MunitionsWorks);
    }

    let after_changes = player_view(&state, PlayerId(0));
    // Live improvement kind appears, but pillaged stays last-seen (false).
    assert_eq!(
        after_changes
            .tile(new_mine_hex)
            .unwrap()
            .improvement
            .map(|i| (i.kind, i.pillaged)),
        Some((ImprovementKind::Mine, false))
    );
    let city_view = after_changes
        .cities
        .iter()
        .find(|c| c.id == rival_city)
        .unwrap();
    assert!(!city_view.visible);
    assert!(city_view.population_known);
    assert_eq!(city_view.population, 9);
    // City HP and Walls damage stay last-seen (full), and detail/buildings stay None.
    assert_eq!(city_view.hp, legatum_core::data::CITY_HP);
    assert_eq!(city_view.walls_hp, city_view.walls_max_hp);
    assert!(city_view.detail.is_none());
    // Strength uses the live population (overlaid BEFORE CityView::observed).
    let expected_strength = legatum_core::combat::city_defense_vs(
        state.setup.rule_experiments,
        Faction::Germany,
        9,
        city_view.wall_defense(),
        0,
        city_view.hp,
        state.era_of(PlayerId(1)),
    )
    .total;
    assert_eq!(city_view.strength, expected_strength);
}

/// 3. A fogged unmet city sends no live population or improvement to a guest or to the AI.
#[test]
fn fogged_unmet_city_leaks_nothing_to_guest_or_ai() {
    let setup = setup_two(Faction::India, Faction::Germany, 30, 16);
    let mut state = blank_game(&setup, Map::new(30, 16, Terrain::Grassland));
    add_city(&mut state, PlayerId(0), Hex::from_offset(2, 8), 3);
    let rival_pos = Hex::from_offset(22, 8);
    let rival_city = add_city(&mut state, PlayerId(1), rival_pos, 8);
    let farm_hex = Hex::from_offset(23, 8);
    {
        let t = state.map.get_mut(farm_hex).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Farm);
    }
    state
        .player_mut(PlayerId(0))
        .techs
        .insert(TechId::PrintingPress);
    // Explore rival area without creating contact (e.g. explored earlier before settling).
    legatum_core::visibility::reveal_map(&mut state, PlayerId(0), rival_pos, 2);
    legatum_core::visibility::update_explored(&mut state);
    assert!(!state.diplomacy.as_ref().unwrap().met(TeamId(0), TeamId(1)));

    let public = public_view(&state);
    let mut guest_v = player_view_detail(&state, PlayerId(0), &public, ViewDetail::Full);
    hide_unmet_for_guest(&mut guest_v, &[]);
    let ai_v = ai_view(&state, PlayerId(0));
    let dec_v = player_view_detail(&state, PlayerId(0), &public, ViewDetail::Decisions);

    for (label, v) in [("guest", &guest_v), ("ai", &ai_v), ("decisions", &dec_v)] {
        let cv = v.cities.iter().find(|c| c.id == rival_city).expect(label);
        assert!(!cv.visible, "{label}");
        assert!(!cv.population_known, "{label}");
        assert_eq!(
            cv.population, 1,
            "{label} must keep placeholder population 1"
        );
        assert!(
            v.tile(farm_hex).unwrap().improvement.is_none(),
            "{label} must not leak unmet live improvement"
        );
    }

    // Mutating unmet city population and improvement must not change guest or AI views.
    state.cities.get_mut(&rival_city).unwrap().population = 15;
    state.map.get_mut(farm_hex).unwrap().improved = false;
    let public2 = public_view(&state);
    let mut guest_v2 = player_view_detail(&state, PlayerId(0), &public2, ViewDetail::Full);
    hide_unmet_for_guest(&mut guest_v2, &[]);
    let ai_v2 = ai_view(&state, PlayerId(0));
    assert_eq!(guest_v.cities, guest_v2.cities);
    assert_eq!(guest_v.tiles, guest_v2.tiles);
    assert_eq!(ai_v.cities, ai_v2.cities);
    assert_eq!(ai_v.tiles, ai_v2.tiles);
}

/// 4. An empire that settled on land explored earlier is met when the Printing Press ring reaches it.
#[test]
fn empire_settled_on_previously_explored_land_is_met_when_ring_reaches_it() {
    let setup = setup_two(Faction::India, Faction::Germany, 28, 16);
    let mut state = blank_game(&setup, Map::new(28, 16, Terrain::Grassland));
    add_city(&mut state, PlayerId(0), Hex::from_offset(4, 8), 3);
    // Explore col 10..12 before Team 1 settles there.
    let settle_hex = Hex::from_offset(10, 8);
    legatum_core::visibility::reveal_map(&mut state, PlayerId(0), settle_hex, 2);
    // Now Team 1 settles on that previously-explored land (border col 9 is 4 hexes from Team 0's col 5).
    add_city(&mut state, PlayerId(1), settle_hex, 2);
    legatum_core::visibility::update_explored(&mut state);
    assert!(
        state
            .player(PlayerId(0))
            .explored
            .get(state.map.index(settle_hex).unwrap())
    );
    assert!(!state.diplomacy.as_ref().unwrap().met(TeamId(0), TeamId(1)));

    state
        .player_mut(PlayerId(0))
        .techs
        .insert(TechId::PrintingPress);
    let (next, _) = resolve_turn(&state, &BTreeMap::new());
    assert!(
        next.diplomacy.as_ref().unwrap().met(TeamId(0), TeamId(1)),
        "Printing Press must establish contact on previously-explored tiles in reach"
    );
    assert!(next.diplomacy.as_ref().unwrap().met(TeamId(1), TeamId(0)));
}

/// 5. Swapping seat order gives the exact same explored tiles and contacts.
#[test]
fn seat_order_invariance_for_explored_tiles_and_contacts() {
    let build = |swap: bool| {
        let (f0, f1) = if swap {
            (Faction::Germany, Faction::India)
        } else {
            (Faction::India, Faction::Germany)
        };
        let mut setup = setup_two(f0, f1, 30, 16);
        setup.players.push(PlayerSetup {
            name: "AI 3".into(),
            faction: Faction::Rome,
            team: TeamId(2),
            is_human: false,
            difficulty: Default::default(),
            search: false,
            experimental: false,
        });
        let mut state = blank_game(&setup, Map::new(30, 16, Terrain::Grassland));
        let india = if swap { PlayerId(1) } else { PlayerId(0) };
        let germany = if swap { PlayerId(0) } else { PlayerId(1) };
        let rome = PlayerId(2);
        add_city(&mut state, india, Hex::from_offset(4, 8), 3);
        add_city(&mut state, germany, Hex::from_offset(11, 8), 3);
        add_city(&mut state, rome, Hex::from_offset(18, 8), 3);
        state.player_mut(india).techs.insert(TechId::PrintingPress);
        state
            .player_mut(germany)
            .techs
            .insert(TechId::PrintingPress);
        legatum_core::visibility::update_explored(&mut state);
        let (next, _) = resolve_turn(&state, &BTreeMap::new());
        let explored_of = |p: PlayerId| -> Vec<Hex> {
            (0..next.map.len())
                .filter(|&i| next.player(p).explored.get(i))
                .map(|i| next.map.hex_at(i))
                .collect()
        };
        let d = next.diplomacy.as_ref().unwrap();
        (
            explored_of(india),
            explored_of(germany),
            explored_of(rome),
            d.met(next.team_of(india), next.team_of(germany)),
            d.met(next.team_of(germany), next.team_of(rome)),
            d.met(next.team_of(india), next.team_of(rome)),
        )
    };

    let normal = build(false);
    let swapped = build(true);
    assert_eq!(normal, swapped);
    assert!(normal.3, "India meets Germany");
    assert!(normal.4, "Germany meets Rome");
    assert!(!normal.5, "India does not reach Rome yet");
}

/// 6. A pre-rule save loads cleanly, starts its clock once, advances +1 every 5 turns,
///    keeps explored land if borders shrink, excludes allies' land, leaves `contacts: None` alone,
///    and resolves identically twice.
#[test]
fn pre_rule_save_clock_init_determinism_and_edge_cases() {
    let setup = setup_two(Faction::India, Faction::Germany, 36, 16);
    let mut state = blank_game(&setup, Map::new(36, 16, Terrain::Grassland));
    state.turn = 120;
    add_city(&mut state, PlayerId(0), Hex::from_offset(4, 8), 3);
    add_city(&mut state, PlayerId(1), Hex::from_offset(30, 8), 3);
    state
        .player_mut(PlayerId(0))
        .techs
        .insert(TechId::PrintingPress);
    legatum_core::visibility::update_explored(&mut state);

    // Simulate a pre-rule save: serialize and verify printing_press_start is omitted, then reload.
    let json = serde_json::to_string(&state).unwrap();
    assert!(!json.contains("printing_press_start"));
    let loaded: GameState = serde_json::from_str(&json).unwrap();
    assert!(loaded.printing_press_start.is_empty());
    assert!(player_view(&loaded, PlayerId(0)).map_expansion.is_none());

    // Resolve turn 120 twice — deterministic bit-identical hashes!
    let (t121_a, _) = resolve_turn(&loaded, &BTreeMap::new());
    let (t121_b, _) = resolve_turn(&loaded, &BTreeMap::new());
    assert_eq!(t121_a.hash(), t121_b.hash());
    assert_eq!(t121_a.printing_press_start.get(&TeamId(0)), Some(&120));
    let v121 = player_view(&t121_a, PlayerId(0));
    assert_eq!(
        v121.map_expansion,
        Some(legatum_core::view::MapExpansionView {
            radius: 5,
            turns_to_next_ring: 5,
        })
    );
    // Border at col 5 -> radius 5 reaches col 10, NOT col 11.
    assert!(v121.tile(Hex::from_offset(10, 8)).unwrap().explored);
    assert!(!v121.tile(Hex::from_offset(11, 8)).unwrap().explored);

    // Advance 4 turns (turns 121..124 -> planning turn 125): clock stays 120, radius still 5, 1 turn left.
    let mut cur = t121_a;
    for expected_left in [4, 3, 2, 1] {
        cur = resolve_turn(&cur, &BTreeMap::new()).0;
        assert_eq!(cur.printing_press_start.get(&TeamId(0)), Some(&120));
        let v = player_view(&cur, PlayerId(0));
        assert_eq!(
            v.map_expansion,
            Some(legatum_core::view::MapExpansionView {
                radius: 5,
                turns_to_next_ring: expected_left,
            })
        );
    }
    assert!(
        !player_view(&cur, PlayerId(0))
            .tile(Hex::from_offset(11, 8))
            .unwrap()
            .explored
    );

    // Turn 125 resolves -> planning turn 126: radius grows to 6!
    let t126 = resolve_turn(&cur, &BTreeMap::new()).0;
    let v126 = player_view(&t126, PlayerId(0));
    assert_eq!(
        v126.map_expansion,
        Some(legatum_core::view::MapExpansionView {
            radius: 6,
            turns_to_next_ring: 5,
        })
    );
    assert!(v126.tile(Hex::from_offset(11, 8)).unwrap().explored);

    // Explored land stays explored if borders shrink.
    let mut shrunk = t126.clone();
    shrunk.map.get_mut(Hex::from_offset(5, 8)).unwrap().owner = None;
    let after_shrink = resolve_turn(&shrunk, &BTreeMap::new()).0;
    assert!(
        player_view(&after_shrink, PlayerId(0))
            .tile(Hex::from_offset(11, 8))
            .unwrap()
            .explored
    );

    // Allies' land does NOT count toward Team 0's reach.
    let mut allied = loaded.clone();
    allied
        .diplomacy
        .as_mut()
        .unwrap()
        .start_alliance(TeamId(0), TeamId(1));
    let allied_next = resolve_turn(&allied, &BTreeMap::new()).0;
    // Tile 4 hexes from ally's border (col 25) is NOT explored by Team 0's Printing Press.
    assert!(
        !player_view(&allied_next, PlayerId(0))
            .tile(Hex::from_offset(24, 8))
            .unwrap()
            .explored
    );

    // Legacy `contacts: None` save stays `None`.
    let mut legacy = loaded.clone();
    legacy.diplomacy.as_mut().unwrap().contacts = None;
    let legacy_next = resolve_turn(&legacy, &BTreeMap::new()).0;
    assert!(legacy_next.diplomacy.as_ref().unwrap().contacts.is_none());
}

/// 7. Teammates share the reveal and fogged live details when only one knows Printing Press.
#[test]
fn teammates_share_printing_press_reveal_and_fog_details() {
    let mut setup = GameSetup::standard(7, [Faction::India, Faction::Athens]);
    setup.width = 30;
    setup.height = 16;
    setup.barbarians = false;
    setup.players.truncate(3);
    setup.players[0].team = TeamId(0);
    setup.players[1].team = TeamId(0);
    setup.players[2].team = TeamId(1);
    let mut state = blank_game(&setup, Map::new(30, 16, Terrain::Grassland));
    add_city(&mut state, PlayerId(0), Hex::from_offset(4, 4), 3);
    // Teammate 1 has land far from Player 0, near rival Player 2.
    add_city(&mut state, PlayerId(1), Hex::from_offset(4, 12), 3);
    let rival_city = add_city(&mut state, PlayerId(2), Hex::from_offset(10, 12), 7);
    let farm_hex = Hex::from_offset(9, 12);
    {
        let t = state.map.get_mut(farm_hex).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(ImprovementKind::Farm);
    }
    // ONLY Player 0 knows Printing Press; teammate Player 1 does not.
    state
        .player_mut(PlayerId(0))
        .techs
        .insert(TechId::PrintingPress);
    legatum_core::visibility::update_explored(&mut state);

    let (next, _) = resolve_turn(&state, &BTreeMap::new());
    // Contact established via Player 1's borders reaching Player 2's city!
    assert!(next.diplomacy.as_ref().unwrap().met(TeamId(0), TeamId(1)));
    for p in [PlayerId(0), PlayerId(1)] {
        let v = player_view(&next, p);
        assert!(v.map_expansion.is_some());
        assert!(v.tile(Hex::from_offset(10, 12)).unwrap().explored);
        assert_eq!(
            v.tile(farm_hex).unwrap().improvement.map(|i| i.kind),
            Some(ImprovementKind::Farm)
        );
        let cv = v.cities.iter().find(|c| c.id == rival_city).unwrap();
        assert!(cv.population_known);
        assert_eq!(cv.population, 7);
    }
}

/// 9. Large-map (60x40) sanity test: expansion runs cleanly across multiple ring steps
///    and matches exact hex distance from owned borders.
#[test]
fn large_map_expansion_matches_exact_hex_distance() {
    let setup = setup_two(Faction::India, Faction::Germany, 60, 40);
    let mut state = blank_game(&setup, Map::new(60, 40, Terrain::Grassland));
    add_city(&mut state, PlayerId(0), Hex::from_offset(10, 20), 4);
    add_city(&mut state, PlayerId(1), Hex::from_offset(50, 20), 4);
    state
        .player_mut(PlayerId(0))
        .techs
        .insert(TechId::PrintingPress);
    legatum_core::visibility::update_explored(&mut state);

    let (mut cur, _) = resolve_turn(&state, &BTreeMap::new());
    let owned: Vec<Hex> = cur
        .map
        .hexes()
        .filter(|&h| cur.map.get(h).unwrap().owner == Some(PlayerId(0)))
        .collect();
    for i in 0..cur.map.len() {
        let h = cur.map.hex_at(i);
        let min_d = owned.iter().map(|&o| o.distance(h)).min().unwrap();
        let exp = cur.player(PlayerId(0)).explored.get(i);
        assert_eq!(
            exp,
            min_d <= 5,
            "radius-5 mismatch at {h:?} (min_d={min_d})"
        );
    }

    // Step 10 turns -> radius grows from 5 to 7 without overflow or stall.
    let mut prev_count = cur.player(PlayerId(0)).explored.count();
    for _ in 0..10 {
        cur = resolve_turn(&cur, &BTreeMap::new()).0;
    }
    let after_count = cur.player(PlayerId(0)).explored.count();
    assert!(after_count > prev_count);
    assert_eq!(
        player_view(&cur, PlayerId(0)).map_expansion.unwrap().radius,
        7
    );
    prev_count = after_count;
    // Another 5 turns -> radius 8.
    for _ in 0..5 {
        cur = resolve_turn(&cur, &BTreeMap::new()).0;
    }
    assert!(cur.player(PlayerId(0)).explored.count() > prev_count);
    assert_eq!(
        player_view(&cur, PlayerId(0)).map_expansion.unwrap().radius,
        8
    );
}
