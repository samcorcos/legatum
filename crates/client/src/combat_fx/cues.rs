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
use super::attacker_unit;

pub const CUE_HOLD_MS: f64 = 3500.0;
pub const CUE_FADE_MS: f64 = 1500.0;

/// Good: the player's side came out ahead here; bad: the player lost something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Good,
    Bad,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cue {
    pub hex: Hex,
    pub text: String,
    pub tone: Tone,
    /// Filled in per frame: opacity and upward drift in px.
    pub alpha: f64,
    pub rise: f64,
    /// An interception's result: the playback says it on its own plate, so this cue is for a map without it.
    pub air: bool,
}

/// One cue per hex (damage, or "Destroyed", which wins), from this viewer's visible events.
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
        text,
        tone: if mine { Tone::Bad } else { Tone::Good },
        alpha: 1.0,
        rise: 0.0,
        air,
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
        } else {
            "Intercepted"
        };
        // The bad news is the side that lost an aircraft, or the striker whose strike did not land.
        let mine = team.contains(if !striker_lost && fighter_lost {
            owner
        } else {
            attacker_owner
        });
        put(&mut cues, cue(hex, text.into(), mine, true), true);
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
                let owner = match defender {
                    Defender::Unit { owner, .. } | Defender::City { owner, .. } => owner,
                };
                if *damage_to_defender > 0 {
                    let text = format!("\u{2212}{damage_to_defender}");
                    put(
                        &mut cues,
                        cue(*at, text, team.contains(owner), false),
                        false,
                    );
                }
                // A city's shot takes no damage, so only a unit attacker gets a cue.
                let unit =
                    attacker_unit(attacker).and_then(|id| view.units.iter().find(|u| u.id == id));
                if let Some(u) = unit
                    && *damage_to_attacker > 0
                {
                    let text = format!("\u{2212}{damage_to_attacker}");
                    let mine = team.contains(attacker_owner);
                    put(&mut cues, cue(u.pos, text, mine, false), false);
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
                put(&mut cues, cue(*at, "Destroyed".into(), mine, false), true);
            }
            Event::CityBombarded {
                at,
                owner,
                population_lost,
                ..
            } => {
                // Bombardment (rules 141): the hit costs people, not health.
                let text = format!("\u{2212}{population_lost} population");
                put(&mut cues, cue(*at, text, team.contains(owner), false), true);
            }
            Event::BarbarianCampCleared {
                at, bombed: true, ..
            } => put(&mut cues, cue(*at, "Destroyed".into(), false, false), true),
            _ => {}
        }
    }
    cues
}

/// The first cue on a hex stays unless a stronger one comes.
fn put(cues: &mut Vec<Cue>, cue: Cue, strong: bool) {
    match cues.iter_mut().find(|c| c.hex == cue.hex) {
        Some(old) if strong => *old = cue,
        Some(_) => {}
        None => cues.push(cue),
    }
}

/// The cues as drawn `elapsed` ms after the turn's first frame. With the playback on, each waits for its blow to land:
/// `delay` gives the ms (0 when the hex has none) and it pops in. `still` (Reduce Motion): no drift.
pub fn cues_at(
    cues: &[Cue],
    elapsed: f64,
    still: bool,
    delay: Option<&dyn Fn(Hex) -> f64>,
) -> Vec<Cue> {
    cues.iter()
        .filter_map(|c| {
            let e = elapsed - delay.map_or(0.0, |d| d(c.hex));
            if !(0.0..=CUE_HOLD_MS + CUE_FADE_MS).contains(&e) {
                return None;
            }
            let pop = if delay.is_some() && e < 160.0 {
                (1.0 - e / 160.0) * -6.0
            } else {
                0.0
            };
            Some(Cue {
                alpha: if e <= CUE_HOLD_MS {
                    1.0
                } else {
                    1.0 - (e - CUE_HOLD_MS) / CUE_FADE_MS
                },
                rise: if still {
                    0.0
                } else {
                    (e / 60.0).min(10.0) + pop
                },
                ..c.clone()
            })
        })
        .collect()
}
