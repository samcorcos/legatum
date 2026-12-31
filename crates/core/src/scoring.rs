//! Victory points: missions (`crate::missions`) and held rival capitals.
//! Metric and VP math live here; `update` (run at the end of each turn) applies changes.

use crate::economy;
use crate::events::Event;
use crate::state::GameState;
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet};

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
    let wonders = economy::map_wonders(state);
    economy_value_with_wonders(state, p, &wonders)
}

/// [`economy_value`] reusing a pre-collected `economy::map_wonders(state)` list.
pub(crate) fn economy_value_with_wonders(
    state: &GameState,
    p: PlayerId,
    wonders: &[(usize, crate::wonders::Wonder)],
) -> i32 {
    let denials = economy::denial_sources(state, p);
    state
        .cities_of(p)
        .map(|c| {
            let y = economy::city_totals_with_wonders_and_denials(state, c, wonders, &denials);
            y.gold.saturating_add(y.production)
        })
        .fold(0_i32, i32::saturating_add)
}

/// An empire's public technological progress: furthest era entered (times 1000), ties broken by
/// technologies known.
pub fn advancement(state: &GameState, p: PlayerId) -> i32 {
    i32::from(crate::eras::age_of(state, p)) * 1000
        + crate::eras::known_count(state.setup.rule_experiments, &state.player(p).techs) as i32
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

/// Visit each victory point source held by `p` without intermediate allocations.
fn each_vp(state: &GameState, p: PlayerId, mut add: impl FnMut(VpSource, u32)) {
    crate::missions::each_vp(state, p, &mut add);
    let team = state.team_of(p);
    for c in state.cities.values() {
        if c.owner == p
            && c.original_capital
            && state.team_of(c.founder) != team
            && !crate::limited_wars::is_occupied(state, c)
        {
            add(VpSource::CapitalTaken { capital: c.id }, CAPITAL_VP);
        }
    }
}

/// A player's victory points, by source.
pub fn vp(state: &GameState, p: PlayerId) -> Vec<(VpSource, u32)> {
    let mut out = Vec::new();
    each_vp(state, p, |source, pts| out.push((source, pts)));
    out
}

/// VP for each rival original capital held (Sam, 2026-11-22, via the Fable review): kept only while
/// held, not for good.
pub const CAPITAL_VP: u32 = 1;

/// The rival original capitals `p` holds now, by city id, with their names. Each is worth
/// `CAPITAL_VP` while `p` holds it: an original capital founded by an empire of another team.
/// Retaken by anyone or razed, the point is gone the same turn.
pub fn capitals_held(state: &GameState, p: PlayerId) -> Vec<(CityId, String)> {
    let team = state.team_of(p);
    state
        .cities
        .values()
        .filter(|c| {
            c.owner == p
                && c.original_capital
                && state.team_of(c.founder) != team
                && !crate::limited_wars::is_occupied(state, c)
        })
        .map(|c| (c.id, c.name.clone()))
        .collect()
}

/// Who holds each rival original capital that scores now: city id to (holder, city name).
/// Barbarians never score.
fn capital_holders(state: &GameState) -> CapitalHolders {
    state
        .cities
        .values()
        .filter(|c| {
            c.original_capital
                && !c.owner.is_barbarian()
                && state.team_of(c.founder) != state.team_of(c.owner)
                && !crate::limited_wars::is_occupied(state, c)
        })
        .map(|c| (c.id, (c.owner, c.name.clone())))
        .collect()
}

/// Report every capital point that changed hands since `before` (the start of the turn):
/// the old holder's loss, then the new
/// holder's gain.
fn check_capitals(state: &GameState, before: &CapitalHolders, events: &mut Vec<Event>) {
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

pub fn vp_total(state: &GameState, p: PlayerId) -> u32 {
    let mut total = 0u32;
    each_vp(state, p, |_, pts| total += pts);
    total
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

/// Who holds each scoring rival original capital, by city: the holder and the city's name.
type CapitalHolders = BTreeMap<CityId, (PlayerId, String)>;

/// Who holds what changes hands in a War, at one moment.
#[derive(Default)]
pub(crate) struct Holders {
    capitals: CapitalHolders,
    wonders: BTreeMap<(PlayerId, BuildingKind), PlayerId>,
}

impl Holders {
    pub(crate) fn of(state: &GameState) -> Self {
        Self {
            capitals: capital_holders(state),
            wonders: crate::landmarks::world_wonders(state),
        }
    }
}

/// End-of-turn scoring: open Ages, finish great deeds, count missions, check victory.
/// Runs after every other phase and before the turn counter advances. `before` is who held what
/// at the start of the turn, so a change of hands is reported.
pub(crate) fn update(state: &mut GameState, events: &mut Vec<Event>, before: &Holders) {
    if state.finished {
        return;
    }
    record_fights(state, events);
    crate::eras::open_ages(state, events);
    for id in state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| p.id)
        .collect::<Vec<_>>()
    {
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
    }
    crate::missions::update(state, events);
    check_wonders(state, &before.wonders, events);
    check_capitals(state, &before.capitals, events);
    if !state.continued_after_victory {
        check_victory(state, events);
    }
}

/// `update` for a state built by hand: scores it as it stands, with no report.
pub fn refresh(state: &mut GameState) {
    let before = Holders::of(state);
    update(state, &mut Vec::new(), &before);
}

/// Report every world wonder its builder raised, lost or took back since `before` (the start of
/// the turn).
fn check_wonders(
    state: &GameState,
    before: &BTreeMap<(PlayerId, BuildingKind), PlayerId>,
    events: &mut Vec<Event>,
) {
    let now = crate::landmarks::world_wonders(state);
    for key in before.keys().chain(now.keys()).collect::<BTreeSet<_>>() {
        let (of, building) = *key;
        let own = |held: &BTreeMap<_, _>| held.get(key) == Some(&of);
        match (own(before), own(&now)) {
            (true, false) => events.push(Event::GreatWorkLost {
                player: of,
                of,
                building,
            }),
            (false, true) => events.push(Event::GreatWorkCompleted {
                player: of,
                of,
                building,
                again: before.contains_key(key),
            }),
            _ => {}
        }
    }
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

fn team_population(state: &GameState, team: TeamId) -> i32 {
    state
        .cities
        .values()
        .filter(|c| state.team_of(c.owner) == team && !crate::limited_wars::is_occupied(state, c))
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

/// Whether `team` has fought a rival, which every way to win asks for (Victory principle 7). One
/// member's fight counts for the team.
pub fn has_fought(state: &GameState, team: TeamId) -> bool {
    state.fought.contains(&team)
}

/// Record the teams that fought a rival this turn: both sides of every battle between two teams in
/// which either took damage, so a city that only holds out has fought too. Battles with barbarians
/// don't count, nor does a city changing hands without one, nor a shot that found only a city's last
/// population: it did no damage (`rules::bombard`).
fn record_fights(state: &mut GameState, events: &[Event]) {
    for event in events {
        let (a, b) = match event {
            Event::Battle {
                attacker_owner,
                defender:
                    crate::events::Defender::Unit { owner, .. }
                    | crate::events::Defender::City { owner, .. },
                damage_to_attacker,
                damage_to_defender,
                ..
            } if *damage_to_attacker > 0 || *damage_to_defender > 0 => (*attacker_owner, *owner),
            Event::CityBombarded {
                by,
                owner,
                population_lost: 1..,
                ..
            } => (*by, *owner),
            _ => continue,
        };
        if a.is_barbarian() || b.is_barbarian() {
            continue;
        }
        let (a, b) = (state.team_of(a), state.team_of(b));
        if a != b {
            state.fought.extend([a, b]);
        }
    }
}

/// Advance every team's VP hold at the end of a turn: a team at its target starts a hold (count
/// 1, event: the turn it reaches the target is the first turn held) and gains one per later turn
/// end; a team below it, or eliminated, loses its hold
/// (event if it had one). A team that has not fought a rival cannot start one (`has_fought`). Returns the teams whose hold is complete.
fn update_vp_holds(
    state: &mut GameState,
    alive: &[TeamId],
    events: &mut Vec<Event>,
) -> Vec<TeamId> {
    let needed = crate::data::VP_HOLD_TURNS;
    let mut complete = Vec::new();
    for team in state.teams() {
        let vp = team_vp(state, team);
        let target = team_target(state, team);
        let at_target = alive.contains(&team) && vp >= target && has_fought(state, team);
        match (state.vp_holds.get(&team).copied(), at_target) {
            (None, true) => {
                state.vp_holds.insert(team, 1);
                events.push(Event::VictoryHoldStarted {
                    team,
                    vp,
                    target,
                    turns_needed: needed,
                });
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
/// member of the same team owns it by law (one an army only occupies still stands; one a Peace gave
/// to another team, or no longer on the map, has fallen; retaking it restores it). Hand-built scenarios and
/// `blank_game` may leave an empire without any founding record: they do not hand another team a
/// capitals victory before that empire has had a capital.
pub fn capital_stands(state: &GameState, member: PlayerId) -> bool {
    let team = state.team_of(member);
    let standing = state.cities.values().any(|c| {
        c.original_capital
            && c.founder == member
            && state.team_of(crate::limited_wars::legal_owner(state, c)) == team
    });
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
/// else at the turn limit the highest VP (exact tie = draw). A team that has not fought a rival
/// (`has_fought`) wins none of these ways: as the last team standing it draws, and at the turn limit
/// it is left out, a draw if nobody is left.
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

    // A game set up with one team plays on while that team lives.
    if !all_teams.is_empty() && alive.len() <= usize::from(all_teams.len() > 1) {
        match alive.first() {
            Some(t) if !has_fought(state, *t) => {
                let reason = "the last team standing never fought a rival".into();
                finish(state, None, reason, events);
            }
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
        // Every holder counts, so a team that has not fought never clears the way for another.
        if let [team] = holders[..]
            && has_fought(state, team)
        {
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
            let reason = format!(
                "{} held {vp} of {} VP for {} turns",
                team_label(state, team),
                team_target(state, team),
                crate::data::VP_HOLD_TURNS
            );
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
        && !ranked.is_empty()
    {
        let unfought = ranked.iter().find(|r| !has_fought(state, r.0)).map(|r| r.1);
        ranked.retain(|r| has_fought(state, r.0));
        let Some(&(team, vp, _)) = ranked.first() else {
            let reason = "no surviving team had fought a rival by the turn limit".into();
            finish(state, None, reason, events);
            return;
        };
        let among = if unfought.is_some_and(|most| most >= vp) {
            " among teams that fought a rival"
        } else {
            ""
        };
        if ranked.get(1).is_some_and(|r| r.1 == vp) {
            let reason = format!("Draw at the turn limit: tied on {vp} VP{among}");
            finish(state, None, reason, events);
        } else {
            let reason = format!(
                "{} has the most VP ({vp}) at the turn limit{among}",
                team_label(state, team)
            );
            finish(state, Some(team), reason, events);
        }
    }
}

#[cfg(test)]
#[path = "fought_tests.rs"]
mod fought_tests;

#[cfg(test)]
mod capitals_victory_tests {
    use super::*;
    use crate::rules::test_support::{city, game, hex, unit};

    fn won_by(s: &mut GameState) -> (Option<TeamId>, String) {
        let mut events = Vec::new();
        s.fought = s.teams().into_iter().collect();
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
        crate::rules::battle::capture_city(&mut s, b, PlayerId(0), &mut Vec::new());
        assert_eq!(s.cities.get(&b).map(|c| c.owner), Some(PlayerId(0)));
        assert_eq!(won_by(&mut s).0, None, "only occupied so far");
        s.cities.get_mut(&b).unwrap().occupied_from = None;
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
    fn an_occupied_capital_still_stands() {
        let mut s = game(&[0, 1]);
        capital(&mut s, 0, 2);
        let b = capital(&mut s, 1, 8);
        let c = s.cities.get_mut(&b).unwrap();
        c.owner = PlayerId(0);
        c.occupied_from = Some(PlayerId(1));
        assert_eq!(won_by(&mut s).0, None);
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
    use crate::rules::test_support::{city, game, hex};

    /// One turn end: `change` happens during the turn, then scoring runs against the
    /// start-of-turn snapshot, as `resolve_turn` does.
    fn turn(s: &mut GameState, change: impl FnOnce(&mut GameState)) -> Vec<Event> {
        let before = Holders::of(s);
        change(s);
        let mut events = Vec::new();
        update(s, &mut events, &before);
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
        s.fought = s.teams().into_iter().collect();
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
        s.fought = s.teams().into_iter().collect();
        s
    }

    #[test]
    fn continue_after_victory_resumes_play_and_suppresses_further_victory() {
        let mut s = single_player_game();
        // Win via turn limit.
        s.setup.turn_limit = Some(5);
        s.turn = 5;
        crate::missions::fixture::score(&mut s, PlayerId(0), 2);
        let (mut won, events) = resolve_turn(&s, &no_orders());
        assert!(won.finished);
        assert_eq!(won.winner, Some(TeamId(0)));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::GameWon {
                team: TeamId(0),
                reason,
            } if reason.contains("most VP")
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

        // View exposes continued_after_victory; its record is the one of a game in play.
        let view = crate::view::player_view(&won, PlayerId(0));
        assert!(view.continued_after_victory);
        assert!(!view.finished);
        assert_eq!(view.winner, Some(TeamId(0)));
        assert!(view.history.unwrap().owner_deltas.is_empty());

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
    fn ending_a_game_early_leaves_no_winner_and_is_no_draw() {
        let (mut s, _) = resolve_turn(&single_player_game(), &no_orders());
        assert!(!s.ended_early());
        s.end_early().unwrap();
        assert!(s.finished && s.ended_early() && s.winner.is_none());
        assert!(s.end_early().is_err(), "it is already over");
        assert!(!s.can_continue_after_victory());
        let view = crate::view::player_view(&s, PlayerId(0));
        assert!(view.finished && view.ended_early);
        assert_eq!(view.history.as_ref(), Some(&s.history));
        let loaded: GameState = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(loaded.ended_early());

        // A draw by the rules is not an early end.
        let mut drawn = single_player_game();
        drawn.setup.turn_limit = Some(drawn.turn);
        drawn.cities.clear();
        city(&mut drawn, 0, hex(2, 5), 3);
        city(&mut drawn, 1, hex(8, 5), 3);
        let (drawn, _) = resolve_turn(&drawn, &no_orders());
        assert!(drawn.finished && !drawn.ended_early());

        // Ending a game played on past its victory keeps its winner.
        let mut won = s.clone();
        won.winner = Some(TeamId(0));
        won.continue_after_victory().unwrap();
        assert!(!won.ended_early());
        won.end_early().unwrap();
        assert!(won.ended_early());
        assert_eq!(won.winner, Some(TeamId(0)));
        assert!(!won.can_continue_after_victory());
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
