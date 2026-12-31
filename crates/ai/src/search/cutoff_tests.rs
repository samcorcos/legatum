use super::*;
use crate::fixture::{ENEMY, ME, ViewBuilder};
use legatum_core::{Faction, Hex, UnitKind};

#[test]
fn cutoff_round_trips_and_does_not_change_default_profiles() {
    let base = SearchConfig::experimental_full();
    let json = serde_json::to_string(&base).unwrap();
    assert!(!json.contains("joint_tactics_max_turn"));
    assert_eq!(serde_json::from_str::<SearchConfig>(&json).unwrap(), base);
    for spec in ["jtu=50", "jt,jtu=50", "jt,jtd=3,jtu=0", "jt,jtd=3,jtu=end"] {
        assert!(SearchConfig::parse(spec).is_err());
    }
    let deep = SearchConfig::parse("k=0,jt,jtd=3,jta,vf,wp,jtu=50").unwrap();
    assert!(deep.label().contains("-jtu50"));
    let json = serde_json::to_string(&deep).unwrap();
    assert_eq!(serde_json::from_str::<SearchConfig>(&json).unwrap(), deep);
    let budget = SearchConfig::parse("k=0,jt,jtd=3,jta,jtb=600,vf,wp,jtu=100").unwrap();
    assert_eq!(budget.tactics_at(100), budget);
    assert_eq!(budget.tactics_at(101), base);
    assert_eq!(
        serde_json::from_str::<SearchConfig>(&serde_json::to_string(&budget).unwrap()).unwrap(),
        budget
    );
    assert_eq!(deep.tactics_at(50), deep);
    assert_eq!(deep.tactics_at(51), base);
    assert_eq!(
        RolloutContinuation::FullNonRecursive
            .continuation_search_config(deep)
            .unwrap()
            .tactics_at(51),
        base
    );
}

#[test]
fn cutoff_changes_one_tactical_pass_on_the_same_brain() {
    let mut view = ViewBuilder::new(24, 16)
        .faction(Faction::Rome)
        .city(1, ME, Hex::new(4, 4), 3)
        .aircraft(33, UnitKind::Bomber, 1)
        .city(2, ENEMY, Hex::new(16, 4), 3)
        .unit(10, ME, UnitKind::Spearman, Hex::new(4, 4))
        .unit(11, ENEMY, UnitKind::Spearman, Hex::new(5, 4))
        .unit(20, ME, UnitKind::Archer, Hex::new(14, 4))
        .unit(22, ME, UnitKind::Spearman, Hex::new(15, 4))
        .unit(21, ENEMY, UnitKind::Spearman, Hex::new(16, 4))
        .build();
    let config = SearchConfig::parse("k=0,jt,jtd=3,jta,vf,wp,jtu=50").unwrap();
    let mut brain = SearchBrain::new(
        ScriptedBrain::with_difficulty(Faction::Rome, 7, ME, AiDifficulty::Normal),
        config,
    );
    let profile = brain.plan_profile();
    let deep = SearchConfig::parse("k=0,jt,jtd=3,jta,vf,wp").unwrap();
    let mut control = ScriptedBrain::with_difficulty(Faction::Rome, 7, ME, AiDifficulty::Normal);
    for (turn, horizon) in [(49, 4), (50, 4), (51, 2)] {
        view.turn = turn;
        control = control.with_search(if turn <= 50 {
            deep
        } else {
            SearchConfig::experimental_full()
        });
        assert_eq!(brain.orders(&view), control.orders(&view));
        assert_eq!(brain.plan_profile(), profile);
        assert!(brain.opponent_memory().is_some());
        assert_eq!(brain.opponent_memory(), control.opponent_memory());
        let events: Vec<_> = brain
            .search_events()
            .iter()
            .filter(|e| e.turn == turn && e.trigger == "joint_tactics")
            .map(|e| e.horizon)
            .collect();
        assert_eq!(events, [horizon]);
    }
}
