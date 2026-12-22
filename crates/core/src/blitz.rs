//! Blitz: a whole small game in 30 turns (issues 2188 and 2401). A Blitz game is a standard game
//! with a turn limit, cheaper builds, growth and research, ruins that become your cities, and a
//! race for VP in which every city you take counts. Units, combat, the technology tree and every
//! faction rule are the standard game's.
use crate::experiments::RuleExperiments;
use crate::goals;
use crate::state::GameSetup;
use crate::types::Faction;

/// The game ends when this turn resolves.
pub const TURN_LIMIT: u32 = 30;
/// Extra Settlers each empire starts with, beside its founded capital. The rest of an empire comes
/// from ruins and from rivals.
pub const START_SETTLERS: u8 = 1;
/// Research costs this percent of the listed price: about two eras. At 40% one game in five ran
/// past the Medieval era, and units went out of date before they reached a fight.
pub const TECH_COST_PERCENT: u8 = 50;
/// Everything a city builds costs this percent of its price. This is the pacing lever: at full
/// price two turns in five landed nothing
/// (`docs/learnings/2026-12/21-blitz-why-not-fun.md`).
pub const PRODUCTION_PERCENT: u16 = 40;
/// A city needs this percent of the usual Food to grow.
pub const GROWTH_PERCENT: u16 = 50;
/// World Age prices in Gold and Science, in percent: they follow the price of research.
pub const AGE_PRICE_PERCENT: u16 = 50;
/// A World Age card opens every this many turns.
pub const AGE_TURNS: u16 = 10;
/// A solo empire that reaches this many VP wins at once; a team needs this for each member.
pub const VP_TARGET: u8 = 6;
/// The Small map of a Blitz game, in tiles (a standard Small map is 40 by 26).
pub const SMALL_MAP: (i32, i32) = (36, 24);

/// Write the Blitz rules into `rules`. A value already set (a simulator experiment) is kept.
pub fn rules(rules: &mut RuleExperiments) {
    rules.score_victory = true;
    rules.city_vp = true;
    rules.villages = true;
    // Faction goals are paced for 300 turns: Athens and the Celts reached theirs in nearly every
    // Blitz game and won about 70%, while eight factions almost never could.
    for faction in Faction::ALL {
        if let Some(goal) = goals::goal_switch(goals::default_rule(faction)) {
            rules.faction_rules_off.insert(goal);
        }
    }
    if rules.start_settlers == 0 {
        rules.start_settlers = START_SETTLERS;
    }
    rules.tech_cost_percent.get_or_insert(TECH_COST_PERCENT);
    rules.production_percent.get_or_insert(PRODUCTION_PERCENT);
    rules.growth_percent.get_or_insert(GROWTH_PERCENT);
    rules.objective_scale.get_or_insert(AGE_PRICE_PERCENT);
    rules.age_turns.get_or_insert(AGE_TURNS);
    rules.vp_target.get_or_insert(VP_TARGET);
}

/// `setup` with the Blitz turn limit and rules written in, when it asks for Blitz; otherwise
/// `setup` unchanged. A setup that already carries Blitz rules keeps them, so a recording of an
/// earlier Blitz game replays under the rules it was played with.
pub fn apply(setup: &GameSetup) -> GameSetup {
    let mut setup = setup.clone();
    if setup.blitz && !setup.rule_experiments.score_victory {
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
        assert_eq!(applied.turn_limit, Some(TURN_LIMIT));
        let r = applied.rule_experiments;
        assert!(r.score_victory && r.city_vp && r.villages);
        assert_eq!(r.start_settlers, START_SETTLERS);
        assert_eq!(r.tech_cost_percent, Some(TECH_COST_PERCENT));
        assert_eq!(r.production_percent, Some(PRODUCTION_PERCENT));
        assert_eq!(r.growth_percent, Some(GROWTH_PERCENT));
        assert_eq!(r.solo_vp_target(), u32::from(VP_TARGET));
        assert_eq!(r.vp_hold_turns(), 1);
        // An experiment the setup already carries wins over the Blitz default.
        blitz.rule_experiments.tech_cost_percent = Some(80);
        assert_eq!(apply(&blitz).rule_experiments.tech_cost_percent, Some(80));
        assert_eq!(apply(&applied), applied, "applying twice changes nothing");
    }

    #[test]
    fn a_recorded_forty_turn_blitz_keeps_its_own_rules() {
        let mut old = GameSetup::all_ai(7);
        old.blitz = true;
        old.turn_limit = Some(40);
        old.rule_experiments.score_victory = true;
        old.rule_experiments.start_settlers = 3;
        old.rule_experiments.tech_cost_percent = Some(50);
        assert_eq!(apply(&old), old);
    }
}
