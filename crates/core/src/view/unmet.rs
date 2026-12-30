//! What a seat that plans may know of an empire it has not met: its VP, and nothing else.
//!
//! Every screen hides the rest (`app/src/empires.ts::unmetTeam`, `crates/client` `people_hidden`), so a brain
//! must not read it either: "the strongest AI sees through the same fog as you" (issue 4157). This is the one
//! place that removes it, for `ViewDetail::Decisions`, `ai_view` and the advisor.
//!
//! The planner compares empires, so a blank army would read as "defenceless" and a blank economy as "poor".
//! Each hidden number is therefore a guess any player could make: the average of the empires this seat knows,
//! its own included. The guess is computed only from facts the seat may see.

use super::{PlayerPublic, PlayerView, TileView};
use crate::diplomacy::RelationState;
use crate::{AiDifficulty, Faction, Order, PlayerId, TeamId};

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

    let guess = Guess::from_known(view.players.iter().filter(|p| p.alive && !hidden(p.team)));
    let mut unmet: Vec<PlayerId> = Vec::new();
    // Only the Mongols build a landmark that isn't a Great Work, so other games skip the search for one.
    let mongols = (view.players.iter()).any(|p| hidden(p.team) && p.faction == Faction::Mongols);
    let cities = &view.cities;
    for p in view.players.iter_mut().filter(|p| hidden(p.team)) {
        unmet.push(p.id);
        // Explored land shows its cities through fog, without contact: it has at least those.
        let seen = cities.iter().filter(|c| c.owner == p.id).count() as u32;
        *p = guess.stand_in(p, seen);
    }
    let of_unmet = |p: PlayerId| unmet.contains(&p);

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
    d.alliances = crate::diplomacy::alliance_sides(&d.relations);
    d.open_borders.retain(|(a, b)| !secret(*a, *b));
    d.betrayals.retain(|b| !secret(b.by, b.against));
    // What a treaty or war with an empire we have not met would bring names the wars it is in.
    for a in &mut d.actions {
        let (Order::ProposeTreaty { to: with, .. } | Order::DeclareWar { against: with, .. }) =
            a.order
        else {
            continue;
        };
        if hidden(with) {
            a.new_wars.clear();
            a.calls.clear();
            a.also_agree.clear();
        }
    }
    d.upkeep_waivers.retain(|(with, _)| !hidden(*with));
    // It lists the coalition's Alliances and wars, and no planner reads it.
    d.coalition = None;
    if let Some(p) = &mut d.pact {
        // The screens show the pact's army figures only between its first member and its launch
        // (`app/src/rivalWin.ts::pactLine`).
        if p.members.is_empty() || p.launched.is_some() {
            if hidden(p.target) {
                p.target_strength = view
                    .players
                    .iter()
                    .filter(|q| q.team == p.target)
                    .map(|q| q.army)
                    .sum();
            }
            if p.members.iter().any(|m| hidden(*m)) {
                p.strength = 0;
            }
        }
    }
    // The conqueror the neighbours may unite against is announced to everyone; other records are not.
    let announced = d.pact.as_ref().map(|p| p.target);
    if let Some(l) = &mut d.limited {
        l.conquests
            .retain(|c| !hidden(c.team) || announced == Some(c.team));
    }

    // A mark or mission that names its people (the client's `hideUnmetLandmarks`), unless our team holds it.
    let ours: Vec<PlayerId> = view
        .players
        .iter()
        .filter(|p| p.team == me)
        .map(|p| p.id)
        .collect();
    let secret = |of: PlayerId, holder: PlayerId| of_unmet(of) && !ours.contains(&holder);
    view.missions.retain(|m| !of_unmet(m.player));
    view.great_works.retain(|g| !of_unmet(g.player));
    view.courier_halls.retain(|g| !secret(g.of, g.holder));
    view.imperial_diwans.retain(|g| !secret(g.of, g.holder));
    view.colonias.retain(|g| !secret(g.of, g.holder));
    view.royal_tombs.retain(|g| !secret(g.of, g.holder));
    view.tomb_sites.retain(|g| !secret(g.of, g.holder));
    view.byzantine_capitals.retain(|b| !of_unmet(b.player));
    // Explored land and an ally's borrowed sight show cities of empires we have not met. What marks one people's
    // work there stays hidden; Great Works anyone may build are public.
    if view.cities.iter().any(|c| of_unmet(c.owner)) {
        for c in view.cities.iter_mut().filter(|c| of_unmet(c.owner)) {
            c.capture_bounty = None;
            c.walls_building |= c.constantinople_walls_stage > 0;
            c.constantinople_walls = false;
            c.constantinople_walls_stage = 0;
            c.construction
                .take_if(|site| !crate::data::is_great_work(site.building));
        }
    }
    let station = |t: &TileView| {
        t.landmark.as_ref().is_some_and(|l| {
            !crate::data::is_great_work(l.building)
                && of_unmet(l.of)
                && !t.owner.is_some_and(|o| ours.contains(&o))
        })
    };
    // The tiles are shared with the cache: copy them only when one changes.
    if mongols && view.tiles.iter().any(station) {
        for t in view.tiles.iter_mut().filter(|t| station(t)) {
            t.landmark = None;
        }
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
}

impl Guess {
    fn from_known<'a>(known: impl Iterator<Item = &'a PlayerPublic>) -> Self {
        let mut sums = [0i64; 8];
        let mut n = 0i64;
        for p in known {
            n += 1;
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
        }
    }

    /// The public record of an unmet empire: what every screen shows of `p`, and the guess for the rest.
    fn stand_in(&self, p: &PlayerPublic, seen_cities: u32) -> PlayerPublic {
        let living = |x: i32| if p.alive { x } else { 0 };
        PlayerPublic {
            // Shown: the seat, whether a person plays it, whether it lives, its VP and its score.
            id: p.id,
            team: p.team,
            is_human: p.is_human,
            alive: p.alive,
            vp: p.vp,
            score: p.score.clone(),
            unmet: true,
            // Hidden.
            name: String::new(),
            faction: UNMET_PEOPLE,
            difficulty: AiDifficulty::default(),
            search: false,
            vp_sources: Vec::new(),
            capitals_taken: Vec::new(),
            capital_stands: p.alive,
            cities: if p.alive {
                self.cities.max(seen_cities)
            } else {
                0
            },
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
            decadence_percent: 0,
            wild_called_turn: None,
        }
    }
}
