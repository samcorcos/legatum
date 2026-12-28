//! The icons the native pages draw (`legatum_icon`, `NativeIcons.swift`): every icon of the web's set draws, from the
//! checkout and from an app's own folder, and every icon a Swift page names exists.

use legatum_native::icons::legatum_icon;
use std::ffi::CString;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn terrain() -> PathBuf {
    repo().join("app/public/terrain")
}

fn draw(terrain: &Path, name: &str, px: u32) -> Option<Vec<u8>> {
    let dir = CString::new(terrain.to_str().unwrap()).unwrap();
    let c_name = CString::new(name).unwrap();
    let mut rgba = vec![7u8; (px * px * 4) as usize];
    // SAFETY: both strings live through the call, and `rgba` has room for the picture.
    let made = unsafe { legatum_icon(dir.as_ptr(), c_name.as_ptr(), px, rgba.as_mut_ptr()) };
    (made == 1).then_some(rgba)
}

/// The names of the icon set: `icons/*.svg`, the reward emblems (`rewards/*.svg`), and `heraldry/glyph-*.svg` as
/// `faction-*`.
fn names() -> Vec<String> {
    let stems = |dir: &str| -> Vec<String> {
        std::fs::read_dir(repo().join("app/src/assets").join(dir))
            .unwrap()
            .filter_map(|f| {
                let name = f.unwrap().file_name().into_string().unwrap();
                name.strip_suffix(".svg").map(str::to_string)
            })
            .collect()
    };
    let seals = stems("heraldry")
        .into_iter()
        .filter_map(|n| Some(format!("faction-{}", n.strip_prefix("glyph-")?)));
    let mut names = stems("icons");
    names.extend(stems("rewards"));
    names.extend(seals);
    names
}

#[test]
fn every_icon_draws_as_a_white_shape() {
    let names = names();
    assert!(names.len() > 140, "{} icons", names.len());
    for name in names {
        let rgba = draw(&terrain(), &name, 48).unwrap_or_else(|| panic!("{name} does not draw"));
        let pixels = rgba.as_chunks::<4>().0;
        assert!(pixels.iter().any(|p| p[3] > 200), "{name} is empty");
        assert!(pixels.iter().any(|p| p[3] == 0), "{name} fills its square");
        assert!(
            pixels.iter().all(|p| p[..3] == [p[3]; 3]),
            "{name} is not premultiplied white"
        );
    }
}

#[test]
fn no_such_icon_is_a_plain_no() {
    assert!(draw(&terrain(), "no-such-icon", 48).is_none());
    assert!(draw(&terrain(), "../icons/city", 48).is_none());
    assert!(draw(&terrain(), "", 48).is_none());
}

/// In the app the icons stand in `terrain/icons` and `terrain/heraldry`, with no `src/assets` beside them.
#[test]
fn an_apps_folder_draws_the_same() {
    let dist = std::env::temp_dir().join(format!("legatum-icons-{}", std::process::id()));
    let app = dist.join("terrain");
    for (from, to, file) in [
        ("icons", "icons", "mark-heal.svg"),
        ("rewards", "icons", "emblem-captured.svg"),
        ("heraldry", "heraldry", "glyph-celts.svg"),
    ] {
        std::fs::create_dir_all(app.join(to)).unwrap();
        std::fs::copy(
            repo().join("app/src/assets").join(from).join(file),
            app.join(to).join(file),
        )
        .unwrap();
    }
    for name in ["mark-heal", "emblem-captured", "faction-celts"] {
        assert_eq!(draw(&app, name, 66), draw(&terrain(), name, 66), "{name}");
        assert!(draw(&app, name, 66).is_some(), "{name}");
    }
    std::fs::remove_dir_all(&dist).unwrap();
    let script = std::fs::read_to_string(repo().join("tools/release/app-dist.sh")).unwrap();
    assert!(script.contains(
        "\ncp app/src/assets/icons/*.svg app/src/assets/rewards/emblem-*.svg app/dist/terrain/icons/\n"
    ));
}

/// A name written as a literal in Swift (`GameIcon(name: "mark-heal")`) has its file, and is not a retired resource
/// glyph (`ResourceArt` paints those) or the wide wordmark.
#[test]
fn every_icon_a_page_names_exists() {
    let names = names();
    let dir = repo().join("mobile/ios/App/LegatumEngine/Sources/LegatumEngine");
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for rest in text.split("GameIcon(name: \"").skip(1) {
            let name = rest.split('"').next().unwrap();
            // A name put together at run time can't be checked here.
            if name.contains("\\(") {
                continue;
            }
            assert!(
                !name.starts_with("resource-") && !name.starts_with("logo-"),
                "{}: {name} is not for GameIcon",
                path.display()
            );
            assert!(
                names.iter().any(|n| n == name),
                "{}: no icon {name}",
                path.display()
            );
        }
    }
}

/// Every icon the turn report and the game report give a line has its file (a treaty's star, an era's numeral and a
/// natural wonder's painting are drawn by `NewsGlyph`).
#[test]
fn every_icon_of_a_report_line_exists() {
    let names = names();
    let report = include_str!("../../client/src/report/icon.rs");
    let game = include_str!("../../client/src/postgame.rs");
    let told = game.split("icon: match").skip(1);
    let mut seen = 0;
    for source in std::iter::once(report).chain(told.map(|s| &s[..s.find("},").unwrap()])) {
        for name in source.split('"').skip(1).step_by(2) {
            let icon =
                name.contains('-') && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
            if !icon || name.starts_with("treaty-") || name.ends_with('-') {
                continue;
            }
            if let Some(res) = name.strip_prefix("resource-") {
                let art = repo().join(format!("app/src/assets/resources/{res}-64.png"));
                assert!(art.is_file(), "no resource art {}", art.display());
                seen += 1;
                continue;
            }
            assert!(names.iter().any(|n| n == name), "no icon {name}");
            seen += 1;
        }
    }
    assert!(seen > 40, "{seen} icons");
}
