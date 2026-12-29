use super::*;
use legatum_client::combat_fx::{Capture, Clash, Death, Fallen, Intercept, Pt, Shot};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::{GameSetup, Map};
use legatum_core::{CityId, UnitId};
use serde_json::{Value, json};

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(2);
const HERE: Hex = Hex { q: 5, r: 5 };

/// A quiet game on open grass: a unit of ours and nothing to worry about.
fn view() -> PlayerView {
    let mut setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Mongols]);
    (setup.width, setup.height) = (40, 24);
    let mut state = blank_game(&setup, Map::new(40, 24, Terrain::Grassland));
    spawn_unit(&mut state, ME, UnitKind::Spearman, HERE);
    legatum_core::visibility::update_explored(&mut state);
    let view = legatum_core::view::player_view(&state, ME);
    assert_eq!((view.me, view.finished), (ME, false));
    assert!(warnings(&view).is_empty());
    view
}

fn events(list: &[Value]) -> Vec<Event> {
    list.iter()
        .map(|e| serde_json::from_value(e.clone()).unwrap_or_else(|x| panic!("{x}: {e}")))
        .collect()
}

fn feels(list: &[Value], after: &PlayerView) -> Vec<&'static str> {
    turn_sounds(&events(list), Some(after), after, &[])
        .iter()
        .map(|s| s.feel)
        .collect()
}

/// The sound of the one beat besides the new turn's.
fn sound_of(list: &[Value]) -> (&'static str, &'static str) {
    let view = view();
    let told = turn_sounds(&events(list), Some(&view), &view, &[]);
    assert_eq!(told.len(), 2, "{told:?}");
    (told[1].feel, told[1].sound)
}

fn battle(by: PlayerId, attacker: Value, dealt: i32, taken: i32, left: i32) -> Value {
    let sides = json!({ "total": 10, "parts": [] });
    json!({
        "type": "Battle", "attacker": attacker, "attacker_owner": by, "at": HERE,
        "defender": { "kind": "Unit", "unit": 9, "owner": if by == ME { FOE } else { ME }, "unit_kind": "Spearman" },
        "damage_to_attacker": taken, "damage_to_defender": dealt, "attacker_hp_after": 100 - taken,
        "defender_hp_after": left, "attacker_roll": 100, "defender_roll": 100, "ranged": true,
        "meeting": false, "attacker_strength": sides, "defender_strength": sides,
    })
}

fn lost(owner: PlayerId) -> Value {
    json!({ "type": "UnitDestroyed", "unit": 9, "owner": owner, "unit_kind": "Spearman", "at": HERE })
}
fn founded(owner: PlayerId) -> Value {
    json!({ "type": "CityFounded", "city": 1, "owner": owner, "name": "Home", "at": HERE })
}
fn captured(from: PlayerId, to: PlayerId) -> Value {
    json!({ "type": "CityCaptured", "city": 1, "from": from, "to": to })
}
fn tech(player: PlayerId) -> Value {
    json!({ "type": "TechResearched", "player": player, "tech": "BronzeWorking" })
}
fn built(owner: PlayerId, building: &str) -> Value {
    json!({ "type": "ProductionCompleted", "city": 1, "owner": owner, "item": { "kind": "Building", "building": building } })
}
fn war(declarer: u8) -> Value {
    json!({ "type": "WarDeclared", "relation": {
        "a": 0, "b": 1, "state": "War", "effective_turn": 3, "guarantee_until": 0, "version": 1, "war_id": 1,
        "declarers": [declarer],
    } })
}
fn accepted(kind: &str, from: u8, to: u8) -> Value {
    json!({ "type": "ProposalAccepted", "effective_turn": 3, "proposal": {
        "id": 1, "kind": kind, "from": from, "to": to, "proposer": from, "created_turn": 1, "respond_by": 3,
        "relation_version": 1,
    } })
}
fn won(team: u8) -> Value {
    json!({ "type": "GameWon", "team": team, "reason": "VP" })
}

/// A team that is not ours, whatever the setup calls it.
fn teams(view: &PlayerView) -> (u8, u8) {
    let foe = view.players.iter().find(|p| p.id == FOE).unwrap();
    assert_ne!(view.team, foe.team);
    (view.team.0, foe.team.0)
}

#[test]
fn every_sound_named_here_has_its_file() {
    let audio = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/public/audio/");
    let there = |file: &str| std::path::Path::new(audio).join(file).is_file();
    let mut named: Vec<&str> = [
        "turnResolved",
        "buildingComplete",
        "vpGained",
        "battleWon",
        "techComplete",
        "discovery",
        "cityFounded",
        "warning",
        "vpLost",
        "battleLost",
        "greatWork",
        "cityCaptured",
        "cityLost",
        "warDeclared",
        "eliminated",
        "victory",
        "defeat",
        "commit",
        "commitAttack",
        "queue",
        "purchase",
        "sheet",
        "longPress",
        "select",
        "preview",
        "invalid",
        "ready",
        "unready",
        "ambience:birds",
        "ambience:wind",
        "ambience:snow",
        "ambience:sea",
    ]
    .into();
    named.extend([Tier::Minor, Tier::Notable, Tier::Major, Tier::Legendary].map(Tier::sound));
    for name in named {
        let entry = manifest()
            .iter()
            .find(|e| e.events.iter().any(|ev| ev == name));
        let entry = entry.unwrap_or_else(|| panic!("{name} is not in the manifest"));
        assert!(there(&entry.file), "{name}: {}", entry.file);
    }
    for (sound, _) in CUE_QUOTA {
        let takes = takes(sound);
        assert!(!takes.is_empty(), "{sound}");
        assert!(takes.iter().all(|t| there(&t.file)), "{sound}");
    }
}

#[test]
fn a_new_turn_is_heard_and_a_finished_game_brings_none() {
    let mut view = view();
    assert_eq!(feels(&[], &view), ["turnResolved"]);
    view.finished = true;
    assert_eq!(feels(&[], &view), [""; 0]);
}

#[test]
fn each_event_gives_its_beat() {
    let view = view();
    let (us, them) = teams(&view);
    let of = |e: Value| feels(&[e], &view);
    let cases = [
        ("battleWon", battle(ME, json!(1), 100, 20, 0)),
        ("battleLost", lost(ME)),
        ("cityFounded", founded(ME)),
        ("cityCaptured", captured(FOE, ME)),
        ("cityLost", captured(ME, FOE)),
        ("techComplete", tech(ME)),
        (
            "techComplete",
            json!({ "type": "EraEntered", "player": ME, "era": 2, "first": false }),
        ),
        ("buildingComplete", built(ME, "Granary")),
        ("greatWork", built(ME, "GreatLibrary")),
        (
            "greatWork",
            json!({ "type": "GreatWorkCompleted", "player": ME, "of": ME, "building": "GreatLibrary", "vp": 2, "again": false }),
        ),
        (
            "vpGained",
            json!({ "type": "GreatWorkCompleted", "player": ME, "of": FOE, "building": "GreatLibrary", "vp": 2, "again": true }),
        ),
        (
            "greatWork",
            json!({ "type": "FactionGoalCompleted", "player": ME, "faction": "Switzerland", "vp": 2 }),
        ),
        (
            "vpLost",
            json!({ "type": "GreatWorkLost", "player": ME, "of": ME, "building": "GreatLibrary", "vp": 2 }),
        ),
        (
            "warning",
            json!({ "type": "CityStarved", "city": 1, "owner": ME, "population": 1 }),
        ),
        ("warDeclared", war(them)),
        ("vpGained", accepted("Peace", them, us)),
        ("vpGained", accepted("Alliance", us, them)),
        (
            "greatWork",
            json!({ "type": "VictoryHoldStarted", "team": us, "vp": 10, "target": 10, "turns_needed": 3 }),
        ),
        (
            "warDeclared",
            json!({ "type": "VictoryHoldStarted", "team": them, "vp": 10, "target": 10, "turns_needed": 3 }),
        ),
        (
            "vpGained",
            json!({ "type": "VictoryHoldBroken", "team": them, "turns_held": 1, "vp": 9, "target": 10 }),
        ),
        (
            "vpLost",
            json!({ "type": "VictoryHoldBroken", "team": us, "turns_held": 1, "vp": 9, "target": 10 }),
        ),
        (
            "eliminated",
            json!({ "type": "PlayerEliminated", "player": ME }),
        ),
        ("victory", won(us)),
        ("defeat", won(them)),
    ];
    for (feel, event) in cases {
        assert_eq!(of(event.clone()), ["turnResolved", feel], "{event}");
    }
}

#[test]
fn a_battle_is_won_only_when_it_cost_nothing_or_ended_the_enemy() {
    let view = view();
    let of = |e: Value| feels(&[e], &view).contains(&"battleWon");
    assert!(of(battle(ME, json!(1), 30, 0, 70)), "a free shot");
    assert!(!of(battle(ME, json!(1), 30, 20, 70)), "a trade");
    assert!(
        !of(battle(ME, json!({ "city": 1 }), 30, 0, 70)),
        "a city's routine shot"
    );
    assert!(
        of(battle(ME, json!({ "city": 1 }), 30, 0, 0)),
        "a city's kill"
    );
    assert!(of(battle(FOE, json!(1), 0, 0, 100)), "stood unhurt");
    assert!(!of(battle(ME, json!(1), 100, 100, 0)), "both fell");
}

#[test]
fn what_is_not_the_players_is_silent() {
    let view = view();
    let (us, them) = teams(&view);
    let others = [
        battle(FOE, json!(1), 30, 20, 70),
        lost(FOE),
        founded(FOE),
        captured(FOE, PlayerId(3)),
        tech(FOE),
        built(FOE, "GreatLibrary"),
        json!({ "type": "ProductionCompleted", "city": 1, "owner": ME, "item": { "kind": "Unit", "unit": "Spearman" } }),
        json!({ "type": "EraEntered", "player": FOE, "era": 2, "first": true }),
        json!({ "type": "FactionGoalCompleted", "player": FOE, "faction": "India", "vp": 2 }),
        json!({ "type": "CityStarved", "city": 1, "owner": FOE, "population": 1 }),
        json!({ "type": "PlayerEliminated", "player": FOE }),
        war(us), // Our own declaration: ordered, not news.
        accepted("Peace", them, them + 1),
    ];
    assert_eq!(feels(&others, &view), ["turnResolved"]);
    // An army the view only counts (no unit in sight) is no warning either.
    let mut counted = view.clone();
    counted.units.retain(|u| u.owner == ME);
    assert!(warnings(&counted).is_empty());
}

#[test]
fn a_busy_turn_keeps_the_four_that_matter_in_the_order_told() {
    let mut view = view();
    let (us, _) = teams(&view);
    let all = [
        battle(ME, json!(1), 100, 20, 0),
        lost(ME),
        lost(ME),
        founded(ME),
        captured(FOE, ME),
        captured(ME, FOE),
        tech(ME),
        built(ME, "Granary"),
        built(ME, "GreatLibrary"),
        json!({ "type": "PlayerEliminated", "player": ME }),
    ];
    let four = ["cityCaptured", "cityLost", "greatWork", "eliminated"];
    assert_eq!(feels(&all, &view), four);
    view.finished = true;
    let last: Vec<Value> = all.into_iter().chain([won(us)]).collect();
    let four = ["cityCaptured", "cityLost", "eliminated", "victory"];
    assert_eq!(feels(&last, &view), four);
}

#[test]
fn an_enemy_at_the_gates_is_warned_of_once() {
    let mut setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Mongols]);
    (setup.width, setup.height) = (40, 24);
    let mut state = blank_game(&setup, Map::new(40, 24, Terrain::Grassland));
    let unit = spawn_unit(&mut state, ME, UnitKind::Settler, HERE);
    let found = [(ME, vec![Order::FoundCity { unit }])].into();
    (state, _) = legatum_core::rules::resolve_turn(&state, &found);
    assert_eq!(state.cities.len(), 1);
    // Nobody else has anything on this map, which ends the game.
    state.finished = false;
    let look = |state: &mut legatum_core::state::GameState| {
        legatum_core::visibility::update_explored(state);
        legatum_core::view::player_view(state, ME)
    };
    let quiet = look(&mut state);
    let enemy_at = |v: &PlayerView| warnings(v).iter().any(|w| matches!(w, Warning::EnemyAt(_)));
    assert!(!enemy_at(&quiet));
    spawn_unit(
        &mut state,
        FOE,
        UnitKind::Spearman,
        Hex::new(HERE.q + 1, HERE.r),
    );
    let threatened = look(&mut state);
    assert!(enemy_at(&threatened));
    let told = |before: &PlayerView, after: &PlayerView| {
        turn_sounds(&[], Some(before), after, &[])
            .iter()
            .any(|s| s.feel == "warning")
    };
    assert!(told(&quiet, &threatened));
    assert!(!told(&threatened, &threatened));
}

#[test]
fn a_gain_takes_its_cards_sting_and_a_loss_keeps_its_own_sound() {
    let view = view();
    let (us, them) = teams(&view);
    assert_eq!(
        sound_of(&[built(ME, "Granary")]),
        ("buildingComplete", "sting.minor")
    );
    assert_eq!(
        sound_of(&[built(ME, "GreatLibrary")]),
        ("greatWork", "fanfare.legendary")
    );
    assert_eq!(sound_of(&[tech(ME)]), ("techComplete", "sting.major"));
    let era = json!({ "type": "EraEntered", "player": ME, "era": 2, "first": false });
    assert_eq!(
        sound_of(&[tech(ME), era]),
        ("techComplete", "fanfare.legendary")
    );
    assert_eq!(
        sound_of(&[founded(ME)]),
        ("cityFounded", "sting.major"),
        "the first city"
    );
    assert_eq!(
        sound_of(&[captured(FOE, ME)]),
        ("cityCaptured", "sting.major")
    );
    assert_eq!(
        sound_of(&[accepted("Peace", them, us)]),
        ("vpGained", "sting.notable")
    );
    assert_eq!(
        sound_of(&[accepted("Alliance", them, us)]),
        ("vpGained", "sting.major")
    );
    assert_eq!(sound_of(&[captured(ME, FOE)]), ("cityLost", "cityLost"));
    assert_eq!(sound_of(&[war(them)]), ("warDeclared", "warDeclared"));
    // A capital's points are told by their own card, so the capture keeps its own sound.
    let capital =
        json!({ "type": "CapitalTaken", "captor": ME, "capital": 1, "name": "Karakorum" });
    assert_eq!(
        sound_of(&[captured(FOE, ME), capital]),
        ("cityCaptured", "cityCaptured")
    );
    // A later city is a smaller thing than the first.
    let mut before = view.clone();
    before
        .players
        .iter_mut()
        .find(|p| p.id == ME)
        .unwrap()
        .cities = 2;
    let told = turn_sounds(&events(&[founded(ME)]), Some(&before), &view, &[]);
    assert_eq!(told[1].sound, "sting.notable");
}

#[test]
fn a_beat_a_moment_tells_is_heard_but_not_felt_twice() {
    let view = view();
    let moment = |kind, tone| Moment::new(kind, String::new(), String::new(), tone);
    let buzz = |list: &[Value], m: Moment| {
        turn_sounds(&events(list), Some(&view), &view, &[m])
            .iter()
            .map(|s| s.buzz)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        buzz(&[captured(ME, FOE)], moment("city_lost", "bad")),
        [true, false]
    );
    assert_eq!(
        buzz(&[built(ME, "GreatLibrary")], moment("wonder", "good")),
        [true, false]
    );
    assert_eq!(buzz(&[founded(ME)], moment("wonder", "good")), [true, true]);
    let (us, _) = teams(&view);
    let hold = json!({ "type": "VictoryHoldStarted", "team": us, "vp": 10, "target": 10, "turns_needed": 3 });
    assert_eq!(
        buzz(std::slice::from_ref(&hold), moment("hold", "good")),
        [true, false]
    );
    assert_eq!(buzz(&[hold], moment("hold", "bad")), [true, true]);
}

#[test]
fn a_named_unit_voices_great_work_with_the_major_sting() {
    let mut after = view();
    let (us, _) = teams(&after);
    let my_unit = after.units[0].id;
    let hold = json!({
        "type": "VictoryHoldStarted", "team": us, "vp": 10, "target": 10, "turns_needed": 3
    });
    let named = |owner: PlayerId, unit: UnitId| {
        json!({
            "type": "UnitNamed",
            "unit": unit,
            "owner": owner,
            "unit_kind": "Spearman",
            "name": "Shield of Bern",
            "deed": "HeldGround",
            "place": "Bern",
            "at": HERE,
        })
    };

    // Baseline: a team victory hold alone keeps its semantic greatWork sound.
    let told = turn_sounds(
        &events(std::slice::from_ref(&hold)),
        Some(&after),
        &after,
        &[],
    );
    assert_eq!((told[1].feel, told[1].sound), ("greatWork", "greatWork"));

    // Living own unit named upgrades the greatWork beat to sting.major.
    let told = turn_sounds(
        &events(&[hold.clone(), named(ME, my_unit)]),
        Some(&after),
        &after,
        &[],
    );
    assert_eq!((told[1].feel, told[1].sound), ("greatWork", "sting.major"));

    // A rival's named unit does not decorate your beats.
    let told = turn_sounds(
        &events(&[hold.clone(), named(FOE, my_unit)]),
        Some(&after),
        &after,
        &[],
    );
    assert_eq!((told[1].feel, told[1].sound), ("greatWork", "greatWork"));

    // A unit that died the same turn (absent from after.units and after.aircraft) gets no sting.
    let told = turn_sounds(
        &events(&[hold.clone(), named(ME, UnitId(999))]),
        Some(&after),
        &after,
        &[],
    );
    assert_eq!((told[1].feel, told[1].sound), ("greatWork", "greatWork"));

    // A living own aircraft named in its hangar also voices greatWork with sting.major.
    after.aircraft.push(
        serde_json::from_value(json!({
            "id": 42,
            "owner": ME,
            "kind": "Bomber",
            "city": 1,
            "hp": 100,
            "level": 3,
            "name": "Pallas",
        }))
        .unwrap(),
    );
    let told = turn_sounds(
        &events(&[hold, named(ME, UnitId(42))]),
        Some(&after),
        &after,
        &[],
    );
    assert_eq!((told[1].feel, told[1].sound), ("greatWork", "sting.major"));

    // A legendary wonder fanfare still outranks the major naming sting.
    let told = turn_sounds(
        &events(&[built(ME, "GreatLibrary"), named(ME, my_unit)]),
        Some(&after),
        &after,
        &[],
    );
    assert_eq!(
        (told[1].feel, told[1].sound),
        ("greatWork", "fanfare.legendary")
    );
}

#[test]
fn told_by_only_matches_real_moment_kinds() {
    let view = view();
    let (us, them) = teams(&view);
    let produce = |ev: &[Value]| -> Vec<Moment> {
        let mut seen = crate::moments::Seen::default();
        crate::moments::moments(&view, &view, &events(ev), &mut seen)
    };

    // Every moment kind that `told_by` matches must actually be produced by `moments.rs`.
    let era = produce(&[json!({ "type": "EraEntered", "player": ME, "era": 2, "first": false })]);
    let tech_m = produce(&[tech(ME)]);
    let wonder = produce(&[json!({
        "type": "ProductionCompleted",
        "city": 1,
        "owner": ME,
        "item": { "kind": "Wonder", "building": "GreatLibrary", "tile": HERE },
    })]);
    let vp = produce(&[json!({
        "type": "FactionGoalCompleted",
        "player": ME,
        "faction": "Switzerland",
        "vp": 2,
    })]);
    let hold_good = produce(&[json!({
        "type": "VictoryHoldStarted", "team": us, "vp": 10, "target": 10, "turns_needed": 3
    })]);
    let hold_bad = produce(&[json!({
        "type": "VictoryHoldStarted", "team": them, "vp": 10, "target": 10, "turns_needed": 3
    })]);
    let city_lost = produce(&[captured(ME, FOE)]);
    let wonder_lost = produce(&[json!({
        "type": "GreatWorkLost",
        "player": ME,
        "of": ME,
        "building": "GreatLibrary",
        "vp": 2,
    })]);
    let war_m = produce(&[war(them)]);
    let ally_war = produce(&[json!({
        "type": "WarJoined",
        "relation": {
            "a": us, "b": them, "state": "War", "effective_turn": 3,
            "guarantee_until": 0, "version": 1, "war_id": 1, "declarers": [them],
        },
        "team": us,
        "ally": 2,
    })]);
    let mut fallen_view = view.clone();
    fallen_view
        .players
        .iter_mut()
        .find(|p| p.id == ME)
        .unwrap()
        .alive = false;
    let fallen = crate::moments::moments(
        &view,
        &fallen_view,
        &events(&[json!({ "type": "PlayerEliminated", "player": ME })]),
        &mut crate::moments::Seen::default(),
    );
    let mut won_view = view.clone();
    won_view.finished = true;
    won_view.winner = Some(legatum_core::TeamId(us));
    let victory = crate::moments::end_moment(&won_view, Some("VP"));
    let mut lost_view = view.clone();
    lost_view.finished = true;
    lost_view.winner = Some(legatum_core::TeamId(them));
    let defeat = crate::moments::end_moment(&lost_view, Some("VP"));

    let find = |list: &[Moment], kind: &str| -> Moment {
        list.iter()
            .find(|m| m.kind == kind)
            .unwrap_or_else(|| panic!("moments.rs did not produce kind {kind:?}: {list:?}"))
            .clone()
    };

    let matched = [
        ("techComplete", find(&era, "era")),
        ("techComplete", find(&tech_m, "tech")),
        ("greatWork", find(&wonder, "wonder")),
        ("greatWork", find(&vp, "vp")),
        ("greatWork", find(&hold_good, "hold")),
        ("cityLost", find(&city_lost, "city_lost")),
        ("vpLost", find(&wonder_lost, "wonder_lost")),
        ("warDeclared", find(&war_m, "war")),
        ("warDeclared", find(&ally_war, "ally_war")),
        ("warDeclared", find(&hold_bad, "hold")),
        ("eliminated", find(&fallen, "fallen")),
        ("victory", victory),
        ("defeat", defeat),
    ];
    for (feel, moment) in &matched {
        assert!(
            told_by(feel, moment),
            "expected told_by({feel:?}, {:?}) to be true",
            moment.kind
        );
    }
    // Non-matching real moment kinds never suppress unrelated turn beats.
    let age = find(
        &produce(&[json!({ "type": "AgeBegan", "era": 2, "first": ME })]),
        "age",
    );
    assert!(!told_by("techComplete", &age));
    assert!(!told_by("greatWork", &age));
    assert!(!told_by("turnResolved", &matched[0].1));
}

#[test]
fn observer_turn_plays_perspective_beats_without_celebration_stings() {
    let mut view = view();
    let (us, them) = teams(&view);
    // Normal turn: turnResolved + perspective's own beats, using semantic sounds (no stings) and buzz=true.
    let told = observer_turn(
        &events(&[tech(ME), built(ME, "Granary"), captured(FOE, FOE)]),
        Some(&view),
        &view,
    );
    assert_eq!(
        told,
        vec![
            TurnSound {
                feel: "turnResolved",
                sound: "turnResolved",
                buzz: true
            },
            TurnSound {
                feel: "techComplete",
                sound: "techComplete",
                buzz: true
            },
            TurnSound {
                feel: "buildingComplete",
                sound: "buildingComplete",
                buzz: true
            },
        ]
    );
    // Events belonging to another empire stay silent for this perspective.
    let quiet = observer_turn(&events(&[tech(FOE), founded(FOE)]), Some(&view), &view);
    assert_eq!(
        quiet,
        vec![TurnSound {
            feel: "turnResolved",
            sound: "turnResolved",
            buzz: true
        }]
    );
    // Finished turn omits turnResolved and voices victory/defeat.
    view.finished = true;
    assert_eq!(
        observer_turn(&events(&[won(us)]), Some(&view), &view),
        vec![TurnSound {
            feel: "victory",
            sound: "victory",
            buzz: true
        }]
    );
    assert_eq!(
        observer_turn(&events(&[won(them)]), Some(&view), &view),
        vec![TurnSound {
            feel: "defeat",
            sound: "defeat",
            buzz: true
        }]
    );
}

#[test]
fn watching_hears_only_the_turn_and_the_end() {
    let mut view = view();
    let (us, them) = teams(&view);
    let names = |list: &[Value], v: &PlayerView| {
        let told = watched_turn(&events(list), v);
        told.iter().map(|s| s.feel).collect::<Vec<_>>()
    };
    assert_eq!(
        names(&[captured(ME, FOE), tech(ME)], &view),
        ["turnResolved"]
    );
    view.finished = true;
    assert_eq!(names(&[won(them)], &view), ["defeat"]);
    assert_eq!(names(&[won(us)], &view), ["victory"]);
}

#[test]
fn an_order_is_heard_for_what_it_is() {
    let order = |v: Value| -> Order { serde_json::from_value(v).unwrap() };
    let shot = order(json!({ "type": "RangedAttack", "unit": 1, "target": HERE }));
    let walk = order(json!({ "type": "MoveUnit", "unit": 1, "to": HERE }));
    let study = order(json!({ "type": "SetResearch", "tech": "BronzeWorking" }));
    let buy = order(json!({ "type": "BuyTile", "city": 1, "tile": HERE }));
    let one = std::slice::from_ref::<Order>;
    assert_eq!(order_feel(one(&walk), one(&walk)), None);
    assert_eq!(order_feel(&[], one(&walk)), Some("commit"));
    assert_eq!(order_feel(one(&walk), &[]), Some("commit"), "taken back");
    assert_eq!(order_feel(&[], one(&study)), Some("queue"));
    assert_eq!(order_feel(&[], one(&buy)), Some("purchase"));
    assert_eq!(order_feel(one(&walk), one(&shot)), Some("commitAttack"));
    assert_eq!(
        order_feel(one(&shot), one(&walk)),
        Some("commit"),
        "no strike"
    );
}

// ---- The fights ----

fn shot(kind: ShotKind, launch: f64, flight: f64, hit: bool) -> Shot {
    Shot {
        kind,
        from: Pt::new(0.0, 0.0),
        to: Pt::new(0.0, 0.0),
        launch,
        flight,
        hit,
        city: false,
        at_city: false,
        target: None,
        shooter: None,
        craft: None,
        seed: 1,
    }
}

fn clash(t: f64) -> Clash {
    Clash {
        attacker: None,
        defender: None,
        from: Pt::new(0.0, 0.0),
        to: Pt::new(0.0, 0.0),
        t,
        lunge: false,
        mounted: false,
        guns: false,
        rifles: false,
        armour: false,
        at_city: false,
        hit: true,
        seed: 1,
        step_ms: 500.0,
    }
}

fn death(kind: UnitKind, t: f64) -> Death {
    Death {
        unit: Fallen {
            id: UnitId(1),
            owner: ME,
            kind,
            pos: HERE,
            military: true,
        },
        t,
        seed: 1,
    }
}

fn capture(t: f64, razed: bool) -> Capture {
    Capture {
        city: CityId(3),
        at: Pt::new(0.0, 0.0),
        t,
        owner: ME,
        razed,
        ordered_raze: false,
    }
}

fn names(plan: &CombatPlan) -> Vec<String> {
    let cues = battle_cues(plan);
    cues.iter()
        .map(|c| format!("{}@{}", c.sound, c.t))
        .collect()
}

#[test]
fn a_volley_is_heard_as_it_leaves_and_as_it_lands() {
    let plan = CombatPlan {
        shots: vec![
            shot(ShotKind::Arrows, 100.0, 500.0, true),
            shot(ShotKind::Bolts, 900.0, 400.0, false),
            shot(ShotKind::Stone, 1500.0, 800.0, true),
        ],
        ..CombatPlan::default()
    };
    let heard = [
        "bow@100",
        "arrowHit@600",
        "bow@900",
        "siegeLaunch@1500",
        "siegeHit@2300",
    ];
    assert_eq!(names(&plan), heard);
    assert!(names(&CombatPlan::default()).is_empty());
}

#[test]
fn guns_aircraft_and_machines_have_their_own_sounds() {
    let shots = |list: Vec<Shot>| {
        names(&CombatPlan {
            shots: list,
            ..CombatPlan::default()
        })
    };
    assert_eq!(
        shots(vec![shot(ShotKind::Shot, 0.0, 300.0, true)]),
        ["musket@0"]
    );
    assert_eq!(
        shots(vec![shot(ShotKind::Ball, 0.0, 300.0, true)]),
        ["cannon@0"]
    );
    assert_eq!(
        shots(vec![shot(ShotKind::Shell, 0.0, 300.0, true)]),
        ["shellFire@0", "explosion@300"]
    );
    assert_eq!(
        shots(vec![shot(ShotKind::Rocket, 0.0, 300.0, true)]),
        ["rocketLaunch@0", "explosion@300"]
    );
    assert_eq!(
        shots(vec![shot(ShotKind::Drone, 0.0, 300.0, true)]),
        ["drone@0", "explosion@300"]
    );
    for (craft, engine) in [
        (Some(UnitKind::Bomber), "aircraft"),
        (Some(UnitKind::StealthFighter), "jet"),
        (None, "aircraft"),
    ] {
        let bombs = Shot {
            craft,
            ..shot(ShotKind::Bombs, 2000.0, 600.0, true)
        };
        assert_eq!(
            shots(vec![bombs]),
            [format!("{engine}@500"), "explosion@2600".into()]
        );
    }
    let clashes = |c: Clash| {
        names(&CombatPlan {
            clashes: vec![c],
            ..CombatPlan::default()
        })
    };
    let rifles = Clash {
        mounted: true,
        guns: true,
        rifles: true,
        ..clash(600.0)
    };
    assert_eq!(clashes(rifles.clone()), ["hooves@150", "gunshot@600"]);
    assert_eq!(
        clashes(Clash {
            rifles: false,
            ..rifles.clone()
        }),
        ["hooves@150", "musket@600"]
    );
    assert_eq!(
        clashes(Clash {
            armour: true,
            ..rifles
        }),
        ["shellFire@600"]
    );
    let fallen = |kind| {
        names(&CombatPlan {
            deaths: vec![death(kind, 100.0)],
            ..CombatPlan::default()
        })
    };
    assert_eq!(fallen(UnitKind::Spearman), ["death@100"]);
    assert_eq!(fallen(UnitKind::Rifleman), ["fall@100"]);
    assert_eq!(fallen(UnitKind::Tank), ["explosion@100"]);
    assert!(fallen(UnitKind::Settler).is_empty());
}

#[test]
fn a_strike_met_in_the_air_is_engines_and_guns_never_a_melee() {
    let at = Pt::new(0.0, 0.0);
    let met = Intercept {
        striker: UnitKind::JetBomber,
        fighter: Some(UnitKind::Fighter),
        striker_from: at,
        base: at,
        meet: at,
        meet_hex: HERE,
        t0: 0.0,
        t_meet: 2000.0,
        t_out: 3000.0,
        striker_hit: true,
        fighter_hit: false,
        dogfight: false,
        striker_down: true,
        fighter_down: false,
        striker_mine: false,
        fighter_mine: true,
        seed: 1,
    };
    let heard = |x: Intercept| {
        names(&CombatPlan {
            intercepts: vec![x],
            ..CombatPlan::default()
        })
    };
    let guns = ["airGuns@2000", "airGuns@2340", "airGuns@2680"];
    let mut all = vec!["jet@0", "aircraft@900"];
    all.extend(guns);
    all.push("explosion@4400");
    assert_eq!(heard(met.clone()), all);
    let flak = Intercept {
        fighter: None,
        striker_down: false,
        ..met
    };
    let mut all = vec!["jet@0", "shellFire@1880"];
    all.extend(guns);
    assert_eq!(heard(flak), all);
}

#[test]
fn a_crowded_turn_keeps_the_clash_the_fall_and_the_collapse() {
    let plan = CombatPlan {
        shots: (0..5)
            .map(|i| shot(ShotKind::Arrows, f64::from(i) * 190.0, 500.0, true))
            .collect(),
        clashes: vec![Clash {
            mounted: true,
            ..clash(2000.0)
        }],
        deaths: vec![death(UnitKind::Archer, 2300.0)],
        captures: vec![capture(3000.0, true), capture(3600.0, false)],
        ..CombatPlan::default()
    };
    let cues = battle_cues(&plan);
    let sounds: Vec<_> = cues.iter().map(|c| c.sound).collect();
    let kept = [
        "bow", "bow", "arrowHit", "arrowHit", "hooves", "clash", "death", "collapse",
    ];
    assert_eq!(sounds, kept);
    // The same sound struck together is one.
    let together = CombatPlan {
        clashes: [0.0, 40.0, 159.0, 165.0].map(clash).into(),
        ..CombatPlan::default()
    };
    assert_eq!(names(&together), ["clash@0", "clash@165"]);
}

#[test]
fn what_is_past_is_dropped_never_bunched_up() {
    let plan = CombatPlan {
        clashes: vec![clash(100.0), clash(1000.0)],
        ..CombatPlan::default()
    };
    let delays = |elapsed, moved_on| {
        let cues = heard(&plan, elapsed, moved_on);
        cues.iter().map(|c| c.delay).collect::<Vec<_>>()
    };
    assert_eq!(delays(0.0, false), [0.1, 1.0]);
    assert_eq!(
        delays(130.0, false),
        [0.0, 0.87],
        "a slow first frame still plays it"
    );
    assert_eq!(delays(130.0, true), [0.87], "a skip does not play it again");
    // The take and its level come from the manifest; only a sound with one take is bent.
    let cue = &heard(&plan, 0.0, false)[0];
    assert_eq!(
        (cue.file, cue.gain, cue.rate),
        ("fx/sword-clash-2.m4a", 1.02, 1.0)
    );
    let gun = CombatPlan {
        shots: vec![shot(ShotKind::Shot, 0.0, 1.0, true)],
        ..CombatPlan::default()
    };
    let cue = &heard(&gun, 0.0, false)[0];
    assert_eq!((cue.file, cue.gain), ("fx/musket-1.m4a", 0.85));
    assert!((cue.rate - 0.96).abs() < 1e-9);
}

// ---- The land ----

#[test]
fn the_land_changes_only_when_two_readings_agree() {
    let mut view = view();
    for t in &mut view.tiles {
        t.explored = true;
    }
    let paint = |view: &mut PlayerView, terrain| {
        for t in &mut view.tiles {
            t.terrain = Some(terrain);
        }
    };
    let mut land = LandSound::default();
    let birds = "ambience/grassland-birds-day.m4a";
    assert_eq!(
        land.listen(0.0, 1, &view, HERE),
        Some(birds),
        "a new map is not silent"
    );
    paint(&mut view, Terrain::Coast);
    assert_eq!(land.listen(1.0, 1, &view, HERE), None, "too soon");
    assert_eq!(land.listen(1.6, 1, &view, HERE), None, "one reading");
    assert_eq!(land.listen(3.2, 1, &view, HERE), Some("ambience/sea.m4a"));
    assert_eq!(land.listen(4.8, 1, &view, HERE), None, "it plays on");
    // Another game says it afresh, and unexplored map is silent.
    for t in &mut view.tiles {
        t.explored = false;
    }
    assert_eq!(land.listen(5.0, 2, &view, HERE), Some(""));
}
