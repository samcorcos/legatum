//! The turn report of the native screens (`plans/native-client.md` Phase 2b): what the last turn did, from the
//! events the player saw, in the web report's words (`app/src/format.ts`) and its three sections, most important
//! first (`app/src/mobile/sheets/turnRows.ts::reportSections`). The end-of-turn summary is its first few lines.
//!
//! It tells the events that concern the player and the notable public ones (an empire founding a city, the first
//! into an era, a natural wonder found); the web's report also has the rest (deals, campaigns, moves).

use legatum_client::pickers::{item_name, unit_name};
use legatum_core::events::{Attacker, Defender};
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Event, Hex, PlayerId, TeamId, UnitId, UnitKind};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    /// The turn that was resolved.
    pub turn: u32,
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Section {
    /// "War", "Your empire" or "The world".
    pub title: &'static str,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub text: String,
    /// "good", "bad" or "neutral".
    pub tone: &'static str,
    /// Where it happened, for Show on the map.
    pub at: Option<Hex>,
    #[serde(skip)]
    weight: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    War,
    Empire,
    World,
}

const PARTS: [(Part, &str); 3] = [
    (Part::War, "War"),
    (Part::Empire, "Your empire"),
    (Part::World, "The world"),
];

pub(crate) struct Ctx<'a> {
    pub(crate) view: &'a PlayerView,
    pub(crate) events: &'a [Event],
}

impl Ctx<'_> {
    pub(crate) fn mine(&self, p: PlayerId) -> bool {
        p == self.view.me
    }

    pub(crate) fn empire(&self, p: PlayerId) -> String {
        if p.is_barbarian() {
            return "Barbarians".into();
        }
        if !self.view.players.iter().any(|q| q.id == p) {
            return "an empire".into();
        }
        legatum_core::data::faction_name(self.view.faction_of(p)).into()
    }

    /// "Your", "Sparta's", "the Barbarians'".
    pub(crate) fn whose(&self, p: PlayerId) -> String {
        if self.mine(p) {
            return "your".into();
        }
        let e = self.empire(p);
        if e.ends_with('s') {
            format!("{e}'")
        } else {
            format!("{e}'s")
        }
    }

    pub(crate) fn city(&self, id: CityId) -> String {
        self.view
            .cities
            .iter()
            .find(|c| c.id == id)
            .map_or_else(|| "a city".to_string(), |c| c.name.clone())
    }

    pub(crate) fn city_pos(&self, id: CityId) -> Option<Hex> {
        self.view.cities.iter().find(|c| c.id == id).map(|c| c.pos)
    }

    /// A unit's kind: from the map if it lives, else from the event that destroyed it.
    pub(crate) fn unit_kind(&self, id: UnitId) -> Option<UnitKind> {
        self.view
            .units
            .iter()
            .find(|u| u.id == id)
            .map(|u| u.kind)
            .or_else(|| {
                self.events.iter().find_map(|e| match e {
                    Event::UnitDestroyed {
                        unit, unit_kind, ..
                    } if *unit == id => Some(*unit_kind),
                    _ => None,
                })
            })
    }

    /// "your Warrior", "Sparta's Spartan Hoplite".
    pub(crate) fn unit(&self, owner: PlayerId, kind: Option<UnitKind>) -> String {
        let name = kind.map_or("unit", |k| unit_name(self.view, owner, k));
        format!("{} {name}", self.whose(owner))
    }

    pub(crate) fn team_name(&self, team: TeamId) -> String {
        let members: Vec<String> = self
            .view
            .players
            .iter()
            .filter(|p| p.team == team)
            .map(|p| self.empire(p.id))
            .collect();
        if members.is_empty() {
            "another team".into()
        } else {
            members.join(" and ")
        }
    }

    /// The other side of a relation the player's team is in, if it is in it.
    pub(crate) fn other_team(&self, a: TeamId, b: TeamId) -> Option<TeamId> {
        let me = self.view.team;
        (a == me).then_some(b).or((b == me).then_some(a))
    }
}

pub(crate) fn cap(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn tone_for(good: bool, bad: bool) -> &'static str {
    match (good, bad) {
        (true, _) => "good",
        (_, true) => "bad",
        _ => "neutral",
    }
}

/// The report for turn `turn` from the events the player saw (`events_by_player[me]`).
pub fn report(view: &PlayerView, turn: u32, events: &[Event]) -> Report {
    let ctx = Ctx { view, events };
    let mut rows: Vec<(Part, Row)> = events.iter().filter_map(|e| line(&ctx, e)).collect();
    // Most important first in each section; a loss before a gain of the same weight (the web's order).
    rows.sort_by_key(|(_, r)| (std::cmp::Reverse(r.weight), r.tone != "bad"));
    let sections = PARTS
        .iter()
        .map(|(part, title)| Section {
            title,
            rows: rows
                .iter()
                .filter(|(p, _)| p == part)
                .map(|(_, r)| r.clone())
                .collect(),
        })
        .filter(|s| !s.rows.is_empty())
        .collect();
    Report { turn, sections }
}

/// The few lines the end-of-turn summary shows: the report's first, war and your empire before the world.
pub fn summary(report: &Report, most: usize) -> Vec<String> {
    report
        .sections
        .iter()
        .flat_map(|s| s.rows.iter().map(|r| r.text.clone()))
        .take(most)
        .collect()
}

fn row(
    part: Part,
    text: String,
    tone: &'static str,
    at: Option<Hex>,
    weight: u8,
) -> Option<(Part, Row)> {
    Some((
        part,
        Row {
            text,
            tone,
            at,
            weight,
        },
    ))
}

/// One event as a report line, or None for an event the native report leaves out.
fn line(c: &Ctx, e: &Event) -> Option<(Part, Row)> {
    use legatum_core::data::{era_name, tech_name};
    let view = c.view;
    let faction = view.faction_of(view.me);
    match e {
        Event::Battle {
            attacker,
            attacker_owner,
            defender,
            at,
            damage_to_attacker,
            damage_to_defender,
            attacker_hp_after,
            defender_hp_after,
            ..
        } => {
            let (d_owner, target) = match defender {
                Defender::Unit {
                    owner, unit_kind, ..
                } => (*owner, c.unit(*owner, Some(*unit_kind))),
                Defender::City { city, owner } => (
                    *owner,
                    format!("{} city {}", c.whose(*owner), c.city(*city)),
                ),
            };
            let ours = c.mine(*attacker_owner);
            if !ours && !c.mine(d_owner) {
                return None;
            }
            // A fight that destroyed a unit is told by the loss line.
            if *attacker_hp_after <= 0
                || (matches!(defender, Defender::Unit { .. }) && *defender_hp_after <= 0)
            {
                return None;
            }
            let by = match attacker {
                Attacker::Unit(u) => c.unit(*attacker_owner, c.unit_kind(*u)),
                Attacker::City { city } => {
                    format!("{} city {}", c.whose(*attacker_owner), c.city(*city))
                }
            };
            let (theirs, yours) = if ours {
                (*damage_to_defender, *damage_to_attacker)
            } else {
                (*damage_to_attacker, *damage_to_defender)
            };
            let text = format!(
                "{} attacked {target}: yours lost {yours} health, theirs {theirs}",
                cap(&by)
            );
            row(
                Part::War,
                text,
                tone_for(ours && theirs > yours, !ours),
                Some(*at),
                1,
            )
        }
        Event::UnitDestroyed {
            unit,
            owner,
            unit_kind,
            at,
            ..
        } => {
            let killer = c.events.iter().find_map(|x| match x {
                Event::Battle {
                    attacker,
                    attacker_owner,
                    defender: Defender::Unit { unit: d, .. },
                    defender_hp_after,
                    ..
                } if d == unit && *defender_hp_after <= 0 && attacker.unit() != Some(*unit) => {
                    Some(*attacker_owner)
                }
                Event::Battle {
                    attacker: Attacker::Unit(a),
                    defender,
                    attacker_hp_after,
                    ..
                } if a == unit && *attacker_hp_after <= 0 => Some(match defender {
                    Defender::Unit { owner, .. } | Defender::City { owner, .. } => *owner,
                }),
                _ => None,
            });
            let mine = c.mine(*owner);
            let ours = killer.is_some_and(|k| c.mine(k));
            if !mine && !ours {
                return None;
            }
            let text = if mine {
                format!("{} was destroyed", cap(&c.unit(*owner, Some(*unit_kind))))
            } else {
                format!("You destroyed {}", c.unit(*owner, Some(*unit_kind)))
            };
            row(Part::War, text, tone_for(!mine, mine), Some(*at), 2)
        }
        Event::CityCaptured { city, from, to, .. } if c.mine(*to) || c.mine(*from) => {
            let text = if c.mine(*to) {
                format!("You captured {} from {}", c.city(*city), c.empire(*from))
            } else {
                format!("{} captured {} from you", c.empire(*to), c.city(*city))
            };
            row(
                Part::War,
                text,
                tone_for(c.mine(*to), c.mine(*from)),
                c.city_pos(*city),
                3,
            )
        }
        Event::CityBombarded {
            city,
            owner,
            by,
            at,
            population_lost,
            population_left,
            ..
        } if c.mine(*owner) || c.mine(*by) => {
            let whose = if c.mine(*owner) {
                "Your city".to_string()
            } else {
                format!("{} city", cap(&c.whose(*owner)))
            };
            let text = format!(
                "{whose} {} lost {population_lost} population to {} bombardment. {population_left} population left.",
                c.city(*city),
                c.whose(*by)
            );
            row(
                Part::War,
                text,
                tone_for(c.mine(*by), c.mine(*owner)),
                Some(*at),
                2,
            )
        }
        Event::WallsBreached { city, owner, by } => {
            let name = c.city(*city);
            // The Walls under their owner's name ("Alpine Redoubt").
            let walls = legatum_core::data::building_name_for(
                view.faction_of(*owner),
                legatum_core::BuildingKind::Walls,
            );
            let text = if c.mine(*owner) {
                // Plain "Walls" is plural; a people's own name for them ("Alpine Redoubt") is one.
                let it = if walls == "Walls" { "them" } else { "it" };
                format!("{name}'s {walls} fell. Build {it} again when the attack is over.")
            } else if by.is_some_and(|b| c.mine(b)) {
                format!("You broke {name}'s {walls}. {name} can no longer fire.")
            } else {
                return None;
            };
            row(
                Part::War,
                text,
                tone_for(!c.mine(*owner), c.mine(*owner)),
                c.city_pos(*city),
                2,
            )
        }
        Event::WarDeclared { relation } => {
            let other = c.other_team(relation.a, relation.b)?;
            let text = if relation.declarers.contains(&view.team) {
                format!("You declared War on {}", c.team_name(other))
            } else {
                format!("{} declared War on you", c.team_name(other))
            };
            row(Part::War, text, "bad", None, 3)
        }
        Event::PeaceEstablished { relation } => {
            let other = c.other_team(relation.a, relation.b)?;
            let text = format!(
                "You will be at Peace with {} from turn {}.",
                c.team_name(other),
                relation.effective_turn
            );
            row(Part::War, text, "good", None, 2)
        }
        Event::CityFounded {
            owner, name, at, ..
        } => {
            if c.mine(*owner) {
                row(
                    Part::Empire,
                    format!("You founded {name}"),
                    "good",
                    Some(*at),
                    2,
                )
            } else {
                row(
                    Part::World,
                    format!("{} founded {name}", c.empire(*owner)),
                    "neutral",
                    Some(*at),
                    1,
                )
            }
        }
        Event::CityGrew {
            city,
            owner,
            population,
        } if c.mine(*owner) => row(
            Part::Empire,
            format!("{} grew to {population} population", c.city(*city)),
            "good",
            c.city_pos(*city),
            1,
        ),
        Event::CityStarved {
            city,
            owner,
            population,
        } if c.mine(*owner) => row(
            Part::Empire,
            format!(
                "{} is starving: population fell to {population}",
                c.city(*city)
            ),
            "bad",
            c.city_pos(*city),
            2,
        ),
        Event::ProductionCompleted { city, owner, item } if c.mine(*owner) => row(
            Part::Empire,
            format!(
                "{} completed {}",
                c.city(*city),
                item_name(item, Some(faction))
            ),
            "good",
            c.city_pos(*city),
            1,
        ),
        Event::ItemBought {
            city,
            owner,
            item,
            gold,
        } if c.mine(*owner) => row(
            Part::Empire,
            format!(
                "{} bought {} for {gold} Gold",
                c.city(*city),
                item_name(item, Some(faction))
            ),
            "neutral",
            c.city_pos(*city),
            1,
        ),
        Event::TileBought {
            city,
            owner,
            tile,
            gold,
        } if c.mine(*owner) => row(
            Part::Empire,
            format!("{} bought a tile for {gold} Gold", c.city(*city)),
            "neutral",
            Some(*tile),
            1,
        ),
        Event::TechResearched { player, tech } if c.mine(*player) => row(
            Part::Empire,
            format!("You researched {}", tech_name(*tech)),
            "good",
            None,
            1,
        ),
        Event::ResearchQueueAdvanced { player, next: None } if c.mine(*player) => row(
            Part::Empire,
            "Your research queue is empty.".into(),
            "neutral",
            None,
            2,
        ),
        Event::EraEntered { player, era, first } => {
            if c.mine(*player) {
                let first = if *first { " first" } else { "" };
                row(
                    Part::Empire,
                    format!("You entered the {} era{first}", era_name(*era)),
                    "good",
                    None,
                    2,
                )
            } else if *first {
                row(
                    Part::World,
                    format!(
                        "{} entered the {} era first",
                        c.empire(*player),
                        era_name(*era)
                    ),
                    "neutral",
                    None,
                    2,
                )
            } else {
                None
            }
        }
        Event::UnitHealed {
            owner,
            unit_kind,
            at,
            ..
        } if c.mine(*owner) => row(
            Part::Empire,
            format!(
                "{} healed to full. Needs orders.",
                cap(&c.unit(*owner, Some(*unit_kind)))
            ),
            "good",
            Some(*at),
            1,
        ),
        Event::WonderDiscovered {
            owner,
            at,
            wonder,
            gold,
            science,
        } => {
            let (n, what) = if *gold > 0 {
                (*gold, "Gold")
            } else {
                (*science, "Science")
            };
            let who = if c.mine(*owner) {
                "You".to_string()
            } else {
                c.empire(*owner)
            };
            let part = if c.mine(*owner) {
                Part::Empire
            } else {
                Part::World
            };
            row(
                part,
                format!("{who} discovered {}: +{n} {what}", wonder.name()),
                tone_for(c.mine(*owner), false),
                Some(*at),
                2,
            )
        }
        Event::CapitalTaken {
            captor,
            capital,
            name,
        } => row(
            Part::World,
            format!(
                "{} took the original capital {name}: +1 VP while holding it",
                if c.mine(*captor) {
                    "You".to_string()
                } else {
                    c.empire(*captor)
                }
            ),
            tone_for(c.mine(*captor), false),
            c.city_pos(*capital),
            2,
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::session::{ClientSession, solo_setup};
    use legatum_core::Faction;

    /// The report opens once a turn has ended, its lines lead with the summary's, and closing it puts it away.
    #[test]
    fn the_report_holds_the_summary_and_more() {
        let setup = solo_setup(7, Faction::Switzerland);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        let snap = s.call(r#"{"m":"open_report"}"#).unwrap();
        assert!(snap.report.is_none() && snap.notice.is_some());
        let mut longest = 0;
        for _ in 0..15 {
            let snap = s.call(r#"{"m":"end_turn"}"#).unwrap();
            let lines: Vec<String> =
                serde_json::from_value(snap.last_turn.unwrap()["lines"].clone()).unwrap();
            let snap = s.call(r#"{"m":"open_report"}"#).unwrap();
            let report = snap.report.expect("the report is open");
            assert_eq!(report.turn + 1, snap.turn);
            let all: Vec<&str> = report
                .sections
                .iter()
                .flat_map(|x| x.rows.iter().map(|r| r.text.as_str()))
                .collect();
            assert_eq!(
                all[..lines.len()],
                lines.iter().map(String::as_str).collect::<Vec<_>>()[..]
            );
            longest = longest.max(all.len());
            let snap = s.call(r#"{"m":"close_page"}"#).unwrap();
            assert!(snap.report.is_none());
        }
        assert!(longest > 0, "fifteen turns had something to report");
    }
}
