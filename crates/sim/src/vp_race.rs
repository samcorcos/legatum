//! Read-only observations of the VP race (VP v2): who leads at fixed turns and how often the lead
//! changes. Never participates in orders, RNG, saves or hashes.

use legatum_core::{GameState, scoring};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Turns at which the VP leaders are recorded.
pub const SNAPSHOT_TURNS: [u32; 7] = [25, 50, 75, 100, 125, 150, 200];

/// Power spread across the living empires at a snapshot turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerSnap {
    pub first: i32,
    pub median: i32,
    pub last: i32,
    pub alive: u32,
    /// The top-Power empire's lead over the average, in percent.
    pub top_lead_percent: i32,
    /// The mean Power of the living empires and the top-Power empire's lead over it, in percent.
    #[serde(default)]
    pub mean: i32,
}

/// A turn sample of the whole race, every `SAMPLE_EVERY` turns.
const SAMPLE_EVERY: u32 = 5;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VpRaceTelemetry {
    /// Leading team(s) by VP at each snapshot turn (ties list every leader).
    pub leaders: BTreeMap<u32, Vec<u8>>,
    /// The turn each Age began (Ages 2 and later).
    #[serde(default)]
    pub ages: BTreeMap<u8, u32>,
    /// Times the strict VP leader changed to a different team (a tie in between is ignored).
    pub lead_changes: u32,
    /// Turn of the last such change (0 when the lead never changed).
    pub last_lead_change: u32,
    /// Samples taken every few turns after turn 20, while at least two teams are alive.
    pub samples: u32,
    /// Samples with a strict leader.
    pub leader_samples: u32,
    /// Power spread at the snapshot turns.
    #[serde(default)]
    pub power: BTreeMap<u32, PowerSnap>,
    /// Seats that were alive at the end.
    #[serde(default)]
    pub alive_at_end: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observer {
    data: VpRaceTelemetry,
    last_strict_leader: Option<u8>,
}

fn leaders(state: &GameState) -> Vec<u8> {
    let alive: Vec<_> = state
        .teams()
        .into_iter()
        .filter(|t| {
            state
                .team_members(*t)
                .iter()
                .any(|p| state.player(*p).alive)
        })
        .map(|t| (t.0, scoring::team_vp(state, t)))
        .collect();
    let best = alive.iter().map(|(_, v)| *v).max().unwrap_or(0);
    alive
        .into_iter()
        .filter(|(_, v)| *v == best)
        .map(|(t, _)| t)
        .collect()
}

impl Observer {
    pub fn observe_resolved_turn(&mut self, resolved_turn: u32, state: &GameState) {
        let d = &mut self.data;
        for age in 2..=state.world_age {
            d.ages.entry(age).or_insert(resolved_turn);
        }
        let lead = leaders(state);
        if SNAPSHOT_TURNS.contains(&resolved_turn) {
            d.leaders.insert(resolved_turn, lead.clone());
        }
        let strict = (lead.len() == 1).then(|| lead[0]);
        if let Some(team) = strict {
            if let Some(prev) = self.last_strict_leader
                && prev != team
                && resolved_turn > 10
            {
                d.lead_changes += 1;
                d.last_lead_change = resolved_turn;
            }
            self.last_strict_leader = Some(team);
        }
        let top_power = state
            .players
            .iter()
            .filter(|p| p.alive)
            .max_by_key(|p| (scoring::power(state, p.id), std::cmp::Reverse(p.id.0)))
            .map(|p| p.id);
        if SNAPSHOT_TURNS.contains(&resolved_turn)
            && let Some(top) = top_power
        {
            let mut powers: Vec<i32> = state
                .players
                .iter()
                .filter(|p| p.alive)
                .map(|p| scoring::power(state, p.id))
                .collect();
            powers.sort_unstable();
            d.power.insert(
                resolved_turn,
                PowerSnap {
                    first: powers[powers.len() - 1],
                    median: scoring::median_power(state),
                    mean: scoring::mean_power(state),
                    last: powers[0],
                    alive: powers.len() as u32,
                    top_lead_percent: scoring::lead_percent(state, top),
                },
            );
        }
        if resolved_turn > 20 && resolved_turn.is_multiple_of(SAMPLE_EVERY) {
            d.samples += 1;
            if strict.is_some() {
                d.leader_samples += 1;
            }
        }
    }

    pub fn finish(mut self, state: &GameState) -> VpRaceTelemetry {
        for p in &state.players {
            if p.alive {
                self.data.alive_at_end.push(p.id.0);
            }
        }
        self.data
    }
}
