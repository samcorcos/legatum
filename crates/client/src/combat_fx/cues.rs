//! Battle result cues (`app/src/map/cues.ts`): the hexes where fighting happened show what it cost ("−24",
//! "Destroyed") for a few seconds.

use std::collections::HashSet;

use legatum_core::Event;
use legatum_core::events::Defender;
use legatum_core::hex::Hex;
use legatum_core::types::{PlayerId, UnitId};
use legatum_core::view::PlayerView;
use serde::Serialize;

use super::air::{interception_hex, is_interception};
use super::{Pt, attacker_unit};

pub const CUE_HOLD_MS: f64 = 3500.0;
pub const CUE_FADE_MS: f64 = 1500.0;
/// How far a cue drifts up (px).
pub const CUE_DRIFT: f64 = 10.0;

/// Good: the player's side came out ahead here; bad: the player lost something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Neutral,
    Good,
    Bad,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cue {
    /// Where the blow landed.
    pub hex: Hex,
    /// The living unit that lost the health: the figure goes where it goes. None: the tile's own (a city, a fallen
    /// unit).
    pub unit: Option<UnitId>,
    pub text: String,
    pub tone: Tone,
    /// Filled in per frame: opacity and upward drift in px.
    pub alpha: f64,
    pub rise: f64,
    /// An interception's result: the playback says it on its own plate, so this cue is for a map without it.
    pub air: bool,
    /// The middle of the figure on screen, before its drift, when the map has placed it (CSS px; `Pieces::place_cues`).
    #[serde(skip)]
    pub spot: Option<Pt>,
}

/// One cue per hex, counting a living unit where it now stands (damage, or "Destroyed", which wins), from this viewer's
/// visible events.
pub fn battle_cues(events: &[Event], view: &PlayerView) -> Vec<Cue> {
    let team: HashSet<PlayerId> = view
        .players
        .iter()
        .filter(|p| p.team == view.team)
        .map(|p| p.id)
        .collect();
    let mut cues: Vec<Cue> = Vec::new();
    let cue = |hex: Hex, text: String, mine: bool, air: bool| Cue {
        hex,
        unit: None,
        text,
        tone: if mine { Tone::Bad } else { Tone::Good },
        alpha: 1.0,
        rise: 0.0,
        air,
        spot: None,
    };
    let mut put = |new: Cue, strong: bool| {
        let stands = |c: &Cue| {
            let unit = view.units.iter().find(|u| Some(u.id) == c.unit);
            unit.map_or(c.hex, |u| u.pos)
        };
        match cues.iter_mut().find(|c| stands(c) == stands(&new)) {
            Some(old) if strong => *old = new,
            Some(_) => {}
            None => cues.push(new),
        }
    };
    // Aircraft met in the air never stand on the map: their result goes where they met, not on their bases.
    let mut in_air: HashSet<UnitId> = HashSet::new();
    for e in events {
        let (
            Some(hex),
            Event::Battle {
                attacker,
                attacker_owner,
                defender: Defender::Unit { unit, owner, .. },
                damage_to_defender,
                meeting,
                attacker_hp_after,
                defender_hp_after,
                ..
            },
        ) = (interception_hex(e), e)
        else {
            continue;
        };
        in_air.extend(attacker_unit(attacker));
        in_air.insert(*unit);
        let striker_lost = *attacker_hp_after <= 0;
        let fighter_lost = *defender_hp_after <= 0 && *damage_to_defender > 0;
        let text = if striker_lost || fighter_lost {
            "Shot down"
        } else if *meeting && *damage_to_defender > 0 {
            "Dogfight"
        } else {
            "Intercepted"
        };
        // The bad news is the side that lost an aircraft, or the striker whose strike did not land.
        let mine = team.contains(if !striker_lost && fighter_lost {
            owner
        } else {
            attacker_owner
        });
        let mut result = cue(hex, text.into(), mine, true);
        if !striker_lost && !fighter_lost && *meeting && *damage_to_defender > 0 {
            result.tone = Tone::Neutral;
        }
        put(result, true);
    }
    for e in events {
        match e {
            Event::Battle { .. } if is_interception(e) => {}
            Event::UnitDestroyed { unit, .. } if in_air.contains(unit) => {}
            Event::Battle {
                attacker,
                attacker_owner,
                defender,
                at,
                damage_to_attacker,
                damage_to_defender,
                ..
            } => {
                let (owner, struck) = match defender {
                    Defender::Unit { owner, unit, .. } => (owner, Some(*unit)),
                    Defender::City { owner, .. } => (owner, None),
                };
                if *damage_to_defender > 0 {
                    let text = format!("\u{2212}{damage_to_defender}");
                    let c = cue(*at, text, team.contains(owner), false);
                    put(Cue { unit: struck, ..c }, false);
                }
                // A city's shot takes no damage, so only a unit attacker gets a cue.
                let unit =
                    attacker_unit(attacker).and_then(|id| view.units.iter().find(|u| u.id == id));
                if let Some(u) = unit
                    && *damage_to_attacker > 0
                {
                    let text = format!("\u{2212}{damage_to_attacker}");
                    let mine = team.contains(attacker_owner);
                    let c = cue(u.pos, text, mine, false);
                    put(
                        Cue {
                            unit: Some(u.id),
                            ..c
                        },
                        false,
                    );
                }
            }
            Event::UnitDestroyed { at, owner, .. }
            | Event::CityRazed {
                at,
                from: owner,
                bombed: true,
                ..
            } => {
                let mine = team.contains(owner);
                put(cue(*at, "Destroyed".into(), mine, false), true);
            }
            Event::CityBombarded {
                at,
                owner,
                population_lost,
                ..
            } => {
                // Bombardment (rules 141): the hit costs people, not health.
                let text = format!("\u{2212}{population_lost} population");
                put(cue(*at, text, team.contains(owner), false), true);
            }
            Event::BarbarianCampCleared {
                at, bombed: true, ..
            } => put(cue(*at, "Destroyed".into(), false, false), true),
            _ => {}
        }
    }
    cues
}

/// The least a figure shows once its blow has landed, and how fast it goes, when the next fight takes the stage (ms).
pub const CUE_MIN_MS: f64 = 900.0;
pub const CUE_LEAVE_FADE_MS: f64 = 300.0;

/// The cues as drawn `elapsed` ms after the turn's first frame. With the playback on, each waits for its blow to land:
/// `delay` gives the ms (0 when the hex has none) and it pops in. `still` (Reduce Motion): no drift. A cue that is not
/// showing yet, or any more, is there at alpha 0: it keeps its place among the others (`Spots::place`).
/// In the engagement queue a figure goes with its fight: `leave` gives when the next one takes the stage
/// (`CombatPlan::cue_leave`).
pub fn cues_at(
    cues: &[Cue],
    elapsed: f64,
    still: bool,
    delay: Option<&dyn Fn(Hex) -> f64>,
    leave: Option<&dyn Fn(Hex) -> Option<f64>>,
) -> Vec<Cue> {
    cues.iter()
        .map(|c| {
            let d = delay.map_or(0.0, |d| d(c.hex));
            let e = elapsed - d;
            let out = leave
                .and_then(|l| l(c.hex))
                .map_or(CUE_HOLD_MS, |next| (next - d).max(CUE_MIN_MS));
            let (hold, fade) = if out < CUE_HOLD_MS {
                (out, CUE_LEAVE_FADE_MS)
            } else {
                (CUE_HOLD_MS, CUE_FADE_MS)
            };
            if !(0.0..=hold + fade).contains(&e) {
                return Cue {
                    alpha: 0.0,
                    rise: 0.0,
                    ..c.clone()
                };
            }
            let pop = if delay.is_some() && e < 160.0 {
                (1.0 - e / 160.0) * -6.0
            } else {
                0.0
            };
            Cue {
                alpha: if e <= hold {
                    1.0
                } else {
                    1.0 - (e - hold) / fade
                },
                rise: if still {
                    0.0
                } else {
                    (e / 60.0).min(CUE_DRIFT) + pop
                },
                ..c.clone()
            }
        })
        .collect()
}
