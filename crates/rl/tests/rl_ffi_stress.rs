//! Boundary-validation FFI, fog-isolation (Pillar 6), action-mask soundness, and determinism
//! stress suite for `legatum-rl`.

use legatum_core::diplomacy::RelationState;
use legatum_core::game;
use legatum_core::landmarks::Landmark;
use legatum_core::orders::Order;
use legatum_core::resources::{self, Resource};
use legatum_core::rules;
use legatum_core::state::{CityMemory, TileMemory};
use legatum_core::types::{
    BuildingKind, Faction, PlayerId, ProductionItem, TeamId, TechId, Terrain, UnitKind,
};
use legatum_core::visibility;
use legatum_core::wonders::Wonder;
use legatum_rl::action::{
    ACTION_DIM, CITY_ACTIONS, DIPLO_ACTIONS, MASK_LEN, MAX_CITIES, MAX_UNITS, PlayerAction,
    RESEARCH_ACTIONS, UNIT_ACTIONS, compute_action_masks, decode_orders, diplomacy_mask,
    research_mask, sample_masked_action,
};
use legatum_rl::encoder::{
    GLOBAL_LEN, MAX_HEIGHT, MAX_TILES, MAX_WIDTH, SPATIAL_CHANNELS, SPATIAL_LEN, encode_observation,
};
use legatum_rl::env::{
    MAX_ENVS, NUM_PLAYERS, SEAT_MODE_HARD_SCRIPTED, SEAT_MODE_NEURAL, VectorEnv, six_player_setup,
};
use legatum_rl::ffi;
use std::collections::BTreeMap;
use std::ptr;

fn assert_f32_bits_eq(a: &[f32], b: &[f32], label: &str) {
    assert_eq!(a.len(), b.len(), "{label}: length mismatch");
    for (i, (&x, &y)) in a.iter().zip(b.iter()).enumerate() {
        assert_eq!(
            x.to_bits(),
            y.to_bits(),
            "{label}: bit mismatch at index {i}: {x} vs {y}"
        );
    }
}

fn assert_vec_env_invariants(env: &VectorEnv, label: &str) {
    assert!(
        env.spatial_slice().iter().all(|v| v.is_finite()),
        "{label}: non-finite float in spatial"
    );
    assert!(
        env.global_slice().iter().all(|v| v.is_finite()),
        "{label}: non-finite float in global"
    );
    assert!(
        env.rewards_slice().iter().all(|v| v.is_finite()),
        "{label}: non-finite float in rewards"
    );
    assert!(
        env.masks_slice().iter().all(|&m| m <= 1),
        "{label}: mask byte outside 0..=1"
    );
    assert!(
        env.alive_slice().iter().all(|&a| a <= 1),
        "{label}: alive flag outside 0..=1"
    );
    assert!(
        env.dones_slice().iter().all(|&d| d <= 1),
        "{label}: done flag outside 0..=1"
    );
    assert!(
        env.last_winners_slice().iter().all(|&w| w <= 1),
        "{label}: last_winners flag outside 0..=1"
    );
    assert_eq!(
        env.city_tiles_slice().len(),
        env.num_envs() * NUM_PLAYERS * MAX_CITIES,
        "{label}: unexpected city_tiles length"
    );
    assert_eq!(
        env.unit_tiles_slice().len(),
        env.num_envs() * NUM_PLAYERS * MAX_UNITS,
        "{label}: unexpected unit_tiles length"
    );
    assert!(
        env.city_tiles_slice()
            .iter()
            .all(|&t| t == -1 || (0..MAX_TILES as i32).contains(&t)),
        "{label}: out-of-bounds city_tiles index"
    );
    assert!(
        env.unit_tiles_slice()
            .iter()
            .all(|&t| t == -1 || (0..MAX_TILES as i32).contains(&t)),
        "{label}: out-of-bounds unit_tiles index"
    );

    for e in 0..env.num_envs() {
        if env.dones_slice()[e] != 0 {
            let mut ranks: Vec<u8> =
                env.last_ranks_slice()[e * NUM_PLAYERS..(e + 1) * NUM_PLAYERS].to_vec();
            ranks.sort_unstable();
            assert_eq!(ranks, vec![1, 2, 3, 4, 5, 6], "{label}: invalid rank perm");
            assert!(env.last_turns_slice()[e] >= 1, "{label}: zero last_turns");
        }
    }
}

#[test]
fn ffi_boundary_validation_null_misaligned_bounds_overflow_and_lifecycle() {
    assert_eq!(ffi::legatum_vec_mask_len(), MASK_LEN);

    unsafe {
        // 1. Out-of-range creation parameters must return null cleanly without panicking/aborting.
        for &(n, w, h) in &[
            (0usize, 48i32, 32i32),
            (MAX_ENVS + 1, 48, 32),
            (usize::MAX, 48, 32),
            (isize::MAX as usize, 48, 32),
            (1, -1, 32),
            (1, 48, -1),
            (1, i32::MIN, i32::MIN),
            (1, 1, 1),
            (1, 8, 8),
            (1, 23, 16),
            (1, 24, 15),
            (1, MAX_WIDTH as i32 + 1, 32),
            (1, 48, MAX_HEIGHT as i32 + 1),
            (1, i32::MAX, i32::MAX),
        ] {
            assert!(
                ffi::legatum_vec_new(n, 42, w, h, 10).is_null(),
                "expected null for (num_envs={n}, w={w}, h={h})"
            );
        }

        // 2. Null and misaligned handles on every FFI entrypoint must be safe no-ops / errors.
        let mut raw_backing = [0u8; 64];
        let misaligned_mut = raw_backing.as_mut_ptr().add(1) as *mut VectorEnv;
        let misaligned_const = raw_backing.as_ptr().add(3) as *const VectorEnv;
        assert!(!misaligned_mut.is_aligned());
        assert!(!misaligned_const.is_aligned());
        let bad_muts: [*mut VectorEnv; 2] = [ptr::null_mut(), misaligned_mut];
        let bad_consts: [*const VectorEnv; 2] = [ptr::null(), misaligned_const];

        for &h in &bad_muts {
            ffi::legatum_vec_free(h);
            ffi::legatum_vec_reset(h, 99);
            assert_eq!(ffi::legatum_vec_step(h, ptr::null(), 0), -1);
            let dummy_act = [0i32; 8];
            assert_eq!(ffi::legatum_vec_step(h, dummy_act.as_ptr(), 8), -1);
            let dummy_modes = [0u8; 6];
            assert_eq!(
                ffi::legatum_vec_set_seat_modes(h, dummy_modes.as_ptr(), 6),
                -1
            );
        }
        for &h in &bad_consts {
            let mut sentinel = 0x55AAusize;
            ffi::legatum_vec_obs_shape(
                h,
                &mut sentinel,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
            assert_eq!(sentinel, 0x55AAusize);
            assert!(ffi::legatum_vec_spatial_ptr(h).is_null());
            assert!(ffi::legatum_vec_global_ptr(h).is_null());
            assert!(ffi::legatum_vec_done_ptr(h).is_null());
            assert!(ffi::legatum_vec_reward_ptr(h).is_null());
            assert!(ffi::legatum_vec_masks_ptr(h).is_null());
            assert!(ffi::legatum_vec_city_tiles_ptr(h).is_null());
            assert!(ffi::legatum_vec_unit_tiles_ptr(h).is_null());
            assert!(ffi::legatum_vec_alive_ptr(h).is_null());
            assert!(ffi::legatum_vec_last_winners_ptr(h).is_null());
            assert!(ffi::legatum_vec_last_ranks_ptr(h).is_null());
            assert!(ffi::legatum_vec_last_turns_ptr(h).is_null());
        }

        // Unregistered aligned handle passed to legatum_vec_free must be ignored safely.
        let unregistered_aligned = (std::mem::align_of::<VectorEnv>() * 16) as *mut VectorEnv;
        ffi::legatum_vec_free(unregistered_aligned);

        // 3. Valid edge-case constructions (default 0x0, extreme seeds, compact 24x16).
        for &(seed, w, h, limit) in &[
            (0u64, 0i32, 0i32, 0u32),
            (u64::MAX, 48, 32, 1),
            (99, 24, 16, 5),
        ] {
            let p = ffi::legatum_vec_new(1, seed, w, h, limit);
            assert!(
                !p.is_null(),
                "valid edge creation failed for seed={seed}, {w}x{h}"
            );
            assert_vec_env_invariants(&*p, "edge-create");
            ffi::legatum_vec_free(p);
            // Double-free must be a safe no-op.
            ffi::legatum_vec_free(p);
        }

        // 4. Invalid step, set_seat_modes, and obs_shape calls against a live VectorEnv.
        let env = ffi::legatum_vec_new(2, 12345, 48, 32, 20);
        assert!(!env.is_null());
        let expected_act_len = 2 * NUM_PLAYERS * ACTION_DIM;
        let expected_mode_len = 2 * NUM_PLAYERS;

        // obs_shape with all-null, partial-null, misaligned, and aliasing out pointers.
        ffi::legatum_vec_obs_shape(
            env,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        );
        let mut unaligned_bytes = [0xAAu8; 32];
        let misaligned_out = unaligned_bytes.as_mut_ptr().add(1) as *mut usize;
        let mut ne = 0usize;
        let mut ch = 0usize;
        let alias_env_out = env as *mut usize;
        ffi::legatum_vec_obs_shape(
            env,
            &mut ne,
            misaligned_out,
            alias_env_out,
            ptr::null_mut(),
            &mut ch,
            ptr::null_mut(),
            ptr::null_mut(),
        );
        assert_eq!(ne, 2);
        assert_eq!(ch, SPATIAL_CHANNELS);
        assert!(
            unaligned_bytes.iter().all(|&b| b == 0xAA),
            "misaligned out pointer must not be written"
        );

        // step: mismatched lengths, overflow lengths, unaligned pointer, and aliasing internal buffers.
        assert_eq!(ffi::legatum_vec_step(env, ptr::null(), 1), -1);
        assert_eq!(ffi::legatum_vec_step(env, ptr::null(), usize::MAX), -1);

        let valid_act = vec![0i32; expected_act_len + 4];
        for bad_len in [
            0usize,
            1,
            expected_act_len - 1,
            expected_act_len + 1,
            isize::MAX as usize,
            usize::MAX,
        ] {
            assert_eq!(
                ffi::legatum_vec_step(env, valid_act.as_ptr(), bad_len),
                -1,
                "step must reject bad actions_len={bad_len}"
            );
        }

        // Unaligned actions_ptr with exact expected_act_len.
        let unaligned_act_buf = vec![0u8; expected_act_len * 4 + 8];
        let unaligned_act_ptr = unaligned_act_buf.as_ptr().add(1) as *const i32;
        assert_eq!(
            ffi::legatum_vec_step(env, unaligned_act_ptr, expected_act_len),
            -1
        );

        // Aliasing internal buffers passed as actions_ptr must be rejected to prevent data races.
        let sp_alias = ffi::legatum_vec_spatial_ptr(env) as *const i32;
        let gl_alias = ffi::legatum_vec_global_ptr(env) as *const i32;
        assert_eq!(ffi::legatum_vec_step(env, sp_alias, expected_act_len), -1);
        assert_eq!(ffi::legatum_vec_step(env, gl_alias, expected_act_len), -1);

        // set_seat_modes: null, invalid lengths (including usize::MAX!), invalid enum, aliasing.
        assert_eq!(ffi::legatum_vec_set_seat_modes(env, ptr::null(), 0), -1);
        assert_eq!(
            ffi::legatum_vec_set_seat_modes(env, ptr::null(), expected_mode_len),
            -1
        );
        let valid_modes = vec![SEAT_MODE_NEURAL; expected_mode_len + 4];
        for bad_len in [
            0usize,
            1,
            expected_mode_len - 1,
            expected_mode_len + 1,
            isize::MAX as usize,
            usize::MAX,
        ] {
            assert_eq!(
                ffi::legatum_vec_set_seat_modes(env, valid_modes.as_ptr(), bad_len),
                -1,
                "set_seat_modes must reject bad modes_len={bad_len}"
            );
        }
        for bad_enum in [3u8, 4, 127, 255] {
            let mut bad_modes = vec![SEAT_MODE_NEURAL; expected_mode_len];
            bad_modes[3] = bad_enum;
            assert_eq!(
                ffi::legatum_vec_set_seat_modes(env, bad_modes.as_ptr(), expected_mode_len),
                -1,
                "set_seat_modes must reject invalid enum {bad_enum}"
            );
        }
        let alive_alias = ffi::legatum_vec_alive_ptr(env);
        let masks_alias = ffi::legatum_vec_masks_ptr(env);
        assert_eq!(
            ffi::legatum_vec_set_seat_modes(env, alive_alias, expected_mode_len),
            -1
        );
        assert_eq!(
            ffi::legatum_vec_set_seat_modes(env, masks_alias, expected_mode_len),
            -1
        );

        // Confirm none of the rejected calls mutated turn state.
        assert_eq!((*env).env_state(0).turn, 1);
        assert_eq!((*env).env_state(1).turn, 1);

        // Now confirm valid step & double-free.
        assert_eq!(ffi::legatum_vec_step(env, ptr::null(), 0), 0);
        assert_eq!((*env).env_state(0).turn, 2);
        assert_vec_env_invariants(&*env, "post-valid-step");

        ffi::legatum_vec_free(env);
        ffi::legatum_vec_free(env);
    }
}

#[test]
fn fog_isolation_obs_masks_and_entity_tiles_strict() {
    for &(seed, w, h, warmup_turns) in &[(42u64, 48i32, 32i32, 0u32), (314, 48, 32, 8)] {
        let setup = six_player_setup(seed, w, h, Some(200));
        let mut state = game::new_game(&setup);
        let mut rng = seed ^ 0xCAFE_BABE_1234_5678;

        for _ in 0..warmup_turns {
            if state.finished {
                break;
            }
            let mut all_orders = BTreeMap::new();
            for p in 0..NUM_PLAYERS {
                let pid = PlayerId(p as u8);
                let masks = compute_action_masks(&state, pid);
                let act = sample_masked_action(&masks, &mut rng);
                let orders = decode_orders(&state, pid, &act);
                if !orders.is_empty() {
                    all_orders.insert(pid, orders);
                }
            }
            let (next, _) = rules::resolve_turn(&state, &all_orders);
            state = next;
        }

        let viewer = PlayerId(0);
        let viewer_team = state.team_of(viewer);
        let visible = visibility::visible_tiles(&state, viewer_team);

        let Some(rival) = (1..NUM_PLAYERS as u8).map(PlayerId).find(|&pid| {
            let unmet = state
                .diplomacy
                .as_ref()
                .is_some_and(|d| !d.met(viewer_team, state.team_of(pid)));
            let cap_fogged = state
                .capital_of(pid)
                .and_then(|c| state.map.index(c.pos))
                .is_some_and(|i| !visible.get(i));
            let units_fogged = state
                .units_of(pid)
                .all(|u| state.map.index(u.pos).is_some_and(|i| !visible.get(i)));
            unmet && cap_fogged && units_fogged
        }) else {
            continue;
        };

        let rival_cap_id = state.capital_of(rival).expect("rival capital").id;
        let rival_cap_pos = state.cities[&rival_cap_id].pos;
        let rival_cap_idx = state.map.index(rival_cap_pos).expect("capital index");
        let cap_mem = CityMemory::from(&state.cities[&rival_cap_id]);
        {
            let p0 = state.player_mut(viewer);
            p0.explored.set(rival_cap_idx);
            p0.tile_memory[rival_cap_idx] = Some(TileMemory {
                owner: Some(rival),
                ruin: false,
                improved: false,
                terrain_improvement: None,
                pillaged: false,
                city: Some(cap_mem),
            });
        }

        let unexplored_idx = (0..state.map.tiles.len())
            .find(|&i| !visible.get(i) && !state.player(viewer).explored.get(i))
            .expect("unexplored tile");

        // Snapshot baseline observation + flat masks + own city/unit tiles.
        let mut base_spatial = vec![0.0f32; SPATIAL_LEN];
        let mut base_global = vec![0.0f32; GLOBAL_LEN];
        encode_observation(&state, viewer, &mut base_spatial, &mut base_global);
        let mut base_mask = vec![0u8; MASK_LEN];
        compute_action_masks(&state, viewer).write_flat(&mut base_mask);

        // Mutate every hidden field behind fog for the unmet rival.
        let fogged_passable = (0..state.map.tiles.len())
            .filter(|&i| !visible.get(i) && state.map.tiles[i].terrain.move_cost().is_some())
            .map(|i| state.map.hex_at(i))
            .next()
            .expect("fogged passable hex");

        for uid in state.units_of(rival).map(|u| u.id).collect::<Vec<_>>() {
            if let Some(u) = state.units.get_mut(&uid) {
                u.pos = fogged_passable;
                u.hp = 11;
            }
        }
        game::spawn_unit(&mut state, rival, UnitKind::Knight, fogged_passable);

        {
            let c = state.cities.get_mut(&rival_cap_id).expect("rival cap");
            c.hp = 19;
            c.population = 18;
            c.walls_level = 3;
            c.producing = Some(ProductionItem::Unit {
                unit: UnitKind::Archer,
            });
            c.production_stored = 999;
        }
        {
            let mut extra_city = state.cities[&rival_cap_id].clone();
            let extra_id = state.alloc_city_id();
            extra_city.id = extra_id;
            extra_city.pos = state.map.hex_at(unexplored_idx);
            extra_city.is_capital = false;
            extra_city.original_capital = false;
            state.cities.insert(extra_id, extra_city);
        }
        {
            let rp = state.player_mut(rival);
            rp.gold = 888_888;
            rp.science_stored = 55_555;
            rp.power_history = vec![900, 950, 999];
            rp.alive = false;
        }
        {
            let t_cap = &mut state.map.tiles[rival_cap_idx];
            t_cap.improved = true;
            t_cap.pillaged = true;
            t_cap.ruin = true;
            t_cap.owner = None;
            t_cap.road = 0b0011_1111;
            t_cap.wonder = Some(Wonder::GrandCanyon);
            t_cap.landmark = Some(Landmark {
                building: BuildingKind::GreatLibrary,
                city: rival_cap_id,
                of: rival,
            });

            let t_unexp = &mut state.map.tiles[unexplored_idx];
            t_unexp.terrain = if t_unexp.terrain == Terrain::Hills {
                Terrain::Desert
            } else {
                Terrain::Hills
            };
            t_unexp.improved = true;
            t_unexp.pillaged = true;
            t_unexp.ruin = true;
            t_unexp.owner = Some(rival);
            t_unexp.road = 0b0000_1111;
            t_unexp.wonder = Some(Wonder::GrandCanyon);
        }

        let mut mut_spatial = vec![0.0f32; SPATIAL_LEN];
        let mut mut_global = vec![0.0f32; GLOBAL_LEN];
        encode_observation(&state, viewer, &mut mut_spatial, &mut mut_global);
        let mut mut_mask = vec![0u8; MASK_LEN];
        compute_action_masks(&state, viewer).write_flat(&mut mut_mask);

        assert_f32_bits_eq(&base_spatial, &mut_spatial, "fog spatial");
        assert_f32_bits_eq(&base_global, &mut_global, "fog global");
        assert_eq!(
            base_mask, mut_mask,
            "fog legality masks leaked hidden state"
        );
    }
}

#[test]
fn encoder_and_action_handle_invalid_player_ids_and_extreme_values() {
    let setup = six_player_setup(777, 48, 32, Some(50));
    let mut state = game::new_game(&setup);

    // Out-of-range and barbarian PlayerIds must never panic.
    let mut spatial = vec![1.0f32; SPATIAL_LEN];
    let mut global = vec![1.0f32; GLOBAL_LEN];
    for bad_pid in [PlayerId(6), PlayerId(99), PlayerId::BARBARIAN] {
        encode_observation(&state, bad_pid, &mut spatial, &mut global);
        assert!(spatial.iter().all(|&v| v == 0.0));
        assert!(global.iter().all(|&v| v == 0.0));

        assert_eq!(research_mask(&state, bad_pid), [0u8; RESEARCH_ACTIONS]);
        assert_eq!(diplomacy_mask(&state, bad_pid, PlayerId(0)), [1, 0, 0, 0]);
        assert_eq!(diplomacy_mask(&state, PlayerId(0), bad_pid), [1, 0, 0, 0]);

        let masks = compute_action_masks(&state, bad_pid);
        assert_eq!(masks.num_cities, 0);
        assert_eq!(masks.num_units, 0);
        assert!(decode_orders(&state, bad_pid, &PlayerAction::default()).is_empty());
    }

    // Extreme city HP must not overflow i32 in debug builds and must stay finite.
    let cap_id = state.capital_of(PlayerId(0)).expect("p0 capital").id;
    {
        let c = state.cities.get_mut(&cap_id).expect("cap mut");
        c.hp = i32::MAX;
        c.walls_level = 3;
    }
    encode_observation(&state, PlayerId(0), &mut spatial, &mut global);
    assert!(spatial.iter().all(|v| v.is_finite()));
    assert!(global.iter().all(|v| v.is_finite()));

    // Negative / zero map dimensions in malformed state must not wrap/panic.
    state.map.width = -4;
    state.map.height = -2;
    encode_observation(&state, PlayerId(0), &mut spatial, &mut global);
    assert!(spatial.iter().all(|v| v.is_finite()));
    assert!(global.iter().all(|v| v.is_finite()));
}

#[test]
fn closed_border_barbarian_and_allied_city_unit_masks_match_core_rules() {
    // Regression: a barbarian standing on a Peace neighbor's closed-border tile must NOT be
    // marked as a legal move destination by unit_mask (core rejects entering closed borders).
    let setup = six_player_setup(101, 48, 32, Some(100));
    let mut state = game::new_game(&setup);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);

    // Ensure p0 and p1 are met and at Peace (closed borders).
    let t0 = state.team_of(p0);
    let t1 = state.team_of(p1);
    if let Some(d) = state.diplomacy.as_mut() {
        d.meet(t0, t1);
    }
    assert!(!state.at_war(p0, p1));

    let unit_id = state
        .units_of(p0)
        .find(|u| u.kind != UnitKind::Scout)
        .expect("p0 military unit")
        .id;
    let unit_pos = state.units[&unit_id].pos;

    // Pick a passable neighbor of p0's military unit, assign it to p1 (closed borders), and
    // place a barbarian unit on it.
    let (dir, neighbor_hex) = (0..6)
        .map(|d| (d, unit_pos.neighbor(d)))
        .find(|&(_, h)| state.tile_move_cost_for(p0, h).is_some() && state.city_at(h).is_none())
        .expect("passable non-city neighbor");
    let n_idx = state.map.index(neighbor_hex).expect("neighbor idx");
    state.map.tiles[n_idx].owner = Some(p1);
    game::spawn_unit(
        &mut state,
        PlayerId::BARBARIAN,
        UnitKind::Spearman,
        neighbor_hex,
    );

    let masks = compute_action_masks(&state, p0);
    let unit_slot = state
        .units_of(p0)
        .position(|u| u.id == unit_id)
        .expect("unit slot");
    assert_eq!(
        masks.units[unit_slot][1 + dir],
        0,
        "closed-border tile with barbarian must not be marked legal"
    );

    // Also verify allied city destination is blocked, and that only a soldier may stay in one.
    if let Some(d) = state.diplomacy.as_mut() {
        d.start_alliance(t0, t1);
    }
    let p1_cap_pos = state.capital_of(p1).expect("p1 cap").pos;
    // Place p0's unit adjacent to p1's allied capital -> cannot stop in allied city.
    if let Some(adj) = (0..6)
        .map(|d| p1_cap_pos.neighbor(d))
        .find(|&h| state.tile_move_cost_for(p0, h).is_some())
    {
        state.units.get_mut(&unit_id).expect("u").pos = adj;
        let dir_to_cap = (0..6)
            .find(|&d| adj.neighbor(d) == p1_cap_pos)
            .expect("dir to allied cap");
        let masks = compute_action_masks(&state, p0);
        assert_eq!(
            masks.units[unit_slot][1 + dir_to_cap],
            0,
            "stopping inside an allied city must be masked illegal"
        );
    }
    // A soldier in an allied city may stay on guard; a Settler must move out when an exit exists.
    state.units.get_mut(&unit_id).expect("u").pos = p1_cap_pos;
    let masks = compute_action_masks(&state, p0);
    assert_eq!(masks.units[unit_slot][0], 1, "a guard may stay");
    let soldier = std::mem::replace(
        &mut state.units.get_mut(&unit_id).expect("u").kind,
        UnitKind::Settler,
    );
    let masks = compute_action_masks(&state, p0);
    let any_exit = (1..=6).any(|a| masks.units[unit_slot][a] == 1);
    if any_exit {
        assert_eq!(
            masks.units[unit_slot][0], 0,
            "skip in allied city must be masked"
        );
        assert_eq!(
            masks.units[unit_slot][9], 0,
            "sleep in allied city must be masked"
        );
    }
    state.units.get_mut(&unit_id).expect("u").kind = soldier;
    // Also verify occupation-locked garrison cannot move out (all 1..=6 directions masked 0).
    let p0_cap_id = state.capital_of(p0).expect("p0 cap").id;
    let p0_cap_pos = state.cities[&p0_cap_id].pos;
    let t2 = state.team_of(PlayerId(2));
    if let Some(d) = state.diplomacy.as_mut() {
        d.meet(t0, t2);
        for rel in &mut d.relations {
            if (rel.a == t0 && rel.b == t2) || (rel.a == t2 && rel.b == t0) {
                rel.state = RelationState::War;
            }
        }
    }
    state
        .cities
        .get_mut(&p0_cap_id)
        .expect("p0 cap")
        .occupied_from = Some(PlayerId(2));
    state.units.get_mut(&unit_id).expect("u").pos = p0_cap_pos;
    assert!(rules::occupation::refusal(&state, &state.units[&unit_id]).is_some());
    let occ_masks = compute_action_masks(&state, p0);
    assert!(
        (1..=6).all(|a| occ_masks.units[unit_slot][a] == 0),
        "occupation-locked unit must have all movement directions masked 0"
    );
}

#[test]
fn exhaustive_masked_legal_bits_validate_cleanly_across_rollouts() {
    for &seed in &[17u64, 4242, 9009] {
        let setup = six_player_setup(seed, 48, 32, Some(40));
        let mut state = game::new_game(&setup);
        let mut rng = seed ^ 0xDEAD_BEEF_F00D_CAFE;

        for turn in 0..18 {
            if state.finished {
                break;
            }
            let mut all_orders = BTreeMap::new();
            for p in 0..NUM_PLAYERS {
                let pid = PlayerId(p as u8);
                if !state.player(pid).alive {
                    continue;
                }
                let masks = compute_action_masks(&state, pid);

                // Exhaustively check every single legal bit in every head on sampled turns.
                if turn % 3 == 0 {
                    // Research head
                    for (t_idx, &legal) in masks.research.iter().enumerate() {
                        if legal == 1 {
                            let act = PlayerAction {
                                research: t_idx as i32,
                                ..Default::default()
                            };
                            let orders = decode_orders(&state, pid, &act);
                            let errs = rules::validate_orders(&state, pid, &orders);
                            assert!(
                                errs.is_empty(),
                                "seed={seed} turn={turn} p={p} research={t_idx} errors={errs:?}"
                            );
                        }
                    }
                    // City head
                    for c in 0..masks.num_cities {
                        for choice in 0..CITY_ACTIONS {
                            if masks.cities[c][choice] == 1 {
                                let mut act = PlayerAction::default();
                                act.cities[c] = choice as i32;
                                let orders = decode_orders(&state, pid, &act);
                                let errs = rules::validate_orders(&state, pid, &orders);
                                assert!(
                                    errs.is_empty(),
                                    "seed={seed} turn={turn} p={p} city={c} choice={choice} errors={errs:?}"
                                );
                            }
                        }
                    }
                    // Diplomacy head
                    for r in 0..masks.num_rivals {
                        for choice in 0..DIPLO_ACTIONS {
                            if masks.diplomacy[r][choice] == 1 {
                                let mut act = PlayerAction::default();
                                act.diplomacy[r] = choice as i32;
                                let orders = decode_orders(&state, pid, &act);
                                let errs = rules::validate_orders(&state, pid, &orders);
                                assert!(
                                    errs.is_empty(),
                                    "seed={seed} turn={turn} p={p} rival={r} choice={choice} errors={errs:?}"
                                );
                            }
                        }
                    }
                    // Unit head
                    for u in 0..masks.num_units {
                        for choice in 0..UNIT_ACTIONS {
                            if masks.units[u][choice] == 1 {
                                let mut act = PlayerAction::default();
                                act.units[u] = choice as i32;
                                let orders = decode_orders(&state, pid, &act);
                                let errs = rules::validate_orders(&state, pid, &orders);
                                assert!(
                                    errs.is_empty(),
                                    "seed={seed} turn={turn} p={p} unit={u} choice={choice} errors={errs:?}"
                                );
                            }
                        }
                    }
                }

                let sampled = sample_masked_action(&masks, &mut rng);
                let orders = decode_orders(&state, pid, &sampled);
                let joint_errs = rules::validate_orders(&state, pid, &orders);
                assert!(
                    joint_errs.is_empty(),
                    "seed={seed} turn={turn} p={p} sampled joint action failed validation: {joint_errs:?} (cities={:?}, orders={orders:?})",
                    &sampled.cities[..masks.num_cities]
                );
                if !orders.is_empty() {
                    all_orders.insert(pid, orders);
                }
            }
            let (next, _) = rules::resolve_turn(&state, &all_orders);
            state = next;
        }
    }
}

#[test]
fn out_of_range_action_id_fuzzing_is_safe_and_deterministic() {
    let invalid_values: [i32; 14] = [
        i32::MIN,
        -1_000_000,
        -2,
        -1,
        0,
        7,
        8,
        9,
        10,
        49,
        50,
        51,
        10_000,
        i32::MAX,
    ];

    let mut env_a = VectorEnv::new(2, 555, 48, 32, Some(25));
    let mut env_b = VectorEnv::new(2, 555, 48, 32, Some(25));
    let act_len = env_a.expected_actions_len();
    let mut actions = vec![0i32; act_len];

    for step_idx in 0..15 {
        for (i, slot) in actions.iter_mut().enumerate() {
            *slot = invalid_values[(i + step_idx * 7) % invalid_values.len()];
        }
        env_a.step(Some(&actions)).expect("out-of-range step a");
        env_b.step(Some(&actions)).expect("out-of-range step b");
        assert_vec_env_invariants(&env_a, "out-of-range-fuzz");
    }

    assert_f32_bits_eq(
        env_a.spatial_slice(),
        env_b.spatial_slice(),
        "out-of-range fuzz spatial determinism",
    );
    assert_f32_bits_eq(
        env_a.global_slice(),
        env_b.global_slice(),
        "out-of-range fuzz global determinism",
    );
    assert_eq!(env_a.masks_slice(), env_b.masks_slice());
    assert_eq!(env_a.city_tiles_slice(), env_b.city_tiles_slice());
    assert_eq!(env_a.unit_tiles_slice(), env_b.unit_tiles_slice());
    for i in 0..env_a.num_envs() {
        assert_eq!(env_a.env_state(i).hash(), env_b.env_state(i).hash());
    }

    // Also test out-of-range action IDs across the C ABI boundary directly.
    unsafe {
        let ptr = ffi::legatum_vec_new(1, 555, 48, 32, 15);
        assert!(!ptr.is_null());
        let len = NUM_PLAYERS * ACTION_DIM;
        let invalid_c: Vec<i32> = (0..len)
            .map(|i| invalid_values[i % invalid_values.len()])
            .collect();
        for _ in 0..10 {
            assert_eq!(ffi::legatum_vec_step(ptr, invalid_c.as_ptr(), len), 0);
        }
        assert_vec_env_invariants(&*ptr, "out-of-range-c-abi");
        ffi::legatum_vec_free(ptr);
    }
}

#[test]
fn vec_env_determinism_reset_seat_mode_refresh_and_rayon_counts() {
    // Test n_envs = 1 and multi-worker Rayon batching.
    let high_n = std::thread::available_parallelism()
        .map(|n| (n.get() + 2).clamp(4, 6))
        .unwrap_or(6);

    for &n_envs in &[1usize, high_n] {
        let mut a = VectorEnv::new(n_envs, 2026, 48, 32, Some(8));
        let mut b = VectorEnv::new(n_envs, 2026, 48, 32, Some(8));

        assert_f32_bits_eq(a.spatial_slice(), b.spatial_slice(), "init spatial");
        assert_f32_bits_eq(a.global_slice(), b.global_slice(), "init global");
        assert_eq!(a.masks_slice(), b.masks_slice());
        assert_eq!(a.city_tiles_slice(), b.city_tiles_slice());
        assert_eq!(a.unit_tiles_slice(), b.unit_tiles_slice());

        for _ in 0..10 {
            a.step(None).expect("step a");
            b.step(None).expect("step b");
            assert_vec_env_invariants(&a, "rayon-step");
        }

        let snap_spatial = a.spatial_slice().to_vec();
        let snap_global = a.global_slice().to_vec();
        let snap_masks = a.masks_slice().to_vec();
        let snap_ct = a.city_tiles_slice().to_vec();
        let snap_ut = a.unit_tiles_slice().to_vec();
        let snap_rewards = a.rewards_slice().to_vec();
        let snap_dones = a.dones_slice().to_vec();

        assert_f32_bits_eq(&snap_spatial, b.spatial_slice(), "post-step spatial");
        assert_f32_bits_eq(&snap_global, b.global_slice(), "post-step global");
        assert_eq!(snap_masks, b.masks_slice());
        assert_eq!(snap_ct, b.city_tiles_slice());
        assert_eq!(snap_ut, b.unit_tiles_slice());
        assert_f32_bits_eq(&snap_rewards, b.rewards_slice(), "post-step rewards");
        assert_eq!(snap_dones, b.dones_slice());

        // Reset `a` to the same seed and replay the exact same 10 steps -> bit-identical!
        a.reset(2026);
        for _ in 0..10 {
            a.step(None).expect("replay step a");
        }
        assert_f32_bits_eq(&snap_spatial, a.spatial_slice(), "reset-replay spatial");
        assert_f32_bits_eq(&snap_global, a.global_slice(), "reset-replay global");
        assert_eq!(snap_masks, a.masks_slice());
        assert_eq!(snap_ct, a.city_tiles_slice());
        assert_eq!(snap_ut, a.unit_tiles_slice());
        assert_f32_bits_eq(&snap_rewards, a.rewards_slice(), "reset-replay rewards");
        assert_eq!(snap_dones, a.dones_slice());
    }

    // Regression: switching a seat from HARD_SCRIPTED back to NEURAL must immediately refresh
    // its spatial/global/masks observations rather than leaving stale turn-1 buffers.
    let mut env = VectorEnv::new(1, 8080, 48, 32, Some(30));
    env.set_seat_modes(&[
        SEAT_MODE_NEURAL,
        SEAT_MODE_HARD_SCRIPTED,
        SEAT_MODE_HARD_SCRIPTED,
        SEAT_MODE_HARD_SCRIPTED,
        SEAT_MODE_HARD_SCRIPTED,
        SEAT_MODE_HARD_SCRIPTED,
    ])
    .expect("set hard scripted");
    for _ in 0..4 {
        env.step(None).expect("step with scripted seats");
    }
    env.set_seat_modes(&[SEAT_MODE_NEURAL; NUM_PLAYERS])
        .expect("switch back to neural");

    let mut expected_sp = vec![0.0f32; SPATIAL_LEN];
    let mut expected_gl = vec![0.0f32; GLOBAL_LEN];
    let mut expected_mk = vec![0u8; MASK_LEN];
    encode_observation(
        env.env_state(0),
        PlayerId(1),
        &mut expected_sp,
        &mut expected_gl,
    );
    compute_action_masks(env.env_state(0), PlayerId(1)).write_flat(&mut expected_mk);

    assert_f32_bits_eq(
        &env.spatial_slice()[SPATIAL_LEN..2 * SPATIAL_LEN],
        &expected_sp,
        "seat 1 spatial refreshed on mode switch",
    );
    assert_f32_bits_eq(
        &env.global_slice()[GLOBAL_LEN..2 * GLOBAL_LEN],
        &expected_gl,
        "seat 1 global refreshed on mode switch",
    );
    assert_eq!(
        &env.masks_slice()[MASK_LEN..2 * MASK_LEN],
        &expected_mk[..],
        "seat 1 masks refreshed on mode switch"
    );

    // Confirm diplomacy deduplication when two rivals share a TeamId.
    let mut team_setup = six_player_setup(333, 48, 32, Some(20));
    team_setup.players[2].team = TeamId(1);
    let mut team_state = game::new_game(&team_setup);
    if let Some(d) = team_state.diplomacy.as_mut() {
        d.meet(TeamId(0), TeamId(1));
    }
    let mut act = PlayerAction::default();
    act.diplomacy[0] = 1; // DeclareWar against rival 0 (TeamId(1))
    act.diplomacy[1] = 1; // DeclareWar against rival 1 (also TeamId(1))
    let orders = decode_orders(&team_state, PlayerId(0), &act);
    let errs = rules::validate_orders(&team_state, PlayerId(0), &orders);
    assert!(
        errs.is_empty(),
        "duplicate rival team diplomacy orders must be deduplicated: {errs:?}"
    );
}

fn setup_iron_supply_state(
    seed: u64,
    add_second_city: bool,
) -> (
    legatum_core::state::GameState,
    PlayerId,
    legatum_core::types::CityId,
    Option<legatum_core::types::CityId>,
) {
    let mut setup = six_player_setup(seed, 48, 32, Some(100));
    // Athens has standard gold purchases, standard building rules, and 1x deposit supply.
    setup.players[0].faction = Faction::Athens;
    let mut state = game::new_game(&setup);
    let p0 = PlayerId(0);

    // Unlock Classical/Medieval Iron items (Phalangite, Pikeman, CompositeArcher, Forge).
    {
        let player = state.player_mut(p0);
        for tech in [
            TechId::Masonry,
            TechId::BronzeWorking,
            TechId::IronWorking,
            TechId::Mathematics,
            TechId::Engineering,
            TechId::Feudalism,
        ] {
            player.techs.insert(tech);
        }
        player.gold = 5_000;
    }

    let city_a = state.capital_of(p0).expect("p0 capital").id;
    let city_a_pos = state.cities[&city_a].pos;
    state.cities.get_mut(&city_a).expect("city_a").producing = None;

    // Clear all owned Iron deposits, then place exactly one unmined non-center Iron tile
    // (supplies SUPPLY_PER_DEPOSIT = 2 Iron).
    for tile in &mut state.map.tiles {
        if tile.owner == Some(p0) && tile.resource == Some(Resource::Iron) {
            tile.resource = None;
        }
    }
    let deposit_hex = (0..6)
        .map(|d| city_a_pos.neighbor(d))
        .find(|&h| state.map.get(h).is_some_and(|t| t.terrain.is_land()))
        .expect("land neighbor for Iron deposit");
    let deposit_idx = state.map.index(deposit_hex).expect("deposit idx");
    {
        let tile = &mut state.map.tiles[deposit_idx];
        tile.owner = Some(p0);
        tile.city = Some(city_a);
        tile.resource = Some(Resource::Iron);
        tile.improved = false;
        tile.terrain_improvement = None;
        tile.pillaged = false;
    }

    let city_b = if add_second_city {
        let pos_b = (0..state.map.tiles.len())
            .map(|i| state.map.hex_at(i))
            .find(|&h| {
                h.distance(city_a_pos) >= 5
                    && state.tile_move_cost_for(p0, h).is_some()
                    && state.city_at(h).is_none()
                    && state.units.values().all(|u| u.pos != h)
                    && (0..6).any(|d| state.tile_move_cost_for(p0, h.neighbor(d)).is_some())
            })
            .expect("second city site");
        let mut c2 = state.cities[&city_a].clone();
        let id2 = state.alloc_city_id();
        c2.id = id2;
        c2.name = "City B".into();
        c2.pos = pos_b;
        c2.is_capital = false;
        c2.original_capital = false;
        c2.producing = None;
        c2.production_queue.clear();
        state.cities.insert(id2, c2);
        let idx_b = state.map.index(pos_b).expect("pos_b idx");
        state.map.tiles[idx_b].owner = Some(p0);
        state.map.tiles[idx_b].city = Some(id2);
        state.map.tiles[idx_b].resource = None;
        Some(id2)
    } else {
        None
    };

    assert_eq!(resources::supplied(&state, p0, Resource::Iron), 2);
    (state, p0, city_a, city_b)
}

fn block_city_military_spawn(
    state: &mut legatum_core::state::GameState,
    p0: PlayerId,
    city_pos: legatum_core::hex::Hex,
) {
    let mut ring = vec![city_pos];
    ring.extend((0..6).map(|d| city_pos.neighbor(d)));
    for h in ring {
        if state.tile_move_cost_for(p0, h).is_some() && !state.units.values().any(|u| u.pos == h) {
            game::spawn_unit(state, p0, UnitKind::Spearman, h);
        }
    }
}

fn make_forge_only_buyable_building(
    state: &mut legatum_core::state::GameState,
    cid: legatum_core::types::CityId,
) {
    {
        let c = state.cities.get_mut(&cid).expect("city");
        c.population = 5;
        c.buildings.insert(BuildingKind::Workshop);
    }
    for &b in &BuildingKind::ALL {
        if b == BuildingKind::Forge
            || matches!(
                b,
                BuildingKind::Walls
                    | BuildingKind::UpgradeWalls
                    | BuildingKind::Castle
                    | BuildingKind::StarFort
            )
        {
            continue;
        }
        let item = ProductionItem::Building { building: b };
        if legatum_core::economy::can_produce(state, &state.cities[&cid], item) {
            state
                .cities
                .get_mut(&cid)
                .expect("city")
                .buildings
                .insert(b);
        }
    }
}

#[test]
fn city_reserved_supply_reuse_and_exhaustion_match_core_validation() {
    let (mut state, p0, city_a, _) = setup_iron_supply_state(1001, false);
    let city_a_pos = state.cities[&city_a].pos;

    // Consume 1 of the 2 Iron with an existing Phalangite -> 1 Iron remains before reservations.
    let spawn_hex = (0..state.map.tiles.len())
        .map(|i| state.map.hex_at(i))
        .find(|&h| {
            h.distance(city_a_pos) >= 3
                && state.tile_move_cost_for(p0, h).is_some()
                && !state.units.values().any(|u| u.pos == h)
        })
        .expect("far passable hex");
    game::spawn_unit(&mut state, p0, UnitKind::Phalangite, spawn_hex);
    assert_eq!(resources::spare(&state, p0, Resource::Iron, None), 1);

    let pikeman = ProductionItem::Unit {
        unit: UnitKind::Pikeman,
    };
    let phalangite = ProductionItem::Unit {
        unit: UnitKind::Phalangite,
    };
    let composite = ProductionItem::Unit {
        unit: UnitKind::CompositeArcher,
    };
    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };

    // 1a. Single-city BuyItem reusing its own already-reserved Iron supply (spare(None) == 0,
    // spare(Some(city_a)) == 1). Core allows this; decoder must emit BuyItem and pass validation.
    state.cities.get_mut(&city_a).expect("city_a").producing = Some(pikeman);
    assert_eq!(resources::spare(&state, p0, Resource::Iron, None), 0);
    assert_eq!(
        resources::spare(&state, p0, Resource::Iron, Some(city_a)),
        1
    );
    let masks = compute_action_masks(&state, p0);
    assert_eq!(
        masks.cities[0][7], 1,
        "buying actively-produced Pikeman reusing city's own reserved Iron must be legal"
    );
    let mut act = PlayerAction::default();
    act.cities[0] = 7;
    let orders = decode_orders(&state, p0, &act);
    assert!(
        orders.contains(&Order::BuyItem {
            city: city_a,
            item: pikeman,
        }),
        "decoder must emit BuyItem reusing city's own reserved Iron, got: {orders:?}"
    );
    let errs = rules::validate_orders(&state, p0, &orders);
    assert!(errs.is_empty(), "core validation errors: {errs:?}");

    // 1b. Single-city SetProduction switching from one Iron build (Phalangite) to another Iron
    // build (Pikeman / CompositeArcher) with 0 unreserved Iron left.
    state.cities.get_mut(&city_a).expect("city_a").producing = Some(phalangite);
    for (choice, expected_item) in [(1, pikeman), (2, composite)] {
        let mut switch_act = PlayerAction::default();
        switch_act.cities[0] = choice;
        let switch_orders = decode_orders(&state, p0, &switch_act);
        assert!(
            switch_orders.contains(&Order::SetProduction {
                city: city_a,
                item: expected_item,
            }),
            "choice {choice} must switch using city's own Iron reservation, got: {switch_orders:?}"
        );
        let switch_errs = rules::validate_orders(&state, p0, &switch_orders);
        assert!(
            switch_errs.is_empty(),
            "choice {choice} validation errors: {switch_errs:?}"
        );
    }

    // 1c. Single-city BuyItem reusing its own reserved Iron on an actively-produced Forge.
    let mut bldg_state = state.clone();
    make_forge_only_buyable_building(&mut bldg_state, city_a);
    bldg_state
        .cities
        .get_mut(&city_a)
        .expect("city_a")
        .producing = Some(forge);
    block_city_military_spawn(&mut bldg_state, p0, city_a_pos);
    assert_eq!(resources::spare(&bldg_state, p0, Resource::Iron, None), 0);
    let bldg_masks = compute_action_masks(&bldg_state, p0);
    assert_eq!(
        bldg_masks.cities[0][7], 1,
        "buying actively-produced Forge reusing city's own reserved Iron must be legal"
    );
    let mut bldg_act = PlayerAction::default();
    bldg_act.cities[0] = 7;
    let bldg_orders = decode_orders(&bldg_state, p0, &bldg_act);
    assert!(
        bldg_orders.contains(&Order::BuyItem {
            city: city_a,
            item: forge,
        }),
        "decoder must emit BuyItem(Forge) reusing city's own Iron reservation, got: {bldg_orders:?}"
    );
    assert!(rules::validate_orders(&bldg_state, p0, &bldg_orders).is_empty());

    // 1d. Exhausted Iron (0 spare, no city reservation): city_mask & decode_orders must NOT emit
    // Iron-requiring SetProduction orders (Pikeman, CompositeArcher, Forge).
    let spawn_hex_2 = (0..state.map.tiles.len())
        .map(|i| state.map.hex_at(i))
        .find(|&h| {
            h != spawn_hex
                && h.distance(city_a_pos) >= 3
                && state.tile_move_cost_for(p0, h).is_some()
                && !state.units.values().any(|u| u.pos == h)
        })
        .expect("second far passable hex");
    game::spawn_unit(&mut state, p0, UnitKind::Phalangite, spawn_hex_2);
    {
        let c = state.cities.get_mut(&city_a).expect("city_a");
        c.producing = None;
        c.population = 5;
        c.buildings.insert(BuildingKind::Workshop);
    }
    assert_eq!(resources::spare(&state, p0, Resource::Iron, None), 0);
    assert_eq!(
        resources::spare(&state, p0, Resource::Iron, Some(city_a)),
        0
    );
    let exhausted_masks = compute_action_masks(&state, p0);
    for choice in 0..CITY_ACTIONS {
        if exhausted_masks.cities[0][choice] == 1 {
            let mut a = PlayerAction::default();
            a.cities[0] = choice as i32;
            let ords = decode_orders(&state, p0, &a);
            let errs = rules::validate_orders(&state, p0, &ords);
            assert!(
                errs.is_empty(),
                "exhausted-Iron choice {choice} failed core validation: {errs:?} (orders={ords:?})"
            );
        }
    }
}

#[test]
fn two_city_strategic_supply_contention_and_release_match_core_validation() {
    let (mut state, p0, city_a, city_b_opt) = setup_iron_supply_state(2002, true);
    let city_b = city_b_opt.expect("city_b");
    let city_a_pos = state.cities[&city_a].pos;
    let city_b_pos = state.cities[&city_b].pos;

    let pikeman = ProductionItem::Unit {
        unit: UnitKind::Pikeman,
    };
    let scout = ProductionItem::Unit {
        unit: UnitKind::Scout,
    };
    let forge = ProductionItem::Building {
        building: BuildingKind::Forge,
    };

    // Spawn 1 existing Phalangite -> exactly 1 spare Iron left across both cities.
    let far_hex = (0..state.map.tiles.len())
        .map(|i| state.map.hex_at(i))
        .find(|&h| {
            h.distance(city_a_pos) >= 3
                && h.distance(city_b_pos) >= 3
                && state.tile_move_cost_for(p0, h).is_some()
                && !state.units.values().any(|u| u.pos == h)
        })
        .expect("far hex for Phalangite");
    let phal_id = game::spawn_unit(&mut state, p0, UnitKind::Phalangite, far_hex);
    assert_eq!(resources::spare(&state, p0, Resource::Iron, None), 1);

    // 2a. Two-city simultaneous BuyItem contention with 1 spare Iron.
    {
        let mut act = PlayerAction::default();
        act.cities[0] = 7;
        act.cities[1] = 7;
        let orders = decode_orders(&state, p0, &act);
        assert!(
            orders.contains(&Order::BuyItem {
                city: city_a,
                item: pikeman,
            }),
            "city_a should buy Pikeman with the 1 spare Iron, got: {orders:?}"
        );
        assert!(
            !orders.contains(&Order::BuyItem {
                city: city_b,
                item: pikeman,
            }),
            "city_b must not also buy Iron-requiring Pikeman once supply is spent: {orders:?}"
        );
        let errs = rules::validate_orders(&state, p0, &orders);
        assert!(errs.is_empty(), "two-city buy validation errors: {errs:?}");
    }

    // 2b. Two-city simultaneous SetProduction contention with 1 spare Iron.
    {
        let mut act = PlayerAction::default();
        act.cities[0] = 1;
        act.cities[1] = 1;
        let orders = decode_orders(&state, p0, &act);
        assert!(
            orders.contains(&Order::SetProduction {
                city: city_a,
                item: pikeman,
            }),
            "city_a should start Pikeman, got: {orders:?}"
        );
        assert!(
            !orders.contains(&Order::SetProduction {
                city: city_b,
                item: pikeman,
            }),
            "city_b must fall back to non-Iron melee when 1 spare Iron is taken: {orders:?}"
        );
        let errs = rules::validate_orders(&state, p0, &orders);
        assert!(
            errs.is_empty(),
            "two-city SetProduction validation errors: {errs:?}"
        );
    }

    // 2c. Mixed SetProduction + BuyItem contention (both orders) with 1 spare Iron.
    for (c0, c1) in [(1, 7), (7, 1)] {
        let mut act = PlayerAction::default();
        act.cities[0] = c0;
        act.cities[1] = c1;
        let orders = decode_orders(&state, p0, &act);
        let errs = rules::validate_orders(&state, p0, &orders);
        assert!(
            errs.is_empty(),
            "mixed ({c0}, {c1}) city orders failed validation: {errs:?} (orders={orders:?})"
        );
    }

    // 2d. City A switches away from Pikeman to Scout, freeing its Iron reservation so City B
    // can start or buy Pikeman in the same turn.
    {
        let mut rel_state = state.clone();
        rel_state.cities.get_mut(&city_a).expect("city_a").producing = Some(pikeman);
        rel_state.cities.get_mut(&city_b).expect("city_b").producing = None;
        assert_eq!(resources::spare(&rel_state, p0, Resource::Iron, None), 0);

        // City A -> Scout (4), City B -> BuyItem (7)
        let mut buy_act = PlayerAction::default();
        buy_act.cities[0] = 4;
        buy_act.cities[1] = 7;
        let buy_orders = decode_orders(&rel_state, p0, &buy_act);
        assert!(buy_orders.contains(&Order::SetProduction {
            city: city_a,
            item: scout,
        }));
        assert!(
            buy_orders.contains(&Order::BuyItem {
                city: city_b,
                item: pikeman,
            }),
            "city_b should buy Pikeman using Iron freed by city_a switching to Scout: {buy_orders:?}"
        );
        assert!(rules::validate_orders(&rel_state, p0, &buy_orders).is_empty());

        // City A -> Scout (4), City B -> SetProduction melee (1)
        let mut prod_act = PlayerAction::default();
        prod_act.cities[0] = 4;
        prod_act.cities[1] = 1;
        let prod_orders = decode_orders(&rel_state, p0, &prod_act);
        assert!(
            prod_orders.contains(&Order::SetProduction {
                city: city_b,
                item: pikeman,
            }),
            "city_b should start Pikeman using Iron freed by city_a: {prod_orders:?}"
        );
        assert!(rules::validate_orders(&rel_state, p0, &prod_orders).is_empty());
    }

    // 2e. Two cities BOTH producing Pikeman (total supply = 2, spare(None) = 0):
    // Core allows city_a to buy Pikeman (keeps city_a.producing == Pikeman while adding 1 in_use),
    // which drops spare(Some(city_b)) to 0, so city_b must NOT also buy Pikeman.
    {
        let mut both_unit_state = state.clone();
        both_unit_state.units.remove(&phal_id);
        both_unit_state
            .cities
            .get_mut(&city_a)
            .expect("city_a")
            .producing = Some(pikeman);
        both_unit_state
            .cities
            .get_mut(&city_b)
            .expect("city_b")
            .producing = Some(pikeman);
        assert_eq!(
            resources::spare(&both_unit_state, p0, Resource::Iron, None),
            0
        );

        let mut act = PlayerAction::default();
        act.cities[0] = 7;
        act.cities[1] = 7;
        let orders = decode_orders(&both_unit_state, p0, &act);
        assert!(orders.contains(&Order::BuyItem {
            city: city_a,
            item: pikeman,
        }));
        assert!(
            !orders.contains(&Order::BuyItem {
                city: city_b,
                item: pikeman,
            }),
            "city_b cannot also buy Pikeman because city_a's unit buy retains city_a's reservation: {orders:?}"
        );
        let errs = rules::validate_orders(&both_unit_state, p0, &orders);
        assert!(
            errs.is_empty(),
            "two-city reserved unit buy validation errors: {errs:?}"
        );
    }

    // 2f. Two cities BOTH producing Forge (total supply = 2, spare(None) = 0):
    // Unlike unit purchases, buying an actively-produced building clears city_a.producing while
    // installing the building (0 net spare change), so BOTH cities can legally buy Forge.
    {
        let mut both_bldg_state = state.clone();
        both_bldg_state.units.remove(&phal_id);
        for cid in [city_a, city_b] {
            make_forge_only_buyable_building(&mut both_bldg_state, cid);
            both_bldg_state
                .cities
                .get_mut(&cid)
                .expect("city")
                .producing = Some(forge);
        }
        block_city_military_spawn(&mut both_bldg_state, p0, city_a_pos);
        block_city_military_spawn(&mut both_bldg_state, p0, city_b_pos);
        assert_eq!(
            resources::spare(&both_bldg_state, p0, Resource::Iron, None),
            0
        );

        let mut act = PlayerAction::default();
        act.cities[0] = 7;
        act.cities[1] = 7;
        let orders = decode_orders(&both_bldg_state, p0, &act);
        assert!(
            orders.contains(&Order::BuyItem {
                city: city_a,
                item: forge,
            }),
            "city_a should buy Forge: {orders:?}"
        );
        assert!(
            orders.contains(&Order::BuyItem {
                city: city_b,
                item: forge,
            }),
            "city_b should also buy Forge: {orders:?}"
        );
        let errs = rules::validate_orders(&both_bldg_state, p0, &orders);
        assert!(
            errs.is_empty(),
            "two-city reserved building buy validation errors: {errs:?}"
        );
    }
}

#[test]
fn two_city_empire_unique_imperial_diwan_joint_actions_validate_cleanly() {
    for &with_masonry in &[false, true] {
        let mut setup = six_player_setup(1, 48, 32, Some(100));
        setup.players[0].faction = Faction::India;
        let mut state = game::new_game(&setup);
        let p0 = PlayerId(0);

        {
            let player = state.player_mut(p0);
            player.techs.insert(TechId::Currency);
            if with_masonry {
                player.techs.insert(TechId::Masonry);
            }
            player.gold = 5_000;
        }

        let city_a = state.capital_of(p0).expect("p0 capital").id;
        let city_a_pos = state.cities[&city_a].pos;

        // Found a second Indian city at least 5 hexes away.
        let pos_b = (0..state.map.tiles.len())
            .map(|i| state.map.hex_at(i))
            .find(|&h| {
                h.distance(city_a_pos) >= 5
                    && state.tile_move_cost_for(p0, h).is_some()
                    && state.city_at(h).is_none()
                    && state.units.values().all(|u| u.pos != h)
                    && (0..6).any(|d| state.tile_move_cost_for(p0, h.neighbor(d)).is_some())
            })
            .expect("second city site >= 5 hexes away");
        let mut c2 = state.cities[&city_a].clone();
        let city_b = state.alloc_city_id();
        c2.id = city_b;
        c2.name = "City B".into();
        c2.pos = pos_b;
        c2.is_capital = false;
        c2.original_capital = false;
        c2.producing = None;
        c2.production_queue.clear();
        state.cities.insert(city_b, c2);
        let idx_b = state.map.index(pos_b).expect("pos_b idx");
        state.map.tiles[idx_b].owner = Some(p0);
        state.map.tiles[idx_b].city = Some(city_b);

        // The Diwan is built only in the city of the mission that asks for it.
        legatum_core::missions::fixture::begin_great_deed(&mut state, p0);
        for cid in [city_a, city_b] {
            let c = state.cities.get_mut(&cid).expect("city");
            c.producing = None;
            c.production_queue.clear();
            c.buildings.insert(BuildingKind::Granary);
            c.buildings.insert(BuildingKind::Market);
        }

        block_city_military_spawn(&mut state, p0, city_a_pos);
        block_city_military_spawn(&mut state, p0, pos_b);

        let diwan = ProductionItem::Building {
            building: BuildingKind::ImperialDiwan,
        };

        // Sanity check: the mission's city can buy the Imperial Diwan.
        let masks = compute_action_masks(&state, p0);
        assert_eq!(masks.num_cities, 2);
        assert_eq!(masks.cities[0][7], 1, "with_masonry={with_masonry}");
        let mut single = PlayerAction::default();
        single.cities[0] = 7;
        let orders = decode_orders(&state, p0, &single);
        assert!(
            orders.contains(&Order::BuyItem {
                city: city_a,
                item: diwan,
            }),
            "with_masonry={with_masonry} expected BuyItem(ImperialDiwan), got {orders:?}"
        );
        assert!(rules::validate_orders(&state, p0, &orders).is_empty());

        // Joint multi-city combinations: [7,7], [5,5], [5,7], [7,5] must all validate cleanly
        // and preserve the first city's Imperial Diwan order whenever city 0 chooses it.
        for (c0, c1) in [(7, 7), (5, 5), (5, 7), (7, 5)] {
            let mut act = PlayerAction::default();
            act.cities[0] = c0;
            act.cities[1] = c1;
            let orders = decode_orders(&state, p0, &act);
            let errs = rules::validate_orders(&state, p0, &orders);
            assert!(
                errs.is_empty(),
                "with_masonry={with_masonry} [{c0},{c1}] failed core validation: {errs:?} (orders={orders:?})"
            );

            if c0 == 7 {
                assert!(
                    orders.contains(&Order::BuyItem {
                        city: city_a,
                        item: diwan,
                    }),
                    "with_masonry={with_masonry} [{c0},{c1}] must preserve city_a BuyItem(ImperialDiwan), got {orders:?}"
                );
            } else if !with_masonry {
                // Without Masonry, Imperial Diwan is the only/cheapest legal building for city_a.
                assert!(
                    orders.contains(&Order::SetProduction {
                        city: city_a,
                        item: diwan,
                    }),
                    "with_masonry={with_masonry} [{c0},{c1}] must preserve city_a SetProduction(ImperialDiwan), got {orders:?}"
                );
            }

            let diwan_orders = orders
                .iter()
                .filter(|o| {
                    matches!(
                        o,
                        Order::SetProduction { item, .. } | Order::BuyItem { item, .. }
                            if *item == diwan
                    )
                })
                .count();
            assert!(
                diwan_orders <= 1,
                "with_masonry={with_masonry} [{c0},{c1}] emitted {diwan_orders} ImperialDiwan orders: {orders:?}"
            );
        }
    }
}
