//! Every victory point your team gains, one plate each (`vpCards.ts`, and the `gain`s of `app/src/celebrate/moments.ts`):
//! what scored it, whether it can be lost, your new count, and the next point within reach.

use super::{
    Moment, MomentNext, MomentVp, empire, empire_label, era_art, is_score_game, world_era, you,
};
use crate::session::production_page::turns_text;
use legatum_core::data::VP_HOLD_TURNS;
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Event, PlayerId};

/// A rival's original capital (`ownHeldWith`). It says only what you lose: a capital's founder scores nothing for
/// taking it back.
fn own_held_with(place: &str) -> String {
    format!("Held, not kept. Lose {place} and you lose the point.")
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

struct Gain {
    event: usize,
    who: PlayerId,
    vp: u32,
    title: String,
    how: String,
    keep: String,
}

fn gains(before: &PlayerView, after: &PlayerView, events: &[Event]) -> Vec<Gain> {
    let ours = |p: PlayerId| !p.is_barbarian() && after.team_of(p) == after.team;
    let city = |id: CityId| {
        let known = after.cities.iter().chain(&before.cities);
        known.into_iter().find(|c| c.id == id)
    };
    let mut out = Vec::new();
    for (event, e) in events.iter().enumerate() {
        let gain = match e {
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
                let who = mate(after, *captor).unwrap_or("You".into());
                let idle = idle(after, *capital);
                (
                    *captor,
                    1,
                    name.clone(),
                    format!("{who} took {name}{from}.{idle}"),
                    own_held_with(name),
                )
            }
            _ => continue,
        };
        let (who, vp, title, how, keep) = gain;
        out.push(Gain {
            event,
            who,
            vp,
            title,
            how,
            keep,
        });
    }
    out
}

fn team_vp(view: &PlayerView) -> u32 {
    view.standings
        .iter()
        .find(|s| s.team == view.team)
        .map_or(0, |s| s.vp)
}

/// The next point within reach (`vpNext`): a rival's original capital.
fn next(view: &PlayerView) -> Option<MomentNext> {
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
        title: if view.rule_experiments.limited_wars {
            "Keep a rival’s original capital at Peace"
        } else {
            "Take a rival’s original capital"
        }
        .into(),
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
