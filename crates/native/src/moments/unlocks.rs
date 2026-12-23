//! A technology you finished (`app/src/celebrate/unlockCard.ts`, `UnlockPlate` in
//! `app/src/mobile/moments/PhoneMoment.tsx`): what it unlocks, the first three with their paintings, what research
//! carries on with, and the way to the city that can build the first unlock soonest.

use super::{Moment, MomentFigure, MomentUnlock, era_art, roman, world_era};
use crate::art::{Picture, benefits, item_picture};
use legatum_core::data::tech_name;
use legatum_core::research::TechUnlock;
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Faction, ProductionItem, TechId};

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

/// What `tech` gives you, the most worth wanting first, each with its painting.
fn unlocks(view: &PlayerView, tech: TechId, faction: Faction) -> Vec<MomentUnlock> {
    let paid_in = if faction == Faction::Egypt {
        "Food"
    } else {
        "Production"
    };
    let price = |u: &TechUnlock| match best_city(view, &u.item) {
        Some((_, city, cost, turns)) if turns > 0 => format!(
            "{cost} {paid_in} · {turns} {} in {city}",
            if turns == 1 { "turn" } else { "turns" }
        ),
        Some((_, _, cost, _)) => format!("{cost} {paid_in}"),
        None => format!("{} {paid_in}", u.cost),
    };
    benefits(&view.research.unlocks, tech, faction)
        .into_iter()
        .map(|b| MomentUnlock {
            picture: Picture {
                icon: b.unlock.map_or_else(
                    || "effect-insight".into(),
                    |u| item_picture(&u.item, faction).icon,
                ),
                art: b.art,
            },
            name: b.label,
            text: b
                .unlock
                .map(|u| u.locked_note.clone().unwrap_or_else(|| price(u))),
        })
        .collect()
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
    m.unlocks = all.into_iter().take(ROWS).collect();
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
    m.figure = r
        .unlocks
        .iter()
        .filter(|u| u.tech == tech)
        .find_map(|u| MomentFigure::of(&u.item, faction));
    m
}
