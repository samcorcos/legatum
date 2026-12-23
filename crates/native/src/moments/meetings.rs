//! First contact with another empire (`meetingsForTurn` in `app/src/celebrate/moments.ts`, `ContactPlate` in
//! `app/src/mobile/moments/PhoneMoment.tsx`): its leader's painting and film, how its people greet you, its first
//! strength and price, and where it lies.

use super::{Moment, MomentFact, MomentGreeting, era_art, film, world_era};
use legatum_client::city::bearing;
use legatum_client::diplomacy::{empire_name, relation_with};
use legatum_client::pickers::unit_name;
use legatum_core::diplomacy::RelationState;
use legatum_core::view::{PlayerPublic, PlayerView};
use legatum_core::{Faction, Hex, TeamId};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Words {
    native: Option<String>,
    meaning: Option<String>,
    line: String,
    strength: Rule,
    price: Rule,
}

#[derive(Deserialize)]
struct Rule {
    icon: String,
    text: String,
}

/// Each people's words, written from the web's own (`app/src/nativeMeetings.test.ts`).
fn words(faction: Faction) -> Option<&'static Words> {
    static WORDS: OnceLock<HashMap<String, Words>> = OnceLock::new();
    WORDS
        .get_or_init(|| serde_json::from_str(include_str!("meetings.json")).unwrap_or_default())
        .get(&format!("{faction:?}"))
}

/// The places distances are measured from (`empires.ts`, `alarms.ts`): your team's cities, else its units.
pub(super) fn our_places(view: &PlayerView) -> Vec<(Hex, String)> {
    let cities: Vec<_> = view
        .cities
        .iter()
        .filter(|c| view.team_of(c.owner) == view.team)
        .map(|c| (c.pos, c.name.clone()))
        .collect();
    if !cities.is_empty() {
        return cities;
    }
    view.units
        .iter()
        .filter(|u| view.team_of(u.owner) == view.team)
        .map(|u| (u.pos, format!("your {}", unit_name(view, u.owner, u.kind))))
        .collect()
}

/// Where the viewer knows `team` to be: its nearest city, else its nearest unit in sight, and the line that says so
/// (`empireLocation`, `whereLine`).
fn place_of(view: &PlayerView, team: TeamId) -> Option<(Hex, String)> {
    let cities: Vec<(Hex, String)> = view
        .cities
        .iter()
        .filter(|c| view.team_of(c.owner) == team)
        .map(|c| (c.pos, c.name.clone()))
        .collect();
    let city = !cities.is_empty();
    let theirs = if city {
        cities
    } else {
        view.units
            .iter()
            .filter(|u| view.team_of(u.owner) == team)
            .map(|u| (u.pos, unit_name(view, u.owner, u.kind).to_string()))
            .collect()
    };
    let ours = our_places(view);
    let near = theirs
        .iter()
        .flat_map(|t| ours.iter().map(move |o| (o.0.distance(t.0), t, o)))
        .min_by_key(|(tiles, ..)| *tiles);
    let Some((tiles, (at, name), (from, place))) = near else {
        let (at, name) = theirs.into_iter().next()?;
        return Some((
            at,
            if city {
                format!("You have seen their city {name}.")
            } else {
                format!("You have seen their {name}.")
            },
        ));
    };
    let off = if tiles == 0 {
        format!("in {place}")
    } else {
        let way = match bearing(*from, *at) {
            "N" => "north",
            "NE" => "north-east",
            "E" => "east",
            "SE" => "south-east",
            "S" => "south",
            "SW" => "south-west",
            "W" => "west",
            _ => "north-west",
        };
        format!(
            "{tiles} {} {way} of {place}",
            if tiles == 1 { "tile" } else { "tiles" }
        )
    };
    Some((
        *at,
        if city {
            format!("Their city {name} lies {off}.")
        } else {
            format!("Their {name} was seen {off}.")
        },
    ))
}

/// The empires this seat met in the turn just resolved, one plate each. Nobody is met twice: only a turn played from
/// `before` counts, never a game just opened.
pub(super) fn meetings(before: &PlayerView, after: &PlayerView) -> Vec<Moment> {
    if before.turn >= after.turn {
        return Vec::new();
    }
    let new = after
        .diplomacy
        .met
        .iter()
        .filter(|t| **t != after.team && !before.diplomacy.met.contains(t));
    new.filter_map(|team| meeting(after, *team)).collect()
}

fn meeting(view: &PlayerView, team: TeamId) -> Option<Moment> {
    let lead: &PlayerPublic = view
        .players
        .iter()
        .filter(|p| p.team == team && p.alive)
        .min_by_key(|p| p.id)?;
    let (state, tone) = match relation_with(view, team).map(|r| r.state) {
        Some(RelationState::War) => ("at War", "bad"),
        Some(RelationState::Alliance) => ("in an Alliance", "neutral"),
        _ => ("at Peace", "neutral"),
    };
    let mut m = Moment::new(
        "meeting",
        format!("First contact · {state}"),
        empire_name(view, team),
        tone,
    );
    m.people = Some(format!("{:?}", lead.faction));
    m.film = film(&format!("first-contact/{:?}", lead.faction).to_lowercase());
    if let Some(w) = words(lead.faction) {
        match &w.native {
            Some(native) => {
                m.greeting = Some(MomentGreeting {
                    native: native.clone(),
                    meaning: w.meaning.clone().unwrap_or_default(),
                });
            }
            None => m.lines.push(w.line.clone()),
        }
        for (rule, tone) in [(&w.strength, "good"), (&w.price, "bad")] {
            if !rule.text.is_empty() {
                m.facts.push(MomentFact {
                    label: Some(if tone == "good" {
                        "Strength"
                    } else {
                        "Weakness"
                    }),
                    ..MomentFact::new(&rule.icon, tone, rule.text.clone())
                });
            }
        }
    }
    if let Some((at, line)) = place_of(view, team) {
        m.facts.push(MomentFact::new("mark-move", "neutral", line));
        // Continue shows where you met them.
        m.at = Some(at);
        m.action = Some("show");
    }
    m.art = Some(era_art(world_era(view)));
    m.team = Some(team);
    m.later = Some("Diplomacy");
    m.later_action = Some("diplomacy");
    Some(m)
}
