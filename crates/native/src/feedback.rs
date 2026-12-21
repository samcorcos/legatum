//! Live game feedback and game uploads for the native game screens, as the web does them.
//!
//! Spoken notes (#1888): the player turns on Live game feedback, the phone turns speech into text, and each
//! finished line is kept as `{turn, ts, text, focus?}` (`app/src/liveFeedback.ts`: `makeFeedbackEntry`,
//! `sanitizeLiveFeedback`), in the save envelope as `liveFeedback` and in the uploaded record as `live_feedback`.
//! Only text is kept; never audio.
//!
//! Uploads (`app/src/platform/gameUpload.ts`): the engine's public archive (every seat under its default name) at
//! the same checkpoints as the web (`isHistoryCheckpoint`), gzipped into a folder the app sends from and empties as
//! the server acknowledges each file (`mobile/ios/.../NativeUploads.swift`).

use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::{Map, Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The most notes one game keeps (the web's and the server's `MAX_LIVE_FEEDBACK`): the oldest go first.
pub const MAX_LIVE_FEEDBACK: usize = 2000;
/// The longest note, and the longest focus label, in UTF-16 units as JavaScript and the server count them.
pub const FEEDBACK_TEXT_MAX: usize = 1000;
pub const FEEDBACK_FOCUS_MAX: usize = 64;

/// The first `max` UTF-16 units of `text` (never splitting a character), as JavaScript's `slice` keeps them.
fn clip_utf16(text: &str, max: usize) -> &str {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        units += c.len_utf16();
        if units > max {
            return &text[..i];
        }
    }
    text
}

/// What the player was looking at when they spoke (`LiveFeedbackFocus`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Focus {
    pub hex: Option<(i32, i32)>,
    pub selection: Option<String>,
    pub panel: Option<String>,
}

fn clip_focus(focus: &Focus) -> Option<Value> {
    let mut out = Map::new();
    if let Some((q, r)) = focus.hex {
        out.insert("hex".into(), json!([q, r]));
    }
    for (key, value) in [("selection", &focus.selection), ("panel", &focus.panel)] {
        let clipped = value
            .as_deref()
            .map(|v| clip_utf16(v.trim(), FEEDBACK_FOCUS_MAX).to_string());
        if let Some(v) = clipped.filter(|v| !v.is_empty()) {
            out.insert(key.into(), Value::String(v));
        }
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

/// One note (`makeFeedbackEntry`): its spaces collapsed and length capped, or None when nothing is left.
pub fn entry(turn: u32, text: &str, focus: &Focus, now_ms: i64) -> Option<Value> {
    let cleaned = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = clip_utf16(&cleaned, FEEDBACK_TEXT_MAX);
    if cleaned.is_empty() {
        return None;
    }
    let mut out = json!({
        "turn": turn.min(10_000),
        "ts": legatum_client::envelope::iso_timestamp(now_ms),
        "text": cleaned,
    });
    if let Some(f) = clip_focus(focus) {
        out["focus"] = f;
    }
    Some(out)
}

/// Notes read back from a save (`sanitizeLiveFeedback`): malformed ones are dropped and the rest made valid, so
/// a bad save can never make the server refuse the game.
pub fn sanitize(raw: Option<&Value>) -> Vec<Value> {
    let Some(Value::Array(items)) = raw else {
        return Vec::new();
    };
    let mut out: Vec<Value> = items
        .iter()
        .filter_map(|item| {
            let turn = item.get("turn")?.as_f64().filter(|t| t.is_finite())?;
            let text = item.get("text")?.as_str()?;
            let ms = item
                .get("ts")
                .and_then(Value::as_str)
                .and_then(legatum_client::envelope::parse_iso_timestamp)
                .unwrap_or_else(now_ms);
            let mut focus = Focus::default();
            if let Some(f) = item.get("focus").filter(|f| f.is_object()) {
                let ok = |n: i64| (-1000..=1000).contains(&n);
                if let Some([q, r]) = f.get("hex").and_then(Value::as_array).map(Vec::as_slice)
                    && let (Some(q), Some(r)) = (q.as_i64(), r.as_i64())
                    && ok(q)
                    && ok(r)
                {
                    focus.hex = Some((q as i32, r as i32));
                }
                focus.selection = f
                    .get("selection")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                focus.panel = f.get("panel").and_then(Value::as_str).map(str::to_string);
            }
            entry(turn.clamp(0.0, 10_000.0) as u32, text, &focus, ms)
        })
        .collect();
    let excess = out.len().saturating_sub(MAX_LIVE_FEEDBACK);
    out.drain(..excess);
    out
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Whether the record is uploaded after this many ended turns (`isHistoryCheckpoint`): at setup (0), after each
/// of the first five turns, then every fifth.
pub fn is_checkpoint(turns_ended: u32) -> bool {
    turns_ended <= 5 || turns_ended.is_multiple_of(5)
}

/// The record to upload (`historyToRecord`): the public archive with the notes added as `live_feedback` and the
/// times the player went back to an earlier turn as `rewinds`.
/// Returns the game id and the record, or None for a game the server would never take (its id is not one the
/// upload server accepts).
pub fn upload_record(
    public_archive: &str,
    notes: &[Value],
    rewinds: &[Value],
) -> Result<Option<(String, String)>, String> {
    let mut record: Value = serde_json::from_str(public_archive).map_err(|e| e.to_string())?;
    let Some(id) = record["metadata"]["game_id"].as_str().map(str::to_string) else {
        return Err("the record has no game id".into());
    };
    // infra/games takes only `web-<ms>-<hex>-<hex>` ids (crates/wasm history `game_id`); older native ids were
    // `native-...` and the web drops those too (`uploadGameHistory`).
    if !id.starts_with("web-") {
        return Ok(None);
    }
    if !notes.is_empty() {
        record["live_feedback"] = Value::Array(notes.to_vec());
    }
    if !rewinds.is_empty() {
        record["rewinds"] = Value::Array(rewinds.to_vec());
    }
    let text = serde_json::to_string(&record).map_err(|e| e.to_string())?;
    Ok(Some((id, text)))
}

/// Queue a record for upload: `dir/<id>.json.gz`, written whole and then put in place, so the app never sends half
/// a file. A newer checkpoint of the same game replaces an older one still waiting, as the web's queue does.
pub fn queue(dir: &Path, id: &str, record: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err("bad game id".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(record.as_bytes()).map_err(|e| e.to_string())?;
    let bytes = gz.finish().map_err(|e| e.to_string())?;
    let path = dir.join(format!("{id}.json.gz"));
    let partial = dir.join(format!("{id}.json.gz.part"));
    std::fs::write(&partial, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&partial, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_cleaned_capped_and_stamped_like_the_web() {
        let focus = Focus {
            hex: Some((3, -4)),
            selection: Some("unit:12".into()),
            panel: Some("  unit ".into()),
        };
        let e = entry(
            7,
            "  the  scout\nwent   the wrong way ",
            &focus,
            1_795_000_000_000,
        )
        .unwrap();
        assert_eq!(e["text"], "the scout went the wrong way");
        assert_eq!(e["turn"], 7);
        assert_eq!(e["ts"], "2026-11-18T11:06:40.000Z");
        assert_eq!(
            e["focus"],
            json!({"hex": [3, -4], "selection": "unit:12", "panel": "unit"})
        );
        assert!(entry(1, "   ", &Focus::default(), 0).is_none());
        let long = "é".repeat(1500);
        let e = entry(1, &long, &Focus::default(), 0).unwrap();
        assert_eq!(
            e["text"].as_str().unwrap().encode_utf16().count(),
            FEEDBACK_TEXT_MAX
        );
        assert!(e.get("focus").is_none());
        // Emoji are two UTF-16 units: the cap never splits one.
        let e = entry(1, &"🏛".repeat(600), &Focus::default(), 0).unwrap();
        assert_eq!(
            e["text"].as_str().unwrap().encode_utf16().count(),
            FEEDBACK_TEXT_MAX
        );
    }

    #[test]
    fn saved_notes_are_sanitized_and_capped() {
        let raw = json!([
            {"turn": 2, "ts": "2026-12-01T10:00:00.000Z", "text": " good ", "focus": {"hex": [1, 2], "panel": "tech"}},
            {"turn": "x", "text": "bad turn"},
            {"turn": 3, "text": 4},
            {"turn": 4, "ts": "nonsense", "text": "no time", "focus": {"hex": [5000, 1]}},
            "junk",
        ]);
        let notes = sanitize(Some(&raw));
        assert_eq!(notes.len(), 2);
        assert_eq!(
            notes[0],
            json!({"turn": 2, "ts": "2026-12-01T10:00:00.000Z", "text": "good", "focus": {"hex": [1, 2], "panel": "tech"}})
        );
        assert_eq!(notes[1]["text"], "no time");
        assert!(notes[1].get("focus").is_none());
        assert!(sanitize(None).is_empty());
        let many = Value::Array(
            (0..2100)
                .map(|i| json!({"turn": 1, "text": format!("n{i}")}))
                .collect(),
        );
        let kept = sanitize(Some(&many));
        assert_eq!(kept.len(), MAX_LIVE_FEEDBACK);
        assert_eq!(kept[0]["text"], "n100");
    }

    #[test]
    fn checkpoints_match_the_web() {
        let due: Vec<u32> = (0..=21).filter(|&t| is_checkpoint(t)).collect();
        assert_eq!(due, vec![0, 1, 2, 3, 4, 5, 10, 15, 20]);
    }
}
