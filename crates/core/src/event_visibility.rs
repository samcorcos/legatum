//! Player reports use the union of the team's pre- and post-turn sight. Explored-but-fogged
//! cities are deliberately excluded; an empire having a visible unit does not expose its
//! private research or failed orders.

use crate::{
    Event, GameState, Hex, PlayerId, PlayerView, UnitId,
    events::{Defender, PursuitOutcome},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// Keep the deterministic, complete event log unchanged. The player-visible representation
// permits null endpoints when an enemy crosses the team's sight boundary, except for an
// ordinary attacker the defending team currently has revealed.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VisibleEvent {
    // Before `Complete`: an untagged event is read as the first variant that fits, and only this one needs the marker.
    Decisive(DecisiveEvent),
    Complete(Event),
    Spatial(SpatialEvent),
}

/// The city loss that knocked a rival out of the game, in the report of the team that struck it (#3700). The full log
/// decides it: a later loss the team cannot see would make its own earlier capture look like the last one.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DecisiveEvent {
    /// The rivals it ended: one capture can end two.
    pub decisive: Vec<PlayerId>,
    #[serde(flatten)]
    pub event: Event,
}

impl VisibleEvent {
    /// The event, when the player sees it whole.
    pub fn as_event(&self) -> Option<&Event> {
        match self {
            Self::Complete(event) | Self::Decisive(DecisiveEvent { event, .. }) => Some(event),
            Self::Spatial(_) => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum SpatialEvent {
    UnitMoved {
        unit: UnitId,
        owner: PlayerId,
        from: Option<Hex>,
        to: Option<Hex>,
    },
    MoveBlocked {
        unit: UnitId,
        owner: PlayerId,
        at: Option<Hex>,
        toward: Option<Hex>,
        reason: String,
    },
}

/// The pre-turn fields used by `visible_events`: sight, units, cities, and team identities.
/// The order-check map view contains these without building city forecasts or economy detail.
pub fn event_visibility_view(state: &GameState, player: PlayerId) -> PlayerView {
    crate::view::order_check_view(state, player)
}

/// What ended `fallen`: the index of the event in `earlier`, the log before its elimination, that
/// took the last city it owned, and who struck it. Everyone who credits an elimination asks here, so
/// it has one answer. None for a sale, a Peace or its own doing.
///
/// An empire lives while it owns a city by law, whoever holds it. A capture only changes the
/// holder, so only destruction ends an empire: a sack or a raze by
/// the army that occupies the city. In an all-war benchmark (`GameSetup::legacy_all_war`) a city is
/// its captor's at once, so there the capture of the last one ends an empire too.
pub fn final_blow(
    earlier: &[Event],
    fallen: PlayerId,
    legacy_all_war: bool,
) -> Option<(usize, PlayerId)> {
    // The fall of Constantinople: the blow was its conqueror's capture of the capital, whoever
    // held the city just before, not the last town's to scatter.
    let fall = earlier.iter().find_map(|e| match e {
        Event::CapitalFell {
            player,
            capital,
            captor,
            ..
        } if *player == fallen => Some((*capital, *captor)),
        _ => None,
    });
    if let Some((capital, captor)) = fall {
        let blow = earlier.iter().rposition(|e| match e {
            Event::CityCaptured { city, to: by, .. } | Event::CityRazed { city, by, .. } => {
                (*city, *by) == (capital, captor)
            }
            _ => false,
        });
        return blow.map(|i| (i, captor));
    }
    // A city handed back (`CityLiberated`) was never its own.
    let last = earlier.iter().enumerate().rev().find_map(|(i, e)| match e {
        Event::CityCaptured { from, to, .. } if legacy_all_war && *from == fallen => {
            Some((i, Some(*to)))
        }
        Event::CityRazed {
            by,
            ordered: true,
            occupied: false,
            ..
        } if *by == fallen => Some((i, None)),
        Event::CityRazed {
            from,
            by,
            ordered,
            occupied,
            legal,
            ..
        } if legal.unwrap_or(*from) == fallen && (*occupied || !*ordered) => {
            Some((i, Some(*by).filter(|p| *p != fallen)))
        }
        Event::CityBought { seller, .. } if *seller == fallen => Some((i, None)),
        Event::WarSettled { ceded, .. } if ceded.iter().any(|c| c.legal == fallen) => {
            Some((i, None))
        }
        _ => None,
    });
    last.and_then(|(i, by)| Some((i, by?)))
}

/// The final blows struck by one of `team`, by event index, with the rivals each one ended.
/// Barbarians and other empires earn no credit.
fn decisive_losses(
    events: &[Event],
    team: &BTreeSet<PlayerId>,
    legacy_all_war: bool,
) -> BTreeMap<usize, Vec<PlayerId>> {
    let mut ended: BTreeMap<usize, Vec<PlayerId>> = BTreeMap::new();
    for (end, e) in events.iter().enumerate() {
        if let Event::PlayerEliminated { player, .. } = e
            && !team.contains(player)
            && let Some((blow, by)) = final_blow(&events[..end], *player, legacy_all_war)
            && team.contains(&by)
        {
            ended.entry(blow).or_default().push(*player);
        }
    }
    ended
}

pub fn visible_events(
    events: &[Event],
    before: &PlayerView,
    after: &PlayerView,
) -> Vec<VisibleEvent> {
    let teammates: BTreeSet<_> = before
        .players
        .iter()
        .filter(|p| p.team == before.team)
        .map(|p| p.id)
        .collect();
    let own_units: BTreeSet<_> = before
        .units
        .iter()
        .chain(&after.units)
        .filter(|u| teammates.contains(&u.owner))
        .map(|u| u.id)
        .collect();
    let observed_units: BTreeSet<_> = before
        .units
        .iter()
        .chain(&after.units)
        .map(|u| u.id)
        .collect();
    let cities: BTreeSet<_> = before
        .cities
        .iter()
        .chain(&after.cities)
        .filter(|c| c.visible || teammates.contains(&c.owner))
        .map(|c| c.id)
        .collect();
    let at =
        |h| before.tile(h).is_some_and(|t| t.visible) || after.tile(h).is_some_and(|t| t.visible);
    let ours_by_law: BTreeSet<_> = before
        .cities
        .iter()
        .filter(|c| c.occupied_from.is_some_and(|p| teammates.contains(&p)))
        .map(|c| c.id)
        .collect();
    // Cities the viewer knows at all (seen now or remembered): a city offer is public to them.
    let known_cities: BTreeSet<_> = before
        .cities
        .iter()
        .chain(&after.cities)
        .map(|c| c.id)
        .collect();
    let known_names: BTreeSet<&str> = before
        .cities
        .iter()
        .chain(&after.cities)
        .map(|c| c.name.as_str())
        .collect();
    let decisive = decisive_losses(events, &teammates, before.diplomacy.legacy);
    events
        .iter()
        .enumerate()
        .filter_map(|(i, event)| {
            // Actor identity is not permission to disclose a later location.
            match event {
                Event::UnitMoved {
                    unit,
                    owner,
                    from,
                    to,
                } if !teammates.contains(owner) => {
                    if !observed_units.contains(unit) {
                        return None;
                    }
                    return (at(*from) || at(*to)).then(|| {
                        VisibleEvent::Spatial(SpatialEvent::UnitMoved {
                            unit: *unit,
                            owner: *owner,
                            from: at(*from).then_some(*from),
                            to: at(*to).then_some(*to),
                        })
                    });
                }
                Event::MoveBlocked {
                    unit,
                    owner,
                    at: pos,
                    toward,
                    reason,
                } if !teammates.contains(owner) => {
                    if !observed_units.contains(unit) {
                        return None;
                    }
                    return (at(*pos) || at(*toward)).then(|| {
                        VisibleEvent::Spatial(SpatialEvent::MoveBlocked {
                            unit: *unit,
                            owner: *owner,
                            at: at(*pos).then_some(*pos),
                            toward: at(*toward).then_some(*toward),
                            reason: if at(*pos) && at(*toward) {
                                reason.clone()
                            } else {
                                "movement blocked".into()
                            },
                        })
                    });
                }
                // Every empire learns that a rival's mission scored or fell, but its city only once
                // it knows the city: an empty name and no id otherwise. What it handed over is
                // private: Gold in place of a building tells what the city already had.
                Event::MissionCompleted { player, name, .. }
                | Event::MissionLost { player, name, .. }
                    if !teammates.contains(player) =>
                {
                    let known = known_names.contains(name.as_str());
                    let mut told = event.clone();
                    match &mut told {
                        Event::MissionCompleted {
                            city, name, prize, ..
                        } => {
                            *prize = None;
                            if !known {
                                *city = crate::CityId(0);
                                name.clear();
                            }
                        }
                        Event::MissionLost { vp: 0, .. } => return None,
                        Event::MissionLost { name, .. } if !known => name.clear(),
                        _ => {}
                    }
                    return Some(VisibleEvent::Complete(told));
                }
                // The empire that is to pay learns who wants what.
                Event::MissionBegun {
                    player,
                    name,
                    asks: Some((payer, _)),
                    ..
                } if !teammates.contains(player) && teammates.contains(payer) => {
                    let known = known_names.contains(name.as_str());
                    let mut told = event.clone();
                    if let Event::MissionBegun { city, name, .. } = &mut told
                        && !known
                    {
                        *city = crate::CityId(0);
                        name.clear();
                    }
                    return Some(VisibleEvent::Complete(told));
                }
                // The empire whose city is named learns that, not what was named before.
                Event::MissionTarget {
                    player,
                    city: Some(city),
                    owner: Some(owner),
                    chapter,
                    route,
                    name,
                    ..
                } if !teammates.contains(player) && teammates.contains(owner) => {
                    return Some(VisibleEvent::Complete(Event::MissionTarget {
                        player: *player,
                        chapter: *chapter,
                        route: *route,
                        city: Some(*city),
                        name: name.clone(),
                        owner: Some(*owner),
                        old: None,
                        why: crate::missions::Retarget::Found,
                    }));
                }
                // A target that got away unseen is named as the player last saw it: an upgrade or a
                // capture out of sight stays hidden. If the player sees it fall, that is the news.
                // One seen after the turn all the same (its shot reveals it) only wasn't reached.
                Event::AttackPursuit {
                    owner,
                    target,
                    outcome: PursuitOutcome::LostSight | PursuitOutcome::ChasedOutOfSight,
                    ..
                } if teammates.contains(owner) => {
                    let fell = events.iter().any(|e| {
                        matches!(e, Event::UnitDestroyed { unit, owner, at: pos, .. }
                            if unit == target && (teammates.contains(owner) || at(*pos)))
                    });
                    if fell {
                        return None;
                    }
                    let mut told = event.clone();
                    if let Event::AttackPursuit {
                        target_owner,
                        target_kind,
                        target_at,
                        outcome,
                        ..
                    } = &mut told
                    {
                        let find = |v: &'_ PlayerView| {
                            let u = v.units.iter().find(|u| u.id == *target)?;
                            Some((u.owner, u.kind, u.pos))
                        };
                        let (then, now) = (find(before), find(after));
                        if let Some((seen_owner, kind, pos)) = now {
                            *outcome = if then.is_some_and(|t| t.2 == pos) {
                                PursuitOutcome::OutOfReach
                            } else {
                                PursuitOutcome::Followed
                            };
                            *target_at = Some(pos);
                            (*target_owner, *target_kind) = (seen_owner, kind);
                        } else if let Some((seen_owner, kind, _)) = then {
                            (*target_owner, *target_kind) = (seen_owner, kind);
                        }
                    }
                    return Some(VisibleEvent::Complete(told));
                }
                // A settlement names each city only to its parties and to whoever knows the city.
                Event::WarSettled {
                    ceded,
                    returned,
                    fallen,
                } => {
                    let told = |rows: &[crate::limited_wars::SettledCity]| -> Vec<_> {
                        rows.iter()
                            .filter(|r| {
                                known_cities.contains(&r.city)
                                    || [r.legal, r.holder, r.to]
                                        .iter()
                                        .any(|p| teammates.contains(p))
                            })
                            .cloned()
                            .collect()
                    };
                    let (ceded, returned) = (told(ceded), told(returned));
                    return (!ceded.is_empty() || !returned.is_empty()).then_some(
                        VisibleEvent::Complete(Event::WarSettled {
                            ceded,
                            returned,
                            fallen: *fallen,
                        }),
                    );
                }
                _ => {}
            }
            let visible = match event {
                Event::WarDeclared { .. }
                | Event::CapitalFell { .. }
                | Event::WarJoined { .. }
                | Event::PeaceEstablished { .. }
                | Event::TreatyActivated { .. }
                | Event::TreatyEnded { .. }
                | Event::BordersOpened { .. }
                | Event::BordersClosed { .. }
                | Event::TreatyBreached { .. }
                | Event::AllianceBetrayed { .. }
                | Event::Coalition { .. } => true,
                Event::WarSettled { .. } => unreachable!("told above"),
                Event::WarWearied { team, .. } => *team == before.team,
                Event::TreatyPayment { player, .. }
                | Event::MarketBought { player, .. }
                | Event::MarketSold { player, .. } => teammates.contains(player),
                Event::ConquestsCounted { team, .. } => *team == before.team,
                // Gold between two empires (a gift or a deal) is private to their teams.
                Event::GoldGiven { from, to, .. }
                | Event::ConcessionDelivered { from, to, .. }
                | Event::ConcessionCancelled { from, to, .. } => {
                    teammates.contains(from) || teammates.contains(to)
                }
                // A city purchase is public to everyone who knows the city; both empires always see it.
                Event::CityBought {
                    city,
                    buyer,
                    seller,
                    ..
                } => {
                    teammates.contains(buyer)
                        || teammates.contains(seller)
                        || known_cities.contains(city)
                }
                Event::WonderDiscovered { owner, .. } => teammates.contains(owner),
                Event::ProposalCreated { proposal }
                | Event::ProposalAccepted { proposal, .. }
                | Event::ProposalRejected { proposal, .. }
                | Event::ProposalWithdrawn { proposal, .. }
                | Event::ProposalExpired { proposal, .. }
                | Event::ProposalInvalidated { proposal, .. } => {
                    proposal.from == before.team
                        || proposal.to == before.team
                        || proposal.required_teams.contains(&before.team)
                }
                Event::CallToArms { call }
                | Event::CallAnswered { call, .. }
                | Event::CallLapsed { call, .. } => {
                    call.team == before.team || call.ally == before.team
                }
                Event::OrderSuperseded { decision } => decision.team == before.team,
                Event::MissionBegun { player, .. }
                | Event::MissionTarget { player, .. }
                | Event::MissionCancelled { player, .. }
                | Event::MissionCutOff { player, .. }
                | Event::MissionLost { player, vp: 0, .. } => teammates.contains(player),
                Event::AgeBegan { .. }
                | Event::MissionCompleted { .. }
                | Event::MissionLost { .. }
                | Event::GreatWorkCompleted { .. }
                | Event::GreatWorkLost { .. }
                | Event::CapitalTaken { .. }
                | Event::CapitalLost { .. }
                | Event::AthensCityCaptured { .. }
                | Event::WallsBreached { .. }
                | Event::EraEntered { .. }
                | Event::TombStarted { .. }
                | Event::TombPaused { .. }
                | Event::TombRaised { .. }
                | Event::HajjStarted { .. }
                | Event::HajjEnded { .. }
                | Event::SignalBroadcast { .. }
                | Event::RoadsLaid { .. }
                | Event::WildCalled { .. }
                | Event::MegaprojectStarted { .. }
                | Event::ProductionCompleted {
                    item:
                        crate::ProductionItem::Building {
                            building:
                                crate::BuildingKind::GreatLibrary
                                | crate::BuildingKind::SuezCanal
                                | crate::BuildingKind::VenetianArsenal
                                | crate::BuildingKind::MaribDam
                                | crate::BuildingKind::GrandCanal
                                | crate::BuildingKind::HighlandParkFordPlant
                                | crate::BuildingKind::BletchleyPark
                                | crate::BuildingKind::KennedySpaceCenter
                                | crate::BuildingKind::Fab18,
                        },
                    ..
                }
                | Event::PlayerEliminated { .. }
                | Event::VictoryHoldStarted { .. }
                | Event::VictoryHoldBroken { .. }
                | Event::GameWon { .. }
                | Event::GameDrawn { .. } => true,
                Event::UnitMoved { .. } | Event::MoveBlocked { .. } => true, // teammates; enemies handled above
                Event::CityReinforced { owner, city, .. } => {
                    teammates.contains(owner) || cities.contains(city)
                }
                Event::Bounce { units, tile } => {
                    at(*tile) || units.iter().any(|id| own_units.contains(id))
                }
                Event::Battle {
                    attacker_owner,
                    defender,
                    at: pos,
                    ..
                } => {
                    at(*pos)
                        || teammates.contains(attacker_owner)
                        || match defender {
                            Defender::Unit { owner, .. } | Defender::City { owner, .. } => {
                                teammates.contains(owner)
                            }
                        }
                }
                Event::UnitDestroyed { owner, at: pos, .. }
                | Event::CityFounded { owner, at: pos, .. } => {
                    teammates.contains(owner) || at(*pos)
                }
                // Ruin rewards expose private economy/research even if the finder is visible, and
                // Waking and a finished heal reveal a private standing order. Other unit events have no
                // location to establish enemy sight.
                Event::RuinExplored { owner, .. }
                | Event::UnitAwakened { owner, .. }
                | Event::UnitHealed { owner, .. }
                | Event::HealStopped { owner, .. }
                | Event::AutomationStopped { owner, .. }
                | Event::UnitDisbanded { owner, .. }
                | Event::UnitUpgraded { owner, .. }
                | Event::SiegeBought { owner, .. }
                | Event::SiegeRemoved { owner, .. }
                | Event::AttackPursuit { owner, .. }
                | Event::UnitPromoted { owner, .. }
                | Event::UnitSpecialized { owner, .. }
                | Event::UnitNamed { owner, .. } => teammates.contains(owner),
                Event::SettlerCaptured {
                    from, to, at: pos, ..
                } => teammates.contains(from) || teammates.contains(to) || at(*pos),
                Event::FlowerWars { city, owner, .. }
                | Event::CityGrew { city, owner, .. }
                | Event::CityStarved { city, owner, .. }
                | Event::BuildingDismantled { city, owner, .. }
                | Event::ItemBought { city, owner, .. }
                | Event::ProductionCompleted { city, owner, .. } => {
                    teammates.contains(owner) || cities.contains(city)
                }
                Event::CityCaptured { city, from, to, .. } => {
                    teammates.contains(from) || teammates.contains(to) || cities.contains(city)
                }
                Event::CityLiberated {
                    city, from, to, by, ..
                } => {
                    [Some(*from), Some(*to), *by]
                        .iter()
                        .flatten()
                        .any(|p| teammates.contains(p))
                        || cities.contains(city)
                }
                Event::GuardLeft {
                    owner, city_owner, ..
                } => teammates.contains(owner) || teammates.contains(city_owner),
                Event::SpartaConquest { player, .. } => teammates.contains(player),
                Event::CityRazed {
                    from, by, at: pos, ..
                } => teammates.contains(from) || teammates.contains(by) || at(*pos),
                Event::CityRazeTick {
                    city,
                    owner,
                    at: pos,
                    ..
                } => {
                    teammates.contains(owner)
                        || cities.contains(city)
                        || at(*pos)
                        || ours_by_law.contains(city)
                }
                // How an empire groups its cities is its own business.
                Event::ProvinceFormed { owner, .. } => teammates.contains(owner),
                Event::CityBombarded {
                    owner, by, at: pos, ..
                } => teammates.contains(owner) || teammates.contains(by) || at(*pos),
                Event::AircraftRebased { owner, .. } => teammates.contains(owner),
                Event::TileClaimed { owner, tile, .. }
                | Event::TileReleased { owner, tile, .. }
                | Event::TileBought { owner, tile, .. } => teammates.contains(owner) || at(*tile),
                Event::TilePillaged {
                    raider,
                    owner,
                    at: pos,
                    ..
                } => teammates.contains(raider) || teammates.contains(owner) || at(*pos),
                Event::TilesReassigned { owner, .. } | Event::TileBuyLost { owner, .. } => {
                    teammates.contains(owner)
                }
                Event::BarbarianCampSpawned { .. } => false,
                Event::SoldierHired {
                    player, at: pos, ..
                } => teammates.contains(player) || at(*pos),
                Event::BarbarianCampDiscovered { team, .. } => *team == before.team,
                Event::BarbarianScoutSpotted { owner, at: pos, .. } => {
                    teammates.contains(owner) && at(*pos)
                }
                Event::BarbarianRaidLaunched { owner, .. } => teammates.contains(owner),
                Event::CityLooted {
                    city,
                    owner,
                    at: pos,
                    ..
                } => teammates.contains(owner) || cities.contains(city) || at(*pos),
                Event::BarbarianCampCleared { by, at: pos, .. } => {
                    teammates.contains(by) || at(*pos)
                }
                Event::TechResearched { player, .. }
                | Event::RecursiveAiAgain { player, .. }
                | Event::FreeTechsChosen { player, .. }
                | Event::VeteranRetired { player, .. }
                | Event::ResourcesRevealed { player, .. }
                | Event::DepositLow { player, .. }
                | Event::DepositEmpty { player, .. }
                | Event::MandekaluLoot { player, .. }
                | Event::ResearchQueueAdvanced { player, .. }
                | Event::OrderFailed { player, .. } => teammates.contains(player),
            };
            if !visible {
                return None;
            }
            let mut event = event.clone();
            if let Event::CityRazed { legal, .. } = &mut event {
                *legal = None;
            }
            // The city's return is news to anyone who sees it; its liberator is named only to those
            // who have met them.
            if let Event::CityLiberated { by, .. } = &mut event {
                *by = by.filter(|p| {
                    let team = before.team_of(*p);
                    team == before.team
                        || before.diplomacy.met.contains(&team)
                        || after.diplomacy.met.contains(&team)
                });
            }
            // A no-Gold empire's Food reward (rules 144) names its receiving city: an observer
            // outside that team who cannot see the city learns the amount, not the city.
            if let Event::BarbarianCampCleared {
                by: recipient,
                food: Some(reward),
                ..
            }
            | Event::TilePillaged {
                raider: recipient,
                food: Some(reward),
                ..
            } = &mut event
                && !teammates.contains(recipient)
                && reward.city.is_some_and(|c| !cities.contains(&c))
            {
                reward.city = None;
            }
            // "From where?" only as far as the team saw: a shot from the fog keeps its attacker
            // but not the tile it came from.
            if let Event::Battle {
                attacker,
                attacker_owner,
                attacker_at,
                ..
            } = &mut event
                && !teammates.contains(attacker_owner)
                && !attacker
                    .unit()
                    .is_some_and(|unit| observed_units.contains(&unit))
                && attacker_at.is_some_and(|h| !at(h))
            {
                *attacker_at = None;
            }
            // City overflow (#5155): hide `garrison_loss` unless the viewer's team owns the city
            // or saw the city's tile, so an attacker's team that could not see the city does not
            // learn a garrison is there.
            if let Event::Battle {
                defender,
                at: pos,
                garrison_loss,
                ..
            } = &mut event
                && *garrison_loss > 0
                && !at(*pos)
                && !matches!(defender, Defender::City { owner, .. } if teammates.contains(owner))
            {
                *garrison_loss = 0;
            }
            Some(match decisive.get(&i) {
                Some(ended) => VisibleEvent::Decisive(DecisiveEvent {
                    decisive: ended.clone(),
                    event,
                }),
                None => VisibleEvent::Complete(event),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Who the report of each team credits, over raw event orders (the full log, before any fog).
    #[test]
    fn only_the_last_city_loss_before_an_elimination_is_decisive() {
        let (a, mate, b, c) = (PlayerId(0), PlayerId(1), PlayerId(2), PlayerId(3));
        let raze = |city, from, by, ordered: bool| -> Event {
            serde_json::from_value(serde_json::json!({
                "type": "CityRazed", "city": city, "from": from, "by": by, "at": {"q": 1, "r": 1},
                "ordered": ordered,
            }))
            .unwrap()
        };
        let sack = |city, from, by| raze(city, from, by, false);
        let out = |player| Event::PlayerEliminated { player, rebels: 0 };
        let sale = Event::CityBought {
            city: CityId(9),
            buyer: a,
            seller: b,
            paid: 5,
        };
        let team = BTreeSet::from([a, mate]);
        let marked =
            |events: &[Event]| Vec::from_iter(decisive_losses(events, &team, false).into_keys());
        assert_eq!(marked(&[sack(1, b, a), out(b)]), [0]);
        assert_eq!(
            marked(&[sack(1, b, mate), out(b)]),
            [0],
            "a teammate's blow"
        );
        assert!(marked(&[sack(1, b, a), sack(2, b, c), out(b)]).is_empty());
        assert_eq!(marked(&[sack(2, b, c), sack(1, b, a), out(b)]), [1]);
        assert_eq!(
            marked(&[sack(1, b, a), sack(2, c, b), sack(3, c, mate), out(b)]),
            [0],
            "another empire's losses do not count"
        );
        let captured = Event::CityCaptured {
            food: None,
            city: CityId(1),
            from: b,
            to: a,
            bounty: None,
        };
        assert!(
            marked(&[captured, out(b)]).is_empty(),
            "a capture only occupies"
        );
        assert!(
            marked(&[sack(1, b, PlayerId::BARBARIAN), out(b)]).is_empty(),
            "Barbarians"
        );
        assert!(marked(&[sack(1, b, a), sale, out(b)]).is_empty(), "a sale");
        assert!(
            marked(&[sack(1, b, a), raze(2, c, b, true), out(b)]).is_empty(),
            "its own raze of a city it took from someone else"
        );
        assert_eq!(
            marked(&[sack(1, b, a), raze(2, b, c, true), out(b)]),
            [0],
            "a raze of a city it had already lost"
        );
        assert!(marked(&[sack(1, b, a)]).is_empty(), "it lives on");
        assert!(marked(&[out(b), sack(1, b, a)]).is_empty());
        assert!(marked(&[sack(1, a, mate), out(a)]).is_empty(), "own team");
        assert_eq!(
            marked(&[sack(1, c, a), sack(2, b, mate), out(b), out(c)]),
            [0, 1],
            "two at once"
        );
    }

    /// In an all-war benchmark the capture of its last city ends an empire, and its captor is
    /// credited.
    #[test]
    fn a_last_capture_ends_an_empire_and_is_credited_in_an_all_war_game() {
        use crate::rules::{
            resolve_turn,
            test_support::{city, game, goto, hex, no_orders, unit},
        };
        let (a, b) = (PlayerId(0), PlayerId(1));
        let mut s = game(&[0, 1, 2]);
        s.setup.legacy_all_war = true;
        s.diplomacy = None;
        city(&mut s, 0, hex(1, 1), 3);
        let last = city(&mut s, 1, hex(6, 5), 3);
        city(&mut s, 2, hex(1, 8), 3);
        s.cities.get_mut(&last).unwrap().hp = 0;
        let army = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
        goto(&mut s, army, hex(6, 5));
        let (next, events) = resolve_turn(&s, &no_orders());
        assert_eq!(next.cities[&last].owner, a);
        assert!(!next.player(b).alive);
        let blow = events
            .iter()
            .position(|e| matches!(e, Event::CityCaptured { city, .. } if *city == last))
            .unwrap();
        assert_eq!(final_blow(&events, b, true), Some((blow, a)));
        let marked = |viewer| {
            let (before, after) = (
                event_visibility_view(&s, viewer),
                event_visibility_view(&next, viewer),
            );
            visible_events(&events, &before, &after)
                .into_iter()
                .filter_map(|e| match e {
                    VisibleEvent::Decisive(d) => Some(d.decisive),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(marked(a), [vec![b]]);
        assert!(marked(b).is_empty() && marked(PlayerId(2)).is_empty());
    }

    /// The marker reaches the credited team only; every other report keeps its bytes, and an unmarked event still
    /// reads as a whole one.
    #[test]
    fn the_decisive_marker_is_private_to_the_credited_team_and_survives_json() {
        let setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(48, 32, Terrain::Grassland));
        // Two humans on a team, and two rival empires apart.
        let (a, b) = (PlayerId(0), PlayerId(2));
        let c = state
            .players
            .iter()
            .find(|p| p.team != state.player(a).team && p.team != state.player(b).team)
            .map(|p| p.id)
            .expect("a third team");
        for (i, p) in [a, b, c].into_iter().enumerate() {
            crate::view::tests::add_city(&mut state, p, Hex::new(8 + 12 * i as i32, 10), 1);
        }
        update_explored(&mut state);
        let far = state.cities.values().find(|x| x.owner == b).unwrap().id;
        let near = state.cities.values().find(|x| x.owner == a).unwrap().id;
        let take = |city, to| Event::CityCaptured {
            food: None,
            city,
            from: b,
            to,
            bounty: None,
        };
        let out = Event::PlayerEliminated {
            player: b,
            rebels: 0,
        };
        let fell = Event::CapitalFell {
            player: b,
            captor: a,
            capital: near,
            cities: Vec::new(),
            camps: false,
        };
        let won = vec![take(near, a), fell, out.clone()];
        let plain = |events: &[Event]| serde_json::to_string(events).unwrap();
        // The capture happens in front of the third empire, which is told of it without the marker.
        let beside = Hex::new(10, 10);
        spawn_unit(&mut state, c, UnitKind::Scout, beside);
        // A fallen player's teammate can live on: it is no more told than anyone else.
        let kin = state
            .players
            .iter()
            .find(|p| ![a, b, c].contains(&p.id) && p.team != state.player(a).team)
            .map(|p| p.id)
            .expect("a fourth empire");
        state.player_mut(kin).team = state.player(b).team;
        let mate = PlayerId(1);
        state.player_mut(mate).team = state.player(a).team;
        update_explored(&mut state);
        let told = |events: &[Event], p| {
            let view = player_view(&state, p);
            serde_json::to_string(&visible_events(events, &view, &view)).unwrap()
        };
        let sacked = |city, by, q| Event::CityRazed {
            food: None,
            city,
            from: b,
            by,
            at: Hex::new(q, 10),
            original_capital: false,
            sack_gold: None,
            camp: None,
            ordered: false,
            occupied: false,
            legal: None,
        };
        for blow in [won.clone(), vec![sacked(near, mate, 8), out.clone()]] {
            for p in [a, mate] {
                let told = told(&blow, p);
                assert_eq!(told.matches(r#""decisive":[2]"#).count(), 1, "{told}");
            }
            for p in [b, kin, c] {
                assert_eq!(told(&blow, p), plain(&blow), "player {}", p.0);
            }
        }
        // The rival's blow lands out of our sight: our report shows only our sack, and must not credit it.
        let lost = [sacked(near, a, 8), sacked(far, c, 20), out];
        let ours = told(&lost, a);
        assert_eq!(ours.matches("CityRazed").count(), 1, "{ours}");
        assert!(!ours.contains("decisive"));

        let back: Vec<VisibleEvent> = serde_json::from_str(&told(&won, a)).unwrap();
        assert!(matches!(back[0], VisibleEvent::Decisive(_)));
        assert!(matches!(
            back[0].as_event(),
            Some(Event::CityCaptured { .. })
        ));
        assert!(matches!(back[2], VisibleEvent::Complete(_)));
        assert_eq!(serde_json::to_string(&back).unwrap(), told(&won, a));
    }
    use crate::{
        BuildingKind, CityId, Faction, GameSetup, Hex, PlayerId, TechId, Terrain, UnitKind,
        events::Defender,
        game::{blank_game, spawn_unit},
        player_view,
        state::Map,
        visibility::update_explored,
    };

    #[test]
    fn enemy_movement_redacts_hidden_endpoints_and_drops_steps_behind_fog() {
        let setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(48, 32, Terrain::Grassland));
        crate::view::tests::add_city(&mut state, PlayerId(0), Hex::new(20, 20), 1);
        crate::view::tests::add_city(&mut state, PlayerId(2), Hex::new(30, 5), 1);
        spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, Hex::new(5, 5));
        let enemy = spawn_unit(&mut state, PlayerId(2), UnitKind::Scout, Hex::new(7, 5));
        update_explored(&mut state);
        let before = player_view(&state, PlayerId(0));
        let (state, events) = crate::resolve_turn(
            &state,
            &[(
                PlayerId(2),
                vec![crate::Order::MoveUnit {
                    unit: enemy,
                    to: Hex::new(10, 5),
                }],
            )]
            .into(),
        );
        let after = player_view(&state, PlayerId(0));
        assert_eq!(state.units[&enemy].pos, Hex::new(10, 5));
        assert!(!after.units.iter().any(|u| u.id == enemy));
        let raw = serde_json::to_value(visible_events(&events, &before, &after)).unwrap();
        let moves: Vec<_> = raw
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"] == "UnitMoved")
            .collect();
        assert_eq!(
            moves.len(),
            1,
            "a previously seen actor cannot reveal later hidden steps"
        );
        assert_eq!(moves[0]["from"], serde_json::json!({"q": 7, "r": 5}));
        assert!(moves[0]["to"].is_null());

        let entering = Event::UnitMoved {
            unit: enemy,
            owner: PlayerId(2),
            from: Hex::new(8, 5),
            to: Hex::new(7, 5),
        };
        let blocked = Event::MoveBlocked {
            unit: enemy,
            owner: PlayerId(2),
            at: Hex::new(7, 5),
            toward: Hex::new(10, 5),
            reason: "enemy in the way".into(),
        };
        let raw =
            serde_json::to_value(visible_events(&[entering, blocked], &before, &after)).unwrap();
        assert!(raw[0]["from"].is_null());
        assert_eq!(raw[0]["to"], serde_json::json!({"q": 7, "r": 5}));
        assert!(raw[1]["toward"].is_null());
    }

    #[test]
    fn a_sacks_gold_is_public_to_every_empire_that_sees_the_city_fall() {
        let setup = GameSetup::standard(7, [Faction::India, Faction::Celts]);
        let mut state = blank_game(&setup, Map::new(48, 32, Terrain::Grassland));
        let pos = Hex::new(5, 5);
        spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, pos);
        update_explored(&mut state);
        let view = player_view(&state, PlayerId(0));
        let sack = |from: u8, by: u8, ordered: bool| Event::CityRazed {
            food: None,
            city: CityId(9),
            from: PlayerId(from),
            by: PlayerId(by),
            at: pos,
            original_capital: false,
            sack_gold: Some(1_230),
            camp: Some(Hex::new(6, 5)),
            ordered,
            occupied: false,
            legal: None,
        };
        let field = |events: &Vec<VisibleEvent>, name: &str| {
            serde_json::to_value(events).unwrap()[0].get(name).cloned()
        };
        // The victim, the captor and a third empire that sees the city fall all read the same
        // Gold (population times 30 is public math) and the camp's tile.
        for (from, by, ordered) in [(0, 2, false), (2, 0, false), (2, 3, false), (2, 3, true)] {
            let events = visible_events(&[sack(from, by, ordered)], &view, &view);
            assert_eq!(events.len(), 1);
            assert_eq!(field(&events, "sack_gold"), Some(serde_json::json!(1_230)));
            assert!(field(&events, "camp").is_some());
            assert_eq!(field(&events, "tech"), None);
        }
    }

    #[test]
    fn wake_notices_are_private_even_when_an_enemy_can_see_the_sleeper() {
        let setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(48, 32, Terrain::Grassland));
        let pos = Hex::new(5, 5);
        let sleeper = spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, pos);
        spawn_unit(&mut state, PlayerId(2), UnitKind::Scout, Hex::new(6, 5));
        update_explored(&mut state);
        let events = vec![Event::UnitAwakened {
            unit: sleeper,
            owner: PlayerId(0),
            unit_kind: UnitKind::Spearman,
            at: pos,
        }];
        for player in [PlayerId(0), PlayerId(1), PlayerId(2)] {
            let view = player_view(&state, player);
            assert_eq!(
                visible_events(&events, &view, &view).len(),
                usize::from(player != PlayerId(2))
            );
        }
    }

    #[test]
    fn heal_notices_reach_only_the_owners_team() {
        let setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(48, 32, Terrain::Grassland));
        let pos = Hex::new(5, 5);
        let healer = spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, pos);
        spawn_unit(&mut state, PlayerId(2), UnitKind::Scout, Hex::new(6, 5));
        update_explored(&mut state);
        let events = vec![
            Event::UnitHealed {
                unit: healer,
                owner: PlayerId(0),
                unit_kind: UnitKind::Spearman,
                at: pos,
            },
            Event::HealStopped {
                unit: healer,
                owner: PlayerId(0),
                unit_kind: UnitKind::Spearman,
                at: pos,
            },
        ];
        for player in [PlayerId(0), PlayerId(1), PlayerId(2)] {
            let view = player_view(&state, player);
            assert_eq!(
                visible_events(&events, &view, &view).len(),
                if player == PlayerId(2) { 0 } else { 2 },
                "{player:?}"
            );
        }
    }

    #[test]
    fn a_previously_seen_enemy_does_not_reveal_hidden_encounters() {
        let setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(48, 32, Terrain::Grassland));
        spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, Hex::new(5, 5));
        let enemy = spawn_unit(&mut state, PlayerId(2), UnitKind::Scout, Hex::new(7, 5));
        update_explored(&mut state);
        let before = player_view(&state, PlayerId(0));
        let hidden = Hex::new(10, 5);
        state.units.get_mut(&enemy).unwrap().pos = hidden;
        update_explored(&mut state);
        let after = player_view(&state, PlayerId(0));
        let owner = PlayerId(2);
        let events = vec![
            Event::MoveBlocked {
                unit: enemy,
                owner,
                at: hidden,
                toward: Hex::new(11, 5),
                reason: "enemy in the way".into(),
            },
            Event::Bounce {
                units: vec![enemy],
                tile: hidden,
            },
            Event::RuinExplored {
                unit: enemy,
                owner,
                at: hidden,
                reward: crate::events::RuinReward::Science {
                    amount: 25,
                    research: None,
                },
            },
            Event::UnitDestroyed {
                unit: enemy,
                owner,
                unit_kind: UnitKind::Scout,
                at: hidden,
                unit_name: None,
            },
            Event::SettlerCaptured {
                unit: enemy,
                from: owner,
                to: PlayerId(3),
                at: hidden,
            },
            Event::Battle {
                attacker: enemy.into(),
                attacker_owner: owner,
                defender: Defender::City {
                    city: CityId(90),
                    owner: PlayerId(3),
                },
                at: hidden,
                attacker_at: Some(hidden),
                attacker_strength: Default::default(),
                defender_strength: Default::default(),
                damage_to_attacker: 10,
                damage_to_defender: 10,
                attacker_roll: 100,
                defender_roll: 100,
                attacker_hp_after: 90,
                defender_hp_after: 90,
                ranged: false,
                meeting: false,
                air_strike: false,
                defender_leaving: false,
                support_shared: 0,
                support_reply: 0,
                garrison_loss: 0,
            },
        ];
        assert!(visible_events(&events, &before, &after).is_empty());
    }

    #[test]
    fn includes_pre_and_post_sight_team_events_and_globals() {
        let setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(48, 32, Terrain::Grassland));
        let origin = Hex::from_offset(5, 5);
        let destination = Hex::from_offset(25, 20);
        let own = spawn_unit(&mut state, PlayerId(0), UnitKind::Scout, origin);
        let enemy = spawn_unit(&mut state, PlayerId(2), UnitKind::Spearman, origin);
        update_explored(&mut state);
        let before = player_view(&state, PlayerId(0));
        state.units.get_mut(&own).unwrap().pos = destination;
        state.units.remove(&enemy);
        update_explored(&mut state);
        let after = player_view(&state, PlayerId(0));
        assert!(!after.tile(origin).unwrap().visible);
        assert!(!before.tile(destination).unwrap().visible);

        let pre = Event::UnitDestroyed {
            unit: enemy,
            owner: PlayerId(2),
            unit_kind: UnitKind::Spearman,
            at: origin,
            unit_name: None,
        };
        let post = Event::CityFounded {
            city: CityId(90),
            owner: PlayerId(2),
            name: "Seen after".into(),
            at: destination,
            veteran: false,
        };
        let actor = Event::UnitDisbanded {
            unit: enemy,
            owner: PlayerId(2),
            reason: "seen before".into(),
        };
        let battle = Event::Battle {
            attacker: own.into(),
            attacker_owner: PlayerId(0),
            defender: Defender::Unit {
                unit: enemy,
                owner: PlayerId(2),
                unit_kind: UnitKind::Spearman,
            },
            at: origin,
            attacker_at: Some(destination),
            attacker_strength: Default::default(),
            defender_strength: Default::default(),
            damage_to_attacker: 10,
            damage_to_defender: 10,
            attacker_roll: 100,
            defender_roll: 100,
            attacker_hp_after: 90,
            defender_hp_after: 90,
            air_strike: false,
            defender_leaving: false,
            support_shared: 0,
            support_reply: 0,
            garrison_loss: 0,
            ranged: false,
            meeting: false,
        };
        let global = Event::GreatWorkLost {
            player: PlayerId(7),
            of: PlayerId(6),
            building: BuildingKind::GreatLibrary,
        };
        let teammate = Event::TechResearched {
            player: PlayerId(1),
            tech: TechId::BronzeWorking,
        };
        let hidden = Event::CityFounded {
            city: CityId(91),
            owner: PlayerId(3),
            name: "Hidden".into(),
            at: Hex::from_offset(40, 2),
            veteran: false,
        };
        let research = Event::TechResearched {
            player: PlayerId(2),
            tech: TechId::BronzeWorking,
        };
        let expected = vec![
            pre,
            post,
            battle,
            global,
            teammate,
            Event::ResearchQueueAdvanced {
                player: PlayerId(1),
                next: Some(TechId::Writing),
            },
            Event::ResearchQueueAdvanced {
                player: PlayerId(0),
                next: None,
            },
        ];
        let mut events = expected.clone();
        events.extend([
            hidden,
            research,
            actor,
            Event::ResearchQueueAdvanced {
                player: PlayerId(2),
                next: None,
            },
        ]);
        assert_eq!(
            serde_json::to_value(visible_events(&events, &before, &after)).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
    }

    #[test]
    fn a_shot_from_the_fog_keeps_its_attacker_but_not_where_it_stood() {
        let setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(48, 32, Terrain::Grassland));
        let target_at = Hex::from_offset(5, 5);
        let own = spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, target_at);
        update_explored(&mut state);
        let view = player_view(&state, PlayerId(0));
        let near = Hex::from_offset(6, 5);
        let fog = Hex::from_offset(30, 20);
        assert!(view.tile(near).unwrap().visible);
        assert!(!view.tile(fog).unwrap().visible);
        let shot = |owner: PlayerId, from: Hex| Event::Battle {
            attacker: crate::UnitId(900).into(),
            attacker_owner: owner,
            defender: Defender::Unit {
                unit: own,
                owner: PlayerId(0),
                unit_kind: UnitKind::Spearman,
            },
            at: target_at,
            attacker_at: Some(from),
            attacker_strength: Default::default(),
            defender_strength: Default::default(),
            damage_to_attacker: 0,
            damage_to_defender: 20,
            attacker_roll: 100,
            defender_roll: 0,
            attacker_hp_after: 100,
            defender_hp_after: 80,
            ranged: true,
            meeting: false,
            air_strike: false,
            defender_leaving: false,
            support_shared: 0,
            support_reply: 0,
            garrison_loss: 0,
        };
        let events = [
            shot(PlayerId(2), fog),
            shot(PlayerId(2), near),
            shot(PlayerId(1), fog),
        ];
        let raw = serde_json::to_value(visible_events(&events, &view, &view)).unwrap();
        assert_eq!(
            raw.as_array().unwrap().len(),
            3,
            "the hit itself is always reported"
        );
        assert!(
            raw[0].get("attacker_at").is_none(),
            "an enemy firing from unseen tiles: no position"
        );
        assert_eq!(raw[0]["attacker_owner"], serde_json::json!(2));
        assert_eq!(
            raw[1]["attacker_at"],
            serde_json::to_value(near).unwrap(),
            "a seen attacker tile is kept"
        );
        assert_eq!(
            raw[2]["attacker_at"],
            serde_json::to_value(fog).unwrap(),
            "a teammate's position is always known"
        );
    }

    /// Rules 144: a no-Gold empire's camp or pillage Food names its receiving city. A rival who
    /// sees the camp or tile learns the amount but not a city it cannot see now (unknown or only
    /// remembered); the recipient's team keeps the city.
    #[test]
    fn a_food_reward_hides_its_city_from_rivals_who_cannot_see_it() {
        let mut state = crate::new_game(&GameSetup::standard(
            7,
            [Faction::India, Faction::Byzantium],
        ));
        let city = state.cities_of(PlayerId(2)).next().unwrap().clone();
        // Player 0 remembers this city but has no sight of it now.
        let idx = state.map.index(city.pos).unwrap();
        state.players[0].explored.set(idx);
        let len = state.map.len();
        let tile_owner = state.map.tiles[idx].owner;
        let memory = &mut state.players[0].tile_memory;
        memory.resize(len, None);
        memory[idx] = Some(crate::state::TileMemory {
            owner: tile_owner,
            ruin: false,
            improved: false,
            terrain_improvement: None,
            pillaged: false,
            city: Some(crate::state::CityMemory::from(&city)),
        });
        let seen = state
            .units
            .values()
            .find(|u| u.owner == PlayerId(0))
            .unwrap()
            .pos;
        let view = player_view(&state, PlayerId(0));
        assert!(view.cities.iter().any(|c| c.id == city.id && !c.visible));
        assert!(view.tile(seen).unwrap().visible);
        let reward = |c: CityId| crate::events::FoodReward {
            city: Some(c),
            food: 50,
        };
        let events = [
            Event::BarbarianCampCleared {
                camp: 1,
                at: seen,
                by: PlayerId(2),
                unit: Some(crate::UnitId(900)),
                gold: 0,
                bombed: false,
                food: Some(reward(city.id)),
            },
            Event::TilePillaged {
                raider: PlayerId(2),
                unit: crate::UnitId(900),
                unit_kind: UnitKind::Horseman,
                owner: PlayerId(0),
                city: None,
                at: seen,
                improvement: crate::types::ImprovementKind::Mine,
                gold: 0,
                healed: 0,
                food: Some(reward(CityId(999))),
            },
        ];
        let raw = serde_json::to_value(visible_events(&events, &view, &view)).unwrap();
        assert_eq!(
            raw.as_array().unwrap().len(),
            2,
            "both actions stay visible"
        );
        for e in raw.as_array().unwrap() {
            assert_eq!(
                e["food"],
                serde_json::json!({ "food": 50 }),
                "amount kept, city hidden: {e}"
            );
        }
        // The recipient's own team sees the city.
        let own = player_view(&state, PlayerId(2));
        let raw = serde_json::to_value(visible_events(&events, &own, &own)).unwrap();
        assert_eq!(
            raw[0]["food"]["city"],
            serde_json::to_value(city.id).unwrap()
        );
        assert_eq!(raw[1]["food"]["city"], serde_json::json!(999));
    }

    #[test]
    fn explored_enemy_cities_do_not_make_growth_public() {
        let state = crate::new_game(&GameSetup::standard(
            7,
            [Faction::India, Faction::Byzantium],
        ));
        let mut state = state;
        let city = state.cities_of(PlayerId(2)).next().unwrap().clone();
        // Player 0 saw this city once (fog memory), but has no unit in sight of it now.
        let idx = state.map.index(city.pos).unwrap();
        state.players[0].explored.set(idx);
        let len = state.map.len();
        let tile_owner = state.map.tiles[idx].owner;
        let memory = &mut state.players[0].tile_memory;
        memory.resize(len, None);
        memory[idx] = Some(crate::state::TileMemory {
            owner: tile_owner,
            ruin: false,
            improved: false,
            terrain_improvement: None,
            pillaged: false,
            city: Some(crate::state::CityMemory::from(&city)),
        });
        state
            .units
            .retain(|_, u| u.owner != PlayerId(0) && u.owner != PlayerId(1));
        let view = player_view(&state, PlayerId(0));
        assert!(view.cities.iter().any(|c| c.id == city.id && !c.visible));
        let event = Event::CityGrew {
            city: city.id,
            owner: city.owner,
            population: 2,
        };
        assert!(visible_events(&[event], &view, &view).is_empty());
    }

    #[test]
    fn a_bought_tile_is_visible_to_its_owner_but_not_to_a_rival_who_cannot_see_it() {
        let state = crate::new_game(&GameSetup::standard(
            7,
            [Faction::India, Faction::Byzantium],
        ));
        let city = state.cities_of(PlayerId(0)).next().unwrap().clone();
        let tile = city.pos.ring(2)[0];
        let event = Event::TileBought {
            city: city.id,
            owner: PlayerId(0),
            tile,
            gold: 50,
        };
        let mine = player_view(&state, PlayerId(0));
        let theirs = player_view(&state, PlayerId(2));
        assert_eq!(
            visible_events(std::slice::from_ref(&event), &mine, &mine).len(),
            1
        );
        assert!(visible_events(&[event], &theirs, &theirs).is_empty());
    }

    /// Every order of four units at the edge of one empire's sight. Its report may name a tile only
    /// if its team sees that tile before or after the turn, and an enemy's move or block only for a
    /// unit it sees then. What enemies do entirely out of sight must not change the report at all.
    #[test]
    fn no_order_near_the_edge_of_sight_leaks_into_the_report() {
        use crate::rules::test_support::{city, hex, unit, war_game};
        use std::collections::HashMap;
        fn hexes(v: &serde_json::Value, out: &mut Vec<Hex>) {
            match v {
                serde_json::Value::Object(o) => {
                    if let (Some(q), Some(r)) = (o.get("q"), o.get("r")) {
                        out.push(Hex::new(
                            q.as_i64().unwrap() as i32,
                            r.as_i64().unwrap() as i32,
                        ));
                    }
                    o.values().for_each(|v| hexes(v, out));
                }
                serde_json::Value::Array(a) => a.iter().for_each(|v| hexes(v, out)),
                _ => {}
            }
        }
        let me = PlayerId(0);
        let mut unseen_turns = 0;
        let mut seen_moves = 0;
        use UnitKind::{Archer, Horseman, Spearman};
        // Two enemies of one empire and one of another, by column, and the last one's health.
        // Sight ends at column 9.
        for (kinds, cols, hp) in [
            ([Spearman, Horseman, Spearman], [10, 12, 13], 100),
            ([Archer, Spearman, Horseman], [10, 12, 13], 100),
            // The nearest starts in sight.
            ([Horseman, Spearman, Horseman], [9, 12, 13], 100),
            // It can be blocked by its friend out of sight, who can kill the other unseen.
            ([Spearman, Spearman, Spearman], [9, 10, 11], 5),
        ] {
            let mut s = war_game(
                7,
                24,
                16,
                &[(Faction::India, 0), (Faction::Rome, 1), (Faction::Egypt, 2)],
            );
            for (p, h) in [(0, hex(1, 1)), (1, hex(22, 1)), (2, hex(22, 14))] {
                city(&mut s, p, h, 2);
            }
            // A fallen city in the fog, for the other two to fight over.
            let fallen = city(&mut s, 1, hex(12, 8), 2);
            s.cities.get_mut(&fallen).unwrap().hp = 0;
            let own = unit(&mut s, 0, UnitKind::Spearman, hex(7, 8));
            let others = [
                unit(&mut s, 1, kinds[0], hex(cols[0], 8)),
                unit(&mut s, 1, kinds[1], hex(cols[1], 8)),
                unit(&mut s, 2, kinds[2], hex(cols[2], 8)),
            ];
            s.units.get_mut(&others[2]).unwrap().hp = hp;
            update_explored(&mut s);
            let before = player_view(&s, me);
            let in_view = |id| before.units.iter().any(|u| u.id == id);
            assert_eq!(others.map(in_view), cols.map(|c| c <= 9));
            let units = [own, others[0], others[1], others[2]];
            let mut quiet: HashMap<usize, (usize, String)> = HashMap::new();
            for code in 0..7usize.pow(4) {
                let mut left = code;
                let mut orders: BTreeMap<PlayerId, Vec<crate::Order>> = BTreeMap::new();
                for id in units {
                    let (dir, u) = (left % 7, &s.units[&id]);
                    left /= 7;
                    if dir < 6 {
                        orders
                            .entry(u.owner)
                            .or_default()
                            .push(crate::Order::MoveUnit {
                                unit: id,
                                to: u.pos.neighbor(dir),
                            });
                    }
                }
                let (mut next, events) = crate::rules::resolve_tactical_turn(&s, &orders);
                update_explored(&mut next);
                let after = player_view(&next, me);
                let at = |h: Hex| {
                    before.tile(h).is_some_and(|t| t.visible)
                        || after.tile(h).is_some_and(|t| t.visible)
                };
                let seen: BTreeSet<UnitId> = before
                    .units
                    .iter()
                    .chain(&after.units)
                    .map(|u| u.id)
                    .collect();
                let report =
                    serde_json::to_value(visible_events(&events, &before, &after)).unwrap();
                for e in report.as_array().unwrap() {
                    let mut named = Vec::new();
                    hexes(e, &mut named);
                    assert!(
                        named.iter().all(|h| at(*h)),
                        "orders {orders:?}: a tile out of sight is named: {e}"
                    );
                    if matches!(e["type"].as_str(), Some("UnitMoved" | "MoveBlocked")) {
                        let id = UnitId(e["unit"].as_u64().unwrap() as _);
                        assert!(seen.contains(&id), "orders {orders:?}: an unseen unit: {e}");
                        seen_moves += usize::from(id != own);
                    }
                }
                // Did everything the others did happen out of sight?
                let mut touched = Vec::new();
                for e in &events {
                    let raw = serde_json::to_value(e).unwrap();
                    if raw["owner"] != serde_json::json!(0) {
                        hexes(&raw, &mut touched);
                    }
                }
                let hidden = touched.iter().all(|h| !at(*h))
                    && others.iter().all(|u| {
                        !at(s.units[u].pos) && next.units.get(u).is_none_or(|u| !at(u.pos))
                    });
                if hidden {
                    unseen_turns += 1;
                    let now = report.to_string();
                    let first = quiet.entry(code % 7).or_insert_with(|| (code, now.clone()));
                    assert_eq!(
                        first.1, now,
                        "enemy orders out of sight changed the report (codes {} and {code}): {events:#?}",
                        first.0
                    );
                }
            }
        }
        assert!(
            unseen_turns > 500 && seen_moves > 500,
            "{unseen_turns} unseen turns, {seen_moves} seen moves"
        );
    }

    #[test]
    fn support_numbers_reach_attacker_without_revealing_unseen_supporter_and_stay_hidden_from_unseeing_third_party()
     {
        use crate::rules::test_support::{
            city, goto, hex, no_orders, resolve_units, unit, war_game,
        };
        // Three teams: P0 attacks P1's city at (10, 8); P1's supporter stands behind Forest
        let mut s = war_game(
            7,
            24,
            16,
            &[(Faction::India, 0), (Faction::Rome, 1), (Faction::Egypt, 2)],
        );
        city(&mut s, 0, hex(1, 1), 2);
        let c = city(&mut s, 1, hex(10, 8), 2);
        s.cities.get_mut(&c).unwrap().hp = 0;
        city(&mut s, 2, hex(22, 14), 2);
        // Put Forest on (10, 8) and (11, 8) so P0's Spearman at (9, 8) sees (10, 8) but NOT (11, 8).
        s.map.get_mut(hex(10, 8)).unwrap().terrain = Terrain::Forest;
        s.map.get_mut(hex(11, 8)).unwrap().terrain = Terrain::Forest;
        let _g = unit(&mut s, 1, UnitKind::Spearman, hex(10, 8));
        let sup = unit(&mut s, 1, UnitKind::Pikeman, hex(11, 8));
        let atk = unit(&mut s, 0, UnitKind::Spearman, hex(9, 8));
        goto(&mut s, atk, hex(10, 8));
        goto(&mut s, sup, hex(10, 8));
        update_explored(&mut s);
        let before_p0 = player_view(&s, PlayerId(0));
        let before_p2 = player_view(&s, PlayerId(2));
        assert!(before_p0.tile(hex(10, 8)).unwrap().visible);
        assert!(
            !before_p0.tile(hex(11, 8)).unwrap().visible,
            "supporter's tile is hidden from attacker"
        );
        let (mut next, events) = resolve_units(&s, &no_orders());
        update_explored(&mut next);
        let after_p0 = player_view(&next, PlayerId(0));
        let after_p2 = player_view(&next, PlayerId(2));
        assert!(!after_p0.tile(hex(11, 8)).unwrap().visible);

        // Attacker gets the Battle with support_shared and support_reply, and no supporter details.
        let p0_events = visible_events(&events, &before_p0, &after_p0);
        let p0_json = serde_json::to_value(&p0_events).unwrap();
        let battles: Vec<_> = p0_json
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"] == "Battle")
            .collect();
        assert_eq!(battles.len(), 1);
        assert_eq!(battles[0]["support_shared"], 1);
        assert!(battles[0]["support_reply"].as_i64().unwrap_or(0) > 0);
        let serialized = p0_json.to_string();
        assert!(
            !serialized.contains("Pikeman"),
            "supporter type must stay hidden: {serialized}"
        );
        assert!(
            !serialized.contains("\"q\":11"),
            "supporter tile must stay hidden: {serialized}"
        );
        assert!(
            !p0_events.iter().any(|e| matches!(
                e.as_event(),
                Some(Event::MoveBlocked { unit, .. }) if *unit == sup
            )),
            "supporter's own event must not leak"
        );

        // Third party who cannot see the battle gets nothing.
        let p2_events = visible_events(&events, &before_p2, &after_p2);
        assert!(
            !p2_events
                .iter()
                .any(|e| matches!(e.as_event(), Some(Event::Battle { .. }))),
            "player who cannot see the battle gets nothing"
        );
    }

    #[test]
    fn garrison_loss_is_hidden_from_attackers_team_without_sight_of_city() {
        let setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(48, 32, Terrain::Grassland));
        // P0 & P1 are team 0; P2 is team 1 (city owner); P4 is team 2 (onlooker seeing city);
        // P6 is team 3 (onlooker not seeing city).
        let city_hex = Hex::from_offset(10, 10);
        let city_id = crate::rules::test_support::city(&mut state, 2, city_hex, 3);
        let atk_unit = spawn_unit(
            &mut state,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(40, 25),
        );
        let _onlooker = spawn_unit(
            &mut state,
            PlayerId(4),
            UnitKind::Scout,
            Hex::from_offset(11, 10),
        );
        let _far = spawn_unit(
            &mut state,
            PlayerId(6),
            UnitKind::Scout,
            Hex::from_offset(45, 25),
        );
        update_explored(&mut state);

        // Views: P0 (attacker's team) does NOT see city_hex; P2 owns it; P4 sees it; P6 does not.
        let p0_blind = player_view(&state, PlayerId(0));
        assert!(!p0_blind.tile(city_hex).unwrap().visible);
        let p2_def = player_view(&state, PlayerId(2));
        let p4_seen = player_view(&state, PlayerId(4));
        assert!(p4_seen.tile(city_hex).unwrap().visible);
        let p6_far = player_view(&state, PlayerId(6));
        assert!(!p6_far.tile(city_hex).unwrap().visible);

        // Also build a view where P0 DOES see city_hex (normal attacker sight).
        let mut state_seeing = state.clone();
        spawn_unit(
            &mut state_seeing,
            PlayerId(0),
            UnitKind::Scout,
            Hex::from_offset(9, 10),
        );
        update_explored(&mut state_seeing);
        let p0_seen = player_view(&state_seeing, PlayerId(0));
        assert!(p0_seen.tile(city_hex).unwrap().visible);

        let battle = Event::Battle {
            attacker: atk_unit.into(),
            attacker_owner: PlayerId(0),
            defender: Defender::City {
                city: city_id,
                owner: PlayerId(2),
            },
            at: city_hex,
            attacker_at: Some(Hex::from_offset(9, 10)),
            attacker_strength: Default::default(),
            defender_strength: Default::default(),
            damage_to_attacker: 8,
            damage_to_defender: 45,
            attacker_roll: 100,
            defender_roll: 100,
            attacker_hp_after: 92,
            defender_hp_after: 0,
            ranged: false,
            air_strike: false,
            meeting: false,
            defender_leaving: false,
            support_shared: 0,
            support_reply: 0,
            garrison_loss: 11,
        };

        let check_loss = |view: &PlayerView| -> Option<serde_json::Value> {
            let vis = visible_events(std::slice::from_ref(&battle), view, view);
            let arr = serde_json::to_value(vis).unwrap();
            arr.as_array().unwrap().first().cloned()
        };

        // 1. Attacker who sees the city gets garrison_loss = 11.
        assert_eq!(check_loss(&p0_seen).unwrap()["garrison_loss"], 11);
        // 2. Defender who owns the city gets garrison_loss = 11.
        assert_eq!(check_loss(&p2_def).unwrap()["garrison_loss"], 11);
        // 3. Onlooker who sees the city gets garrison_loss = 11.
        assert_eq!(check_loss(&p4_seen).unwrap()["garrison_loss"], 11);
        // 4. Attacker's team who CANNOT see the city gets the Battle event with NO garrison_loss.
        let blind_ev = check_loss(&p0_blind).expect("attacker's team still gets the Battle");
        assert!(
            blind_ev.get("garrison_loss").is_none(),
            "garrison_loss must be stripped when attacker's team cannot see the city: {blind_ev}"
        );
        // 5. Onlooker who cannot see the city gets no Battle event at all.
        assert!(check_loss(&p6_far).is_none());
    }
}
