//! The game report: the finished game's recorded history (`PlayerView::history`, present only once a game is over)
//! as the phone's report shows it, in three parts. Mirrors `app/src/postgame.ts` (names, words and counts) and the
//! three parts of `app/src/mobile/moments/GameReportPage.tsx`; parity in `app/src/postgame.wasm.test.ts`. Every
//! number is one the core recorded: this file only picks, sorts, counts and words them.

use crate::deals::thousands;
use crate::diplomacy::{empire_name, is_score_game, player_name, plural_people};
use crate::report::{cap, with_the};
use legatum_core::history::{Chronicle, EmpireHistory, GameHistory};
use legatum_core::view::PlayerView;
use legatum_core::{BuildingKind, Faction, PlayerId, TeamId};
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// "Your story" is at most this many lines.
const STORY: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GameReport {
    /// The winning team's total (yours after a draw), when that team is more than one empire.
    pub team_total: Option<TeamTotal>,
    /// Best first: the winner, then by score in a score game, then by VP.
    pub standings: Vec<Standing>,
    pub story: Vec<Entry>,
    pub measures: Vec<Measure>,
    /// Each empire that fought: its wars and the cities it took and lost.
    pub tallies: Vec<Tally>,
    /// The wars and the cities taken or razed, in order.
    pub battles: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TeamTotal {
    /// "Your team".
    pub name: String,
    /// "20 VP" or "Score 1,240".
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Standing {
    /// For its portrait.
    pub faction: Faction,
    pub name: String,
    /// "Won the game" or "Fell on turn 140".
    pub fate: Option<String>,
    /// "10 VP", or "Score 1,240" in a score game.
    pub value: String,
    /// `value` is a score, not VP.
    pub score: bool,
    /// On your team.
    pub mine: bool,
    pub alive: bool,
}

/// One line of the story or the battles.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub turn: u32,
    /// Its icon, by its web name (`Glyph`'s).
    pub icon: &'static str,
    pub text: String,
    /// "mine", "against" or "neutral".
    pub tone: &'static str,
    /// A gain of yours is "good" and a loss "bad"; the rest, a war you declared too, is "".
    pub mark: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Tally {
    /// For its portrait: an empire that fought no war has no tally, so a row's place says nothing.
    pub faction: Faction,
    pub name: String,
    /// "3 wars · 2 cities taken · 1 lost".
    pub text: String,
    pub mine: bool,
}

/// One measure's chart: every empire's line over the game, most at the end first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Measure {
    pub label: &'static str,
    pub icon: &'static str,
    /// What the numbers are, under the chart.
    pub note: String,
    pub first_turn: u32,
    pub last_turn: u32,
    /// The VP target, when the score did not decide the game. Only when every team is one empire: a team's target means
    /// nothing over the lines of single empires.
    pub target: Option<u32>,
    /// The chart's lowest (0 unless a treasury fell below it) and highest values, and how they are written.
    pub low: i64,
    pub high: i64,
    pub low_label: String,
    pub high_label: String,
    /// The chart in words, for VoiceOver.
    pub spoken: String,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    pub name: String,
    pub mine: bool,
    /// 0 is your own unbroken line; every other empire has a dash pattern of its own, the same on every measure.
    pub style: usize,
    /// The empire's ink, "#rrggbb".
    pub ink: String,
    /// One value a turn from the first, ending where the empire fell.
    pub values: Vec<i64>,
    /// Its value at the end of the game.
    pub last: String,
}

struct Empire {
    id: PlayerId,
    faction: Faction,
    team: TeamId,
    label: String,
    mine: bool,
    winner: bool,
    alive: bool,
    fell: Option<u32>,
    score: u32,
}

/// The report, or None while the game goes on or without a record of it. `ink` is an empire's colour on paper.
pub fn game_report(view: &PlayerView, ink: impl Fn(PlayerId) -> String) -> Option<GameReport> {
    let h = view.history.as_ref()?;
    let turns = u32::try_from(h.empires.first()?.vp.len()).ok()?;
    if turns == 0 {
        return None;
    }
    let last_turn = h.first_turn + turns - 1;
    let score_game = is_score_game(view);
    let empires = empires(view, h, last_turn, score_game);
    let mut timeline: Vec<Told> = h.chronicle.iter().map(|c| tell(c, view)).collect();
    if let Some(at) = winning_hold(&h.chronicle) {
        timeline[at].size = 0;
    }
    let value = |e: &Empire| match score_game {
        true => i64::from(e.score),
        false => last(series(h, e.id, |s| ints(&s.vp))),
    };
    let figure = |n: i64| match score_game {
        true => format!("Score {}", short(n)),
        false => format!("{} VP", short(n)),
    };
    let first = view.winner.unwrap_or(view.team);
    let side: Vec<&Empire> = empires.iter().filter(|e| e.team == first).collect();
    Some(GameReport {
        team_total: (side.len() > 1).then(|| {
            let total = side.iter().map(|e| value(e)).sum();
            TeamTotal {
                name: team_of(view, first),
                value: figure(total),
            }
        }),
        standings: empires
            .iter()
            .map(|e| Standing {
                faction: e.faction,
                name: e.label.clone(),
                fate: match e.fell {
                    _ if e.winner => Some("Won the game".into()),
                    fell => fell.map(|turn| format!("Fell on turn {turn}")),
                },
                value: figure(value(e)),
                score: score_game,
                mine: e.mine,
                alive: e.alive,
            })
            .collect(),
        story: story(&h.chronicle, &timeline),
        measures: measures(view, h, &empires, last_turn, ink),
        tallies: empires.iter().filter_map(|e| tally(e, h)).collect(),
        battles: timeline
            .into_iter()
            .filter(|t| t.battle)
            // The page's own two marks (TS `pg.markers`): a war, or a city.
            .map(|t| Entry {
                icon: match t.entry.icon {
                    "unit-spearman" => "ui-tally-battle",
                    _ => "ui-tally-city",
                },
                ..t.entry
            })
            .collect(),
    })
}

fn empires(view: &PlayerView, h: &GameHistory, last_turn: u32, score_game: bool) -> Vec<Empire> {
    let mut fell = BTreeMap::new();
    for c in &h.chronicle {
        if let Chronicle::Eliminated { turn, player } = c {
            fell.entry(*player).or_insert(*turn);
        }
    }
    let mut empires: Vec<Empire> = view
        .players
        .iter()
        .map(|p| Empire {
            id: p.id,
            faction: p.faction,
            team: p.team,
            label: name_of(view, p.id),
            mine: p.team == view.team,
            winner: view.winner == Some(p.team),
            alive: p.alive,
            fell: fell.get(&p.id).copied().or((!p.alive).then_some(last_turn)),
            score: p.score.iter().map(|(_, _, points)| points).sum(),
        })
        .collect();
    empires.sort_by_key(|e| {
        let population = if score_game {
            last(series(h, e.id, |s| ints(&s.population)))
        } else {
            0
        };
        Reverse((
            e.winner,
            e.score,
            last(series(h, e.id, |s| ints(&s.vp))),
            population,
            e.alive,
            Reverse(e.id),
        ))
    });
    empires
}

/// Each measure's label, icon, note and series, in the switcher's order (TS `METRICS`, `GROWTH_METRICS`).
type Series = fn(&EmpireHistory) -> Vec<i64>;
const MEASURES: [(&str, &str, &str, Series); 9] = [
    ("VP", "vp", "VP at the end of each turn", |s| ints(&s.vp)),
    (
        "Cities",
        "city",
        "Cities held at the end of each turn",
        |s| ints(&s.cities),
    ),
    (
        "Territory",
        "improvement-pasture",
        "Tiles owned at the end of each turn",
        |s| ints(&s.territory),
    ),
    (
        "Population",
        "title-most-populous",
        "Population of all cities",
        |s| ints(&s.population),
    ),
    (
        "Production",
        "yield-production",
        "Production made by all cities each turn",
        |s| ints(&s.production),
    ),
    (
        "Science",
        "yield-science",
        "Science produced each turn",
        |s| ints(&s.science),
    ),
    (
        "Technologies",
        "title-most-advanced",
        "Technologies known at the end of each turn",
        |s| ints(&s.techs),
    ),
    (
        "Gold",
        "yield-gold",
        "Gold in the treasury at the end of each turn",
        |s| ints(&s.gold),
    ),
    (
        "Army points",
        "title-strongest-army",
        "Army points at the end of each turn",
        |s| ints(&s.army),
    ),
];

fn measures(
    view: &PlayerView,
    h: &GameHistory,
    empires: &[Empire],
    last_turn: u32,
    ink: impl Fn(PlayerId) -> String,
) -> Vec<Measure> {
    let on_score = decided_on_score(view, h);
    let solo = view.standings.iter().all(|s| s.members.len() == 1);
    let target = view
        .standings
        .first()
        .map(|s| s.target)
        .filter(|t| solo && !on_score && view.standings.iter().all(|s| s.target == *t));
    // Your line is unbroken; the others keep their pattern on every measure.
    let mut others: Vec<PlayerId> = view.players.iter().map(|p| p.id).collect();
    others.retain(|id| *id != view.me);
    others.sort();
    let style = |id: PlayerId| others.iter().position(|o| *o == id).map_or(0, |i| i + 1);
    MEASURES
        .iter()
        .enumerate()
        .filter_map(|(i, (label, icon, note, of))| {
            let vp = i == 0;
            // A game recorded before this series was kept has none.
            if !vp && h.empires.iter().all(|s| of(s).is_empty()) {
                return None;
            }
            let mut rows: Vec<(&Empire, Vec<i64>, i64)> = empires
                .iter()
                .map(|e| {
                    let mut values = series(h, e.id, of);
                    let end = values.last().copied().unwrap_or(0);
                    if let Some(turn) = e.fell {
                        values.truncate((turn + 1).saturating_sub(h.first_turn) as usize);
                    }
                    (e, values, end)
                })
                .collect();
            rows.sort_by_key(|(_, _, end)| Reverse(*end));
            let target = target.filter(|_| vp);
            let all = || rows.iter().flat_map(|(_, values, _)| values).copied();
            let high = all().max().unwrap_or(0).max(i64::from(target.unwrap_or(0)));
            let (low, high) = (all().min().unwrap_or(0).min(0), high.max(1));
            let mut spoken = format!("{label}, turns {} to {last_turn}.", h.first_turn);
            if let Some((_, _, end)) = rows.iter().find(|(e, _, _)| e.id == view.me) {
                spoken.push_str(&format!(" You ended with {}.", thousands(*end as i32)));
            }
            // The highest point of the game: the first turn it was reached.
            if let Some((e, turn, value)) = rows
                .iter()
                .flat_map(|(e, values, _)| values.iter().enumerate().map(move |(t, v)| (e, t, *v)))
                .min_by_key(|(_, t, v)| (Reverse(*v), *t))
            {
                spoken.push_str(&format!(
                    " {} had the most: {}, on turn {}.",
                    e.label,
                    thousands(value as i32),
                    h.first_turn + turn as u32
                ));
            }
            if let Some(target) = target {
                spoken.push_str(&format!(" The target was {target} VP."));
            } else if vp && on_score {
                spoken.push_str(" The score decided the game.");
            }
            Some(Measure {
                label,
                icon,
                note: if vp && on_score {
                    format!("The score decided the game. {note}")
                } else {
                    (*note).into()
                },
                first_turn: h.first_turn,
                last_turn,
                target,
                low,
                high,
                low_label: short(low),
                high_label: short(high),
                spoken,
                lines: rows
                    .into_iter()
                    .map(|(e, values, end)| Line {
                        name: e.label.clone(),
                        mine: e.mine,
                        style: style(e.id),
                        ink: ink(e.id),
                        values,
                        last: short(end),
                    })
                    .collect(),
            })
        })
        .collect()
}

/// Whether the score decided a score game: not one that ended early on a VP hold or the last capital.
fn decided_on_score(view: &PlayerView, h: &GameHistory) -> bool {
    is_score_game(view)
        && h.chronicle
            .iter()
            .find_map(|c| match c {
                Chronicle::Won { reason, .. } => Some(reason.contains(" has the highest score (")),
                _ => None,
            })
            .unwrap_or(true)
}

fn tally(e: &Empire, h: &GameHistory) -> Option<Tally> {
    let (mut wars, mut taken, mut lost) = (0, 0, 0);
    for c in &h.chronicle {
        match c {
            Chronicle::War { a, b, .. } if *a == e.team || *b == e.team => wars += 1,
            Chronicle::Captured { by, from, .. } => {
                taken += usize::from(*by == e.id);
                lost += usize::from(*from == e.id);
            }
            // A city razed on its owner's order was taken before, and nobody took it from them; one bombarded to ruins
            // was never taken.
            Chronicle::Razed {
                by,
                from,
                ordered,
                bombed,
                ..
            } => {
                taken += usize::from(!ordered && !bombed && *by == e.id);
                lost += usize::from(!ordered && *from == e.id);
            }
            _ => {}
        }
    }
    if wars + taken + lost == 0 {
        return None;
    }
    let cities = |n: usize| if n == 1 { "city" } else { "cities" };
    let mut text = format!("{wars} {}", if wars == 1 { "war" } else { "wars" });
    if taken > 0 {
        text.push_str(&format!(" · {taken} {} taken", cities(taken)));
    }
    if lost > 0 && taken > 0 {
        text.push_str(&format!(" · {lost} lost"));
    } else if lost > 0 {
        text.push_str(&format!(" · {lost} {} lost", cities(lost)));
    }
    Some(Tally {
        faction: e.faction,
        name: e.label.clone(),
        text,
        mine: e.mine,
    })
}

/// One landmark event in the viewer's terms (TS `timelineEntry`).
struct Told {
    entry: Entry,
    /// Involves you or your team.
    yours: bool,
    /// A turning point of the whole game, in "Your story" even when it is not yours.
    major: bool,
    /// A war, or a city taken or razed.
    battle: bool,
    /// How big a moment it is: 0 the ending and the hold that won it, 1 what you won and lost, 2 your wars and the world's turning points,
    /// 3 the rest.
    size: u8,
}

/// Where the hold that won the game starts: the last one its winner started, when a hold decided it.
fn winning_hold(chronicle: &[Chronicle]) -> Option<usize> {
    let winner = chronicle.iter().find_map(|c| match c {
        Chronicle::Won { team, reason, .. } if reason.contains(" VP for ") => Some(*team),
        _ => None,
    })?;
    chronicle
        .iter()
        .rposition(|c| matches!(c, Chronicle::HoldStarted { team, .. } if *team == winner))
}

/// "Your story" (TS `storyOf`): the biggest moments about you or the whole game, in turn order. Among moments of one
/// size the first of each kind comes before any second (the first city taken before the fifth), then the earlier turn.
fn story(chronicle: &[Chronicle], timeline: &[Told]) -> Vec<Entry> {
    let mut seen = Vec::new();
    let mut picks: Vec<_> = chronicle
        .iter()
        .zip(timeline)
        .filter(|(_, t)| t.yours || t.major)
        .enumerate()
        .map(|(at, (c, t))| {
            let kind = (std::mem::discriminant(c), t.entry.tone);
            let nth = seen.iter().filter(|k| **k == kind).count();
            seen.push(kind);
            (t.size, nth, at, &t.entry)
        })
        .collect();
    picks.sort_by_key(|(size, nth, at, _)| (*size, *nth, *at));
    picks.truncate(STORY);
    picks.sort_by_key(|(_, _, at, _)| *at);
    picks.into_iter().map(|(.., entry)| entry.clone()).collect()
}

fn tell(c: &Chronicle, view: &PlayerView) -> Told {
    // Names as they stand in the middle of a sentence ("the Mongols"); the finished line is capitalised.
    let name = |id: PlayerId| with_the(&name_of(view, id));
    let team = |t: TeamId| with_the(&team_of(view, t));
    let mine = |id: PlayerId| crate::rel::team_of(view, id) == Some(view.team);
    let ours = |t: TeamId| t == view.team;
    let tone = |yours: bool| if yours { "mine" } else { "neutral" };
    let (turn, text, yours, tone) = match c {
        Chronicle::Founded { turn, player, city } => {
            let yours = mine(*player);
            let text = format!("{} founded {city}", name(*player));
            (*turn, text, yours, tone(yours))
        }
        Chronicle::Captured {
            turn,
            by,
            from,
            city,
        } => {
            let lost = mine(*from) && !mine(*by);
            let whose = if lost && *from == view.me {
                "you".into()
            } else {
                name(*from)
            };
            (
                *turn,
                format!("{} captured {city} from {whose}", name(*by)),
                mine(*by) || mine(*from),
                if lost { "against" } else { tone(mine(*by)) },
            )
        }
        Chronicle::Razed {
            turn,
            by,
            from,
            city,
            ordered,
            bombed,
        } => {
            let lost = mine(*from) && !mine(*by);
            let (by_name, from_name) = (name(*by), name(*from));
            // A teammate's lost city is theirs, not yours.
            let text = match (*bombed, *ordered, *from == view.me) {
                (true, _, true) => {
                    format!("{by_name} bombarded {city} to ruins (one of your cities)")
                }
                (true, _, false) => {
                    format!("{by_name} bombarded {city} to ruins (a city of {from_name})")
                }
                (_, true, _) => format!("{by_name} razed {city}"),
                (_, _, true) => format!("{by_name} sacked {city}, one of your cities"),
                _ => format!("{by_name} sacked {city}, a city of {from_name}"),
            };
            (
                *turn,
                text,
                mine(*by) || mine(*from),
                if lost { "against" } else { tone(mine(*by)) },
            )
        }
        Chronicle::War { turn, a, b, by } => {
            // Your side in the middle of a sentence.
            let object = |t: TeamId| match team(t).as_str() {
                "You" => "you".to_string(),
                "Your team" => "your team".to_string(),
                other => other.to_string(),
            };
            let other = match by {
                Some(t) if t == a => Some(*b),
                Some(t) if t == b => Some(*a),
                _ => None,
            };
            let text = match (by, other) {
                (Some(by), Some(other)) => {
                    format!("{} declared war on {}", team(*by), object(other))
                }
                _ => format!("War between {} and {}", object(*a), object(*b)),
            };
            let yours = ours(*a) || ours(*b);
            let tone = match yours {
                true if by.is_some_and(ours) => "mine",
                true => "against",
                false => "neutral",
            };
            (*turn, text, yours, tone)
        }
        Chronicle::Peace { turn, a, b } => {
            let yours = ours(*a) || ours(*b);
            let text = if yours {
                let them = if ours(*b) { *a } else { *b };
                format!("{} made peace with {}", team(view.team), team(them))
            } else {
                format!("Peace between {} and {}", team(*a), team(*b))
            };
            (*turn, text, yours, tone(yours))
        }
        Chronicle::Era {
            turn,
            player,
            era,
            first,
        } => {
            let era = in_sentence(*era, "era");
            let first = if *first { " first" } else { "" };
            let yours = mine(*player);
            let text = format!("{} entered the {era}{first}", name(*player));
            (*turn, text, yours, tone(yours))
        }
        Chronicle::GreatWork {
            turn,
            player,
            building,
            city,
        } => {
            let yours = mine(*player);
            let text = format!(
                "{} completed {} in {city} (+1 VP)",
                name(*player),
                the(*building)
            );
            (*turn, text, yours, tone(yours))
        }
        Chronicle::Wonder {
            turn,
            player,
            wonder,
        } => {
            let yours = mine(*player);
            let text = format!("{} discovered {}", name(*player), wonder.name());
            (*turn, text, yours, tone(yours))
        }
        Chronicle::Objective {
            turn,
            player,
            era,
            objective,
        } => {
            let yours = mine(*player);
            let text = format!(
                "{} scored the {} with {} (+{} VP)",
                name(*player),
                in_sentence(*era, "Age"),
                objective.split(':').next().unwrap_or_default(),
                legatum_core::objectives::card_vp(*era)
            );
            (*turn, text, yours, tone(yours))
        }
        Chronicle::Goal { turn, player } => {
            let yours = mine(*player);
            let goal = crate::ledger::goal_name(view.faction_of(*player));
            let who = name(*player);
            let whose = match who.as_str() {
                "You" => "your",
                _ if plural_people(&name_of(view, *player)) => "their",
                _ => "its",
            };
            let text = format!("{who} completed {whose} goal: {goal}");
            (*turn, text, yours, tone(yours))
        }
        Chronicle::Eliminated { turn, player } => {
            let yours = mine(*player);
            let who = name(*player);
            let text = if *player == view.me {
                "Your empire fell".into()
            } else if plural_people(&name_of(view, *player)) {
                format!("{who} were eliminated")
            } else {
                format!("{who} was eliminated")
            };
            (
                *turn,
                text,
                yours,
                if yours { "against" } else { "neutral" },
            )
        }
        Chronicle::HoldStarted { turn, team: t } => (
            *turn,
            format!("{} reached the VP target and started holding it", team(*t)),
            ours(*t),
            if ours(*t) { "mine" } else { "against" },
        ),
        Chronicle::HoldBroken { turn, team: t } => {
            let who = team(*t);
            let members = || view.players.iter().filter(|p| p.team == *t);
            // A holder with every empire gone lost its hold to that, whatever its VP.
            let gone = members().next().is_some()
                && members().all(|p| {
                    view.history.iter().flat_map(|h| &h.chronicle).any(|e| {
                        matches!(e, Chronicle::Eliminated { turn: fell, player } if *player == p.id && fell <= turn)
                    })
                });
            let how = if !gone {
                format!("{who} fell below the VP target")
            } else if who == "You" {
                "Your empire fell".into()
            } else if (!ours(*t) && members().count() > 1) || plural_people(&team_of(view, *t)) {
                format!("{who} were eliminated")
            } else {
                format!("{who} was eliminated")
            };
            (
                *turn,
                format!("{how}, so the hold ended"),
                ours(*t),
                if ours(*t) { "against" } else { "neutral" },
            )
        }
        Chronicle::Won {
            turn,
            team: t,
            reason,
        } => (
            *turn,
            format!("{} won{}", team(*t), victory_suffix(reason)),
            true,
            if ours(*t) { "mine" } else { "against" },
        ),
        Chronicle::Drawn { turn } => (*turn, "The game ended in a draw".into(), true, "neutral"),
    };
    Told {
        entry: Entry {
            turn,
            icon: match c {
                Chronicle::Founded { .. } => "emblem-founded",
                Chronicle::Captured { .. } => "emblem-captured",
                Chronicle::Razed { .. } => "ui-alert",
                Chronicle::War { .. } => "unit-spearman",
                Chronicle::Peace { .. } => "treaty-peace",
                Chronicle::Era { .. } => "emblem-tech",
                Chronicle::GreatWork { .. } => "emblem-greatwork",
                Chronicle::Wonder { .. } => "emblem-ruin",
                Chronicle::Objective { .. }
                | Chronicle::Goal { .. }
                | Chronicle::Won { .. }
                | Chronicle::Drawn { .. } => "emblem-milestone",
                Chronicle::Eliminated { .. } => "ui-cross",
                Chronicle::HoldStarted { .. } | Chronicle::HoldBroken { .. } => "vp",
            },
            text: cap(&text),
            tone,
            mark: match tone {
                "against" => "bad",
                "mine" if !matches!(c, Chronicle::War { .. }) => "good",
                _ => "",
            },
        },
        yours,
        major: matches!(
            c,
            Chronicle::Won { .. }
                | Chronicle::Drawn { .. }
                | Chronicle::Eliminated { .. }
                | Chronicle::HoldStarted { .. }
                | Chronicle::HoldBroken { .. }
                | Chronicle::GreatWork { .. }
                | Chronicle::Goal { .. }
                | Chronicle::Era { first: true, .. }
        ),
        battle: matches!(
            c,
            Chronicle::War { .. } | Chronicle::Captured { .. } | Chronicle::Razed { .. }
        ),
        size: match c {
            Chronicle::Won { .. } | Chronicle::Drawn { .. } => 0,
            Chronicle::Eliminated { player, .. } if *player == view.me => 0,
            Chronicle::Captured { .. }
            | Chronicle::Razed { ordered: false, .. }
            | Chronicle::Objective { .. }
            | Chronicle::Eliminated { .. }
            | Chronicle::HoldStarted { .. }
            | Chronicle::HoldBroken { .. }
            | Chronicle::GreatWork { .. }
            | Chronicle::Goal { .. } => {
                if yours {
                    1
                } else {
                    2
                }
            }
            Chronicle::War { .. } | Chronicle::Era { first: true, .. } => 2,
            _ => 3,
        },
    }
}

/// How the game was won, from the core's reason without the seat name it starts with (TS `victorySuffix`, whose
/// "10 of 10 VP" the report words as the target).
fn victory_suffix(reason: &str) -> String {
    // The numbers of a phrase that ends the reason: " held 10 of 10 VP for 10 turns" after " held ".
    let numbers = |lead: &str, tail: &str| -> Option<Vec<i64>> {
        let rest = &reason[reason.rfind(lead)? + lead.len()..];
        rest.strip_suffix(tail)?
            .split(" of ")
            .flat_map(|part| part.split(" VP for "))
            .map(|n| n.parse().ok())
            .collect()
    };
    if let Some([_, target, turns]) = numbers(" held ", " turns").as_deref() {
        format!(" by holding the {target} VP target for {turns} turns")
    } else if let Some([vp]) = numbers(" has the most VP (", ") at the turn limit").as_deref() {
        format!(" with the most VP ({vp}) at the turn limit")
    } else if let Some([score]) =
        numbers(" has the highest score (", ") at the turn limit").as_deref()
    {
        format!(
            " with the highest score ({}) at the turn limit",
            thousands(*score as i32)
        )
    } else if reason.ends_with(" holds the last capital: every rival's capital has fallen") {
        " by holding the last capital".into()
    } else if reason.ends_with(" is the last team standing") {
        " as the last team standing".into()
    } else {
        String::new()
    }
}

/// "You", an empire's name, or "Barbarians". The game is over, so an empire you never met is named too.
fn name_of(view: &PlayerView, id: PlayerId) -> String {
    if id == view.me {
        return "You".into();
    }
    match view.players.iter().find(|p| p.id == id) {
        Some(p) => player_name(view, p),
        None if id.is_barbarian() => "Barbarians".into(),
        None => format!("Empire {}", u32::from(id.0) + 1),
    }
}

fn team_of(view: &PlayerView, team: TeamId) -> String {
    if team != view.team {
        empire_name(view, team)
    } else if view.players.iter().filter(|p| p.team == team).count() > 1 {
        "Your team".into()
    } else {
        "You".into()
    }
}

/// "Medieval era" or "Medieval Age"; "Machine Age" stays as it is. `era` is 1-based.
fn in_sentence(era: u8, noun: &str) -> String {
    let name = legatum_core::data::era_name(era);
    if name.ends_with(" Age") {
        name.into()
    } else {
        format!("{name} {noun}")
    }
}

/// "the Marib Dam", but "Bletchley Park" (TS `theName`).
fn the(wonder: BuildingKind) -> String {
    let name = legatum_core::data::building_name(wonder);
    match name {
        "Bletchley Park" | "Kennedy Space Center" | "Fab 18" => name.into(),
        _ => format!("the {name}"),
    }
}

fn series(h: &GameHistory, id: PlayerId, of: impl Fn(&EmpireHistory) -> Vec<i64>) -> Vec<i64> {
    h.empires.get(usize::from(id.0)).map(of).unwrap_or_default()
}

fn ints<T: Copy + Into<i64>>(values: &[T]) -> Vec<i64> {
    values.iter().map(|v| (*v).into()).collect()
}

fn last(values: Vec<i64>) -> i64 {
    values.last().copied().unwrap_or(0)
}

/// "1,240", and "23k" from 10,000 on, rounded half up as the web rounds it.
fn short(n: i64) -> String {
    if n.abs() >= 10_000 {
        format!("{}k", thousands((n + 500).div_euclid(1000) as i32))
    } else {
        thousands(n as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_win_is_told_without_the_seat_name() {
        for (reason, said) in [
            (
                "Ann held 5 held 21 of 20 VP for 8 turns",
                " by holding the 20 VP target for 8 turns",
            ),
            (
                "AI 2 has the most VP (8) at the turn limit",
                " with the most VP (8) at the turn limit",
            ),
            (
                "AI 2 has the highest score (12400) at the turn limit",
                " with the highest score (12,400) at the turn limit",
            ),
            (
                "AI 2 holds the last capital: every rival's capital has fallen",
                " by holding the last capital",
            ),
            (
                "AI 2 is the last team standing",
                " as the last team standing",
            ),
            ("AI 2 won another way", ""),
        ] {
            assert_eq!(victory_suffix(reason), said);
        }
    }

    #[test]
    fn figures_are_grouped_and_long_ones_shortened() {
        assert_eq!(short(0), "0");
        assert_eq!(short(9_999), "9,999");
        assert_eq!(short(10_500), "11k");
        assert_eq!(short(1_234_567), "1,235k");
        assert_eq!(short(-1_234), "-1,234");
    }
}
