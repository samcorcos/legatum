//! The paintings the native pages show beside a people's name (`NativePortraits.swift` loads `people/<id>.png`, the
//! people's id in lower case): `tools/release/native-portraits.sh`, which `app-dist.sh` runs, puts one there for
//! every people the New game page lists. The emblem of every people is in the app too, among the glyphs the native
//! map's banners draw.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn peoples() -> Vec<String> {
    let answer: serde_json::Value =
        serde_json::from_str(&legatum_native::call(r#"{"m":"factions"}"#)).unwrap();
    let ids: Vec<String> = answer["v"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["id"].as_str().unwrap().to_lowercase())
        .collect();
    assert_eq!(ids.len(), legatum_core::Faction::ALL.len());
    ids
}

fn app_dist() -> String {
    std::fs::read_to_string(repo().join("tools/release/app-dist.sh")).unwrap()
}

#[test]
fn the_app_carries_every_peoples_portrait() {
    let dist = std::env::temp_dir().join(format!("legatum-people-art-{}", std::process::id()));
    let status = Command::new("bash")
        .arg(repo().join("tools/release/native-portraits.sh"))
        .arg(&dist)
        .status()
        .unwrap();
    assert!(status.success());
    for id in peoples() {
        let copied = std::fs::read(dist.join(format!("people/{id}.png"))).unwrap_or_default();
        assert!(
            copied.starts_with(b"\x89PNG\r\n\x1a\n"),
            "no portrait for {id}"
        );
    }
    std::fs::remove_dir_all(&dist).unwrap();
    assert!(app_dist().contains("\ntools/release/native-portraits.sh app/dist\n"));
}

#[test]
fn the_app_carries_every_peoples_emblem() {
    for id in peoples() {
        let glyph = repo().join(format!("app/src/assets/heraldry/glyph-{id}.svg"));
        assert!(glyph.is_file(), "no emblem for {id}");
    }
    assert!(
        app_dist()
            .contains("\ncp app/src/assets/heraldry/glyph-*.svg app/dist/terrain/heraldry/\n")
    );
}
