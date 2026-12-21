//! Hard AI -> `.lbc` v2 Behavior Cloning Shard Exporter (`#2309`).
//!
//! Plays 6-player all-Hard AI games in parallel with Rayon, encodes strictly fog-safe
//! `SCHEMA_VERSION = 2` observations and exact legality masks via `legatum-rl`, maps
//! Hard AI's submitted `Vec<Order>` into the 56-slot discrete macro action targets,
//! labels each transition with `win_label` (`1.0` win / `0.5` draw / `0.0` loss) and
//! `game_id` (`seed`), and writes `.lbc` v2 binary shards compatible byte-for-byte with
//! `tools/rl/train_bc.py`.
//!
//! Usage:
//!   cargo run --release -p legatum-sim --example export_bc_shards -- \
//!       --games 200 --seed 7000001 --max-turns 300 --sample-every 1 \
//!       --out /tmp/hard_bc_v2.lbc

use clap::Parser;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use legatum_core::data;
use legatum_core::diplomacy::TreatyKind;
use legatum_core::orders::Order;
use legatum_core::state::{AiDifficulty, GameSetup, GameState};
use legatum_core::types::{
    CityId, Faction, PlayerId, ProductionItem, TeamId, TechId, UnitId, UnitKind,
};
use legatum_rl::{
    CITY_ACTIONS, DIPLO_ACTIONS, GLOBAL_LEN, MAX_CITIES, MAX_HEIGHT, MAX_RIVALS, MAX_UNITS,
    MAX_WIDTH, PlayerActionMasks, RESEARCH_ACTIONS, SPATIAL_CHANNELS, SPATIAL_LEN, UNIT_ACTIONS,
    compute_action_masks, encode_observation,
};
use legatum_wasm::session::{BrainKind, Session};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const LBC_MAGIC: &[u8; 4] = b"LBC2";
const LBC_VERSION: u32 = 2;
const SCHEMA_VERSION: u32 = 2;

#[derive(Parser, Debug)]
#[command(
    name = "export_bc_shards",
    about = "Export Hard AI self-play games into .lbc v2 behavior cloning shards"
)]
struct Args {
    /// Number of games to simulate.
    #[arg(long, default_value_t = 10)]
    games: usize,

    /// Starting seed (games use seed, seed+1, ..., seed+games-1).
    #[arg(long, default_value_t = 7_000_001)]
    seed: u64,

    /// Output `.lbc` file path (or base path when `--shard-size` splits into multiple shards).
    #[arg(long)]
    out: PathBuf,

    /// Number of Rayon worker threads (defaults to Rayon's automatic thread count).
    #[arg(long)]
    threads: Option<usize>,

    /// Maximum turns per game before stopping (unfinished games are labeled 0.5 draw).
    #[arg(long, default_value_t = 300)]
    max_turns: u32,

    /// Record transitions every K turns (1 = every turn; always includes turn 1).
    #[arg(long, default_value_t = 1)]
    sample_every: u32,

    /// Optional maximum samples per output `.lbc` shard (0 = write a single shard to `--out`).
    #[arg(long, default_value_t = 0)]
    shard_size: usize,

    /// Number of Hard AI seats per game (2..=6).
    #[arg(long, default_value_t = 6)]
    players: usize,

    /// Write uncompressed `.lbc` payload (default is zlib level 3).
    #[arg(long, default_value_t = false)]
    uncompressed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct ShardHeader {
    version: u32,
    schema_version: u32,
    num_samples: usize,
    map_height: usize,
    map_width: usize,
    spatial_c: usize,
    global_dim: usize,
    research_actions: usize,
    max_cities: usize,
    city_actions: usize,
    max_rivals: usize,
    diplo_actions: usize,
    max_units: usize,
    unit_actions: usize,
    compressed: bool,
}

impl ShardHeader {
    fn new(num_samples: usize, compressed: bool) -> Self {
        Self {
            version: LBC_VERSION,
            schema_version: SCHEMA_VERSION,
            num_samples,
            map_height: MAX_HEIGHT,
            map_width: MAX_WIDTH,
            spatial_c: SPATIAL_CHANNELS,
            global_dim: GLOBAL_LEN,
            research_actions: RESEARCH_ACTIONS,
            max_cities: MAX_CITIES,
            city_actions: CITY_ACTIONS,
            max_rivals: MAX_RIVALS,
            diplo_actions: DIPLO_ACTIONS,
            max_units: MAX_UNITS,
            unit_actions: UNIT_ACTIONS,
            compressed,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MappedTargets {
    research: i32,
    economy: [i32; MAX_CITIES],
    diplomacy: [i32; MAX_RIVALS],
    tactics: [i32; MAX_UNITS],
}

impl Default for MappedTargets {
    fn default() -> Self {
        Self {
            research: -1,
            economy: [-1; MAX_CITIES],
            diplomacy: [-1; MAX_RIVALS],
            tactics: [-1; MAX_UNITS],
        }
    }
}

struct TransitionSample {
    spatial: Vec<f32>,
    global_obs: Vec<f32>,
    masks: PlayerActionMasks,
    targets: MappedTargets,
    win_label: f32,
    game_id: u64,
}

struct PendingTransition {
    team: TeamId,
    spatial: Vec<f32>,
    global_obs: Vec<f32>,
    masks: PlayerActionMasks,
    targets: MappedTargets,
}

fn tech_index(tech: TechId) -> Option<usize> {
    TechId::ALL.iter().position(|&t| t == tech)
}

fn classify_production_item(state: &GameState, player: PlayerId, item: ProductionItem) -> i32 {
    match item {
        ProductionItem::Unit {
            unit: UnitKind::Settler,
        } => 3,
        ProductionItem::Unit {
            unit: UnitKind::Scout,
        } => 4,
        ProductionItem::Unit { unit } => {
            if unit == UnitKind::HeirToTheThrone {
                return 0;
            }
            let faction = state.player(player).faction;
            let off = state.setup.rule_experiments.faction_rules_off;
            let stats = data::unit_stats_for_rules(off, faction, unit);
            if !stats.military {
                0
            } else if stats.ranged > 0 {
                2
            } else {
                1
            }
        }
        ProductionItem::Building { .. }
        | ProductionItem::Wonder { .. }
        | ProductionItem::Improvement { .. } => 5,
        ProductionItem::Project { .. } => 6,
    }
}

fn direction_toward_hex(
    unit_pos: legatum_core::hex::Hex,
    target: legatum_core::hex::Hex,
    unit_mask: &[u8; UNIT_ACTIONS],
) -> i32 {
    if target == unit_pos {
        return 0;
    }
    // Exact adjacent neighbor match first.
    for dir in 0..6 {
        if unit_pos.neighbor(dir) == target {
            let action = (1 + dir) as i32;
            return if unit_mask[action as usize] != 0 {
                action
            } else {
                0
            };
        }
    }
    // Multi-tile destination: pick the legal adjacent step that strictly reduces hex distance.
    let cur_dist = unit_pos.distance(target);
    let mut best: Option<(i32, i32)> = None;
    for dir in 0..6 {
        let action = 1 + dir;
        if unit_mask[action] == 0 {
            continue;
        }
        let d = unit_pos.neighbor(dir).distance(target);
        if d < cur_dist && best.is_none_or(|(best_d, _)| d < best_d) {
            best = Some((d, action as i32));
        }
    }
    best.map_or(0, |(_, a)| a)
}

/// Map a player's submitted `Vec<Order>` into the exact 56-slot RL action targets,
/// strictly respecting `masks` (falling back to no-op/0 for active slots and `-1` for
/// inactive slots or when no legal research target applies).
fn map_orders_to_targets(
    state: &GameState,
    player: PlayerId,
    orders: &[Order],
    masks: &PlayerActionMasks,
) -> MappedTargets {
    let mut out = MappedTargets::default();
    let p = state.player(player);
    if !p.alive {
        return out;
    }

    // 1. Research head: prefer explicit SetResearch / SetResearchQueue order, else current researching tech.
    let mut chosen_tech: Option<TechId> = None;
    for order in orders {
        match order {
            Order::SetResearch { tech } => chosen_tech = Some(*tech),
            Order::SetResearchQueue { techs } => {
                if let Some(&first) = techs.first() {
                    chosen_tech = Some(first);
                }
            }
            _ => {}
        }
    }
    if chosen_tech.is_none() {
        chosen_tech = p.researching;
    }
    if let Some(tech) = chosen_tech
        && let Some(idx) = tech_index(tech)
        && masks.research[idx] != 0
    {
        out.research = idx as i32;
    }

    // 2. City Economy head (cities sorted by CityId, up to MAX_CITIES).
    let mut city_slots: HashMap<CityId, usize> = HashMap::with_capacity(masks.num_cities);
    for (idx, city) in state.cities_of(player).take(MAX_CITIES).enumerate() {
        city_slots.insert(city.id, idx);
        out.economy[idx] = 0; // active slot defaults to keep/no-op (mask[0] == 1)
    }
    let mut city_bought = [false; MAX_CITIES];
    for order in orders {
        match order {
            Order::BuyItem { city, .. } => {
                if let Some(&slot) = city_slots.get(city)
                    && masks.cities[slot][7] != 0
                {
                    out.economy[slot] = 7;
                    city_bought[slot] = true;
                }
            }
            Order::SetProduction { city, item } => {
                if let Some(&slot) = city_slots.get(city)
                    && !city_bought[slot]
                {
                    let cat = classify_production_item(state, player, *item);
                    if cat >= 0 && masks.cities[slot][cat as usize] != 0 {
                        out.economy[slot] = cat;
                    }
                }
            }
            Order::SetProductionQueue { city, queue } => {
                if let Some(&slot) = city_slots.get(city)
                    && !city_bought[slot]
                    && let Some(&first) = queue.first()
                {
                    let cat = classify_production_item(state, player, first);
                    if cat >= 0 && masks.cities[slot][cat as usize] != 0 {
                        out.economy[slot] = cat;
                    }
                }
            }
            Order::SetCityAutomation {
                city,
                picked: Some(item),
                ..
            } => {
                if let Some(&slot) = city_slots.get(city)
                    && !city_bought[slot]
                {
                    let cat = classify_production_item(state, player, *item);
                    if cat >= 0 && masks.cities[slot][cat as usize] != 0 {
                        out.economy[slot] = cat;
                    }
                }
            }
            _ => {}
        }
    }

    // 3. Diplomacy head (state.players order skipping self, up to MAX_RIVALS).
    let my_team = p.team;
    let mut team_to_rival_slot: HashMap<TeamId, usize> = HashMap::with_capacity(masks.num_rivals);
    let mut rival_idx = 0usize;
    for other in &state.players {
        if other.id == player {
            continue;
        }
        if rival_idx >= MAX_RIVALS {
            break;
        }
        out.diplomacy[rival_idx] = 0; // active rival slot defaults to no-op (mask[0] == 1)
        team_to_rival_slot.entry(other.team).or_insert(rival_idx);
        rival_idx += 1;
    }
    for order in orders {
        match order {
            Order::DeclareWar { against, .. } => {
                if let Some(&slot) = team_to_rival_slot.get(against)
                    && masks.diplomacy[slot][1] != 0
                {
                    out.diplomacy[slot] = 1;
                }
            }
            Order::ProposeTreaty {
                to,
                kind: TreatyKind::Peace,
                ..
            } => {
                if let Some(&slot) = team_to_rival_slot.get(to)
                    && masks.diplomacy[slot][2] != 0
                {
                    out.diplomacy[slot] = 2;
                }
            }
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => {
                if let Some(d) = state.diplomacy.as_ref()
                    && let Some(prop) = d
                        .proposals
                        .iter()
                        .find(|pr| pr.id == *proposal && pr.to == my_team)
                    && let Some(&slot) = team_to_rival_slot.get(&prop.from)
                    && masks.diplomacy[slot][3] != 0
                {
                    out.diplomacy[slot] = 3;
                }
            }
            _ => {}
        }
    }

    // 4. Unit Tactics head (units sorted by UnitId, up to MAX_UNITS).
    let mut unit_slots: HashMap<UnitId, (usize, legatum_core::hex::Hex)> =
        HashMap::with_capacity(masks.num_units);
    for (idx, unit) in state.units_of(player).take(MAX_UNITS).enumerate() {
        unit_slots.insert(unit.id, (idx, unit.pos));
        out.tactics[idx] = 0; // active unit slot defaults to skip (mask[0] == 1)
    }
    for order in orders {
        match order {
            Order::MoveUnit { unit, to } => {
                if let Some(&(slot, pos)) = unit_slots.get(unit) {
                    out.tactics[slot] = direction_toward_hex(pos, *to, &masks.units[slot]);
                }
            }
            Order::MoveUnitPath { unit, to, path, .. } => {
                if let Some(&(slot, pos)) = unit_slots.get(unit) {
                    let next_hex = path.first().copied().unwrap_or(*to);
                    out.tactics[slot] = direction_toward_hex(pos, next_hex, &masks.units[slot]);
                }
            }
            Order::SetAutomation { unit, path, .. } => {
                if let Some(&(slot, pos)) = unit_slots.get(unit)
                    && let Some(&next_hex) = path.first()
                {
                    out.tactics[slot] = direction_toward_hex(pos, next_hex, &masks.units[slot]);
                }
            }
            Order::RangedAttack { unit, .. } => {
                if let Some(&(slot, _)) = unit_slots.get(unit)
                    && masks.units[slot][7] != 0
                {
                    out.tactics[slot] = 7;
                }
            }
            Order::SetAutoFire {
                unit,
                enabled: true,
                target: Some(_),
            } => {
                if let Some(&(slot, _)) = unit_slots.get(unit)
                    && masks.units[slot][7] != 0
                {
                    out.tactics[slot] = 7;
                }
            }
            Order::FoundCity { unit } => {
                if let Some(&(slot, _)) = unit_slots.get(unit)
                    && masks.units[slot][8] != 0
                {
                    out.tactics[slot] = 8;
                }
            }
            Order::SleepUnit { unit, .. } => {
                if let Some(&(slot, _)) = unit_slots.get(unit)
                    && masks.units[slot][9] != 0
                {
                    out.tactics[slot] = 9;
                }
            }
            Order::SkipUnit { unit } => {
                if let Some(&(slot, _)) = unit_slots.get(unit) {
                    out.tactics[slot] = 0;
                }
            }
            _ => {}
        }
    }

    out
}

fn build_hard_setup(seed: u64, players: usize, max_turns: u32) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(players.clamp(2, 6));
    (setup.width, setup.height) = (MAX_WIDTH as i32, MAX_HEIGHT as i32);
    setup.turn_limit = Some(max_turns);
    let mut factions = Faction::ALL;
    let mut rng = legatum_core::rng::Rng::derive(seed, &[legatum_core::rng::purpose::SETUP, 8]);
    for i in (1..factions.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        factions.swap(i, j);
    }
    for (player, faction) in setup.players.iter_mut().zip(factions) {
        player.faction = faction;
        player.difficulty = AiDifficulty::Hard;
    }
    setup
}

fn play_one_game(
    seed: u64,
    players: usize,
    max_turns: u32,
    sample_every: u32,
) -> (bool, Vec<TransitionSample>) {
    let setup = build_hard_setup(seed, players, max_turns);
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);
    let stride = sample_every.max(1);
    let mut pending: Vec<PendingTransition> = Vec::new();

    while !session.state.finished && session.state.turn <= max_turns {
        let should_sample = session.state.turn.saturating_sub(1).is_multiple_of(stride);
        let order_map = session.ai_orders();

        if should_sample {
            for p in session.state.players.iter().filter(|p| p.alive) {
                let mut spatial = vec![0.0f32; SPATIAL_LEN];
                let mut global_obs = vec![0.0f32; GLOBAL_LEN];
                encode_observation(&session.state, p.id, &mut spatial, &mut global_obs);
                let masks = compute_action_masks(&session.state, p.id);
                let orders = order_map.get(&p.id).map(Vec::as_slice).unwrap_or(&[]);
                let targets = map_orders_to_targets(&session.state, p.id, orders, &masks);
                pending.push(PendingTransition {
                    team: p.team,
                    spatial,
                    global_obs,
                    masks,
                    targets,
                });
            }
        }

        session.step(&order_map);
    }

    let winner = session.state.winner;
    let samples = pending
        .into_iter()
        .map(|t| {
            let win_label = match winner {
                Some(w) if w == t.team => 1.0f32,
                Some(_) => 0.0f32,
                None => 0.5f32,
            };
            TransitionSample {
                spatial: t.spatial,
                global_obs: t.global_obs,
                masks: t.masks,
                targets: t.targets,
                win_label,
                game_id: seed,
            }
        })
        .collect();

    (winner.is_some(), samples)
}

fn write_lbc_shard(
    path: &Path,
    samples: &[TransitionSample],
    compressed: bool,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let n = samples.len();
    let header = ShardHeader::new(n, compressed);
    let header_bytes = serde_json::to_vec(&header)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let header_len = u32::try_from(header_bytes.len())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    let mut payload = Vec::new();
    // 1. spatial: [N, 32, 48, 32] f32 LE
    for s in samples {
        for &v in &s.spatial {
            payload.extend_from_slice(&v.to_le_bytes());
        }
    }
    // 2. global_obs: [N, 192] f32 LE
    for s in samples {
        for &v in &s.global_obs {
            payload.extend_from_slice(&v.to_le_bytes());
        }
    }
    // 3. mask_research: [N, 50] u8
    for s in samples {
        payload.extend_from_slice(&s.masks.research);
    }
    // 4. mask_economy: [N, 16, 8] u8
    for s in samples {
        for row in &s.masks.cities {
            payload.extend_from_slice(row);
        }
    }
    // 5. mask_diplomacy: [N, 7, 4] u8
    for s in samples {
        for row in &s.masks.diplomacy {
            payload.extend_from_slice(row);
        }
    }
    // 6. mask_tactics: [N, 32, 10] u8
    for s in samples {
        for row in &s.masks.units {
            payload.extend_from_slice(row);
        }
    }
    // 7. target_research: [N] i32 LE
    for s in samples {
        payload.extend_from_slice(&s.targets.research.to_le_bytes());
    }
    // 8. target_economy: [N, 16] i32 LE
    for s in samples {
        for &v in &s.targets.economy {
            payload.extend_from_slice(&v.to_le_bytes());
        }
    }
    // 9. target_diplomacy: [N, 7] i32 LE
    for s in samples {
        for &v in &s.targets.diplomacy {
            payload.extend_from_slice(&v.to_le_bytes());
        }
    }
    // 10. target_tactics: [N, 32] i32 LE
    for s in samples {
        for &v in &s.targets.tactics {
            payload.extend_from_slice(&v.to_le_bytes());
        }
    }
    // 11. win_label: [N] f32 LE
    for s in samples {
        payload.extend_from_slice(&s.win_label.to_le_bytes());
    }
    // 12. game_id: [N] u64 LE
    for s in samples {
        payload.extend_from_slice(&s.game_id.to_le_bytes());
    }

    let final_payload = if compressed {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(3));
        encoder.write_all(&payload)?;
        encoder.finish()?
    } else {
        payload
    };

    let mut writer = BufWriter::new(File::create(path)?);
    writer.write_all(LBC_MAGIC)?;
    writer.write_all(&header_len.to_le_bytes())?;
    writer.write_all(&header_bytes)?;
    writer.write_all(&final_payload)?;
    writer.flush()?;
    Ok(())
}

fn shard_output_path(base: &Path, shard_idx: usize, total_shards: usize) -> PathBuf {
    if total_shards <= 1 {
        return base.to_path_buf();
    }
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("shard");
    let ext = base.extension().and_then(|s| s.to_str()).unwrap_or("lbc");
    let name = format!("{stem}_{shard_idx:03}.{ext}");
    base.with_file_name(name)
}

fn main() {
    let args = Args::parse();
    assert!(args.games > 0, "--games must be >= 1");
    assert!(args.sample_every > 0, "--sample-every must be >= 1");

    if let Some(threads) = args.threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global()
            .expect("configure rayon global thread pool");
    }

    let t0 = Instant::now();
    let done = AtomicUsize::new(0);
    let seeds: Vec<u64> = (0..args.games).map(|i| args.seed + i as u64).collect();

    let results: Vec<(bool, Vec<TransitionSample>)> = seeds
        .par_iter()
        .map(|&seed| {
            let res = play_one_game(seed, args.players, args.max_turns, args.sample_every);
            let completed = done.fetch_add(1, Ordering::Relaxed) + 1;
            if completed.is_multiple_of(10) || completed == args.games {
                eprintln!(
                    "export_bc_shards: {completed}/{} games ({:.1}s)",
                    args.games,
                    t0.elapsed().as_secs_f64()
                );
            }
            res
        })
        .collect();

    let mut finished_games = 0usize;
    let mut all_samples: Vec<TransitionSample> = Vec::new();
    for (finished, mut game_samples) in results {
        if finished {
            finished_games += 1;
        }
        all_samples.append(&mut game_samples);
    }

    let compressed = !args.uncompressed;
    let chunk_size = if args.shard_size == 0 || args.shard_size >= all_samples.len() {
        all_samples.len().max(1)
    } else {
        args.shard_size
    };
    let chunks: Vec<&[TransitionSample]> = all_samples.chunks(chunk_size).collect();
    let total_shards = chunks.len().max(1);

    if chunks.is_empty() {
        write_lbc_shard(&args.out, &[], compressed).expect("write empty .lbc shard");
        eprintln!(
            "Wrote 0 samples from {finished_games}/{} finished games to {} in {:.1}s",
            args.games,
            args.out.display(),
            t0.elapsed().as_secs_f64()
        );
        return;
    }

    for (idx, chunk) in chunks.iter().enumerate() {
        let out_path = shard_output_path(&args.out, idx, total_shards);
        write_lbc_shard(&out_path, chunk, compressed).expect("write .lbc shard");
        eprintln!(
            "Wrote shard {}/{total_shards}: {} samples -> {}",
            idx + 1,
            chunk.len(),
            out_path.display()
        );
    }

    eprintln!(
        "Done: {} total samples from {finished_games}/{} finished games in {:.1}s",
        all_samples.len(),
        args.games,
        t0.elapsed().as_secs_f64()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::ZlibDecoder;
    use legatum_core::game;
    use legatum_core::types::BuildingKind;
    use std::io::Read;

    fn read_lbc_header_and_payload(path: &Path) -> (ShardHeader, Vec<u8>) {
        let bytes = fs::read(path).expect("read .lbc file");
        assert!(bytes.len() >= 8);
        assert_eq!(&bytes[0..4], LBC_MAGIC);
        let header_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let header_end = 8 + header_len;
        let header: ShardHeader =
            serde_json::from_slice(&bytes[8..header_end]).expect("parse ShardHeader JSON");
        let raw_payload = &bytes[header_end..];
        let payload = if header.compressed {
            let mut dec = ZlibDecoder::new(raw_payload);
            let mut out = Vec::new();
            dec.read_to_end(&mut out).expect("zlib decompress");
            out
        } else {
            raw_payload.to_vec()
        };
        (header, payload)
    }

    #[test]
    fn order_mapping_maps_heads_and_enforces_masks() {
        let setup = build_hard_setup(7_000_001, 6, 40);
        let state = game::new_game(&setup);
        let pid = PlayerId(0);
        let masks = compute_action_masks(&state, pid);

        let legal_tech_idx = masks
            .research
            .iter()
            .position(|&m| m != 0)
            .expect("turn 1 should have legal research");
        let legal_tech = TechId::ALL[legal_tech_idx];

        let city = state.cities_of(pid).next().expect("player 0 capital");
        let unit = state.units_of(pid).next().expect("player 0 starting unit");
        let legal_dir = (0..6)
            .find(|&d| masks.units[0][1 + d] != 0)
            .expect("starting unit should have a legal move direction");

        let orders = vec![
            Order::SetResearch { tech: legal_tech },
            Order::SetProduction {
                city: city.id,
                item: ProductionItem::Building {
                    building: BuildingKind::Granary,
                },
            },
            Order::MoveUnit {
                unit: unit.id,
                to: unit.pos.neighbor(legal_dir),
            },
        ];

        let targets = map_orders_to_targets(&state, pid, &orders, &masks);
        assert_eq!(targets.research, legal_tech_idx as i32);
        assert_eq!(masks.research[targets.research as usize], 1);

        // City slot 0 should be building (5) if legal, else fallback 0.
        if masks.cities[0][5] != 0 {
            assert_eq!(targets.economy[0], 5);
        } else {
            assert_eq!(targets.economy[0], 0);
        }
        // Inactive city slots must be -1.
        for c in masks.num_cities..MAX_CITIES {
            assert_eq!(targets.economy[c], -1);
        }

        // Unit slot 0 should map to 1 + legal_dir.
        assert_eq!(targets.tactics[0], (1 + legal_dir) as i32);
        assert_eq!(masks.units[0][targets.tactics[0] as usize], 1);
        for u in masks.num_units..MAX_UNITS {
            assert_eq!(targets.tactics[u], -1);
        }
    }

    #[test]
    fn lbc2_shard_header_and_binary_roundtrip() {
        let setup = build_hard_setup(7_000_002, 6, 10);
        let state = game::new_game(&setup);
        let mut samples = Vec::new();
        for seat in 0..2u8 {
            let pid = PlayerId(seat);
            let mut spatial = vec![0.0f32; SPATIAL_LEN];
            let mut global_obs = vec![0.0f32; GLOBAL_LEN];
            encode_observation(&state, pid, &mut spatial, &mut global_obs);
            let masks = compute_action_masks(&state, pid);
            let targets = map_orders_to_targets(&state, pid, &[], &masks);
            samples.push(TransitionSample {
                spatial,
                global_obs,
                masks,
                targets,
                win_label: if seat == 0 { 1.0 } else { 0.0 },
                game_id: 7_000_002 + u64::from(seat),
            });
        }

        let tmp_path = std::env::temp_dir().join("legatum_test_roundtrip_v2.lbc");
        write_lbc_shard(&tmp_path, &samples, true).expect("write compressed shard");

        let (hdr, payload) = read_lbc_header_and_payload(&tmp_path);
        let _ = fs::remove_file(&tmp_path);

        assert_eq!(hdr, ShardHeader::new(2, true));

        let n = hdr.num_samples;
        let expected_bytes = n * SPATIAL_LEN * 4
            + n * GLOBAL_LEN * 4
            + n * RESEARCH_ACTIONS
            + n * MAX_CITIES * CITY_ACTIONS
            + n * MAX_RIVALS * DIPLO_ACTIONS
            + n * MAX_UNITS * UNIT_ACTIONS
            + n * 4
            + n * MAX_CITIES * 4
            + n * MAX_RIVALS * 4
            + n * MAX_UNITS * 4
            + n * 4
            + n * 8;
        assert_eq!(payload.len(), expected_bytes);

        // Verify trailing win_label and game_id bytes match exactly.
        let gid_start = payload.len() - n * 8;
        let wl_start = gid_start - n * 4;
        let wl0 = f32::from_le_bytes(payload[wl_start..wl_start + 4].try_into().unwrap());
        let wl1 = f32::from_le_bytes(payload[wl_start + 4..wl_start + 8].try_into().unwrap());
        let g0 = u64::from_le_bytes(payload[gid_start..gid_start + 8].try_into().unwrap());
        let g1 = u64::from_le_bytes(payload[gid_start + 8..gid_start + 16].try_into().unwrap());
        assert_eq!(wl0, 1.0);
        assert_eq!(wl1, 0.0);
        assert_eq!(g0, 7_000_002);
        assert_eq!(g1, 7_000_003);
    }

    #[test]
    fn short_hard_ai_rollout_produces_strictly_legal_targets() {
        let (_finished, samples) = play_one_game(7_000_010, 6, 5, 1);
        assert!(!samples.is_empty());
        for s in &samples {
            assert_eq!(s.game_id, 7_000_010);
            assert!((0.0..=1.0).contains(&s.win_label));
            if s.targets.research >= 0 {
                assert_eq!(s.masks.research[s.targets.research as usize], 1);
            }
            for c in 0..MAX_CITIES {
                if c < s.masks.num_cities {
                    let t = s.targets.economy[c];
                    assert!(t >= 0 && (t as usize) < CITY_ACTIONS);
                    assert_eq!(s.masks.cities[c][t as usize], 1);
                } else {
                    assert_eq!(s.targets.economy[c], -1);
                }
            }
            for r in 0..MAX_RIVALS {
                if r < s.masks.num_rivals {
                    let t = s.targets.diplomacy[r];
                    assert!(t >= 0 && (t as usize) < DIPLO_ACTIONS);
                    assert_eq!(s.masks.diplomacy[r][t as usize], 1);
                } else {
                    assert_eq!(s.targets.diplomacy[r], -1);
                }
            }
            for u in 0..MAX_UNITS {
                if u < s.masks.num_units {
                    let t = s.targets.tactics[u];
                    assert!(t >= 0 && (t as usize) < UNIT_ACTIONS);
                    assert_eq!(s.masks.units[u][t as usize], 1);
                } else {
                    assert_eq!(s.targets.tactics[u], -1);
                }
            }
        }
    }
}
