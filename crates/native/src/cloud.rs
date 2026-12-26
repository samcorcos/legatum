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
//! The autosaves keep only two games, so they are told which games have something unsent (`saves::protect`), and keep
//! the newest turn of those too, also when the classic screens write them.
//!
//! One call at a time (the app holds a lock). A turn is marked as soon as it is kept, without waiting for a request
//! under way, so a `Mark` or `Opened` may come between any request and its answer.

use crate::saves::{self, SaveMeta};
use legatum_client::account::{self, Account, CloudSave};
use legatum_client::savefile;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cmp::Ordering;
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
/// The games the server keeps for an account: the oldest go first. Must match `MAX_CLOUD_SAVES` in
/// `infra/accounts/src/index.ts` (10 unless set), or `drop_deleted` takes a game pushed out for one removed.
const SERVER_KEEPS: usize = 10;
/// The most bytes read of any answer but a save.
const MAX_REPLY_BYTES: usize = 256 << 10;

const FAILED: &str = "Something went wrong. Try again.";
const SESSION_ENDED: &str = "You were signed out. Sign in again.";
/// TS `resumeCloudSave`, and TitleScreen on a phone, whose title has no Sign in button.
const OPEN_EXPIRED: &str = "You were signed out. Sign in again to open your synced games.";
const OPEN_EXPIRED_TITLE: &str =
    "You were signed out. Sign in again in Settings to open your synced games.";
const DELETE_EXPIRED: &str = "You were signed out. Sign in again to delete your account.";
const MAYBE_DELETED: &str = "You have been signed out. Your account may already be deleted.";
const DELETE_UNCONFIRMED: &str =
    "We could not confirm your account was deleted. Check your connection and try again.";
/// TS TitleScreen, which adds that the game is still in the account: it may have been removed on another device.
const LOCAL_INSTEAD: &str =
    "Could not download your synced game. Continue opens this phone's save.";
const DOWNLOAD_FAILED: &str =
    "Could not download your synced game. Check your connection and try again.";
const SAVE_UNREADABLE: &str =
    "Your synced game could not be read. Try the device you last played it on.";
const OTHER_VERSION: &str =
    "This synced game was made by a different version of Legatum and can't be loaded.";
const OTHER_PLAYERS: &str =
    "This game has other players. Choose it on Account, then tap Host turn.";
const REMOVE_FAILED: &str = "Could not remove this synced game. Try again in a moment.";
const DELETE_FAILED: &str = "Could not delete your account. Try again.";
const NOT_REFRESHED: &str = "Could not refresh";
const SYNC_FIRST: &str = "Sync your current game first, or you can't open it again here.";
const MAY_NOT_REOPEN: &str = "You may not be able to open your current game again here.";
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
    List {
        /// Leave the games the server refused for later: asked before every upload, not by the player.
        #[serde(default)]
        keep_held: bool,
    },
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
    /// The player's Sync on a game of `Page::local` (the first, if none is named).
    SyncLocal {
        #[serde(default)]
        campaign: Option<String>,
    },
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
        /// No answer came, and the request cannot have reached the server.
        #[serde(default)]
        never_left: bool,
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
    /// The account the player asked to delete, when no certain answer came: it may be gone (`session_over`).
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
    /// Its synced copy was removed while this phone had unsent turns: they are kept, and go up only if the player syncs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    removed: bool,
}

impl Game {
    fn unsent(&self) -> bool {
        self.pending.is_some() || self.sending.is_some()
    }

    /// The server no longer has the game.
    fn take_off(&mut self) {
        self.revision = None;
        self.sending = None;
        self.pending = Some(Pending::default());
        self.removed = true;
    }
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
    /// With the turn, how the list shows that the server kept this very upload.
    #[serde(default)]
    saved_ms: i64,
    faction: String,
}

/// What the Account page, Settings' row and the title's Continue show.
#[derive(Debug, PartialEq, Serialize)]
pub struct Page {
    pub email: Option<String>,
    /// Under the title: "Synced", "Syncing…", "Offline", "Could not refresh" or "1 game not synced".
    pub status: String,
    /// Under the email on Settings' row.
    pub settings: String,
    pub listed: bool,
    pub games: Vec<GameRow>,
    /// Games only this phone has, each with its Sync.
    pub local: Vec<LocalRow>,
    pub offer: Option<Offer>,
    /// A newer synced turn held back from Continue because this phone's newest game has orders not ended yet.
    pub held_offer: Option<String>,
    /// What to say before another game is opened, when this phone's newest one could not be opened again here.
    pub strands: Option<&'static str>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct GameRow {
    pub campaign: String,
    pub name: String,
    pub turn: u32,
    /// "3690 BC · Today", or that this phone has a turn of it that is not synced.
    pub detail: String,
    /// What opening it costs, when this phone has the same game at that turn or a later one, or never synced.
    pub forecast: Option<String>,
    /// It is the newest game on this phone, so opening it takes that one's place.
    pub newest_here: bool,
    /// It has other human players: it is hosted online (Multiplayer's Host a saved game), not opened.
    pub host: bool,
    /// What its × says once tapped, on a row that tells the player to remove it: the turn the account then loses.
    pub removal: Option<String>,
}

/// A game on this phone that the account does not have.
#[derive(Debug, PartialEq, Serialize)]
pub struct LocalRow {
    pub campaign: String,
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
    /// The last try to read the list worked: otherwise an empty `list` does not mean there are none.
    listed: bool,
    /// The server could not be reached last time.
    offline: bool,
    /// The server answered the last request for the list with something else.
    unrefreshed: bool,
    /// The game being downloaded, and the revision it was listed at then: a list read since may name a later one.
    downloading: Option<(String, Option<u64>)>,
    /// The account whose session ended while it was not known whether it was deleted.
    doubted: Option<Account>,
    /// Games not to try again until the next list or the next turn: the server refused them, or they cannot be sent.
    held: BTreeSet<String>,
    /// Games whose turns here the server refused for others it has: removing its copy lets these be synced.
    refused: BTreeSet<String>,
    /// Synced games that did not open: Continue does not offer them again.
    failed: BTreeSet<(String, Option<u64>)>,
    /// Whether the game being downloaded has arrived.
    arrived: bool,
    /// Continue's downloads that failed in a row: the second hands Continue to this phone's own game.
    lost_downloads: u32,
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
        let cloud = Cloud {
            saves: saves.into(),
            dir: dir.into(),
            ledger,
            account: None,
            list: Vec::new(),
            listed: false,
            offline: false,
            unrefreshed: false,
            downloading: None,
            doubted: None,
            held: BTreeSet::new(),
            refused: BTreeSet::new(),
            failed: BTreeSet::new(),
            arrived: false,
            lost_downloads: 0,
        };
        let _ = cloud.protect();
        cloud
    }

    /// Tell the autosaves which games they must not drop.
    fn protect(&self) -> Result<(), String> {
        let unsent = self.ledger.games.iter().filter(|g| g.unsent());
        let unsent: Vec<&str> = unsent.map(|g| g.campaign.as_str()).collect();
        saves::protect(&self.saves, &unsent)
    }

    fn write(&mut self) -> Result<(), String> {
        let excess = self.ledger.games.len().saturating_sub(MAX_GAMES);
        for game in self.ledger.games.drain(..excess).collect::<Vec<_>>() {
            self.drop_sending(&game.campaign);
        }
        self.protect()?;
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
        self.unrefreshed = false;
        self.held.clear();
        self.refused.clear();
        self.failed.clear();
        self.lost_downloads = 0;
        self.downloading = None;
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

    /// The games that belong to the account signed in.
    fn games(&self) -> impl Iterator<Item = &Game> {
        let id = self.account.as_ref().map(|a| a.id.as_str());
        let games = self.ledger.games.iter();
        games.filter(move |g| Some(g.account.as_str()) == id)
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
                removed: false,
            });
        }
        Ok(self.mine(campaign))
    }

    /// This phone's newest turn of a game.
    fn newest_turn(&self, campaign: &str) -> Option<SaveMeta> {
        saves::game_turns(&self.saves, campaign).into_iter().next()
    }

    /// Put a save the server confirmed in the list.
    fn relist(&mut self, save: CloudSave) {
        self.list.retain(|s| s.campaign != save.campaign);
        self.list.insert(0, save);
        self.sort_list();
    }

    /// Last played first (TS `updateSnapshot`): the server lists by upload time, and an old turn can arrive late.
    fn sort_list(&mut self) {
        self.list.sort_by_key(|s| std::cmp::Reverse(s.saved_ms));
    }

    /// The peoples of a listed game; when the server has none, those of this phone's copy, before the players' names.
    fn name(&self, save: &CloudSave) -> String {
        let mut save = save.clone();
        if save.faction.is_empty() {
            let here = self.newest_turn(&save.campaign).and_then(|m| m.faction);
            save.faction = here.unwrap_or_default();
        }
        account::peoples_label(&save)
    }

    /// Every answer to a signed-in request comes here first. 401: the session is over, and this is what to tell the
    /// app. Any other answer shows that the session works, so the account was not deleted.
    fn ended(&mut self, status: u16) -> Option<Value> {
        if status == 401 {
            return Some(self.session_over(SESSION_ENDED));
        }
        if (200..500).contains(&status) && self.maybe_deleted() {
            self.ledger.deleting = None;
            let _ = self.write();
        }
        None
    }

    /// The session is over: the app drops the token. That does not show whether the account was deleted, so what was
    /// not sent stays for the next sign-in to it.
    fn session_over(&mut self, why: &str) -> Value {
        let doubt = self.maybe_deleted();
        let account = self.account.take();
        self.set_account(None);
        if doubt {
            self.doubted = account;
        }
        json!({ "signed_out": true, "error": if doubt { MAYBE_DELETED } else { why } })
    }

    /// Whether the player asked to delete this account and got no certain answer.
    fn maybe_deleted(&self) -> bool {
        let id = self.account.as_ref().map(|a| &a.id);
        id.is_some() && self.ledger.deleting.as_ref() == id
    }

    /// A deleted account: nothing on this phone names it any more, and its games here stay. The server has done it, so
    /// a phone that cannot write only keeps the ids.
    fn forget_account(&mut self, id: &str) {
        for game in self.ledger.games.iter().filter(|g| g.account == id) {
            self.drop_sending(&game.campaign);
        }
        self.ledger.games.retain(|g| g.account != id);
        if self.ledger.deleting.as_deref() == Some(id) {
            self.ledger.deleting = None;
        }
        let _ = self.write();
    }

    /// Answer one request: `{"ok": true, "v": …}` or `{"ok": false, "e": the player's line}`.
    pub fn call(&mut self, request: &str) -> String {
        let answer = serde_json::from_str::<Request>(request)
            .map_err(|_| FAILED.to_string())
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
                        let says =
                            account::error_message(&body, "Could not verify that code. Try again.");
                        // As the page's button has it.
                        return Err(says.replace("Request a new code.", "Send a new code."));
                    }
                }
                let (token, account) =
                    account::read_session(&body).ok_or(account::UNEXPECTED_REPLY)?;
                self.set_account(Some(account.clone()));
                // A new session for the account it was: not deleted. A new account for the same address: deleted.
                if self.maybe_deleted() {
                    self.ledger.deleting = None;
                    let _ = self.write();
                }
                if let Some(old) = self.doubted.take()
                    && old.email == account.email
                    && old.id != account.id
                {
                    self.forget_account(&old.id);
                }
                Ok(json!({ "token": token, "id": account.id, "email": account.email }))
            }
            Request::List { keep_held } => {
                self.account_id()?;
                if !keep_held {
                    self.held.clear();
                    self.lost_downloads = 0;
                }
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
            Request::SyncLocal { campaign } => {
                let mut local = self.only_local().into_iter();
                let local = local.find(|m| campaign.as_ref().is_none_or(|c| *c == m.campaign));
                let local = local.ok_or(SYNC_FAILED)?;
                // The player asks, so one the server refused before goes at once.
                self.held.remove(&local.campaign);
                let game = self.claim(&local.campaign)?.ok_or(SYNC_FAILED)?;
                game.removed = false;
                if !game.unsent() {
                    game.pending = Some(Pending::default());
                }
                self.write().map_err(|_| SYNC_FAILED.to_string())?;
                Ok(json!({ "campaign": local.campaign }))
            }
            Request::LocalSynced { campaign }
                if self.games().any(|g| g.campaign == campaign && g.unsent()) =>
            {
                Err(SYNC_FAILED.into())
            }
            Request::LocalSynced { .. } => done,
            Request::Download { campaign } => {
                self.account_id()?;
                let save = self.list.iter().find(|s| s.campaign == campaign);
                let save = save.ok_or(DOWNLOAD_FAILED)?;
                self.downloading = Some((campaign, save.revision));
                self.arrived = false;
                let mut request = http("GET", format!("/v1/saves/{}", save.campaign), true);
                request.max_bytes = MAX_SAVE_BYTES;
                value(request)
            }
            Request::Downloaded { status: 401 } => {
                let mut over = self.session_over(OPEN_EXPIRED);
                if over["error"] == OPEN_EXPIRED {
                    over["title"] = OPEN_EXPIRED_TITLE.into();
                }
                Ok(over)
            }
            Request::Downloaded { status } => {
                self.ended(status);
                if !ok(status) {
                    return Err(DOWNLOAD_FAILED.into());
                }
                self.arrived = true;
                done
            }
            Request::Opened { campaign, ok } => self.opened(&campaign, ok),
            Request::Remove { campaign } => {
                self.account_id()?;
                if !account::is_id(&campaign) {
                    return Err(REMOVE_FAILED.into());
                }
                value(http("DELETE", format!("/v1/saves/{campaign}"), true))
            }
            Request::Removed { campaign, status } => match self.ended(status) {
                Some(over) => Ok(over),
                None if ok(status) => {
                    // The game on this phone stays, and is not synced again unasked.
                    if self.mine(&campaign).is_some() {
                        self.off_server(&campaign);
                    }
                    self.list.retain(|s| s.campaign != campaign);
                    // The server has done it, whether or not this can be written.
                    let _ = self.write();
                    done
                }
                None => Err(REMOVE_FAILED.into()),
            },
            Request::SignOut => {
                self.set_account(None);
                value(http("POST", "/v1/auth/sign-out", true))
            }
            Request::DeleteAccount => {
                self.account_id()?;
                value(http("DELETE", "/v1/account", true))
            }
            Request::AccountDeleted {
                status,
                body,
                never_left,
            } => match status {
                401 => Ok(self.session_over(DELETE_EXPIRED)),
                s if ok(s) => {
                    let id = self.account_id()?.to_string();
                    self.set_account(None);
                    self.forget_account(&id);
                    Ok(json!({ "signed_out": true }))
                }
                0 if never_left => Err(account::UNREACHABLE.into()),
                // No certain answer: it may be done.
                0 | 500.. => {
                    self.ledger.deleting = self.account.as_ref().map(|a| a.id.clone());
                    let _ = self.write();
                    Err(DELETE_UNCONFIRMED.into())
                }
                _ => {
                    self.ended(status);
                    Err(account::error_message(&body, DELETE_FAILED))
                }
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
        if let Some(over) = self.ended(status) {
            return Ok(over);
        }
        let Some(saves) = ok(status).then(|| account::read_saves(body)).flatten() else {
            self.offline = status == 0;
            self.unrefreshed = !self.offline;
            self.listed = false;
            return Ok(json!({ "stop": true }));
        };
        self.offline = false;
        self.unrefreshed = false;
        self.listed = true;
        self.list = saves;
        self.sort_list();
        self.drop_deleted(body);
        self.hold_unplaced();
        Ok(json!({}))
    }

    /// A listed game that this phone has turns of but no revision for is another device's copy, and an upload that
    /// names no revision could replace it. Unless it is this phone's own first upload, whose answer was lost.
    fn unplaced(&self, g: &Game) -> bool {
        let own = |s: &CloudSave| {
            let sent = g.sending.as_ref();
            sent.is_some_and(|x| (x.turn, x.saved_ms) == (s.turn, s.saved_ms))
        };
        let mut list = self.list.iter();
        g.revision.is_none() && g.unsent() && list.any(|s| s.campaign == g.campaign && !own(s))
    }

    /// Such a game is a conflict, as if the server had said so.
    fn hold_unplaced(&mut self) {
        let unplaced = self.games().filter(|g| self.unplaced(g));
        for campaign in unplaced.map(|g| g.campaign.clone()).collect::<Vec<_>>() {
            if let Some(game) = self.mine(&campaign) {
                let rewind = game.sending.take().is_some_and(|s| s.rewind);
                game.pending.get_or_insert_default().rewind |= rewind;
            }
            self.drop_sending(&campaign);
            self.held.insert(campaign.clone());
            self.refused.insert(campaign);
            let _ = self.write();
        }
    }

    /// The server no longer has a game of this account. It is no account's now; but with turns here that the server
    /// never had, it stays listed as such, for the player to sync if he wants it back.
    fn off_server(&mut self, campaign: &str) {
        self.drop_sending(campaign);
        self.held.remove(campaign);
        self.refused.remove(campaign);
        let kept = self.newest_turn(campaign).is_some();
        match self.mine(campaign) {
            Some(game) if kept && game.unsent() => game.take_off(),
            _ => self.ledger.games.retain(|g| g.campaign != campaign),
        }
    }

    /// Games the server had and no longer lists were removed on another device. Sending one would bring it back, so
    /// that waits for the player, as after Remove here. A full list says nothing: the server drops the oldest from it.
    fn drop_deleted(&mut self, body: &str) {
        let reply: Value = serde_json::from_str(body).unwrap_or_default();
        let rows = reply["saves"].as_array().map_or(&[][..], |a| a);
        if rows.len() >= SERVER_KEEPS {
            return;
        }
        let here = |c: &str| rows.iter().any(|r| r["campaignId"] == c);
        let gone = self.games().filter(|g| g.revision.is_some());
        let gone = gone.map(|g| g.campaign.clone()).filter(|c| !here(c));
        let gone: Vec<String> = gone.collect();
        if gone.is_empty() {
            return;
        }
        for campaign in &gone {
            self.off_server(campaign);
        }
        let _ = self.write();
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
            .filter(|g| g.account == id && g.unsent() && !g.removed && !self.unplaced(g))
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

    /// Write a game's newest kept turn to its `.sending` file. False if there is none, or it cannot be sent.
    fn prepare(&mut self, campaign: &str, rewind: bool) -> Result<bool, String> {
        let kept = self.newest_turn(campaign);
        // Unreadable, or bigger than the server takes: it stays unsent, and visible as such.
        let stuck = kept.is_some();
        let packed = match kept.and_then(|m| Some((saves::read(&self.saves, &m).ok()?, m))) {
            Some((text, meta)) if text.len() <= MAX_SAVE_BYTES => {
                Some((gzip(&text)?, meta)).filter(|(bytes, _)| bytes.len() <= MAX_GZIP_SAVE_BYTES)
            }
            _ => None,
        };
        let sending = match packed {
            Some((bytes, meta)) => {
                fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
                saves::write_atomic(&self.sending_file(campaign), &bytes)?;
                Some((
                    meta.turn,
                    meta.when(),
                    ascii(meta.faction.as_deref().unwrap_or("")),
                ))
            }
            None => None,
        };
        if stuck && sending.is_none() {
            self.held.insert(campaign.into());
        }
        let game = self.mine(campaign).expect("the caller found it");
        game.pending = (stuck && sending.is_none()).then_some(Pending { rewind });
        game.sending = sending.map(|(turn, saved_ms, faction)| Sending {
            base: game.revision,
            rewind,
            turn,
            saved_ms,
            faction,
        });
        let prepared = game.sending.is_some();
        self.write()?;
        Ok(prepared)
    }

    fn sent(&mut self, campaign: &str, status: u16, body: &str) -> Result<Value, String> {
        if let Some(over) = self.ended(status) {
            return Ok(over);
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
        // Removed on another device: as `drop_deleted`, which a full list or an older one keeps from seeing it.
        if status == 409 && reply["reason"] == "deleted" {
            self.offline = false;
            self.off_server(campaign);
            self.list.retain(|s| s.campaign != campaign);
            self.write()?;
            return Ok(json!({}));
        }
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
                if status == 409 {
                    self.refused.insert(campaign.into());
                }
                self.offline = false;
                false
            }
            // No answer, or one that says nothing certain: the same bytes go again later.
            _ => {
                self.offline = status == 0;
                return Ok(json!({ "stop": true }));
            }
        };
        if let Some(game) = self.mine(campaign) {
            game.sending = None;
        }
        self.drop_sending(campaign);
        self.write()?;
        if settled {
            self.refused.remove(campaign);
            self.offline = false;
            if let Some(save) = save {
                self.relist(save);
            }
        }
        Ok(json!({}))
    }

    /// A downloaded game was opened (`legatum_client_open_synced`): this phone's copy now goes on from the server's.
    fn opened(&mut self, campaign: &str, ok: bool) -> Result<Value, String> {
        if !account::is_id(campaign) {
            return Ok(json!({}));
        }
        let asked = self.downloading.take().filter(|(c, _)| c == campaign);
        let revision = asked.and_then(|(_, revision)| revision);
        if !ok && self.arrived {
            self.failed.insert((campaign.into(), revision));
            return Ok(json!({}));
        }
        if !ok {
            // It never arrived, so Continue keeps it, to try again.
            self.lost_downloads += 1;
            let instead = self.local_takes_over().then_some(LOCAL_INSTEAD);
            return Ok(json!({ "instead": instead }));
        }
        self.lost_downloads = 0;
        let id = self.account_id()?.to_string();
        self.ledger.games.retain(|g| g.campaign != campaign);
        self.ledger.games.push(Game {
            campaign: campaign.into(),
            account: id,
            revision,
            pending: None,
            sending: None,
            removed: false,
        });
        self.held.remove(campaign);
        self.refused.remove(campaign);
        self.drop_sending(campaign);
        self.write()?;
        Ok(json!({}))
    }

    /// The newest game this phone keeps, if these screens can play it: not one with other human players.
    fn newest_here(&self) -> Option<SaveMeta> {
        saves::latest(&self.saves).filter(|m| m.humans.is_none_or(|n| n < 2))
    }

    /// The newest game this phone keeps, when no account has it (TS `findImportableLocalSave`).
    fn unclaimed(&self) -> Option<SaveMeta> {
        self.newest_here()
            .filter(|m| !self.ledger.games.iter().any(|g| g.campaign == m.campaign))
    }

    fn listed_turn(&self, campaign: &str) -> Option<u32> {
        let save = self.list.iter().find(|s| s.campaign == campaign);
        save.map(|s| s.turn)
    }

    /// The games the account does not have: that one, and its own with something unsent and no synced copy.
    fn only_local(&self) -> Vec<SaveMeta> {
        if self.account.is_none() {
            return self.unclaimed().into_iter().collect();
        }
        let unlisted = self
            .games()
            .filter(|g| g.unsent() && !self.list.iter().any(|s| s.campaign == g.campaign));
        let unlisted = unlisted.filter_map(|g| self.newest_turn(&g.campaign));
        let unclaimed = self
            .unclaimed()
            .filter(|m| self.listed_turn(&m.campaign).is_none());
        unclaimed.into_iter().chain(unlisted).collect()
    }

    /// Whether the Account page can open the game as this phone has it.
    fn reopens(&self, campaign: &str) -> bool {
        let listed = self.list.iter().any(|s| {
            s.campaign == campaign
                && !s.has_other_players()
                && !self.failed.contains(&(s.campaign.clone(), s.revision))
        });
        listed && self.games().any(|g| g.campaign == campaign) && !self.only_here(campaign)
    }

    /// Whether opening another game would leave this phone's newest one where nothing here opens it again: the title
    /// opens only the newest, and the Account page only synced ones.
    /// The line tells the player to sync it only when it has a row with Sync.
    fn strands(&self) -> Option<&'static str> {
        let newest = self.newest_here().filter(|m| !self.reopens(&m.campaign))?;
        let mut syncs = self.only_local().into_iter();
        Some(match syncs.any(|m| m.campaign == newest.campaign) {
            true => SYNC_FIRST,
            false => MAY_NOT_REOPEN,
        })
    }

    /// Whether this phone has progress in a game that the server has not confirmed, or may not have.
    fn only_here(&self, campaign: &str) -> bool {
        let game = self.games().find(|g| g.campaign == campaign);
        game.is_some_and(Game::unsent)
            || game.and_then(|g| g.revision).is_none() && self.newest_turn(campaign).is_some()
    }

    /// Whether this phone keeps orders for a turn of the game that it has not ended.
    fn orders_here(&self, campaign: &str) -> bool {
        self.newest_turn(campaign).is_some_and(|m| m.orders)
    }

    /// TS TitleScreen `localTakesOver`: after two failed downloads Continue opens this phone's own game, if it can.
    fn local_takes_over(&self) -> bool {
        self.lost_downloads >= 2 && self.newest_here().is_some()
    }

    /// TS TitleScreen `newestCloud`: the synced game Continue opens when it is newer than what this phone keeps.
    /// Never one that would drop progress or orders only this phone has, or `strands` a game: the Account page says what
    /// that costs. The next one that costs nothing is taken instead.
    fn offer(&self) -> Option<Offer> {
        if self.local_takes_over() {
            return None;
        }
        let top = self.list.iter().find(|s| {
            !s.has_other_players()
                && !self.failed.contains(&(s.campaign.clone(), s.revision))
                && !self.only_here(&s.campaign)
                && !self.orders_here(&s.campaign)
        })?;
        let newer = match saves::latest(&self.saves) {
            None => true,
            Some(local) if local.campaign == top.campaign => {
                let known = self.games().find(|g| g.campaign == top.campaign);
                match (top.revision, known.and_then(|g| g.revision)) {
                    (Some(t), Some(k)) => t > k,
                    _ => {
                        top.turn > local.turn
                            || (top.turn == local.turn && top.saved_ms > local.when())
                    }
                }
            }
            // The Account page opens the phone's game again as it was synced, so without its orders.
            Some(local) => top.saved_ms > local.when() && !local.orders && self.strands().is_none(),
        };
        newer.then(|| Offer {
            campaign: top.campaign.clone(),
            name: self.name(top),
            turn: top.turn,
        })
    }

    /// A newer synced turn held back from Continue because this phone's newest game has orders not ended yet.
    fn held_offer(&self) -> Option<String> {
        if self.local_takes_over() || self.offer().is_some() {
            return None;
        }
        let local = self.newest_here().filter(|m| m.orders)?;
        if let Some(same) = self.list.iter().find(|s| {
            s.campaign == local.campaign
                && !s.has_other_players()
                && !self.failed.contains(&(s.campaign.clone(), s.revision))
                && !self.only_here(&s.campaign)
        }) {
            let known = self.games().find(|g| g.campaign == same.campaign);
            let newer = match (same.revision, known.and_then(|g| g.revision)) {
                (Some(t), Some(k)) => t > k,
                _ => {
                    same.turn > local.turn
                        || (same.turn == local.turn && same.saved_ms > local.when())
                }
            };
            if newer {
                return Some(if same.turn == local.turn {
                    format!(
                        "A newer turn {} is synced. Open it in Settings, under Account.",
                        same.turn
                    )
                } else {
                    format!(
                        "Turn {} is synced. Open it in Settings, under Account.",
                        same.turn
                    )
                });
            }
        }
        let top = self.list.iter().find(|s| {
            s.campaign != local.campaign
                && !s.has_other_players()
                && !self.failed.contains(&(s.campaign.clone(), s.revision))
                && !self.only_here(&s.campaign)
                && !self.orders_here(&s.campaign)
        })?;
        (top.saved_ms > local.when() && self.strands().is_none()).then(|| {
            format!(
                "{} · Turn {} is synced. Open it in Settings, under Account.",
                self.name(top),
                top.turn
            )
        })
    }

    pub fn page(&self, now_ms: i64, utc_offset_s: i32, syncing: bool) -> Page {
        let local = self.only_local();
        const KEPT: &str = "Your games are kept across devices";
        // While the server cannot be reached, only what it will not take is more than "Offline".
        let unsent = self.games().filter(|g| g.unsent() && !g.removed);
        let stuck = unsent.filter(|g| !self.offline || self.held.contains(&g.campaign));
        let stuck = stuck.count();
        let left = self.games().filter(|g| g.removed).count()
            + usize::from(
                self.unclaimed()
                    .is_some_and(|m| self.listed_turn(&m.campaign).is_none_or(|t| m.turn > t)),
            );
        let waiting = match stuck + left {
            1 => "1 game not synced".to_string(),
            n => format!("{n} games not synced"),
        };
        let (status, settings) = if syncing {
            ("Syncing…".into(), "Syncing…".into())
        } else if stuck > 0 {
            (waiting.clone(), waiting)
        } else if self.offline {
            ("Offline".into(), "Offline".into())
        } else if self.unrefreshed {
            (NOT_REFRESHED.into(), NOT_REFRESHED.into())
        } else if left > 0 {
            (waiting.clone(), waiting)
        } else {
            ("Synced".into(), KEPT.into())
        };
        let newest = saves::latest(&self.saves).map(|m| m.campaign);
        // Removing the synced copy of one of these leaves a row with Sync (`only_local`).
        let unclaimed = self.unclaimed().map(|m| m.campaign);
        let games = self.list.iter().map(|s| {
            let here = self.newest_turn(&s.campaign).map(|m| m.turn);
            let unsynced = here.filter(|h| {
                let game = self.games().find(|g| g.campaign == s.campaign);
                game.is_some_and(Game::unsent) || *h > s.turn && self.only_here(&s.campaign)
            });
            let advised = unsynced.is_some()
                && (self.refused.contains(&s.campaign) || unclaimed.as_ref() == Some(&s.campaign));
            GameRow {
                campaign: s.campaign.clone(),
                name: self.name(s),
                turn: s.turn,
                detail: match unsynced {
                    Some(h) if advised => format!(
                        "Turn {h} here is not synced. To keep it, remove the synced game, then tap Sync."
                    ),
                    Some(h) => format!("Turn {h} on this phone is not synced."),
                    None => format!(
                        "{} · {}",
                        legatum_core::calendar::calendar_label(s.turn),
                        account::saved_day(s.saved_ms, now_ms, utc_offset_s)
                    ),
                },
                forecast: here.and_then(|h| match h.cmp(&s.turn) {
                    Ordering::Greater => Some(savefile::earlier_turn_forecast(
                        s.turn,
                        h,
                        self.orders_here(&s.campaign),
                    )),
                    Ordering::Equal if self.only_here(&s.campaign) => Some(format!(
                        "Turn {h} on this phone is not synced. Opening the synced copy replaces it."
                    )),
                    Ordering::Equal => self.orders_here(&s.campaign).then(|| {
                        format!(
                            "Turn {h} opens as it was synced. Orders you gave on this phone are lost."
                        )
                    }),
                    Ordering::Less if self.only_here(&s.campaign) => Some(format!(
                        "Turn {h} on this phone is not synced. Opening turn {} replaces it.",
                        s.turn
                    )),
                    Ordering::Less => self.orders_here(&s.campaign).then(|| {
                        format!(
                            "Opening turn {} loses the orders you gave here in turn {h}.",
                            s.turn
                        )
                    }),
                }),
                newest_here: newest.as_ref() == Some(&s.campaign),
                host: s.has_other_players(),
                removal: advised.then(|| {
                    format!(
                        "Tap × again. The synced game at turn {} is removed from your account.",
                        s.turn
                    )
                }),
            }
        });
        Page {
            email: self.account.as_ref().map(|a| a.email.clone()),
            status,
            settings,
            listed: self.listed,
            games: games.collect(),
            local: local
                .into_iter()
                .map(|m| LocalRow {
                    campaign: m.campaign.clone(),
                    turn: m.turn,
                    name: account::peoples_label(&CloudSave {
                        revision: None,
                        turn: m.turn,
                        saved_ms: m.when(),
                        campaign: m.campaign,
                        label: m.label,
                        faction: m.faction.unwrap_or_default(),
                    }),
                })
                .collect(),
            offer: self.offer(),
            held_offer: self.held_offer(),
            strands: self.strands(),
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
    match crate::session::guarded(|| Ok(Cloud::new(&dirs.0?, &dirs.1?))) {
        Ok(cloud) => Box::into_raw(Box::new(cloud)),
        Err(_) => std::ptr::null_mut(),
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
    crate::session::c_text(
        answer.unwrap_or_else(|_| json!({ "ok": false, "e": FAILED }).to_string()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_client::envelope::{EnvelopeInfo, build_envelope};
    use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    struct Sandbox {
        root: PathBuf,
        cloud: Cloud,
    }

    impl Sandbox {
        fn new(name: &str) -> Self {
            let id = NEXT_DIR.fetch_add(1, AtomicOrdering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "legatum-cloud-unit-{name}-{}-{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&root);
            let cloud = Cloud::new(&root.join("Autosaves"), &root.join("Cloud"));
            Self { root, cloud }
        }

        fn saves(&self) -> PathBuf {
            self.root.join("Autosaves")
        }

        fn keep_local(&self, campaign: &str, turn: u32, ms: i64, faction: &str, with_orders: bool) {
            let pending = with_orders.then(|| {
                vec![vec![legatum_core::Order::SkipUnit {
                    unit: legatum_core::UnitId(1),
                }]]
            });
            let text = build_envelope(
                "{}".into(),
                EnvelopeInfo {
                    turn,
                    names: vec!["Player".into()],
                    saved_at_ms: ms,
                    pending_orders: pending,
                    ..Default::default()
                },
            )
            .to_text();
            let meta = SaveMeta {
                campaign: campaign.into(),
                turn,
                saved_at: legatum_client::envelope::iso_timestamp(ms),
                label: "Player".into(),
                faction: Some(faction.into()),
                humans: None,
                orders: false,
                finished: false,
            };
            saves::keep(&self.saves(), &meta, &text).unwrap();
        }

        fn sign_in(&mut self) {
            self.cloud.set_account(Some(Account {
                id: "acc-1".into(),
                email: "a@example.com".into(),
            }));
        }

        fn set_synced(&mut self, campaign: &str, revision: u64, unsent: bool) {
            self.cloud.ledger.games.retain(|g| g.campaign != campaign);
            self.cloud.ledger.games.push(Game {
                campaign: campaign.into(),
                account: "acc-1".into(),
                revision: Some(revision),
                pending: unsent.then(Pending::default),
                sending: None,
                removed: false,
            });
        }

        fn set_list(&mut self, saves: Vec<CloudSave>) {
            self.cloud.listed = true;
            self.cloud.list = saves;
            self.cloud.sort_list();
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn listed(campaign: &str, turn: u32, revision: u64, ms: i64, faction: &str) -> CloudSave {
        CloudSave {
            campaign: campaign.into(),
            revision: Some(revision),
            turn,
            saved_ms: ms,
            label: "Player".into(),
            faction: faction.into(),
        }
    }

    #[test]
    fn same_turn_forecast_warns_only_when_orders_or_unsent_progress_exist() {
        let mut box_ = Sandbox::new("same-turn-forecast");
        box_.sign_in();
        box_.keep_local("c1", 20, 1_000, "Egypt", false);
        box_.set_synced("c1", 2, false);
        box_.set_list(vec![listed("c1", 20, 2, 1_000, "Egypt")]);

        // Synced at the same turn with no orders: opening it loses nothing.
        let page = box_.cloud.page(9_000, 0, false);
        assert_eq!(page.games[0].forecast, None);

        // Orders given on this phone at the same turn: warn that those orders are lost.
        box_.keep_local("c1", 20, 2_000, "Egypt", true);
        let page = box_.cloud.page(9_000, 0, false);
        assert_eq!(
            page.games[0].forecast.as_deref(),
            Some("Turn 20 opens as it was synced. Orders you gave on this phone are lost.")
        );

        // Unsent local turn at the same turn number (even without orders): warn it is replaced.
        box_.keep_local("c1", 20, 3_000, "Egypt", false);
        box_.set_synced("c1", 2, true);
        let page = box_.cloud.page(9_000, 0, false);
        assert_eq!(
            page.games[0].forecast.as_deref(),
            Some("Turn 20 on this phone is not synced. Opening the synced copy replaces it.")
        );
    }

    #[test]
    fn title_held_offer_notice_shows_only_when_orders_hold_back_a_newer_synced_turn() {
        let mut box_ = Sandbox::new("held-offer");
        box_.sign_in();
        box_.keep_local("c1", 20, 1_000, "Egypt", false);
        box_.set_synced("c1", 2, false);
        box_.set_list(vec![listed("c1", 40, 5, 5_000, "Egypt")]);

        // No orders on this phone: Continue offers the newer synced turn directly; no held notice.
        let page = box_.cloud.page(9_000, 0, false);
        assert_eq!(page.offer.as_ref().map(|o| o.turn), Some(40));
        assert_eq!(page.held_offer, None);

        // Orders on this phone while Turn 40 is synced: Continue stays local and shows the notice.
        box_.keep_local("c1", 20, 2_000, "Egypt", true);
        let page = box_.cloud.page(9_000, 0, false);
        assert_eq!(page.offer, None);
        assert_eq!(
            page.held_offer.as_deref(),
            Some("Turn 40 is synced. Open it in Settings, under Account.")
        );

        // Newer synced revision at the same turn while orders exist on this phone.
        box_.set_list(vec![listed("c1", 20, 3, 5_000, "Egypt")]);
        let page = box_.cloud.page(9_000, 0, false);
        assert_eq!(page.offer, None);
        assert_eq!(
            page.held_offer.as_deref(),
            Some("A newer turn 20 is synced. Open it in Settings, under Account.")
        );

        // Same revision (no newer synced turn): no notice.
        box_.set_list(vec![listed("c1", 20, 2, 1_000, "Egypt")]);
        let page = box_.cloud.page(9_000, 0, false);
        assert_eq!(page.offer, None);
        assert_eq!(page.held_offer, None);

        // Different synced game is newer while this phone's game has orders: name the other game.
        box_.set_list(vec![
            listed("c1", 20, 2, 1_000, "Egypt"),
            listed("c2", 15, 1, 6_000, "Rome"),
        ]);
        let page = box_.cloud.page(9_000, 0, false);
        assert_eq!(page.offer, None);
        assert_eq!(
            page.held_offer.as_deref(),
            Some("Rome · Turn 15 is synced. Open it in Settings, under Account.")
        );

        // Unsent local progress (not just orders): no held_offer notice.
        box_.set_synced("c1", 2, true);
        box_.set_list(vec![listed("c1", 40, 5, 5_000, "Egypt")]);
        let page = box_.cloud.page(9_000, 0, false);
        assert_eq!(page.offer, None);
        assert_eq!(page.held_offer, None);
    }
}
