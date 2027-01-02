//! Portable archive envelope and telemetry, shared by native and browser sessions.
use crate::{
    json,
    session::OrderMap,
    tape::{TAPE_VERSION, Tape, TapeTurn},
};
use legatum_core::{AiDifficulty, Faction, GameState, TeamId, scoring};
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub const SCHEMA_VERSION: u32 = 1;
pub const ENGINE_COMMIT: &str = env!("LEGATUM_ENGINE_COMMIT");
pub const RULES_FINGERPRINT: &str = env!("LEGATUM_RULES_FINGERPRINT");
pub const CHECKPOINT_TURNS: u32 = 5;

pub fn timestamp() -> String {
    #[cfg(target_arch = "wasm32")]
    let nanos = (js_sys::Date::now() * 1_000_000.0) as i128;
    #[cfg(not(target_arch = "wasm32"))]
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as i128;
    OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .expect("current date")
        .format(&Rfc3339)
        .expect("UTC timestamp")
}

pub fn game_id() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        format!(
            "web-{}-{:016x}-{:016x}",
            js_sys::Date::now() as u64,
            (js_sys::Math::random() * u64::MAX as f64) as u64,
            (js_sys::Math::random() * u64::MAX as f64) as u64
        )
    }
    // Native games (tests and the headless tools) are named the way the website's are, the only form the upload
    // server takes (infra/games `GAME_ID_RE`).
    #[cfg(not(target_arch = "wasm32"))]
    {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        // Unique without a random source too: the time, this process and a counter, mixed.
        let fallback = |salt: u64| {
            use std::hash::{BuildHasher, Hasher};
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u128(since.as_nanos());
            h.write_u32(std::process::id());
            h.write_u64(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
            h.write_u64(salt);
            h.finish()
        };
        let random = |salt| getrandom::u64().unwrap_or_else(|_| fallback(salt));
        format!(
            "web-{}-{:016x}-{:016x}",
            since.as_millis(),
            random(1),
            random(2)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    HumanLocal,
    HumanHotseat, // Historical archive source (2026-11-23); keep old recordings readable.
    Lan,
    Sim,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    pub player: u8,
    pub name: String,
    pub faction: Faction,
    pub team: u8,
    pub difficulty: AiDifficulty,
    pub human: bool,
    pub final_vp: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub schema_version: u32,
    pub game_id: String,
    pub created_at: String,
    pub finished_at: Option<String>,
    pub source: Source,
    /// Removed 2026-10-21 (Standard is the only speed): accepted and dropped so archives written
    /// before then still load.
    #[serde(default, skip_serializing)]
    pub speed: Option<String>,
    pub map: Map,
    pub seed: String,
    pub seats: Vec<Seat>,
    pub winner: Option<u8>,
    pub outcome: String,
    pub turn_count: u32,
    pub engine_commit: String,
    pub rules_fingerprint: String,
    /// The recording starts with the first turn captured by this engine.
    pub first_turn: u32,
    pub complete_history: bool,
    pub parent_game_id: Option<String>,
    /// `training` for a game with a Training-mode AI seat (searched battles): it is training
    /// data, kept out of the coach's "Normal in his seat" and verdict tables. Omitted otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    pub generator: String,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerTelemetry {
    pub player: u8,
    pub vp: u32,
    pub cities: u32,
    pub population: i32,
    /// Science actually produced in the resolved turn (zero in the initial snapshot).
    pub science: i32,
    pub science_stored: i32,
    pub gold: i32,
    pub army_strength: i32,
    pub techs: u32,
    /// Living players on foreign teams currently at War with this player.
    pub wars: Vec<u8>,
    /// Living players on foreign teams at Peace or allied with this player.
    pub peace: Vec<u8>,
    pub alive: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnTelemetry {
    pub turn: u32,
    pub players: Vec<PlayerTelemetry>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recording {
    pub metadata: Metadata,
    #[serde(with = "tape_json")]
    pub tape: Tape,
    /// Opaque JSON for a partial recording's start, absent for complete games.
    pub initial_state: Option<String>,
    pub telemetry: Vec<TurnTelemetry>,
    /// Wall-clock play time is client telemetry and never participates in replay hashes.
    #[serde(default)]
    pub turn_times: Vec<TurnPlayTime>,
    /// Online: the turns a Normal AI played a human seat whose player was away. Those orders are
    /// AI play, though the seat is `human` in the metadata. Empty turns are left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stand_ins: Vec<StandInTurn>,
    /// How smoothly the browser ran each turn (client telemetry, never in replay hashes): read by the perf supervisor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frame_times: Vec<TurnFrameTime>,
    /// Online: compact per-turn planning telemetry submitted by human guest seats alongside Ready.
    /// Absent in solo games and older saves; never participates in replay hashes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guest_workloads: Vec<GuestTurnWorkload>,
}

/// The seats (player ids) a Normal AI played on one turn (`Recording::stand_ins`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandInTurn {
    pub turn: u32,
    pub seats: Vec<u8>,
}

/// One turn's rendering and input timing in the browser, summed over the time the tab was visible.
/// Durations are whole milliseconds unless the name says tenths (`_ms10`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnFrameTime {
    pub turn: u32,
    /// Animation frames seen, their median and 95th-percentile gap (tenths of ms), the worst gap, and gaps over 50 ms.
    pub frames: u32,
    pub frame_p50_ms10: u32,
    pub frame_p95_ms10: u32,
    pub frame_max_ms: u32,
    pub slow_frames: u32,
    /// Pointer moves, presses and keys: time from the event to the next frame (95th percentile and worst), and how many.
    pub inputs: u32,
    pub input_p95_ms: u32,
    pub input_max_ms: u32,
    /// Main-thread tasks over 50 ms: how many, and their summed length.
    pub long_tasks: u32,
    pub long_task_ms: u32,
    /// What filled those long tasks, where the app can name it: map drawing, painting terrain chunks, and engine
    /// calls (with their JSON). The rest (interface rendering, layout, garbage collection) is `long_task_ms` less these.
    #[serde(default)]
    pub long_draw_ms: u32,
    #[serde(default)]
    pub long_terrain_ms: u32,
    #[serde(default)]
    pub long_engine_ms: u32,
    /// Map canvas draws: how many, mean (tenths of ms) and worst.
    pub map_draws: u32,
    pub map_draw_mean_ms10: u32,
    pub map_draw_max_ms: u32,
    /// What was on the map at the end of the turn: units and cities in the viewer's view, and the zoom (x100).
    pub units: u32,
    pub cities: u32,
    pub zoom100: u32,
    /// The map canvas's size in device pixels, in tenths of a megapixel (what a frame has to fill). Nothing that
    /// tells players or devices apart is recorded: no browser, window size or screen.
    pub canvas_mp10: u32,
}

impl TurnFrameTime {
    fn valid(&self) -> bool {
        self.frame_p50_ms10 <= self.frame_p95_ms10
            && self.long_draw_ms as u64 + self.long_terrain_ms as u64 + self.long_engine_ms as u64
                <= self.long_task_ms as u64 + 3
            && self.canvas_mp10 <= 2_000
            && self.frames <= 10_000_000
    }
}

/// The last era in a turn play time's 1-based `era` (`eras::era_of`): Future.
const LAST_ERA_1_BASED: u8 = legatum_core::eras::ERA_COUNT as u8;
/// Upper bound on any single `TurnWorkload` or `TurnDecisions` counter (matches `tools/games/analyse_games.py`).
pub const MAX_WORKLOAD_COUNT: u32 = 1_000_000;
/// Upper bound on `active_seconds` or `empire_seconds` for a single turn (24 hours).
pub const MAX_TURN_ACTIVE_SECONDS: u32 = 86_400;

/// Order changes by the kind of decision, from `DECISION_KIND` in `app/src/turnWorkload.ts`. One change
/// counts once for each kind it touches, so ordering a group is one decision.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnDecisions {
    pub builds: u32,
    pub purchases: u32,
    /// Moves and every other unit order that is not an attack.
    pub units: u32,
    pub attacks: u32,
    pub research: u32,
    pub diplomacy: u32,
    pub missions: u32,
    /// Provinces. Until 2027-01-01, Campaigns too.
    pub strategy: u32,
}

impl TurnDecisions {
    pub fn valid(&self) -> bool {
        [
            self.builds,
            self.purchases,
            self.units,
            self.attacks,
            self.research,
            self.diplomacy,
            self.missions,
            self.strategy,
        ]
        .into_iter()
        .all(|n| n <= MAX_WORKLOAD_COUNT)
    }
}

/// Counts from a single human planning a turn: a solo player, or any human seat (host or guest) in an
/// online game. No event stream or user-supplied strings. Absent on old recordings and when the client
/// cannot attribute the turn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnWorkload {
    /// A load or Continue can miss earlier inputs on the same turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
    pub cities: u32,
    pub units: u32,
    pub clicks: u32,
    pub taps: u32,
    pub key_presses: u32,
    pub city_inputs: u32,
    pub unit_inputs: u32,
    pub map_inputs: u32,
    pub report_inputs: u32,
    pub city_opens: u32,
    pub order_edits: u32,
    pub production_edits: u32,
    pub purchase_edits: u32,
    pub unit_edits: u32,
    pub skips: u32,
    pub cancellations: u32,
    pub invalid_edits: u32,
    pub end_turn_prompts: u32,
    pub automated_orders: u32,
    /// Absent before 2026-12-31.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decisions: Option<TurnDecisions>,
    /// Seconds in the Empire view (#4798). Nothing fills it until that view ships.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empire_seconds: Option<u32>,
}

impl TurnWorkload {
    pub fn valid(&self) -> bool {
        [
            self.cities,
            self.units,
            self.clicks,
            self.taps,
            self.key_presses,
            self.city_inputs,
            self.unit_inputs,
            self.map_inputs,
            self.report_inputs,
            self.city_opens,
            self.order_edits,
            self.production_edits,
            self.purchase_edits,
            self.unit_edits,
            self.skips,
            self.cancellations,
            self.invalid_edits,
            self.end_turn_prompts,
            self.automated_orders,
        ]
        .into_iter()
        .all(|n| n <= MAX_WORKLOAD_COUNT)
            && self.decisions.as_ref().is_none_or(TurnDecisions::valid)
            && self
                .empire_seconds
                .is_none_or(|s| s <= MAX_TURN_ACTIVE_SECONDS)
    }
}

/// One online guest seat's planning counts for a resolved turn (`Recording::guest_workloads`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuestTurnWorkload {
    pub turn: u32,
    /// Player id (`Seat::player`) of the human guest seat that submitted these counts.
    pub player: u8,
    pub active_seconds: u32,
    pub era: u8,
    pub workload: TurnWorkload,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnPlayTime {
    pub turn: u32,
    pub ended_at: String,
    pub active_seconds: u32,
    pub era: u8,
    /// A fresh id is generated when the app opens; it groups resumed play sessions.
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workload: Option<TurnWorkload>,
}

impl TurnPlayTime {
    /// A row as the browser hands it over. A broken optional counter must not lose the turn's clock.
    pub fn from_client(
        turn: u32,
        ended_at: &str,
        active_seconds: u32,
        era: u8,
        session_id: &str,
        workload_json: Option<&str>,
    ) -> Self {
        Self {
            turn,
            ended_at: ended_at.to_owned(),
            active_seconds,
            era,
            session_id: session_id.to_owned(),
            workload: workload_json.and_then(|json| serde_json::from_str(json).ok()),
        }
    }
}

mod tape_json {
    use super::*;

    /// Saves from before allies fought together record `CallToArms` orders, saves from before
    /// Mercenary Companies record `PayTribute`, and saves from while they existed record
    /// `HireCompany` (retired 2026-11-26): orders that no longer exist.
    /// Their archive is from other rules and is dropped on load (`compatible`),
    /// but it has to parse first: forget the retired orders.
    fn drop_retired_orders(tape: &mut serde_json::Value) {
        let turns = tape
            .get_mut("turns")
            .and_then(serde_json::Value::as_array_mut);
        for turn in turns.into_iter().flatten() {
            let orders = turn
                .get_mut("orders")
                .and_then(serde_json::Value::as_object_mut);
            for list in orders.into_iter().flat_map(|o| o.values_mut()) {
                if let Some(list) = list.as_array_mut() {
                    list.retain(|o| {
                        let kind = o.get("type").and_then(serde_json::Value::as_str);
                        let retired_item = |item: &serde_json::Value| {
                            item.get("kind").and_then(serde_json::Value::as_str) == Some("Building")
                                && item
                                    .get("building")
                                    .and_then(serde_json::Value::as_str)
                                    .is_some_and(|name| matches!(name, "AidStation" | "Reactor"))
                        };
                        !matches!(kind, Some("CallToArms" | "PayTribute" | "HireCompany"))
                            && !o.get("item").is_some_and(retired_item)
                    });
                    for order in list {
                        if let Some(queue) = order
                            .get_mut("queue")
                            .and_then(serde_json::Value::as_array_mut)
                        {
                            queue.retain(|item| {
                                !(item.get("kind").and_then(serde_json::Value::as_str)
                                    == Some("Building")
                                    && item
                                        .get("building")
                                        .and_then(serde_json::Value::as_str)
                                        .is_some_and(|name| {
                                            matches!(name, "AidStation" | "Reactor")
                                        }))
                            });
                        }
                    }
                }
            }
        }
    }
    pub fn serialize<S: serde::Serializer>(tape: &Tape, serializer: S) -> Result<S::Ok, S::Error> {
        let value: serde_json::Value =
            serde_json::from_str(&tape.to_json()).map_err(serde::ser::Error::custom)?;
        value.serialize(serializer)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Tape, D::Error> {
        let mut value = serde_json::Value::deserialize(deserializer)?;
        drop_retired_orders(&mut value);
        Tape::from_json(&value.to_string()).map_err(serde::de::Error::custom)
    }
}

fn is_elimination_win(state: &GameState, winner: TeamId) -> bool {
    let teams = state.teams();
    if teams.len() <= 1 {
        return false;
    }
    let mut living_rivals = teams
        .into_iter()
        .filter(|&team| team != winner && state.players.iter().any(|p| p.team == team && p.alive))
        .peekable();

    // Match core's last-team and last-capital victories, which share one archive outcome.
    living_rivals.peek().is_none()
        || (scoring::holds_own_capital(state, winner)
            && living_rivals.all(|team| !scoring::holds_own_capital(state, team)))
}

impl Recording {
    pub fn new(state: &GameState) -> Self {
        let humans = state.players.iter().filter(|p| p.is_human).count();
        let complete = state.turn == 1
            && legatum_core::try_new_game(&state.setup)
                .is_ok_and(|initial| state.hash() == initial.hash());
        let mut this = Self {
            metadata: Metadata {
                schema_version: SCHEMA_VERSION,
                game_id: game_id(),
                created_at: timestamp(),
                finished_at: None,
                source: match humans {
                    0 => Source::Sim,
                    1 => Source::HumanLocal,
                    _ => Source::Lan,
                },
                speed: None,
                map: Map {
                    generator: "legatum-hex".into(),
                    width: state.setup.width,
                    height: state.setup.height,
                },
                seed: state.setup.seed.to_string(),
                seats: vec![],
                winner: None,
                outcome: "in-progress".into(),
                turn_count: 0,
                engine_commit: ENGINE_COMMIT.into(),
                rules_fingerprint: RULES_FINGERPRINT.into(),
                first_turn: state.turn,
                complete_history: complete,
                parent_game_id: None,
                mode: {
                    let normal_ai = |p: &&legatum_core::PlayerSetup| {
                        !p.is_human && p.difficulty == legatum_core::AiDifficulty::Normal
                    };
                    let seats = || state.setup.players.iter().filter(normal_ai);
                    if seats().any(|p| p.search) {
                        Some("training".to_string())
                    } else {
                        None
                    }
                },
            },
            tape: Tape {
                version: TAPE_VERSION,
                setup: state.setup.clone(),
                initial_hash: state.hash(),
                turns: vec![],
            },
            initial_state: (!complete).then(|| json::state_to_json(state)),
            telemetry: vec![],
            turn_times: vec![],
            stand_ins: vec![],
            frame_times: vec![],
            guest_workloads: vec![],
        };
        this.update_metadata(state);
        this.telemetry
            .push(snapshot(state.turn.saturating_sub(1), state));
        this
    }

    pub fn observe(&mut self, turn: u32, orders: &OrderMap, state: &GameState) {
        self.observe_with_hash(turn, orders, state, state.hash());
    }

    pub fn observe_with_hash(
        &mut self,
        turn: u32,
        orders: &OrderMap,
        state: &GameState,
        hash: u64,
    ) {
        if state.continued_after_victory {
            return;
        }
        self.tape.turns.push(TapeTurn {
            turn,
            orders: orders.clone(),
            hash: hash.to_string(),
        });
        self.telemetry.push(snapshot(turn, state));
        self.update_metadata(state);
    }

    /// Marks `turn` (just observed) as played by a stand-in for `seats`.
    pub fn record_stand_ins(&mut self, turn: u32, seats: Vec<u8>) {
        if !seats.is_empty() && self.tape.turns.last().is_some_and(|t| t.turn == turn) {
            self.stand_ins.push(StandInTurn { turn, seats });
        }
    }

    pub fn record_turn_time(&mut self, time: TurnPlayTime) -> Result<(), String> {
        OffsetDateTime::parse(&time.ended_at, &Rfc3339).map_err(|_| "invalid turn ended_at")?;
        let end_turn = self
            .metadata
            .first_turn
            .checked_add(self.metadata.turn_count)
            .ok_or("invalid turn play time")?;
        if time.turn < self.metadata.first_turn
            || time.turn >= end_turn
            || time.active_seconds > 86_400
            || !(1..=LAST_ERA_1_BASED).contains(&time.era)
            || time.session_id.is_empty()
            || time.session_id.len() > 128
        {
            return Err("invalid turn play time".into());
        }
        if let Some(existing) = self.turn_times.iter_mut().find(|t| t.turn == time.turn) {
            *existing = time;
        } else {
            self.turn_times.push(time);
            self.turn_times.sort_by_key(|t| t.turn);
        }
        Ok(())
    }

    pub fn record_frame_time(&mut self, time: TurnFrameTime) -> Result<(), String> {
        let end_turn = self
            .metadata
            .first_turn
            .checked_add(self.metadata.turn_count)
            .ok_or("invalid turn frame time")?;
        if time.turn < self.metadata.first_turn || time.turn >= end_turn || !time.valid() {
            return Err("invalid turn frame time".into());
        }
        if let Some(existing) = self.frame_times.iter_mut().find(|t| t.turn == time.turn) {
            *existing = time;
        } else {
            self.frame_times.push(time);
            self.frame_times.sort_by_key(|t| t.turn);
        }
        Ok(())
    }

    pub fn record_guest_workload(&mut self, entry: GuestTurnWorkload) -> Result<(), String> {
        let end_turn = self
            .metadata
            .first_turn
            .checked_add(self.metadata.turn_count)
            .ok_or("invalid guest workload")?;
        if entry.turn < self.metadata.first_turn
            || entry.turn >= end_turn
            || !self
                .metadata
                .seats
                .get(entry.player as usize)
                .is_some_and(|seat| seat.human)
            || entry.active_seconds > MAX_TURN_ACTIVE_SECONDS
            || !(1..=LAST_ERA_1_BASED).contains(&entry.era)
            || !entry.workload.valid()
        {
            return Err("invalid guest workload".into());
        }
        if let Some(existing) = self
            .guest_workloads
            .iter_mut()
            .find(|g| g.turn == entry.turn && g.player == entry.player)
        {
            *existing = entry;
        } else {
            self.guest_workloads.push(entry);
            self.guest_workloads.sort_by_key(|g| (g.turn, g.player));
        }
        Ok(())
    }

    fn update_metadata(&mut self, state: &GameState) {
        self.metadata.turn_count = self.tape.turns.len() as u32;
        self.metadata.winner = state.winner.map(|t| t.0);
        self.metadata.seats = state
            .players
            .iter()
            .map(|p| Seat {
                player: p.id.0,
                name: self
                    .metadata
                    .seats
                    .iter()
                    .find(|seat| seat.player == p.id.0)
                    .map_or_else(|| p.name.clone(), |seat| seat.name.clone()),
                faction: p.faction,
                team: p.team.0,
                difficulty: state
                    .setup
                    .players
                    .get(p.id.0 as usize)
                    .map(|s| s.difficulty)
                    .unwrap_or_default(),
                human: p.is_human,
                final_vp: scoring::vp_total(state, p.id),
            })
            .collect();
        if state.finished {
            self.metadata.finished_at.get_or_insert_with(timestamp);
            self.metadata.outcome = match state.winner {
                None => "draw",
                Some(t) if is_elimination_win(state, t) => "elimination",
                Some(t)
                    if state
                        .vp_holds
                        .get(&t)
                        .is_some_and(|held| *held >= legatum_core::data::VP_HOLD_TURNS) =>
                {
                    "vp"
                }
                Some(_) => "turn-limit",
            }
            .into();
        }
    }

    /// Preserve a distinct history when explicitly loading a file to start another play.
    pub fn fork(&mut self) {
        self.metadata.parent_game_id =
            Some(std::mem::replace(&mut self.metadata.game_id, game_id()));
    }

    pub fn stop(&mut self, outcome: &str) {
        if self.metadata.finished_at.is_none() {
            self.metadata.finished_at = Some(timestamp());
            self.metadata.outcome = outcome.into();
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let m = &self.metadata;
        if m.schema_version != SCHEMA_VERSION {
            return Err("unsupported archive schema version".into());
        }
        if m.game_id.is_empty()
            || m.game_id.len() > 128
            || !m
                .game_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err("invalid archive game id".into());
        }
        OffsetDateTime::parse(&m.created_at, &Rfc3339).map_err(|_| "invalid created_at")?;
        if let Some(at) = &m.finished_at {
            OffsetDateTime::parse(at, &Rfc3339).map_err(|_| "invalid finished_at")?;
        }
        if m.turn_count as usize != self.tape.turns.len()
            || self.telemetry.len() != self.tape.turns.len() + 1
        {
            return Err("archive turn/telemetry counts differ".into());
        }
        if m.seats.is_empty()
            || m.seats.len() > 8
            || m.seats.len() != self.tape.setup.players.len()
            || m.seed != self.tape.setup.seed.to_string()
            || m.map.width != self.tape.setup.width
            || m.map.height != self.tape.setup.height
            || m.complete_history == self.initial_state.is_some()
            || m.first_turn == 0
            || (m.complete_history && m.first_turn != 1)
            || m.first_turn.checked_add(m.turn_count).is_none()
            || !(1..=128).contains(&m.map.width)
            || !(1..=128).contains(&m.map.height)
        {
            return Err("archive setup/metadata differ".into());
        }
        if (m.outcome == "in-progress") != m.finished_at.is_none()
            || ![
                "in-progress",
                "vp",
                "draw",
                "elimination",
                "turn-limit",
                "stalled",
                "panic",
                "abandoned",
            ]
            .contains(&m.outcome.as_str())
        {
            return Err("invalid archive outcome".into());
        }
        for (i, t) in self.tape.turns.iter().enumerate() {
            if t.turn != m.first_turn.checked_add(i as u32).ok_or("turn overflow")? {
                return Err("archive turns are not consecutive".into());
            }
            crate::tape::parse_hash(&t.hash)?;
        }
        let mut previous_stand_in = None;
        for s in &self.stand_ins {
            if s.turn < m.first_turn
                || s.turn >= m.first_turn + m.turn_count
                || previous_stand_in.is_some_and(|turn| turn >= s.turn)
                || s.seats.is_empty()
                || s.seats
                    .iter()
                    .any(|&p| !m.seats.get(p as usize).is_some_and(|seat| seat.human))
            {
                return Err("invalid stand-in turn".into());
            }
            previous_stand_in = Some(s.turn);
        }
        let mut previous_turn = None;
        for time in &self.turn_times {
            OffsetDateTime::parse(&time.ended_at, &Rfc3339).map_err(|_| "invalid turn ended_at")?;
            if time.turn < m.first_turn
                || time.turn >= m.first_turn + m.turn_count
                || time.active_seconds > 86_400
                || !(1..=LAST_ERA_1_BASED).contains(&time.era)
                || time.session_id.is_empty()
                || time.session_id.len() > 128
                || previous_turn.is_some_and(|turn| turn >= time.turn)
            {
                return Err("invalid archive turn play times".into());
            }
            previous_turn = Some(time.turn);
        }
        let mut previous_turn = None;
        for time in &self.frame_times {
            if time.turn < m.first_turn
                || time.turn >= m.first_turn + m.turn_count
                || !time.valid()
                || previous_turn.is_some_and(|turn| turn >= time.turn)
            {
                return Err("invalid archive frame times".into());
            }
            previous_turn = Some(time.turn);
        }
        let mut previous_guest = None;
        for entry in &self.guest_workloads {
            if entry.turn < m.first_turn
                || entry.turn >= m.first_turn + m.turn_count
                || !m
                    .seats
                    .get(entry.player as usize)
                    .is_some_and(|seat| seat.human)
                || entry.active_seconds > MAX_TURN_ACTIVE_SECONDS
                || !(1..=LAST_ERA_1_BASED).contains(&entry.era)
                || !entry.workload.valid()
                || previous_guest.is_some_and(|prev| prev >= (entry.turn, entry.player))
            {
                return Err("invalid archive guest workloads".into());
            }
            previous_guest = Some((entry.turn, entry.player));
        }
        for (i, frame) in self.telemetry.iter().enumerate() {
            if frame.turn != m.first_turn - 1 + i as u32
                || frame.players.len() != m.seats.len()
                || frame
                    .players
                    .iter()
                    .enumerate()
                    .any(|(i, p)| p.player as usize != i)
            {
                return Err("invalid telemetry seats/turns".into());
            }
        }
        for (i, (seat, setup)) in m.seats.iter().zip(&self.tape.setup.players).enumerate() {
            if seat.player as usize != i
                || (m.complete_history
                    && (seat.faction != setup.faction
                        || seat.team != setup.team.0
                        || seat.human != setup.is_human))
                || seat.difficulty != setup.difficulty
            {
                return Err("archive seats/setup differ".into());
            }
            if seat.final_vp != self.telemetry.last().ok_or("missing telemetry")?.players[i].vp {
                return Err("archive VP/telemetry differ".into());
            }
        }
        Ok(())
    }

    pub fn compatible(&self) -> Result<(), String> {
        if self.metadata.rules_fingerprint != RULES_FINGERPRINT {
            return Err(format!(
                "incompatible engine: archive commit {}, rules {}; current commit {}, rules {}",
                self.metadata.engine_commit,
                self.metadata.rules_fingerprint,
                ENGINE_COMMIT,
                RULES_FINGERPRINT
            ));
        }
        Ok(())
    }

    pub fn replay(&self) -> Result<GameState, String> {
        self.validate()?;
        self.compatible()?;
        let mut state = match &self.initial_state {
            Some(s) => json::parse_state(s)?,
            None => self.tape.try_initial_state()?,
        };
        if state.hash() != self.tape.initial_hash {
            return Err("first divergent turn: 0 (initial state)".into());
        }
        for t in &self.tape.turns {
            if state.turn != t.turn || state.finished {
                return Err(format!("invalid replay turn {}", t.turn));
            }
            state = legatum_core::resolve_turn(&state, &t.orders).0;
            if state.hash().to_string() != t.hash {
                return Err(format!("first divergent turn: {}", t.turn));
            }
        }
        Ok(state)
    }
}

/// Where `Recording::anonymized_resuming` stopped: the renamed game's state and hashes after the last
/// recorded turn, so the next call replays only the turns played since.
#[derive(Clone, Debug)]
pub struct AnonymizedResume {
    initial_hash: u64,
    /// The recording's own (typed-name) hash after its last turn then: the check that this is the same game.
    last_original_hash: String,
    hashes: Vec<String>,
    state: GameState,
}

/// The name the lobby gives a seat by default: "Player N" for a human, "AI N" for an AI empire (N = seat + 1).
pub fn default_seat_name(seat: usize, human: bool) -> String {
    format!("{} {}", if human { "Player" } else { "AI" }, seat + 1)
}

impl Recording {
    /// A copy that is safe to upload: every seat carries its default name, so names players typed never
    /// leave the device. Names are part of the state hash, so a renamed copy replays its orders to recompute
    /// every hash. A recording that already uses the default names comes back unchanged, with no replay.
    pub fn anonymized(&self) -> Result<Recording, String> {
        self.anonymized_resuming(&mut None)
    }

    /// `anonymized`, picking up where the last call for the same game stopped. A game uploads its renamed
    /// copy every few turns; without `resume` each upload replays every turn from the start, on the page's
    /// main thread (about a second by turn 220). `resume` is trusted only while this recording still holds
    /// the turn it stopped at, with the same hash; anything else replays from the start.
    pub fn anonymized_resuming(
        &self,
        resume: &mut Option<AnonymizedResume>,
    ) -> Result<Recording, String> {
        let mut out = self.clone();
        let mut typed: Vec<String> = Vec::new();
        let mut rename = |name: &mut String, seat: usize, human: bool| {
            let default = default_seat_name(seat, human);
            if *name != default {
                typed.push(std::mem::replace(name, default));
            }
        };
        for (i, p) in out.tape.setup.players.iter_mut().enumerate() {
            rename(&mut p.name, i, p.is_human);
        }
        for seat in &mut out.metadata.seats {
            rename(&mut seat.name, seat.player as usize, seat.human);
        }
        let mut state = match &self.initial_state {
            Some(s) => {
                let mut state = json::parse_state(s)?;
                for (i, p) in state.setup.players.iter_mut().enumerate() {
                    rename(&mut p.name, i, p.is_human);
                }
                for p in &mut state.players {
                    rename(&mut p.name, p.id.0 as usize, p.is_human);
                }
                state
            }
            None => out.tape.try_initial_state()?,
        };
        if typed.is_empty() {
            return Ok(out);
        }
        if out.initial_state.is_some() {
            out.initial_state = Some(json::state_to_json(&state));
        }
        out.tape.initial_hash = state.hash();
        // The original hash after turn n names the whole game up to there (typed names included), so a
        // resume point that matches it holds exactly the renamed state this replay would reach.
        let kept = resume.take().filter(|r| {
            r.initial_hash == self.tape.initial_hash
                && r.hashes.len() <= self.tape.turns.len()
                && r.hashes
                    .len()
                    .checked_sub(1)
                    .is_none_or(|last| self.tape.turns[last].hash == r.last_original_hash)
        });
        let mut done = 0;
        if let Some(r) = kept {
            done = r.hashes.len();
            for (t, hash) in out.tape.turns.iter_mut().zip(r.hashes) {
                t.hash = hash;
            }
            if done > 0 {
                state = r.state;
            }
        }
        for t in &mut out.tape.turns[done..] {
            state = legatum_core::resolve_turn(&state, &t.orders).0;
            t.hash = state.hash().to_string();
        }
        *resume = Some(AnonymizedResume {
            initial_hash: self.tape.initial_hash,
            last_original_hash: self
                .tape
                .turns
                .last()
                .map(|t| t.hash.clone())
                .unwrap_or_default(),
            hashes: out.tape.turns.iter().map(|t| t.hash.clone()).collect(),
            state,
        });
        // A partial recording's start state can quote a name elsewhere (a notice, a log line): never upload that.
        let text = serde_json::to_string(&out).map_err(|e| e.to_string())?;
        if typed
            .iter()
            .filter(|n| !n.trim().is_empty())
            .any(|n| text.contains(&serde_json::to_string(n.as_str()).unwrap_or_default()))
        {
            return Err("a typed player name is still in the recording".into());
        }
        Ok(out)
    }
}

pub fn snapshot(turn: u32, state: &GameState) -> TurnTelemetry {
    TurnTelemetry {
        turn,
        players: state
            .players
            .iter()
            .map(|p| PlayerTelemetry {
                player: p.id.0,
                vp: scoring::vp_total(state, p.id),
                cities: legatum_core::limited_wars::owned_cities(state, p.id).count() as u32,
                population: legatum_core::limited_wars::owned_cities(state, p.id)
                    .fold(0i32, |acc, c| acc.saturating_add(c.population)),
                science: p.science_history.last().copied().unwrap_or(0),
                science_stored: p.science_stored,
                gold: p.gold,
                army_strength: scoring::army_strength(state, p.id),
                techs: legatum_core::eras::known_count(state.setup.rule_experiments, &p.techs)
                    as u32,
                alive: p.alive,
                wars: state
                    .players
                    .iter()
                    .filter(|q| p.alive && q.alive && state.at_war(p.id, q.id))
                    .map(|q| q.id.0)
                    .collect(),
                peace: state
                    .players
                    .iter()
                    .filter(|q| p.alive && q.alive && q.team != p.team && !state.at_war(p.id, q.id))
                    .map(|q| q.id.0)
                    .collect(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{BrainKind, Session};
    use legatum_core::{GameSetup, Order, PlayerId, TeamId, diplomacy::TreatyKind};

    #[test]
    fn vp_outcome_needs_a_completed_hold_not_just_the_target() {
        let mut state = legatum_core::new_game(&GameSetup::all_ai(7));
        state.finished = true;
        state.winner = Some(TeamId(0));
        let needed = legatum_core::data::VP_HOLD_TURNS;
        let mut recording = Recording::new(&state);
        recording.update_metadata(&state);
        assert_eq!(recording.metadata.outcome, "turn-limit");
        state.vp_holds.insert(TeamId(0), needed - 1);
        recording.update_metadata(&state);
        assert_eq!(recording.metadata.outcome, "turn-limit");
        state.vp_holds.insert(TeamId(0), needed);
        recording.update_metadata(&state);
        assert_eq!(recording.metadata.outcome, "vp");
    }

    #[test]
    fn capturing_the_last_rival_capital_records_elimination_while_the_rival_still_lives() {
        use legatum_core::{
            Hex, Terrain, UnitKind,
            game::{blank_game, spawn_unit},
            rules::{battle::capture_city, cities::found_city},
            state::Map,
        };

        let mut setup = GameSetup::standard(7, [Faction::Sparta, Faction::Egypt]);
        setup.players.truncate(2);
        setup.players[1].team = TeamId(1);
        setup.width = 16;
        setup.height = 10;
        let mut state = blank_game(
            &setup,
            Map::new(setup.width, setup.height, Terrain::Grassland),
        );
        let mut events = Vec::new();
        let mut found = |owner, col| {
            let settler = spawn_unit(
                &mut state,
                owner,
                UnitKind::Settler,
                Hex::from_offset(col, 5),
            );
            found_city(&mut state, settler, &mut events).unwrap()
        };
        found(PlayerId(0), 2);
        let capital = found(PlayerId(1), 7);
        let other_city = found(PlayerId(1), 12);

        capture_city(&mut state, capital, PlayerId(0), &mut events);
        // Kept in a Peace.
        state.cities.get_mut(&capital).unwrap().occupied_from = None;
        state.fought.insert(TeamId(0));
        scoring::refresh(&mut state);

        assert!(state.finished);
        assert_eq!(state.winner, Some(TeamId(0)));
        assert!(state.player(PlayerId(1)).alive);
        assert_eq!(state.cities[&other_city].owner, PlayerId(1));
        assert_eq!(Recording::new(&state).metadata.outcome, "elimination");
    }

    #[test]
    fn a_single_team_at_the_turn_limit_records_a_turn_limit_win() {
        let mut setup = GameSetup::standard(7, [Faction::Sparta, Faction::Egypt]);
        setup.players.truncate(2);
        setup.turn_limit = Some(1);
        let mut state = legatum_core::new_game(&setup);
        state.fought.insert(TeamId(0));
        scoring::refresh(&mut state);

        assert!(state.finished);
        assert_eq!(state.winner, Some(TeamId(0)));
        assert_eq!(Recording::new(&state).metadata.outcome, "turn-limit");
    }

    /// A saved archive's tape may hold `HireCompany` (Mercenary Companies, retired 2026-11-26):
    /// it is dropped on load, as `PayTribute` was.
    #[test]
    fn a_saved_hire_company_order_is_dropped_when_the_archive_loads() {
        let setup = GameSetup::standard(42, [Faction::India, Faction::Byzantium]);
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        session.step(&OrderMap::new());
        let tape = &session.history.as_ref().unwrap().tape;
        let mut value: serde_json::Value = serde_json::from_str(&tape.to_json()).unwrap();
        value["turns"][0]["orders"]["0"] = serde_json::json!([
            { "type": "HireCompany", "city": 1, "unit": "Spearman", "seller": 1 },
            { "type": "PayTribute", "to": 1, "amount": 5 },
            { "type": "SleepUnit", "unit": 3 }
        ]);
        let loaded = tape_json::deserialize(value).unwrap();
        assert_eq!(
            loaded.turns[0].orders[&PlayerId(0)],
            vec![Order::SleepUnit {
                unit: legatum_core::UnitId(3),
                until_healed: false
            }]
        );
    }

    #[test]
    fn turn_play_time_survives_archive_load_and_legacy_archive_defaults_empty() {
        let setup = GameSetup::standard(42, [Faction::India, Faction::Byzantium]);
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        session.step(&OrderMap::new());
        let before = session.state.hash();
        let history = session.history.as_mut().unwrap();
        history
            .record_turn_time(TurnPlayTime {
                turn: 1,
                ended_at: "2026-10-18T12:00:00Z".into(),
                active_seconds: 74,
                era: 1,
                session_id: "playtest-a".into(),
                workload: Some(TurnWorkload {
                    partial: true,
                    clicks: 4,
                    production_edits: 2,
                    decisions: Some(TurnDecisions {
                        attacks: 3,
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            })
            .unwrap();
        let saved = session.save_json();
        let loaded = Session::from_save_json(&saved, |_| BrainKind::Scripted).unwrap();
        assert_eq!(
            loaded.history.as_ref().unwrap().turn_times,
            vec![TurnPlayTime {
                turn: 1,
                ended_at: "2026-10-18T12:00:00Z".into(),
                active_seconds: 74,
                era: 1,
                session_id: "playtest-a".into(),
                workload: Some(TurnWorkload {
                    partial: true,
                    clicks: 4,
                    production_edits: 2,
                    decisions: Some(TurnDecisions {
                        attacks: 3,
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            }]
        );

        let mut old_save: serde_json::Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(loaded.state.hash(), before);
        let row = &mut old_save["archive"]["turn_times"][0];
        assert!(row["workload"].get("empire_seconds").is_none());
        // Records from before decisions were counted.
        row["workload"].as_object_mut().unwrap().remove("decisions");
        let older: TurnPlayTime = serde_json::from_value(row.clone()).unwrap();
        assert_eq!(older.workload.unwrap().decisions, None);
        row["workload"]["clicks"] = serde_json::json!(-1);
        assert!(serde_json::from_value::<TurnPlayTime>(row.clone()).is_err());
        row.as_object_mut().unwrap().remove("workload");
        let legacy =
            Session::from_save_json(&old_save.to_string(), |_| BrainKind::Scripted).unwrap();
        assert!(
            legacy.history.as_ref().unwrap().turn_times[0]
                .workload
                .is_none()
        );
        assert!(!legacy.save_json().contains("\"workload\""));
        old_save["archive"]
            .as_object_mut()
            .unwrap()
            .remove("turn_times");
        let old = Session::from_save_json(&old_save.to_string(), |_| BrainKind::Scripted).unwrap();
        assert!(old.history.as_ref().unwrap().turn_times.is_empty());
    }

    #[test]
    fn turn_play_time_accepts_every_era_through_the_last() {
        let setup = GameSetup::standard(42, [Faction::India, Faction::Byzantium]);
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        session.step(&OrderMap::new());
        let history = session.history.as_mut().unwrap();
        let time = |era| TurnPlayTime {
            turn: 1,
            ended_at: "2026-10-18T12:00:00Z".into(),
            active_seconds: 74,
            era,
            session_id: "playtest-a".into(),
            workload: None,
        };
        let last = LAST_ERA_1_BASED;
        assert!(history.record_turn_time(time(0)).is_err());
        assert!(history.record_turn_time(time(last + 1)).is_err());
        for era in 1..=last {
            history.record_turn_time(time(era)).unwrap();
        }
        let saved = session.save_json();
        let loaded = Session::from_save_json(&saved, |_| BrainKind::Scripted).unwrap();
        assert_eq!(
            loaded.history.as_ref().unwrap().turn_times,
            vec![time(last)]
        );
    }

    #[test]
    fn frame_times_survive_load_and_bad_ones_are_refused() {
        let setup = GameSetup::standard(42, [Faction::India, Faction::Byzantium]);
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        session.step(&OrderMap::new());
        let history = session.history.as_mut().unwrap();
        let time = TurnFrameTime {
            turn: 1,
            frames: 3600,
            frame_p50_ms10: 167,
            frame_p95_ms10: 334,
            frame_max_ms: 120,
            slow_frames: 4,
            inputs: 900,
            input_p95_ms: 40,
            input_max_ms: 130,
            long_tasks: 2,
            long_task_ms: 140,
            long_draw_ms: 20,
            long_terrain_ms: 60,
            long_engine_ms: 30,
            map_draws: 700,
            map_draw_mean_ms10: 52,
            map_draw_max_ms: 31,
            units: 40,
            cities: 12,
            zoom100: 200,
            canvas_mp10: 52,
        };
        history.record_frame_time(time.clone()).unwrap();
        assert!(
            history
                .record_frame_time(TurnFrameTime {
                    frame_p50_ms10: 400,
                    ..time.clone()
                })
                .is_err()
        );
        assert!(
            history
                .record_frame_time(TurnFrameTime {
                    turn: 9,
                    ..time.clone()
                })
                .is_err()
        );
        let saved = session.save_json();
        let loaded = Session::from_save_json(&saved, |_| BrainKind::Scripted).unwrap();
        assert_eq!(loaded.history.as_ref().unwrap().frame_times, vec![time]);
        // An archive from before frame times has none, and an archive without them writes no key.
        let mut old_save: serde_json::Value = serde_json::from_str(&saved).unwrap();
        old_save["archive"]
            .as_object_mut()
            .unwrap()
            .remove("frame_times");
        let old = Session::from_save_json(&old_save.to_string(), |_| BrainKind::Scripted).unwrap();
        assert!(old.history.as_ref().unwrap().frame_times.is_empty());
        assert!(!old.save_json().contains("frame_times"));
    }

    #[test]
    fn guest_workloads_round_trip_validate_bounds_and_default_empty_on_old_saves() {
        let mut setup = GameSetup::standard(42, [Faction::India, Faction::Byzantium]);
        setup.players.truncate(3);
        setup.players[0].is_human = true;
        setup.players[1].is_human = true;
        setup.players[2].is_human = false;
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        session.step(&OrderMap::new());
        let before = session.state.hash();

        // Solo/empty guest_workloads is omitted when serialized.
        assert!(!session.save_json().contains("guest_workloads"));

        let history = session.history.as_mut().unwrap();

        let valid_entry = |clicks: u32| GuestTurnWorkload {
            turn: 1,
            player: 1,
            active_seconds: 37,
            era: 1,
            workload: TurnWorkload {
                cities: 1,
                units: 2,
                clicks,
                order_edits: 3,
                decisions: Some(TurnDecisions {
                    units: 2,
                    builds: 1,
                    ..Default::default()
                }),
                ..Default::default()
            },
        };

        // Initial record, then upsert on the same (turn, player) overwrites cleanly.
        history.record_guest_workload(valid_entry(5)).unwrap();
        history.record_guest_workload(valid_entry(9)).unwrap();
        assert_eq!(history.guest_workloads, vec![valid_entry(9)]);

        // Bounds and seat checks reject bad entries.
        assert!(
            history
                .record_guest_workload(GuestTurnWorkload {
                    player: 2, // AI seat
                    ..valid_entry(1)
                })
                .is_err()
        );
        assert!(
            history
                .record_guest_workload(GuestTurnWorkload {
                    turn: 2, // out of range
                    ..valid_entry(1)
                })
                .is_err()
        );
        assert!(
            history
                .record_guest_workload(GuestTurnWorkload {
                    active_seconds: MAX_TURN_ACTIVE_SECONDS + 1,
                    ..valid_entry(1)
                })
                .is_err()
        );
        assert!(
            history
                .record_guest_workload(GuestTurnWorkload {
                    era: 0,
                    ..valid_entry(1)
                })
                .is_err()
        );
        assert!(
            history
                .record_guest_workload(GuestTurnWorkload {
                    era: LAST_ERA_1_BASED + 1,
                    ..valid_entry(1)
                })
                .is_err()
        );
        assert!(
            history
                .record_guest_workload(GuestTurnWorkload {
                    workload: TurnWorkload {
                        clicks: MAX_WORKLOAD_COUNT + 1,
                        ..Default::default()
                    },
                    ..valid_entry(1)
                })
                .is_err()
        );
        assert!(
            history
                .record_guest_workload(GuestTurnWorkload {
                    workload: TurnWorkload {
                        decisions: Some(TurnDecisions {
                            attacks: MAX_WORKLOAD_COUNT + 1,
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    ..valid_entry(1)
                })
                .is_err()
        );
        assert!(
            history
                .record_guest_workload(GuestTurnWorkload {
                    workload: TurnWorkload {
                        empire_seconds: Some(MAX_TURN_ACTIVE_SECONDS + 1),
                        ..Default::default()
                    },
                    ..valid_entry(1)
                })
                .is_err()
        );

        let saved = session.save_json();
        let loaded = Session::from_save_json(&saved, |_| BrainKind::Scripted).unwrap();
        assert_eq!(loaded.state.hash(), before);
        assert_eq!(
            loaded.history.as_ref().unwrap().guest_workloads,
            vec![valid_entry(9)]
        );
        loaded.history.as_ref().unwrap().replay().unwrap();

        // Older saves without `guest_workloads` load cleanly and omit the field on re-save.
        let mut old_save: serde_json::Value = serde_json::from_str(&saved).unwrap();
        old_save["archive"]
            .as_object_mut()
            .unwrap()
            .remove("guest_workloads");
        let old = Session::from_save_json(&old_save.to_string(), |_| BrainKind::Scripted).unwrap();
        assert!(old.history.as_ref().unwrap().guest_workloads.is_empty());
        assert!(!old.save_json().contains("guest_workloads"));
    }

    #[test]
    fn archive_tracks_peace_and_war_and_replays_after_load() {
        let mut setup = GameSetup::standard(42, [Faction::India, Faction::Byzantium]);
        setup.players.truncate(3);
        setup.players[2].is_human = true;
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        let check = |session: &Session, war: bool| {
            let history = session.history.as_ref().unwrap();
            assert_eq!(history.tape.version, TAPE_VERSION);
            let players = &history.telemetry.last().unwrap().players;
            for player in &players[..2] {
                assert_eq!(player.wars, if war { vec![2] } else { vec![] });
                assert_eq!(player.peace, if war { vec![] } else { vec![2] });
            }
            assert_eq!(players[2].wars, if war { vec![0, 1] } else { vec![] });
            assert_eq!(players[2].peace, if war { vec![] } else { vec![0, 1] });
            assert_eq!(history.replay().unwrap(), session.state);
            let loaded =
                Session::from_save_json(&session.save_json(), |_| BrainKind::Scripted).unwrap();
            assert_eq!(loaded.history, session.history);
            assert_eq!(loaded.state, session.state);
        };
        check(&session, false);
        let turns = [
            (
                0,
                Order::DeclareWar {
                    against: TeamId(1),
                    breach: false,
                },
            ),
            (
                0,
                Order::ProposeTreaty {
                    to: TeamId(1),
                    kind: TreatyKind::Peace,
                    gold: 0,
                    gold_per_turn: 0,
                    food_per_turn: 0,
                    resources: Vec::new(),
                },
            ),
            (
                2,
                Order::RespondToProposal {
                    proposal: legatum_core::diplomacy::ProposalId(1),
                    accept: true,
                    explanation: None,
                },
            ),
        ];
        for (i, (player, order)) in turns.into_iter().enumerate() {
            session.step(&OrderMap::from([(PlayerId(player), vec![order])]));
            check(&session, i < 2);
        }
        assert_eq!(
            session.state.diplomacy.as_ref().unwrap().relations[0].state,
            legatum_core::diplomacy::RelationState::Peace
        );
    }

    #[test]
    fn anonymized_recording_drops_typed_names_and_still_replays() {
        let mut setup = GameSetup::standard(42, [Faction::India, Faction::Byzantium]);
        setup.players.truncate(3);
        setup.players[0].name = "Dana Smith".into();
        setup.players[1].is_human = false;
        setup.players[2].is_human = true;
        setup.players[2].name = "Alex".into();
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        for _ in 0..4 {
            session.step(&OrderMap::new());
        }
        let history = session.history.as_ref().unwrap();
        let public = history.anonymized().unwrap();
        let text = serde_json::to_string(&public).unwrap();
        assert!(!text.contains("Dana Smith") && !text.contains("\"Alex\""));
        let names: Vec<_> = public
            .metadata
            .seats
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, ["Player 1", "AI 2", "Player 3"]);
        // Same game, same orders: the replay ends in the original state except for the names.
        let mut expected = public.replay().unwrap();
        for (p, original) in expected.players.iter_mut().zip(&session.state.players) {
            p.name = original.name.clone();
        }
        expected.setup.players = session.state.setup.players.clone();
        assert_eq!(expected, session.state);
        // Default names need no replay and change nothing.
        assert_eq!(public.anonymized().unwrap(), public);
    }

    #[test]
    fn anonymized_resuming_matches_a_full_replay_and_survives_a_changed_game() {
        let mut setup = GameSetup::standard(42, [Faction::India, Faction::Byzantium]);
        setup.players.truncate(3);
        setup.players[0].name = "Dana Smith".into();
        setup.players[1].is_human = false;
        setup.players[2].is_human = true;
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        let mut resume = None;
        // An upload every two turns, as the page does every five: each equals the from-scratch copy.
        for round in 0..4 {
            for _ in 0..2 {
                session.step(&OrderMap::new());
            }
            let history = session.history.as_ref().unwrap();
            let resumed = history.anonymized_resuming(&mut resume).unwrap();
            assert_eq!(resumed, history.anonymized().unwrap(), "round {round}");
            assert_eq!(resume.as_ref().unwrap().hashes.len(), (round + 1) * 2);
        }
        // Calling again with nothing new replays nothing and changes nothing.
        let history = session.history.as_ref().unwrap();
        let again = history.anonymized_resuming(&mut resume).unwrap();
        assert_eq!(again, history.anonymized().unwrap());
        // A resume point from another game (a different seed) is dropped, not trusted.
        let mut other = Session::new(
            &GameSetup {
                players: setup.players.clone(),
                ..GameSetup::standard(43, [Faction::India, Faction::Byzantium])
            },
            |_| BrainKind::Scripted,
        );
        for _ in 0..3 {
            other.step(&OrderMap::new());
        }
        let other_history = other.history.as_ref().unwrap();
        let public = other_history.anonymized_resuming(&mut resume).unwrap();
        assert_eq!(public, other_history.anonymized().unwrap());
        // So is one from a later turn than the recording holds (an earlier save loaded again).
        let mut ahead = resume.clone();
        ahead.as_mut().unwrap().hashes.push("1".into());
        assert_eq!(
            other_history.anonymized_resuming(&mut ahead).unwrap(),
            public
        );
        // And one whose last turn was played differently.
        let mut diverged = resume.clone();
        diverged.as_mut().unwrap().last_original_hash = "1".into();
        assert_eq!(
            other_history.anonymized_resuming(&mut diverged).unwrap(),
            public
        );
    }

    #[test]
    fn an_ended_game_closes_its_archive_as_abandoned_and_round_trips_its_save() {
        let mut setup = GameSetup::standard(7, [Faction::Sparta, Faction::Egypt]);
        setup.players[0].is_human = true;
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        session.step(&OrderMap::new());
        session.end_early().unwrap();
        assert!(session.end_early().is_err());
        let archive = session.history.as_ref().unwrap();
        archive.validate().unwrap();
        assert_eq!(archive.metadata.outcome, "abandoned");
        assert!(archive.metadata.finished_at.is_some());

        let saved = session.save_json();
        let reloaded = Session::from_save_json(&saved, |_| BrainKind::Scripted).unwrap();
        assert!(reloaded.state.ended_early());
        assert!(reloaded.history.is_some());

        // An ended save whose state is not the recorded one is still refused.
        let mut tampered: serde_json::Value = serde_json::from_str(&saved).unwrap();
        tampered["players"][0]["gold"] = 9999.into();
        assert!(Session::from_save_json(&tampered.to_string(), |_| BrainKind::Scripted).is_err());
    }

    #[test]
    fn continue_after_victory_freezes_archive_and_round_trips_save() {
        let mut setup = GameSetup::standard(7, [Faction::Sparta, Faction::Egypt]);
        setup.players.truncate(2);
        setup.players[0].is_human = true;
        setup.players[1].is_human = false;
        setup.players[1].team = TeamId(1);
        setup.turn_limit = Some(1);
        let mut session = Session::new(&setup, |_| BrainKind::Scripted);
        // Guarantee seat 0 wins cleanly at the turn limit with a valid state.
        legatum_core::missions::fixture::score(&mut session.state, PlayerId(0), 1);
        session.state.fought.insert(TeamId(0));
        session.step(&OrderMap::new());
        assert!(session.state.finished);
        assert_eq!(session.state.winner, Some(TeamId(0)));
        let archive_at_victory = session.history.as_ref().unwrap().clone();
        assert_eq!(archive_at_victory.metadata.turn_count, 1);
        assert_eq!(archive_at_victory.metadata.winner, Some(0));
        assert_eq!(archive_at_victory.metadata.outcome, "turn-limit");
        assert!(archive_at_victory.metadata.finished_at.is_some());

        session.continue_after_victory().unwrap();
        assert!(!session.state.finished);
        assert!(session.state.continued_after_victory);

        // Save and reload: stays in continued mode and does not re-finish.
        let saved = session.save_json();
        let mut reloaded = Session::from_save_json(&saved, |_| BrainKind::Scripted).unwrap();
        assert!(reloaded.state.continued_after_victory);
        assert!(!reloaded.state.finished);
        assert_eq!(reloaded.state.winner, Some(TeamId(0)));

        // Advance two turns: turn advances, game stays unfinished, archive stays frozen at victory.
        reloaded.step(&OrderMap::new());
        reloaded.step(&OrderMap::new());
        assert_eq!(reloaded.state.turn, 4);
        assert!(!reloaded.state.finished);
        assert_eq!(reloaded.state.winner, Some(TeamId(0)));
        let archive_after = reloaded.history.as_ref().unwrap();
        assert_eq!(
            archive_after.metadata.turn_count,
            archive_at_victory.metadata.turn_count
        );
        assert_eq!(
            archive_after.metadata.outcome,
            archive_at_victory.metadata.outcome
        );
        assert_eq!(
            archive_after.metadata.winner,
            archive_at_victory.metadata.winner
        );
        assert_eq!(
            archive_after.tape.turns.len(),
            archive_at_victory.tape.turns.len()
        );
    }
}
