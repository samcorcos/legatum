//! What each fall of Constantinople gave the empire that caused it (#4123): how many cities the
//! captor and its team held before, on the turn and 20 turns later, whether it took the capital
//! before the towns, and who holds the towns' sites 20 turns later.
use legatum_core::{CityId, Event, GameState, Hex, PlayerId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Turns after the fall that the second look is taken.
pub const LATER: u32 = 20;
/// A city this close to a lost town's site holds the site.
const SITE: i32 = 2;

/// Cities of the captor and of its whole team.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cities {
    pub captor: u32,
    pub team: u32,
}

/// Who holds the sites of the towns that fell with the capital.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sites {
    pub captor_team: u32,
    pub others: u32,
    pub empty: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapitalFallRecord {
    pub turn: u32,
    pub player: u8,
    pub captor: u8,
    /// Towns that went with the capital: destroyed since rules 199, handed over before.
    pub towns: u32,
    /// Cities Byzantium founded that the captor's team already held. 0 is a capital-first attack.
    pub taken_first: u32,
    pub before: Cities,
    pub after: Cities,
    /// Both absent when the game ended sooner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub later: Option<Cities>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sites: Option<Sites>,
}

/// A city as it stood when the last turn ended.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Known {
    owner: PlayerId,
    founder: PlayerId,
    pos: Hex,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observer {
    known: BTreeMap<CityId, Known>,
    falls: Vec<(CapitalFallRecord, Vec<Hex>)>,
}

fn count(state: &GameState, captor: PlayerId, owners: impl Iterator<Item = PlayerId>) -> Cities {
    let mut n = Cities::default();
    for owner in owners.filter(|o| !o.is_barbarian()) {
        n.captor += u32::from(owner == captor);
        n.team += u32::from(state.same_team(owner, captor));
    }
    n
}

impl Observer {
    pub fn observe_initial(&mut self, state: &GameState) {
        self.known = state
            .cities
            .values()
            .map(|c| {
                let known = Known {
                    owner: c.owner,
                    founder: c.founder,
                    pos: c.pos,
                };
                (c.id, known)
            })
            .collect();
    }

    /// `state` is the game after `turn` resolved with `events`.
    pub fn observe(&mut self, turn: u32, state: &GameState, events: &[Event]) {
        let now = |captor| count(state, captor, state.cities.values().map(|c| c.owner));
        for e in events {
            let Event::CapitalFell {
                player,
                captor,
                cities,
                ..
            } = e
            else {
                continue;
            };
            let taken_first = self
                .known
                .values()
                .filter(|c| c.founder == *player && state.same_team(c.owner, *captor))
                .count() as u32;
            let sites = cities
                .iter()
                .filter_map(|id| self.known.get(id).map(|c| c.pos))
                .collect();
            let record = CapitalFallRecord {
                turn,
                player: player.0,
                captor: captor.0,
                towns: cities.len() as u32,
                taken_first,
                before: count(state, *captor, self.known.values().map(|c| c.owner)),
                after: now(*captor),
                later: None,
                sites: None,
            };
            self.falls.push((record, sites));
        }
        for (fall, sites) in &mut self.falls {
            if turn != fall.turn + LATER {
                continue;
            }
            let captor = PlayerId(fall.captor);
            fall.later = Some(now(captor));
            let mut held = Sites::default();
            for &site in sites.iter() {
                let nearest = state
                    .cities
                    .values()
                    .filter(|c| c.pos.distance(site) <= SITE)
                    .min_by_key(|c| (c.pos.distance(site), c.id));
                match nearest {
                    Some(c) if state.same_team(c.owner, captor) => held.captor_team += 1,
                    Some(_) => held.others += 1,
                    None => held.empty += 1,
                }
            }
            fall.sites = Some(held);
        }
        self.observe_initial(state);
    }

    pub fn finish(&self) -> Vec<CapitalFallRecord> {
        self.falls.iter().map(|(f, _)| f.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fall_records_what_the_captor_holds_then_and_twenty_turns_later() {
        let mut state = legatum_core::new_game(&legatum_core::GameSetup::all_ai(2));
        let (byz, captor) = (PlayerId(0), PlayerId(1));
        let base = state.cities.values().next().unwrap().clone();
        let mut add = |id: u32, owner, q| {
            let mut c = base.clone();
            (c.id, c.owner, c.founder, c.pos) = (CityId(id), owner, byz, Hex::new(q, 5));
            state.cities.insert(c.id, c);
        };
        add(901, byz, 5);
        add(902, byz, 15);
        add(903, captor, 25);
        let mut o = Observer::default();
        o.observe_initial(&state);
        let before = count(&state, captor, state.cities.values().map(|c| c.owner));
        state.cities.get_mut(&CityId(901)).unwrap().owner = captor;
        let town = state.cities.remove(&CityId(902)).unwrap();
        let fell = Event::CapitalFell {
            player: byz,
            captor,
            capital: CityId(901),
            cities: vec![CityId(902)],
        };
        o.observe(50, &state, &[fell]);
        state.cities.insert(CityId(904), {
            let mut c = town;
            (c.id, c.owner, c.founder) = (CityId(904), captor, captor);
            c
        });
        o.observe(50 + LATER, &state, &[]);
        let r = &o.finish()[0];
        assert_eq!((r.towns, r.taken_first), (1, 1));
        assert_eq!(r.before, before);
        assert_eq!(r.after.captor, before.captor + 1);
        assert_eq!(r.later.unwrap().captor, before.captor + 2);
        assert_eq!(r.sites.unwrap().captor_team, 1);
    }
}
