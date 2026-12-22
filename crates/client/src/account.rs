//! Signing in and synced games: the player's words, and what the accounts server (`infra/accounts`) says, read
//! with care. Mirrors `app/src/platform/accountFlow.ts` (`cloudPeoplesLabel`, `savedDay`, `syncStatusLabel`,
//! `signInCode`) and the replies `app/src/platform/accounts.ts` reads; both sides run the cases in
//! `account_cases.json` (`app/src/accountWords.parity.test.ts`).
//!
//! Every reply is untrusted: ids are checked before they name a file or a path, and text is stripped of control
//! characters and clipped before a player sees it.

use crate::envelope::{iso_timestamp, parse_iso_timestamp};
use serde_json::Value;

pub const EMAIL_MISSING: &str = "Enter your email address.";
pub const CODE_INVALID: &str = "Enter the 6-digit code from your email.";
pub const UNREACHABLE: &str =
    "Could not reach the accounts service. Check your connection and try again.";
pub const UNEXPECTED_REPLY: &str = "Unexpected reply from the accounts service.";

/// The most synced games read from one list (the server keeps 10 an account).
const MAX_LISTED: usize = 50;

/// Who is signed in.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub id: String,
    pub email: String,
}

/// One synced game as the server lists it (TS `CloudSaveSummary`), checked.
#[derive(Clone, Debug, PartialEq)]
pub struct CloudSave {
    pub campaign: String,
    pub revision: Option<u64>,
    pub turn: u32,
    /// When it was saved, in milliseconds since 1970 (the upload time when the save's own does not read).
    pub saved_ms: i64,
    pub label: String,
    pub faction: String,
}

impl CloudSave {
    /// The human players' peoples it names (`Faction` ids the game knows).
    fn peoples(&self) -> Vec<legatum_core::Faction> {
        self.faction
            .split(" & ")
            .filter_map(|id| {
                legatum_core::Faction::ALL
                    .into_iter()
                    .find(|f| format!("{f:?}") == id)
            })
            .collect()
    }

    /// More than one human seat: the phone's screens play a game with one.
    pub fn has_other_players(&self) -> bool {
        self.faction.split(" & ").count() > 1
    }
}

/// Text from outside, fit to show: no control or text-direction characters, at most `max` characters.
fn clean(text: &str, max: usize) -> String {
    let shown: String = text
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(max)
        .collect();
    shown.trim().to_string()
}

/// A campaign or account id: it goes into a request path and a file name.
pub fn is_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// TS `signInCode`: the six digits as typed, spaces dropped, or None.
pub fn sign_in_code(typed: &str) -> Option<String> {
    let code: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
    (code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit())).then_some(code)
}

/// TS `cloudPeoplesLabel`: "Rome & Egypt", "Rome, Egypt +2", or the save's label when it names no people.
pub fn peoples_label(save: &CloudSave) -> String {
    let names: Vec<&str> = save
        .peoples()
        .into_iter()
        .map(legatum_core::data::faction_name)
        .collect();
    match names.len() {
        0 if save.label.is_empty() => "Saved game".into(),
        0 => save.label.clone(),
        n if n > 2 => format!("{}, {} +{}", names[0], names[1], n - 2),
        _ => names.join(" & "),
    }
}

/// TS `savedDay`: "Today", "Yesterday", "16 Dec", or "16 Dec 2025" in another year, by the days of a time zone
/// `utc_offset_s` east of UTC.
pub fn saved_day(at_ms: i64, now_ms: i64, utc_offset_s: i32) -> String {
    let shift = i64::from(utc_offset_s) * 1000;
    let day = |ms: i64| (ms + shift).div_euclid(86_400_000);
    match day(now_ms) - day(at_ms) {
        0 => return "Today".into(),
        1 => return "Yesterday".into(),
        _ => {}
    }
    let (at, now) = (iso_timestamp(at_ms + shift), iso_timestamp(now_ms + shift));
    let month: usize = at[5..7].parse().unwrap_or(1);
    let date: u32 = at[8..10].parse().unwrap_or(1);
    let month = crate::savefile::MONTHS[month.clamp(1, 12) - 1];
    if at[..4] == now[..4] {
        format!("{date} {month}")
    } else {
        format!("{date} {month} {}", &at[..4])
    }
}

/// The server's own reason for a refusal (`readErrorMessage`), or `fallback` when it gives none.
pub fn error_message(body: &str, fallback: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| Some(clean(v.get("error")?.as_str()?, 200)))
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| fallback.into())
}

/// The session token and account a correct code gives, or None when the reply is not one.
pub fn read_session(body: &str) -> Option<(String, Account)> {
    let reply: Value = serde_json::from_str(body).ok()?;
    let token = reply.get("token")?.as_str()?;
    let account = reply.get("account")?;
    let (id, email) = (
        account.get("id")?.as_str()?,
        account.get("email")?.as_str()?,
    );
    let token_ok = token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit());
    let email_ok = (3..=254).contains(&email.len()) && clean(email, 254) == email;
    (token_ok && is_id(id) && email_ok).then(|| {
        let account = Account {
            id: id.into(),
            email: email.into(),
        };
        (token.into(), account)
    })
}

/// One synced game from a reply, or None when it is not one the phone can use.
pub fn read_save(v: &Value) -> Option<CloudSave> {
    let campaign = v.get("campaignId")?.as_str().filter(|id| is_id(id))?;
    let turn = v.get("turn")?.as_u64().filter(|t| *t <= 100_000)? as u32;
    let text = |key: &str| clean(v.get(key).and_then(Value::as_str).unwrap_or(""), 120);
    let uploaded = v.get("updatedAt").and_then(Value::as_i64).unwrap_or(0);
    // A year of four digits, whatever the server says (`iso_timestamp` writes one).
    let time = |ms: i64| ms.clamp(0, 253_402_300_799_999);
    Some(CloudSave {
        campaign: campaign.into(),
        revision: v
            .get("revision")
            .and_then(Value::as_u64)
            .filter(|r| *r >= 1),
        turn: turn.max(1),
        saved_ms: time(
            v.get("savedAt")
                .and_then(Value::as_str)
                .and_then(parse_iso_timestamp)
                .unwrap_or(uploaded),
        ),
        label: text("label"),
        faction: text("faction"),
    })
}

/// The synced games in a list reply, or None when it is not a list.
pub fn read_saves(body: &str) -> Option<Vec<CloudSave>> {
    let reply: Value = serde_json::from_str(body).ok()?;
    let saves = reply.get("saves")?.as_array()?;
    Some(
        saves
            .iter()
            .take(MAX_LISTED)
            .filter_map(read_save)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save(faction: &str, label: &str) -> CloudSave {
        CloudSave {
            campaign: "a".into(),
            revision: Some(1),
            turn: 4,
            saved_ms: 0,
            label: label.into(),
            faction: faction.into(),
        }
    }

    /// The cases `accountFlow.ts` is run on too.
    #[test]
    fn the_words_match_the_web() {
        let cases: Value = serde_json::from_str(include_str!("account_cases.json")).unwrap();
        let text = |v: &Value| v.as_str().unwrap().to_string();
        for c in cases["peoples"].as_array().unwrap() {
            assert_eq!(
                peoples_label(&save(&text(&c["faction"]), &text(&c["label"]))),
                text(&c["says"]),
                "{c}"
            );
        }
        for c in cases["days"].as_array().unwrap() {
            let ms = |key: &str| parse_iso_timestamp(c[key].as_str().unwrap()).unwrap();
            assert_eq!(saved_day(ms("at"), ms("now"), 0), text(&c["says"]), "{c}");
        }
        for c in cases["codes"].as_array().unwrap() {
            assert_eq!(
                sign_in_code(&text(&c["typed"])).as_deref(),
                c["code"].as_str(),
                "{c}"
            );
        }
    }

    #[test]
    fn the_day_is_the_phones_own() {
        let ms = |t: &str| parse_iso_timestamp(t).unwrap();
        // 20:00 UTC on the 16th is the 17th in Tokyo.
        let (at, now) = (
            ms("2026-12-16T20:00:00.000Z"),
            ms("2026-12-17T10:00:00.000Z"),
        );
        assert_eq!(saved_day(at, now, 0), "Yesterday");
        assert_eq!(saved_day(at, now, 9 * 3600), "Today");
    }

    #[test]
    fn replies_are_checked_before_they_are_used() {
        let token = "ab".repeat(32);
        let reply = |token: &str, id: &str, email: &str| {
            json!({"token": token, "account": {"id": id, "email": email}}).to_string()
        };
        assert_eq!(
            read_session(&reply(&token, "acc-1", "a@example.com"))
                .unwrap()
                .1
                .id,
            "acc-1"
        );
        for bad in [
            reply("short", "acc-1", "a@example.com"),
            reply(&format!("{}\r\n", &token[2..]), "acc-1", "a@example.com"),
            reply(&token, "../x", "a@example.com"),
            reply(&token, "acc-1", "a@example.com\u{202e}"),
            "[]".into(),
            "<html>".into(),
        ] {
            assert!(read_session(&bad).is_none(), "{bad}");
        }
        let listed = read_saves(
            &json!({"saves": [
                {"campaignId": "../../etc", "turn": 3},
                {"campaignId": "ok", "turn": 3, "revision": 2, "label": "A\u{0}\nB", "savedAt": "nope", "updatedAt": 5},
                {"campaignId": "far", "turn": 3, "savedAt": "nope", "updatedAt": i64::MAX},
                {"campaignId": "ok2", "turn": -1},
                7,
            ]})
            .to_string(),
        )
        .unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!((listed[0].label.as_str(), listed[0].saved_ms), ("AB", 5));
        assert_eq!(saved_day(listed[1].saved_ms, 0, 14 * 3600).len(), 10);
        assert_eq!(read_saves("{}"), None);
        assert_eq!(
            error_message(r#"{"error":"Too many codes."}"#, "x"),
            "Too many codes."
        );
        assert_eq!(error_message("<html>", "x"), "x");
        assert_eq!(
            error_message(&json!({"error": "a".repeat(9000)}).to_string(), "x").len(),
            200
        );
    }
}
