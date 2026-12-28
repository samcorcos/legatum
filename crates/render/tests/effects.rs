//! A turn's fights (`legatum_render::effects`) against the web map's own drawing of them at fixed moments, what a
//! crowded turn costs a frame, and the units and bars that move with them.
//!
//! `fixtures/effects-web.txt` holds cases in pairs of lines, as `marks-web.txt` does: a JSON case (camera in CSS px,
//! size, device pixel ratio, the turn's events, the units and cities they name, and the moment), then the web's
//! blocks (`tools/render-golden/web-marks.cjs --effects`, then `blocks.py --marks`). The effects are drawn alone over
//! the map's background colour. Needs a GPU adapter (lavapipe will do): without one it says so and passes, unless
//! LEGATUM_REQUIRE_GPU is set.
//!
//! `cargo test -p legatum-render --test effects -- --ignored --nocapture print` prints fresh case
//! lines. `EFFECTS_DUMP=<dir>` writes the native frames (`native_<n>.rgba`).

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use legatum_client::combat_fx::{
    CUE_FADE_MS, CUE_HOLD_MS, CombatPlan, battle_cues, build_combat_plan, cues_at, seen_events,
};
use legatum_core::hex::Hex;
use legatum_core::view::PlayerView;

use legatum_render::pieces::{Piece, PieceFx, Placed, Seats, SpriteQuad};
use legatum_render::terrain::TerrainArt;
use legatum_render::{Camera, Effects, Headless, Mesh, Pieces, palette};
use serde_json::{Value, json};

const SAVE: &str = "p892-sea-rect-t141";

fn gpu() -> Option<Headless> {
    let gpu = Headless::new();
    if gpu.is_none() {
        assert!(
            std::env::var_os("LEGATUM_REQUIRE_GPU").is_none(),
            "LEGATUM_REQUIRE_GPU is set but no GPU adapter was found"
        );
        eprintln!("NOTE: no GPU adapter; the effects tests did not run");
    }
    gpu
}

/// The save's view with a case's units, cities and eras, everything in sight.
fn case_view(case: &Value) -> PlayerView {
    let mut v = serde_json::to_value(common::view(SAVE)).unwrap();
    for list in ["units", "cities"] {
        let template = v[list][0].clone();
        let all: Vec<Value> = case["view"][list]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| {
                let mut one = template.clone();
                for (k, value) in x.as_object().unwrap() {
                    one[k] = value.clone();
                }
                one
            })
            .collect();
        v[list] = all.into();
    }
    v["aircraft"] = json!([]);
    for p in case["view"]["players"].as_array().unwrap() {
        let id = p["id"].as_u64().unwrap() as usize;
        v["players"][id]["era"] = p["era"].clone();
    }
    for t in v["tiles"].as_array_mut().unwrap() {
        t["visible"] = true.into();
    }
    serde_json::from_value(v).unwrap()
}

fn plan_of(case: &Value, view: &PlayerView) -> CombatPlan {
    let events = seen_events(&case["events"]);
    assert_eq!(
        events.len(),
        case["events"].as_array().unwrap().len(),
        "every event reads"
    );
    build_combat_plan(&events, Some(view), view, false).expect("a fight")
}

fn camera(case: &Value) -> (Camera, u32, u32, f64) {
    let n = |v: &Value| v.as_f64().unwrap();
    let dpr = n(&case["dpr"]);
    let camera = Camera {
        center: [n(&case["cam"]["x"]) as f32, n(&case["cam"]["y"]) as f32],
        zoom: (n(&case["cam"]["zoom"]) * dpr) as f32,
    };
    let px = |k: &str| (n(&case[k]) * dpr).round() as u32;
    (camera, px("w"), px("h"), dpr)
}

fn native(gpu: &mut Headless, art: &Arc<TerrainArt>, case: &Value) -> (Vec<u8>, usize, usize) {
    let (cam, w, h, dpr) = camera(case);
    let view = case_view(case);
    let plan = plan_of(case, &view);
    let t = case["t"].as_f64().unwrap();
    let cues = battle_cues(&seen_events(&case["events"]), &view);
    let delay = |hex: Hex| plan.cue_delay.get(&hex).copied().unwrap_or(0.0);
    let cues = cues_at(&cues, t, false, Some(&delay), Some(&|h| plan.cue_leave(h)));
    let mut effects = Effects::new(art.clone(), dpr);
    let frame = effects.frame(
        Some((&plan, t)),
        &cues,
        &Seats::of(&view),
        &cam,
        w as f32,
        h as f32,
    );
    gpu.set_effects(frame);
    let rgba = gpu.render(&Mesh::default(), &cam, w, h);
    (rgba, w as usize, h as usize)
}

#[test]
fn effects_match_the_web_map() {
    let Some(mut gpu) = gpu() else { return };
    let lines: Vec<&str> = include_str!("fixtures/effects-web.txt")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert!(
        lines.len() >= 16 && lines.len().is_multiple_of(2),
        "cases come in pairs"
    );
    let bg = palette::BACKGROUND;
    let mut failures = Vec::new();
    for (n, pair) in lines.chunks(2).enumerate() {
        let case: Value = serde_json::from_str(pair[0]).unwrap();
        let name = case["name"].as_str().unwrap();
        let (rgba, w, h) = native(&mut gpu, &common::art(), &case);
        if let Ok(dir) = std::env::var("EFFECTS_DUMP") {
            std::fs::write(format!("{dir}/native_{n}.rgba"), &rgba).unwrap();
        }
        let p: Vec<&str> = pair[1].split(' ').collect();
        assert_eq!(p[0], "blocks");
        let at = |i: usize| p[i].parse::<usize>().unwrap();
        let (x0, y0, x1, y1) = (at(1), at(2), at(3), at(4));
        let web: Vec<u8> = (0..p[5].len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&p[5][i..i + 2], 16).unwrap())
            .collect();
        let (mut sum, mut worst, mut k) = (0.0f64, (0.0f64, 0, 0), 0);
        for by in (y0..y1).step_by(8) {
            for bx in (x0..x1).step_by(8) {
                let mut d = 0.0f64;
                for c in 0..3 {
                    let mut s = 0u32;
                    for y in by..by + 8 {
                        for x in bx..bx + 8 {
                            s += rgba[4 * (y * w + x) + c] as u32;
                        }
                    }
                    d = d.max((s as f64 / 64.0 - web[3 * k + c] as f64).abs());
                }
                sum += d;
                if d > worst.0 {
                    worst = (d, bx, by);
                }
                k += 1;
            }
        }
        // Outside the web's effects the native frame is bare background.
        let mut stray = 0;
        for y in 0..h {
            for x in 0..w {
                let inside = x >= x0 && x < x1 && y >= y0 && y < y1;
                let i = 4 * (y * w + x);
                if !inside && (0..3).any(|c| (rgba[i + c] as i32 - bg[c] as i32).abs() > 2) {
                    stray += 1;
                }
            }
        }
        let mean = sum / k as f64;
        let found = format!(
            "{name}: {k} blocks, mean {mean:.2}, worst {:.1} at {},{}, {stray} stray px",
            worst.0, worst.1, worst.2
        );
        eprintln!("{found}");
        // The Intercepted slip, "Razed" and looted Gold are in our own faces here (see `legatum_render::effects`).
        let bound = if case["lettered"] == json!(true) {
            60.0
        } else {
            24.0
        };
        if mean > 1.5 || worst.0 > bound || stray > 0 {
            failures.push(found);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// An installed app's art folder draws the fights exactly as the checkout does (every aircraft is in the bundle):
/// `APP_TERRAIN=<app>/terrain cargo test --release -p legatum-render --test effects -- --ignored app_bundle`, as in
/// `overlays.rs`.
#[test]
#[ignore = "needs an app's art folder"]
fn an_app_bundle_draws_as_the_checkout_does() {
    let mut gpu = gpu().expect("a GPU adapter");
    let dir = std::env::var("APP_TERRAIN").expect("APP_TERRAIN=<app>/terrain");
    let app = Arc::new(TerrainArt::load(std::path::Path::new(&dir)).expect("app art"));
    // Every aircraft, in the cases or not.
    let checkout = &common::art().pieces.plans;
    for file in std::fs::read_dir(checkout).unwrap().flatten() {
        let name = file.file_name().into_string().unwrap();
        if name.ends_with("-plan.png") {
            let ours = std::fs::read(app.pieces.plans.join(&name)).ok();
            assert!(ours == std::fs::read(file.path()).ok(), "{name}");
        }
    }
    for case in cases() {
        let ours = native(&mut gpu, &app, &case).0;
        let checkout = native(&mut gpu, &common::art(), &case).0;
        assert!(ours == checkout, "{} differs", case["name"]);
    }
}

// ---- the cases ----

fn at(col: i32, row: i32) -> Hex {
    Hex::from_offset(col, row)
}

const WE: u8 = 0;

/// A seat of another team in the save.
fn rival(view: &PlayerView) -> u8 {
    let not_ours = |p: &&legatum_core::view::PlayerPublic| p.team != view.team;
    view.players.iter().find(not_ours).unwrap().id.0
}

/// The cues of `case` at `t`, each put where the pieces of that moment say.
fn figures_at(case: &Value, t: f64) -> Vec<(String, f64, f64)> {
    let view = case_view(case);
    let plan = plan_of(case, &view);
    let (cam, w, h, dpr) = camera(case);
    let mut pieces = Pieces::new(common::art(), dpr, false);
    pieces.update(&view);
    pieces.set_fx(Some(PieceFx::at(&plan, t)));
    pieces.visible(&cam, w as f32, h as f32);
    let mut cues = battle_cues(&seen_events(&case["events"]), &view);
    pieces.place_cues(&mut cues, &cam, w as f32, h as f32);
    cues.into_iter()
        .map(|c| (c.text, c.spot.unwrap().x, c.spot.unwrap().y))
        .collect()
}

#[test]
fn a_damage_figure_goes_with_what_lost_the_health() {
    let foe = rival(&common::view(SAVE));
    let minus = |n: i32| json!(n);
    let mut s = Scene::new(3);
    s.fight(foe, "Knight", at(19, 20), at(20, 20), false);
    s.events[0]["damage_to_attacker"] = minus(12);
    let city = s.city(foe, at(20, 24), 40, false);
    // A small town's banner hangs low.
    s.cities[0]["population"] = json!(1);
    s.storm(foe, "Pikeman", at(21, 24), city, at(20, 24), false);
    s.events[1]["damage_to_defender"] = minus(8);
    s.events[1]["damage_to_attacker"] = minus(10);
    // One of theirs fell behind the banner.
    s.events.push(json!({
        "type": "UnitDestroyed", "unit": 99, "owner": foe, "unit_kind": "Spearman", "at": at(20, 23),
    }));
    let case = s.case("figures", at(20, 22), 1.2, 1.0, |p| p.clashes[0].t);
    let clash = case["t"].as_f64().unwrap();
    let fallen = figures_at(&case, clash);
    let fallen = fallen.iter().find(|c| c.0 == "Destroyed").unwrap();
    let of = |t: f64, n: i32| {
        let all = figures_at(&case, t);
        let one = all.iter().find(|c| c.0 == format!("\u{2212}{n}")).unwrap();
        (one.1, one.2)
    };
    let pieces = pieces_at(&case, 0.0).0;
    let units = || pieces.iter().filter(|p| matches!(p.piece, Piece::Unit(_)));
    // On open ground: over the unit, and steady while it lunges.
    let is_knight = |p: &&Placed| matches!(&p.piece, Piece::Unit(u) if u.slug.is_some_and(|s| s.contains("knight")));
    let knight = units().find(is_knight).unwrap();
    assert!((of(0.0, 12).0 - knight.x).abs() < 0.01 && of(0.0, 12).1 < knight.y - 30.0);
    assert_eq!(of(0.0, 12), of(clash, 12));
    // The city's is above its banner; the unit beside the city wears its own underneath, clear of the banner.
    let mut banners = pieces.iter();
    let banner = banners
        .find(|p| matches!(p.piece, Piece::Banner(_)))
        .unwrap();
    assert!(of(clash, 8).1 < banner.y - 10.0);
    assert!(fallen.2 < banner.y - 10.0, "over where it fell: {fallen:?}");
    // And no figure covers another.
    let all = figures_at(&case, clash);
    let half = |f: &(String, f64, f64)| f.0.chars().count() as f64 * 18.0 * 0.3;
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            let apart = (a.2 - b.2).abs() >= 18.0 || (a.1 - b.1).abs() >= half(a) + half(b);
            assert!(apart, "{a:?} {b:?}");
        }
    }
    let lowest = units().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!(of(clash, 10).1 > lowest + 30.0, "{:?}", of(clash, 10));
}

fn battle(over: Value) -> Value {
    let sides = json!({ "total": 10, "parts": [] });
    let mut e = json!({
        "type": "Battle", "attacker": 1, "attacker_owner": WE, "damage_to_attacker": 0, "damage_to_defender": 30,
        "attacker_hp_after": 100, "defender_hp_after": 70, "attacker_roll": 100, "defender_roll": 100, "ranged": true,
        "meeting": false, "attacker_strength": sides, "defender_strength": sides,
    });
    for (k, v) in over.as_object().unwrap() {
        e[k] = v.clone();
    }
    e
}

struct Scene {
    units: Vec<Value>,
    cities: Vec<Value>,
    events: Vec<Value>,
    era: u8,
}

impl Scene {
    fn new(era: u8) -> Scene {
        Scene {
            units: Vec::new(),
            cities: Vec::new(),
            events: Vec::new(),
            era,
        }
    }

    fn unit(&mut self, owner: u8, kind: &str, pos: Hex) -> usize {
        let id = self.units.len() + 1;
        self.units.push(json!({
            "id": id, "owner": owner, "kind": kind, "pos": pos, "hp": 100, "military": true, "siege": false,
        }));
        id
    }

    fn city(&mut self, owner: u8, pos: Hex, walls: i32, defended: bool) -> usize {
        let id = self.cities.len() + 1;
        self.cities.push(json!({
            "id": id, "owner": owner, "pos": pos, "hp": 100, "max_hp": 100, "visible": true, "walls_hp": walls,
            "walls_max_hp": 100, "has_air_defence": defended,
        }));
        id
    }

    /// `kind` of ours at `from` attacks a rival Spearman at `to`.
    fn fight(&mut self, foe: u8, kind: &str, from: Hex, to: Hex, ranged: bool) -> usize {
        let (a, d) = (self.unit(WE, kind, from), self.unit(foe, "Spearman", to));
        self.events.push(battle(json!({
            "attacker": a, "attacker_at": from, "at": to, "ranged": ranged,
            "defender": { "kind": "Unit", "unit": d, "owner": foe, "unit_kind": "Spearman" },
        })));
        d
    }

    fn storm(&mut self, foe: u8, kind: &str, from: Hex, city: usize, to: Hex, ranged: bool) {
        let a = self.unit(WE, kind, from);
        self.events.push(battle(json!({
            "attacker": a, "attacker_at": from, "at": to, "ranged": ranged,
            "defender": { "kind": "City", "city": city, "owner": foe },
        })));
    }

    fn case(
        &self,
        name: &str,
        mid: Hex,
        zoom: f64,
        dpr: f64,
        when: impl Fn(&CombatPlan) -> f64,
    ) -> Value {
        let save = common::view(SAVE);
        let [x, y] = legatum_render::geom::hex_center(mid);
        let players: Vec<Value> = save
            .players
            .iter()
            .map(|p| json!({ "id": p.id, "team": p.team, "era": self.era }))
            .collect();
        let factions: Vec<Value> = save.players.iter().map(|p| json!(p.faction)).collect();
        let mut case = json!({
            "name": name, "cam": { "x": x, "y": y, "zoom": zoom }, "w": 480, "h": 360, "dpr": dpr, "t": 0,
            "factions": factions,
            "view": {
                "me": save.me, "team": save.team, "turn": save.turn, "width": save.width, "height": save.height,
                "players": players, "units": self.units, "cities": self.cities, "aircraft": [],
            },
            "events": self.events,
        });
        let plan = plan_of(&case, &case_view(&case));
        case["t"] = json!(when(&plan).round());
        case
    }

    fn lettered(
        &self,
        name: &str,
        mid: Hex,
        zoom: f64,
        when: impl Fn(&CombatPlan) -> f64,
    ) -> Value {
        let mut case = self.case(name, mid, zoom, 1.0, when);
        case["lettered"] = json!(true);
        case
    }
}

fn cases() -> Vec<Value> {
    let foe = rival(&common::view(SAVE));
    let mut out = Vec::new();

    // Every kind of missile, short of the air.
    let mut s = Scene::new(3);
    for (row, kind) in ["Archer", "Crossbowman", "Arquebusier", "FieldCannon"]
        .into_iter()
        .enumerate()
    {
        s.fight(
            foe,
            kind,
            at(18, 21 + row as i32),
            at(21, 21 + row as i32),
            true,
        );
    }
    for (row, kind) in ["Howitzer", "CombatDrone"].into_iter().enumerate() {
        s.fight(
            foe,
            kind,
            at(22, 25 + row as i32),
            at(19, 25 + row as i32),
            true,
        );
    }
    let mid = at(20, 23);
    out.push(s.case("shots in the air", mid, 1.2, 1.0, |p| {
        p.shots[2].launch + 90.0
    }));
    out.push(s.case("shots landing", mid, 1.2, 2.0, |p| {
        p.shots[3].launch + p.shots[3].flight + 60.0
    }));
    out.push(s.case("smoke after the shots", mid, 1.2, 1.0, |p| p.volley + 150.0));
    out.push(s.case("shots zoomed out", mid, 0.5, 2.0, |p| {
        p.shots[3].launch + p.shots[3].flight * 0.6
    }));

    // Clashes: riders, muskets, a storm on a city; one of them kills.
    let mut s = Scene::new(3);
    let dead = s.fight(foe, "Knight", at(18, 21), at(19, 21), false);
    s.fight(foe, "Musketman", at(21, 22), at(20, 22), false);
    let city = s.city(foe, at(20, 24), 0, false);
    s.storm(foe, "Pikeman", at(19, 24), city, at(20, 24), false);
    s.events.push(json!({
        "type": "UnitDestroyed", "unit": dead, "owner": foe, "unit_kind": "Spearman", "at": at(19, 21),
    }));
    let mid = at(20, 22);
    out.push(s.case("clash", mid, 1.2, 1.0, |p| p.clashes[0].t + 70.0));
    out.push(s.case("a unit falls", mid, 1.5, 2.0, |p| p.deaths[0].t + 420.0));

    // A city's Walls break under a volley, then it is taken; another is razed.
    let mut s = Scene::new(2);
    let city = s.city(foe, at(20, 22), 40, false);
    s.storm(foe, "Archer", at(18, 22), city, at(20, 22), true);
    s.events[0]["damage_to_defender"] = json!(45);
    s.events
        .push(json!({ "type": "WallsBreached", "city": city, "owner": foe }));
    s.events
        .push(json!({ "type": "CityCaptured", "city": city, "from": foe, "to": WE }));
    let mid = at(20, 22);
    out.push(s.case("Walls break", mid, 1.5, 1.0, |p| p.breaches[0].t + 330.0));
    out.push(s.case("a city is taken", mid, 1.2, 1.0, |p| {
        p.captures[0].t + 350.0
    }));
    let mut s = Scene::new(2);
    s.city(foe, at(20, 22), 0, false);
    s.events.push(json!({
        "type": "CityRazed", "city": 1, "from": foe, "by": WE, "at": at(20, 22), "ordered": true,
    }));
    out.push(s.lettered("a city is razed", mid, 1.2, |p| p.captures[0].t + 500.0));
    let mut s = Scene::new(2);
    s.city(WE, at(20, 22), 0, false);
    s.events.push(json!({
        "type": "CityLooted", "city": 1, "owner": WE, "at": at(20, 22), "gold": 40, "population_lost": 1,
    }));
    out.push(s.lettered("a city is looted", mid, 1.2, |p| p.loots[0].t + 650.0));

    // The air: a strike on a unit, a strike met by a Fighter, one met by Air Defence.
    let mut s = Scene::new(8);
    let target = s.unit(WE, "Spearman", at(20, 23));
    s.events.push(battle(json!({
        "attacker": 90, "attacker_owner": foe, "at": at(20, 23), "air_strike": true,
        "defender": { "kind": "Unit", "unit": target, "owner": WE, "unit_kind": "Spearman" },
    })));
    out.push(s.case("an air strike", at(20, 22), 1.2, 1.0, |p| {
        p.shots[0].launch + 500.0
    }));
    let meet = |fighter: &str, defended: bool, down: bool| {
        let mut s = Scene::new(8);
        s.city(WE, at(18, 24), 0, defended);
        s.events.push(battle(json!({
            "attacker": 90, "attacker_owner": foe, "attacker_at": at(24, 24), "at": at(18, 24), "air_strike": true,
            "ranged": false, "damage_to_attacker": 60, "attacker_hp_after": if down { 0 } else { 40 },
            "damage_to_defender": if defended { 0 } else { 20 }, "defender_hp_after": 80,
            "defender": { "kind": "Unit", "unit": 91, "owner": WE, "unit_kind": fighter },
        })));
        s
    };
    let s = meet("Fighter", false, true);
    let mid = at(20, 23);
    out.push(s.lettered("a Fighter closes in", mid, 1.2, |p| {
        p.intercepts[0].t_meet + 420.0
    }));
    out.push(s.lettered("shot down", mid, 1.2, |p| p.intercepts[0].t_out + 900.0));
    let s = meet("JetFighter", true, false);
    out.push(s.lettered("Air Defence", mid, 1.2, |p| p.intercepts[0].t_meet + 560.0));
    // The Fighter flies home over the slip's usual place: the slip stands clear of it.
    let mut s = Scene::new(8);
    s.city(WE, at(20, 20), 0, false);
    s.events.push(battle(json!({
        "attacker": 90, "attacker_owner": foe, "attacker_at": at(17, 26), "at": at(20, 20), "air_strike": true,
        "ranged": false, "damage_to_attacker": 60, "attacker_hp_after": 40,
        "damage_to_defender": 0, "defender_hp_after": 100,
        "defender": { "kind": "Unit", "unit": 91, "owner": WE, "unit_kind": "Fighter" },
    })));
    out.push(s.lettered("the slip gives way", at(20, 21), 1.2, |p| {
        p.intercepts[0].t_out + 900.0
    }));
    out
}

#[test]
#[ignore = "prints the fixture's cases"]
fn print_cases() {
    for c in cases() {
        println!("{c}");
    }
}

// ---- the pieces under them ----

/// The pieces at moment `t` of a case's playback: where each kind is drawn (device px), how solid, and turned or not.
fn pieces_at(case: &Value, t: f64) -> (Vec<Placed>, Vec<SpriteQuad>) {
    let view = case_view(case);
    let plan = plan_of(case, &view);
    let (cam, w, h, dpr) = camera(case);
    let mut pieces = Pieces::new(common::art(), dpr, false);
    pieces.update(&view);
    pieces.set_fx(Some(PieceFx::at(&plan, t)));
    let placed = pieces.placed(&cam, w as f32, h as f32);
    (placed, pieces.visible(&cam, w as f32, h as f32))
}

fn health(placed: &[Placed], of: &str) -> Vec<i32> {
    placed
        .iter()
        .filter_map(|p| match &p.piece {
            Piece::Unit(u) if u.slug.is_some_and(|s| s.contains(of)) => Some(u.hp),
            _ => None,
        })
        .collect()
}

#[test]
fn units_lunge_bars_drain_and_the_fallen_topple_under_the_effects() {
    let foe = rival(&common::view(SAVE));
    let mut s = Scene::new(3);
    let dead = s.fight(foe, "Knight", at(19, 21), at(20, 21), false);
    s.fight(foe, "Archer", at(18, 23), at(20, 23), true);
    // The view is the one after the turn: the fallen is gone from it, the other is hurt.
    s.events.push(json!({
        "type": "UnitDestroyed", "unit": dead, "owner": foe, "unit_kind": "Spearman", "at": at(20, 21),
    }));
    let case = s.case("under", at(20, 22), 1.2, 1.0, |p| p.clashes[0].t);
    let plan = plan_of(&case, &case_view(&case));
    let clash = plan.clashes[0].t;
    let knight = |t: f64| {
        let (placed, _) = pieces_at(&case, t);
        let mut knights = placed.iter().filter(
            |p| matches!(&p.piece, Piece::Unit(u) if u.slug.is_some_and(|s| s.contains("knight"))),
        );
        knights.next().unwrap().x
    };
    assert!(knight(clash) > knight(0.0) + 5.0, "it lunges at its foe");
    assert!(
        (knight(plan.total) - knight(0.0)).abs() < 0.01,
        "and goes back"
    );

    // The shot unit's bar: full, then part way, then what the turn left it.
    let shot = &plan.shots[0];
    let hit = shot.launch + shot.flight;
    let hp = |t| health(&pieces_at(&case, t).0, "spearman");
    assert!(hp(hit).contains(&100), "{:?}", hp(hit));
    assert!(
        hp(hit + 120.0).iter().any(|&v| v > 70 && v < 100),
        "{:?}",
        hp(hit + 120.0)
    );
    assert!(hp(plan.total - 1.0).contains(&70));

    // The fallen stands, then topples and fades, then is gone.
    let turned = |t| {
        let (_, quads) = pieces_at(&case, t);
        quads
            .iter()
            .filter(|q| q.turn.is_some_and(|(_, a)| a != 0.0))
            .map(|q| q.alpha)
            .collect::<Vec<_>>()
    };
    let fall = plan.deaths[0].t;
    assert!(turned(fall - 1.0).is_empty());
    assert!(matches!(turned(fall + 500.0)[..], [a] if a > 0.0 && a < 1.0));
    assert!(turned(plan.total).is_empty());
}

/// Every moment of a turn's playback, 60 a second: what `each` makes of the frame that draws it.
fn play(effects: &mut Effects, case: &Value, mut each: impl FnMut(f64)) {
    let view = case_view(case);
    let plan = plan_of(case, &view);
    let cues = battle_cues(&seen_events(&case["events"]), &view);
    let (cam, w, h, _) = camera(case);
    let seats = Seats::of(&view);
    let delay = |hex: Hex| plan.cue_delay.get(&hex).copied().unwrap_or(0.0);
    let mut t = 0.0;
    while t < plan.total.max(CUE_HOLD_MS + CUE_FADE_MS) {
        let a = Instant::now();
        let now = cues_at(&cues, t, false, Some(&delay), Some(&|h| plan.cue_leave(h)));
        let frame = effects.frame(Some((&plan, t)), &now, &seats, &cam, w as f32, h as f32);
        std::hint::black_box(frame);
        each(a.elapsed().as_secs_f64() * 1e3);
        t += 1000.0 / 60.0;
    }
}

/// Effects with everything `case` needs painted ahead, how many paintings that is, and the milliseconds it took.
fn warmed(case: &Value) -> (Effects, usize, f64) {
    let view = case_view(case);
    let plan = plan_of(case, &view);
    let cues = battle_cues(&seen_events(&case["events"]), &view);
    let (cam, _, _, dpr) = camera(case);
    let mut effects = Effects::new(common::art(), dpr);
    let a = Instant::now();
    effects.warm(Some(&plan), &cues, &Seats::of(&view), &cam);
    let count = effects.settle();
    (effects, count, a.elapsed().as_secs_f64() * 1e3)
}

#[test]
fn a_turn_warmed_ahead_paints_nothing_while_it_plays() {
    let mut most = 0;
    for case in cases() {
        let (mut effects, count, _) = warmed(&case);
        play(&mut effects, &case, |_| ());
        assert_eq!(effects.settle(), count, "{}", case["name"]);
        most = most.max(count);
    }
    assert!(most >= 4, "the interceptions letter and fly: {most}");
}

/// The camera glides to a fight it has not shown: the units and banners there are painted before it arrives, though
/// nothing on screen needed them.
#[test]
fn a_fight_off_screen_has_its_pieces_before_the_camera_comes() {
    let mut fights = 0;
    // Shots, a clash and a fall: reading a save's view for every case takes long.
    for case in cases().into_iter().take(6) {
        let view = case_view(&case);
        let events = seen_events(&case["events"]);
        let plan = build_combat_plan(&events, Some(&view), &view, true).expect("a fight");
        let (cam, w, h, dpr) = camera(&case);
        let (w, h) = (w as f32, h as f32);
        let mut pieces = Pieces::new(common::art(), dpr, true);
        pieces.update(&view);
        let far = Camera {
            center: [cam.center[0] + 1e5, cam.center[1]],
            ..cam
        };
        let beats = plan.queue.iter().flat_map(|q| &q.beats);
        let stops: Vec<(f64, [f32; 2])> = beats
            .map(|b| (b.start, [b.center.x as f32, b.center.y as f32]))
            .collect();
        pieces.warm(&plan, &far, stops.iter().copied(), w, h);
        while !pieces.settled() {
            assert!(pieces.visible(&far, w, h).is_empty(), "nothing out here");
            std::thread::sleep(Duration::from_millis(1));
        }
        for (t, center) in stops {
            pieces.set_fx(Some(PieceFx::at(&plan, t)));
            let there = Camera { center, ..cam };
            let placed = pieces.placed(&there, w, h).len();
            let shown = pieces.visible(&there, w, h).len();
            assert!(
                shown >= placed.max(1),
                "{}: {shown} of {placed}",
                case["name"]
            );
            assert!(pieces.settled(), "{}: painted on arrival", case["name"]);
            fights += 1;
        }
    }
    assert!(fights >= 3, "only {fights} fights in the queue");
}

/// The dearest frame of each case when it paints what it needs itself, and when that was warmed ahead.
#[test]
#[ignore = "a measurement"]
fn frame_cost_of_first_use() {
    for case in cases() {
        let worst = |effects: &mut Effects| {
            let mut worst = 0.0f64;
            play(effects, &case, |ms| worst = worst.max(ms));
            worst
        };
        let cold = worst(&mut Effects::new(common::art(), camera(&case).3));
        let (mut effects, count, took) = warmed(&case);
        println!(
            "{}: worst frame {cold:.2} ms cold, {:.2} ms warmed ({count} paintings in {took:.1} ms on their thread)",
            case["name"],
            worst(&mut effects)
        );
    }
}

/// What a crowded turn costs the processor a frame, beside the same frame with nothing playing: 24 fights at once in
/// view on a phone's screen. Run alone, in release, on a quiet machine:
/// `cargo test --release -p legatum-render --test effects -- --ignored --nocapture frame_cost`.
#[test]
#[ignore = "a measurement"]
fn frame_cost_of_many_fights() {
    let foe = rival(&common::view(SAVE));
    let mut s = Scene::new(3);
    let kinds = ["Archer", "Knight", "FieldCannon", "Musketman"];
    for i in 0..24 {
        let kind = kinds[i as usize % 4];
        let ranged = i % 2 == 0;
        let (col, row) = (14 + (i % 4) * 3, 18 + i / 4 * 2);
        let to = at(col + if ranged { 2 } else { 1 }, row);
        let d = s.fight(foe, kind, at(col, row), to, ranged);
        if i % 3 == 0 {
            s.events.push(json!({
                "type": "UnitDestroyed", "unit": d, "owner": foe, "unit_kind": "Spearman", "at": to,
            }));
        }
    }
    let mut case = s.case("crowded", at(20, 23), 0.7, 3.0, |_| 0.0);
    (case["w"], case["h"]) = (json!(390), json!(844));
    let view = case_view(&case);
    let events = seen_events(&case["events"]);
    let started = Instant::now();
    let plan = build_combat_plan(&events, Some(&view), &view, true).unwrap();
    let cues = battle_cues(&events, &view);
    println!(
        "plan and cues: {:.3} ms",
        started.elapsed().as_secs_f64() * 1e3
    );
    let plan = plan.skipped_at(0.0).unwrap_or(plan);
    let (cam, w, h, dpr) = camera(&case);
    let (w, h) = (w as f32, h as f32);
    let mut pieces = Pieces::new(common::art(), dpr, false);
    let mut effects = Effects::new(common::art(), dpr);
    pieces.update(&view);
    let end = plan.total.max(CUE_HOLD_MS + CUE_FADE_MS);
    let mut costs = [Vec::new(), Vec::new(), Vec::new()];
    // The first pass paints what the frames need (the phone does that on other threads:
    // `Pieces` in the background, `Effects::warm` as the playback starts).
    for pass in 0..4 {
        let mut t = 0.0;
        while t < end {
            pieces.set_fx(None);
            let a = Instant::now();
            std::hint::black_box(pieces.visible(&cam, w, h));
            let rest = a.elapsed();
            let a = Instant::now();
            pieces.set_fx(Some(PieceFx::at(&plan, t)));
            std::hint::black_box(pieces.visible(&cam, w, h));
            let moving = a.elapsed();
            let a = Instant::now();
            let delay = |hex: Hex| plan.cue_delay.get(&hex).copied().unwrap_or(0.0);
            let now = cues_at(&cues, t, false, Some(&delay), Some(&|h| plan.cue_leave(h)));
            let seats = Seats::of(&view);
            std::hint::black_box(effects.frame(Some((&plan, t)), &now, &seats, &cam, w, h));
            let drawn = a.elapsed();
            if pass > 0 {
                for (v, d) in costs.iter_mut().zip([rest, moving, drawn]) {
                    v.push(d.as_secs_f64() * 1e3);
                }
            }
            t += 1000.0 / 60.0;
        }
    }
    for (name, mut v) in ["pieces at rest", "pieces playing", "effects"]
        .into_iter()
        .zip(costs)
    {
        v.sort_by(f64::total_cmp);
        let q = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
        println!(
            "{name}: median {:.3} ms, 95% {:.3} ms, worst {:.3} ms over {} frames",
            q(0.5),
            q(0.95),
            q(1.0),
            v.len()
        );
    }
}
