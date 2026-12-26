//! Watching a game on the native screens (`plans/native-client.md`, Phase 2b; the web's `observer.ts` and the
//! phone's `PlaybackBar.tsx`): every empire is AI, and the session has no seat. It holds no orders and no UI state
//! but the playback's: play or pause, the speed, whose eyes the map is seen through (God view, the whole map with no
//! fog, or one empire's own view), and the turns played so far, to step back through them.
//!
//! The map draws the view this session publishes (`crate::online::publish_view`, under a handle of its own for each
//! perspective), and plays each turn's fights from the events the chosen perspective saw (`crate::playback`). Swift
//! keeps the clock: while playing, it asks for the next turn `next_in_ms` after a snapshot. The rules of the
//! playback (speeds, how long a turn stays, the rows and leaders) are `legatum_client::observer`.

use crate::playback::{self, Playback};
use crate::sound::{self, TurnSound};
use legatum_client::observer::{self, Leader, PerspectiveRow, Speed};
use legatum_core::view::PlayerView;
use legatum_core::{Event, PlayerId};
use legatum_wasm::{Game, PlannedTurn};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::ffi::{CStr, c_char};
use std::thread::JoinHandle;

/// The most turns kept to step back through: each is a whole save (about 1 MB late in a Standard game), so the oldest
/// go first. The web keeps every turn in the browser's memory.
pub const MAX_HISTORY: usize = 40;

/// One turn played: the game at its start, and the turn result that led to it (none for the first kept).
struct Kept {
    save: String,
    result: Option<Value>,
}

/// One request from the observer screen (`{"m": "play", "on": true}`).
#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
pub enum Request {
    Snapshot,
    /// Play or pause.
    Play {
        on: bool,
    },
    /// One turn forward: a kept turn again, or a new one played.
    Step,
    /// One turn back (pauses).
    Back,
    /// The next speed, round to the slowest.
    Speed,
    /// See the map as God view (none) or as one empire.
    Perspective {
        who: Option<u8>,
    },
    /// Reduce Motion: the map shows how fights ended, so nothing waits for them.
    Still {
        on: bool,
    },
}

/// What the observer screen draws.
#[derive(Debug, Serialize)]
pub struct WatchSnapshot {
    /// The turn the map shows (a finished game's: the one it ended on).
    pub turn: u32,
    pub finished: bool,
    /// How the game ended, once it has.
    pub end_line: Option<String>,
    pub playing: bool,
    /// "1×", and what a tap on it changes it to.
    pub speed: &'static str,
    pub next_speed: &'static str,
    pub can_back: bool,
    pub can_forward: bool,
    /// While playing: how long this turn stays before the next is asked for.
    pub next_in_ms: Option<u32>,
    /// Whose eyes the map is seen through, and every choice.
    pub perspective: PerspectiveRow,
    pub perspectives: Vec<PerspectiveRow>,
    /// The empires with the most VP.
    pub leaders: Vec<Leader>,
    /// The map's handle for this view: the map is shown again when it changes.
    pub map: u32,
    /// Why the last request did nothing.
    pub notice: Option<String>,
    pub music: legatum_client::music::MusicChoice,
    /// What the last stepped turn sounds and feels like, in order; empty on non-step requests and at timelapse speed.
    pub feel: Vec<TurnSound>,
}

/// A game every empire of which is AI, being watched.
pub struct ObserverSession {
    game: Game,
    view: PlayerView,
    /// None: God view.
    perspective: Option<PlayerId>,
    /// The handle the map draws `view` under.
    shown: u32,
    /// The turns played, oldest first, and which one the game is at.
    kept: VecDeque<Kept>,
    cursor: usize,
    playing: bool,
    speed: Speed,
    /// The AI's orders for the newest turn, planned on another thread while this one plays.
    planner: Option<JoinHandle<PlannedTurn>>,
    /// How long the fights of the turn on screen play, in ms.
    fights_ms: f64,
    still: bool,
    notice: Option<String>,
    /// Turn feedback beats produced by the last `Step` (cleared on every other request).
    feel: Vec<TurnSound>,
}

impl ObserverSession {
    /// Watch the game GameSetup JSON describes. Every seat must be AI (the New game page's Watch).
    pub fn new(setup_json: &str) -> Result<ObserverSession, String> {
        let game = Game::from_setup_json(setup_json)?;
        if game.first_human().is_some() {
            return Err("Every empire must be AI to watch the game.".into());
        }
        let save = game.save_json();
        let view = game.observer_player_view(0)?;
        let mut session = ObserverSession {
            game,
            view,
            perspective: None,
            shown: crate::next_handle(),
            kept: VecDeque::from([Kept { save, result: None }]),
            cursor: 0,
            playing: false,
            speed: Speed::default(),
            planner: None,
            fights_ms: 0.0,
            still: false,
            notice: None,
            feel: Vec::new(),
        };
        crate::online::publish_view(session.shown, &session.view);
        session.start_planner();
        Ok(session)
    }

    /// The handle of the view the map draws.
    pub fn map_handle(&self) -> u32 {
        self.shown
    }

    pub fn view(&self) -> &PlayerView {
        &self.view
    }

    /// The game's state hash, to check a turn stepped to again is the turn played.
    pub fn hash(&self) -> String {
        self.game.hash()
    }

    pub fn call(&mut self, request: &str) -> Result<WatchSnapshot, String> {
        let request: Request =
            serde_json::from_str(request).map_err(|e| format!("bad request: {e}"))?;
        self.handle(request)?;
        Ok(self.snapshot())
    }

    pub fn handle(&mut self, request: Request) -> Result<(), String> {
        self.feel.clear();
        if !matches!(request, Request::Snapshot) {
            self.notice = None;
        }
        match request {
            Request::Snapshot => {}
            Request::Play { on } => {
                if on && self.at_end() {
                    self.notice = Some("The game is over.".into());
                    self.playing = false;
                } else {
                    self.playing = on;
                    if on {
                        self.start_planner();
                    }
                }
            }
            Request::Step => self.step()?,
            Request::Back => self.back()?,
            Request::Speed => self.speed = self.speed.next(),
            Request::Perspective { who } => self.set_perspective(who.map(PlayerId))?,
            Request::Still { on } => {
                self.still = on;
                if on {
                    self.fights_ms = 0.0;
                }
            }
        }
        Ok(())
    }

    /// The newest turn is on screen and the game is over: nothing comes after it.
    fn at_end(&self) -> bool {
        self.view.finished && self.cursor + 1 >= self.kept.len()
    }

    fn view_for(&self, perspective: Option<PlayerId>) -> Result<PlayerView, String> {
        match perspective {
            None => self.game.observer_player_view(0),
            Some(p) => self.game.player_view(p.0),
        }
    }

    /// The events of a turn result the perspective saw: all of them for God view.
    fn seen(&self, result: &Value) -> Value {
        match self.perspective {
            None => result["events"].clone(),
            Some(p) => result["events_by_player"][p.0.to_string()].clone(),
        }
    }

    /// Plan the AI's orders for the newest turn on another thread, while the one on screen plays.
    fn start_planner(&mut self) {
        if self.planner.is_some() || self.view.finished || self.cursor + 1 < self.kept.len() {
            return;
        }
        let source = self.game.plan_source();
        self.planner = std::thread::Builder::new()
            .name("legatum-observer-plan".into())
            .spawn(move || PlannedTurn::plan(source))
            .ok();
    }

    fn step(&mut self) -> Result<(), String> {
        if self.at_end() {
            self.playing = false;
            return Ok(());
        }
        let result = if self.cursor + 1 < self.kept.len() {
            // A turn already played: the game as it was after it, and its result to play the fights again.
            self.cursor += 1;
            let kept = &self.kept[self.cursor];
            self.game = Game::from_save_json(&kept.save)?;
            kept.result.clone()
        } else {
            if let Some(planned) = self.planner.take().and_then(|t| t.join().ok()) {
                self.game.adopt_planned_turn(planned);
            }
            let result: Value =
                serde_json::from_str(&self.game.end_turn_json("{}")?).map_err(|e| e.to_string())?;
            self.kept.push_back(Kept {
                save: self.game.save_json(),
                result: Some(result.clone()),
            });
            if self.kept.len() > MAX_HISTORY {
                self.kept.pop_front();
            }
            self.cursor = self.kept.len() - 1;
            Some(result)
        };
        let after = self.view_for(self.perspective)?;
        let before = std::mem::replace(&mut self.view, after);
        let (fights, feel) = match &result {
            Some(r) if !self.speed.timelapse() => {
                let seen = self.seen(r);
                let fights = Playback::of(&seen, &before, &self.view);
                let events: Vec<Event> = seen
                    .as_array()
                    .map(|all| {
                        all.iter()
                            .filter_map(|e| serde_json::from_value(e.clone()).ok())
                            .collect()
                    })
                    .unwrap_or_default();
                let feel = sound::observer_turn(&events, Some(&before), &self.view);
                (fights, feel)
            }
            _ => (Playback::default(), Vec::new()),
        };
        self.feel = feel;
        self.fights_ms = if self.still { 0.0 } else { fights.length_ms() };
        crate::online::publish_view(self.shown, &self.view);
        playback::publish(self.shown, fights);
        if self.view.finished {
            self.playing = false;
        } else if self.playing {
            self.start_planner();
        }
        Ok(())
    }

    fn back(&mut self) -> Result<(), String> {
        self.playing = false;
        if self.cursor == 0 {
            return Ok(());
        }
        self.cursor -= 1;
        self.game = Game::from_save_json(&self.kept[self.cursor].save)?;
        // The plan was for the newest turn: it is no use here.
        self.planner = None;
        self.fights_ms = 0.0;
        self.view = self.view_for(self.perspective)?;
        crate::online::publish_view(self.shown, &self.view);
        Ok(())
    }

    fn set_perspective(&mut self, who: Option<PlayerId>) -> Result<(), String> {
        if who == self.perspective {
            return Ok(());
        }
        if let Some(p) = who
            && !self.view.players.iter().any(|q| q.id == p)
        {
            return Err(format!("there is no empire {}", p.0));
        }
        self.view = self.view_for(who)?;
        self.perspective = who;
        // A new handle: the map opens on the new view (on that empire's capital), with no fights from another view.
        crate::online::forget_view(self.shown);
        playback::forget(self.shown);
        self.shown = crate::next_handle();
        self.fights_ms = 0.0;
        crate::online::publish_view(self.shown, &self.view);
        Ok(())
    }

    pub fn snapshot(&self) -> WatchSnapshot {
        let view = &self.view;
        let perspectives = observer::perspective_rows(view, self.perspective);
        let perspective = perspectives
            .iter()
            .find(|r| r.on)
            .cloned()
            .unwrap_or_else(|| perspectives[0].clone());
        WatchSnapshot {
            turn: observer::end_turn(view),
            finished: view.finished,
            end_line: observer::end_line(view),
            playing: self.playing,
            speed: self.speed.label(),
            next_speed: self.speed.next().label(),
            can_back: self.cursor > 0,
            can_forward: !self.at_end(),
            next_in_ms: self
                .playing
                .then(|| observer::step_delay_ms(self.speed, self.fights_ms)),
            perspective,
            perspectives,
            leaders: observer::leaders(view),
            map: self.shown,
            notice: self.notice.clone(),
            music: legatum_client::music::music_for_view(view),
            feel: self.feel.clone(),
        }
    }

    /// Block until the AI's plan for the newest turn is ready (tests).
    pub fn wait_for_plan(&self) {
        while self.planner.as_ref().is_some_and(|t| !t.is_finished()) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

impl Drop for ObserverSession {
    fn drop(&mut self) {
        // A plan still running finishes on its own and is dropped.
        crate::online::forget_view(self.shown);
        playback::forget(self.shown);
    }
}

fn guarded<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        Err(format!(
            "internal error: {}",
            legatum_wasm::panic_message(&*payload)
        ))
    })
}

fn c_text(text: String) -> *mut c_char {
    // JSON escapes control characters, so the text holds no NUL byte.
    std::ffi::CString::new(text).unwrap_or_default().into_raw()
}

/// Watch a game from GameSetup JSON in which every seat is AI. Null on failure, with the reason in `*error`.
///
/// # Safety
/// `setup_json` must be a valid NUL-terminated string; `error` null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_observer_new(
    setup_json: *const c_char,
    error: *mut *mut c_char,
) -> *mut ObserverSession {
    let made = guarded(|| {
        if setup_json.is_null() {
            return Err("no setup".into());
        }
        // SAFETY: the caller passes a valid NUL-terminated string.
        let text = unsafe { CStr::from_ptr(setup_json) }
            .to_str()
            .map_err(|_| "setup is not UTF-8".to_string())?;
        ObserverSession::new(text)
    });
    match made {
        Ok(session) => Box::into_raw(Box::new(session)),
        Err(e) => {
            if !error.is_null() {
                // SAFETY: the caller passes a writable pointer or null.
                unsafe { *error = c_text(e) };
            }
            std::ptr::null_mut()
        }
    }
}

/// Answer one request (`{"m": "step"}`) with `{"ok": true, "v": snapshot}` or `{"ok": false, "e": message}`. Free
/// the answer with `legatum_engine_free`.
///
/// # Safety
/// `observer` must come from `legatum_observer_new` and not be freed; `request` a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_observer_call(
    observer: *mut ObserverSession,
    request: *const c_char,
) -> *mut c_char {
    let answer = guarded(|| {
        if observer.is_null() || request.is_null() {
            return Err("no session or request".into());
        }
        // SAFETY: the caller passes a live session and a valid NUL-terminated string.
        let (session, text) = unsafe { (&mut *observer, CStr::from_ptr(request)) };
        let text = text
            .to_str()
            .map_err(|_| "bad request: not UTF-8".to_string())?;
        session
            .call(text)
            .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
    });
    c_text(
        match answer {
            Ok(v) => json!({ "ok": true, "v": v }),
            Err(e) => json!({ "ok": false, "e": e }),
        }
        .to_string(),
    )
}

/// Stop watching and close the game.
///
/// # Safety
/// `observer` must come from `legatum_observer_new`, and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legatum_observer_free(observer: *mut ObserverSession) {
    if !observer.is_null() {
        // SAFETY: the pointer came from `Box::into_raw` in `legatum_observer_new`.
        drop(unsafe { Box::from_raw(observer) });
    }
}
