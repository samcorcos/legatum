//! The game's record: one integer sample per empire per resolved turn plus a short chronicle of
//! landmark events. It feeds the post-game report, and during play the charts on the Rivals table
//! (`PlayerView::history`, `GameHistory::during_play`). Deterministic and integer-only; written by `record` at the end of
//! `rules::resolve_turn`.

use crate::events::Event;
use crate::scoring;
use crate::state::GameState;
use crate::types::*;
use crate::wonders::Wonder;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The game's public record, one entry per empire per resolved turn plus landmark events and
/// compact map-replay deltas.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameHistory {
    /// The turn the first entry of every series describes (1 for a game recorded from its start;
    /// later for an imported partial record). Entry i of a series is the state after
    /// turn `first_turn + i` resolved.
    pub first_turn: u32,
    /// One record per player, indexed by player id (barbarians excluded).
    pub empires: Vec<EmpireHistory>,
    /// Landmark events in the order they happened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chronicle: Vec<Chronicle>,
    /// Per-turn tile ownership deltas, parallel to `EmpireHistory` (index `i` = turn
    /// `first_turn + i`). Each entry is `(tile_index, new_owner)` for tiles whose owner changed
    /// during that turn (`None` when a tile becomes unowned). Empty for games recorded before
    /// map replay existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owner_deltas: Vec<Vec<(u16, Option<PlayerId>)>>,
    /// City foundings, captures/transfers, and razes with tile indices and original-capital flags,
    /// in turn order, for the post-game map replay. Empty for games recorded before map replay
    /// existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub city_events: Vec<CityHistoryEvent>,
}

/// One city's lifecycle change on the map, for the post-game map replay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum CityHistoryEvent {
    Founded {
        turn: u32,
        tile: u16,
        owner: PlayerId,
        name: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        capital: bool,
    },
    Transferred {
        turn: u32,
        tile: u16,
        owner: PlayerId,
    },
    Removed {
        turn: u32,
        tile: u16,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmpireHistory {
    /// `scoring::vp_total`.
    pub vp: Vec<u32>,
    pub cities: Vec<u32>,
    /// Sum of city populations.
    pub population: Vec<i32>,
    /// Science produced this turn (`Player::science_history`, last entry).
    pub science: Vec<i32>,
    /// Treasury after the turn.
    pub gold: Vec<i32>,
    /// `scoring::army_strength`.
    pub army: Vec<i32>,
    pub techs: Vec<u32>,
    /// 1-based era (`eras::age_of`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub era: Vec<u8>,
    /// Production the empire's cities made this turn (cities in resistance make none).
    /// Empty for a game recorded before this series existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub production: Vec<i32>,
    /// Map tiles the empire owns after the turn. Empty for a game recorded before this series
    /// existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub territory: Vec<u32>,
    /// `scoring::score_total`, in a `score_victory` game (Blitz) only. Empty in any other game and
    /// in a record begun before this series existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub score: Vec<u32>,
}

/// One landmark event. Internally tagged by "kind"; every variant has the `turn` it happened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Chronicle {
    Founded {
        turn: u32,
        player: PlayerId,
        city: String,
    },
    Captured {
        turn: u32,
        by: PlayerId,
        from: PlayerId,
        city: String,
    },
    /// `by` got its city back from `from`; `freed_by`: the friend whose army took it back.
    Liberated {
        turn: u32,
        by: PlayerId,
        from: PlayerId,
        city: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        freed_by: Option<PlayerId>,
    },
    Razed {
        turn: u32,
        by: PlayerId,
        from: PlayerId,
        city: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        ordered: bool,
        /// Blown up by bombardment (rules 141): not a capture.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        bombed: bool,
    },
    War {
        turn: u32,
        a: TeamId,
        b: TeamId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<TeamId>,
    },
    Peace {
        turn: u32,
        a: TeamId,
        b: TeamId,
    },
    Era {
        turn: u32,
        player: PlayerId,
        era: u8,
        first: bool,
    },
    GreatWork {
        turn: u32,
        player: PlayerId,
        building: BuildingKind,
        city: String,
    },
    Wonder {
        turn: u32,
        player: PlayerId,
        wonder: Wonder,
    },
    Eliminated {
        turn: u32,
        player: PlayerId,
    },
    HoldStarted {
        turn: u32,
        team: TeamId,
    },
    HoldBroken {
        turn: u32,
        team: TeamId,
    },
    Won {
        turn: u32,
        team: TeamId,
        reason: String,
    },
    Drawn {
        turn: u32,
    },
}

impl GameHistory {
    /// True before the first turn resolves.
    pub fn is_empty(&self) -> bool {
        self.empires.is_empty()
            && self.chronicle.is_empty()
            && self.owner_deltas.is_empty()
            && self.city_events.is_empty()
    }

    /// What a player may see while the game goes on: every number of each empire they know, only the
    /// VP of the others, the wars (every declaration is public), and the foundings, captures and
    /// razings of an empire they know, with no city named. The other side of a capture, when they have
    /// not met it, reads as barbarian: the known side still counts it, and nothing says who it was. The map changes and the other landmarks wait for the end of the game.
    pub fn during_play(&self, knows: impl Fn(PlayerId) -> bool) -> GameHistory {
        let empires: Vec<EmpireHistory> = self
            .empires
            .iter()
            .enumerate()
            .map(|(i, e)| match knows(PlayerId(i as u8)) {
                true => e.clone(),
                false => EmpireHistory {
                    vp: e.vp.clone(),
                    ..Default::default()
                },
            })
            .collect();
        let known = |p: PlayerId| !p.is_barbarian() && knows(p);
        let chronicle = self
            .chronicle
            .iter()
            .filter(|c| match c {
                Chronicle::Founded { player, .. } | Chronicle::Eliminated { player, .. } => {
                    known(*player)
                }
                Chronicle::Captured { by, from, .. }
                | Chronicle::Liberated { by, from, .. }
                | Chronicle::Razed { by, from, .. } => known(*by) || known(*from),
                Chronicle::War { .. } => true,
                _ => false,
            })
            .cloned()
            .map(|mut c| {
                if let Chronicle::Founded { city, .. }
                | Chronicle::Captured { city, .. }
                | Chronicle::Liberated { city, .. }
                | Chronicle::Razed { city, .. } = &mut c
                {
                    city.clear();
                }
                if let Chronicle::Liberated { freed_by, .. } = &mut c {
                    *freed_by = freed_by.filter(|p| known(*p));
                }
                if let Chronicle::Captured { by, from, .. }
                | Chronicle::Liberated { by, from, .. }
                | Chronicle::Razed { by, from, .. } = &mut c
                {
                    for side in [by, from] {
                        if !known(*side) {
                            *side = PlayerId::BARBARIAN;
                        }
                    }
                }
                c
            })
            .collect();
        GameHistory {
            first_turn: self.first_turn,
            empires,
            chronicle,
            owner_deltas: Vec::new(),
            city_events: Vec::new(),
        }
    }

    /// The number of turns recorded (the shortest series).
    pub fn turns(&self) -> usize {
        self.empires.iter().map(|e| e.vp.len()).min().unwrap_or(0)
    }
}

/// Append this turn's sample for every empire and the landmark events in `events`. `prev` is the
/// state the turn started from, `s` the state it resolved to (its `turn` is still the turn being
/// resolved), `production` the Production each empire's cities made this turn
/// (`rules::cities::process_cities_recorded`). History that no longer lines up with the turn (a
/// mismatched series length or a different empire count) restarts at this turn instead of
/// failing. A later-added series (`era`, `production`, `territory`, `score`, `owner_deltas`) that a game
/// started before it existed stays empty for the rest of that game, so every recorded series keeps
/// one entry per turn.
pub fn record(
    prev: &GameState,
    s: &mut GameState,
    events: &[Event],
    production: &BTreeMap<PlayerId, i32>,
) {
    let turn = s.turn;
    let h = &s.history;
    let expected_len = turn.saturating_sub(h.first_turn) as usize;
    let aligned = !h.empires.is_empty()
        && h.empires.len() == s.players.len()
        && h.first_turn <= turn
        && (h.owner_deltas.is_empty() || h.owner_deltas.len() == expected_len)
        && h.empires.iter().all(|e| {
            let n = e.vp.len();
            n == expected_len
                && [
                    e.cities.len(),
                    e.population.len(),
                    e.science.len(),
                    e.gold.len(),
                    e.army.len(),
                    e.techs.len(),
                ]
                .iter()
                .all(|l| *l == n)
                && [
                    e.era.len(),
                    e.production.len(),
                    e.territory.len(),
                    e.score.len(),
                ]
                .iter()
                .all(|l| *l == 0 || *l == n)
        });
    let mut history = if aligned {
        std::mem::take(&mut s.history)
    } else {
        GameHistory {
            first_turn: turn,
            empires: vec![EmpireHistory::default(); s.players.len()],
            chronicle: Vec::new(),
            owner_deltas: Vec::new(),
            city_events: Vec::new(),
        }
    };
    let mut territory = vec![0u32; s.players.len()];
    for owner in s.map.tiles.iter().filter_map(|t| t.owner) {
        if let Some(n) = territory.get_mut(owner.0 as usize) {
            *n += 1;
        }
    }
    let prior_turns = history.empires.first().map_or(0, |e| e.vp.len());
    for (i, e) in history.empires.iter_mut().enumerate() {
        let p = s.players[i].id;
        // Turns recorded before this sample; a series shorter than this was added mid-game.
        let n = e.vp.len();
        let (cities, population) = crate::limited_wars::owned_cities(s, p)
            .fold((0u32, 0i32), |(n, pop), c| (n + 1, pop + c.population));
        e.vp.push(scoring::vp_total(s, p));
        e.cities.push(cities);
        e.population.push(population);
        e.science
            .push(s.players[i].science_history.last().copied().unwrap_or(0));
        e.gold.push(s.players[i].gold);
        e.army.push(scoring::army_strength(s, p));
        e.techs
            .push(crate::eras::known_count(s.setup.rule_experiments, &s.players[i].techs) as u32);
        if e.era.len() == n {
            e.era.push(crate::eras::age_of(s, p));
        }
        if e.production.len() == n {
            e.production
                .push(production.get(&p).copied().unwrap_or(0).max(0));
        }
        if e.territory.len() == n {
            e.territory
                .push(territory.get(p.0 as usize).copied().unwrap_or(0));
        }
        if s.setup.rule_experiments.score_victory && e.score.len() == n {
            e.score.push(scoring::score_total(s, p));
        }
    }
    if history.owner_deltas.len() == prior_turns {
        record_map_deltas(
            turn,
            prior_turns == 0,
            prev,
            s,
            &mut history.owner_deltas,
            &mut history.city_events,
        );
    }
    for event in events {
        if let Some(entry) = chronicle_entry(turn, prev, s, event) {
            history.chronicle.push(entry);
        }
    }
    s.history = history;
}

fn record_map_deltas(
    turn: u32,
    baseline: bool,
    prev: &GameState,
    s: &GameState,
    owner_deltas: &mut Vec<Vec<(u16, Option<PlayerId>)>>,
    city_events: &mut Vec<CityHistoryEvent>,
) {
    let mut deltas = Vec::new();
    if baseline {
        for (i, tile) in s.map.tiles.iter().enumerate() {
            if let Some(owner) = tile.owner
                && let Ok(idx) = u16::try_from(i)
            {
                deltas.push((idx, Some(owner)));
            }
        }
    } else {
        for (i, (before, after)) in prev.map.tiles.iter().zip(s.map.tiles.iter()).enumerate() {
            if before.owner != after.owner
                && let Ok(idx) = u16::try_from(i)
            {
                deltas.push((idx, after.owner));
            }
        }
    }
    owner_deltas.push(deltas);

    let curr_by_tile: BTreeMap<u16, &crate::state::City> = s
        .cities
        .values()
        .filter_map(|c| {
            let idx = u16::try_from(s.map.index(c.pos)?).ok()?;
            Some((idx, c))
        })
        .collect();
    if baseline {
        for (&tile, c) in &curr_by_tile {
            city_events.push(CityHistoryEvent::Founded {
                turn,
                tile,
                owner: c.owner,
                name: c.name.clone(),
                capital: c.original_capital,
            });
        }
        return;
    }
    let prev_by_tile: BTreeMap<u16, (CityId, PlayerId)> = prev
        .cities
        .values()
        .filter_map(|c| {
            let idx = u16::try_from(prev.map.index(c.pos)?).ok()?;
            Some((idx, (c.id, c.owner)))
        })
        .collect();
    for &tile in prev_by_tile.keys() {
        if !curr_by_tile.contains_key(&tile) {
            city_events.push(CityHistoryEvent::Removed { turn, tile });
        }
    }
    for (&tile, c) in &curr_by_tile {
        match prev_by_tile.get(&tile) {
            None => city_events.push(CityHistoryEvent::Founded {
                turn,
                tile,
                owner: c.owner,
                name: c.name.clone(),
                capital: c.original_capital,
            }),
            Some(&(prev_id, _)) if prev_id != c.id => {
                city_events.push(CityHistoryEvent::Removed { turn, tile });
                city_events.push(CityHistoryEvent::Founded {
                    turn,
                    tile,
                    owner: c.owner,
                    name: c.name.clone(),
                    capital: c.original_capital,
                });
            }
            Some(&(_, prev_owner)) if prev_owner != c.owner => {
                city_events.push(CityHistoryEvent::Transferred {
                    turn,
                    tile,
                    owner: c.owner,
                });
            }
            _ => {}
        }
    }
}

fn chronicle_entry(turn: u32, prev: &GameState, s: &GameState, event: &Event) -> Option<Chronicle> {
    let empire = |p: PlayerId| !p.is_barbarian();
    match event {
        Event::CityFounded { owner, name, .. } if empire(*owner) => Some(Chronicle::Founded {
            turn,
            player: *owner,
            city: name.clone(),
        }),
        Event::CityLiberated {
            city, from, to, by, ..
        } => Some(Chronicle::Liberated {
            turn,
            freed_by: *by,
            by: *to,
            from: *from,
            city: s
                .cities
                .get(city)
                .or_else(|| prev.cities.get(city))?
                .name
                .clone(),
        }),
        Event::CityCaptured { city, from, to, .. } => {
            let name = s.cities.get(city).or_else(|| prev.cities.get(city))?;
            Some(Chronicle::Captured {
                turn,
                by: *to,
                from: *from,
                city: name.name.clone(),
            })
        }
        Event::CityRazed {
            city,
            from,
            by,
            ordered,
            bombed,
            ..
        } => {
            let name = prev.cities.get(city).or_else(|| s.cities.get(city))?;
            Some(Chronicle::Razed {
                turn,
                by: *by,
                from: *from,
                city: name.name.clone(),
                ordered: *ordered,
                bombed: *bombed,
            })
        }
        Event::WarDeclared { relation } | Event::WarJoined { relation, .. }
            if relation.a != TeamId::BARBARIAN =>
        {
            Some(Chronicle::War {
                turn,
                a: relation.a,
                b: relation.b,
                by: match relation.declarers.as_slice() {
                    [only] => Some(*only),
                    _ => None,
                },
            })
        }
        Event::PeaceEstablished { relation } if relation.a != TeamId::BARBARIAN => {
            Some(Chronicle::Peace {
                turn,
                a: relation.a,
                b: relation.b,
            })
        }
        Event::EraEntered { player, era, first } if empire(*player) => Some(Chronicle::Era {
            turn,
            player: *player,
            era: *era,
            first: *first,
        }),
        Event::ProductionCompleted {
            city,
            owner,
            item: ProductionItem::Building { building } | ProductionItem::Wonder { building, .. },
        } if empire(*owner) && crate::data::is_great_work(*building) => {
            let name = s.cities.get(city).or_else(|| prev.cities.get(city))?;
            Some(Chronicle::GreatWork {
                turn,
                player: *owner,
                building: *building,
                city: name.name.clone(),
            })
        }
        Event::WonderDiscovered { owner, wonder, .. } if empire(*owner) => {
            Some(Chronicle::Wonder {
                turn,
                player: *owner,
                wonder: *wonder,
            })
        }
        Event::PlayerEliminated { player, .. } if empire(*player) => Some(Chronicle::Eliminated {
            turn,
            player: *player,
        }),
        Event::VictoryHoldStarted { team, .. } => {
            Some(Chronicle::HoldStarted { turn, team: *team })
        }
        Event::VictoryHoldBroken { team, .. } => Some(Chronicle::HoldBroken { turn, team: *team }),
        Event::GameWon { team, reason } => Some(Chronicle::Won {
            turn,
            team: *team,
            reason: reason.clone(),
        }),
        Event::GameDrawn { .. } => Some(Chronicle::Drawn { turn }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::test_support::*;
    use crate::{Order, PlayerId, ViewDetail, player_view_detail, public_view, resolve_turn};
    use std::collections::BTreeMap;

    fn found_both(s: &mut GameState) -> BTreeMap<PlayerId, Vec<Order>> {
        let a = unit(s, 0, UnitKind::Settler, hex(2, 2));
        let b = unit(s, 1, UnitKind::Settler, hex(9, 7));
        BTreeMap::from([
            (PlayerId(0), vec![Order::FoundCity { unit: a }]),
            (PlayerId(1), vec![Order::FoundCity { unit: b }]),
        ])
    }

    fn play(turns: u32) -> GameState {
        let mut s = game(&[0, 1]);
        let first = found_both(&mut s);
        let (next, _) = resolve_turn(&s, &first);
        s = next;
        for _ in 1..turns {
            s = resolve_turn(&s, &BTreeMap::new()).0;
        }
        s
    }

    #[test]
    fn records_one_entry_per_empire_per_turn_and_chronicles_foundings() {
        let s = play(4);
        let h = &s.history;
        assert_eq!(h.first_turn, 1);
        assert_eq!(h.empires.len(), 2);
        for e in &h.empires {
            for len in [
                e.vp.len(),
                e.cities.len(),
                e.population.len(),
                e.science.len(),
                e.gold.len(),
                e.army.len(),
                e.techs.len(),
                e.era.len(),
                e.production.len(),
                e.territory.len(),
            ] {
                assert_eq!(len, 4);
            }
            assert_eq!(e.cities, vec![1, 1, 1, 1]);
            assert!(e.production.iter().all(|p| *p >= 1));
            assert!(e.territory.iter().all(|t| *t >= 7), "{:?}", e.territory);
            assert!(e.population.iter().all(|p| *p >= 1));
            assert!(e.era.iter().all(|era| *era == 1));
        }
        assert_eq!(h.turns(), 4);
        assert_eq!(s.turn, 5);
        for p in [PlayerId(0), PlayerId(1)] {
            let city = s.cities_of(p).next().expect("city founded").name.clone();
            assert!(
                h.chronicle.iter().any(|c| matches!(c,
                    Chronicle::Founded { turn: 1, player, city: name } if *player == p && *name == city)),
                "no Founded entry for {p:?} ({city})"
            );
        }
    }

    #[test]
    fn deterministic_and_round_trips_through_json() {
        let (a, b) = (play(3), play(3));
        assert_eq!(a.history, b.history);
        let json = serde_json::to_string(&a).unwrap();
        let back: GameState = serde_json::from_str(&json).unwrap();
        assert_eq!(back.history, a.history);
        assert_eq!(serde_json::to_string(&back).unwrap(), json);
    }

    #[test]
    fn old_saves_without_history_load_and_stay_byte_compatible() {
        let s = game(&[0, 1]);
        let json = serde_json::to_string(&s).unwrap();
        assert!(
            !json.contains("\"history\""),
            "an empty history is not serialized"
        );
        let back: GameState = serde_json::from_str(&json).unwrap();
        assert!(back.history.is_empty());
        assert_eq!(serde_json::to_string(&back).unwrap(), json);
        let played = serde_json::to_string(&play(2)).unwrap();
        assert!(played.contains("\"history\""));
    }

    #[test]
    fn view_carries_the_whole_history_only_when_finished_and_full() {
        let mut s = play(3);
        let full =
            |s: &GameState| player_view_detail(s, PlayerId(0), &public_view(s), ViewDetail::Full);
        let live = full(&s);
        let shown = live.history.expect("the charts show during play");
        assert!(shown.owner_deltas.is_empty() && shown.city_events.is_empty());
        assert!(
            live.replay_terrain.is_empty(),
            "unexplored terrain stays hidden during play"
        );
        s.finished = true;
        assert_eq!(full(&s).history.as_ref(), Some(&s.history));
        assert_eq!(full(&s).replay_terrain.len(), s.map.tiles.len());
        for finished in [false, true] {
            s.finished = finished;
            for detail in [ViewDetail::Decisions, ViewDetail::Map] {
                let v = player_view_detail(&s, PlayerId(0), &public_view(&s), detail);
                assert!(v.history.is_none());
                assert!(v.replay_terrain.is_empty());
            }
        }
    }

    #[test]
    fn during_play_an_empire_you_have_not_met_shows_only_its_vp() {
        let mut s = play(3);
        let mut d = crate::diplomacy::DiplomacyState::new(s.players.iter().map(|p| p.team));
        d.contacts = Some(Default::default());
        s.diplomacy = Some(d);
        s.history.chronicle = vec![
            Chronicle::Founded {
                turn: 1,
                player: PlayerId(0),
                city: "Mine".into(),
            },
            Chronicle::Founded {
                turn: 1,
                player: PlayerId(1),
                city: "Theirs".into(),
            },
        ];
        let seen = |s: &GameState| crate::view::player_view(s, PlayerId(0)).history.unwrap();
        let unmet = seen(&s);
        assert_eq!(unmet.empires[0], s.history.empires[0]);
        assert_eq!(
            unmet.empires[1],
            EmpireHistory {
                vp: s.history.empires[1].vp.clone(),
                ..Default::default()
            }
        );
        let founded = |player, city: &str| Chronicle::Founded {
            turn: 1,
            player: PlayerId(player),
            city: city.into(),
        };
        assert_eq!(unmet.chronicle, vec![founded(0, "")], "no city is named");

        // A city taken from or by an empire you have not met keeps the known side only.
        let fight = |by, from| Chronicle::Captured {
            turn: 2,
            by,
            from,
            city: String::new(),
        };
        let burn = |by, from| Chronicle::Razed {
            turn: 2,
            by,
            from,
            city: String::new(),
            ordered: false,
            bombed: true,
        };
        let (me, other, nobody) = (PlayerId(0), PlayerId(1), PlayerId::BARBARIAN);
        let before = std::mem::replace(
            &mut s.history.chronicle,
            vec![
                fight(me, other),
                fight(other, me),
                burn(me, other),
                burn(other, me),
                fight(other, nobody),
            ],
        );
        assert_eq!(
            seen(&s).chronicle,
            vec![
                fight(me, nobody),
                fight(nobody, me),
                burn(me, nobody),
                burn(nobody, me),
            ]
        );
        s.history.chronicle = before;

        // Someone watching the whole map sees every empire.
        let watched = crate::view::observer_view(&s).history.unwrap();
        assert_eq!(watched.empires, s.history.empires);

        let (a, b) = (s.players[0].team, s.players[1].team);
        s.diplomacy.as_mut().unwrap().meet(a, b);
        let met = seen(&s);
        assert_eq!(met.empires, s.history.empires);
        assert_eq!(met.chronicle, vec![founded(0, ""), founded(1, "")]);
    }

    /// `play`, decided on score as a Blitz game is.
    fn scored(turns: u32) -> GameState {
        let mut s = game(&[0, 1]);
        s.setup.rule_experiments.score_victory = true;
        let first = found_both(&mut s);
        s = resolve_turn(&s, &first).0;
        for _ in 1..turns {
            s = resolve_turn(&s, &BTreeMap::new()).0;
        }
        s
    }

    fn last_scores(s: &GameState) -> Vec<u32> {
        let series = s.history.empires.iter().map(|e| &e.score);
        series.map(|v| *v.last().expect("a sample")).collect()
    }

    fn totals(s: &GameState) -> Vec<u32> {
        let ids = s.players.iter().map(|p| p.id);
        ids.map(|p| scoring::score_total(s, p)).collect()
    }

    #[test]
    fn a_score_game_records_each_turns_score() {
        let mut s = scored(3);
        assert!(s.history.empires.iter().all(|e| e.score.len() == 3));
        assert_eq!(last_scores(&s), totals(&s));

        // A building, then a capture that leaves its owner with nothing.
        let theirs = s.cities_of(PlayerId(1)).next().unwrap().id;
        let before = last_scores(&s)[1];
        let c = s.cities.get_mut(&theirs).unwrap();
        c.buildings.insert(BuildingKind::Granary);
        s = resolve_turn(&s, &BTreeMap::new()).0;
        assert_eq!(last_scores(&s), totals(&s));
        assert!(last_scores(&s)[1] >= before + scoring::SCORE_PER_BUILDING);

        let at = s.cities[&theirs].pos;
        let c = s.cities.get_mut(&theirs).unwrap();
        c.hp = 1;
        let beside = at.neighbors()[0];
        let taker = unit(&mut s, 0, UnitKind::Phalangite, beside);
        let storm = Order::MoveUnit {
            unit: taker,
            to: at,
        };
        let (s, events) = resolve_turn(&s, &BTreeMap::from([(PlayerId(0), vec![storm])]));
        assert!(
            events.iter().any(
                |e| matches!(e, Event::PlayerEliminated { player, .. } if *player == PlayerId(1))
            ),
            "{events:?}"
        );
        assert_eq!(last_scores(&s), totals(&s));
        assert_eq!(last_scores(&s)[1], 0);
        assert!(s.history.empires.iter().all(|e| e.score.len() == 5));

        // The same game again gives the same record, and a save keeps it.
        let (a, b) = (scored(3), scored(3));
        assert_eq!(a.history, b.history);
        let json = serde_json::to_string(&a).unwrap();
        let back: GameState = serde_json::from_str(&json).unwrap();
        assert_eq!(back, a);
        let (kept, _) = resolve_turn(&back, &BTreeMap::new());
        let (live, _) = resolve_turn(&a, &BTreeMap::new());
        assert_eq!(kept.history, live.history);
    }

    #[test]
    fn a_standard_game_records_no_score() {
        let s = play(3);
        assert!(s.history.empires.iter().all(|e| e.score.is_empty()));
        let history = serde_json::to_string(&s.history).unwrap();
        assert!(!history.contains("\"score\""));
    }

    #[test]
    fn a_partial_score_series_is_never_filled_in() {
        // Begun before the series existed: it stays empty and the rest goes on.
        let mut s = scored(3);
        for e in &mut s.history.empires {
            e.score.clear();
        }
        let (next, _) = resolve_turn(&s, &BTreeMap::new());
        assert_eq!((next.history.first_turn, next.history.turns()), (1, 4));
        assert!(next.history.empires.iter().all(|e| e.score.is_empty()));

        // Out of step with the turns: the whole record starts again.
        let mut s = scored(3);
        s.history.empires[1].score.pop();
        let (next, _) = resolve_turn(&s, &BTreeMap::new());
        assert_eq!(next.history.first_turn, s.turn);
        assert!(next.history.empires.iter().all(|e| e.score.len() == 1));
    }

    #[test]
    fn inconsistent_history_restarts_at_this_turn() {
        let mut s = play(3);
        s.history.empires[1].gold.pop();
        let (next, _) = resolve_turn(&s, &BTreeMap::new());
        assert_eq!(next.history.first_turn, s.turn);
        assert_eq!(next.history.turns(), 1);
        assert!(next.history.chronicle.is_empty());

        let mut s = play(3);
        s.history.empires.pop();
        let (next, _) = resolve_turn(&s, &BTreeMap::new());
        assert_eq!(next.history.empires.len(), 2);
        assert_eq!(next.history.first_turn, s.turn);

        // A game recorded before a series existed keeps the rest of its record and leaves that
        // series empty, so no series falls out of step with the turns.
        let mut s = play(3);
        for e in &mut s.history.empires {
            e.production.clear();
            e.territory.clear();
            e.era.clear();
        }
        s.history.owner_deltas.clear();
        s.history.city_events.clear();
        let (next, _) = resolve_turn(&s, &BTreeMap::new());
        assert_eq!(next.history.first_turn, 1);
        assert_eq!(next.history.turns(), 4);
        assert!(next.history.owner_deltas.is_empty());
        assert!(next.history.city_events.is_empty());
        for e in &next.history.empires {
            assert!(e.production.is_empty() && e.territory.is_empty() && e.era.is_empty());
        }

        // A game saved before history existed starts recording at the turn it resumes.
        let mut s = game(&[0, 1]);
        s.turn = 40;
        let (next, _) = resolve_turn(&s, &BTreeMap::new());
        assert_eq!(next.history.first_turn, 40);
        assert_eq!(next.history.turns(), 1);
    }

    #[test]
    fn replay_deltas_reconstruct_final_map_and_cities() {
        let s = play(6);
        let h = &s.history;
        assert_eq!(h.owner_deltas.len(), h.turns());
        assert!(!h.owner_deltas[0].is_empty());
        // Replaying owner_deltas from turn 1 must match final tile ownership exactly.
        let mut owners: Vec<Option<PlayerId>> = vec![None; s.map.tiles.len()];
        for turn_deltas in &h.owner_deltas {
            for &(tile, owner) in turn_deltas {
                owners[tile as usize] = owner;
            }
        }
        let actual: Vec<Option<PlayerId>> = s.map.tiles.iter().map(|t| t.owner).collect();
        assert_eq!(owners, actual);

        // Replaying city_events must match final live cities (tile, owner, original_capital).
        let mut cities: BTreeMap<u16, (PlayerId, bool)> = BTreeMap::new();
        for ev in &h.city_events {
            match ev {
                CityHistoryEvent::Founded {
                    tile,
                    owner,
                    capital,
                    ..
                } => {
                    cities.insert(*tile, (*owner, *capital));
                }
                CityHistoryEvent::Transferred { tile, owner, .. } => {
                    if let Some(entry) = cities.get_mut(tile) {
                        entry.0 = *owner;
                    }
                }
                CityHistoryEvent::Removed { tile, .. } => {
                    cities.remove(tile);
                }
            }
        }
        let expected_cities: BTreeMap<u16, (PlayerId, bool)> = s
            .cities
            .values()
            .map(|c| {
                (
                    s.map.index(c.pos).unwrap() as u16,
                    (c.owner, c.original_capital),
                )
            })
            .collect();
        assert_eq!(cities, expected_cities);
        assert_eq!(cities.len(), 2);
        assert!(cities.values().all(|(_, cap)| *cap));
    }

    #[test]
    fn maps_events_to_chronicle_entries() {
        let s = game(&[0, 1]);
        let b = PlayerId(1);
        let mut relation = s.diplomacy.as_ref().unwrap().relations[0].clone();
        relation.declarers = vec![TeamId(1)];
        let prev = s.clone();
        let entry = |event: Event| chronicle_entry(7, &prev, &s, &event);
        assert_eq!(
            entry(Event::WarDeclared {
                relation: relation.clone()
            }),
            Some(Chronicle::War {
                turn: 7,
                a: relation.a,
                b: relation.b,
                by: Some(TeamId(1))
            })
        );
        relation.declarers = vec![relation.a, relation.b];
        assert!(matches!(
            entry(Event::WarDeclared {
                relation: relation.clone()
            }),
            Some(Chronicle::War { by: None, .. })
        ));
        assert_eq!(
            entry(Event::GameWon {
                team: TeamId(1),
                reason: "vp".into()
            }),
            Some(Chronicle::Won {
                turn: 7,
                team: TeamId(1),
                reason: "vp".into()
            })
        );
        assert_eq!(
            entry(Event::PlayerEliminated {
                player: b,
                rebels: 0
            }),
            Some(Chronicle::Eliminated { turn: 7, player: b })
        );
        assert_eq!(
            entry(Event::PlayerEliminated {
                player: PlayerId::BARBARIAN,
                rebels: 0
            }),
            None
        );
    }

    #[test]
    fn json_shape_is_the_ui_contract() {
        let h = GameHistory {
            first_turn: 1,
            empires: vec![EmpireHistory {
                vp: vec![0, 0],
                cities: vec![1, 1],
                population: vec![1, 1],
                science: vec![2, 3],
                gold: vec![64, 69],
                army: vec![25, 25],
                techs: vec![0, 0],
                era: vec![1, 1],
                production: vec![2, 4],
                territory: vec![7, 7],
                score: Vec::new(),
            }],
            chronicle: vec![
                Chronicle::Founded {
                    turn: 1,
                    player: PlayerId(0),
                    city: "Bern".into(),
                },
                Chronicle::War {
                    turn: 40,
                    a: TeamId(0),
                    b: TeamId(3),
                    by: Some(TeamId(3)),
                },
                Chronicle::Peace {
                    turn: 50,
                    a: TeamId(0),
                    b: TeamId(3),
                },
            ],
            owner_deltas: Vec::new(),
            city_events: Vec::new(),
        };
        assert_eq!(
            serde_json::to_string(&h).unwrap(),
            r#"{"first_turn":1,"empires":[{"vp":[0,0],"cities":[1,1],"population":[1,1],"science":[2,3],"gold":[64,69],"army":[25,25],"techs":[0,0],"era":[1,1],"production":[2,4],"territory":[7,7]}],"chronicle":[{"kind":"Founded","turn":1,"player":0,"city":"Bern"},{"kind":"War","turn":40,"a":0,"b":3,"by":3},{"kind":"Peace","turn":50,"a":0,"b":3}]}"#
        );
        let no_by: Chronicle =
            serde_json::from_str(r#"{"kind":"War","turn":3,"a":0,"b":1}"#).unwrap();
        assert!(matches!(no_by, Chronicle::War { by: None, .. }));

        let with_replay = GameHistory {
            owner_deltas: vec![vec![(12, Some(PlayerId(0)))], vec![(13, None)]],
            city_events: vec![
                CityHistoryEvent::Founded {
                    turn: 1,
                    tile: 12,
                    owner: PlayerId(0),
                    name: "Bern".into(),
                    capital: true,
                },
                CityHistoryEvent::Transferred {
                    turn: 2,
                    tile: 12,
                    owner: PlayerId(1),
                },
                CityHistoryEvent::Removed { turn: 3, tile: 12 },
            ],
            ..h
        };
        let encoded = serde_json::to_string(&with_replay).unwrap();
        assert!(encoded.contains(r#""owner_deltas":[[[12,0]],[[13,null]]]"#));
        assert!(encoded.contains(
            r#""city_events":[{"kind":"Founded","turn":1,"tile":12,"owner":0,"name":"Bern","capital":true},{"kind":"Transferred","turn":2,"tile":12,"owner":1},{"kind":"Removed","turn":3,"tile":12}]"#
        ));
    }

    #[test]
    fn new_game_records_starting_capitals_territory_and_capital_capture() {
        let s0 = crate::new_game(&crate::GameSetup::all_ai(2));
        let starting_owned: BTreeMap<u16, PlayerId> = s0
            .map
            .tiles
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.owner.map(|o| (u16::try_from(i).unwrap(), o)))
            .collect();
        let starting_capitals: BTreeMap<u16, (PlayerId, String)> = s0
            .cities
            .values()
            .map(|c| {
                assert!(c.original_capital);
                let tile = u16::try_from(s0.map.index(c.pos).unwrap()).unwrap();
                (tile, (c.owner, c.name.clone()))
            })
            .collect();
        assert_eq!(starting_capitals.len(), s0.players.len());
        assert!(starting_capitals.len() >= 2);
        assert!(!starting_owned.is_empty());

        // Turn 1 with no orders keeps both capitals and all starting territory.
        let (s1, _) = crate::resolve_turn(&s0, &BTreeMap::new());
        assert_eq!(s1.history.owner_deltas.len(), 1);
        let t1_owners: BTreeMap<u16, PlayerId> = s1.history.owner_deltas[0]
            .iter()
            .filter_map(|&(tile, owner)| owner.map(|o| (tile, o)))
            .collect();
        assert_eq!(
            t1_owners, starting_owned,
            "Turn 1 replay baseline must include every starting owned tile"
        );
        let t1_founded: BTreeMap<u16, (PlayerId, String)> = s1
            .history
            .city_events
            .iter()
            .filter_map(|ev| match ev {
                CityHistoryEvent::Founded {
                    turn: 1,
                    tile,
                    owner,
                    name,
                    capital: true,
                } => Some((*tile, (*owner, name.clone()))),
                _ => None,
            })
            .collect();
        assert_eq!(
            t1_founded, starting_capitals,
            "Turn 1 replay baseline must record both starting capitals"
        );

        // Turn 2: a starting capital changes hands; replay must emit Transferred for the same tile.
        let (&cap_tile, &(old_owner, _)) = starting_capitals.iter().next().unwrap();
        let new_owner = if old_owner == PlayerId(0) {
            PlayerId(1)
        } else {
            PlayerId(0)
        };
        let prev = s1.clone();
        let mut s2 = s1;
        s2.turn = 2;
        for city in s2.cities.values_mut() {
            if city.owner == old_owner && city.original_capital {
                city.owner = new_owner;
            }
        }
        s2.map.tiles[usize::from(cap_tile)].owner = Some(new_owner);
        record(&prev, &mut s2, &[], &BTreeMap::new());

        assert_eq!(s2.history.owner_deltas.len(), 2);
        assert!(
            s2.history.owner_deltas[1].contains(&(cap_tile, Some(new_owner))),
            "Turn 2 delta must record captured capital tile transfer"
        );
        assert!(
            s2.history.city_events.iter().any(|ev| matches!(
                ev,
                CityHistoryEvent::Transferred { turn: 2, tile, owner }
                    if *tile == cap_tile && *owner == new_owner
            )),
            "Turn 2 city events must record capital transfer matching Turn 1 Founded tile"
        );
    }
}
