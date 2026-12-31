//! What a seat that plans may know of an empire it has not met: its VP, and nothing else.
//!
//! Every screen hides the rest (`app/src/empires.ts::unmetTeam`, `crates/client` `people_hidden`), so a brain
//! must not read it either: "the strongest AI sees through the same fog as you" (issue 4157). This is the one
//! place that removes it, for `ViewDetail::Decisions`, `ai_view` and the advisor.
//!
//! The planner compares empires, so a blank army would read as "defenceless" and a blank economy as "poor".
//! Each hidden number is therefore a guess any player could make: the average of the empires this seat knows,
//! its own included. The guess is computed only from facts the seat may see.

use super::{CityView, PlayerPublic, PlayerView, TileView, UnitView};
use crate::diplomacy::{DiplomaticAction, NewWar, RelationState};
use crate::handicap::strength_change;
use crate::{AiDifficulty, Faction, Order, PlayerId, TeamId, combat};

/// Stands for the people of an unmet empire (`PlayerPublic::unmet`). It says nothing about who plays: it is the
/// people barbarians count as (`PlayerView::faction_of`), whose units have the ordinary numbers.
pub const UNMET_PEOPLE: Faction = Faction::India;

impl PlayerView {
    /// Whether `team` is a rival this seat has not met: no contact, and no War, Alliance or Peace truce with it.
    pub fn unmet_team(&self, team: TeamId) -> bool {
        let d = &self.diplomacy;
        if team == self.team || d.legacy || d.met.contains(&team) {
            return false;
        }
        !d.relations.iter().any(|r| {
            (matches!(r.state, RelationState::War | RelationState::Alliance)
                || r.guarantee_until > 0)
                && r.between(team, self.team)
        })
    }
}

/// A handicap is on screen only where it takes a point off `u`; elsewhere it would tell the AI level.
pub(super) fn hide_handicap(u: &mut UnitView) {
    let cut = |base| strength_change(u.handicap, base);
    if cut(u.strength) == 0 && cut(u.ranged) == 0 {
        u.handicap = 0;
    }
}

/// Remove everything a player in this seat could not see about the empires it has not met. Doing it twice
/// changes nothing. A finished game and an observer's view hide nobody.
pub fn hide_unmet(view: &mut PlayerView) {
    if view.finished || view.observer {
        return;
    }
    let mut teams: Vec<TeamId> = view.players.iter().map(|p| p.team).collect();
    teams.sort_unstable();
    teams.dedup();
    teams.retain(|t| view.unmet_team(*t));
    if teams.is_empty() {
        return;
    }
    let hidden = |t: TeamId| teams.contains(&t);
    // Those still in the game, by what every seat sees: the fewest VP first, then the seat.
    let mut unknown: Vec<(u32, TeamId)> = teams
        .iter()
        .filter_map(|t| {
            let mut living = view.players.iter().filter(|p| p.team == *t && p.alive);
            living.next().map(|p| (p.vp, *t))
        })
        .collect();
    unknown.sort_unstable();
    let unknown: Vec<TeamId> = unknown.into_iter().map(|(_, t)| t).collect();

    let mut guess = Guess::from_known(view.players.iter().filter(|p| p.alive && !hidden(p.team)));
    // An original capital in sight, whoever holds it, shows that this game records them.
    guess.capital_stands |= view.cities.iter().any(|c| c.original_capital);
    let unmet: Vec<PlayerId> = (view.players.iter())
        .filter(|p| hidden(p.team))
        .map(|p| p.id)
        .collect();
    let of_unmet = |p: PlayerId| unmet.contains(&p);
    let ours: Vec<PlayerId> = (view.players.iter())
        .filter(|p| p.team == view.team)
        .map(|p| p.id)
        .collect();
    // The Yam Relay Station names the Mongols. On land we have not explored, its tile's owner would still mark the
    // place. Only the Mongols build a landmark that isn't a Great Work, so other games skip the search for one (a guest is
    // not told who an unmet empire is), and the tiles are shared with the cache: copy them only when one changes.
    let mongols =
        (view.players.iter()).any(|p| hidden(p.team) && (p.unmet || p.faction == Faction::Mongols));
    let station = |t: &TileView| {
        t.landmark.as_ref().is_some_and(|l| {
            !crate::data::is_great_work(l.building)
                && of_unmet(l.of)
                && !t.owner.is_some_and(|o| ours.contains(&o))
        })
    };
    if mongols && view.tiles.iter().any(station) {
        for t in view.tiles.iter_mut().filter(|t| station(t)) {
            t.landmark = None;
            if !t.explored {
                t.owner = None;
            }
        }
    }
    let seats = Seats::new(view, &unmet);
    let cities = &view.cities;
    for p in view.players.iter_mut().filter(|p| hidden(p.team)) {
        // Explored land shows its cities through fog, without contact: it has at least those.
        let seen = cities.iter().filter(|c| seats.of(c.owner) == p.id).count() as u32;
        *p = guess.stand_in(p, seen);
    }
    // Where a screen says "an unknown empire", the same seat stands for each of them: the first of the living with
    // the fewest VP. A city's founder never becomes its owner that way.
    let mut by_vp: Vec<(bool, u32, PlayerId)> = (view.players.iter())
        .filter(|p| of_unmet(p.id))
        .map(|p| (!p.alive, p.vp, p.id))
        .collect();
    by_vp.sort_unstable();
    let unnamed = |p: PlayerId, but: Option<PlayerId>| {
        let mut others = by_vp.iter().map(|(_, _, id)| *id);
        if of_unmet(p) {
            others.find(|id| Some(*id) != but).unwrap_or(p)
        } else {
            p
        }
    };

    // The Relations table shows a pair only once both are met; our own relations stay.
    let me = view.team;
    let d = &mut *view.diplomacy;
    let secret = |a: TeamId, b: TeamId| a != me && b != me && (hidden(a) || hidden(b));
    for r in d.relations.iter_mut().filter(|r| secret(r.a, r.b)) {
        r.state = RelationState::Peace;
        r.effective_turn = 1;
        r.guarantee_until = 0;
        r.version = 0;
        r.security = None;
        r.war_id = None;
        r.declarers.clear();
    }
    // Each Alliance records whom the neighbours feared when it was signed. With this experiment that depends on how
    // many cities each empire had, which no screen says of an unmet one.
    if view.rule_experiments.expansion_coalitions {
        for s in d.relations.iter_mut().filter_map(|r| r.security.as_mut()) {
            s.coalition_target = None;
        }
    }
    d.alliances = crate::diplomacy::alliance_sides(&d.relations);
    d.open_borders.retain(|(a, b)| !secret(*a, *b));
    d.betrayals.retain(|b| !secret(b.by, b.against));
    // The Diplomacy panel lists no unmet empire, so what we may do to one says nothing: a refusal would tell that
    // it is our ally's ally. The one exception is the coalition's target, which every screen offers War on.
    let target = d.pact.as_ref().map(|p| p.target);
    for a in &mut d.actions {
        if let Order::ProposeTreaty { to: with, .. }
        | Order::ProposeSettlement { to: with, .. }
        | Order::DeclareWar { against: with, .. } = a.order
            && hidden(with)
        {
            a.new_wars.clear();
            a.calls.clear();
            a.also_agree.clear();
            let offered = matches!(a.order, Order::DeclareWar { .. }) && target == Some(with);
            if !offered {
                a.betrayal = false;
                a.betrayed_teams.clear();
                a.blocked_reason = Some(crate::diplomacy::NOT_MET.into());
            }
            continue;
        }
        Unnamed::hide(&unknown, a);
    }
    // A War refused above is not waiting for our units to leave, and the list would tell whose ally it is.
    let actions = &d.actions;
    let refused = |o: &Order| {
        let not_met = Some(crate::diplomacy::NOT_MET);
        (actions.iter()).any(|a| a.order == *o && a.blocked_reason.as_deref() == not_met)
    };
    d.units_inside.retain(|u| !refused(&u.order));
    for c in d.calls.iter_mut().filter(|c| hidden(c.target)) {
        c.target = Unnamed::new(&unknown, &[], &[], &[c.target]).of(c.target);
        c.war_version = 0;
    }
    // The engine names no unmet enemy; a view from before #4775 may.
    d.upkeep_waivers
        .retain(|(_, enemy)| !enemy.is_some_and(hidden));
    // It lists the coalition's Alliances and wars, and no planner reads it.
    d.coalition = None;
    if let Some(p) = &mut d.pact {
        if hidden(p.target) || p.members.iter().any(|m| hidden(*m)) {
            // Before launch, count only the known members' contributions. After launch there
            // are no parts to separate, and the total would reveal distance to the target.
            if p.launched.is_some() {
                p.strength = 0;
            } else {
                for part in &p.parts {
                    if hidden(part.team) {
                        p.strength -= part.points;
                    }
                }
            }
            if hidden(p.target) {
                p.target_strength = view
                    .players
                    .iter()
                    .filter(|q| q.team == p.target)
                    .map(|q| q.army)
                    .sum();
            }
            p.parts.clear();
        }
        // The target is public, so it stands for no member.
        let others: Vec<TeamId> = (unknown.iter().copied())
            .filter(|t| *t != p.target)
            .collect();
        let names = Unnamed::new(&others, &[], &[], &p.members);
        for m in &mut p.members {
            *m = names.of(*m);
        }
        p.members.sort_unstable();
    }
    // The conqueror the neighbours may unite against is announced, with its points in `PactView::conquest`.
    // Nothing else about an unmet empire's conquests is.
    if let Some(l) = &mut d.limited {
        l.conquests.retain(|c| !hidden(c.team));
        l.standings.retain(|r| !hidden(r.team));
    }

    // A mark or mission that names its people (the client's `hideUnmetLandmarks`), unless our team holds it.
    let secret = |of: PlayerId, holder: PlayerId| of_unmet(of) && !ours.contains(&holder);
    view.missions.retain(|m| !of_unmet(m.player));
    view.great_works.retain(|g| !of_unmet(g.player));
    view.courier_halls.retain(|g| !secret(g.of, g.holder));
    view.imperial_diwans.retain(|g| !secret(g.of, g.holder));
    view.colonias.retain(|g| !secret(g.of, g.holder));
    view.royal_tombs.retain(|g| !secret(g.of, g.holder));
    view.tomb_sites.retain(|g| !secret(g.of, g.holder));
    view.byzantine_capitals.retain(|b| !of_unmet(b.player));
    // The holder of a mark we may see is on screen "an unknown empire" too, like the owner of its land.
    let stand_in = |of: &mut PlayerId, holder: &mut PlayerId| {
        *holder = seats.of(*holder);
        *of = unnamed(*of, Some(*holder));
    };
    for g in &mut view.courier_halls {
        stand_in(&mut g.of, &mut g.holder);
    }
    view.courier_halls.sort_by_key(|g| g.city);
    for g in &mut view.imperial_diwans {
        stand_in(&mut g.of, &mut g.holder);
    }
    view.imperial_diwans.sort_by_key(|g| g.city);
    for list in [
        &mut view.colonias,
        &mut view.royal_tombs,
        &mut view.tomb_sites,
    ] {
        for g in list.iter_mut() {
            stand_in(&mut g.of, &mut g.holder);
        }
        // They are listed by the empire whose mark it is.
        list.sort_by_key(|g| g.city);
    }
    // Our own price for an unmet empire's city is refused by name and counts guards we can't see
    // (`app/src/buyCity.ts::myCityBuy`). Of what others would pay, the breakdown is on screen for our own cities only.
    let city_of = |b: &crate::buy_city::CityBuyView, whose: &dyn Fn(PlayerId) -> bool| {
        (view.cities.iter()).any(|c| c.id == b.city && whose(c.owner))
    };
    let buyer = view.me;
    view.city_buys.retain(|b| {
        if b.buyer == buyer {
            !city_of(b, &of_unmet)
        } else {
            city_of(b, &|p| ours.contains(&p))
        }
    });
    // Explored land and an ally's borrowed sight show cities of empires we have not met. What marks one people's
    // work there stays hidden; Great Works anyone may build are public.
    // An empire that founded, lost or first held a city of someone else stays unnamed there, our own cities included.
    let once = |c: &CityView| {
        [
            c.founder,
            c.original_capital_of,
            c.occupied_from,
            c.occupation_lock,
            c.detail.as_ref().and_then(|d| d.former_owner),
        ]
    };
    let named = |c: &CityView| {
        of_unmet(c.owner)
            || once(c)
                .iter()
                .flatten()
                .any(|p| *p != c.owner && of_unmet(*p))
    };
    if view.cities.iter().any(named) {
        let rules = view.rule_experiments;
        for c in view.cities.iter_mut().filter(|c| named(c)) {
            let (real, owner) = (c.owner, seats.of(c.owner));
            // It would tell how many cities an unmet empire has.
            c.last_city &= !of_unmet(c.occupied_from.unwrap_or(real));
            c.owner = owner;
            for p in [
                &mut c.founder,
                &mut c.original_capital_of,
                &mut c.occupied_from,
                &mut c.occupation_lock,
            ]
            .into_iter()
            .flatten()
            {
                *p = if *p == real {
                    owner
                } else {
                    unnamed(*p, Some(owner))
                };
            }
            let former = c.detail.as_ref().and_then(|d| d.former_owner);
            if let (Some(p), Some(d)) = (former.filter(|p| of_unmet(*p)), &mut c.detail) {
                d.former_owner = Some(unnamed(p, Some(owner)));
            }
            if !of_unmet(owner) {
                continue;
            }
            c.greece_captive_tech = false;
            c.capture_bounty = None;
            c.walls_building |= c.constantinople_walls_stage > 0;
            c.constantinople_walls = false;
            c.constantinople_walls_stage = 0;
            c.construction
                .take_if(|site| !crate::data::is_great_work(site.building));
            if !c.visible {
                // Out of sight a screen shows its Walls and their level, and no strength or health. The raw numbers
                // hold its people's and era's bonuses, so work them out for an ordinary empire of the guessed era.
                let damage = c.walls_max_hp - c.walls_hp;
                c.walls_max_hp =
                    combat::walls_max_hp_upgraded(c.walls_level, c.walls_upgrades, false);
                c.walls_hp = (c.walls_max_hp - damage).max(0);
                c.strength = combat::city_defense_for_rules(
                    rules,
                    UNMET_PEOPLE,
                    c.population,
                    c.walls,
                    c.fort_tier(),
                    c.hp,
                    guess.era.saturating_sub(1),
                )
                .total;
            }
        }
    }
    // Barbarians take their handicap from the hardest AI empire, met or not.
    let handicapped = |u: &&mut UnitView| of_unmet(u.owner) || u.owner.is_barbarian();
    (view.units.iter_mut().filter(handicapped)).for_each(hide_handicap);
    let named = |u: &UnitView| of_unmet(u.owner) || u.occupation_lock.is_some_and(of_unmet);
    if view.units.iter().any(named) {
        for u in view.units.iter_mut().filter(|u| named(u)) {
            if of_unmet(u.owner) {
                // A unit's card shows the moves it will have next turn, not what it had left.
                u.moves_left = u.max_moves;
            }
            u.owner = seats.of(u.owner);
            u.occupation_lock = u.occupation_lock.map(|p| unnamed(p, Some(u.owner)));
        }
    }
    if (view.research.era_firsts.iter()).any(|(_, p)| of_unmet(*p)) {
        for (_, p) in &mut view.research.era_firsts {
            *p = unnamed(*p, None);
        }
    }
    // The prompt says "an unknown empire shared its learning".
    if let Some(from) = (view.actions.free_techs.as_mut()).and_then(|f| f.from.as_mut()) {
        *from = unnamed(*from, None);
    }
    for c in &mut view.campaigns {
        c.owner = seats.of(c.owner);
    }
    for t in &mut view.observed_threats {
        t.owner = seats.of(t.owner);
    }
    for a in &mut view.air_sightings {
        a.owner = seats.of(a.owner);
    }
    for a in &mut view.air_contacts {
        a.owner = seats.of(a.owner);
    }
    let built = |t: &TileView| t.landmark.as_ref().is_some_and(|l| of_unmet(l.of));
    let moved = (seats.0.iter())
        .filter(|(real, seat)| real != seat)
        .any(|(real, _)| {
            let code = u16::from(real.0);
            view.tiles.packed_owners().contains(&code)
        });
    if moved || view.tiles.iter().any(built) {
        for t in view.tiles.iter_mut() {
            let real = t.owner;
            t.owner = real.map(|o| seats.of(o));
            if let Some(l) = &mut t.landmark {
                l.of = match t.owner {
                    Some(owner) if Some(l.of) == real => owner,
                    owner => unnamed(l.of, owner),
                };
            }
        }
    }
}

/// Which seat stands on the map for each unmet empire. The screens draw them all in one grey and never say which
/// row of the score table owns a city, so the seats are handed out by where things are: the owner of the first known
/// city by position gets the first seat, whoever it really is. One empire's land stays one empire's.
///
/// Never order by city or unit number: a new game numbers them in seat order.
struct Seats(Vec<(PlayerId, PlayerId)>);

impl Seats {
    fn new(view: &PlayerView, unmet: &[PlayerId]) -> Self {
        // A mark of an empire we know is on every screen, even on unexplored land. Its holder owns its tile and not
        // always its city, so the list and the builder tell two marks of one place apart.
        let goals = [&view.colonias, &view.royal_tombs, &view.tomb_sites];
        let goals = (goals.into_iter().zip(1u8..))
            .flat_map(|(list, n)| list.iter().map(move |g| (g.holder, Some(g.at), n, g.of)));
        let halls = (view.courier_halls.iter()).map(|g| (g.holder, g.tile, 4, g.of));
        let diwans = view.imperial_diwans.iter().map(|g| {
            let city = view.cities.iter().find(|c| c.id == g.city);
            (g.holder, city.map(|c| c.pos), 5, g.of)
        });
        let held: Vec<_> = (goals.chain(halls).chain(diwans))
            .filter(|(.., of)| !unmet.contains(of))
            .map(|(holder, at, list, of)| (holder, (at.is_none(), at, list, of)))
            .collect();
        // Its first city, tile, unit or remembered aircraft we know of.
        let first = |p: PlayerId| {
            let city = (view.cities.iter().filter(|c| c.owner == p))
                .map(|c| (false, Some(c.pos), 0, PlayerId(0)))
                .chain(
                    held.iter()
                        .filter(|(holder, _)| *holder == p)
                        .map(|(_, mark)| *mark),
                )
                .min();
            let tile = if city.is_none() {
                let code = u16::from(p.0);
                view.tiles.packed_owners().iter().position(|o| *o == code)
            } else {
                None
            };
            // Two units may share a tile, so the place in the list comes last.
            let units = (view.units.iter().enumerate())
                .filter(|(_, u)| u.owner == p)
                .map(|(i, u)| (u.pos, 0, u.kind, i));
            let threats = (view.observed_threats.iter().enumerate())
                .filter(|(_, t)| t.owner == p)
                .map(|(i, t)| (t.pos, view.turn.saturating_sub(t.seen_turn) + 1, t.kind, i));
            let unit = units.chain(threats).min();
            let air = view.air_contacts.iter().position(|a| a.owner == p);
            // `None` sorts first, so ask what is missing before which it is.
            let known = (city.is_none(), city, tile.is_none(), tile);
            // Two owners tie only when nothing in the view is theirs.
            (known, unit.is_none(), unit, air.is_none(), air, p)
        };
        let mut owners: Vec<PlayerId> = unmet.to_vec();
        owners.sort_by_cached_key(|p| first(*p));
        // Living empires first: the owner of a city we see lives.
        let dead = |p: PlayerId| !view.players.iter().any(|q| q.id == p && q.alive);
        let mut seats: Vec<PlayerId> = unmet.to_vec();
        seats.sort_unstable_by_key(|p| (dead(*p), *p));
        Self(owners.into_iter().zip(seats).collect())
    }

    fn of(&self, p: PlayerId) -> PlayerId {
        (self.0.iter().find(|(real, _)| *real == p)).map_or(p, |(_, seat)| *seat)
    }
}

/// Stand-ins for the empires a forecast calls "an unknown empire": each becomes one of `unknown`, chosen
/// without looking at which it is. With one unknown empire left in the game, that is the right one, as a player
/// could work out.
pub(super) struct Unnamed(Vec<(TeamId, TeamId)>);

/// One thing a forecast says of an unknown empire: which list and side it is on, and the empire opposite.
type Line = (u8, Option<TeamId>);

impl Unnamed {
    /// A forecast says only "an unknown empire", so it keeps how many there are and not which.
    pub(super) fn hide(unknown: &[TeamId], a: &mut DiplomaticAction) {
        let names = Self::new(unknown, &a.new_wars, &a.calls, &a.also_agree);
        for w in a.new_wars.iter_mut().chain(&mut a.calls) {
            w.team = names.of(w.team);
            w.enemy = names.of(w.enemy);
        }
        for t in &mut a.also_agree {
            *t = names.of(*t);
        }
        a.new_wars.sort_unstable();
        a.calls.sort_unstable();
        a.also_agree.sort_unstable();
    }

    fn new(unknown: &[TeamId], wars: &[NewWar], calls: &[NewWar], agree: &[TeamId]) -> Self {
        // What the forecast says of each, with every other unknown empire left unnamed.
        let known = |t: TeamId| (!unknown.contains(&t)).then_some(t);
        let mut said: Vec<(Vec<Line>, TeamId)> = unknown
            .iter()
            .map(|t| {
                let pairs = |list: &[NewWar], kind: u8| {
                    list.iter()
                        .filter_map(|w| match (w.team == *t, w.enemy == *t) {
                            (true, _) => Some((kind, known(w.enemy))),
                            (_, true) => Some((kind + 1, known(w.team))),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                };
                let mut lines = pairs(wars, 0);
                lines.extend(pairs(calls, 2));
                lines.extend(agree.iter().filter(|a| *a == t).map(|_| (4, None)));
                lines.sort_unstable();
                (lines, *t)
            })
            .filter(|(lines, _)| !lines.is_empty())
            .collect();
        said.sort_unstable();
        Self(
            said.into_iter()
                .zip(unknown)
                .map(|((_, t), stand_in)| (t, *stand_in))
                .collect(),
        )
    }

    fn of(&self, team: TeamId) -> TeamId {
        (self.0.iter().find(|(t, _)| *t == team)).map_or(team, |(_, stand_in)| *stand_in)
    }
}

/// The average living empire among those the seat knows.
struct Guess {
    cities: u32,
    era: u8,
    gold: i32,
    economy: i32,
    army: i32,
    advancement: i32,
    science: i32,
    power: i32,
    /// The strongest level of an AI empire the seat knows, its own included; without one, the level that has no
    /// handicap. The level sets the empire's (`handicap`).
    level: AiDifficulty,
    /// Whether an unmet empire is taken to hold its original capital: yes, unless nothing the seat knows shows that
    /// this game records them. A save from before that has none for anyone, and an unmet empire must not look like the
    /// only one with a capital.
    capital_stands: bool,
}

impl Guess {
    fn from_known<'a>(known: impl Iterator<Item = &'a PlayerPublic>) -> Self {
        let mut sums = [0i64; 8];
        let mut n = 0i64;
        let mut capital_stands = false;
        let mut level = None;
        for p in known {
            n += 1;
            capital_stands |= p.capital_stands;
            level = level.max((!p.is_human).then_some(p.difficulty));
            for (sum, x) in sums.iter_mut().zip([
                i64::from(p.cities),
                i64::from(p.era),
                i64::from(p.gold),
                i64::from(p.economy),
                i64::from(p.army),
                i64::from(p.advancement),
                i64::from(p.science),
                i64::from(p.power),
            ]) {
                *sum += x.max(0);
            }
        }
        // Rounded to the nearest whole number.
        let [
            cities,
            era,
            gold,
            economy,
            army,
            advancement,
            science,
            power,
        ] = sums.map(|sum| ((2 * sum + n) / (2 * n).max(1)) as i32);
        Self {
            cities: cities as u32,
            era: era as u8,
            gold,
            economy,
            army,
            advancement,
            science,
            power,
            level: level.unwrap_or(AiDifficulty::Normal),
            capital_stands,
        }
    }

    /// The public record of an unmet empire: what every screen shows of `p`, and the guess for the rest.
    fn stand_in(&self, p: &PlayerPublic, seen_cities: u32) -> PlayerPublic {
        let living = |x: i32| if p.alive { x } else { 0 };
        PlayerPublic {
            // Shown: the seat, whether a person plays it, whether it lives and its VP.
            id: p.id,
            team: p.team,
            is_human: p.is_human,
            alive: p.alive,
            vp: p.vp,
            unmet: true,
            wears: None,
            // Hidden.
            name: String::new(),
            faction: UNMET_PEOPLE,
            difficulty: self.level,
            search: false,
            vp_sources: Vec::new(),
            capitals_taken: Vec::new(),
            capital_stands: p.alive && self.capital_stands,
            cities: if p.alive {
                self.cities.max(seen_cities)
            } else {
                0
            },
            occupied_cities: 0,
            faction_goal_done: false,
            tomb_work: false,
            tomb_turns: 0,
            era: self.era,
            gold: living(self.gold),
            economy: living(self.economy),
            army: living(self.army),
            advancement: living(self.advancement),
            science: living(self.science),
            power: living(self.power),
            lead_percent: 0,
            wild_called_turn: None,
        }
    }
}
