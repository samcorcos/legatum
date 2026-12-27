//! The online host's protocol, end to end through `NetHost` as the browser host drives it: the
//! host's own connection is local, every other peer is a guest through the relay. Messages are
//! drained after every step, as `app/src/browserHost.ts` does.
use legatum_core::{
    Faction, GameSetup, Order, PlayerId, PlayerView, TechId, UnitKind, player_view,
};
use legatum_wasm::{
    host::net::{NetHost, PRE_JOIN_TIMEOUT_MS},
    json as game_json,
    session::{BrainKind, Session},
};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, VecDeque},
    rc::Rc,
};

/// What the browser keeps between host sessions: the online autosave and game histories.
#[derive(Default)]
struct Disk {
    save: RefCell<Option<String>>,
    recordings: RefCell<Vec<String>>,
}

impl Disk {
    fn new() -> Rc<Self> {
        Rc::new(Self::default())
    }

    fn autosave(&self) -> String {
        self.save.borrow().clone().expect("an autosave")
    }
}

struct World {
    host: NetHost,
    inboxes: BTreeMap<u64, VecDeque<String>>,
    closed: BTreeSet<u64>,
    now: f64,
    disk: Rc<Disk>,
}

impl World {
    fn pump(&mut self) {
        for out in self.host.drain(self.now) {
            let inbox = self.inboxes.entry(out.conn).or_default();
            inbox.extend(out.texts);
            if out.close {
                self.closed.insert(out.conn);
            }
        }
        if let Some(save) = self.host.take_save() {
            *self.disk.save.borrow_mut() = Some(save);
        }
        self.disk
            .recordings
            .borrow_mut()
            .extend(self.host.take_recordings());
    }
}

struct Running {
    world: Rc<RefCell<World>>,
    tokens: RefCell<BTreeMap<usize, String>>,
}

/// An admin call's answer, shaped like the old HTTP reply.
struct Reply {
    status: u16,
    body: Value,
}

impl Reply {
    fn status(&self) -> u16 {
        self.status
    }

    fn json(&self) -> Value {
        self.body.clone()
    }

    /// The body of a successful reply.
    fn ok_json(&self) -> Value {
        assert_eq!(self.status, 200, "{}", self.body);
        self.body.clone()
    }
}

impl Running {
    fn start(disk: &Rc<Disk>) -> Self {
        Self::start_with_checkpoint_turns(disk, 5)
    }

    fn start_with_checkpoint_turns(disk: &Rc<Disk>, checkpoint_turns: u32) -> Self {
        let save = disk.save.borrow().clone();
        let host = NetHost::with_checkpoints(save.as_deref(), checkpoint_turns).unwrap();
        let world = Rc::new(RefCell::new(World {
            host,
            inboxes: BTreeMap::new(),
            closed: BTreeSet::new(),
            now: 0.0,
            disk: disk.clone(),
        }));
        world.borrow_mut().pump();
        Self {
            world,
            tokens: RefCell::new(BTreeMap::new()),
        }
    }

    /// Runs the host's clock forward.
    fn advance(&self, ms: f64) {
        let mut world = self.world.borrow_mut();
        world.now += ms;
        let now = world.now;
        world.host.tick(now);
        world.pump();
    }

    fn admin(&self, f: impl FnOnce(&mut NetHost) -> Result<(), String>) -> Reply {
        let mut world = self.world.borrow_mut();
        let result = f(&mut world.host);
        world.pump();
        match result {
            Ok(()) => Reply {
                status: 200,
                body: serde_json::to_value(world.host.status(true)).unwrap(),
            },
            Err(message) => Reply {
                status: 400,
                body: json!({"type": "error", "message": message}),
            },
        }
    }

    fn status(&self) -> Value {
        serde_json::to_value(self.world.borrow().host.status(true)).unwrap()
    }

    fn create(&self, setup: &GameSetup) -> Value {
        self.tokens.borrow_mut().clear();
        let setup = game_json::setup_to_value(setup).to_string();
        let reply = self.admin(|host| host.new_game(&setup));
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body
    }

    fn try_create(&self, setup: &Value) -> Reply {
        self.admin(|host| host.new_game(&setup.to_string()))
    }

    fn load(&self, save: &str) -> Reply {
        self.admin(|host| host.load_game(save))
    }

    fn save(&self) -> String {
        self.world.borrow().host.save_game().unwrap()
    }

    /// The host's own connection, in its tab.
    fn peer(&self) -> Peer {
        self.connect(true)
    }

    /// A guest through the relay.
    fn guest(&self) -> Peer {
        self.connect(false)
    }

    fn connect(&self, local: bool) -> Peer {
        let mut world = self.world.borrow_mut();
        let now = world.now;
        let conn = world.host.connect(local, now).expect("admitted");
        world.pump();
        Peer {
            world: self.world.clone(),
            conn,
            open: true,
            game_id: String::new(),
            turn: 0,
            token: String::new(),
        }
    }

    fn join(&self, seat: usize) -> (Peer, PlayerView) {
        let mut peer = self.peer();
        let saved = self.tokens.borrow().get(&seat).cloned();
        peer.token = match saved {
            Some(token) => token,
            None => {
                peer.send(json!({"type":"game_take", "seat":seat}));
                let token = peer.until("seat_token")["token"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                self.tokens.borrow_mut().insert(seat, token.clone());
                token
            }
        };
        peer.send(json!({"type": "join", "seat": seat, "name": format!("Human {seat}"), "token":peer.token}));
        let welcome = peer.until("welcome");
        assert_eq!(welcome["seat"], seat);
        assert!(welcome["game_id"].is_string());
        let view = serde_json::from_value(peer.until("view")["view"].clone()).unwrap();
        (peer, view)
    }
}

struct Peer {
    world: Rc<RefCell<World>>,
    conn: u64,
    open: bool,
    game_id: String,
    turn: u32,
    token: String,
}

impl Drop for Peer {
    fn drop(&mut self) {
        self.close();
    }
}

impl Peer {
    /// The peer's socket closes (the relay reports it, or the host's own tab drops it).
    fn close(&mut self) {
        if std::mem::take(&mut self.open) {
            let mut world = self.world.borrow_mut();
            world.host.disconnect(self.conn);
            world.pump();
        }
    }

    fn send(&mut self, value: Value) {
        let mut world = self.world.borrow_mut();
        let now = world.now;
        world.host.receive(self.conn, &value.to_string(), now);
        world.pump();
    }

    fn try_next(&mut self) -> Option<Value> {
        let text = self
            .world
            .borrow_mut()
            .inboxes
            .entry(self.conn)
            .or_default()
            .pop_front()?;
        let value: Value = serde_json::from_str(&text).unwrap();
        if value["type"] == "welcome" {
            self.game_id = value["game_id"].as_str().unwrap().into();
        }
        if value["type"] == "view" {
            self.turn = value["view"]["turn"].as_u64().unwrap() as u32;
        }
        Some(value)
    }

    fn next(&mut self) -> Value {
        self.try_next().expect("no message from the host")
    }

    /// The host closed this connection, and nothing is left to read.
    fn is_closed(&mut self) -> bool {
        let closed = self.world.borrow().closed.contains(&self.conn);
        closed && self.try_next().is_none()
    }

    fn until(&mut self, kind: &str) -> Value {
        loop {
            let message = self.next();
            if message["type"] == kind {
                return message;
            }
            assert_ne!(
                message["type"], "error",
                "unexpected server error: {message}"
            );
        }
    }

    fn seats(&mut self, predicate: impl Fn(&Value) -> bool) -> Value {
        loop {
            let message = self.until("seats");
            if predicate(&message["seats"]) {
                return message["seats"].clone();
            }
        }
    }

    fn ready(&mut self, ready: bool) {
        self.send(
            json!({"type": "ready", "game_id": self.game_id, "turn": self.turn, "ready": ready}),
        );
    }

    fn orders(&mut self, orders: &[Order]) -> Value {
        self.send(
            json!({"type": "orders", "game_id": self.game_id, "turn": self.turn, "orders": orders}),
        );
        self.until("validation")
    }

    fn turn(&mut self, expected: u32, me: u8) -> Value {
        let turn = self.until("turn");
        assert_eq!(turn["turn"], expected);
        assert!(turn["hash"].as_str().unwrap().parse::<u64>().is_ok());
        // The view must immediately follow this client's turn report.
        let message = self.next();
        assert_eq!(message["type"], "view");
        assert_eq!(message["view"]["turn"], expected);
        assert_eq!(message["view"]["me"], me);
        turn
    }
}

fn setup() -> GameSetup {
    GameSetup::standard(u64::MAX - 7, [Faction::India, Faction::Byzantium])
}

fn human_orders(view: &PlayerView) -> Vec<Order> {
    let capital = view.cities.iter().find(|c| c.owner == view.me).unwrap();
    vec![
        Order::SetProduction {
            city: capital.id,
            item: capital.detail.as_ref().unwrap().options[0].item,
        },
        Order::SetResearch {
            tech: if view.me == PlayerId(0) {
                TechId::BronzeWorking
            } else {
                TechId::Irrigation
            },
        },
    ]
}

// Build the cityless state these readiness tests need. New games now begin with capitals,
// so eliminating a seat by disbanding its opening Settler is no longer possible.
fn remove_capitals(server: &Running, seats: &[PlayerId]) {
    let mut state = game_json::parse_state(&server.save()).unwrap();
    state.cities.retain(|_, city| !seats.contains(&city.owner));
    for tile in &mut state.map.tiles {
        if tile.owner.is_some_and(|owner| seats.contains(&owner)) {
            tile.owner = None;
            tile.city = None;
        }
    }
    assert_eq!(server.load(&game_json::state_to_json(&state)).status(), 200);
}

#[test]
fn the_status_says_a_running_game_has_missions_only_when_it_does() {
    let root = Disk::new();
    let server = Running::start(&root);
    assert!(server.create(&setup()).get("missions").is_none());
    let mut on = setup();
    on.rule_experiments.missions = true;
    assert_eq!(server.create(&on)["missions"], true);
}

#[test]
fn two_seats_resolve_native_turn_with_private_views_and_restartable_autosave() {
    let root = Disk::new();
    let server = Running::start(&root);
    let status = server.status();
    assert_eq!(status["mode"], "server");
    assert_eq!(status["is_local"], true);
    assert_eq!(status["has_game"], false);
    // Only a running game with Mission trees says so; an older guest ignores it.
    assert!(status.get("missions").is_none());
    assert_eq!(status["seats"], json!([]));
    let status = server.create(&setup());
    assert_eq!(status["turn"], 1);
    assert_eq!(status["seats"].as_array().unwrap().len(), 2);
    let (mut a, first_a) = server.join(0);
    let (mut b, first_b) = server.join(1);
    assert_eq!((first_a.me, first_b.me), (PlayerId(0), PlayerId(1)));
    for peer in [&mut a, &mut b] {
        let seats = peer.seats(|s| s[0]["connected"] == true && s[1]["connected"] == true);
        assert_eq!(seats[0]["name"], "Human 0");
        assert_eq!(seats[1]["faction"], "Byzantium");
    }
    let orders_a = human_orders(&first_a);
    let orders_b = human_orders(&first_b);
    assert_eq!(a.orders(&orders_a)["errors"], json!([]));
    assert_eq!(b.orders(&orders_b)["errors"], json!([]));
    a.seats(|s| s[0]["orders"] == 2 && s[1]["orders"] == 2);
    a.ready(true);
    b.seats(|s| s[0]["ready"] == true && s[1]["ready"] == false);
    assert_eq!(server.status()["turn"], 1);
    b.ready(true);
    let turn_a = a.until("turn");
    let view_a = a.next();
    let turn_b = b.until("turn");
    let view_b = b.next();
    assert_eq!(turn_a["turn"], 2);
    assert_eq!(turn_b["turn"], 2);
    assert_eq!(turn_a["hash"], turn_b["hash"]);
    assert!(turn_a["hash"].is_string());
    assert_eq!(turn_a["finished"], false);
    assert_eq!(turn_a["winner"], Value::Null);
    for view in [&view_a, &view_b] {
        assert_eq!(view["type"], "view");
        assert_eq!(view["view"]["turn"], 2);
    }

    // Compare the entire authoritative state and both private views to the existing native
    // Session, including six independently seeded AIs acting on their own PlayerViews.
    let mut native = Session::new(&setup(), |_| BrainKind::Scripted);
    let mut orders = native.ai_orders();
    orders.insert(PlayerId(0), orders_a);
    orders.insert(PlayerId(1), orders_b);
    native.step(&orders);
    // Every seat sees the same masked value; the state hash itself is never sent.
    assert_ne!(turn_a["hash"], native.state.hash().to_string());
    for (seat, view) in [(0, view_a), (1, view_b)] {
        let received: PlayerView = serde_json::from_value(view["view"].clone()).unwrap();
        assert_eq!(received, player_view(&native.state, PlayerId(seat)));
        assert!(
            received
                .cities
                .iter()
                .all(|c| c.detail.is_none() || c.owner == received.me)
        );
    }
    assert!(
        native
            .state
            .cities_of(PlayerId(0))
            .any(|c| c.producing.is_some())
    );
    a.seats(|s| {
        s[0]["ready"] == false
            && s[1]["ready"] == false
            && s[0]["orders"] == 0
            && s[1]["orders"] == 0
    });
    let save = server.save();
    assert_eq!(game_json::parse_state(&save).unwrap(), native.state);
    assert_eq!(root.autosave(), save);
    drop(a);
    drop(b);
    drop(server);

    let restarted = Running::start(&root);
    assert_eq!(restarted.status()["turn"], 2);
    assert_eq!(restarted.save(), save);
    let (mut a, _) = restarted.join(0);
    let (mut b, _) = restarted.join(1);
    a.ready(true);
    b.ready(true);
    a.turn(3, 0);
    b.turn(3, 1);
    let orders = native.ai_orders();
    native.step(&orders);
    assert_eq!(
        game_json::parse_state(&restarted.save()).unwrap(),
        native.state,
        "recreated AI brains continue identically"
    );
}

#[test]
fn restarted_host_reclaims_with_explicit_take_after_credential_rejection() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let (host, _) = server.join(0);
    let expired = host.token.clone();
    drop(host);
    drop(server);

    let restarted = Running::start(&root);
    let mut host = restarted.peer();
    host.send(json!({ "type": "join", "seat": 0, "name": "Host", "token": expired }));
    assert_eq!(host.until("error")["code"], "invalid_seat_credential");
    let status = restarted.status();
    assert_eq!(status["seats"][0]["reserved"], true);
    assert_eq!(status["seats"][0]["connected"], false);
    let mut guest = restarted.guest();
    guest.send(json!({ "type": "game_take", "seat": 0 }));
    guest.until("error");
    host.send(json!({ "type": "game_take", "seat": 0 }));
    let fresh = host.until("seat_token")["token"].clone();
    assert_ne!(fresh, expired);
    host.send(json!({ "type": "join", "seat": 0, "name": "Host", "token": fresh }));
    assert_eq!(host.until("welcome")["seat"], 0);
    assert_eq!(host.until("view")["view"]["me"], 0);
}

#[test]
fn readiness_waits_for_first_join_orders_clear_ready_and_disconnect_unblocks() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let (mut a, _) = server.join(0);
    a.ready(true);
    a.seats(|s| s[0]["ready"] == true);
    assert_eq!(
        server.status()["turn"],
        1,
        "a never-joined seat blocks resolution"
    );
    a.orders(&[]);
    a.seats(|s| s[0]["ready"] == false);
    let (mut b, _) = server.join(1);
    b.ready(true);
    a.seats(|s| s[1]["ready"] == true);
    assert_eq!(
        server.status()["turn"],
        1,
        "replacing orders cleared seat 0 readiness"
    );
    b.ready(false);
    a.seats(|s| s[1]["ready"] == false);
    a.ready(true);
    a.seats(|s| s[0]["ready"] == true);
    b.close();
    a.turn(2, 0);
    a.seats(|s| s[1]["connected"] == false);
    let (mut b, view) = server.join(1);
    assert_eq!(view.turn, 2);
    assert_eq!(view.me, PlayerId(1));
    a.ready(true);
    b.ready(true);
    a.turn(3, 0);
    b.turn(3, 1);
}

#[test]
fn readiness_ignores_connected_eliminated_seats_without_advancing_for_spectators() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    remove_capitals(&server, &[PlayerId(1)]);
    let (mut living, _) = server.join(0);
    let (mut eliminated, _) = server.join(1);
    living.ready(true);
    eliminated.ready(true);
    assert_eq!(living.turn(2, 0)["finished"], false);
    eliminated.turn(2, 1);
    let state = game_json::parse_state(&server.save()).unwrap();
    assert!(!state.player(PlayerId(1)).alive);
    for turn in 3..=4 {
        living.ready(true);
        living.turn(turn, 0);
        eliminated.turn(turn, 1);
        assert_eq!(server.status()["seats"][1]["ready"], false);
    }

    living.close();
    eliminated.seats(|s| s[0]["connected"] == false);
    eliminated.ready(true);
    eliminated.send(json!({"type": "ping"}));
    eliminated.until("pong");
    assert_eq!(
        server.status()["turn"],
        4,
        "an eliminated spectator cannot advance turns while all living humans are offline"
    );
}

#[test]
fn observers_advance_ai_turns_once_every_human_is_eliminated() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    remove_capitals(&server, &[PlayerId(0), PlayerId(1)]);
    let (mut a, _) = server.join(0);
    let (mut b, _) = server.join(1);
    a.ready(true);
    b.ready(true);
    assert_eq!(a.turn(2, 0)["finished"], false);
    b.turn(2, 1);
    let state = game_json::parse_state(&server.save()).unwrap();
    assert!(!state.player(PlayerId(0)).alive && !state.player(PlayerId(1)).alive);
    assert!(!state.finished, "AI empires keep playing");
    a.ready(true);
    b.ready(true);
    a.turn(3, 0);
    b.turn(3, 1);
}

#[test]
fn readiness_ignores_unjoined_eliminated_seats_on_load_and_restart() {
    let root = Disk::new();
    let server = Running::start(&root);
    let mut native = Session::new(&setup(), |_| BrainKind::Scripted);
    native
        .state
        .cities
        .retain(|_, city| city.owner != PlayerId(1));
    for tile in &mut native.state.map.tiles {
        if tile.owner == Some(PlayerId(1)) {
            tile.owner = None;
            tile.city = None;
        }
    }
    let orders = native.ai_orders();
    native.step(&orders);
    assert!(!native.state.player(PlayerId(1)).alive);
    assert!(!native.state.finished);
    assert_eq!(
        server
            .load(&game_json::state_to_json(&native.state))
            .status(),
        200
    );
    let (mut living, _) = server.join(0);
    living.ready(true);
    living.turn(3, 0);
    drop(living);
    drop(server);

    let restarted = Running::start(&root);
    let (mut living, _) = restarted.join(0);
    living.ready(true);
    living.turn(4, 0);
    let seats = restarted.status()["seats"].clone();
    assert_eq!(seats[1]["connected"], false);
    assert_eq!(seats[1]["reserved"], true);
}

#[test]
fn readiness_after_restart_waits_only_for_connected_living_seats() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let (mut a, _) = server.join(0);
    let (mut b, _) = server.join(1);
    a.ready(true);
    b.ready(true);
    a.turn(2, 0);
    b.turn(2, 1);
    b.close();
    a.seats(|s| s[1]["connected"] == false);
    drop(a);
    drop(b);
    drop(server);

    let restarted = Running::start(&root);
    let (mut a, _) = restarted.join(0);
    for turn in 3..=4 {
        a.ready(true);
        a.turn(turn, 0);
    }
    let (mut b, view) = restarted.join(1);
    assert_eq!(view.turn, 4);
    a.ready(true);
    a.seats(|s| s[0]["ready"] == true && s[1]["connected"] == true && s[1]["ready"] == false);
    assert_eq!(restarted.status()["turn"], 4);
    b.ready(true);
    a.turn(5, 0);
    b.turn(5, 1);
    a.ready(true);
    a.seats(|s| s[0]["ready"] == true);
    b.close();
    a.turn(6, 0);
}

#[test]
fn last_joiner_wins_and_old_disconnect_cannot_detach_successor() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let (mut old, _) = server.join(0);
    let (mut teammate, _) = server.join(1);
    old.ready(true);
    old.seats(|s| s[0]["ready"] == true);
    let (mut replacement, _) = server.join(0);
    assert_eq!(
        old.until("error"),
        json!({
            "type": "error",
            "code": "seat_taken",
            "message": "Your seat was claimed by another connection."
        })
    );
    assert!(old.is_closed());
    drop(old);
    replacement.send(json!({"type": "ping"}));
    replacement.until("pong");
    teammate.ready(true);
    replacement.seats(|s| s[1]["ready"] == true && s[0]["ready"] == false);
    assert_eq!(server.status()["turn"], 1);
    replacement.ready(true);
    replacement.turn(2, 0);
    teammate.turn(2, 1);
    assert_eq!(server.status()["seats"][0]["connected"], true);
}

#[test]
fn ordinary_errors_and_game_replacement_do_not_report_seat_takeover() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let (mut peer, _) = server.join(0);
    peer.send(json!({"type": "nonsense"}));
    let error = peer.until("error");
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("Invalid message")
    );
    assert_ne!(error["code"], "seat_taken");
    peer.send(json!({"type": "ping"}));
    peer.until("pong");

    server.create(&setup());
    assert_eq!(
        peer.until("error"),
        json!({"type": "error", "message": "The host replaced the game. Please rejoin."})
    );
    assert!(peer.is_closed());
}

#[test]
fn archer_forecasts_use_the_requested_attack_mode() {
    use legatum_core::{AttackMode, Hex, Terrain, forecast_attack_mode, game::spawn_unit};

    let root = Disk::new();
    let server = Running::start(&root);
    let state = legatum_core::new_game(&setup());
    let (mut state, _) = legatum_core::resolve_turn(
        &state,
        &BTreeMap::from([(
            PlayerId(0),
            vec![Order::DeclareWar {
                against: state.team_of(PlayerId(2)),
                breach: false,
            }],
        )]),
    );
    state.units.clear();
    for tile in &mut state.map.tiles {
        tile.terrain = Terrain::Grassland;
        tile.ruin = false;
    }
    let target = Hex::new(6, 5);
    let archer = spawn_unit(&mut state, PlayerId(0), UnitKind::Archer, Hex::new(5, 5));
    spawn_unit(&mut state, PlayerId(2), UnitKind::Spearman, target);
    state.units.get_mut(&archer).unwrap().hp = 20;
    legatum_core::visibility::update_explored(&mut state);
    assert_eq!(server.load(&game_json::state_to_json(&state)).status(), 200);
    let (mut peer, view) = server.join(0);
    for mode in [AttackMode::Melee, AttackMode::Ranged] {
        peer.send(json!({"type": "forecast", "req_id": 7, "unit": archer, "target": target, "mode": mode}));
        let reply = peer.until("forecast");
        assert_eq!(reply["req_id"], 7);
        let expected = forecast_attack_mode(&view, archer, target, mode).unwrap();
        assert_eq!(expected.ranged, mode == AttackMode::Ranged);
        assert_eq!(reply["forecast"], serde_json::to_value(expected).unwrap());
    }
    // Missing/unknown modes are rejected instead of falling back to a different attack.
    for mode in [None, Some("Auto")] {
        let mut request =
            json!({"type": "forecast", "req_id": 8, "unit": archer, "target": target});
        if let Some(mode) = mode {
            request["mode"] = json!(mode);
        }
        peer.send(request);
        assert_eq!(peer.until("error")["type"], "error");
    }
}

/// A manual order takes a unit out of its campaign before it fights, so no forecast the host answers counts its
/// Prepared assault, as in a local game.
#[test]
fn host_forecasts_drop_the_prepared_assault_a_manual_order_gives_up() {
    use legatum_core::{AttackMode, Hex, Terrain, forecast_attack_mode, game::spawn_unit};

    let state = legatum_core::new_game(&setup());
    let (mut state, _) = legatum_core::resolve_turn(
        &state,
        &BTreeMap::from([(
            PlayerId(0),
            vec![Order::DeclareWar {
                against: state.team_of(PlayerId(2)),
                breach: false,
            }],
        )]),
    );
    state.units.clear();
    for tile in &mut state.map.tiles {
        tile.terrain = Terrain::Grassland;
        tile.ruin = false;
    }
    let target = Hex::new(6, 5);
    let archer = spawn_unit(&mut state, PlayerId(0), UnitKind::Archer, Hex::new(5, 5));
    spawn_unit(&mut state, PlayerId(2), UnitKind::Spearman, target);
    // A guarded city, for the assault forecast.
    let foe = |c: &&legatum_core::state::City| c.owner == PlayerId(2);
    let city = state.cities.values().find(foe).unwrap().pos;
    let step = Hex::new(if city.q > 1 { city.q - 1 } else { city.q + 1 }, city.r);
    let besieger = spawn_unit(&mut state, PlayerId(0), UnitKind::Archer, step);
    spawn_unit(&mut state, PlayerId(2), UnitKind::Spearman, city);

    let [plain, prepared] = [false, true].map(|prepared| {
        for unit in [archer, besieger] {
            state.units.get_mut(&unit).unwrap().prepared = prepared;
        }
        legatum_core::visibility::update_explored(&mut state);
        let root = Disk::new();
        let server = Running::start(&root);
        assert_eq!(
            server.load(&game_json::state_to_json(&state)).status(),
            200
        );
        let (mut peer, view) = server.join(0);
        peer.send(json!({"type": "forecast", "req_id": 1, "unit": archer, "target": target, "mode": "Ranged"}));
        let single = peer.until("forecast")["forecast"].clone();
        peer.send(json!({"type": "assault", "req_id": 2, "unit": besieger, "target": city, "mode": "Ranged"}));
        let assault = peer.until("assault")["assault"].clone();
        peer.send(json!({
            "type": "combined_forecast", "req_id": 3, "turn": state.turn, "queue_revision": 0, "target": target,
            "attacks": [{"unit": archer, "kind": "Ranged"}],
        }));
        let combined = peer.until("combined_forecast")["forecast"].clone();
        assert!(!single.is_null() && !assault.is_null() && !combined.is_null());
        let with_bonus = forecast_attack_mode(&view, archer, target, AttackMode::Ranged).unwrap();
        assert_eq!(
            serde_json::to_value(with_bonus).unwrap() != single,
            prepared,
            "the bonus is worth something"
        );
        [single, assault, combined]
    });
    assert_eq!(plain, prepared);
}

#[test]
fn raze_aircraft_answers_for_the_senders_own_city_only() {
    let root = Disk::new();
    let server = Running::start(&root);
    let mut state = legatum_core::new_game(&setup());
    let capital = |state: &legatum_core::GameState, player: u8| {
        let c = state.cities.values().find(|c| c.owner == PlayerId(player));
        c.unwrap().id
    };
    let (mine, rival) = (capital(&state, 0), capital(&state, 2));
    let mut plane = |city| {
        state.next_unit_id += 1;
        let id = legatum_core::UnitId(state.next_unit_id);
        state.aircraft.push(
            serde_json::from_value(json!({"id": id, "kind": "Bomber", "city": city, "hp": 100}))
                .unwrap(),
        );
        id
    };
    let (lost, hidden) = (plane(mine), plane(rival));
    for (city, founder) in [(mine, 2), (rival, 0)] {
        let c = state.cities.get_mut(&city).unwrap();
        c.founder = PlayerId(founder);
        c.original_capital = false;
        c.population = 1;
    }
    state.cities.get_mut(&rival).unwrap().razing = true;
    // The rival's bomber really is about to burn, so an empty answer below is a kept secret.
    let projected = legatum_core::rules::cities::projected_raze_lost_aircraft;
    assert_eq!(projected(&state, PlayerId(2), rival, &[]), [hidden]);
    assert_eq!(server.load(&game_json::state_to_json(&state)).status(), 200);
    let (mut peer, _) = server.join(0);
    let mut ask = |city, orders: Value| {
        peer.send(json!({"type": "raze_aircraft", "req_id": 9, "city": city, "orders": orders}));
        let reply = peer.until("raze_aircraft");
        assert_eq!(reply["req_id"], 9);
        reply["lost"].clone()
    };
    assert_eq!(ask(mine, json!([])), json!([lost]));
    assert_eq!(
        ask(mine, json!([{"type": "DisbandUnit", "unit": lost}])),
        json!([])
    );
    assert_eq!(ask(rival, json!([])), json!([]));
}

#[test]
fn raze_aircraft_preserves_fog_when_free_tech_reveal_makes_raze_uncertain() {
    use legatum_core::diplomacy::RelationState;
    use legatum_core::orders::Action;
    use legatum_core::resources::Resource;
    use legatum_core::state::{Aircraft, City, Map};
    use legatum_core::validation::check_state;
    use legatum_core::{
        BuildingKind, CityId, GameState, Hex, ImprovementKind, PlayerSetup, ProductionItem, TeamId,
        Terrain, data, resolve_turn, validate_orders,
    };

    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    let hex = |col, row| Hex::from_offset(col, row);
    let settler = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    let mine_9_2 = ProductionItem::Improvement {
        improvement: ImprovementKind::Mine,
        tile: hex(9, 2),
    };

    let build_fixture = |has_tile_silicon: bool,
                         start_stored: i32|
     -> (GameState, CityId, CityId, legatum_core::UnitId) {
        let setup = GameSetup {
            seed: 7,
            width: 12,
            height: 10,
            players: vec![
                PlayerSetup {
                    name: "P0".into(),
                    faction: Faction::Russia,
                    team: TeamId(0),
                    is_human: true,
                    difficulty: Default::default(),
                    search: false,
                    experimental: false,
                },
                PlayerSetup {
                    name: "P1".into(),
                    faction: Faction::Athens,
                    team: TeamId(1),
                    is_human: false,
                    difficulty: Default::default(),
                    search: false,
                    experimental: false,
                },
            ],
            turn_limit: Some(150),
            legacy_all_war: false,
            ai_alliances: false,
            barbarians: false,
            rule_experiments: Default::default(),
            deals: false,
            blitz: false,
            industry: false,
        };
        let mut s = legatum_core::game::blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            r.state = RelationState::Peace;
        }
        s.turn = 5;
        for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 7) {
            s.player_mut(p0).techs.insert(t.id);
        }

        let mut add_city = |owner: u8, at: Hex| -> CityId {
            let id = s.alloc_city_id();
            let first = !s.cities.values().any(|c| c.founder == PlayerId(owner));
            s.cities.insert(
                id,
                City {
                    last_attacked_turn: None,
                    id,
                    owner: PlayerId(owner),
                    founder: PlayerId(owner),
                    name: format!("City {}", id.0),
                    pos: at,
                    population: 3,
                    food_stored: 5,
                    production_stored: 7,
                    producing: None,
                    bought: None,
                    production_queue: Vec::new(),
                    build_automation: None,
                    last_auto_pick: None,
                    auto_queued: None,
                    production_banked: Vec::new(),
                    production_queue_notified: Default::default(),
                    wonder_lost: None,
                    last_purchase_turn: None,
                    buildings: Default::default(),
                    walls_level: 0,
                    walls_upgrades: 0,
                    walls_damage: 0,
                    hp: data::CITY_HP,
                    grown_tiles: Vec::new(),
                    tiles_claimed: 0,
                    is_capital: first,
                    original_capital: first,
                    greece_captive_paid: Default::default(),
                    occupied_from: None,
                    walls_breached_by: None,
                    founded_turn: 1,
                    resistance: 0,
                    razing: false,
                    campaign_reinforcement: None,
                    province_seat: false,
                    province_programme: None,
                    province_pattern: Vec::new(),
                    province_manual_override: false,
                    disposition: legatum_core::provinces::CityDisposition::Annexed,
                },
            );
            for h in at.within(1) {
                if let Some(t) = s.map.get_mut(h) {
                    t.owner = Some(PlayerId(owner));
                    t.city = Some(id);
                }
            }
            id
        };

        let _athens_cap = add_city(1, hex(10, 8));
        let base = add_city(0, hex(2, 8));
        let dest = add_city(1, hex(8, 2));
        legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

        s.cities.get_mut(&base).unwrap().population = 4;
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 5;
            c.buildings.insert(BuildingKind::Factory);
            c.producing = Some(settler);
            c.production_stored = start_stored;
        }
        s.map.get_mut(hex(8, 2)).unwrap().terrain = Terrain::Hills;
        {
            let t = s.map.get_mut(hex(9, 2)).unwrap();
            t.terrain = Terrain::Hills;
            t.resource = has_tile_silicon.then_some(Resource::Silicon);
        }
        s.map.get_mut(hex(3, 8)).unwrap().resource = Some(Resource::Oil);
        s.map.get_mut(hex(2, 7)).unwrap().resource = Some(Resource::Iron);

        let plane = s.alloc_unit_id();
        s.aircraft.push(Aircraft {
            id: plane,
            kind: UnitKind::Fighter,
            city: base,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        legatum_core::resources::update_supply(&mut s, &mut Vec::new());
        legatum_core::visibility::update_explored(&mut s);
        legatum_core::scoring::update(&mut s, &mut Vec::new());

        for turn_idx in 0..4 {
            let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
            if turn_idx == 0 {
                orders.insert(
                    p0,
                    vec![Order::Raze {
                        city: dest,
                        razing: true,
                    }],
                );
            }
            if turn_idx == 3 {
                orders.insert(
                    p0,
                    vec![
                        Order::Raze {
                            city: dest,
                            razing: false,
                        },
                        Order::Rebase { plane, to: dest },
                    ],
                );
                orders.insert(
                    p1,
                    vec![Order::Action {
                        action: Action::Broadcast,
                    }],
                );
            }
            let (next, _) = resolve_turn(&s, &orders);
            s = next;
        }
        check_state(&s).expect("R12 fixture must satisfy check_state");
        (s, base, dest, plane)
    };

    let query_both_boundaries =
        |state: &GameState, city: CityId, orders: &[Order]| -> (Value, Value) {
            let state_json = game_json::state_to_json(state);
            // (a) Local WASM boundary (`Game::player_raze_lost_aircraft_json`)
            let wasm_game =
                legatum_wasm::Game::from_save_json(&state_json).expect("load wasm game");
            let orders_json = serde_json::to_string(orders).unwrap();
            let wasm_reply: Value = serde_json::from_str(
                &wasm_game
                    .player_raze_lost_aircraft_json(p0.0, city.0, &orders_json)
                    .expect("wasm raze preview"),
            )
            .unwrap();

            // (b) Online host boundary (`ClientMessage::RazeAircraft` -> `ServerMessage::RazeAircraft`)
            let root = Disk::new();
            let server = Running::start(&root);
            assert_eq!(server.load(&state_json).status(), 200);
            let (mut peer, _) = server.join(0);
            peer.send(json!({
                "type": "raze_aircraft",
                "req_id": 42,
                "city": city,
                "orders": orders,
            }));
            let reply = peer.until("raze_aircraft");
            assert_eq!(reply["req_id"], 42);
            assert!(
                reply.as_object().is_some_and(|m| m.contains_key("lost")),
                "online host RazeAircraft reply must explicitly include `lost`"
            );
            let host_reply = reply["lost"].clone();
            (wasm_reply, host_reply)
        };

    let assert_fog_pair = |label: &str,
                           with_si: &GameState,
                           no_si: &GameState,
                           city: CityId,
                           orders: &[Order],
                           expect_oracle_si: Vec<legatum_core::UnitId>,
                           expect_oracle_no: Vec<legatum_core::UnitId>| {
        // Confirm byte-identical PlayerViews so any difference would be a fog leak.
        let view_si = serde_json::to_string(&player_view(with_si, p0)).unwrap();
        let view_no = serde_json::to_string(&player_view(no_si, p0)).unwrap();
        assert_eq!(
            view_si, view_no,
            "{label}: PlayerViews must be byte-identical"
        );

        // Confirm orders + prospective Raze are legal on both states.
        let mut with_raze = orders.to_vec();
        with_raze.push(Order::Raze { city, razing: true });
        assert!(
            validate_orders(with_si, p0, &with_raze).is_empty(),
            "{label}: orders must validate on with_si"
        );
        assert!(
            validate_orders(no_si, p0, &with_raze).is_empty(),
            "{label}: orders must validate on no_si"
        );

        // Internal exact oracle diverges across the fog pair.
        assert_eq!(
            legatum_core::rules::cities::projected_raze_lost_aircraft(with_si, p0, city, orders),
            expect_oracle_si,
            "{label}: internal oracle mismatch on with_si"
        );
        assert_eq!(
            legatum_core::rules::cities::projected_raze_lost_aircraft(no_si, p0, city, orders),
            expect_oracle_no,
            "{label}: internal oracle mismatch on no_si"
        );

        // Both player-facing boundaries return unknown (`null`) identically on both states.
        let (wasm_si, host_si) = query_both_boundaries(with_si, city, orders);
        let (wasm_no, host_no) = query_both_boundaries(no_si, city, orders);
        assert_eq!(
            wasm_si,
            Value::Null,
            "{label}: local WASM must return null on with_si"
        );
        assert_eq!(
            wasm_no,
            Value::Null,
            "{label}: local WASM must return null on no_si"
        );
        assert_eq!(
            host_si,
            Value::Null,
            "{label}: online host must return null on with_si"
        );
        assert_eq!(
            host_no,
            Value::Null,
            "{label}: online host must return null on no_si"
        );
    };

    // 1. Mine + Settler with AutonomousSystems (54 stored) and AutonomousSystems + FusionPower (42 stored),
    // plus idle queue with banked Settler and no-reveal control.
    for (label, start_stored, techs) in [
        ("auto_only", 54, vec![TechId::AutonomousSystems]),
        (
            "auto_plus_fusion",
            42,
            vec![TechId::AutonomousSystems, TechId::FusionPower],
        ),
    ] {
        let (with_si, _base, dest, plane) = build_fixture(true, start_stored);
        let (no_si, _, _, _) = build_fixture(false, start_stored);
        assert_eq!(with_si.cities[&dest].population, 2);
        assert!(!with_si.cities[&dest].razing);
        assert!(
            with_si
                .aircraft
                .iter()
                .any(|a| a.id == plane && a.city == dest)
        );

        let choose = Order::Action {
            action: Action::ChooseFreeTechs { techs },
        };
        let active_orders = vec![
            Order::SetProductionQueue {
                city: dest,
                queue: vec![mine_9_2, settler],
            },
            choose.clone(),
        ];
        assert_fog_pair(
            &format!("{label}_active"),
            &with_si,
            &no_si,
            dest,
            &active_orders,
            vec![plane],
            vec![],
        );

        // Idle queue with banked Settler: producing = None, queue = [Mine at (9,2), Settler].
        let make_idle = |base_state: &GameState| {
            let mut s = base_state.clone();
            let c = s.cities.get_mut(&dest).unwrap();
            c.switch_production(None);
            c.production_queue = vec![mine_9_2, settler];
            check_state(&s).expect("idle fixture must satisfy check_state");
            s
        };
        let idle_si = make_idle(&with_si);
        let idle_no = make_idle(&no_si);
        assert_fog_pair(
            &format!("{label}_idle"),
            &idle_si,
            &idle_no,
            dest,
            &[choose],
            vec![plane],
            vec![],
        );

        // Control: omitting ChooseFreeTechs returns exact known list `[]` at both boundaries.
        let no_reveal_orders = vec![Order::SetProductionQueue {
            city: dest,
            queue: vec![mine_9_2, settler],
        }];
        let (wasm_si, host_si) = query_both_boundaries(&with_si, dest, &no_reveal_orders);
        let (wasm_no, host_no) = query_both_boundaries(&no_si, dest, &no_reveal_orders);
        assert_eq!(wasm_si, json!([]), "{label} control: local WASM");
        assert_eq!(wasm_no, json!([]), "{label} control: local WASM");
        assert_eq!(host_si, json!([]), "{label} control: online host");
        assert_eq!(host_no, json!([]), "{label} control: online host");
    }

    // 2. Earlier-city Settler escalation: hidden Silicon at earlier city `base` center `hex(2, 8)`
    // lets `base` complete a Settler first, raising `dest`'s Settler cost so `dest` survives on
    // with_si and is razed on no_si.
    {
        let (mut with_si, base, dest, plane) = build_fixture(false, 54);
        let (mut no_si, _, _, _) = build_fixture(false, 54);
        for (s, has_si) in [(&mut with_si, true), (&mut no_si, false)] {
            {
                let t = s.map.get_mut(hex(2, 8)).unwrap();
                t.terrain = Terrain::Hills;
                t.resource = has_si.then_some(Resource::Silicon);
            }
            {
                let b = s.cities.get_mut(&base).unwrap();
                b.producing = Some(settler);
                b.production_stored = 100;
            }
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.producing = Some(settler);
                d.production_stored = 100;
            }
            legatum_core::resources::update_supply(s, &mut Vec::new());
            check_state(s).expect("earlier-city fixture must satisfy check_state");
        }
        let earlier_orders = vec![Order::Action {
            action: Action::ChooseFreeTechs {
                techs: vec![TechId::AutonomousSystems],
            },
        }];
        assert_fog_pair(
            "earlier_city_settler",
            &with_si,
            &no_si,
            dest,
            &earlier_orders,
            vec![],
            vec![plane],
        );
    }

    // 3. Known outcome controls with ChooseFreeTechs still return exact `[plane]` when pop == 1
    // and no aircraft remains in the city's effective post-Phase-1 production queue (including
    // when an earlier edit queued an aircraft that a later edit cleared).
    let jet_fighter = ProductionItem::Unit {
        unit: UnitKind::JetFighter,
    };
    {
        let (mut pop1, _base, dest, plane) = build_fixture(false, 54);
        pop1.cities.get_mut(&dest).unwrap().population = 1;
        check_state(&pop1).expect("pop1 control must satisfy check_state");
        let orders = vec![Order::Action {
            action: Action::ChooseFreeTechs {
                techs: vec![TechId::AutonomousSystems],
            },
        }];
        let (wasm_reply, host_reply) = query_both_boundaries(&pop1, dest, &orders);
        assert_eq!(wasm_reply, json!([plane]));
        assert_eq!(host_reply, json!([plane]));

        let cleared_orders = vec![
            Order::SetProduction {
                city: dest,
                item: jet_fighter,
            },
            Order::SetProductionQueue {
                city: dest,
                queue: vec![],
            },
            Order::Action {
                action: Action::ChooseFreeTechs {
                    techs: vec![TechId::AutonomousSystems],
                },
            },
        ];
        let (wasm_cleared, host_cleared) = query_both_boundaries(&pop1, dest, &cleared_orders);
        assert_eq!(wasm_cleared, json!([plane]));
        assert_eq!(host_cleared, json!([plane]));
    }

    // 4. R13 multi-edit production sequences on pop-1 razing city: an empty first edit followed by
    // a later valid `SetProduction(JetFighter)` or `SetProductionQueue([JetFighter])` must still
    // treat the lost aircraft list as unknown (`null`) at both local WASM and online host.
    let build_pop1_jet_pair = |stored: i32| {
        let (mut with_si, base, dest, plane) = build_fixture(false, 54);
        let (mut no_si, _, _, _) = build_fixture(false, 54);
        for (s, has_si) in [(&mut with_si, true), (&mut no_si, false)] {
            {
                let t = s.map.get_mut(hex(8, 2)).unwrap();
                t.terrain = Terrain::Hills;
                t.resource = has_si.then_some(Resource::Silicon);
            }
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.population = 1;
                d.producing = Some(jet_fighter);
                d.production_stored = stored;
            }
            legatum_core::resources::update_supply(s, &mut Vec::new());
            check_state(s).expect("pop1 jet fixture must satisfy check_state");
        }
        (with_si, no_si, base, dest, plane)
    };
    let choose_auto = Order::Action {
        action: Action::ChooseFreeTechs {
            techs: vec![TechId::AutonomousSystems],
        },
    };
    for stored in [456, 457, 458] {
        let (with_si, no_si, _base, dest, plane) = build_pop1_jet_pair(stored);
        let new_jet = legatum_core::UnitId(plane.0 + 1);
        let orders = vec![
            Order::SetProductionQueue {
                city: dest,
                queue: vec![],
            },
            Order::SetProduction {
                city: dest,
                item: jet_fighter,
            },
            choose_auto.clone(),
        ];
        assert_fog_pair(
            &format!("r13_multi_edit_set_production_{stored}"),
            &with_si,
            &no_si,
            dest,
            &orders,
            vec![plane, new_jet],
            vec![plane],
        );
    }
    {
        let (with_si, no_si, _base, dest, plane) = build_pop1_jet_pair(456);
        let new_jet = legatum_core::UnitId(plane.0 + 1);
        let orders = vec![
            Order::SetProductionQueue {
                city: dest,
                queue: vec![],
            },
            Order::SetProductionQueue {
                city: dest,
                queue: vec![jet_fighter],
            },
            choose_auto.clone(),
        ];
        assert_fog_pair(
            "r13_multi_edit_set_production_queue_456",
            &with_si,
            &no_si,
            dest,
            &orders,
            vec![plane, new_jet],
            vec![plane],
        );
    }

    // 5. Earlier-city `UnitId` shift: `dest` is guaranteed to finish its `JetFighter` (469/470) in
    // both states, while hidden Silicon at earlier city `base` (`hex(2, 8)`) decides whether `base`
    // completes a Settler first and shifts `dest`'s spawned `JetFighter` from UnitId(2) to UnitId(3).
    {
        let (mut with_si, base, dest, plane) = build_fixture(false, 54);
        let (mut no_si, _, _, _) = build_fixture(false, 54);
        for (s, has_si) in [(&mut with_si, true), (&mut no_si, false)] {
            {
                let t = s.map.get_mut(hex(2, 8)).unwrap();
                t.terrain = Terrain::Hills;
                t.resource = has_si.then_some(Resource::Silicon);
            }
            {
                let b = s.cities.get_mut(&base).unwrap();
                b.producing = Some(settler);
                b.production_stored = 100;
            }
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.population = 1;
                d.producing = Some(jet_fighter);
                d.production_stored = 469;
            }
            legatum_core::resources::update_supply(s, &mut Vec::new());
            check_state(s).expect("earlier-city unit-id shift fixture must satisfy check_state");
        }
        assert_fog_pair(
            "r13_earlier_city_unit_id_shift",
            &with_si,
            &no_si,
            dest,
            &[choose_auto],
            vec![plane, legatum_core::UnitId(plane.0 + 2)],
            vec![plane, legatum_core::UnitId(plane.0 + 1)],
        );
    }
}

#[test]
fn raze_aircraft_preserves_fog_under_egypt_royal_tomb_r14() {
    use legatum_core::diplomacy::RelationState;
    use legatum_core::events::Event;
    use legatum_core::orders::Action;
    use legatum_core::resources::Resource;
    use legatum_core::state::{Aircraft, City, Map};
    use legatum_core::validation::check_state;
    use legatum_core::{
        BuildingKind, CityId, GameState, Hex, ImprovementKind, PlayerSetup, ProductionItem, TeamId,
        Terrain, UnitId, data, resolve_turn, validate_orders,
    };

    let hex = |col, row| Hex::from_offset(col, row);
    let settler = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    let mine_9_2 = ProductionItem::Improvement {
        improvement: ImprovementKind::Mine,
        tile: hex(9, 2),
    };
    let jet_fighter = ProductionItem::Unit {
        unit: UnitKind::JetFighter,
    };

    // Test both Egypt in seat 0 (host seat) and Egypt in seat 1 (second human seat over guest
    // WebSocket connection).
    for egypt_seat in [0usize, 1usize] {
        let other_seat = 1 - egypt_seat;
        let p_egypt = PlayerId(egypt_seat as u8);
        let p_other = PlayerId(other_seat as u8);

        let build_fixture = |has_tile_silicon: bool| -> (GameState, CityId, UnitId, UnitId) {
            let mut players = vec![
                PlayerSetup {
                    name: "P0".into(),
                    faction: Faction::Athens,
                    team: TeamId(0),
                    is_human: true,
                    difficulty: Default::default(),
                    search: false,
                    experimental: false,
                },
                PlayerSetup {
                    name: "P1".into(),
                    faction: Faction::Athens,
                    team: TeamId(1),
                    is_human: true,
                    difficulty: Default::default(),
                    search: false,
                    experimental: false,
                },
            ];
            players[egypt_seat].faction = Faction::Egypt;
            let setup = GameSetup {
                seed: 7,
                width: 12,
                height: 10,
                players,
                turn_limit: Some(150),
                legacy_all_war: false,
                ai_alliances: false,
                barbarians: false,
                rule_experiments: Default::default(),
                deals: false,
                blitz: false,
                industry: false,
            };
            let mut s =
                legatum_core::game::blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
            for r in &mut s.diplomacy.as_mut().unwrap().relations {
                r.state = RelationState::Peace;
            }
            s.turn = 5;
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 7) {
                s.player_mut(p_egypt).techs.insert(t.id);
            }

            let mut add_city = |owner: PlayerId, at: Hex| -> CityId {
                let id = s.alloc_city_id();
                let first = !s.cities.values().any(|c| c.founder == owner);
                s.cities.insert(
                    id,
                    City {
                        last_attacked_turn: None,
                        id,
                        owner,
                        founder: owner,
                        name: format!("City {}", id.0),
                        pos: at,
                        population: 3,
                        food_stored: 5,
                        production_stored: 7,
                        producing: None,
                        bought: None,
                        production_queue: Vec::new(),
                        build_automation: None,
                        last_auto_pick: None,
                        auto_queued: None,
                        production_banked: Vec::new(),
                        production_queue_notified: Default::default(),
                        wonder_lost: None,
                        last_purchase_turn: None,
                        buildings: Default::default(),
                        walls_level: 0,
                        walls_upgrades: 0,
                        walls_damage: 0,
                        hp: data::CITY_HP,
                        grown_tiles: Vec::new(),
                        tiles_claimed: 0,
                        is_capital: first,
                        original_capital: first,
                        greece_captive_paid: Default::default(),
                        occupied_from: None,
                        walls_breached_by: None,
                        founded_turn: 1,
                        resistance: 0,
                        razing: false,
                        campaign_reinforcement: None,
                        province_seat: false,
                        province_programme: None,
                        province_pattern: Vec::new(),
                        province_manual_override: false,
                        disposition: legatum_core::provinces::CityDisposition::Annexed,
                    },
                );
                for h in at.within(1) {
                    if let Some(t) = s.map.get_mut(h) {
                        t.owner = Some(owner);
                        t.city = Some(id);
                    }
                }
                id
            };

            let _other_cap = add_city(p_other, hex(10, 8));
            let base = add_city(p_egypt, hex(2, 8));
            let dest = add_city(p_other, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p_egypt, &mut Vec::new());

            s.cities.get_mut(&base).unwrap().population = 4;
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 5;
                c.buildings.insert(BuildingKind::Factory);
                c.producing = Some(settler);
                c.production_stored = 54;
            }
            s.map.get_mut(hex(8, 2)).unwrap().terrain = Terrain::Hills;
            {
                let t = s.map.get_mut(hex(9, 2)).unwrap();
                t.terrain = Terrain::Hills;
                t.resource = has_tile_silicon.then_some(Resource::Silicon);
            }
            s.map.get_mut(hex(3, 8)).unwrap().resource = Some(Resource::Oil);
            s.map.get_mut(hex(2, 7)).unwrap().resource = Some(Resource::Iron);

            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: base,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::scoring::update(&mut s, &mut Vec::new());

            for turn_idx in 0..4 {
                let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
                if turn_idx == 0 {
                    orders.insert(
                        p_egypt,
                        vec![Order::Raze {
                            city: dest,
                            razing: true,
                        }],
                    );
                }
                if turn_idx == 3 {
                    orders.insert(
                        p_egypt,
                        vec![
                            Order::Raze {
                                city: dest,
                                razing: false,
                            },
                            Order::Rebase { plane, to: dest },
                        ],
                    );
                    orders.insert(
                        p_other,
                        vec![Order::Action {
                            action: Action::Broadcast,
                        }],
                    );
                }
                let (next, _) = resolve_turn(&s, &orders);
                s = next;
            }

            // Set city 3 to pop 1, Grassland at (8,2), JetFighter 465/470, add 2nd Fighter to
            // fill the hangar, refresh supply, and resolve 1 turn with no orders -> 485 stored.
            s.map.get_mut(hex(8, 2)).unwrap().terrain = Terrain::Grassland;
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.population = 1;
                c.producing = Some(jet_fighter);
                c.production_stored = 465;
            }
            legatum_core::rules::air::base_new(&mut s, dest, UnitKind::Fighter);
            let second_plane = s.aircraft.last().unwrap().id;
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            let (next, _) = resolve_turn(&s, &BTreeMap::new());
            s = next;
            assert_eq!(s.cities[&dest].production_stored, 485);
            check_state(&s).expect("R14 Egypt Royal Tomb fixture must satisfy check_state");
            (s, dest, plane, second_plane)
        };

        let query_both = |state: &GameState, city: CityId, orders: &[Order]| -> (Value, Value) {
            let state_json = game_json::state_to_json(state);
            let wasm_game =
                legatum_wasm::Game::from_save_json(&state_json).expect("load wasm game");
            let orders_json = serde_json::to_string(orders).unwrap();
            let wasm_reply: Value = serde_json::from_str(
                &wasm_game
                    .player_raze_lost_aircraft_json(p_egypt.0, city.0, &orders_json)
                    .expect("wasm raze preview"),
            )
            .unwrap();

            let root = Disk::new();
            let server = Running::start(&root);
            assert_eq!(server.load(&state_json).status(), 200);
            let (mut peer, _) = server.join(egypt_seat);
            peer.send(json!({
                "type": "raze_aircraft",
                "req_id": 77,
                "city": city,
                "orders": orders,
            }));
            let reply = peer.until("raze_aircraft");
            assert_eq!(reply["req_id"], 77);
            assert!(
                reply.as_object().is_some_and(|m| m.contains_key("lost")),
                "online host RazeAircraft reply must explicitly include `lost`"
            );
            (wasm_reply, reply["lost"].clone())
        };

        let (with_si, dest, plane, second_plane) = build_fixture(true);
        let (no_si, _, _, _) = build_fixture(false);
        let new_jet = UnitId(second_plane.0 + 1);

        // Byte-identical PlayerViews across the Silicon pair.
        assert_eq!(
            serde_json::to_string(&player_view(&with_si, p_egypt)).unwrap(),
            serde_json::to_string(&player_view(&no_si, p_egypt)).unwrap(),
            "seat {egypt_seat}: Egypt PlayerViews must be byte-identical"
        );

        let tomb_orders = vec![
            Order::DisbandUnit { unit: second_plane },
            Order::SetProductionQueue {
                city: dest,
                queue: vec![mine_9_2, jet_fighter],
            },
            Order::Action {
                action: Action::ChooseFreeTechs {
                    techs: vec![TechId::AutonomousSystems],
                },
            },
            Order::Action {
                action: Action::Tomb { build: true },
            },
        ];

        // Orders + prospective Raze validate on both states.
        let mut with_raze = tomb_orders.clone();
        with_raze.push(Order::Raze {
            city: dest,
            razing: true,
        });
        assert!(validate_orders(&with_si, p_egypt, &with_raze).is_empty());
        assert!(validate_orders(&no_si, p_egypt, &with_raze).is_empty());

        // Core exact projection AND actual resolution events agree on the diverging IDs.
        assert_eq!(
            legatum_core::rules::cities::projected_raze_lost_aircraft(
                &with_si,
                p_egypt,
                dest,
                &tomb_orders
            ),
            vec![plane, new_jet]
        );
        assert_eq!(
            legatum_core::rules::cities::projected_raze_lost_aircraft(
                &no_si,
                p_egypt,
                dest,
                &tomb_orders
            ),
            vec![plane]
        );
        for (state, expected) in [(&with_si, vec![plane, new_jet]), (&no_si, vec![plane])] {
            let mut turn_orders = BTreeMap::new();
            turn_orders.insert(p_egypt, with_raze.clone());
            let (_, events) = resolve_turn(state, &turn_orders);
            let mut actual_lost: Vec<UnitId> = events
                .iter()
                .filter_map(|e| match e {
                    Event::UnitDestroyed {
                        unit,
                        unit_kind,
                        at,
                        ..
                    } if data::is_aircraft(*unit_kind) && *at == hex(8, 2) => Some(*unit),
                    _ => None,
                })
                .collect();
            actual_lost.sort();
            assert_eq!(actual_lost, expected);
        }

        // Player-facing boundaries: local WASM `"null"` and online host `"lost": null` on both.
        let (wasm_si, host_si) = query_both(&with_si, dest, &tomb_orders);
        let (wasm_no, host_no) = query_both(&no_si, dest, &tomb_orders);
        assert_eq!(wasm_si, Value::Null);
        assert_eq!(wasm_no, Value::Null);
        assert_eq!(host_si, Value::Null);
        assert_eq!(host_no, Value::Null);

        // Control 1: removing Tomb still gives `null` / `"lost": null` on both sides.
        let no_tomb_orders: Vec<Order> = tomb_orders
            .iter()
            .filter(|o| {
                !matches!(
                    o,
                    Order::Action {
                        action: Action::Tomb { .. }
                    }
                )
            })
            .cloned()
            .collect();
        let (wasm_si_nt, host_si_nt) = query_both(&with_si, dest, &no_tomb_orders);
        let (wasm_no_nt, host_no_nt) = query_both(&no_si, dest, &no_tomb_orders);
        assert_eq!(wasm_si_nt, Value::Null);
        assert_eq!(wasm_no_nt, Value::Null);
        assert_eq!(host_si_nt, Value::Null);
        assert_eq!(host_no_nt, Value::Null);

        // Control 2: removing ChooseFreeTechs (keeping Tomb) returns exact `[plane]` on both sides.
        let no_reveal_orders: Vec<Order> = tomb_orders
            .iter()
            .filter(|o| {
                !matches!(
                    o,
                    Order::Action {
                        action: Action::ChooseFreeTechs { .. }
                    }
                )
            })
            .cloned()
            .collect();
        let (wasm_si_nr, host_si_nr) = query_both(&with_si, dest, &no_reveal_orders);
        let (wasm_no_nr, host_no_nr) = query_both(&no_si, dest, &no_reveal_orders);
        assert_eq!(wasm_si_nr, json!([plane]));
        assert_eq!(wasm_no_nr, json!([plane]));
        assert_eq!(host_si_nr, json!([plane]));
        assert_eq!(host_no_nr, json!([plane]));

        // R15 Finding 1a: banked Jet Fighter (`switch_production(None)` + `update_supply`) with
        // menu-omitted `Mine(9,2) -> JetFighter` queue must still withhold (`null` / `"lost": null`)
        // on both boundaries, both worlds, both seats, with and without Tomb.
        {
            let mut banked_si = with_si.clone();
            let mut banked_no = no_si.clone();
            for s in [&mut banked_si, &mut banked_no] {
                s.cities.get_mut(&dest).unwrap().switch_production(None);
                legatum_core::resources::update_supply(s, &mut Vec::new());
                check_state(s).expect("R15 banked JetFighter fixture must satisfy check_state");
            }
            assert_eq!(
                serde_json::to_string(&player_view(&banked_si, p_egypt)).unwrap(),
                serde_json::to_string(&player_view(&banked_no, p_egypt)).unwrap(),
                "seat {egypt_seat}: banked Egypt PlayerViews must be byte-identical"
            );
            for (label, orders) in [("with_tomb", &tomb_orders), ("no_tomb", &no_tomb_orders)] {
                let mut orders_with_raze = orders.clone();
                orders_with_raze.push(Order::Raze {
                    city: dest,
                    razing: true,
                });
                assert!(
                    validate_orders(&banked_si, p_egypt, &orders_with_raze).is_empty(),
                    "seat {egypt_seat} banked {label}: validate_orders failed with Silicon"
                );
                assert!(
                    validate_orders(&banked_no, p_egypt, &orders_with_raze).is_empty(),
                    "seat {egypt_seat} banked {label}: validate_orders failed without Silicon"
                );
                assert_eq!(
                    legatum_core::rules::cities::projected_raze_lost_aircraft(
                        &banked_si, p_egypt, dest, orders
                    ),
                    vec![plane, new_jet],
                    "seat {egypt_seat} banked {label}: core with Silicon"
                );
                assert_eq!(
                    legatum_core::rules::cities::projected_raze_lost_aircraft(
                        &banked_no, p_egypt, dest, orders
                    ),
                    vec![plane],
                    "seat {egypt_seat} banked {label}: core without Silicon"
                );
                let (w_si, h_si) = query_both(&banked_si, dest, orders);
                let (w_no, h_no) = query_both(&banked_no, dest, orders);
                assert_eq!(
                    w_si,
                    Value::Null,
                    "seat {egypt_seat} banked {label} wasm si"
                );
                assert_eq!(
                    w_no,
                    Value::Null,
                    "seat {egypt_seat} banked {label} wasm no"
                );
                assert_eq!(
                    h_si,
                    Value::Null,
                    "seat {egypt_seat} banked {label} host si"
                );
                assert_eq!(
                    h_no,
                    Value::Null,
                    "seat {egypt_seat} banked {label} host no"
                );
            }
        }

        // R15 Finding 1b: unmodified fixture with `SetProductionQueue([])` inserted between the
        // disband and `[Mine(9,2), JetFighter]` must withhold (`null` / `"lost": null`) with and
        // without Tomb on both boundaries.
        for (label, base_orders) in [("with_tomb", &tomb_orders), ("no_tomb", &no_tomb_orders)] {
            let mut clear_then_queue = Vec::with_capacity(base_orders.len() + 1);
            clear_then_queue.push(base_orders[0].clone());
            clear_then_queue.push(Order::SetProductionQueue {
                city: dest,
                queue: Vec::new(),
            });
            clear_then_queue.extend_from_slice(&base_orders[1..]);

            let mut orders_with_raze = clear_then_queue.clone();
            orders_with_raze.push(Order::Raze {
                city: dest,
                razing: true,
            });
            assert!(validate_orders(&with_si, p_egypt, &orders_with_raze).is_empty());
            assert!(validate_orders(&no_si, p_egypt, &orders_with_raze).is_empty());
            assert_eq!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(
                    &with_si,
                    p_egypt,
                    dest,
                    &clear_then_queue
                ),
                vec![plane, new_jet],
                "seat {egypt_seat} clear_then_queue {label}: core with Silicon"
            );
            assert_eq!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(
                    &no_si,
                    p_egypt,
                    dest,
                    &clear_then_queue
                ),
                vec![plane],
                "seat {egypt_seat} clear_then_queue {label}: core without Silicon"
            );
            let (w_si, h_si) = query_both(&with_si, dest, &clear_then_queue);
            let (w_no, h_no) = query_both(&no_si, dest, &clear_then_queue);
            assert_eq!(w_si, Value::Null, "seat {egypt_seat} clear {label} wasm si");
            assert_eq!(w_no, Value::Null, "seat {egypt_seat} clear {label} wasm no");
            assert_eq!(h_si, Value::Null, "seat {egypt_seat} clear {label} host si");
            assert_eq!(h_no, Value::Null, "seat {egypt_seat} clear {label} host no");
        }

        // R15 Finding 1c (control): replacing the initial Jet Fighter with `[Mine(9,2)]` only
        // genuinely clears the aircraft from the effective queue, so both worlds lose only
        // `[plane]` (must NOT over-withhold as `null`).
        {
            let mine_only_orders = vec![
                Order::DisbandUnit { unit: second_plane },
                Order::SetProductionQueue {
                    city: dest,
                    queue: vec![mine_9_2],
                },
                Order::Action {
                    action: Action::ChooseFreeTechs {
                        techs: vec![TechId::AutonomousSystems],
                    },
                },
                Order::Action {
                    action: Action::Tomb { build: true },
                },
            ];
            let mut orders_with_raze = mine_only_orders.clone();
            orders_with_raze.push(Order::Raze {
                city: dest,
                razing: true,
            });
            assert!(validate_orders(&with_si, p_egypt, &orders_with_raze).is_empty());
            assert!(validate_orders(&no_si, p_egypt, &orders_with_raze).is_empty());
            assert_eq!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(
                    &with_si,
                    p_egypt,
                    dest,
                    &mine_only_orders
                ),
                vec![plane]
            );
            assert_eq!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(
                    &no_si,
                    p_egypt,
                    dest,
                    &mine_only_orders
                ),
                vec![plane]
            );
            let (w_si, h_si) = query_both(&with_si, dest, &mine_only_orders);
            let (w_no, h_no) = query_both(&no_si, dest, &mine_only_orders);
            assert_eq!(w_si, json!([plane]));
            assert_eq!(w_no, json!([plane]));
            assert_eq!(h_si, json!([plane]));
            assert_eq!(h_no, json!([plane]));
        }

        // R15 Finding 1d (control): clearing the queue without re-adding the aircraft returns
        // exact `[plane]` on both boundaries.
        {
            let clear_only_orders = vec![
                Order::DisbandUnit { unit: second_plane },
                Order::SetProductionQueue {
                    city: dest,
                    queue: Vec::new(),
                },
                Order::Action {
                    action: Action::ChooseFreeTechs {
                        techs: vec![TechId::AutonomousSystems],
                    },
                },
                Order::Action {
                    action: Action::Tomb { build: true },
                },
            ];
            let (w_si, h_si) = query_both(&with_si, dest, &clear_only_orders);
            let (w_no, h_no) = query_both(&no_si, dest, &clear_only_orders);
            assert_eq!(w_si, json!([plane]));
            assert_eq!(w_no, json!([plane]));
            assert_eq!(h_si, json!([plane]));
            assert_eq!(h_no, json!([plane]));
        }
    }
}

/// R16 Finding 1: Confirm Raze (`projected_raze_lost_aircraft`) must use the viewer's planning
/// visibility for Industry road-corridor interdiction so an unseen enemy unit standing on a road
/// in fog never leaks through either local WASM or online `NetHost`. When a friendly Scout spots
/// the enemy, both boundaries report the distinct interdicted result. True interdiction in
/// `resolve_turn` is preserved in every case.
#[test]
fn raze_confirmation_uses_planning_visibility_for_road_corridor_blockers_r16() {
    use legatum_core::diplomacy::RelationState;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::resources::Resource;
    use legatum_core::state::{Aircraft, BankedProduction, City, Map, PlayerSetup};
    use legatum_core::types::{BuildingKind, CityId, ProductionItem, TeamId, Terrain, UnitKind};
    use legatum_core::validation::check_state;
    use legatum_core::{GameState, Hex, player_view, resolve_turn, validate_orders};
    use std::collections::BTreeMap;

    let hex = Hex::from_offset;
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    let settler = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    let workshop = ProductionItem::Building {
        building: BuildingKind::Workshop,
    };

    let build_world = |enemy_on_road: bool, plane_at_home: bool, scout_spots_enemy: bool| {
        let mut rule_experiments = legatum_core::experiments::RuleExperiments::default();
        legatum_core::industry::rules(&mut rule_experiments);
        let setup = GameSetup {
            seed: 1,
            width: 12,
            height: 14,
            players: vec![
                PlayerSetup {
                    name: "P0".into(),
                    faction: Faction::Russia,
                    team: TeamId(0),
                    is_human: true,
                    difficulty: Default::default(),
                    search: false,
                    experimental: false,
                },
                PlayerSetup {
                    name: "P1".into(),
                    faction: Faction::Rome,
                    team: TeamId(1),
                    is_human: true,
                    difficulty: Default::default(),
                    search: false,
                    experimental: false,
                },
            ],
            turn_limit: None,
            legacy_all_war: false,
            ai_alliances: false,
            barbarians: false,
            rule_experiments,
            deals: false,
            blitz: false,
            industry: true,
        };
        let mut s = blank_game(&setup, Map::new(12, 14, Terrain::Plains));
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            r.state = RelationState::War;
        }
        for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
            s.player_mut(p0).techs.insert(t.id);
        }
        s.player_mut(p0).gold = 5000;

        let mut add_city = |owner: PlayerId, at: Hex| -> CityId {
            let id = s.alloc_city_id();
            let first = !s.cities.values().any(|c| c.founder == owner);
            s.cities.insert(
                id,
                City {
                    last_attacked_turn: None,
                    id,
                    owner,
                    founder: owner,
                    name: format!("City {}", id.0),
                    pos: at,
                    population: 1,
                    food_stored: 0,
                    production_stored: 0,
                    producing: None,
                    bought: None,
                    production_queue: Vec::new(),
                    build_automation: None,
                    last_auto_pick: None,
                    auto_queued: None,
                    production_banked: Vec::new(),
                    production_queue_notified: Default::default(),
                    wonder_lost: None,
                    last_purchase_turn: None,
                    buildings: Default::default(),
                    walls_level: 0,
                    walls_upgrades: 0,
                    walls_damage: 0,
                    hp: legatum_core::data::CITY_HP,
                    grown_tiles: Vec::new(),
                    tiles_claimed: 0,
                    is_capital: first,
                    original_capital: first,
                    greece_captive_paid: Default::default(),
                    occupied_from: None,
                    walls_breached_by: None,
                    founded_turn: 1,
                    resistance: 0,
                    razing: false,
                    campaign_reinforcement: None,
                    province_seat: false,
                    province_programme: None,
                    province_pattern: Vec::new(),
                    province_manual_override: false,
                    disposition: legatum_core::provinces::CityDisposition::Annexed,
                },
            );
            for h in at.within(1) {
                if let Some(t) = s.map.get_mut(h) {
                    t.owner = Some(owner);
                    t.city = Some(id);
                }
            }
            id
        };

        let _enemy_cap = add_city(p1, hex(1, 12));
        let home = add_city(p0, hex(2, 2));
        let dest = add_city(p1, hex(8, 2));
        let recip = add_city(p0, hex(8, 12));
        legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

        for (at, res) in [
            (hex(3, 2), Resource::Oil),
            (hex(1, 2), Resource::Iron),
            (hex(2, 1), Resource::Coal),
        ] {
            let t = s.map.get_mut(at).unwrap();
            t.owner = Some(p0);
            t.city = Some(home);
            t.resource = Some(res);
            t.improved = true;
        }
        {
            let h = s.cities.get_mut(&home).unwrap();
            h.population = 4;
            h.food_stored = 5;
            h.buildings.insert(BuildingKind::Factory);
        }
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.razing = false;
            c.buildings.insert(BuildingKind::Factory);
            c.producing = None;
            c.production_queue = vec![settler];
            c.production_banked.push(BankedProduction {
                item: settler,
                progress: 152,
            });
        }
        {
            let r = s.cities.get_mut(&recip).unwrap();
            r.population = 5;
            r.producing = Some(workshop);
            r.production_stored = 0;
        }
        assert!(legatum_core::roads::connect(&mut s.map, hex(8, 2), &[hex(8, 12)]) > 0);
        // Verify (7,7) lies on the road and (8,7) is off the road.
        assert!(s.map.is_road(hex(7, 7)), "(7,7) must be on the road");
        assert!(!s.map.is_road(hex(8, 7)), "(8,7) must be off the road");

        let plane = s.alloc_unit_id();
        s.aircraft.push(Aircraft {
            id: plane,
            kind: UnitKind::Fighter,
            city: if plane_at_home { home } else { dest },
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });

        legatum_core::visibility::reveal_all_to_team(&mut s, p0);
        let enemy_pos = if enemy_on_road { hex(7, 7) } else { hex(8, 7) };
        spawn_unit(&mut s, p1, UnitKind::Spearman, enemy_pos);
        if scout_spots_enemy {
            spawn_unit(&mut s, p0, UnitKind::Scout, hex(8, 6));
        }

        legatum_core::resources::update_supply(&mut s, &mut Vec::new());
        legatum_core::visibility::update_explored(&mut s);
        assert_eq!(
            legatum_core::economy::production_cost(&s, p0, settler),
            153,
            "3-city Settler cost should be 153"
        );
        check_state(&s).expect("R16 Finding 1 fixture must satisfy check_state");
        (s, dest, plane)
    };

    let query_both = |state: &GameState, city: CityId, orders: &[Order]| -> (Value, Value) {
        let state_json = game_json::state_to_json(state);
        let wasm_game = legatum_wasm::Game::from_save_json(&state_json).expect("load wasm game");
        let orders_json = serde_json::to_string(orders).unwrap();
        let wasm_reply: Value = serde_json::from_str(
            &wasm_game
                .player_raze_lost_aircraft_json(p0.0, city.0, &orders_json)
                .expect("wasm raze preview"),
        )
        .unwrap();

        let root = Disk::new();
        let server = Running::start(&root);
        assert_eq!(server.load(&state_json).status(), 200);
        let (mut peer, _) = server.join(0);
        peer.send(json!({
            "type": "raze_aircraft",
            "req_id": 88,
            "city": city,
            "orders": orders,
        }));
        let reply = peer.until("raze_aircraft");
        assert_eq!(reply["req_id"], 88);
        assert!(
            reply.as_object().is_some_and(|m| m.contains_key("lost")),
            "online host RazeAircraft reply must explicitly include `lost`"
        );
        (wasm_reply, reply["lost"].clone())
    };

    for (label, plane_at_home) in [
        ("Fighter based at dest, empty orders", false),
        ("Fighter based at home, queued rebase", true),
    ] {
        // 1. Hidden enemy (no Scout): both (8,7) and (7,7) are out of sight and PlayerViews are
        // byte-identical. Neither local WASM nor NetHost may reveal the hidden blocker.
        let (off_road, dest, plane) = build_world(false, plane_at_home, false);
        let (on_road, dest_on, plane_on) = build_world(true, plane_at_home, false);
        assert_eq!((dest, plane), (dest_on, plane_on));
        let v_off = player_view(&off_road, p0);
        let v_on = player_view(&on_road, p0);
        assert!(
            !v_off.tile(hex(8, 7)).unwrap().visible && !v_off.tile(hex(7, 7)).unwrap().visible,
            "{label}: both candidate enemy hexes must be out of sight"
        );
        assert_eq!(
            serde_json::to_string(&v_off).unwrap(),
            serde_json::to_string(&v_on).unwrap(),
            "{label}: hidden off-road and on-road PlayerViews must be byte-identical"
        );

        let orders: Vec<Order> = if plane_at_home {
            vec![Order::Rebase { plane, to: dest }]
        } else {
            Vec::new()
        };
        let mut with_raze = orders.clone();
        with_raze.push(Order::Raze {
            city: dest,
            razing: true,
        });
        assert!(validate_orders(&off_road, p0, &with_raze).is_empty());
        assert!(validate_orders(&on_road, p0, &with_raze).is_empty());

        let (wasm_off, host_off) = query_both(&off_road, dest, &orders);
        let (wasm_on, host_on) = query_both(&on_road, dest, &orders);
        assert_eq!(wasm_off, json!([]), "{label}: hidden off-road wasm");
        assert_eq!(host_off, json!([]), "{label}: hidden off-road host");
        assert_eq!(
            wasm_on,
            json!([]),
            "{label}: hidden on-road wasm must not leak"
        );
        assert_eq!(
            host_on,
            json!([]),
            "{label}: hidden on-road host must not leak"
        );

        // True interdiction in turn resolution is preserved.
        let (after_off, _) = resolve_turn(&off_road, &BTreeMap::from([(p0, with_raze.clone())]));
        assert!(
            after_off.cities.contains_key(&dest)
                && after_off.aircraft.iter().any(|a| a.id == plane),
            "{label}: off-road resolution must export Production and save Fighter"
        );
        let (after_on, _) = resolve_turn(&on_road, &BTreeMap::from([(p0, with_raze)]));
        assert!(
            !after_on.cities.contains_key(&dest)
                && !after_on.aircraft.iter().any(|a| a.id == plane),
            "{label}: on-road resolution must preserve true interdiction and destroy Fighter"
        );

        // 2. Visible enemy (Scout at (8,6)): distinct answers `[]` vs `[plane]` are appropriate
        // on both boundaries.
        let (vis_off, dest_v, plane_v) = build_world(false, plane_at_home, true);
        let (vis_on, _, _) = build_world(true, plane_at_home, true);
        assert!(
            player_view(&vis_on, p0).tile(hex(7, 7)).unwrap().visible,
            "{label}: Scout at (8,6) must spot Spearman on road (7,7)"
        );
        let vis_orders: Vec<Order> = if plane_at_home {
            vec![Order::Rebase {
                plane: plane_v,
                to: dest_v,
            }]
        } else {
            Vec::new()
        };
        let (wasm_v_off, host_v_off) = query_both(&vis_off, dest_v, &vis_orders);
        let (wasm_v_on, host_v_on) = query_both(&vis_on, dest_v, &vis_orders);
        assert_eq!(wasm_v_off, json!([]), "{label}: visible off-road wasm");
        assert_eq!(host_v_off, json!([]), "{label}: visible off-road host");
        assert_eq!(wasm_v_on, json!([plane_v]), "{label}: visible on-road wasm");
        assert_eq!(host_v_on, json!([plane_v]), "{label}: visible on-road host");
    }
}

#[test]
fn bad_messages_validation_forecasts_and_host_load_preserve_protocol() {
    let root = Disk::new();
    let server = Running::start(&root);
    let mut unjoined = server.peer();
    unjoined.send(json!({"type": "join", "seat": 0, "name": "A", "token":"invalid"}));
    assert!(
        unjoined.until("error")["message"]
            .as_str()
            .unwrap()
            .contains("No game")
    );
    unjoined.send(json!({"type": "ping"}));
    unjoined.until("pong");
    // Exercise the numeric seed variant too.
    let response = server.try_create(
        &serde_json::to_value(GameSetup::standard(
            42,
            [Faction::India, Faction::Byzantium],
        ))
        .unwrap(),
    );
    assert_eq!(response.status(), 200);
    let mut unjoined = server.peer();
    for message in [
        json!({"type": "ready", "ready": true}),
        json!({"type": "join", "seat": 2, "name": "AI", "token":"invalid"}),
        json!({"type": "nonsense"}),
    ] {
        unjoined.send(message);
        unjoined.until("error");
    }
    let (mut a, view) = server.join(0);
    let enemy_order = Order::SkipUnit {
        unit: view
            .units
            .iter()
            .find(|u| u.owner == PlayerId(1))
            .unwrap()
            .id,
    };
    assert_eq!(
        a.orders(&[enemy_order])["errors"].as_array().unwrap().len(),
        1
    );
    a.send(json!({"type": "forecast", "req_id": "example-7", "unit": 999999, "target": {"q": 0, "r": 0}, "mode": "Melee"}));
    let forecast = a.until("forecast");
    assert_eq!(forecast["req_id"], "example-7");
    assert_eq!(forecast["forecast"], Value::Null);
    let saved = server.save();
    assert_eq!(server.load("not a save").status(), 400);
    assert_eq!(server.save(), saved);
    for _ in 0..2 {
        assert_eq!(server.load(&saved).status(), 200);
        let restored = server.save();
        assert_eq!(
            game_json::parse_state(&restored).unwrap(),
            game_json::parse_state(&saved).unwrap()
        );
        let before: Value = serde_json::from_str(&saved).unwrap();
        let after: Value = serde_json::from_str(&restored).unwrap();
        assert_eq!(after["archive"]["tape"], before["archive"]["tape"]);
        assert_ne!(
            after["archive"]["metadata"]["game_id"],
            before["archive"]["metadata"]["game_id"]
        );
        assert_eq!(
            after["archive"]["metadata"]["parent_game_id"],
            before["archive"]["metadata"]["game_id"]
        );
    }
    assert!(
        a.until("error")["message"]
            .as_str()
            .unwrap()
            .contains("replaced")
    );
    assert_eq!(server.status()["seats"][0]["connected"], false);
}

#[test]
fn every_turn_is_saved_and_finished_games_do_not_advance() {
    let root = Disk::new();
    let server = Running::start(&root);
    let mut setup = setup();
    setup.turn_limit = Some(12);
    server.create(&setup);
    let (mut a, view_a) = server.join(0);
    let (mut b, view_b) = server.join(1);
    a.orders(&human_orders(&view_a));
    b.orders(&human_orders(&view_b));
    for turn in 2..=13 {
        a.ready(true);
        b.ready(true);
        let result = a.turn(turn, 0);
        b.turn(turn, 1);
        assert_eq!(result["finished"], turn == 13);
        let saved = game_json::parse_state(&root.autosave()).unwrap();
        assert_eq!(saved.turn, turn);
    }
    // The finished game's history was handed over for the archive.
    let last: Value = serde_json::from_str(root.recordings.borrow().last().unwrap()).unwrap();
    assert!(last["metadata"]["finished_at"].is_string());
    a.ready(true);
    assert!(
        a.until("error")["message"]
            .as_str()
            .unwrap()
            .contains("finished")
    );
    assert_eq!(server.status()["turn"], 13);
}

#[test]
fn hard_ai_stands_in_for_an_absent_player_until_they_rejoin() {
    let play = |absent: bool| {
        let root = Disk::new();
        let server = Running::start(&root);
        server.create(&setup());
        let (mut a, _) = server.join(0);
        let (mut b, _) = server.join(1);
        if absent {
            b.close();
            a.seats(|s| s[1]["connected"] == false && s[1]["stand_in"] == true);
        }
        for turn in 2..=6 {
            a.ready(true);
            if !absent {
                b.ready(true);
            }
            a.turn(turn, 0);
            if !absent {
                b.turn(turn, 1);
            }
        }
        (root, server, a, b)
    };
    let (_, idle, ..) = play(false);
    let (_, server, mut a, _) = play(true);
    let idle = game_json::parse_state(&idle.save()).unwrap();
    let state = game_json::parse_state(&server.save()).unwrap();
    let away = PlayerId(1);
    assert!(
        idle.player(away).researching.is_none(),
        "a connected player who gives no orders researches nothing"
    );
    assert!(
        idle.cities
            .values()
            .all(|c| c.owner != away || (c.producing.is_none() && c.buildings.is_empty())),
        "and builds nothing"
    );
    assert!(
        state.player(away).researching.is_some()
            && state
                .cities
                .values()
                .any(|c| c.owner == away && (c.producing.is_some() || !c.buildings.is_empty())),
        "the stand-in chose research and production for the absent seat"
    );
    assert!(
        state.setup.players[1].is_human && state.player(away).is_human,
        "the seat stays human in the save"
    );
    let (_, again, ..) = play(true);
    assert!(
        state == game_json::parse_state(&again.save()).unwrap(),
        "the stand-in is deterministic"
    );

    // Rejoining hands the seat back at once.
    let (mut b, view) = server.join(1);
    assert_eq!(view.turn, 6);
    a.seats(|s| s[1]["connected"] == true && s[1]["stand_in"] == false);
    a.ready(true);
    assert_eq!(
        server.status()["turn"],
        6,
        "the turn waits for the player again"
    );
    b.ready(true);
    a.turn(7, 0);
    b.turn(7, 1);
}

#[test]
fn orders_staged_before_leaving_are_played_instead_of_the_stand_in() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let (mut a, _) = server.join(0);
    let (mut b, view) = server.join(1);
    let unit = view.units.iter().find(|u| u.owner == view.me).unwrap().id;
    let staged = [Order::DisbandUnit { unit }];
    assert_eq!(b.orders(&staged)["errors"], json!([]));
    b.close();
    a.seats(|s| s[1]["connected"] == false && s[1]["stand_in"] == false);
    a.ready(true);
    a.turn(2, 0);
    let state = game_json::parse_state(&server.save()).unwrap();
    assert!(
        !state.units.contains_key(&unit),
        "the player's own order resolved"
    );
    assert!(
        state.player(PlayerId(1)).researching.is_none(),
        "and nothing was added to it"
    );
    a.seats(|s| s[1]["stand_in"] == true);
}

#[test]
fn welcome_restores_retained_orders_after_disconnect_and_takeover() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let (mut old, view) = server.join(0);
    let (mut teammate, _) = server.join(1);
    let unit = view.units.iter().find(|u| u.owner == view.me).unwrap().id;
    let orders = [Order::DisbandUnit { unit }];
    assert_eq!(old.orders(&orders)["errors"], json!([]));
    old.close();
    teammate.seats(|s| s[0]["connected"] == false);
    let mut rejoined = server.peer();
    let token = old.token.clone();
    rejoined.send(json!({"type": "join", "seat": 0, "name": "Rejoined", "token":token}));
    let welcome = rejoined.until("welcome");
    assert_eq!(welcome["orders"], json!(orders));
    assert_eq!(rejoined.next()["type"], "view");
    let mut replacement = server.peer();
    replacement.send(json!({"type": "join", "seat": 0, "name": "Replacement", "token":token}));
    let welcome = replacement.until("welcome");
    assert_eq!(welcome["orders"], json!(orders));
    assert_eq!(replacement.next()["type"], "view");
    replacement.orders(&[]);
    replacement.ready(true);
    teammate.ready(true);
    replacement.turn(2, 0);
    assert!(
        game_json::parse_state(&server.save())
            .unwrap()
            .units
            .contains_key(&unit)
    );
}

#[test]
fn unknown_move_targets_validate_and_fail_generically_at_resolution() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let (mut a, view) = server.join(0);
    let (mut b, _) = server.join(1);
    let state = game_json::parse_state(&server.save()).unwrap();
    let target = state
        .map
        .hexes()
        .find(|&h| view.tile(h).unwrap().terrain.is_none() && state.map.move_cost(h).is_none())
        .unwrap();
    let unit = view.units.iter().find(|u| u.owner == view.me).unwrap().id;
    assert_eq!(
        a.orders(&[Order::MoveUnit { unit, to: target }])["errors"],
        json!([])
    );
    assert_eq!(server.status()["turn"], 1);
    a.ready(true);
    b.ready(true);
    let turn = a.turn(2, 0);
    let failures: Vec<_> = turn["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "OrderFailed" && e["player"] == view.me.0)
        .collect();
    assert_eq!(
        failures,
        [
            &json!({"type": "OrderFailed", "player": view.me.0, "reason": format!("Move of unit {} failed", unit.0)})
        ]
    );
}

#[test]
fn replayed_turn_frames_cannot_change_pending_orders_or_readiness() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let (mut a, view) = server.join(0);
    let (mut b, _) = server.join(1);
    let unit = view
        .units
        .iter()
        .find(|u| u.owner == PlayerId(0))
        .unwrap()
        .id;
    let stale_orders = json!({"type": "orders", "game_id": a.game_id, "turn": a.turn, "orders": [{"type": "DisbandUnit", "unit": unit}]});
    let stale_ready = json!({"type": "ready", "game_id": a.game_id, "turn": a.turn, "ready": true});
    a.ready(true);
    b.ready(true);
    a.turn(2, 0);
    b.turn(2, 1);
    a.orders(&[Order::SkipUnit { unit }]);
    let before = server.status();
    // A frame for a turn that has resolved is dropped without a reply; one without a game id is
    // still an error. Neither changes anything.
    while a.try_next().is_some() {}
    for frame in [stale_orders, stale_ready] {
        a.send(frame);
        assert_eq!(a.try_next(), None);
        assert_eq!(server.status(), before);
    }
    a.send(json!({"type": "ready", "ready": true}));
    a.until("error");
    assert_eq!(server.status(), before);
    a.ready(true);
    b.ready(true);
    a.turn(3, 0);
    b.turn(3, 1);
    assert!(
        game_json::parse_state(&server.save())
            .unwrap()
            .units
            .contains_key(&unit)
    );
}

// Stable room slots deliberately interleave humans, AIs and closed seats.
fn room_config() -> Value {
    json!({
        "seed": "18446744073709551615", "width": 24, "height": 20, "turn_limit": 100,
        "seats": [
            {"kind":"host", "name":"Host", "faction":"Random", "team":40, "difficulty":"Normal"},
            {"kind":"ai", "name":"Easy AI", "faction":"Random", "team":90, "difficulty":"Easy"},
            {"kind":"closed", "name":"", "faction":"Random", "team":30, "difficulty":"Normal"},
            {"kind":"open", "name":"Alice", "faction":"Random", "team":40, "difficulty":"Normal"},
            {"kind":"ai", "name":"Hard AI", "faction":"Random", "team":20, "difficulty":"Hard"},
            {"kind":"open", "name":"Bob", "faction":"Random", "team":90, "difficulty":"Normal"}
        ]
    })
}

impl Running {
    fn configure_room(&self, config: &Value) -> Value {
        let reply = self.try_configure_room(config);
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body
    }

    fn try_configure_room(&self, config: &Value) -> Reply {
        self.admin(|host| host.configure_staging(&config.to_string()))
    }

    fn start_room(&self) -> Reply {
        let mut world = self.world.borrow_mut();
        let result = world.host.start_staging();
        world.pump();
        match result {
            Ok(()) => Reply {
                status: 200,
                body: serde_json::to_value(world.host.status(true)).unwrap(),
            },
            Err(e) => Reply {
                status: if e.code.is_some() { 409 } else { 400 },
                body: json!({"type": "error", "code": e.code, "message": e.message}),
            },
        }
    }

    fn close_room(&self) -> Reply {
        self.admin(|host| {
            host.close_staging();
            Ok(())
        })
    }
}

impl Peer {
    fn room(&mut self, predicate: impl Fn(&Value) -> bool) -> Value {
        loop {
            let message = self.until("staging");
            if predicate(&message["state"]) {
                return message["state"].clone();
            }
        }
    }

    fn take(&mut self, seat: usize, name: &str) {
        self.send(json!({"type":"staging_take", "seat":seat, "name":name, "token":(!self.token.is_empty()).then_some(&self.token)}))
            ;
        self.token = self.until("staging_taken")["token"]
            .as_str()
            .unwrap()
            .to_owned();
        self.room(|s| {
            s["occupants"][seat]["name"] == name && s["occupants"][seat]["connected"] == true
        });
    }

    fn room_ready(&mut self, seat: usize) {
        self.send(json!({"type":"staging_ready", "ready":true}));
        self.room(|s| s["occupants"][seat]["ready"] == true);
    }
}

#[test]
fn staging_three_clients_start_in_human_order_and_resolve_native_first_turn() {
    let root = Disk::new();
    let server = Running::start(&root);
    assert!(server.status()["staging"].is_null());
    let mut host = server.peer();
    host.send(json!({"type":"staging_watch"}));
    let config = room_config();
    let status = server.configure_room(&config);
    assert_eq!(status["has_game"], false);
    let mut public_config = config.clone();
    public_config.as_object_mut().unwrap().remove("seed");
    // The room shows the barbarian option, on unless the host turned it off.
    public_config["barbarians"] = json!(true);
    assert_eq!(status["staging"]["config"], public_config);
    host.until("staging");
    host.take(0, "Host");
    let mut alice = server.guest();
    alice.take(3, "Alice");
    let not_ready = server.start_room();
    assert_eq!(not_ready.status(), 409);
    assert_eq!(not_ready.json()["code"], "not_ready");
    let mut bob = server.guest();
    bob.take(5, "Bob");
    alice.send(json!({"type":"staging_update", "name":"Alice II", "faction":"India"}));
    alice.room(|s| s["occupants"][3]["name"] == "Alice II");
    alice.room_ready(3);
    bob.room_ready(5);
    let status: Value = server.start_room().ok_json();
    assert!(status["staging"].is_null());
    assert_eq!(status["seats"].as_array().unwrap().len(), 3);
    assert_eq!(status["turn"], 1);
    let state = game_json::parse_state(&server.save()).unwrap();
    let players = &state.setup.players;
    assert_eq!(state.setup.seed, u64::MAX);
    assert_eq!(
        players.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["Host", "Alice II", "Bob", "Easy AI", "Hard AI"]
    );
    assert_eq!(
        players.iter().map(|p| p.team.0).collect::<Vec<_>>(),
        [0, 0, 1, 1, 2]
    );
    assert_eq!(
        players.iter().map(|p| p.faction).collect::<Vec<_>>(),
        [
            Faction::Germany,
            Faction::India,
            Faction::Switzerland,
            Faction::Rome,
            Faction::Aztecs
        ]
    );
    assert_eq!(players[3].difficulty, legatum_core::AiDifficulty::Easy);
    assert_eq!(players[4].difficulty, legatum_core::AiDifficulty::Hard);
    let mut native = Session::new(&state.setup, |_| BrainKind::Scripted);
    let mut orders = native.ai_orders();
    let mut peers = [&mut host, &mut alice, &mut bob];
    let mut game_id = None;
    for (seat, peer) in peers.iter_mut().enumerate() {
        let started = peer.until("staging_started");
        assert_eq!(started["seat"], seat);
        if let Some(id) = &game_id {
            assert_eq!(&started["game_id"], id);
        }
        game_id = Some(started["game_id"].clone());
        peer.send(
            json!({"type":"join", "seat":seat, "name":players[seat].name, "token":peer.token}),
        );
        let welcome = peer.until("welcome");
        assert_eq!(welcome["game_id"], started["game_id"]);
        assert_eq!(welcome["orders"], json!([]));
        let message = peer.next();
        assert_eq!(message["type"], "view");
        let view: PlayerView = serde_json::from_value(message["view"].clone()).unwrap();
        assert_eq!(view.me, PlayerId(seat as u8));
        let submitted = human_orders(&view);
        assert_eq!(peer.orders(&submitted)["errors"], json!([]));
        orders.insert(view.me, submitted);
        peer.ready(true);
        if seat < 2 {
            peer.seats(|s| s[seat]["ready"] == true);
            assert_eq!(server.status()["turn"], 1);
        }
    }
    native.step(&orders);
    let hashes: Vec<Value> = peers
        .iter_mut()
        .enumerate()
        .map(|(seat, peer)| peer.turn(2, seat as u8)["hash"].clone())
        .collect();
    assert!(hashes.windows(2).all(|pair| pair[0] == pair[1]));
    assert_eq!(
        game_json::parse_state(&server.save()).unwrap(),
        native.state
    );
    assert_eq!(
        game_json::parse_state(&server.save()).unwrap(),
        native.state
    );
    drop(server);
    let restarted = Running::start(&root);
    assert_eq!(restarted.status()["seats"].as_array().unwrap().len(), 3);
}

#[test]
fn staging_settings_re_ready_reclaim_and_close_preserve_stable_seats_and_running_game() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let saved = server.save();
    let mut config = room_config();
    let original = server.configure_room(&config);
    assert_eq!(server.save(), saved);
    let mut host = server.peer();
    host.take(0, "Host");
    let mut alice = server.guest();
    let mut bob = server.guest();
    alice.take(3, "Alice");
    bob.take(5, "Bob");
    alice.room_ready(3);
    bob.room_ready(5);
    // Idempotent settings do not unready players; an actual change does.
    let unchanged = server.configure_room(&config);
    assert_eq!(unchanged["staging"]["occupants"][3]["ready"], true);
    config["seed"] = json!("6");
    let updated = server.configure_room(&config);
    assert_eq!(
        updated["staging"]["room_id"],
        original["staging"]["room_id"]
    );
    assert_eq!(updated["staging"]["occupants"][3]["ready"], false);
    assert_eq!(updated["staging"]["occupants"][5]["ready"], false);
    assert_eq!(server.start_room().status(), 409);
    bob.send(json!({"type":"staging_take", "seat":3, "name":"Thief"}));
    assert_eq!(bob.until("error")["code"], "seat_occupied");
    bob.send(json!({"type":"staging_take", "seat":1, "name":"AI thief"}));
    assert_eq!(bob.until("error")["code"], "not_open");
    assert_eq!(server.status()["staging"]["occupants"][5]["name"], "Bob");
    alice.send(json!({"type":"staging_update", "faction":"Byzantium"}));
    alice.room(|s| s["occupants"][3]["faction"] == "Byzantium");
    alice.close();
    host.room(|s| s["occupants"][3]["connected"] == false);
    let mut reloaded = server.guest();
    reloaded.token = alice.token.clone();
    reloaded.take(3, "Alice reloaded");
    let reclaimed = server.status();
    assert_eq!(reclaimed["staging"]["occupants"][3]["faction"], "Byzantium");
    assert_eq!(reclaimed["staging"]["occupants"][3]["ready"], false);
    config["seats"][3]["kind"] = json!("closed");
    server.configure_room(&config);
    reloaded.until("staging_seat_lost");
    let stable = bob.room(|s| s["config"]["seats"][3]["kind"] == "closed");
    assert!(stable["occupants"][3].is_null());
    assert_eq!(stable["occupants"][5]["name"], "Bob");
    assert_eq!(stable["occupants"][5]["connected"], true);
    bob.send(json!({"type":"staging_leave"}));
    bob.room(|s| s["occupants"][5].is_null());
    assert_eq!(server.close_room().status(), 200);
    host.until("staging_closed");
    bob.until("staging_closed");
    assert!(server.status()["staging"].is_null());
    assert_eq!(server.save(), saved);
    reloaded.send(json!({"type":"staging_take", "seat":3, "name":"Alice"}));
    assert_eq!(reloaded.until("error")["code"], "no_room");
    assert_eq!(server.start_room().json()["code"], "no_room");
}

#[test]
fn invalid_staging_preserves_the_room_live_game_and_autosave() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let saved = server.save();
    let mut config = room_config();
    config["seats"][3]["kind"] = json!("closed");
    config["seats"][5]["kind"] = json!("closed");
    let original = server.configure_room(&config);
    for (pointer, value) in [
        ("/seed", json!("18446744073709551616")),
        ("/seed", json!("-1")),
        ("/seed", json!(5)),
        ("/width", json!(129)),
        ("/height", json!(0)),
        ("/turn_limit", json!(0)),
        ("/turn_limit", json!(4294967295_u32)),
        ("/seats/1/kind", json!("host")),
        ("/seats/0/kind", json!("open")),
        ("/seats/1/faction", json!("Unknown")),
        ("/seats/1/difficulty", json!("Impossible")),
        ("/seats/0/name", json!("x".repeat(81))),
        ("/seats", json!([])),
    ] {
        let mut invalid = config.clone();
        *invalid.pointer_mut(pointer).unwrap() = value;
        let response = server.try_configure_room(&invalid);
        assert_eq!(response.status(), 400, "{pointer}");
        assert_eq!(server.status()["staging"], original["staging"]);
    }
    let mut host = server.peer();
    host.take(0, "Host");
    assert_eq!(server.save(), saved);
    assert_eq!(root.autosave(), saved);
    host.send(json!({"type":"ping"}));
    host.until("pong");
}

#[test]
fn direct_host_path_accepts_one_through_eight_humans_and_rejects_interleaved_humans() {
    let root = Disk::new();
    let server = Running::start(&root);
    for humans in 1..=8 {
        let mut setup = setup();
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.is_human = i < humans;
        }
        assert_eq!(
            server.create(&setup)["seats"].as_array().unwrap().len(),
            humans
        );
        let (_peer, view) = server.join(humans - 1);
        assert_eq!(view.me, PlayerId((humans - 1) as u8));
    }
    for humans in [
        vec![false; 8],
        vec![true, false, true, false, false, false, false, false],
    ] {
        let mut setup = setup();
        for (p, human) in setup.players.iter_mut().zip(humans) {
            p.is_human = human;
        }
        assert_eq!(
            server
                .try_create(&game_json::setup_to_value(&setup))
                .status(),
            400
        );
    }
}

#[test]
fn staging_one_two_and_eight_humans_can_start_and_finish_the_first_turn() {
    for humans in [1, 2, 8] {
        let root = Disk::new();
        let server = Running::start(&root);
        let seats: Vec<_> = (0..8).map(|i| json!({
            "kind": if i == 0 { "host" } else if i < humans { "open" } else { "ai" },
            "name": format!("Player {i}"), "faction": "Random", "team": i, "difficulty": "Normal"
        })).collect();
        server.configure_room(
            &json!({"seed":"5", "width":40, "height":26, "turn_limit":100, "seats":seats}),
        );
        let mut peers = Vec::new();
        for seat in 0..humans {
            let mut peer = server.peer();
            peer.take(seat, &format!("Player {seat}"));
            if seat != 0 {
                peer.room_ready(seat);
            }
            peers.push(peer);
        }
        assert_eq!(server.start_room().status(), 200);
        for (seat, peer) in peers.iter_mut().enumerate() {
            assert_eq!(peer.until("staging_started")["seat"], seat);
            peer.send(json!({"type":"join", "seat":seat, "name":format!("Player {seat}"), "token":peer.token}))
                ;
            peer.until("welcome");
            peer.until("view");
            peer.ready(true);
        }
        for (seat, peer) in peers.iter_mut().enumerate() {
            peer.turn(2, seat as u8);
        }
        assert_eq!(server.status()["seats"].as_array().unwrap().len(), humans);
    }
}

#[test]
fn staging_credentials_survive_disconnect_handoff_and_authenticated_takeover() {
    let root = Disk::new();
    let server = Running::start(&root);
    let mut config = room_config();
    config["seats"][5]["kind"] = json!("closed");
    server.configure_room(&config);
    let mut host = server.peer();
    host.take(0, "Host");
    let mut alice = server.guest();
    alice.take(3, "Alice");
    let token = alice.token.clone();
    assert_eq!(token.len(), 64);
    assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_ne!(token, host.token);
    let mut attacker = server.guest();
    attacker.send(json!({"type":"staging_watch"}));
    attacker.until("staging");
    for credential in [Value::Null, json!("forged"), json!(host.token)] {
        attacker.send(json!({"type":"staging_take", "seat":3, "name":"Thief", "token":credential}));
        assert_eq!(attacker.until("error")["code"], "seat_occupied");
    }
    alice.close();
    host.room(|s| s["occupants"][3]["connected"] == false);
    attacker.send(json!({"type":"staging_take", "seat":3, "name":"Thief"}));
    assert_eq!(attacker.until("error")["code"], "seat_reserved");
    let mut resumed = server.guest();
    resumed.token = token.clone();
    resumed.take(3, "Alice");
    assert_eq!(resumed.token, token);
    // The same credential can displace a still-connected stale staging socket.
    let mut replacement = server.guest();
    replacement.token = token.clone();
    replacement.take(3, "Alice");
    assert_eq!(resumed.until("error")["code"], "seat_taken");
    replacement.room_ready(3);
    assert_eq!(server.start_room().status(), 200);
    let started = replacement.until("staging_started");
    assert_eq!(started["seat"], 1); // Stable room slot 3 compacted to game seat 1.
    assert_eq!(started["token"], token);
    // Reservations already exist before any gameplay join, including the host seat.
    for seat in [0, 1] {
        for credential in [Value::Null, json!("forged")] {
            attacker.send(json!({"type":"join", "seat":seat, "name":"Thief", "token":credential}));
            attacker.until("error");
        }
        attacker.send(json!({"type":"game_take", "seat":seat}));
        attacker.until("error");
    }
    replacement.close();
    let mut game_peer = server.guest();
    // A reload that missed staging_started recovers the compacted seat using the token.
    game_peer.send(json!({"type":"staging_take", "seat":3, "name":"Alice", "token":token}));
    assert_eq!(game_peer.until("staging_started")["seat"], 1);
    game_peer.send(json!({"type":"join", "seat":1, "name":"Alice", "token":token}));
    game_peer.until("welcome");
    let view = game_peer.until("view");
    assert_eq!(view["view"]["me"], 1);
    let mut takeover = server.guest();
    takeover.send(json!({"type":"join", "seat":1, "name":"Alice", "token":token}));
    takeover.until("welcome");
    takeover.until("view");
    assert_eq!(game_peer.until("error")["code"], "seat_taken");
    attacker.send(json!({"type":"join", "seat":1, "name":"Thief", "token":"forged"}));
    attacker.until("error");
    takeover.send(json!({"type":"ping"}));
    takeover.until("pong");
    // Loopback explicitly reassigns the seat and invalidates the old credential.
    let mut admin = server.peer();
    admin.send(json!({"type":"game_take", "seat":1}));
    let fresh = admin.until("seat_token")["token"].clone();
    assert_ne!(fresh, token);
    assert_eq!(takeover.until("error")["code"], "seat_taken");
    attacker.send(json!({"type":"join", "seat":1, "name":"Old owner", "token":token}));
    attacker.until("error");
    admin.send(json!({"type":"join", "seat":1, "name":"New owner", "token":fresh}));
    admin.until("welcome");
}

#[test]
fn game_release_is_loopback_only_clears_orders_and_invalidates_the_old_token() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    let (mut host, _) = server.join(0);
    let mut guest = server.guest();
    guest.send(json!({"type":"game_take", "seat":1}));
    let old_token = guest.until("seat_token")["token"].clone();
    guest.send(json!({"type":"join", "seat":1, "name":"Alice", "token":old_token}));
    guest.until("welcome");
    let view: PlayerView = serde_json::from_value(guest.until("view")["view"].clone()).unwrap();
    guest.orders(&human_orders(&view));
    guest.ready(true);
    let before = host.seats(|s| s[1]["ready"] == true);
    let saved = server.save();

    // A reconnect that beats the host's confirmation must not be kicked out.
    host.send(json!({"type":"game_release", "seat":1}));
    assert!(
        host.until("error")["message"]
            .as_str()
            .unwrap()
            .contains("connected")
    );
    assert_eq!(server.status()["seats"], before);
    host.send(json!({"type":"game_release", "seat":8}));
    host.until("error");
    assert_eq!(server.status()["seats"], before);

    guest.close();
    let disconnected = host.seats(|s| s[1]["connected"] == false);
    assert_eq!(disconnected[1]["reserved"], true);
    assert_eq!(disconnected[1]["orders"], 2);
    let mut newcomer = server.guest();
    newcomer.send(json!({"type":"game_release", "seat":1}));
    assert!(
        newcomer.until("error")["message"]
            .as_str()
            .unwrap()
            .contains("loopback host")
    );
    assert_eq!(server.status()["seats"], disconnected);
    newcomer.send(json!({"type":"game_take", "seat":1}));
    newcomer.until("error");

    host.send(json!({"type":"game_release", "seat":1}));
    let opened = host.seats(|s| s[1]["reserved"] == false);
    assert_eq!(opened[0], before[0]); // The host keeps their own seat.
    assert_eq!(opened[1]["connected"], false);
    assert_eq!(opened[1]["ready"], false);
    assert_eq!(opened[1]["orders"], 0);
    for key in ["seat", "player", "name", "faction"] {
        assert_eq!(opened[1][key], before[1][key]);
    }
    assert_eq!(server.status()["seats"], opened);
    assert_eq!(server.save(), saved);
    newcomer.send(json!({"type":"join", "seat":1, "name":"Old owner", "token":old_token}));
    newcomer.until("error");
    newcomer.send(json!({"type":"game_take", "seat":1}));
    let token = newcomer.until("seat_token")["token"].clone();
    assert_ne!(token, old_token);
    newcomer.send(json!({"type":"join", "seat":1, "name":"Alice", "token":token}));
    let welcome = newcomer.until("welcome");
    assert_eq!(welcome["orders"], json!([]));
    assert_eq!(welcome["game_id"], host.game_id);
    assert_eq!(newcomer.until("view")["view"]["me"], 1);
    let mut old_owner = server.guest();
    old_owner.send(json!({"type":"join", "seat":1, "name":"Old owner", "token":old_token}));
    old_owner.until("error");
    host.ready(true);
    host.seats(|s| s[0]["ready"] == true && s[1]["ready"] == false);
    assert_eq!(server.status()["turn"], 1);
    newcomer.ready(true);
    host.turn(2, 0);
    newcomer.turn(2, 1);
}

#[test]
fn game_release_opens_a_seat_locked_after_restart_for_a_lan_guest() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.create(&setup());
    drop(server);
    let server = Running::start(&root);
    let (mut host, _) = server.join(0);
    let mut guest = server.guest();
    guest.send(json!({"type":"game_take", "seat":1}));
    guest.until("error");
    host.send(json!({"type":"game_release", "seat":1}));
    host.seats(|s| s[1]["reserved"] == false);
    // A restored seat stays nonblocking while disconnected, even after release.
    host.ready(true);
    host.turn(2, 0);
    guest.send(json!({"type":"game_take", "seat":1}));
    let token = guest.until("seat_token")["token"].clone();
    guest.send(json!({"type":"join", "seat":1, "name":"Alice", "token":token}));
    guest.until("welcome");
    let view = guest.until("view");
    assert_eq!(view["view"]["me"], 1);
    assert_eq!(view["view"]["turn"], 2);
    host.ready(true);
    host.seats(|s| s[0]["ready"] == true && s[1]["ready"] == false);
    assert_eq!(server.status()["turn"], 2);
    guest.ready(true);
    host.turn(3, 0);
    guest.turn(3, 1);
}

#[test]
fn staging_release_opens_only_disconnected_network_seats_without_moving_the_host() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.configure_room(&room_config());
    let mut host = server.peer();
    host.take(0, "Host");
    let mut alice = server.guest();
    alice.take(3, "Alice");
    let old_token = alice.token.clone();
    let mut bob = server.guest();
    bob.take(5, "Bob");
    alice.room_ready(3);
    bob.room_ready(5);
    let before =
        host.room(|s| s["occupants"][3]["ready"] == true && s["occupants"][5]["ready"] == true);

    host.send(json!({"type":"staging_release", "seat":3}));
    assert_eq!(host.until("error")["code"], "seat_connected");
    assert_eq!(server.status()["staging"], before);
    alice.close();
    let disconnected = host.room(|s| s["occupants"][3]["connected"] == false);
    bob.send(json!({"type":"staging_release", "seat":3}));
    assert_eq!(bob.until("error")["code"], "host_only");
    for seat in [0, 1, 2, 8] {
        host.send(json!({"type":"staging_release", "seat":seat}));
        assert_eq!(host.until("error")["code"], "not_releasable");
    }
    assert_eq!(server.status()["staging"], disconnected);

    host.send(json!({"type":"staging_release", "seat":3}));
    let opened = host.room(|s| s["occupants"][3].is_null());
    assert_eq!(opened["config"], before["config"]);
    assert_eq!(opened["occupants"][0], before["occupants"][0]);
    assert_eq!(opened["occupants"][5], before["occupants"][5]);
    assert_eq!(server.status()["staging"], opened);
    assert_ne!(server.start_room().status(), 200);
    let mut old_owner = server.guest();
    old_owner.send(json!({"type":"staging_take", "seat":3, "name":"Alice", "token":old_token}));
    assert_eq!(old_owner.until("error")["code"], "seat_expired");
    assert_eq!(server.status()["staging"], opened);
    let mut newcomer = server.guest();
    newcomer.take(3, "Alice II");
    assert_ne!(newcomer.token, old_token);
    assert_eq!(server.status()["staging"]["occupants"][3]["ready"], false);
    old_owner.send(json!({"type":"staging_take", "seat":3, "name":"Alice", "token":old_token}));
    assert_eq!(old_owner.until("error")["code"], "seat_occupied");
    newcomer.close();
    host.room(|s| s["occupants"][3]["connected"] == false);
    old_owner.send(json!({"type":"staging_take", "seat":3, "name":"Alice", "token":old_token}));
    assert_eq!(old_owner.until("error")["code"], "seat_reserved");
}

#[test]
fn only_host_subscriptions_receive_the_seed_and_status_is_always_public() {
    let root = Disk::new();
    let server = Running::start(&root);
    let config = room_config();
    let status = server.configure_room(&config);
    assert!(status["staging"].get("seed").is_none());
    assert!(status["staging"]["config"].get("seed").is_none());
    let mut host = server.peer();
    host.send(json!({"type":"staging_watch", "host":true}));
    assert_eq!(host.until("staging")["state"]["seed"], config["seed"]);
    for remote in [false, true] {
        let mut guest = if remote {
            server.guest()
        } else {
            server.peer()
        };
        guest.send(json!({"type":"staging_watch", "host":remote}));
        let state = guest.until("staging")["state"].clone();
        assert!(state.get("seed").is_none());
        assert!(state["config"].get("seed").is_none());
        assert!(!state.to_string().contains(config["seed"].as_str().unwrap()));
    }
    // The relay serves the status it was pushed with `is_local` false; the seed is never in it.
    let status = serde_json::to_value(server.world.borrow().host.status(false)).unwrap();
    assert_eq!(status["is_local"], false);
    assert!(status["staging"].get("seed").is_none());
    assert!(server.status()["staging"].get("seed").is_none());
}

#[test]
fn pings_cannot_extend_a_watchers_pre_join_deadline() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.configure_room(&room_config());
    let mut watcher = server.guest();
    watcher.send(json!({"type":"staging_watch"}));
    watcher.until("staging");
    let step = 2_000.0;
    let mut waited = 0.0;
    while waited + step < PRE_JOIN_TIMEOUT_MS {
        server.advance(step);
        waited += step;
        watcher.send(json!({"type":"ping"}));
        watcher.until("pong");
    }
    server.advance(step);
    assert!(
        watcher.is_closed(),
        "pings kept an unseated guest connected"
    );
}

#[test]
fn a_seated_guest_stays_but_one_that_goes_silent_is_closed() {
    let root = Disk::new();
    let server = Running::start(&root);
    server.configure_room(&room_config());
    let mut guest = server.guest();
    guest.take(3, "Alice");
    server.advance(PRE_JOIN_TIMEOUT_MS * 2.0);
    guest.send(json!({"type":"ping"}));
    guest.until("pong");
    // Leaving the seat starts a fresh join deadline.
    guest.send(json!({"type":"staging_leave"}));
    guest.until("staging_left");
    server.advance(PRE_JOIN_TIMEOUT_MS - 1.0);
    guest.send(json!({"type":"ping"}));
    guest.until("pong");
    server.advance(2.0);
    assert!(guest.is_closed());
    let mut quiet = server.guest();
    quiet.take(5, "Bob");
    server.advance(legatum_wasm::host::net::SILENCE_TIMEOUT_MS);
    assert!(quiet.is_closed(), "a silent guest stayed connected");
    // The host's own connection is never timed out for silence.
    let mut host = server.peer();
    host.take(0, "Host");
    server.advance(legatum_wasm::host::net::SILENCE_TIMEOUT_MS * 2.0);
    host.send(json!({"type":"ping"}));
    host.until("pong");
}

#[test]
fn at_most_eight_guests_and_a_full_game_still_admits_the_host() {
    let root = Disk::new();
    let server = Running::start(&root);
    let guests: Vec<_> = (0..legatum_wasm::host::net::MAX_GUESTS)
        .map(|_| server.guest())
        .collect();
    assert!(server.world.borrow_mut().host.connect(false, 0.0).is_err());
    let _host = server.peer();
    drop(guests);
    let _guest = server.guest();
}

#[test]
fn research_queue_survives_lan_restart_advances_and_hides_rival_plans() {
    let root = Disk::new();
    let server = Running::start(&root);
    let mut setup = setup();
    setup.players.truncate(2);
    setup.players[1].team = legatum_core::TeamId(1);
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);
    session.state.players[0].science_stored = 1000;
    assert_eq!(
        server
            .load(&game_json::state_to_json(&session.state))
            .status(),
        200
    );
    let (mut a, _) = server.join(0);
    let (mut b, _) = server.join(1);
    let bad = [Order::SetResearchQueue {
        techs: vec![TechId::Mathematics],
    }];
    assert_eq!(a.orders(&bad)["errors"].as_array().unwrap().len(), 1);
    let queue = [Order::SetResearchQueue {
        techs: vec![TechId::BronzeWorking, TechId::Writing],
    }];
    assert_eq!(a.orders(&queue)["errors"], json!([]));
    a.ready(true);
    b.ready(true);
    let report = a.until("turn");
    assert!(
        report["events"]
            .as_array()
            .unwrap()
            .contains(&json!({"type":"ResearchQueueAdvanced", "player":0, "next":"Writing"}))
    );
    let view = a.next();
    assert_eq!(view["view"]["research"]["queue"], json!(["Writing"]));
    let rival_report = b.turn(2, 1);
    assert!(
        !rival_report["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "ResearchQueueAdvanced")
    );
    let saved = game_json::parse_state(&server.save()).unwrap();
    assert_eq!(saved.players[0].research_queue, vec![TechId::Writing]);
    drop(a);
    drop(b);
    drop(server);

    let restarted = Running::start(&root);
    let (mut a, view) = restarted.join(0);
    let (mut b, _) = restarted.join(1);
    assert_eq!(view.research.queue, vec![TechId::Writing]);
    a.ready(true);
    b.ready(true);
    let report = a.until("turn");
    assert!(
        report["events"]
            .as_array()
            .unwrap()
            .contains(&json!({"type":"ResearchQueueAdvanced", "player":0, "next":null}))
    );
    let view = a.next();
    assert_eq!(view["view"]["research"]["queue"], json!([]));
    assert!(view["view"]["research"]["current"].is_null());
    let rival_report = b.turn(3, 1);
    assert!(
        !rival_report["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "ResearchQueueAdvanced")
    );
}

/// "Save to file" then "Host from a save": the host's save, kept as a file, starts a new host on a
/// fresh browser with the same turn and seat names, and the same text loads as a solo game.
#[test]
fn host_save_file_resumes_on_a_fresh_browser_and_loads_solo() {
    let first = Disk::new();
    let server = Running::start(&first);
    server.create(&setup());
    let (mut a, _) = server.join(0);
    let (mut b, _) = server.join(1);
    a.ready(true);
    b.ready(true);
    a.turn(2, 0);
    b.turn(2, 1);
    let file = server.save();
    let before = server.status();
    drop((a, b));
    drop(server);

    // A different browser: its disk holds nothing but the file the host chose.
    let fresh = Disk::new();
    *fresh.save.borrow_mut() = Some(file.clone());
    let resumed = Running::start(&fresh);
    let after = resumed.status();
    assert_eq!(after["turn"], before["turn"]);
    assert_eq!(after["has_game"], true);
    let names = |status: &Value| -> Vec<Value> {
        status["seats"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].clone())
            .collect()
    };
    assert_eq!(names(&after), names(&before));
    assert_eq!(resumed.save(), file);
    // A resume alone keeps every seat reserved; hosting from a file opens the guests' seats.
    assert_eq!(after["seats"][1]["reserved"], true);
    {
        let mut world = resumed.world.borrow_mut();
        world.host.open_guest_seats();
        world.pump();
    }
    let opened = resumed.status();
    assert_eq!(
        opened["seats"][0]["reserved"], true,
        "the host's own seat stays its own"
    );
    assert_eq!(opened["seats"][1]["reserved"], false);
    assert_eq!(names(&opened), names(&before), "seat names carry over");
    // The host takes seat 0 and a guest takes seat 1, each with a new credential.
    let (_, view) = resumed.join(0);
    assert_eq!(view.turn, 2);
    let mut guest = resumed.guest();
    guest.send(json!({"type": "game_take", "seat": 0}));
    assert!(
        guest.until("error")["message"]
            .as_str()
            .unwrap()
            .contains("reserved")
    );
    guest.send(json!({"type": "game_take", "seat": 1}));
    let token = guest.until("seat_token")["token"]
        .as_str()
        .unwrap()
        .to_owned();
    guest.send(json!({"type": "join", "seat": 1, "name": "Human 1", "token": token}));
    assert_eq!(guest.until("welcome")["seat"], 1);

    let solo = legatum_wasm::Game::from_save_json(&file);
    assert!(solo.is_ok(), "an online save is a normal engine save");
}

/// R18 Fog Control: Reconnecting a suspended incoming strategic-resource lease via outpost `Annex`
/// (with NO `ChooseFreeTechs` queued) must not disclose a supplier's hidden pillaged deposit
/// through either local WASM (`player_raze_lost_aircraft_json`) or online `NetHost`
/// (`ClientMessage::RazeAircraft`).
/// - Fog pair (intact Oil + pillaged Iron vs pillaged Oil + intact Iron): byte-identical P0 views,
///   zero initial deliveries, zero public spare Oil -> BOTH boundaries return `null` / explicit
///   `"lost": null` in BOTH worlds while `resolve_turn` preserves true survival vs destruction.
/// - Definite control (own Oil covers demand, or 4 Fighters so EarlyTank impossible even at 3 Oil):
///   BOTH boundaries return the exact concrete list (`[]` / `[plane]`).
/// - Aircraft-list control (pop-1 guaranteed raze where a queued Fighter completes only at 3 Oil):
///   BOTH boundaries return `null` / `"lost": null` in both worlds.
#[test]
fn raze_confirmation_resumed_import_fog_control_r18() {
    use legatum_core::diplomacy::{ActiveResourceDeal, RelationState};
    use legatum_core::game::blank_game;
    use legatum_core::provinces::{CityDisposition, CityDispositionChoice};
    use legatum_core::resources::Resource;
    use legatum_core::state::{Aircraft, BankedProduction, City, Map, PlayerSetup};
    use legatum_core::types::{CityId, ImprovementKind, ProductionItem, TeamId, Terrain, UnitKind};
    use legatum_core::validation::check_state;
    use legatum_core::{GameState, Hex, player_view, resolve_turn, validate_orders};
    use std::collections::BTreeMap;

    let hex = Hex::from_offset;
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    let settler = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    let spearman = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let early_tank = ProductionItem::Unit {
        unit: UnitKind::EarlyTank,
    };
    let fighter_item = ProductionItem::Unit {
        unit: UnitKind::Fighter,
    };

    let build_world = |oil_pillaged: bool,
                       iron_pillaged: bool,
                       p0_own_oil: bool,
                       home_fighters: usize,
                       dest_pop1_completes_fighter: bool| {
        let rule_experiments = legatum_core::experiments::RuleExperiments {
            provinces: true,
            ..Default::default()
        };
        let setup = GameSetup {
            seed: 1,
            width: 14,
            height: 12,
            players: vec![
                PlayerSetup {
                    name: "P0".into(),
                    faction: Faction::Russia,
                    team: TeamId(0),
                    is_human: true,
                    difficulty: Default::default(),
                    search: false,
                    experimental: false,
                },
                PlayerSetup {
                    name: "P1".into(),
                    faction: Faction::Rome,
                    team: TeamId(1),
                    is_human: true,
                    difficulty: Default::default(),
                    search: false,
                    experimental: false,
                },
            ],
            turn_limit: None,
            legacy_all_war: false,
            ai_alliances: false,
            barbarians: false,
            rule_experiments,
            deals: true,
            blitz: false,
            industry: false,
        };
        let mut s = blank_game(&setup, Map::new(14, 12, Terrain::Plains));
        let t0 = s.team_of(p0);
        let t1 = s.team_of(p1);
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            r.state = RelationState::Peace;
        }
        s.diplomacy.as_mut().unwrap().meet(t0, t1);
        for p in [p0, p1] {
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p).techs.insert(t.id);
            }
        }
        s.player_mut(p0).gold = 5000;
        let deals = &mut s.diplomacy.as_mut().unwrap().resource_deals;
        deals.push(ActiveResourceDeal {
            from: p1,
            to: p0,
            resource: Resource::Oil,
            amount: 3,
            turns_left: 10,
        });
        deals.push(ActiveResourceDeal {
            from: p1,
            to: p0,
            resource: Resource::Iron,
            amount: 3,
            turns_left: 10,
        });

        let mut add_city = |owner: PlayerId, at: Hex| -> CityId {
            let id = s.alloc_city_id();
            let first = !s.cities.values().any(|c| c.founder == owner);
            s.cities.insert(
                id,
                City {
                    last_attacked_turn: None,
                    id,
                    owner,
                    founder: owner,
                    name: format!("City {}", id.0),
                    pos: at,
                    population: 1,
                    food_stored: 0,
                    production_stored: 0,
                    producing: None,
                    bought: None,
                    production_queue: Vec::new(),
                    build_automation: None,
                    last_auto_pick: None,
                    auto_queued: None,
                    production_banked: Vec::new(),
                    production_queue_notified: Default::default(),
                    wonder_lost: None,
                    last_purchase_turn: None,
                    buildings: Default::default(),
                    walls_level: 0,
                    walls_upgrades: 0,
                    walls_damage: 0,
                    hp: legatum_core::data::CITY_HP,
                    grown_tiles: Vec::new(),
                    tiles_claimed: 0,
                    is_capital: first,
                    original_capital: first,
                    greece_captive_paid: Default::default(),
                    occupied_from: None,
                    walls_breached_by: None,
                    founded_turn: 1,
                    resistance: 0,
                    razing: false,
                    campaign_reinforcement: None,
                    province_seat: false,
                    province_programme: None,
                    province_pattern: Vec::new(),
                    province_manual_override: false,
                    disposition: CityDisposition::Annexed,
                },
            );
            for h in at.within(1) {
                if let Some(t) = s.map.get_mut(h) {
                    t.owner = Some(owner);
                    t.city = Some(id);
                }
            }
            id
        };

        let p1_cap = add_city(p1, hex(10, 8));
        let home = add_city(p0, hex(2, 2));
        let dest = add_city(p1, hex(8, 2));
        let outpost = add_city(p1, hex(2, 7));
        legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
        legatum_core::rules::battle::capture_city(&mut s, outpost, p0, &mut Vec::new());

        // Connect only `outpost` (2,7) to `p1_cap` (10,8); leave `home` and `dest` off-road.
        assert!(legatum_core::roads::connect(&mut s.map, hex(2, 7), &[hex(10, 8)]) > 0);
        {
            let t = s.map.get_mut(hex(11, 8)).unwrap();
            t.owner = Some(p1);
            t.city = Some(p1_cap);
            t.resource = Some(Resource::Oil);
            t.improved = true;
            t.pillaged = oil_pillaged;
        }
        {
            let t = s.map.get_mut(hex(10, 9)).unwrap();
            t.owner = Some(p1);
            t.city = Some(p1_cap);
            t.resource = Some(Resource::Iron);
            t.improved = true;
            t.pillaged = iron_pillaged;
        }
        if p0_own_oil {
            let t = s.map.get_mut(hex(1, 2)).unwrap();
            t.owner = Some(p0);
            t.city = Some(home);
            t.resource = Some(Resource::Oil);
            t.improved = true;
        }
        let hill = hex(6, 2);
        let desert = hex(10, 2);
        let mine = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: hill,
        };
        for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
            let t = s.map.get_mut(at).unwrap();
            t.terrain = terrain;
            t.owner = Some(p0);
            t.city = Some(dest);
        }
        let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
        let fighter_cost = legatum_core::economy::production_cost(&s, p0, fighter_item);
        {
            let o = s.cities.get_mut(&outpost).unwrap();
            o.resistance = 0;
            o.occupied_from = None;
            o.disposition = CityDisposition::Occupied;
        }
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.disposition = CityDisposition::Annexed;
            if dest_pop1_completes_fighter {
                c.population = 1;
                c.producing = None;
                c.production_queue = vec![fighter_item];
                c.production_banked.push(BankedProduction {
                    item: fighter_item,
                    progress: fighter_cost - 1,
                });
            } else {
                c.population = 3;
                c.tiles_claimed = 2;
                c.grown_tiles = vec![desert, hill];
                c.producing = Some(mine);
                c.production_queue = vec![early_tank, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: settler_cost - 1,
                });
            }
        }
        let mut planes = Vec::new();
        for _ in 0..home_fighters {
            let id = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            planes.push(id);
        }

        legatum_core::resources::update_supply(&mut s, &mut Vec::new());
        legatum_core::visibility::update_explored(&mut s);
        for i in 0..s.map.len() {
            if s.map.tiles[i].is_road() {
                s.player_mut(p0).explored.set(i);
            }
        }
        check_state(&s).expect("R18 fog control state must satisfy check_state");
        (s, home, dest, outpost, planes[0])
    };

    let query_both = |state: &GameState, city: CityId, orders: &[Order]| -> (Value, Value) {
        let state_json = game_json::state_to_json(state);
        let wasm_game = legatum_wasm::Game::from_save_json(&state_json).expect("load wasm game");
        let orders_json = serde_json::to_string(orders).unwrap();
        let wasm_reply: Value = serde_json::from_str(
            &wasm_game
                .player_raze_lost_aircraft_json(p0.0, city.0, &orders_json)
                .expect("wasm raze preview"),
        )
        .unwrap();

        let root = Disk::new();
        let server = Running::start(&root);
        assert_eq!(server.load(&state_json).status(), 200);
        let (mut peer, _) = server.join(0);
        peer.send(json!({
            "type": "raze_aircraft",
            "req_id": 18,
            "city": city,
            "orders": orders,
        }));
        let reply = peer.until("raze_aircraft");
        assert_eq!(reply["req_id"], 18);
        assert!(
            reply.as_object().is_some_and(|m| m.contains_key("lost")),
            "online host RazeAircraft reply must explicitly include `lost`"
        );
        (wasm_reply, reply["lost"].clone())
    };

    // 1. Exact R18 Fog Control pair: intact Oil + pillaged Iron vs pillaged Oil + intact Iron.
    {
        let (intact_oil, _home_a, dest_a, outpost_a, plane_a) =
            build_world(false, true, false, 2, false);
        let (pillaged_oil, _home_b, dest_b, outpost_b, plane_b) =
            build_world(true, false, false, 2, false);
        assert_eq!((dest_a, outpost_a, plane_a), (dest_b, outpost_b, plane_b));

        let view_a = player_view(&intact_oil, p0);
        let view_b = player_view(&pillaged_oil, p0);
        assert!(
            view_a.diplomacy.effective_resource_transfers.is_empty(),
            "initial deliveries must be empty"
        );
        assert_eq!(
            view_a
                .diplomacy
                .spare_supply
                .get(&p1)
                .and_then(|m| m.get(&Resource::Oil))
                .copied(),
            Some(0),
            "public spare Oil must be 0"
        );
        assert_eq!(
            serde_json::to_string(&view_a).unwrap(),
            serde_json::to_string(&view_b).unwrap(),
            "intact-Oil and pillaged-Oil PlayerViews must be byte-identical"
        );

        let orders = vec![
            Order::SetCityDisposition {
                city: outpost_a,
                disposition: CityDispositionChoice::Annex,
            },
            Order::BuyItem {
                city: dest_a,
                item: spearman,
            },
            Order::Rebase {
                plane: plane_a,
                to: dest_a,
            },
        ];
        let mut with_raze = orders.clone();
        with_raze.insert(
            0,
            Order::Raze {
                city: dest_a,
                razing: true,
            },
        );
        assert!(validate_orders(&intact_oil, p0, &with_raze).is_empty());
        assert!(validate_orders(&pillaged_oil, p0, &with_raze).is_empty());

        // Confirm true turn resolution differs across the pair.
        let (after_intact, _) =
            resolve_turn(&intact_oil, &BTreeMap::from([(p0, with_raze.clone())]));
        assert!(
            after_intact.cities.contains_key(&dest_a)
                && after_intact.aircraft.iter().any(|a| a.id == plane_a),
            "intact Oil must save dest and incoming Fighter"
        );
        let (after_pillaged, _) = resolve_turn(&pillaged_oil, &BTreeMap::from([(p0, with_raze)]));
        assert!(
            !after_pillaged.cities.contains_key(&dest_a)
                && !after_pillaged.aircraft.iter().any(|a| a.id == plane_a),
            "pillaged Oil must destroy dest and incoming Fighter"
        );

        // Both local WASM and online NetHost must return null / explicit `"lost": null` in both worlds.
        let (wasm_a, host_a) = query_both(&intact_oil, dest_a, &orders);
        let (wasm_b, host_b) = query_both(&pillaged_oil, dest_b, &orders);
        assert_eq!(wasm_a, Value::Null, "intact-Oil WASM must return null");
        assert_eq!(host_a, Value::Null, "intact-Oil NetHost must return null");
        assert_eq!(wasm_b, Value::Null, "pillaged-Oil WASM must return null");
        assert_eq!(host_b, Value::Null, "pillaged-Oil NetHost must return null");
    }

    // 2. Definite controls:
    // (a) Own Oil covers demand -> exact `[]`.
    {
        let (state, _home, dest, outpost, plane) = build_world(true, false, true, 2, false);
        let orders = vec![
            Order::SetCityDisposition {
                city: outpost,
                disposition: CityDispositionChoice::Annex,
            },
            Order::BuyItem {
                city: dest,
                item: spearman,
            },
            Order::Rebase { plane, to: dest },
        ];
        let mut with_raze = orders.clone();
        with_raze.insert(
            0,
            Order::Raze {
                city: dest,
                razing: true,
            },
        );
        assert!(validate_orders(&state, p0, &with_raze).is_empty());
        let (wasm_reply, host_reply) = query_both(&state, dest, &orders);
        assert_eq!(wasm_reply, json!([]), "own-Oil control WASM");
        assert_eq!(host_reply, json!([]), "own-Oil control NetHost");
    }

    // (b) 4 Fighters at home -> impossible even at full 3-Oil delivery -> exact `[plane]`.
    {
        let (state, _home, dest, outpost, plane) = build_world(false, true, false, 4, false);
        let orders = vec![
            Order::SetCityDisposition {
                city: outpost,
                disposition: CityDispositionChoice::Annex,
            },
            Order::BuyItem {
                city: dest,
                item: spearman,
            },
            Order::Rebase { plane, to: dest },
        ];
        let mut with_raze = orders.clone();
        with_raze.insert(
            0,
            Order::Raze {
                city: dest,
                razing: true,
            },
        );
        assert!(validate_orders(&state, p0, &with_raze).is_empty());
        let (wasm_reply, host_reply) = query_both(&state, dest, &orders);
        assert_eq!(wasm_reply, json!([plane]), "definite-raze control WASM");
        assert_eq!(host_reply, json!([plane]), "definite-raze control NetHost");
    }

    // 3. Aircraft-list uncertainty control: dest is pop 1 (guaranteed razed in both worlds),
    // but a queued Fighter completes in Phase 6 only when resumed Oil delivers 3 (intact) and
    // is skipped at 2 (pillaged). Both boundaries must return `null` so the new Fighter's ID
    // cannot leak the hidden pillage.
    {
        let (intact_oil, _home_a, dest_a, outpost_a, _) = build_world(false, true, false, 2, true);
        let (pillaged_oil, _home_b, dest_b, outpost_b, _) =
            build_world(true, false, false, 2, true);
        assert_eq!((dest_a, outpost_a), (dest_b, outpost_b));
        assert_eq!(
            serde_json::to_string(&player_view(&intact_oil, p0)).unwrap(),
            serde_json::to_string(&player_view(&pillaged_oil, p0)).unwrap(),
            "pop-1 Fighter fog pair views must be byte-identical"
        );
        let orders = vec![Order::SetCityDisposition {
            city: outpost_a,
            disposition: CityDispositionChoice::Annex,
        }];
        let mut with_raze = orders.clone();
        with_raze.insert(
            0,
            Order::Raze {
                city: dest_a,
                razing: true,
            },
        );
        assert!(validate_orders(&intact_oil, p0, &with_raze).is_empty());
        assert!(validate_orders(&pillaged_oil, p0, &with_raze).is_empty());

        let (wasm_a, host_a) = query_both(&intact_oil, dest_a, &orders);
        let (wasm_b, host_b) = query_both(&pillaged_oil, dest_b, &orders);
        assert_eq!(wasm_a, Value::Null, "pop-1 Fighter intact WASM");
        assert_eq!(host_a, Value::Null, "pop-1 Fighter intact NetHost");
        assert_eq!(wasm_b, Value::Null, "pop-1 Fighter pillaged WASM");
        assert_eq!(host_b, Value::Null, "pop-1 Fighter pillaged NetHost");
    }

    let refresh_world = |s: &mut GameState| {
        legatum_core::resources::update_supply(s, &mut Vec::new());
        legatum_core::visibility::update_explored(s);
        for i in 0..s.map.len() {
            if s.map.tiles[i].is_road() {
                s.player_mut(p0).explored.set(i);
            }
        }
        check_state(s).expect("R19 world must satisfy check_state");
    };

    // 4. R19 Known delivery: post-Annex Fighter via SetProduction, SetProductionQueue, and BuyItem.
    // Change (10,9) from Iron to Oil -> P1 shows 3 spare Oil and delivers all 3. Two existing
    // Fighters + outpost Fighter leave 0 Oil for Early Tank -> banked Settler completes -> dest
    // and incoming Fighter are destroyed. Picker must block (`available: false`), both previews
    // must return `[plane]`; omitting the outpost order gives `available: true` and `[]`.
    {
        let (mut state, home, dest, outpost, plane) = build_world(false, false, false, 2, false);
        state.map.get_mut(hex(10, 9)).unwrap().resource = Some(Resource::Oil);
        refresh_world(&mut state);

        let view = player_view(&state, p0);
        assert_eq!(
            view.diplomacy
                .spare_supply
                .get(&p1)
                .and_then(|m| m.get(&Resource::Oil))
                .copied(),
            Some(3),
            "P1 must show 3 public spare Oil"
        );

        let variants: [(&str, Order); 3] = [
            (
                "SetProduction(Fighter)",
                Order::SetProduction {
                    city: outpost,
                    item: fighter_item,
                },
            ),
            (
                "SetProductionQueue([Fighter])",
                Order::SetProductionQueue {
                    city: outpost,
                    queue: vec![fighter_item],
                },
            ),
            (
                "BuyItem(Fighter)",
                Order::BuyItem {
                    city: outpost,
                    item: fighter_item,
                },
            ),
        ];
        for (label, outpost_order) in variants {
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Annex,
                },
                outpost_order.clone(),
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                validate_orders(&state, p0, &turn_orders).is_empty(),
                "R19 known delivery {label}: validate_orders failed"
            );
            let (after, _) = resolve_turn(&state, &BTreeMap::from([(p0, turn_orders.clone())]));
            assert!(
                !after.cities.contains_key(&dest) && !after.aircraft.iter().any(|a| a.id == plane),
                "R19 known delivery {label}: resolve_turn must destroy dest and incoming Fighter"
            );

            let opt = legatum_client::air::rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert!(
                !opt.available,
                "R19 known delivery {label}: picker must block fatal rebase: {opt:?}"
            );
            assert!(
                opt.blocker
                    .as_deref()
                    .is_some_and(|b| b.ends_with("is razed this turn")),
                "R19 known delivery {label}: expected definite raze blocker, got {:?}",
                opt.blocker
            );

            let (wasm_reply, host_reply) = query_both(&state, dest, &turn_orders);
            assert_eq!(wasm_reply, json!([plane]), "R19 known {label} WASM");
            assert_eq!(host_reply, json!([plane]), "R19 known {label} NetHost");
        }

        // Control: omitting the outpost Fighter order saves dest and returns `[]`.
        let safe_plan = vec![
            Order::Raze {
                city: dest,
                razing: true,
            },
            Order::SetCityDisposition {
                city: outpost,
                disposition: CityDispositionChoice::Annex,
            },
            Order::BuyItem {
                city: dest,
                item: spearman,
            },
        ];
        let mut safe_turn = safe_plan.clone();
        safe_turn.push(Order::Rebase { plane, to: dest });
        assert!(validate_orders(&state, p0, &safe_turn).is_empty());
        let (after_safe, _) = resolve_turn(&state, &BTreeMap::from([(p0, safe_turn.clone())]));
        assert!(
            after_safe.cities.contains_key(&dest)
                && after_safe.aircraft.iter().any(|a| a.id == plane)
        );
        let safe_opt = legatum_client::air::rebase_options(&view, home, &safe_plan)
            .into_iter()
            .find(|o| o.city == dest)
            .unwrap();
        assert!(
            safe_opt.available,
            "R19 known safe control must be available: {safe_opt:?}"
        );
        let (wasm_safe, host_safe) = query_both(&state, dest, &safe_turn);
        assert_eq!(wasm_safe, json!([]), "R19 known safe WASM");
        assert_eq!(host_safe, json!([]), "R19 known safe NetHost");
    }

    // 5. R19 Hidden delivery: byte-identical P0 views where P0's own 3 Oil covers 2 Fighters +
    // post-Annex outpost Fighter, leaving Early Tank dependent on hidden P1 Oil delivery.
    {
        let (mut world_a, home_a, dest_a, outpost_a, plane_a) =
            build_world(false, false, true, 2, false);
        {
            let t = world_a.map.get_mut(hex(10, 9)).unwrap();
            t.resource = None;
            t.improved = false;
        }
        refresh_world(&mut world_a);

        let (mut world_b, home_b, dest_b, outpost_b, plane_b) =
            build_world(false, false, true, 2, false);
        {
            let t = world_b.map.get_mut(hex(11, 8)).unwrap();
            t.resource = None;
            t.improved = false;
        }
        refresh_world(&mut world_b);
        assert_eq!(
            (home_a, dest_a, outpost_a, plane_a),
            (home_b, dest_b, outpost_b, plane_b)
        );

        let view_a = player_view(&world_a, p0);
        let view_b = player_view(&world_b, p0);
        assert_eq!(
            view_a
                .diplomacy
                .spare_supply
                .get(&p1)
                .and_then(|m| m.get(&Resource::Oil))
                .copied(),
            Some(0),
            "P1 public spare Oil must be 0"
        );
        assert_eq!(
            serde_json::to_string(&view_a).unwrap(),
            serde_json::to_string(&view_b).unwrap(),
            "R19 hidden delivery pair P0 views must be byte-identical"
        );

        let variants: [(&str, Order); 3] = [
            (
                "SetProduction(Fighter)",
                Order::SetProduction {
                    city: outpost_a,
                    item: fighter_item,
                },
            ),
            (
                "SetProductionQueue([Fighter])",
                Order::SetProductionQueue {
                    city: outpost_a,
                    queue: vec![fighter_item],
                },
            ),
            (
                "BuyItem(Fighter)",
                Order::BuyItem {
                    city: outpost_a,
                    item: fighter_item,
                },
            ),
        ];
        for (label, outpost_order) in variants {
            let plan_orders = vec![
                Order::Raze {
                    city: dest_a,
                    razing: true,
                },
                Order::SetCityDisposition {
                    city: outpost_a,
                    disposition: CityDispositionChoice::Annex,
                },
                outpost_order.clone(),
                Order::BuyItem {
                    city: dest_a,
                    item: spearman,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase {
                plane: plane_a,
                to: dest_a,
            });
            assert!(validate_orders(&world_a, p0, &turn_orders).is_empty());
            assert!(validate_orders(&world_b, p0, &turn_orders).is_empty());

            let (after_a, _) = resolve_turn(&world_a, &BTreeMap::from([(p0, turn_orders.clone())]));
            assert!(
                after_a.cities.contains_key(&dest_a)
                    && after_a.aircraft.iter().any(|a| a.id == plane_a),
                "R19 hidden {label} world A must survive"
            );
            let (after_b, _) = resolve_turn(&world_b, &BTreeMap::from([(p0, turn_orders.clone())]));
            assert!(
                !after_b.cities.contains_key(&dest_a)
                    && !after_b.aircraft.iter().any(|a| a.id == plane_a),
                "R19 hidden {label} world B must raze"
            );

            for (world_label, v) in [("A", &view_a), ("B", &view_b)] {
                let opt = legatum_client::air::rebase_options(v, home_a, &plan_orders)
                    .into_iter()
                    .find(|o| o.city == dest_a)
                    .unwrap();
                assert!(
                    !opt.available,
                    "R19 hidden {label} world {world_label}: picker must flag uncertainty: {opt:?}"
                );
                assert!(
                    opt.blocker
                        .as_deref()
                        .is_some_and(|b| b.contains("suspended resource lease")),
                    "R19 hidden {label} world {world_label}: expected resumed-import uncertainty, got {:?}",
                    opt.blocker
                );
            }

            let (wasm_a, host_a) = query_both(&world_a, dest_a, &turn_orders);
            let (wasm_b, host_b) = query_both(&world_b, dest_b, &turn_orders);
            assert_eq!(wasm_a, Value::Null, "R19 hidden {label} world A WASM");
            assert_eq!(host_a, Value::Null, "R19 hidden {label} world A NetHost");
            assert_eq!(wasm_b, Value::Null, "R19 hidden {label} world B WASM");
            assert_eq!(host_b, Value::Null, "R19 hidden {label} world B NetHost");
        }

        // Control: omitting the outpost build gives definite survival in both A and B.
        let safe_plan = vec![
            Order::Raze {
                city: dest_a,
                razing: true,
            },
            Order::SetCityDisposition {
                city: outpost_a,
                disposition: CityDispositionChoice::Annex,
            },
            Order::BuyItem {
                city: dest_a,
                item: spearman,
            },
        ];
        let mut safe_turn = safe_plan.clone();
        safe_turn.push(Order::Rebase {
            plane: plane_a,
            to: dest_a,
        });
        assert!(validate_orders(&world_a, p0, &safe_turn).is_empty());
        assert!(validate_orders(&world_b, p0, &safe_turn).is_empty());
        for (world_label, state, v) in [("A", &world_a, &view_a), ("B", &world_b, &view_b)] {
            let opt = legatum_client::air::rebase_options(v, home_a, &safe_plan)
                .into_iter()
                .find(|o| o.city == dest_a)
                .unwrap();
            assert!(
                opt.available,
                "R19 hidden safe control world {world_label} must be available: {opt:?}"
            );
            let (wasm_reply, host_reply) = query_both(state, dest_a, &safe_turn);
            assert_eq!(wasm_reply, json!([]), "R19 hidden safe {world_label} WASM");
            assert_eq!(
                host_reply,
                json!([]),
                "R19 hidden safe {world_label} NetHost"
            );
        }
    }

    // 6. Secondary precision control: irrelevant suspended-import dimensions (extra Iron + Niter)
    // must not push an Oil-only definite-survival forecast over the 64-state intermediate bound.
    {
        let (mut state, home, dest, outpost, plane) = build_world(true, false, false, 2, false);
        state
            .cities
            .get_mut(&dest)
            .unwrap()
            .production_banked
            .clear();
        let deals = &mut state.diplomacy.as_mut().unwrap().resource_deals;
        deals.push(ActiveResourceDeal {
            from: p1,
            to: p0,
            resource: Resource::Iron,
            amount: 3,
            turns_left: 10,
        });
        deals.push(ActiveResourceDeal {
            from: p1,
            to: p0,
            resource: Resource::Niter,
            amount: 3,
            turns_left: 10,
        });
        refresh_world(&mut state);

        let plan_orders = vec![
            Order::Raze {
                city: dest,
                razing: true,
            },
            Order::SetCityDisposition {
                city: outpost,
                disposition: CityDispositionChoice::Annex,
            },
            Order::BuyItem {
                city: dest,
                item: spearman,
            },
        ];
        let mut turn_orders = plan_orders.clone();
        turn_orders.push(Order::Rebase { plane, to: dest });
        assert!(validate_orders(&state, p0, &turn_orders).is_empty());
        let (after, _) = resolve_turn(&state, &BTreeMap::from([(p0, turn_orders.clone())]));
        assert!(
            after.cities.contains_key(&dest) && after.aircraft.iter().any(|a| a.id == plane),
            "precision control must survive"
        );

        let view = player_view(&state, p0);
        let opt = legatum_client::air::rebase_options(&view, home, &plan_orders)
            .into_iter()
            .find(|o| o.city == dest)
            .unwrap();
        assert!(
            opt.available,
            "irrelevant Iron/Niter suspended imports must not trigger spurious uncertainty: {opt:?}"
        );
        let (wasm_reply, host_reply) = query_both(&state, dest, &turn_orders);
        assert_eq!(wasm_reply, json!([]), "precision control WASM must be []");
        assert_eq!(
            host_reply,
            json!([]),
            "precision control NetHost must be []"
        );
    }
}
