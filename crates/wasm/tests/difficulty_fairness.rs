//! Pillar 6: an AI level does nothing but handicap an AI empire (`legatum_core::handicap`, tested
//! there). On a human seat, which has no handicap, the same orders must have the same consequences
//! at every level, so no other rule may read the level.
use legatum_core::{
    AiDifficulty, GameSetup, GameState, PlayerView, ai_view, new_game, player_view_with,
    public_view, resolve_turn,
};
use legatum_wasm::session::{BrainKind, make_brain_with_hard_search};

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
    let mut normalized = alternative.clone();
    for p in &mut normalized.setup.players {
        p.difficulty = AiDifficulty::Hard;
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
fn a_level_changes_nothing_but_the_ai_handicap() {
    let game = |difficulty| {
        let mut setup = GameSetup::all_ai(930001);
        for p in &mut setup.players {
            (p.is_human, p.difficulty) = (true, difficulty);
        }
        new_game(&setup)
    };
    let mut hard = game(AiDifficulty::Hard);
    let mut alternatives = [AiDifficulty::Easy, AiDifficulty::Normal].map(game);
    let mut brains: Vec<_> = (hard.players.iter())
        .map(|p| {
            let search = legatum_ai::search::SearchConfig::fast_hard();
            let brain = make_brain_with_hard_search(BrainKind::Scripted, &hard, p.id, search);
            (p.id, brain)
        })
        .collect();
    assert_all_same_rules_and_views(&hard, &alternatives);
    for _ in 0..600 {
        if hard.finished {
            break;
        }
        // After ordinary settlement, expose every late-game option in this synthetic fixture.
        // Apply the identical fixture change to all three states; the production game does
        // not grant technologies. This avoids relying on a particular AI research route.
        if hard.turn == 31 {
            for state in std::iter::once(&mut hard).chain(alternatives.iter_mut()) {
                for player in &mut state.players {
                    player.techs = legatum_core::TechId::ALL.into_iter().collect();
                    player.researching = None;
                }
            }
            assert_all_same_rules_and_views(&hard, &alternatives);
        }
        let orders: std::collections::BTreeMap<_, _> = std::thread::scope(|scope| {
            let (hard, handles) = (
                &hard,
                Vec::from_iter(brains.iter_mut().filter(|(p, _)| hard.player(*p).alive)),
            );
            let handles: Vec<_> = handles
                .into_iter()
                .map(|(p, brain)| scope.spawn(move || (*p, brain.orders(&ai_view(hard, *p)))))
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let (next, events, alt_results) = std::thread::scope(|scope| {
            let alt_handles: Vec<_> = alternatives
                .iter()
                .map(|state| scope.spawn(|| resolve_turn(state, &orders)))
                .collect();
            let (next, events) = resolve_turn(&hard, &orders);
            let alt_results: Vec<_> = alt_handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect();
            (next, events, alt_results)
        });
        hard = next;
        for (state, (next, alternative_events)) in alternatives.iter_mut().zip(alt_results) {
            assert_eq!(events, alternative_events);
            *state = next;
        }
        assert_all_same_rules_and_views(&hard, &alternatives);
    }
    assert!(hard.finished, "check through natural victory");
    assert!(
        hard.players.iter().any(|p| p
            .techs
            .iter()
            .any(|t| legatum_core::eras::era_of_tech(*t) >= 5)),
        "exercise the late eras"
    );
}
