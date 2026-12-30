//! The game setup ("lobby") as plain data: seats and game settings, and the GameSetup they produce. A port of
//! `app/src/lobby.ts` and `app/src/lobbySeats.ts` (and the phone's `opponentsSummary`), kept in step by
//! `app/src/lobby.wasm.test.ts`. The native phone screens build their New game page from it, and the web routes
//! lobby creation, edits, and setup construction (`newLobby`, `setSlot`, `setDifficulty`, `addSlot`, `removeSlot`,
//! `setMapSize`, `setBlitz`, `buildSetup`) through `lobby_call`.
//!
//! Owned-faction filtering for random human seats (`owned`) and Training's `search` flag (`search` / `allow_search`)
//! are optional request parameters that default to everything-owned and `false` for native callers.
use legatum_core::state::{GameSetup, PlayerSetup};
use legatum_core::{AiDifficulty, Faction, TeamId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Seats in a game at most (`gameSetup.ts::MAX_PLAYERS`).
pub const MAX_PLAYERS: usize = 8;
/// Seats in a game at least.
pub const MIN_SEATS: usize = 2;
/// VP a team of one plays to (`gameSetup.ts::SOLO_VP_TARGET`).
const SOLO_VP_TARGET: u32 = 10;
/// The people your own seat starts on in a new lobby, the simplest to learn (`data.ts::DEFAULT_PEOPLE`; #4173).
/// Named here because `Faction::ALL`'s order feeds the seeded Random draws and saved data, so it never changes.
pub const DEFAULT_PEOPLE: Faction = Faction::Athens;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LobbyMode {
    Solo,
    Host,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SlotKind {
    You,
    Human,
    Ai,
    Closed,
}

impl SlotKind {
    fn human(self) -> bool {
        matches!(self, SlotKind::You | SlotKind::Human)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapSizeId {
    Small,
    Standard,
    Large,
}

impl MapSizeId {
    pub const ALL: [MapSizeId; 3] = [MapSizeId::Small, MapSizeId::Standard, MapSizeId::Large];

    /// Width, height, the fewest and most empires it suits, and the count a new lobby starts with.
    pub fn spec(self) -> (i32, i32, usize, usize, usize) {
        match self {
            MapSizeId::Small => (40, 26, 2, 4, 4),
            MapSizeId::Standard => (48, 32, 5, 8, 6),
            MapSizeId::Large => (60, 40, 8, 8, 8),
        }
    }

    fn name(self) -> &'static str {
        match self {
            MapSizeId::Small => "Small",
            MapSizeId::Standard => "Standard",
            MapSizeId::Large => "Large",
        }
    }
}

/// A preset size, or dimensions an online room was made with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MapSize {
    Id(MapSizeId),
    Custom { width: i32, height: i32 },
}

impl MapSize {
    fn id(self) -> Option<MapSizeId> {
        match self {
            MapSize::Id(id) => Some(id),
            MapSize::Custom { .. } => None,
        }
    }

    fn dimensions(self) -> (i32, i32) {
        match self {
            MapSize::Id(id) => (id.spec().0, id.spec().1),
            MapSize::Custom { width, height } => (width, height),
        }
    }

    /// "Standard", or "Custom 30×20".
    pub fn label(self) -> String {
        match self {
            MapSize::Id(id) => id.name().into(),
            MapSize::Custom { width, height } => format!("Custom {width}×{height}"),
        }
    }
}

/// A seat's faction: chosen, or drawn from the seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactionChoice {
    Random,
    Is(Faction),
}

impl Serialize for FactionChoice {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            FactionChoice::Random => s.serialize_str("Random"),
            FactionChoice::Is(f) => f.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for FactionChoice {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        if text == "Random" {
            return Ok(FactionChoice::Random);
        }
        Faction::deserialize(Value::String(text))
            .map(FactionChoice::Is)
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub kind: SlotKind,
    pub name: String,
    pub faction: FactionChoice,
    /// 0-based; same team = permanent alliance, shared vision and victory.
    pub team: u32,
    pub difficulty: AiDifficulty,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub search: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlitzApplied {
    #[serde(rename = "mapSize")]
    pub map_size: MapSizeId,
    pub empires: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lobby {
    pub mode: LobbyMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_timer_seconds: Option<u32>,
    pub slots: Vec<Slot>,
    pub map_size: MapSize,
    pub seed: String,
    /// Default for new AI seats; setting it applies to every AI seat.
    pub difficulty: AiDifficulty,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub search: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub live_feedback: bool,
    /// Every seat is an AI: the player watches (solo only).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub observer: bool,
    /// Blitz: a short game decided by score (solo only).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blitz: bool,
    /// What picking Blitz set, so picking Standard again undoes it only if unchanged since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blitz_applied: Option<BlitzApplied>,
    /// Provinces & Outposts (Beta) opt-in rule experiment (#3333).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub provinces: bool,
    /// Limited wars (Beta) opt-in rule experiment (#4041).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub limited_wars: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub colonies: bool,
}

fn default_name(kind: SlotKind, index: usize) -> String {
    match kind {
        SlotKind::Ai => format!("AI {}", index + 1),
        SlotKind::Closed => String::new(),
        _ => format!("Player {}", index + 1),
    }
}

fn is_default_name(name: &str) -> bool {
    if name.is_empty() {
        return true;
    }
    let digits = name
        .strip_prefix("AI ")
        .or_else(|| name.strip_prefix("Player "));
    digits.is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

fn active(s: &Slot) -> bool {
    s.kind != SlotKind::Closed
}

fn ai(i: usize, team: u32, difficulty: AiDifficulty, search: bool) -> Slot {
    Slot {
        kind: SlotKind::Ai,
        name: default_name(SlotKind::Ai, i),
        faction: FactionChoice::Random,
        team,
        difficulty,
        search: difficulty == AiDifficulty::Hard && search,
    }
}

/// A new lobby: a free-for-all at the Standard map's default count, every seat on its own team, the AIs at `level`.
/// Solo seats you (`DEFAULT_PEOPLE`); Host seats you and one other person.
pub fn new_lobby(mode: LobbyMode, seed: String, level: AiDifficulty) -> Lobby {
    new_lobby_with_search(mode, seed, level, false)
}

/// Same as `new_lobby`, preserving Hard+search (Training) when `search` is enabled by the caller.
pub fn new_lobby_with_search(
    mode: LobbyMode,
    seed: String,
    level: AiDifficulty,
    search: bool,
) -> Lobby {
    let search = level == AiDifficulty::Hard && search;
    let mut lobby = Lobby {
        mode,
        turn_timer_seconds: None,
        slots: Vec::new(),
        map_size: MapSize::Id(MapSizeId::Standard),
        seed,
        difficulty: level,
        search,
        live_feedback: false,
        observer: false,
        blitz: false,
        blitz_applied: None,
        provinces: false,
        limited_wars: false,
        colonies: false,
    };
    let humans = if mode == LobbyMode::Host { 2 } else { 1 };
    let seats = MapSizeId::Standard.spec().4.max(humans);
    for i in 0..seats {
        let kind = if i == 0 {
            SlotKind::You
        } else {
            SlotKind::Human
        };
        lobby.slots.push(if i < humans {
            Slot {
                kind,
                name: default_name(kind, i),
                faction: FactionChoice::Is(if i == 0 {
                    DEFAULT_PEOPLE
                } else {
                    Faction::ALL[i]
                }),
                team: i as u32,
                difficulty: level,
                search: false,
            }
        } else {
            ai(i, i as u32, level, search)
        });
    }
    lobby
}

/// A change to one seat (`setSlot`'s patch).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct SlotPatch {
    pub kind: Option<SlotKind>,
    pub name: Option<String>,
    pub faction: Option<FactionChoice>,
    pub team: Option<u32>,
    pub difficulty: Option<AiDifficulty>,
    pub search: Option<bool>,
}

/// Edit one seat. In a solo lobby, making every active seat AI enters observer mode.
pub fn set_slot(l: &Lobby, i: usize, patch: &SlotPatch) -> Lobby {
    let mut next = l.clone();
    if let Some(s) = next.slots.get_mut(i) {
        let old_kind = s.kind;
        if patch.kind == Some(SlotKind::Ai) && s.kind != SlotKind::Ai {
            s.difficulty = l.difficulty;
            s.search = l.difficulty == AiDifficulty::Hard && l.search;
        }
        if let Some(kind) = patch.kind {
            s.kind = kind;
        }
        if let Some(name) = &patch.name {
            s.name = name.clone();
        }
        if let Some(faction) = patch.faction {
            s.faction = faction;
        }
        if let Some(team) = patch.team {
            s.team = team;
        }
        if let Some(difficulty) = patch.difficulty {
            s.difficulty = difficulty;
        }
        if let Some(search) = patch.search {
            s.search = search;
        }
        if let Some(kind) = patch.kind
            && kind != old_kind
            && is_default_name(&l.slots[i].name)
        {
            s.name = default_name(kind, i);
        }
    }
    if next.mode == LobbyMode::Solo {
        next.observer = !next.slots.iter().any(|s| s.kind.human());
        if next.observer {
            next.live_feedback = false;
        }
    }
    next
}

/// Add an AI seat on its own new team.
pub fn add_slot(l: &Lobby) -> Lobby {
    if l.slots.len() >= MAX_PLAYERS {
        return l.clone();
    }
    let mut team = 0u32;
    while l.slots.iter().any(|s| s.team == team) && (team as usize) < MAX_PLAYERS - 1 {
        team += 1;
    }
    let mut next = l.clone();
    next.slots
        .push(ai(l.slots.len(), team, l.difficulty, l.search));
    next
}

pub fn remove_slot(l: &Lobby, i: usize) -> Lobby {
    if i == 0 || i >= l.slots.len() || l.slots.len() <= MIN_SEATS {
        return l.clone();
    }
    remove_seat(l, i)
}

/// Take seat `i` out: closed in an online room (no seat id shifts), removed otherwise.
fn remove_seat(l: &Lobby, i: usize) -> Lobby {
    if i >= l.slots.len() {
        return l.clone();
    }
    if l.mode == LobbyMode::Host {
        return set_slot(
            l,
            i,
            &SlotPatch {
                kind: Some(SlotKind::Closed),
                ..SlotPatch::default()
            },
        );
    }
    let mut next = l.clone();
    next.slots.remove(i);
    next
}

/// Set the default level and apply it to every AI seat.
pub fn set_difficulty(l: &Lobby, level: AiDifficulty) -> Lobby {
    set_difficulty_with_search(l, level, false)
}

/// Same as `set_difficulty`, preserving Hard+search (Training) when `search` is enabled by the caller.
pub fn set_difficulty_with_search(l: &Lobby, level: AiDifficulty, search: bool) -> Lobby {
    let search = level == AiDifficulty::Hard && search;
    let mut next = l.clone();
    next.difficulty = level;
    next.search = search;
    for s in &mut next.slots {
        if s.kind == SlotKind::Ai {
            s.difficulty = level;
            s.search = search;
        }
    }
    next
}

pub fn active_count(l: &Lobby) -> usize {
    l.slots.iter().filter(|s| active(s)).count()
}

fn recommended_size(players: usize) -> MapSizeId {
    if players <= MapSizeId::Small.spec().3 {
        MapSizeId::Small
    } else {
        MapSizeId::Standard
    }
}

/// An AI seat the player changed from its defaults: a chosen faction or a name of their own.
fn is_customised(s: &Slot) -> bool {
    s.faction != FactionChoice::Random || !is_default_name(&s.name)
}

/// Choose a map size and snap the number of empires into its range (`lobby.ts::setMapSize`, which says how).
pub fn set_map_size(l: &Lobby, size: MapSizeId) -> Lobby {
    let mut next = l.clone();
    next.map_size = MapSize::Id(size);
    let (_, _, min, max, target) = size.spec();
    let ai_seats: Vec<&Slot> = l.slots.iter().filter(|s| s.kind == SlotKind::Ai).collect();
    let untouched = !ai_seats.is_empty() && ai_seats.iter().all(|s| !is_customised(s));
    let ceiling = if untouched { target } else { max };
    while active_count(&next) > ceiling {
        let mut cut = None;
        for i in (1..next.slots.len()).rev() {
            let s = &next.slots[i];
            if s.kind != SlotKind::Ai || is_customised(s) {
                continue;
            }
            if teams(&remove_seat(&next, i)).len() < 2 {
                continue;
            }
            cut = Some(i);
            break;
        }
        let Some(i) = cut else { break };
        next = remove_seat(&next, i);
    }
    if active_count(&next) >= if untouched { target } else { min } {
        return next;
    }
    while active_count(&next) < target {
        if next.slots.len() < MAX_PLAYERS {
            next = add_slot(&next);
        } else {
            let Some(closed) = next.slots.iter().position(|s| s.kind == SlotKind::Closed) else {
                break;
            };
            let level = next.difficulty;
            let search = level == AiDifficulty::Hard && next.search;
            next = set_slot(
                &next,
                closed,
                &SlotPatch {
                    kind: Some(SlotKind::Ai),
                    name: Some(default_name(SlotKind::Ai, closed)),
                    faction: Some(FactionChoice::Random),
                    team: None,
                    ..SlotPatch::default()
                },
            );
            next.slots[closed].difficulty = level;
            next.slots[closed].search = search;
        }
    }
    next
}

/// Choose Standard or Blitz. Blitz sets the Small map and at most four empires; Standard puts the Standard map and
/// its count back only if the player has not changed them since.
pub fn set_blitz(l: &Lobby, on: bool) -> Lobby {
    if on == l.blitz {
        return l.clone();
    }
    if on {
        let mut blitz = l.clone();
        blitz.blitz = true;
        blitz.provinces = false;
        blitz.limited_wars = false;
        blitz.colonies = false;
        let mut next = set_map_size(&blitz, MapSizeId::Small);
        next.blitz_applied = Some(BlitzApplied {
            map_size: MapSizeId::Small,
            empires: active_count(&next),
        });
        return next;
    }
    let unchanged = l
        .blitz_applied
        .is_some_and(|b| l.map_size == MapSize::Id(b.map_size) && active_count(l) == b.empires);
    let mut off = l.clone();
    off.blitz_applied = None;
    off.blitz = false;
    if unchanged {
        set_map_size(&off, MapSizeId::Standard)
    } else {
        off
    }
}

/// Toggle Provinces & Outposts (Beta). Standard games only; enabling while Blitz is active is ignored.
pub fn set_provinces(l: &Lobby, on: bool) -> Lobby {
    let want = on && !l.blitz;
    if want == l.provinces {
        return l.clone();
    }
    let mut next = l.clone();
    next.provinces = want;
    next
}

/// Toggle Limited wars (Beta). Standard games only; enabling while Blitz is active is ignored.
pub fn set_limited_wars(l: &Lobby, on: bool) -> Lobby {
    let want = on && !l.blitz;
    if want == l.limited_wars {
        return l.clone();
    }
    let mut next = l.clone();
    next.limited_wars = want;
    next
}

fn size_fits(size: MapSizeId, players: usize) -> bool {
    let (_, _, min, max, _) = size.spec();
    players >= min && players <= max
}

/// Seat indices in player-id order: the humans first, then the AIs, each in seat order; closed seats left out.
fn player_order(l: &Lobby) -> Vec<usize> {
    let idx: Vec<usize> = (0..l.slots.len())
        .filter(|&i| active(&l.slots[i]))
        .collect();
    let humans = idx.iter().copied().filter(|&i| l.slots[i].kind.human());
    let ais = idx.iter().copied().filter(|&i| !l.slots[i].kind.human());
    humans.chain(ais).collect()
}

fn seed_value(seed: &str) -> Option<u64> {
    if seed.is_empty() || seed.len() > 20 || !seed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    seed.parse().ok()
}

/// `gameSetup.ts::factionChoiceIndex`: an unbiased draw in `0..size` for seat `i` from the seed.
pub fn faction_choice_index(seed: u64, i: usize, size: usize) -> usize {
    let size = size as u128;
    let range = 1u128 << 64;
    let limit = range - range % size;
    let mut attempt: u64 = 0;
    loop {
        let mut x = seed
            ^ ((i as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
            ^ attempt.wrapping_mul(0xd1b5_4a32_d192_ed03);
        x ^= x >> 30;
        x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
        if (x as u128) < limit {
            return (x as u128 % size) as usize;
        }
        attempt += 1;
    }
}

/// Beta factions: playable when chosen, never drawn at random (`factionSheets.ts` `beta`).
pub const BETA: [Faction; 2] = [Faction::Russia, Faction::Inca];

/// Each active seat's faction, with Random drawn from the seed (`lobby.ts::resolveFactions`).
/// When `owned` is `Some`, human Random seats draw only from `owned` (still excluding Beta factions);
/// AI seats may draw any non-Beta faction.
fn resolve_factions(
    l: &Lobby,
    seed: u64,
    owned: Option<&[Faction]>,
) -> Result<Vec<Option<Faction>>, String> {
    let order = player_order(l);
    let mut resolved: Vec<Option<Faction>> = l
        .slots
        .iter()
        .enumerate()
        .map(|(i, s)| match s.faction {
            FactionChoice::Is(f) if order.contains(&i) => Some(f),
            _ => None,
        })
        .collect();
    let random_pool: Vec<Faction> = Faction::ALL
        .into_iter()
        .filter(|f| !BETA.contains(f))
        .collect();
    let mut pool: Vec<Faction> = random_pool
        .iter()
        .copied()
        .filter(|f| !resolved.contains(&Some(*f)))
        .collect();
    for &slot in &order {
        if resolved[slot].is_some() {
            continue;
        }
        let is_human = l.slots[slot].kind.human();
        let eligible = |f: &Faction| !is_human || owned.is_none_or(|o| o.contains(f));
        let seat_pool: Vec<Faction> = random_pool.iter().copied().filter(eligible).collect();
        if seat_pool.is_empty() {
            return Err("No eligible random factions for human seat.".into());
        }
        let counts: Vec<usize> = seat_pool
            .iter()
            .map(|f| resolved.iter().filter(|x| **x == Some(*f)).count())
            .collect();
        let least = counts.iter().copied().min().unwrap_or(0);
        let unused: Vec<Faction> = pool.iter().copied().filter(eligible).collect();
        let available: Vec<Faction> = if unused.is_empty() {
            seat_pool
                .iter()
                .zip(&counts)
                .filter(|(_, c)| **c == least)
                .map(|(f, _)| *f)
                .collect()
        } else {
            unused
        };
        let f = available[faction_choice_index(seed, slot, available.len())];
        resolved[slot] = Some(f);
        if let Some(at) = pool.iter().position(|x| *x == f) {
            pool.remove(at);
        }
    }
    Ok(resolved)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamSummary {
    /// The team id in the game (compacted, in player order).
    pub team: u32,
    /// The lobby's team number.
    pub lobby_team: u32,
    pub slots: Vec<usize>,
    /// The team's VP target (`scoring::team_target`).
    pub target: u32,
}

/// Teams in play with their members and VP target.
pub fn teams(l: &Lobby) -> Vec<TeamSummary> {
    let mut out: Vec<TeamSummary> = Vec::new();
    for slot in player_order(l) {
        let lobby_team = l.slots[slot].team;
        match out.iter_mut().find(|t| t.lobby_team == lobby_team) {
            Some(t) => t.slots.push(slot),
            None => out.push(TeamSummary {
                team: out.len() as u32,
                lobby_team,
                slots: vec![slot],
                target: 0,
            }),
        }
    }
    for t in &mut out {
        t.target = SOLO_VP_TARGET * t.slots.len().max(1) as u32;
    }
    out
}

/// The line under the Game choice: what each game is played to.
pub fn game_line(l: &Lobby) -> String {
    if l.blitz {
        return format!(
            "{} turns. The highest score wins.",
            legatum_core::blitz::TURN_LIMIT
        );
    }
    let ts = teams(l);
    match ts.first() {
        Some(first) if ts.iter().all(|t| t.target == first.target) => {
            format!("Play to {} VP.", first.target)
        }
        // Watching, no team is the watcher's.
        _ if l.observer => "Each team plays to its own VP target.".into(),
        _ => "Play to your team's VP target.".into(),
    }
}

/// Trim leading/trailing seat-name whitespace using the exact union of Rust `char::is_whitespace`
/// (which includes `U+0085`) and ECMAScript `String.prototype.trim` (which includes `U+FEFF`).
fn trim_seat_name(name: &str) -> &str {
    name.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}')
}

/// Problems that block starting the game.
pub fn problems(l: &Lobby) -> Vec<String> {
    let mut p = Vec::new();
    let actives: Vec<&Slot> = l.slots.iter().filter(|s| active(s)).collect();
    if actives.len() < MIN_SEATS {
        p.push("A game needs at least two empires.".into());
    }
    if actives.len() > MAX_PLAYERS {
        p.push(format!(
            "Choose up to {MAX_PLAYERS} empires to start this game."
        ));
    }
    if teams(l).len() < 2 {
        p.push("Everyone is on one team: put at least one empire on another team.".into());
    }
    if actives
        .iter()
        .any(|s| s.kind.human() && trim_seat_name(&s.name).is_empty())
    {
        p.push("Every human seat needs a name.".into());
    }
    if seed_value(&l.seed).is_none() {
        p.push("The map seed must be a whole number.".into());
    }
    p
}

/// Advice that does not block starting.
pub fn notes(l: &Lobby) -> Vec<String> {
    let Some(size) = l.map_size.id() else {
        return Vec::new();
    };
    let n = active_count(l);
    if size_fits(size, n) {
        return Vec::new();
    }
    let (_, _, min, max, _) = size.spec();
    let rec = if min == max {
        min.to_string()
    } else {
        format!("{min}-{max}")
    };
    // Watching, the empires are not the watcher's.
    let whose = if l.observer {
        "this game has"
    } else {
        "you have"
    };
    vec![format!(
        "{} maps suit {rec} empires; {whose} {n}. {} is recommended.",
        size.name(),
        recommended_size(n).name()
    )]
}

/// The game the lobby describes. Errs when `problems` is not empty.
pub fn build_setup(l: &Lobby) -> Result<GameSetup, String> {
    build_setup_with(l, None, false)
}

/// Build a `GameSetup` with optional owned-faction filtering for random human seats and optional
/// Hard+search (Training) propagation.
pub fn build_setup_with(
    l: &Lobby,
    owned: Option<&[Faction]>,
    allow_search: bool,
) -> Result<GameSetup, String> {
    if let Some(problem) = problems(l).into_iter().next() {
        return Err(problem);
    }
    let seed = seed_value(&l.seed).ok_or("The map seed must be a whole number.")?;
    let ts = teams(l);
    let factions = resolve_factions(l, seed, owned)?;
    let players = player_order(l)
        .into_iter()
        .map(|slot| {
            let s = &l.slots[slot];
            let team = ts
                .iter()
                .find(|t| t.slots.contains(&slot))
                .map_or(0, |t| t.team);
            let name = trim_seat_name(&s.name);
            let is_ai = s.kind == SlotKind::Ai;
            PlayerSetup {
                name: if name.is_empty() {
                    default_name(s.kind, slot)
                } else {
                    name.into()
                },
                faction: factions[slot].unwrap_or(Faction::ALL[0]),
                team: TeamId(team as u8),
                is_human: s.kind.human(),
                difficulty: if is_ai {
                    s.difficulty
                } else {
                    AiDifficulty::Normal
                },
                search: allow_search && is_ai && s.difficulty == AiDifficulty::Hard && s.search,
                experimental: false,
            }
        })
        .collect();
    let (width, height) = l.map_size.dimensions();
    let mut setup = GameSetup::standard(seed, [Faction::ALL[0], Faction::ALL[1]]);
    setup.rule_experiments.colonies = l.colonies && !l.blitz;
    setup.width = legatum_core::colonies::map_width(width, setup.rule_experiments.colonies);
    setup.height = height;
    setup.players = players;
    setup.turn_limit = None;
    setup.barbarians = true;
    setup.deals = true;
    setup.blitz = l.blitz;
    setup.industry = true;
    setup.rule_experiments.provinces = !l.blitz && l.provinces;
    setup.rule_experiments.limited_wars = !l.blitz && l.limited_wars;
    Ok(setup)
}

// The phone's seat helpers (`lobbySeats.ts`, `OpponentsPage.tsx::opponentsSummary`).

/// Teams are on when any two empires share one.
pub fn shared_teams(l: &Lobby) -> bool {
    team_order(l).len() < l.slots.len()
}

/// Team ids in order of first appearance.
fn team_order(l: &Lobby) -> Vec<u32> {
    let mut order = Vec::new();
    for s in &l.slots {
        if !order.contains(&s.team) {
            order.push(s.team);
        }
    }
    order
}

/// The number a team is shown with: 1, 2, 3 in order of first appearance.
pub fn team_label(l: &Lobby, team: u32) -> usize {
    let order = team_order(l);
    order
        .iter()
        .position(|t| *t == team)
        .map_or(order.len() + 1, |i| i + 1)
}

/// Every seat is an AI: the player watches.
pub fn watching_all(l: &Lobby) -> bool {
    l.slots.first().is_some_and(|s| s.kind != SlotKind::You)
}

/// The teams seat `seat` can join, in display order, then one unused id as a new team (`sheetTeams`).
pub fn sheet_teams(l: &Lobby, seat: usize) -> Vec<(u32, bool)> {
    let mut order = team_order(l);
    let mut fresh = 0u32;
    while order.contains(&fresh) {
        fresh += 1;
    }
    if (fresh as usize) < MAX_PLAYERS {
        order.push(fresh);
    }
    let used = |team: u32| l.slots.iter().any(|s| s.team == team);
    let own = l.slots.get(seat).map(|s| s.team);
    order
        .into_iter()
        .filter(|&t| {
            used(t)
                || l.slots
                    .iter()
                    .enumerate()
                    .any(|(i, s)| i != seat && Some(s.team) == own)
        })
        .map(|t| (t, !used(t)))
        .collect()
}

fn faction_name(f: Faction) -> &'static str {
    legatum_core::data::faction_name(f)
}

/// "5 random peoples", "Sparta, Rome and 3 random", with " · 3 teams" when teams are shared.
pub fn opponents_summary(l: &Lobby) -> String {
    let mut named = Vec::new();
    let mut random = 0;
    for s in l.slots.iter().skip(1) {
        match s.faction {
            FactionChoice::Random => random += 1,
            FactionChoice::Is(f) => named.push(faction_name(f)),
        }
    }
    let base = if named.is_empty() {
        format!(
            "{random} random {}",
            if random == 1 { "people" } else { "peoples" }
        )
    } else if random == 0 {
        match named.split_last() {
            Some((last, [])) => (*last).to_string(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        }
    } else {
        format!("{} and {random} random", named.join(", "))
    };
    if shared_teams(l) {
        let n = team_order(l).len();
        return format!("{base} · {n} {}", if n == 1 { "team" } else { "teams" });
    }
    base
}

/// The Blitz rule in two lines (`score.ts::blitzCardLines`).
pub fn blitz_lines() -> Vec<String> {
    use legatum_core::blitz::{START_SETTLERS, TECH_COST_PERCENT};
    use legatum_core::scoring::{
        SCORE_PER_BUILDING, SCORE_PER_CITIZEN, SCORE_PER_CITY, SCORE_PER_TECH, SCORE_PER_VP,
    };
    let research = if TECH_COST_PERCENT == 50 {
        "half".to_string()
    } else {
        format!("{TECH_COST_PERCENT}% of the price")
    };
    vec![
        format!(
            "Score: {} per city, {} per building, {} per technology, {} per population and {} per VP.",
            SCORE_PER_CITY, SCORE_PER_BUILDING, SCORE_PER_TECH, SCORE_PER_CITIZEN, SCORE_PER_VP
        ),
        format!(
            "Every empire starts with {START_SETTLERS} extra Settlers, and research costs {research}."
        ),
    ]
}

/// What a page needs to draw the lobby: the lobby and every line worked out from it.
pub fn page(l: &Lobby) -> Value {
    let mut standard = l.clone();
    standard.blitz = false;
    let mut blitz = l.clone();
    blitz.blitz = true;
    let seats: Vec<Value> = l
        .slots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            json!({
                "teamLabel": team_label(l, s.team),
                "teams": sheet_teams(l, i)
                    .into_iter()
                    .map(|(team, fresh)| json!({ "team": team, "label": team_label(l, team), "isNew": fresh }))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "lobby": l,
        "standardLine": game_line(&standard),
        "blitzLine": game_line(&blitz),
        "blitzLines": blitz_lines(),
        "notes": notes(l),
        "problems": problems(l),
        "empires": active_count(l),
        "mapLabel": l.map_size.label(),
        "opponents": opponents_summary(l),
        "sharedTeams": shared_teams(l),
        "teamCount": team_order(l).len(),
        "watching": watching_all(l),
        "seats": seats,
        "maxPlayers": MAX_PLAYERS,
        "minSeats": MIN_SEATS,
    })
}

/// One change to a lobby, as the page sends it.
#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
pub enum Change {
    SetSlot {
        seat: usize,
        patch: SlotPatchJson,
    },
    AddSlot,
    RemoveSlot {
        seat: usize,
    },
    SetDifficulty {
        level: AiDifficulty,
        #[serde(default)]
        search: bool,
    },
    SetMapSize {
        size: MapSizeId,
    },
    SetBlitz {
        on: bool,
    },
    SetColonies {
        on: bool,
    },
    SetProvinces {
        on: bool,
    },
    SetLimitedWars {
        on: bool,
    },
    SetSeed {
        seed: String,
    },
    /// Teams off: every empire back on its own team.
    TeamsOff,
}

/// `SlotPatch` as JSON.
#[derive(Debug, Default, Deserialize)]
pub struct SlotPatchJson {
    #[serde(default)]
    pub kind: Option<SlotKind>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub faction: Option<FactionChoice>,
    #[serde(default)]
    pub team: Option<u32>,
    #[serde(default)]
    pub difficulty: Option<AiDifficulty>,
    #[serde(default)]
    pub search: Option<bool>,
}

pub fn apply(l: &Lobby, change: Change) -> Lobby {
    match change {
        Change::SetSlot { seat, patch } => set_slot(
            l,
            seat,
            &SlotPatch {
                kind: patch.kind,
                name: patch.name,
                faction: patch.faction,
                team: patch.team,
                difficulty: patch.difficulty,
                search: patch.search,
            },
        ),
        Change::AddSlot => add_slot(l),
        Change::RemoveSlot { seat } => remove_slot(l, seat),
        Change::SetDifficulty { level, search } => set_difficulty_with_search(l, level, search),
        Change::SetMapSize { size } => set_map_size(l, size),
        Change::SetBlitz { on } => set_blitz(l, on),
        Change::SetColonies { on } => {
            let mut next = l.clone();
            next.colonies = on && !l.blitz;
            next
        }
        Change::SetProvinces { on } => set_provinces(l, on),
        Change::SetLimitedWars { on } => set_limited_wars(l, on),
        Change::SetSeed { seed } => {
            let mut next = l.clone();
            next.seed = seed.trim().to_string();
            next
        }
        Change::TeamsOff => {
            let mut next = l.clone();
            for (i, s) in next.slots.iter_mut().enumerate() {
                s.team = i as u32;
            }
            next
        }
    }
}

/// The lobby's JSON calls, for the native screens, web lobby, and parity tests:
/// - `{"m":"new","mode":"solo","seed":"…","level":"Hard","search":false}` → page
/// - `{"m":"apply","lobby":{…},"change":{"m":"set_map_size","size":"Small"}}` → page
/// - `{"m":"setup","lobby":{…},"owned":[…],"allow_search":false}` → GameSetup, its seed as text
pub fn lobby_call(request: &str) -> Result<String, String> {
    let req: Value = serde_json::from_str(request).map_err(|e| format!("bad request: {e}"))?;
    let field = |name: &str| {
        req.get(name)
            .cloned()
            .ok_or(format!("bad request: no {name}"))
    };
    let lobby = || -> Result<Lobby, String> {
        serde_json::from_value(field("lobby")?).map_err(|e| format!("bad lobby: {e}"))
    };
    let answer = match req.get("m").and_then(Value::as_str) {
        Some("new") => {
            let mode: LobbyMode =
                serde_json::from_value(field("mode")?).map_err(|e| format!("bad mode: {e}"))?;
            let seed = field("seed")?.as_str().unwrap_or_default().to_string();
            let level: AiDifficulty =
                serde_json::from_value(field("level")?).map_err(|e| format!("bad level: {e}"))?;
            let search = req.get("search").and_then(Value::as_bool).unwrap_or(false);
            page(&new_lobby_with_search(mode, seed, level, search))
        }
        Some("apply") => {
            let change: Change =
                serde_json::from_value(field("change")?).map_err(|e| format!("bad change: {e}"))?;
            page(&apply(&lobby()?, change))
        }
        Some("setup") => {
            let owned: Option<Vec<Faction>> = match req.get("owned") {
                Some(Value::Null) | None => None,
                Some(v) => {
                    Some(serde_json::from_value(v.clone()).map_err(|e| format!("bad owned: {e}"))?)
                }
            };
            let allow_search = req
                .get("allow_search")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mut setup =
                serde_json::to_value(build_setup_with(&lobby()?, owned.as_deref(), allow_search)?)
                    .map_err(|e| e.to_string())?;
            // As the web's setups carry it: a 64-bit seed is exact only as text.
            setup["seed"] = Value::String(setup["seed"].to_string());
            setup
        }
        _ => return Err("bad request: unknown method".into()),
    };
    Ok(answer.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solo() -> Lobby {
        new_lobby(LobbyMode::Solo, "12345".into(), AiDifficulty::Hard)
    }

    /// Athens is only the starting choice (#4173): the peoples' order, which the seeded draws read, is unchanged, so a seat
    /// set to any people, or to Random, gets the same rivals from a seed as before.
    #[test]
    fn athens_is_selected_first_and_the_seeded_draws_are_unchanged() {
        let host = new_lobby(LobbyMode::Host, "42".into(), AiDifficulty::Hard);
        assert_eq!(host.slots[0].faction, FactionChoice::Is(Faction::Athens));
        assert_eq!(host.slots[1].faction, FactionChoice::Is(Faction::India));
        assert_eq!(Faction::ALL[0], Faction::Switzerland);
        let drawn = |choice| {
            let patch = SlotPatch {
                faction: Some(choice),
                ..Default::default()
            };
            let setup = build_setup(&set_slot(&solo(), 0, &patch)).unwrap();
            setup.players.iter().map(|p| p.faction).collect::<Vec<_>>()
        };
        assert_eq!(
            drawn(FactionChoice::Is(Faction::Switzerland)),
            [
                Faction::Switzerland,
                Faction::Germany,
                Faction::Byzantium,
                Faction::Athens,
                Faction::Aztecs,
                Faction::Egypt
            ]
        );
        assert_eq!(
            drawn(FactionChoice::Random),
            [
                Faction::Sparta,
                Faction::Byzantium,
                Faction::India,
                Faction::Athens,
                Faction::Aztecs,
                Faction::Egypt
            ]
        );
    }

    #[test]
    fn a_new_solo_lobby_is_you_and_five_hard_ais_on_standard() {
        let l = solo();
        assert_eq!(l.slots.len(), 6);
        assert_eq!(l.slots[0].kind, SlotKind::You);
        assert!(
            l.slots[1..]
                .iter()
                .all(|s| s.kind == SlotKind::Ai && s.difficulty == AiDifficulty::Hard)
        );
        assert_eq!(l.slots[0].faction, FactionChoice::Is(Faction::Athens));
        assert_eq!(game_line(&l), "Play to 10 VP.");
        assert!(problems(&l).is_empty());
        let setup = build_setup(&l).unwrap();
        assert_eq!((setup.width, setup.height), (48, 32));
        assert_eq!(setup.players.len(), 6);
    }

    #[test]
    fn watching_says_no_team_or_empire_is_yours() {
        let ai = SlotPatch {
            kind: Some(SlotKind::Ai),
            ..Default::default()
        };
        let watch = set_slot(&solo(), 0, &ai);
        assert!(watch.observer && watching_all(&watch));
        // Two empires share a team: the targets differ.
        let team = SlotPatch {
            team: Some(watch.slots[0].team),
            ..Default::default()
        };
        let uneven = set_slot(&watch, 1, &team);
        assert_eq!(game_line(&uneven), "Each team plays to its own VP target.");
        let playing = set_slot(&solo(), 1, &team);
        assert_eq!(game_line(&playing), "Play to your team's VP target.");
        // One empire short of a Large map's 8.
        let short = |l: &Lobby| {
            let large = set_map_size(l, MapSizeId::Large);
            let last = large.slots.len() - 1;
            notes(&remove_slot(&large, last)).join(" ")
        };
        let note = short(&watch);
        assert!(note.contains("; this game has 7."), "{note}");
        let note = short(&solo());
        assert!(note.contains("; you have 7."), "{note}");
    }

    #[test]
    fn blitz_takes_the_small_map_and_standard_puts_it_back() {
        let blitz = set_blitz(&solo(), true);
        assert_eq!(blitz.map_size, MapSize::Id(MapSizeId::Small));
        assert_eq!(active_count(&blitz), 4);
        assert_eq!(game_line(&blitz), "40 turns. The highest score wins.");
        let back = set_blitz(&blitz, false);
        assert_eq!(back.map_size, MapSize::Id(MapSizeId::Standard));
        assert_eq!(active_count(&back), 6);
    }

    #[test]
    fn random_seats_draw_distinct_factions_and_never_a_beta_one() {
        let l = set_map_size(&solo(), MapSizeId::Large);
        let setup = build_setup(&l).unwrap();
        let mut seen: Vec<Faction> = setup.players.iter().map(|p| p.faction).collect();
        assert!(seen[1..].iter().all(|f| !BETA.contains(f)));
        seen.sort_by_key(|f| *f as u8);
        seen.dedup();
        assert_eq!(seen.len(), setup.players.len());
    }

    #[test]
    fn calls_round_trip_through_json() {
        let first: Value = serde_json::from_str(
            &lobby_call(r#"{"m":"new","mode":"solo","seed":"7","level":"Normal"}"#).unwrap(),
        )
        .unwrap();
        let request = json!({ "m": "apply", "lobby": first["lobby"], "change": { "m": "set_map_size", "size": "Small" } });
        let next: Value = serde_json::from_str(&lobby_call(&request.to_string()).unwrap()).unwrap();
        assert_eq!(next["empires"], 4);
        let setup = json!({ "m": "setup", "lobby": next["lobby"] });
        assert!(lobby_call(&setup.to_string()).is_ok());
    }

    #[test]
    fn remove_slot_guards_seat_zero_min_seats_and_out_of_bounds() {
        let l = solo();
        assert_eq!(remove_slot(&l, 0), l);
        assert_eq!(remove_slot(&l, 99), l);
        let mut two = l;
        while two.slots.len() > MIN_SEATS {
            let last = two.slots.len() - 1;
            two = remove_slot(&two, last);
        }
        assert_eq!(two.slots.len(), MIN_SEATS);
        assert_eq!(remove_slot(&two, 1), two);
        // Host rooms close seats without shifting indices.
        let host = new_lobby(LobbyMode::Host, "5".into(), AiDifficulty::Hard);
        let host = set_slot(
            &host,
            2,
            &SlotPatch {
                kind: Some(SlotKind::Human),
                name: Some("Bob".into()),
                ..Default::default()
            },
        );
        let closed = remove_slot(&host, 1);
        assert_eq!(closed.slots.len(), host.slots.len());
        assert_eq!(closed.slots[1].kind, SlotKind::Closed);
        assert_eq!(closed.slots[2], host.slots[2]);
    }

    #[test]
    fn set_map_size_preserves_custom_ais_humans_teams_and_host_slot_ids() {
        let full = add_slot(&add_slot(&solo()));
        assert_eq!(full.slots.len(), MAX_PLAYERS);

        // Customised AI seats stay, and notes warn.
        let mut custom = full.clone();
        for i in 1..MAX_PLAYERS {
            custom = set_slot(
                &custom,
                i,
                &if i % 2 == 1 {
                    SlotPatch {
                        faction: Some(FactionChoice::Is(Faction::Celts)),
                        ..Default::default()
                    }
                } else {
                    SlotPatch {
                        name: Some("Rival".into()),
                        ..Default::default()
                    }
                },
            );
        }
        let small_custom = set_map_size(&custom, MapSizeId::Small);
        assert_eq!(active_count(&small_custom), MAX_PLAYERS);
        assert_eq!(notes(&small_custom).len(), 1);

        // Never trim away the last seat of a second team.
        let mut two_teams = full;
        for i in 1..MAX_PLAYERS {
            two_teams = set_slot(
                &two_teams,
                i,
                &SlotPatch {
                    team: Some(if i < 4 { 0 } else { 1 }),
                    ..Default::default()
                },
            );
        }
        let small_teams = set_map_size(&two_teams, MapSizeId::Small);
        assert_eq!(active_count(&small_teams), 4);
        assert_eq!(teams(&small_teams).len(), 2);
        assert!(problems(&small_teams).is_empty());

        // Host rooms close trimmed AI seats and reopen them when raising.
        let host = set_map_size(
            &new_lobby(LobbyMode::Host, "1".into(), AiDifficulty::Hard),
            MapSizeId::Large,
        );
        assert_eq!(host.slots.len(), MAX_PLAYERS);
        let small_host = set_map_size(&host, MapSizeId::Small);
        assert_eq!(small_host.slots.len(), MAX_PLAYERS);
        assert!(
            small_host.slots[4..]
                .iter()
                .all(|s| s.kind == SlotKind::Closed)
        );
        assert_eq!(small_host.slots[1].kind, SlotKind::Human);
        let back_host = set_map_size(&small_host, MapSizeId::Standard);
        assert_eq!(active_count(&back_host), 6);
        assert_eq!(back_host.slots[4].kind, SlotKind::Ai);
        assert_eq!(back_host.slots[5].kind, SlotKind::Ai);
    }

    #[test]
    fn set_blitz_keeps_manual_changes_when_switching_back_to_standard() {
        let blitz = set_blitz(&solo(), true);
        let changed = set_blitz(&set_map_size(&blitz, MapSizeId::Large), false);
        assert_eq!(changed.map_size, MapSize::Id(MapSizeId::Large));
        assert!(!changed.blitz);
        let fewer = set_blitz(&remove_slot(&blitz, blitz.slots.len() - 1), false);
        assert_eq!(fewer.map_size, MapSize::Id(MapSizeId::Small));
        assert_eq!(fewer.slots.len(), blitz.slots.len() - 1);
    }

    #[test]
    fn hard_search_flag_propagates_to_added_and_reopened_ai_seats() {
        let mut training = solo();
        training.search = true;
        for s in &mut training.slots {
            if s.kind == SlotKind::Ai {
                s.search = true;
            }
        }
        let added = add_slot(&training);
        assert!(added.slots.last().unwrap().search);
        let raised = set_map_size(&set_map_size(&training, MapSizeId::Small), MapSizeId::Large);
        assert!(raised.slots.iter().skip(1).all(|s| s.search));

        // Reopening closed host seats preserves Hard+search.
        let mut host = new_lobby(LobbyMode::Host, "9".into(), AiDifficulty::Hard);
        host.search = true;
        let host = set_map_size(&set_map_size(&host, MapSizeId::Large), MapSizeId::Small);
        let reopened = set_map_size(&host, MapSizeId::Standard);
        assert!(reopened.slots[4].search && reopened.slots[5].search);

        // Non-Hard lobbies never propagate search.
        let mut normal = new_lobby(LobbyMode::Solo, "9".into(), AiDifficulty::Normal);
        normal.search = true;
        assert!(!add_slot(&normal).slots.last().unwrap().search);
    }

    #[test]
    fn new_set_difficulty_set_slot_and_build_setup_support_training_and_owned_factions() {
        // `new` with Hard+search sets search on lobby and AI seats only; non-Hard ignores search.
        let training =
            new_lobby_with_search(LobbyMode::Solo, "42".into(), AiDifficulty::Hard, true);
        assert!(training.search);
        assert!(!training.slots[0].search);
        assert!(training.slots[1..].iter().all(|s| s.search));
        let non_hard =
            new_lobby_with_search(LobbyMode::Solo, "42".into(), AiDifficulty::Normal, true);
        assert!(!non_hard.search);
        assert!(non_hard.slots.iter().all(|s| !s.search));

        // `set_difficulty_with_search` sets or clears search on the lobby and AI seats.
        let back_to_hard = set_difficulty_with_search(&training, AiDifficulty::Hard, false);
        assert!(!back_to_hard.search);
        assert!(back_to_hard.slots.iter().all(|s| !s.search));
        let re_enabled = set_difficulty_with_search(&back_to_hard, AiDifficulty::Hard, true);
        assert!(re_enabled.search);
        assert!(re_enabled.slots[1..].iter().all(|s| s.search));

        // `SlotPatch` can override per-seat difficulty and search, and out-of-bounds is a no-op.
        let patched = set_slot(
            &re_enabled,
            2,
            &SlotPatch {
                difficulty: Some(AiDifficulty::Easy),
                search: Some(false),
                ..Default::default()
            },
        );
        assert_eq!(patched.slots[2].difficulty, AiDifficulty::Easy);
        assert!(!patched.slots[2].search);
        assert_eq!(set_slot(&patched, 99, &SlotPatch::default()), patched);

        // `build_setup_with` emits search only when `allow_search` is true.
        let setup_allowed = build_setup_with(&patched, None, true).unwrap();
        assert!(!setup_allowed.players[0].search);
        assert!(setup_allowed.players[1].search);
        assert!(!setup_allowed.players[2].search);
        let setup_disallowed = build_setup_with(&patched, None, false).unwrap();
        assert!(setup_disallowed.players.iter().all(|p| !p.search));

        // Owned-faction filtering restricts human Random seats while leaving AI seats free.
        let starters = [
            Faction::Switzerland,
            Faction::India,
            Faction::Germany,
            Faction::Sparta,
            Faction::Athens,
            Faction::Aztecs,
        ];
        let mut saw_non_starter_ai = false;
        for seed in 1..=40u64 {
            let l = set_slot(
                &new_lobby(LobbyMode::Solo, seed.to_string(), AiDifficulty::Hard),
                0,
                &SlotPatch {
                    faction: Some(FactionChoice::Random),
                    ..Default::default()
                },
            );
            let s = build_setup_with(&l, Some(&starters), false).unwrap();
            assert!(starters.contains(&s.players[0].faction));
            if s.players[1..]
                .iter()
                .any(|p| !starters.contains(&p.faction))
            {
                saw_non_starter_ai = true;
            }
        }
        assert!(saw_non_starter_ai);

        // More than 6 Random human seats repeat starters deterministically without panicking.
        let mut eight_humans = set_map_size(
            &new_lobby(LobbyMode::Host, "11".into(), AiDifficulty::Hard),
            MapSizeId::Large,
        );
        for i in 0..MAX_PLAYERS {
            eight_humans = set_slot(
                &eight_humans,
                i,
                &SlotPatch {
                    kind: Some(if i == 0 {
                        SlotKind::You
                    } else {
                        SlotKind::Human
                    }),
                    faction: Some(FactionChoice::Random),
                    team: Some(i as u32),
                    ..Default::default()
                },
            );
        }
        let first = build_setup_with(&eight_humans, Some(&starters), false).unwrap();
        let second = build_setup_with(&eight_humans, Some(&starters), false).unwrap();
        assert_eq!(first.players.len(), MAX_PLAYERS);
        assert!(first.players.iter().all(|p| starters.contains(&p.faction)));
        assert_eq!(
            first.players.iter().map(|p| p.faction).collect::<Vec<_>>(),
            second.players.iter().map(|p| p.faction).collect::<Vec<_>>()
        );

        // Empty owned slice returns a clean error instead of panicking.
        assert!(build_setup_with(&eight_humans, Some(&[]), false).is_err());

        // JSON `lobby_call` round-trips optional `search`, `owned`, and `allow_search`.
        let created: Value = serde_json::from_str(
            &lobby_call(r#"{"m":"new","mode":"solo","seed":"19","level":"Hard","search":true}"#)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(created["lobby"]["search"], true);
        let setup_json: Value = serde_json::from_str(
            &lobby_call(
                &json!({
                    "m": "setup",
                    "lobby": created["lobby"],
                    "owned": starters,
                    "allow_search": true,
                })
                .to_string(),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(setup_json["players"][1]["search"], true);
    }

    #[test]
    fn seat_name_trimming_handles_nel_and_bom() {
        let base = new_lobby(LobbyMode::Solo, "42".into(), AiDifficulty::Hard);
        for blank in ["\u{0085}", "\u{FEFF}", " \u{0085}\u{FEFF}\t "] {
            let l = set_slot(
                &base,
                0,
                &SlotPatch {
                    name: Some(blank.into()),
                    ..Default::default()
                },
            );
            assert_eq!(problems(&l), vec!["Every human seat needs a name."]);
            assert_eq!(
                build_setup(&l).unwrap_err(),
                "Every human seat needs a name."
            );
        }

        for (raw, expected) in [
            ("\u{FEFF}Alice\u{FEFF}", "Alice"),
            ("\u{0085}Bob\u{0085}", "Bob"),
            (" \u{FEFF}\u{0085}Cara\u{0085}\u{FEFF} ", "Cara"),
        ] {
            let l = set_slot(
                &base,
                0,
                &SlotPatch {
                    name: Some(raw.into()),
                    ..Default::default()
                },
            );
            assert!(problems(&l).is_empty());
            assert_eq!(build_setup(&l).unwrap().players[0].name, expected);
        }
    }

    #[test]
    fn industry_is_standard_even_in_old_lobbies_and_spectator_games() {
        let mut old = serde_json::to_value(solo()).unwrap();
        old["industry"] = false.into();
        let mut lobby: Lobby = serde_json::from_value(old).unwrap();
        assert!(build_setup(&lobby).unwrap().industry);
        for slot in &mut lobby.slots {
            slot.kind = SlotKind::Ai;
        }
        assert!(build_setup(&lobby).unwrap().industry);
    }

    #[test]
    fn colonies_extend_only_standard_games() {
        let base = solo();
        let normal = build_setup(&base).unwrap();
        assert!(!normal.rule_experiments.colonies);
        let on = apply(&base, Change::SetColonies { on: true });
        let setup = build_setup(&on).unwrap();
        assert_eq!(setup.width, normal.width + legatum_core::colonies::WIDTH);
        assert!(setup.rule_experiments.colonies);
        let blitz = set_blitz(&on, true);
        assert!(!blitz.colonies);
        assert!(!apply(&blitz, Change::SetColonies { on: true }).colonies);
        assert_eq!(
            build_setup(&apply(&on, Change::SetColonies { on: false })).unwrap(),
            normal
        );
    }

    #[test]
    fn blitz_clears_provinces_but_keeps_industry() {
        let base = solo();
        let all = set_provinces(&base, true);
        assert!(all.provinces);
        let std_setup = build_setup(&all).unwrap();
        assert!(std_setup.industry);
        assert!(std_setup.rule_experiments.provinces);

        let resized = set_map_size(&all, MapSizeId::Large);
        assert!(resized.provinces);

        let blitz = set_blitz(&all, true);
        assert!(blitz.blitz && !blitz.provinces);
        let tried = set_provinces(&blitz, true);
        assert!(!tried.provinces);
        let blitz_setup = build_setup(&tried).unwrap();
        assert!(blitz_setup.blitz);
        assert!(blitz_setup.industry);
        assert!(build_setup(&set_blitz(&blitz, false)).unwrap().industry);
        assert!(!blitz_setup.rule_experiments.provinces);
    }
}
