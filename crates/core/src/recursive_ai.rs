//! Recursive AI again (maintainer, 2026-12-28, #3766): once every technology is known, an empire
//! can research Recursive AI again and again. Each time adds [`PERCENT`] Production across the
//! empire and costs what one advanced weapon does, [`COST`], paid when the step
//! starts. The first time is an ordinary technology and costs no chips, so an empire without any
//! can finish the tree and convert its Science.
//!
//! `Order::SetResearch { tech: RecursiveAi }` starts a step. While it is under way all Science goes
//! to it and none is converted; then the empire's Gold, Food or Production choice applies again.
//! Industry only: the older comparison rules have no Microchips and keep one step of
//! [`OLDER_PERCENT`].

use crate::events::Event;
use crate::experiments::RuleExperiments;
use crate::industry::{Cost, SupplyKind};
use crate::state::{GameState, Player};
use crate::stockpile;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// Production each time adds.
pub const PERCENT: i32 = 10;
/// The materials for each repeat.
pub const COST: Cost = Cost {
    kind: SupplyKind::Microchips,
    amount: 30,
};
/// Without Industry, where it can't be repeated.
pub const OLDER_PERCENT: i32 = 20;
/// Most repeats a saved game may hold, far beyond what any game reaches.
pub const MAX_STEPS: i32 = 10_000;

/// What an empire has done since the first time (`Player::recursive_ai`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repeats {
    pub done: i32,
    /// A step is paid for and takes all Science.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub under_way: bool,
}

impl Repeats {
    pub(crate) fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

/// Production added in percent by the first research and `repeats` more.
pub fn percent(rules: RuleExperiments, known: bool, repeats: i32) -> i32 {
    match (known, rules.industry) {
        (false, _) => 0,
        (true, false) => OLDER_PERCENT,
        (true, true) => PERCENT * (1 + repeats),
    }
}

/// Science for a step: the listed cost, with no discount for rivals who know the technology.
pub fn cost(rules: RuleExperiments) -> i32 {
    crate::eras::tech_def(rules, TechId::RecursiveAi).cost
}

/// Whether half of `player`'s Science becomes Gold, Food or Production this turn.
pub fn converts_science(player: &Player) -> bool {
    crate::eras::all_researched(&player.techs) && !player.recursive_ai.under_way
}

/// Why `p` can't start a step now.
pub fn blocker(state: &GameState, p: PlayerId) -> Option<String> {
    let player = state.player(p);
    if !state.setup.rule_experiments.industry {
        return Some("Recursive AI is already researched".into());
    }
    if !crate::eras::all_researched(&player.techs) {
        return Some("Research every technology before Recursive AI again".into());
    }
    if player.recursive_ai.under_way {
        return Some("You are already researching Recursive AI again".into());
    }
    if player.recursive_ai.done >= MAX_STEPS {
        return Some("Recursive AI can't be researched again".into());
    }
    stockpile::recursive_ai_shortage(state, p)
}

/// Pay for a step and begin it. The caller has checked [`blocker`].
pub(crate) fn start(state: &mut GameState, p: PlayerId) {
    stockpile::pay(state, p, &[COST]);
    state.player_mut(p).recursive_ai.under_way = true;
}

/// End of turn: the turn's Science goes to the step under way.
pub(crate) fn progress(state: &mut GameState, p: PlayerId, science: i32, events: &mut Vec<Event>) {
    let rules = state.setup.rule_experiments;
    let cost = cost(rules);
    let player = state.player_mut(p);
    if !player.recursive_ai.under_way {
        return;
    }
    player.science_stored = crate::validation::add_stored(player.science_stored, science);
    if player.science_stored < cost {
        return;
    }
    player.science_stored -= cost;
    player.recursive_ai = Repeats {
        done: player.recursive_ai.done + 1,
        under_way: false,
    };
    events.push(Event::RecursiveAiAgain {
        player: p,
        percent: percent(rules, true, player.recursive_ai.done),
    });
}

/// The choice as its owner sees it (`ResearchView::again`), once every technology is known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgainView {
    /// What the empire has now, in percent.
    pub percent: i32,
    pub cost: i32,
    pub microchips: i32,
    pub under_way: bool,
    /// Why a step can't start now; none while one is under way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<String>,
    /// Production a turn one more step adds with today's cities and builds. Egypt: progress a turn.
    pub gain: i32,
    /// Turns until the step is finished, counting this one.
    pub turns: Option<i32>,
}

pub(crate) fn view(state: &GameState, p: PlayerId, turns: Option<i32>) -> Option<AgainView> {
    let rules = state.setup.rule_experiments;
    let player = state.player(p);
    if !rules.industry || !crate::eras::all_researched(&player.techs) {
        return None;
    }
    let under_way = player.recursive_ai.under_way;
    Some(AgainView {
        percent: percent(rules, true, player.recursive_ai.done),
        cost: cost(rules),
        microchips: COST.amount,
        under_way,
        blocker: if under_way { None } else { blocker(state, p) },
        gain: crate::economy::recursive_ai_gain(state, p),
        turns,
    })
}
