//! A technology you finished (`app/src/celebrate/unlockCard.ts`, `UnlockPlate` in
//! `app/src/mobile/moments/PhoneMoment.tsx`): what it unlocks, the first three with their paintings, what research
//! carries on with, and the way to the city that can build the first unlock soonest.

use super::{Moment, MomentFigure, MomentUnlock, era_art, roman, world_era};
use crate::art::{Benefit, Picture, benefits, item_picture};
use legatum_client::plan::research_chosen;
use legatum_core::data::tech_name_in;
use legatum_core::research::TechUnlock;
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Faction, ProductionItem, TechId};

/// The turn's technologies on one plate: one alone with what it unlocks, more as a row each.
pub(super) fn techs_moment(view: &PlayerView, techs: &[TechId]) -> Option<Moment> {
    let (first, rest) = techs.split_first()?;
    let mut m = tech_moment(view, *first);
    if rest.is_empty() {
        return Some(m);
    }
    let faction = view.faction_of(view.me);
    let shown = &techs[..techs.len().min(ROWS)];
    m.kicker = String::new();
    m.title = format!("{} technologies", techs.len());
    m.unlocks = shown.iter().map(|t| row(view, *t, faction)).collect();
    // What stands on it is in the first row: never something this people can no longer build.
    m.figure = buildable(view, *first, faction)
        .iter()
        .find_map(|b| b.unlock)
        .and_then(|u| MomentFigure::of(&u.item, faction));
    m.lines = research_line(view).into_iter().collect();
    let more = techs.len() - shown.len();
    if more > 0 {
        m.lines.push(format!(
            "{more} more {} in the turn report.",
            if more == 1 {
                "technology"
            } else {
                "technologies"
            }
        ));
    }
    // No one unlock leads the way for several technologies.
    if m.action == Some("production") {
        m.primary = "Continue".into();
        (m.action, m.city, m.later) = (None, None, None);
        if idle(view) {
            m.primary = "Choose research".into();
            m.action = Some("research");
            m.later = Some("Later");
        }
    }
    Some(m)
}

/// What `tech` gives this people, without what they cannot build.
fn buildable(view: &PlayerView, tech: TechId, faction: Faction) -> Vec<Benefit<'_>> {
    benefits(view.rule_experiments, &view.research.unlocks, tech, faction)
        .into_iter()
        .filter(|b| b.unlock.is_none_or(|u| u.locked_note.is_none()))
        .collect()
}

/// One technology of several: its first benefit in the Research page's words, and how many more there are. What this
/// people cannot build is left out of both.
fn row(view: &PlayerView, tech: TechId, faction: Faction) -> MomentUnlock {
    let gives = buildable(view, tech, faction);
    MomentUnlock {
        picture: gives.first().map_or_else(
            || Picture {
                icon: "milestone-six-techs".into(),
                art: None,
            },
            |b| picture(b, faction),
        ),
        name: tech_name_in(view.rule_experiments, tech).into(),
        text: gives.first().map(|b| match gives.len() - 1 {
            0 => b.line.clone(),
            more => format!("{} · {more} more", b.line),
        }),
    }
}

fn picture(b: &Benefit, faction: Faction) -> Picture {
    Picture {
        icon: b.unlock.map_or_else(
            || "effect-insight".into(),
            |u| item_picture(&u.item, faction).icon,
        ),
        art: b.art.clone(),
    }
}

/// Nothing is being researched, and something could be.
fn idle(view: &PlayerView) -> bool {
    view.research.current.is_none()
        && !research_chosen(view, &[])
        && !view.research.available.is_empty()
}

/// What research carries on with, or that nothing is set.
fn research_line(view: &PlayerView) -> Option<String> {
    let r = &view.research;
    let Some(next) = r.current else {
        if idle(view) {
            return Some("No research is set.".into());
        }
        // The goal fills the empty queue as the turn ends.
        return r
            .goal
            .map(|goal| format!("Heading for {}.", tech_name_in(view.rule_experiments, goal)));
    };
    let turns = r.schedule.iter().find(|s| s.tech == next);
    let turns = match turns.and_then(|s| s.turns) {
        Some(1) => " · 1 turn".into(),
        Some(n) => format!(" · {n} turns"),
        None => String::new(),
    };
    Some(format!(
        "Research continues: {}{turns}",
        tech_name_in(view.rule_experiments, next)
    ))
}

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
    let paid_in = legatum_client::city::cost_yield(Some(faction));
    let price = |u: &TechUnlock| match best_city(view, &u.item) {
        Some((_, city, cost, turns)) if turns > 0 => format!(
            "{cost} {paid_in} · {turns} {} in {city}",
            if turns == 1 { "turn" } else { "turns" }
        ),
        Some((_, _, cost, _)) => format!("{cost} {paid_in}"),
        None => format!("{} {paid_in}", u.cost),
    };
    benefits(view.rule_experiments, &view.research.unlocks, tech, faction)
        .into_iter()
        .map(|b| MomentUnlock {
            picture: picture(&b, faction),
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
        tech_name_in(view.rule_experiments, tech).into(),
        "good",
    );
    let all = unlocks(view, tech, faction);
    let more = all.len().saturating_sub(ROWS);
    m.unlocks = all.into_iter().take(ROWS).collect();
    if more > 0 {
        m.lines.push(format!("And {more} more in Research."));
    }
    m.lines.extend(research_line(view));
    let r = &view.research;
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
    } else if idle(view) {
        m.primary = "Choose research".into();
        m.action = Some("research");
        m.later = Some("Later");
    }
    m.art = Some(era_art(world_era(view)));
    // The first row that can be built, as on the web; a rule has nothing to stand there.
    m.figure = benefits(view.rule_experiments, &r.unlocks, tech, faction)
        .iter()
        .find_map(|b| b.unlock)
        .and_then(|u| MomentFigure::of(&u.item, faction));
    m
}
