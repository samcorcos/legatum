//! A technology you finished (`app/src/celebrate/unlockCard.ts`, `UnlockPlate` in
//! `app/src/mobile/moments/PhoneMoment.tsx`): what it unlocks, the first three with their paintings, what research
//! carries on with, and the way to the city that can build the first unlock soonest.

use super::{Moment, MomentUnlock, era_art, roman, world_era};
use legatum_client::report::plural_unit;
use legatum_core::data::{is_great_work, tech_card_effects_for, tech_name, unit_name};
use legatum_core::research::TechUnlock;
use legatum_core::resources::{self, Resource};
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Faction, ProductionItem, TechId, UnitKind};

/// The rows a plate shows; the Research page has the rest.
const ROWS: usize = 3;

/// The city that builds `item` soonest now (`bestCity`), with its price and turns there.
fn best_city(view: &PlayerView, item: &ProductionItem) -> Option<(CityId, String, i32, i32)> {
    view.cities
        .iter()
        .filter(|c| c.owner == view.me)
        .filter_map(|c| {
            let option = c.detail.as_ref()?.options.iter().find(|o| match o.item {
                ProductionItem::Wonder { building, .. } => {
                    *item == ProductionItem::Building { building }
                }
                other => other == *item,
            })?;
            option.resource_blocker.is_none().then(|| {
                let never = option.turns <= 0;
                let key = (never, option.turns, !c.is_capital, c.id);
                (key, (c.id, c.name.clone(), option.cost, option.turns))
            })
        })
        .min_by_key(|(key, _)| *key)
        .map(|(_, found)| found)
}

/// The unit an upgrade rule leads to ("Howitzers can upgrade to Artillery").
fn upgrades_to(rule: &str) -> Option<UnitKind> {
    let (_, to) = rule.split_once(" can upgrade to ")?;
    let to = to.split_once(": ").map_or(to, |(unit, _)| unit);
    UnitKind::ALL.into_iter().find(|k| {
        let name = unit_name(*k);
        to == name || to == plural_unit(name)
    })
}

/// What `tech` gives `faction`, the most worth wanting first (`techCardUnlocks`). A rule about a unit this technology
/// unlocks is part of that unit's row.
fn unlocks(view: &PlayerView, tech: TechId, faction: Faction) -> Vec<(u8, MomentUnlock)> {
    let items: Vec<&TechUnlock> = view
        .research
        .unlocks
        .iter()
        .filter(|u| u.tech == tech)
        .collect();
    let unit = |kind| {
        items
            .iter()
            .any(|u| u.item == ProductionItem::Unit { unit: kind })
    };
    let paid_in = if faction == Faction::Egypt {
        "Food"
    } else {
        "Production"
    };
    let mut out: Vec<(u8, MomentUnlock)> = Vec::new();
    for u in &items {
        let rank = match u.item {
            ProductionItem::Building { building } => {
                u8::from(!is_great_work(building) || u.locked_note.is_some())
            }
            ProductionItem::Unit { .. } => 2,
            ProductionItem::Improvement { .. } => 3,
            _ => 4,
        };
        let text = u
            .locked_note
            .clone()
            .unwrap_or_else(|| match best_city(view, &u.item) {
                Some((_, city, cost, turns)) if turns > 0 => format!(
                    "{cost} {paid_in} · {turns} {} in {city}",
                    if turns == 1 { "turn" } else { "turns" }
                ),
                Some((_, _, cost, _)) => format!("{cost} {paid_in}"),
                None => format!("{} {paid_in}", u.cost),
            });
        out.push((
            rank,
            MomentUnlock {
                name: u.name.clone(),
                text: Some(text),
            },
        ));
    }
    for rule in tech_card_effects_for(faction, tech) {
        if upgrades_to(rule).is_some_and(unit) {
            continue;
        }
        let rank = if rule.contains("can upgrade to") {
            5
        } else {
            4
        };
        out.push((
            rank,
            MomentUnlock {
                name: rule.to_string(),
                text: None,
            },
        ));
    }
    for r in Resource::ALL {
        if resources::is_strategic(r) && resources::stats(r).revealed_by == Some(tech) {
            let twice = if faction == Faction::Germany && r == Resource::Iron {
                " · your deposits supply twice as much"
            } else {
                ""
            };
            out.push((
                3,
                MomentUnlock {
                    name: format!("Reveals {} on the map{twice}", resources::name(r)),
                    text: None,
                },
            ));
        }
    }
    out.sort_by_key(|(rank, _)| *rank);
    out
}

pub(super) fn tech_moment(view: &PlayerView, tech: TechId) -> Moment {
    let faction = view.faction_of(view.me);
    let era = view
        .research
        .catalog
        .iter()
        .find(|t| t.tech == tech)
        .map_or(view.research.era, |t| t.era);
    let mut m = Moment::new(
        "tech",
        format!(
            "Technology discovered · Era {} · {}",
            roman(era + 1),
            legatum_core::data::era_name(era + 1)
        ),
        tech_name(tech).into(),
        "good",
    );
    let all = unlocks(view, tech, faction);
    let more = all.len().saturating_sub(ROWS);
    m.unlocks = all.into_iter().take(ROWS).map(|(_, u)| u).collect();
    if more > 0 {
        m.lines.push(format!("And {more} more in Research."));
    }
    let r = &view.research;
    let choose = r.current.is_none() && !r.available.is_empty();
    if let Some(next) = r.current {
        let turns = r.schedule.iter().find(|s| s.tech == next);
        let turns = match turns.and_then(|s| s.turns) {
            Some(1) => " · 1 turn".into(),
            Some(n) => format!(" · {n} turns"),
            None => String::new(),
        };
        m.lines
            .push(format!("Research continues: {}{turns}", tech_name(next)));
    } else if choose {
        m.lines.push("No research is set.".into());
    }
    // The first unlock some city can build now, shown where it is built.
    let first = r
        .unlocks
        .iter()
        .filter(|u| u.tech == tech)
        .find_map(|u| best_city(view, &u.item).map(|(city, ..)| (u, city)));
    if let Some((u, city)) = first {
        m.primary = format!("Show {}", u.name);
        m.action = Some("production");
        m.city = Some(city);
        m.later = Some("Later");
    } else if choose {
        m.primary = "Choose research".into();
        m.action = Some("research");
        m.later = Some("Later");
    }
    m.art = Some(era_art(world_era(view)));
    m
}
