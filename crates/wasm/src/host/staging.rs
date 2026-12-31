//! An in-memory room, independent of the running game. Seat indices are stable slot IDs:
//! changing or closing one slot never moves an occupant into another slot.
use crate::host::ConnectionId;
use legatum_client::lobby::{BETA, DrawSeat, draw_factions};
use legatum_core::{AiDifficulty, Faction, GameSetup, PlayerSetup, TeamId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatKind {
    Host,
    Open,
    Ai,
    Closed,
}

impl SeatKind {
    fn human(self) -> bool {
        matches!(self, Self::Host | Self::Open)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FactionChoice {
    Switzerland,
    India,
    Byzantium,
    Germany,
    Celts,
    Mongols,
    Sparta,
    Athens,
    Aztecs,
    Egypt,
    Rome,
    Russia,
    Inca,
    Random,
}

impl FactionChoice {
    /// The chosen faction; `None` for Random, which `Room::setup` draws.
    fn chosen(self) -> Option<Faction> {
        Some(match self {
            Self::Switzerland => Faction::Switzerland,
            Self::India => Faction::India,
            Self::Byzantium => Faction::Byzantium,
            Self::Germany => Faction::Germany,
            Self::Celts => Faction::Celts,
            Self::Mongols => Faction::Mongols,
            Self::Sparta => Faction::Sparta,
            Self::Athens => Faction::Athens,
            Self::Aztecs => Faction::Aztecs,
            Self::Egypt => Faction::Egypt,
            Self::Rome => Faction::Rome,
            Self::Russia => Faction::Russia,
            Self::Inca => Faction::Inca,
            Self::Random => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagingSeat {
    pub kind: SeatKind,
    pub name: String,
    pub faction: FactionChoice,
    pub team: u32,
    #[serde(default)]
    pub difficulty: AiDifficulty,
    /// Normal+Search (see `PlayerSetup::search`); omitted when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub search: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagingConfig {
    pub seed: String,
    pub width: i32,
    pub height: i32,
    #[serde(default)]
    pub turn_limit: Option<u32>,
    #[serde(default, skip_serializing_if = "timer_off")]
    pub turn_timer_seconds: u32,
    /// Barbarian camps; on unless the host turns them off.
    #[serde(default = "barbarians_on")]
    pub barbarians: bool,
    /// The AI-only teams start in Alliances of two (`GameSetup::ai_alliances`). Off unless the
    /// host turns it on; omitted when off, so rooms from older clients are unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ai_alliances: bool,
    /// Deals (`GameSetup::deals`, rules 61): Gold in offers, gifts to met empires, Open Borders.
    /// Off unless the host's client turns it on; omitted when off, so older rooms are unchanged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deals: bool,
    /// Provinces (Beta) (`RuleExperiments::provinces`, #4107). Off unless the host turns it on; omitted when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub provinces: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub campaigns: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub colonies: bool,
    /// The factions a human seat's Random draws from: the starters while the host plays without an
    /// account. Empty (and omitted) means every faction. Guests' browsers read it to lock their picker.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub human_factions: Vec<Faction>,
    pub seats: Vec<StagingSeat>,
}

fn timer_off(seconds: &u32) -> bool {
    *seconds == 0
}

fn barbarians_on() -> bool {
    true
}

impl StagingConfig {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.turn_timer_seconds != 0 && !(30..=600).contains(&self.turn_timer_seconds) {
            return Err("Turn timer must be unlimited or 30–600 seconds".into());
        }
        if !(2..=8).contains(&self.seats.len())
            || self.seats[0].kind != SeatKind::Host
            || self.seats[1..].iter().any(|s| s.kind == SeatKind::Host)
        {
            return Err("A room needs 2-8 seats with exactly one host in seat 0".into());
        }
        if self.seed.is_empty()
            || self.seed.len() > 20
            || !self.seed.bytes().all(|c| c.is_ascii_digit())
            || self.seed.parse::<u64>().is_err()
        {
            return Err("The planet seed must be a decimal u64 string".into());
        }
        if self.seats.iter().any(|s| s.name.chars().count() > 80) {
            return Err("Seat names cannot exceed 80 characters".into());
        }
        if !self.human_factions.is_empty() && self.human_factions.iter().all(|f| BETA.contains(f)) {
            return Err("Random needs at least one faction it can draw".into());
        }
        crate::host::check_dimensions(self.width, self.height, self.turn_limit)
    }
}

/// Public settings deliberately have no generation seed.
#[derive(Clone, Debug, Serialize)]
pub struct StagingSettings {
    pub width: i32,
    pub height: i32,
    pub turn_limit: Option<u32>,
    #[serde(default, skip_serializing_if = "timer_off")]
    pub turn_timer_seconds: u32,
    pub barbarians: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ai_alliances: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deals: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub provinces: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub campaigns: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub colonies: bool,
    /// The factions a human seat's Random draws from: the starters while the host plays without an
    /// account. Empty (and omitted) means every faction. Guests' browsers read it to lock their picker.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub human_factions: Vec<Faction>,
    pub seats: Vec<StagingSeat>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Occupant {
    pub name: String,
    pub faction: FactionChoice,
    pub connected: bool,
    pub ready: bool,
    pub is_host: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct StagingState {
    pub room_id: String,
    pub config: StagingSettings,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
    pub occupants: Vec<Option<Occupant>>,
}

/// Explicit lifecycle of one occupied slot in a staging room.
///
/// Makes invalid combinations (`connection: None` + `ready: true`, `Removed` with a live
/// connection or reconnect token) unrepresentable at compile time and keeps disconnected
/// reservations distinct from host-removed slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReservationState {
    Connected {
        connection: ConnectionId,
        ready: bool,
        token: String,
    },
    Disconnected {
        token: String,
    },
    /// Host removed this occupant: the slot keeps its display name/faction until the host
    /// explicitly releases it (`Room::release`), and no credential can reclaim it.
    Removed,
}

pub(crate) struct Reservation {
    name: String,
    faction: FactionChoice,
    pub(crate) state: ReservationState,
}

impl Reservation {
    pub(crate) fn connection(&self) -> Option<ConnectionId> {
        match self.state {
            ReservationState::Connected { connection, .. } => Some(connection),
            ReservationState::Disconnected { .. } | ReservationState::Removed => None,
        }
    }

    pub(crate) fn is_ready(&self) -> bool {
        matches!(self.state, ReservationState::Connected { ready: true, .. })
    }

    pub(crate) fn token(&self) -> Option<&str> {
        match &self.state {
            ReservationState::Connected { token, .. }
            | ReservationState::Disconnected { token } => Some(token.as_str()),
            ReservationState::Removed => None,
        }
    }

    fn matches_token(&self, presented: Option<&str>) -> bool {
        self.token()
            .is_some_and(|t| crate::host::credentials::matches(Some(t), presented))
    }

    fn set_ready(&mut self, value: bool) {
        if let ReservationState::Connected { ready, .. } = &mut self.state {
            *ready = value;
        }
    }

    fn disconnect(&mut self) {
        if matches!(self.state, ReservationState::Connected { .. }) {
            let ReservationState::Connected { token, .. } =
                std::mem::replace(&mut self.state, ReservationState::Removed)
            else {
                unreachable!()
            };
            self.state = ReservationState::Disconnected { token };
        }
    }

    fn remove(&mut self) -> Option<ConnectionId> {
        let old = self.connection();
        self.state = ReservationState::Removed;
        old
    }
}

pub(crate) struct Room {
    pub(crate) id: String,
    pub(crate) config: StagingConfig,
    pub(crate) occupants: Vec<Option<Reservation>>,
}

#[derive(Debug)]
pub(crate) struct RoomError {
    pub(crate) code: &'static str,
    pub(crate) message: &'static str,
}

impl RoomError {
    pub(crate) const NO_ROOM: Self = Self {
        code: "no_room",
        message: "No game room is open.",
    };
}

/// A guest's display name as stored everywhere (seat, staging, saved history): control and
/// format characters (bidi overrides, zero-width marks) removed, whitespace collapsed, trimmed
/// and cut to 80 characters. May be empty; callers choose their own fallback.
pub(crate) fn clean_name(value: &str) -> String {
    fn hidden(c: char) -> bool {
        c.is_control()
            || matches!(c, '\u{AD}' | '\u{61C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}' | '\u{FEFF}')
    }
    // Whitespace controls (tab, newline) separate words, so they become spaces before stripping.
    let spaced: String = value
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !hidden(*c))
        .collect();
    let joined = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    joined
        .chars()
        .take(80)
        .collect::<String>()
        .trim()
        .to_string()
}

fn name(value: &str) -> String {
    let value = clean_name(value);
    if value.is_empty() {
        "Player".into()
    } else {
        value
    }
}

impl Room {
    pub(crate) fn new(id: String, config: StagingConfig) -> Self {
        Self {
            id,
            occupants: (0..config.seats.len()).map(|_| None).collect(),
            config,
        }
    }

    pub(crate) fn state(&self, host: bool) -> StagingState {
        StagingState {
            room_id: self.id.clone(),
            config: StagingSettings {
                width: self.config.width,
                height: self.config.height,
                turn_limit: self.config.turn_limit,
                turn_timer_seconds: self.config.turn_timer_seconds,
                barbarians: self.config.barbarians,
                ai_alliances: self.config.ai_alliances,
                deals: self.config.deals,
                provinces: self.config.provinces,
                campaigns: self.config.campaigns,
                colonies: self.config.colonies,
                human_factions: self.config.human_factions.clone(),
                seats: self.config.seats.clone(),
            },
            seed: host.then(|| self.config.seed.clone()),
            occupants: self
                .occupants
                .iter()
                .enumerate()
                .map(|(i, o)| {
                    o.as_ref().map(|o| Occupant {
                        name: o.name.clone(),
                        faction: o.faction,
                        connected: o.connection().is_some(),
                        ready: o.is_ready(),
                        is_host: self.config.seats[i].kind == SeatKind::Host,
                    })
                })
                .collect(),
        }
    }

    /// Return the sockets whose slot disappeared or stopped being human.
    pub(crate) fn configure(&mut self, config: StagingConfig) -> Vec<ConnectionId> {
        if self.config == config {
            return vec![];
        }
        let mut lost = Vec::new();
        for (i, occupant) in self.occupants.iter_mut().enumerate() {
            if let Some(o) = occupant {
                if config
                    .seats
                    .get(i)
                    .is_none_or(|s| !s.kind.human() || s.kind != self.config.seats[i].kind)
                {
                    lost.extend(o.connection());
                    *occupant = None;
                } else {
                    o.set_ready(false);
                }
            }
        }
        self.occupants.resize_with(config.seats.len(), || None);
        self.config = config;
        lost
    }

    fn mine(&mut self, connection: ConnectionId) -> Option<&mut Reservation> {
        self.occupants
            .iter_mut()
            .flatten()
            .find(|o| o.connection() == Some(connection))
    }

    pub(crate) fn detach(&mut self, connection: ConnectionId) {
        if let Some(o) = self.mine(connection) {
            o.disconnect();
        }
    }

    pub(crate) fn leave(&mut self, connection: ConnectionId) {
        for occupant in &mut self.occupants {
            if occupant
                .as_ref()
                .is_some_and(|o| o.connection() == Some(connection))
            {
                *occupant = None;
            }
        }
    }

    /// Release a reservation without moving the host out of their own slot.
    pub(crate) fn release(&mut self, local: bool, slot: usize) -> Result<(), RoomError> {
        if !local {
            return Err(RoomError {
                code: "host_only",
                message: "Only the loopback host can open a seat.",
            });
        }
        if self
            .config
            .seats
            .get(slot)
            .is_none_or(|s| s.kind != SeatKind::Open)
        {
            return Err(RoomError {
                code: "not_releasable",
                message: "Choose a network player seat.",
            });
        }
        if self.occupants[slot]
            .as_ref()
            .is_some_and(|o| o.connection().is_some())
        {
            return Err(RoomError {
                code: "seat_connected",
                message: "That player is connected. Only disconnected seats can be opened.",
            });
        }
        self.occupants[slot] = None;
        Ok(())
    }

    /// Whether `token` is the live reservation of `slot` (a rejoin, which needs no join code).
    pub(crate) fn owns(&self, slot: usize, token: Option<&str>) -> bool {
        self.occupants
            .get(slot)
            .and_then(|o| o.as_ref())
            .is_some_and(|o| o.matches_token(token))
    }

    /// Whether `connection` holds a seat here.
    pub(crate) fn holds(&self, connection: ConnectionId) -> bool {
        self.occupants
            .iter()
            .flatten()
            .any(|o| o.connection() == Some(connection))
    }

    /// Removes the player in a network seat: the seat keeps its display name/faction in the
    /// `Removed` state with no live credential, so it stays closed to everyone until the host
    /// opens it with [`Room::release`]. Returns the connection that held it.
    pub(crate) fn remove(&mut self, slot: usize) -> Result<Option<ConnectionId>, RoomError> {
        if self
            .config
            .seats
            .get(slot)
            .is_none_or(|s| s.kind != SeatKind::Open)
        {
            return Err(RoomError {
                code: "not_removable",
                message: "Choose a network player seat.",
            });
        }
        let Some(o) = self.occupants[slot].as_mut() else {
            return Err(RoomError {
                code: "not_removable",
                message: "Nobody is in that seat.",
            });
        };
        Ok(o.remove())
    }

    pub(crate) fn take(
        &mut self,
        connection: ConnectionId,
        local: bool,
        slot: usize,
        player_name: &str,
        token: Option<&str>,
    ) -> Result<(String, Option<ConnectionId>), RoomError> {
        let Some(seat) = self
            .config
            .seats
            .get(slot)
            .filter(|s| s.kind == SeatKind::Open || (s.kind == SeatKind::Host && local))
        else {
            return Err(RoomError {
                code: "not_open",
                message: "That seat is not open.",
            });
        };
        let occupant = self.occupants[slot].as_ref();
        let owns = occupant.is_some_and(|o| o.matches_token(token));
        if occupant.is_some() && !owns && !local {
            return Err(RoomError {
                code: if occupant.is_some_and(|o| o.connection().is_some()) {
                    "seat_occupied"
                } else {
                    "seat_reserved"
                },
                message: "That seat requires its reconnect credential. Ask the host to open this seat.",
            });
        }
        // A stale reconnect must not silently reclaim a reservation the host just opened.
        // Fresh claims omit the token; only the current reservation can authenticate one.
        if !local && !owns && token.is_some() {
            return Err(RoomError {
                code: "seat_expired",
                message: "That reservation has expired. Take an open seat to join again.",
            });
        }
        let faction = occupant.map_or(seat.faction, |o| o.faction);
        let old = occupant
            .and_then(Reservation::connection)
            .filter(|c| *c != connection);
        let token = if owns {
            occupant
                .and_then(Reservation::token)
                .expect("credential owner")
                .to_owned()
        } else {
            crate::host::credentials::token().map_err(|_| RoomError {
                code: "credential_failed",
                message: "Cannot create seat credential.",
            })?
        };
        self.leave(connection);
        self.occupants[slot] = Some(Reservation {
            name: name(player_name),
            faction,
            state: ReservationState::Connected {
                connection,
                ready: false,
                token: token.clone(),
            },
        });
        Ok((token, old))
    }

    pub(crate) fn update(
        &mut self,
        connection: ConnectionId,
        player_name: Option<String>,
        faction: Option<FactionChoice>,
    ) {
        if let Some(o) = self.mine(connection) {
            if let Some(n) = player_name {
                o.name = name(&n);
            }
            if let Some(f) = faction {
                o.faction = f;
            }
            o.set_ready(false);
        }
    }

    pub(crate) fn ready(&mut self, connection: ConnectionId, ready: bool) {
        if let Some(o) = self.mine(connection) {
            o.set_ready(ready);
        }
    }

    pub(crate) fn can_start(&self) -> Result<(), RoomError> {
        if self.config.seats.iter().enumerate().any(|(i, s)| {
            s.kind == SeatKind::Open
                && !self.occupants[i]
                    .as_ref()
                    .is_some_and(Reservation::is_ready)
        }) {
            return Err(RoomError {
                code: "not_ready",
                message: "Every open seat must be taken and Ready.",
            });
        }
        Ok(())
    }

    /// Human slot IDs, then AI slot IDs; never use the compacted player ID for Random.
    pub(crate) fn player_slots(&self) -> Vec<usize> {
        let seats = &self.config.seats;
        (0..seats.len())
            .filter(|&i| seats[i].kind.human())
            .chain((0..seats.len()).filter(|&i| seats[i].kind == SeatKind::Ai))
            .collect()
    }

    pub(crate) fn setup(&self) -> GameSetup {
        let seed = self.config.seed.parse().expect("validated seed");
        let mut teams = Vec::new();
        let chosen = |i: usize| {
            self.occupants[i]
                .as_ref()
                .map_or(self.config.seats[i].faction, |o| o.faction)
                .chosen()
        };
        // The lobby's own draw, so the factions the host saw hold (`human_factions` is its `owned`).
        let limit = &self.config.human_factions;
        let seats: Vec<DrawSeat> = self
            .player_slots()
            .into_iter()
            .map(|slot| DrawSeat {
                slot,
                human: self.config.seats[slot].kind.human(),
                chosen: chosen(slot),
            })
            .collect();
        let factions = draw_factions(
            &seats,
            seed,
            (!limit.is_empty()).then_some(limit.as_slice()),
        )
        .expect("validated faction list");
        let players = self
            .player_slots()
            .into_iter()
            .zip(factions)
            .map(|(i, faction)| {
                let s = &self.config.seats[i];
                let o = self.occupants[i].as_ref();
                let team = match teams.iter().position(|t| *t == s.team) {
                    Some(team) => team,
                    None => {
                        teams.push(s.team);
                        teams.len() - 1
                    }
                };
                PlayerSetup {
                    name: o.map_or_else(|| name(&s.name), |o| o.name.clone()),
                    faction,
                    team: TeamId(team as u8),
                    is_human: s.kind.human(),
                    difficulty: s.difficulty,
                    search: s.search,
                    experimental: false,
                }
            })
            .collect();
        GameSetup {
            seed,
            width: legatum_core::colonies::map_width(self.config.width, self.config.colonies),
            height: self.config.height,
            turn_limit: self.config.turn_limit,
            players,
            legacy_all_war: false,
            barbarians: self.config.barbarians,
            ai_alliances: self.config.ai_alliances,
            rule_experiments: legatum_core::experiments::RuleExperiments {
                provinces: self.config.provinces,
                campaigns: self.config.campaigns,
                colonies: self.config.colonies,
                ..legatum_core::experiments::RuleExperiments::default()
            },
            deals: self.config.deals,
            industry: true,
        }
    }
}

#[cfg(test)]
mod faction_tests {
    use super::{FactionChoice, Room, StagingConfig};
    use legatum_core::Faction;

    #[test]
    fn every_faction_can_be_chosen_by_name() {
        for faction in Faction::ALL {
            let name = serde_json::to_value(faction).unwrap();
            let choice: FactionChoice = serde_json::from_value(name).unwrap();
            assert_eq!(choice.chosen(), Some(faction));
        }
    }

    #[test]
    fn random_room_seats_exclude_human_choices_and_each_other() {
        use super::*;
        let seats = (0..8)
            .map(|i| StagingSeat {
                kind: if i == 0 { SeatKind::Host } else { SeatKind::Ai },
                name: format!("P{i}"),
                faction: if i == 0 {
                    FactionChoice::Aztecs
                } else {
                    FactionChoice::Random
                },
                team: i,
                difficulty: AiDifficulty::Normal,
                search: false,
            })
            .collect();
        let room = Room::new(
            "test".into(),
            StagingConfig {
                seed: u64::MAX.to_string(),
                width: 48,
                height: 32,
                turn_limit: None,
                turn_timer_seconds: 0,
                barbarians: true,
                ai_alliances: false,
                deals: false,
                provinces: false,
                campaigns: false,
                colonies: false,
                human_factions: vec![],
                seats,
            },
        );
        let setup = room.setup();
        assert_eq!(setup.players[0].faction, Faction::Aztecs);
        assert_eq!(
            setup
                .players
                .iter()
                .map(|p| p.faction)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            8
        );
    }

    #[test]
    fn random_seats_draw_what_the_lobby_shows_and_every_people_but_the_beta_ones() {
        use legatum_client::lobby::{self, LobbyMode, MapSizeId, SlotKind};
        let mut seen = std::collections::BTreeSet::new();
        for seed in (0..40).chain([u64::MAX]) {
            let lobby = lobby::new_lobby(LobbyMode::Host, seed.to_string(), Default::default());
            let mut lobby = lobby::set_map_size(&lobby, MapSizeId::Large);
            for slot in &mut lobby.slots {
                slot.faction = lobby::FactionChoice::Random;
            }
            lobby.slots[2].faction = lobby::FactionChoice::Is(Faction::Aztecs);
            let seats: Vec<_> = lobby
                .slots
                .iter()
                .map(|s| {
                    serde_json::json!({
                        "kind": match s.kind {
                            SlotKind::You => "host",
                            SlotKind::Human => "open",
                            SlotKind::Ai => "ai",
                            SlotKind::Closed => "closed",
                        },
                        "name": s.name, "faction": s.faction, "team": s.team,
                    })
                })
                .collect();
            let config = serde_json::from_value(serde_json::json!({
                "seed": lobby.seed, "width": 48, "height": 32, "seats": seats,
            }))
            .unwrap();
            let factions = |setup: legatum_core::GameSetup| {
                setup.players.iter().map(|p| p.faction).collect::<Vec<_>>()
            };
            let room = factions(Room::new("t".into(), config).setup());
            assert_eq!(room, factions(lobby::build_setup(&lobby).unwrap()));
            seen.extend(room);
        }
        assert_eq!(seen.len(), Faction::ALL.len() - 2, "{seen:?}");
        assert!(!seen.contains(&Faction::Russia) && !seen.contains(&Faction::Inca));
    }

    #[test]
    fn a_limited_room_draws_human_seats_from_its_list_as_the_lobby_does() {
        use legatum_client::lobby::{self, LobbyMode, SlotKind};
        let starters = [
            Faction::Athens,
            Faction::Germany,
            Faction::India,
            Faction::Switzerland,
            Faction::Sparta,
            Faction::Aztecs,
        ];
        let mut ai_seen = std::collections::BTreeSet::new();
        for seed in 0..60u64 {
            let mut lobby = lobby::new_lobby(LobbyMode::Host, seed.to_string(), Default::default());
            for (i, slot) in lobby.slots.iter_mut().enumerate() {
                slot.faction = lobby::FactionChoice::Random;
                if (1..=(seed % 6) as usize).contains(&i) {
                    slot.kind = SlotKind::Human;
                    slot.name = format!("Guest {i}");
                }
            }
            assert!(lobby.slots.len() <= starters.len());
            let seats: Vec<_> = lobby
                .slots
                .iter()
                .map(|s| {
                    serde_json::json!({
                        "kind": match s.kind {
                            SlotKind::You => "host",
                            SlotKind::Human => "open",
                            SlotKind::Ai => "ai",
                            SlotKind::Closed => "closed",
                        },
                        "name": s.name, "faction": s.faction, "team": s.team,
                    })
                })
                .collect();
            let config: StagingConfig = serde_json::from_value(serde_json::json!({
                "seed": lobby.seed, "width": 48, "height": 32, "human_factions": starters, "seats": seats,
            }))
            .unwrap();
            let room = Room::new("t".into(), config);
            assert_eq!(room.state(false).config.human_factions, starters);
            let setup = room.setup();
            let shown = lobby::build_setup_with(&lobby, Some(&starters), false).unwrap();
            assert_eq!(
                setup.players.iter().map(|p| p.faction).collect::<Vec<_>>(),
                shown.players.iter().map(|p| p.faction).collect::<Vec<_>>()
            );
            for p in &setup.players {
                if p.is_human {
                    assert!(starters.contains(&p.faction));
                } else {
                    ai_seen.insert(p.faction);
                }
            }
        }
        assert!(ai_seen.iter().any(|f| !starters.contains(f)));
    }

    #[test]
    fn a_short_faction_list_repeats_as_the_lobby_does() {
        use legatum_client::lobby::{self, LobbyMode, SlotKind};
        let config = |list: &[Faction], seats: &[serde_json::Value]| -> StagingConfig {
            serde_json::from_value(serde_json::json!({
                "seed": "7", "width": 48, "height": 32, "human_factions": list, "seats": seats,
            }))
            .unwrap()
        };
        let mut lobby = lobby::new_lobby(LobbyMode::Host, "7".into(), Default::default());
        let mut seats = Vec::new();
        for (i, slot) in lobby.slots.iter_mut().enumerate() {
            slot.faction = lobby::FactionChoice::Random;
            if i > 0 {
                slot.kind = SlotKind::Human;
                slot.name = format!("Guest {i}");
            }
            seats.push(serde_json::json!({
                "kind": if i == 0 { "host" } else { "open" },
                "name": slot.name, "faction": "Random", "team": slot.team,
            }));
        }
        for list in [
            &[Faction::Athens][..],
            &[Faction::Athens, Faction::Athens, Faction::India],
            &[Faction::Russia, Faction::India],
        ] {
            let config = config(list, &seats);
            config.validate().unwrap();
            let shown = lobby::build_setup_with(&lobby, Some(list), false).unwrap();
            let room: Vec<_> = Room::new("t".into(), config)
                .setup()
                .players
                .iter()
                .map(|p| p.faction)
                .collect();
            assert_eq!(
                room,
                shown.players.iter().map(|p| p.faction).collect::<Vec<_>>()
            );
            assert!(
                room.iter()
                    .all(|f| list.contains(f) && !super::BETA.contains(f))
            );
        }
        // No list, or an empty one, is every faction; one that Random cannot draw from is refused.
        assert!(config(&[], &seats).validate().is_ok());
        assert!(
            config(&[Faction::Russia, Faction::Inca], &seats)
                .validate()
                .is_err()
        );
    }

    #[test]
    fn campaigns_are_opt_in_and_visible_to_guests() {
        let mut config: StagingConfig = serde_json::from_value(serde_json::json!({
            "seed": "5", "width": 24, "height": 20,
            "seats": [
                {"kind":"host", "name":"Host", "faction":"Random", "team":0},
                {"kind":"open", "name":"Guest", "faction":"Random", "team":1}
            ]
        }))
        .unwrap();
        assert!(!config.campaigns);
        config.campaigns = true;
        let room = Room::new("t".into(), config);
        assert!(room.state(false).config.campaigns);
        assert!(room.setup().rule_experiments.campaigns);
    }

    #[test]
    fn an_older_rooms_rule_switches_are_ignored() {
        let room = |extra: Option<serde_json::Value>| {
            let mut payload = serde_json::json!({
                "seed": "5", "width": 24, "height": 20,
                "seats": [
                    {"kind":"host", "name":"Host", "faction":"Random", "team":0},
                    {"kind":"open", "name":"Guest", "faction":"Random", "team":1}
                ]
            });
            if let Some(rules) = extra {
                payload["rule_experiments"] = rules;
            }
            let config: StagingConfig = serde_json::from_value(payload).unwrap();
            Room::new("t".into(), config)
        };
        let standard = legatum_core::experiments::RuleExperiments::default();
        assert_eq!(room(None).setup().rule_experiments, standard);
        // An older client's switches parse and change nothing.
        let ages = room(Some(
            serde_json::json!({"objectives_deck": true, "missions": true}),
        ));
        assert_eq!(ages.setup().rule_experiments, standard);
    }

    #[test]
    fn reservation_state_distinguishes_connected_disconnected_and_removed() {
        use super::{ReservationState, SeatKind, StagingSeat};
        use legatum_core::AiDifficulty;

        let config = StagingConfig {
            seed: "42".into(),
            width: 24,
            height: 20,
            turn_limit: None,
            turn_timer_seconds: 0,
            barbarians: true,
            ai_alliances: false,
            deals: false,
            provinces: false,
            campaigns: false,
            colonies: false,
            human_factions: vec![],
            seats: vec![
                StagingSeat {
                    kind: SeatKind::Host,
                    name: "Host".into(),
                    faction: FactionChoice::Rome,
                    team: 0,
                    difficulty: AiDifficulty::Normal,
                    search: false,
                },
                StagingSeat {
                    kind: SeatKind::Open,
                    name: "Guest".into(),
                    faction: FactionChoice::Random,
                    team: 1,
                    difficulty: AiDifficulty::Normal,
                    search: false,
                },
            ],
        };
        let mut room = Room::new("state-test".into(), config);
        let (token, displaced) = room.take(10, false, 1, "Alice", None).unwrap();
        assert!(displaced.is_none());
        room.ready(10, true);
        assert!(matches!(
            room.occupants[1].as_ref().unwrap().state,
            ReservationState::Connected {
                connection: 10,
                ready: true,
                ..
            }
        ));
        assert!(room.can_start().is_ok());

        // Detach transitions Connected -> Disconnected: not ready, keeps token for reconnect.
        room.detach(10);
        assert!(matches!(
            room.occupants[1].as_ref().unwrap().state,
            ReservationState::Disconnected { .. }
        ));
        assert!(!room.occupants[1].as_ref().unwrap().is_ready());
        assert!(room.owns(1, Some(&token)));
        assert!(room.can_start().is_err());
        // Stale ready call from the detached connection cannot mark it ready.
        room.ready(10, true);
        assert!(!room.occupants[1].as_ref().unwrap().is_ready());

        // Reconnect with the same token restores Connected (with ready reset to false).
        let (rejoined_token, _) = room.take(11, false, 1, "Alice", Some(&token)).unwrap();
        assert_eq!(rejoined_token, token);
        assert!(matches!(
            room.occupants[1].as_ref().unwrap().state,
            ReservationState::Connected {
                connection: 11,
                ready: false,
                ..
            }
        ));

        // Remove transitions Connected -> Removed: distinct from Disconnected, no live credential.
        let removed_conn = room.remove(1).unwrap();
        assert_eq!(removed_conn, Some(11));
        let occupant = room.occupants[1].as_ref().expect("slot stays occupied");
        assert_eq!(occupant.state, ReservationState::Removed);
        assert!(occupant.connection().is_none());
        assert!(!occupant.is_ready());
        assert!(occupant.token().is_none());
        assert!(!room.owns(1, Some(&token)));
        assert!(room.take(12, false, 1, "Alice", Some(&token)).is_err());
        assert!(room.take(12, false, 1, "Bob", None).is_err());

        // Release clears a Removed slot so a newcomer can take it.
        room.release(true, 1).unwrap();
        assert!(room.occupants[1].is_none());
        assert!(room.take(12, false, 1, "Bob", None).is_ok());
    }
}
