//! Victory points: World Age cards, held rival capitals, Great Works and faction goals.
//! Metric and VP math live here; `update` (run at the end of each turn) applies changes.

use crate::economy;
use crate::events::Event;
use crate::goals::{self, GoalKind};
use crate::state::GameState;
use crate::types::*;
use std::collections::BTreeMap;

/// An empire's Power: the average of its total yields (Food + Production + Gold + Science) over
/// the trailing window. Public. Zero before the first turn is recorded.
pub fn power(state: &GameState, p: PlayerId) -> i32 {
    let h = &state.player(p).power_history;
    let window = usize::from(crate::experiments::POWER_WINDOW_TURNS);
    let recent = &h[h.len().saturating_sub(window)..];
    if recent.is_empty() {
        return 0;
    }
    (recent.iter().map(|v| i64::from(*v)).sum::<i64>() / recent.len() as i64) as i32
}

/// The midpoint of living empires' Power, for descriptive simulation telemetry.
pub fn median_power(state: &GameState) -> i32 {
    let mut powers: Vec<i32> = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| power(state, p.id))
        .collect();
    powers.sort_unstable();
    match powers.len() {
        0 => 0,
        n if n % 2 == 1 => powers[n / 2],
        n => (powers[n / 2 - 1] + powers[n / 2]) / 2,
    }
}

/// The mean Power of the living empires. The leader is in it, so it rises with a runaway's own
/// Power and that runaway's lead over it stays bounded.
pub fn mean_power(state: &GameState) -> i32 {
    let powers: Vec<i64> = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| i64::from(power(state, p.id)))
        .collect();
    if powers.is_empty() {
        return 0;
    }
    (powers.iter().sum::<i64>() / powers.len() as i64) as i32
}

/// Power over the mean of the living empires, in percent, negative below it.
pub fn lead_percent(state: &GameState, p: PlayerId) -> i32 {
    lead_over_mean(state, p)
}

/// Lead over the mean Power of the living empires in percent: (Power - mean) / mean.
pub fn lead_over_mean(state: &GameState, p: PlayerId) -> i32 {
    if !state.player(p).alive {
        return 0;
    }
    let mean = i64::from(mean_power(state));
    if mean <= 0 {
        return 0;
    }
    ((i64::from(power(state, p)) - mean) * 100 / mean).clamp(-100, 10_000) as i32
}

/// Decadence: the percent cut from every income of `p`, one rate for Food (as slower growth),
/// Production, Gold and Science alike. Zero at or below the mean empire; above it in proportion to
/// the lead (`RuleExperiments::decadence_percent`). Read from the value refreshed at the end of each turn.
pub fn decadence_percent(state: &GameState, p: PlayerId) -> i32 {
    if state.setup.rule_experiments.decadence_slope() == 0 {
        0
    } else {
        state.player(p).decadence_percent
    }
}

/// What decadence would be today, from the empire's current lead (what `refresh_decadence` stores).
/// Nothing until the empire has a full window of Power behind it (50 turns at Standard): a lead
/// measured over fewer turns is an opening, not a verdict, and the opening's pace is tuned.
pub fn decadence_percent_now(state: &GameState, p: PlayerId) -> i32 {
    if state.setup.rule_experiments.decadence_slope() == 0 {
        return 0;
    }
    let window = usize::from(crate::experiments::POWER_WINDOW_TURNS);
    if state.player(p).power_history.len() < window {
        return 0;
    }
    state
        .setup
        .rule_experiments
        .decadence_percent(lead_percent(state, p))
}

/// Stores each living empire's decadence for the coming turn. Called once, right after the turn's
/// Power is recorded, so the rate depends only on the trailing window and no empire's yields
/// depend on turn order.
pub fn refresh_decadence(state: &mut GameState) {
    let rates: Vec<(PlayerId, i32)> = state
        .players
        .iter()
        .map(|p| {
            let rate = if p.alive {
                decadence_percent_now(state, p.id)
            } else {
                0
            };
            (p.id, rate)
        })
        .collect();
    for (p, rate) in rates {
        state.player_mut(p).decadence_percent = rate;
    }
}

/// An empire's public economy value: Gold plus Production across its cities.
pub fn economy_value(state: &GameState, p: PlayerId) -> i32 {
    state
        .cities_of(p)
        .map(|c| {
            let y = economy::city_totals(state, c);
            y.gold.saturating_add(y.production)
        })
        .fold(0_i32, i32::saturating_add)
}

/// An empire's public technological progress: furthest era entered (times 1000), ties broken by
/// technologies known.
pub fn advancement(state: &GameState, p: PlayerId) -> i32 {
    i32::from(crate::objectives::era_of(state, p)) * 1000 + state.player(p).techs.len() as i32
}

/// An empire's army strength: combat value of its units and aircraft in cities, including era
/// quality, promotions, supply and remaining health. Public.
pub fn army_strength(state: &GameState, p: PlayerId) -> i32 {
    state
        .units_of(p)
        .map(|u| crate::army::unit_value(state, u))
        .chain(state.aircraft.iter().filter_map(|a| {
            state
                .cities
                .get(&a.city)
                .filter(|city| city.owner == p)
                .map(|_| crate::army::aircraft_value(state, a))
        }))
        .fold(0_i32, i32::saturating_add)
}

/// A player's victory points, by source.
pub fn vp(state: &GameState, p: PlayerId) -> Vec<(VpSource, u32)> {
    let mut out = Vec::new();
    if let Some(building) = state.player(p).great_work_completed {
        for tile in &state.map.tiles {
            if tile
                .landmark
                .is_some_and(|s| s.of == p && s.building == building)
                && tile.owner == Some(p)
            {
                out.push((VpSource::GreatWork { of: p }, GREAT_WORK_VP));
            }
        }
    }
    for (era, record) in &state.player(p).eras {
        if record.scored.is_some() {
            out.push((
                VpSource::EraObjective { era: *era },
                crate::objectives::card_vp(*era),
            ));
        }
    }
    for (capital, _) in capitals_held(state, p) {
        out.push((VpSource::CapitalTaken { capital }, CAPITAL_VP));
    }
    for (of, holder) in goals::holders(state) {
        if holder == p {
            out.push((
                VpSource::FactionGoal { of },
                goals::spec(state.player(of).faction).vp,
            ));
        }
    }
    out
}

/// VP for a world wonder (rules 106, #1010): 1 VP, builder-only while held. Capturing a rival's
/// wonder denies their 1 VP and awards 0 VP to the captor.
pub const GREAT_WORK_VP: u32 = 1;

/// VP for each rival original capital held (Sam, 2026-11-22, via the Fable review): held like a
/// world wonder, not kept for good.
pub const CAPITAL_VP: u32 = 1;

/// The rival original capitals `p` holds now, by city id, with their names. Each is worth
/// `CAPITAL_VP` while `p` holds it: an original capital founded by an empire of another team, or
/// any city such an empire founded under `RuleExperiments::city_vp`.
/// Retaken by anyone or razed, the point is gone the same turn.
pub fn capitals_held(state: &GameState, p: PlayerId) -> Vec<(CityId, String)> {
    state
        .cities
        .values()
        .filter(|c| c.owner == p && is_prize(state, c))
        .map(|c| (c.id, c.name.clone()))
        .collect()
}

/// Whether holding `c` scores for its owner: another team's empire founded it, and it is an original
/// capital or every city scores (`RuleExperiments::city_vp`).
fn is_prize(state: &GameState, c: &crate::state::City) -> bool {
    (c.original_capital || state.setup.rule_experiments.city_vp)
        && !c.owner.is_barbarian()
        && !c.founder.is_barbarian()
        && state.team_of(c.founder) != state.team_of(c.owner)
}

/// Who holds each rival original capital that scores now: city id to (holder, city name).
/// Barbarians never score.
pub(crate) fn capital_holders(state: &GameState) -> BTreeMap<CityId, (PlayerId, String)> {
    state
        .cities
        .values()
        .filter(|c| is_prize(state, c))
        .map(|c| (c.id, (c.owner, c.name.clone())))
        .collect()
}

/// Report every capital point that changed hands since `before` (the start of the turn), the
/// way a world wonder's change of hands is reported: the old holder's loss, then the new
/// holder's gain.
fn check_capitals(
    state: &GameState,
    before: &BTreeMap<CityId, (PlayerId, String)>,
    events: &mut Vec<Event>,
) {
    let now = capital_holders(state);
    for (capital, (old, name)) in before {
        if now.get(capital).map(|h| h.0) != Some(*old) {
            events.push(Event::CapitalLost {
                player: *old,
                capital: *capital,
                name: name.clone(),
            });
        }
    }
    for (capital, (new, name)) in &now {
        if before.get(capital).map(|h| h.0) != Some(*new) {
            events.push(Event::CapitalTaken {
                captor: *new,
                capital: *capital,
                name: name.clone(),
            });
        }
    }
}

/// What a score counts (`score_parts`). Serialized by name for the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ScorePart {
    Cities,
    Buildings,
    Technologies,
    Citizens,
    Vp,
}

/// Score points for one city, one building, one technology, one citizen and one VP. Chosen on
/// 1,300 Hard Blitz games (`docs/sim-results/blitz/README.md`): VP at 300 let the two factions
/// whose goal lands by turn 40 win 65% of their games, and counting buildings pays the builders.
pub const SCORE_PER_CITY: u32 = 100;
pub const SCORE_PER_BUILDING: u32 = 50;
pub const SCORE_PER_TECH: u32 = 40;
pub const SCORE_PER_CITIZEN: u32 = 10;
pub const SCORE_PER_VP: u32 = 100;

/// An empire's score as `(part, how many, points)`: every city, building (world wonders
/// included), technology, citizen and VP it holds now. A dead empire scores nothing. Public,
/// like the VP race it replaces at the turn limit of a game with
/// `RuleExperiments::score_victory`.
pub fn score_parts(state: &GameState, p: PlayerId) -> Vec<(ScorePart, u32, u32)> {
    let player = state.player(p);
    let counts = if player.alive {
        [
            state.cities_of(p).count() as u32,
            state.cities_of(p).map(|c| c.buildings.len() as u32).sum(),
            player.techs.len() as u32,
            state.cities_of(p).map(|c| c.population.max(0) as u32).sum(),
            vp_total(state, p),
        ]
    } else {
        [0; 5]
    };
    [
        (ScorePart::Cities, SCORE_PER_CITY),
        (ScorePart::Buildings, SCORE_PER_BUILDING),
        (ScorePart::Technologies, SCORE_PER_TECH),
        (ScorePart::Citizens, SCORE_PER_CITIZEN),
        (ScorePart::Vp, SCORE_PER_VP),
    ]
    .into_iter()
    .zip(counts)
    .map(|((part, each), n)| (part, n, n * each))
    .collect()
}

pub fn score_total(state: &GameState, p: PlayerId) -> u32 {
    score_parts(state, p)
        .iter()
        .map(|(_, _, points)| points)
        .sum()
}

pub fn team_score(state: &GameState, team: TeamId) -> u32 {
    state
        .team_members(team)
        .into_iter()
        .map(|p| score_total(state, p))
        .sum()
}

pub fn vp_total(state: &GameState, p: PlayerId) -> u32 {
    vp(state, p).iter().map(|(_, v)| v).sum()
}

pub fn team_vp(state: &GameState, team: TeamId) -> u32 {
    state
        .team_members(team)
        .into_iter()
        .map(|p| vp_total(state, p))
        .sum()
}

/// How close to its target a team must be for others to treat it as about to win: within this
/// many VP (the race panel's public near-victory warning uses the same line).
pub const NEAR_VICTORY_VP: u32 = 2;

/// Whether `team` is close to winning by VP: alive and on a victory hold, or within
/// `NEAR_VICTORY_VP` of its target. Public: every input is on the race panel.
pub fn near_victory(state: &GameState, team: TeamId) -> bool {
    let members = state.team_members(team);
    if !members.iter().any(|p| state.player(*p).alive) {
        return false;
    }
    state.vp_holds.contains_key(&team)
        || team_vp(state, team).saturating_add(NEAR_VICTORY_VP) >= team_target(state, team)
}

/// The solo VP target times the number of team members.
pub fn team_target(state: &GameState, team: TeamId) -> u32 {
    state.setup.rule_experiments.solo_vp_target() * (state.team_members(team).len() as u32).max(1)
}

/// End-of-turn scoring: score objectives and goals, check victory.
/// Runs after every other phase and before the turn counter advances.
pub fn update(state: &mut GameState, events: &mut Vec<Event>) {
    let vp = crate::objectives::CaptureVpSnapshot::new(state);
    update_with_capture_snapshot(state, events, &vp);
}

/// End-of-turn scoring with the VP relation frozen before this turn's captures.
pub fn update_with_capture_snapshot(
    state: &mut GameState,
    events: &mut Vec<Event>,
    vp: &crate::objectives::CaptureVpSnapshot,
) {
    if state.finished {
        return;
    }
    crate::objectives::update(state, events, vp);
    for id in state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| p.id)
        .collect::<Vec<_>>()
    {
        // Sakoku's countdown: one more turn end closed.
        if let Some(n) = state.player_mut(id).sakoku_turns {
            state.player_mut(id).sakoku_turns = Some(n + 1);
        }
        // One more turn of work on the royal tomb; at its target the tomb stands.
        if let Some(city) = crate::goals::tomb_turn_end(state, id) {
            let c = &state.cities[&city];
            events.push(Event::TombRaised {
                player: id,
                city,
                name: c.name.clone(),
                at: c.pos,
            });
        }
        check_faction_goal(state, id, events);
    }
    for id in (0..state.players.len()).map(|i| PlayerId(i as u8)) {
        check_great_work(state, id, events);
    }
    check_capitals(state, &vp.capitals, events);
    if !state.continued_after_victory {
        check_victory(state, events);
    }
}

fn check_great_work(state: &mut GameState, of: PlayerId, events: &mut Vec<Event>) {
    let Some(building) = state.player(of).great_work_completed else {
        return;
    };
    let before = state.player(of).great_work_holder;
    let holder = crate::landmarks::find(state, of, building).map(|(_, h)| h);
    if before == holder {
        return;
    }
    if let Some(old) = before
        && old == of
    {
        events.push(Event::GreatWorkLost {
            player: old,
            of,
            building,
            vp: GREAT_WORK_VP,
        });
    }
    if let Some(new) = holder
        && new == of
    {
        events.push(Event::GreatWorkCompleted {
            player: new,
            of,
            building,
            vp: GREAT_WORK_VP,
            again: before.is_some(),
        });
    }
    state.player_mut(of).great_work_holder = holder;
}

/// Explored land tiles, a native-exploration measure used by visibility/alliance tests.
pub fn explored_land_tiles(state: &GameState, p: PlayerId) -> i32 {
    let explored = &state.player(p).explored;
    state
        .map
        .tiles
        .iter()
        .enumerate()
        .filter(|(i, t)| explored.get(*i) && t.terrain.is_land())
        .count() as i32
}

/// Claim a Permanent goal once; set or clear a Live goal every turn end (it scores only while it
/// holds). Held goals score through `goals::holders` and need no claim.
fn check_faction_goal(state: &mut GameState, p: PlayerId, events: &mut Vec<Event>) {
    let faction = state.player(p).faction;
    let spec = goals::spec_of(state, p);
    let done = state.player(p).faction_goal_done;
    let reached = match spec.kind {
        GoalKind::Permanent => done || goals::reached(state, p),
        GoalKind::Live => goals::reached(state, p),
        GoalKind::Held => return check_held_goal(state, p, events),
    };
    if reached == done {
        return;
    }
    let player = state.player_mut(p);
    player.faction_goal_done = reached;
    if reached {
        let again = player.faction_goal_reached_before;
        player.faction_goal_reached_before = true;
        events.push(Event::FactionGoalCompleted {
            player: p,
            faction,
            vp: spec.vp,
            again,
        });
    } else {
        events.push(Event::FactionGoalLost {
            player: p,
            faction,
            vp: spec.vp,
        });
    }
}

/// A Held goal scores for whoever holds its item (`goals::held_by`); report every change of
/// hands, the owner's own flag following whether it holds the item itself.
fn check_held_goal(state: &mut GameState, of: PlayerId, events: &mut Vec<Event>) {
    let faction = state.player(of).faction;
    let vp = goals::spec_of(state, of).vp;
    let holder = goals::held_by(state, of);
    state.player_mut(of).faction_goal_done = holder == Some(of);
    let before = state.player(of).goal_holder;
    if holder == before {
        return;
    }
    let player = state.player_mut(of);
    player.goal_holder = holder;
    let again = player.faction_goal_reached_before;
    if let Some(old) = before {
        events.push(Event::FactionGoalLost {
            player: old,
            faction,
            vp,
        });
    }
    if let Some(new) = holder {
        player.faction_goal_reached_before = true;
        events.push(Event::FactionGoalCompleted {
            player: new,
            faction,
            vp,
            again,
        });
    }
}

fn team_population(state: &GameState, team: TeamId) -> i32 {
    state
        .cities
        .values()
        .filter(|c| state.team_of(c.owner) == team)
        .map(|c| c.population)
        .sum()
}

pub(crate) fn team_label(state: &GameState, team: TeamId) -> String {
    state
        .team_members(team)
        .into_iter()
        .map(|p| state.player(p).name.clone())
        .collect::<Vec<_>>()
        .join(" & ")
}

fn finish(state: &mut GameState, winner: Option<TeamId>, reason: String, events: &mut Vec<Event>) {
    state.finished = true;
    state.winner = winner;
    events.push(match winner {
        Some(team) => Event::GameWon { team, reason },
        None => Event::GameDrawn { reason },
    });
}

/// Advance every team's VP hold at the end of a turn: a team at its target starts a hold (count
/// 1, event: the turn it reaches the target is the first turn held) and gains one per later turn
/// end; a team below it, or eliminated, loses its hold
/// (event if it had one). Returns the teams whose hold is complete.
fn update_vp_holds(
    state: &mut GameState,
    alive: &[TeamId],
    events: &mut Vec<Event>,
) -> Vec<TeamId> {
    let needed = state.setup.rule_experiments.vp_hold_turns();
    let mut complete = Vec::new();
    for team in state.teams() {
        let vp = team_vp(state, team);
        let target = team_target(state, team);
        let at_target = alive.contains(&team) && vp >= target;
        match (state.vp_holds.get(&team).copied(), at_target) {
            (None, true) => {
                state.vp_holds.insert(team, 1);
                // A hold of one turn is already won: there is no countdown to announce.
                if needed > 1 {
                    events.push(Event::VictoryHoldStarted {
                        team,
                        vp,
                        target,
                        turns_needed: needed,
                    });
                }
            }
            (Some(held), true) => {
                state.vp_holds.insert(team, held + 1);
            }
            (Some(held), false) => {
                state.vp_holds.remove(&team);
                events.push(Event::VictoryHoldBroken {
                    team,
                    turns_held: held,
                    vp,
                    target,
                });
            }
            (None, false) => {}
        }
        if state.vp_holds.get(&team).is_some_and(|h| *h >= needed) {
            complete.push(team);
        }
    }
    complete
}

/// Whether `member`'s original capital still counts for the capitals victory: it stands and a
/// member of the same team owns it (a capital owned by another team, an occupation lock included,
/// or no longer on the map has fallen; retaking it restores it). Hand-built scenarios and
/// `blank_game` may leave an empire without any founding record: they do not hand another team a
/// capitals victory before that empire has had a capital.
pub fn capital_stands(state: &GameState, member: PlayerId) -> bool {
    let team = state.team_of(member);
    let standing = state
        .cities
        .values()
        .any(|c| c.original_capital && c.founder == member && state.team_of(c.owner) == team);
    let founded = state.cities.values().any(|c| c.founder == member)
        || state.history.chronicle.iter().any(|entry| {
            matches!(entry, crate::history::Chronicle::Founded { player, .. } if *player == member)
        });
    standing || (state.player(member).alive && !founded)
}

/// Whether `team` still holds an original capital of its own: any member's capital stands.
pub fn holds_own_capital(state: &GameState, team: TeamId) -> bool {
    state
        .team_members(team)
        .into_iter()
        .any(|m| capital_stands(state, m))
}

/// Last team standing; else the only team that still holds an original capital of its own; else a
/// team that has held its VP target for `data::VP_HOLD_TURNS`
/// turn ends (several complete the same turn: highest VP, then population, exact tie = draw);
/// else at the turn limit the highest VP (exact tie = draw), or in a `score_victory` game the highest score (in a `city_vp` game the highest VP, then score) (then VP, then population; exact tie = draw).
fn check_victory(state: &mut GameState, events: &mut Vec<Event>) {
    let all_teams = state.teams();
    let alive: Vec<TeamId> = all_teams
        .iter()
        .copied()
        .filter(|t| {
            state
                .team_members(*t)
                .iter()
                .any(|p| state.player(*p).alive)
        })
        .collect();

    if all_teams.len() > 1 && alive.len() <= 1 {
        match alive.first() {
            Some(t) => {
                let reason = format!("{} is the last team standing", team_label(state, *t));
                finish(state, Some(*t), reason, events);
            }
            None => finish(state, None, "No empire survived".into(), events),
        }
        return;
    }

    if all_teams.len() > 1 {
        let holders: Vec<TeamId> = alive
            .iter()
            .copied()
            .filter(|t| holds_own_capital(state, *t))
            .collect();
        if let [team] = holders[..] {
            let reason = format!(
                "{} holds the last capital: every rival's capital has fallen",
                team_label(state, team)
            );
            finish(state, Some(team), reason, events);
            return;
        }
    }

    let complete = update_vp_holds(state, &alive, events);

    // (team, vp, population), best first; ties end in the lowest team id.
    let mut ranked: Vec<(TeamId, u32, i32)> = alive
        .iter()
        .map(|t| (*t, team_vp(state, *t), team_population(state, *t)))
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)));

    let reached: Vec<(TeamId, u32, i32)> = ranked
        .iter()
        .copied()
        .filter(|(t, _, _)| complete.contains(t))
        .collect();
    if let Some(&(team, vp, pop)) = reached.first() {
        if reached.len() > 1 && reached[1].1 == vp && reached[1].2 == pop {
            let reason = format!(
                "Draw: {} teams completed their VP holds with {vp} VP and {pop} population",
                reached.iter().filter(|r| r.1 == vp && r.2 == pop).count()
            );
            finish(state, None, reason, events);
        } else {
            let (label, target) = (team_label(state, team), team_target(state, team));
            let reason = match state.setup.rule_experiments.vp_hold_turns() {
                1 => format!("{label} reached {vp} of {target} VP"),
                turns => format!("{label} held {vp} of {target} VP for {turns} turns"),
            };
            finish(state, Some(team), reason, events);
        }
        return;
    }

    // With no configured limit the game still ends at `DEFAULT_TURN_LIMIT` (rules 62).
    if state.turn
        >= state
            .setup
            .turn_limit
            .unwrap_or(crate::data::DEFAULT_TURN_LIMIT)
        && let Some(&(team, vp, _)) = ranked.first()
    {
        let rules = state.setup.rule_experiments;
        if rules.city_vp {
            // VP first; the score, then population, only breaks a tie.
            let mut order: Vec<(TeamId, u32, u32, i32)> = ranked
                .iter()
                .map(|&(t, vp, pop)| (t, vp, team_score(state, t), pop))
                .collect();
            order.sort_by(|a, b| (b.1, b.2, b.3).cmp(&(a.1, a.2, a.3)).then(a.0.cmp(&b.0)));
            let (team, vp, score, pop) = order[0];
            let next = order.get(1).copied();
            let label = team_label(state, team);
            match next {
                Some((_, v, s, p)) if (v, s, p) == (vp, score, pop) => {
                    let reason =
                        format!("Draw at the turn limit: tied on {vp} VP and a score of {score}");
                    finish(state, None, reason, events);
                }
                Some((_, v, ..)) if v == vp => {
                    let reason = format!("{label} wins the tie on {vp} VP with a score of {score}");
                    finish(state, Some(team), reason, events);
                }
                _ => {
                    let reason = format!("{label} has the most VP ({vp}) at the turn limit");
                    finish(state, Some(team), reason, events);
                }
            }
            return;
        }
        if rules.score_victory {
            // (team, score, vp, population): the higher score wins, then VP, then population.
            let mut scores: Vec<(TeamId, u32, u32, i32)> = ranked
                .iter()
                .map(|&(t, vp, pop)| (t, team_score(state, t), vp, pop))
                .collect();
            scores.sort_by(|a, b| (b.1, b.2, b.3).cmp(&(a.1, a.2, a.3)).then(a.0.cmp(&b.0)));
            let (team, score, vp, pop) = scores[0];
            if scores
                .get(1)
                .is_some_and(|s| (s.1, s.2, s.3) == (score, vp, pop))
            {
                let reason = format!("Draw at the turn limit: tied on a score of {score}");
                finish(state, None, reason, events);
            } else {
                let reason = format!(
                    "{} has the highest score ({score}) at the turn limit",
                    team_label(state, team)
                );
                finish(state, Some(team), reason, events);
            }
            return;
        }
        if ranked.get(1).is_some_and(|r| r.1 == vp) {
            let reason = format!("Draw at the turn limit: tied on {vp} VP");
            finish(state, None, reason, events);
        } else {
            let reason = format!(
                "{} has the most VP ({vp}) at the turn limit",
                team_label(state, team)
            );
            finish(state, Some(team), reason, events);
        }
    }
}

#[cfg(test)]
mod capitals_victory_tests {
    use super::*;
    use crate::rules::test_support::{city, game, hex, unit};

    fn won_by(s: &mut GameState) -> (Option<TeamId>, String) {
        let mut events = Vec::new();
        check_victory(s, &mut events);
        let reason = events
            .iter()
            .find_map(|e| match e {
                Event::GameWon { reason, .. } | Event::GameDrawn { reason } => Some(reason.clone()),
                _ => None,
            })
            .unwrap_or_default();
        (s.winner.filter(|_| s.finished), reason)
    }

    fn found_in_chronicle(s: &mut GameState, p: u8) {
        s.history
            .chronicle
            .push(crate::history::Chronicle::Founded {
                turn: 1,
                player: PlayerId(p),
                city: "Lost".into(),
            });
    }

    fn capital(s: &mut GameState, owner: u8, col: i32) -> CityId {
        city(s, owner, hex(col, 5), 3)
    }

    #[test]
    fn a_game_with_no_turn_limit_ends_at_the_default_limit() {
        let mut s = game(&[0, 1]);
        capital(&mut s, 0, 2);
        capital(&mut s, 1, 8);
        s.setup.turn_limit = None;
        s.turn = crate::data::DEFAULT_TURN_LIMIT - 1;
        let (_, early) = won_by(&mut s);
        assert!(!s.finished, "{early}");
        s.turn = crate::data::DEFAULT_TURN_LIMIT;
        let (_, reason) = won_by(&mut s);
        assert!(s.finished);
        assert!(reason.contains("turn limit"), "{reason}");
    }

    #[test]
    fn the_last_rival_capital_captured_wins() {
        let mut s = game(&[0, 1]);
        let a = capital(&mut s, 0, 2);
        let b = capital(&mut s, 1, 8);
        assert_eq!(won_by(&mut s).0, None);
        s.cities.get_mut(&b).unwrap().owner = PlayerId(0);
        let (winner, reason) = won_by(&mut s);
        assert_eq!(winner, Some(TeamId(0)));
        assert!(reason.contains("holds the last capital"), "{reason}");
        assert!(s.cities.contains_key(&a));
    }

    #[test]
    fn a_third_team_holding_a_rival_capital_does_not_end_it_while_another_rival_stands() {
        let mut s = game(&[0, 1, 2]);
        capital(&mut s, 0, 2);
        let b = capital(&mut s, 1, 8);
        capital(&mut s, 2, 5);
        s.cities.get_mut(&b).unwrap().owner = PlayerId(2);
        assert_eq!(won_by(&mut s).0, None);
        assert!(!s.finished);
    }

    #[test]
    fn a_razed_capital_counts_as_fallen_and_keeps_its_team_from_winning_this_way() {
        let mut s = game(&[0, 1]);
        let a = capital(&mut s, 0, 2);
        let b = capital(&mut s, 1, 8);
        found_in_chronicle(&mut s, 0);
        found_in_chronicle(&mut s, 1);
        s.cities.remove(&b);
        assert_eq!(won_by(&mut s).0, Some(TeamId(0)));
        let mut s = game(&[0, 1]);
        capital(&mut s, 0, 2);
        capital(&mut s, 1, 8);
        found_in_chronicle(&mut s, 0);
        found_in_chronicle(&mut s, 1);
        s.cities.remove(&a);
        assert!(!holds_own_capital(&s, TeamId(0)));
        assert!(holds_own_capital(&s, TeamId(1)));
    }

    #[test]
    fn a_celtic_capture_of_the_last_rival_capital_keeps_it_and_wins() {
        let mut s = game(&[0, 1]);
        capital(&mut s, 0, 2);
        let b = capital(&mut s, 1, 8);
        found_in_chronicle(&mut s, 1);
        s.player_mut(PlayerId(0)).faction = Faction::Celts;
        let mut events = Vec::new();
        crate::rules::battle::capture_city(&mut s, b, PlayerId(0), &mut events);
        assert_eq!(s.cities.get(&b).map(|c| c.owner), Some(PlayerId(0)));
        assert_eq!(won_by(&mut s).0, Some(TeamId(0)));
    }

    #[test]
    fn retaking_a_fallen_capital_restores_its_team() {
        let mut s = game(&[0, 1, 2]);
        capital(&mut s, 0, 2);
        let b = capital(&mut s, 1, 8);
        capital(&mut s, 2, 5);
        s.cities.get_mut(&b).unwrap().owner = PlayerId(0);
        assert!(!holds_own_capital(&s, TeamId(1)));
        s.cities.get_mut(&b).unwrap().owner = PlayerId(1);
        assert!(holds_own_capital(&s, TeamId(1)));
        assert_eq!(won_by(&mut s).0, None);
    }

    #[test]
    fn a_two_human_team_with_one_capital_lost_still_stands() {
        let mut s = game(&[0, 0, 1]);
        let a1 = capital(&mut s, 0, 2);
        capital(&mut s, 1, 5);
        let c = capital(&mut s, 2, 8);
        s.cities.get_mut(&a1).unwrap().owner = PlayerId(2);
        assert!(holds_own_capital(&s, TeamId(0)));
        assert_eq!(won_by(&mut s).0, None);
        s.cities.get_mut(&c).unwrap().owner = PlayerId(0);
        assert_eq!(won_by(&mut s).0, Some(TeamId(0)));
    }

    #[test]
    fn a_capital_owned_by_a_teammate_still_stands() {
        let mut s = game(&[0, 0, 1]);
        let a1 = capital(&mut s, 0, 2);
        capital(&mut s, 2, 8);
        s.cities.get_mut(&a1).unwrap().owner = PlayerId(1);
        assert!(holds_own_capital(&s, TeamId(0)));
    }

    #[test]
    fn nobody_wins_before_the_capitals_are_founded() {
        let mut s = game(&[0, 1]);
        unit(&mut s, 0, UnitKind::Settler, hex(2, 5));
        unit(&mut s, 1, UnitKind::Settler, hex(8, 5));
        assert_eq!(won_by(&mut s).0, None);
        capital(&mut s, 0, 2);
        assert_eq!(won_by(&mut s).0, None, "the rival has yet to found");
        capital(&mut s, 1, 8);
        assert_eq!(won_by(&mut s).0, None);
    }

    #[test]
    fn nobody_wins_when_no_team_holds_its_own_capital() {
        let mut s = game(&[0, 1]);
        let a = capital(&mut s, 0, 2);
        let b = capital(&mut s, 1, 8);
        s.cities.get_mut(&a).unwrap().owner = PlayerId(1);
        s.cities.get_mut(&b).unwrap().owner = PlayerId(0);
        assert_eq!(won_by(&mut s).0, None);
        assert!(!s.finished);
    }

    #[test]
    fn an_occupation_locked_capital_counts_as_fallen() {
        let mut s = game(&[0, 1]);
        capital(&mut s, 0, 2);
        let b = capital(&mut s, 1, 8);
        let c = s.cities.get_mut(&b).unwrap();
        c.owner = PlayerId(0);
        c.occupied_from = Some(PlayerId(1));
        assert_eq!(won_by(&mut s).0, Some(TeamId(0)));
    }

    #[test]
    fn a_replacement_capital_is_not_an_original_one() {
        let mut s = game(&[0, 1]);
        capital(&mut s, 0, 2);
        let b = capital(&mut s, 1, 8);
        found_in_chronicle(&mut s, 1);
        s.cities.remove(&b);
        let r = capital(&mut s, 1, 9);
        s.cities.get_mut(&r).unwrap().original_capital = false;
        assert!(!holds_own_capital(&s, TeamId(1)));
        assert_eq!(won_by(&mut s).0, Some(TeamId(0)));
    }

    #[test]
    fn a_single_team_game_is_not_decided_by_capitals() {
        let mut s = game(&[0, 0]);
        capital(&mut s, 0, 2);
        assert_eq!(won_by(&mut s).0, None);
    }
}

#[cfg(test)]
mod held_capital_tests {
    use super::*;
    use crate::objectives::CaptureVpSnapshot;
    use crate::rules::test_support::{city, game, hex};

    /// One turn end: `change` happens during the turn, then scoring runs against the
    /// start-of-turn snapshot, as `resolve_turn` does.
    fn turn(s: &mut GameState, change: impl FnOnce(&mut GameState)) -> Vec<Event> {
        let snapshot = CaptureVpSnapshot::new(s);
        change(s);
        let mut events = Vec::new();
        update_with_capture_snapshot(s, &mut events, &snapshot);
        events
    }

    fn holds(events: &[Event], started: bool, team: u8) -> bool {
        events.iter().any(|e| match e {
            Event::VictoryHoldStarted { team: t, .. } => started && *t == TeamId(team),
            Event::VictoryHoldBroken { team: t, .. } => !started && *t == TeamId(team),
            _ => false,
        })
    }

    #[test]
    fn a_held_capital_point_moves_with_the_city_and_breaks_the_hold_the_same_turn() {
        let mut s = game(&[0, 1, 2]);
        s.setup.rule_experiments.vp_target = Some(1);
        city(&mut s, 0, hex(2, 5), 3);
        let rome = city(&mut s, 1, hex(8, 5), 3);
        city(&mut s, 2, hex(14, 5), 3);
        let owner = |s: &mut GameState, p: u8| s.cities.get_mut(&rome).unwrap().owner = PlayerId(p);

        // Player 0 takes it: its point arrives and its hold starts.
        let events = turn(&mut s, |s| owner(s, 0));
        assert!(events.iter().any(|e| matches!(e,
            Event::CapitalTaken { captor: PlayerId(0), capital, .. } if *capital == rome)));
        assert_eq!(vp_total(&s, PlayerId(0)), CAPITAL_VP);
        assert!(holds(&events, true, 0));
        assert_eq!(s.vp_holds.get(&TeamId(0)), Some(&1));

        // Holding it on, the hold counts up and nothing is reported again.
        let events = turn(&mut s, |_| {});
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::CapitalTaken { .. }))
        );
        assert_eq!(s.vp_holds.get(&TeamId(0)), Some(&2));

        // A third empire takes it: the point leaves player 0 the same turn, its hold breaks and
        // the new holder's hold starts.
        let events = turn(&mut s, |s| owner(s, 2));
        let lost = events
            .iter()
            .position(|e| matches!(e, Event::CapitalLost { player: PlayerId(0), capital, .. } if *capital == rome))
            .expect("player 0 loses the point");
        let taken = events
            .iter()
            .position(|e| {
                matches!(
                    e,
                    Event::CapitalTaken {
                        captor: PlayerId(2),
                        ..
                    }
                )
            })
            .expect("player 2 gains it");
        assert!(
            lost < taken,
            "the loss is reported first, like a world wonder"
        );
        assert_eq!(vp_total(&s, PlayerId(0)), 0);
        assert!(holds(&events, false, 0));
        assert!(!s.vp_holds.contains_key(&TeamId(0)));
        assert!(holds(&events, true, 2));

        // The founder takes it back: nobody holds the point.
        let events = turn(&mut s, |s| owner(s, 1));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::CapitalLost {
                player: PlayerId(2),
                ..
            }
        )));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::CapitalTaken { .. }))
        );
        assert!(holds(&events, false, 2));
        assert!((0..3).all(|p| vp_total(&s, PlayerId(p)) == 0));
    }

    #[test]
    fn razing_a_held_capital_loses_its_point() {
        let mut s = game(&[0, 1, 2]);
        city(&mut s, 0, hex(2, 5), 3);
        let rome = city(&mut s, 1, hex(8, 5), 3);
        city(&mut s, 2, hex(14, 5), 3);
        turn(&mut s, |s| {
            s.cities.get_mut(&rome).unwrap().owner = PlayerId(0)
        });
        assert_eq!(
            capitals_held(&s, PlayerId(0)),
            vec![(rome, s.cities[&rome].name.clone())]
        );
        let events = turn(&mut s, |s| {
            s.cities.remove(&rome);
        });
        assert!(events.iter().any(|e| matches!(e,
            Event::CapitalLost { player: PlayerId(0), capital, .. } if *capital == rome)));
        assert!(capitals_held(&s, PlayerId(0)).is_empty());
    }
}

#[cfg(test)]
mod continue_after_victory_tests {
    use super::*;
    use crate::rules::resolve_turn;
    use crate::rules::test_support::{city, game, hex, no_orders};

    fn single_player_game() -> GameState {
        let mut s = game(&[0, 1]);
        s.players[0].is_human = true;
        s.setup.players[0].is_human = true;
        s.players[1].is_human = false;
        s.setup.players[1].is_human = false;
        city(&mut s, 0, hex(2, 5), 3);
        city(&mut s, 1, hex(8, 5), 3);
        s
    }

    #[test]
    fn continue_after_victory_resumes_play_and_suppresses_further_victory() {
        let mut s = single_player_game();
        // Win via turn limit.
        s.setup.turn_limit = Some(5);
        s.turn = 5;
        s.players[0].faction = Faction::Sparta;
        s.setup.players[0].faction = Faction::Sparta;
        s.players[0].faction_goal_done = true;
        let (mut won, events) = resolve_turn(&s, &no_orders());
        assert!(won.finished);
        assert_eq!(won.winner, Some(TeamId(0)));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::GameWon {
                team: TeamId(0),
                ..
            }
        )));
        assert!(won.can_continue_after_victory());

        // Normal finished saves omit continued_after_victory when false.
        let before_json = serde_json::to_string(&won).unwrap();
        assert!(!before_json.contains("continued_after_victory"));

        won.continue_after_victory().unwrap();
        assert!(!won.finished);
        assert!(won.continued_after_victory);
        assert_eq!(won.winner, Some(TeamId(0)));
        assert!(!won.can_continue_after_victory());
        assert!(won.continue_after_victory().is_err());

        // View exposes continued_after_victory and keeps fog-of-war (history hidden).
        let view = crate::view::player_view(&won, PlayerId(0));
        assert!(view.continued_after_victory);
        assert!(!view.finished);
        assert_eq!(view.winner, Some(TeamId(0)));
        assert!(view.history.is_none());

        // Serde round-trip preserves continued_after_victory.
        let saved = serde_json::to_string(&won).unwrap();
        assert!(saved.contains("\"continued_after_victory\":true"));
        let loaded: GameState = serde_json::from_str(&saved).unwrap();
        assert_eq!(loaded, won);

        // Next turns resolve past the turn limit and even with rival eliminated, without re-triggering victory.
        let turn_before = won.turn;
        let (next, next_events) = resolve_turn(&won, &no_orders());
        assert_eq!(next.turn, turn_before + 1);
        assert!(!next.finished);
        assert!(next.continued_after_victory);
        assert_eq!(next.winner, Some(TeamId(0)));
        assert!(!next_events.iter().any(|e| matches!(
            e,
            Event::GameWon { .. }
                | Event::GameDrawn { .. }
                | Event::VictoryHoldStarted { .. }
                | Event::VictoryHoldBroken { .. }
        )));

        // Eliminating the rival during continued play does not panic or re-finish the game.
        let mut solo = next;
        solo.cities.retain(|_, c| c.owner == PlayerId(0));
        solo.players[1].alive = false;
        let (after_elim, elim_events) = resolve_turn(&solo, &no_orders());
        assert_eq!(after_elim.turn, solo.turn + 1);
        assert!(!after_elim.finished);
        assert_eq!(after_elim.winner, Some(TeamId(0)));
        assert!(
            !elim_events
                .iter()
                .any(|e| matches!(e, Event::GameWon { .. } | Event::GameDrawn { .. }))
        );
    }

    #[test]
    fn continue_after_victory_rejects_invalid_states() {
        // Unfinished game.
        let mut s = single_player_game();
        assert!(!s.can_continue_after_victory());
        assert!(s.continue_after_victory().is_err());

        // Rival won.
        s.finished = true;
        s.winner = Some(TeamId(1));
        assert!(!s.can_continue_after_victory());
        assert!(s.continue_after_victory().is_err());

        // Draw.
        s.winner = None;
        assert!(!s.can_continue_after_victory());
        assert!(s.continue_after_victory().is_err());

        // Several human seats: the host may continue a game a living human won, whichever seat.
        s.winner = Some(TeamId(0));
        s.players[1].is_human = true;
        s.setup.players[1].is_human = true;
        assert!(s.can_continue_after_victory());
        s.winner = Some(TeamId(1));
        assert!(s.can_continue_after_victory());
        // ...but not when the winning team's human has fallen.
        s.players[1].alive = false;
        assert!(!s.can_continue_after_victory());
        assert!(s.continue_after_victory().is_err());
        s.players[1].alive = true;
        s.players[1].is_human = false;
        s.setup.players[1].is_human = false;
        assert!(
            !s.can_continue_after_victory(),
            "an AI team's win cannot continue"
        );
        s.winner = Some(TeamId(0));

        // All-AI (zero human seats).
        s.players[0].is_human = false;
        s.players[1].is_human = false;
        assert!(!s.can_continue_after_victory());
        assert!(s.continue_after_victory().is_err());

        // Eliminated human.
        s.players[0].is_human = true;
        s.players[0].alive = false;
        assert!(!s.can_continue_after_victory());
        assert!(s.continue_after_victory().is_err());
    }
}

#[cfg(test)]
mod score_victory_tests {
    use super::*;
    use crate::rules::resolve_turn;
    use crate::rules::test_support::{city, game, hex, no_orders};

    fn at_the_limit() -> GameState {
        let mut s = game(&[0, 1]);
        s.setup.turn_limit = Some(5);
        s.turn = 5;
        s.setup.rule_experiments.score_victory = true;
        s
    }

    #[test]
    fn a_score_counts_cities_buildings_technologies_citizens_and_vp() {
        let mut s = at_the_limit();
        let id = city(&mut s, 0, hex(2, 5), 3);
        s.cities
            .get_mut(&id)
            .unwrap()
            .buildings
            .insert(BuildingKind::Granary);
        s.players[0].techs.clear();
        s.players[0].techs.insert(TechId::BronzeWorking);
        assert_eq!(
            score_parts(&s, PlayerId(0)),
            vec![
                (ScorePart::Cities, 1, 100),
                (ScorePart::Buildings, 1, 50),
                (ScorePart::Technologies, 1, 40),
                (ScorePart::Citizens, 3, 30),
                (ScorePart::Vp, 0, 0),
            ]
        );
        assert_eq!(score_total(&s, PlayerId(0)), 220);
        s.players[0].alive = false;
        assert_eq!(score_total(&s, PlayerId(0)), 0);
    }

    #[test]
    fn the_highest_score_wins_at_the_turn_limit_even_with_fewer_vp() {
        let mut s = at_the_limit();
        city(&mut s, 0, hex(2, 5), 3);
        city(&mut s, 1, hex(8, 5), 3);
        city(&mut s, 1, hex(8, 9), 3);
        // Seat 0 holds 2 VP (its goal) and one city; seat 1 holds no VP and two cities.
        s.players[0].faction = Faction::Sparta;
        s.setup.players[0].faction = Faction::Sparta;
        s.players[0].faction_goal_done = true;
        s.players[1].techs = s.players[0].techs.clone();
        assert!(team_vp(&s, TeamId(0)) > team_vp(&s, TeamId(1)));
        assert!(team_score(&s, TeamId(1)) < team_score(&s, TeamId(0)));
        let (won, _) = resolve_turn(&s, &no_orders());
        assert_eq!((won.finished, won.winner), (true, Some(TeamId(0))));

        // A third city puts seat 1 ahead on score, and score decides, not VP.
        city(&mut s, 1, hex(12, 5), 9);
        city(&mut s, 1, hex(12, 9), 9);
        assert!(team_score(&s, TeamId(1)) > team_score(&s, TeamId(0)));
        let (won, events) = resolve_turn(&s, &no_orders());
        assert_eq!((won.finished, won.winner), (true, Some(TeamId(1))));
        assert!(events.iter().any(
            |e| matches!(e, Event::GameWon { reason, .. } if reason.contains("highest score"))
        ));
    }

    #[test]
    fn a_tied_score_goes_to_the_team_with_more_vp_and_a_standard_game_ignores_score() {
        let mut s = at_the_limit();
        city(&mut s, 0, hex(2, 5), 3);
        city(&mut s, 1, hex(8, 5), 13);
        s.players[1].techs = s.players[0].techs.clone();
        s.players[0].faction = Faction::Sparta;
        s.setup.players[0].faction = Faction::Sparta;
        s.players[0].faction_goal_done = true;
        // 2 VP (200) against ten more citizens (100) and... make them level with two buildings.
        let id = *s
            .cities
            .iter()
            .find(|(_, c)| c.owner == PlayerId(1))
            .unwrap()
            .0;
        let c = s.cities.get_mut(&id).unwrap();
        c.buildings.insert(BuildingKind::Granary);
        c.buildings.insert(BuildingKind::Walls);
        assert_eq!(team_score(&s, TeamId(0)), team_score(&s, TeamId(1)));
        let (won, _) = resolve_turn(&s, &no_orders());
        assert_eq!(won.winner, Some(TeamId(0)));

        // Without the rule the same position is decided on VP alone, and no score is published.
        s.setup.rule_experiments.score_victory = false;
        let (won, events) = resolve_turn(&s, &no_orders());
        assert_eq!(won.winner, Some(TeamId(0)));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::GameWon { reason, .. } if reason.contains("most VP")))
        );
        assert!(
            crate::view::player_view(&s, PlayerId(0))
                .players
                .iter()
                .all(|p| p.score.is_empty())
        );
    }
}

/// Blitz (issue 2401): captured cities score, the target wins at once, score breaks a tie, ruins
/// become cities, and Ages come by the turn.
#[cfg(test)]
mod blitz_tests {
    use super::*;
    use crate::rules::resolve_turn;
    use crate::rules::test_support::{city, game, hex, no_orders, unit};
    use crate::types::UnitKind;

    fn blitz() -> GameState {
        let mut s = game(&[0, 1]);
        s.setup.blitz = true;
        s.setup.turn_limit = Some(crate::blitz::TURN_LIMIT);
        crate::blitz::rules(&mut s.setup.rule_experiments);
        s
    }

    /// Two empires with a capital each, and `n` more cities that seat 1 founded and seat 0 holds.
    fn holding(n: i32) -> GameState {
        let mut s = blitz();
        city(&mut s, 0, hex(2, 2), 3);
        city(&mut s, 1, hex(14, 10), 3);
        for i in 0..n {
            let id = city(&mut s, 1, hex(2 + 4 * i, 6), 2);
            s.cities.get_mut(&id).unwrap().owner = PlayerId(0);
        }
        s
    }

    #[test]
    fn a_city_taken_from_a_rival_is_worth_one_vp_while_held() {
        let mut s = holding(2);
        assert_eq!(team_vp(&s, TeamId(0)), 2);
        assert_eq!(team_vp(&s, TeamId(1)), 0);
        // Its founder taking one back scores nothing for the founder.
        let id = s.cities.values().find(|c| c.founder != c.owner).unwrap().id;
        s.cities.get_mut(&id).unwrap().owner = PlayerId(1);
        assert_eq!(team_vp(&s, TeamId(0)), 1);
        assert_eq!(team_vp(&s, TeamId(1)), 0);
        // A standard game counts original capitals only.
        s.setup.rule_experiments.city_vp = false;
        assert_eq!(team_vp(&s, TeamId(0)), 0);
    }

    #[test]
    fn reaching_the_target_wins_the_same_turn() {
        let s = holding(i32::from(crate::blitz::VP_TARGET));
        let (won, events) = resolve_turn(&s, &no_orders());
        assert_eq!((won.finished, won.winner), (true, Some(TeamId(0))));
        assert!(
            events.iter().any(
                |e| matches!(e, Event::GameWon { reason, .. } if reason.contains("reached 4 of 4 VP"))
            ),
            "{events:?}"
        );
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::VictoryHoldStarted { .. }))
        );
        let (on, _) = resolve_turn(&holding(3), &no_orders());
        assert!(!on.finished);
    }

    #[test]
    fn the_last_turn_goes_to_vp_and_score_only_breaks_a_tie() {
        // Seat 1 has the bigger score; seat 0 has the only VP.
        let mut s = holding(1);
        s.turn = crate::blitz::TURN_LIMIT;
        for x in 0..3 {
            city(&mut s, 1, hex(6 + 4 * x, 14), 9);
        }
        assert!(team_score(&s, TeamId(1)) > team_score(&s, TeamId(0)));
        let (won, _) = resolve_turn(&s, &no_orders());
        assert_eq!(won.winner, Some(TeamId(0)));
        // Level on VP, the score decides.
        s.cities.retain(|_, c| c.founder == c.owner);
        let (won, events) = resolve_turn(&s, &no_orders());
        assert_eq!(won.winner, Some(TeamId(1)));
        assert!(events.iter().any(
            |e| matches!(e, Event::GameWon { reason, .. } if reason.contains("wins the tie on 0 VP"))
        ));
    }

    #[test]
    fn a_ruin_becomes_the_explorers_city_only_under_villages() {
        for villages in [true, false] {
            let mut s = blitz();
            s.setup.rule_experiments.villages = villages;
            city(&mut s, 0, hex(2, 2), 3);
            city(&mut s, 1, hex(14, 10), 3);
            let ruin = hex(8, 6);
            s.map.get_mut(ruin).unwrap().ruin = true;
            let scout = unit(&mut s, 0, UnitKind::Scout, ruin);
            let mut events = Vec::new();
            crate::rules::units::explore_ruin(&mut s, scout, &mut events);
            assert!(!s.map.get(ruin).unwrap().ruin);
            let founded = s.cities.values().any(|c| c.pos == ruin && c.owner.0 == 0);
            assert_eq!(founded, villages);
            assert!(s.units.contains_key(&scout), "the unit is not spent");
            let paid = events
                .iter()
                .any(|e| matches!(e, Event::RuinExplored { .. }));
            assert_eq!(paid, !villages);
        }
    }

    #[test]
    fn a_ruin_too_close_to_a_city_pays_the_usual_reward() {
        let mut s = blitz();
        city(&mut s, 0, hex(2, 2), 3);
        let ruin = hex(3, 2);
        s.map.get_mut(ruin).unwrap().ruin = true;
        let scout = unit(&mut s, 0, UnitKind::Scout, ruin);
        let mut events = Vec::new();
        crate::rules::units::explore_ruin(&mut s, scout, &mut events);
        assert_eq!(s.cities.len(), 1);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::RuinExplored { .. }))
        );
    }

    #[test]
    fn an_age_card_opens_every_ten_turns_whatever_anyone_has_researched() {
        let mut s = holding(0);
        let mut opened = Vec::new();
        while !s.finished {
            let turn = s.turn;
            let (next, events) = resolve_turn(&s, &no_orders());
            for e in &events {
                if let Event::AgeBegan { era, first } = e {
                    opened.push((turn, *era, *first));
                }
            }
            s = next;
        }
        assert_eq!(opened, vec![(10, 2, None), (20, 3, None)]);
    }

    #[test]
    fn a_human_may_play_on_after_losing_a_blitz_game_or_drawing_it() {
        let mut s = holding(0);
        s.finished = true;
        for p in &mut s.players {
            p.is_human = p.id == PlayerId(0);
        }
        for winner in [Some(TeamId(1)), None] {
            let mut done = s.clone();
            done.winner = winner;
            assert!(done.continue_after_victory().is_ok());
            // A standard game still belongs to its victor.
            let mut standard = s.clone();
            standard.setup.blitz = false;
            standard.winner = winner;
            assert!(standard.continue_after_victory().is_err());
        }
    }

    #[test]
    fn blitz_prices_and_growth_are_scaled() {
        use crate::types::{BuildingKind, ProductionItem};
        let (b, standard) = (
            blitz().setup.rule_experiments,
            crate::experiments::RuleExperiments::default(),
        );
        let item = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        let full = standard.base_production_cost(Faction::Rome, item);
        assert_eq!(b.base_production_cost(Faction::Rome, item), full * 40 / 100);
        assert_eq!(b.growth_threshold(3), standard.growth_threshold(3) / 2);
    }
}
