//! Zero-copy fog-filtered RL tensor encoder, exact legality masks, multi-head action decoder,
//! parallel Rayon `VectorEnv`, and C ABI for Python (`legatum_env.py`).

pub mod action;
pub mod encoder;
pub mod env;
pub mod ffi;

pub use action::{
    ACTION_DIM, CITY_ACTIONS, DIPLO_ACTIONS, MASK_LEN, MAX_CITIES, MAX_RIVALS, MAX_UNITS,
    PlayerAction, PlayerActionMasks, RESEARCH_ACTIONS, UNIT_ACTIONS, compute_action_masks,
    decode_orders, sample_masked_action,
};
pub use encoder::{
    GLOBAL_LEN, MAX_HEIGHT, MAX_RIVAL_SLOTS, MAX_TILES, MAX_WIDTH, SPATIAL_CHANNELS, SPATIAL_LEN,
    encode_observation,
};
pub use env::{
    MAX_ENVS, NUM_PLAYERS, SEAT_MODE_NORMAL_FULL, SEAT_MODE_NORMAL_SCRIPTED, SEAT_MODE_NEURAL,
    VectorEnv, six_player_setup,
};

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::game;
    use legatum_core::landmarks::Landmark;
    use legatum_core::rules;
    use legatum_core::state::{CityMemory, TileMemory};
    use legatum_core::types::{BuildingKind, PlayerId, ProductionItem, Terrain, UnitKind};
    use legatum_core::view::player_view;
    use legatum_core::visibility;
    use legatum_core::wonders::Wonder;
    use std::collections::{BTreeMap, BTreeSet};

    fn assert_f32_byte_identical(a: &[f32], b: &[f32], label: &str) {
        assert_eq!(a.len(), b.len(), "{label}: length mismatch");
        for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
            assert_eq!(
                x.to_bits(),
                y.to_bits(),
                "{label}: byte mismatch at index {i}: {x} vs {y}"
            );
        }
    }

    #[test]
    fn research_slots_match_the_schema_and_the_action_mask() {
        use legatum_core::types::TechId;
        let mut state = game::new_game(&six_player_setup(42, 48, 32, Some(200)));
        let me = PlayerId(0);
        state.player_mut(me).techs.extend(
            TechId::ALL
                .into_iter()
                .filter(|&t| t != TechId::Refrigeration),
        );
        let mut spatial = vec![0.; SPATIAL_LEN];
        let mut global = [0.; GLOBAL_LEN];
        encode_observation(&state, me, &mut spatial, &mut global);
        let available = action::research_mask(&state, me);
        // Industry-only technologies sit between these in `TechId`; the Standard slots don't move.
        let slot = |tech| {
            legatum_core::eras::standard_techs()
                .position(|t| t == tech)
                .unwrap()
        };
        assert_eq!(legatum_core::eras::standard_techs().count(), 51);
        assert_ne!(slot(TechId::Refrigeration), TechId::Refrigeration as usize);
        assert_eq!(available[slot(TechId::Refrigeration)], 1);
        assert_eq!(&global[84..135], &available.map(f32::from));
        assert_eq!(global[33 + slot(TechId::Refrigeration)], 0.);
        assert_eq!(global[33 + slot(TechId::RecursiveAi)], 1.);
        let action = action::PlayerAction {
            research: slot(TechId::Refrigeration) as i32,
            ..Default::default()
        };
        assert!(action::decode_orders(&state, me, &action).contains(
            &legatum_core::orders::Order::SetResearch {
                tech: TechId::Refrigeration
            }
        ));
    }

    #[test]
    fn fog_isolation_hides_enemy_units_cities_gold_roads_wonders_and_unmet_rivals() {
        let setup = six_player_setup(42, 48, 32, Some(200));
        let mut state = game::new_game(&setup);
        let viewer = PlayerId(0);
        let viewer_team = state.team_of(viewer);
        let visible = visibility::visible_tiles(&state, viewer_team);

        // Pick an unmet rival whose capital and units are completely outside viewer's sight.
        let rival = (1..NUM_PLAYERS as u8)
            .map(PlayerId)
            .find(|&pid| {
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
            })
            .expect("6-player 48x32 map should have at least one unmet rival completely in fog");

        // Mark rival's capital tile as explored-but-fogged with stale tile_memory
        // so we test BOTH explored-but-fogged AND unexplored tiles!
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

        // Find an unexplored fogged tile to mutate directly.
        let unexplored_idx = (0..state.map.tiles.len())
            .find(|&i| !visible.get(i) && !state.player(viewer).explored.get(i))
            .expect("there must be an unexplored tile on 48x32");

        // Encode baseline observation for viewer.
        let mut base_spatial = vec![0.0f32; SPATIAL_LEN];
        let mut base_global = vec![0.0f32; GLOBAL_LEN];
        encode_observation(&state, viewer, &mut base_spatial, &mut base_global);

        // --- Mutate hidden enemy state behind fog ---
        // 1. Mutate rival's unit position (to another fogged tile) and HP.
        let rival_unit_id = state.units_of(rival).next().expect("rival unit").id;
        let new_fog_hex = (0..state.map.tiles.len())
            .filter(|&i| !visible.get(i) && state.map.tiles[i].terrain.move_cost().is_some())
            .map(|i| state.map.hex_at(i))
            .find(|&h| h != state.units[&rival_unit_id].pos)
            .expect("another fogged passable tile");
        {
            let u = state.units.get_mut(&rival_unit_id).expect("rival unit mut");
            u.pos = new_fog_hex;
            u.hp = 17;
        }

        // 2. Mutate rival's fogged city production, HP, population, and walls behind fog,
        //    AND clone an extra city for the unmet rival to verify rival city count never leaks.
        {
            let c = state.cities.get_mut(&rival_cap_id).expect("rival city mut");
            c.producing = Some(ProductionItem::Unit {
                unit: UnitKind::Spearman,
            });
            c.production_stored = 777;
            c.hp = 23;
            c.population = 14;
            c.walls_level = 3;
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

        // 3. Mutate unmet rival's gold, science, power_history, and alive status.
        {
            let rp = state.player_mut(rival);
            rp.gold = 999_999;
            rp.science_stored = 12_345;
            rp.power_history = vec![500, 600, 700];
            rp.alive = false;
        }

        // 4. Mutate live fields on BOTH the explored-but-fogged tile AND the unexplored tile,
        //    including road, wonder, landmark, improved, pillaged, ruin, and owner.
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
            t_unexp.road = 0b0000_0101;
            t_unexp.wonder = Some(Wonder::GrandCanyon);
            t_unexp.landmark = Some(Landmark {
                building: BuildingKind::MaribDam,
                city: rival_cap_id,
                of: rival,
            });
        }

        // Re-encode after all fogged & unmet mutations.
        let mut mut_spatial = vec![0.0f32; SPATIAL_LEN];
        let mut mut_global = vec![0.0f32; GLOBAL_LEN];
        encode_observation(&state, viewer, &mut mut_spatial, &mut mut_global);

        assert_f32_byte_identical(&base_spatial, &mut_spatial, "spatial tensor behind fog");
        assert_f32_byte_identical(&base_global, &mut_global, "global tensor behind fog");
    }

    #[test]
    fn differential_encoder_matches_player_view_full_and_fixed_grid_stride() {
        // Use a smaller-than-48x32 map (24x16) to verify BOTH PlayerView parity AND
        // exact fixed [32, 48, 32] grid zero-padding!
        let setup = six_player_setup(99, 24, 16, Some(100));
        let state = game::new_game(&setup);
        let viewer = PlayerId(0);
        let view = player_view(&state, viewer);

        let mut spatial = vec![0.0f32; SPATIAL_LEN];
        let mut global = vec![0.0f32; GLOBAL_LEN];
        encode_observation(&state, viewer, &mut spatial, &mut global);

        let w = state.map.width as usize;
        let h = state.map.height as usize;

        // 1. Out-of-bounds padding region (x >= w || y >= h) must be identically zero.
        for y in 0..MAX_HEIGHT {
            for x in 0..MAX_WIDTH {
                let base = (y * MAX_WIDTH + x) * SPATIAL_CHANNELS;
                if x >= w || y >= h {
                    assert!(
                        spatial[base..base + SPATIAL_CHANNELS]
                            .iter()
                            .all(|&v| v == 0.0),
                        "padding cell ({x}, {y}) must be all zero"
                    );
                } else {
                    let tile_idx = y * w + x;
                    let tv = &view.tiles[tile_idx];
                    assert_eq!(spatial[base + 11] > 0.5, tv.explored, "explored mismatch");
                    assert_eq!(spatial[base + 12] > 0.5, tv.visible, "visible mismatch");
                    if !tv.explored {
                        assert!(
                            spatial[base..base + 28].iter().all(|&v| v == 0.0),
                            "unexplored tile ({x}, {y}) leaked non-unit channels"
                        );
                    } else {
                        assert_eq!(
                            spatial[base + 19] > 0.5,
                            tv.resource.is_some(),
                            "resource visibility mismatch at ({x}, {y})"
                        );
                        assert_eq!(
                            spatial[base + 22] > 0.5,
                            tv.ruin,
                            "ruin visibility mismatch at ({x}, {y})"
                        );
                    }
                }
            }
        }

        // 2. Every unit encoded in spatial must appear in PlayerView::units.
        let view_unit_hexes: BTreeSet<_> = view.units.iter().map(|u| u.pos).collect();
        for y in 0..h {
            for x in 0..w {
                let base = (y * MAX_WIDTH + x) * SPATIAL_CHANNELS;
                let hex = state.map.hex_at(y * w + x);
                assert_eq!(
                    spatial[base + 28] > 0.5,
                    view_unit_hexes.contains(&hex),
                    "unit presence mismatch vs PlayerView at ({x}, {y})"
                );
            }
        }

        // 3. Unmet rivals must have all 8 summary slots zeroed in global[135..191].
        let my_team = state.team_of(viewer);
        let mut rival_slot = 0usize;
        for other in &state.players {
            if other.id == viewer {
                continue;
            }
            let base = 135 + rival_slot * 8;
            let met = state
                .diplomacy
                .as_ref()
                .is_none_or(|d| d.met(my_team, other.team));
            if !met {
                assert!(
                    global[base..base + 8].iter().all(|&v| v == 0.0),
                    "unmet rival slot {rival_slot} leaked non-zero values"
                );
            } else {
                assert_eq!(global[base + 1], 1.0);
            }
            rival_slot += 1;
        }
    }

    #[test]
    fn determinism_identical_seeds_and_actions_match_bit_for_bit() {
        let mut env_a = VectorEnv::new(2, 1337, 48, 32, Some(100));
        let mut env_b = VectorEnv::new(2, 1337, 48, 32, Some(100));

        assert_f32_byte_identical(env_a.spatial_slice(), env_b.spatial_slice(), "init spatial");
        assert_f32_byte_identical(env_a.global_slice(), env_b.global_slice(), "init global");

        // Step 15 turns with masked deterministic random policy (`None`), then 5 turns with explicit actions.
        for _ in 0..15 {
            env_a.step(None).expect("step a");
            env_b.step(None).expect("step b");
        }

        let explicit_actions = vec![1i32; env_a.num_envs() * NUM_PLAYERS * ACTION_DIM];
        for _ in 0..5 {
            env_a.step(Some(&explicit_actions)).expect("explicit a");
            env_b.step(Some(&explicit_actions)).expect("explicit b");
        }

        assert_f32_byte_identical(
            env_a.spatial_slice(),
            env_b.spatial_slice(),
            "final spatial",
        );
        assert_f32_byte_identical(env_a.global_slice(), env_b.global_slice(), "final global");
        assert_f32_byte_identical(
            env_a.rewards_slice(),
            env_b.rewards_slice(),
            "final rewards",
        );
        assert_eq!(env_a.dones_slice(), env_b.dones_slice());
        for i in 0..env_a.num_envs() {
            assert_eq!(
                env_a.env_state(i).hash(),
                env_b.env_state(i).hash(),
                "final state hash mismatch for env {i}"
            );
        }
    }

    #[test]
    fn multi_turn_six_player_rollout_60_turns_zero_panics() {
        let setup = six_player_setup(2026, 48, 32, Some(200));
        let mut state = game::new_game(&setup);
        let mut rng = 0xdead_beef_cafe_babeu64;
        let mut spatial = vec![0.0f32; SPATIAL_LEN];
        let mut global = vec![0.0f32; GLOBAL_LEN];

        for _turn in 0..60 {
            if state.finished {
                break;
            }
            let mut all_orders = BTreeMap::new();
            for p in 0..NUM_PLAYERS {
                let pid = PlayerId(p as u8);
                encode_observation(&state, pid, &mut spatial, &mut global);
                assert!(spatial.iter().all(|v| v.is_finite()));
                assert!(global.iter().all(|v| v.is_finite()));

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
        assert!(state.turn > 50 || state.finished);
    }

    #[test]
    fn c_abi_roundtrip_bounds_checks_and_auto_reset() {
        unsafe {
            // Invalid num_envs must return null.
            assert!(ffi::legatum_vec_new(0, 77, 48, 32, 10).is_null());
            assert!(ffi::legatum_vec_new(MAX_ENVS + 1, 77, 48, 32, 10).is_null());

            let ptr = ffi::legatum_vec_new(2, 77, 48, 32, 10);
            assert!(!ptr.is_null());

            let (mut ne, mut np, mut mw, mut mh, mut ch, mut gd, mut ad) = (0, 0, 0, 0, 0, 0, 0);
            ffi::legatum_vec_obs_shape(
                ptr, &mut ne, &mut np, &mut mw, &mut mh, &mut ch, &mut gd, &mut ad,
            );
            assert_eq!(ne, 2);
            assert_eq!(np, NUM_PLAYERS);
            assert_eq!(mw, MAX_WIDTH);
            assert_eq!(mh, MAX_HEIGHT);
            assert_eq!(ch, SPATIAL_CHANNELS);
            assert_eq!(gd, GLOBAL_LEN);
            assert_eq!(ad, ACTION_DIM);

            // Short action buffer or mismatched null/len must return -1 without stepping.
            let short = [0i32; 4];
            assert_eq!(ffi::legatum_vec_step(ptr, short.as_ptr(), short.len()), -1);
            assert_eq!(ffi::legatum_vec_step(ptr, std::ptr::null(), 4), -1);
            assert_eq!(
                ffi::legatum_vec_step(std::ptr::null_mut(), std::ptr::null(), 0),
                -1
            );
            assert_eq!((*ptr).env_state(0).turn, 1);

            assert!(!ffi::legatum_vec_spatial_ptr(ptr).is_null());
            assert!(!ffi::legatum_vec_global_ptr(ptr).is_null());
            assert!(!ffi::legatum_vec_done_ptr(ptr).is_null());
            assert!(!ffi::legatum_vec_reward_ptr(ptr).is_null());

            let mut any_done = false;
            for _ in 0..12 {
                assert_eq!(ffi::legatum_vec_step(ptr, std::ptr::null(), 0), 0);
                let dones = std::slice::from_raw_parts(ffi::legatum_vec_done_ptr(ptr), ne);
                if dones.iter().any(|&d| d != 0) {
                    any_done = true;
                }
            }
            assert!(
                any_done,
                "turn_limit=10 envs should finish and auto-reset within 12 steps"
            );

            ffi::legatum_vec_reset(ptr, 88);
            ffi::legatum_vec_free(ptr);
        }
    }

    #[test]
    fn masks_export_and_normal_ai_seat_modes_work_cleanly() {
        let mut env = VectorEnv::new(1, 9001, 48, 32, Some(15));
        assert_eq!(env.masks_slice().len(), NUM_PLAYERS * MASK_LEN);
        assert_eq!(env.alive_slice(), &[1u8; NUM_PLAYERS]);

        // Verify seat 0 flat mask matches compute_action_masks byte-for-byte.
        let mut expected = vec![0u8; MASK_LEN];
        compute_action_masks(env.env_state(0), PlayerId(0)).write_flat(&mut expected);
        assert_eq!(&env.masks_slice()[..MASK_LEN], &expected[..]);

        // Configure 1 neural seat (0) vs 5 fast scripted Normal AI seats (1..5).
        let modes = [
            SEAT_MODE_NEURAL,
            SEAT_MODE_NORMAL_SCRIPTED,
            SEAT_MODE_NORMAL_SCRIPTED,
            SEAT_MODE_NORMAL_SCRIPTED,
            SEAT_MODE_NORMAL_SCRIPTED,
            SEAT_MODE_NORMAL_SCRIPTED,
        ];
        env.set_seat_modes(&modes).expect("set_seat_modes");

        let mut finished = false;
        for _ in 0..20 {
            env.step(None).expect("step with Normal AI seats");
            if env.dones_slice()[0] != 0 {
                finished = true;
                break;
            }
        }
        assert!(finished, "15-turn game with Normal AI seats should finish");
        assert!(env.last_turns_slice()[0] >= 15);
        // Ranks must be a valid permutation of 1..=6.
        let mut ranks: Vec<u8> = env.last_ranks_slice().to_vec();
        ranks.sort();
        assert_eq!(ranks, vec![1, 2, 3, 4, 5, 6]);
    }
}
