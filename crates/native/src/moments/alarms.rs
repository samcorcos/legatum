//! The alarms nobody may miss (`app/src/celebrate/alarms.ts`, `app/src/mobile/pages/race/AlarmPlate.tsx`): a war
//! declared on you, an attack on your ally that brings you into its war, a treaty broken against you and an Alliance's
//! end. They come before the turn's other moments, a war first.

use super::meetings::our_places;
use super::{
    Moment, MomentArmy, MomentFact, cap, empire_army, era_art, the_teams_named, unmet, world_era,
};
use legatum_client::city::bearing;
use legatum_client::diplomacy::{empire_name, plural_name, verb_for};
use legatum_client::pickers::unit_name;
use legatum_client::report::{ReportLine, format_events, plural_unit, with_the};
use legatum_core::diplomacy::RelationState;
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::view::PlayerView;
use legatum_core::{Event, Hex, TeamId, UnitKind};

/// A war on you: who, the turn it starts, the ally whose war they joined if it is not their own, and its event (None
/// for one declared on a turn this phone missed).
struct War {
    team: TeamId,
    turn: u32,
    joined: Option<TeamId>,
    event: Option<usize>,
}

/// An empire by its label, for a row or a verb: never one this seat has not met.
fn name(view: &PlayerView, team: TeamId) -> String {
    if unmet(view, team) {
        "an unknown empire".into()
    } else {
        empire_name(view, team)
    }
}

/// An empire as a sentence names it: "the Mongols", "Rome".
fn the(view: &PlayerView, team: TeamId) -> String {
    with_the(&name(view, team))
}

fn other(a: TeamId, b: TeamId, me: TeamId) -> Option<TeamId> {
    match me {
        m if m == a => Some(b),
        m if m == b => Some(a),
        _ => None,
    }
}

/// The turn's alarms, most serious first. An empire that fell this turn raises none, and neither does anything once
/// you are out or the game is over.
pub(super) fn alarms(before: &PlayerView, after: &PlayerView, events: &[Event]) -> Vec<Moment> {
    let me = after.team;
    let mine_alive = after.players.iter().any(|p| p.id == after.me && p.alive);
    if after.finished || !mine_alive {
        return Vec::new();
    }
    let stands = |team: TeamId| after.players.iter().any(|p| p.team == team && p.alive);
    let mut wars: Vec<War> = Vec::new();
    // An ally of yours that was attacked, its attacker, and the event.
    let mut defended: Vec<(TeamId, TeamId, usize)> = Vec::new();
    // Who broke a treaty with you: whether it was an Alliance, and the event whose line tells it.
    let mut breaches: Vec<(TeamId, bool, usize)> = Vec::new();
    let mut ended: Vec<(TeamId, u32, usize)> = Vec::new();
    for (i, e) in events.iter().enumerate() {
        match e {
            Event::WarDeclared { relation: r }
                if (r.a == me || r.b == me) && !r.declarers.contains(&me) =>
            {
                for team in &r.declarers {
                    if !wars.iter().any(|w| w.team == *team) {
                        wars.push(War {
                            team: *team,
                            turn: r.effective_turn,
                            joined: None,
                            event: Some(i),
                        });
                    }
                }
            }
            Event::WarJoined {
                relation: r,
                team,
                ally,
            } => {
                let enemy = if r.a == *team { r.b } else { r.a };
                if enemy == me {
                    if !wars.iter().any(|w| w.team == *team) {
                        wars.push(War {
                            team: *team,
                            turn: r.effective_turn,
                            joined: Some(*ally),
                            event: Some(i),
                        });
                    }
                } else if *team == me && r.declarers.contains(&enemy) {
                    defended.push((*ally, enemy, i));
                }
            }
            Event::TreatyBreached { by, with, .. } if *with == me => breaches.push((*by, true, i)),
            Event::AllianceBetrayed { betrayal: b } if b.against == me => {
                // A paid early exit has told it already.
                if breaches.iter().any(|(by, ..)| *by == b.by) {
                    continue;
                }
                let allied = before
                    .diplomacy
                    .relations
                    .iter()
                    .any(|r| r.state == RelationState::Alliance && r.between(me, b.by))
                    || events.iter().any(|x| {
                        matches!(x, Event::TreatyEnded { a, b: c, .. } if other(*a, *c, me) == Some(b.by))
                    });
                breaches.push((b.by, allied, i));
            }
            Event::TreatyEnded {
                a,
                b,
                effective_turn,
                ..
            } => {
                if let Some(team) = other(*a, *b, me) {
                    ended.push((team, *effective_turn, i));
                }
            }
            _ => {}
        }
    }
    // Online, a turn can resolve while this phone is away: its war is in the new view, and in no event.
    if before.turn < after.turn {
        for r in &after.diplomacy.relations {
            let Some(team) = other(r.a, r.b, me).filter(|t| r.declarers.contains(t)) else {
                continue;
            };
            let old = &before.diplomacy.relations;
            if r.state == RelationState::War
                && !r.declarers.contains(&me)
                && !old
                    .iter()
                    .any(|r| r.state == RelationState::War && r.between(me, team))
                && !wars.iter().any(|w| w.team == team)
                && !defended.iter().any(|(_, enemy, _)| *enemy == team)
            {
                wars.push(War {
                    team,
                    turn: r.effective_turn,
                    joined: None,
                    event: None,
                });
            }
        }
    }
    wars.retain(|w| stands(w.team));
    defended.retain(|(ally, enemy, _)| stands(*ally) && stands(*enemy));
    breaches.retain(|(team, ..)| stands(*team));
    ended.retain(|(team, ..)| stands(*team));
    if wars.is_empty() && defended.is_empty() && breaches.is_empty() && ended.is_empty() {
        return Vec::new();
    }
    // Each alarm's sentence is the turn report's own, so a rule reads the same everywhere.
    let seen: Vec<VisibleEvent> = events.iter().cloned().map(VisibleEvent::Complete).collect();
    let lines = format_events(Some(before), after, &seen);
    let line = |i: usize| lines.iter().find(|l| l.event == Some(i));

    let mut out = Vec::new();
    for coalition in war_groups(after, events, wars) {
        out.push(war_alarm(after, &coalition, line));
    }
    for (ally, enemy, i) in defended {
        let mut m = plate(
            after,
            "ally_war",
            "Your ally is attacked",
            format!(
                "{} attacked {}, your ally, and you are at War with them too",
                cap(&the(after, enemy)),
                the(after, ally)
            ),
            enemy,
        );
        m.facts
            .extend(line(i).map(|l| MomentFact::new("ui-alert", "bad", l.text.clone())));
        m.facts.push(MomentFact::new(
            "fortify",
            "neutral",
            "Allies defend each other at once.".into(),
        ));
        out.push(m);
    }
    // A breach that ended an Alliance is told on that Alliance's plate.
    for (team, allied, i) in &breaches {
        if ended.iter().any(|(t, ..)| t == team) {
            continue;
        }
        let who = cap(&the(after, *team));
        let breaks = verb_for(&name(after, *team), "break");
        let title = if *allied {
            format!(
                "{who} {breaks} {} Alliance with you",
                if breaks == "break" { "their" } else { "its" }
            )
        } else {
            format!("{who} betrayed you")
        };
        let mut m = plate(after, "breach", "A treaty broken", title, *team);
        m.facts
            .extend(line(*i).map(|l| MomentFact::new("ui-alert", "bad", l.text.clone())));
        out.push(m);
    }
    for (team, turn, i) in ended {
        let mut m = plate(
            after,
            "alliance_ended",
            "Alliance ended",
            format!("Alliance ended with {}", the(after, team)),
            team,
        );
        let broke = breaches.iter().find(|(t, ..)| *t == team);
        // Leaving it yourself is no loss.
        if broke.is_none() && !line(i).is_some_and(|l| l.tone == legatum_client::report::Tone::Bad)
        {
            m.tone = "neutral";
        }
        m.facts.extend(
            broke
                .and_then(|(_, _, i)| line(*i))
                .map(|l| MomentFact::new("ui-alert", "bad", l.text.clone())),
        );
        m.facts.push(MomentFact::new(
            "fortify",
            "neutral",
            format!("Both teams return to Peace from turn {turn}, unless a separate War began."),
        ));
        m.facts.push(MomentFact::new(
            "fortify",
            "neutral",
            "Shared sight and border passage stop unless a separate treaty grants them.".into(),
        ));
        out.push(m);
    }
    out
}

/// One plate a war; the wars of a coalition that launched on you this turn share one, and an ally that joins a war
/// shares the plate of the empire it joined.
fn war_groups(after: &PlayerView, events: &[Event], wars: Vec<War>) -> Vec<Vec<War>> {
    use legatum_core::diplomacy::pact::PactChange;
    let launched = events.iter().any(|e| {
        matches!(e, Event::Coalition { target, change: PactChange::Launched { .. }, .. } if *target == after.team)
    });
    let member = |w: &War| {
        launched
            && after
                .diplomacy
                .pact
                .as_ref()
                .is_none_or(|p| p.target != after.team || p.members.contains(&w.team))
    };
    let (mut together, alone): (Vec<War>, Vec<War>) = wars.into_iter().partition(member);
    let mut out = Vec::new();
    if together.len() > 1 {
        out.push(std::mem::take(&mut together));
    }
    let (joined, own): (Vec<War>, Vec<War>) = together
        .into_iter()
        .chain(alone)
        .partition(|w| w.joined.is_some());
    out.extend(own.into_iter().map(|w| vec![w]));
    for w in joined {
        let with = |group: &&mut Vec<War>| group.iter().any(|x| Some(x.team) == w.joined);
        match out.iter_mut().find(with) {
            Some(group) => group.push(w),
            None => out.push(vec![w]),
        }
    }
    out
}

fn war_alarm<'a>(
    after: &PlayerView,
    wars: &[War],
    line: impl Fn(usize) -> Option<&'a ReportLine>,
) -> Moment {
    let first = &wars[0];
    // The verb goes by the bare label: `verb_for` doesn't know "the".
    let label = name(after, first.team);
    let who = cap(&the(after, first.team));
    let told = first.event.and_then(&line).map_or("", |l| l.text.as_str());
    // "The Inca allied with Rome and joined its war against you" is a headline of its own.
    let allied_first = first.joined.is_some() && told.contains(" allied with ");
    let teams: Vec<TeamId> = wars.iter().map(|w| w.team).collect();
    let title = if wars.len() > 1 && wars[1..].iter().all(|w| w.joined.is_some()) {
        let joined = the_teams_named(after, &teams[1..]);
        let one = teams.len() == 2 && !plural_name(&name(after, teams[1]));
        format!(
            "{who} {} War on you, and {joined} {} them",
            verb_for(&label, "declare"),
            if one { "joins" } else { "join" }
        )
    } else if wars.len() > 1 {
        // The Army points rows name its members: all of them up here would push those rows off a small phone.
        "The coalition declares War on you".into()
    } else if allied_first {
        told.split(" · started turn ").next().unwrap_or(told).into()
    } else if first.joined.is_some() {
        format!("{who} {} the war against you", verb_for(&label, "join"))
    } else {
        format!("{who} {} War on you", verb_for(&label, "declare"))
    };
    let mut m = plate(after, "war", "Declaration of war", title, first.team);
    m.facts.push(MomentFact::new(
        "ui-alert",
        "bad",
        if first.turn < after.turn {
            "War is in effect now.".into()
        } else {
            format!(
                "War is in effect from turn {}, the turn you are planning.",
                first.turn
            )
        },
    ));
    // The army you can see, the nearest force first; with none, the map shows their nearest city.
    let (at, force) = threat(after, first.team);
    if let Some(force) = force {
        m.facts.push(MomentFact::new("unit-spearman", "bad", force));
    }
    // The report's line when it says more than the headline: who they attacked, and where.
    if !told.is_empty()
        && !allied_first
        && !told.ends_with("declared war on you")
        && !told.starts_with("War: ")
    {
        m.facts
            .push(MomentFact::new("ui-alert", "bad", told.to_string()));
    }
    for w in wars {
        let allies: Vec<TeamId> = after
            .diplomacy
            .relations
            .iter()
            .filter(|r| r.state == RelationState::Alliance)
            .filter_map(|r| other(r.a, r.b, w.team))
            .filter(|t| *t != after.team && !wars.iter().any(|w| w.team == *t))
            .collect();
        if !allies.is_empty() {
            m.facts.push(MomentFact::new(
                "fortify",
                "neutral",
                format!(
                    "Allied with {}, who may be called to join their war.",
                    the_teams_named(after, &allies)
                ),
            ));
        }
    }
    m.facts.truncate(4);
    if let Some(at) = at {
        m.at = Some(at);
        m.primary = "Show on map".into();
        m.action = Some("show");
    }
    m.army = std::iter::once((after.team, "You".to_string()))
        .chain(wars.iter().map(|w| (w.team, name(after, w.team))))
        .map(|(team, name)| MomentArmy {
            name,
            points: empire_army(after, team),
            mine: team == after.team,
        })
        .collect();
    m
}

fn plate(
    view: &PlayerView,
    kind: &'static str,
    kicker: &str,
    title: String,
    team: TeamId,
) -> Moment {
    let mut m = Moment::new(kind, kicker.into(), title, "bad");
    m.people = view
        .players
        .iter()
        .find(|p| p.team == team)
        .filter(|_| !unmet(view, team))
        .map(|p| format!("{:?}", p.faction));
    m.art = Some(era_art(world_era(view)));
    m.team = Some(team);
    m.later = Some("Diplomacy");
    m.later_action = Some("diplomacy");
    m
}

/// `threatFrom`: their units in sight, Scouts last, as "5 Pikemen, 1 Scout · Nearest: Pikeman, 3 tiles NE of Bern",
/// and where to look: the nearest, else their nearest city.
fn threat(view: &PlayerView, team: TeamId) -> (Option<Hex>, Option<String>) {
    let ours = our_places(view);
    let nearest = |at: Hex| {
        ours.iter()
            .map(|(from, place)| (from.distance(at), *from, place))
            .min_by_key(|(tiles, ..)| *tiles)
    };
    let tiles = |at: Hex| nearest(at).map_or(0, |(tiles, ..)| tiles);
    let mut units: Vec<_> = view
        .units
        .iter()
        .filter(|u| view.team_of(u.owner) == team && u.military)
        .collect();
    units.sort_by_key(|u| (u.kind == UnitKind::Scout, tiles(u.pos)));
    let Some(first) = units.first() else {
        let city = view
            .cities
            .iter()
            .filter(|c| view.team_of(c.owner) == team)
            .min_by_key(|c| tiles(c.pos));
        return (city.map(|c| c.pos), None);
    };
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for u in &units {
        let name = unit_name(view, u.owner, u.kind);
        match counts.iter_mut().find(|(n, _)| *n == name) {
            Some((_, n)) => *n += 1,
            None => counts.push((name, 1)),
        }
    }
    let force: Vec<String> = counts
        .iter()
        .map(|(name, n)| match n {
            1 => format!("1 {name}"),
            n => format!("{n} {}", plural_unit(name)),
        })
        .collect();
    let mut text = force.join(", ");
    if let Some((tiles, from, place)) = nearest(first.pos) {
        let lead = unit_name(view, first.owner, first.kind);
        text.push_str(&match tiles {
            0 => format!(" · Nearest: {lead}, at {place}"),
            1 => format!(
                " · Nearest: {lead}, 1 tile {} of {place}",
                bearing(from, first.pos)
            ),
            n => format!(
                " · Nearest: {lead}, {n} tiles {} of {place}",
                bearing(from, first.pos)
            ),
        });
    }
    (Some(first.pos), Some(text))
}
