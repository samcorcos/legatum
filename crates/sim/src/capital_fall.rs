//! What each fall of Constantinople gave the empire that caused it (#4123): how many cities the
//! captor and its team held before, on the turn and 20 turns later, whether it took the capital
//! before the towns, and who holds the towns' sites 20, 40 and 60 turns later.
use legatum_core::{CityId, Event, Faction, GameState, Hex, PlayerId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Turns after the fall that each look is taken. The captor's cities are counted at the first.
pub const LOOKS: [u32; 3] = [20, 40, 60];
/// A city this close to a lost town's site holds the site.
const SITE: i32 = 2;

/// Cities of the captor and of its whole team.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cities {
    pub captor: u32,
    pub team: u32,
}

/// The sites of the towns that went with the capital, `turns` after it fell. The first three add
/// up to all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sites {
    pub turns: u32,
    pub captor_team: u32,
    pub others: u32,
    pub empty: u32,
    /// Of the empty ones, those a barbarian camp still stands on.
    pub camps: u32,
    /// Who holds each site that is not empty.
    pub holders: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapitalFallRecord {
    pub turn: u32,
    pub player: u8,
    pub captor: u8,
    /// Towns that went with the capital: destroyed since rules 199, handed over before.
    pub towns: u32,
    /// Cities Byzantium had held (bought ones too) that the captor's team already held. 0 is a
    /// capital-first attack.
    pub taken_first: u32,
    pub before: Cities,
    pub after: Cities,
    /// At the first of `LOOKS`. Absent when the game ended sooner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub later: Option<Cities>,
    /// One row for each of `LOOKS` the game reached.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<Sites>,
}

/// A city as it stood when the last turn ended.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Known {
    owner: PlayerId,
    byzantine_capital: bool,
    pos: Hex,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observer {
    known: BTreeMap<CityId, Known>,
    /// Every empire that has ever held each city.
    held: BTreeSet<(CityId, PlayerId)>,
    falls: Vec<(CapitalFallRecord, Vec<Hex>)>,
    /// Byzantine capitals taken and returned the same turn (Limited wars, #4114).
    pub returns: u32,
}

fn count(state: &GameState, captor: PlayerId, owners: impl Iterator<Item = PlayerId>) -> Cities {
    let mut n = Cities::default();
    for owner in owners.filter(|o| !o.is_barbarian()) {
        n.captor += u32::from(owner == captor);
        n.team += u32::from(state.same_team(owner, captor));
    }
    n
}

fn look(state: &GameState, turns: u32, captor: PlayerId, sites: &[Hex]) -> Sites {
    let mut held = Sites {
        turns,
        ..Sites::default()
    };
    for &site in sites {
        let nearest = state
            .cities
            .values()
            .filter(|c| c.pos.distance(site) <= SITE)
            .min_by_key(|c| (c.pos.distance(site), c.id));
        let Some(c) = nearest else {
            held.empty += 1;
            let camp = |b: &legatum_core::barbarians::BarbarianState| {
                b.camps.iter().any(|c| c.pos == site)
            };
            held.camps += u32::from(state.barbarians.as_ref().is_some_and(camp));
            continue;
        };
        if state.same_team(c.owner, captor) {
            held.captor_team += 1;
        } else {
            held.others += 1;
        }
        held.holders.push(c.owner.0);
    }
    held
}

impl Observer {
    pub fn observe_initial(&mut self, state: &GameState) {
        self.known = state
            .cities
            .values()
            .map(|c| {
                let known = Known {
                    owner: c.owner,
                    byzantine_capital: c.is_capital
                        && !c.owner.is_barbarian()
                        && state.player(c.owner).faction == Faction::Byzantium,
                    pos: c.pos,
                };
                (c.id, known)
            })
            .collect();
        self.held
            .extend(self.known.iter().map(|(id, c)| (*id, c.owner)));
    }

    /// `state` is the game after `turn` resolved with `events`.
    pub fn observe(&mut self, turn: u32, state: &GameState, events: &[Event]) {
        let now = |captor| count(state, captor, state.cities.values().map(|c| c.owner));
        for e in events {
            if let Event::CityLiberated { city, to, .. } = e
                && let Some(c) = self.known.get(city)
                && c.byzantine_capital
                && c.owner == *to
            {
                self.returns += 1;
            }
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
                .iter()
                .filter(|(id, c)| {
                    state.same_team(c.owner, *captor) && self.held.contains(&(**id, *player))
                })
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
                sites: Vec::new(),
            };
            self.falls.push((record, sites));
        }
        for (fall, sites) in &mut self.falls {
            let turns = turn - fall.turn;
            if !LOOKS.contains(&turns) {
                continue;
            }
            let captor = PlayerId(fall.captor);
            if turns == LOOKS[0] {
                fall.later = Some(now(captor));
            }
            fall.sites.push(look(state, turns, captor, sites));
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
    fn a_fall_records_what_the_captor_holds_and_who_resettles_the_sites() {
        let mut state = legatum_core::new_game(&legatum_core::GameSetup::all_ai(2));
        let (byz, captor) = (PlayerId(0), PlayerId(1));
        state.player_mut(byz).faction = Faction::Byzantium;
        let base = state.cities.values().next().unwrap().clone();
        let mut add = |id: u32, owner, q| {
            let mut c = base.clone();
            (c.id, c.owner, c.founder, c.pos) = (CityId(id), owner, byz, Hex::new(q, 5));
            c.is_capital = id == 901;
            state.cities.insert(c.id, c);
        };
        add(901, byz, 5);
        add(902, byz, 15);
        add(903, byz, 25);
        let mut o = Observer::default();
        o.observe_initial(&state);
        // The captor takes a town first.
        state.cities.get_mut(&CityId(903)).unwrap().owner = captor;
        o.observe(48, &state, &[]);
        // Then the capital, which goes home the same turn: no fall.
        let home = Event::CityLiberated {
            city: CityId(901),
            from: captor,
            to: byz,
            at: Hex::new(5, 5),
        };
        o.observe(49, &state, &[home]);
        assert_eq!((o.returns, o.finish().len()), (1, 0));
        let before = count(&state, captor, state.cities.values().map(|c| c.owner));
        state.cities.get_mut(&CityId(901)).unwrap().owner = captor;
        let town = state.cities.remove(&CityId(902)).unwrap();
        let fell = Event::CapitalFell {
            player: byz,
            captor,
            capital: CityId(901),
            cities: vec![CityId(902)],
            camps: true,
        };
        o.observe(50, &state, &[fell]);
        o.observe(70, &state, &[]);
        state.cities.insert(CityId(904), {
            let mut c = town;
            (c.id, c.owner, c.founder) = (CityId(904), captor, captor);
            c
        });
        o.observe(90, &state, &[]);
        state.cities.get_mut(&CityId(904)).unwrap().owner = byz;
        o.observe(110, &state, &[]);
        let r = &o.finish()[0];
        assert_eq!((r.towns, r.taken_first), (1, 1));
        assert_eq!(r.before, before);
        assert_eq!(r.after.captor, before.captor + 1);
        assert_eq!(r.later.unwrap().captor, before.captor + 1);
        let seen: Vec<_> = r
            .sites
            .iter()
            .map(|s| (s.turns, s.empty, s.captor_team, s.others, s.holders.clone()))
            .collect();
        assert_eq!(
            seen,
            [
                (20, 1, 0, 0, vec![]),
                (40, 0, 1, 0, vec![captor.0]),
                (60, 0, 0, 1, vec![byz.0]),
            ]
        );
    }
}
