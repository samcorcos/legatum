//! What the end of a turn counts against a conqueror: the one account of who gains which cities and
//! how much they weigh. The attack forecast ([`forecast`]) and the AI bring what they know of the
//! turn and use [`charges`]; the engine has made every change by then, and weighs what it
//! recorded with the same [`charge`] (`limited_wars::count_gains`).

use crate::position::{self, Position, Standing};
use crate::state::GameState;
use crate::types::{CityId, PlayerId, TeamId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Something a turn's end brings a team.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gain {
    City {
        city: CityId,
        /// Whose it is by law, and whose army holds it.
        legal: PlayerId,
        holder: PlayerId,
        /// Its owner by law afterwards; None once it is destroyed.
        to: Option<PlayerId>,
        /// The team that annexes or destroys it.
        by: TeamId,
        /// Its usual points.
        points: i32,
    },
    Payment {
        payer: PlayerId,
        to: TeamId,
        points: i32,
    },
}

/// The fall of a Byzantium, on the first turn that is counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fall {
    pub player: PlayerId,
    /// The usual points of the cities it brings the team (`CapitalFallView::conquests`).
    pub points: i32,
}

/// What one turn counts against a team.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Charge {
    /// The usual points of the cities it gains, and of what it is paid.
    pub cities: i32,
    pub payments: i32,
    /// Where the turn leaves the team, which weighs them.
    pub position: Position,
    /// What they count.
    pub points: i32,
}

/// The charge for `cities` and `payments`, usual points both, once every city is where the turn
/// leaves it (`rows`).
pub fn charge(rows: &[Standing], team: TeamId, cities: i32, payments: i32) -> Charge {
    let position = position::position(rows, team);
    Charge {
        cities,
        payments,
        position,
        points: position::weighed(cities + payments, position.weight),
    }
}

/// The charge of each of `turns`, in order: a turn's gains are weighed once, together, where they
/// and the turns before leave `team`. `rows` is where every known empire stands before them, once
/// Constantinople has fallen if there is a `fall`.
///
/// An empire that falls takes its claims with it: nothing it owned or held changes hands again, and
/// it pays nobody. Its teammates' Wars go on. A city that burns down is gone before a Peace the same
/// turn, and one that changed owner burns no more.
pub fn charges(
    rows: &[Standing],
    fall: Option<Fall>,
    team: TeamId,
    turns: &BTreeMap<u32, Vec<Gain>>,
) -> Vec<Charge> {
    let fallen = fall.map(|f| f.player);
    let ours = |p: PlayerId| rows.iter().any(|r| r.player == p && r.team == team);
    let mut moves = Vec::new();
    let mut settled: BTreeSet<CityId> = BTreeSet::new();
    let mut fall_points = fall.map_or(0, |f| f.points);
    let mut out = Vec::new();
    for gains in turns.values() {
        let (mut cities, mut payments) = (std::mem::take(&mut fall_points), 0);
        for burning in [true, false] {
            for gain in gains {
                match *gain {
                    Gain::City {
                        city,
                        legal,
                        holder,
                        to,
                        by,
                        points,
                    } if to.is_none() == burning
                        && ![legal, holder].map(Some).contains(&fallen)
                        && settled.insert(city) =>
                    {
                        moves.push((legal, to));
                        if by == team && !ours(legal) {
                            cities += points;
                        }
                    }
                    Gain::Payment { payer, to, points }
                        if burning && to == team && Some(payer) != fallen =>
                    {
                        payments += points;
                    }
                    _ => {}
                }
            }
        }
        let after = position::after(rows, moves.iter().copied());
        out.push(charge(&after, team, cities, payments));
    }
    out
}

/// What this turn's end counts against `team` if Constantinople falls to it now, from what the team
/// knows for certain: `rows` and `fall` (`limited_wars::fall_forecast`), its own Wars whose last
/// turn this is, and its own armies' burning cities. A Peace signed or a city taken this turn can
/// still change it.
pub(crate) fn forecast(state: &GameState, rows: &[Standing], fall: Fall, team: TeamId) -> Charge {
    let gains = crate::limited_wars::certain_gains(state, team);
    let turns = BTreeMap::from([(state.turn, gains)]);
    charges(rows, Some(fall), team, &turns)[0]
}
