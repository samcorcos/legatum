//! How strong a team is beside the average team it knows, and what that makes of its conquests
//! (issue 4506). Neighbours fear a city taken by the strongest more than one taken by the weakest.
//!
//! Three public measures count the same: Power, army, and cities owned by law. Each is a percent of
//! the average team among those the conqueror has met, itself included, with its cities as the
//! settlement leaves them. [`Position::weight`] is the share of the usual conquest points it gets.
//! It is worked out once, as the cities change hands (`limited_wars::settle`): what a team earned
//! before does not change as it grows.

use crate::state::GameState;
use crate::types::{CityId, PlayerId, TeamId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The least and the most a conquest counts, in percent of its usual points.
pub const LEAST_WEIGHT: i32 = 25;
pub const MOST_WEIGHT: i32 = 150;
/// How much faster a team behind the average is forgiven than one ahead is feared.
const BEHIND: i64 = 2;

/// What one living empire shows of its strength.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub player: PlayerId,
    pub team: TeamId,
    pub power: i32,
    pub army: i32,
    /// Cities it owns by law, whoever holds them.
    pub cities: i32,
}

/// Each measure in percent of the average team's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub power: i32,
    pub army: i32,
    pub cities: i32,
    /// The three together, rounded down.
    pub average: i32,
    /// What the team's conquests count, in percent of their usual points.
    pub weight: i32,
}

/// The living empires of `team` and of the teams it has met.
pub fn known(state: &GameState, team: TeamId) -> Vec<Standing> {
    let Some(d) = &state.diplomacy else {
        return Vec::new();
    };
    state
        .players
        .iter()
        .filter(|p| p.alive && d.knows(team, p.team))
        .map(|p| Standing {
            player: p.id,
            team: p.team,
            power: crate::scoring::power(state, p.id),
            army: crate::scoring::army_strength(state, p.id),
            cities: legal_cities(state, p.id),
        })
        .collect()
}

pub(crate) fn legal_cities(state: &GameState, p: PlayerId) -> i32 {
    let owned = |c: &&crate::state::City| crate::limited_wars::legal_owner(state, c) == p;
    i32::try_from(state.cities.values().filter(owned).count()).unwrap_or(i32::MAX)
}

/// `rows` once each city has moved from its owner to the next, or is gone. An empire that loses its
/// last city is out of the game.
pub fn after(
    rows: &[Standing],
    moves: impl IntoIterator<Item = (PlayerId, Option<PlayerId>)>,
) -> Vec<Standing> {
    let mut rows = rows.to_vec();
    let mut losers = BTreeSet::new();
    for (from, to) in moves {
        for r in &mut rows {
            r.cities += i32::from(Some(r.player) == to) - i32::from(r.player == from);
        }
        losers.insert(from);
    }
    rows.retain(|r| r.cities > 0 || !losers.contains(&r.player));
    rows
}

/// Where `team` stands among `rows`.
pub fn position(rows: &[Standing], team: TeamId) -> Position {
    let teams: BTreeSet<TeamId> = rows.iter().map(|r| r.team).collect();
    let percent = |measure: fn(&Standing) -> i32| -> i64 {
        let sum = |rows: &mut dyn Iterator<Item = &Standing>| -> i64 {
            rows.map(|r| i64::from(measure(r).max(0))).sum()
        };
        let all = sum(&mut rows.iter());
        let own = sum(&mut rows.iter().filter(|r| r.team == team));
        if all == 0 {
            100
        } else {
            100 * teams.len() as i64 * own / all
        }
    };
    let [power, army, cities] = [
        percent(|r| r.power),
        percent(|r| r.army),
        percent(|r| r.cities),
    ];
    let average = (power + army + cities) / 3;
    let weight = 100 + (average - 100).max(0) - BEHIND * (100 - average).max(0);
    let small = |n: i64| i32::try_from(n).unwrap_or(i32::MAX);
    Position {
        power: small(power),
        army: small(army),
        cities: small(cities),
        average: small(average),
        weight: small(weight.clamp(LEAST_WEIGHT.into(), MOST_WEIGHT.into())),
    }
}

/// `points` as they count at `weight` percent.
pub fn weighed(points: i32, weight: i32) -> i32 {
    points.saturating_mul(weight) / 100
}

/// Hundredths of a conquest point as a player reads them: "12", "5.6", "0.25".
pub fn points_text(points: i32) -> String {
    let (whole, part) = (points / 100, (points % 100).abs());
    match part {
        0 => whole.to_string(),
        p if p % 10 == 0 => format!("{whole}.{}", p / 10),
        p => format!("{whole}.{p:02}"),
    }
}

/// What terms would bring one side (`limited_wars::LimitedWarsView::forecast`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forecast {
    pub team: TeamId,
    /// The usual points of the cities it gets, and of what it is paid.
    pub cities: i32,
    pub payment: i32,
    pub position: Position,
    /// The points it gets: the two together at `position.weight`.
    pub points: i32,
    /// Its remembered points before and after, when the terms take effect.
    pub before: i32,
    pub after: i32,
    /// Worked out from the empires the viewer knows: the other side may know more.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub estimate: bool,
    /// The cities counted in `cities`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gained: Vec<CityId>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(player: u8, team: u8, power: i32, army: i32, cities: i32) -> Standing {
        Standing {
            player: PlayerId(player),
            team: TeamId(team),
            power,
            army,
            cities,
        }
    }

    fn table(cities: [i32; 4]) -> Vec<Standing> {
        let rows = cities.into_iter().enumerate();
        rows.map(|(i, n)| row(i as u8, i as u8, 50, 80, n))
            .collect()
    }

    #[test]
    fn the_reviewers_three_examples() {
        let rows = table([10, 4, 4, 2]);
        let p = |n| PlayerId(n);
        // The leader takes one city: 11 of 20.
        let led = position(&after(&rows, [(p(1), Some(p(0)))]), TeamId(0));
        assert_eq!((led.cities, led.average, led.weight), (220, 140, 140));
        assert_eq!(weighed(400, led.weight), 560);
        // The last returns everything for 100 Gold.
        let last = position(&rows, TeamId(3));
        assert_eq!((last.cities, last.average, last.weight), (40, 80, 60));
        assert_eq!(weighed(100, last.weight), 60);
        // Or it keeps three and is paid for the fourth: five of twenty.
        let three = [(p(1), Some(p(3))), (p(1), Some(p(3))), (p(1), Some(p(3)))];
        let risen = position(&after(&rows, three), TeamId(3));
        assert_eq!((risen.average, risen.weight), (100, 100));
        assert_eq!(weighed(3 * 400 + 100, risen.weight), 1300);
    }

    /// The app checks the same cases (`app/src/position.ts`).
    #[test]
    fn the_app_weighs_the_same() {
        #[derive(Deserialize)]
        struct Move {
            from: PlayerId,
            to: Option<PlayerId>,
        }
        #[derive(Deserialize)]
        struct Case {
            name: String,
            rows: Vec<Standing>,
            moves: Vec<Move>,
            team: TeamId,
            points: i32,
            weight: i32,
            counts: i32,
        }
        let cases = include_str!("../tests/fixtures/position-cases.json");
        let cases: Vec<Case> = serde_json::from_str(cases).unwrap();
        for c in cases {
            let rows = after(&c.rows, c.moves.iter().map(|m| (m.from, m.to)));
            let p = position(&rows, c.team);
            let got = (p.weight, weighed(c.points, p.weight));
            assert_eq!(got, (c.weight, c.counts), "{}", c.name);
        }
    }

    #[test]
    fn a_little_ahead_or_behind_changes_little_and_both_ends_are_held() {
        let at = |average: i32| {
            let rows = [
                row(0, 0, average, average, average),
                row(1, 1, 200 - average, 200 - average, 200 - average),
            ];
            position(&rows, TeamId(0)).weight
        };
        for (average, weight) in [
            (98, 96),
            (100, 100),
            (102, 102),
            (62, 25),
            (10, 25),
            (190, 150),
        ] {
            assert_eq!(at(average), weight, "{average}");
        }
    }

    #[test]
    fn teams_are_compared_whole_and_empty_measures_count_as_average() {
        let pair = [
            row(0, 0, 50, 50, 1),
            row(1, 0, 50, 50, 1),
            row(2, 1, 100, 100, 2),
        ];
        assert_eq!(position(&pair, TeamId(0)).average, 100);
        let mut strong = pair;
        for r in &mut strong[..2] {
            (r.power, r.army, r.cities) = (100, 100, 2);
        }
        assert_eq!(position(&strong, TeamId(0)).power, 133);
        let none = [row(0, 0, 0, 0, 1), row(1, 1, 0, 0, 1)];
        assert_eq!(position(&none, TeamId(0)).weight, 100);
        assert_eq!(position(&[row(0, 0, 9, 9, 9)], TeamId(0)).weight, 100);
    }

    #[test]
    fn an_empire_without_a_city_leaves_the_comparison() {
        let rows = table([3, 1, 3, 3]);
        let left = after(&rows, [(PlayerId(1), None)]);
        assert_eq!(left.len(), 3);
        assert_eq!(position(&left, TeamId(0)).weight, 100);
    }
}
