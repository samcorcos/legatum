//! Which rival cities an empire's army can get to, and how hard each is to reach.
//!
//! A mission never names a city its army has no way to. The route is that of ordinary infantry,
//! from any free city of the empire at home, over what it has explored: real movement costs, water
//! its units can cross now, and land no closed border shuts. War opens the land of the team it is
//! fought against and no other, so each rival team has a search of its own. Units in the way and
//! danger are not looked at: this says there is an approach, not that it is safe.

use super::*;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The best approach to a city.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Way {
    /// Moves it costs, all told.
    pub cost: u32,
    /// Steps of it on water: 0 is a way by land.
    #[serde(default, skip_serializing_if = "is_none")]
    pub water: u32,
    /// The other empires whose land it crosses, by a treaty or a War there is now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub through: Vec<PlayerId>,
}

fn is_none(n: &u32) -> bool {
    *n == 0
}

#[cfg(test)]
thread_local! {
    static SEARCHES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many searches this thread has run.
#[cfg(test)]
pub(super) fn searches() -> usize {
    SEARCHES.get()
}

type Ways = BTreeMap<CityId, Way>;

/// The approaches of one empire's army on one state. Each rival team is searched for once, when it
/// is first asked for, and every mission and city that could host one shares the answer.
pub struct Reach<'a> {
    pub(super) state: &'a GameState,
    pub(super) p: PlayerId,
    teams: RefCell<BTreeMap<TeamId, Ways>>,
}

impl<'a> Reach<'a> {
    pub fn new(state: &'a GameState, p: PlayerId) -> Self {
        Self {
            state,
            p,
            teams: RefCell::default(),
        }
    }

    /// The way to `c`, a city this empire would take from `of`.
    pub(super) fn way(&self, c: &City, of: PlayerId) -> Option<Way> {
        let team = self.state.team_of(of);
        let mut teams = self.teams.borrow_mut();
        let ways = teams.entry(team).or_insert_with(|| self.search(team));
        ways.get(&c.id).cloned()
    }

    /// The cheapest way to every known city held by or taken from `team`, at War with it alone.
    fn search(&self, team: TeamId) -> Ways {
        #[cfg(test)]
        SEARCHES.set(SEARCHES.get() + 1);
        let (state, p) = (self.state, self.p);
        let map = &state.map;
        let explored = &state.player(p).explored;
        let on_team = |q: PlayerId| !q.is_barbarian() && state.team_of(q) == team;
        // The kind of unit makes no difference to passage.
        let open = |o| state.passage_allowed(p, UnitKind::Spearman, o) || o.is_some_and(on_team);
        let mut goals = BTreeSet::new();
        // Another empire's city stops an army. One of a friend's lets it through.
        let mut stops: BTreeMap<usize, (CityId, bool)> = BTreeMap::new();
        for c in state.cities.values() {
            let friend = state.same_team(c.owner, p) || state.allied(p, c.owner);
            if let Some(i) = map.index(c.pos).filter(|i| explored.get(*i) && !friend) {
                let attack = on_team(c.owner) || state.at_war(p, c.owner);
                stops.insert(i, (c.id, attack));
                if attack {
                    goals.insert(i);
                }
            }
        }
        let mut out = Ways::new();
        // Least cost first, then the fewest steps on water, then the lowest tile.
        let mut best = vec![(u32::MAX, 0); map.len()];
        let mut before = vec![usize::MAX; map.len()];
        let mut next = BinaryHeap::new();
        let homes = crate::limited_wars::owned_cities(state, p);
        for i in homes
            .filter(|c| !state.overseas(c.pos))
            .filter_map(|c| map.index(c.pos))
        {
            best[i] = (0, 0);
            next.push(Reverse(((0, 0), i)));
        }
        let water = |i: usize| {
            state
                .setup
                .rule_experiments
                .embarked_on(map.tiles[i].terrain)
        };
        while let Some(Reverse((at, i))) = next.pop() {
            if at > best[i] {
                continue;
            }
            if let Some((city, attack)) = stops.get(&i) {
                if *attack {
                    let mut through = BTreeSet::new();
                    let mut j = before[i];
                    while j != usize::MAX {
                        let owner = map.tiles[j].owner.filter(|o| {
                            !o.is_barbarian() && !state.same_team(*o, p) && !on_team(*o)
                        });
                        through.extend(owner);
                        j = before[j];
                    }
                    let through = through.into_iter().collect();
                    out.insert(
                        *city,
                        Way {
                            cost: at.0,
                            water: at.1,
                            through,
                        },
                    );
                    goals.remove(&i);
                    if goals.is_empty() {
                        break;
                    }
                }
                continue;
            }
            for (dir, h) in map.hex_at(i).neighbors().into_iter().enumerate() {
                let Some(j) = map.index(h).filter(|j| explored.get(*j)) else {
                    continue;
                };
                let Some(tile) = state.tile_move_cost_at_for(p, j) else {
                    continue;
                };
                if !stops.contains_key(&j) && !open(map.tiles[j].owner) {
                    continue;
                }
                let step = if water(i) || water(j) {
                    1
                } else {
                    let river = i32::from(map.has_unbridged_river_dir(i, j, dir));
                    tile + river * crate::rivers::RIVER_CROSSING_MOVE_COST
                };
                let to = (at.0 + step.unsigned_abs(), at.1 + u32::from(water(j)));
                if to < best[j] {
                    best[j] = to;
                    before[j] = i;
                    next.push(Reverse((to, j)));
                }
            }
        }
        out
    }
}
