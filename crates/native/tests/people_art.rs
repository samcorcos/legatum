//! The paintings the native pages show beside a people's name (`NativePortraits.swift` loads `people/<id>.webp`, the
//! people's id in lower case): `tools/release/native-portraits.sh`, which `app-dist.sh` runs on the finished web
//! build, puts one there for every people the New game page lists, and stops the build when one is missing. The
//! emblem of every people is in the app too, among the glyphs the native map's banners draw.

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

/// A web build's assets folder, with each people's painting under a name with a hash; the bytes are the id.
fn build(dir: &Path, peoples: &[String]) {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    for id in peoples {
        std::fs::write(
            dir.join(format!("assets/people-{id}-512-C9p-8mYB.webp")),
            id,
        )
        .unwrap();
    }
}

fn copy_portraits(dist: &Path) -> bool {
    Command::new("bash")
        .arg(repo().join("tools/release/native-portraits.sh"))
        .arg(dist)
        .status()
        .unwrap()
        .success()
}

#[test]
fn the_app_carries_every_peoples_portrait() {
    let peoples = peoples();
    let dist = std::env::temp_dir().join(format!("legatum-people-art-{}", std::process::id()));
    build(&dist, &peoples);
    assert!(copy_portraits(&dist));
    for id in &peoples {
        let copied = std::fs::read_to_string(dist.join(format!("people/{id}.webp")));
        assert_eq!(copied.ok().as_ref(), Some(id), "no portrait for {id}");
    }
    build(&dist, &peoples[1..]);
    assert!(!copy_portraits(&dist), "a missing painting stops the build");
    std::fs::remove_dir_all(&dist).unwrap();

    let app_dist = std::fs::read_to_string(repo().join("tools/release/app-dist.sh")).unwrap();
    assert!(app_dist.contains("\ntools/release/native-portraits.sh app/dist\n"));
}

#[test]
fn the_app_carries_every_peoples_emblem() {
    for id in peoples() {
        let glyph = repo().join(format!("app/src/assets/heraldry/glyph-{id}.svg"));
        assert!(glyph.is_file(), "no emblem for {id}");
    }
    let app_dist = std::fs::read_to_string(repo().join("tools/release/app-dist.sh")).unwrap();
    assert!(
        app_dist.contains("\ncp app/src/assets/heraldry/glyph-*.svg app/dist/terrain/heraldry/\n")
    );
}
