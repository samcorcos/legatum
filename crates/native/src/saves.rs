//! The iPhone app's autosaves (`plans/native-client.md` Phase 2a, PR 6): files in one folder the app gives
//! (Application Support), written by the native game screens after each turn and mirrored from the classic
//! screens' autosaves (the web's `writeAutosave`, posted to the app by `app/src/platform/appSaves.ts`), so
//! Continue on the native title picks up whichever game was played last.
//!
//! Each save is two files: `<campaign>.<turn>.save` (the `legatum-save` envelope's text, exactly as the
//! web's Save to file writes it) and `<campaign>.<turn>.meta.json` (what the title shows: the web's
//! `AutosaveRecord` less its text). A save counts once its meta is written, and each file is written to a
//! temporary name and renamed, so a write cut off part-way never costs a save that was already there.
//!
//! Kept, as the web's `app/src/platform/autosaveStore.ts` keeps them: a game's newest `SLOTS` turns, and
//! none of its turns after the one just written (a line of play the player went back from). Unlike the web,
//! the game before the newest one keeps its turns too (`CAMPAIGNS`): one side's game is never deleted by
//! the other side's, so switching between the classic and the native screens loses nothing.
//!
//! A game with turns the accounts server has not had (`UNSENT`, written by `crate::cloud`) also keeps its newest turn,
//! however many games come after it, whichever side's screens write them.
//!
//! The store touches no game, so any thread may call it; one lock keeps writes and reads in order.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Turns kept per game: the newest, and two to fall back to if it cannot be read.
pub const SLOTS: usize = 3;
/// Games kept: the newest, and the one before it.
pub const CAMPAIGNS: usize = 2;

/// The campaigns that have something to send (`protect`), in the store's own folder.
const UNSENT: &str = "unsent.json";

static LOCK: Mutex<()> = Mutex::new(());

/// What the title shows about a save (TS `AutosaveTurn`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveMeta {
    /// One game's saves share a campaign.
    pub campaign: String,
    pub turn: u32,
    /// ISO time of the save (the envelope's `savedAt`).
    pub saved_at: String,
    /// The players' names, e.g. "Player 1".
    pub label: String,
    /// The human players' peoples, e.g. "Switzerland".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faction: Option<String>,
    /// Human seats in the game, from the save itself (the store sets it): the native screens play only a game
    /// with one, as the web's title only continues such a game locally.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub humans: Option<u32>,
    /// The save holds orders for a turn not ended yet (the store sets it, as `humans`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub orders: bool,
    /// The game is over and its player did not go on after the end: a new game takes its place without asking.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finished: bool,
}

impl SaveMeta {
    pub(crate) fn when(&self) -> i64 {
        legatum_client::envelope::parse_iso_timestamp(&self.saved_at).unwrap_or(0)
    }
}

/// A campaign id becomes part of a file name: the web's are UUIDs, the native screens' `native-` and hex.
fn check_campaign(campaign: &str) -> Result<(), String> {
    let ok = !campaign.is_empty()
        && campaign.len() <= 64
        && campaign
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if ok {
        Ok(())
    } else {
        Err(format!("unusable campaign id {campaign:?}"))
    }
}

fn stem(dir: &Path, campaign: &str, turn: u32) -> PathBuf {
    dir.join(format!("{campaign}.{turn}"))
}

fn with_ext(stem: &Path, ext: &str) -> PathBuf {
    let mut name = stem.as_os_str().to_owned();
    name.push(ext);
    PathBuf::from(name)
}

/// Write `bytes` to `path` by way of a temporary file in the same folder, so a cut-off write leaves the old file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = with_ext(path, ".tmp");
    fs::write(&tmp, bytes).map_err(|e| format!("could not write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("could not keep {}: {e}", path.display()))
}

/// Every complete save in `dir` (those with a readable meta), newest first.
fn list(dir: &Path) -> Vec<SaveMeta> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut metas: Vec<SaveMeta> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".meta.json"))
        .filter_map(|e| fs::read_to_string(e.path()).ok())
        .filter_map(|text| serde_json::from_str::<SaveMeta>(&text).ok())
        .filter(|m| check_campaign(&m.campaign).is_ok())
        .collect();
    metas.sort_by(|a, b| b.when().cmp(&a.when()).then(b.turn.cmp(&a.turn)));
    metas
}

fn remove(dir: &Path, meta: &SaveMeta) {
    let stem = stem(dir, &meta.campaign, meta.turn);
    // The meta first: without it the save no longer counts, whatever happens to the text.
    let _ = fs::remove_file(with_ext(&stem, ".meta.json"));
    let _ = fs::remove_file(with_ext(&stem, ".save"));
}

/// Keep the newest turn of each of these games until the next call, whatever else is kept.
pub(crate) fn protect(dir: &Path, campaigns: &[&str]) -> Result<(), String> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if unsent(dir) == campaigns {
        return Ok(());
    }
    fs::create_dir_all(dir).map_err(|e| format!("could not make {}: {e}", dir.display()))?;
    let text = serde_json::to_string(campaigns).map_err(|e| e.to_string())?;
    write_atomic(&dir.join(UNSENT), text.as_bytes())
}

fn unsent(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join(UNSENT))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Keep one turn's save, then drop what the store no longer keeps (see the module comment).
pub fn keep(dir: &Path, meta: &SaveMeta, text: &str) -> Result<(), String> {
    check_campaign(&meta.campaign)?;
    let envelope = legatum_client::envelope::parse_envelope(text)?;
    let meta = &SaveMeta {
        humans: Some(u32::try_from(envelope.names.len()).unwrap_or(u32::MAX)),
        orders: envelope
            .pending_orders()
            .is_some_and(|seats| seats.iter().any(|seat| !seat.is_empty())),
        ..meta.clone()
    };
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    fs::create_dir_all(dir).map_err(|e| format!("could not make {}: {e}", dir.display()))?;
    let stem = stem(dir, &meta.campaign, meta.turn);
    write_atomic(&with_ext(&stem, ".save"), text.as_bytes())?;
    let meta_text = serde_json::to_string(meta).map_err(|e| e.to_string())?;
    write_atomic(&with_ext(&stem, ".meta.json"), meta_text.as_bytes())?;

    // Newest first; the game just written is the newest, so it is counted first.
    let mut games: Vec<(&str, usize)> = vec![(meta.campaign.as_str(), 0)];
    let all = list(dir);
    let unsent = unsent(dir);
    for m in &all {
        if m.campaign == meta.campaign && m.turn > meta.turn {
            remove(dir, m);
            continue;
        }
        let index = match games.iter().position(|(c, _)| *c == m.campaign) {
            Some(i) => i,
            None => {
                games.push((&m.campaign, 0));
                games.len() - 1
            }
        };
        games[index].1 += 1;
        let slots = match index {
            0..CAMPAIGNS => SLOTS,
            _ => usize::from(unsent.contains(&m.campaign)),
        };
        if games[index].1 > slots {
            remove(dir, m);
        }
    }
    Ok(())
}

/// The newest save, if any.
pub fn latest(dir: &Path) -> Option<SaveMeta> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    list(dir).into_iter().next()
}

/// The newest game's saves, newest first: what Continue tries, in order.
pub fn newest_game(dir: &Path) -> Vec<SaveMeta> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let all = list(dir);
    let Some(campaign) = all.first().map(|m| m.campaign.clone()) else {
        return Vec::new();
    };
    all.into_iter().filter(|m| m.campaign == campaign).collect()
}

/// One game's kept turns, newest first: what "Load an earlier turn" lists.
pub fn game_turns(dir: &Path, campaign: &str) -> Vec<SaveMeta> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut turns: Vec<SaveMeta> = list(dir)
        .into_iter()
        .filter(|m| m.campaign == campaign)
        .collect();
    turns.sort_by_key(|m| std::cmp::Reverse(m.turn));
    turns
}

/// One save's text.
pub fn read(dir: &Path, meta: &SaveMeta) -> Result<String, String> {
    check_campaign(&meta.campaign)?;
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = with_ext(&stem(dir, &meta.campaign, meta.turn), ".save");
    fs::read_to_string(&path).map_err(|e| format!("could not read {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_client::envelope::{EnvelopeInfo, build_envelope};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("legatum-saves-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn save(dir: &Path, campaign: &str, turn: u32, ms: i64) {
        let text = build_envelope(
            "{}".into(),
            EnvelopeInfo {
                turn,
                names: vec!["Player 1".into()],
                saved_at_ms: ms,
                ..Default::default()
            },
        )
        .to_text();
        let meta = SaveMeta {
            campaign: campaign.into(),
            turn,
            saved_at: legatum_client::envelope::iso_timestamp(ms),
            label: "Player 1".into(),
            faction: Some("Switzerland".into()),
            humans: None,
            orders: false,
            finished: false,
        };
        keep(dir, &meta, &text).expect("kept");
    }

    fn kept(dir: &Path) -> Vec<(String, u32)> {
        list(dir)
            .into_iter()
            .map(|m| (m.campaign, m.turn))
            .collect()
    }

    #[test]
    fn a_game_keeps_its_newest_turns_and_none_after_a_step_back() {
        let dir = folder("turns");
        for turn in 1..=5 {
            save(&dir, "a", turn, 1_000 * i64::from(turn));
        }
        assert_eq!(
            kept(&dir),
            vec![("a".into(), 5), ("a".into(), 4), ("a".into(), 3)]
        );
        // Going back to turn 4 drops turn 5: a line of play the player left.
        save(&dir, "a", 4, 10_000);
        assert_eq!(kept(&dir), vec![("a".into(), 4), ("a".into(), 3)]);
        let latest = latest(&dir).expect("a save");
        assert_eq!(
            (
                latest.turn,
                read(&dir, &latest).unwrap().contains("legatum-save")
            ),
            (4, true)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_game_before_the_newest_keeps_its_turns() {
        let dir = folder("games");
        save(&dir, "web-1", 7, 1_000);
        save(&dir, "web-1", 8, 2_000);
        save(&dir, "native-1", 1, 3_000);
        save(&dir, "native-1", 2, 4_000);
        // The classic screens' game survives the native one, and Continue offers the newest.
        assert_eq!(
            kept(&dir),
            vec![
                ("native-1".into(), 2),
                ("native-1".into(), 1),
                ("web-1".into(), 8),
                ("web-1".into(), 7)
            ]
        );
        assert_eq!(newest_game(&dir).len(), 2);
        let turns: Vec<u32> = game_turns(&dir, "web-1").iter().map(|m| m.turn).collect();
        assert_eq!(turns, vec![8, 7]);
        // The store counts the human seats from the save, whatever the record said.
        assert_eq!(latest(&dir).unwrap().humans, Some(1));
        // A third game drops the oldest one.
        save(&dir, "other", 1, 5_000);
        let games: Vec<String> = kept(&dir).into_iter().map(|(c, _)| c).collect();
        assert!(games.contains(&"native-1".to_string()) && !games.contains(&"web-1".to_string()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bad_campaign_or_text_is_refused_and_a_save_without_its_meta_does_not_count() {
        let dir = folder("refused");
        let meta = SaveMeta {
            campaign: "../x".into(),
            turn: 1,
            saved_at: "2026-12-21T00:00:00.000Z".into(),
            label: String::new(),
            faction: None,
            humans: None,
            orders: false,
            finished: false,
        };
        assert!(keep(&dir, &meta, "{}").is_err());
        let meta = SaveMeta {
            campaign: "ok".into(),
            ..meta
        };
        assert!(keep(&dir, &meta, "not a save").is_err());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("ok.3.save"), "x").unwrap();
        assert_eq!(latest(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
