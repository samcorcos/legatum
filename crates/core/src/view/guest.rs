//! What the host of an online game sends a guest about the empires that guest has not met (issue 4185).
//!
//! The guest's screens already hide most of it (`app/src/empires.ts::unmetTeam`), but a browser can be opened up and
//! read, so what no screen shows must not be sent. This runs last, on the copy that is sent: the host answers
//! forecasts and chooses a turn's events from the full view.
//!
//! `unmet::hide_unmet` does the same for a brain, which needs guesses in place of the hidden numbers. A screen needs
//! none, so a hidden number is zero here. A screen also shows a few things of an unmet empire besides its VP, and
//! those are sent, but only while a screen can show them:
//! - its era, once a city, unit or tile of it is on the guest's map: the map draws its towns and works in that era;
//! - its wars, while it is the empire the coalition strip is about, or fights that one;
//! - its own landmarks, and the missions and Royal Tomb its cities' cards show, while a War on it is queued.
//!
//! A met empire's colour depends on the peoples of the others, so the guest is told that too.
//!
//! Seats are real: a grey city's owner is its true seat, as every order and forecast needs it to be.

use super::unmet::{UNMET_PEOPLE, Unnamed, hide_handicap};
use super::{PlayerPublic, PlayerView, TileView, UnitView};
use crate::diplomacy::pact::PactPart;
use crate::diplomacy::{Relation, RelationState};
use crate::event_visibility::{SpatialEvent, VisibleEvent};
use crate::experiments::FactionRule;
use crate::missions::{HELD_FROM, MissionView, Status};
use crate::{AiDifficulty, CityId, Event, Faction, Order, PlayerId, TeamId, VpSource, combat};
use std::collections::{BTreeMap, BTreeSet};

/// How a sentence names an empire the reader has not met (`app/src/empires.ts::UNKNOWN_EMPIRE`).
const UNKNOWN_EMPIRE: &str = "an unknown empire";

/// The rival teams this seat has not met. A finished game and an observer's view hide nobody.
fn unmet_teams(view: &PlayerView) -> BTreeSet<TeamId> {
    if view.finished || view.observer {
        return BTreeSet::new();
    }
    (view.players.iter().map(|p| p.team))
        .filter(|t| view.unmet_team(*t))
        .collect()
}

/// The empires with something on this seat's map: a city, a unit, a remembered unit or aircraft, or a tile. Unexplored
/// land has an owner in the view only because a landmark stands there, so it counts unless the landmark is `hidden`'s.
fn on_the_map(view: &PlayerView, hidden: impl Fn(PlayerId) -> bool) -> BTreeSet<PlayerId> {
    let shown = |t: &&TileView| t.explored || t.landmark.as_ref().is_some_and(|l| !hidden(l.of));
    (view.cities.iter().map(|c| c.owner))
        .chain(view.units.iter().map(|u| u.owner))
        .chain(view.observed_threats.iter().map(|t| t.owner))
        .chain(view.air_sightings.iter().map(|a| a.owner))
        .chain(view.air_contacts.iter().map(|a| a.owner))
        .chain(view.tiles.iter().filter(shown).filter_map(|t| t.owner))
        .collect()
}

/// The teams the coalition strip and the race alarms can be about (`app/src/rivalWin.ts::coalitionTarget`): the pact's
/// target, a team close to winning, and a leader far enough ahead.
fn race_targets(view: &PlayerView) -> BTreeSet<TeamId> {
    /// `COALITION_LEAD` in the app: a leader this many VP ahead, on a 10-VP race.
    const LEAD: i64 = 3;
    let alive = |t: TeamId| view.players.iter().any(|p| p.team == t && p.alive);
    let mut race: Vec<_> = (view.standings.iter())
        .filter(|s| alive(s.team) && s.target > 0)
        .map(|s| (i64::from(s.vp), i64::from(s.target), s.team))
        .collect();
    race.sort_by(|(vp, target, _), (vp2, target2, _)| (vp2 * target).cmp(&(vp * target2)));
    let leader = match race[..] {
        [(vp, target, team), (vp2, target2, _), ..] => {
            (10 * (vp * target2 - vp2 * target) >= LEAD * target * target2).then_some(team)
        }
        _ => None,
    };
    let close = |s: &&super::TeamStanding| {
        s.victory_hold.is_some() || s.vp + crate::scoring::NEAR_VICTORY_VP >= s.target
    };
    (view.standings.iter().filter(close).map(|s| s.team))
        .chain(view.diplomacy.pact.as_ref().map(|p| p.target))
        .chain(leader)
        .collect()
}

/// Leave in `view` only what this seat's screens show of the empires it has not met. `declared` are the teams it has
/// a valid War declaration queued on. That can be cancelled, so it is not contact: it adds only the empire's own
/// landmarks, and what its cities' cards show of its missions and Royal Tomb
/// (`app/src/empires.ts::withDeclaredWars`).
pub fn hide_unmet_for_guest(view: &mut PlayerView, declared: &[TeamId]) {
    let hidden = unmet_teams(view);
    if hidden.is_empty() {
        return;
    }
    let is_hidden = |t: TeamId| hidden.contains(&t);
    let unmet: BTreeSet<PlayerId> = (view.players.iter())
        .filter(|p| is_hidden(p.team))
        .map(|p| p.id)
        .collect();
    let of_unmet = |p: PlayerId| unmet.contains(&p);
    // The empires whose own marks stay hidden: a queued War shows them.
    let unmarked: BTreeSet<PlayerId> = (view.players.iter())
        .filter(|p| is_hidden(p.team) && !declared.contains(&p.team))
        .map(|p| p.id)
        .collect();
    let of_unmarked = |p: PlayerId| unmarked.contains(&p);
    let ours: BTreeSet<PlayerId> = (view.players.iter())
        .filter(|p| p.team == view.team)
        .map(|p| p.id)
        .collect();
    let mapped = on_the_map(view, of_unmarked);
    let targets = race_targets(view);
    let names = Names::new(view, &unmet);

    // A mark or mission that names its people, unless our team holds it (`app/src/empires.ts::hideUnmetLandmarks`).
    let secret = |of: PlayerId, holder: PlayerId| of_unmarked(of) && !ours.contains(&holder);
    let station = |t: &TileView| {
        t.landmark.as_ref().is_some_and(|l| {
            !crate::data::is_great_work(l.building)
                && of_unmarked(l.of)
                && !t.owner.is_some_and(|o| ours.contains(&o))
        })
    };
    // The tiles are shared with the cache: copy them only when one changes.
    if view.tiles.iter().any(station) {
        for t in view.tiles.iter_mut().filter(|t| station(t)) {
            t.landmark = None;
            if !t.explored {
                t.owner = None;
            }
        }
    }
    // A city's seal and card show a mission under way in it, and one that scores only while the city is held.
    let on_card = |m: &MissionView| {
        let held = m.status == Status::Scored && m.chapter >= HELD_FROM;
        m.city.is_some() && (held || m.status == Status::Active)
    };
    (view.missions).retain(|m| !of_unmet(m.player) || !of_unmarked(m.player) && on_card(m));
    for m in view.missions.iter_mut().filter(|m| of_unmet(m.player)) {
        // When it began, or was first done, is on no screen.
        m.since = None;
        m.prize_given = false;
    }
    // The card gives the mission's name, which only one people has.
    let on_cards: BTreeSet<PlayerId> = view.missions.iter().map(|m| m.player).collect();
    view.courier_halls.retain(|g| !secret(g.of, g.holder));
    view.imperial_diwans.retain(|g| !secret(g.of, g.holder));
    view.colonias.retain(|g| !secret(g.of, g.holder));
    view.royal_tombs.retain(|g| !secret(g.of, g.holder));
    view.tomb_sites.retain(|g| !secret(g.of, g.holder));
    view.byzantine_capitals.retain(|b| !of_unmet(b.player));
    view.great_works.retain(|g| !of_unmet(g.player));
    // Our own price for an unmet empire's city counts guards we can't see, and is refused by name.
    let me = view.me;
    let cities = &view.cities;
    view.city_buys.retain(|b| {
        let owner = cities.iter().find(|c| c.id == b.city).map(|c| c.owner);
        // Of another buyer's price the tile card shows the total, and only when it can buy.
        !owner.is_some_and(of_unmet) || b.buyer != me && b.blocker.is_none()
    });
    for b in &mut view.city_buys {
        if (cities.iter()).any(|c| c.id == b.city && of_unmet(c.owner)) {
            *b = crate::buy_city::CityBuyView {
                city: b.city,
                buyer: b.buyer,
                price: b.price,
                breakdown: Default::default(),
                blocker: None,
                base_price: 0,
                buildings_gold: 0,
                holds_goal: false,
                guards: 0,
                short_of_gold: 0,
            };
        }
    }

    // A city's card says how long the Royal Tomb it will hold still takes, which the builder's row holds.
    let works: Vec<_> = (view.tomb_sites.iter())
        .filter_map(|g| view.players.iter().find(|p| p.id == g.of))
        .map(|p| (p.tomb_work, p.tomb_turns))
        .collect();

    // Diplomacy. A War can be declared from the empire's city or unit, or as the coalition's target.
    let team = |p: PlayerId| {
        view.players
            .iter()
            .find(|q| q.id == p)
            .map_or(TeamId::BARBARIAN, |q| q.team)
    };
    let reachable: BTreeSet<TeamId> = (view.cities.iter().map(|c| team(c.owner)))
        .chain(view.units.iter().map(|u| team(u.owner)))
        .chain(targets.iter().copied())
        .collect();
    let enemies: BTreeSet<TeamId> = (view.diplomacy.relations.iter())
        .filter(|r| r.state == RelationState::War && (r.a == view.team || r.b == view.team))
        .map(|r| if r.a == view.team { r.b } else { r.a })
        .collect();
    let my_team = view.team;
    let secret = |a: TeamId, b: TeamId| {
        a != my_team && b != my_team && (hidden.contains(&a) || hidden.contains(&b))
    };
    // The wars of the coalition strip's empire, and the allies of an empire at War with us, are on screen.
    let told = |r: &Relation| match r.state {
        RelationState::War => targets.contains(&r.a) || targets.contains(&r.b),
        RelationState::Alliance => enemies.contains(&r.a) || enemies.contains(&r.b),
        RelationState::Peace => false,
    };
    // The teams that stay unnamed, and whether each still lives.
    let mut nameless: BTreeMap<TeamId, bool> = BTreeMap::new();
    for p in view.players.iter().filter(|p| of_unmet(p.id)) {
        *nameless.entry(p.team).or_default() |= p.alive;
    }
    let d = &mut *view.diplomacy;
    for r in d.relations.iter_mut().filter(|r| secret(r.a, r.b)) {
        if !told(r) {
            r.state = RelationState::Peace;
        }
        r.effective_turn = 1;
        r.guarantee_until = 0;
        r.version = 0;
        r.security = None;
        r.war_id = None;
        r.declarers.clear();
    }
    // Whom the neighbours feared when they signed is on no screen.
    if view.rule_experiments.expansion_coalitions {
        for s in d.relations.iter_mut().filter_map(|r| r.security.as_mut()) {
            s.coalition_target = None;
        }
    }
    d.alliances = crate::diplomacy::alliance_sides(&d.relations);
    d.open_borders.retain(|(a, b)| !secret(*a, *b));
    // A met empire's row in Diplomacy says when it betrayed "an unknown empire", and whether that one still lives, but not
    // which it is. So another unmet seat stands in: the first alive (or fallen) one not yet used for that betrayer.
    d.betrayals
        .retain(|b| b.by == my_team || b.against == my_team || !nameless.contains_key(&b.by));
    let mut used = BTreeSet::new();
    for b in d.betrayals.iter_mut().filter(|b| b.by != my_team) {
        if let Some(alive) = nameless.get(&b.against) {
            let stand_in = (nameless.iter())
                .find(|(t, a)| *a == alive && !used.contains(&(b.by, b.turn, **t)))
                .map_or(b.against, |(t, _)| *t);
            used.insert((b.by, b.turn, stand_in));
            b.against = stand_in;
        }
    }
    // The coalition's Alliances and wars; no screen reads it.
    d.coalition = None;
    let calls: BTreeSet<_> = d.calls.iter().map(|c| c.id).collect();
    // An offer, or the answer to one. The answer to a call to arms is not.
    let offer = |o: &Order| match o {
        Order::ProposeTreaty { .. } | Order::ProposeSettlement { .. } => true,
        Order::RespondToProposal { proposal, .. } => !calls.contains(proposal),
        _ => false,
    };
    for a in &mut d.actions {
        if let Order::ProposeTreaty { to: with, .. }
        | Order::ProposeSettlement { to: with, .. }
        | Order::DeclareWar { against: with, .. } = a.order
            && is_hidden(with)
        {
            if let Some(reason) = &mut a.blocked_reason {
                *reason = names.strip_empires(reason);
            }
            if !matches!(a.order, Order::DeclareWar { .. }) || !reachable.contains(&with) {
                a.betrayal = false;
                a.betrayed_teams.clear();
                a.new_wars.clear();
                a.calls.clear();
                a.also_agree.clear();
                a.blocked_reason = Some(crate::diplomacy::NOT_MET.into());
                continue;
            }
        }
    }
    // An order refused above is not waiting for our units to leave, and the list would tell whose ally the empire is.
    let actions = &d.actions;
    let refused = |o: &Order| {
        let not_met = Some(crate::diplomacy::NOT_MET);
        (actions.iter()).any(|a| a.order == *o && a.blocked_reason.as_deref() == not_met)
    };
    d.units_inside.retain(|u| !refused(&u.order));
    if let Some(p) = &mut d.pact {
        // The screens show the coalition's army figures only between its first member and its launch, and then only of
        // the empires this seat has met (`app/src/rivalWin.ts::pactUnknownArmies`, `pactBreakdown`).
        let shown = !p.members.is_empty() && p.launched.is_none();
        let no_leader = is_hidden(p.target);
        if !shown && (no_leader || p.members.iter().any(|m| is_hidden(*m))) {
            p.parts.clear();
            p.strength = 0;
            p.target_strength = 0;
        }
        for part in &mut p.parts {
            let stranger = is_hidden(part.team);
            if stranger {
                p.strength -= part.points;
            }
            // The tooltip still counts the members not met. How much of an army reaches a leader not met tells how far
            // away it is, so only the army itself is left.
            if stranger || no_leader {
                *part = PactPart {
                    team: part.team,
                    army: if stranger { 0 } else { part.army },
                    distance: None,
                    reach: 0,
                    no_city: None,
                    counted: false,
                    points: 0,
                };
            }
        }
        if no_leader {
            p.strength = 0;
            p.target_strength = 0;
        }
    }
    // An offer or a War says how many unknown empires it brings in, not which. Only the target of a call to arms keeps its
    // seat: the call says so when an order would bring that same war (`app/src/diplomacy.ts::bringsWar`).
    let called: BTreeSet<TeamId> = d.calls.iter().map(|c| c.target).collect();
    let mut unknown: BTreeMap<TeamId, u32> = BTreeMap::new();
    for p in view.players.iter().filter(|p| p.alive && is_hidden(p.team)) {
        *unknown.entry(p.team).or_default() += p.vp;
    }
    let unknown: Vec<TeamId> = (unknown.into_iter())
        .filter(|(t, _)| !called.contains(t))
        .map(|(t, vp)| (vp, t))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    // A battle preview treats the units of every empire a queued War brings in as hostile
    // (`app/src/diplomacy.ts::queuedWarTeams`), so one with something on the map keeps its seat and stands for no other.
    let seen: BTreeSet<TeamId> = mapped.iter().map(|p| team(*p)).collect();
    // The War plate lists each empire once, whether the War or the coalition against us brings it in
    // (`app/src/rivalWin.ts::pactLaunchTeams`).
    let pact = (d.pact.as_ref()).filter(|p| p.target == my_team && p.launched.is_none());
    let members = pact.map_or(&[][..], |p| &p.members);
    for a in &mut d.actions {
        if offer(&a.order) {
            Unnamed::hide(&unknown, a);
        } else if let Order::DeclareWar { against, .. } = a.order {
            let others: Vec<_> = (unknown.iter().copied())
                .filter(|t| *t != against && !members.contains(t) && !seen.contains(t))
                .collect();
            Unnamed::hide(&others, a);
        }
    }
    if let Some(l) = &mut d.limited {
        // Only Diplomacy gives them, which leaves an unmet empire out. The coalition strip's figure is the pact's.
        l.conquests.retain(|c| !hidden.contains(&c.team));
    }

    // An empire that founded, lost or is locked out of a city, or whose mark or Great Work stands on another's land, is
    // "an unknown empire" too: the first unmet seat other than the owner stands in. Two screens tie one of them to its
    // map. The War plate lists the cities of ours that empire founded, and a replacement capital's panel names the
    // original one it lost.
    let mut others: Vec<_> = (view.players.iter())
        .filter(|p| is_hidden(p.team))
        .map(|p| (!p.alive, p.vp, p.id))
        .collect();
    others.sort_unstable();
    let plates: BTreeSet<PlayerId> = (view.players.iter())
        .filter(|p| reachable.contains(&p.team))
        .map(|p| p.id)
        .collect();
    let replaced: BTreeSet<PlayerId> = (view.cities.iter())
        .filter(|c| c.visible && c.is_capital && !c.original_capital)
        .map(|c| c.owner)
        .collect();
    let none = BTreeSet::new();
    let stand_in = |p: PlayerId, owner: Option<PlayerId>, tied: &BTreeSet<PlayerId>| {
        if !others.iter().any(|(.., id)| *id == p) || Some(p) == owner || tied.contains(&p) {
            return p;
        }
        (others.iter().map(|(.., id)| *id))
            .find(|id| Some(*id) != owner && !tied.contains(id))
            .unwrap_or(p)
    };
    if !others.is_empty() {
        for c in view.cities.iter_mut() {
            let owner = Some(c.owner);
            let plate = if ours.contains(&c.owner) {
                &plates
            } else {
                &none
            };
            let former = c.detail.as_mut().map(|d| &mut d.former_owner);
            for (p, tied) in [
                (&mut c.founder, plate),
                (&mut c.original_capital_of, &replaced),
                (&mut c.occupied_from, &none),
                (&mut c.occupation_lock, &none),
            ]
            .into_iter()
            .chain(former.map(|p| (p, &none)))
            {
                *p = p.map(|p| stand_in(p, owner, tied));
            }
        }
        if view.units.iter().any(|u| u.occupation_lock.is_some()) {
            for u in view.units.iter_mut() {
                u.occupation_lock = (u.occupation_lock).map(|p| stand_in(p, Some(u.owner), &none));
            }
        }
        // An unmet empire's own mark on land that isn't ours is here because a War on it is queued, so it keeps its seat.
        let mark = |l: &crate::landmarks::Landmark, owner: Option<PlayerId>| {
            if crate::data::is_great_work(l.building) || owner.is_some_and(|o| ours.contains(&o)) {
                stand_in(l.of, owner, &none)
            } else {
                l.of
            }
        };
        let moved = |t: &TileView| (t.landmark.as_ref()).is_some_and(|l| mark(l, t.owner) != l.of);
        if view.tiles.iter().any(moved) {
            for t in view.tiles.iter_mut() {
                if let Some(l) = &mut t.landmark {
                    l.of = mark(l, t.owner);
                }
            }
        }
        let goals = (view.courier_halls.iter_mut().map(|g| (&mut g.of, g.holder)))
            .chain((view.imperial_diwans.iter_mut()).map(|g| (&mut g.of, g.holder)))
            .chain((view.colonias.iter_mut()).map(|g| (&mut g.of, g.holder)))
            .chain((view.royal_tombs.iter_mut()).map(|g| (&mut g.of, g.holder)))
            .chain((view.tomb_sites.iter_mut()).map(|g| (&mut g.of, g.holder)));
        for (of, holder) in goals.filter(|(_, holder)| ours.contains(holder)) {
            *of = stand_in(*of, Some(holder), &none);
        }
    }
    // Only the Celts are warned that taking a city ends its empire, and only of one they would sack
    // (`app/src/ui/forecastWarnings.ts::celticSack`). An occupied city of an empire they are not at War with goes home.
    let sacks = !(view.rule_experiments).rule_off(FactionRule::CeltsNoKeep)
        && (view.players.iter()).any(|p| p.id == me && p.faction == Faction::Celts);
    if view.cities.iter().any(|c| c.last_city) {
        for c in view.cities.iter_mut() {
            let warned =
                sacks && c.occupied_from.is_none() && !c.original_capital && c.founder != Some(me);
            c.last_city &= warned || !of_unmet(c.occupied_from.unwrap_or(c.owner));
        }
    }
    // Cities and units. The app names a city's Walls "Walls" until contact, and shows a fogged city's Walls and their
    // level, but not its strength. Those raw numbers hold its people's bonuses, so work them out for ordinary people.
    let rules = view.rule_experiments;
    let eras: BTreeMap<PlayerId, u8> = view.players.iter().map(|p| (p.id, p.era)).collect();
    if view.cities.iter().any(|c| of_unmet(c.owner)) {
        for c in view.cities.iter_mut().filter(|c| of_unmet(c.owner)) {
            c.capture_bounty = None;
            if of_unmarked(c.owner) {
                c.walls_building |= c.constantinople_walls_stage > 0;
                c.constantinople_walls = false;
                c.constantinople_walls_stage = 0;
                c.construction
                    .take_if(|site| !crate::data::is_great_work(site.building));
            }
            if !c.visible {
                let damage = c.walls_max_hp - c.walls_hp;
                c.walls_max_hp =
                    combat::walls_max_hp_upgraded(c.walls_level, c.walls_upgrades, false);
                c.walls_hp = (c.walls_max_hp - damage).max(0);
                c.strength = combat::city_defense_vs(
                    rules,
                    UNMET_PEOPLE,
                    c.population,
                    c.wall_defense(),
                    0,
                    c.hp,
                    eras[&c.owner].saturating_sub(1),
                )
                .total;
            }
        }
    }
    // Barbarians take their handicap from the hardest AI empire, met or not.
    let handicapped = |u: &UnitView| of_unmet(u.owner) || u.owner.is_barbarian();
    if view.units.iter().any(handicapped) {
        for u in view.units.iter_mut().filter(|u| handicapped(u)) {
            if of_unmet(u.owner) {
                // A unit's card shows the moves it will have next turn, not what it had left.
                u.moves_left = u.max_moves;
            }
            hide_handicap(u);
        }
    }
    // Who was first into an era, and who broadcast its learning: "an unknown empire", the first one the turn's news
    // would name (`OtherSeats`).
    let first = |p: &mut PlayerId| OtherSeats::new(view, &hidden).player(p);
    let mut firsts = view.research.era_firsts.clone();
    firsts.iter_mut().for_each(|(_, p)| first(p));
    let mut from = view.actions.free_techs.as_ref().and_then(|f| f.from);
    from.iter_mut().for_each(first);
    if view.research.era_firsts != firsts {
        view.research.era_firsts = firsts;
    }
    if let Some(f) = &mut view.actions.free_techs {
        f.from = from;
    }

    // The second empire of a people wears another colour. Without the unmet ones' peoples the guest cannot tell who that
    // is, so say so. A view already filtered has it.
    if !view.players.iter().any(|p| p.unmet) {
        let peoples: Vec<_> = view.players.iter().map(|p| p.faction).collect();
        for (p, color) in (view.players.iter_mut()).zip(crate::data::colors_worn(&peoples)) {
            p.wears = Some(color);
        }
    }
    for p in view.players.iter_mut().filter(|p| of_unmet(p.id)) {
        *p = PlayerPublic {
            era: if mapped.contains(&p.id) { p.era } else { 0 },
            faction: if on_cards.contains(&p.id) {
                p.faction
            } else {
                UNMET_PEOPLE
            },
            ..stranger(p)
        };
    }
    for (g, (work, turns)) in view.tomb_sites.iter().zip(works) {
        if let Some(p) = view.players.iter_mut().find(|p| p.id == g.of && p.unmet) {
            (p.tomb_work, p.tomb_turns) = (work, turns);
        }
    }
}

/// What every screen shows of an empire nobody has named: its seat, whether a person plays it, whether it lives and
/// its VP. The score table also says which capitals it holds and how many missions it scored.
fn stranger(p: &PlayerPublic) -> PlayerPublic {
    PlayerPublic {
        id: p.id,
        team: p.team,
        is_human: p.is_human,
        alive: p.alive,
        vp: p.vp,
        vp_sources: unnamed_sources(p),
        capitals_taken: p.capitals_taken.clone(),
        unmet: true,
        wears: None,
        name: String::new(),
        faction: UNMET_PEOPLE,
        difficulty: AiDifficulty::default(),
        search: false,
        capital_stands: p.alive,
        cities: 0,
        occupied_cities: 0,
        faction_goal_done: false,
        tomb_work: false,
        tomb_turns: 0,
        hajj_turns: 0,
        era: 0,
        gold: 0,
        economy: 0,
        army: 0,
        advancement: 0,
        science: 0,
        power: 0,
        lead_percent: 0,
        wild_called_turn: None,
    }
}

/// Its VP by source. A mission says only whether its VP can be lost; which mission it was would tell its people.
fn unnamed_sources(p: &PlayerPublic) -> Vec<(VpSource, u32)> {
    let mut kept = 0;
    let mut sources = p.vp_sources.clone();
    for (source, _) in &mut sources {
        if let VpSource::Mission { chapter, route } = source {
            *chapter = unnamed_chapter(*chapter);
            *route = kept;
            kept += 1;
        }
    }
    sources
}

/// The chapter of a mission nobody can name: the first whose VP is kept or lost in the same way.
fn unnamed_chapter(chapter: u8) -> u8 {
    if chapter >= HELD_FROM { HELD_FROM } else { 1 }
}

/// The names the engine writes into its sentences, for the empires that must stay unnamed.
struct Names {
    /// The players' own names.
    players: Vec<String>,
    /// The peoples no named empire plays. A city can carry the same name ("Athens"), so these are only for sentences
    /// that name empires and no cities.
    peoples: Vec<String>,
}

impl Names {
    fn new(view: &PlayerView, unnamed: &BTreeSet<PlayerId>) -> Self {
        let (hidden, known): (Vec<_>, Vec<_>) =
            view.players.iter().partition(|p| unnamed.contains(&p.id));
        let longest_first = |mut names: Vec<String>| {
            names.retain(|n| !n.is_empty());
            names.sort_by_key(|n| std::cmp::Reverse(n.len()));
            names
        };
        let players = (hidden.iter().map(|p| p.name.clone()))
            .filter(|n| !known.iter().any(|p| p.name == *n))
            .collect();
        let peoples = (hidden.iter())
            .flat_map(|p| {
                let people = crate::data::faction_name(p.faction);
                let twin = format!("{people} · {}", p.name);
                let known = known.iter().any(|q| q.faction == p.faction);
                std::iter::once(twin).chain((!known).then(|| people.to_string()))
            })
            .collect();
        Self {
            players: longest_first(players),
            peoples: longest_first(peoples),
        }
    }

    /// `text` with every hidden player's name replaced. A person can be called "Gold", so only where the engine
    /// writes a player: "blocked by Gold's Scout", "This tile belongs to Gold".
    fn strip(&self, text: &str) -> String {
        replace_words(text, &self.players, |before, after| {
            after.starts_with("'s ")
                || BEFORE_A_PLAYER.iter().any(|w| before.ends_with(w))
                || before.is_empty() && AFTER_A_PLAYER.iter().any(|w| after.starts_with(w))
        })
    }

    /// `text`, which names empires and no cities, without the hidden ones' peoples and names.
    fn strip_empires(&self, text: &str) -> String {
        let text = self.strip(&replace_words(text, &self.peoples, |_, _| true));
        let pair = format!("{UNKNOWN_EMPIRE} & {UNKNOWN_EMPIRE}");
        text.replace(&pair, UNKNOWN_EMPIRE)
    }
}

/// What stands before a player's name in the engine's sentences.
const BEFORE_A_PLAYER: [&str; 3] = ["belongs to ", "have not met ", "at War with "];
/// What follows a player's name that opens a sentence.
const AFTER_A_PLAYER: [&str; 4] = [
    " was eliminated",
    " is on your team",
    " brought equal force",
    " took the city",
];

/// `text` with each whole word or phrase in `names` replaced by "an unknown empire", where `names_one` accepts the
/// words before and after it.
fn replace_words(text: &str, names: &[String], names_one: impl Fn(&str, &str) -> bool) -> String {
    let mut out = text.to_string();
    for name in names {
        let mut from = 0;
        while let Some(at) = out[from..].find(name.as_str()).map(|i| from + i) {
            let end = at + name.len();
            let inside = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
            if inside(out[..at].chars().next_back())
                || inside(out[end..].chars().next())
                || !names_one(&out[..at], &out[end..])
            {
                from = end;
                continue;
            }
            out.replace_range(at..end, UNKNOWN_EMPIRE);
            from = at + UNKNOWN_EMPIRE.len();
        }
    }
    out
}

/// `errors` in the host's answer to a guest's orders, without the names of empires it has not met.
pub fn hide_unmet_in_errors(errors: &mut [crate::OrderError], view: &PlayerView) {
    let hidden = unmet_teams(view);
    if hidden.is_empty() {
        return;
    }
    let unnamed = (view.players.iter().filter(|p| hidden.contains(&p.team)))
        .map(|p| p.id)
        .collect();
    let names = Names::new(view, &unnamed);
    for e in errors {
        e.message = names.strip(&e.message);
    }
}

/// Remove from a guest's turn report what its lines do not say of an empire it has not met by the end of the turn.
/// `after` is its full view then. The report says "an unknown empire", so an event that would tie its seat to a fact
/// names another unmet seat instead: the first event's empire becomes the first of them by VP, and so on. News of a
/// place keeps the seat of an empire on the guest's map. So do points, capitals and defeats, which its row shows.
pub fn hide_unmet_in_events(events: &mut [VisibleEvent], after: &PlayerView) {
    let hidden = unmet_teams(after);
    if hidden.is_empty() {
        return;
    }
    let unnamed: BTreeSet<PlayerId> = (after.players.iter())
        .filter(|p| hidden.contains(&p.team))
        .map(|p| p.id)
        .collect();
    let names = Names::new(after, &unnamed);
    let mut seats = OtherSeats::new(after, &hidden);
    // The prompt to choose names the same seat (`hide_unmet_for_guest`).
    for event in events.iter_mut() {
        if let VisibleEvent::Complete(Event::SignalBroadcast { from, .. }) = event {
            seats.player(from);
        }
    }
    for event in events {
        match event {
            VisibleEvent::Decisive(e) => hide_in_event(&mut e.event, &unnamed, &names, &mut seats),
            VisibleEvent::Complete(e) => hide_in_event(e, &unnamed, &names, &mut seats),
            VisibleEvent::Spatial(SpatialEvent::MoveBlocked { reason, .. }) => {
                *reason = names.strip(reason);
            }
            VisibleEvent::Spatial(SpatialEvent::UnitMoved { .. }) => {}
        }
    }
}

fn hide_in_event(
    event: &mut Event,
    unnamed: &BTreeSet<PlayerId>,
    names: &Names,
    seats: &mut OtherSeats,
) {
    match event {
        // Its mission or city would tell its people, so the line gives neither.
        Event::MissionCompleted {
            player,
            chapter,
            route,
            city,
            name,
            prize,
            ..
        } if unnamed.contains(player) => {
            *chapter = unnamed_chapter(*chapter);
            *route = 0;
            *city = CityId(0);
            name.clear();
            *prize = None;
        }
        Event::MissionLost {
            player,
            chapter,
            route,
            name,
            ..
        } if unnamed.contains(player) => {
            *chapter = unnamed_chapter(*chapter);
            *route = 0;
            name.clear();
        }
        Event::MissionTarget {
            player,
            chapter,
            route,
            ..
        } if unnamed.contains(player) => {
            *chapter = unnamed_chapter(*chapter);
            *route = 0;
        }
        // Public news. The line says "an unknown empire", not which.
        Event::EraEntered { player, .. }
        | Event::AgeBegan { first: player, .. }
        | Event::TombStarted { player, .. }
        | Event::TombPaused { player, .. }
        | Event::TombRaised { player, .. }
        | Event::HajjStarted { player }
        | Event::HajjEnded { player, .. }
        | Event::WildCalled { player, .. } => seats.player(player),
        Event::FreeTechsChosen {
            from: Some(from), ..
        } => seats.player(from),
        Event::RoadsLaid { owner: player, .. }
        | Event::MegaprojectStarted { owner: player, .. }
        | Event::ProductionCompleted { owner: player, .. } => seats.unseen(player),
        Event::GreatWorkCompleted { player, of, .. } | Event::GreatWorkLost { player, of, .. } => {
            seats.unseen(player);
            seats.unseen(of);
        }
        Event::WallsBreached { owner, by, .. } => {
            seats.unseen(owner);
            by.iter_mut().for_each(|p| seats.unseen(p));
        }
        Event::AthensCityCaptured { from, to, .. } => {
            seats.unseen(from);
            seats.unseen(to);
        }
        Event::CapitalFell { player, captor, .. } => {
            seats.fallen(player);
            seats.unseen(captor);
        }
        Event::WarSettled {
            ceded,
            returned,
            fallen,
        } => {
            for row in ceded.iter_mut().chain(returned) {
                if Some(row.legal) == *fallen {
                    seats.fallen(&mut row.legal);
                } else {
                    seats.unseen(&mut row.legal);
                }
                seats.unseen(&mut row.holder);
                seats.unseen(&mut row.to);
            }
            fallen.iter_mut().for_each(|p| seats.fallen(p));
        }
        // Its `from` is done already.
        Event::SignalBroadcast { receivers, .. } => {
            receivers.iter_mut().for_each(|p| seats.player(p));
            receivers.sort_unstable();
        }
        Event::WarDeclared { relation }
        | Event::PeaceEstablished { relation }
        | Event::TreatyActivated { relation } => seats.relation(relation),
        Event::WarJoined {
            relation,
            team,
            ally,
        } => {
            seats.relation(relation);
            seats.team(team);
            seats.team(ally);
        }
        Event::TreatyEnded { a, b, reason, .. } | Event::BordersClosed { a, b, reason, .. } => {
            *reason = names.strip_empires(reason);
            seats.pair(a, b);
        }
        Event::BordersOpened { a, b, .. } => seats.pair(a, b),
        Event::TreatyBreached {
            by, with, player, ..
        } => {
            seats.team(by);
            seats.team(with);
            seats.player(player);
        }
        Event::AllianceBetrayed { betrayal } => {
            seats.team(&mut betrayal.by);
            seats.team(&mut betrayal.against);
        }
        // The target is the coalition strip's empire, which is named by its VP.
        Event::Coalition {
            team: Some(team), ..
        } => seats.team(team),
        // Told to `team` alone, the reader's own.
        Event::WarWearied { enemy, .. } => seats.team(enemy),
        Event::OrderFailed { reason, .. }
        | Event::MoveBlocked { reason, .. }
        | Event::UnitDisbanded { reason, .. }
        | Event::BuildingDismantled { reason, .. }
        | Event::CallLapsed { reason, .. }
        | Event::ProposalInvalidated { reason, .. } => *reason = names.strip(reason),
        _ => {}
    }
}

/// Which seat stands in a turn report for each unmet empire.
struct OtherSeats {
    /// Every unmet team with its members, in the order they are handed out: the living by VP, then the fallen.
    free: Vec<(TeamId, Vec<PlayerId>)>,
    /// The place in `free` of the team that stands for each one an event has named. It has as many members.
    teams: BTreeMap<TeamId, usize>,
    /// The seat that stands for each one an event has named.
    players: BTreeMap<PlayerId, PlayerId>,
    /// The empires with something on the guest's map.
    mapped: BTreeSet<PlayerId>,
    /// Every unmet empire that is out of the game, by VP.
    dead: Vec<PlayerId>,
    /// The seat out of `dead` that stands for each fallen empire an event has named.
    fell: BTreeMap<PlayerId, PlayerId>,
}

impl OtherSeats {
    fn new(after: &PlayerView, hidden: &BTreeSet<TeamId>) -> Self {
        let mut found: Vec<_> = (hidden.iter())
            .map(|team| {
                let of = || after.players.iter().filter(|p| p.team == *team);
                let vp = of().map(|p| p.vp).max();
                (
                    !of().any(|p| p.alive),
                    vp,
                    *team,
                    of().map(|p| p.id).collect::<Vec<_>>(),
                )
            })
            .collect();
        found.sort_unstable();
        let mut dead: Vec<_> = (after.players.iter())
            .filter(|p| !p.alive && hidden.contains(&p.team))
            .map(|p| (p.vp, p.id))
            .collect();
        dead.sort_unstable();
        Self {
            dead: dead.into_iter().map(|(_, id)| id).collect(),
            fell: BTreeMap::new(),
            free: (found.into_iter())
                .map(|(.., team, members)| (team, members))
                .collect(),
            teams: BTreeMap::new(),
            players: BTreeMap::new(),
            mapped: on_the_map(after, |p| {
                after
                    .players
                    .iter()
                    .any(|q| q.id == p && hidden.contains(&q.team))
            }),
        }
    }

    /// The place in `free` of the team that stands for `team`, or none for a team that is not hidden.
    fn stand_in(&mut self, team: TeamId) -> Option<usize> {
        if let Some(at) = self.teams.get(&team) {
            return Some(*at);
        }
        let size = (self.free.iter()).find(|(t, _)| *t == team)?.1.len();
        let at = (self.free.iter().enumerate()).position(|(i, (_, members))| {
            members.len() == size && !self.teams.values().any(|taken| *taken == i)
        })?;
        self.teams.insert(team, at);
        Some(at)
    }

    fn team(&mut self, team: &mut TeamId) {
        if let Some(at) = self.stand_in(*team) {
            *team = self.free[at].0;
        }
    }

    fn player(&mut self, player: &mut PlayerId) {
        if let Some(seat) = self.players.get(player) {
            *player = *seat;
            return;
        }
        let team = (self.free.iter())
            .find(|(_, members)| members.contains(player))
            .map(|(team, _)| *team);
        let Some(at) = team.and_then(|t| self.stand_in(t)) else {
            return;
        };
        let taken: BTreeSet<_> = self.players.values().copied().collect();
        if let Some(seat) = self.free[at].1.iter().find(|p| !taken.contains(p)) {
            self.players.insert(*player, *seat);
            *player = *seat;
        }
    }

    /// For news that an empire fell, which its row shows too, but not which of two that are gone.
    fn fallen(&mut self, player: &mut PlayerId) {
        if !self.dead.contains(player) {
            return;
        }
        let next = self.dead[self.fell.len().min(self.dead.len() - 1)];
        *player = *self.fell.entry(*player).or_insert(next);
    }

    /// For news of a place: the owner of what the guest sees there stays true.
    fn unseen(&mut self, player: &mut PlayerId) {
        if !self.mapped.contains(player) {
            self.player(player);
        }
    }

    /// Two teams of a relation, lower id first.
    fn pair(&mut self, a: &mut TeamId, b: &mut TeamId) {
        self.team(a);
        self.team(b);
        if *a > *b {
            std::mem::swap(a, b);
        }
    }

    fn relation(&mut self, r: &mut Relation) {
        for t in &mut r.declarers {
            self.team(t);
        }
        self.pair(&mut r.a, &mut r.b);
        r.declarers.sort_unstable();
        // Whom the neighbours feared when they signed is on no screen.
        if let Some(s) = &mut r.security {
            s.coalition_target = None;
        }
    }
}
