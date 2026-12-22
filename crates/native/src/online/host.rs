//! Hosting on this phone: the game runs here, in the engine's online host (`legatum_wasm::host::net::NetHost`, the
//! same one the website's host tab runs as WebAssembly), and guests reach it through one tunnel to the relay. This
//! is the web's `app/src/net/browserHost.ts` less its I/O: frames in and out, chunking, the status and lobby row
//! pushed when they change, and the host's own seat as the one local connection. The room's settings are the
//! shared lobby rules (`legatum_client::lobby`, host mode), sent to the engine as its room config
//! (`app/src/staging.ts::configFromLobby`).

use super::wire::{
    CHUNK_BYTES, KIND_BYE, KIND_CLOSE, KIND_DATA, KIND_OPEN, KIND_PING, KIND_STATUS, KIND_SUMMARY,
    chunk_text, decode_frame, encode_frame,
};
use legatum_client::lobby::{Lobby, MapSize, SlotKind};
use legatum_wasm::host::net::NetHost;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Guest messages over this are refused, as on the relay.
const MAX_GUEST_MESSAGE: usize = 64 * 1024;
pub const TUNNEL_PING_MS: f64 = 20_000.0;
pub const MIN_BACKOFF_MS: f64 = 1000.0;
pub const MAX_BACKOFF_MS: f64 = 30_000.0;

/// The engine's room config for a host-mode lobby (`configFromLobby`).
pub fn room_config(lobby: &Lobby) -> Value {
    let (width, height) = match lobby.map_size {
        MapSize::Id(id) => {
            let spec = id.spec();
            (spec.0, spec.1)
        }
        MapSize::Custom { width, height } => (width, height),
    };
    let seats: Vec<Value> = lobby
        .slots
        .iter()
        .map(|s| {
            let kind = match s.kind {
                SlotKind::You => "host",
                SlotKind::Human => "open",
                SlotKind::Ai => "ai",
                SlotKind::Closed => "closed",
            };
            let ai = s.kind == SlotKind::Ai;
            let mut seat = json!({
                "kind": kind,
                "name": s.name,
                "faction": s.faction,
                "team": s.team,
                "difficulty": if ai { lobby.difficulty } else { s.difficulty },
            });
            if ai && lobby.search {
                seat["search"] = Value::Bool(true);
            }
            seat
        })
        .collect();
    let mut config = json!({
        "seed": lobby.seed,
        "width": width,
        "height": height,
        "turn_limit": Value::Null,
        // Deals are on in every new game, online too.
        "deals": true,
        "seats": seats,
    });
    if let Some(t) = lobby.turn_timer_seconds.filter(|t| *t > 0) {
        config["turn_timer_seconds"] = json!(t);
    }
    config
}

/// What the host's engine produced for the phone: tunnel frames, and texts for the host's own seat.
#[derive(Default)]
pub struct Pumped {
    pub frames: Vec<Vec<u8>>,
    pub local: Vec<String>,
    /// The engine ended the host's own connection.
    pub local_closed: bool,
}

pub struct HostSide {
    pub net: NetHost,
    /// The host's own seat's connection to its engine.
    pub local: Option<u64>,
    /// The room on the relay, and the key that opens its tunnel.
    pub room: Option<String>,
    pub key: Option<String>,
    /// The tunnel is open now.
    pub tunnel_open: bool,
    /// The tunnel opened at least once since it was last asked for (else the relay may have forgotten the room).
    pub tunnel_opened: bool,
    pub backoff_ms: f64,
    pub last_ping: f64,
    pub last_tick: f64,
    pushed_status: String,
    pushed_summary: String,
    /// Relay connection → engine connection, and back; chunk ids per relay connection.
    guests: BTreeMap<u32, u64>,
    guest_of: BTreeMap<u64, u32>,
    chunk_ids: BTreeMap<u32, u32>,
    /// The room's settings, edited through the shared lobby rules.
    pub lobby: Lobby,
    /// The private code (4 to 12 letters or digits), or empty for an open game. It stays in the engine and here.
    pub code: String,
    /// The game's latest save (each change), for "Save" on this phone.
    pub save: Option<String>,
}

impl HostSide {
    pub fn new(lobby: Lobby, code: &str, now: f64) -> Result<HostSide, String> {
        let mut net = NetHost::new(None)?;
        if !code.is_empty() {
            net.set_join_code(Some(code))?;
        }
        net.configure_staging(&room_config(&lobby).to_string())?;
        let local = net.connect(true, now)?;
        Ok(HostSide::new_around(net, local, lobby, code, now))
    }

    fn new_around(net: NetHost, local: u64, lobby: Lobby, code: &str, now: f64) -> HostSide {
        HostSide {
            net,
            local: Some(local),
            room: None,
            key: None,
            tunnel_open: false,
            tunnel_opened: false,
            backoff_ms: MIN_BACKOFF_MS,
            last_ping: now,
            last_tick: now,
            pushed_status: String::new(),
            pushed_summary: String::new(),
            guests: BTreeMap::new(),
            guest_of: BTreeMap::new(),
            chunk_ids: BTreeMap::new(),
            lobby,
            code: code.to_string(),
            save: None,
        }
    }

    /// Host a saved game: its other seats open for guests to take from the list (TS `startHosting` `fromSave`).
    pub fn from_save(save: &str, lobby: Lobby, code: &str, now: f64) -> Result<HostSide, String> {
        let mut net = NetHost::new(Some(save))?;
        net.open_guest_seats();
        if !code.is_empty() {
            net.set_join_code(Some(code))?;
        }
        let local = net.connect(true, now)?;
        Ok(HostSide::new_around(net, local, lobby, code, now))
    }

    /// Change the room's settings; the engine refuses a config it cannot start (it keeps the old one).
    pub fn set_lobby(&mut self, lobby: Lobby) -> Result<(), String> {
        self.net
            .configure_staging(&room_config(&lobby).to_string())?;
        self.lobby = lobby;
        Ok(())
    }

    /// The tunnel's URL (wss), once the relay gave a room.
    pub fn tunnel_url(&self, ws_base: &str) -> Option<String> {
        Some(format!(
            "{ws_base}/rooms/{}/host?key={}",
            super::wire::url_part(self.room.as_ref()?),
            super::wire::url_part(self.key.as_ref()?)
        ))
    }

    /// The tunnel opened: push the status and lobby row afresh.
    pub fn tunnel_up(&mut self, now: f64) -> Pumped {
        self.tunnel_open = true;
        self.tunnel_opened = true;
        self.backoff_ms = MIN_BACKOFF_MS;
        self.last_ping = now;
        self.pushed_status.clear();
        self.pushed_summary.clear();
        self.pump(now)
    }

    /// The tunnel closed: the relay closes every guest with it; they reconnect by themselves. Returns the delay before
    /// the next attempt.
    pub fn tunnel_down(&mut self, now: f64) -> (f64, Pumped) {
        self.tunnel_open = false;
        let guests: Vec<u32> = self.guests.keys().copied().collect();
        for g in guests {
            self.drop_guest(g);
        }
        let delay = self.backoff_ms;
        self.backoff_ms = (self.backoff_ms * 2.0).min(MAX_BACKOFF_MS);
        (delay, self.pump(now))
    }

    /// One binary frame from the relay.
    pub fn frame(&mut self, bytes: &[u8], now: f64) -> Pumped {
        let Some((conn, kind, payload)) = decode_frame(bytes) else {
            return Pumped::default();
        };
        let mut extra = Vec::new();
        match kind {
            KIND_OPEN if conn != 0 && !self.guests.contains_key(&conn) => {
                match self.net.connect(false, now) {
                    Ok(id) => {
                        self.guests.insert(conn, id);
                        self.guest_of.insert(id, conn);
                    }
                    Err(_) => extra.push(encode_frame(conn, KIND_CLOSE, &[])),
                }
            }
            KIND_DATA => {
                if let Some(&id) = self.guests.get(&conn) {
                    if payload.len() > MAX_GUEST_MESSAGE {
                        extra.push(encode_frame(conn, KIND_CLOSE, &[]));
                        self.drop_guest(conn);
                    } else {
                        let text = String::from_utf8_lossy(payload);
                        self.net.receive(id, &text, now);
                    }
                }
            }
            KIND_CLOSE => self.drop_guest(conn),
            _ => {}
        }
        let mut out = self.pump(now);
        extra.append(&mut out.frames);
        out.frames = extra;
        out
    }

    fn drop_guest(&mut self, conn: u32) {
        if let Some(id) = self.guests.remove(&conn) {
            self.chunk_ids.remove(&conn);
            self.guest_of.remove(&id);
            self.net.disconnect(id);
        }
    }

    /// The host's own seat says something to its game.
    pub fn local_text(&mut self, text: &str, now: f64) -> Pumped {
        if let Some(local) = self.local {
            self.net.receive(local, text, now);
        }
        self.pump(now)
    }

    /// The clock: the engine's timeouts and turn timer, and the tunnel's keepalive.
    pub fn tick(&mut self, now: f64) -> Pumped {
        self.last_tick = now;
        self.net.tick(now);
        let mut out = self.pump(now);
        if self.tunnel_open && now - self.last_ping >= TUNNEL_PING_MS {
            self.last_ping = now;
            out.frames.push(encode_frame(0, KIND_PING, &[]));
        }
        out
    }

    /// Everything the engine queued: guest texts as frames (chunked), the host's own texts, the save, and the status
    /// and lobby row when they changed.
    pub fn pump(&mut self, now: f64) -> Pumped {
        let mut out = Pumped::default();
        for o in self.net.drain(now) {
            if Some(o.conn) == self.local {
                out.local.extend(o.texts);
                if o.close {
                    self.local = None;
                    out.local_closed = true;
                }
                continue;
            }
            let Some(&guest) = self.guest_of.get(&o.conn) else {
                continue;
            };
            for text in o.texts {
                if text.len() > CHUNK_BYTES {
                    let id = self.chunk_ids.entry(guest).or_insert(0);
                    *id += 1;
                    for piece in chunk_text(&text, *id, CHUNK_BYTES) {
                        out.frames
                            .push(encode_frame(guest, KIND_DATA, piece.as_bytes()));
                    }
                } else {
                    out.frames
                        .push(encode_frame(guest, KIND_DATA, text.as_bytes()));
                }
            }
            if o.close {
                out.frames.push(encode_frame(guest, KIND_CLOSE, &[]));
                self.guests.remove(&guest);
                self.chunk_ids.remove(&guest);
                self.guest_of.remove(&o.conn);
            }
        }
        if let Some(save) = self.net.take_save() {
            self.save = Some(save);
        }
        // The histories stay in the engine's memory only; the phone does not keep an archive yet.
        let _ = self.net.take_recordings();
        if self.tunnel_open {
            let status = serde_json::to_string(&self.net.status(false)).unwrap_or_default();
            if status != self.pushed_status {
                out.frames
                    .push(encode_frame(0, KIND_STATUS, status.as_bytes()));
                self.pushed_status = status;
            }
            let summary = serde_json::to_string(&self.net.summary()).unwrap_or_default();
            if summary != self.pushed_summary {
                out.frames
                    .push(encode_frame(0, KIND_SUMMARY, summary.as_bytes()));
                self.pushed_summary = summary;
            }
        }
        out
    }

    /// Close the room for good.
    pub fn bye() -> Vec<u8> {
        encode_frame(0, KIND_BYE, &[])
    }

    /// Start the room's game, or why it cannot start yet.
    pub fn start(&mut self, now: f64) -> Result<Pumped, String> {
        match self.net.start_staging() {
            Ok(()) => Ok(self.pump(now)),
            Err(e) => Err(match e.code {
                Some("not_ready") => "Waiting for every online seat to be taken and Ready.".into(),
                _ => e.message,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_client::lobby::{LobbyMode, new_lobby};
    use legatum_core::AiDifficulty;

    #[test]
    fn a_host_lobby_becomes_a_room_the_engine_takes() {
        let lobby = new_lobby(LobbyMode::Host, "42".into(), AiDifficulty::Hard);
        let config = room_config(&lobby);
        assert_eq!(config["seats"][0]["kind"], "host");
        assert_eq!(config["seats"][1]["kind"], "open");
        assert_eq!(config["seats"][2]["kind"], "ai");
        assert_eq!(
            (config["width"].as_i64(), config["height"].as_i64()),
            (Some(48), Some(32))
        );
        let host = HostSide::new(lobby, "", 0.0).unwrap();
        let summary = serde_json::to_value(host.net.summary()).unwrap();
        assert_eq!(summary["phase"], "staging");
        assert_eq!(summary["open_seats"], 1);
    }
}
