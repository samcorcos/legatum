//! The `legatum-save` file envelope around an engine save, so a game saved by the native app
//! loads in the web (Load from file, autosaves) and the reverse. Mirrors `app/src/store.ts`
//! (`SaveFile`, `saveFile`, `parseAutosave`) and `app/src/platform/saveLimits.ts`.
//!
//! Fields this build does not know (live feedback notes, an online flag, newer additions) are
//! kept as they were read, so a round trip through the native app never drops them.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `MAX_SAVE_BYTES` in `app/src/platform/saveLimits.ts` and `crates/wasm/src/json.rs`.
pub const MAX_SAVE_BYTES: usize = 64 * 1024 * 1024;

/// TS `SaveFile`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveEnvelope {
    pub format: String,
    pub version: u32,
    pub client: String,
    /// ISO 8601 with milliseconds, as JavaScript's `Date.toISOString` writes it.
    pub saved_at: String,
    pub turn: u32,
    /// Each human seat's player name.
    pub names: Vec<String>,
    /// The engine save (`Game::save`), a JSON string kept opaque.
    pub game: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playtest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_intros: Option<Vec<String>>,
    /// Every "Load an earlier turn" (TS `Rewind[]`), kept as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewinds: Option<Value>,
    /// Orders entered this turn when saved, one list per seat, kept as written: the loader
    /// decodes and validates them (`SaveEnvelope::pending_orders`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_orders: Option<Value>,
    /// Fields this build does not model, kept on a round trip.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// What a new envelope says about the game and the app that wrote it.
#[derive(Clone, Debug, Default)]
pub struct EnvelopeInfo {
    pub turn: u32,
    pub names: Vec<String>,
    /// When it was saved, in milliseconds since 1970 (UTC).
    pub saved_at_ms: i64,
    pub playtest: Option<String>,
    pub build: Option<String>,
    pub pending_orders: Option<Vec<Vec<legatum_core::Order>>>,
}

/// TS `saveFile`: wrap an engine save. `client` is always `wasm` (the web's own engine reads it;
/// the native engine is the same Rust), and the rules version is this core's.
pub fn build_envelope(game: String, info: EnvelopeInfo) -> SaveEnvelope {
    SaveEnvelope {
        format: "legatum-save".into(),
        version: 1,
        client: "wasm".into(),
        saved_at: iso_timestamp(info.saved_at_ms),
        turn: info.turn.max(1),
        names: info.names,
        game,
        rules_version: Some(legatum_core::RULES_VERSION),
        playtest: info.playtest,
        build: info.build,
        unit_intros: None,
        rewinds: None,
        pending_orders: info
            .pending_orders
            .filter(|o| o.iter().any(|seat| !seat.is_empty()))
            .map(|o| serde_json::to_value(o).expect("orders serialize")),
        extra: Map::new(),
    }
}

impl SaveEnvelope {
    /// The saved turn's orders per seat, or None when there are none or they don't decode
    /// (an unreadable plan is dropped, never the game).
    pub fn pending_orders(&self) -> Option<Vec<Vec<legatum_core::Order>>> {
        serde_json::from_value(self.pending_orders.clone()?).ok()
    }

    /// The file text (`JSON.stringify` of the envelope).
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).expect("envelope serializes")
    }
}

/// TS `parseAutosave`: the envelope, or why the text is not a save this app can continue.
pub fn parse_envelope(text: &str) -> Result<SaveEnvelope, String> {
    if text.len() > MAX_SAVE_BYTES {
        return Err(format!(
            "Save exceeds the {} MiB limit",
            MAX_SAVE_BYTES / 1024 / 1024
        ));
    }
    let save: SaveEnvelope =
        serde_json::from_str(text).map_err(|e| format!("not a Legatum save: {e}"))?;
    if save.format != "legatum-save" || save.version != 1 {
        return Err("not a Legatum save".into());
    }
    if save.client != "wasm" {
        return Err(format!("a save from the {} client", save.client));
    }
    if parse_iso_timestamp(&save.saved_at).is_none() {
        return Err(format!("unreadable save time {:?}", save.saved_at));
    }
    Ok(save)
}

/// Days from 1970-01-01 to a civil date (Howard Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day count from 1970-01-01 (`civil_from_days`).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// `new Date(ms).toISOString()`: `2026-12-21T09:30:00.000Z`.
pub fn iso_timestamp(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3_600_000,
        rem / 60_000 % 60,
        rem / 1000 % 60,
        rem % 1000
    )
}

/// Milliseconds since 1970 for a `Date.toISOString` timestamp (also without milliseconds, or
/// with a `+hh:mm` offset), or None when it is not one. `Date.parse` accepts more; saves only
/// ever hold this form.
pub fn parse_iso_timestamp(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let part = s.get(r)?;
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, sec) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 59 {
        return None;
    }
    let mut rest = &s[19..];
    let mut ms = 0;
    if let Some(frac) = rest.strip_prefix('.') {
        let digits = frac.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let f = &frac[..digits.min(3)];
        ms = f.parse::<i64>().ok()? * 10i64.pow(3 - f.len() as u32);
        rest = &frac[digits..];
    }
    let offset = match rest {
        "Z" => 0,
        _ if rest.len() == 6 && (rest.starts_with('+') || rest.starts_with('-')) => {
            let sign = if rest.starts_with('-') { -1 } else { 1 };
            let oh: i64 = rest.get(1..3)?.parse().ok()?;
            let om: i64 = rest.get(4..6)?.parse().ok()?;
            sign * (oh * 60 + om) * 60_000
        }
        _ => return None,
    };
    let days = days_from_civil(y, mo, d);
    Some(days * 86_400_000 + ((h * 60 + mi) * 60 + sec) * 1000 + ms - offset)
}
