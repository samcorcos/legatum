//! War goals (Beta, #4845): one Take goal for a player's whole land army against one enemy.
//! The host plans the army each turn (`legatum_wasm::war_goals`); this is the saved record.
use crate::{
    CityId, GameState, Order, OrderError, PlayerId, PlayerView, UnitId, campaigns,
    state::{City, Unit},
    view::UnitView,
};
use serde::{Deserialize, Serialize};

/// Turns without taking a city before the army holds and asks.
pub const STALL_TURNS: u8 = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub city: CityId,
    pub name: String,
    /// We held it under this goal. If the enemy wins it back, the army may retake it even on hold.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub taken: bool,
}

/// Why the army holds until its player answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// Every named city is ours or gone.
    Finished,
    /// `STALL_TURNS` turns without taking a city.
    Stalled,
    /// A third of the army lost since the goal was set or the last city fell.
    Losses,
}

/// The army obeys this until its cities are taken, its player changes it, or the war ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarGoal {
    pub enemy: PlayerId,
    /// In the order they should be taken.
    pub cities: Vec<Target>,
    /// Land units under the goal on its last turn, to count losses.
    pub army: Vec<UnitId>,
    /// Units still carrying out an order their player gave. They rejoin when it is done.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_hand: Vec<UnitId>,
    /// Land units when the goal was set or the last city fell.
    pub size: usize,
    pub lost: usize,
    pub quiet: u8,
    /// Set: the army holds, and has asked once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<Ask>,
}

impl WarGoal {
    /// The city the army attacks now.
    pub fn target(&self, v: &PlayerView) -> Option<CityId> {
        self.cities
            .iter()
            .find(|t| {
                (self.ask.is_none() || t.taken)
                    && v.cities
                        .iter()
                        .any(|c| c.id == t.city && c.owner == self.enemy)
            })
            .map(|t| t.city)
    }

    /// Start of a turn: count losses and captures since the last one. None: the war is over.
    fn advance(mut self, v: &PlayerView) -> Option<Self> {
        if !v.at_war(v.me, self.enemy) {
            return None;
        }
        self.lost += self
            .army
            .iter()
            .filter(|id| !v.units.iter().any(|u| u.id == **id && u.owner == v.me))
            .count();
        self.quiet = self.quiet.saturating_add(1);
        let mut captured = false;
        self.cities.retain_mut(|t| {
            let holder = v.cities.iter().find(|c| c.id == t.city).map(|c| c.owner);
            captured |= holder == Some(v.me) && !t.taken;
            t.taken |= holder == Some(v.me);
            holder.is_some_and(|p| p == v.me || p == self.enemy)
        });
        self.army = army(v);
        self.by_hand.retain(|id| {
            v.units
                .iter()
                .any(|u| u.id == *id && u.owner == v.me && busy(u))
        });
        if captured {
            self.size = self.army.len();
            self.lost = 0;
            self.quiet = 0;
        }
        let open = v
            .cities
            .iter()
            .any(|c| c.owner == self.enemy && self.cities.iter().any(|t| t.city == c.id));
        self.ask = if !open {
            Some(Ask::Finished)
        } else if self.ask == Some(Ask::Finished) {
            // A city we took was lost again.
            None
        } else if self.ask.is_some() {
            self.ask
        } else if self.quiet >= STALL_TURNS {
            Some(Ask::Stalled)
        } else if self.lost > 0 && self.lost * 3 >= self.size {
            Some(Ask::Losses)
        } else {
            None
        };
        Some(self)
    }
}

/// Whether the army's goal keeps `unit` out of an enemy `city`: nobody named it and we never held
/// it. A chase stops beside it, even if it has fallen. A unit ordered by hand goes where it likes.
pub(crate) fn barred(state: &GameState, unit: &Unit, city: &City) -> bool {
    state.player(unit.owner).war_goal.as_ref().is_some_and(|g| {
        g.army.contains(&unit.id)
            && !g.by_hand.contains(&unit.id)
            && !state.same_team(unit.owner, city.owner)
            && city.occupied_from != Some(unit.owner)
            && !g.cities.iter().any(|t| t.city == city.id)
    })
}

/// Whether an order from an earlier turn is still in progress.
fn busy(u: &UnitView) -> bool {
    u.goto.is_some()
        || !u.path.is_empty()
        || u.standing_order.is_some()
        || u.automation.is_some()
        || u.attack_target.is_some()
}

/// Every land fighting unit the goal commands: not Scouts, locked garrisons or campaign members.
pub fn army(v: &PlayerView) -> Vec<UnitId> {
    v.units
        .iter()
        .filter(|u| {
            campaigns::eligible(v.me, u)
                && !v
                    .campaigns
                    .iter()
                    .any(|g| g.stopped.is_none() && g.members.contains(&u.id))
        })
        .map(|u| u.id)
        .collect()
}

/// The goal this turn: the saved one moved on, or the one just ordered. Ordering the same cities
/// again means "press on". An empty list ends the goal.
pub fn current(v: &PlayerView, orders: &[Order]) -> (Option<WarGoal>, Vec<OrderError>) {
    let mut goal = v.war_goal.clone().and_then(|g| g.advance(v));
    let mut errors = Vec::new();
    for (index, o) in orders.iter().enumerate() {
        let Order::SetWarGoal { cities } = o else {
            continue;
        };
        match set(v, cities, goal.as_ref()) {
            Ok(g) => goal = g,
            Err(message) => errors.push(OrderError {
                index,
                message: message.into(),
            }),
        }
    }
    (goal, errors)
}

fn set(
    v: &PlayerView,
    cities: &[CityId],
    old: Option<&WarGoal>,
) -> Result<Option<WarGoal>, &'static str> {
    if !v.rule_experiments.campaigns {
        return Err("War goals are off");
    }
    if cities.is_empty() {
        return Ok(None);
    }
    let kept = |id: CityId| old.is_some_and(|g| g.cities.iter().any(|t| t.city == id && t.taken));
    let mut enemy = None;
    let mut targets = Vec::new();
    for (i, &id) in cities.iter().enumerate() {
        let Some(c) = v.cities.iter().find(|c| c.id == id) else {
            return Err("Choose explored cities");
        };
        if cities[..i].contains(&id) {
            return Err("Name each city once");
        }
        // A city already taken under this goal may stay on the list.
        if c.owner != v.me || !kept(id) {
            if !v.at_war(v.me, c.owner) || c.owner.is_barbarian() {
                return Err("Choose cities of an enemy you are fighting");
            }
            if enemy.is_some_and(|p| p != c.owner) {
                return Err("Choose cities of one enemy");
            }
            enemy = Some(c.owner);
        }
        targets.push(Target {
            city: id,
            name: c.name.clone(),
            taken: kept(id),
        });
    }
    let enemy = enemy.ok_or("Choose cities of an enemy you are fighting")?;
    let army = army(v);
    let by_hand = old.map_or_else(
        || v.units.iter().filter(|u| busy(u)).map(|u| u.id).collect(),
        |g| g.by_hand.clone(),
    );
    Ok(Some(WarGoal {
        enemy,
        cities: targets,
        size: army.len(),
        army,
        by_hand,
        lost: 0,
        quiet: 0,
        ask: None,
    }))
}

#[cfg(test)]
#[path = "war_goals_tests.rs"]
mod tests;
