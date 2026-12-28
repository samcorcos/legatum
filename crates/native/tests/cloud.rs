//! Signing in and synced games (`crates/native/src/cloud.rs`), driven as the app drives them, against a stand-in for
//! the accounts server that keeps `infra/accounts`' upload rules (`handlePutSave`).

use legatum_native::cloud::Cloud;
use legatum_native::saves::game_turns;
use legatum_native::session::ClientSession;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_PHONE: AtomicU64 = AtomicU64::new(0);

const TOKEN: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

#[derive(Clone)]
struct Stored {
    revision: u64,
    turn: u64,
    saved_at: String,
    faction: String,
    text: String,
}

/// The server: one account's saves, by campaign.
#[derive(Default)]
struct Server {
    saves: BTreeMap<String, Stored>,
    /// Games removed on another device: an upload that names a revision is refused, and one that names none clears it.
    deleted: BTreeSet<String>,
    /// How the next uploads end for the phone: no answer, with or without the server having kept them.
    lose: Vec<bool>,
}

impl Server {
    fn summary(&self, campaign: &str) -> Value {
        let s = &self.saves[campaign];
        json!({"campaignId": campaign, "revision": s.revision, "turn": s.turn, "savedAt": s.saved_at,
               "label": "Player", "faction": s.faction, "updatedAt": 1})
    }

    fn list(&self) -> String {
        let mut saves: Vec<Value> = self.saves.keys().map(|c| self.summary(c)).collect();
        saves.sort_by_key(|s| std::cmp::Reverse(s["savedAt"].to_string()));
        json!({"saves": saves}).to_string()
    }

    fn put(&mut self, request: &Value) -> (u16, String) {
        let campaign = request["path"]
            .as_str()
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap()
            .to_string();
        assert_eq!(request["headers"]["Content-Encoding"], "gzip");
        let packed = std::fs::read(request["body_file"].as_str().unwrap()).unwrap();
        let mut text = String::new();
        flate2::read::GzDecoder::new(&packed[..])
            .read_to_string(&mut text)
            .unwrap();
        let save: Value = serde_json::from_str(&text).unwrap();
        let headers = &request["headers"];
        let base = headers["X-Save-Base-Revision"]
            .as_str()
            .map(|b| b.parse::<u64>().unwrap());
        let rewind = headers["X-Save-Rewind"] == "1";
        let turn = save["turn"].as_u64().unwrap();
        let saved_at = save["savedAt"].as_str().unwrap().to_string();
        let refuse = |reason: &str, me: &Server| {
            (
                409,
                json!({"error": "no", "reason": reason, "save": me.summary(&campaign)}).to_string(),
            )
        };
        let mut revision = 1;
        if let Some(old) = self.saves.get(&campaign) {
            if old.text == text && base.is_none_or(|b| b + 1 == old.revision || b == old.revision) {
                return (200, json!({"save": self.summary(&campaign)}).to_string());
            }
            match base {
                Some(b) if b != old.revision => return refuse("conflict", self),
                Some(_) if !rewind && turn < old.turn => return refuse("stale", self),
                None if saved_at < old.saved_at || (!rewind && turn < old.turn) => {
                    return refuse("stale", self);
                }
                _ => {}
            }
            revision = old.revision + 1;
        } else if self.deleted.contains(&campaign) {
            if base.is_some() {
                let body = json!({"error": "no", "reason": "deleted"});
                return (409, body.to_string());
            }
            self.deleted.remove(&campaign);
        }
        let faction = headers["X-Save-Faction"].as_str().unwrap_or("").to_string();
        self.saves.insert(
            campaign.clone(),
            Stored {
                revision,
                turn,
                saved_at,
                faction,
                text,
            },
        );
        (200, json!({"save": self.summary(&campaign)}).to_string())
    }
}

/// One phone: its folders and its side of the accounts.
struct Phone {
    root: PathBuf,
    cloud: Cloud,
}

impl Phone {
    fn new(name: &str) -> Phone {
        let id = NEXT_PHONE.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("legatum-cloud-{name}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let cloud = Cloud::new(&root.join("Autosaves"), &root.join("Cloud"));
        Phone { root, cloud }
    }

    fn saves(&self) -> PathBuf {
        self.root.join("Autosaves")
    }

    /// The app closed and opened again.
    fn restart(&mut self, account: &str) {
        self.cloud = Cloud::new(&self.saves(), &self.root.join("Cloud"));
        self.ok(json!({"m": "session", "account": {"id": account, "email": "a@example.com"}}));
    }

    fn ask(&mut self, request: Value) -> Result<Value, String> {
        let answer: Value = serde_json::from_str(&self.cloud.call(&request.to_string())).unwrap();
        if answer["ok"] == true {
            Ok(answer["v"].clone())
        } else {
            Err(answer["e"].as_str().unwrap().into())
        }
    }

    fn ok(&mut self, request: Value) -> Value {
        self.ask(request).unwrap()
    }

    fn sign_in(&mut self, account: &str) {
        let body = json!({"token": TOKEN, "account": {"id": account, "email": "a@example.com"}});
        let v = self.ok(json!({"m": "verified", "status": 200, "body": body.to_string()}));
        assert_eq!(v["token"], TOKEN);
    }

    /// Keep the game and send what is due, as after each turn.
    fn keep(&mut self, s: &mut ClientSession, ms: i64, server: &mut Server) {
        s.autosave(&self.saves(), ms).unwrap();
        let note = serde_json::from_str(&s.cloud_note()).unwrap();
        self.ok(note);
        self.push(server);
    }

    fn push(&mut self, server: &mut Server) -> usize {
        let mut sent = 0;
        loop {
            let request = self.ok(json!({"m": "next"}));
            if request.is_null() {
                return sent;
            }
            assert_eq!(request["auth"], true);
            sent += 1;
            assert!(sent < 10, "it must come to an end");
            let (mut status, mut body) = (0, String::new());
            match server.lose.pop() {
                Some(true) => drop(server.put(&request)),
                Some(false) => {}
                None => (status, body) = server.put(&request),
            }
            let campaign = &request["campaign"];
            let v =
                self.ok(json!({"m": "sent", "campaign": campaign, "status": status, "body": body}));
            if v["stop"] == true {
                return sent;
            }
        }
    }

    fn list(&mut self, server: &Server) {
        let request = self.ok(json!({"m": "list"}));
        assert_eq!(
            (&request["path"], &request["auth"]),
            (&json!("/v1/saves"), &json!(true))
        );
        self.ok(json!({"m": "listed", "status": 200, "body": server.list()}));
    }

    /// The player opened a listed game: downloaded, then opened or not.
    fn opened(&mut self, campaign: &str, ok: bool) {
        self.ok(json!({"m": "download", "campaign": campaign}));
        self.ok(json!({"m": "downloaded", "status": 200}));
        self.ok(json!({"m": "opened", "campaign": campaign, "ok": ok}));
    }

    /// The list as it is read before every upload: refused games stay held.
    fn list_and_push(&mut self, server: &mut Server) -> usize {
        self.ok(json!({"m": "list", "keep_held": true}));
        let body = server.list();
        self.ok(json!({"m": "listed", "status": 200, "body": body}));
        self.push(server)
    }

    /// Keep the game with no connection: nothing is even tried.
    fn keep_offline(&mut self, s: &mut ClientSession, ms: i64) {
        s.autosave(&self.saves(), ms).unwrap();
        let note = serde_json::from_str(&s.cloud_note()).unwrap();
        self.ok(note);
        self.ok(json!({"m": "list", "keep_held": true}));
        self.ok(json!({"m": "listed", "status": 0, "body": ""}));
    }

    fn page(&mut self) -> Value {
        self.ok(json!({"m": "page", "now_ms": 9_000, "utc_offset_s": 0, "syncing": false}))
    }

    fn everything_written(&self) -> String {
        fn read(dir: &Path, out: &mut String) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    read(&e.path(), out);
                } else {
                    out.push_str(&String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()));
                }
            }
        }
        let mut out = String::new();
        read(&self.root, &mut out);
        out
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const UNCONFIRMED: &str =
    "We could not confirm your account was deleted. Check your connection and try again.";
const SYNC_FIRST: &str = "Sync your current game first, or you can't open it again here.";
const MAY_NOT_REOPEN: &str = "You may not be able to open your current game again here.";
const MAYBE_DELETED: &str = "You have been signed out. Your account may already be deleted.";

fn game() -> ClientSession {
    let setup = legatum_wasm::standard_setup_json("11", "Egypt", "Rome", "Player", "B").unwrap();
    let mut setup: Value = serde_json::from_str(&setup).unwrap();
    setup["players"][1]["is_human"] = json!(false);
    let mut s = ClientSession::new(&setup.to_string()).unwrap();
    s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
    s
}

fn end_turn(s: &mut ClientSession) {
    s.call(r#"{"m":"end_turn"}"#).unwrap();
}

#[test]
fn signing_in_checks_what_is_typed_and_never_writes_the_token() {
    let mut phone = Phone::new("sign-in");
    let e = |r: Result<Value, String>| r.unwrap_err();
    assert_eq!(
        e(phone.ask(json!({"m": "send_code", "email": " "}))),
        "Enter your email address."
    );
    let sent = phone.ok(json!({"m": "send_code", "email": " a@example.com "}));
    assert_eq!(sent["path"], "/v1/auth/request-code");
    assert_eq!(
        (&sent["body"], &sent["auth"]),
        (&json!(r#"{"email":"a@example.com"}"#), &json!(false))
    );
    let refused = json!({"m": "code_sent", "status": 429, "body": r#"{"error":"Too many codes sent to this email. Try again later."}"#});
    assert_eq!(
        e(phone.ask(refused)),
        "Too many codes sent to this email. Try again later."
    );
    let unreachable = "Could not reach the accounts service. Check your connection and try again.";
    assert_eq!(
        e(phone.ask(json!({"m": "code_sent", "status": 0, "body": ""}))),
        unreachable
    );
    assert_eq!(
        e(phone.ask(json!({"m": "verify", "email": "a@example.com", "code": "12"}))),
        "Enter the 6-digit code from your email."
    );
    let verify = phone.ok(json!({"m": "verify", "email": "a@example.com", "code": "123 456"}));
    assert_eq!(
        verify["body"],
        r#"{"code":"123456","email":"a@example.com"}"#
    );
    let expired = json!({"m": "verified", "status": 401, "body": r#"{"error":"That code has expired. Request a new code."}"#});
    assert_eq!(
        e(phone.ask(expired)),
        "That code has expired. Send a new code."
    );
    // A reply that is not a session signs nobody in.
    let bad = json!({"m": "verified", "status": 200, "body": r#"{"token":"x","account":{"id":"1","email":"a@example.com"}}"#});
    assert_eq!(
        e(phone.ask(bad)),
        "Unexpected reply from the accounts service."
    );
    assert_eq!(phone.page()["email"], Value::Null);
    assert!(phone.ask(json!({"m": "list"})).is_err());

    phone.sign_in("acc-1");
    assert_eq!(phone.page()["email"], "a@example.com");
    let (mut server, mut s) = (Server::default(), game());
    phone.keep(&mut s, 1_000, &mut server);
    let written = phone.everything_written();
    assert!(written.contains("acc-1"));
    assert!(!written.contains(TOKEN) && !written.contains("a@example.com"));

    // Signing out names the server's own sign-out and forgets the account; the games stay.
    let out = phone.ok(json!({"m": "sign_out"}));
    assert_eq!(
        (&out["path"], &out["auth"]),
        (&json!("/v1/auth/sign-out"), &json!(true))
    );
    let page = phone.page();
    assert_eq!((&page["email"], &page["games"]), (&Value::Null, &json!([])));
    assert_eq!(phone.push(&mut server), 0);
}

#[test]
fn each_turn_goes_up_and_going_back_replaces_the_later_turn() {
    let (mut phone, mut server) = (Phone::new("turns"), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    let campaign = s.campaign().to_string();
    phone.keep(&mut s, 1_000, &mut server);
    for ms in [2_000, 3_000] {
        end_turn(&mut s);
        phone.keep(&mut s, ms, &mut server);
    }
    let stored = &server.saves[&campaign];
    assert_eq!(
        (stored.turn, stored.revision, stored.faction.as_str()),
        (3, 3, "Egypt")
    );
    assert_eq!(stored.text, s.save(3_000).unwrap());
    assert_eq!(phone.push(&mut server), 0, "nothing is sent twice");
    let page = phone.page();
    assert_eq!(
        (&page["status"], &page["local"]),
        (&json!("Synced"), &json!([]))
    );
    assert_eq!(page["games"][0]["name"], "Egypt");

    // Back to turn 1, with the first try lost on the way: the server still takes the earlier turn.
    let mut back = s.load_earlier(&phone.saves(), 1, 4_000).unwrap();
    server.lose = vec![false];
    phone.keep(&mut back, 4_000, &mut server);
    assert_eq!(
        (server.saves[&campaign].turn, phone.page()["status"].clone()),
        (3, json!("Offline"))
    );
    phone.restart("acc-1");
    phone.push(&mut server);
    assert_eq!(
        (
            server.saves[&campaign].turn,
            server.saves[&campaign].revision
        ),
        (1, 4)
    );
    assert_eq!(phone.page()["status"], "Synced");
}

/// The server kept a turn but its answer was lost, twice, with turns played in between and the app closed: the
/// phone's own turns are never mistaken for another device's.
#[test]
fn a_lost_answer_is_not_a_conflict() {
    let (mut phone, mut server) = (Phone::new("lost"), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    server.lose = vec![true];
    phone.keep(&mut s, 1_000, &mut server);
    end_turn(&mut s);
    server.lose = vec![true];
    phone.keep(&mut s, 2_000, &mut server);
    phone.restart("acc-1");
    end_turn(&mut s);
    // Turn 1 is confirmed, then turn 3 is sent and its answer lost.
    server.lose = vec![true];
    phone.keep(&mut s, 3_000, &mut server);
    phone.restart("acc-1");
    phone.push(&mut server);
    phone.push(&mut server);
    let stored = &server.saves[s.campaign()];
    assert_eq!(
        (stored.turn, stored.text.as_str()),
        (3, s.save(3_000).unwrap().as_str())
    );
    assert_eq!(phone.page()["status"], "Synced");
}

#[test]
fn a_game_goes_only_to_its_own_account_and_only_when_asked() {
    let (mut phone, mut server) = (Phone::new("owners"), Server::default());
    // Started signed out: signing in does not take it.
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    phone.sign_in("acc-1");
    phone.list(&server);
    end_turn(&mut s);
    phone.keep(&mut s, 2_000, &mut server);
    assert!(server.saves.is_empty());
    let page = phone.page();
    assert_eq!(
        page["local"],
        json!([{"campaign": s.campaign(), "turn": 2, "name": "Egypt"}])
    );
    assert_eq!(page["status"], "1 game not synced");
    assert_eq!(page["settings"], "1 game not synced");
    // The player's Sync sends it.
    let campaign = phone.ok(json!({"m": "sync_local"}))["campaign"].clone();
    let synced = json!({"m": "local_synced", "campaign": campaign});
    assert_eq!(
        phone.ask(synced.clone()).unwrap_err(),
        "Could not sync this game right now. Try again in a moment."
    );
    phone.push(&mut server);
    phone.ok(synced);
    assert_eq!(server.saves[s.campaign()].turn, 2);
    assert_eq!(phone.page()["local"], json!([]));
    assert!(phone.ask(json!({"m": "sync_local"})).is_err());

    // Another account on the same phone never gets it, nor is it offered.
    let mut theirs = Server::default();
    phone.sign_in("acc-2");
    phone.list(&theirs);
    end_turn(&mut s);
    phone.keep(&mut s, 3_000, &mut theirs);
    assert!(theirs.saves.is_empty());
    assert_eq!(phone.page()["local"], json!([]));
    // Back on the first account, its first list sends the turns played meanwhile.
    phone.sign_in("acc-1");
    phone.list(&server);
    phone.push(&mut server);
    assert_eq!(server.saves[s.campaign()].turn, 3);

    // A game removed from the account stays on the phone and is not synced again unasked.
    let request = phone.ok(json!({"m": "remove", "campaign": s.campaign()}));
    assert_eq!(request["method"], "DELETE");
    server.saves.clear();
    phone.ok(json!({"m": "removed", "campaign": s.campaign(), "status": 200}));
    end_turn(&mut s);
    phone.keep(&mut s, 4_000, &mut server);
    assert!(server.saves.is_empty());
    assert_eq!(phone.page()["local"][0]["turn"], 4);
}

/// Going back to an earlier turn while signed out, or signed in to another account, still counts once signed in again:
/// the server's later turn is replaced, and never taken for this phone's progress.
#[test]
fn going_back_while_signed_out_replaces_the_later_turn() {
    for other in [false, true] {
        let (mut phone, mut server) = (Phone::new("back-signed-out"), Server::default());
        phone.sign_in("acc-1");
        let mut s = game();
        phone.keep(&mut s, 1_000, &mut server);
        for ms in [2_000, 3_000, 4_000, 5_000] {
            end_turn(&mut s);
            phone.keep(&mut s, ms, &mut server);
        }
        phone.ok(json!({"m": "sign_out"}));
        let mut theirs = Server::default();
        if other {
            phone.sign_in("acc-2");
        }
        let mut back = s.load_earlier(&phone.saves(), 3, 6_000).unwrap();
        phone.keep(&mut back, 6_000, &mut theirs);
        end_turn(&mut back);
        phone.keep(&mut back, 7_000, &mut theirs);
        assert!(theirs.saves.is_empty());

        phone.sign_in("acc-1");
        phone.list(&server);
        assert_eq!(phone.page()["offer"], Value::Null);
        phone.push(&mut server);
        let stored = &server.saves[s.campaign()];
        assert_eq!(
            (stored.turn, stored.text.as_str()),
            (4, back.save(7_000).unwrap().as_str())
        );
        let page = phone.page();
        assert_eq!(
            (&page["status"], &page["offer"]),
            (&json!("Synced"), &Value::Null)
        );
    }
}

/// The first upload's answer is lost and another phone plays further from it: what this phone played meanwhile is
/// refused, stays marked unsent, and Continue does not offer the other line over it.
#[test]
fn a_refused_turn_is_never_called_synced() {
    let mut server = Server::default();
    let (mut one, mut two) = (Phone::new("refused-one"), Phone::new("refused-two"));
    one.sign_in("acc-1");
    let mut s = game();
    server.lose = vec![true];
    one.keep(&mut s, 1_000, &mut server);
    let campaign = s.campaign().to_string();
    two.sign_in("acc-1");
    two.list(&server);
    let mut t = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    two.opened(&campaign, true);
    for ms in [2_000, 9_000] {
        end_turn(&mut t);
        two.keep(&mut t, ms, &mut server);
    }
    end_turn(&mut s);
    one.keep(&mut s, 3_000, &mut server);
    one.list(&server);
    assert_eq!(server.saves[&campaign].turn, 3);
    let page = one.page();
    let not_synced = json!("1 game not synced");
    assert_eq!(
        (&page["status"], &page["settings"]),
        (&not_synced, &not_synced)
    );
    assert_eq!(page["offer"], Value::Null);
    // Another game that cannot be sent now does not hide it, nor is it counted as refused. The list has already shown
    // the conflict, so the refused one is not even sent.
    assert_eq!(one.push(&mut server), 0);
    let mut other = game();
    server.lose = vec![false];
    one.keep(&mut other, 4_000, &mut server);
    assert_eq!(one.page()["status"], "1 game not synced");
}

/// A second phone opens the game, plays on, and the first phone, which also played on, is told rather than overwritten.
#[test]
fn a_synced_game_opens_on_another_phone_and_two_lines_of_play_never_overwrite() {
    let mut server = Server::default();
    let (mut one, mut two) = (Phone::new("one"), Phone::new("two"));
    one.sign_in("acc-1");
    let mut s = game();
    one.keep(&mut s, 1_000, &mut server);
    let campaign = s.campaign().to_string();

    two.sign_in("acc-1");
    two.list(&server);
    let page = two.page();
    assert_eq!(
        page["offer"],
        json!({"campaign": campaign, "name": "Egypt", "turn": 1})
    );
    assert_eq!(page["games"][0]["detail"], "4000 BC · Today");
    assert_eq!(page["games"][0]["forecast"], Value::Null);
    let request = two.ok(json!({"m": "download", "campaign": campaign}));
    assert_eq!(request["path"], format!("/v1/saves/{campaign}"));
    assert_eq!(request["max_bytes"], 16 << 20);
    let failed = two.ask(json!({"m": "downloaded", "status": 0}));
    assert!(
        failed
            .unwrap_err()
            .starts_with("Could not download your synced game.")
    );
    two.ok(json!({"m": "downloaded", "status": 200}));
    let mut t = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    assert_eq!(t.campaign(), campaign);
    two.opened(&campaign, true);
    two.keep(&mut t, 2_000, &mut server);
    end_turn(&mut t);
    two.keep(&mut t, 3_000, &mut server);
    assert_eq!(
        (
            server.saves[&campaign].turn,
            server.saves[&campaign].revision
        ),
        (2, 3)
    );
    assert_eq!(two.page()["offer"], Value::Null);

    // Phone one is behind and has nothing unsent: Continue offers the newer turn.
    one.list(&server);
    assert_eq!(one.page()["offer"]["turn"], 2);
    // It plays on instead: its line is refused, stays marked unsent, and the server keeps phone two's.
    for ms in [4_000, 5_000] {
        end_turn(&mut s);
        one.keep(&mut s, ms, &mut server);
    }
    assert_eq!(server.saves[&campaign].text, t.save(3_000).unwrap());
    one.list(&server);
    let page = one.page();
    assert_eq!(
        (&page["status"], &page["offer"]),
        (&json!("1 game not synced"), &Value::Null)
    );
    assert_eq!(
        page["games"][0]["forecast"],
        "Turn 2 is played again. What you did in it is lost."
    );
    // Orders given in the turn left are lost as well.
    let unit = s.call(r#"{"m":"next_unit"}"#).unwrap().units_needing_orders[0];
    s.call(&json!({"m": "skip", "unit": unit, "on": true}).to_string())
        .unwrap();
    s.autosave(&one.saves(), 5_500).unwrap();
    assert_eq!(
        one.page()["games"][0]["forecast"],
        "Turn 2 is played again. What you did in it, and your orders this turn, are lost."
    );
    // Opening the synced copy settles it.
    let mut u = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    one.opened(&campaign, true);
    one.keep(&mut u, 6_000, &mut server);
    assert_eq!(
        (
            server.saves[&campaign].revision,
            one.page()["status"].clone()
        ),
        (4, json!("Synced"))
    );
}

#[test]
fn a_downloaded_save_is_checked_like_a_chosen_file() {
    let (mut phone, mut server) = (Phone::new("untrusted"), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    let text = s.save(1_000).unwrap();
    let open = |text: &str, id: &str| ClientSession::open_synced(text, id).err();
    let unreadable = Some(
        "Your synced game could not be read. Try the device you last played it on.".to_string(),
    );
    assert_eq!(open("<html>", "a"), unreadable);
    assert_eq!(open(&text, "../../a"), unreadable);
    let changed = |edit: &dyn Fn(&mut Value, &mut Value)| {
        let mut save: Value = serde_json::from_str(&text).unwrap();
        let mut game: Value = serde_json::from_str(save["game"].as_str().unwrap()).unwrap();
        edit(&mut save, &mut game);
        save["game"] = json!(game.to_string());
        save.to_string()
    };
    let two = changed(&|_, g| g["players"][1]["is_human"] = json!(true));
    assert!(
        open(&two, "a")
            .unwrap()
            .starts_with("This game has other players.")
    );
    let older = changed(&|_, g| g["save_version"] = json!(1));
    assert_eq!(
        open(&older, "a").unwrap(),
        "This game was saved by an earlier Playtest with older rules and can't continue."
    );
    let newer = changed(&|s, _| s["version"] = json!(2));
    assert!(open(&newer, "a").unwrap().contains("different version"));

    // A game that did not open is not offered again; one with other players never is.
    phone.keep(&mut s, 1_000, &mut server);
    let mut fresh = Phone::new("untrusted-2");
    fresh.sign_in("acc-1");
    fresh.list(&server);
    fresh.opened(s.campaign(), false);
    assert_eq!(fresh.page()["offer"], Value::Null);
    server.saves.get_mut(s.campaign()).unwrap().faction = "Rome & Egypt".into();
    server.saves.get_mut(s.campaign()).unwrap().revision = 9;
    fresh.list(&server);
    let page = fresh.page();
    assert_eq!(page["offer"], Value::Null);
    // It is hosted online instead (Account's Host): the downloaded file is chosen on Multiplayer.
    assert_eq!(page["games"][0]["host"], json!(true));
    // Only a listed game is ever asked for.
    assert!(
        fresh
            .ask(json!({"m": "download", "campaign": "../account"}))
            .is_err()
    );
    assert!(
        fresh
            .ask(json!({"m": "remove", "campaign": "../account"}))
            .is_err()
    );
}

#[test]
fn an_ended_session_signs_out_and_a_deleted_account_leaves_no_trace() {
    let (mut phone, mut server) = (Phone::new("ended"), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    end_turn(&mut s);
    s.autosave(&phone.saves(), 2_000).unwrap();
    let note = serde_json::from_str(&s.cloud_note()).unwrap();
    phone.ok(note);
    let request = phone.ok(json!({"m": "next"}));
    let over =
        phone.ok(json!({"m": "sent", "campaign": request["campaign"], "status": 401, "body": ""}));
    assert_eq!(over["signed_out"], true);
    assert_eq!(phone.page()["email"], Value::Null);
    // Signing in again sends the turn that was refused.
    phone.sign_in("acc-1");
    phone.push(&mut server);
    assert_eq!(server.saves[s.campaign()].turn, 2);

    phone.ok(json!({"m": "delete_account"}));
    let refused = phone.ask(json!({"m": "account_deleted", "status": 500, "body": ""}));
    assert_eq!(refused.unwrap_err(), UNCONFIRMED);
    let gone = phone.ok(json!({"m": "account_deleted", "status": 200, "body": ""}));
    assert_eq!(gone["signed_out"], true);
    assert!(!phone.everything_written().contains("acc-1"));
    assert!(s.autosave(&phone.saves(), 3_000).is_ok(), "the games stay");
}

/// One game synced, one turn of it unsent, and the state file made impossible to write.
fn phone_that_cannot_write(name: &str) -> (Phone, String) {
    let (mut phone, mut server) = (Phone::new(name), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    server.lose = vec![false];
    end_turn(&mut s);
    phone.keep(&mut s, 2_000, &mut server);
    let state = phone.root.join("Cloud/sync.json");
    std::fs::remove_file(&state).unwrap();
    std::fs::create_dir_all(state.join("in the way")).unwrap();
    (phone, s.campaign().into())
}

#[test]
fn what_the_server_has_done_stands_when_the_phone_cannot_write() {
    let (mut phone, campaign) = phone_that_cannot_write("no-write-delete");
    let sending = phone.root.join(format!("Cloud/{campaign}.sending"));
    assert!(sending.is_file());
    let gone = phone.ok(json!({"m": "account_deleted", "status": 200, "body": ""}));
    assert_eq!(gone, json!({"signed_out": true}));
    assert!(!sending.exists());
    assert_eq!(phone.page()["email"], Value::Null);

    let (mut phone, campaign) = phone_that_cannot_write("no-write-remove");
    phone.ok(json!({"m": "removed", "campaign": campaign, "status": 200}));
    assert_eq!(phone.page()["games"], json!([]));
}

/// One game synced to turn 5, then gone back to turn 3 with that not sent.
fn gone_back_unsent(name: &str) -> (Phone, Server, ClientSession) {
    let (mut phone, mut server) = (Phone::new(name), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    for ms in [2_000, 3_000, 4_000, 5_000] {
        end_turn(&mut s);
        phone.keep(&mut s, ms, &mut server);
    }
    let mut back = s.load_earlier(&phone.saves(), 3, 6_000).unwrap();
    server.lose = vec![false];
    phone.keep(&mut back, 6_000, &mut server);
    (phone, server, back)
}

/// Delete account finds the session over, or its answer was lost and the next one says so: the phone cannot know that
/// the account is gone, so what it has not sent survives, and goes up if the player signs in to it again.
#[test]
fn unsent_progress_survives_a_delete_that_found_the_session_over() {
    let ask = |phone: &mut Phone, m: &str, status: u16| {
        phone.ask(json!({"m": m, "status": status, "body": ""}))
    };
    for lost in [None, Some(0), Some(500)] {
        for closed in [false, true] {
            for next in ["account_deleted", "listed"] {
                let (mut phone, mut server, mut back) = gone_back_unsent("delete-over");
                if let Some(status) = lost {
                    assert_eq!(
                        ask(&mut phone, "account_deleted", status).unwrap_err(),
                        UNCONFIRMED
                    );
                }
                if closed {
                    phone.restart("acc-1");
                }
                let over = ask(&mut phone, next, 401).unwrap();
                assert_eq!(over["signed_out"], true);
                let says = match (lost, next) {
                    (Some(_), _) => MAYBE_DELETED,
                    (None, "listed") => "You were signed out. Sign in again.",
                    _ => "You were signed out. Sign in again to delete your account.",
                };
                assert_eq!(over["error"], says);
                assert_eq!(phone.page()["email"], Value::Null);

                phone.sign_in("acc-1");
                phone.list(&server);
                assert_eq!(phone.page()["offer"], Value::Null);
                phone.push(&mut server);
                let stored = &server.saves[back.campaign()];
                assert_eq!(
                    (stored.turn, stored.text.as_str()),
                    (3, back.save(6_000).unwrap().as_str())
                );
                // The account is there after all: a session that ends later is only that.
                let over = ask(&mut phone, "listed", 401).unwrap();
                assert_eq!(over["error"], "You were signed out. Sign in again.");
            }
        }
    }
}

/// The same address signs in to a new account: the old one is gone, and its games here can be synced to the new one.
#[test]
fn a_new_account_for_the_same_address_shows_the_old_one_is_gone() {
    let (mut phone, _, back) = gone_back_unsent("new-account");
    let lost = json!({"m": "account_deleted", "status": 0, "body": ""});
    assert!(phone.ask(lost).is_err());
    phone.ok(json!({"m": "listed", "status": 401, "body": ""}));
    phone.sign_in("acc-2");
    let file = format!("Cloud/{}.sending", back.campaign());
    assert!(!phone.root.join(file).exists());
    assert!(!phone.everything_written().contains("acc-1"));
    assert_eq!(phone.page()["local"][0]["turn"], 3);
}

/// What an earlier delete left unknown is settled by an answer to this account's session, and by nothing else.
#[test]
fn a_delete_is_doubted_only_while_nothing_has_settled_it() {
    let over = |phone: &mut Phone| {
        phone.ok(json!({"m": "listed", "status": 401, "body": ""}))["error"].clone()
    };
    let lost = |name: &str| {
        let mut phone = Phone::new(name);
        phone.sign_in("acc-1");
        assert!(
            phone
                .ask(json!({"m": "account_deleted", "status": 0, "body": ""}))
                .is_err()
        );
        phone
    };
    let expired = "You were signed out. Sign in again.";
    for (settles, answer) in [
        (
            true,
            json!({"m": "listed", "status": 200, "body": r#"{"saves":[]}"#}),
        ),
        (
            true,
            json!({"m": "removed", "status": 404, "campaign": "a"}),
        ),
        (true, json!({"m": "downloaded", "status": 200})),
        (
            true,
            json!({"m": "sent", "status": 409, "campaign": "a", "body": ""}),
        ),
        (false, json!({"m": "downloaded", "status": 0})),
        (false, json!({"m": "listed", "status": 503, "body": ""})),
    ] {
        let mut phone = lost("settled");
        let _ = phone.ask(answer.clone());
        let says = if settles { expired } else { MAYBE_DELETED };
        assert_eq!(over(&mut phone), says, "{answer}");
    }

    // Another account's session says nothing about it.
    let mut phone = lost("other-account");
    phone.ok(json!({"m": "sign_out"}));
    phone.ok(json!({"m": "session", "account": {"id": "acc-2", "email": "b@example.com"}}));
    phone.list(&Server::default());
    phone.restart("acc-1");
    assert_eq!(over(&mut phone), MAYBE_DELETED);

    // A delete that never left the phone cannot have worked.
    let mut phone = Phone::new("never-left");
    phone.sign_in("acc-1");
    let offline =
        phone.ask(json!({"m": "account_deleted", "status": 0, "body": "", "never_left": true}));
    assert_eq!(
        offline.unwrap_err(),
        "Could not reach the accounts service. Check your connection and try again."
    );
    assert_eq!(over(&mut phone), expired);
}

/// Continue never opens a synced copy over turns only this phone has, whichever game was played last.
#[test]
fn continue_never_drops_turns_only_this_phone_has() {
    let mut server = Server::default();
    let (mut one, mut two) = (Phone::new("only-one"), Phone::new("only-two"));
    one.sign_in("acc-1");
    let mut x = game();
    one.keep(&mut x, 1_000, &mut server);
    let campaign = x.campaign().to_string();
    two.sign_in("acc-1");
    two.list(&server);
    let mut t = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    two.opened(&campaign, true);
    end_turn(&mut t);
    two.keep(&mut t, 2_000, &mut server);
    // This phone's X goes on to turn 4, refused; then Y is played.
    for ms in [3_000, 4_000, 5_000] {
        end_turn(&mut x);
        one.keep(&mut x, ms, &mut server);
    }
    let setup = legatum_wasm::standard_setup_json("12", "Rome", "Egypt", "Player", "B").unwrap();
    let mut setup: Value = serde_json::from_str(&setup).unwrap();
    setup["players"][1]["is_human"] = json!(false);
    let mut y = ClientSession::new(&setup.to_string()).unwrap();
    one.keep(&mut y, 6_000, &mut server);
    assert_eq!(server.saves[y.campaign()].turn, 1);
    // The other phone plays X on, later than all of that.
    end_turn(&mut t);
    two.keep(&mut t, 9_000, &mut server);
    one.list(&server);
    assert_eq!(server.saves[&campaign].turn, 3);
    assert_eq!(one.page()["offer"], Value::Null);
    // The next newest synced game, which costs nothing here, is offered in its place.
    let mut z = game();
    end_turn(&mut z);
    two.keep(&mut z, 8_000, &mut server);
    assert!(server.saves.contains_key(z.campaign()));
    one.list(&server);
    assert_eq!(one.page()["offer"]["campaign"], z.campaign());

    // Turns of a game this phone cannot place against the server's: the same.
    let mut three = Phone::new("only-three");
    let mut mine = ClientSession::open_synced(&t.save(9_000).unwrap(), &campaign).unwrap();
    three.keep(&mut mine, 1_500, &mut Server::default());
    three.sign_in("acc-1");
    three.list(&server);
    assert_eq!(three.page()["offer"], Value::Null);
}

/// A game removed on another device stays removed: playing on here does not send it up again, unless the player syncs it.
#[test]
fn a_game_removed_on_another_device_does_not_come_back() {
    let (mut phone, mut server) = (Phone::new("removed-elsewhere"), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    let campaign = s.campaign().to_string();
    // Unsent progress of it, one try of it unanswered.
    server.lose = vec![false];
    end_turn(&mut s);
    phone.keep(&mut s, 2_000, &mut server);
    // A full list may only have pushed it out: nothing is given up.
    let row = |i: usize| {
        json!({"campaignId": format!("other-{i}"), "revision": 1, "turn": 1,
               "savedAt": "2026-12-01T00:00:00.000Z", "label": "P", "updatedAt": 1})
    };
    let full: Vec<Value> = (0..10).map(row).collect();
    phone.ok(json!({"m": "list", "keep_held": true}));
    let body = json!({"saves": full}).to_string();
    phone.ok(json!({"m": "listed", "status": 200, "body": body}));
    assert_eq!(phone.page()["status"], "1 game not synced");

    server.saves.clear();
    phone.list(&server);
    assert_eq!(phone.push(&mut server), 0);
    let mut back = s.load_earlier(&phone.saves(), 1, 3_000).unwrap();
    end_turn(&mut back);
    phone.keep(&mut back, 4_000, &mut server);
    assert!(server.saves.is_empty());
    // The player sees that it is only on this phone, and can sync it again.
    let page = phone.page();
    assert_eq!(page["local"][0]["turn"], 2);
    assert_eq!(page["status"], "1 game not synced");
    assert!(
        !phone
            .root
            .join(format!("Cloud/{campaign}.sending"))
            .exists()
    );
    phone.ok(json!({"m": "sync_local"}));
    phone.push(&mut server);
    assert_eq!(server.saves[&campaign].turn, 2);

    // One whose first upload has no answer yet is not listed either, and is not taken for a removed one.
    let mut other = game();
    server.lose = vec![false];
    phone.keep(&mut other, 5_000, &mut server);
    phone.list(&server);
    assert_eq!(phone.push(&mut server), 1);
    assert!(server.saves.contains_key(other.campaign()));
}

/// The account is at its limit of games, so the list cannot show that one was removed: the server's refusal does.
#[test]
fn a_game_the_server_says_was_removed_stops_syncing_until_asked() {
    let (mut phone, mut server) = (Phone::new("refused-as-removed"), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    let campaign = s.campaign().to_string();
    // Removed after this phone read its list.
    server.saves.clear();
    server.deleted.insert(campaign.clone());
    end_turn(&mut s);
    phone.keep(&mut s, 2_000, &mut server);
    assert!(server.saves.is_empty());
    let page = phone.page();
    assert_eq!(page["games"].as_array().unwrap().len(), 0);
    assert_eq!(page["local"][0]["turn"], 2);
    assert_eq!(page["status"], "1 game not synced");
    // Neither the next turn nor opening the app again sends it.
    end_turn(&mut s);
    phone.keep(&mut s, 3_000, &mut server);
    phone.restart("acc-1");
    assert_eq!(phone.push(&mut server), 0);
    // The player's Sync does, as a new game.
    phone.ok(json!({"m": "sync_local"}));
    phone.push(&mut server);
    assert_eq!(server.saves[&campaign].turn, 3);
    assert_eq!(phone.page()["status"], "Synced");
}

/// A list that could not be read says nothing about what was removed: the turn stays unsent and goes up after the next.
#[test]
fn a_list_that_fails_removes_nothing() {
    let (mut phone, mut server) = (Phone::new("list-fails"), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    end_turn(&mut s);
    s.autosave(&phone.saves(), 2_000).unwrap();
    let note = serde_json::from_str(&s.cloud_note()).unwrap();
    phone.ok(note);
    for (status, body, says) in [
        (0, "", "Offline"),
        (503, r#"{"saves":[]}"#, "1 game not synced"),
        (429, "", "1 game not synced"),
        (200, "<html>", "1 game not synced"),
        (200, "{}", "1 game not synced"),
    ] {
        phone.ok(json!({"m": "list", "keep_held": true}));
        let v = phone.ok(json!({"m": "listed", "status": status, "body": body}));
        assert_eq!(v["stop"], true, "nothing is sent after it");
        let page = phone.page();
        assert_eq!(
            (&page["status"], &page["local"], &page["listed"]),
            (&json!(says), &json!([]), &json!(false)),
            "a list that did not load is not an empty one"
        );
        phone.list(&server);
        assert_eq!(phone.page()["listed"], true);
    }
    assert_eq!(phone.push(&mut server), 1);
    assert_eq!(server.saves[s.campaign()].turn, 2);
    assert_eq!(phone.page()["status"], "Synced");

    // With nothing unsent, and an upload the server is too busy for.
    phone.ok(json!({"m": "listed", "status": 503, "body": ""}));
    let page = phone.page();
    assert_eq!(
        (&page["status"], &page["settings"]),
        (&json!("Could not refresh"), &json!("Could not refresh"))
    );
    phone.list(&server);
    end_turn(&mut s);
    phone.keep_offline(&mut s, 3_000);
    assert_eq!(phone.page()["status"], "Offline");
    let request = phone.ok(json!({"m": "next"}));
    let busy = json!({"m": "sent", "campaign": request["campaign"], "status": 429, "body": ""});
    assert_eq!(phone.ok(busy)["stop"], true);
    assert_eq!(phone.page()["status"], "1 game not synced");
}

/// The server refused this phone's turns; the player removes the synced copy and presses Sync: it goes at once.
#[test]
fn sync_goes_at_once_after_removing_the_copy_that_was_in_the_way() {
    let mut server = Server::default();
    let (mut one, mut two) = (Phone::new("in-the-way-1"), Phone::new("in-the-way-2"));
    one.sign_in("acc-1");
    let mut s = game();
    one.keep(&mut s, 1_000, &mut server);
    let campaign = s.campaign().to_string();
    two.sign_in("acc-1");
    two.list(&server);
    let mut t = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    two.opened(&campaign, true);
    end_turn(&mut t);
    two.keep(&mut t, 2_000, &mut server);
    end_turn(&mut s);
    one.keep(&mut s, 3_000, &mut server);
    assert_eq!(one.page()["status"], "1 game not synced");
    server.saves.remove(&campaign);
    one.ok(json!({"m": "removed", "campaign": campaign, "status": 200}));
    one.ok(json!({"m": "sync_local"}));
    assert_eq!(one.list_and_push(&mut server), 1);
    one.ok(json!({"m": "local_synced", "campaign": campaign}));
    assert_eq!(server.saves[&campaign].text, s.save(3_000).unwrap());
}

/// A list read while a downloaded game is opening names a later turn from another phone: this phone goes on from what
/// it downloaded, so its next turn is refused and never replaces that one.
#[test]
fn an_opened_game_goes_on_from_the_revision_downloaded() {
    let mut server = Server::default();
    let (mut one, mut two) = (Phone::new("later-1"), Phone::new("later-2"));
    one.sign_in("acc-1");
    let mut s = game();
    one.keep(&mut s, 1_000, &mut server);
    let campaign = s.campaign().to_string();
    two.sign_in("acc-1");
    two.list(&server);
    two.ok(json!({"m": "download", "campaign": campaign}));
    let mut t = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    end_turn(&mut s);
    one.keep(&mut s, 2_000, &mut server);
    two.list(&server);
    two.ok(json!({"m": "opened", "campaign": campaign, "ok": true}));
    for ms in [3_000, 4_000] {
        end_turn(&mut t);
        two.keep(&mut t, ms, &mut server);
    }
    assert_eq!(server.saves[&campaign].text, s.save(2_000).unwrap());
    assert_eq!(two.page()["status"], "1 game not synced");
}

/// The autosaves keep two games. A third game, new or opened from the synced list, does not lose the turns the first
/// has not sent: with no connection, or refused by the server.
#[test]
fn a_third_game_does_not_lose_unsent_turns() {
    for from_the_list in [false, true] {
        let mut server = Server::default();
        let (mut one, mut two) = (Phone::new("third-1"), Phone::new("third-2"));
        two.sign_in("acc-1");
        let mut z = game();
        two.keep(&mut z, 500, &mut server);
        one.sign_in("acc-1");
        let mut x = game();
        one.keep(&mut x, 1_000, &mut server);
        end_turn(&mut x);
        one.keep_offline(&mut x, 2_000);
        let mut y = game();
        one.keep_offline(&mut y, 3_000);
        let mut third = if from_the_list {
            one.list(&server);
            let id = z.campaign();
            one.opened(id, true);
            ClientSession::open_synced(&server.saves[id].text, id).unwrap()
        } else {
            game()
        };
        one.keep_offline(&mut third, 4_000);
        assert_eq!(game_turns(&one.saves(), x.campaign()).len(), 1);
        one.restart("acc-1");
        assert_eq!(one.page()["status"], "3 games not synced");
        assert_eq!(one.list_and_push(&mut server), 3);
        assert_eq!(server.saves[x.campaign()].text, x.save(2_000).unwrap());
        assert_eq!(server.saves[y.campaign()].turn, 1);
        assert_eq!(one.page()["status"], "Synced");
        // Synced, it is dropped like any other.
        one.keep_offline(&mut game(), 5_000);
        assert!(game_turns(&one.saves(), x.campaign()).is_empty());
    }

    // Refused: still there to be seen, and tried again after each list.
    let (mut phone, mut server) = (Phone::new("third-refused"), Server::default());
    phone.sign_in("acc-1");
    let mut x = game();
    phone.keep(&mut x, 1_000, &mut server);
    server.saves.get_mut(x.campaign()).unwrap().revision = 7;
    end_turn(&mut x);
    phone.keep(&mut x, 2_000, &mut server);
    for ms in [3_000, 4_000] {
        phone.keep(&mut game(), ms, &mut server);
    }
    phone.list(&server);
    phone.push(&mut server);
    assert_eq!(phone.page()["status"], "1 game not synced");
    assert_eq!(server.saves[x.campaign()].turn, 1);
}

/// The classic screens' autosaves (`legatum_saves_keep`) do not drop them either.
#[test]
fn a_classic_game_does_not_drop_unsent_turns() {
    let (mut phone, mut server) = (Phone::new("classic"), Server::default());
    phone.sign_in("acc-1");
    let mut x = game();
    phone.keep(&mut x, 1_000, &mut server);
    end_turn(&mut x);
    phone.keep_offline(&mut x, 2_000);
    let dir = std::ffi::CString::new(phone.saves().to_str().unwrap()).unwrap();
    for (id, ms) in [("web-1", 3_000), ("web-2", 4_000), ("web-3", 5_000)] {
        let text = game().save(ms).unwrap();
        let meta = json!({"campaign": id, "turn": 1, "label": "Player",
                          "savedAt": legatum_client::envelope::iso_timestamp(ms)});
        let meta = std::ffi::CString::new(meta.to_string()).unwrap();
        // SAFETY: valid strings, and the text's own length.
        let kept = unsafe {
            let (dir, meta) = (dir.as_ptr(), meta.as_ptr());
            legatum_native::session::legatum_saves_keep(dir, meta, text.as_ptr(), text.len())
        };
        assert_eq!(kept, 1);
    }
    assert!(game_turns(&phone.saves(), "web-1").is_empty());
    phone.list_and_push(&mut server);
    assert_eq!(server.saves[x.campaign()].text, x.save(2_000).unwrap());
}

/// Removing the synced copy, here or on another device, leaves this phone's own unsent turns, however many games came
/// after them. They go up only when the player syncs that game.
#[test]
fn removing_the_synced_copy_leaves_the_only_other_one() {
    for elsewhere in [false, true] {
        let (mut phone, mut server) = (Phone::new("only-copy"), Server::default());
        phone.sign_in("acc-1");
        let mut x = game();
        phone.keep(&mut x, 1_000, &mut server);
        let campaign = x.campaign().to_string();
        server.saves.get_mut(&campaign).unwrap().revision = 7;
        end_turn(&mut x);
        phone.keep(&mut x, 2_000, &mut server);
        for ms in [3_000, 4_000] {
            phone.keep(&mut game(), ms, &mut server);
        }
        server.saves.remove(&campaign);
        if !elsewhere {
            phone.ok(json!({"m": "removed", "campaign": campaign, "status": 200}));
        }
        assert_eq!(phone.list_and_push(&mut server), 0);
        phone.keep(&mut game(), 5_000, &mut server);
        phone.restart("acc-1");
        assert_eq!(phone.list_and_push(&mut server), 0);
        let page = phone.page();
        assert_eq!(page["status"], "1 game not synced");
        assert_eq!(
            page["local"],
            json!([{"campaign": campaign, "turn": 2, "name": "Egypt"}])
        );
        phone.ok(json!({"m": "sync_local", "campaign": campaign}));
        assert_eq!(phone.list_and_push(&mut server), 1);
        assert_eq!(server.saves[&campaign].text, x.save(2_000).unwrap());
        assert_eq!(phone.page()["status"], "Synced");
    }
}

/// The title opens only this phone's newest game, so Continue offers another one only if the Account page can open the
/// phone's again.
#[test]
fn continue_never_hides_a_game_nothing_else_opens() {
    let mut server = Server::default();
    let mut two = Phone::new("hides-two");
    two.sign_in("acc-1");
    let mut newer = game();
    two.keep(&mut newer, 9_000, &mut server);

    // Never synced, until the player syncs it.
    let mut one = Phone::new("hides-new");
    let mut x = game();
    one.keep(&mut x, 1_000, &mut server);
    one.sign_in("acc-1");
    one.list(&server);
    let page = one.page();
    assert_eq!(
        (&page["offer"], &page["strands"]),
        (&Value::Null, &json!(SYNC_FIRST))
    );
    one.ok(json!({"m": "sync_local"}));
    one.push(&mut server);
    one.list(&server);
    let page = one.page();
    assert_eq!(page["offer"]["campaign"], newer.campaign());
    assert_eq!(page["strands"], Value::Null);

    // Refused: its row says so.
    server.saves.get_mut(x.campaign()).unwrap().revision = 7;
    end_turn(&mut x);
    one.keep(&mut x, 2_000, &mut server);
    one.list(&server);
    one.push(&mut server);
    let page = one.page();
    assert_eq!(
        (&page["offer"], &page["strands"], &page["status"]),
        (
            &Value::Null,
            &json!(MAY_NOT_REOPEN),
            &json!("1 game not synced")
        )
    );
    let games = page["games"].as_array().unwrap();
    let detail = |c: &str| {
        let row = games.iter().find(|g| g["campaign"] == c).unwrap();
        row["detail"].as_str().unwrap()
    };
    assert_eq!(
        detail(x.campaign()),
        "Turn 2 here is not synced. To keep it, remove the synced game, then tap Sync."
    );
    assert_eq!(detail(newer.campaign()), "4000 BC · Today");

    // Refused with no copy on the server at all: a row of its own, with Sync.
    let mut new = game();
    new.autosave(&one.saves(), 3_000).unwrap();
    let note = serde_json::from_str(&new.cloud_note()).unwrap();
    one.ok(note);
    let request = one.ok(json!({"m": "next"}));
    assert_eq!(request["campaign"], new.campaign());
    one.ok(json!({"m": "sent", "campaign": new.campaign(), "status": 413, "body": ""}));
    let page = one.page();
    assert_eq!(page["status"], "2 games not synced");
    assert_eq!(page["local"][0]["campaign"], new.campaign());
    one.ok(json!({"m": "sync_local", "campaign": new.campaign()}));
    one.push(&mut server);
    assert_eq!(server.saves[new.campaign()].turn, 1);
}

/// The game was removed and synced again by another phone while this one had no fresh list: Sync here finds its copy
/// in the list read before the upload, and leaves it alone.
#[test]
fn sync_does_not_replace_a_copy_this_phone_has_not_seen() {
    let mut server = Server::default();
    let (mut one, mut two) = (Phone::new("unseen-1"), Phone::new("unseen-2"));
    one.sign_in("acc-1");
    let mut s = game();
    one.keep(&mut s, 1_000, &mut server);
    let campaign = s.campaign().to_string();
    two.sign_in("acc-1");
    two.list(&server);
    let mut t = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    two.opened(&campaign, true);
    server.saves.remove(&campaign);
    one.list(&server);
    end_turn(&mut s);
    one.keep(&mut s, 5_000, &mut server);
    assert!(server.saves.is_empty());

    two.ok(json!({"m": "removed", "campaign": campaign, "status": 200}));
    end_turn(&mut t);
    t.autosave(&two.saves(), 2_000).unwrap();
    two.ok(json!({"m": "sync_local"}));
    two.push(&mut server);
    let theirs = server.saves[&campaign].text.clone();

    one.ok(json!({"m": "sync_local"}));
    assert_eq!(one.list_and_push(&mut server), 0);
    assert_eq!(server.saves[&campaign].text, theirs);
    assert!(
        one.ask(json!({"m": "local_synced", "campaign": campaign}))
            .is_err()
    );
    let page = one.page();
    assert_eq!(
        (&page["status"], &page["local"]),
        (&json!("1 game not synced"), &json!([]))
    );
    assert_eq!(
        page["games"][0]["detail"],
        "Turn 2 here is not synced. To keep it, remove the synced game, then tap Sync."
    );
    // The same on a phone that never had it on this account.
    let mut three = Phone::new("unseen-3");
    three.keep(&mut s, 6_000, &mut server);
    three.sign_in("acc-1");
    three.ok(json!({"m": "sync_local"}));
    assert_eq!(three.list_and_push(&mut server), 0);
    assert_eq!(server.saves[&campaign].text, theirs);
    // Its own first upload, whose answer was lost, is no conflict.
    let mut four = Phone::new("unseen-4");
    four.sign_in("acc-1");
    let mut new = game();
    server.lose = vec![true];
    four.keep(&mut new, 7_000, &mut server);
    assert_eq!(four.list_and_push(&mut server), 1);
    assert_eq!(four.page()["status"], "Synced");
}

/// Opening another game: the page tells the player to sync this phone's newest one first only when that game has a row
/// with Sync, and warns without it when the game is on the server but not as it is here, is another account's, or did
/// not open.
#[test]
fn a_game_left_behind_is_warned_about_with_what_the_player_can_do() {
    let strands = |phone: &mut Phone| {
        let page = phone.page();
        (page["strands"].clone(), page["local"][0].is_object())
    };
    let mut server = Server::default();
    let mut phone = Phone::new("strands");
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    assert_eq!(strands(&mut phone), (Value::Null, false));
    // Unsent: its row on the server is an earlier turn.
    end_turn(&mut s);
    phone.keep_offline(&mut s, 2_000);
    let warns = (json!(MAY_NOT_REOPEN), false);
    assert_eq!(strands(&mut phone), warns);
    let row = phone.page()["games"][0]["detail"].clone();
    assert_eq!(row, "Turn 2 on this phone is not synced.");
    phone.push(&mut server);
    assert_eq!(strands(&mut phone).0, Value::Null);
    // It did not open.
    phone.opened(s.campaign(), false);
    assert_eq!(strands(&mut phone), warns);
    // Another account's.
    phone.sign_in("acc-2");
    phone.list(&Server::default());
    assert_eq!(strands(&mut phone), warns);
    // Only on this phone: its synced copy was removed, or it was never synced.
    let syncs = (json!(SYNC_FIRST), true);
    phone.sign_in("acc-1");
    phone.list(&server);
    end_turn(&mut s);
    phone.keep_offline(&mut s, 3_000);
    phone.ok(json!({"m": "removed", "campaign": s.campaign(), "status": 200}));
    assert_eq!(strands(&mut phone), syncs);
    let mut new = Phone::new("strands-new");
    new.keep(&mut game(), 1_000, &mut server);
    new.sign_in("acc-1");
    assert_eq!(strands(&mut new), syncs);
}

/// A game with other human players, from the classic screens, is not these screens' to sync or to continue.
#[test]
fn a_game_with_other_players_is_not_offered_for_syncing() {
    let (mut phone, mut server) = (Phone::new("other-players"), Server::default());
    phone.sign_in("acc-1");
    let mut mine = game();
    phone.keep(&mut mine, 9_000, &mut server);
    let mut fresh = Phone::new("other-players-2");
    let mut save: Value = serde_json::from_str(&game().save(1_000).unwrap()).unwrap();
    save["names"] = json!(["Ada", "Ben"]);
    let meta = legatum_native::saves::SaveMeta {
        campaign: "web-1".into(),
        turn: 1,
        saved_at: legatum_client::envelope::iso_timestamp(1_000),
        label: "Ada & Ben".into(),
        faction: None,
        humans: None,
        orders: false,
        finished: false,
    };
    legatum_native::saves::keep(&fresh.saves(), &meta, &save.to_string()).unwrap();
    fresh.sign_in("acc-1");
    fresh.list(&server);
    let page = fresh.page();
    assert_eq!(
        (&page["local"], &page["strands"]),
        (&json!([]), &Value::Null)
    );
    assert_eq!(page["offer"]["campaign"], mine.campaign());
    assert!(fresh.ask(json!({"m": "sync_local"})).is_err());
}

/// The Account page says what opening a synced game costs whenever turns here were never synced.
#[test]
fn opening_a_later_synced_turn_warns_about_unsynced_ones() {
    let mut server = Server::default();
    let (mut one, mut two) = (Phone::new("warn-one"), Phone::new("warn-two"));
    one.sign_in("acc-1");
    let mut s = game();
    one.keep(&mut s, 1_000, &mut server);
    let campaign = s.campaign().to_string();
    two.sign_in("acc-1");
    two.list(&server);
    let mut t = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    two.opened(&campaign, true);
    for ms in [2_000, 3_000, 4_000] {
        end_turn(&mut t);
        two.keep(&mut t, ms, &mut server);
    }
    // Nothing unsent here: a later turn costs nothing, but this phone's game is the one it takes the place of.
    one.list(&server);
    let row = one.page()["games"][0].clone();
    assert_eq!(
        (&row["turn"], &row["forecast"], &row["newest_here"]),
        (&json!(4), &Value::Null, &json!(true))
    );
    end_turn(&mut s);
    one.keep(&mut s, 5_000, &mut server);
    one.list(&server);
    let row = one.page()["games"][0].clone();
    assert_eq!(
        row["forecast"],
        "Turn 2 on this phone is not synced. Opening turn 4 replaces it."
    );
    let mut other = game();
    one.keep(&mut other, 6_000, &mut server);
    let page = one.page();
    let games = page["games"].as_array().unwrap();
    let row = games.iter().find(|g| g["campaign"] == *campaign).unwrap();
    assert_eq!(row["newest_here"], false);
}

/// A kept turn that cannot be sent (unreadable, or bigger than the server takes) is not called synced.
#[test]
fn a_turn_that_cannot_be_sent_is_not_called_synced() {
    let (mut phone, mut server) = (Phone::new("unreadable"), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    server.lose = vec![false];
    end_turn(&mut s);
    phone.keep(&mut s, 2_000, &mut server);
    let text = phone.saves().join(format!("{}.2.save", s.campaign()));
    std::fs::remove_file(phone.root.join(format!("Cloud/{}.sending", s.campaign()))).unwrap();
    let good = std::fs::read(&text).unwrap();
    for bad in [vec![0xff, 0xfe], vec![b' '; (16 << 20) + 1]] {
        std::fs::write(&text, bad).unwrap();
        phone.list(&server);
        assert_eq!(phone.push(&mut server), 0);
        assert_eq!(phone.page()["status"], "1 game not synced");
    }
    std::fs::write(&text, good).unwrap();
    phone.list(&server);
    assert_eq!(phone.push(&mut server), 1);
    assert_eq!(server.saves[s.campaign()].turn, 2);

    // No turn of it is kept any more: there is nothing left to send.
    server.lose = vec![false];
    end_turn(&mut s);
    phone.keep(&mut s, 3_000, &mut server);
    std::fs::remove_dir_all(phone.saves()).unwrap();
    std::fs::remove_file(phone.root.join(format!("Cloud/{}.sending", s.campaign()))).unwrap();
    phone.list(&server);
    assert_eq!(phone.push(&mut server), 0);
    assert_eq!(phone.page()["status"], "Synced");
}

#[test]
fn removing_a_synced_game_leaves_another_accounts_progress() {
    let (mut phone, mut server) = (Phone::new("remove-other"), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    server.lose = vec![false];
    phone.keep(&mut s, 1_000, &mut server);
    phone.sign_in("acc-2");
    phone.ok(json!({"m": "removed", "campaign": s.campaign(), "status": 200}));
    phone.sign_in("acc-1");
    assert_eq!(phone.push(&mut server), 1);
    assert_eq!(server.saves[s.campaign()].turn, 1);
}

/// Last played first wherever synced games are listed or offered: the server lists by upload time (#2472).
#[test]
fn synced_games_are_listed_last_played_first() {
    let (mut one, mut server) = (Phone::new("order"), Server::default());
    one.sign_in("acc-1");
    let (mut a, mut b) = (game(), game());
    one.keep(&mut a, 1_000, &mut server);
    one.keep(&mut b, 2_000, &mut server);
    let mut two = Phone::new("order-2");
    two.sign_in("acc-1");
    let saves = [a.campaign(), b.campaign()].map(|c| server.summary(c));
    two.ok(json!({"m": "list"}));
    let body = json!({ "saves": saves }).to_string();
    two.ok(json!({"m": "listed", "status": 200, "body": body}));
    let page = two.page();
    assert_eq!(page["games"][0]["campaign"], b.campaign());
    assert_eq!(page["offer"]["campaign"], b.campaign());
}

/// "Try again" leaves the same game on offer; the second failure hands Continue to this phone's own game, if it has
/// one, and says so. A new list tries the synced game again (#2472).
#[test]
fn continue_keeps_a_game_that_failed_to_download() {
    let (mut one, mut server) = (Phone::new("lost"), Server::default());
    one.sign_in("acc-1");
    let mut s = game();
    let campaign = s.campaign().to_string();
    let fail = |phone: &mut Phone| {
        phone.ok(json!({"m": "download", "campaign": campaign}));
        assert!(phone.ask(json!({"m": "downloaded", "status": 0})).is_err());
        phone.ok(json!({"m": "opened", "campaign": campaign, "ok": false}))["instead"].clone()
    };
    one.keep(&mut s, 1_000, &mut server);
    let mut two = Phone::new("lost-2");
    two.sign_in("acc-1");
    two.list(&server);
    // With nothing of its own to open, the phone keeps offering the synced game.
    for _ in 0..3 {
        assert_eq!(fail(&mut two), Value::Null);
        assert_eq!(two.page()["offer"]["campaign"], *campaign);
    }
    // Phone one has turn 1 and the server turn 2.
    let mut t = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    two.opened(&campaign, true);
    end_turn(&mut t);
    two.keep(&mut t, 2_000, &mut server);
    one.list(&server);
    assert_eq!(fail(&mut one), Value::Null);
    assert_eq!(one.page()["offer"]["campaign"], *campaign);
    assert_eq!(
        fail(&mut one),
        "Could not download your synced game. Continue opens this phone's save."
    );
    assert_eq!(one.page()["offer"], Value::Null);
    one.list(&server);
    assert_eq!(one.page()["offer"]["campaign"], *campaign);
}

/// A game is named by its peoples, also when the server has only the players' names and this phone has the game.
#[test]
fn a_synced_game_is_named_by_its_peoples() {
    let (mut phone, mut server) = (Phone::new("named"), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    server.saves.get_mut(s.campaign()).unwrap().faction = String::new();
    phone.list(&server);
    assert_eq!(phone.page()["games"][0]["name"], "Egypt");
    let mut other = Phone::new("named-2");
    other.sign_in("acc-1");
    other.list(&server);
    assert_eq!(other.page()["games"][0]["name"], "Player");
}

/// A phone with turns of its own in a game that another device removed and synced again: the server's copy is the
/// other device's, and this phone has no revision of it.
fn removed_and_synced_again(name: &str) -> (Phone, Server, ClientSession) {
    let (mut phone, mut server) = (Phone::new(name), Server::default());
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    let theirs = server.saves.clone();
    // Turn 2 has not gone up when the game is removed.
    server.lose = vec![false];
    end_turn(&mut s);
    phone.keep(&mut s, 2_000, &mut server);
    server.saves.clear();
    phone.list(&server);
    assert_eq!(phone.push(&mut server), 0);
    server.saves = theirs;
    server.saves.get_mut(s.campaign()).unwrap().revision = 7;
    (phone, server, s)
}

/// Removed elsewhere, synced again there and removed again: it still comes back only when the player syncs it here.
#[test]
fn a_game_removed_twice_elsewhere_does_not_come_back() {
    let (mut phone, mut server, s) = removed_and_synced_again("removed-twice");
    assert_eq!(phone.list_and_push(&mut server), 0);
    assert_eq!(server.saves[s.campaign()].revision, 7);
    server.saves.clear();
    phone.list(&server);
    assert_eq!(phone.push(&mut server), 0);
    assert!(server.saves.is_empty());
    assert_eq!(phone.page()["local"][0]["campaign"], s.campaign());
    phone.ok(json!({"m": "sync_local"}));
    assert_eq!(phone.list_and_push(&mut server), 1);
    assert_eq!(server.saves[s.campaign()].turn, 2);
}

/// A turn kept while another game goes up lifts the hold on its own game, but not the conflict: it is still not sent
/// over a copy this phone has not seen.
#[test]
fn a_turn_kept_during_an_upload_does_not_replace_an_unseen_copy() {
    let (mut phone, mut server, mut s) = removed_and_synced_again("kept-between");
    phone.ok(json!({"m": "sync_local"}));
    let mut other = game();
    other.autosave(&phone.saves(), 3_000).unwrap();
    let note = serde_json::from_str(&other.cloud_note()).unwrap();
    phone.ok(note);
    phone.list(&server);
    let up = phone.ok(json!({"m": "next"}));
    assert_eq!(up["campaign"], other.campaign());
    end_turn(&mut s);
    s.autosave(&phone.saves(), 4_000).unwrap();
    let note = serde_json::from_str(&s.cloud_note()).unwrap();
    phone.ok(note);
    let (status, body) = server.put(&up);
    phone.ok(json!({"m": "sent", "campaign": other.campaign(), "status": status, "body": body}));
    assert_eq!(phone.ok(json!({"m": "next"})), Value::Null);
    assert_eq!(server.saves[s.campaign()].revision, 7);
    assert_eq!(phone.page()["status"], "1 game not synced");
}

/// The ledger of a build that did not note when an upload was saved still loads, with its unanswered upload.
#[test]
fn an_older_ledger_still_loads() {
    let (mut phone, mut server) = (Phone::new("older-ledger"), Server::default());
    phone.sign_in("acc-1");
    server.lose = vec![false];
    phone.keep(&mut game(), 1_000, &mut server);
    let file = phone.root.join("Cloud/sync.json");
    let mut ledger: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let sending = ledger["games"][0]["sending"].as_object_mut().unwrap();
    assert!(sending.remove("saved_ms").is_some());
    std::fs::write(&file, ledger.to_string()).unwrap();
    phone.restart("acc-1");
    assert_eq!(phone.list_and_push(&mut server), 1);
    assert_eq!(phone.page()["status"], "Synced");
}

/// A sign-in that ended is said as such, not as a failed download, and after signing in again Continue offers the
/// same game (#2496).
#[test]
fn a_download_that_finds_the_sign_in_over_says_so() {
    let (mut one, mut server) = (Phone::new("expired"), Server::default());
    one.sign_in("acc-1");
    let mut s = game();
    one.keep(&mut s, 1_000, &mut server);
    let mut two = Phone::new("expired-2");
    two.sign_in("acc-1");
    two.list(&server);
    two.ok(json!({"m": "download", "campaign": s.campaign()}));
    let over = two.ok(json!({"m": "downloaded", "status": 401}));
    assert_eq!(over["signed_out"], true);
    assert_eq!(
        (&over["error"], &over["title"]),
        (
            &json!("You were signed out. Sign in again to open your synced games."),
            &json!("You were signed out. Sign in again in Settings to open your synced games.")
        )
    );
    // The title reports every download that did not arrive.
    two.ok(json!({"m": "opened", "campaign": s.campaign(), "ok": false}));
    two.sign_in("acc-1");
    two.list(&server);
    assert_eq!(two.page()["offer"]["campaign"], s.campaign());
}

/// "Remove the synced game, then tap Sync" is said only where Remove leaves a row with Sync: for a refused turn, or for
/// this phone's newest game when no account has it. Not for an older one, nor for one with other human players.
#[test]
fn the_advice_to_remove_a_synced_game_leaves_a_row_with_sync() {
    const ADVICE: &str =
        "Turn 2 here is not synced. To keep it, remove the synced game, then tap Sync.";
    const PLAIN: &str = "Turn 2 on this phone is not synced.";
    let detail = |phone: &mut Phone, campaign: &str| {
        let page = phone.page();
        let mut rows = page["games"].as_array().unwrap().iter();
        let row = rows.find(|g| g["campaign"] == campaign).unwrap();
        row["detail"].as_str().unwrap().to_string()
    };
    let remove = |phone: &mut Phone, server: &mut Server, campaign: &str| {
        phone.ok(json!({"m": "remove", "campaign": campaign}));
        server.saves.remove(campaign);
        phone.ok(json!({"m": "removed", "campaign": campaign, "status": 200}));
        phone.list(server);
        let page = phone.page();
        let mut rows = page["local"].as_array().unwrap().iter();
        rows.any(|r| r["campaign"] == campaign)
    };
    for case in ["newest", "older", "other players", "refused"] {
        let mut server = Server::default();
        let mut one = Phone::new("advice-1");
        one.sign_in("acc-1");
        let mut s = game();
        one.keep(&mut s, 1_000, &mut server);
        let campaign = s.campaign().to_string();
        end_turn(&mut s);
        // Signed out, this phone plays on: no account has the game here.
        let mut two = Phone::new("advice-2");
        match case {
            "other players" => {
                let mut save: Value = serde_json::from_str(&s.save(2_000).unwrap()).unwrap();
                save["names"] = json!(["Ada", "Ben"]);
                let meta = legatum_native::saves::SaveMeta {
                    campaign: campaign.clone(),
                    turn: 2,
                    saved_at: legatum_client::envelope::iso_timestamp(2_000),
                    label: "Ada & Ben".into(),
                    faction: None,
                    humans: None,
                    orders: false,
                    finished: false,
                };
                legatum_native::saves::keep(&two.saves(), &meta, &save.to_string()).unwrap();
            }
            _ => two.keep(&mut s, 2_000, &mut server),
        }
        if case == "older" {
            two.keep(&mut game(), 3_000, &mut server);
        }
        two.sign_in("acc-1");
        if case == "refused" {
            // Sync, before the list shows that the server has another copy.
            two.ok(json!({"m": "sync_local", "campaign": campaign}));
        }
        two.list(&server);
        if case == "refused" {
            // It need not be the newest here.
            two.keep(&mut game(), 3_000, &mut server);
        }
        let keeps = matches!(case, "newest" | "refused");
        let says = if keeps { ADVICE } else { PLAIN };
        assert_eq!(detail(&mut two, &campaign), says, "{case}");
        // Where it is said, the second tap names what the account loses.
        let costs =
            keeps.then_some("Tap × again. The synced game at turn 1 is removed from your account.");
        let page = two.page();
        let mut rows = page["games"].as_array().unwrap().iter();
        let row = rows.find(|g| g["campaign"] == campaign).unwrap();
        assert_eq!(row["removal"], json!(costs), "{case}");
        assert_eq!(remove(&mut two, &mut server, &campaign), keeps, "{case}");
        if keeps {
            two.ok(json!({"m": "sync_local", "campaign": campaign}));
            two.push(&mut server);
            assert_eq!(server.saves[&campaign].turn, 2, "{case}");
        }
    }
}

/// Orders for a turn not ended yet are only on this phone: the title's Continue never drops them, and the Account page
/// says so. Leaving the game with none given changes nothing.
#[test]
fn continue_never_drops_orders_without_a_word() {
    let mut server = Server::default();
    let (mut one, mut two) = (Phone::new("orders-one"), Phone::new("orders-two"));
    one.sign_in("acc-1");
    let mut s = game();
    one.keep(&mut s, 1_000, &mut server);
    let campaign = s.campaign().to_string();
    // Another device plays the same game on.
    two.sign_in("acc-1");
    two.list(&server);
    let mut t = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    two.opened(&campaign, true);
    end_turn(&mut t);
    two.keep(&mut t, 5_000, &mut server);

    // The app left the screen with no orders given.
    s.autosave(&one.saves(), 2_000).unwrap();
    one.list(&server);
    let page = one.page();
    assert_eq!(page["offer"]["turn"], 2);
    assert_eq!(page["held_offer"], Value::Null);
    assert_eq!(page["games"][0]["forecast"], Value::Null);

    let snap = s.call(r#"{"m":"next_unit"}"#).unwrap();
    let unit = snap.units_needing_orders[0];
    s.call(&json!({"m": "skip", "unit": unit, "on": true}).to_string())
        .unwrap();
    s.autosave(&one.saves(), 3_000).unwrap();
    let page = one.page();
    assert_eq!(page["offer"], Value::Null);
    assert_eq!(
        page["held_offer"],
        "Turn 2 is synced. Open it in Settings, under Account."
    );
    assert_eq!(
        page["games"][0]["forecast"],
        "Opening turn 2 loses the orders you gave here in turn 1."
    );
    assert_eq!(page["status"], "Synced");

    // Nor is another game offered in its place: this one would open again without them.
    let mut other = game();
    two.keep(&mut other, 8_000, &mut server);
    one.list(&server);
    let page = one.page();
    assert_eq!(page["offer"], Value::Null);
    assert_eq!(
        page["held_offer"],
        "Turn 2 is synced. Open it in Settings, under Account."
    );

    // The orders taken back (or the turn ended): there is nothing to lose.
    let mut fresh = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    one.opened(&campaign, true);
    one.keep(&mut fresh, 6_000, &mut server);
    let page = one.page();
    assert_eq!(page["offer"]["campaign"], other.campaign());
    assert_eq!(page["held_offer"], Value::Null);
}

/// Opening a synced game at the same turn warns about lost orders only when this phone actually holds orders or
/// unsent progress.
#[test]
fn same_turn_synced_open_warns_only_with_orders_or_unsent_progress() {
    let mut server = Server::default();
    let mut phone = Phone::new("same-turn");
    phone.sign_in("acc-1");
    let mut s = game();
    phone.keep(&mut s, 1_000, &mut server);
    phone.list(&server);

    // Same turn, synced, no orders given: no forecast warning.
    assert_eq!(phone.page()["games"][0]["forecast"], Value::Null);

    // Give an order on this phone without ending the turn: warn that those orders are lost.
    let snap = s.call(r#"{"m":"next_unit"}"#).unwrap();
    let unit = snap.units_needing_orders[0];
    s.call(&json!({"m": "skip", "unit": unit, "on": true}).to_string())
        .unwrap();
    s.autosave(&phone.saves(), 2_000).unwrap();
    assert_eq!(
        phone.page()["games"][0]["forecast"],
        "Turn 1 opens as it was synced. Orders you gave on this phone are lost."
    );
    // No newer synced turn exists, so the title does not show a held_offer notice.
    assert_eq!(phone.page()["held_offer"], Value::Null);

    // Clear the order and play an unsent divergent turn 2 against another device's synced turn 2.
    let campaign = s.campaign().to_string();
    let mut two = Phone::new("same-turn-2");
    two.sign_in("acc-1");
    two.list(&server);
    let mut t = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    two.opened(&campaign, true);
    end_turn(&mut t);
    two.keep(&mut t, 3_000, &mut server);
    end_turn(&mut s);
    phone.keep(&mut s, 4_000, &mut server);
    phone.list(&server);
    assert_eq!(
        phone.page()["games"][0]["forecast"],
        "Turn 2 on this phone is not synced. Opening the synced copy replaces it."
    );
}

/// Reproduces the AccountTour sequence (`account` -> `account-offer` -> `account-title-orders` -> `account-chosen`
/// -> `account-refused` -> `account-remove`) on the tour's Turn 20 save fixture:
/// - Continuing an already-synced turn does NOT re-mark it as unsent (`sync: false` on Continue), so giving an order
///   and returning to the title keeps `status == "Synced"`, sets `offer == None`, and surfaces `held_offer`.
/// - Then continuing again and ending the turn to Turn 22 DOES mark it unsent, hits 409 Conflict, and surfaces the
///   refused detail and removal warning.
#[test]
fn continuing_a_synced_turn_to_give_orders_shows_held_offer_without_breaking_refused() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../wasm/tests/fixtures/saves/p892-alliance-loop-t20.current.legatum");
    let text = std::fs::read_to_string(&fixture).unwrap();
    let mut server = Server::default();
    let mut phone = Phone::new("tour-title-orders");

    // 1. Open the tour save (Turn 20), sign in, sync it, and play 1 turn to Turn 21.
    let mut s = ClientSession::open_file(&text).unwrap();
    s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
    s.autosave(&phone.saves(), 1_000).unwrap();
    phone.sign_in("acc-1");
    phone.list(&server);
    let campaign = phone.ok(json!({"m": "sync_local"}))["campaign"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(campaign, s.campaign());
    assert_eq!(phone.push(&mut server), 1);
    end_turn(&mut s);
    phone.keep(&mut s, 2_000, &mut server);
    assert_eq!(server.saves[&campaign].turn, 21);
    assert_eq!(server.saves[&campaign].revision, 2);
    assert_eq!(phone.page()["status"], "Synced");

    // 2. Another phone updates Turn 21 (`account-offer`), then advances the server copy to Turn 22.
    server.saves.get_mut(&campaign).unwrap().revision = 3;
    phone.list(&server);
    assert_eq!(phone.page()["offer"]["turn"], 21);

    let stored = server.saves.get_mut(&campaign).unwrap();
    stored.turn = 22;
    stored.revision = 4;
    stored.saved_at = legatum_client::envelope::iso_timestamp(3_000);

    // 3. `account-title-orders`: continue local Turn 21 without marking it unsent, select a waiting unit, give a skip
    //    order, save on backToTitle (also without marking unsent), and refresh.
    let mut resumed = ClientSession::continue_newest(&phone.saves()).unwrap();
    resumed.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
    resumed.autosave(&phone.saves(), 4_000).unwrap();
    let snap = resumed.call(r#"{"m":"snapshot"}"#).unwrap();
    let unit = snap.units_needing_orders[0];
    resumed
        .call(&json!({"m": "select_unit", "unit": unit}).to_string())
        .unwrap();
    let after_skip = resumed
        .call(&json!({"m": "skip", "unit": unit, "on": true}).to_string())
        .unwrap();
    assert!(
        !after_skip.orders.is_empty(),
        "skipping the selected unit must queue an order"
    );
    resumed.autosave(&phone.saves(), 5_000).unwrap();

    phone.list(&server);
    assert_eq!(
        phone.push(&mut server),
        0,
        "Continue must not re-upload Turn 21"
    );
    let page = phone.page();
    assert_eq!(page["status"], "Synced");
    assert_eq!(page["offer"], Value::Null);
    assert_eq!(
        page["held_offer"],
        "Turn 22 is synced. Open it in Settings, under Account."
    );
    assert_eq!(
        page["games"][0]["forecast"],
        "Opening turn 22 loses the orders you gave here in turn 21."
    );

    // 4. `account-refused` & `account-remove`: continue Turn 21 again, end turn to Turn 22 -> hits 409 Conflict.
    let mut continued = ClientSession::continue_newest(&phone.saves()).unwrap();
    continued.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
    end_turn(&mut continued);
    phone.keep(&mut continued, 6_000, &mut server);
    phone.list(&server);
    let page = phone.page();
    assert_eq!(page["status"], "1 game not synced");
    assert_eq!(page["offer"], Value::Null);
    assert_eq!(page["held_offer"], Value::Null);
    assert_eq!(
        page["games"][0]["detail"],
        "Turn 22 here is not synced. To keep it, remove the synced game, then tap Sync."
    );
    assert_eq!(
        page["games"][0]["removal"],
        "Tap × again. The synced game at turn 22 is removed from your account."
    );
}

/// A newer turn of a *different* synced campaign must not trigger `held_offer` when this phone's newest game has
/// local orders (opening the other game would leave the local orders unreachable without warning), while a newer turn
/// of the *same* campaign still surfaces `held_offer`.
#[test]
fn a_newer_other_game_is_not_recommended_while_this_game_has_orders() {
    let mut server = Server::default();
    let (mut one, mut two) = (Phone::new("two-camp-one"), Phone::new("two-camp-two"));
    one.sign_in("acc-1");
    two.sign_in("acc-1");

    // 1. Phone one syncs campaign A at turn 1, then queues a local SkipUnit order and autosaves without ending the turn.
    let mut a = game();
    let camp_a = a.campaign().to_string();
    one.keep(&mut a, 1_000, &mut server);
    let snap = a.call(r#"{"m":"next_unit"}"#).unwrap();
    let unit = snap.units_needing_orders[0];
    a.call(&json!({"m": "skip", "unit": unit, "on": true}).to_string())
        .unwrap();
    a.autosave(&one.saves(), 2_000).unwrap();

    // 2. Phone two syncs a different campaign B at turn 2 later than A's autosave.
    let mut b = game();
    let camp_b = b.campaign().to_string();
    assert_ne!(camp_a, camp_b);
    end_turn(&mut b);
    two.keep(&mut b, 5_000, &mut server);

    // 3. Refresh phone one: neither `offer` nor `held_offer` recommends switching to B.
    one.list(&server);
    let page = one.page();
    assert_eq!(page["offer"], Value::Null);
    assert_eq!(page["held_offer"], Value::Null);
    assert_eq!(page["strands"], Value::Null);
    let rows = page["games"].as_array().unwrap();
    let row_b = rows.iter().find(|r| r["campaign"] == camp_b).unwrap();
    assert_eq!(row_b["forecast"], Value::Null);
    assert_eq!(row_b["newest_here"], false);
    let row_a = rows.iter().find(|r| r["campaign"] == camp_a).unwrap();
    assert_eq!(row_a["newest_here"], true);
    assert_eq!(
        row_a["forecast"],
        "Turn 1 opens as it was synced. Orders you gave on this phone are lost."
    );

    // 4. When phone two advances campaign A itself to turn 2, phone one still surfaces `held_offer` for A.
    two.list(&server);
    let mut a2 = ClientSession::open_synced(&server.saves[&camp_a].text, &camp_a).unwrap();
    two.opened(&camp_a, true);
    end_turn(&mut a2);
    two.keep(&mut a2, 6_000, &mut server);

    one.list(&server);
    let page = one.page();
    assert_eq!(page["offer"], Value::Null);
    assert_eq!(
        page["held_offer"],
        "Turn 2 is synced. Open it in Settings, under Account."
    );
    let row_a = page["games"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["campaign"] == camp_a)
        .unwrap();
    assert_eq!(
        row_a["forecast"],
        "Opening turn 2 loses the orders you gave here in turn 1."
    );
}
