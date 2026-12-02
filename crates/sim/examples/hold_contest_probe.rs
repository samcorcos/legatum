//! hold_contest_probe <tape-dir> [out.jsonl]
//!
//! Measurement only (#453): replays every order tape in a directory (as written by
//! `legatum-sim --tape-out`) and, per game, counts what happened to VP holds and to the cities
//! that sustain them. Run the same seeds on two builds (baseline and candidate), then compare
//! the rows pair by pair. It never runs an AI and never changes a game.
//!
//! A city "sustains" a live hold when the holding team scores held points in it: a rival's
//! original capital it holds, a Great Work on its tiles, or a held faction-goal city (Colonia
//! Victrix, royal tomb, Yam Relay Station, Imperial Diwan, Walls of Constantinople). It
//! "breaks" the hold when those points exceed the team's margin over its target, so losing the
//! city drops the team below it. Read from a holding member's own view each turn a hold runs.
//!
//! Per game: holds started, broken and completed; strikes (battles) by other teams on any city
//! of a holding team, on sustaining cities and on breaking cities; captures or razes of those
//! cities; holds broken on a turn when a breaking city was taken; and the result.
use legatum_core::{
    CityId, Event, GameState, PlayerId, TeamId, VpSource, data, events::Defender, player_view,
    resolve_turn,
};
use legatum_wasm::tape::Tape;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, serde::Serialize)]
struct Row {
    file: String,
    seed: u64,
    turns: u32,
    result: String,
    holds_started: u32,
    holds_broken: u32,
    holds_completed: u32,
    /// Turns (team-turns) a hold was live at the start of the turn.
    hold_turns: u32,
    /// Team-turns where at least one breaking city existed.
    breakable_turns: u32,
    strikes_holder_city: u32,
    strikes_sustaining: u32,
    strikes_breaking: u32,
    taken_holder_city: u32,
    taken_sustaining: u32,
    taken_breaking: u32,
    breaks_after_breaking_city_taken: u32,
}

/// Held points of `team` per city, and the team's margin over its target.
fn sustaining(state: &GameState, team: TeamId) -> Option<(BTreeMap<CityId, i32>, i32)> {
    let member = state.players.iter().find(|p| p.team == team && p.alive)?.id;
    let v = player_view(state, member);
    let standing = v.standings.iter().find(|s| s.team == team)?;
    standing.victory_hold?;
    let margin = standing.vp as i32 - standing.target as i32;
    let mut out = BTreeMap::new();
    for city in v.cities.iter().filter(|c| v.team_of(c.owner) == team) {
        let Some(holder) = v.players.iter().find(|p| p.id == city.owner) else {
            continue;
        };
        let vp: i32 = holder
            .vp_sources
            .iter()
            .filter_map(|(source, vp)| {
                let here = match source {
                    VpSource::CapitalTaken { capital } => *capital == city.id,
                    VpSource::GreatWork { of } => v.tiles.iter().any(|t| {
                        t.owner == Some(city.owner)
                            && t.landmark.is_some_and(|l| {
                                l.city == city.id && l.of == *of && data::is_great_work(l.building)
                            })
                    }),
                    VpSource::FactionGoal { of } => {
                        v.colonias
                            .iter()
                            .chain(&v.royal_tombs)
                            .any(|g| g.city == city.id && g.holder == city.owner && g.of == *of)
                            || v.courier_halls
                                .iter()
                                .any(|g| g.city == city.id && g.holder == city.owner && g.of == *of)
                            || v.imperial_diwans
                                .iter()
                                .any(|g| g.city == city.id && g.holder == city.owner && g.of == *of)
                            || (city.constantinople_walls && *of == city.owner)
                    }
                    _ => false,
                };
                here.then_some(*vp as i32)
            })
            .sum();
        if vp > 0 {
            out.insert(city.id, vp);
        }
    }
    Some((out, margin))
}

/// A live hold's cities: all of the team's, the sustaining ones, the breaking ones.
type HoldCities = (BTreeSet<CityId>, BTreeSet<CityId>, BTreeSet<CityId>);

fn probe(path: &std::path::Path) -> Result<Row, String> {
    let tape = Tape::from_json(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)?;
    let mut state = tape.initial_state();
    let mut row = Row {
        file: path.file_name().unwrap().to_string_lossy().into_owned(),
        seed: tape.setup.seed,
        result: "unfinished".into(),
        ..Default::default()
    };
    let team_of: BTreeMap<PlayerId, TeamId> =
        state.players.iter().map(|p| (p.id, p.team)).collect();
    for turn in &tape.turns {
        let teams: BTreeSet<TeamId> = team_of.values().copied().collect();
        // Live holds at the start of the turn: team -> (holder cities, sustaining, breaking).
        let mut live: BTreeMap<TeamId, HoldCities> = BTreeMap::new();
        for team in teams {
            let Some((held, margin)) = sustaining(&state, team) else {
                continue;
            };
            let all = state
                .cities
                .values()
                .filter(|c| team_of.get(&c.owner) == Some(&team))
                .map(|c| c.id)
                .collect();
            let sus: BTreeSet<_> = held.keys().copied().collect();
            let brk: BTreeSet<_> = held
                .iter()
                .filter(|(_, vp)| **vp > margin)
                .map(|(c, _)| *c)
                .collect();
            row.hold_turns += 1;
            row.breakable_turns += u32::from(!brk.is_empty());
            live.insert(team, (all, sus, brk));
        }
        let (next, events) = resolve_turn(&state, &turn.orders);
        let mut breaking_taken: BTreeSet<TeamId> = BTreeSet::new();
        for e in &events {
            match e {
                Event::Battle {
                    attacker_owner,
                    defender: Defender::City { city, owner },
                    ..
                } => {
                    let Some(team) = team_of.get(owner) else {
                        continue;
                    };
                    if team_of.get(attacker_owner) == Some(team) {
                        continue;
                    }
                    if let Some((all, sus, brk)) = live.get(team) {
                        row.strikes_holder_city += u32::from(all.contains(city));
                        row.strikes_sustaining += u32::from(sus.contains(city));
                        row.strikes_breaking += u32::from(brk.contains(city));
                    }
                }
                Event::CityCaptured { city, from, .. } | Event::CityRazed { city, from, .. } => {
                    let Some(team) = team_of.get(from) else {
                        continue;
                    };
                    if let Some((all, sus, brk)) = live.get(team) {
                        row.taken_holder_city += u32::from(all.contains(city));
                        row.taken_sustaining += u32::from(sus.contains(city));
                        if brk.contains(city) {
                            row.taken_breaking += 1;
                            breaking_taken.insert(*team);
                        }
                    }
                }
                Event::VictoryHoldStarted { .. } => row.holds_started += 1,
                Event::VictoryHoldBroken { team, .. } => {
                    row.holds_broken += 1;
                    row.breaks_after_breaking_city_taken +=
                        u32::from(breaking_taken.contains(team));
                }
                Event::GameWon { team, reason } => {
                    row.result = format!("won team {} ({reason})", team.0);
                }
                Event::GameDrawn { reason } => row.result = format!("drawn ({reason})"),
                _ => {}
            }
        }
        state = next;
        row.turns = state.turn;
    }
    // A win by holding the target ("... held N of N VP for N turns") completes a hold.
    if row.result.starts_with("won") && row.result.contains(" VP for ") {
        row.holds_completed = 1;
    }
    Ok(row)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::Path::new(args.get(1).ok_or("usage: hold_contest_probe <tape-dir>")?);
    let mut files: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    let mut out = String::new();
    for f in files {
        let row = probe(&f)?;
        out.push_str(&serde_json::to_string(&row)?);
        out.push('\n');
    }
    match args.get(2) {
        Some(p) => std::fs::write(p, out)?,
        None => print!("{out}"),
    }
    Ok(())
}
