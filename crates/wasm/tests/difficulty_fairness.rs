//! Pillar 6: an AI level does nothing but handicap an AI empire (`legatum_core::handicap`, tested
//! there). On a human seat, which has no handicap, the same orders must have the same consequences
//! at every level, so no other rule may read the level. An AI seat starts with the same empire,
//! sight, prices and choices at every level; only what the handicap touches differs.
use legatum_core::{
    AiDifficulty, GameSetup, GameState, PlayerView, ai_view, new_game, player_view_with,
    public_view, resolve_turn,
};
use legatum_wasm::session::{BrainKind, make_brain_with_normal_search};
use serde_json::Value;
use std::collections::BTreeSet;

/// All an easier AI level may change in the players' first views: yields, the turns they take to
/// finish something, the units' handicap and the army points that count it. Never Gold in hand, costs, sight or choices.
const ALLOWED: [&str; 22] = [
    ".army_breakdown[].combat_strength",
    ".army_breakdown[].full_health",
    ".army_breakdown[].handicap",
    ".army_breakdown[].value",
    ".cities[].detail.building_rate",
    ".cities[].detail.idle_yields.",
    ".cities[].detail.options[].turns",
    ".cities[].detail.options[].yields.",
    ".cities[].detail.yields.",
    ".diplomacy.limited.standings[].army",
    // The forecast repeats each city's Science after the handicap.
    ".economy.gold_forecast.cities[][3]",
    ".economy.science_per_turn.",
    ".players[].army",
    ".players[].difficulty",
    ".players[].economy",
    ".players[].science",
    ".research.available[].turns",
    ".research.catalog[].income_change[].yields.",
    ".research.catalog[].turns",
    ".research.unlocks[].cities[].build_turns",
    ".research.unlocks[].cities[].yields_after.",
    ".units[].handicap",
];

fn views_for(state: &GameState) -> Vec<PlayerView> {
    let public = public_view(state);
    state
        .players
        .iter()
        .map(|p| player_view_with(state, p.id, &public))
        .collect()
}

fn assert_same_rules_and_views(
    reference: &GameState,
    reference_views: &[PlayerView],
    alternative: &GameState,
) {
    // The level is saved setup metadata, so raw state hashes intentionally differ. Normalize only
    // that; the public view displays it too. All resources, prices, visibility and rules stay compared.
    // Build each view first: normalizing the state would hide a view that reads the level.
    let views = views_for(alternative);
    let mut normalized = alternative.clone();
    for p in &mut normalized.setup.players {
        p.difficulty = AiDifficulty::Normal;
    }
    assert_eq!(&normalized, reference);
    for (mut view, expected) in views.into_iter().zip(reference_views) {
        for (p, seat) in view.players.iter_mut().zip(&alternative.setup.players) {
            assert_eq!(p.difficulty, seat.difficulty);
            p.difficulty = AiDifficulty::Normal;
        }
        assert_eq!(view, *expected);
    }
}

fn assert_all_same_rules_and_views(reference: &GameState, alternatives: &[GameState]) {
    let reference_views = views_for(reference);
    std::thread::scope(|scope| {
        let handles: Vec<_> = alternatives
            .iter()
            .map(|alt| {
                scope.spawn(|| assert_same_rules_and_views(reference, &reference_views, alt))
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
    });
}

#[test]
fn a_level_changes_nothing_but_the_ai_handicap() {
    let game = |difficulty| {
        let mut setup = GameSetup::all_ai(930001);
        for p in &mut setup.players {
            (p.is_human, p.difficulty) = (true, difficulty);
        }
        new_game(&setup)
    };
    let mut normal = game(AiDifficulty::Normal);
    let mut alternatives = [AiDifficulty::VeryEasy, AiDifficulty::Easy].map(game);
    let mut brains: Vec<_> = (normal.players.iter())
        .map(|p| {
            let search = legatum_ai::search::SearchConfig::fast_normal();
            let brain = make_brain_with_normal_search(BrainKind::Scripted, &normal, p.id, search);
            (p.id, brain)
        })
        .collect();
    assert_all_same_rules_and_views(&normal, &alternatives);
    for _ in 0..600 {
        if normal.finished {
            break;
        }
        // After ordinary settlement, expose every late-game option in this synthetic fixture.
        // Apply the identical fixture change to all three states; the production game does
        // not grant technologies. This avoids relying on a particular AI research route.
        if normal.turn == 31 {
            for state in std::iter::once(&mut normal).chain(alternatives.iter_mut()) {
                for player in &mut state.players {
                    player.techs = legatum_core::TechId::ALL.into_iter().collect();
                    player.researching = None;
                }
            }
            assert_all_same_rules_and_views(&normal, &alternatives);
        }
        let orders: std::collections::BTreeMap<_, _> = std::thread::scope(|scope| {
            let (normal, handles) = (
                &normal,
                Vec::from_iter(brains.iter_mut().filter(|(p, _)| normal.player(*p).alive)),
            );
            let handles: Vec<_> = handles
                .into_iter()
                .map(|(p, brain)| scope.spawn(move || (*p, brain.orders(&ai_view(normal, *p)))))
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let (next, events, alt_results) = std::thread::scope(|scope| {
            let alt_handles: Vec<_> = alternatives
                .iter()
                .map(|state| scope.spawn(|| resolve_turn(state, &orders)))
                .collect();
            let (next, events) = resolve_turn(&normal, &orders);
            let alt_results: Vec<_> = alt_handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect();
            (next, events, alt_results)
        });
        normal = next;
        for (state, (next, alternative_events)) in alternatives.iter_mut().zip(alt_results) {
            assert_eq!(events, alternative_events);
            *state = next;
        }
        assert_all_same_rules_and_views(&normal, &alternatives);
    }
    assert!(normal.finished, "check through natural victory");
    assert!(
        normal.players.iter().any(|p| p
            .techs
            .iter()
            .any(|t| legatum_core::eras::era_of_tech(*t) >= 5)),
        "exercise the late eras"
    );
}

/// Write list positions as `[]`, keeping the field index in each forecast tuple.
fn differences(a: &Value, b: &Value, path: &str, out: &mut BTreeSet<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for key in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
                let (l, r) = (&x.get(key), &y.get(key));
                let path = format!("{path}.{key}");
                match (l, r) {
                    (Some(l), Some(r)) => differences(l, r, &path, out),
                    _ => drop(out.insert(path)),
                }
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (l, r)) in x.iter().zip(y).enumerate() {
                if path == ".economy.gold_forecast.cities[]" {
                    // (city id, name, Gold, Science)
                    differences(l, r, &format!("{path}[{i}]"), out);
                } else {
                    differences(l, r, &format!("{path}[]"), out);
                }
            }
        }
        _ if a != b => drop(out.insert(path.to_owned())),
        _ => {}
    }
}

#[test]
fn an_easier_ai_starts_equal_but_for_the_handicap() {
    let game = |difficulty| {
        let mut setup = GameSetup::all_ai(930001);
        for p in &mut setup.players {
            p.difficulty = difficulty;
        }
        new_game(&setup)
    };
    let normal = game(AiDifficulty::Normal);
    for level in [AiDifficulty::VeryEasy, AiDifficulty::Easy] {
        let easier = game(level);
        let mut same_level = easier.clone();
        same_level.setup = normal.setup.clone();
        assert_eq!(same_level, normal, "{level:?} starts with the same world");
        let mut changed = BTreeSet::new();
        for (l, r) in views_for(&easier).iter().zip(&views_for(&normal)) {
            let json = |v: &PlayerView| serde_json::to_value(v).unwrap();
            differences(&json(l), &json(r), "", &mut changed);
        }
        assert!(changed.contains(".units[].handicap"));
        changed.retain(|path| !ALLOWED.iter().any(|a| path.starts_with(a)));
        assert!(changed.is_empty(), "{level:?} also changes {changed:?}");
    }
}
