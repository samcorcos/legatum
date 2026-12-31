//! The timeline on small hand-built turns; parity with the web's own is `app/src/combatFx.wasm.test.ts`.

use super::queue::{BEAT_FLOOR_MS, BEAT_LEAD_MS, BEAT_MAX_MS, QUEUE_BUDGET_MS, beat_gaps};
use super::*;
use legatum_core::events::Defender;
use legatum_core::state::{GameSetup, Map, PlayerSetup};
use legatum_core::types::{Breakdown, Faction, TeamId, Terrain};
use legatum_core::view::player_view;
use legatum_core::{game, visibility};

const WE: PlayerId = PlayerId(0);
const THEY: PlayerId = PlayerId(1);

fn h(q: i32, r: i32) -> Hex {
    Hex::new(q, r)
}

/// Two empires at war on open grassland, all in sight, with these units: their ids count up from the first.
fn field(units: &[(PlayerId, UnitKind, Hex)]) -> (PlayerView, Vec<UnitId>) {
    let players = [0, 1].map(|i| PlayerSetup {
        name: format!("P{i}"),
        faction: [Faction::Switzerland, Faction::Mongols][i],
        team: TeamId(i as u8),
        is_human: i == 0,
        difficulty: legatum_core::AiDifficulty::Normal,
        search: false,
        experimental: false,
    });
    let setup = GameSetup {
        seed: 7,
        width: 40,
        height: 40,
        players: players.to_vec(),
        turn_limit: Some(150),
        legacy_all_war: false,
        ai_alliances: false,
        barbarians: false,
        rule_experiments: Default::default(),
        deals: false,
        industry: false,
    };
    let mut state = game::blank_game(&setup, Map::new(40, 40, Terrain::Grassland));
    let ids = units
        .iter()
        .map(|&(owner, kind, at)| game::spawn_unit(&mut state, owner, kind, at))
        .collect();
    visibility::reveal_all_to_team(&mut state, WE);
    (player_view(&state, WE), ids)
}

struct Blow {
    by: (UnitId, PlayerId, Hex),
    on: (UnitId, PlayerId, Hex),
    ranged: bool,
    left: i32,
}

fn battle(b: Blow) -> Event {
    let strength = || Breakdown {
        total: 10,
        parts: Vec::new(),
    };
    Event::Battle {
        attacker: Attacker::Unit(b.by.0),
        attacker_owner: b.by.1,
        defender: Defender::Unit {
            unit: b.on.0,
            owner: b.on.1,
            unit_kind: UnitKind::Spearman,
        },
        at: b.on.2,
        attacker_at: Some(b.by.2),
        attacker_strength: strength(),
        defender_strength: strength(),
        damage_to_attacker: 0,
        damage_to_defender: 30,
        attacker_roll: 100,
        defender_roll: 100,
        attacker_hp_after: 100,
        defender_hp_after: b.left,
        ranged: b.ranged,
        meeting: false,
        defender_leaving: false,
        air_strike: false,
    }
}

fn moved(unit: UnitId, owner: PlayerId, from: Hex, to: Hex) -> Event {
    Event::UnitMoved {
        unit,
        owner,
        from,
        to,
    }
}

fn destroyed(unit: UnitId, owner: PlayerId, at: Hex) -> Event {
    let event = serde_json::json!({
        "type": "UnitDestroyed", "unit": unit, "owner": owner, "unit_kind": "Spearman", "at": at,
    });
    serde_json::from_value(event).expect("an event")
}

/// Our Archer shoots their Spearman, then our Spearman walks two tiles and kills it.
fn skirmish() -> (Vec<Event>, PlayerView, [UnitId; 3]) {
    let (view, ids) = field(&[
        (WE, UnitKind::Archer, h(3, 3)),
        (WE, UnitKind::Spearman, h(3, 5)),
        (THEY, UnitKind::Spearman, h(5, 3)),
    ]);
    let [archer, spear, foe] = ids[..] else {
        unreachable!()
    };
    let events = vec![
        battle(Blow {
            by: (archer, WE, h(3, 3)),
            on: (foe, THEY, h(5, 3)),
            ranged: true,
            left: 70,
        }),
        moved(spear, WE, h(3, 5), h(4, 4)),
        moved(spear, WE, h(4, 4), h(5, 4)),
        battle(Blow {
            by: (spear, WE, h(5, 4)),
            on: (foe, THEY, h(5, 3)),
            ranged: false,
            left: 0,
        }),
        destroyed(foe, THEY, h(5, 3)),
    ];
    (events, view, [archer, spear, foe])
}

#[test]
fn a_turn_with_no_fighting_has_no_playback() {
    let (events, view, _) = skirmish();
    assert!(build_combat_plan(&events[1..3], Some(&view), &view, true).is_none());
}

#[test]
fn shots_land_then_units_move_then_the_clash_kills() {
    let (events, view, [_, spear, foe]) = skirmish();
    let plan = build_combat_plan(&events, Some(&view), &view, false).unwrap();
    let hit = plan.shots[0].launch + plan.shots[0].flight;
    assert!(plan.volley > hit);
    // Both steps are one glide, and it ends where the unit fights from.
    let glides = &plan.moves[&spear];
    assert_eq!((glides.len(), glides[0].path.len()), (1, 3));
    // He sets off while the Archer shoots, by the round the blow has to itself, and has arrived when it lands.
    assert!((glides[0].t0 - (plan.volley - plan.step_ms)).abs() < 1e-6);
    assert_eq!(step_pos(glides, plan.total), world(h(5, 4)));
    let clash = &plan.clashes[0];
    assert!(clash.lunge && clash.t > plan.volley && clash.t > hit);
    assert_eq!(step_pos(glides, clash.t), world(h(5, 4)));
    assert!(fx_units(&plan, clash.t).shift.contains_key(&spear));
    assert!(
        fx_units(&plan, clash.t + 30.0).shift.contains_key(&foe),
        "it flinches"
    );
    // The bar waits for each blow, and the fallen stands until its own.
    let hp = |t| hp_at(&plan, HpKey::Unit(foe), t);
    assert_eq!((hp(0.0), hp(hit)), (Some(100), Some(100)));
    assert_eq!(hp(hit + HP_DRAIN_MS), Some(70));
    assert_eq!(hp(plan.total), Some(0));
    let fall = plan.deaths[0].t;
    let ghost = |t| fx_units(&plan, t).ghosts.first().cloned();
    let standing = ghost(fall - 1.0).unwrap();
    assert_eq!(
        (standing.alpha, standing.tilt, standing.sink),
        (1.0, 0.0, 0.0)
    );
    assert!(ghost(fall + 400.0).unwrap().alpha < 1.0);
    assert_eq!(ghost(fall + DEATH_MS), None);
    assert!(plan.total > fall + DEATH_MS);
}

#[test]
fn damage_cues_wait_for_their_blow_and_fade() {
    let (events, view, _) = skirmish();
    let plan = build_combat_plan(&events, Some(&view), &view, false).unwrap();
    let cues = battle_cues(&events, &view);
    assert_eq!(cues.len(), 1);
    assert_eq!(
        (cues[0].text.as_str(), cues[0].tone),
        ("Destroyed", Tone::Good)
    );
    let delay = |hex| plan.cue_delay.get(&hex).copied().unwrap_or(0.0);
    let at = delay(h(5, 3));
    let shown = |t| cues_at(&cues, t, false, Some(&delay), None);
    // Not showing: still there, unseen, so that it holds its place.
    assert_eq!(shown(at - 1.0)[0].alpha, 0.0);
    assert_eq!(shown(at + 500.0)[0].alpha, 1.0);
    assert_eq!(shown(at + CUE_HOLD_MS + CUE_FADE_MS + 1.0)[0].alpha, 0.0);
    // Reduce Motion: at once, and it does not drift.
    let still = cues_at(&cues, 0.0, true, None, None);
    assert_eq!((still[0].alpha, still[0].rise), (1.0, 0.0));
}

/// Three fights far apart: our win, our loss, and two of theirs' with nobody of ours in it.
fn three_fights() -> (Vec<Event>, PlayerView, Vec<UnitId>) {
    let (view, ids) = field(&[
        (WE, UnitKind::Archer, h(3, 3)),
        (THEY, UnitKind::Spearman, h(5, 3)),
        (WE, UnitKind::Spearman, h(20, 10)),
        (THEY, UnitKind::Archer, h(22, 10)),
        (THEY, UnitKind::Archer, h(10, 30)),
        (PlayerId::BARBARIAN, UnitKind::Spearman, h(12, 30)),
    ]);
    let shot = |a: usize, ao, af, d: usize, dor, dt, left| {
        battle(Blow {
            by: (ids[a], ao, af),
            on: (ids[d], dor, dt),
            ranged: true,
            left,
        })
    };
    let events = vec![
        shot(0, WE, h(3, 3), 1, THEY, h(5, 3), 70),
        shot(3, THEY, h(22, 10), 2, WE, h(20, 10), 0),
        destroyed(ids[2], WE, h(20, 10)),
        shot(4, THEY, h(10, 30), 5, PlayerId::BARBARIAN, h(12, 30), 70),
    ];
    (events, view, ids)
}

#[test]
fn our_fights_queue_with_losses_first_and_others_play_behind_them() {
    let (events, view, ids) = three_fights();
    let plan = build_combat_plan(&events, Some(&view), &view, true).unwrap();
    let q = plan.queue.as_ref().unwrap();
    let beats: Vec<_> = q.beats.iter().map(|b| (b.at, b.loss)).collect();
    assert_eq!(beats, [(h(20, 10), true), (h(5, 3), false)]);
    let shot = |id| plan.shots.iter().find(|s| s.shooter == Some(id)).unwrap();
    assert!(shot(ids[4]).launch < q.beats[0].start + 1.0);
    assert!(shot(ids[3]).launch >= q.beats[0].start);
    assert!(shot(ids[0]).launch >= q.beats[1].start);
    assert_eq!(plan.beat(q.beats[1].start + 1.0), Some((1, world(h(5, 3)))));
    assert_eq!(plan.beat(plan.queue_end()), None);
}

#[test]
fn a_damage_figure_goes_when_the_next_fight_takes_the_stage() {
    let (events, view, _) = three_fights();
    let plan = build_combat_plan(&events, Some(&view), &view, true).unwrap();
    let q = plan.queue.as_ref().unwrap();
    let (first, second) = (&q.beats[0], &q.beats[1]);
    let cues = battle_cues(&events, &view);
    let delay = |hex| plan.cue_delay.get(&hex).copied().unwrap_or(0.0);
    let lost = cues.iter().position(|c| c.hex == first.at).unwrap();
    assert_eq!(plan.cue_leave(first.at), Some(second.start));
    assert_eq!(plan.cue_leave(second.at), None, "the last fight stays");
    let shown = |t, leave: bool| {
        let l = |h| plan.cue_leave(h);
        cues_at(&cues, t, false, Some(&delay), leave.then_some(&l as _))[lost].alpha
    };
    let landed = delay(first.at);
    let out = second.start.max(landed + CUE_MIN_MS);
    // However late its blow landed, it shows long enough to read.
    assert_eq!(shown(landed + CUE_MIN_MS - 1.0, true), 1.0);
    assert!((shown(out + CUE_LEAVE_FADE_MS / 2.0, true) - 0.5).abs() < 1e-9);
    assert_eq!(shown(out + CUE_LEAVE_FADE_MS + 1.0, true), 0.0);
    assert_eq!(shown(out + CUE_LEAVE_FADE_MS + 1.0, false), 1.0);
    // Skipped: what is left plays together, so nothing goes early.
    let skipped = plan.skipped_at(first.start + 10.0).unwrap();
    assert_eq!(skipped.cue_leave(first.at), None);
    // Skipped after it went: it does not come back.
    let late = plan.skipped_at(second.start + 10.0).unwrap();
    assert_eq!(late.cue_leave(first.at), Some(second.start));
}

#[test]
fn skipping_starts_every_waiting_fight_and_frees_the_camera_after_them() {
    let (events, view, ids) = three_fights();
    let plan = build_combat_plan(&events, Some(&view), &view, true).unwrap();
    let first = &plan.queue.as_ref().unwrap().beats[0];
    let shots = plan.shots.iter().map(|s| s.launch);
    let blow = shots
        .chain(plan.clashes.iter().map(|c| c.t))
        .filter(|&t| t >= first.start)
        .fold(f64::INFINITY, f64::min);
    assert!(
        blow >= first.start + BEAT_LEAD_MS,
        "the camera gets there first"
    );
    let t = first.start + 10.0;
    let skipped = plan.skipped_at(t).unwrap();
    let launch = |p: &CombatPlan| {
        let mut all = p.shots.iter();
        all.find(|s| s.shooter == Some(ids[0])).unwrap().launch
    };
    assert!(launch(&skipped) < launch(&plan));
    assert_eq!(skipped.shots.len(), plan.shots.len(), "no fight is dropped");
    assert_eq!((skipped.beat(t + 1.0), skipped.queue_end()), (None, t));
    assert_eq!(plan.camera_free(), plan.queue_end());
    let blows = skipped.shots.iter().map(|s| s.launch + s.flight);
    let last = blows
        .chain(skipped.clashes.iter().map(|c| c.t))
        .fold(t, f64::max);
    assert!(
        last > t && skipped.camera_free() >= last,
        "the map stays until they have played"
    );
    assert!(skipped.skipped_at(t).is_none());
}

#[test]
fn many_beats_shorten_to_fit_but_never_below_the_floor() {
    let floor = BEAT_LEAD_MS + BEAT_FLOOR_MS;
    assert_eq!(
        beat_gaps(&[(3000.0, 0.0), (100.0, 0.0)]),
        [BEAT_LEAD_MS + BEAT_MAX_MS, floor]
    );
    let many: f64 = beat_gaps(&[(2500.0, 3000.0); 6]).iter().sum();
    assert!((many - QUEUE_BUDGET_MS).abs() < 1e-6);
    assert_eq!(beat_gaps(&[(2500.0, 3000.0); 20]), [floor; 20]);
}

#[test]
fn a_fight_stays_until_its_last_figure_is_seen_while_the_budget_has_room() {
    // Two fights: each waits for its figure.
    let two = beat_gaps(&[(1000.0, 1500.0); 2]);
    assert_eq!(two, [BEAT_LEAD_MS + 1500.0; 2]);
    // Five fights of 1.0 s leave 1.0 s of the budget, shared by waits of 0.5 s each.
    let five = beat_gaps(&[(1000.0, 1500.0); 5]);
    assert_eq!(five, [BEAT_LEAD_MS + 1200.0; 5]);
    // A figure seen before the fight is over adds nothing.
    assert_eq!(beat_gaps(&[(1000.0, 900.0)]), [BEAT_LEAD_MS + 1000.0]);
}

#[test]
fn a_move_half_out_of_sight_is_left_out_and_the_rest_still_plays() {
    let (events, view, [_, spear, _]) = skirmish();
    let mut report = serde_json::to_value(&events).unwrap();
    report[1]["from"] = serde_json::Value::Null;
    let seen = seen_events(&report);
    assert_eq!(seen.len(), events.len() - 1);
    let plan = build_combat_plan(&seen, Some(&view), &view, true).unwrap();
    // It comes into view on its second step: nothing shows where it was before.
    assert_eq!(plan.moves[&spear][0].path[0], world(h(4, 4)));
}

#[test]
fn a_loss_never_seen_is_not_shown() {
    let (_, view, _) = skirmish();
    let events = [destroyed(UnitId(999), THEY, h(9, 9))];
    let plan = build_combat_plan(&events, Some(&view), &view, true).unwrap();
    assert!(plan.deaths.is_empty());
    assert!(fx_units(&plan, 0.0).ghosts.is_empty());
}

/// `combatFxPacing.test.ts`: a war turn of any size plays within its budget.
#[test]
fn a_huge_turn_plays_within_six_seconds() {
    let mut units: Vec<_> = (0..30).map(|r| (WE, UnitKind::Archer, h(2, r))).collect();
    units.extend((0..20).map(|r| (WE, UnitKind::Spearman, h(5, r))));
    units.push((THEY, UnitKind::Spearman, h(9, 3)));
    let (view, ids) = field(&units);
    let foe = ids[50];
    let mut events: Vec<Event> = (0..30)
        .map(|r| {
            battle(Blow {
                by: (ids[r as usize], WE, h(2, r)),
                on: (foe, THEY, h(9, 3)),
                ranged: true,
                left: 50,
            })
        })
        .collect();
    for step in 0..6 {
        events.extend((0..20).map(|r| {
            let unit = ids[30 + r as usize];
            moved(unit, WE, h(5 + step, r), h(6 + step, r))
        }));
    }
    let plan = build_combat_plan(&events, Some(&view), &view, false).unwrap();
    assert_eq!((plan.shots.len(), plan.moves.len()), (30, 20));
    assert!(plan.step_ms * 6.0 <= 1400.0);
    assert!(plan.total <= 6000.0, "{}", plan.total);
}
