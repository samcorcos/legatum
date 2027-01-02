//! Adversarial fuzzing & safety stress suite for `crates/archive`.
//! Covers corrupted/truncated/gzip-bomb/zstd-bomb archives, extreme metadata & stand-ins,
//! path/symlink escapes, torn/oversized index lines, and exact round-trip identity.

use flate2::{Compression, write::GzEncoder};
use legatum_archive::{Archive, Recording, encode, outside_repo, read};
use legatum_core::GameSetup;
use legatum_core::rng::Rng;
use legatum_wasm::history::{
    GuestTurnWorkload, MAX_TURN_ACTIVE_SECONDS, MAX_WORKLOAD_COUNT, StandInTurn, TurnWorkload,
};
use legatum_wasm::session::{BrainKind, OrderMap, Session};
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};

fn finished_recording(seed: u64, turns: u32) -> (Recording, Session) {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(2);
    setup.width = 24;
    setup.height = 18;
    setup.turn_limit = Some(turns);
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);
    while !session.state.finished {
        let orders = session.ai_orders();
        session.step(&orders);
    }
    let rec = session.history.clone().unwrap();
    (rec, session)
}

#[test]
fn corrupted_truncated_and_fuzzed_archive_files_never_panic() {
    let dir = tempfile::tempdir().unwrap();
    let (rec, _) = finished_recording(9001, 2);
    let zst_bytes = encode(&rec).unwrap();
    let json_bytes = serde_json::to_vec(&rec).unwrap();
    let mut gz_enc = GzEncoder::new(Vec::new(), Compression::fast());
    gz_enc.write_all(&json_bytes).unwrap();
    let gz_bytes = gz_enc.finish().unwrap();

    // Valid round-trip across all three supported extensions.
    for (name, bytes) in [
        ("ok.tape.json.zst", &zst_bytes),
        ("ok.tape.json.gz", &gz_bytes),
        ("ok.json", &json_bytes),
    ] {
        let path = dir.path().join(name);
        fs::write(&path, bytes).unwrap();
        assert_eq!(read(&path).unwrap(), rec, "round-trip failed for {name}");
    }

    // Unsupported extensions (e.g. .legatum, .txt, no extension) are refused cleanly.
    for bad_name in ["game.legatum", "game.txt", "noext"] {
        let path = dir.path().join(bad_name);
        fs::write(&path, &json_bytes).unwrap();
        assert!(read(&path).is_err(), "expected error for {bad_name}");
    }

    // Seeded byte-level truncation & bit-flip fuzzing across .zst, .gz, .json.
    let mut rng = Rng::derive(0x3298_a2c4, &[1]);
    let samples: [(&str, &[u8]); 3] = [
        ("fuzz.zst", &zst_bytes),
        ("fuzz.gz", &gz_bytes),
        ("fuzz.json", &json_bytes),
    ];
    for case in 0..120u64 {
        let (name, original) = samples[(case as usize) % samples.len()];
        let mut mutated = original.to_vec();
        match rng.range(0, 4) {
            0 => {
                // Truncate to a random prefix.
                let len = rng.range(0, (mutated.len().saturating_sub(1)) as i64) as usize;
                mutated.truncate(len);
            }
            1 => {
                // Flip 1..=4 random bytes.
                for _ in 0..rng.range(1, 4) {
                    let idx = rng.range(0, mutated.len() as i64 - 1) as usize;
                    mutated[idx] ^= (rng.range(1, 255)) as u8;
                }
            }
            2 => {
                // Append trailing garbage.
                mutated.extend_from_slice(&[0xff, 0x00, 0xfe, 0x7b]);
            }
            3 => {
                // Pure random garbage.
                let n = rng.range(0, 256) as usize;
                mutated = (0..n).map(|_| rng.range(0, 255) as u8).collect();
            }
            _ => {
                // Deeply nested JSON.
                mutated = format!("{}{}", "[".repeat(256), "]".repeat(256)).into_bytes();
            }
        }
        let path = dir.path().join(name);
        fs::write(&path, &mutated).unwrap();
        let res = catch_unwind(AssertUnwindSafe(|| read(&path)));
        assert!(res.is_ok(), "case {case} ({name}) panicked");
    }
}

#[test]
fn decompression_bombs_hit_64_mib_limit_without_oom() {
    let dir = tempfile::tempdir().unwrap();
    let payload = vec![b' '; 65 * 1024 * 1024];

    // Gzip bomb (~65 KiB compressed -> 65 MiB uncompressed).
    let gz_path = dir.path().join("bomb.tape.json.gz");
    {
        let file = fs::File::create(&gz_path).unwrap();
        let mut enc = GzEncoder::new(file, Compression::fast());
        enc.write_all(&payload).unwrap();
        enc.finish().unwrap();
    }
    let err = read(&gz_path).unwrap_err();
    assert!(err.contains("64 MiB"), "unexpected gzip bomb error: {err}");

    // Zstd bomb (~4 KiB compressed -> 65 MiB uncompressed).
    let zst_path = dir.path().join("bomb.tape.json.zst");
    {
        let file = fs::File::create(&zst_path).unwrap();
        let mut enc = zstd::stream::write::Encoder::new(file, 1).unwrap();
        enc.write_all(&payload).unwrap();
        enc.finish().unwrap();
    }
    let err = read(&zst_path).unwrap_err();
    assert!(err.contains("64 MiB"), "unexpected zstd bomb error: {err}");
}

#[test]
fn adversarial_metadata_extreme_turns_and_stand_in_edge_cases_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let (rec, _) = finished_recording(9002, 2);
    let base: Value = serde_json::to_value(&rec).unwrap();

    type Mutator = fn(&mut Value);
    let mutations: &[(&str, Mutator)] = &[
        ("schema_version=0", |v| {
            v["metadata"]["schema_version"] = json!(0);
        }),
        ("schema_version=99", |v| {
            v["metadata"]["schema_version"] = json!(99);
        }),
        ("empty_game_id", |v| {
            v["metadata"]["game_id"] = json!("");
        }),
        ("long_game_id", |v| {
            v["metadata"]["game_id"] = json!("a".repeat(129));
        }),
        ("traversal_game_id", |v| {
            v["metadata"]["game_id"] = json!("../pwn");
        }),
        ("nul_game_id", |v| {
            v["metadata"]["game_id"] = json!("abc\0def");
        }),
        ("bad_created_at", |v| {
            v["metadata"]["created_at"] = json!("not-a-date");
        }),
        ("bad_finished_at", |v| {
            v["metadata"]["finished_at"] = json!("yesterday");
        }),
        ("first_turn=0", |v| {
            v["metadata"]["first_turn"] = json!(0);
        }),
        ("first_turn=u32::MAX", |v| {
            v["metadata"]["first_turn"] = json!(u32::MAX);
        }),
        ("turn_count=u32::MAX", |v| {
            v["metadata"]["turn_count"] = json!(u32::MAX);
        }),
        ("unknown_outcome", |v| {
            v["metadata"]["outcome"] = json!("hacked");
        }),
        ("in_progress_with_finished_at", |v| {
            v["metadata"]["outcome"] = json!("in-progress");
        }),
        ("non_consecutive_turn", |v| {
            v["tape"]["turns"][0]["turn"] = json!(999);
        }),
        ("bad_turn_hash", |v| {
            v["tape"]["turns"][0]["hash"] = json!("not-u64");
        }),
        ("bad_rules_version_seed", |v| {
            v["metadata"]["seed"] = json!("0");
        }),
        ("empty_stand_in_seats", |v| {
            v["stand_ins"] = json!([{"turn": 1, "seats": []}]);
        }),
        ("ai_seat_in_stand_ins", |v| {
            v["stand_ins"] = json!([{"turn": 1, "seats": [0]}]);
        }),
        ("oob_seat_in_stand_ins", |v| {
            v["stand_ins"] = json!([{"turn": 1, "seats": [255]}]);
        }),
        ("out_of_range_stand_in_turn", |v| {
            v["stand_ins"] = json!([{"turn": 999, "seats": [0]}]);
        }),
        ("bad_turn_time_era_0", |v| {
            v["turn_times"] = json!([{"turn": 1, "ended_at": "2026-12-26T00:00:00Z", "active_seconds": 5, "era": 0, "session_id": "s"}]);
        }),
        ("bad_turn_time_active_huge", |v| {
            v["turn_times"] = json!([{"turn": 1, "ended_at": "2026-12-26T00:00:00Z", "active_seconds": 999999, "era": 1, "session_id": "s"}]);
        }),
        ("bad_frame_time_p50_gt_p95", |v| {
            v["frame_times"] = json!([{"turn": 1, "frames": 60, "frame_p50_ms10": 500, "frame_p95_ms10": 100, "frame_max_ms": 50, "slow_frames": 0, "inputs": 0, "input_p95_ms": 0, "input_max_ms": 0, "long_tasks": 0, "long_task_ms": 0, "map_draws": 1, "map_draw_mean_ms10": 1, "map_draw_max_ms": 1, "units": 1, "cities": 1, "zoom100": 100, "canvas_mp10": 10}]);
        }),
        ("ai_seat_in_guest_workloads", |v| {
            v["guest_workloads"] = json!([{"turn": 1, "player": 0, "active_seconds": 10, "era": 1, "workload": serde_json::to_value(TurnWorkload::default()).unwrap()}]);
        }),
        ("oob_turn_in_guest_workloads", |v| {
            v["guest_workloads"] = json!([{"turn": 999, "player": 0, "active_seconds": 10, "era": 1, "workload": serde_json::to_value(TurnWorkload::default()).unwrap()}]);
        }),
        ("huge_active_seconds_in_guest_workloads", |v| {
            v["guest_workloads"] = json!([{"turn": 1, "player": 0, "active_seconds": MAX_TURN_ACTIVE_SECONDS + 1, "era": 1, "workload": serde_json::to_value(TurnWorkload::default()).unwrap()}]);
        }),
        ("huge_clicks_in_guest_workloads", |v| {
            v["guest_workloads"] = json!([{"turn": 1, "player": 0, "active_seconds": 10, "era": 1, "workload": serde_json::to_value(TurnWorkload { clicks: MAX_WORKLOAD_COUNT + 1, ..Default::default() }).unwrap()}]);
        }),
    ];

    let path = dir.path().join("adversarial.json");
    for (label, mutate) in mutations {
        let mut v = base.clone();
        mutate(&mut v);
        fs::write(&path, v.to_string()).unwrap();
        assert!(read(&path).is_err(), "accepted invalid archive: {label}");
    }

    // Valid stand-in metadata on a human seat round-trips cleanly.
    let mut setup = GameSetup::standard(
        9003,
        [
            legatum_core::Faction::India,
            legatum_core::Faction::Byzantium,
        ],
    );
    setup.players.truncate(2);
    setup.width = 24;
    setup.height = 18;
    setup.turn_limit = Some(2);
    let mut session = Session::new(&setup, |_| BrainKind::Scripted);
    session.step(&OrderMap::new());
    session
        .history
        .as_mut()
        .unwrap()
        .record_stand_ins(1, vec![0, 1]);
    let guest_row = GuestTurnWorkload {
        turn: 1,
        player: 1,
        active_seconds: 18,
        era: 1,
        workload: TurnWorkload {
            cities: 1,
            units: 2,
            clicks: 7,
            order_edits: 2,
            ..Default::default()
        },
    };
    session
        .history
        .as_mut()
        .unwrap()
        .record_guest_workload(guest_row.clone())
        .unwrap();
    session.step(&OrderMap::new());
    let rec = session.history.as_ref().unwrap();
    assert_eq!(
        rec.stand_ins,
        vec![StandInTurn {
            turn: 1,
            seats: vec![0, 1]
        }]
    );
    assert_eq!(rec.guest_workloads, vec![guest_row]);
    let archive = Archive::open(dir.path().join("store")).unwrap();
    let written = archive.write(rec).unwrap();
    let loaded = read(&written).unwrap();
    assert_eq!(&loaded, rec);
    assert_eq!(loaded.replay().unwrap().hash(), session.state.hash());
}

#[test]
fn dangling_symlink_into_legatum_checkout_and_huge_index_line_are_rejected() {
    let root = tempfile::tempdir().unwrap();

    // 1. Dangling symlink pointing inside a Legatum checkout must NOT bypass outside_repo().
    #[cfg(unix)]
    {
        let checkout = root.path().join("legatum-src");
        fs::create_dir_all(checkout.join("crates/archive/src")).unwrap();
        fs::write(checkout.join("crates/archive/src/lib.rs"), "").unwrap();
        fs::write(checkout.join(".git"), "gitdir: /tmp/x").unwrap();
        let dangling = root.path().join("dangling-link");
        std::os::unix::fs::symlink(checkout.join("nonexistent-subdir"), &dangling).unwrap();
        assert!(
            outside_repo(&dangling).is_err(),
            "dangling symlink into Legatum checkout must be refused"
        );
        assert!(
            outside_repo(&dangling.join("nested")).is_err(),
            "path through dangling symlink into Legatum checkout must be refused"
        );
    }

    // 2. Oversized non-newline line in index.jsonl must return an Err instead of OOMing.
    let store = root.path().join("archive-store");
    let archive = Archive::open(store.clone()).unwrap();
    let huge_line = "x".repeat(2 * 1024 * 1024);
    fs::write(store.join("index.jsonl"), huge_line).unwrap();
    let (rec, _) = finished_recording(9004, 1);
    assert!(
        archive.write(&rec).is_err(),
        "oversized index.jsonl line must fail cleanly"
    );

    // 3. Divergent history with same game_id is rejected without overwriting the archive.
    let store2 = root.path().join("archive-store-2");
    let archive2 = Archive::open(store2).unwrap();
    let (rec_a, _) = finished_recording(9005, 1);
    let (mut rec_b, _) = finished_recording(9006, 1);
    rec_b.metadata.game_id = rec_a.metadata.game_id.clone();
    rec_b.metadata.created_at = rec_a.metadata.created_at.clone();
    let path_a = archive2.write(&rec_a).unwrap();
    assert!(archive2.write(&rec_b).is_err());
    assert_eq!(read(&path_a).unwrap(), rec_a);
}

#[test]
fn oversized_metadata_write_is_rejected_before_committing_and_store_stays_usable() {
    let root = tempfile::tempdir().unwrap();
    let store = root.path().join("archive-store-oversized");
    let archive = Archive::open(store.clone()).unwrap();

    // Create a recording with a 1 MiB seat name, stop it as abandoned so finished_at is set,
    // and verify the writer rejects it before creating the archive file or appending to index.jsonl.
    let mut setup = GameSetup::all_ai(9007);
    setup.players.truncate(2);
    setup.width = 24;
    setup.height = 18;
    setup.players[0].name = "A".repeat(1024 * 1024);
    let state = legatum_core::new_game(&setup);
    let mut oversized = Recording::new(&state);
    oversized.stop("abandoned");
    oversized
        .validate()
        .expect("oversized seat recording validates");

    let rel = Archive::relative_path(&oversized).unwrap();
    let err = archive
        .write(&oversized)
        .expect_err("writer must reject metadata whose serialized index line exceeds 1 MiB");
    assert!(err.contains("1 MiB"), "unexpected error: {err}");
    assert!(
        !store.join(&rel).exists(),
        "rejected oversized archive must not be committed to disk"
    );

    // Reopen the store from scratch and confirm an ordinary second game writes and reads cleanly.
    let reopened = Archive::open(store).unwrap();
    let (normal, _) = finished_recording(9008, 1);
    let written = reopened
        .write(&normal)
        .expect("reopened store must remain usable after rejected oversized write");
    assert_eq!(read(&written).unwrap(), normal);
}
