//! Every victory point your team gains, one plate each (`vpCards.ts`, and the `gain`s of `app/src/celebrate/moments.ts`):
//! what scored it, whether it can be lost, your new count, and the next point within reach. Your own world wonder says
//! its point on its reveal (`super::moments`).

use super::{
    Moment, MomentNext, MomentVp, and, cap, empire, empire_label, era_art, is_score_game, the,
    world_era, you,
};
use crate::session::production_page::turns_text;
use legatum_client::age_cards::{AgeCard, Status, age_cards, price_words};
use legatum_client::report::age_name;
use legatum_core::data::{VP_HOLD_TURNS, building_name, is_great_work};
use legatum_core::goals::{GoalKind, spec};
use legatum_core::objectives::Price;
use legatum_core::view::PlayerView;
use legatum_core::{BuildingKind, CityId, Event, Faction, PlayerId, ProductionItem};

const KEPT: &str = "Kept for good. Nobody can take it.";

/// A point that follows a city.
fn held_with(place: &str) -> String {
    format!("Held, not kept. Whoever takes {place} takes the points.")
}

/// A rival's original capital, with your own wonder in it when it scores more than 1 (`capitalHeldWith`). It says only
/// what you lose: the empire that founded it, or its teammate, scores nothing for taking it back.
fn capital_held_with(place: &str, vp: u32) -> String {
    let points = if vp > 1 { "both points" } else { "the point" };
    format!("Held, not kept. Lose {place} and you lose {points}.")
}

/// A world wonder's point stays with its builder.
fn wonder_held_with(city: &str) -> String {
    format!(
        "Hold {city} to keep the point. If a rival takes it, you lose the point and they gain nothing."
    )
}

/// A captured city's resistance, as the sentence after how it was taken; empty when there is none to tell.
fn idle(after: &PlayerView, city: CityId) -> String {
    let city = after.cities.iter().find(|c| c.id == city);
    match city.and_then(|c| c.detail.as_ref()).map(|d| d.resistance) {
        Some(n) if n > 0 => format!(
            " The city makes nothing for {}.",
            turns_text(n).replace(' ', "\u{a0}")
        ),
        _ => String::new(),
    }
}

/// The teammate `p` is, by name; None for yourself.
pub(super) fn mate(view: &PlayerView, p: PlayerId) -> Option<String> {
    if p == view.me {
        return None;
    }
    let player = view.players.iter().find(|x| x.id == p);
    Some(player.map_or("Your teammate".into(), |x| x.name.clone()))
}

/// The engine's "Gave up all its Iron for 30 turns" as a sentence about `who` (`howSentence`); None is you.
fn how_sentence(how: &str, who: Option<&str>) -> String {
    let how = how.trim().trim_end_matches('.');
    let name = who.map_or("You".to_string(), cap);
    if how.is_empty() {
        return format!("{name} scored it.");
    }
    let text = match who {
        Some(_) => how.to_string(),
        None => {
            let yours = how.split(' ').map(|w| if w == "its" { "your" } else { w });
            yours.collect::<Vec<_>>().join(" ")
        }
    };
    // "12 people left your largest city" already has its subject.
    if text.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("{text}.");
    }
    let mut letters = text.chars();
    let first: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_lowercase)
        .collect();
    format!("{name} {first}{}.", letters.as_str())
}

struct Gain {
    event: usize,
    who: PlayerId,
    vp: u32,
    title: String,
    how: String,
    keep: String,
    /// Your own wonder's: its reveal tells it.
    told: bool,
}

/// The first name of a goal's own city, and the words for who gained it (the `FactionGoalCompleted` case).
fn goal(
    after: &PlayerView,
    events: &[Event],
    player: PlayerId,
    faction: Faction,
    again: bool,
) -> (String, String, String) {
    let who = mate(after, player).unwrap_or("You".into());
    let city = |id: CityId| after.cities.iter().find(|c| c.id == id);
    let taken = |id: CityId| {
        events.iter().any(
            |e| matches!(e, Event::CityCaptured { city, to, .. } if *city == id && *to == player),
        )
    };
    let live = "Held, not kept. The points are lost if the goal stops being met.";
    let words = |title: &str, how: String, keep: String| (title.to_string(), how, keep);
    match faction {
        Faction::Rome | Faction::Egypt => {
            let rome = faction == Faction::Rome;
            let sites = if rome {
                &after.colonias
            } else {
                &after.royal_tombs
            };
            let site = sites.iter().find(|g| g.holder == player);
            let name = site.map(|g| g.name.as_str());
            let place = name.unwrap_or("its city");
            let title = if rome {
                "Colonia Victrix"
            } else {
                "Royal Tomb"
            };
            if let Some(g) = site.filter(|g| taken(g.city)) {
                let idle = idle(after, g.city);
                let how = format!("{who} took {place}, where the {title} stands.{idle}");
                return words(title, how, held_with(place));
            }
            if rome {
                let at = name.map_or(String::new(), |n| format!(" at {n}"));
                let how = format!("{who} founded the Colonia Victrix{at}.");
                return words(title, how, held_with(name.unwrap_or("it")));
            }
            let at = name.map_or(String::new(), |n| format!(" in {n}"));
            let how = format!("{who} finished the Royal Tomb{at}.");
            words("The Royal Tomb", how, held_with(place))
        }
        Faction::Mongols => {
            let hall = after.courier_halls.iter().find(|h| h.holder == player);
            let name = hall.and_then(|h| city(h.city)).map(|c| c.name.as_str());
            let at = name.map_or(String::new(), |n| format!(" in {n}"));
            let from = events.iter().find_map(|e| match e {
                Event::FactionGoalLost {
                    player,
                    faction: Faction::Mongols,
                    ..
                } => Some(*player),
                _ => None,
            });
            let (title, verb) = match from {
                Some(p) if p != player => ("Yam Relay Station", "took"),
                Some(_) => ("Yam Relay Station", "rebuilt"),
                None if again => ("Yam Relay Station", "rebuilt"),
                None => ("The Yam Network", "built"),
            };
            let idle = match hall {
                Some(h) if verb == "took" => idle(after, h.city),
                _ => String::new(),
            };
            let how = format!("{who} {verb} the Yam Relay Station{at}.{idle}");
            words(title, how, held_with(name.unwrap_or("its city")))
        }
        _ => {
            let name = match faction {
                Faction::Switzerland => "The Reserve",
                Faction::India => "The Imperial Diwan",
                Faction::Byzantium => "The Walls of Constantinople",
                Faction::Germany => "Ruhr Foundries",
                Faction::Celts => "Raise the Warbands",
                Faction::Sparta => "Honour the Veterans",
                Faction::Athens => "Share the Learning",
                Faction::Russia => "Scorched Earth",
                Faction::Inca => "The Imperial Granaries",
                _ => "The New Fire",
            };
            if again {
                return words(
                    name,
                    format!("{who} met the faction goal again."),
                    live.into(),
                );
            }
            match faction {
                Faction::Byzantium => words(
                    name,
                    format!("{who} built the Walls of Constantinople."),
                    "Held, not kept. The points are lost if the city is captured.".into(),
                ),
                Faction::Sparta => words(
                    name,
                    format!("{who} retired three veterans with honour."),
                    KEPT.into(),
                ),
                Faction::India => words(
                    name,
                    format!("{who} built the Imperial Diwan."),
                    held_with("its city"),
                ),
                Faction::Celts => words(
                    "The warbands gather",
                    format!("{who} raised a warband camp by every city."),
                    "Held, not kept. A rival that clears a camp takes the points away.".into(),
                ),
                _ => {
                    let kept = spec(faction).kind == GoalKind::Permanent;
                    let keep = if kept { KEPT } else { live };
                    words(
                        name,
                        format!("{who} completed the faction goal: {name}."),
                        keep.into(),
                    )
                }
            }
        }
    }
}

fn gains(before: &PlayerView, after: &PlayerView, events: &[Event]) -> Vec<Gain> {
    let ours = |p: PlayerId| !p.is_barbarian() && after.team_of(p) == after.team;
    let city = |id: CityId| {
        let known = after.cities.iter().chain(&before.cities);
        known.into_iter().find(|c| c.id == id)
    };
    let site = |building: BuildingKind| {
        let mut marks = after.tiles.iter().filter_map(|t| t.landmark.as_ref());
        marks.find(|l| l.building == building).map(|l| l.city)
    };
    let name = |id: Option<CityId>| {
        id.and_then(city)
            .map_or("its city".to_string(), |c| c.name.clone())
    };
    // The wonders that came back to `p` with the city `at`.
    let regained = |p: PlayerId, at: CityId| -> Vec<(BuildingKind, u32)> {
        let back = events.iter().filter_map(|e| match e {
            Event::GreatWorkCompleted {
                player,
                building,
                vp,
                again: true,
                ..
            } if *player == p && site(*building) == Some(at) => Some((*building, *vp)),
            _ => None,
        });
        back.collect()
    };
    let mut out = Vec::new();
    for (event, e) in events.iter().enumerate() {
        let gain = match e {
            Event::EraObjectiveScored {
                player,
                era,
                slot,
                objective,
                vp,
                how,
            } if ours(*player) => {
                let age = after.eras.iter().find(|x| x.era == *era);
                let card = age.and_then(|x| x.objectives.iter().find(|o| o.slot == *slot));
                let title = card.map(|c| c.name.clone()).filter(|n| !n.is_empty());
                let title = title.unwrap_or_else(|| {
                    objective
                        .split(':')
                        .next()
                        .unwrap_or_default()
                        .trim()
                        .to_string()
                });
                let of = age.map_or("Age card".into(), |x| format!("{} card", age_name(&x.name)));
                let how = how_sentence(how, mate(after, *player).as_deref());
                (
                    *player,
                    u32::from(*vp),
                    title,
                    format!("{of}. {how}"),
                    KEPT.to_string(),
                )
            }
            Event::FactionGoalCompleted {
                player,
                faction,
                vp,
                again,
            } if ours(*player) => {
                let (title, how, keep) = goal(after, events, *player, *faction, *again);
                (*player, *vp, title, how, keep)
            }
            Event::CapitalTaken {
                captor,
                capital,
                name,
            } if ours(*captor) => {
                let victim = events.iter().find_map(|x| match x {
                    Event::CityCaptured { city, from, .. }
                    | Event::CityRazed { city, from, .. }
                        if city == capital =>
                    {
                        Some(*from)
                    }
                    _ => None,
                });
                let victim = victim.or(city(*capital).and_then(|c| c.original_capital_of));
                let from = victim.map_or(", a rival’s original capital".into(), |p| {
                    format!(", the original capital of {}", empire(after, p))
                });
                let works = regained(*captor, *capital);
                let with: Vec<String> = works.iter().map(|w| the(building_name(w.0))).collect();
                let with = match with.is_empty() {
                    true => String::new(),
                    false => format!(", with {}", and(&with)),
                };
                let who = mate(after, *captor).unwrap_or("You".into());
                let idle = idle(after, *capital);
                let vp = 1 + works.iter().map(|w| w.1).sum::<u32>();
                (
                    *captor,
                    vp,
                    name.clone(),
                    format!("{who} took {name}{from}{with}.{idle}"),
                    capital_held_with(name, vp),
                )
            }
            Event::GreatWorkCompleted {
                player,
                building,
                vp,
                again,
                ..
            } if ours(*player) => {
                let at = site(*building);
                let who = mate(after, *player);
                let you = who.is_none();
                let who = who.unwrap_or("You".into());
                let wonder = the(building_name(*building));
                let place = name(at);
                let took = |x: &Event, capital: bool| match x {
                    Event::CapitalTaken {
                        captor, capital: c, ..
                    } => capital && captor == player && Some(*c) == at,
                    Event::CityCaptured { city, to, .. } => {
                        !capital && to == player && Some(*city) == at
                    }
                    _ => false,
                };
                let how = if !again {
                    format!("{who} built {wonder} in {place}.")
                } else if events.iter().any(|x| took(x, true)) {
                    // The capital's own plate has said it.
                    continue;
                } else if events.iter().any(|x| took(x, false)) {
                    let idle = at.map_or(String::new(), |c| idle(after, c));
                    format!("{who} regained {place}, where {wonder} stands.{idle}")
                } else {
                    format!(
                        "{who} {} {wonder} again.",
                        if you { "hold" } else { "holds" }
                    )
                };
                let title = building_name(*building).to_string();
                (*player, *vp, title, how, wonder_held_with(&place))
            }
            _ => continue,
        };
        let (who, vp, title, how, keep) = gain;
        let told = matches!(e, Event::GreatWorkCompleted { again: false, building, .. }
            if who == after.me && revealed(events, who, *building));
        out.push(Gain {
            event,
            who,
            vp,
            title,
            how,
            keep,
            told,
        });
    }
    out.retain(|g| g.vp > 0);
    out
}

/// This turn completes `p`'s world wonder in one of their cities, which its reveal shows.
fn revealed(events: &[Event], p: PlayerId, building: BuildingKind) -> bool {
    is_great_work(building)
        && events.iter().any(|e| {
            matches!(e, Event::ProductionCompleted { owner, item: ProductionItem::Wonder { building: b, .. }, .. }
                if *owner == p && *b == building)
        })
}

fn team_vp(view: &PlayerView) -> u32 {
    view.standings
        .iter()
        .find(|s| s.team == view.team)
        .map_or(0, |s| s.vp)
}

/// Where you stand with an unpaid Age card, in a few words (`cardStatus`).
fn status(view: &PlayerView, c: &AgeCard) -> String {
    match (c.status, &c.price) {
        (Status::Met, _) => "Met: it scores when the turn ends".into(),
        (Status::Paying, Some(price)) => format!("{} of {} paid", c.current, price_words(price)),
        (_, _) if !c.paid && c.target > 1 => {
            format!("{} of {} captured", c.current.min(c.target), c.target)
        }
        (_, _) if !c.paid => "Not captured yet".into(),
        (Status::Ready, _) => "Ready to pay".into(),
        (_, Some(Price::Gold { amount })) => {
            format!("You have {} of {amount} Gold", view.economy.gold.max(0))
        }
        _ => match &c.blocker {
            Some(b) => b.trim_end_matches('.').to_string(),
            None => "Not ready yet".into(),
        },
    }
}

/// The next point within reach (`vpNext`): an Age card ready to pay, else the one closest to its price, else a rival's
/// original capital.
fn next(view: &PlayerView) -> Option<MomentNext> {
    let near = |c: &AgeCard| -> u32 {
        match (c.status, &c.price) {
            (Status::Ready | Status::Met, _) => 2000,
            (_, Some(Price::Gold { amount })) => {
                let gold = u64::from(view.economy.gold.max(0) as u32);
                (gold * 1000 / u64::from((*amount).max(1))).min(1000) as u32
            }
            _ if c.target > 0 => (c.current * 900 / c.target).min(900),
            _ => 0,
        }
    };
    let mut cards = age_cards(view, &[]);
    cards.retain(|c| c.status != Status::Scored);
    cards.sort_by_key(|c| (std::cmp::Reverse(near(c)), c.era));
    if let Some(c) = cards.first() {
        return Some(MomentNext {
            title: c.name.clone(),
            text: format!("{} card · {}", c.age, status(view, c)),
            worth: format!("{} VP", c.vp),
        });
    }
    let me = view.players.iter().find(|p| p.id == view.me)?;
    let rivals = view.players.iter().filter(|p| p.team != view.team).count();
    if rivals <= me.capitals_taken.len() {
        return None;
    }
    let mine: Vec<_> = view.cities.iter().filter(|c| c.owner == view.me).collect();
    let near = view
        .cities
        .iter()
        .filter(|c| view.team_of(c.owner) != view.team)
        .filter_map(|c| {
            Some((
                c,
                c.original_capital_of
                    .filter(|p| view.team_of(*p) != view.team)?,
            ))
        })
        .filter_map(|(c, of)| {
            let from = mine.iter().min_by_key(|m| m.pos.distance(c.pos))?;
            Some((from.pos.distance(c.pos), c, of, from))
        })
        .min_by_key(|(d, ..)| *d);
    let text = match near {
        Some((d, c, of, from)) => format!(
            "Nearest known: {} ({}), {d} {} from your city {}.",
            c.name,
            empire_label(view, of),
            if d == 1 { "tile" } else { "tiles" },
            from.name
        ),
        None => "No rival capital on your map yet: explore to find them.".into(),
    };
    Some(MomentNext {
        title: "Take a rival’s original capital".into(),
        text: format!("Rival capitals · {text}"),
        worth: "1 VP each".into(),
    })
}

/// One plate for each gain, counting up to your team's total; a rise that no event explains still gets one.
pub(super) fn points(before: &PlayerView, after: &PlayerView, events: &[Event]) -> Vec<Moment> {
    let mut all = gains(before, after, events);
    let explained: u32 = all.iter().map(|g| g.vp).sum();
    if before.turn < after.turn && before.team == after.team {
        let rose = team_vp(after).saturating_sub(team_vp(before) + explained);
        if rose > 0 {
            all.push(Gain {
                event: events.len(),
                who: after.me,
                vp: rose,
                title: "VP scored".into(),
                how: "Your score rose this turn. The Victory race lists every point you have."
                    .into(),
                keep: String::new(),
                told: false,
            });
        }
    }
    let standing = after.standings.iter().find(|s| s.team == after.team);
    let target = standing.map_or(10, |s| s.target);
    let mut total = team_vp(after);
    let mut out = Vec::new();
    all.sort_by_key(|g| g.event);
    for g in all.into_iter().rev() {
        let have = total;
        total = total.saturating_sub(g.vp);
        if g.told {
            continue;
        }
        let mut m = Moment::new("vp", "VP scored".into(), g.title, "good");
        if let Some(mate) = mate(after, g.who) {
            m.kicker = format!("VP scored · {mate}");
        }
        m.lines = vec![g.how];
        if !g.keep.is_empty() {
            m.lines.push(g.keep);
        }
        if have >= target {
            let holds = if you(after) == "You" {
                "You hold"
            } else {
                "Your team holds"
            };
            let left = standing.and_then(|s| s.victory_hold.as_ref());
            let left = left.map_or(0, |h| h.turns_needed.saturating_sub(h.turns_held));
            m.lines.push(match left {
                0 => format!("{holds} {target} VP. Keep it to win."),
                1 => format!("{holds} {target} VP. Keep it for 1 more turn to win."),
                n => format!(
                    "{holds} {target} VP. Keep it for {} more turns to win.",
                    n.min(VP_HOLD_TURNS)
                ),
            });
        }
        m.vp = Some(MomentVp {
            have,
            target,
            fresh: 0,
            gained: g.vp,
            score: is_score_game(after).then_some(g.vp * legatum_core::scoring::SCORE_PER_VP),
            who: you(after),
        });
        m.next = next(after);
        m.art = Some(era_art(world_era(after)));
        out.push(m);
    }
    out.reverse();
    out
}
