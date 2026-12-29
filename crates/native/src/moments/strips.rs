//! The turn's small news with a picture (`momentsForTurn` and `planMoments` in `app/src/celebrate/moments.ts`, `MomentStrip`
//! in `app/src/mobile/moments/PhoneMoment.tsx`): a city founded, taken or grown into something new, a camp cleared, a
//! ruin explored, a treaty signed. Each stands over the map for a few seconds and waits for nothing; the turn report has
//! every one of them.

use super::reveals::{painting, sightings, unclaimed};
use super::{Moment, STORY, empire};
use legatum_client::diplomacy::empire_name;
use legatum_client::pickers::item_name;
use legatum_client::report::{cap, with_the};
use legatum_core::diplomacy::{PeaceProposal, TreatyKind};
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::events::{RuinReward, TileContestRule};
use legatum_core::resources;
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Event, Faction, Hex, PlayerId, TeamId, UnitKind};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Strip {
    pub title: String,
    pub line: String,
    /// "good", "bad" or "neutral".
    pub tone: &'static str,
    /// Its picture, from the app's `public/terrain`.
    pub art: Option<String>,
    /// With no picture of its own: the people it is about ("Rome"), by their portrait.
    pub people: Option<String>,
    /// Where it happened: a tap shows it on the map.
    pub at: Option<Hex>,
    /// How long it stands (`DURATION` in `moments.ts`).
    pub ms: u32,
    /// A big one leads.
    #[serde(skip)]
    major: bool,
    /// The turn's events it tells, by their place: the turn's summary leaves those lines out.
    #[serde(skip)]
    told: Vec<usize>,
}

/// A turn's strips, and how many more the turn report has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Strips {
    pub shown: Vec<Strip>,
    pub more: usize,
}

impl Strips {
    /// The events the strips on screen tell.
    pub fn told(&self) -> Vec<usize> {
        self.shown.iter().flat_map(|s| s.told.clone()).collect()
    }
}

/// Whose it is, its title and line, its picture, its place, and whether it is a big one. A teammate's opens with their name.
type News = (PlayerId, String, String, Option<String>, Option<Hex>, bool);

fn vignette(name: &str) -> Option<String> {
    Some(format!("celebrations/moment-{name}-104.png"))
}

/// What a ruin gave (`ruinText`): the find's name, its reward, and whether it is a big one.
fn ruin(
    reward: &RuinReward,
    faction: Faction,
    city: impl Fn(CityId) -> String,
) -> (&'static str, String, bool) {
    let (title, mut gain, major) = match reward {
        RuinReward::Gold {
            amount, affordable, ..
        } => (
            "The buried hoard",
            format!("+{amount} Gold"),
            affordable.is_some(),
        ),
        RuinReward::Science { amount, research } => (
            "An archive still awake",
            format!("+{amount} stored Science"),
            research.as_ref().is_some_and(|r| r.completes),
        ),
        RuinReward::Population {
            city: at, amount, ..
        } => (
            "The last census",
            format!("+{amount} population in {}", city(*at)),
            true,
        ),
        RuinReward::FreeScout { .. } => (
            "The dormant sentinel",
            format!(
                "+1 free {}",
                legatum_core::data::unit_name_for(faction, UnitKind::Scout)
            ),
            true,
        ),
    };
    if faction == Faction::Athens {
        gain.push_str(" · +20 Science (Athens)");
    }
    (title, gain, major)
}

/// `tileBuyLostReason`: why the other city got the tile.
fn contest(rule: TileContestRule) -> &'static str {
    match rule {
        TileContestRule::Closer => "its city is closer",
        TileContestRule::Larger => "its city is just as close but larger",
        TileContestRule::Older => "its city is just as close and as large, but older",
        TileContestRule::PaidMore => "its city paid a higher price",
        TileContestRule::Draw => "a random draw broke an exact tie",
    }
}

/// `treatyMoment`: an offer between your team and another that was accepted, with the Gold its deal moved.
fn treaty(
    after: &PlayerView,
    events: &[VisibleEvent],
    i: usize,
    p: &PeaceProposal,
) -> Option<Strip> {
    let (from, to, kind) = (p.from, p.to, p.kind);
    let imposed = p.settlement.as_ref().is_some_and(|s| s.imposed);
    let on_us = imposed && after.team == to;
    let other = match after.team {
        t if t == from => to,
        t if t == to => from,
        _ => return None,
    };
    let them = after.players.iter().filter(|p| p.team == other);
    let lead = them.min_by_key(|p| p.id)?;
    let name = with_the(&empire_name(after, other));
    let mut told = vec![i];
    let ours = |p: PlayerId| after.team_of(p) == after.team;
    // "Your teammate: +40 Gold from Athens".
    let whose = |p: PlayerId| {
        if p == after.me { "" } else { "Your teammate: " }
    };
    let mut line = None;
    if let Some(VisibleEvent::Complete(Event::GoldGiven { from, to, amount })) = events.get(i + 1)
        && (ours(*from) || ours(*to))
    {
        told.push(i + 1);
        line = Some(if ours(*to) {
            format!("{}+{amount} Gold from {name}", whose(*to))
        } else {
            format!("{}−{amount} Gold to {name}", whose(*from))
        });
    }
    // The treaty's own event says the same thing in the report.
    let pair = |a: TeamId, b: TeamId| [a, b].contains(&other) && [a, b].contains(&after.team);
    let mut quiet_until = None;
    for (n, e) in events.iter().enumerate().skip(i + 1) {
        let Some(e) = e.as_event() else {
            continue;
        };
        let same = match e {
            Event::PeaceEstablished { relation } if kind == TreatyKind::Peace => {
                let same = pair(relation.a, relation.b);
                if same && quiet_until.is_none() {
                    quiet_until = Some(relation.guarantee_until.saturating_sub(1));
                }
                same
            }
            Event::TreatyActivated { relation } if kind == TreatyKind::Alliance => {
                pair(relation.a, relation.b)
            }
            Event::BordersOpened { a, b, .. } if kind == TreatyKind::OpenBorders => pair(*a, *b),
            _ => false,
        };
        if same {
            told.push(n);
        }
    }
    let line = line.unwrap_or_else(|| match (kind, quiet_until) {
        _ if on_us => "All your cities were occupied, so you couldn’t refuse.".into(),
        (TreatyKind::Peace, Some(turn)) => format!("No War between you through turn {turn}."),
        (TreatyKind::Peace, None) => "The war between you is over.".into(),
        (TreatyKind::Alliance, _) => {
            "You defend each other, share sight and cross each other’s borders.".into()
        }
        (TreatyKind::OpenBorders, _) => "Your units may enter each other’s land.".into(),
        (TreatyKind::Trade, _) => "Trade terms are now active.".into(),
    });
    let treaty = match kind {
        TreatyKind::Peace => "Peace",
        TreatyKind::Alliance => "Alliance",
        TreatyKind::OpenBorders => "Open Borders",
        TreatyKind::Trade => "Trade deal",
    };
    Some(Strip {
        title: match (imposed, on_us) {
            (true, true) => format!("Peace imposed by {name}"),
            (true, false) => format!("Peace imposed on {name}"),
            _ => format!("{treaty} with {name}"),
        },
        line,
        tone: "good",
        art: None,
        people: Some(format!("{:?}", lead.faction)),
        at: None,
        ms: 0,
        major: kind == TreatyKind::Alliance,
        told,
    })
}

/// The turn's strips. `plates` are the moments the same turn shows: together they tell three things at most (two
/// beside a new Age), so what does not fit is only in the turn report.
pub fn strips(
    before: &PlayerView,
    after: &PlayerView,
    events: &[VisibleEvent],
    plates: &[Moment],
) -> Strips {
    let mine = |p: PlayerId| p == after.me;
    let team = |p: PlayerId| !p.is_barbarian() && after.team_of(p) == after.team;
    if after.finished || !after.players.iter().any(|p| p.id == after.me && p.alive) {
        return Strips::default();
    }
    let seen = |id: CityId| {
        let known = after.cities.iter().chain(&before.cities);
        known.into_iter().find(|c| c.id == id)
    };
    let city = |id: CityId| seen(id).map_or("your city".to_string(), |c| c.name.clone());
    let spot = |id: CityId| seen(id).map(|c| c.pos);
    let capital = |p: PlayerId| {
        let mut cities = after.cities.iter().filter(|c| c.owner == p);
        cities.find(|c| c.is_capital).map(|c| c.pos)
    };
    let all: Vec<Option<&Event>> = events.iter().map(VisibleEvent::as_event).collect();
    let any = |test: &dyn Fn(&Event) -> bool| all.iter().flatten().any(|e| test(e));
    let had_a_city = |p: PlayerId| before.cities.iter().any(|c| c.owner == p);
    let mut out: Vec<Strip> = Vec::new();
    let mut founded: Vec<PlayerId> = Vec::new();
    for (i, event) in all.iter().enumerate() {
        let Some(event) = event else { continue };
        let told: Option<News> =
            match event {
                Event::CityFounded {
                    owner, name, at, ..
                } if team(*owner) => {
                    let first = !had_a_city(*owner) && !founded.contains(owner);
                    founded.push(*owner);
                    let line = match (first, mine(*owner)) {
                        (true, true) => "Your first city is founded",
                        (true, false) => "Their first city is founded",
                        _ => "A new city is founded",
                    };
                    let art = vignette("founded");
                    Some((*owner, name.clone(), line.into(), art, Some(*at), first))
                }
                // A camp your borders grew over, or a shot destroyed, paid nothing: only a line in the report.
                Event::BarbarianCampCleared {
                    at,
                    by,
                    unit: Some(_),
                    gold,
                    bombed: false,
                    food,
                    ..
                } if team(*by) && (*gold > 0 || food.is_some()) => {
                    let line = match food {
                        Some(f) => format!(
                            "+{} Food{}",
                            f.food,
                            f.city.map_or(String::new(), |c| format!(" in {}", city(c)))
                        ),
                        None => format!("+{gold} Gold"),
                    };
                    let title = "The raiders’ camp falls".to_string();
                    Some((*by, title, line, vignette("camp-cleared"), Some(*at), false))
                }
                Event::RuinExplored {
                    owner, at, reward, ..
                } if team(*owner) => {
                    let (title, line, major) = ruin(reward, after.faction_of(*owner), city);
                    let art = vignette("ruin-explored");
                    Some((*owner, title.into(), line, art, Some(*at), major))
                }
                Event::FlowerWars {
                    city: id,
                    owner,
                    population,
                } if team(*owner) => Some((
                    *owner,
                    format!("{} gains 1 population", city(*id)),
                    format!("Flower Wars: population {} → {population}", population - 1),
                    vignette("growth"),
                    spot(*id),
                    false,
                )),
                // Growth is news when it lets the city build something new; every growth ticks on the map.
                Event::CityGrew {
                    city: id,
                    owner,
                    population,
                } if mine(*owner) => {
                    let detail = seen(*id).and_then(|c| c.detail.as_ref());
                    let new: Vec<String> = detail
                        .into_iter()
                        .flat_map(|d| &d.population_unlocks)
                        .filter(|u| u.population == *population)
                        .map(|u| item_name(&u.item, Some(after.faction_of(*owner))))
                        .collect();
                    (!new.is_empty()).then(|| {
                        (
                            *owner,
                            format!("{} grew to {population}", city(*id)),
                            format!("Unlocks {}", super::and(&new)),
                            vignette("growth"),
                            spot(*id),
                            false,
                        )
                    })
                }
                // The original capital, and the fall of a whole empire, have words of their own in the report.
                Event::CityCaptured {
                    city: id, from, to, ..
                } if team(*to)
                    && !team(*from)
                    && !any(&|x| matches!(x, Event::CapitalTaken { capital, .. } if capital == id))
                    && !any(&|x| matches!(x, Event::CapitalFell { capital, cities, .. } if capital == id || cities.contains(id))) =>
                {
                    let how = match seen(*id).is_some_and(|c| c.founder == Some(*to)) {
                        true => "Retaken",
                        false => "Captured",
                    };
                    let line = format!("{how} from {}", empire(after, *from));
                    Some((*to, city(*id), line, vignette("captured"), spot(*id), true))
                }
                Event::CityBought {
                    city: id,
                    buyer,
                    seller,
                    paid,
                } if team(*buyer) && !team(*seller) => {
                    let line = format!("Bought from {} for {paid} Gold", empire(after, *seller));
                    Some((*buyer, city(*id), line, vignette("captured"), spot(*id), true))
                }
                Event::ResourcesRevealed {
                    player, resource, ..
                } if mine(*player)
                    && any(&|x| matches!(x, Event::TechResearched { player: p, tech } if p == player && resources::revealed_by(after.rule_experiments, *resource) == Some(*tech)))
                    && !all[..i].iter().flatten().any(|x| matches!(x, Event::ResourcesRevealed { player: p, resource: r, .. } if p == player && r == resource)) =>
                {
                    let (near, inside, first) = deposits(after, *resource);
                    let line = format!(
                        "{near} deposit{} near you, {inside} inside your borders",
                        if near == 1 { "" } else { "s" }
                    );
                    let name = resources::name(*resource);
                    let art = format!("resources/{}-256.png", name.to_lowercase());
                    let at = first.or_else(|| capital(*player));
                    Some((*player, format!("{name} revealed"), line, Some(art), at, false))
                }
                Event::CityLooted {
                    city: id,
                    owner,
                    gold,
                    population_lost,
                    ..
                } if team(*owner) => {
                    let mut lost = Vec::new();
                    if *gold > 0 {
                        lost.push(format!("{gold} Gold"));
                    }
                    if *population_lost > 0 {
                        lost.push(format!("{population_lost} population"));
                    }
                    let line = match lost.is_empty() {
                        true => "Looted by Barbarians. Nothing was taken.".into(),
                        false => format!("Looted by Barbarians. Lost {}.", super::and(&lost)),
                    };
                    Some((*owner, city(*id), line, vignette("lost"), spot(*id), true))
                }
                Event::TechResearched { player, tech } if team(*player) && !mine(*player) => Some((
                    *player,
                    legatum_core::data::tech_name_in(after.rule_experiments, *tech).into(),
                    "Research complete".into(),
                    vignette("tech"),
                    capital(*player),
                    false,
                )),
                _ => None,
            };
        if let Some((owner, title, line, art, at, major)) = told {
            // A resource comes to light once for each city it supplies: one strip tells them all.
            let same = |x: &Event| match (event, x) {
                (
                    Event::ResourcesRevealed { resource: a, .. },
                    Event::ResourcesRevealed { resource: b, .. },
                ) => a == b,
                _ => false,
            };
            let mut told = vec![i];
            told.extend((i + 1..all.len()).filter(|n| all[*n].is_some_and(same)));
            let title = match after.players.iter().find(|p| p.id == owner) {
                Some(p) if !mine(owner) => format!("{} · {title}", p.name),
                _ => title,
            };
            out.push(Strip {
                title,
                line,
                tone: match event {
                    Event::CityLooted { .. } => "bad",
                    _ => "good",
                },
                art,
                people: None,
                at,
                ms: 0,
                major,
                told,
            });
        }
        match event {
            Event::ProposalAccepted { proposal: p, .. } => {
                out.extend(treaty(after, events, i, p));
            }
            Event::TileBuyLost {
                city: id,
                owner,
                tile,
                winner,
                rule,
                ..
            } if mine(*owner) => out.push(Strip {
                title: format!("{} did not get the tile", city(*id)),
                line: format!(
                    "{} bought it the same turn, and {}. You keep your Gold.",
                    cap(&empire(after, *winner)),
                    contest(*rule)
                ),
                tone: "bad",
                art: None,
                people: Some(format!("{:?}", after.faction_of(after.me))),
                at: Some(*tile),
                ms: 0,
                major: false,
                told: vec![i],
            }),
            Event::CityBought {
                city: id,
                buyer,
                seller,
                paid,
            } if mine(*seller) && !team(*buyer) => out.push(Strip {
                title: city(*id),
                line: format!(
                    "{} bought it: you got {paid} Gold",
                    cap(&empire(after, *buyer))
                ),
                tone: "bad",
                art: vignette("lost"),
                people: None,
                at: spot(*id),
                ms: 0,
                major: true,
                told: vec![i],
            }),
            _ => {}
        }
    }
    for s in &mut out {
        s.ms = if s.major { 5000 } else { 3500 };
    }
    out.sort_by_key(|s| !s.major);
    let age = plates.iter().any(|m| m.kind == "age");
    let told = plates
        .iter()
        .filter(|m| matches!(m.kind, "era" | "wonder_lost" | "city_lost" | "tech"))
        .count();
    let mut room = (STORY - usize::from(age)).saturating_sub(told);
    // The raid film is followed by what the raid took, however full the turn.
    if plates.iter().any(|m| m.kind == "raid")
        && let Some(i) = out.iter().position(|s| s.line.starts_with("Looted by"))
    {
        let loot = out.remove(i);
        out.insert(0, loot);
        room = room.max(1);
    }
    let more = out.len().saturating_sub(room);
    out.truncate(room);
    // A natural wonder still open to claim never waits for the report: it is a race.
    let events: Vec<Event> = all.iter().flatten().map(|e| (*e).clone()).collect();
    let open = sightings(before, after, &events).into_iter();
    out.extend(open.filter(|s| !s.claimed).map(|s| Strip {
        title: s.wonder.name().into(),
        line: unclaimed(after, s.wonder),
        tone: "neutral",
        art: Some(painting(s.wonder)),
        people: None,
        at: Some(s.at),
        ms: 3500,
        major: false,
        told: Vec::new(),
    }));
    Strips { shown: out, more }
}

/// The deposits of `resource` the player knows: within 5 tiles of its cities, inside its borders, and the first near one.
fn deposits(view: &PlayerView, resource: resources::Resource) -> (usize, usize, Option<Hex>) {
    let cities: Vec<Hex> = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me)
        .map(|c| c.pos)
        .collect();
    let found: Vec<(Hex, bool)> = view
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, t)| t.explored && t.resource == Some(resource))
        .map(|(i, t)| {
            (
                Hex::from_offset(i as i32 % view.width, i as i32 / view.width),
                t.owner == Some(view.me),
            )
        })
        .collect();
    let near = |h: &Hex| cities.iter().any(|c| c.distance(*h) <= 5);
    (
        found.iter().filter(|(h, _)| near(h)).count(),
        found.iter().filter(|(_, mine)| *mine).count(),
        found.iter().map(|(h, _)| *h).find(near),
    )
}
