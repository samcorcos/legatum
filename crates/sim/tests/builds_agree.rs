//! Two builds of the same source must play the same games.
//!
//! The test profile and `release` optimize differently, so code that depends on where the compiler
//! puts things can play the same game twice in one build and still differ in the other (#4317).
//! This builds `release`, so it runs only in CI, or by hand:
//! `CI=true cargo test --profile ci-test -p legatum-sim --test builds_agree`.

use std::path::Path;
use std::process::Command;

#[test]
fn an_optimized_build_plays_the_same_games_as_this_one() {
    if std::env::var_os("CI").is_none() {
        eprintln!("skipped: set CI=true to build and compare `release`");
        return;
    }
    let this = Path::new(env!("CARGO_BIN_EXE_legatum-sim"));
    let target = this.ancestors().nth(2).unwrap();
    assert!(
        !this.starts_with(target.join("release")),
        "run this test in another profile than `release`, for example ci-test"
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let build = Command::new(env!("CARGO"))
        .args(["build", "--release", "-p", "legatum-sim"])
        .args(["--bin", "legatum-sim", "--target-dir"])
        .arg(target)
        .current_dir(&root)
        .status()
        .unwrap();
    assert!(build.success(), "release build failed");
    let compared = Command::new("python3")
        .arg(root.join("tools/sim/compare_games.py"))
        .arg(this)
        .arg(target.join("release/legatum-sim"))
        .output()
        .unwrap();
    assert!(
        compared.status.success(),
        "the two builds differ:\n{}{}",
        String::from_utf8_lossy(&compared.stdout),
        String::from_utf8_lossy(&compared.stderr)
    );
}
