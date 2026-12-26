//! What travels between the phone and the relay (`plans/online-play.md`), ported from the web's `app/src/net/tunnel.ts`,
//! `roomName.ts`, `joinCode.ts`, `platform/relayLobby.ts` and the refusals in `net/browserHost.ts`: the host tunnel's
//! binary frames, the `chunk` messages that carry long texts to a guest and their reassembly, the listed name of a
//! room, the lobby's rows and the relay's refusals in the host's words.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const KIND_OPEN: u8 = 0;
pub const KIND_DATA: u8 = 1;
pub const KIND_CLOSE: u8 = 2;
pub const KIND_STATUS: u8 = 3;
pub const KIND_SUMMARY: u8 = 4;
pub const KIND_BYE: u8 = 5;
/// Host keepalive: the relay ignores it, and the traffic keeps the tunnel open.
pub const KIND_PING: u8 = 6;

/// Guest-bound texts longer than this many UTF-8 bytes travel as `chunk` messages.
pub const CHUNK_BYTES: usize = 256 * 1024;
/// A reassembled message over this many bytes, or of more pieces, is dropped (`relaySocket.ts`).
const MAX_REASSEMBLED: usize = 16 * 1024 * 1024;
const MAX_PIECES: u64 = 1024;

/// Bumped on any incompatible change to the relay contract or the game protocol (`ONLINE_PROTOCOL`).
pub const ONLINE_PROTOCOL: u32 = 1;

/// `[conn u32 big-endian][kind u8][payload]`.
pub fn encode_frame(conn: u32, kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + payload.len());
    out.extend_from_slice(&conn.to_be_bytes());
    out.push(kind);
    out.extend_from_slice(payload);
    out
}

/// A frame's connection, kind and payload; None for one too short to have a header.
pub fn decode_frame(bytes: &[u8]) -> Option<(u32, u8, &[u8])> {
    if bytes.len() < 5 {
        return None;
    }
    let conn = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    Some((conn, bytes[4], &bytes[5..]))
}

/// Splits a text longer than `limit` UTF-8 bytes, on character boundaries, into `chunk` messages; a shorter text
/// passes through as it is.
pub fn chunk_text(text: &str, id: u32, limit: usize) -> Vec<String> {
    if text.len() <= limit {
        return vec![text.to_string()];
    }
    let mut pieces = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let mut end = start.saturating_add(limit).min(text.len());
        while end > start && !text.is_char_boundary(end) {
            end -= 1;
        }
        if end == start {
            end = text[start..]
                .chars()
                .next()
                .map_or(text.len(), |c| start + c.len_utf8());
        }
        pieces.push(&text[start..end]);
        start = end;
    }
    let n = pieces.len();
    pieces
        .into_iter()
        .enumerate()
        .map(|(i, data)| {
            // "type" first, as the web host writes it: readers spot a chunk from its first bytes.
            let data = serde_json::to_string(data).expect("a string serializes");
            format!(r#"{{"type":"chunk","id":{id},"i":{i},"n":{n},"data":{data}}}"#)
        })
        .collect()
}

/// Puts a guest's `chunk` messages back together (`app/src/relaySocket.ts`): anything else passes through.
#[derive(Default)]
pub struct Reassembly {
    /// The message being collected: its id, piece count, the pieces so far.
    current: Option<(u64, u64, String, u64)>,
}

#[derive(Deserialize)]
struct Chunk {
    #[serde(rename = "type")]
    kind: String,
    id: u64,
    i: u64,
    n: u64,
    data: String,
}

impl Reassembly {
    /// The whole message this text completes, if any.
    pub fn take(&mut self, text: &str) -> Option<String> {
        // Cheap test first: a view is megabytes and never a chunk itself.
        if !text.starts_with("{\"type\":\"chunk\"") {
            return Some(text.to_string());
        }
        let Ok(chunk) = serde_json::from_str::<Chunk>(text) else {
            return Some(text.to_string());
        };
        if chunk.kind != "chunk" {
            return Some(text.to_string());
        }
        if chunk.n == 0 || chunk.n > MAX_PIECES || chunk.i >= chunk.n {
            self.current = None;
            return None;
        }
        if chunk.i == 0 {
            self.current = Some((chunk.id, chunk.n, String::new(), 0));
        }
        let Some((id, n, text, next)) = &mut self.current else {
            return None;
        };
        if *id != chunk.id || *n != chunk.n || *next != chunk.i {
            self.current = None;
            return None;
        }
        text.push_str(&chunk.data);
        *next += 1;
        if text.len() > MAX_REASSEMBLED {
            self.current = None;
            return None;
        }
        if *next == *n {
            return self.current.take().map(|(_, _, text, _)| text);
        }
        None
    }

    pub fn reset(&mut self) {
        self.current = None;
    }
}

const ADJECTIVES: [&str; 16] = [
    "Amber", "Bronze", "Cedar", "Cobalt", "Copper", "Crimson", "Golden", "Granite", "Indigo",
    "Ivory", "Jade", "Marble", "Olive", "Saffron", "Silver", "Scarlet",
];
const NOUNS: [&str; 16] = [
    "Banner", "Bridge", "Citadel", "Compass", "Delta", "Forum", "Garden", "Harbour", "Highland",
    "Lantern", "Meadow", "Oasis", "Ridge", "River", "Steppe", "Valley",
];
const ID_ALPHABET: &str = "abcdefghijkmnpqrstuvwxyz23456789";

/// The name the game list shows for the room with this id (`listedName` in `infra/relay/src/shared.ts`).
pub fn listed_room_name(room: &str) -> String {
    let chars: Vec<char> = room.chars().collect();
    let at = |i: usize| chars.get(i).and_then(|c| ID_ALPHABET.find(*c)).unwrap_or(0);
    let tag = (at(2) * 32 + at(3)) % 100;
    format!(
        "{} {} {tag:02}",
        ADJECTIVES[at(0) % ADJECTIVES.len()],
        NOUNS[at(1) % NOUNS.len()]
    )
}

pub const JOIN_CODE_MIN: usize = 4;
pub const JOIN_CODE_MAX: usize = 12;

/// What the host typed as a private code, with anything that is not a letter or digit dropped.
pub fn typed_join_code(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .take(JOIN_CODE_MAX)
        .collect()
}

/// Why the host's code cannot be used, or None (an empty code means an open game).
pub fn join_code_problem(code: &str) -> Option<String> {
    (!code.is_empty() && code.len() < JOIN_CODE_MIN)
        .then(|| format!("A private code needs at least {JOIN_CODE_MIN} letters or digits."))
}

pub const DEFAULT_PLAYER_NAME: &str = "A Legatum player";
pub const MAX_PLAYER_NAME: usize = 40;

/// The name the player goes by: trimmed, at most 40 characters, the default when empty.
pub fn player_name(typed: &str) -> String {
    let name: String = typed.trim().chars().take(MAX_PLAYER_NAME).collect();
    let name = name.trim().to_string();
    if name.is_empty() {
        DEFAULT_PLAYER_NAME.into()
    } else {
        name
    }
}

/// This build, as the lobby compares it: the label, the rules version and the protocol.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub build: String,
    /// This engine's rules and protocol unless the config says otherwise.
    #[serde(default = "rules_version")]
    pub rules_version: u32,
    #[serde(default = "online_protocol")]
    pub protocol: u32,
}

fn rules_version() -> u32 {
    legatum_core::RULES_VERSION
}

fn online_protocol() -> u32 {
    ONLINE_PROTOCOL
}

/// One hosted game in the list (`RoomInfo`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RoomInfo {
    pub room: String,
    pub name: String,
    pub build: String,
    pub rules_version: u32,
    pub protocol: u32,
    pub players: u32,
    pub humans: u32,
    pub open_seats: u32,
    pub playing: bool,
    pub turn: u32,
    pub locked: bool,
}

/// The rooms of a `GET /lobby` answer, newest first as the relay sends them; None when it cannot be read.
pub fn parse_lobby(body: &str) -> Option<Vec<RoomInfo>> {
    let body: Value = serde_json::from_str(body).ok()?;
    let rooms = body.get("rooms")?.as_array()?;
    let num = |v: &Value, k: &str| {
        v.get(k)
            .and_then(Value::as_f64)
            .map_or(0, |n| n.max(0.0) as u32)
    };
    let text = |v: &Value, k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    Some(
        rooms
            .iter()
            .filter(|r| r.get("room").is_some_and(Value::is_string))
            .map(|r| {
                let room = text(r, "room");
                RoomInfo {
                    name: {
                        let n = text(r, "name");
                        if n.is_empty() {
                            listed_room_name(&room)
                        } else {
                            n
                        }
                    },
                    room,
                    build: text(r, "build"),
                    rules_version: num(r, "rules_version"),
                    protocol: num(r, "protocol"),
                    players: num(r, "players"),
                    humans: num(r, "humans"),
                    open_seats: num(r, "open_seats"),
                    playing: r.get("phase").and_then(Value::as_str) == Some("playing"),
                    turn: num(r, "turn"),
                    locked: r.get("locked") == Some(&Value::Bool(true)),
                }
            })
            .collect(),
    )
}

/// Why this build cannot join the game, in plain words; None when it can (`versionProblem`).
pub fn version_problem(room: &RoomInfo, mine: &Version) -> Option<String> {
    if !room.build.is_empty() && !mine.build.is_empty() && room.build != mine.build {
        return Some(format!(
            "This game is on version {} and you have {}. Update the older one to play together.",
            room.build, mine.build
        ));
    }
    if room.build != mine.build
        || room.rules_version != mine.rules_version
        || room.protocol != mine.protocol
    {
        return Some(
            "This game is on a different version from yours. Update both to the newest to play together.".into(),
        );
    }
    None
}

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// "2 players · 1 open seat", or "4 players · Full".
pub fn seats_text(room: &RoomInfo) -> String {
    let seats = if room.open_seats > 0 {
        plural(room.open_seats, "open seat", "open seats")
    } else {
        "Full".into()
    };
    format!("{} · {seats}", plural(room.players, "player", "players"))
}

/// "Turn 12", or "Waiting in lobby".
pub fn phase_text(room: &RoomInfo) -> String {
    if room.playing {
        format!("Turn {}", room.turn)
    } else {
        "Waiting in lobby".into()
    }
}

/// Why the relay would not list a room (`RefusalKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    TooFast,
    TooMany,
    Network,
    Full,
    Closed,
    Offline,
    Other,
}

/// Live rooms one internet address may hold (`MAX_ROOMS_PER_IP` on the relay; only the wording uses it).
const MAX_ROOMS_PER_ADDRESS: u32 = 2;

pub(crate) fn minutes(retry_after_s: Option<u32>) -> Option<u32> {
    retry_after_s.map(|s| s.div_ceil(60).max(1))
}

impl Refusal {
    /// The relay's answer to `POST /rooms` (status 0: it could not be reached).
    pub fn of(
        status: u16,
        error: Option<&str>,
        retry_after: Option<&str>,
    ) -> (Refusal, Option<u32>) {
        let error = error.unwrap_or_default().to_lowercase();
        match status {
            0 => (Refusal::Offline, None),
            429 => {
                let secs = retry_after
                    .map(str::trim)
                    .filter(|s| {
                        !s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit())
                    })
                    .and_then(|s| s.parse().ok());
                if secs.is_some() || error.contains("too quickly") || error.contains("too fast") {
                    (Refusal::TooFast, secs)
                } else if error.contains("from your network") {
                    (Refusal::Network, None)
                } else if error.contains("game open") || error.contains("games open") {
                    (Refusal::TooMany, None)
                } else {
                    (Refusal::Other, None)
                }
            }
            503 if error.contains("paused") => (Refusal::Closed, None),
            503 => (Refusal::Full, None),
            _ => (Refusal::Other, None),
        }
    }

    /// What the host reads: what happened and the one next step (`refusalMessage`).
    pub fn message(self, retry_after_s: Option<u32>) -> String {
        match self {
            Refusal::TooFast => match minutes(retry_after_s) {
                None => "You have opened too many games lately. Try again in a few minutes.".into(),
                Some(m) => format!(
                    "You have opened too many games lately. Try again in {m} {}.",
                    if m == 1 { "minute" } else { "minutes" }
                ),
            },
            Refusal::TooMany => format!(
                "Your internet connection already has {MAX_ROOMS_PER_ADDRESS} games open. Close one before hosting another."
            ),
            Refusal::Network => {
                "Too many games are open from your network. Try again later.".into()
            }
            Refusal::Full => "The game list is full right now. Try again in a few minutes.".into(),
            Refusal::Closed => "Hosting new games is paused. Try again later.".into(),
            Refusal::Offline => {
                "Could not open your game. Check your internet connection and try again.".into()
            }
            Refusal::Other => "Could not open your game. Try again.".into(),
        }
    }

    /// Host a game's sub-line after this refusal (`retryLine`).
    pub fn retry_line(self, retry_after_s: Option<u32>) -> String {
        match self {
            Refusal::TooFast => match minutes(retry_after_s) {
                None => "Try again in a few minutes".into(),
                Some(m) => format!(
                    "Try again in {m} {}",
                    if m == 1 { "minute" } else { "minutes" }
                ),
            },
            Refusal::TooMany => "Close one of your games first".into(),
            Refusal::Closed => "Paused for now".into(),
            Refusal::Network => "Too many from your network".into(),
            _ => "Try again".into(),
        }
    }

    /// A running game the relay will not list again yet: the app keeps trying by itself, so the line asks nothing.
    pub fn relisting_line(retry_after_s: Option<u32>) -> String {
        let m = minutes(Some(retry_after_s.unwrap_or(30))).unwrap_or(1);
        format!(
            "Your game is not on the game list right now. Trying again in {m} {}.",
            if m == 1 { "minute" } else { "minutes" }
        )
    }

    /// Pressing Host a game again at once cannot work, so it is not the page's next action.
    pub fn retry_would_fail(self) -> bool {
        matches!(
            self,
            Refusal::TooFast | Refusal::TooMany | Refusal::Network | Refusal::Closed
        )
    }
}

/// `https://relay` → `wss://relay`; `http` → `ws` (a relay run locally).
pub fn ws_base(relay: &str) -> String {
    let relay = relay.trim_end_matches('/');
    if let Some(rest) = relay.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = relay.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        relay.to_string()
    }
}

/// A room id or host key as it goes into a URL: they are URL-safe already, anything else is escaped.
pub fn url_part(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_carry_the_connection_kind_and_text() {
        let frame = encode_frame(258, KIND_DATA, "héllo".as_bytes());
        assert_eq!(&frame[..5], &[0, 0, 1, 2, 1]);
        let (conn, kind, payload) = decode_frame(&frame).unwrap();
        assert_eq!((conn, kind, payload), (258, KIND_DATA, "héllo".as_bytes()));
        assert!(decode_frame(&[0, 0, 0, 1]).is_none());
        assert_eq!(encode_frame(0, KIND_PING, &[]), vec![0, 0, 0, 0, 6]);
    }

    #[test]
    fn long_texts_split_on_characters_and_come_back_whole() {
        let text = "aé€😀".repeat(5000);
        let pieces = chunk_text(&text, 7, 1000);
        assert!(pieces.len() > 20);
        let mut again = Reassembly::default();
        let mut whole = None;
        for p in &pieces {
            assert!(whole.is_none());
            whole = again.take(p);
        }
        assert_eq!(whole.as_deref(), Some(text.as_str()));
        assert_eq!(chunk_text("short", 1, 1000), vec!["short".to_string()]);
        assert_eq!(
            again.take("{\"type\":\"pong\"}").as_deref(),
            Some("{\"type\":\"pong\"}")
        );
        // A piece out of order drops the message rather than deliver a wrong one.
        let mut broken = Reassembly::default();
        assert!(broken.take(&pieces[0]).is_none());
        assert!(broken.take(&pieces[2]).is_none());
        assert!(broken.take(&pieces[1]).is_none());
    }

    #[test]
    fn rooms_are_named_as_the_relay_names_them() {
        // The values app/src/net/roomName.test.ts checks.
        assert_eq!(listed_room_name("abcdefghijkmnpqr"), "Amber Bridge 67");
        assert_eq!(listed_room_name("99999999"), "Scarlet Valley 23");
    }

    #[test]
    fn codes_and_names_are_cleaned_as_typed() {
        assert_eq!(typed_join_code("ab-c d 12345678901"), "abcd12345678");
        assert_eq!(
            join_code_problem("abc").as_deref(),
            Some("A private code needs at least 4 letters or digits.")
        );
        assert_eq!(join_code_problem(""), None);
        assert_eq!(player_name("   "), DEFAULT_PLAYER_NAME);
        assert_eq!(player_name(&"x".repeat(60)).len(), 40);
    }

    #[test]
    fn the_lobby_is_read_and_versions_compared() {
        let body = r#"{"rooms":[{"room":"abcdefgh23","name":"Amber Banner 00","build":"Version 1.2.3","rules_version":90,"protocol":1,"players":6,"humans":2,"open_seats":1,"phase":"staging","turn":0,"updated_ms":1,"locked":true},{"bad":1}]}"#;
        let rooms = parse_lobby(body).unwrap();
        assert_eq!(rooms.len(), 1);
        assert!(rooms[0].locked);
        assert_eq!(seats_text(&rooms[0]), "6 players · 1 open seat");
        assert_eq!(phase_text(&rooms[0]), "Waiting in lobby");
        let mine = Version {
            build: "Version 1.2.3".into(),
            rules_version: 90,
            protocol: 1,
        };
        assert_eq!(version_problem(&rooms[0], &mine), None);
        let older = Version {
            build: "Version 1.2.2".into(),
            ..mine.clone()
        };
        assert_eq!(
            version_problem(&rooms[0], &older).unwrap(),
            "This game is on version Version 1.2.3 and you have Version 1.2.2. Update the older one to play together."
        );
        assert!(parse_lobby("not json").is_none());
    }

    #[test]
    fn refusals_are_told_in_the_hosts_words() {
        let (r, s) = Refusal::of(429, Some("You are opening games too quickly."), Some("90"));
        assert_eq!(r, Refusal::TooFast);
        assert_eq!(r.retry_line(s), "Try again in 2 minutes");
        assert!(r.retry_would_fail());
        assert_eq!(
            Refusal::of(429, Some("You already have 2 games open."), None).0,
            Refusal::TooMany
        );
        assert_eq!(
            Refusal::of(503, Some("Hosting new games is paused."), None).0,
            Refusal::Closed
        );
        assert_eq!(Refusal::of(503, Some("full"), None).0, Refusal::Full);
        assert_eq!(Refusal::of(0, None, None).0, Refusal::Offline);
        assert_eq!(ws_base("https://relay.example/"), "wss://relay.example");
        assert_eq!(url_part("ab c"), "ab%20c");
    }
}
