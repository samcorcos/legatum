//! Read-only observations of the VP race (VP v2): who leads at fixed turns, how often the lead
//! changes, and which eras each empire entered and scored. Never participates in orders, RNG, saves or hashes.

use legatum_core::{Event, GameState, scoring};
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
    /// The top-Power empire's decadence percent, zero when decadence is off.
    #[serde(default)]
    pub top_decadence_percent: i32,
    /// The mean Power of the living empires and the top-Power empire's lead over it, in percent.
    #[serde(default)]
    pub mean: i32,
}

/// Turns at which `EarlyBite` records the opening and decadence's 50-turn Power window.
pub const EARLY_TURNS: [u32; 6] = [10, 20, 30, 40, 50, 60];

/// What lead penalties cost the living empires at one early turn (read-only).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EarlyBite {
    pub alive: u32,
    /// Empires paying decadence, the sum and the largest of their rates.
    pub decadence_empires: u32,
    pub decadence_sum: i64,
    pub decadence_max: i32,
}

/// A turn sample of the whole race, every `SAMPLE_EVERY` turns.
const SAMPLE_EVERY: u32 = 5;

/// What one empire did with each era.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EraOutcome {
    pub entered: u32,
    /// Turn it scored the era's objective, if it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scored: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<u8>,
}

/// Turns after a card is paid over which the payer's losses are counted (`CardScore`).
pub const EXPOSURE_TURNS: u32 = 20;

/// The card of an Age that began.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgeCard {
    /// The card's name ("Tribute").
    pub kind: String,
    /// "Pay" or "Fight".
    pub family: String,
    pub vp: u32,
    /// The turn the Age began.
    pub revealed: u32,
}

/// One Age card scored by one empire, and its exposure afterwards: whether it lost a city (to
/// a capture or a sack) or was eliminated within `EXPOSURE_TURNS` turns of paying, against the
/// same count for the rivals that had not scored the card by the end of that window.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardScore {
    pub seat: u8,
    pub era: u8,
    pub kind: String,
    pub vp: u32,
    /// A paid card (false: a capture card, which scores by itself).
    pub paid: bool,
    /// The turn the price was given up: the turn of the score, or for a Treatise the turn it
    /// was begun. The exposure window starts here.
    pub began: u32,
    /// The turn it scored.
    pub turn: u32,
    /// Turns from the Age's reveal to `began`.
    pub wait: u32,
    /// The newest Age when the price was given up: the card cost that Age's price.
    pub paid_in: u8,
    /// Turns of the window the game lasted (`EXPOSURE_TURNS` unless the game ended first).
    pub window: u32,
    pub lost_city: bool,
    pub eliminated: bool,
    /// Rivals alive at `began` that had not scored this card by the end of the window, and how
    /// many of them lost a city or were eliminated in it.
    pub others: u32,
    pub others_lost_city: u32,
    pub others_eliminated: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VpRaceTelemetry {
    /// Gold income when each empire entered an era.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entry_gold_income: BTreeMap<u8, BTreeMap<u8, i32>>,
    /// Leading team(s) by VP at each snapshot turn (ties list every leader).
    pub leaders: BTreeMap<u32, Vec<u8>>,
    /// Times the strict VP leader changed to a different team (a tie in between is ignored).
    pub lead_changes: u32,
    /// Turn of the last such change (0 when the lead never changed).
    pub last_lead_change: u32,
    /// Samples taken every few turns after turn 20, while at least two teams are alive.
    pub samples: u32,
    /// Samples with a strict leader.
    pub leader_samples: u32,
    /// Era outcomes per seat, final.
    #[serde(default)]
    pub eras: BTreeMap<u8, BTreeMap<u8, EraOutcome>>,
    /// The card of every Age that began, by era.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cards: BTreeMap<u8, AgeCard>,
    /// Every Age card an empire scored, in turn order, with what happened to the empire and to
    /// its rivals over the next `EXPOSURE_TURNS` turns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_scores: Vec<CardScore>,
    /// Treatises begun and still not paid when the game ended, as (seat, era, turn begun).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub treatises_open: Vec<(u8, u8, u32)>,
    /// Decadence at the early turns (`EARLY_TURNS`), summed over empires.
    #[serde(default)]
    pub early: BTreeMap<u32, EarlyBite>,
    /// Overreach v2: Power spread at the snapshot turns.
    #[serde(default)]
    pub power: BTreeMap<u32, PowerSnap>,
    #[serde(default)]
    pub top_samples: u32,
    /// Overreach v3, over the samples: empire-turns above the average that paid decadence and the
    /// sum of their rates, the top-Power empire's rates, and each faction's rates summed over all
    /// its living empire-turns (with the turn count), to show whether the burden is even.
    #[serde(default)]
    pub decadence_empire_turns: u32,
    #[serde(default)]
    pub decadence_percent_sum: i64,
    #[serde(default)]
    pub top_decadence_percent_sum: i64,
    #[serde(default)]
    pub decadence_by_faction: BTreeMap<String, (i64, u32)>,
    /// Decadence, proportional to the lead: the highest rate any empire paid on any turn of the
    /// game, and the sum over samples of the second-highest rate (the runner-up's, to compare with
    /// `top_decadence_percent_sum`).
    #[serde(default)]
    pub decadence_max_seen: i32,
    #[serde(default)]
    pub second_decadence_percent_sum: i64,
    /// Seats that were alive at the end.
    #[serde(default)]
    pub alive_at_end: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Observer {
    data: VpRaceTelemetry,
    last_strict_leader: Option<u8>,
    /// The newest Age after each resolved turn's events (Ages begin at turn end).
    newest_era: u8,
    /// (turn, seat) of every city lost to a capture or a sack.
    city_losses: Vec<(u32, u8)>,
    /// The turn each seat was eliminated.
    eliminated: BTreeMap<u8, u32>,
    /// Treatises begun and not yet scored: (seat, era) to (turn begun, newest Age then).
    treatises: BTreeMap<(u8, u8), (u32, u8)>,
    /// Scores so far: (seat, era, vp, turn given up, turn scored, newest Age when given up).
    scores: Vec<(u8, u8, u32, u32, u32, u8)>,
    last_turn: u32,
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
    /// The events of a resolved turn; call it before `observe_resolved_turn` for that turn.
    pub fn observe_events(&mut self, resolved_turn: u32, events: &[Event]) {
        // An Age begins at turn end, after every payment of the turn: the price paid this turn
        // was the price of the newest Age before these events.
        let newest = self.newest_era.max(1);
        for event in events {
            match event {
                Event::CityCaptured { from, .. }
                | Event::CityRazed {
                    from,
                    ordered: false,
                    ..
                } if !from.is_barbarian() => self.city_losses.push((resolved_turn, from.0)),
                Event::PlayerEliminated { player, .. } => {
                    self.eliminated.entry(player.0).or_insert(resolved_turn);
                }
                Event::TreatiseBegun { player, era, .. }
                | Event::TributeBegun { player, era, .. } => {
                    self.treatises
                        .insert((player.0, *era), (resolved_turn, newest));
                }
                Event::EraObjectiveScored {
                    player, era, vp, ..
                } => {
                    let (began, paid_in) = self
                        .treatises
                        .remove(&(player.0, *era))
                        .unwrap_or((resolved_turn, newest));
                    self.scores.push((
                        player.0,
                        *era,
                        u32::from(*vp),
                        began,
                        resolved_turn,
                        paid_in,
                    ));
                }
                Event::AgeBegan { era, .. } => self.newest_era = self.newest_era.max(*era),
                _ => {}
            }
        }
    }

    /// Each score with its exposure window, once the game is over.
    fn card_scores(&self) -> Vec<CardScore> {
        let seats: Vec<u8> = self.data.eras.keys().copied().collect();
        let in_window = |turn: u32, began: u32| turn > began && turn <= began + EXPOSURE_TURNS;
        let lost = |seat: u8, began: u32| {
            self.city_losses
                .iter()
                .any(|(t, s)| *s == seat && in_window(*t, began))
        };
        let fell = |seat: u8, began: u32| {
            self.eliminated
                .get(&seat)
                .is_some_and(|t| in_window(*t, began))
        };
        self.scores
            .iter()
            .map(|&(seat, era, vp, began, turn, paid_in)| {
                let card = self.data.cards.get(&era).cloned().unwrap_or_default();
                let others: Vec<u8> = seats
                    .iter()
                    .copied()
                    .filter(|s| *s != seat)
                    .filter(|s| self.eliminated.get(s).is_none_or(|t| *t > began))
                    .filter(|s| {
                        !self.scores.iter().any(|&(other, e, _, b, ..)| {
                            other == *s && e == era && b <= began + EXPOSURE_TURNS
                        })
                    })
                    .collect();
                CardScore {
                    seat,
                    era,
                    paid: card.family == "Pay",
                    kind: card.kind,
                    vp,
                    began,
                    turn,
                    wait: began.saturating_sub(card.revealed),
                    paid_in,
                    window: self.last_turn.saturating_sub(began).min(EXPOSURE_TURNS),
                    lost_city: lost(seat, began),
                    eliminated: fell(seat, began),
                    others: others.len() as u32,
                    others_lost_city: others.iter().filter(|s| lost(**s, began)).count() as u32,
                    others_eliminated: others.iter().filter(|s| fell(**s, began)).count() as u32,
                }
            })
            .collect()
    }

    pub fn observe_resolved_turn(&mut self, resolved_turn: u32, state: &GameState) {
        self.last_turn = resolved_turn;
        self.newest_era = legatum_core::objectives::revealed_era(state);
        let d = &mut self.data;
        for era in 2..=legatum_core::objectives::revealed_era(state) {
            if let Some(card) = legatum_core::objectives::card_of(&state.setup, era) {
                d.cards.entry(era).or_insert_with(|| AgeCard {
                    kind: card.name().to_string(),
                    family: card.family().name().to_string(),
                    vp: legatum_core::objectives::card_vp(era),
                    revealed: resolved_turn,
                });
            }
        }
        let lead = leaders(state);
        if SNAPSHOT_TURNS.contains(&resolved_turn) {
            d.leaders.insert(resolved_turn, lead.clone());
        }
        if EARLY_TURNS.contains(&resolved_turn) {
            let mut e = EarlyBite::default();
            for p in state.players.iter().filter(|p| p.alive) {
                e.alive += 1;
                let dec = scoring::decadence_percent(state, p.id);
                if dec > 0 {
                    e.decadence_empires += 1;
                    e.decadence_sum += i64::from(dec);
                    e.decadence_max = e.decadence_max.max(dec);
                }
            }
            d.early.insert(resolved_turn, e);
        }
        for p in state.players.iter().filter(|p| p.alive) {
            d.decadence_max_seen = d
                .decadence_max_seen
                .max(scoring::decadence_percent(state, p.id));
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
                    top_decadence_percent: scoring::decadence_percent(state, top),
                },
            );
        }
        for p in state.players.iter().filter(|p| p.alive) {
            for era in 2..=legatum_core::objectives::era_of(state, p.id)
                .max(legatum_core::objectives::revealed_era(state))
            {
                if state
                    .player(p.id)
                    .eras
                    .get(&era)
                    .is_some_and(|r| r.entered == resolved_turn)
                {
                    d.entry_gold_income.entry(p.id.0).or_default().insert(
                        era,
                        legatum_core::economy::player_income(state, p.id).gold.total,
                    );
                }
            }
        }
        if resolved_turn > 20 && resolved_turn.is_multiple_of(SAMPLE_EVERY) {
            d.samples += 1;
            for p in state.players.iter().filter(|p| p.alive) {
                let decadence = scoring::decadence_percent(state, p.id);
                if decadence > 0 {
                    d.decadence_empire_turns += 1;
                    d.decadence_percent_sum += i64::from(decadence);
                }
                let by_faction = d
                    .decadence_by_faction
                    .entry(format!("{:?}", p.faction))
                    .or_default();
                by_faction.0 += i64::from(decadence);
                by_faction.1 += 1;
            }
            if let Some(top) = top_power {
                d.top_samples += 1;
                d.top_decadence_percent_sum += i64::from(scoring::decadence_percent(state, top));
                let mut rates: Vec<i32> = state
                    .players
                    .iter()
                    .filter(|p| p.alive)
                    .map(|p| scoring::decadence_percent(state, p.id))
                    .collect();
                rates.sort_unstable_by(|a, b| b.cmp(a));
                d.second_decadence_percent_sum += i64::from(rates.get(1).copied().unwrap_or(0));
            }
            if strict.is_some() {
                d.leader_samples += 1;
            }
        }
    }

    pub fn finish(mut self, state: &GameState) -> VpRaceTelemetry {
        for p in &state.players {
            let eras = p
                .eras
                .iter()
                .map(|(era, r)| {
                    (
                        *era,
                        EraOutcome {
                            entered: r.entered,
                            scored: r.scored.map(|s| s.turn),
                            slot: r.scored.map(|s| s.slot),
                        },
                    )
                })
                .collect();
            self.data.eras.insert(p.id.0, eras);
            if p.alive {
                self.data.alive_at_end.push(p.id.0);
            }
        }
        self.data.card_scores = self.card_scores();
        self.data.treatises_open = self
            .treatises
            .iter()
            .map(|((seat, era), (turn, _))| (*seat, *era, *turn))
            .collect();
        self.data
    }
}
