//! Opening a save file and going back to an earlier turn: the player's words for both. Mirrors
//! `app/src/saveErrors.ts` (`parseSaveFile`, `loadErrorMessage`) and `app/src/earlierTurns.ts`
//! (`earlierTurnForecast`, `savedAgo`, `NO_EARLIER_TURN`), so the phone says what the web says.

use crate::envelope::{MAX_SAVE_BYTES, SaveEnvelope, parse_iso_timestamp};
use serde_json::Value;

/// Shown for every chosen file that is not a Legatum save, whatever the specific reason.
pub const NOT_A_SAVE_MESSAGE: &str = "This file is not a Legatum save. Nothing was changed; choose another file or start a new game.";
/// The engine found the game inside the file broken.
pub const DAMAGED_SAVE_MESSAGE: &str = "This save file is damaged and can't be loaded. Your save file is kept; choose another file or start a new game.";
/// The file's format is one this build does not read.
pub const NEWER_FORMAT_MESSAGE: &str = "This save file was made by a different version of Legatum and can't be loaded. Your save file is kept; choose another file or start a new game.";
/// A game with more than one human seat is not opened to play here: it is hosted online, from Multiplayer's Host a
/// saved game (the web's words, `store.ts` `openSave`). The phone's title sends such a file there by itself.
pub const OTHER_PLAYERS_MESSAGE: &str = "This game has other players. Open Multiplayer and choose Host a saved game, so they can rejoin.";
/// The engine's reason when every empire in the game is AI: the phone has no way to watch a saved one.
pub const NO_HUMAN_SEAT: &str = "this game has no human seat to play";
/// The file of a watched AI vs AI game, which the website opens to watch again (`store.ts` `openSave`).
pub const WATCHED_GAME_MESSAGE: &str =
    "This is a watched AI vs AI game, which the app can't open. Load it on the website instead.";
/// Any other reason a save did not open: the engine's words go to the log, never the screen.
pub const COULD_NOT_OPEN_MESSAGE: &str = "The saved game could not be opened. Nothing was changed; choose another file or start a new game.";
/// "Load an earlier turn" with nothing earlier kept. The phone's store keeps 3 turns a game
/// (`legatum_native::saves::SLOTS`); the web's keeps 10 (`AUTOSAVE_SLOTS` in autosaveStore.ts).
pub const NO_EARLIER_TURN: &str = "No earlier turn is saved yet. The game keeps the last 3 turns.";

/// TS `olderRulesMessage`: the file was saved under older rules.
pub fn older_rules_message(playtest: Option<&str>) -> String {
    let by = playtest
        .filter(|p| p.starts_with("Playtest "))
        .unwrap_or("an earlier Playtest");
    format!(
        "This game was saved by {by} with older rules and can't continue. The file is not changed."
    )
}

/// TS `parseSaveFile`: the envelope of a chosen file, or the player's line saying why it is not a
/// save. The engine save inside stays an opaque string; the engine reads it later.
pub fn parse_save_file(text: &str) -> Result<SaveEnvelope, String> {
    if text.len() > MAX_SAVE_BYTES {
        return Err(NOT_A_SAVE_MESSAGE.into());
    }
    let mut value: Value =
        serde_json::from_str(text).map_err(|_| NOT_A_SAVE_MESSAGE.to_string())?;
    let object = value.as_object_mut().ok_or(NOT_A_SAVE_MESSAGE)?;
    if object.get("format").and_then(Value::as_str) != Some("legatum-save") {
        return Err(NOT_A_SAVE_MESSAGE.into());
    }
    match object.get("version") {
        None => {}
        Some(v) if v.as_u64() == Some(1) => {}
        Some(_) => return Err(NEWER_FORMAT_MESSAGE.into()),
    }
    if !object
        .get("game")
        .and_then(Value::as_str)
        .is_some_and(|g| !g.is_empty())
    {
        return Err(NOT_A_SAVE_MESSAGE.into());
    }
    // The web reads a file without a version, a client or a readable time; so does the phone.
    object.insert("version".into(), 1.into());
    object
        .entry("client")
        .or_insert_with(|| Value::from("wasm"));
    let time = object.get("savedAt").and_then(Value::as_str);
    if time.and_then(parse_iso_timestamp).is_none() {
        object.insert("savedAt".into(), "1970-01-01T00:00:00.000Z".into());
    }
    object
        .entry("names")
        .or_insert_with(|| Value::Array(Vec::new()));
    object.entry("turn").or_insert_with(|| Value::from(1));
    serde_json::from_value(value).map_err(|_| NOT_A_SAVE_MESSAGE.to_string())
}

/// Human seats in an engine save (TS `needsOnlineHost` counts them): 0 when it does not read.
pub fn human_seats(game: &str) -> usize {
    serde_json::from_str::<Value>(game)
        .ok()
        .and_then(|g| {
            g.get("players")?.as_array().map(|players| {
                players
                    .iter()
                    .filter(|p| p.get("is_human").and_then(Value::as_bool) == Some(true))
                    .count()
            })
        })
        .unwrap_or(0)
}

/// TS `loadErrorMessage`: the player's line for the engine's reason a save did not load. Unlike the web,
/// an unknown reason is logged and the player gets one plain sentence.
pub fn load_error_message(detail: &str, playtest: Option<&str>) -> String {
    let detail = detail.strip_prefix("Error: ").unwrap_or(detail);
    if detail.starts_with("This game was saved by ") || detail == NOT_A_SAVE_MESSAGE {
        return detail.to_string();
    }
    if detail == NO_HUMAN_SEAT {
        return WATCHED_GAME_MESSAGE.into();
    }
    let lower = detail.to_ascii_lowercase();
    if lower.contains("incompatible rules version") || lower.contains("incompatible engine") {
        return older_rules_message(playtest);
    }
    if detail.contains("The save is damaged: ") || lower.contains("invalid saved game") {
        return DAMAGED_SAVE_MESSAGE.into();
    }
    if lower.contains("unsupported save version") {
        return NEWER_FORMAT_MESSAGE.into();
    }
    eprintln!("A save could not be opened: {detail}");
    COULD_NOT_OPEN_MESSAGE.into()
}

/// TS `earlierTurnForecast`: which turns are played again, and that what was done in them, and any orders given this
/// turn (`orders`), is lost.
pub fn earlier_turn_forecast(pick: u32, current: u32, orders: bool) -> String {
    let lost = if orders {
        ", and your orders this turn, are lost."
    } else {
        " is lost."
    };
    if pick + 1 >= current {
        format!("Turn {pick} is played again. What you did in it{lost}")
    } else {
        let last = current - 1;
        let joined = if last - pick == 1 { "and" } else { "to" };
        format!("Turns {pick} {joined} {last} are played again. What you did in them{lost}")
    }
}

pub(crate) const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// TS `savedAgo`: "just now", "12 min ago", "3 hours ago", then the day ("16 Dec") in the phone's
/// time zone (`utc_offset_s` east of UTC). Empty when the time does not read.
pub fn saved_ago(iso: &str, now_ms: i64, utc_offset_s: i32) -> String {
    let Some(at) = parse_iso_timestamp(iso) else {
        return String::new();
    };
    let min = (now_ms - at).div_euclid(60_000);
    if min < 1 {
        return "just now".into();
    }
    if min < 60 {
        return format!("{min} min ago");
    }
    let hours = min / 60;
    if hours < 24 {
        return format!(
            "{hours} {}",
            if hours == 1 { "hour ago" } else { "hours ago" }
        );
    }
    // The local date: shift by the offset and read the UTC date of the shifted time.
    let local = crate::envelope::iso_timestamp(at + i64::from(utc_offset_s) * 1000);
    let month: usize = local[5..7].parse().unwrap_or(1);
    let day: u32 = local[8..10].parse().unwrap_or(1);
    format!("{day} {}", MONTHS[month.clamp(1, 12) - 1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::{EnvelopeInfo, build_envelope};

    #[test]
    fn a_file_that_is_not_a_save_is_refused_with_the_webs_words() {
        for text in [
            "",
            "not json",
            "[1,2]",
            r#"{"format":"other","game":"{}"}"#,
            r#"{"format":"legatum-save","version":1,"game":""}"#,
            r#"{"format":"legatum-save","version":1}"#,
        ] {
            assert_eq!(
                parse_save_file(text).unwrap_err(),
                NOT_A_SAVE_MESSAGE,
                "{text}"
            );
        }
        assert_eq!(
            parse_save_file(r#"{"format":"legatum-save","version":2,"game":"{}"}"#).unwrap_err(),
            NEWER_FORMAT_MESSAGE
        );
        let good = build_envelope(
            "{}".into(),
            EnvelopeInfo {
                turn: 4,
                names: vec!["Player 1".into()],
                saved_at_ms: 1_000,
                ..Default::default()
            },
        );
        assert_eq!(parse_save_file(&good.to_text()).unwrap(), good);
    }

    #[test]
    fn engine_reasons_become_the_players_lines() {
        assert_eq!(
            load_error_message("incompatible rules version: saved Some(1), current 9", None),
            "This game was saved by an earlier Playtest with older rules and can't continue. The file is not changed."
        );
        assert!(
            load_error_message("incompatible rules version", Some("Playtest 88"))
                .starts_with("This game was saved by Playtest 88 ")
        );
        assert_eq!(
            load_error_message("The save is damaged: a unit stands off the map", None),
            DAMAGED_SAVE_MESSAGE
        );
        assert_eq!(
            load_error_message("invalid saved game: missing field", None),
            DAMAGED_SAVE_MESSAGE
        );
        assert_eq!(
            load_error_message(NO_HUMAN_SEAT, None),
            WATCHED_GAME_MESSAGE
        );
        assert_eq!(
            load_error_message("Error: something odd", None),
            COULD_NOT_OPEN_MESSAGE
        );
    }

    #[test]
    fn the_earlier_turn_lines_match_the_web() {
        assert_eq!(
            earlier_turn_forecast(11, 12, false),
            "Turn 11 is played again. What you did in it is lost."
        );
        assert_eq!(
            earlier_turn_forecast(10, 12, false),
            "Turns 10 and 11 are played again. What you did in them is lost."
        );
        assert_eq!(
            earlier_turn_forecast(9, 12, false),
            "Turns 9 to 11 are played again. What you did in them is lost."
        );
        assert_eq!(
            earlier_turn_forecast(9, 12, true),
            "Turns 9 to 11 are played again. What you did in them, and your orders this turn, are lost."
        );
        assert_eq!(
            earlier_turn_forecast(11, 12, true),
            "Turn 11 is played again. What you did in it, and your orders this turn, are lost."
        );
        let at = "2026-12-16T10:00:00.000Z";
        let ms = parse_iso_timestamp(at).unwrap();
        assert_eq!(saved_ago(at, ms + 20_000, 0), "just now");
        assert_eq!(saved_ago(at, ms + 12 * 60_000, 0), "12 min ago");
        assert_eq!(saved_ago(at, ms + 60 * 60_000, 0), "1 hour ago");
        assert_eq!(saved_ago(at, ms + 3 * 3_600_000, 0), "3 hours ago");
        assert_eq!(saved_ago(at, ms + 48 * 3_600_000, 0), "16 Dec");
        // Late on the 16th in UTC is the 17th in Tokyo.
        assert_eq!(
            saved_ago("2026-12-16T20:00:00.000Z", ms + 96 * 3_600_000, 9 * 3600),
            "17 Dec"
        );
        assert_eq!(saved_ago("bad", 0, 0), "");
    }

    #[test]
    fn human_seats_are_counted_from_the_engine_save() {
        assert_eq!(
            human_seats(r#"{"players":[{"is_human":true},{"is_human":false},{"is_human":true}]}"#),
            2
        );
        assert_eq!(human_seats("nope"), 0);
    }
}
