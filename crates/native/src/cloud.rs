//! Signing in and synced games on the native screens (the web's `app/src/platform/accounts.ts`, `accountFlow.ts` and
//! `cloudResume.ts`, against the same server, `infra/accounts`).
//!
//! This side decides what to send and what an answer means; the app sends it (`NativeAccount.swift`: HTTPS with
//! URLSession, the session token in the iOS Keychain). A request that needs the token says `auth` and the app adds
//! it. The token passes through here once, in the answer to a correct code, and is never kept or written.
//!
//! What is kept, in `sync.json` in the folder the app gives: for each game synced from this phone, the account it
//! belongs to, the server's revision it goes on from, and whether it has progress to send. A game belongs to the
//! account it was started under (or was synced to by the player), and is only ever sent to that account.
//!
//! An upload is written to `<campaign>.sending` first, with what it was sent against. If the answer never comes, those
//! exact bytes are sent again, which the server recognises, so a lost answer is never mistaken for a newer save from
//! another device. (The web keeps the sent turn's hash instead, because its older turns may be gone.)
//!
//! One thread at a time: the app calls this from one serial queue.

use crate::saves::{self, SaveMeta};
use legatum_client::account::{self, Account, CloudSave};
use legatum_client::savefile;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, c_char};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The most games remembered (the web's `MAX_TRACKED_OWNERS`): the oldest go first.
const MAX_GAMES: usize = 200;
/// The server's limits (`MAX_GZIP_SAVE_BYTES`, `MAX_JSON_SAVE_BYTES`): it takes and gives nothing bigger.
const MAX_GZIP_SAVE_BYTES: usize = 4 << 20;
const MAX_SAVE_BYTES: usize = 16 << 20;
/// The most bytes read of any answer but a save.
const MAX_REPLY_BYTES: usize = 256 << 10;

const SESSION_ENDED: &str = "Your session expired. Sign in again.";
const ACCOUNT_GONE: &str = "Your account is deleted. Games on this phone stay.";
const DOWNLOAD_FAILED: &str =
    "Could not download your synced game. Check your connection and try again.";
const SAVE_UNREADABLE: &str = "Your synced save could not be read.";
const OTHER_VERSION: &str =
    "This synced game was made by a different version of Legatum and can't be loaded.";
const OTHER_PLAYERS: &str =
    "This game has other players. Open it in the classic screens to host it online.";
const REMOVE_FAILED: &str = "Could not remove this synced game. Try again in a moment.";
const DELETE_FAILED: &str = "Could not delete your account. Try again.";
const SYNC_FAILED: &str = "Could not sync this game right now. Try again in a moment.";

/// One request for the app to send to the accounts server.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Http {
    pub method: &'static str,
    pub path: String,
    pub headers: BTreeMap<&'static str, String>,
    /// JSON text to send, or a file's bytes, or neither.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_file: Option<PathBuf>,
    /// The app adds the session token.
    pub auth: bool,
    /// The app reads no more of the answer than this.
    pub max_bytes: usize,
    /// The game an upload is for: named again in `sent`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub campaign: Option<String>,
}

fn http(method: &'static str, path: impl Into<String>, auth: bool) -> Http {
    Http {
        method,
        path: path.into(),
        headers: BTreeMap::new(),
        body: None,
        body_file: None,
        auth,
        max_bytes: MAX_REPLY_BYTES,
        campaign: None,
    }
}

fn post_json(path: &str, body: Value) -> Http {
    let mut request = http("POST", path, false);
    request
        .headers
        .insert("Content-Type", "application/json".into());
    request.body = Some(body.to_string());
    request
}

/// What the app asks. `status` 0: no answer came.
#[derive(Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
enum Request {
    /// The account the Keychain holds, or null when signed out.
    Session {
        account: Option<AccountIn>,
    },
    SendCode {
        email: String,
    },
    CodeSent {
        status: u16,
        body: String,
    },
    Verify {
        email: String,
        code: String,
    },
    Verified {
        status: u16,
        body: String,
    },
    List,
    Listed {
        status: u16,
        body: String,
    },
    /// The next upload due, or null.
    Next,
    Sent {
        campaign: String,
        status: u16,
        body: String,
    },
    /// A game was just kept in the autosaves (`ClientSession::cloud_note`).
    Mark {
        campaign: String,
        note: Note,
    },
    /// The player's Sync on the newest game this phone keeps that no account has.
    SyncLocal,
    /// Did that Sync reach the server?
    LocalSynced {
        campaign: String,
    },
    Download {
        campaign: String,
    },
    Downloaded {
        status: u16,
    },
    /// A downloaded game opened, or did not.
    Opened {
        campaign: String,
        ok: bool,
    },
    Remove {
        campaign: String,
    },
    Removed {
        campaign: String,
        status: u16,
    },
    SignOut,
    DeleteAccount,
    AccountDeleted {
        status: u16,
        body: String,
    },
    Page {
        now_ms: i64,
        utc_offset_s: i32,
        syncing: bool,
    },
}

#[derive(Deserialize)]
struct AccountIn {
    id: String,
    email: String,
}

/// How the game being kept came to be: a new one belongs to the account signed in; one gone back to an earlier turn
/// replaces the later turn the server has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Note {
    New,
    Rewound,
    #[default]
    Same,
}

#[derive(Default, Serialize, Deserialize)]
struct Ledger {
    /// Oldest first.
    games: Vec<Game>,
    /// The account the player asked to delete, when no certain answer came: if its session is over, it is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deleting: Option<String>,
}

/// One game synced from this phone.
#[derive(Clone, Serialize, Deserialize)]
struct Game {
    campaign: String,
    /// The account it belongs to.
    account: String,
    /// The server's revision this phone's copy goes on from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revision: Option<u64>,
    /// Progress not sent yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending: Option<Pending>,
    /// An upload whose answer has not come: its bytes are in `<campaign>.sending`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sending: Option<Sending>,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct Pending {
    /// The player went back to an earlier turn since the server last answered.
    rewind: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct Sending {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base: Option<u64>,
    rewind: bool,
    turn: u32,
    faction: String,
}

/// What the Account page, Settings' row and the title's Continue show.
#[derive(Debug, PartialEq, Serialize)]
pub struct Page {
    pub email: Option<String>,
    /// Beside the title: "Synced", "Syncing…", "Offline" or "1 game not synced".
    pub status: &'static str,
    /// Under the email on Settings' row.
    pub settings: &'static str,
    pub listed: bool,
    pub games: Vec<GameRow>,
    pub local: Option<LocalRow>,
    pub offer: Option<Offer>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct GameRow {
    pub campaign: String,
    pub name: String,
    pub turn: u32,
    /// "3690 BC · Today".
    pub detail: String,
    /// What opening it costs, when this phone has the same game at that turn or a later one.
    pub forecast: Option<String>,
    /// Why this phone cannot open it.
    pub blocked: Option<&'static str>,
}

/// The newest game this phone keeps, when no account has it.
#[derive(Debug, PartialEq, Serialize)]
pub struct LocalRow {
    pub turn: u32,
    pub name: String,
}

/// A synced game newer than what this phone keeps: the title's Continue opens it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Offer {
    pub campaign: String,
    pub name: String,
    pub turn: u32,
}

pub struct Cloud {
    /// The autosave store (`crate::saves`).
    saves: PathBuf,
    dir: PathBuf,
    ledger: Ledger,
    account: Option<Account>,
    list: Vec<CloudSave>,
    listed: bool,
    /// The last exchange failed.
    offline: bool,
    /// Games not to try again until the next list or the next turn: the server refused them.
    held: BTreeSet<String>,
    /// Synced games that did not open: Continue does not offer them again.
    failed: BTreeSet<(String, Option<u64>)>,
}

fn ok(status: u16) -> bool {
    (200..300).contains(&status)
}

/// A header value: printable ASCII, as the web sends it (`asciiHeader`).
fn ascii(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| matches!(c, ' '..='~'))
        .take(120)
        .collect();
    kept.trim().to_string()
}

fn gzip(text: &str) -> Result<Vec<u8>, String> {
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    out.write_all(text.as_bytes())
        .and_then(|()| out.finish())
        .map_err(|e| e.to_string())
}

impl Cloud {
    pub fn new(saves: &Path, dir: &Path) -> Cloud {
        let ledger = fs::read_to_string(dir.join("sync.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Ledger>(&text).ok())
            .map(|mut l| {
                l.games.retain(|g| account::is_id(&g.campaign));
                l
            })
            .unwrap_or_default();
        Cloud {
            saves: saves.into(),
            dir: dir.into(),
            ledger,
            account: None,
            list: Vec::new(),
            listed: false,
            offline: false,
            held: BTreeSet::new(),
            failed: BTreeSet::new(),
        }
    }

    fn write(&mut self) -> Result<(), String> {
        let excess = self.ledger.games.len().saturating_sub(MAX_GAMES);
        for game in self.ledger.games.drain(..excess).collect::<Vec<_>>() {
            self.drop_sending(&game.campaign);
        }
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let text = serde_json::to_string(&self.ledger).map_err(|e| e.to_string())?;
        saves::write_atomic(&self.dir.join("sync.json"), text.as_bytes())
    }

    fn sending_file(&self, campaign: &str) -> PathBuf {
        self.dir.join(format!("{campaign}.sending"))
    }

    fn drop_sending(&self, campaign: &str) {
        let _ = fs::remove_file(self.sending_file(campaign));
    }

    fn set_account(&mut self, account: Option<Account>) {
        self.account = account;
        self.list.clear();
        self.listed = false;
        self.offline = false;
        self.held.clear();
        self.failed.clear();
    }

    fn account_id(&self) -> Result<&str, String> {
        self.account
            .as_ref()
            .map(|a| a.id.as_str())
            .ok_or_else(|| "You are not signed in.".into())
    }

    /// The game, if it belongs to the account signed in.
    fn mine(&mut self, campaign: &str) -> Option<&mut Game> {
        let id = &self.account.as_ref()?.id;
        self.ledger
            .games
            .iter_mut()
            .find(|g| g.campaign == campaign && g.account == *id)
    }

    /// Make the game the signed-in account's, unless another account has it.
    fn claim(&mut self, campaign: &str) -> Result<Option<&mut Game>, String> {
        let id = self.account_id()?.to_string();
        if !self.ledger.games.iter().any(|g| g.campaign == campaign) {
            self.ledger.games.push(Game {
                campaign: campaign.into(),
                account: id,
                revision: None,
                pending: None,
                sending: None,
            });
        }
        Ok(self.mine(campaign))
    }

    /// This phone's newest turn of a game.
    fn newest_turn(&self, campaign: &str) -> Option<SaveMeta> {
        saves::game_turns(&self.saves, campaign).into_iter().next()
    }

    /// Put a save the server confirmed at the head of the list.
    fn relist(&mut self, save: CloudSave) {
        self.list.retain(|s| s.campaign != save.campaign);
        self.list.insert(0, save);
    }

    /// 401: the session is over. The app drops the token.
    fn session_over(&mut self) -> Value {
        let why = if self.deleted_unanswered() {
            self.forget_account();
            ACCOUNT_GONE
        } else {
            self.set_account(None);
            SESSION_ENDED
        };
        json!({ "signed_out": true, "error": why })
    }

    /// Whether the player asked to delete this account and never heard back.
    fn deleted_unanswered(&self) -> bool {
        let id = self.account.as_ref().map(|a| &a.id);
        id.is_some() && self.ledger.deleting.as_ref() == id
    }

    /// The account is deleted: nothing on this phone names it any more, and its games here stay. The server has done
    /// it, so a phone that cannot write only keeps the ids.
    fn forget_account(&mut self) {
        if let Some(account) = self.account.take() {
            let mine = |g: &Game| g.account == account.id;
            for game in self.ledger.games.iter().filter(|g| mine(g)) {
                self.drop_sending(&game.campaign);
            }
            self.ledger.games.retain(|g| !mine(g));
            self.ledger.deleting = None;
        }
        self.set_account(None);
        let _ = self.write();
    }

    /// Answer one request: `{"ok": true, "v": …}` or `{"ok": false, "e": the player's line}`.
    pub fn call(&mut self, request: &str) -> String {
        let answer = serde_json::from_str::<Request>(request)
            .map_err(|_| "bad request".to_string())
            .and_then(|r| self.handle(r));
        match answer {
            Ok(v) => json!({ "ok": true, "v": v }),
            Err(e) => json!({ "ok": false, "e": e }),
        }
        .to_string()
    }

    fn handle(&mut self, request: Request) -> Result<Value, String> {
        let value = |request: Http| serde_json::to_value(request).map_err(|e| e.to_string());
        let done = Ok(json!({}));
        match request {
            Request::Session { account } => {
                self.set_account(account.map(|a| Account {
                    id: a.id,
                    email: a.email,
                }));
                done
            }
            Request::SendCode { email } => {
                let email = email.trim();
                if email.is_empty() {
                    return Err(account::EMAIL_MISSING.into());
                }
                value(post_json(
                    "/v1/auth/request-code",
                    json!({ "email": email }),
                ))
            }
            Request::CodeSent { status, body } => match status {
                0 => Err(account::UNREACHABLE.into()),
                s if ok(s) => done,
                _ => Err(account::error_message(
                    &body,
                    "Could not send a sign-in code. Try again.",
                )),
            },
            Request::Verify { email, code } => {
                let code = account::sign_in_code(&code).ok_or(account::CODE_INVALID)?;
                value(post_json(
                    "/v1/auth/verify-code",
                    json!({ "email": email.trim(), "code": code }),
                ))
            }
            Request::Verified { status, body } => {
                match status {
                    0 => return Err(account::UNREACHABLE.into()),
                    s if ok(s) => {}
                    _ => {
                        return Err(account::error_message(
                            &body,
                            "Could not verify that code. Try again.",
                        ));
                    }
                }
                let (token, account) =
                    account::read_session(&body).ok_or(account::UNEXPECTED_REPLY)?;
                self.set_account(Some(account.clone()));
                Ok(json!({ "token": token, "id": account.id, "email": account.email }))
            }
            Request::List => {
                self.account_id()?;
                self.held.clear();
                value(http("GET", "/v1/saves", true))
            }
            Request::Listed { status, body } => self.listed(status, &body),
            Request::Next => match self.next()? {
                Some(request) => value(request),
                None => Ok(Value::Null),
            },
            Request::Sent {
                campaign,
                status,
                body,
            } => self.sent(&campaign, status, &body),
            Request::Mark { campaign, note } => self.mark(&campaign, note),
            Request::SyncLocal => {
                let local = self.local_to_sync().ok_or(SYNC_FAILED)?;
                let game = self.claim(&local.campaign)?.ok_or(SYNC_FAILED)?;
                game.pending = Some(Pending::default());
                self.write().map_err(|_| SYNC_FAILED.to_string())?;
                Ok(json!({ "campaign": local.campaign }))
            }
            Request::LocalSynced { campaign } if self.unsent(Some(&campaign)) => {
                Err(SYNC_FAILED.into())
            }
            Request::LocalSynced { .. } => done,
            Request::Download { campaign } => {
                self.account_id()?;
                let save = self.list.iter().find(|s| s.campaign == campaign);
                let save = save.ok_or(DOWNLOAD_FAILED)?;
                let mut request = http("GET", format!("/v1/saves/{}", save.campaign), true);
                request.max_bytes = MAX_SAVE_BYTES;
                value(request)
            }
            Request::Downloaded { status } => match status {
                401 => Ok(self.session_over()),
                s if ok(s) => done,
                _ => Err(DOWNLOAD_FAILED.into()),
            },
            Request::Opened { campaign, ok } => self.opened(&campaign, ok),
            Request::Remove { campaign } => {
                self.account_id()?;
                if !account::is_id(&campaign) {
                    return Err(REMOVE_FAILED.into());
                }
                value(http("DELETE", format!("/v1/saves/{campaign}"), true))
            }
            Request::Removed { campaign, status } => match status {
                401 => Ok(self.session_over()),
                s if ok(s) => {
                    // The game on this phone stays, and is no account's: it is not synced again unasked.
                    if self.mine(&campaign).is_some() {
                        self.ledger.games.retain(|g| g.campaign != campaign);
                        self.drop_sending(&campaign);
                    }
                    self.list.retain(|s| s.campaign != campaign);
                    // The server has done it, whether or not this can be written.
                    let _ = self.write();
                    done
                }
                _ => Err(REMOVE_FAILED.into()),
            },
            Request::SignOut => {
                self.set_account(None);
                value(http("POST", "/v1/auth/sign-out", true))
            }
            Request::DeleteAccount => {
                self.account_id()?;
                value(http("DELETE", "/v1/account", true))
            }
            Request::AccountDeleted { status, body } => match status {
                401 => {
                    // Asked before with no answer: that one was done. Else the session had simply ended.
                    let gone = self.deleted_unanswered();
                    self.forget_account();
                    Ok(if gone {
                        json!({ "signed_out": true })
                    } else {
                        json!({
                            "signed_out": true,
                            "error": "Your session expired. Sign in again to delete your account.",
                        })
                    })
                }
                s if ok(s) => {
                    self.forget_account();
                    Ok(json!({ "signed_out": true }))
                }
                // No certain answer: it may be done.
                0 | 500.. => {
                    self.ledger.deleting = self.account.as_ref().map(|a| a.id.clone());
                    let _ = self.write();
                    Err(if status == 0 {
                        account::UNREACHABLE.into()
                    } else {
                        account::error_message(&body, DELETE_FAILED)
                    })
                }
                _ => Err(account::error_message(&body, DELETE_FAILED)),
            },
            Request::Page {
                now_ms,
                utc_offset_s,
                syncing,
            } => serde_json::to_value(self.page(now_ms, utc_offset_s, syncing))
                .map_err(|e| e.to_string()),
        }
    }

    fn listed(&mut self, status: u16, body: &str) -> Result<Value, String> {
        if status == 401 {
            return Ok(self.session_over());
        }
        let Some(saves) = ok(status).then(|| account::read_saves(body)).flatten() else {
            self.offline = true;
            return Ok(json!({}));
        };
        self.offline = false;
        self.listed = true;
        self.list = saves;
        // The session works, so the account was not deleted.
        if self.ledger.deleting.take().is_some() {
            let _ = self.write();
        }
        Ok(json!({}))
    }

    /// The game's own account has progress to send, whoever is signed in now: a game gone back while signed out must
    /// still replace the server's later turn once its player signs in again.
    fn mark(&mut self, campaign: &str, note: Note) -> Result<Value, String> {
        if !account::is_id(campaign) {
            return Ok(json!({}));
        }
        if note == Note::New && self.account.is_some() {
            self.claim(campaign)?;
        }
        let mut games = self.ledger.games.iter_mut();
        if let Some(game) = games.find(|g| g.campaign == campaign) {
            game.pending.get_or_insert_default().rewind |= note == Note::Rewound;
            self.held.remove(campaign);
            self.write()?;
        }
        Ok(json!({}))
    }

    /// The next upload due: an unanswered one again, byte for byte, else a game's newest kept turn.
    fn next(&mut self) -> Result<Option<Http>, String> {
        let Some(id) = self.account.as_ref().map(|a| a.id.clone()) else {
            return Ok(None);
        };
        let due: Vec<String> = self
            .ledger
            .games
            .iter()
            .filter(|g| g.account == id && (g.sending.is_some() || g.pending.is_some()))
            .map(|g| g.campaign.clone())
            .filter(|c| !self.held.contains(c))
            .collect();
        for campaign in due {
            let file = self.sending_file(&campaign);
            let whole = file.is_file();
            let game = self.mine(&campaign).expect("listed above");
            if game.sending.is_none() || !whole {
                let rewind = game.pending.is_some_and(|p| p.rewind)
                    || game.sending.as_ref().is_some_and(|s| s.rewind);
                if !self.prepare(&campaign, rewind)? {
                    continue;
                }
            }
            let sending = self.mine(&campaign).and_then(|g| g.sending.clone());
            let sending = sending.expect("prepared above");
            let mut request = http("PUT", format!("/v1/saves/{campaign}"), true);
            request.headers = [
                ("Content-Type", Some("application/json".to_string())),
                ("Content-Encoding", Some("gzip".into())),
                (
                    "X-Save-Faction",
                    Some(sending.faction).filter(|f| !f.is_empty()),
                ),
                ("X-Save-Rewind", sending.rewind.then(|| "1".into())),
                ("X-Save-Base-Revision", sending.base.map(|b| b.to_string())),
            ]
            .into_iter()
            .filter_map(|(k, v)| Some((k, v?)))
            .collect();
            request.body_file = Some(file);
            request.campaign = Some(campaign);
            return Ok(Some(request));
        }
        Ok(None)
    }

    /// Write a game's newest kept turn to its `.sending` file. False if there is nothing the server would take.
    fn prepare(&mut self, campaign: &str, rewind: bool) -> Result<bool, String> {
        let kept = self
            .newest_turn(campaign)
            .and_then(|m| Some((saves::read(&self.saves, &m).ok()?, m)));
        let packed = match kept {
            Some((text, meta)) if text.len() <= MAX_SAVE_BYTES => {
                Some((gzip(&text)?, meta)).filter(|(bytes, _)| bytes.len() <= MAX_GZIP_SAVE_BYTES)
            }
            _ => None,
        };
        let sending = match packed {
            Some((bytes, meta)) => {
                fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
                saves::write_atomic(&self.sending_file(campaign), &bytes)?;
                Some((meta.turn, ascii(meta.faction.as_deref().unwrap_or(""))))
            }
            // Its turns are no longer kept, or it is too big: there is nothing to send.
            None => None,
        };
        let game = self.mine(campaign).expect("the caller found it");
        game.pending = None;
        game.sending = sending.map(|(turn, faction)| Sending {
            base: game.revision,
            rewind,
            turn,
            faction,
        });
        let prepared = game.sending.is_some();
        self.write()?;
        Ok(prepared)
    }

    fn sent(&mut self, campaign: &str, status: u16, body: &str) -> Result<Value, String> {
        if status == 401 {
            return Ok(self.session_over());
        }
        let reply: Value = serde_json::from_str(body).unwrap_or_default();
        let save = reply
            .get("save")
            .and_then(account::read_save)
            .filter(|s| s.campaign == campaign);
        let Some(game) = self.mine(campaign) else {
            return Ok(json!({}));
        };
        let Some(sending) = game.sending.clone() else {
            return Ok(json!({}));
        };
        let confirmed = save.as_ref().and_then(|s| s.revision);
        let settled = match (status, confirmed) {
            (s, Some(revision)) if ok(s) => {
                game.revision = Some(revision);
                true
            }
            // Refused: the server has a later turn or another line of play, or will not take it. Never settled, as the
            // server cannot say whether its save holds this one's progress: that stays unsent, and visible as such,
            // until the next turn or list tries again.
            (400 | 409 | 413, _) => {
                game.pending.get_or_insert_default().rewind |= sending.rewind;
                self.held.insert(campaign.into());
                self.offline = true;
                false
            }
            // No answer, or one that says nothing certain: the same bytes go again later.
            _ => {
                self.offline = true;
                return Ok(json!({ "stop": true }));
            }
        };
        if let Some(game) = self.mine(campaign) {
            game.sending = None;
        }
        self.drop_sending(campaign);
        self.write()?;
        if settled {
            self.offline = false;
            if let Some(save) = save {
                self.relist(save);
            }
        }
        Ok(json!({}))
    }

    /// A downloaded game was opened (`legatum_client_open_synced`): this phone's copy now goes on from the server's.
    fn opened(&mut self, campaign: &str, ok: bool) -> Result<Value, String> {
        let revision = self
            .list
            .iter()
            .find(|s| s.campaign == campaign)
            .and_then(|s| s.revision);
        if !ok {
            self.failed.insert((campaign.into(), revision));
            return Ok(json!({}));
        }
        let id = self.account_id()?.to_string();
        self.ledger.games.retain(|g| g.campaign != campaign);
        self.ledger.games.push(Game {
            campaign: campaign.into(),
            account: id,
            revision,
            pending: None,
            sending: None,
        });
        self.held.remove(campaign);
        self.drop_sending(campaign);
        self.write()?;
        Ok(json!({}))
    }

    /// The newest game this phone keeps, when no account has it (TS `findImportableLocalSave`).
    fn local_to_sync(&self) -> Option<SaveMeta> {
        saves::latest(&self.saves)
            .filter(|m| !self.ledger.games.iter().any(|g| g.campaign == m.campaign))
    }

    /// Whether the signed-in account has progress on this phone the server has not confirmed.
    fn unsent(&self, campaign: Option<&str>) -> bool {
        let id = self.account.as_ref().map(|a| a.id.as_str());
        self.ledger.games.iter().any(|g| {
            Some(g.account.as_str()) == id
                && campaign.is_none_or(|c| c == g.campaign)
                && (g.pending.is_some() || g.sending.is_some())
        })
    }

    /// TS TitleScreen `newestCloud`: the synced game Continue opens when it is newer than what this phone keeps.
    /// Never one that would drop progress on this phone the server does not have: the Account page says what that costs.
    fn offer(&self) -> Option<Offer> {
        let top = self.list.iter().find(|s| {
            !s.has_other_players() && !self.failed.contains(&(s.campaign.clone(), s.revision))
        })?;
        let newer = match saves::latest(&self.saves) {
            None => true,
            Some(local) if local.campaign == top.campaign => {
                let known = self
                    .ledger
                    .games
                    .iter()
                    .find(|g| g.campaign == top.campaign)
                    .and_then(|g| g.revision);
                !self.unsent(Some(&top.campaign))
                    && match (top.revision, known) {
                        (Some(t), Some(k)) => t > k,
                        _ => {
                            top.turn > local.turn
                                || (top.turn == local.turn && top.saved_ms > local.when())
                        }
                    }
            }
            Some(local) => top.saved_ms > local.when(),
        };
        newer.then(|| Offer {
            campaign: top.campaign.clone(),
            name: account::peoples_label(top),
            turn: top.turn,
        })
    }

    pub fn page(&self, now_ms: i64, utc_offset_s: i32, syncing: bool) -> Page {
        let local = self.local_to_sync();
        let offline = self.offline || self.unsent(None);
        let (status, settings) = if syncing {
            ("Syncing…", "Syncing…")
        } else if offline {
            ("Offline", "Offline")
        } else if local.is_some() {
            ("1 game not synced", "Your games are kept across devices")
        } else {
            ("Synced", "Your games are kept across devices")
        };
        let games = self.list.iter().map(|s| {
            let here = self.newest_turn(&s.campaign).map(|m| m.turn);
            GameRow {
                campaign: s.campaign.clone(),
                name: account::peoples_label(s),
                turn: s.turn,
                detail: format!(
                    "{} · {}",
                    legatum_core::calendar::calendar_label(s.turn),
                    account::saved_day(s.saved_ms, now_ms, utc_offset_s)
                ),
                forecast: here.filter(|h| *h >= s.turn).map(|h| {
                    if h == s.turn {
                        format!(
                            "Turn {h} opens as it was synced. Orders you gave on this phone are lost."
                        )
                    } else {
                        savefile::earlier_turn_forecast(s.turn, h)
                    }
                }),
                blocked: s.has_other_players().then_some(OTHER_PLAYERS),
            }
        });
        Page {
            email: self.account.as_ref().map(|a| a.email.clone()),
            status,
            settings,
            listed: self.listed,
            games: games.collect(),
            local: local.map(|m| LocalRow {
                turn: m.turn,
                name: account::peoples_label(&CloudSave {
                    campaign: m.campaign.clone(),
                    revision: None,
                    turn: m.turn,
                    saved_ms: m.when(),
                    label: m.label.clone(),
                    faction: m.faction.clone().unwrap_or_default(),
                }),
            }),
            offer: self.offer(),
        }
    }
}

/// `open_file`'s reason in the words of a synced game (no file was chosen).
pub fn open_error(reason: &str) -> String {
    match reason {
        savefile::OTHER_PLAYERS_MESSAGE => OTHER_PLAYERS.into(),
        savefile::NEWER_FORMAT_MESSAGE => OTHER_VERSION.into(),
        r if r.starts_with("This game was saved by ") => {
            r.trim_end_matches(" The file is not changed.").into()
        }
        _ => SAVE_UNREADABLE.into(),
    }
}

/// The accounts and synced games of the app, whose autosaves are in `saves_dir` and whose own files go in
/// `state_dir`. It lives as long as the app. Null if a folder is not text.
///
/// # Safety
/// Both must be valid NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_cloud_new(
    saves_dir: *const c_char,
    state_dir: *const c_char,
) -> *mut Cloud {
    // SAFETY: as the caller promised.
    let dirs = unsafe {
        (
            crate::session::c_dir(saves_dir),
            crate::session::c_dir(state_dir),
        )
    };
    match dirs {
        (Ok(saves), Ok(state)) => Box::into_raw(Box::new(Cloud::new(&saves, &state))),
        _ => std::ptr::null_mut(),
    }
}

/// Answer one request (`Request`). Free the answer with `legatum_engine_free`. Touches no game: any thread, but one
/// call at a time.
///
/// # Safety
/// `cloud` must come from `legatum_cloud_new`; `request` must be a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_cloud_call(
    cloud: *mut Cloud,
    request: *const c_char,
) -> *mut c_char {
    let answer = crate::session::guarded(|| {
        if cloud.is_null() || request.is_null() {
            return Err("no request".into());
        }
        // SAFETY: as the caller promised.
        let (cloud, text) = unsafe { (&mut *cloud, CStr::from_ptr(request)) };
        Ok(cloud.call(text.to_str().unwrap_or("")))
    });
    crate::session::c_text(answer.unwrap_or_else(|_| {
        json!({ "ok": false, "e": "Something went wrong. Try again." }).to_string()
    }))
}
