//! The native map's unit art tables copy the web's by hand (`app/src/unitArt.ts` `UNIT_ART` and `FACTION_ART`,
//! `app/src/data.ts` `FACTION_UNIT_ICON`). This reads those TypeScript tables and checks every entry against
//! `unit_art`, `unit_art_slug` and `unit_icon`, so a faction special added on the web cannot quietly fall back to
//! the plain unit's painting in the apps (art review of PR 2313).

use legatum_core::types::{Faction, UnitKind};
use legatum_render::pieces::art::{unit_art, unit_art_slug, unit_icon};
use std::path::Path;

fn source(rel: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

/// The text of `const NAME ... = { ... };` (balanced braces, comments dropped).
fn table(src: &str, name: &str) -> String {
    let start = src
        .find(&format!("const {name}"))
        .unwrap_or_else(|| panic!("{name} not found"));
    let open = start + src[start..].find("= {").expect("table body") + 2;
    let mut depth = 0;
    let mut end = open;
    for (i, c) in src[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = open + i;
                    break;
                }
            }
            _ => {}
        }
    }
    src[open + 1..end]
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `Key: 'value'` pairs of a flat table.
fn pairs(body: &str) -> Vec<(String, String)> {
    body.split(',')
        .filter_map(|p| {
            let (k, v) = p.split_once(':')?;
            let v = v.trim().trim_matches('\'');
            Some((k.trim().to_string(), v.to_string()))
        })
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

/// `Faction: { Kind: 'value' }` entries of a nested table.
fn nested(body: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find('{') {
        let faction = rest[..open]
            .trim()
            .trim_start_matches(',')
            .trim()
            .trim_end_matches(':')
            .trim()
            .to_string();
        let close = open + rest[open..].find('}').expect("closing brace");
        for (kind, value) in pairs(&rest[open + 1..close]) {
            out.push((faction.clone(), kind, value));
        }
        rest = &rest[close + 1..];
    }
    out
}

fn kind(name: &str) -> UnitKind {
    serde_json::from_str(&format!("\"{name}\"")).unwrap_or_else(|e| panic!("unit kind {name}: {e}"))
}

fn faction(name: &str) -> Faction {
    serde_json::from_str(&format!("\"{name}\"")).unwrap_or_else(|e| panic!("faction {name}: {e}"))
}

#[test]
fn unit_art_matches_the_web() {
    let entries = pairs(&table(&source("app/src/unitArt.ts"), "UNIT_ART"));
    assert!(
        entries.len() > 30,
        "parsed only {} UNIT_ART entries",
        entries.len()
    );
    for (k, slug) in entries {
        assert_eq!(unit_art(kind(&k)), Some(slug.as_str()), "UNIT_ART {k}");
    }
}

#[test]
fn faction_art_matches_the_web() {
    let entries = nested(&table(&source("app/src/unitArt.ts"), "FACTION_ART"));
    assert!(
        entries.len() >= 10,
        "parsed only {} FACTION_ART entries",
        entries.len()
    );
    for (f, k, slug) in entries {
        assert_eq!(
            unit_art_slug(kind(&k), Some(faction(&f))),
            Some(slug.as_str()),
            "FACTION_ART {f} {k}"
        );
    }
}

#[test]
fn faction_unit_icons_match_the_web() {
    let entries = nested(&table(&source("app/src/data.ts"), "FACTION_UNIT_ICON"));
    assert!(
        entries.len() >= 10,
        "parsed only {} FACTION_UNIT_ICON entries",
        entries.len()
    );
    for (f, k, icon) in entries {
        assert_eq!(
            unit_icon(kind(&k), Some(faction(&f))),
            icon,
            "FACTION_UNIT_ICON {f} {k}"
        );
    }
}
