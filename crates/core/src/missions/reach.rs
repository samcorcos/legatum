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

/// The best approach to a city as the search finds it, cheap to copy.
#[derive(Clone, Copy, Debug)]
pub(super) struct Path {
    /// Moves, then steps on water.
    pub cost: (u32, u32),
    /// The empires whose land it crosses, a bit for each seat.
    crossed: u64,
}

type Ways = BTreeMap<CityId, Path>;
/// The least moves and steps on water to a tile, and whose land that way crosses.
type Best = ((u32, u32), u64);

/// The approaches of one empire's army on one state. Each rival team is searched for once, when it
/// is first asked for, and every mission and city that could host one shares the answer. What a
/// mission would name or ask for is the same in every city, so that is worked out once too.
pub struct Reach<'a> {
    pub(super) state: &'a GameState,
    pub(super) p: PlayerId,
    teams: RefCell<BTreeMap<TeamId, Ways>>,
    pub(super) names: RefCell<BTreeMap<&'static str, Result<Vec<Target>, String>>>,
    pub(super) quotes: RefCell<BTreeMap<&'static str, Result<demand::Quote, String>>>,
}

impl<'a> Reach<'a> {
    pub fn new(state: &'a GameState, p: PlayerId) -> Self {
        Self {
            state,
            p,
            teams: RefCell::default(),
            names: RefCell::default(),
            quotes: RefCell::default(),
        }
    }

    /// The way to `c`, a city this empire would take from `of`.
    pub(super) fn path(&self, c: &City, of: PlayerId) -> Option<Path> {
        let team = self.state.team_of(of);
        let mut teams = self.teams.borrow_mut();
        let ways = teams.entry(team).or_insert_with(|| self.search(team));
        ways.get(&c.id).copied()
    }

    /// `path` as a player sees it.
    pub(super) fn way(&self, c: &City, of: PlayerId) -> Option<Way> {
        self.path(c, of).map(|path| Way {
            cost: path.cost.0,
            water: path.cost.1,
            through: (self.state.players.iter())
                .map(|q| q.id)
                .filter(|q| path.crossed & seat(*q) != 0)
                .collect(),
        })
    }

    /// Whose land the army may cross today, besides the land of the team it would fight. Only what
    /// the empire can know counts: a Yam Relay Station opens the land of its holder to everyone,
    /// but its builder's name is hidden until the two have met (`view::unmet`).
    fn open_lands(&self) -> BTreeSet<PlayerId> {
        let (state, p) = (self.state, self.p);
        let team = state.team_of(p);
        let known = |q: PlayerId| {
            (state.diplomacy.as_ref()).is_none_or(|d| d.knows(team, state.team_of(q)))
        };
        let stations: BTreeSet<PlayerId> = (state.players.iter())
            .filter(|q| q.hall_city.is_some())
            .filter_map(|q| Some((q.id, goals::hall_holder(state, q.id)?)))
            .filter(|(of, holder)| known(*holder) && known(*of))
            .map(|(_, holder)| holder)
            .collect();
        (state.players.iter().map(|q| q.id))
            .filter(|q| {
                state.same_team(p, *q)
                    || state.at_war(p, *q)
                    || state.allied(p, *q)
                    || state.borders_open(p, *q)
                    || stations.contains(q)
            })
            .collect()
    }

    /// The cheapest way to every known city this empire could take from `team`, at War with it alone.
    fn search(&self, team: TeamId) -> Ways {
        #[cfg(test)]
        SEARCHES.set(SEARCHES.get() + 1);
        let (state, p) = (self.state, self.p);
        let map = &state.map;
        let rules = state.setup.rule_experiments;
        let explored = &state.player(p).explored;
        let on_team = |q: PlayerId| !q.is_barbarian() && state.team_of(q) == team;
        let lands = self.open_lands();
        // By seat; nobody marches through the barbarians' land.
        let mut open = [false; 256];
        for q in state.players.iter().map(|q| q.id) {
            open[usize::from(q.0)] = on_team(q) || lands.contains(&q);
        }
        let open = |o: Option<PlayerId>| o.is_none_or(|o| open[usize::from(o.0)]);
        // The bit of an empire whose land counts as crossed: neither side's own.
        let crossed = |i: usize| {
            let owner = map.tiles[i].owner;
            owner
                .filter(|o| !o.is_barbarian() && !state.same_team(*o, p) && !on_team(*o))
                .map_or(0, seat)
        };
        let mut goals = BTreeSet::new();
        // Another empire's city stops an army, unless it is an ally's.
        let mut stops: BTreeMap<usize, CityId> = BTreeMap::new();
        let mut gates = BTreeSet::new();
        for c in state.cities.values() {
            let Some(i) = map.index(c.pos).filter(|i| explored.get(*i)) else {
                continue;
            };
            if state.same_team(c.owner, p) {
                continue;
            }
            if state.allied(p, c.owner) {
                gates.insert(i);
                continue;
            }
            stops.insert(i, c.id);
            let attack = on_team(c.owner) || state.at_war(p, c.owner);
            if attack && on_team(targets::against(state, p, c)) {
                goals.insert(i);
            }
        }
        let mut out = Ways::new();
        // Least cost first, then the fewest steps on water, then the lowest tile.
        let mut best: Vec<Best> = vec![((u32::MAX, 0), 0); map.len()];
        let mut next = BinaryHeap::new();
        let homes = crate::limited_wars::owned_cities(state, p);
        for i in homes
            .filter(|c| !state.overseas(c.pos))
            .filter_map(|c| map.index(c.pos))
        {
            best[i] = ((0, 0), 0);
            next.push(Reverse(((0, 0), i)));
        }
        let faction = state.player(p).faction;
        let light = data::ignores_rough_terrain_rules(rules.faction_rules_off, faction, INFANTRY);
        let moves =
            data::unit_stats_made_by_rules(rules.faction_rules_off, faction, faction, INFANTRY)
                .moves;
        let water = |i: usize| rules.embarked_on(map.tiles[i].terrain);
        // The step from `i` to the tile beside it in direction `dir`, if the army may make it.
        let step = |i: usize, (dir, h): (usize, Hex)| {
            let j = map.index(h).filter(|j| explored.get(*j))?;
            let base = state.tile_move_cost_at_for(p, j)?;
            if !open(map.tiles[j].owner) && !stops.contains_key(&j) {
                return None;
            }
            let cost = if water(i) || water(j) {
                1
            } else {
                let river = i32::from(map.has_unbridged_river_dir(i, j, dir));
                crate::state::over_ground(base, light, map.tiles[j].terrain)
                    + river * crate::rivers::RIVER_CROSSING_MOVE_COST
            };
            Some((j, cost))
        };
        let around = |i: usize| map.hex_at(i).neighbors().into_iter().enumerate();
        while !goals.is_empty()
            && let Some(Reverse((at, i))) = next.pop()
        {
            if at > best[i].0 {
                continue;
            }
            let land = best[i].1;
            if let Some(city) = stops.get(&i) {
                if goals.remove(&i) {
                    // A city's own tile is the end of the way, not land it crosses.
                    out.insert(
                        *city,
                        Path {
                            cost: at,
                            crossed: land,
                        },
                    );
                }
                continue;
            }
            let land = land | crossed(i);
            let mut reach = |best: &mut [Best], j: usize, cost: i32, wet: u32, land: u64| {
                let to = (at.0 + cost.unsigned_abs(), at.1 + wet);
                if to < best[j].0 {
                    best[j] = (to, land);
                    next.push(Reverse((to, j)));
                }
            };
            // Every step costs at least 1, so none betters a way this short (a gate is only passed through).
            let least = (at.0 + 1, at.1);
            for (dir, h) in around(i) {
                if map
                    .index(h)
                    .is_some_and(|j| best[j].0 <= least && !gates.contains(&j))
                {
                    continue;
                }
                let Some((j, cost)) = step(i, (dir, h)) else {
                    continue;
                };
                if !gates.contains(&j) {
                    reach(&mut best, j, cost, u32::from(water(j)), land);
                    continue;
                }
                // Nobody stops in an ally's city: the army crosses it in one move, which it must
                // be able to pay for, and never straight into an attack (`path::hop`).
                let most =
                    moves + map.turn_start_bonus(map.hex_at(i), &rules, state.knows_railways(p));
                for (k, beyond) in around(j).filter_map(|side| step(j, side)) {
                    if k != i
                        && !gates.contains(&k)
                        && !stops.contains_key(&k)
                        && cost + beyond <= most
                    {
                        let wet = u32::from(water(j)) + u32::from(water(k));
                        reach(&mut best, k, cost + beyond, wet, land | crossed(j));
                    }
                }
            }
        }
        out
    }
}

/// The unit whose march is measured.
const INFANTRY: UnitKind = UnitKind::Spearman;

fn seat(p: PlayerId) -> u64 {
    1u64.checked_shl(p.0.into()).unwrap_or(0)
}
