//! Zero-copy fog-filtered RL tensor encoder, exact legality masks, multi-head action decoder,
//! parallel Rayon `VectorEnv`, and C ABI for Python (`legatum_env.py`).

pub mod action;
pub mod encoder;
pub mod env;
pub mod ffi;

pub use action::{
    ACTION_DIM, CITY_ACTIONS, DIPLO_ACTIONS, MAX_CITIES, MAX_RIVALS, MAX_UNITS, PlayerAction,
    PlayerActionMasks, RESEARCH_ACTIONS, UNIT_ACTIONS, compute_action_masks, decode_orders,
    sample_masked_action,
};
pub use encoder::{
    GLOBAL_LEN, MAX_HEIGHT, MAX_RIVAL_SLOTS, MAX_TILES, MAX_WIDTH, SPATIAL_CHANNELS, SPATIAL_LEN,
    encode_observation,
};
pub use env::{NUM_PLAYERS, VectorEnv, six_player_setup};

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::game;
    use legatum_core::rules;
    use legatum_core::state::{CityMemory, TileMemory};
    use legatum_core::types::{PlayerId, ProductionItem, Terrain, UnitKind};
    use legatum_core::visibility;
    use std::collections::BTreeMap;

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
    fn fog_isolation_hides_enemy_units_cities_gold_and_fogged_tiles() {
        let setup = six_player_setup(42, 48, 32, Some(200));
        let mut state = game::new_game(&setup);
        let viewer = PlayerId(0);
        let viewer_team = state.team_of(viewer);
        let visible = visibility::visible_tiles(&state, viewer_team);

        // Pick a rival whose capital and units are outside viewer's current sight.
        let rival = (1..NUM_PLAYERS as u8)
            .map(PlayerId)
            .find(|&pid| {
                let cap_fogged = state
                    .capital_of(pid)
                    .and_then(|c| state.map.index(c.pos))
                    .is_some_and(|i| !visible.get(i));
                let units_fogged = state
                    .units_of(pid)
                    .all(|u| state.map.index(u.pos).is_some_and(|i| !visible.get(i)));
                cap_fogged && units_fogged
            })
            .expect("6-player 48x32 map should have at least one rival completely in fog");

        // Also mark rival's capital tile as explored-but-fogged with stale tile_memory
        // so we test BOTH unexplored fog AND explored-with-stale-memory fog!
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

        // Also find an unexplored fogged tile to mutate directly.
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

        // 2. Mutate rival's fogged city production, HP, population, and walls behind fog.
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

        // 3. Mutate rival's hidden gold and stored science.
        {
            let rp = state.player_mut(rival);
            rp.gold = 999_999;
            rp.science_stored = 12_345;
        }

        // 4. Mutate live fields on BOTH the explored-but-fogged tile AND the unexplored tile.
        {
            let t_cap = &mut state.map.tiles[rival_cap_idx];
            t_cap.improved = true;
            t_cap.pillaged = true;
            t_cap.ruin = true;
            t_cap.owner = None;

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
        }

        // Re-encode after all fogged mutations.
        let mut mut_spatial = vec![0.0f32; SPATIAL_LEN];
        let mut mut_global = vec![0.0f32; GLOBAL_LEN];
        encode_observation(&state, viewer, &mut mut_spatial, &mut mut_global);

        assert_f32_byte_identical(&base_spatial, &mut_spatial, "spatial tensor behind fog");
        assert_f32_byte_identical(&base_global, &mut_global, "global tensor behind fog");
    }

    #[test]
    fn determinism_identical_seeds_and_actions_match_bit_for_bit() {
        let mut env_a = VectorEnv::new(2, 1337, 48, 32, Some(100));
        let mut env_b = VectorEnv::new(2, 1337, 48, 32, Some(100));

        assert_f32_byte_identical(env_a.spatial_slice(), env_b.spatial_slice(), "init spatial");
        assert_f32_byte_identical(env_a.global_slice(), env_b.global_slice(), "init global");

        // Step 15 turns with masked deterministic random policy (`None`), then 5 turns with explicit actions.
        for _ in 0..15 {
            env_a.step(None);
            env_b.step(None);
        }

        let explicit_actions = vec![1i32; env_a.num_envs() * NUM_PLAYERS * ACTION_DIM];
        for _ in 0..5 {
            env_a.step(Some(&explicit_actions));
            env_b.step(Some(&explicit_actions));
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
    fn c_abi_roundtrip_and_auto_reset() {
        unsafe {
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

            assert!(!ffi::legatum_vec_spatial_ptr(ptr).is_null());
            assert!(!ffi::legatum_vec_global_ptr(ptr).is_null());
            assert!(!ffi::legatum_vec_done_ptr(ptr).is_null());
            assert!(!ffi::legatum_vec_reward_ptr(ptr).is_null());

            let mut any_done = false;
            for _ in 0..12 {
                ffi::legatum_vec_step(ptr, std::ptr::null(), 0);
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
}
