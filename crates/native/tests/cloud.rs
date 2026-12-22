//! Signing in and synced games (`crates/native/src/cloud.rs`), driven as the app drives them, against a stand-in for
//! the accounts server that keeps `infra/accounts`' upload rules (`handlePutSave`).

use legatum_native::cloud::Cloud;
use legatum_native::session::ClientSession;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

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
    /// How the next uploads end for the phone: no answer, with or without the server having kept them.
    lose: Vec<bool>,
}

impl Server {
    fn summary(&self, campaign: &str) -> Value {
        let s = &self.saves[campaign];
        json!({"campaignId": campaign, "revision": s.revision, "turn": s.turn, "savedAt": s.saved_at,
               "label": "Player", "faction": s.faction, "updatedAt": 1})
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
        let root =
            std::env::temp_dir().join(format!("legatum-cloud-{name}-{}", std::process::id()));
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
        let saves: Vec<Value> = server.saves.keys().map(|c| server.summary(c)).collect();
        let body = json!({"saves": saves}).to_string();
        self.ok(json!({"m": "listed", "status": 200, "body": body}));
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
        (&json!("Synced"), &Value::Null)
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
    assert_eq!(page["local"], json!({"turn": 2, "name": "Egypt"}));
    assert_eq!(page["status"], "1 game not synced");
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
    assert_eq!(phone.page()["local"], Value::Null);
    assert!(phone.ask(json!({"m": "sync_local"})).is_err());

    // Another account on the same phone never gets it, nor is it offered.
    let mut theirs = Server::default();
    phone.sign_in("acc-2");
    phone.list(&theirs);
    end_turn(&mut s);
    phone.keep(&mut s, 3_000, &mut theirs);
    assert!(theirs.saves.is_empty());
    assert_eq!(phone.page()["local"], Value::Null);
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
    assert_eq!(phone.page()["local"]["turn"], 4);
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
    two.ok(json!({"m": "opened", "campaign": campaign, "ok": true}));
    for ms in [2_000, 9_000] {
        end_turn(&mut t);
        two.keep(&mut t, ms, &mut server);
    }
    end_turn(&mut s);
    one.keep(&mut s, 3_000, &mut server);
    one.list(&server);
    assert_eq!(server.saves[&campaign].turn, 3);
    let page = one.page();
    assert_eq!(
        (&page["status"], &page["offer"]),
        (&json!("Offline"), &Value::Null)
    );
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
    two.ok(json!({"m": "opened", "campaign": campaign, "ok": true}));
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
        (&json!("Offline"), &Value::Null)
    );
    assert_eq!(
        page["games"][0]["forecast"],
        "Turn 2 is played again. What you did in it is lost."
    );
    // Opening the synced copy settles it.
    let mut u = ClientSession::open_synced(&server.saves[&campaign].text, &campaign).unwrap();
    one.ok(json!({"m": "opened", "campaign": campaign, "ok": true}));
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
    let unreadable = Some("Your synced save could not be read.".to_string());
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
    fresh.ok(json!({"m": "opened", "campaign": s.campaign(), "ok": false}));
    assert_eq!(fresh.page()["offer"], Value::Null);
    server.saves.get_mut(s.campaign()).unwrap().faction = "Rome & Egypt".into();
    server.saves.get_mut(s.campaign()).unwrap().revision = 9;
    fresh.list(&server);
    let page = fresh.page();
    assert_eq!(page["offer"], Value::Null);
    assert!(page["games"][0]["blocked"].is_string());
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
    assert_eq!(
        refused.unwrap_err(),
        "Could not delete your account. Try again."
    );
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

/// Delete account reached the server but its answer was lost: the next answer of any kind is that nobody is signed in.
#[test]
fn a_deleted_account_is_known_to_be_gone_when_the_answer_was_lost() {
    for (again, closed) in [(true, false), (false, false), (false, true)] {
        let (mut phone, mut server) = (Phone::new("lost-delete"), Server::default());
        phone.sign_in("acc-1");
        let mut s = game();
        server.lose = vec![false];
        phone.keep(&mut s, 1_000, &mut server);
        phone.ok(json!({"m": "delete_account"}));
        assert!(
            phone
                .ask(json!({"m": "account_deleted", "status": 0, "body": ""}))
                .is_err()
        );
        if closed {
            phone.restart("acc-1");
        }
        if again {
            phone.ok(json!({"m": "delete_account"}));
            let gone = phone.ok(json!({"m": "account_deleted", "status": 401, "body": ""}));
            assert_eq!(gone, json!({"signed_out": true}));
        } else {
            let gone = phone.ok(json!({"m": "listed", "status": 401, "body": ""}));
            assert_eq!(
                gone["error"],
                "Your account is deleted. Games on this phone stay."
            );
        }
        assert_eq!(phone.page()["email"], Value::Null);
        assert!(!phone.everything_written().contains("acc-1"));
        assert!(
            !phone
                .root
                .join(format!("Cloud/{}.sending", s.campaign()))
                .exists()
        );
    }

    // The delete never reached the server, as a list shows: a session that ends later is only that.
    let mut phone = Phone::new("no-delete");
    phone.sign_in("acc-1");
    assert!(
        phone
            .ask(json!({"m": "account_deleted", "status": 0, "body": ""}))
            .is_err()
    );
    phone.list(&Server::default());
    let over = phone.ok(json!({"m": "listed", "status": 401, "body": ""}));
    assert_eq!(over["error"], "Your session expired. Sign in again.");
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
