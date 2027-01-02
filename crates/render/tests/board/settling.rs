//! What has just been built comes in a puff of dust (`board/settling.rs`).
use super::*;

const TOWN: i32 = 5 * SIZE[0] + 4;
const MINE: i32 = 5 * SIZE[0] + 6;
const WONDER: i32 = 4 * SIZE[0] + 5;

/// One turn of a small country: before it (0), and after its town has grown, its mine is dug and its wonder is finished (1).
fn send(gpu: &Gpu, board: &mut Board, turn: usize, live: bool) {
    let tiles = vec![("Grassland", live, 0); (SIZE[0] * SIZE[1]) as usize];
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    board.update(&gpu.device, &packet.to_string()).unwrap();
    let cities = serde_json::json!([0, [[TOWN, 7, 2 + turn, 3, "Sparta", 0, 0]]]);
    board.update_cities(&cities.to_string()).unwrap();
    let mine =
        serde_json::json!({"tile": MINE, "kind": "Mine", "upgraded": false, "pillaged": false});
    let works = serde_json::json!([0, vec![mine; turn]]);
    board.update_improvements(&works.to_string()).unwrap();
    let wonder = match turn {
        0 => serde_json::json!([WONDER, "MaribDam", 3]),
        _ => serde_json::json!([WONDER, "MaribDam"]),
    };
    let wonders = serde_json::json!([0, [wonder]]).to_string();
    board.update_landmarks(&wonders).unwrap();
}

/// The land alone, with no pack.
fn land(gpu: &Gpu, live: bool) -> Board {
    let known: Vec<bool> = (0..SIZE[0] * SIZE[1]).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    let tiles = vec![("Grassland", live, 0); known.len()];
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    bare_board(gpu, &packet.to_string(), (size, inland))
}

fn country(gpu: &Gpu, turn: usize, live: bool) -> Board {
    let mut board = land(gpu, live);
    // Each board has the packs of both turns, in one order.
    let mut names = std::collections::BTreeSet::new();
    for turn in [1 - turn, turn] {
        send(gpu, &mut board, turn, live);
        names.extend(board.packs_wanted());
    }
    gpu.install(&mut board, &names.into_iter().collect::<Vec<_>>());
    board
}

fn look(gpu: &Gpu, board: &mut Board, zoom: f32, seconds: f32) -> image::RgbaImage {
    let [x, y] = middle(MINE);
    // All three of them, or the mine alone where they are too big to fit.
    let off = if zoom > 4. { [0., 0.] } else { [35., 25.] };
    board
        .set_view([x - off[0], y - off[1]], zoom, 50., 0., [360., 240.])
        .unwrap();
    gpu.picture_at(board, [720, 480], seconds)
}

fn differ(a: &image::RgbaImage, b: &image::RgbaImage) -> usize {
    let near = |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| {
        a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 1)
    };
    a.pixels().zip(b.pixels()).filter(near).count()
}

/// The same game twice, and only in the first is there any dust. Both have painted the same ground from the same views.
#[test]
fn what_is_new_comes_in_dust_and_then_looks_as_if_it_had_stood_there_at_once() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut boards = [true, false].map(|settles| {
        let mut board = country(&gpu, 0, true);
        look(&gpu, &mut board, 2.4, 5.);
        assert!(!board.rising(), "a game that opens is at rest");
        if !settles {
            board.look_away();
        }
        send(&gpu, &mut board, 1, true);
        board
    });
    let mut both = |seconds| {
        let [a, b] = boards
            .each_mut()
            .map(|b| (look(&gpu, b, 2.4, seconds), b.rising()));
        assert!(!b.1);
        (differ(&a.0, &b.0), a.1)
    };
    let [first, thick, thin] = [6., 6.4, 7.1].map(&mut both);
    println!("{first:?} {thick:?} {thin:?}");
    // The dust spreads as it thins.
    assert!([first, thick, thin].iter().all(|d| d.0 > 300 && d.1));
    assert_eq!(both(7.5), (0, false));
}

/// Nothing of it in view asks for no frame, and the view comes back to it at rest.
#[test]
fn dust_out_of_view_asks_for_no_frame() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, 0, true);
    look(&gpu, &mut board, 2.4, 5.);
    send(&gpu, &mut board, 1, true);
    board
        .set_view([9000., 0.], 2.4, 50., 0., [360., 240.])
        .unwrap();
    gpu.picture_at(&mut board, [720, 480], 6.);
    assert!(!board.rising());
    look(&gpu, &mut board, 2.4, 7.5);
    assert!(!board.rising());
}

#[test]
fn nothing_settles_on_a_stopped_clock_or_on_remembered_land() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    for (live, seconds) in [(true, 0.), (false, 6.)] {
        let [a, b] = [true, false].map(|settles| {
            let mut board = country(&gpu, 0, live);
            look(&gpu, &mut board, 2.4, 5.);
            if !settles {
                board.look_away();
            }
            send(&gpu, &mut board, 1, live);
            let picture = look(&gpu, &mut board, 2.4, seconds);
            assert!(!board.rising(), "{live} {seconds}");
            picture
        });
        assert_eq!(differ(&a, &b), 0, "{live} {seconds}");
    }
}

/// The Future. One past it has the same houses, as no other two ages are sure to.
const LAST: usize = 9;

/// A town with nothing in it to keep has dust all over, and one that only changes its age keeps every house.
#[test]
fn a_founded_town_comes_in_dust_and_one_with_no_new_house_has_none() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let town = |board: &mut Board, tier: usize, era: usize| {
        let cities = serde_json::json!([0, [[TOWN, 7, tier, era, "Sparta", 0, 0]]]);
        board.update_cities(&cities.to_string()).unwrap();
    };
    let mut board = country(&gpu, 0, true);
    let mut names = std::collections::BTreeSet::new();
    for era in [1, 5, LAST] {
        town(&mut board, 0, era);
        names.extend(board.packs_wanted());
    }
    gpu.install(&mut board, &names.into_iter().collect::<Vec<_>>());
    let look = |board: &mut Board, seconds| {
        let view = [360., 240.];
        board.set_view(middle(TOWN), 2.4, 50., 0., view).unwrap();
        gpu.picture_at(board, [720, 480], seconds)
    };
    // Founded, and then built anew in another age: there is nothing to keep either time.
    board.update_cities("[0, []]").unwrap();
    look(&mut board, 5.);
    for (era, start) in [(1, 6.), (5, 8.)] {
        town(&mut board, 0, era);
        let [first, thick] = [0., 0.35].map(|t| look(&mut board, start + t));
        assert!(board.rising(), "{era}");
        let rest = look(&mut board, start + 1.6);
        // The dust hides the houses, and none of it is left.
        let houses = differ(&thick, &rest).min(differ(&first, &thick));
        println!("{era}: {houses}");
        assert!(houses > 15_000, "{era}: {houses}");
        assert!(!board.rising(), "{era}");
    }
    town(&mut board, 0, LAST);
    board.look_away();
    look(&mut board, 10.);
    // The page sends a piece of the shore again, which lays the town out anew. That builds no house either.
    let known: Vec<bool> = (0..SIZE[0] * SIZE[1]).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let piece = [156, 153, 1, 1];
    board
        .update_shores(&gpu.device, &gpu.queue, size, piece, &[255, 0, 90, 58])
        .unwrap();
    town(&mut board, 0, LAST + 1);
    look(&mut board, 11.);
    assert!(!board.rising(), "every house was there before");
}

/// In play the pack of a finished wonder, or of a town's next look, is asked for only once it is needed.
#[test]
fn what_comes_with_a_pack_that_is_still_loading_has_its_dust_once_it_is_here() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let change = |board: &mut Board, k: &str, done: bool| {
        if k == "wonder" {
            let row = match done {
                false => serde_json::json!([WONDER, "MaribDam", 3]),
                true => serde_json::json!([WONDER, "MaribDam"]),
            };
            let rows = serde_json::json!([0, [row]]).to_string();
            board.update_landmarks(&rows).unwrap();
        } else {
            let era = if done { 5 } else { 1 };
            let rows = serde_json::json!([0, [[TOWN, 7, 0, era, "Sparta", 0, 0]]]).to_string();
            board.update_cities(&rows).unwrap();
        }
    };
    for k in ["wonder", "town"] {
        // The wonder's dust times out. A standing town only starts to change when the new pack comes.
        for (comes, rises) in [(6.1, true), (9., k == "town")] {
            let mut board = land(&gpu, true);
            change(&mut board, k, false);
            let wanted = board.packs_wanted();
            gpu.install(&mut board, &wanted);
            let frame = |board: &mut Board, seconds| {
                look(&gpu, board, 1.25, seconds);
                board.rising()
            };
            // An Ancient town has a finer copy, whose shaders come next, one a picture.
            let still = (0..4).find(|_| !frame(&mut board, 5.));
            assert!(still.is_some(), "{k}");
            change(&mut board, k, true);
            assert!(!frame(&mut board, 6.), "{k}: its pack is not here");
            let wanted = board.packs_wanted();
            assert!(!wanted.is_empty(), "{k}");
            gpu.install(&mut board, &wanted);
            assert_eq!(frame(&mut board, comes), rises, "{k} at {comes}");
            assert!(!frame(&mut board, comes + 1.6), "{k} at {comes}");
        }
    }
}

/// A rewind can leave the same city packet in place. Its pack may arrive several frames later.
#[test]
fn a_town_waiting_at_a_rewind_stays_solid_and_changes_without_dust() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = land(&gpu, true);
    let town = |board: &mut Board, tier| {
        let rows = serde_json::json!([0, [[TOWN, 7, tier, 4, "Sparta", 0, 0]]]);
        board.update_cities(&rows.to_string()).unwrap();
    };
    town(&mut board, 1);
    gpu.packs(&mut board);
    look(&gpu, &mut board, 1.25, 5.);
    town(&mut board, 2);
    board.look_away();
    for now in [6., 7.] {
        look(&gpu, &mut board, 1.25, now);
        assert_eq!(board.towns(), [TOWN as u32]);
        assert!(!board.rising());
    }
    let wanted = board.packs_wanted();
    assert!(!wanted.is_empty());
    gpu.install(&mut board, &wanted);
    let after = look(&gpu, &mut board, 1.25, 8.);
    assert!(!board.rising());
    assert_eq!(board.towns(), [TOWN as u32]);
    assert!(board.packs_wanted().is_empty());
    // Sending the new town again must leave the same buildings on screen.
    town(&mut board, 2);
    let again = look(&gpu, &mut board, 1.25, 8.);
    assert_eq!(differ(&after, &again), 0);
    assert!(!board.rising());
}

/// Dust belongs to what it was for. What stands there instead before its pack comes does not take it over.
#[test]
fn dust_that_waits_for_its_pack_ends_with_what_it_was_for() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // The second and the third size of a Renaissance town have a pack each.
    let town = |board: &mut Board, tier: usize| {
        let rows = serde_json::json!([0, [[TOWN, 7, tier + 1, 4, "Sparta", 0, 0]]]);
        board.update_cities(&rows.to_string()).unwrap();
    };
    // Both boards have one history, and one of them is told that nothing is new.
    let mut boards = [false, true].map(|still| {
        let mut board = land(&gpu, true);
        town(&mut board, 0);
        let wanted = board.packs_wanted();
        gpu.install(&mut board, &wanted);
        (board, still)
    });
    let mut both = |tier, load: bool, seconds| {
        let [a, b] = boards.each_mut().map(|(board, still)| {
            town(board, tier);
            if load {
                let wanted = board.packs_wanted();
                assert!(!wanted.is_empty());
                gpu.install(board, &wanted);
            }
            if *still {
                board.look_away();
            }
            let picture = look(&gpu, board, 1.25, seconds);
            assert!(!board.rising(), "at {seconds}");
            picture
        });
        assert_eq!(differ(&a, &b), 0, "at {seconds}");
    };
    both(0, false, 5.);
    both(1, false, 6.);
    // It loses people again.
    both(0, false, 6.5);
    both(0, false, 6.6);
    // It grows and shrinks between two frames, and then the pack for its larger look comes.
    boards.iter_mut().for_each(|(board, _)| town(board, 1));
    let mut late = boards.each_ref().map(|(board, _)| board.packs_wanted());
    assert!(late[0] == late[1] && !late[0].is_empty());
    let late = std::mem::take(&mut late[0]);
    for (board, still) in &mut boards {
        town(board, 0);
        gpu.install(board, &late);
        if *still {
            board.look_away();
        }
    }
    let [a, b] = boards
        .each_mut()
        .map(|(board, _)| look(&gpu, board, 1.25, 6.8));
    assert!(boards.iter().all(|(board, _)| !board.rising()));
    assert_eq!(differ(&a, &b), 0);
}

/// When a town changes again while its old dust is waiting for a pack or already running,
/// the old dust must end instead of carrying over to the new state.
#[test]
fn a_towns_old_dust_ends_when_it_changes_again() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let town = |board: &mut Board, tier: usize| {
        let rows = serde_json::json!([0, [[TOWN, 7, tier, 4, "Sparta", 0, 0]]]);
        board.update_cities(&rows.to_string()).unwrap();
    };

    // 1. Dust is due (waiting for an unloaded pack on a newly founded town).
    // Preload only the smaller Renaissance pack so shrinking to tier 1 can stand immediately.
    let mut board = land(&gpu, true);
    gpu.install(&mut board, &["town-renaissance-town".into()]);
    look(&gpu, &mut board, 1.25, 5.);
    assert!(board.towns().is_empty());

    // Found a tier-2 Renaissance town whose pack ("town-renaissance-city") is not loaded yet.
    // Because no town stands here yet, it is not held in waiting_towns; its dust is due.
    town(&mut board, 2);
    look(&gpu, &mut board, 1.25, 6.);
    assert!(board.towns().is_empty());
    assert!(!board.rising(), "unloaded pack has not started dust yet");

    // Shrink to tier 1 before the tier-2 pack arrives. The waiting dust must end rather than
    // firing on the shrunken town.
    town(&mut board, 1);
    look(&gpu, &mut board, 1.25, 6.5);
    assert_eq!(board.towns(), [TOWN as u32]);
    assert!(!board.rising(), "shrinking must end waiting town dust");

    // 2. Dust has already started (under way), then the town shrinks back.
    gpu.install(&mut board, &["town-renaissance-city".into()]);
    town(&mut board, 2);
    look(&gpu, &mut board, 1.25, 7.);
    assert!(board.rising(), "growing to tier 2 starts dust");

    town(&mut board, 1);
    look(&gpu, &mut board, 1.25, 7.1);
    assert_eq!(board.towns(), [TOWN as u32]);
    assert!(!board.rising(), "shrinking must end running town dust");
}

/// A tomb or a wonder's building site has the hex to itself. The work under it was built before the player saw it bare.
#[test]
fn a_work_that_something_else_hides_has_no_dust_once_it_is_bare() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let show = |board: &mut Board, mine: bool, over: Option<&str>, seconds| {
        let work =
            serde_json::json!({"tile": MINE, "kind": "Mine", "upgraded": false, "pillaged": false});
        let works = serde_json::json!([0, vec![work; mine.into()]]);
        board.update_improvements(&works.to_string()).unwrap();
        let site = serde_json::json!({"tile": MINE, "kind": "Tomb"});
        let sites = serde_json::json!([0, vec![site; (over == Some("tomb")).into()]]);
        board.update_sites(&sites.to_string()).unwrap();
        let mark = serde_json::json!([MINE, "GrandCanal", 1]);
        let marks = serde_json::json!([0, vec![mark; (over == Some("wonder")).into()]]);
        board.update_landmarks(&marks.to_string()).unwrap();
        look(&gpu, board, 1.25, seconds);
        board.rising()
    };
    for over in ["wonder", "tomb"] {
        // Every pack is here, and both come at once.
        let mut board = country(&gpu, 0, true);
        assert!(!show(&mut board, false, None, 5.));
        show(&mut board, true, Some(over), 6.);
        assert_eq!(board.landmarks().contains(&(MINE as u32)), over == "wonder");
        assert!(!show(&mut board, true, Some(over), 7.5));
        assert!(!show(&mut board, true, None, 7.6), "{over}: every pack");
        assert!(board.works().contains(&(MINE as u32)));
        let sides = board.work_sides();
        let [_, x, y, far] = *sides.iter().find(|s| s[0] == MINE as f32).expect("it");
        // On one side of its hex, and off the middle.
        assert!((15. ..28.).contains(&x.hypot(y)) && (8. ..20.).contains(&far));

        // The mine waits for its pack, and what hides it comes and goes meanwhile. A tomb may take the mine's own row too.
        for stays in [true, over == "wonder"] {
            let mut board = land(&gpu, true);
            show(&mut board, false, None, 5.);
            assert!(!show(&mut board, true, None, 6.), "its pack is not here");
            show(&mut board, stays, Some(over), 6.1);
            let mut wanted = board.packs_wanted();
            // The work's own pack is the last to come.
            wanted.retain(|name| name != "works");
            gpu.install(&mut board, &wanted);
            show(&mut board, stays, Some(over), 6.2);
            show(&mut board, true, None, 6.9);
            gpu.install(&mut board, &["works".into()]);
            assert!(!show(&mut board, true, None, 7.), "{over}: {stays}");
        }
    }
}

/// A town whose new age builds nothing: some ages share a look, and the turn tells of growth before it tells of the age.
#[test]
fn an_age_that_changes_no_house_starts_no_dust_and_ends_none() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let town = |board: &mut Board, tier: usize, era: usize| {
        let rows = serde_json::json!([0, [[TOWN, 7, tier, era, "Sparta", 0, 0]]]);
        board.update_cities(&rows.to_string()).unwrap();
    };
    let load = |board: &mut Board| {
        let wanted = board.packs_wanted();
        assert!(!wanted.is_empty());
        gpu.install(board, &wanted);
    };
    // Its pack comes only once the age has changed.
    let mut board = land(&gpu, true);
    town(&mut board, 0, LAST);
    look(&gpu, &mut board, 1.25, 5.);
    town(&mut board, 0, LAST + 1);
    look(&gpu, &mut board, 1.25, 6.);
    load(&mut board);
    look(&gpu, &mut board, 1.25, 6.1);
    assert!(!board.rising(), "every house was there before");
    // It grows, and the age follows while it has its dust. The other board is told of both at once.
    let mut boards = [5, 6].map(|era| {
        let mut board = land(&gpu, true);
        town(&mut board, 0, 5);
        load(&mut board);
        look(&gpu, &mut board, 1.25, 5.);
        town(&mut board, 1, era);
        look(&gpu, &mut board, 1.25, 6.);
        assert!(board.rising(), "{era}");
        look(&gpu, &mut board, 1.25, 6.2);
        town(&mut board, 1, 6);
        board
    });
    let mut both = |seconds| {
        let [a, b] = boards
            .each_mut()
            .map(|board| (look(&gpu, board, 1.25, seconds), board.rising()));
        assert_eq!(differ(&a.0, &b.0), 0, "at {seconds}");
        assert_eq!(a.1, b.1);
        a
    };
    let (way, last) = (both(6.3), both(7.5));
    assert!(way.1 && !last.1);
    assert!(differ(&way.0, &last.0) > 100, "its dust is gone too soon");
}

/// Two boards that differ in their owner's colour alone tell where the pennant is. The wind lifts and drops its cloth by some pixels from
/// one second to the next, so it is measured against that of the same town where it has stood all along, at the same second.
#[test]
fn a_pennant_comes_with_its_roof() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let pair = || {
        [[200, 40, 40], [40, 80, 200]].map(|color| {
            let mut board = land(&gpu, true);
            let town = serde_json::json!([0, [[TOWN, 7, 0, 1, "Sparta", 0, 0, 0, color]]]);
            board.update_cities(&town.to_string()).unwrap();
            let wanted = board.packs_wanted();
            gpu.install(&mut board, &wanted);
            (board, town)
        })
    };
    let (mut boards, mut old) = (pair(), pair());
    let look = |boards: &mut [(Board, serde_json::Value); 2], zoom, seconds| {
        boards.each_mut().map(|(board, _)| {
            let view = [360., 240.];
            board.set_view(middle(TOWN), zoom, 50., 0., view).unwrap();
            gpu.picture_at(board, [720, 480], seconds)
        })
    };
    // How many pixels of the pennant show, and how far down the screen they are on average.
    let row = |[a, b]: [image::RgbaImage; 2]| {
        let changed = a.enumerate_pixels().filter(|(x, y, p)| {
            let q = b.get_pixel(*x, *y);
            p.0.iter().zip(q.0).any(|(p, q)| p.abs_diff(q) > 8)
        });
        let rows: Vec<_> = changed.map(|(_, y, _)| y as f32).collect();
        (rows.len(), rows.iter().sum::<f32>() / rows.len() as f32)
    };
    // At normal zoom the pole is drawn over twice as long as close up.
    for (zoom, start) in [(3., 5.), (1.25, 10.)] {
        let towns = |boards: &mut [(Board, serde_json::Value); 2], there: bool| {
            for (board, town) in boards {
                let none = serde_json::json!([0, []]);
                let cities = if there { &*town } else { &none };
                board.update_cities(&cities.to_string()).unwrap();
            }
        };
        towns(&mut boards, false);
        look(&mut boards, zoom, start);
        assert!(row(look(&mut old, zoom, start)).0 > 20);
        towns(&mut boards, true);
        // None of it stands on the bare ground, unlike where the town was there before, and it is in its place as the dust thins.
        assert_eq!(row(look(&mut boards, zoom, start + 1.)).0, 0);
        for later in [2., 2.6] {
            let [new, old] = [&mut boards, &mut old].map(|b| row(look(b, zoom, start + later)));
            println!("{zoom} {later}: {new:?} {old:?}");
            assert!(new.0 > 20 && (new.1 - old.1).abs() < 3.);
        }
    }
}

/// Until the dust hides it, a town that grows and a wonder that comes further look as they did.
#[test]
fn what_was_there_before_shows_until_the_dust_hides_it() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, 0, true);
    let look = |board: &mut Board, tile, seconds| {
        let view = [360., 240.];
        board.set_view(middle(tile), 3., 50., 0., view).unwrap();
        gpu.picture_at(board, [720, 480], seconds)
    };
    // Walls that are being built stay where they were too.
    let ringed = |board: &mut Board, tier: u32| {
        let cities = serde_json::json!([0, [[TOWN, 7, tier, 3, "Sparta", 5, 0]]]);
        board.update_cities(&cities.to_string()).unwrap();
    };
    ringed(&mut board, 2);
    let wanted = board.packs_wanted();
    gpu.install(&mut board, &wanted);
    let before = look(&mut board, TOWN, 1.);
    ringed(&mut board, 3);
    let [now, later] = [2., 4.].map(|seconds| differ(&before, &look(&mut board, TOWN, seconds)));
    println!("walls: {now} {later}");
    assert!(2 * now < later, "walls: {now} {later}");
    send(&gpu, &mut board, 0, true);
    let before = [TOWN, WONDER].map(|tile| look(&mut board, tile, 5.));
    send(&gpu, &mut board, 1, true);
    let first = [TOWN, WONDER].map(|tile| look(&mut board, tile, 6.));
    let rest = [TOWN, WONDER].map(|tile| look(&mut board, tile, 8.));
    for k in 0..2 {
        let [now, later] = [&first, &rest].map(|then| differ(&before[k], &then[k]));
        println!("{now} {later}");
        // The ground under a town takes its new shape at once, and the grass moves.
        assert!(2 * now < later, "{k}: {now} {later}");
    }
}

/// The page sends a turn in several packets, a few frames apart.
#[test]
fn another_packet_during_the_dust_changes_nothing_in_it() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let work = |tile: i32| serde_json::json!({"tile": tile, "kind": "Mine", "upgraded": false, "pillaged": false});
    let look = |board: &mut Board, seconds| look(&gpu, board, 4.8, seconds);
    let mut boards = [false, true].map(|more| {
        let mut board = country(&gpu, 0, true);
        // Its place far off is already painted.
        for (works, seconds) in [(vec![work(2), work(MINE)], 1.), (vec![], 5.)] {
            let works = serde_json::json!([0, works]).to_string();
            board.update_improvements(&works).unwrap();
            board.look_away();
            look(&mut board, seconds);
        }
        (board, more)
    });
    let [one, two] = boards.each_mut().map(|(board, more)| {
        let send = |board: &mut Board, works: Vec<serde_json::Value>| {
            let works = serde_json::json!([0, works]).to_string();
            board.update_improvements(&works).unwrap();
        };
        send(board, vec![work(MINE)]);
        look(board, 6.);
        if *more {
            send(board, vec![work(2), work(MINE)]);
        }
        [6.04, 6.08, 6.3].map(|seconds| look(board, seconds))
    });
    for (k, (a, b)) in one.iter().zip(&two).enumerate() {
        let off = differ(a, b);
        println!("{k}: {off}");
        assert!(off < 200, "{k}: {off}");
    }
}

/// A captured town is not a new one.
#[test]
fn a_capture_ends_the_dust_of_a_town() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, 0, true);
    look(&gpu, &mut board, 1.25, 5.);
    for (owner, seconds, dust) in [("Sparta", 6., true), ("Rome", 6.1, false)] {
        let cities = serde_json::json!([0, [[TOWN, 7, 3, 3, owner, 0, 0]]]);
        board.update_cities(&cities.to_string()).unwrap();
        look(&gpu, &mut board, 1.25, seconds);
        assert_eq!(board.rising(), dust, "{owner}");
    }
}

/// A Royal Tomb may move to the next hex, or come before its moment in the turn, and its row does not say which.
#[test]
fn a_tomb_stands_at_once() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, 0, true);
    for (n, (tile, kind)) in [(MINE, "TombStage3"), (MINE, "Tomb"), (MINE + 1, "Tomb")]
        .into_iter()
        .enumerate()
    {
        look(&gpu, &mut board, 1.25, 5. + n as f32);
        let rows = serde_json::json!([0, [{"tile": tile, "kind": kind}]]);
        board.update_sites(&rows.to_string()).unwrap();
        look(&gpu, &mut board, 1.25, 5.5 + n as f32);
        assert!(!board.rising(), "{kind} {tile}");
    }
    // It takes the hex of a mine that still has its dust, and leaves it again.
    let mut show = |mine: bool, tomb: bool, seconds| {
        let work =
            serde_json::json!({"tile": MINE, "kind": "Mine", "upgraded": false, "pillaged": false});
        let works = serde_json::json!([0, vec![work; mine.into()]]);
        board.update_improvements(&works.to_string()).unwrap();
        let site = serde_json::json!({"tile": MINE, "kind": "Tomb"});
        let sites = serde_json::json!([0, vec![site; tomb.into()]]);
        board.update_sites(&sites.to_string()).unwrap();
        look(&gpu, &mut board, 1.25, seconds);
        board.rising()
    };
    assert!(!show(false, false, 9.));
    assert!(show(true, false, 10.));
    assert!(!show(false, true, 10.1), "the tomb took the mine's dust");
    assert!(!show(true, false, 10.2), "the mine had its dust twice");
}

/// Strips to look at, in the folder `LEGATUM_BOARD`: a turn's works as they come, at three zooms.
#[test]
#[ignore = "draws pictures to look at"]
fn settling_pictures() {
    let folder = PathBuf::from(std::env::var("LEGATUM_BOARD").unwrap());
    let gpu = gpu().unwrap();
    for zoom in [1.25, 2.6, 4.8] {
        let mut board = country(&gpu, 0, true);
        let mut strip = image::RgbaImage::new(720 * 4, 480 * 3);
        let mut put = |n: i64, picture| {
            image::imageops::replace(&mut strip, &picture, 720 * (n % 4), 480 * (n / 4));
        };
        put(0, look(&gpu, &mut board, zoom, 5.));
        send(&gpu, &mut board, 1, true);
        for n in 1..12 {
            put(n, look(&gpu, &mut board, zoom, 6. + (n - 1) as f32 * 0.12));
        }
        let name = format!("settling-{zoom}.png");
        strip.save(folder.join(name)).unwrap();
    }
}

/// The same pack draws both sizes. A kept ground page must lose the old grass.
#[test]
fn a_classical_city_repaints_its_yard_at_thirteen() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let town = |board: &mut Board, tier: usize| {
        let rows = serde_json::json!([0, [[TOWN, 7, tier, 2, "Sparta", 0, 0]]]);
        board.update_cities(&rows.to_string()).unwrap();
    };
    let [grown, fresh] = [2, 3].map(|tier| {
        let mut board = land(&gpu, true);
        town(&mut board, tier);
        let wanted = board.packs_wanted();
        gpu.install(&mut board, &wanted);
        let before = look(&gpu, &mut board, 1.25, 5.);
        town(&mut board, 3);
        board.look_away();
        let after = look(&gpu, &mut board, 1.25, 6.);
        if tier == 2 {
            assert!(differ(&before, &after) > 0);
        }
        after
    });
    assert_eq!(differ(&grown, &fresh), 0);
}
