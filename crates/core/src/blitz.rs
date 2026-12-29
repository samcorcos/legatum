//! Blitz: a whole small game in 40 turns (issue 2188). A Blitz game is a standard game with a
//! turn limit, a head start, cheaper research and a score that decides it. Everything else,
//! every faction rule included, is the standard game.
use crate::experiments::RuleExperiments;
use crate::state::GameSetup;

/// The game ends when this turn resolves.
pub const TURN_LIMIT: u32 = 40;
/// Extra Settlers each empire starts with, beside its founded capital. A Settler's price rises
/// with every city owned, so in 40 turns almost nobody trains a second one: the start hands
/// out the expansion a long game spends its first 60 turns on.
pub const START_SETTLERS: u8 = 3;
/// Research costs this percent of the listed price: about two eras in 40 turns. A third of the
/// price crossed three or four, and units went out of date before they reached a fight.
pub const TECH_COST_PERCENT: u8 = 50;

/// Write the Blitz rules into `rules`. Keep simulator pacing overrides. Whether it plays missions is
/// the setup's own: new games turn them on, and an older recording replays without them.
pub fn rules(rules: &mut RuleExperiments) {
    rules.score_victory = true;
    if rules.start_settlers == 0 {
        rules.start_settlers = START_SETTLERS;
    }
    rules.tech_cost_percent.get_or_insert(TECH_COST_PERCENT);
}

/// `setup` with the Blitz turn limit and rules written in, when it asks for Blitz; otherwise
/// `setup` unchanged.
pub fn apply(setup: &GameSetup) -> GameSetup {
    let mut setup = setup.clone();
    if setup.blitz {
        setup.turn_limit.get_or_insert(TURN_LIMIT);
        rules(&mut setup.rule_experiments);
    }
    setup
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blitz_setup_gets_the_blitz_rules_and_a_standard_one_is_untouched() {
        let standard = GameSetup::all_ai(7);
        assert_eq!(apply(&standard), standard);
        let mut blitz = standard.clone();
        blitz.blitz = true;
        let applied = apply(&blitz);
        // An older Blitz recording has no missions, and replays without them.
        assert!(!applied.rule_experiments.missions);
        blitz.rule_experiments.missions = true;
        assert!(apply(&blitz).rule_experiments.missions);
        assert_eq!(applied.turn_limit, Some(TURN_LIMIT));
        assert!(applied.rule_experiments.score_victory);
        assert_eq!(applied.rule_experiments.start_settlers, START_SETTLERS);
        assert_eq!(
            applied.rule_experiments.tech_cost_percent,
            Some(TECH_COST_PERCENT)
        );
        // An experiment the setup already carries wins over the Blitz default.
        blitz.rule_experiments.tech_cost_percent = Some(80);
        assert_eq!(apply(&blitz).rule_experiments.tech_cost_percent, Some(80));
    }
}
