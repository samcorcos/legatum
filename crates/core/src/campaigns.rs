//! Player campaigns (#1431): the player hands a group of land military units the objective
//! "take this city". Membership is a free action (`Order::SetCampaign`): it never uses a unit's
//! one order a turn, so a client can plan the members' moves and attacks in the same turn. The
//! orders themselves are ordinary orders; the core only keeps the record, ends a campaign when
//! its city falls, is lost or is at peace, says when one stalls, and grants the Prepared assault
//! bonus to an army that gathered before it struck.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::events::{CampaignEnd, Event};
use crate::hex::Hex;
use crate::state::GameState;
use crate::types::{Breakdown, CityId, Faction, PlayerId, UnitId, UnitKind};
use crate::{data, experiments::FactionRuleSet};

/// A member counts as in place within this many tiles of the target city.
pub const GATHER_RADIUS: i32 = 3;
/// Turns without damage to the city, with a member near it, before the campaign asks the player.
pub const STALL_TURNS: u8 = 2;
/// Prepared assault: a gathered army's attacks gain this share of the unit's base strength
/// (or ranged strength when shooting), for its first `PREPARED_TURNS` turns of attacking.
pub const PREPARED_PERCENT: i32 = 25;
pub const PREPARED_TURNS: u8 = 2;
/// The breakdown line of the Prepared assault bonus (states the percentage).
pub const PREPARED_LABEL: &str = "Prepared assault (+25%)";

/// One campaign: the player's record of a target city and the units sent against it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Campaign {
    /// The turn it started.
    pub started: u32,
    /// Its members and the members that died in it (a member no longer alive counts as lost); a
    /// unit that leaves or switches campaigns is removed.
    pub joined: BTreeSet<UnitId>,
    /// Every member stood within `GATHER_RADIUS` of the city at the end of a turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gathered: bool,
    /// Turns, since gathering, in which a member attacked.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub assault_turns: u8,
    /// Consecutive turns with a member near the city and no damage to it (its HP, Walls or, once
    /// those are gone, its garrison).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stalled_turns: u8,
    /// City HP plus Walls HP at the end of the last turn.
    #[serde(default)]
    pub defence: i32,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

impl Campaign {
    /// Turns of the Prepared assault bonus still to come.
    pub fn prepared_left(&self) -> u8 {
        if self.gathered {
            PREPARED_TURNS.saturating_sub(self.assault_turns)
        } else {
            0
        }
    }
}

/// Units that can join a campaign: land military units other than Scouts.
pub fn can_join(kind: UnitKind) -> bool {
    let stats = data::unit_stats(kind);
    stats.military && kind != UnitKind::Scout && !data::is_aircraft(kind)
}

/// Validate one `SetCampaign` order. `declared`: teams the order list declares War on.
pub fn check(
    state: &GameState,
    player: PlayerId,
    unit: UnitId,
    city: Option<CityId>,
    declared: &BTreeSet<crate::types::TeamId>,
) -> Result<(), String> {
    let u = state
        .units
        .get(&unit)
        .filter(|u| u.owner == player)
        .ok_or_else(|| "no such unit".to_string())?;
    let Some(city) = city else {
        return Ok(());
    };
    if !can_join(u.kind) {
        return Err("only land military units can join a campaign".into());
    }
    // Only a city on land the player has explored counts, and the refusals name nothing, so an
    // order cannot probe the fog.
    let target = state
        .cities
        .get(&city)
        .filter(|c| {
            state
                .map
                .index(c.pos)
                .is_some_and(|i| state.player(player).explored.get(i))
        })
        .ok_or_else(|| "no such city".to_string())?;
    let team = state.team_of(target.owner);
    if !(state.at_war(player, target.owner) || declared.contains(&team)) {
        return Err("a campaign needs a city you are at War with".into());
    }
    Ok(())
}

/// Apply the valid `SetCampaign` orders: join or leave.
pub fn apply(state: &mut GameState, player: PlayerId, unit: UnitId, city: Option<CityId>) {
    let turn = state.turn;
    let Some(u) = state.units.get_mut(&unit) else {
        return;
    };
    // A unit's Prepared assault belongs to its campaign: joining another (or leaving) drops it.
    let left = u.campaign.filter(|old| Some(*old) != city);
    if u.campaign != city {
        u.prepared = false;
    }
    u.campaign = city;
    // A unit that leaves is no longer on its old campaign's roster, so its later attacks and
    // death count only where it fights now.
    if let Some(old) = left
        && let Some(record) = state.player_mut(player).campaigns.get_mut(&old)
    {
        record.joined.remove(&unit);
    }
    if let Some(city) = city {
        let record = state
            .player_mut(player)
            .campaigns
            .entry(city)
            .or_insert_with(|| Campaign {
                started: turn,
                joined: BTreeSet::new(),
                gathered: false,
                assault_turns: 0,
                stalled_turns: 0,
                defence: i32::MAX,
            });
        record.joined.insert(unit);
    }
}

fn defence(state: &GameState, city: CityId) -> i32 {
    state.cities.get(&city).map_or(0, |c| c.hp + c.walls_hp())
}

/// End of turn: end campaigns whose city fell, was lost or is at peace (or whose army is gone),
/// count stalls and the Prepared assault, and mark each member's bonus for the next turn.
pub fn end_of_turn(state: &mut GameState, events: &mut Vec<Event>) {
    let attackers: BTreeSet<UnitId> = events
        .iter()
        .filter_map(|e| match e {
            Event::Battle { attacker, .. } => attacker.unit(),
            _ => None,
        })
        .collect();
    // Units that hurt something on a tile this turn: the city itself, or, once its HP and Walls
    // are gone, the garrison that holds it (the city's defence total no longer moves then).
    let hits: Vec<(UnitId, Hex)> = events
        .iter()
        .filter_map(|e| match e {
            Event::Battle {
                attacker,
                at,
                damage_to_defender,
                ..
            } if *damage_to_defender > 0 => attacker.unit().map(|u| (u, *at)),
            _ => None,
        })
        .collect();
    let players: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| !p.campaigns.is_empty())
        .map(|p| p.id)
        .collect();
    for player in players {
        let cities: Vec<CityId> = state.player(player).campaigns.keys().copied().collect();
        for city in cities {
            let members: Vec<UnitId> = state
                .units
                .values()
                .filter(|u| u.owner == player && u.campaign == Some(city))
                .map(|u| u.id)
                .collect();
            let record = state.player(player).campaigns[&city].clone();
            let lost = record
                .joined
                .iter()
                .filter(|id| !state.units.contains_key(id))
                .count() as u32;
            let target = state
                .cities
                .get(&city)
                .map(|c| (c.owner, c.pos, c.name.clone()));
            let end = match target {
                None => Some(CampaignEnd::Lost),
                Some((owner, _, _)) if owner == player || state.allied(owner, player) => {
                    Some(CampaignEnd::Taken)
                }
                Some((owner, _, _)) if !state.at_war(player, owner) => Some(CampaignEnd::Peace),
                Some(_) if members.is_empty() && lost > 0 => Some(CampaignEnd::Defeated),
                Some(_) if members.is_empty() => Some(CampaignEnd::CalledOff),
                Some(_) => None,
            };
            if let Some(reason) = end {
                for id in &members {
                    let u = state.units.get_mut(id).expect("member");
                    u.campaign = None;
                    u.prepared = false;
                }
                state.player_mut(player).campaigns.remove(&city);
                if reason != CampaignEnd::CalledOff {
                    events.push(Event::CampaignEnded {
                        owner: player,
                        city,
                        city_name: target.map(|t| t.2).unwrap_or_default(),
                        reason,
                        turns: state.turn.saturating_sub(record.started) + 1,
                        lost,
                        army: members.clone(),
                    });
                }
                continue;
            }
            let (_, pos, name) = target.expect("open campaign has a city");
            let near = |r: i32| {
                members
                    .iter()
                    .all(|id| state.units[id].pos.distance(pos) <= r)
            };
            let gathered = near(GATHER_RADIUS);
            let any_close = members
                .iter()
                .any(|id| state.units[id].pos.distance(pos) <= 2);
            // A member that attacked and died this turn still counts as fighting.
            let attacked = record.joined.iter().any(|id| {
                attackers.contains(id)
                    && state.units.get(id).is_none_or(|u| u.campaign == Some(city))
            });
            let now = defence(state, city);
            let hurt_here = hits
                .iter()
                .any(|(u, at)| *at == pos && record.joined.contains(u));
            let record = state
                .player_mut(player)
                .campaigns
                .get_mut(&city)
                .expect("record");
            if record.gathered && attacked {
                record.assault_turns = record.assault_turns.saturating_add(1);
            }
            if !record.gathered && gathered {
                record.gathered = true;
            }
            record.stalled_turns = if any_close && now >= record.defence && !hurt_here {
                record.stalled_turns + 1
            } else {
                0
            };
            record.defence = now;
            let stalled = record.stalled_turns >= STALL_TURNS;
            if stalled {
                record.stalled_turns = 0;
            }
            let prepared = record.prepared_left() > 0;
            for id in &members {
                state.units.get_mut(id).expect("member").prepared = prepared;
            }
            if stalled {
                events.push(Event::CampaignStalled {
                    owner: player,
                    city,
                    city_name: name,
                });
            }
        }
    }
}

/// Strength a prepared campaign member gains on an attack (`PREPARED_PERCENT` of its base
/// strength, or ranged strength when `ranged`, rounded down); 0 when not prepared.
pub fn prepared_bonus(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    ranged: bool,
    prepared: bool,
) -> i32 {
    if !prepared {
        return 0;
    }
    let stats = data::unit_stats_made_by_rules(off, faction, made_by, kind);
    let base = if ranged { stats.ranged } else { stats.strength };
    base * PREPARED_PERCENT / 100
}

/// Add the Prepared assault bonus to an attack's strength breakdown (nothing when not prepared).
pub fn add_prepared_bonus(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    ranged: bool,
    prepared: bool,
) {
    let bonus = prepared_bonus(off, faction, made_by, kind, ranged, prepared);
    if bonus > 0 {
        b.add(PREPARED_LABEL, bonus);
    }
}

/// The owner's campaigns as the planning view shows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignView {
    pub city: CityId,
    pub started: u32,
    /// Members that joined and are no longer alive.
    pub lost: u32,
    pub gathered: bool,
    /// Turns of Prepared assault still to come.
    pub prepared_left: u8,
}

pub fn views(state: &GameState, player: PlayerId) -> Vec<CampaignView> {
    let p = state.player(player);
    p.campaigns
        .iter()
        .map(|(city, c)| CampaignView {
            city: *city,
            started: c.started,
            lost: c
                .joined
                .iter()
                .filter(|id| !state.units.contains_key(id))
                .count() as u32,
            gathered: c.gathered,
            prepared_left: c.prepared_left(),
        })
        .collect()
}
