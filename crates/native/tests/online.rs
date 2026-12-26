//! Online games on the native screens, end to end: a host phone and guest phones (`legatum_native::online::Online`)
//! talk through a relay played by this test, which keeps the real relay's rules (`infra/relay`): rooms announced
//! with POST /rooms, a host tunnel of binary frames `[conn][kind][payload]`, guest sockets of text, the lobby list
//! built from the host's summary frames. Everything above the relay is the shipped code: the website's own host
//! engine (`NetHost`) runs inside the host phone.

use legatum_core::diplomacy::{PeaceProposal, ProposalId, RelationState, TreatyKind};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::{Aircraft, Map};
use legatum_core::{
    Faction, GameSetup, GameState, Hex, Order, PlayerId, Terrain, UnitId, UnitKind,
};
use legatum_native::online::wire::{
    self, KIND_BYE, KIND_CLOSE, KIND_DATA, KIND_OPEN, KIND_STATUS, KIND_SUMMARY,
};
use legatum_native::online::{Config, HttpWant, Online, OnlineView};
use legatum_native::session::ClientSession;
use serde_json::{Value, json};

mod press;
use press::press;
use std::collections::HashMap;

const ROOM: &str = "abcdefghijkmnpqr";
const KEY: &str = "host-key";

/// One phone: its online object and the socket it holds (generation, url, the relay's connection id for a guest).
struct Phone {
    online: Online,
    socket: Option<(u32, String, u32)>,
    /// Web requests the phone asked for (each view hands them over once).
    http: Vec<HttpWant>,
}

impl Phone {
    fn new(name: &str) -> Phone {
        Phone::with_kept(name, Value::Null)
    }

    /// A phone that remembers a seat it held (`kept`, as the app keeps it between launches).
    fn with_kept(name: &str, kept: Value) -> Phone {
        let config: Config = serde_json::from_value(json!({
            "relay": "https://relay.example",
            "build": "test-build",
            "rules_version": 1,
            "protocol": 1,
            "name": name,
            "kept": kept,
        }))
        .unwrap();
        Phone {
            online: Online::new(config),
            socket: None,
            http: Vec::new(),
        }
    }

    fn call(&mut self, request: &str, now: f64) -> OnlineView {
        let mut view = self
            .online
            .call(request, now)
            .unwrap_or_else(|e| panic!("{request}: {e}"));
        self.http.append(&mut view.http);
        view
    }

    fn view(&mut self) -> OnlineView {
        let mut view = self.online.view();
        self.http.append(&mut view.http);
        view
    }
}

struct World {
    now: f64,
    phones: Vec<Phone>,
    /// The relay: is the host's tunnel up (phone 0 hosts), the last summary and status frames, the next guest id.
    tunnel: bool,
    summary: Option<Value>,
    status: Option<Value>,
    next_conn: u32,
    room_announced: bool,
    /// Guest connections the relay has open: conn → phone.
    guests: HashMap<u32, usize>,
    /// Pieces of split messages carried to guests.
    chunks: usize,
    /// The relay refuses new rooms: "too fast", with this Retry-After (seconds).
    refuse_rooms: Option<u32>,
    /// The orders each guest phone last sent its host.
    orders_sent: HashMap<usize, Vec<Order>>,
}

impl World {
    fn new(names: &[&str]) -> World {
        World {
            now: 1000.0,
            phones: names.iter().map(|n| Phone::new(n)).collect(),
            tunnel: false,
            summary: None,
            status: None,
            next_conn: 1,
            room_announced: false,
            guests: HashMap::new(),
            chunks: 0,
            refuse_rooms: None,
            orders_sent: HashMap::new(),
        }
    }

    fn call(&mut self, phone: usize, request: Value) -> OnlineView {
        self.phones[phone].call(&request.to_string(), self.now);
        self.settle();
        self.phones[phone].view()
    }

    fn view(&mut self, phone: usize) -> Value {
        serde_json::to_value(self.phones[phone].view()).unwrap()
    }

    /// A session call on a phone's game screen, then the pump that sends what it queued.
    fn play(&mut self, phone: usize, request: Value) -> Value {
        let snap = {
            let session = self.phones[phone]
                .online
                .session()
                .expect("a game on screen");
            serde_json::to_value(session.call(&request.to_string()).unwrap()).unwrap()
        };
        self.call(phone, json!({ "m": "pump" }));
        snap
    }

    /// A button of the selected unit on a phone's game screen.
    fn press(&mut self, phone: usize, key: &str) -> Value {
        let request = press(&self.snapshot(phone), key);
        self.play(phone, request)
    }

    fn snapshot(&mut self, phone: usize) -> Value {
        let session = self.phones[phone]
            .online
            .session()
            .expect("a game on screen");
        serde_json::to_value(session.snapshot().unwrap()).unwrap()
    }

    /// Let time pass in steps, ticking every phone.
    fn wait(&mut self, ms: f64) {
        let end = self.now + ms;
        while self.now < end {
            self.now += 250.0;
            for i in 0..self.phones.len() {
                let now = self.now;
                self.phones[i].call(r#"{"m":"tick"}"#, now);
            }
            self.settle();
        }
    }

    /// Run the relay until nothing moves: web requests, sockets opening and closing, messages both ways.
    fn settle(&mut self) {
        for _ in 0..500 {
            let mut moved = false;
            for i in 0..self.phones.len() {
                moved |= self.serve_http(i);
                moved |= self.serve_socket(i);
                moved |= self.carry(i);
            }
            if !moved {
                return;
            }
        }
        panic!("the relay never settled");
    }

    fn serve_http(&mut self, i: usize) -> bool {
        self.phones[i].view();
        let wants = std::mem::take(&mut self.phones[i].http);
        let moved = !wants.is_empty();
        for want in wants {
            let path = want.url.trim_start_matches("https://relay.example");
            let (status, body) = match (want.method, path) {
                ("POST", "/rooms") if self.refuse_rooms.is_some() => (
                    429,
                    json!({ "error": "You are opening games too quickly." }),
                ),
                ("POST", "/rooms") => {
                    self.room_announced = true;
                    (200, json!({ "room": ROOM, "host_key": KEY }))
                }
                ("GET", "/lobby") => {
                    let rooms = match (&self.summary, self.room_announced && self.tunnel) {
                        (Some(s), true) => {
                            let mut r = s.clone();
                            r["room"] = json!(ROOM);
                            r["build"] = json!("test-build");
                            r["rules_version"] = json!(1);
                            r["protocol"] = json!(1);
                            r["locked"] = json!(false);
                            vec![r]
                        }
                        _ => Vec::new(),
                    };
                    (200, json!({ "rooms": rooms }))
                }
                ("GET", p) if p == format!("/rooms/{ROOM}/api/status") => match &self.status {
                    Some(s) if self.tunnel => (200, s.clone()),
                    _ => (404, json!({ "error": "no such room" })),
                },
                other => panic!("unexpected request {other:?}"),
            };
            let mut request = json!({ "m": "http_done", "id": want.id, "status": status, "body": body.to_string() });
            if status == 429
                && let Some(secs) = self.refuse_rooms
            {
                request["retry_after"] = json!(secs.to_string());
            }
            self.phones[i].call(&request.to_string(), self.now);
        }
        moved
    }

    fn serve_socket(&mut self, i: usize) -> bool {
        let want = self.phones[i].view().socket;
        let have = self.phones[i].socket.as_ref().map(|s| s.0);
        if want.as_ref().map(|w| w.r#gen) == have {
            return false;
        }
        // What the phone queued for its old socket goes out before it closes.
        self.carry(i);
        if self.phones[i].socket.is_some() {
            self.drop_socket(i);
        }
        if let Some(want) = want {
            let conn = if want.url.contains("/host?key=") {
                assert_eq!(i, 0, "only phone 0 hosts");
                assert!(
                    want.url.ends_with(&format!("/rooms/{ROOM}/host?key={KEY}")),
                    "{}",
                    want.url
                );
                assert!(want.binary);
                self.tunnel = true;
                0
            } else {
                assert!(
                    want.url.ends_with(&format!("/rooms/{ROOM}/ws")),
                    "{}",
                    want.url
                );
                if !self.tunnel {
                    // No host: the relay refuses the guest.
                    self.phones[i].socket = Some((want.r#gen, want.url.clone(), 0));
                    let closed = json!({ "m": "closed", "gen": want.r#gen, "code": 1011, "reason": "host offline" });
                    self.phones[i].socket = None;
                    self.phones[i].call(&closed.to_string(), self.now);
                    return true;
                }
                let conn = self.next_conn;
                self.next_conn += 1;
                self.guests.insert(conn, i);
                conn
            };
            self.phones[i].socket = Some((want.r#gen, want.url.clone(), conn));
            let opened = json!({ "m": "opened", "gen": want.r#gen });
            self.phones[i].call(&opened.to_string(), self.now);
            if conn != 0 {
                self.send_to_host(wire::encode_frame(conn, KIND_OPEN, &[]));
            }
        }
        true
    }

    /// The relay closes phone `i`'s socket (the phone closed it, or the network dropped it).
    fn drop_socket(&mut self, i: usize) {
        let Some((_, _, conn)) = self.phones[i].socket.take() else {
            return;
        };
        if conn == 0 && i == 0 {
            self.tunnel = false;
            // The host is gone: its guests' sockets close.
            let guests: Vec<(u32, usize)> = self.guests.drain().collect();
            for (_, g) in guests {
                self.close_guest(g, 1001, "host offline");
            }
        } else if self.guests.remove(&conn).is_some() {
            self.send_to_host(wire::encode_frame(conn, KIND_CLOSE, &[]));
        }
    }

    /// A guest's network drops: the relay tells the host, and the phone sees its socket close.
    fn lose_network(&mut self, g: usize) {
        let (_, _, conn) = self.phones[g].socket.clone().expect("a socket");
        self.send_to_host(wire::encode_frame(conn, KIND_CLOSE, &[]));
        self.close_guest(g, 1006, "");
        self.settle();
    }

    fn close_guest(&mut self, g: usize, code: u16, reason: &str) {
        if let Some((generation, _, conn)) = self.phones[g].socket.take() {
            self.guests.remove(&conn);
            let closed =
                json!({ "m": "closed", "gen": generation, "code": code, "reason": reason });
            self.phones[g].call(&closed.to_string(), self.now);
        }
    }

    fn send_to_host(&mut self, frame: Vec<u8>) {
        if let Some((generation, _, _)) = self.phones[0].socket.clone()
            && self.tunnel
        {
            self.phones[0].online.receive(generation, &frame, self.now);
        }
    }

    /// Carry what phone `i` has to send.
    fn carry(&mut self, i: usize) -> bool {
        let mut moved = false;
        while let Some(bytes) = self.phones[i].online.take_out() {
            moved = true;
            let Some((_, _, conn)) = self.phones[i].socket.clone() else {
                panic!("phone {i} sent with no socket");
            };
            if conn == 0 && i == 0 {
                let (to, kind, payload) = wire::decode_frame(&bytes).expect("a frame");
                match kind {
                    KIND_DATA => {
                        if let Some(&g) = self.guests.get(&to) {
                            assert!(
                                payload.len() <= 300 * 1024,
                                "the relay carries messages up to 1 MiB; the host splits big ones"
                            );
                            if payload.starts_with(br#"{"type":"chunk""#) {
                                self.chunks += 1;
                            }
                            let generation = self.phones[g].socket.as_ref().unwrap().0;
                            self.phones[g].online.receive(generation, payload, self.now);
                        }
                    }
                    KIND_CLOSE => {
                        if let Some(&g) = self.guests.get(&to) {
                            self.close_guest(g, 1000, "");
                        }
                    }
                    KIND_STATUS => self.status = Some(serde_json::from_slice(payload).unwrap()),
                    KIND_SUMMARY => self.summary = Some(serde_json::from_slice(payload).unwrap()),
                    KIND_BYE => {
                        self.room_announced = false;
                        let guests: Vec<usize> = self.guests.values().copied().collect();
                        for g in guests {
                            self.close_guest(g, 4000, "room closed");
                        }
                    }
                    _ => {}
                }
            } else {
                let msg: Value = serde_json::from_slice(&bytes).unwrap_or_default();
                if msg["type"] == "orders" {
                    self.orders_sent
                        .insert(i, serde_json::from_value(msg["orders"].clone()).unwrap());
                }
                self.send_to_host(wire::encode_frame(conn, KIND_DATA, &bytes));
            }
        }
        moved
    }

    /// Both seats on a phone's game screen: is it this turn yet.
    fn turn(&mut self, phone: usize) -> u64 {
        self.snapshot(phone)["turn"].as_u64().unwrap()
    }
}

/// Host and one guest into a started game: the guest picks seat 1 from the list. `team` puts them on one team.
fn started(team: bool) -> World {
    started_on(team, None)
}

fn started_on(team: bool, map: Option<&str>) -> World {
    let mut w = World::new(&["Ada", "Bo"]);
    let v = w.call(0, json!({ "m": "host" }));
    if let Some(size) = map {
        w.call(
            0,
            json!({ "m": "room_change", "change": { "m": "set_map_size", "size": size } }),
        );
        assert_eq!(w.view(0)["room"]["map_size"], size);
    }
    assert_eq!(v.screen, "room");
    let room = w.view(0)["room"].clone();
    assert_eq!(room["title"], "Amber Bridge 67", "{room}");
    assert_eq!(room["host"], true);
    if team {
        w.call(0, json!({ "m": "room_change", "change": { "m": "set_slot", "seat": 1, "patch": { "team": 0 } } }));
        let seats = w.view(0)["room"]["seats"].clone();
        assert_eq!(seats[0]["team"], seats[1]["team"], "{seats}");
    }

    // The guest sees the game in the list and joins it.
    w.call(1, json!({ "m": "list", "on": true }));
    let list = w.view(1)["games"].clone();
    assert_eq!(list["state"], "ready", "{list}");
    let row = &list["rows"][0];
    assert_eq!(row["room"], ROOM, "{list}");
    assert_eq!(row["can_join"], true, "{row}");
    w.call(1, json!({ "m": "join", "room": ROOM }));
    let v = w.view(1);
    assert_eq!(v["screen"], "room", "{v}");
    let seats = v["room"]["seats"].as_array().unwrap().clone();
    assert!(seats[1]["can_take"] == true, "{seats:?}");
    assert!(
        seats[1]["faction"].is_null(),
        "an open seat shows no people's portrait: {seats:?}"
    );
    w.call(1, json!({ "m": "room_take", "seat": 1 }));
    assert_eq!(w.view(1)["room"]["my_seat"], 1);
    if team {
        let seats = w.view(1)["room"]["seats"].clone();
        assert_eq!(
            seats[0]["team"], seats[1]["team"],
            "the guest sees the team: {seats}"
        );
    }
    // The host sees Bo in seat 1.
    let host_room = w.view(0)["room"].clone();
    assert!(
        host_room["seats"][1]["who"]
            .as_str()
            .unwrap()
            .contains("Bo"),
        "{host_room}"
    );

    // Start waits for the guest's Ready.
    w.call(0, json!({ "m": "room_ready", "ready": true }));
    w.call(0, json!({ "m": "start" }));
    assert!(w.phones[0].online.session().is_none());
    assert!(w.view(0)["notice"].is_string() || w.view(0)["room"]["start_problem"].is_string());
    w.call(1, json!({ "m": "room_ready", "ready": true }));
    w.call(0, json!({ "m": "start" }));
    assert_eq!(w.view(0)["screen"], "game", "{}", w.view(0));
    assert_eq!(w.view(1)["screen"], "game", "{}", w.view(1));
    w
}

#[test]
fn two_humans_play_turns_through_the_relay() {
    let mut w = started(false);
    let host = w.snapshot(0);
    let guest = w.snapshot(1);
    assert_eq!(host["turn"], 1);
    assert_eq!(guest["turn"], 1);
    assert_ne!(host["me"], guest["me"]);
    let seats = host["online"]["seats"].as_array().unwrap();
    assert_eq!(seats.len(), 2, "{seats:?}");
    assert_eq!(host["online"]["waiting_for"], json!(["Bo"]));

    // The guest founds a city with its first settler; its orders reach the host as they change.
    let snap = w.press(1, "found");
    assert!(snap["notice"].is_null(), "{snap}");

    // Ready: the host's End turn alone does not end the turn.
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(0), 1);
    let s = w.snapshot(1);
    assert_eq!(
        s["online"]["seats"][0]["status"], "Ready",
        "{}",
        s["online"]
    );
    assert_eq!(s["online"]["waiting_for"], json!([]));
    // The guest's Ready ends it for both.
    w.play(1, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(0), 2);
    assert_eq!(w.turn(1), 2);
    let s = w.snapshot(1);
    assert_eq!(
        s["cities"].as_array().unwrap().len(),
        1,
        "the guest's city was founded: {}",
        s["cities"]
    );
    assert!(s["last_turn"]["lines"].is_array(), "{}", s["last_turn"]);
    assert_eq!(s["online"]["ready"], false);
    // The advisor counts the turn's practice, for the phone to keep.
    assert_eq!(s["advisor_memory"]["practice"]["endTurn"], 1);

    // Ready asked for twice is Ready once; it can be taken back before everyone is Ready.
    w.play(0, json!({ "m": "end_turn", "ready": true }));
    let s = w.play(0, json!({ "m": "end_turn", "ready": true }));
    assert_eq!(s["online"]["ready"], true);
    let s = w.play(0, json!({ "m": "end_turn", "ready": false }));
    assert_eq!(s["online"]["ready"], false);
    w.play(1, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 2);
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 3);
}

#[test]
fn a_team_of_two_humans_shares_a_team() {
    let mut w = started(true);
    assert_eq!(w.snapshot(0)["turn"], 1);
    w.play(0, json!({ "m": "end_turn" }));
    w.play(1, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(0), 2);
    assert_eq!(w.turn(1), 2);
}

/// A guest's Gold to its human teammate goes to the host with its plan, its row in the queued strip names the host's
/// empire, and the turn that ends with it moves the Gold.
#[test]
fn a_guest_gives_gold_to_its_teammate_through_the_host() {
    let mut w = started(true);
    let page = w.play(1, json!({ "m": "open_rivals" }));
    let team = page["rivals"]["team"].as_array().unwrap().clone();
    assert_eq!(team.len(), 1, "the host is the guest's teammate: {team:?}");
    let host = team[0]["player"].clone();
    assert_eq!(host, w.snapshot(0)["me"]);
    let snap = w.play(1, json!({ "m": "open_teammate", "player": host }));
    assert!(snap["team"]["teammate"].is_object(), "{snap}");
    let snap = w.play(1, json!({ "m": "give_gold_to", "to": host, "amount": 5 }));
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    let gift = json!({ "type": "GiveGold", "to": host, "amount": 5 });
    assert!(
        snap["orders"].as_array().unwrap().contains(&gift),
        "{}",
        snap["orders"]
    );
    let list = w.play(1, json!({ "m": "open_this_turn" }));
    let rows = list["turn_list"]["page"]["orders"].as_array().unwrap();
    assert!(
        rows.iter().any(|r| r["cancel_label"]
            .as_str()
            .is_some_and(|l| l.starts_with("Cancel the gift to "))),
        "{rows:?}"
    );
    // The host's answer holds no refusal of it.
    let snap = w.snapshot(1);
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert!(snap["orders"].as_array().unwrap().contains(&gift));
    w.play(0, json!({ "m": "end_turn" }));
    w.play(1, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 2);
    let events = w.snapshot(1)["last_turn"]["events"].clone();
    assert!(
        events
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "GoldGiven" && e["to"] == host),
        "{events}"
    );
}

#[test]
fn a_guest_who_drops_reconnects_to_its_seat() {
    let mut w = started(false);
    w.press(1, "found");
    // The guest's network drops.
    w.lose_network(1);
    let closed = w.snapshot(1);
    assert_ne!(
        closed["online"]["connection"], "open",
        "{}",
        closed["online"]
    );
    let host = w.snapshot(0);
    assert_eq!(
        host["online"]["seats"][1]["connected"], false,
        "{}",
        host["online"]
    );
    assert!(host["online"]["away"].is_string(), "{}", host["online"]);
    // It comes back by itself with its seat's credential, and the plan it held stands.
    w.wait(3000.0);
    let back = w.snapshot(1);
    assert_eq!(back["online"]["connection"], "open", "{}", back["online"]);
    w.play(0, json!({ "m": "end_turn" }));
    w.play(1, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 2);
    assert_eq!(w.snapshot(1)["cities"].as_array().unwrap().len(), 1);
}

/// A guest's supply coins and page come from its own view, as in a local game.
#[test]
fn a_guest_sees_its_supply() {
    let mut w = staged_online(false, |state| {
        let settler = spawn_unit(state, GUEST, UnitKind::Settler, Hex::from_offset(8, 6));
        legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        let iron = legatum_core::resources::stats(legatum_core::resources::Resource::Iron)
            .revealed_by
            .unwrap();
        state.players[GUEST.0 as usize].techs.insert(iron);
    });
    let coins = w.snapshot(1)["supply"]["coins"].clone();
    assert_eq!(coins[0]["resource"], "Iron", "{coins}");
    let page =
        w.play(1, json!({ "m": "open_supply", "resource": "Iron" }))["supply"]["page"].clone();
    assert_eq!(page["title"], "No Iron yet", "{page}");
    assert!(page["no_deposit"].is_string(), "{page}");
    // The no-deposit line says the fix: it is not said again under the spare.
    assert!(page["spare_text"].is_null(), "{page}");
    // Having none is said once: no list of users and no spare.
    assert!(
        page["goes"].is_null() && page["nothing"].is_null() && page["spare"].is_null(),
        "{page}"
    );
}

#[test]
fn the_host_removes_a_player_and_leaving_ends_the_room() {
    let mut w = started(false);
    // The host saw another player in that seat: Bo stays.
    w.call(0, json!({ "m": "remove", "seat": 1, "name": "Cy" }));
    assert_eq!(w.snapshot(0)["online"]["seats"][1]["connected"], true);
    // A second tap removes no one else.
    for _ in 0..2 {
        w.call(0, json!({ "m": "remove", "seat": 1, "name": "Bo" }));
    }
    let v = w.view(1);
    assert!(v["ended"].is_string(), "{v}");
    let host = w.snapshot(0);
    assert_eq!(
        host["online"]["seats"][1]["connected"], false,
        "{}",
        host["online"]
    );
    // The host leaves: the room closes.
    w.call(0, json!({ "m": "leave" }));
    assert!(w.phones[0].online.session().is_none());
    assert_eq!(w.view(0)["screen"], "home");
    assert!(!w.tunnel);
}

#[test]
fn a_room_seat_is_left_and_a_late_guest_takes_an_open_game_seat() {
    let mut w = World::new(&["Ada", "Bo", "Cy"]);
    w.call(0, json!({ "m": "host" }));
    w.call(1, json!({ "m": "list", "on": true }));
    w.call(1, json!({ "m": "join", "room": ROOM }));
    w.call(1, json!({ "m": "room_take", "seat": 1 }));
    w.call(1, json!({ "m": "room_leave" }));
    assert!(w.view(1)["room"]["my_seat"].is_null());
    w.call(1, json!({ "m": "room_take", "seat": 1 }));
    // Remove, meant for a player who left the seat before the tap arrived, takes out no one else.
    let view = w.call(0, json!({ "m": "remove", "seat": 1, "name": "Cy" }));
    assert!(view.notice.is_some());
    assert_eq!(w.view(1)["room"]["my_seat"], 1);
    w.call(1, json!({ "m": "room_ready", "ready": true }));
    w.call(0, json!({ "m": "start" }));
    assert_eq!(w.view(0)["screen"], "game");
    // Bo leaves the game; the host opens his seat; Cy takes it from the list.
    w.call(1, json!({ "m": "leave" }));
    assert!(
        w.view(1)["kept"].is_object(),
        "a guest keeps its seat's credential"
    );
    w.wait(500.0);
    for _ in 0..2 {
        w.call(0, json!({ "m": "open_seat", "seat": 1, "name": "Bo" }));
    }
    w.call(2, json!({ "m": "list", "on": true }));
    let rows = w.view(2)["games"]["rows"].clone();
    assert_eq!(rows[0]["playing"], true, "{rows}");
    w.call(2, json!({ "m": "join", "room": ROOM, "playing": true }));
    let seats = w.view(2)["room"]["game_seats"].clone();
    assert_eq!(seats[0]["seat"], 1, "{seats}");
    let playing = w.snapshot(0)["online"]["seats"][1]["faction"].clone();
    assert!(playing.is_null(), "the host has not met Bo's empire yet");
    assert!(seats[0]["faction"].is_string(), "whose seat Cy would take");
    w.call(2, json!({ "m": "game_take", "seat": 1 }));
    assert_eq!(w.view(2)["screen"], "game", "{}", w.view(2));
    assert_eq!(w.snapshot(2)["turn"], 1);
}

/// The host opened a seat while its player was away: the seat's credential is dead, so the phone forgets it, says
/// so, and the game list stops calling the game theirs. Taking the seat again goes through the open seats.
#[test]
fn a_seat_the_host_opened_is_no_longer_offered_as_yours() {
    // In the game when the network drops, or back at the list after leaving.
    for in_game in [true, false] {
        let mut w = started(false);
        let seat = if in_game {
            w.lose_network(1);
            1
        } else {
            let kept = w.view(1)["kept"].clone();
            w.call(1, json!({ "m": "leave" }));
            w.wait(500.0);
            w.phones.push(Phone::with_kept("Bo", kept));
            2
        };
        for _ in 0..2 {
            w.call(0, json!({ "m": "open_seat", "seat": 1, "name": "Bo" }));
        }
        if in_game {
            w.wait(3000.0);
        } else {
            w.call(seat, json!({ "m": "list", "on": true }));
            let row = w.view(seat)["games"]["rows"][0].clone();
            assert!(
                row["line"].as_str().unwrap().contains("You have a seat"),
                "{row}"
            );
            w.call(seat, json!({ "m": "join", "room": ROOM, "playing": true }));
        }
        let v = w.view(seat);
        assert_eq!(v["screen"], "home", "{v}");
        assert_eq!(v["ended"], "You no longer hold your seat.", "{v}");
        assert!(v["kept"].is_null(), "{v}");
        assert!(w.phones[seat].online.session().is_none());

        w.call(seat, json!({ "m": "list", "on": true }));
        let row = w.view(seat)["games"]["rows"][0].clone();
        let line = row["line"].as_str().unwrap();
        assert!(!line.contains("You have a seat"), "{row}");
        w.call(seat, json!({ "m": "join", "room": ROOM, "playing": true }));
        assert_eq!(w.view(seat)["room"]["game_seats"][0]["seat"], 1);
        w.call(seat, json!({ "m": "game_take", "seat": 1 }));
        let v = w.view(seat);
        assert_eq!(v["screen"], "game", "{v}");
        assert!(v["kept"].is_object(), "the new credential is kept: {v}");
    }
}

#[test]
fn a_guest_sees_the_hosts_room_changes_at_once() {
    let mut w = World::new(&["Ada", "Bo"]);
    w.call(0, json!({ "m": "host" }));
    w.call(1, json!({ "m": "list", "on": true }));
    w.call(1, json!({ "m": "join", "room": ROOM }));
    assert_eq!(w.view(1)["room"]["seats"][1]["team"], "Team 2");
    w.call(0, json!({ "m": "room_change", "change": { "m": "set_slot", "seat": 1, "patch": { "team": 0 } } }));
    assert_eq!(
        w.view(1)["room"]["seats"][1]["team"],
        "Team 1",
        "{}",
        w.view(1)["room"]
    );
    w.call(1, json!({ "m": "room_take", "seat": 1 }));
    let mine = w.view(1)["room"]["seats"][1].clone();
    assert_eq!(mine["who"], "You", "{mine}");
    assert_eq!(w.view(0)["room"]["seats"][1]["who"], "Bo");
}

#[test]
fn the_same_seat_on_another_phone_takes_it_over() {
    let mut w = started(false);
    let kept = w.view(1)["kept"].clone();
    assert_eq!(kept["seat"], 1, "{kept}");
    w.phones.push(Phone::with_kept("Bo", kept));
    w.call(2, json!({ "m": "list", "on": true }));
    w.call(2, json!({ "m": "join", "room": ROOM, "playing": true }));
    assert_eq!(w.view(2)["screen"], "game", "{}", w.view(2));
    assert_eq!(w.snapshot(2)["online"]["seats"][1]["me"], true);
    // The first phone stops and says why, rather than fight for the seat.
    let first = w.view(1);
    assert_eq!(first["connection"], "taken", "{first}");
    assert!(first["notice"].is_string(), "{first}");
    w.wait(5000.0);
    assert_eq!(w.view(2)["connection"], "open");
}

/// A Large map plays through the relay too; any message over 256 KiB would have come in pieces (the size check in
/// `carry`), as `wire`'s tests split and join them.
#[test]
fn a_large_map_plays_through_the_relay() {
    let mut w = started_on(false, Some("Large"));
    eprintln!("pieces carried: {}", w.chunks);
    assert_eq!(w.snapshot(1)["turn"], 1);
    w.play(0, json!({ "m": "end_turn" }));
    w.play(1, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 2);
}

#[test]
fn a_refused_host_a_game_works_again_after_the_wait() {
    let mut w = World::new(&["Ada"]);
    w.refuse_rooms = Some(90);
    w.call(0, json!({ "m": "list", "on": true }));
    let v = w.call(0, json!({ "m": "host" }));
    assert_eq!(v.screen, "home");
    let v = w.view(0);
    assert_eq!(v["host_blocked"], true, "{v}");
    assert!(v["notice"].is_string(), "{v}");
    w.refuse_rooms = None;
    w.wait(60_000.0);
    assert_eq!(
        w.view(0)["host_blocked"],
        true,
        "still within the relay's 90 s"
    );
    w.wait(31_000.0);
    let v = w.view(0);
    assert_eq!(v["host_blocked"], false, "{v}");
    assert!(v["notice"].is_null(), "{v}");
    assert_eq!(w.call(0, json!({ "m": "host" })).screen, "room");
}

#[test]
fn an_automated_city_chooses_its_build_at_ready() {
    let mut w = started(false);
    w.press(1, "found");
    w.play(0, json!({ "m": "end_turn" }));
    w.play(1, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 2);
    let s = w.snapshot(1);
    let city = s["cities"][0]["id"].clone();
    assert!(
        s["cities"][0]["producing"].is_null(),
        "the new city is idle: {}",
        s["cities"][0]
    );
    // The map is a new one each run: a natural wonder in sight opens its plate, and no page opens under a plate.
    while !w.snapshot(1)["moment"].is_null() {
        w.play(1, json!({ "m": "dismiss_moment" }));
    }
    w.play(1, json!({ "m": "open_city", "city": city }));
    let s = w.play(1, json!({ "m": "automate", "city": city, "on": true }));
    assert_eq!(s["economy"]["city"]["automated"], true, "{}", s["economy"]);
    // Ready adds the automated city's build to what the host gets, as the web's Ready does.
    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 3);
    let s = w.snapshot(1);
    assert!(
        !s["cities"][0]["producing"].is_null(),
        "it chose a build: {}",
        s["cities"][0]
    );
}

/// The save of a grassland game on a map of this size (None: the standard one), with two humans on one team (the
/// host, Switzerland, in seat 0; the guest, Byzantium, in seat 1) and AI empires, staged by `build`.
fn staged_save(size: Option<(i32, i32)>, war: bool, build: impl FnOnce(&mut GameState)) -> Value {
    staged_save_with(size, war, |_| {}, build)
}

/// `staged_save` with the setup changed first (`setup`).
fn staged_save_with(
    size: Option<(i32, i32)>,
    war: bool,
    setup_with: impl FnOnce(&mut GameSetup),
    build: impl FnOnce(&mut GameState),
) -> Value {
    let mut setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
    setup.players[1].is_human = true;
    setup_with(&mut setup);
    if let Some(size) = size {
        (setup.width, setup.height) = size;
    }
    let map = Map::new(setup.width, setup.height, Terrain::Grassland);
    let mut state = blank_game(&setup, map);
    if war {
        for r in &mut state.diplomacy.as_mut().unwrap().relations {
            r.state = RelationState::War;
        }
    }
    build(&mut state);
    legatum_core::visibility::update_explored(&mut state);
    let mut save = serde_json::to_value(&state).unwrap();
    save["save_version"] = json!(legatum_core::RULES_VERSION);
    save
}

/// That game on a 24 x 16 map, hosted from its save, with the guest in its seat: the shipped "host a save" path
/// (TS `fromSave`).
fn staged_online(war: bool, build: impl FnOnce(&mut GameState)) -> World {
    staged_online_on(Some((24, 16)), war, build)
}

/// `staged_online` on a map of this size (None: the standard one).
fn staged_online_on(
    size: Option<(i32, i32)>,
    war: bool,
    build: impl FnOnce(&mut GameState),
) -> World {
    host_save(&staged_save(size, war, build))
}

fn host_save(save: &Value) -> World {
    let mut w = World::new(&["Ada", "Bo"]);
    let v = w.call(0, json!({ "m": "host", "save": save.to_string() }));
    assert!(v.notice.is_none(), "{:?}", v.notice);
    assert_eq!(w.view(0)["screen"], "game", "{}", w.view(0));
    w.call(1, json!({ "m": "list", "on": true }));
    w.call(1, json!({ "m": "join", "room": ROOM, "playing": true }));
    let seats = w.view(1)["room"]["game_seats"].clone();
    assert_eq!(seats[0]["seat"], 1, "{seats}");
    w.call(1, json!({ "m": "game_take", "seat": 1 }));
    assert_eq!(w.view(1)["screen"], "game", "{}", w.view(1));
    w
}

fn at(c: i32, r: i32) -> Value {
    let h = Hex::from_offset(c, r);
    json!({ "q": h.q, "r": h.r })
}

/// The guest (seat 1) and an AI empire: the standard setup puts both humans on one team.
const GUEST: PlayerId = PlayerId(1);
const FOE: PlayerId = PlayerId(2);

#[test]
fn a_guests_ranged_shot_gets_the_hosts_forecast() {
    let mut archer = UnitId(0);
    let mut w = staged_online(true, |state| {
        archer = spawn_unit(state, GUEST, UnitKind::Archer, Hex::from_offset(6, 6));
        spawn_unit(state, FOE, UnitKind::Spearman, Hex::from_offset(8, 6));
    });
    w.play(1, json!({ "m": "select_unit", "unit": archer.0 }));
    // The phone holds no game: the host answers, and the next look shows the odds. Until then the attack waits, on a
    // second tap as on its button.
    let session = w.phones[1].online.session().expect("a game on screen");
    let tap = json!({ "m": "tap", "hex": at(8, 6) }).to_string();
    let confirm = json!({ "m": "confirm", "unit": archer.0, "target": at(8, 6), "ranged": true });
    for request in [tap.clone(), tap, confirm.to_string()] {
        let snap = serde_json::to_value(session.call(&request).unwrap()).unwrap();
        assert_eq!(snap["preview"]["ranged"], true, "{snap}");
        assert_eq!(snap["preview"]["working"], true, "{snap}");
        assert_eq!(snap["orders"], json!([]), "{snap}");
    }
    w.call(1, json!({ "m": "pump" }));
    let snap = w.snapshot(1);
    assert_eq!(snap["preview"]["working"], false, "{snap}");
    assert!(
        snap["preview"]["forecast"].is_object(),
        "{}",
        snap["preview"]
    );
    let snap = w.press(1, "confirm");
    assert_eq!(snap["orders"][0]["type"], "RangedAttack", "{snap}");
}

/// A phone holds no game online, so the report must come from the finished view the host sends.
#[test]
fn both_phones_open_the_game_report_when_an_online_game_ends() {
    let mut w = staged_online(false, |state| {
        state.setup.turn_limit = Some(state.turn + 1);
        for (player, column) in [(PlayerId(0), 3), (GUEST, 10), (FOE, 18)] {
            spawn_unit(
                state,
                player,
                UnitKind::Settler,
                Hex::from_offset(column, 6),
            );
        }
    });
    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    for phone in [0, 1] {
        let snap = w.snapshot(phone);
        assert_eq!(snap["finished"], true, "phone {phone}: {snap}");
        // Final standings, then the plate's filled button.
        let snap = w.play(phone, json!({ "m": "show_end" }));
        assert_eq!(snap["moment"]["primary"], "Game report", "{snap}");
        let snap = w.play(phone, json!({ "m": "dismiss_moment", "act": true }));
        let report = &snap["game_report"];
        assert!(
            report["standings"]
                .as_array()
                .is_some_and(|s| s.iter().any(|r| r["name"] == "You")),
            "{report}"
        );
        assert_eq!(report["measures"][0]["label"], "VP");
    }
}

#[test]
fn a_guest_declares_war_and_attacks_through_the_host() {
    let mut spear = UnitId(0);
    let mut w = staged_online(false, |state| {
        spear = spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(10, 6));
        spawn_unit(state, FOE, UnitKind::Spearman, Hex::from_offset(11, 6));
    });
    w.play(1, json!({ "m": "select_unit", "unit": spear.0 }));
    let snap = w.play(1, json!({ "m": "tap", "hex": at(11, 6) }));
    assert!(snap["war_prompt"].is_object(), "{snap}");
    // The page's fight is the host's forecast with the War counted as declared.
    let prompt = w.snapshot(1)["war_prompt"].clone();
    assert!(prompt["blocked"].is_null(), "{prompt}");
    assert_eq!(prompt["confirm"], "Declare War and attack", "{prompt}");
    assert!(prompt["forecast"].is_object(), "{prompt}");
    let snap = w.press(1, "declare_war");
    let orders = snap["orders"].to_string();
    assert!(orders.contains("DeclareWar"), "{orders}");
    assert!(orders.contains("MoveUnit"), "{orders}");
    // The host takes both: nothing refused.
    let snap = w.snapshot(1);
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert_eq!(
        snap["orders"].as_array().unwrap().len(),
        2,
        "{}",
        snap["orders"]
    );

    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 2);
    let events = w.snapshot(1)["last_turn"]["events"].to_string();
    assert!(events.contains("\"WarDeclared\""), "{events}");
    assert!(events.contains("\"Battle\""), "{events}");
}

/// The host's queued War on an empire whose offer waits for the team: the guest is told it is ended, not asked for an
/// answer, until the host takes the War back.
#[test]
fn a_teammates_queued_war_ends_the_offer_a_guest_was_asked_about() {
    let mut foe = None;
    let mut w = staged_online(false, |state| {
        spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(10, 6));
        spawn_unit(state, FOE, UnitKind::Spearman, Hex::from_offset(11, 6));
        let (us, them) = (state.team_of(GUEST), state.team_of(FOE));
        foe = Some(them);
        let d = state.diplomacy.as_mut().unwrap();
        let relation = d
            .relations
            .iter()
            .find(|r| (r.a, r.b) == (us, them))
            .unwrap();
        d.proposals.push(PeaceProposal {
            explanation: None,
            id: ProposalId(901),
            kind: TreatyKind::OpenBorders,
            from: them,
            to: us,
            proposer: FOE,
            created_turn: 1,
            respond_by: 9,
            relation_version: relation.version,
            gold: 0,
            gold_per_turn: 0,
            resources: vec![],
            consents: vec![],
            needs: vec![],
            required_teams: vec![],
        });
    });
    let asked = |snap: &Value| snap["decisions"].to_string().contains("901");
    let snap = w.play(1, json!({ "m": "open_empire", "team": foe }));
    assert!(asked(&snap), "{}", snap["decisions"]);
    assert_eq!(snap["empire"]["answers"][0]["ended"], false);

    w.play(0, json!({ "m": "open_empire", "team": foe }));
    let host = w.play(0, json!({ "m": "declare_war", "team": foe }));
    assert!(
        host["orders"].to_string().contains("DeclareWar"),
        "{}",
        host["notice"]
    );
    w.settle();
    let snap = w.snapshot(1);
    assert!(!asked(&snap), "{}", snap["decisions"]);
    let card = &snap["empire"]["answers"][0];
    assert_eq!(card["ended"], true, "{card}");
    let line = card["lines"][0].as_str().unwrap();
    // It is the host's War, not the guest's own.
    assert_eq!(
        line,
        "Ended by Switzerland's War on Germany. You don't need to reply."
    );

    let host = w.play(0, json!({ "m": "cancel_diplomacy", "team": foe }));
    assert!(!host["orders"].to_string().contains("DeclareWar"));
    w.settle();
    assert!(asked(&w.snapshot(1)));
}

/// A guest's report is the one its seat gets in a local game: the same lines from its own view before the turn and
/// the events it saw. The local game is the same save with the host's seat, which holds nothing, played by the AI.
#[test]
fn a_guests_report_matches_the_same_seat_in_a_local_game() {
    let mut save = staged_save(Some((24, 16)), true, |state| {
        let settler = spawn_unit(state, GUEST, UnitKind::Settler, Hex::from_offset(8, 6));
        legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(8, 6));
        for c in [10, 11] {
            spawn_unit(state, FOE, UnitKind::Archer, Hex::from_offset(c, 6));
        }
        // Out of the guest's sight: it keeps the game going.
        let settler = spawn_unit(state, FOE, UnitKind::Settler, Hex::from_offset(20, 12));
        legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
    });
    let mut w = host_save(&save);
    save["players"][0]["is_human"] = json!(false);
    save["setup"]["players"][0]["is_human"] = json!(false);
    let mut local = ClientSession::load(&save.to_string()).unwrap();

    let mut told = String::new();
    for turn in 2..6 {
        w.play(1, json!({ "m": "end_turn" }));
        if turn == 2 {
            // With nothing left, the host is out of the game after this turn, and the guest plays on alone.
            w.play(0, json!({ "m": "end_turn" }));
        }
        assert_eq!(w.turn(1), turn);
        local.call(r#"{"m":"end_turn"}"#).unwrap();
        // No page opens under a game moment.
        let dismiss = json!({ "m": "dismiss_moment" });
        while !w.snapshot(1)["moment"].is_null() {
            w.play(1, dismiss.clone());
        }
        while local.snapshot().unwrap().moment.is_some() {
            local.call(&dismiss.to_string()).unwrap();
        }
        let online = w.play(1, json!({ "m": "open_report" }));
        let alone = serde_json::to_value(local.call(r#"{"m":"open_report"}"#).unwrap()).unwrap();
        assert!(online["report"].is_object(), "turn {turn}");
        assert_eq!(online["report"], alone["report"], "turn {turn}");
        assert_eq!(online["last_turn"]["lines"], alone["last_turn"]["lines"]);
        told += &online["report"].to_string();
    }
    // The line of a siege reads the city's health before the turn.
    assert!(told.contains("was attacked: "), "{told}");
}

/// The guest's city with improved Iron, Iron Working and no Gold, and its Spearman beside it: Upgrade can be queued on
/// the phone, and the host refuses it.
fn no_gold_to_upgrade(state: &mut GameState) -> UnitId {
    let pos = Hex::from_offset(4, 4);
    let settler = spawn_unit(state, GUEST, UnitKind::Settler, pos);
    legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
    let spear = spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(5, 4));
    let mine = state.map.get_mut(pos.neighbors()[3]).unwrap();
    mine.resource = Some(legatum_core::resources::Resource::Iron);
    mine.improved = true;
    let p = state.player_mut(GUEST);
    p.techs.extend([
        legatum_core::TechId::Mathematics,
        legatum_core::TechId::IronWorking,
    ]);
    p.gold = 0;
    spear
}

#[test]
fn an_order_the_host_refuses_leaves_the_guests_plan() {
    let mut spear = UnitId(0);
    let mut w = staged_online(false, |state| spear = no_gold_to_upgrade(state));
    w.play(1, json!({ "m": "select_unit", "unit": spear.0 }));
    // The phone cannot check the Gold itself: the order goes, the host refuses it, and it leaves the plan.
    let snap = w.press(1, "upgrade");
    assert!(
        snap["orders"].to_string().contains("UpgradeUnit"),
        "{}",
        snap["notice"]
    );
    // The app redraws with this request, as often as the host has news: the reason stays.
    w.play(1, json!({ "m": "snapshot" }));
    let snap = w.play(1, json!({ "m": "snapshot" }));
    assert!(
        !snap["orders"].to_string().contains("UpgradeUnit"),
        "{}",
        snap["orders"]
    );
    assert!(snap["notice"].is_string(), "the host's reason: {snap}");
    // The plan without it goes back to the host, which takes it.
    w.call(1, json!({ "m": "pump" }));
    assert!(w.snapshot(1)["orders"].as_array().unwrap().is_empty());
}

#[test]
fn both_phones_show_the_end_of_an_online_game() {
    let mut w = staged_online(false, |state| {
        spawn_unit(
            state,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(4, 4),
        );
        spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(6, 6));
        spawn_unit(state, FOE, UnitKind::Spearman, Hex::from_offset(12, 6));
        state.setup.turn_limit = Some(state.turn + 1);
    });
    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    for phone in [0, 1] {
        // The turn's moments come from the host's events, as they do in a game on one phone.
        let snap = w.snapshot(phone);
        assert_eq!(snap["finished"], true, "{snap}");
        let mut snap = snap;
        while !["victory", "defeat", "draw"].contains(&snap["moment"]["kind"].as_str().unwrap()) {
            snap = w.play(phone, json!({ "m": "dismiss_moment" }));
        }
        // Leave game is on the report the plate opens.
        assert_eq!(snap["moment"]["primary"], "Game report");
        assert_eq!(snap["moment"]["later"], "View the map");
        assert!(snap["selected"].is_null(), "{}", snap["selected"]);
        let snap = w.play(phone, json!({ "m": "dismiss_moment" }));
        assert!(snap["moment"].is_null(), "{}", snap["moment"]);
        // Final standings shows it again, with no word from the host.
        let snap = w.play(phone, json!({ "m": "show_end" }));
        assert_eq!(snap["moment"]["replay"], true, "{}", snap["moment"]);
    }
}

/// Your fall offers the way out of an online game in the web's words.
#[test]
fn a_fallen_guest_can_leave_the_game() {
    let mut w = staged_online(false, |state| {
        for (player, column) in [(PlayerId(0), 3), (FOE, 18)] {
            let at = Hex::from_offset(column, 6);
            let settler = spawn_unit(state, player, UnitKind::Settler, at);
            legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        }
    });
    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    let snap = w.snapshot(1);
    assert_eq!(snap["moment"]["kind"], "fallen", "{snap}");
    assert_eq!(snap["moment"]["later"], "Leave game");
}

#[test]
fn a_guest_eliminated_while_away_is_told_when_it_returns() {
    // The guest has no city, so the turn eliminates it; its host and its rival play on.
    let mut w = staged_online(false, |state| {
        for (owner, c) in [(PlayerId(0), 4), (FOE, 18)] {
            let settler = spawn_unit(state, owner, UnitKind::Settler, Hex::from_offset(c, 6));
            legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        }
        spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(11, 6));
    });
    w.lose_network(1);
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(0), 2);
    assert!(w.snapshot(1)["moment"].is_null(), "still away");
    w.wait(3000.0);
    let snap = w.snapshot(1);
    assert_eq!(snap["finished"], false, "{snap}");
    assert_eq!(snap["moment"]["kind"], "fallen", "{}", snap["moment"]);
    assert_eq!(snap["moments_waiting"], 0, "told once");
    // The turn it happened is not known here, so none is named.
    assert_eq!(snap["moment"]["kicker"], "Eliminated");
    assert_eq!(snap["moment"]["later"], "Leave game");
}

#[test]
fn an_answer_lost_in_a_drop_never_pairs_with_the_next_orders() {
    let (mut spear, mut other) = (UnitId(0), UnitId(0));
    let mut w = staged_online(false, |state| {
        spear = no_gold_to_upgrade(state);
        other = spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(6, 6));
    });
    // A valid order goes to the host, and the network drops before the answer comes back.
    let session = w.phones[1].online.session().expect("a game on screen");
    for request in [
        json!({ "m": "select_unit", "unit": other.0 }),
        json!({ "m": "unit_order", "unit": other.0, "do": "disband", "on": true }),
    ] {
        session.call(&request.to_string()).unwrap();
    }
    let now = w.now;
    w.phones[1].call(r#"{"m":"pump"}"#, now);
    let conn = w.phones[1].socket.clone().expect("a socket").2;
    let sent = w.phones[1].online.take_out().expect("the orders");
    w.send_to_host(wire::encode_frame(conn, KIND_DATA, &sent));
    w.lose_network(1);
    // Offline, an order the host will refuse joins the plan.
    let kept = w.snapshot(1)["orders"].clone();
    assert_eq!(kept.as_array().unwrap().len(), 1, "{kept}");
    w.play(1, json!({ "m": "select_unit", "unit": spear.0 }));
    w.press(1, "upgrade");
    assert_eq!(w.snapshot(1)["orders"].as_array().unwrap().len(), 2);
    // Back again, the host's refusal is matched with the new list: only the refused order leaves.
    w.wait(3000.0);
    let snap = w.snapshot(1);
    assert_eq!(snap["online"]["connection"], "open", "{}", snap["online"]);
    assert_eq!(snap["orders"], kept, "the valid order stays");
}

#[test]
fn a_refused_ready_is_forgotten_once_connected_again() {
    let mut w = staged_online(false, |state| {
        spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(6, 6));
    });
    w.lose_network(1);
    let snap = w.play(1, json!({ "m": "end_turn" }));
    let said = "You can be Ready once you are connected again.";
    assert_eq!(snap["notice"], said, "{}", snap["online"]);
    w.wait(3000.0);
    let snap = w.snapshot(1);
    assert_eq!(snap["online"]["connection"], "open", "{}", snap["online"]);
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
}

#[test]
fn the_advisor_says_ready_online_and_is_quiet_once_ready_or_offline() {
    let mut unit = UnitId(0);
    let mut w = staged_online(false, |state| {
        unit = spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(6, 6));
    });
    let memory = json!({ "seen": ["report", "howToWin"] });
    w.play(1, json!({ "m": "advisor_memory", "memory": memory }));
    w.play(1, json!({ "m": "skip", "unit": unit.0, "on": true }));
    let snap = w.play(1, json!({ "m": "open_research" }));
    let eras = snap["research_page"]["eras"].as_array().unwrap().iter();
    let tech = eras
        .flat_map(|e| e["techs"].as_array().unwrap())
        .find(|t| t["state"] == "open")
        .unwrap()["tech"]
        .clone();
    w.play(1, json!({ "m": "research", "tech": tech }));
    w.play(1, json!({ "m": "close_picker" }));
    let snap = w.snapshot(1);
    assert_eq!(snap["decisions"], json!([]));
    let step = |snap: &Value| snap["advisor"]["steps"][0].clone();
    // The turn button reads Ready, so the step does too.
    assert_eq!(step(&snap)["instruction"], "Tap Ready.", "{snap}");
    assert_eq!(step(&snap)["target"]["name"], "turn");
    // Ready, and the host is not: the button would take Ready back, so nothing points at it.
    let snap = w.play(1, json!({ "m": "end_turn" }));
    assert_eq!(snap["online"]["ready"], true);
    assert!(snap["advisor"].is_null(), "{}", snap["advisor"]);
    let snap = w.play(1, json!({ "m": "end_turn", "ready": false }));
    assert_eq!(step(&snap)["instruction"], "Tap Ready.");
    // The button is off without the host, and back with it.
    w.lose_network(1);
    let snap = w.snapshot(1);
    assert_ne!(snap["online"]["connection"], "open");
    assert!(snap["advisor"].is_null(), "{}", snap["advisor"]);
    w.wait(3000.0);
    let snap = w.snapshot(1);
    assert_eq!(snap["online"]["connection"], "open");
    assert_eq!(step(&snap)["instruction"], "Tap Ready.");
}

#[test]
fn an_online_deal_table_says_it_has_no_price_and_a_new_turn_closes_it() {
    let mut team = 0;
    let mut w = staged_online(false, |state| {
        team = state.player(FOE).team.0;
        spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(10, 6));
        spawn_unit(state, FOE, UnitKind::Spearman, Hex::from_offset(11, 6));
    });
    // Its page says so once, over the offers, not on every row.
    let snap = w.play(1, json!({ "m": "open_empire", "team": team }));
    let page = &snap["empire"];
    assert_eq!(page["offers_note"], "No live price in online games.");
    let offers = page["offers"].as_array().unwrap();
    assert!(!offers.is_empty(), "{page}");
    assert!(offers.iter().all(|o| o["note"].is_null()), "{page}");
    let snap = w.play(
        1,
        json!({ "m": "open_deal", "team": team, "kind": "Alliance" }),
    );
    // The AI's answer is the host's: neither "would accept" nor a refusal.
    let deal = &snap["deal"];
    assert_eq!(deal["verdict"]["tone"], "muted", "{deal}");
    let text = deal["verdict"]["text"].as_str().unwrap();
    assert!(text.starts_with("Live price quotes aren"), "{text}");
    assert_eq!(
        deal["offer_enabled"], true,
        "the offer can still go: {deal}"
    );

    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 2);
    assert!(w.snapshot(1)["deal"].is_null());
}

/// An order that moves or stands `unit` this turn (`legatum_client::plan::unit_action`), in a list of orders.
fn acts(orders: &[Order], unit: UnitId) -> Vec<Order> {
    orders
        .iter()
        .filter(|o| legatum_client::plan::unit_action(o) == Some(unit))
        .cloned()
        .collect()
}

#[test]
fn a_guests_campaign_acts_at_ready_and_keeps_an_explicit_order() {
    let mut soldiers = Vec::new();
    let mut target = legatum_core::CityId(0);
    // The standard map: a campaign's look-ahead builds a whole map from the setup, and 24 x 16 is too small for one.
    let mut w = staged_online_on(None, true, |state| {
        let settler = spawn_unit(state, FOE, UnitKind::Settler, Hex::from_offset(11, 6));
        target = legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        // A city of its own, so the guest is not out of the game at the end of the turn.
        let settler = spawn_unit(state, GUEST, UnitKind::Settler, Hex::from_offset(3, 6));
        legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        soldiers = [5, 7]
            .map(|row| spawn_unit(state, GUEST, UnitKind::Rifleman, Hex::from_offset(7, row)))
            .to_vec();
        for u in state.units.values_mut().filter(|u| u.owner == GUEST) {
            u.campaign = Some(target);
        }
        // It keeps the city in sight; it is not in the campaign.
        spawn_unit(state, GUEST, UnitKind::Scout, Hex::from_offset(9, 6));
    });
    let (own, member) = (soldiers[0], soldiers[1]);
    assert_eq!(w.snapshot(1)["campaigns"][0]["units"], 2);
    // The player holds one member back: its order stands, and only the other marches with the campaign.
    w.play(1, json!({ "m": "select_unit", "unit": own.0 }));
    let snap = w.press(1, "skip");
    let plan = snap["orders"].clone();

    let snap = w.play(1, json!({ "m": "end_turn" }));
    assert_eq!(snap["online"]["ready"], true, "{}", snap["online"]);
    assert_eq!(
        snap["orders"], plan,
        "the plan on screen stays the player's"
    );
    let sent = w.orders_sent[&1].clone();
    assert_eq!(acts(&sent, own), vec![Order::SkipUnit { unit: own }]);
    assert!(
        sent.contains(&Order::SetCampaign {
            unit: own,
            city: None
        }),
        "it leaves the campaign: {sent:?}"
    );
    assert_eq!(acts(&sent, member).len(), 1, "{sent:?}");

    // Keep planning takes the campaign's orders back; Ready adds them again, once.
    let snap = w.play(1, json!({ "m": "end_turn", "ready": false }));
    assert_eq!(snap["online"]["ready"], false, "{}", snap["online"]);
    assert_eq!(
        serde_json::to_value(w.orders_sent[&1].clone()).unwrap(),
        plan
    );
    w.play(1, json!({ "m": "end_turn" }));
    assert_eq!(w.orders_sent[&1].clone(), sent);

    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 2);
    let snap = w.play(1, json!({ "m": "select_unit", "unit": own.0 }));
    assert_eq!(snap["selected"]["pos"], at(7, 5), "it held: {snap}");
    let snap = w.play(1, json!({ "m": "select_unit", "unit": member.0 }));
    assert_ne!(snap["selected"]["pos"], at(7, 7), "it marched");
    let campaign = &snap["campaigns"][0];
    assert_eq!(campaign["units"], 1, "{campaign}");
    assert_eq!(campaign["first"], member.0, "{campaign}");
}

/// Relaunching while Ready: the host holds the plan with the campaign's orders added, and hands that list to the new
/// session. The campaign's orders are not the player's, so its members stay in it; the player's own order stands.
#[test]
fn a_guest_who_relaunches_while_ready_keeps_its_campaign() {
    let mut soldiers = Vec::new();
    let mut w = staged_online_on(None, true, |state| {
        let settler = spawn_unit(state, FOE, UnitKind::Settler, Hex::from_offset(11, 6));
        let target =
            legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        let settler = spawn_unit(state, GUEST, UnitKind::Settler, Hex::from_offset(3, 6));
        legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        soldiers = [4, 6, 8]
            .map(|row| spawn_unit(state, GUEST, UnitKind::Rifleman, Hex::from_offset(7, row)))
            .to_vec();
        for u in state.units.values_mut().filter(|u| u.owner == GUEST) {
            u.campaign = Some(target);
        }
        spawn_unit(state, GUEST, UnitKind::Scout, Hex::from_offset(9, 6));
    });
    let (own, member) = (soldiers[0], soldiers[1]);
    // One member is held back by hand, and the guest goes Ready.
    w.play(1, json!({ "m": "select_unit", "unit": own.0 }));
    let plan = w.press(1, "skip")["orders"].clone();
    w.play(1, json!({ "m": "end_turn" }));
    let sent = w.orders_sent[&1].clone();
    assert_eq!(acts(&sent, member).len(), 1, "{sent:?}");

    // The app is closed and opened again: a new session takes the seat with the credential the phone kept.
    let kept = w.view(1)["kept"].clone();
    w.phones.push(Phone::with_kept("Bo", kept));
    w.call(2, json!({ "m": "list", "on": true }));
    w.call(2, json!({ "m": "join", "room": ROOM, "playing": true }));
    let snap = w.snapshot(2);
    assert_eq!(snap["online"]["ready"], false, "{}", snap["online"]);
    assert_eq!(snap["orders"], plan, "only the player's own order is back");
    assert_eq!(snap["campaigns"][0]["units"], 2, "{}", snap["campaigns"]);

    // Ready again sends what the first Ready sent, and the campaign marches.
    w.play(2, json!({ "m": "end_turn" }));
    let again = w.orders_sent[&2].clone();
    assert_eq!(again.len(), sent.len(), "{again:?}");
    assert!(sent.iter().all(|o| again.contains(o)), "{again:?}");
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(2), 2);
    let snap = w.play(2, json!({ "m": "select_unit", "unit": own.0 }));
    assert_eq!(snap["selected"]["pos"], at(7, 4), "it held: {snap}");
    let campaign = &snap["campaigns"][0];
    assert_eq!(campaign["units"], 2, "{campaign}");
}

#[test]
fn a_guests_aircraft_gets_the_hosts_forecast_and_a_new_turn_ends_its_aim() {
    let mut bomber = UnitId(0);
    let mut w = staged_online(true, |state| {
        let settler = spawn_unit(state, GUEST, UnitKind::Settler, Hex::from_offset(4, 6));
        let home =
            legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        bomber = state.alloc_unit_id();
        state.aircraft.push(Aircraft {
            id: bomber,
            kind: UnitKind::Bomber,
            city: home,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        spawn_unit(state, FOE, UnitKind::Rifleman, Hex::from_offset(6, 6));
        let settler = spawn_unit(state, FOE, UnitKind::Settler, Hex::from_offset(18, 6));
        legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
    });
    // The phone holds no game: the row waits for the host, then shows what the strike does.
    let snap = w.play(1, json!({ "m": "open_air", "plane": bomber.0 }));
    let page = &snap["air_page"];
    assert_eq!(page["forecasts_pending"], true, "{page}");
    assert_eq!(page["targets"][0]["result"], "", "{page}");
    // Nothing is suggested, before or after the answer: the filled button never changes by itself.
    assert!(page["best"].is_null(), "{page}");
    let page = w.snapshot(1)["air_page"].clone();
    assert_eq!(page["forecasts_pending"], false, "{page}");
    assert!(page["best"].is_null(), "{page}");
    let row = page["targets"][0].clone();
    let result = row["result"].as_str().unwrap().to_string();
    assert!(
        result.contains("health") || result == "Destroys it",
        "{row}"
    );

    w.play(
        1,
        json!({ "m": "aim_air", "plane": bomber.0, "aim": "strike" }),
    );
    w.play(1, json!({ "m": "tap", "hex": at(6, 6) }));
    let aimed = w.snapshot(1)["air_aim"]["target"].clone();
    assert_eq!(aimed["result"], result.as_str(), "{aimed}");
    assert_eq!(aimed["defender_hp"], 100, "{aimed}");
    assert!(
        aimed["defender_hp_after"].as_i64().unwrap() < 100,
        "{aimed}"
    );

    // Still aiming when the turn ends, with no unit to select next: the next turn starts without the aim, as a game
    // on this phone does.
    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 2);
    assert!(w.snapshot(1)["air_aim"].is_null());
}

#[test]
fn a_guests_strike_promises_nothing_before_the_host_answers() {
    let (mut first, mut second) = (UnitId(0), UnitId(0));
    let mut w = staged_online(true, |state| {
        let found = |state: &mut GameState, owner, col| {
            let settler = spawn_unit(state, owner, UnitKind::Settler, Hex::from_offset(col, 6));
            legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap()
        };
        let home = found(state, GUEST, 4);
        let target = found(state, FOE, 11);
        state
            .cities
            .get_mut(&target)
            .unwrap()
            .buildings
            .insert(legatum_core::BuildingKind::AirDefence);
        for id in [&mut first, &mut second] {
            *id = state.alloc_unit_id();
            state.aircraft.push(Aircraft {
                id: *id,
                kind: UnitKind::Bomber,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
        }
        spawn_unit(state, FOE, UnitKind::Tank, Hex::from_offset(8, 7));
        spawn_unit(state, FOE, UnitKind::Archer, Hex::from_offset(7, 6));
        spawn_unit(state, GUEST, UnitKind::Scout, Hex::from_offset(9, 6));
    });
    let aim = |w: &mut World, plane: UnitId, col: i32| {
        w.play(
            1,
            json!({ "m": "aim_air", "plane": plane.0, "aim": "strike" }),
        );
        let snap = w.play(1, json!({ "m": "tap", "hex": at(col, 6) }));
        snap["air_aim"]["target"].clone()
    };
    // An Air Defence the guest can see is said at once, before the host answers; the forecast adds its numbers.
    let t = aim(&mut w, first, 11);
    assert_eq!(t["result"], "Air Defence stops it", "{t}");
    assert!(t["intercept"].is_null(), "{t}");
    assert_eq!(t["safe"], false, "{t}");
    let t = w.snapshot(1)["air_aim"]["target"].clone();
    let line = t["intercept"].as_str().unwrap();
    assert!(line.starts_with("An Air Defence meets it"), "{t}");
    assert_eq!(t["result"], "Air Defence stops it", "{t}");
    assert_eq!(t["safe"], false, "{t}");

    // A target with none known: nothing says it is safe until the host does.
    let t = aim(&mut w, second, 7);
    assert_eq!(t["result"], "Working out the damage…", "{t}");
    assert!(t["intercept"].is_null(), "{t}");
    assert_eq!(t["safe"], false, "{t}");
    let t = w.snapshot(1)["air_aim"]["target"].clone();
    assert_eq!(t["safe"], true, "{t}");

    // One of the second aircraft's targets is answered, the others are not: the rows keep the map's order.
    let order = |page: &Value| -> Vec<Value> {
        let rows = page["targets"].as_array().unwrap();
        rows.iter().map(|r| r["at"].clone()).collect()
    };
    let page = w.play(1, json!({ "m": "open_air", "plane": second.0 }))["air_page"].clone();
    assert_eq!(page["forecasts_pending"], true, "{page}");
    assert_eq!(order(&page), vec![at(11, 6), at(8, 7), at(7, 6)], "{page}");
    // With every answer in, they go by the damage a strike does, the one the Air Defence stops last.
    let page = w.snapshot(1)["air_page"].clone();
    assert_eq!(page["forecasts_pending"], false, "{page}");
    assert_eq!(order(&page), vec![at(7, 6), at(8, 7), at(11, 6)], "{page}");
}

#[test]
fn a_guests_unit_page_says_what_an_upgrade_needs() {
    let mut spear = UnitId(0);
    let mut w = staged_online(false, |state| {
        spear = spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(10, 6));
    });
    w.play(1, json!({ "m": "select_unit", "unit": spear.0 }));
    let snap = w.press(1, "page");
    // The phone cannot ask the core, so the page reads the missing technology from the view.
    let why = snap["unit_page"]["upgrade"]["why"].as_str();
    assert!(why.is_some_and(|w| w == "Needs Mathematics."), "{why:?}");
}

#[test]
fn a_guest_turns_on_the_settle_lens_and_sees_the_world_map_from_its_own_view() {
    // An online seat holds no game: the lens and the world map work from the view the host sent.
    let mut w = started(false);
    let s = w.play(1, json!({ "m": "set_lens", "lens": "settle" }));
    assert!(s["notice"].is_null(), "{s}");
    assert_eq!(s["lens"]["lens"], "settle", "{}", s["lens"]);
    assert!(s["lens"]["best"].is_array());
    assert!(
        s["world"]["alarms"].as_array().unwrap().is_empty(),
        "{}",
        s["world"]
    );
    let s = w.play(1, json!({ "m": "set_lens", "lens": "default" }));
    assert_eq!(s["lens"]["lens"], "default");
    // The host's own seat too.
    let s = w.play(0, json!({ "m": "set_lens", "lens": "settle" }));
    assert_eq!(s["lens"]["lens"], "settle");
}

#[test]
fn a_finished_online_game_opens_on_its_end_with_no_lens_on() {
    let mut w = staged_online(false, |state| {
        spawn_unit(
            state,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(4, 4),
        );
        spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(6, 6));
        spawn_unit(state, FOE, UnitKind::Spearman, Hex::from_offset(12, 6));
        state.setup.turn_limit = Some(state.turn + 1);
    });
    let snap = w.play(1, json!({ "m": "set_lens", "lens": "settle" }));
    assert_eq!(snap["lens"]["lens"], "settle", "{}", snap["lens"]);
    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    // The map tools go with the end of the game, so the lens left on goes too.
    let snap = w.snapshot(1);
    assert_eq!(snap["finished"], true, "{snap}");
    assert_eq!(snap["lens"]["lens"], "default", "{}", snap["lens"]);

    // The seat opened afresh on another phone: the standings, no unit in hand and no lens.
    let kept = w.view(1)["kept"].clone();
    w.phones.push(Phone::with_kept("Bo", kept));
    w.call(2, json!({ "m": "list", "on": true }));
    w.call(2, json!({ "m": "join", "room": ROOM, "playing": true }));
    assert_eq!(w.view(2)["screen"], "game", "{}", w.view(2));
    let snap = w.snapshot(2);
    assert_eq!(snap["finished"], true, "{snap}");
    let kind = snap["moment"]["kind"].as_str().expect("the end is shown");
    assert!(["victory", "defeat", "draw"].contains(&kind), "{kind}");
    assert!(snap["selected"].is_null(), "{}", snap["selected"]);
    assert_eq!(snap["lens"]["lens"], "default", "{}", snap["lens"]);
    assert!(snap["lens"]["best"].as_array().unwrap().is_empty());
}

/// A veteran Spearman of the guest's at level 3, a Fighter with a promotion waiting and a Bomber, both in its city.
fn veterans_online() -> (World, UnitId, UnitId, UnitId) {
    let (mut vet, mut fighter, mut bomber) = (UnitId(0), UnitId(0), UnitId(0));
    let w = staged_online(false, |state| {
        let settler = spawn_unit(state, GUEST, UnitKind::Settler, Hex::from_offset(4, 6));
        let home =
            legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        // The host's seat and a rival live on, so the game goes on after the turn.
        for (owner, col) in [(PlayerId(0), 12), (FOE, 19)] {
            let settler = spawn_unit(state, owner, UnitKind::Settler, Hex::from_offset(col, 10));
            legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
        }
        vet = spawn_unit(state, GUEST, UnitKind::Spearman, Hex::from_offset(5, 6));
        let u = state.units.get_mut(&vet).unwrap();
        u.xp = 100;
        u.promotions = vec![
            legatum_core::VeteranPerk::Bulwark,
            legatum_core::VeteranPerk::HoldTheLine,
            legatum_core::VeteranPerk::Stalwart,
        ];
        for (id, kind, xp) in [
            (&mut fighter, UnitKind::Fighter, 20),
            (&mut bomber, UnitKind::Bomber, 0),
        ] {
            *id = state.alloc_unit_id();
            state.aircraft.push(Aircraft {
                id: *id,
                kind,
                city: home,
                hp: 100,
                xp,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
        }
    });
    (w, vet, fighter, bomber)
}

/// An online seat holds no game: names, perks and an aircraft's Disband go to the host as orders, which it takes
/// when the turn ends.
#[test]
fn a_guest_names_a_veteran_promotes_an_aircraft_and_disbands_another() {
    let (mut w, vet, fighter, bomber) = veterans_online();
    let snap = w.play(
        1,
        json!({ "m": "rename", "unit": vet.0, "name": "The Iron Wall" }),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    let page = w.play(1, json!({ "m": "open_air", "plane": fighter.0 }))["air_page"].clone();
    let perk = page["promotion"]["choices"][0]["perk"].clone();
    assert!(perk.is_string(), "{page}");
    let snap = w.play(
        1,
        json!({ "m": "promote_aircraft", "plane": fighter.0, "perk": perk }),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    let snap = w.play(
        1,
        json!({ "m": "disband_aircraft", "plane": bomber.0, "on": true }),
    );
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    assert_eq!(
        snap["air_page"]["disband"]["on"], true,
        "{}",
        snap["air_page"]
    );
    // The host takes all three: nothing comes back refused.
    w.play(1, json!({ "m": "snapshot" }));
    let snap = w.snapshot(1);
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);
    let orders = snap["orders"].to_string();
    for kind in ["RenameUnit", "PromoteUnit", "DisbandUnit"] {
        assert!(orders.contains(kind), "{kind} in {orders}");
    }
    // Each has its row in This turn, with its ×.
    w.play(1, json!({ "m": "deselect" }));
    let rows = w.play(1, json!({ "m": "open_this_turn" }))["turn_list"]["page"]["orders"].clone();
    let lines: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["line"].as_str().unwrap_or(""))
        .collect();
    assert!(
        lines.contains(&"Named “The Iron Wall” at turn end"),
        "{rows}"
    );
    assert!(lines.contains(&"Disbands at turn end"), "{rows}");
    assert!(lines.iter().any(|l| l.starts_with("Takes ")), "{rows}");
    w.play(1, json!({ "m": "close_page" }));

    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 2);
    let snap = w.snapshot(1);
    assert_eq!(snap["finished"], false);
    let planes = snap["aircraft"].as_array().unwrap();
    assert_eq!(planes.len(), 1, "the Bomber is disbanded: {planes:?}");
    let page = w.play(1, json!({ "m": "open_air", "plane": fighter.0 }))["air_page"].clone();
    assert_eq!(page["perks"][0]["chosen_now"], false, "{page}");
    assert_eq!(page["perks"].as_array().unwrap().len(), 1);
    w.play(1, json!({ "m": "select_unit", "unit": vet.0 }));
    let page = w.press(1, "page")["unit_page"].clone();
    assert_eq!(page["name"], "The Iron Wall", "{page}");
}

#[test]
fn a_guests_keshig_aims_its_ranged_attack_through_the_host() {
    let mut keshig = UnitId(0);
    let mut w = staged_online(true, |state| {
        state.player_mut(GUEST).faction = Faction::Mongols;
        keshig = spawn_unit(state, GUEST, UnitKind::Cataphract, Hex::from_offset(6, 6));
        spawn_unit(state, FOE, UnitKind::Spearman, Hex::from_offset(8, 6));
    });
    w.play(1, json!({ "m": "select_unit", "unit": keshig.0 }));
    let snap = w.press(1, "aim");
    assert_eq!(snap["preview"]["ranged"], true, "{}", snap["preview"]);
    // The host answers the forecast.
    let snap = w.snapshot(1);
    assert!(
        snap["preview"]["forecast"].is_object(),
        "{}",
        snap["preview"]
    );
    let snap = w.play(1, json!({ "m": "tap", "hex": at(8, 6) }));
    assert!(
        snap["orders"].to_string().contains("RangedAttack"),
        "{}",
        snap["orders"]
    );
    w.play(1, json!({ "m": "snapshot" }));
    assert!(w.snapshot(1)["notice"].is_null());
}

/// Found a city for each of these players in its column, on row 6.
fn cities(state: &mut GameState, at: &[(PlayerId, i32)]) {
    for (owner, column) in at {
        let settler = spawn_unit(
            state,
            *owner,
            UnitKind::Settler,
            Hex::from_offset(*column, 6),
        );
        legatum_core::rules::cities::found_city(state, settler, &mut Vec::new()).unwrap();
    }
}

/// The guest's team falls while the host and a rival play on: the guest watches, Ready by itself, and chooses whose
/// eyes the map is seen through (the web's "Watch the rest of the game"). Its seat stays its own throughout.
#[test]
fn a_guest_whose_team_is_out_watches_through_any_empires_eyes() {
    // The guest shares a team with an AI empire that has nothing: both fall at the end of the turn.
    let save = staged_save_with(
        Some((24, 16)),
        false,
        |setup| setup.players[1].team = setup.players[7].team,
        |state| cities(state, &[(PlayerId(0), 3), (FOE, 18)]),
    );
    let mut w = host_save(&save);
    // Still in the game: no watch screen.
    assert!(w.snapshot(1)["online"]["watch"].is_null());
    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    let snap = w.snapshot(1);
    assert_eq!(snap["turn"], 2, "{snap}");
    assert_eq!(snap["moment"]["kind"], "fallen", "{}", snap["moment"]);
    assert_eq!(snap["moment"]["primary"], "Watch the rest of the game");
    let snap = w.play(1, json!({ "m": "dismiss_moment" }));
    assert!(snap["moment"].is_null(), "{}", snap["moment"]);
    assert!(
        snap["selected"].is_null(),
        "nothing to command: {}",
        snap["selected"]
    );

    // The whole map, and every empire's eyes to choose from.
    let watch = snap["online"]["watch"].clone();
    assert!(watch.is_object(), "{}", snap["online"]);
    assert_eq!(watch["turn"], 2);
    assert_eq!(watch["perspective"]["name"], "God view", "{watch}");
    assert_eq!(
        watch["perspectives"].as_array().unwrap().len(),
        9,
        "{watch}"
    );
    assert!(!watch["leaders"].as_array().unwrap().is_empty());
    // A human still plays: the turn waits for the host, and this seat is Ready by itself.
    assert_eq!(watch["paces"], false);
    assert_eq!(watch["line"], "Waiting for Ada", "{watch}");
    assert_eq!(snap["online"]["ready"], true, "{}", snap["online"]);
    assert_eq!(snap["me"], 1);

    // A tap only looks.
    let snap = w.play(1, json!({ "m": "tap", "hex": at(18, 6) }));
    assert!(snap["selected"].is_null(), "{}", snap["selected"]);

    // The rival's eyes: the host sends its view, and the map opens on it under a new handle.
    let map = watch["map"].as_u64().unwrap();
    w.play(1, json!({ "m": "watch_perspective", "who": FOE.0 }));
    let snap = w.snapshot(1);
    let watch = snap["online"]["watch"].clone();
    assert_eq!(snap["me"], FOE.0, "the view is the rival's");
    assert_eq!(watch["perspective"]["who"], FOE.0, "{watch}");
    assert_ne!(watch["map"].as_u64().unwrap(), map, "a new handle");
    assert!(snap["moment"].is_null(), "{}", snap["moment"]);
    assert!(snap["notice"].is_null(), "{}", snap["notice"]);

    // The host plays on; the guest follows through the rival's eyes, and no moment of the rival's is told as its own.
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(1), 3);
    let snap = w.snapshot(1);
    assert_eq!(snap["online"]["watch"]["perspective"]["who"], FOE.0);
    assert!(snap["moment"].is_null(), "{}", snap["moment"]);
    assert_eq!(snap["online"]["ready"], true, "Ready again by itself");

    // Back to the whole map: the seat's own anchor, and its fall is not told again.
    w.play(1, json!({ "m": "watch_perspective", "who": null }));
    let snap = w.snapshot(1);
    assert_eq!(snap["me"], 1);
    assert_eq!(snap["online"]["watch"]["perspective"]["name"], "God view");
    assert!(snap["moment"].is_null(), "{}", snap["moment"]);
}

/// A fallen seat whose teammate still plays sees its team's view and cannot choose another (the host refuses it).
#[test]
fn a_fallen_guest_whose_teammate_plays_on_watches_its_teams_view() {
    let mut w = staged_online(false, |state| {
        cities(state, &[(PlayerId(0), 3), (FOE, 18)]);
    });
    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    let snap = w.play(1, json!({ "m": "dismiss_moment" }));
    let watch = snap["online"]["watch"].clone();
    assert!(watch.is_object(), "{}", snap["online"]);
    assert!(watch["perspective"].is_null(), "{watch}");
    assert!(watch["perspectives"].as_array().unwrap().is_empty());
    let snap = w.play(1, json!({ "m": "watch_perspective", "who": FOE.0 }));
    assert!(
        snap["notice"].as_str().unwrap().contains("whole team"),
        "{}",
        snap["notice"]
    );
    assert_eq!(w.snapshot(1)["me"], 1);
}

/// Once every human empire has fallen, the first connected seat moves the AI's turns on (the web's
/// `observerController`): the host here, one turn at a time or playing; the guest is Ready by itself.
#[test]
fn when_every_human_has_fallen_the_first_seat_moves_the_game_on() {
    let mut w = staged_online(false, |state| {
        cities(state, &[(FOE, 18), (PlayerId(3), 4)]);
    });
    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    for phone in [0, 1] {
        let snap = w.play(phone, json!({ "m": "dismiss_moment" }));
        assert_eq!(snap["finished"], false, "{snap}");
    }
    let host = w.snapshot(0)["online"].clone();
    assert_eq!(host["watch"]["paces"], true, "{host}");
    // The watch screen replaces the top bar: its menu still offers the host's Save to file, which works while watching.
    assert_eq!(host["host"], true);
    let saved = w.phones[0]
        .online
        .hosted_save(9_000)
        .expect("the host saves while watching");
    assert_eq!(
        legatum_client::savefile::parse_save_file(&saved)
            .unwrap()
            .turn,
        2
    );
    assert!(host["watch"]["line"].is_null());
    assert_eq!(host["ready"], false, "the host moves it on");
    // Through a living empire's eyes the host is not Ready, but that empire's decisions are not its own: no advice.
    w.play(0, json!({ "m": "watch_perspective", "who": FOE.0 }));
    let snap = w.snapshot(0);
    assert_eq!(snap["online"]["ready"], false);
    assert!(snap["advisor"].is_null(), "{}", snap["advisor"]);
    assert_eq!(snap["advisor_pending"], false);
    let practice = snap["advisor_memory"]["practice"].clone();
    let guest = w.snapshot(1)["online"].clone();
    assert_eq!(guest["watch"]["paces"], false, "{guest}");
    assert_eq!(guest["watch"]["line"], "Ada controls the remaining turns.");
    assert_eq!(guest["ready"], true);

    // One turn. Moving a watched turn on is no practice of End turn.
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(0), 3);
    assert_eq!(w.snapshot(0)["advisor_memory"]["practice"], practice);
    assert_eq!(w.turn(1), 3);
    assert!(w.snapshot(1)["moment"].is_null());
    // Play: the turn stays its time, then Ready goes.
    let snap = w.play(0, json!({ "m": "watch_play", "on": true }));
    let watch = snap["online"]["watch"].clone();
    assert_eq!(watch["playing"], true);
    assert!(watch["next_in_ms"].as_u64().unwrap() >= 900, "{watch}");
    let snap = w.play(0, json!({ "m": "watch_play", "on": false }));
    assert!(snap["online"]["watch"]["next_in_ms"].is_null());
}

// ---- Host a saved game (Multiplayer's Host a saved game, the web's `hostOnlineFromSave`) ----

/// `game` (an engine save) as the save file the web's Save to file writes, at turn 1 with the two humans' names.
fn save_file(game: &Value) -> String {
    legatum_client::envelope::build_envelope(
        game.to_string(),
        legatum_client::envelope::EnvelopeInfo {
            turn: 1,
            names: vec!["Ada".into(), "Bo".into()],
            saved_at_ms: 1_000,
            ..Default::default()
        },
    )
    .to_text()
}

/// The line that names the staged two-human save at turn 1: its humans' peoples, as the title names a game.
fn saved_line() -> String {
    format!(
        "{} & {} · Turn 1",
        legatum_core::data::faction_name(Faction::Switzerland),
        legatum_core::data::faction_name(Faction::Byzantium)
    )
}

#[test]
fn a_saved_game_with_other_players_is_hosted_and_a_friend_takes_their_seat() {
    let file = save_file(&staged_save(Some((24, 16)), false, |_| {}));
    let mut w = World::new(&["Ada", "Bo"]);
    w.call(0, json!({ "m": "list", "on": true }));
    w.phones[0].online.choose_save(&file);
    let v = w.view(0);
    // The save is why the player came: hosting it leads, and the dock names it.
    assert_eq!(v["host_save"], json!(saved_line()), "{v}");
    assert_eq!(v["host_line"], json!(saved_line()), "{v}");
    assert_eq!(v["host_leads"], true, "{v}");
    assert!(v["notice"].is_null(), "{v}");

    // Host takes seat 0 and plays at once; the save is no longer chosen.
    let v = w.call(0, json!({ "m": "host" }));
    assert!(v.notice.is_none(), "{:?}", v.notice);
    let v = w.view(0);
    assert_eq!(v["screen"], "game", "{v}");
    assert!(v["host_save"].is_null(), "{v}");

    // The other human seat is open for a friend to take from the list.
    w.call(1, json!({ "m": "list", "on": true }));
    w.call(1, json!({ "m": "join", "room": ROOM, "playing": true }));
    let seats = w.view(1)["room"]["game_seats"].clone();
    assert_eq!(seats.as_array().map(Vec::len), Some(1), "{seats}");
    assert_eq!(seats[0]["seat"], 1, "{seats}");
    w.call(1, json!({ "m": "game_take", "seat": 1 }));
    assert_eq!(w.view(1)["screen"], "game", "{}", w.view(1));
    w.play(1, json!({ "m": "end_turn" }));
    w.play(0, json!({ "m": "end_turn" }));
    assert_eq!(w.turn(0), 2);

    // The host's Save to file is the web's online save, and it can be hosted again.
    let again = w.phones[0]
        .online
        .hosted_save(9_000)
        .expect("the host keeps the game");
    let envelope = legatum_client::savefile::parse_save_file(&again).unwrap();
    assert_eq!(envelope.turn, 2);
    // Named as the game names its humans (the staged save's are "Player 1" and "Player 2").
    assert_eq!(envelope.names.len(), 2, "{:?}", envelope.names);
    assert_eq!(envelope.extra.get("online"), Some(&json!(true)));
    assert_eq!(legatum_client::savefile::human_seats(&envelope.game), 2);
    assert_eq!(legatum_native::session::save_humans(&again), 2);
    // A guest has no such file: the host keeps the game.
    assert!(w.phones[1].online.hosted_save(9_000).is_err());

    let mut later = World::new(&["Ada"]);
    later.phones[0].online.choose_save(&again);
    let v = later.view(0);
    assert!(v["notice"].is_null(), "{v}");
    assert!(
        v["host_save"]
            .as_str()
            .is_some_and(|l| l.contains("Turn 2")),
        "{v}"
    );
    assert_eq!(later.call(0, json!({ "m": "host" })).screen, "game");
}

#[test]
fn a_save_that_cannot_be_hosted_is_refused_in_the_webs_words() {
    use legatum_client::savefile::{NOT_A_SAVE_MESSAGE, older_rules_message};
    let mut w = World::new(&["Ada"]);
    let refused = |w: &mut World, text: &str| {
        w.phones[0].online.choose_save(text);
        let v = w.view(0);
        assert!(v["host_save"].is_null(), "{v}");
        v["notice"].as_str().unwrap_or_default().to_string()
    };
    assert_eq!(refused(&mut w, "<html>"), NOT_A_SAVE_MESSAGE);
    let mut older = staged_save(Some((24, 16)), false, |_| {});
    older["save_version"] = json!(1);
    assert_eq!(
        refused(&mut w, &save_file(&older)),
        older_rules_message(None)
    );
    let good = save_file(&staged_save(Some((24, 16)), false, |_| {}));
    let mut native: Value = serde_json::from_str(&good).unwrap();
    native["client"] = json!("native");
    assert_eq!(
        refused(&mut w, &native.to_string()),
        legatum_native::online::CANNOT_HOST_SAVE
    );

    // A good one clears the refusal; Host a new game instead drops it.
    w.phones[0].online.choose_save(&good);
    let v = w.view(0);
    assert!(v["notice"].is_null(), "{v}");
    assert_eq!(v["host_save"], json!(saved_line()));
    w.call(0, json!({ "m": "drop_save" }));
    let v = w.view(0);
    assert!(v["host_save"].is_null(), "{v}");
    assert_eq!(v["host_line"], "Friends join you");
    // Hosting now starts a new game's room.
    assert_eq!(w.call(0, json!({ "m": "host" })).screen, "room");
}

#[test]
fn a_refused_host_keeps_the_save_chosen_for_the_next_try() {
    let mut w = World::new(&["Ada"]);
    w.refuse_rooms = Some(30);
    w.call(0, json!({ "m": "list", "on": true }));
    w.phones[0]
        .online
        .choose_save(&save_file(&staged_save(Some((24, 16)), false, |_| {})));
    assert_eq!(w.call(0, json!({ "m": "host" })).screen, "home");
    let v = w.view(0);
    assert_eq!(v["host_save"], json!(saved_line()), "{v}");
    w.refuse_rooms = None;
    w.wait(31_000.0);
    assert_eq!(w.call(0, json!({ "m": "host" })).screen, "game");
}

#[test]
fn a_kept_autosave_with_other_players_is_hosted_from_the_title() {
    let dir = std::env::temp_dir().join(format!("legatum-online-autosave-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = save_file(&staged_save(Some((24, 16)), false, |_| {}));
    let meta = legatum_native::saves::SaveMeta {
        campaign: "web-1".into(),
        turn: 1,
        saved_at: legatum_client::envelope::iso_timestamp(1_000),
        label: "Ada & Bo".into(),
        faction: None,
        humans: None,
        orders: false,
        finished: false,
    };
    legatum_native::saves::keep(&dir, &meta, &file).unwrap();
    assert_eq!(legatum_native::saves::latest(&dir).unwrap().humans, Some(2));

    let mut w = World::new(&["Ada"]);
    let path = dir.to_str().unwrap();
    let v = w.call(
        0,
        json!({ "m": "choose_autosave", "dir": path, "campaign": "web-1", "turn": 2 }),
    );
    assert_eq!(
        v.notice.as_deref(),
        Some(legatum_native::online::SAVE_GONE),
        "a turn the store does not keep"
    );
    let v = w.call(
        0,
        json!({ "m": "choose_autosave", "dir": path, "campaign": "web-1", "turn": 1 }),
    );
    assert!(v.notice.is_none(), "{:?}", v.notice);
    assert_eq!(v.host_save, Some(saved_line()));
    assert_eq!(w.call(0, json!({ "m": "host" })).screen, "game");
    let _ = std::fs::remove_dir_all(&dir);
}
