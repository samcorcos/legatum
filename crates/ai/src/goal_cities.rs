//! The great-deed cities of Rome (the Colonia Victrix) and Egypt (the royal tomb), as every empire
//! sees them. Both are public (`PlayerView::colonias`, `royal_tombs`), worth their great deed to
//! whoever owns the city, and change hands with it, like the Courier Hall's city. So they are
//! valued and defended exactly as the Hall city is (`goal_hall.rs`):
//! - **defend**: whoever holds one garrisons, walls and defends it first, with the Hall's wider
//!   margin (`holds_goal_city`, `goal_city_guard`); Egypt also guards the city its tomb would
//!   stand in while the work is wanted or on (`goal_tomb::tomb_guard_site`);
//! - **capture**: a rival prices taking one by the great deed's swing, the founder retaking its own
//!   higher (`goal_city_in_city_value`, folded into `hoard_denial_value`; `capture_goal_swing`
//!   for the win model; `goal_city_goal_denial` in `held_goal_denial` for war declarations);
//! - **a working Egypt**: its public work leaves every city without builds for the turns still
//!   owed (`tomb_weakness_value`), and the
//!   city its tomb will stand in is priced like a Great Work under construction
//!   (`tomb_site_denial`, in `rival_objective_denial`).
//!
//! Gene `goal_city_capture` (percent) scales every rival's valuation; 0 turns it off. The
//! founders guard their own: Rome on Normal, Egypt at every difficulty.

use crate::scripted::Planner;
use legatum_core::view::CityView;
use legatum_core::{Faction, goals};

/// Per turn of tomb work still owed, the value of a working Egypt's city that can build no
/// defender until the tomb stands (at most 15 turns: 60).
const TOMB_WEAKNESS_PER_TURN: i32 = 4;

impl Planner<'_> {
    /// We hold `c` and it carries a royal tomb: our own, or one we captured (gene
    /// `goal_city_capture`). A Colonia Victrix scores for good, so its city needs no guard.
    pub(crate) fn holds_goal_city(&self, c: &CityView) -> bool {
        let v = self.view();
        if v.colonias.iter().any(|g| g.city == c.id) {
            return false;
        }
        v.royal_tombs
            .iter()
            .find(|g| g.city == c.id)
            .is_some_and(|g| {
                g.holder == self.ctx.me
                    && if g.of == self.ctx.me {
                        self.faction == Faction::Egypt
                    } else {
                        self.decisions.goal_city_capture > 0
                    }
            })
    }

    /// `c` holds a goal city, or is the city Egypt's tomb is about to stand in: the first place
    /// to garrison and wall.
    pub(crate) fn goal_city_guard(&self, c: &CityView) -> bool {
        self.holds_goal_city(c)
            || (self.faction == Faction::Egypt
                && crate::goal_tomb::tomb_guard_site(
                    self.view(),
                    self.difficulty == legatum_core::AiDifficulty::Normal,
                ) == Some(c.id))
    }

    /// A goal city without its garrison: units are the first thing it builds.
    pub(crate) fn goal_city_unguarded(&self, c: &CityView) -> bool {
        self.goal_city_guard(c) && !self.hall_garrisoned(c)
    }

    /// A rival Egypt at work on its tomb (public): none of its cities can build a defender for
    /// the turns still owed, so each is softer for that long.
    pub(crate) fn tomb_weakness_value(&self, city: &CityView) -> i32 {
        let v = self.view();
        if self.decisions.goal_city_capture == 0 || v.same_team(v.me, city.owner) {
            return 0;
        }
        v.players
            .iter()
            .find(|p| p.id == city.owner && p.tomb_work)
            .map_or(0, |p| {
                let left = goals::TOMB_TURNS.saturating_sub(p.tomb_turns) as i32;
                TOMB_WEAKNESS_PER_TURN * left * self.decisions.goal_city_capture / 100
            })
    }
}

#[cfg(test)]
#[path = "goal_cities_tests.rs"]
mod tests;
