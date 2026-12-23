//! The iPhone app's autosaves (`plans/native-client.md` Phase 2a, PR 6): files in one folder the app gives
//! (Application Support), written by the game screens after each turn, so Continue on the title picks up the
//! game played last. The app's old web-view screens' autosaves came here too: mirrored as they were written
//! (`legatum_saves_keep`, until the native screens became the only ones), then brought across once (`import`).
//!
//! Each save is two files: `<campaign>.<turn>.save` (the `legatum-save` envelope's text, exactly as the
//! web's Save to file writes it) and `<campaign>.<turn>.meta.json` (what the title shows: the web's
//! `AutosaveRecord` less its text). A save counts once its meta is written, and each file is written to a
//! temporary name and renamed, so a write cut off part-way never costs a save that was already there.
//!
//! Kept, as the web's `app/src/platform/autosaveStore.ts` keeps them: a game's newest `SLOTS` turns, and
//! none of its turns after the one just written (a line of play the player went back from). Unlike the web,
//! the game before the newest one keeps its turns too (`CAMPAIGNS`), so the game the player switched from
//! (or a game brought across from the old screens) is not lost to the next one.
//!
//! A game with turns the accounts server has not had (`UNSENT`, written by `crate::cloud`) also keeps its newest turn,
//! however many games come after it.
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
}

impl SaveMeta {
    /// A game with at most one human seat: the phone's screens play it.
    pub fn playable(&self) -> bool {
        self.humans.is_none_or(|n| n < 2)
    }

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
    let meta = &counted(meta, text)?;
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    write(dir, meta, text)?;
    prune(dir, Some(meta));
    Ok(())
}

/// Bring one autosave of the app's old web-view screens into the store, once, on the first launch after the
/// native screens became the only ones (`ClassicSavesImport.swift`). Unlike `keep`, the save is not taken as the
/// newest game: games rank by when they were saved, so an old game never pushes out a newer one, and a game the
/// store already holds a later turn of (mirrored before, or played on here since) is left alone. Send a game's
/// turns oldest first. Whether the save is in the store afterwards.
pub fn import(dir: &Path, meta: &SaveMeta, text: &str) -> Result<bool, String> {
    let meta = &counted(meta, text)?;
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let held = |m: &SaveMeta| m.campaign == meta.campaign && m.turn == meta.turn;
    if list(dir)
        .iter()
        .any(|m| m.campaign == meta.campaign && m.turn > meta.turn)
    {
        return Ok(false);
    }
    write(dir, meta, text)?;
    prune(dir, None);
    Ok(list(dir).iter().any(held))
}

/// The record with what the store reads from the save itself: its human seats, and whether it holds orders.
fn counted(meta: &SaveMeta, text: &str) -> Result<SaveMeta, String> {
    check_campaign(&meta.campaign)?;
    let envelope = legatum_client::envelope::parse_envelope(text)?;
    Ok(SaveMeta {
        humans: Some(u32::try_from(envelope.names.len()).unwrap_or(u32::MAX)),
        orders: envelope
            .pending_orders()
            .is_some_and(|seats| seats.iter().any(|seat| !seat.is_empty())),
        ..meta.clone()
    })
}

/// Write one save's two files. Call under the lock.
fn write(dir: &Path, meta: &SaveMeta, text: &str) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("could not make {}: {e}", dir.display()))?;
    let stem = stem(dir, &meta.campaign, meta.turn);
    write_atomic(&with_ext(&stem, ".save"), text.as_bytes())?;
    let meta_text = serde_json::to_string(meta).map_err(|e| e.to_string())?;
    write_atomic(&with_ext(&stem, ".meta.json"), meta_text.as_bytes())
}

/// Drop what the store no longer keeps. With `newest`, the save just written: its game counts as the newest, and
/// its later turns go. Without, games rank by when they were saved. Call under the lock.
fn prune(dir: &Path, newest: Option<&SaveMeta>) {
    // Newest first; the game just written, if any, is counted first.
    let mut games: Vec<(&str, usize)> = newest
        .map(|m| vec![(m.campaign.as_str(), 0)])
        .unwrap_or_default();
    let all = list(dir);
    let unsent = unsent(dir);
    for m in &all {
        if newest.is_some_and(|n| m.campaign == n.campaign && m.turn > n.turn) {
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
}

/// The newest save, if any.
pub fn latest(dir: &Path) -> Option<SaveMeta> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    list(dir).into_iter().next()
}

/// The newest save of a game these screens can play: one with no other human players (`humans` under 2).
/// A newer game with other players does not block Continue; the title names it on a line of its own.
pub fn latest_playable(dir: &Path) -> Option<SaveMeta> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    list(dir).into_iter().find(SaveMeta::playable)
}

/// The newest playable game's saves, newest first: what Continue tries, in order.
pub fn newest_playable_game(dir: &Path) -> Vec<SaveMeta> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let all: Vec<SaveMeta> = list(dir).into_iter().filter(SaveMeta::playable).collect();
    let Some(campaign) = all.first().map(|m| m.campaign.clone()) else {
        return Vec::new();
    };
    all.into_iter().filter(|m| m.campaign == campaign).collect()
}

/// The newest game's saves, newest first.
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
        // The game before survives the newest one, and Continue offers the newest.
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

    /// A save of `campaign`'s turn as the old screens' record has it, for `import`.
    fn import_one(dir: &Path, campaign: &str, turn: u32, ms: i64) -> bool {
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
            faction: None,
            humans: None,
            orders: false,
        };
        import(dir, &meta, &text).expect("read")
    }

    #[test]
    fn an_old_game_brought_across_never_pushes_out_a_newer_one() {
        let dir = folder("import-old");
        save(&dir, "native-1", 4, 5_000);
        save(&dir, "native-2", 9, 6_000);
        // Older than both games here: it would be the third game, so it is not kept, and they are.
        assert!(!import_one(&dir, "web-1", 30, 1_000));
        let games: Vec<String> = kept(&dir).into_iter().map(|(c, _)| c).collect();
        assert_eq!(games, vec!["native-2", "native-1"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_newer_game_brought_across_leads_and_keeps_its_turns() {
        let dir = folder("import-new");
        save(&dir, "native-1", 4, 1_000);
        // Oldest first, as the app sends them.
        for (turn, ms) in [(10, 7_000), (11, 8_000), (12, 9_000), (13, 10_000)] {
            assert!(import_one(&dir, "web-1", turn, ms));
        }
        assert_eq!(
            latest(&dir).map(|m| (m.campaign, m.turn)),
            Some(("web-1".into(), 13))
        );
        let turns: Vec<u32> = game_turns(&dir, "web-1").iter().map(|m| m.turn).collect();
        assert_eq!(turns, vec![13, 12, 11]);
        // The native game is the game before: it stays.
        assert_eq!(game_turns(&dir, "native-1").len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_game_the_store_already_carries_further_is_left_alone() {
        let dir = folder("import-held");
        // Mirrored at turn 12, then played on here to turn 14.
        save(&dir, "web-1", 12, 1_000);
        save(&dir, "web-1", 13, 2_000);
        save(&dir, "web-1", 14, 3_000);
        assert!(!import_one(&dir, "web-1", 11, 500));
        assert!(!import_one(&dir, "web-1", 12, 1_000));
        let turns: Vec<u32> = game_turns(&dir, "web-1").iter().map(|m| m.turn).collect();
        assert_eq!(turns, vec![14, 13, 12]);
        // The same turn again (an import cut off and run once more) is no harm.
        assert!(import_one(&dir, "web-1", 14, 3_000));
        assert_eq!(game_turns(&dir, "web-1").len(), 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn continue_skips_a_newer_game_with_other_players() {
        let dir = folder("playable");
        save(&dir, "solo", 5, 1_000);
        // A newer game with a second human seat.
        let text = build_envelope(
            "{}".into(),
            EnvelopeInfo {
                turn: 9,
                names: vec!["Ada".into(), "Bo".into()],
                saved_at_ms: 2_000,
                ..Default::default()
            },
        )
        .to_text();
        let meta = SaveMeta {
            campaign: "online".into(),
            turn: 9,
            saved_at: legatum_client::envelope::iso_timestamp(2_000),
            label: "Ada & Bo".into(),
            faction: None,
            humans: None,
            orders: false,
        };
        keep(&dir, &meta, &text).expect("kept");
        assert_eq!(latest(&dir).map(|m| m.campaign), Some("online".into()));
        assert_eq!(
            latest_playable(&dir).map(|m| (m.campaign, m.turn)),
            Some(("solo".into(), 5))
        );
        let turns: Vec<String> = newest_playable_game(&dir)
            .into_iter()
            .map(|m| m.campaign)
            .collect();
        assert_eq!(turns, vec!["solo"]);
        let _ = fs::remove_dir_all(&dir);
    }
}
