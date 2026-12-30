//! Pillar 6: identical submitted orders must have identical consequences at every difficulty.
use legatum_core::{
    AiDifficulty, GameSetup, GameState, PlayerView, new_game, player_view_with, public_view,
    resolve_turn,
};
use legatum_wasm::session::{BrainKind, Session};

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
    // Difficulty is saved setup metadata, so raw state hashes intentionally differ.
    // Normalize only that metadata; the public view now displays it too. All resources, prices,
    // visibility and rules stay compared.
    let mut normalized = alternative.clone();
    for p in &mut normalized.setup.players {
        p.difficulty = AiDifficulty::Normal;
    }
    assert_eq!(&normalized, reference);
    let alt_public = public_view(&normalized);
    for (p, expected) in reference.players.iter().zip(reference_views) {
        assert_eq!(player_view_with(&normalized, p.id, &alt_public), *expected);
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
fn same_orders_have_identical_rules_and_views_at_every_difficulty() {
    let setup = GameSetup::all_ai(930001);
    let mut normal = Session::new(&setup, |_| BrainKind::Scripted);
    let mut alternatives: Vec<_> = [AiDifficulty::Easy, AiDifficulty::Hard]
        .into_iter()
        .map(|difficulty| {
            let mut setup = setup.clone();
            for p in &mut setup.players {
                p.difficulty = difficulty;
            }
            new_game(&setup)
        })
        .collect();
    assert_all_same_rules_and_views(&normal.state, &alternatives);
    for _ in 0..600 {
        if normal.state.finished {
            break;
        }
        // After ordinary settlement, expose every late-game option in this synthetic fixture.
        // Apply the identical fixture change to all three states; the production game does
        // not grant technologies. This avoids relying on a particular AI research route.
        if normal.state.turn == 31 {
            for state in std::iter::once(&mut normal.state).chain(alternatives.iter_mut()) {
                for player in &mut state.players {
                    player.techs = legatum_core::TechId::ALL.into_iter().collect();
                    player.researching = None;
                }
            }
            assert_all_same_rules_and_views(&normal.state, &alternatives);
        }
        let orders = normal.ai_orders();
        let (events, alt_results) = std::thread::scope(|scope| {
            let alt_handles: Vec<_> = alternatives
                .iter()
                .map(|state| scope.spawn(|| resolve_turn(state, &orders)))
                .collect();
            let events = normal.step(&orders);
            let alt_results: Vec<_> = alt_handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect();
            (events, alt_results)
        });
        for (state, (next, alternative_events)) in alternatives.iter_mut().zip(alt_results) {
            assert_eq!(events, alternative_events);
            *state = next;
        }
        assert_all_same_rules_and_views(&normal.state, &alternatives);
    }
    assert!(normal.state.finished, "check through natural victory");
    assert!(
        normal.state.players.iter().any(|p| p
            .techs
            .iter()
            .any(|t| legatum_core::eras::era_of_tech(*t) >= 5)),
        "exercise the late eras"
    );
}
