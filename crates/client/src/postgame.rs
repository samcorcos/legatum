//! The game report: the game's recorded history (`PlayerView::history`: whole once a game is over, and
//! `GameHistory::during_play` for the charts until then) for both the web report (desktop and phone) and the native iPhone report. Every number is one the core recorded:
//! this file only picks, sorts, counts and words them.

use crate::deals::thousands;
use crate::diplomacy::plural_people;
use crate::report::{cap, with_the};
use legatum_core::history::{Chronicle, EmpireHistory};
use legatum_core::scoring::ScorePart;
use legatum_core::state::GameState;
use legatum_core::view::PlayerView;
use legatum_core::{BuildingKind, Faction, PlayerId, TeamId};
use serde::{Deserialize, Serialize};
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
    /// First and last recorded turns.
    pub first_turn: u32,
    pub last_turn: u32,
    /// A score game (Blitz): empires rank by final score.
    pub scored: bool,
    /// The score decided it: false when a score game ended early (a VP hold, the last capital or the last team standing).
    pub decided_on_score: bool,
    /// The VP target the chart draws: None when the score decided the game or when any team has more than one empire.
    pub target: Option<u32>,
    /// Whether the record starts mid-game (a save from before history was kept).
    pub partial: bool,
    /// True in AI-vs-AI observer games where no seat is "You".
    pub neutral: bool,
    /// Ordered: winners first, then by final score in a score game, then by final VP, then (in a score game) by population, then alive, then seat.
    pub empires: Vec<ReportEmpire>,
    /// The turn the first empire entered each era (2..=9).
    pub eras: Vec<EraBand>,
    /// The VP chart's event lanes: wars declared, cities captured or sacked.
    pub markers: Vec<Marker>,
    /// Every landmark event in turn order.
    pub timeline: Vec<TimelineEntry>,
    /// Full per-empire statistics in `empires` order.
    pub stats: Vec<StatRow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReportEmpire {
    pub id: PlayerId,
    pub team: TeamId,
    pub faction: Faction,
    /// The empire's name as every surface writes it ("Switzerland", or "Switzerland · AI 5" for a twin).
    pub name: String,
    /// "You" for the viewer (outside neutral observer mode), else `name`.
    pub label: String,
    /// Parchment-safe seat ink ("#rrggbb"), or empty when supplied by the web theme.
    pub ink: String,
    pub mine: bool,
    pub winner: bool,
    pub alive: bool,
    /// The turn the empire fell, if it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fell: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EraBand {
    /// 1-based era (2 Classical .. 9 Future).
    pub era: u8,
    pub name: String,
    /// The turn the first empire entered it.
    pub turn: u32,
    pub by: Option<PlayerId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Marker {
    pub turn: u32,
    /// "war" or "capture".
    pub lane: &'static str,
    pub icon: &'static str,
    pub text: String,
    pub who: Option<PlayerId>,
    pub mine: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TimelineEntry {
    pub turn: u32,
    pub kind: &'static str,
    pub icon: &'static str,
    pub text: String,
    pub who: Vec<PlayerId>,
    pub tone: &'static str,
    pub yours: bool,
    pub major: bool,
    pub size: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StatRow {
    pub empire_id: PlayerId,
    pub score: u32,
    pub vp: u32,
    pub peak_vp: u32,
    pub cities: u32,
    pub peak_cities: u32,
    pub population: i32,
    pub science: i64,
    pub production: i64,
    pub techs: u32,
    pub peak_army: i32,
    pub founded: usize,
    pub captured: usize,
    pub lost: usize,
    pub wars: usize,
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

/// Narrow input for [`game_report_from_input`] / [`game_report_compact`]: only the fields of
/// `PlayerView` that post-game report generation reads (omitting map tiles, units, cities,
/// diplomacy, and map-replay deltas). Serde ignores unknown fields by default, so this
/// deserializes from both a narrow payload and a full `PlayerView` JSON string.
#[derive(Clone, Debug, Deserialize)]
pub struct PostGameInput {
    pub me: PlayerId,
    pub team: TeamId,
    pub finished: bool,
    #[serde(default)]
    pub winner: Option<TeamId>,
    pub players: Vec<PostGamePlayer>,
    #[serde(default)]
    pub standings: Vec<PostGameStanding>,
    #[serde(default)]
    pub history: Option<PostGameHistory>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PostGamePlayer {
    pub id: PlayerId,
    pub name: String,
    pub faction: Faction,
    pub team: TeamId,
    pub alive: bool,
    #[serde(default)]
    pub score: Vec<(ScorePart, u32, u32)>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PostGameStanding {
    pub members: Vec<PlayerId>,
    pub target: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PostGameHistory {
    pub first_turn: u32,
    pub empires: Vec<PostGameEmpireHistory>,
    #[serde(default)]
    pub chronicle: Vec<Chronicle>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PostGameEmpireHistory {
    pub vp: Vec<u32>,
    #[serde(default)]
    pub cities: Vec<u32>,
    #[serde(default)]
    pub population: Vec<i32>,
    #[serde(default)]
    pub science: Vec<i32>,
    #[serde(default)]
    pub gold: Vec<i32>,
    #[serde(default)]
    pub army: Vec<i32>,
    #[serde(default)]
    pub techs: Vec<u32>,
    #[serde(default)]
    pub era: Vec<u8>,
    #[serde(default)]
    pub production: Vec<i32>,
    #[serde(default)]
    pub territory: Vec<u32>,
    /// Score after the turn. Only a score game records it.
    #[serde(default)]
    pub score: Vec<u32>,
}

struct PlayerRef<'a> {
    id: PlayerId,
    name: &'a str,
    faction: Faction,
    team: TeamId,
    alive: bool,
    score: &'a [(ScorePart, u32, u32)],
}

struct EmpireSeriesRef<'a> {
    vp: &'a [u32],
    cities: &'a [u32],
    population: &'a [i32],
    science: &'a [i32],
    gold: &'a [i32],
    army: &'a [i32],
    techs: &'a [u32],
    era: &'a [u8],
    production: &'a [i32],
    territory: &'a [u32],
    score: &'a [u32],
}

impl<'a> From<&'a EmpireHistory> for EmpireSeriesRef<'a> {
    fn from(e: &'a EmpireHistory) -> Self {
        Self {
            vp: &e.vp,
            cities: &e.cities,
            population: &e.population,
            science: &e.science,
            gold: &e.gold,
            army: &e.army,
            techs: &e.techs,
            era: &e.era,
            production: &e.production,
            territory: &e.territory,
            score: &e.score,
        }
    }
}

impl<'a> From<&'a PostGameEmpireHistory> for EmpireSeriesRef<'a> {
    fn from(e: &'a PostGameEmpireHistory) -> Self {
        Self {
            vp: &e.vp,
            cities: &e.cities,
            population: &e.population,
            science: &e.science,
            gold: &e.gold,
            army: &e.army,
            techs: &e.techs,
            era: &e.era,
            production: &e.production,
            territory: &e.territory,
            score: &e.score,
        }
    }
}

struct InputRef<'a> {
    me: PlayerId,
    team: TeamId,
    finished: bool,
    winner: Option<TeamId>,
    players: Vec<PlayerRef<'a>>,
    standings: Vec<(usize, u32)>,
    first_turn: u32,
    empires: Vec<EmpireSeriesRef<'a>>,
    chronicle: &'a [Chronicle],
}

impl<'a> InputRef<'a> {
    fn from_view(view: &'a PlayerView) -> Option<Self> {
        let h = view.history.as_ref()?;
        Some(Self {
            me: view.me,
            team: view.team,
            finished: view.finished,
            winner: view.winner,
            players: view
                .players
                .iter()
                .map(|p| PlayerRef {
                    id: p.id,
                    name: &p.name,
                    faction: p.faction,
                    team: p.team,
                    alive: p.alive,
                    score: &p.score,
                })
                .collect(),
            standings: view
                .standings
                .iter()
                .map(|s| (s.members.len(), s.target))
                .collect(),
            first_turn: h.first_turn,
            empires: h.empires.iter().map(EmpireSeriesRef::from).collect(),
            chronicle: &h.chronicle,
        })
    }

    fn from_input(input: &'a PostGameInput) -> Option<Self> {
        let h = input.history.as_ref()?;
        Some(Self {
            me: input.me,
            team: input.team,
            finished: input.finished,
            winner: input.winner,
            players: input
                .players
                .iter()
                .map(|p| PlayerRef {
                    id: p.id,
                    name: &p.name,
                    faction: p.faction,
                    team: p.team,
                    alive: p.alive,
                    score: &p.score,
                })
                .collect(),
            standings: input
                .standings
                .iter()
                .map(|s| (s.members.len(), s.target))
                .collect(),
            first_turn: h.first_turn,
            empires: h.empires.iter().map(EmpireSeriesRef::from).collect(),
            chronicle: &h.chronicle,
        })
    }

    fn is_score_game(&self) -> bool {
        self.players.iter().any(|p| !p.score.is_empty())
    }

    fn player_name(&self, p: &PlayerRef<'a>) -> String {
        let people = legatum_core::data::faction_name(p.faction);
        let twin = self
            .players
            .iter()
            .any(|o| o.id != p.id && o.team != p.team && o.faction == p.faction);
        if twin && p.name != people {
            format!("{people} · {}", p.name)
        } else {
            people.to_string()
        }
    }

    fn empire_name(&self, team: TeamId) -> String {
        let members: Vec<&PlayerRef<'a>> = self.players.iter().filter(|p| p.team == team).collect();
        if members.is_empty() {
            return format!("Team {}", team.0);
        }
        members
            .iter()
            .map(|p| self.player_name(p))
            .collect::<Vec<_>>()
            .join(" & ")
    }

    fn team_of_player(&self, owner: PlayerId) -> Option<TeamId> {
        if owner.is_barbarian() {
            return None;
        }
        self.players.iter().find(|p| p.id == owner).map(|p| p.team)
    }

    fn series_for(&self, id: PlayerId) -> Option<&EmpireSeriesRef<'a>> {
        self.empires.get(usize::from(id.0))
    }
}

struct Empire {
    id: PlayerId,
    faction: Faction,
    team: TeamId,
    name: String,
    label: String,
    mine: bool,
    winner: bool,
    alive: bool,
    fell: Option<u32>,
    score: u32,
}

/// The report, or None while the game goes on or without a record of it. `ink` is an empire's colour on paper.
pub fn game_report(view: &PlayerView, ink: impl Fn(PlayerId) -> String) -> Option<GameReport> {
    game_report_with(view, false, ink)
}

/// Like [`game_report`], with `neutral` for AI-vs-AI observer games where no seat is "You".
pub fn game_report_with(
    view: &PlayerView,
    neutral: bool,
    ink: impl Fn(PlayerId) -> String,
) -> Option<GameReport> {
    build_report(&InputRef::from_view(view)?, neutral, true, ink)
}

/// Like [`game_report_with`], built from a narrow [`PostGameInput`] (or a full `PlayerView` JSON).
pub fn game_report_from_input(
    input: &PostGameInput,
    neutral: bool,
    ink: impl Fn(PlayerId) -> String,
) -> Option<GameReport> {
    build_report(&InputRef::from_input(input)?, neutral, true, ink)
}

/// Compact web report built from [`PostGameInput`]: populates every desktop and web-phone field
/// (`empires`, `eras`, `markers`, `timeline`, `story`, `stats`, metadata) while leaving the
/// native-only pre-baked chart arrays (`measures`, `standings`, `tallies`, `battles`, `team_total`)
/// empty because the web UI reads `view.history` directly for charts.
pub fn game_report_compact(
    input: &PostGameInput,
    neutral: bool,
    ink: impl Fn(PlayerId) -> String,
) -> Option<GameReport> {
    build_report(&InputRef::from_input(input)?, neutral, false, ink)
}

/// Build the report directly from a finished [`GameState`] without constructing or serializing a
/// `PlayerView` (zero map/tile/unit work and zero JSON round-trip). Returns `None` while the game
/// is still in progress or has no recorded turns.
pub fn game_report_from_state(
    state: &GameState,
    player: PlayerId,
    neutral: bool,
    compact: bool,
    ink: impl Fn(PlayerId) -> String,
) -> Option<GameReport> {
    if !state.finished
        || state
            .history
            .empires
            .first()
            .is_none_or(|e| e.vp.is_empty())
    {
        return None;
    }
    let me = state.players.iter().find(|p| p.id == player)?;
    let scores: Vec<Vec<(ScorePart, u32, u32)>> = if state.setup.rule_experiments.score_victory {
        state
            .players
            .iter()
            .map(|p| legatum_core::scoring::score_parts(state, p.id))
            .collect()
    } else {
        vec![Vec::new(); state.players.len()]
    };
    let input = InputRef {
        me: player,
        team: me.team,
        finished: state.finished,
        winner: state.winner,
        players: state
            .players
            .iter()
            .zip(&scores)
            .map(|(p, score)| PlayerRef {
                id: p.id,
                name: &p.name,
                faction: p.faction,
                team: p.team,
                alive: p.alive,
                score,
            })
            .collect(),
        standings: state
            .teams()
            .into_iter()
            .map(|t| {
                (
                    state.team_members(t).len(),
                    legatum_core::scoring::team_target(state, t),
                )
            })
            .collect(),
        first_turn: state.history.first_turn,
        empires: state
            .history
            .empires
            .iter()
            .map(EmpireSeriesRef::from)
            .collect(),
        chronicle: &state.history.chronicle,
    };
    build_report(&input, neutral, !compact, ink)
}

fn build_report(
    input: &InputRef<'_>,
    neutral: bool,
    include_native: bool,
    ink: impl Fn(PlayerId) -> String,
) -> Option<GameReport> {
    let turns = u32::try_from(input.empires.first()?.vp.len()).ok()?;
    if turns == 0 {
        return None;
    }
    let last_turn = input.first_turn + turns - 1;
    let score_game = input.is_score_game();
    let on_score = decided_on_score(input);
    let solo = input.standings.iter().all(|(len, _)| *len == 1);
    let target = input
        .standings
        .first()
        .map(|(_, t)| *t)
        .filter(|t| solo && !on_score && input.standings.iter().all(|(_, s)| s == t));
    let empires = empires(input, last_turn, score_game, neutral);
    let mut timeline: Vec<Told> = input
        .chronicle
        .iter()
        .map(|c| tell(c, input, neutral))
        .collect();
    if let Some(at) = winning_hold(input.chronicle) {
        timeline[at].size = 0;
    }
    let markers: Vec<Marker> = input
        .chronicle
        .iter()
        .zip(&timeline)
        .filter_map(|(c, t)| marker(c, &t.entry.text, input, neutral))
        .collect();
    let stats: Vec<StatRow> = empires.iter().map(|e| stat_row(e, input)).collect();
    let story_entries = story(input.chronicle, &timeline);
    let report_empires: Vec<ReportEmpire> = empires
        .iter()
        .map(|e| ReportEmpire {
            id: e.id,
            team: e.team,
            faction: e.faction,
            name: e.name.clone(),
            label: e.label.clone(),
            ink: ink(e.id),
            mine: e.mine,
            winner: e.winner,
            alive: e.alive,
            fell: e.fell,
        })
        .collect();

    let (team_total, standings, measures_list, tallies) = if include_native {
        let value = |e: &Empire| match score_game {
            true => i64::from(e.score),
            false => i64::from(
                input
                    .series_for(e.id)
                    .and_then(|s| s.vp.last().copied())
                    .unwrap_or(0),
            ),
        };
        let figure = |n: i64| match score_game {
            true => format!("Score {}", short(n)),
            false => format!("{} VP", short(n)),
        };
        let first = input.winner.unwrap_or(input.team);
        let side: Vec<&Empire> = empires.iter().filter(|e| e.team == first).collect();
        let team_total = (side.len() > 1).then(|| {
            let total = side.iter().map(|e| value(e)).sum();
            TeamTotal {
                name: team_of(input, first, neutral),
                value: figure(total),
            }
        });
        let standings: Vec<Standing> = empires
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
            .collect();
        let measures_list = measures(input, &empires, last_turn, on_score, target, neutral, &ink);
        let tallies: Vec<Tally> = empires
            .iter()
            .zip(&stats)
            .filter_map(|(e, s)| tally_from_stats(e, s))
            .collect();
        (team_total, standings, measures_list, tallies)
    } else {
        (None, Vec::new(), Vec::new(), Vec::new())
    };

    let mut battles = Vec::new();
    let mut full_timeline = Vec::with_capacity(timeline.len());
    for t in timeline {
        if include_native && t.battle {
            // The page's own two marks (TS `pg.markers`): a war, or a city.
            battles.push(Entry {
                icon: match t.entry.icon {
                    "unit-spearman" => "ui-tally-battle",
                    _ => "ui-tally-city",
                },
                ..t.entry.clone()
            });
        }
        full_timeline.push(TimelineEntry {
            turn: t.entry.turn,
            kind: t.kind,
            icon: t.entry.icon,
            text: t.entry.text,
            who: t.who,
            tone: t.entry.tone,
            yours: t.yours,
            major: t.major,
            size: t.size,
        });
    }
    Some(GameReport {
        team_total,
        standings,
        story: story_entries,
        measures: measures_list,
        tallies,
        battles,
        first_turn: input.first_turn,
        last_turn,
        scored: score_game,
        decided_on_score: on_score,
        target,
        partial: input.first_turn > 1,
        neutral,
        empires: report_empires,
        eras: era_bands(input),
        markers,
        timeline: full_timeline,
        stats,
    })
}

fn empires(input: &InputRef<'_>, last_turn: u32, score_game: bool, neutral: bool) -> Vec<Empire> {
    let mut fell = BTreeMap::new();
    for c in input.chronicle {
        if let Chronicle::Eliminated { turn, player } = c {
            fell.entry(*player).or_insert(*turn);
        }
    }
    let mut empires: Vec<Empire> = input
        .players
        .iter()
        .map(|p| {
            let name = input.player_name(p);
            let label = if !neutral && p.id == input.me {
                "You".into()
            } else {
                name.clone()
            };
            Empire {
                id: p.id,
                faction: p.faction,
                team: p.team,
                name,
                label,
                mine: !neutral && p.team == input.team,
                winner: input.winner == Some(p.team),
                alive: p.alive,
                fell: fell.get(&p.id).copied().or((!p.alive).then_some(last_turn)),
                score: p.score.iter().map(|(_, _, points)| points).sum(),
            }
        })
        .collect();
    empires.sort_by_key(|e| {
        let s = input.series_for(e.id);
        let vp = i64::from(s.and_then(|x| x.vp.last().copied()).unwrap_or(0));
        let population = if score_game {
            i64::from(s.and_then(|x| x.population.last().copied()).unwrap_or(0))
        } else {
            0
        };
        Reverse((e.winner, e.score, vp, population, e.alive, Reverse(e.id)))
    });
    empires
}

/// Each measure's label, icon, note and series, in the switcher's order (TS `METRICS`, `GROWTH_METRICS`).
type Series = fn(&EmpireSeriesRef<'_>) -> Vec<i64>;
const MEASURES: [(&str, &str, &str, Series); 10] = [
    (
        "Score",
        "ui-statistics",
        "Score at the end of each turn",
        |s| ints(s.score),
    ),
    ("VP", "vp", "VP at the end of each turn", |s| ints(s.vp)),
    (
        "Cities",
        "city",
        "Cities held at the end of each turn",
        |s| ints(s.cities),
    ),
    (
        "Territory",
        "improvement-pasture",
        "Tiles owned at the end of each turn",
        |s| ints(s.territory),
    ),
    (
        "Population",
        "title-most-populous",
        "Population of all cities",
        |s| ints(s.population),
    ),
    (
        "Production",
        "yield-production",
        "Production made by all cities each turn",
        |s| ints(s.production),
    ),
    (
        "Science",
        "yield-science",
        "Science produced each turn",
        |s| ints(s.science),
    ),
    (
        "Technologies",
        "title-most-advanced",
        "Technologies known at the end of each turn",
        |s| ints(s.techs),
    ),
    (
        "Gold",
        "yield-gold",
        "Gold in the treasury at the end of each turn",
        |s| ints(s.gold),
    ),
    (
        "Army points",
        "title-strongest-army",
        "Army points at the end of each turn",
        |s| ints(s.army),
    ),
];

fn measures(
    input: &InputRef<'_>,
    empires: &[Empire],
    last_turn: u32,
    on_score: bool,
    target: Option<u32>,
    neutral: bool,
    ink: &impl Fn(PlayerId) -> String,
) -> Vec<Measure> {
    // Your line is unbroken; the others keep their pattern on every measure.
    let mut others: Vec<PlayerId> = input.players.iter().map(|p| p.id).collect();
    if !neutral {
        others.retain(|id| *id != input.me);
    }
    others.sort();
    let by_score = on_score && has_whole_scores(input, last_turn);
    let style = |id: PlayerId| others.iter().position(|o| *o == id).map_or(0, |i| i + 1);
    MEASURES
        .iter()
        .enumerate()
        .filter_map(|(i, (label, icon, note, of))| {
            let (score, vp) = (i == 0, i == 1);
            if score && !by_score {
                return None;
            }
            // A game recorded before this series was kept has none.
            if !vp && input.empires.iter().all(|s| of(s).is_empty()) {
                return None;
            }
            let mut rows: Vec<(&Empire, Vec<i64>, i64)> = empires
                .iter()
                .map(|e| {
                    let mut values = series(input, e.id, of);
                    let end = values.last().copied().unwrap_or(0);
                    if let Some(turn) = e.fell {
                        values.truncate((turn + 1).saturating_sub(input.first_turn) as usize);
                    }
                    (e, values, end)
                })
                .collect();
            rows.sort_by_key(|(_, _, end)| Reverse(*end));
            let target = target.filter(|_| vp);
            let all = || rows.iter().flat_map(|(_, values, _)| values).copied();
            let high = all().max().unwrap_or(0).max(i64::from(target.unwrap_or(0)));
            let (low, high) = (all().min().unwrap_or(0).min(0), high.max(1));
            let mut spoken = format!("{label}, turns {} to {last_turn}.", input.first_turn);
            if !neutral && let Some((_, _, end)) = rows.iter().find(|(e, _, _)| e.id == input.me) {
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
                    input.first_turn + turn as u32
                ));
            }
            if let Some(target) = target {
                spoken.push_str(&format!(" The target was {target} VP."));
            } else if (score || vp) && on_score {
                spoken.push_str(" The score decided the game.");
            }
            Some(Measure {
                label,
                icon,
                note: if (score || vp) && on_score {
                    format!("The score decided the game. {note}")
                } else {
                    (*note).into()
                },
                first_turn: input.first_turn,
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

/// Whether every empire has a score for every recorded turn (TS `raceMetric`): a chart never draws a missing score as 0.
fn has_whole_scores(input: &InputRef<'_>, last_turn: u32) -> bool {
    let turns = (last_turn + 1).saturating_sub(input.first_turn) as usize;
    turns > 0
        && input.players.iter().all(|p| {
            input
                .series_for(p.id)
                .is_some_and(|s| s.score.len() == turns)
        })
}

/// Whether the score decided a score game: not one that ended early on a VP hold or the last capital.
fn decided_on_score(input: &InputRef<'_>) -> bool {
    input.is_score_game()
        && (!input.finished
            || input
                .chronicle
                .iter()
                .find_map(|c| match c {
                    Chronicle::Won { reason, .. } => {
                        Some(reason.contains(" has the highest score ("))
                    }
                    Chronicle::Drawn { .. } => Some(true),
                    _ => None,
                })
                // Neither won nor drawn: the players ended it before the score was final.
                .unwrap_or(false))
}

fn stat_row(e: &Empire, input: &InputRef<'_>) -> StatRow {
    let s = input.series_for(e.id);
    let (mut founded, mut captured, mut lost, mut wars) = (0, 0, 0, 0);
    for c in input.chronicle {
        match c {
            Chronicle::Founded { player, .. } if *player == e.id => founded += 1,
            Chronicle::War { a, b, .. } if *a == e.team || *b == e.team => wars += 1,
            Chronicle::Liberated { from, .. } => lost += usize::from(*from == e.id),
            Chronicle::Captured { by, from, .. } => {
                captured += usize::from(*by == e.id);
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
                captured += usize::from(!ordered && !bombed && *by == e.id);
                lost += usize::from(!ordered && *from == e.id);
            }
            _ => {}
        }
    }
    StatRow {
        empire_id: e.id,
        score: e.score,
        vp: s.and_then(|x| x.vp.last().copied()).unwrap_or(0),
        peak_vp: s.and_then(|x| x.vp.iter().copied().max()).unwrap_or(0),
        cities: s.and_then(|x| x.cities.last().copied()).unwrap_or(0),
        peak_cities: s.and_then(|x| x.cities.iter().copied().max()).unwrap_or(0),
        population: s.and_then(|x| x.population.last().copied()).unwrap_or(0),
        science: s
            .map(|x| x.science.iter().map(|&v| i64::from(v)).sum())
            .unwrap_or(0),
        production: s
            .map(|x| x.production.iter().map(|&v| i64::from(v)).sum())
            .unwrap_or(0),
        techs: s.and_then(|x| x.techs.last().copied()).unwrap_or(0),
        peak_army: s.and_then(|x| x.army.iter().copied().max()).unwrap_or(0),
        founded,
        captured,
        lost,
        wars,
    }
}

fn tally_from_stats(e: &Empire, s: &StatRow) -> Option<Tally> {
    let (wars, taken, lost) = (s.wars, s.captured, s.lost);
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

/// The turn the first empire entered each era: from the era series, else the chronicle.
fn era_bands(input: &InputRef<'_>) -> Vec<EraBand> {
    let mut bands: BTreeMap<u8, EraBand> = BTreeMap::new();
    for (id, e) in input.empires.iter().enumerate() {
        let player = PlayerId(id as u8);
        for (i, &era) in e.era.iter().enumerate() {
            let turn = input.first_turn + i as u32;
            for x in 2..=era {
                if bands.get(&x).is_none_or(|b| b.turn > turn) {
                    bands.insert(
                        x,
                        EraBand {
                            era: x,
                            name: era_band_name(x),
                            turn,
                            by: Some(player),
                        },
                    );
                }
            }
        }
    }
    for c in input.chronicle {
        if let Chronicle::Era {
            turn, player, era, ..
        } = c
        {
            bands.entry(*era).or_insert_with(|| EraBand {
                era: *era,
                name: era_band_name(*era),
                turn: *turn,
                by: Some(*player),
            });
        }
    }
    bands.into_values().collect()
}

fn era_band_name(era: u8) -> String {
    legatum_core::data::ERA_NAMES
        .get(usize::from(era).wrapping_sub(1))
        .map(|s| (*s).to_string())
        .unwrap_or_else(|| format!("Era {era}"))
}

fn leaders(input: &InputRef<'_>, teams: &[TeamId]) -> Vec<PlayerId> {
    teams
        .iter()
        .filter_map(|&t| input.players.iter().find(|p| p.team == t).map(|p| p.id))
        .collect()
}

/// The VP chart's event lanes: wars declared, cities captured or sacked, in the timeline's words.
fn marker(c: &Chronicle, told: &str, input: &InputRef<'_>, neutral: bool) -> Option<Marker> {
    match c {
        Chronicle::War { turn, a, b, by } => {
            let declarer = by.unwrap_or(*a);
            let who = input
                .players
                .iter()
                .find(|p| p.team == declarer)
                .map(|p| p.id);
            Some(Marker {
                turn: *turn,
                lane: "war",
                icon: "unit-spearman",
                text: format!("Turn {turn}: {told}"),
                who,
                mine: !neutral && (*a == input.team || *b == input.team),
            })
        }
        Chronicle::Captured { turn, by, from, .. }
        | Chronicle::Liberated { turn, by, from, .. }
        | Chronicle::Razed { turn, by, from, .. } => Some(Marker {
            turn: *turn,
            lane: "capture",
            icon: if matches!(c, Chronicle::Captured { .. } | Chronicle::Liberated { .. }) {
                "emblem-captured"
            } else {
                "ui-alert"
            },
            text: format!("Turn {turn}: {told}"),
            who: (!by.is_barbarian()).then_some(*by),
            mine: !neutral
                && (input.team_of_player(*by) == Some(input.team)
                    || input.team_of_player(*from) == Some(input.team)),
        }),
        _ => None,
    }
}

/// One landmark event in the viewer's terms.
struct Told {
    entry: Entry,
    kind: &'static str,
    who: Vec<PlayerId>,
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

/// True when a win reason ends with `" VP for <digits> turn"` or `" VP for <digits> turns"`,
/// avoiding false positives from a seat name containing `" VP for "` earlier in the string.
fn won_by_hold(reason: &str) -> bool {
    let Some(prefix) = reason
        .strip_suffix(" turns")
        .or_else(|| reason.strip_suffix(" turn"))
    else {
        return false;
    };
    let Some((_, turns)) = prefix.rsplit_once(" VP for ") else {
        return false;
    };
    !turns.is_empty() && turns.bytes().all(|b| b.is_ascii_digit())
}

/// Where the hold that won the game starts: the last one its winner started, when a hold decided it.
fn winning_hold(chronicle: &[Chronicle]) -> Option<usize> {
    let winner = chronicle.iter().find_map(|c| match c {
        Chronicle::Won { team, reason, .. } if won_by_hold(reason) => Some(*team),
        _ => None,
    })?;
    chronicle
        .iter()
        .rposition(|c| matches!(c, Chronicle::HoldStarted { team, .. } if *team == winner))
}

/// "Your story": the biggest moments about you or the whole game, in turn order. Among moments of one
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

fn tell(c: &Chronicle, input: &InputRef<'_>, neutral: bool) -> Told {
    // Names as they stand in the middle of a sentence ("the Mongols"); the finished line is capitalised.
    let name = |id: PlayerId| with_the(&name_of(input, id, neutral));
    let team = |t: TeamId| with_the(&team_of(input, t, neutral));
    let mine = |id: PlayerId| !neutral && input.team_of_player(id) == Some(input.team);
    let ours = |t: TeamId| !neutral && t == input.team;
    let tone = |yours: bool| if yours { "mine" } else { "neutral" };
    let (turn, kind, who, text, yours, tone) = match c {
        Chronicle::Founded { turn, player, city } => {
            let yours = mine(*player);
            let text = format!("{} founded {city}", name(*player));
            (*turn, "Founded", vec![*player], text, yours, tone(yours))
        }
        Chronicle::Liberated {
            turn,
            by,
            from,
            city,
            freed_by,
        } => (
            *turn,
            "Liberated",
            [Some(*by), Some(*from), *freed_by]
                .into_iter()
                .flatten()
                .filter(|id| !id.is_barbarian())
                .collect(),
            match freed_by {
                Some(friend) => format!(
                    "{} freed {city} and returned it to {}",
                    name(*friend),
                    name(*by)
                ),
                None => format!(
                    "{city} returned to {} after the occupying garrison fell",
                    name(*by)
                ),
            },
            mine(*by) || mine(*from) || freed_by.is_some_and(mine),
            if mine(*from) {
                "against"
            } else {
                tone(mine(*by))
            },
        ),
        Chronicle::Captured {
            turn,
            by,
            from,
            city,
        } => {
            let lost = mine(*from) && !mine(*by);
            let whose = if lost && *from == input.me {
                "you".into()
            } else {
                name(*from)
            };
            let who = [*by, *from]
                .into_iter()
                .filter(|id| !id.is_barbarian())
                .collect();
            (
                *turn,
                "Captured",
                who,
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
            let own = !neutral && *from == input.me;
            // A teammate's lost city is theirs, not yours.
            let text = match (*bombed, *ordered, own) {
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
            let who = [*by, *from]
                .into_iter()
                .filter(|id| !id.is_barbarian())
                .collect();
            (
                *turn,
                "Razed",
                who,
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
                _ => format!("{} went to war with {}", team(*a), object(*b)),
            };
            let yours = ours(*a) || ours(*b);
            let tone = match yours {
                true if by.is_some_and(ours) => "mine",
                true => "against",
                false => "neutral",
            };
            (*turn, "War", leaders(input, &[*a, *b]), text, yours, tone)
        }
        Chronicle::Peace { turn, a, b } => {
            let yours = ours(*a) || ours(*b);
            // Your side comes first.
            let (x, y) = if ours(*b) { (*b, *a) } else { (*a, *b) };
            let text = format!("{} made peace with {}", team(x), team(y));
            (
                *turn,
                "Peace",
                leaders(input, &[*a, *b]),
                text,
                yours,
                tone(yours),
            )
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
            (*turn, "Era", vec![*player], text, yours, tone(yours))
        }
        Chronicle::GreatWork {
            turn,
            player,
            building,
            city,
        } => {
            let yours = mine(*player);
            let text = format!("{} completed {} in {city}", name(*player), the(*building));
            (*turn, "GreatWork", vec![*player], text, yours, tone(yours))
        }
        Chronicle::Wonder {
            turn,
            player,
            wonder,
        } => {
            let yours = mine(*player);
            let text = format!("{} discovered {}", name(*player), wonder.name());
            (*turn, "Wonder", vec![*player], text, yours, tone(yours))
        }
        Chronicle::Eliminated { turn, player } => {
            let yours = mine(*player);
            let who_name = name(*player);
            let text = if !neutral && *player == input.me {
                "Your empire fell".into()
            } else if plural_people(&name_of(input, *player, neutral)) {
                format!("{who_name} were eliminated")
            } else {
                format!("{who_name} was eliminated")
            };
            (
                *turn,
                "Eliminated",
                vec![*player],
                text,
                yours,
                if yours { "against" } else { "neutral" },
            )
        }
        Chronicle::HoldStarted { turn, team: t } => (
            *turn,
            "HoldStarted",
            leaders(input, &[*t]),
            format!("{} reached the VP target and started holding it", team(*t)),
            ours(*t),
            if neutral {
                "neutral"
            } else if ours(*t) {
                "mine"
            } else {
                "against"
            },
        ),
        Chronicle::HoldBroken { turn, team: t } => {
            let who_name = team(*t);
            let members = || input.players.iter().filter(|p| p.team == *t);
            // A holder with every empire gone lost its hold to that, whatever its VP.
            let gone = members().next().is_some()
                && members().all(|p| {
                    input.chronicle.iter().any(|e| {
                        matches!(e, Chronicle::Eliminated { turn: fell, player } if *player == p.id && fell <= turn)
                    })
                });
            let how = if !gone {
                format!("{who_name} fell below the VP target")
            } else if who_name == "You" {
                "Your empire fell".into()
            } else if (!ours(*t) && members().count() > 1)
                || plural_people(&team_of(input, *t, neutral))
            {
                format!("{who_name} were eliminated")
            } else {
                format!("{who_name} was eliminated")
            };
            (
                *turn,
                "HoldBroken",
                leaders(input, &[*t]),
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
            "Won",
            leaders(input, &[*t]),
            format!("{} won{}", team(*t), victory_suffix(reason)),
            !neutral,
            if neutral {
                "neutral"
            } else if ours(*t) {
                "mine"
            } else {
                "against"
            },
        ),
        Chronicle::Drawn { turn } => (
            *turn,
            "Drawn",
            Vec::new(),
            "The game ended in a draw".into(),
            !neutral,
            "neutral",
        ),
    };
    Told {
        entry: Entry {
            turn,
            icon: match c {
                Chronicle::Founded { .. } => "emblem-founded",
                Chronicle::Captured { .. } | Chronicle::Liberated { .. } => "emblem-captured",
                Chronicle::Razed { .. } => "ui-alert",
                Chronicle::War { .. } => "unit-spearman",
                Chronicle::Peace { .. } => "treaty-peace",
                Chronicle::Era { .. } => "emblem-tech",
                Chronicle::GreatWork { .. } => "emblem-greatwork",
                Chronicle::Wonder { .. } => "emblem-ruin",
                Chronicle::Won { .. } | Chronicle::Drawn { .. } => "emblem-milestone",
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
        kind,
        who,
        yours,
        major: matches!(
            c,
            Chronicle::Won { .. }
                | Chronicle::Drawn { .. }
                | Chronicle::Eliminated { .. }
                | Chronicle::HoldStarted { .. }
                | Chronicle::HoldBroken { .. }
                | Chronicle::GreatWork { .. }
                | Chronicle::Era { first: true, .. }
        ),
        battle: matches!(
            c,
            Chronicle::War { .. }
                | Chronicle::Captured { .. }
                | Chronicle::Liberated { .. }
                | Chronicle::Razed { .. }
        ),
        size: match c {
            Chronicle::Won { .. } | Chronicle::Drawn { .. } => 0,
            Chronicle::Eliminated { player, .. } if !neutral && *player == input.me => 0,
            Chronicle::Captured { .. }
            | Chronicle::Liberated { .. }
            | Chronicle::Razed { ordered: false, .. }
            | Chronicle::Eliminated { .. }
            | Chronicle::HoldStarted { .. }
            | Chronicle::HoldBroken { .. }
            | Chronicle::GreatWork { .. } => {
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
fn name_of(input: &InputRef<'_>, id: PlayerId, neutral: bool) -> String {
    if !neutral && id == input.me {
        return "You".into();
    }
    match input.players.iter().find(|p| p.id == id) {
        Some(p) => input.player_name(p),
        None if id.is_barbarian() => "Barbarians".into(),
        None => format!("Empire {}", u32::from(id.0) + 1),
    }
}

fn team_of(input: &InputRef<'_>, team: TeamId, neutral: bool) -> String {
    if neutral || team != input.team {
        input.empire_name(team)
    } else if input.players.iter().filter(|p| p.team == team).count() > 1 {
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

fn series(
    input: &InputRef<'_>,
    id: PlayerId,
    of: impl Fn(&EmpireSeriesRef<'_>) -> Vec<i64>,
) -> Vec<i64> {
    input.series_for(id).map(of).unwrap_or_default()
}

fn ints<T: Copy + Into<i64>>(values: &[T]) -> Vec<i64> {
    values.iter().map(|v| (*v).into()).collect()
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
    use legatum_core::Terrain;
    use legatum_core::history::GameHistory;
    use legatum_core::scoring::ScorePart;
    use legatum_core::state::{GameSetup, Map, PlayerSetup};
    use legatum_core::view::player_view;

    const NO_INK: fn(PlayerId) -> String = |_| String::new();

    fn founded(turn: u32, p: u8, city: &str) -> Chronicle {
        Chronicle::Founded {
            turn,
            player: PlayerId(p),
            city: city.into(),
        }
    }
    fn captured(turn: u32, by: u8, from: u8, city: &str) -> Chronicle {
        Chronicle::Captured {
            turn,
            by: PlayerId(by),
            from: PlayerId(from),
            city: city.into(),
        }
    }
    fn razed(turn: u32, by: u8, from: u8, city: &str, ordered: bool, bombed: bool) -> Chronicle {
        Chronicle::Razed {
            turn,
            by: PlayerId(by),
            from: PlayerId(from),
            city: city.into(),
            ordered,
            bombed,
        }
    }
    fn war(turn: u32, a: u8, b: u8, by: Option<u8>) -> Chronicle {
        Chronicle::War {
            turn,
            a: TeamId(a),
            b: TeamId(b),
            by: by.map(TeamId),
        }
    }
    fn peace(turn: u32, a: u8, b: u8) -> Chronicle {
        Chronicle::Peace {
            turn,
            a: TeamId(a),
            b: TeamId(b),
        }
    }
    fn elim(turn: u32, p: u8) -> Chronicle {
        Chronicle::Eliminated {
            turn,
            player: PlayerId(p),
        }
    }
    fn won(turn: u32, t: u8, reason: &str) -> Chronicle {
        Chronicle::Won {
            turn,
            team: TeamId(t),
            reason: reason.into(),
        }
    }

    fn empire_history(vp: &[u32]) -> EmpireHistory {
        EmpireHistory {
            vp: vp.to_vec(),
            cities: vec![2; vp.len()],
            population: vec![5; vp.len()],
            science: vec![3; vp.len()],
            gold: vec![50; vp.len()],
            army: (0..vp.len()).map(|i| 10 + i as i32).collect(),
            techs: vec![4; vp.len()],
            ..Default::default()
        }
    }

    fn base_history() -> GameHistory {
        let mut e0 = empire_history(&[0, 1, 2, 4, 8, 10]);
        e0.era = vec![1, 1, 2, 2, 3, 3];
        let mut e1 = empire_history(&[0, 1, 2, 3, 3, 4]);
        e1.era = vec![1, 1, 1, 2, 2, 3];
        let mut e2 = empire_history(&[0, 0, 1, 1, 0, 0]);
        e2.era = vec![1, 1, 1, 2, 2, 2];
        e2.cities = vec![1, 1, 1, 1, 0, 0];
        GameHistory {
            first_turn: 1,
            empires: vec![e0, e1, e2],
            chronicle: vec![
                founded(1, 0, "Bern"),
                founded(1, 1, "Karakorum"),
                war(3, 1, 2, Some(1)),
                Chronicle::Era {
                    turn: 3,
                    player: PlayerId(0),
                    era: 2,
                    first: true,
                },
                captured(4, 1, 2, "Sparta"),
                elim(4, 2),
                war(5, 0, 1, Some(1)),
                won(6, 0, "Player 1 held 10 of 10 VP for 10 turns"),
            ],
            ..Default::default()
        }
    }

    fn finished_view(factions: &[Faction], history: Option<GameHistory>) -> PlayerView {
        let players = factions
            .iter()
            .enumerate()
            .map(|(i, &faction)| PlayerSetup {
                name: if i == 0 {
                    "Player 1".into()
                } else {
                    format!("AI {}", i + 1)
                },
                faction,
                team: TeamId(i as u8),
                is_human: i == 0,
                difficulty: Default::default(),
                search: false,
                experimental: false,
            })
            .collect();
        let setup = GameSetup {
            seed: 7,
            width: 8,
            height: 6,
            players,
            turn_limit: Some(150),
            legacy_all_war: false,
            ai_alliances: false,
            barbarians: false,
            rule_experiments: Default::default(),
            deals: true,
            blitz: false,
            industry: false,
        };
        let state = legatum_core::game::blank_game(&setup, Map::new(8, 6, Terrain::Grassland));
        let mut v = player_view(&state, PlayerId(0));
        v.finished = true;
        v.winner = Some(TeamId(0));
        for s in &mut v.standings {
            s.target = 10;
        }
        v.history = history;
        v
    }

    fn sample_view(history: Option<GameHistory>) -> PlayerView {
        let mut v = finished_view(
            &[Faction::Switzerland, Faction::Mongols, Faction::Sparta],
            history,
        );
        v.players[2].alive = false;
        v
    }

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

    #[test]
    fn none_without_recorded_history() {
        assert!(game_report(&sample_view(None), NO_INK).is_none());
        let empty = GameHistory {
            first_turn: 1,
            ..Default::default()
        };
        assert!(game_report(&sample_view(Some(empty)), NO_INK).is_none());
    }

    #[test]
    fn ordered_burn_is_razed_and_not_counted_as_second_conquest() {
        let mut h = base_history();
        h.chronicle.push(razed(5, 1, 2, "Sparta", true, false));
        let report = game_report(&sample_view(Some(h)), NO_INK).unwrap();
        let stat = |id: u8| {
            report
                .stats
                .iter()
                .find(|r| r.empire_id == PlayerId(id))
                .unwrap()
        };
        assert_eq!((stat(1).captured, stat(1).lost), (1, 0));
        assert_eq!((stat(2).captured, stat(2).lost), (0, 1));
        assert!(
            report
                .timeline
                .iter()
                .any(|e| e.text == "The Mongols razed Sparta")
        );
    }

    #[test]
    fn captured_then_ordered_razed_counts_as_taken_not_lost() {
        let mut h = base_history();
        h.chronicle = vec![
            captured(3, 0, 1, "Alpha"),
            razed(4, 0, 1, "Alpha", true, false),
        ];
        let report = game_report(&sample_view(Some(h)), NO_INK).unwrap();
        assert_eq!(
            report.tallies.iter().find(|t| t.mine).unwrap().text,
            "0 wars · 1 city taken"
        );
        assert_eq!(
            report.tallies.iter().find(|t| !t.mine).unwrap().text,
            "0 wars · 1 city lost"
        );
        assert_eq!(report.battles.len(), 2);
    }

    #[test]
    fn ranks_score_game_by_final_score_without_vp_target() {
        let mut h = base_history();
        h.empires.push(empire_history(&[0, 0, 0, 0, 0, 0]));
        h.chronicle = vec![won(
            6,
            1,
            "AI 2 has the highest score (900) at the turn limit",
        )];
        let mut v = finished_view(
            &[
                Faction::Switzerland,
                Faction::Mongols,
                Faction::Sparta,
                Faction::Rome,
            ],
            Some(h),
        );
        v.winner = Some(TeamId(1));
        for (p, pts) in v.players.iter_mut().zip([300u32, 900, 0, 500]) {
            p.score = vec![(ScorePart::Cities, 1, pts)];
        }
        let report = game_report(&v, NO_INK).unwrap();
        let ranked: Vec<_> = report
            .stats
            .iter()
            .map(|r| (r.empire_id.0, r.score))
            .collect();
        assert_eq!(ranked, [(1, 900), (3, 500), (0, 300), (2, 0)]);
        assert!(report.scored && report.decided_on_score && report.target.is_none());
        assert!(
            report.measures[0]
                .spoken
                .ends_with(" The score decided the game.")
        );
        assert!(!report.measures[1].spoken.contains("The score"));
        let non_score = game_report(&sample_view(Some(base_history())), NO_INK).unwrap();
        assert!(!non_score.scored && non_score.target == Some(10));
    }

    #[test]
    fn decided_on_score_reads_win_reason_and_breaks_vp_tie_by_population() {
        let run = |reason: &str| {
            let (mut e1, mut e2) = (empire_history(&[1, 1]), empire_history(&[1, 1]));
            e1.population = vec![5, 6];
            e2.population = vec![5, 9];
            let h = GameHistory {
                first_turn: 1,
                empires: vec![empire_history(&[1, 2]), e1, e2],
                chronicle: vec![won(6, 0, reason)],
                ..Default::default()
            };
            let mut v = finished_view(
                &[Faction::Switzerland, Faction::Mongols, Faction::Sparta],
                Some(h),
            );
            for p in &mut v.players {
                p.score = vec![(ScorePart::Cities, 1, 300)];
            }
            game_report(&v, NO_INK).unwrap()
        };
        let by_score = run("Player 1 has the highest score (300) at the turn limit");
        assert!(by_score.decided_on_score && by_score.target.is_none());
        assert_eq!(
            by_score.empires.iter().map(|e| e.id.0).collect::<Vec<_>>(),
            [0, 2, 1]
        );
        let by_hold = run("Player 1 held 10 of 10 VP for 10 turns");
        assert!(by_hold.scored && !by_hold.decided_on_score && by_hold.target == Some(10));
        assert!(
            !run("Player 1 holds the last capital: every rival's capital has fallen")
                .decided_on_score
        );
    }

    /// A finished score game of three empires, six turns, as the web sends it: `scores` per empire.
    fn scored_report(
        scores: [&[u32]; 3],
        chronicle: Vec<Chronicle>,
        winner: Option<u8>,
    ) -> GameReport {
        let history = |vp: u32, score: &[u32]| PostGameEmpireHistory {
            vp: vec![vp; 6],
            score: score.to_vec(),
            ..Default::default()
        };
        let input = PostGameInput {
            me: PlayerId(0),
            team: TeamId(0),
            finished: true,
            winner: winner.map(TeamId),
            players: [Faction::Switzerland, Faction::Mongols, Faction::Sparta]
                .into_iter()
                .enumerate()
                .map(|(i, faction)| PostGamePlayer {
                    id: PlayerId(i as u8),
                    name: format!("Player {}", i + 1),
                    faction,
                    team: TeamId(i as u8),
                    alive: i != 2,
                    score: vec![(ScorePart::Cities, 1, scores[i].last().copied().unwrap_or(0))],
                })
                .collect(),
            standings: (0..3)
                .map(|i| PostGameStanding {
                    members: vec![PlayerId(i)],
                    target: 10,
                })
                .collect(),
            history: Some(PostGameHistory {
                first_turn: 1,
                empires: vec![
                    history(0, scores[0]),
                    history(1, scores[1]),
                    history(0, scores[2]),
                ],
                chronicle,
            }),
        };
        let input = InputRef::from_input(&input).unwrap();
        build_report(&input, false, true, NO_INK).unwrap()
    }

    const ZERO_VP_WINNER: [&[u32]; 3] = [
        &[100, 200, 350, 500, 700, 900],
        &[150, 300, 400, 500, 550, 600],
        &[100, 120, 90, 0, 0, 0],
    ];
    const BY_SCORE: &str = "Player 1 has the highest score (900) at the turn limit";

    #[test]
    fn score_leads_the_measures_when_it_decided_the_game() {
        let r = scored_report(
            ZERO_VP_WINNER,
            vec![elim(4, 2), won(6, 0, BY_SCORE)],
            Some(0),
        );
        let score = &r.measures[0];
        assert_eq!(
            (score.label, score.target, score.high),
            ("Score", None, 900)
        );
        assert_eq!(
            score.note,
            "The score decided the game. Score at the end of each turn"
        );
        assert!(score.spoken.ends_with(" The score decided the game."));
        // The winner never had a VP: its score still climbs. The fallen empire's line stops on the turn it fell.
        assert_eq!(score.lines[0].values, [100, 200, 350, 500, 700, 900]);
        assert_eq!(score.lines[2].values, [100, 120, 90, 0]);
        assert_eq!(r.measures[1].label, "VP");
        assert!(r.measures[1].lines.iter().any(|l| l.values == [0; 6]));
    }

    #[test]
    fn vp_leads_without_a_whole_score_series_or_after_an_early_win() {
        let labels = |r: &GameReport| r.measures.iter().map(|m| m.label).collect::<Vec<_>>();
        let by_score = || vec![won(6, 0, BY_SCORE)];
        let mut short = ZERO_VP_WINNER;
        short[1] = &[300, 400, 500, 550, 600];
        let mut none = ZERO_VP_WINNER;
        none[2] = &[];
        for scores in [short, none, [&[], &[], &[]]] {
            let r = scored_report(scores, by_score(), Some(0));
            assert!(r.decided_on_score);
            assert_eq!(labels(&r), ["VP"]);
        }
        for reason in [
            "Player 1 held 10 of 10 VP for 10 turns",
            "Player 1 holds the last capital: every rival's capital has fallen",
        ] {
            let r = scored_report(ZERO_VP_WINNER, vec![won(6, 0, reason)], Some(0));
            assert_eq!((labels(&r), r.target), (vec!["VP"], Some(10)));
        }
    }

    #[test]
    fn the_scores_the_engine_recorded_reach_the_report() {
        let mut h = base_history();
        for (e, score) in h.empires.iter_mut().zip(ZERO_VP_WINNER) {
            e.score = score.to_vec();
        }
        h.chronicle = vec![elim(4, 2), won(6, 0, BY_SCORE)];
        let mut v = sample_view(Some(h));
        for (p, score) in v.players.iter_mut().zip(ZERO_VP_WINNER) {
            p.score = vec![(ScorePart::Cities, 1, score[5])];
        }
        let r = game_report(&v, NO_INK).unwrap();
        assert_eq!(r.measures[0].label, "Score");
        assert_eq!(
            r.measures[0].lines[0].values,
            [100, 200, 350, 500, 700, 900]
        );
    }

    #[test]
    fn a_drawn_score_game_is_told_by_score() {
        // `Chronicle::Drawn` keeps no reason, so every draw in a score game counts as one on score.
        let r = scored_report(ZERO_VP_WINNER, vec![Chronicle::Drawn { turn: 6 }], None);
        assert!(r.decided_on_score && r.target.is_none());
        assert_eq!(r.measures[0].label, "Score");
    }

    #[test]
    fn orders_empires_winner_first_then_vp_and_names_viewer_you() {
        let report = game_report(&sample_view(Some(base_history())), NO_INK).unwrap();
        assert_eq!(
            report.empires.iter().map(|e| e.id.0).collect::<Vec<_>>(),
            [0, 1, 2]
        );
        assert_eq!(
            (&*report.empires[0].label, &*report.empires[0].name),
            ("You", "Switzerland")
        );
        assert!(report.empires[0].mine && report.empires[0].winner);
        assert_eq!(report.empires[1].label, "Mongols");
        assert_eq!(
            (
                report.first_turn,
                report.last_turn,
                report.target,
                report.partial
            ),
            (1, 6, Some(10), false)
        );
        assert_eq!(report.empires[2].fell, Some(4));
        assert_eq!(
            report.measures[0]
                .lines
                .iter()
                .find(|l| l.name == "Sparta")
                .unwrap()
                .values
                .len(),
            4
        );
        assert_eq!(
            report.measures[0]
                .lines
                .iter()
                .find(|l| l.name == "You")
                .unwrap()
                .values
                .len(),
            6
        );
    }

    #[test]
    fn era_bands_start_at_first_empire_and_fall_back_to_chronicle() {
        let report = game_report(&sample_view(Some(base_history())), NO_INK).unwrap();
        assert_eq!(
            report.eras,
            vec![
                EraBand {
                    era: 2,
                    name: "Classical".into(),
                    turn: 3,
                    by: Some(PlayerId(0))
                },
                EraBand {
                    era: 3,
                    name: "Medieval".into(),
                    turn: 5,
                    by: Some(PlayerId(0))
                },
            ]
        );
        // Verify exact era-group turn bounds (mirrors TS `timelineByEra`: [[1, 1, 2], [2, 3, 4], [3, 5, 6]]).
        let era_at = |turn: u32| {
            report
                .eras
                .iter()
                .rev()
                .find(|b| b.turn <= turn)
                .map_or(1, |b| b.era)
        };
        assert_eq!((era_at(2), era_at(4)), (1, 2));
        let present_eras: std::collections::BTreeSet<u8> =
            report.timeline.iter().map(|t| era_at(t.turn)).collect();
        let bounds: Vec<(u8, u32, u32)> = present_eras
            .into_iter()
            .map(|era| {
                let from = if era == 1 {
                    report.first_turn
                } else {
                    report
                        .eras
                        .iter()
                        .find(|b| b.era == era)
                        .map_or(report.first_turn, |b| b.turn)
                };
                let to = report
                    .eras
                    .iter()
                    .find(|b| b.era > era)
                    .map_or(report.last_turn, |b| b.turn - 1);
                (era, from, to)
            })
            .collect();
        assert_eq!(bounds, [(1, 1, 2), (2, 3, 4), (3, 5, 6)]);
        let mut no_eras = base_history();
        for e in &mut no_eras.empires {
            e.era.clear();
        }
        let fallback = game_report(&sample_view(Some(no_eras)), NO_INK).unwrap();
        assert_eq!(
            fallback.eras,
            vec![EraBand {
                era: 2,
                name: "Classical".into(),
                turn: 3,
                by: Some(PlayerId(0))
            }]
        );
    }

    #[test]
    fn timeline_wording_turning_points_and_markers() {
        let report = game_report(&sample_view(Some(base_history())), NO_INK).unwrap();
        let texts: Vec<_> = report.timeline.iter().map(|t| t.text.as_str()).collect();
        for line in [
            "You founded Bern",
            "The Mongols captured Sparta from Sparta",
            "Sparta was eliminated",
            "The Mongols declared war on you",
            "You entered the Classical era first",
        ] {
            assert!(texts.contains(&line), "missing: {line}");
        }
        assert_eq!(
            *texts.last().unwrap(),
            "You won by holding the 10 VP target for 10 turns"
        );
        let war = report
            .timeline
            .iter()
            .find(|t| t.text == "The Mongols declared war on you")
            .unwrap();
        assert_eq!((war.tone, war.yours), ("against", true));
        let el = report
            .timeline
            .iter()
            .find(|t| t.kind == "Eliminated")
            .unwrap();
        assert_eq!((el.major, el.yours), (true, false));
        let fnd = report
            .timeline
            .iter()
            .find(|t| t.text == "The Mongols founded Karakorum")
            .unwrap();
        assert_eq!((fnd.major, fnd.yours), (false, false));

        assert_eq!(
            report
                .markers
                .iter()
                .map(|m| (m.lane, m.turn))
                .collect::<Vec<_>>(),
            [("war", 3), ("capture", 4), ("war", 5)]
        );
        assert_eq!(
            (report.markers[0].who, report.markers[0].mine),
            (Some(PlayerId(1)), false)
        );
        assert_eq!(
            report
                .markers
                .iter()
                .map(|m| m.text.as_str())
                .collect::<Vec<_>>(),
            [
                "Turn 3: The Mongols declared war on Sparta",
                "Turn 4: The Mongols captured Sparta from Sparta",
                "Turn 5: The Mongols declared war on you",
            ]
        );
    }

    #[test]
    fn win_wording_for_you_your_team_and_rival() {
        for (reason, how) in [
            (
                "held 21 of 10 VP for 10 turns",
                " by holding the 10 VP target for 10 turns",
            ),
            ("is the last team standing", " as the last team standing"),
            (
                "holds the last capital: every rival's capital has fallen",
                " by holding the last capital",
            ),
            (
                "has the most VP (8) at the turn limit",
                " with the most VP (8) at the turn limit",
            ),
            (
                "has the highest score (12400) at the turn limit",
                " with the highest score (12,400) at the turn limit",
            ),
            ("won another way", ""),
        ] {
            let mut h = base_history();
            h.chronicle = vec![won(6, 1, &format!("AI 2 {reason}"))];
            let mut v = sample_view(Some(h));
            v.winner = Some(TeamId(1));
            let rival = game_report(&v, NO_INK).unwrap();
            assert_eq!(
                (&*rival.timeline[0].text, rival.timeline[0].tone),
                (&*format!("The Mongols won{how}"), "against")
            );

            v.history.as_mut().unwrap().chronicle[0] = won(6, 0, &format!("Player 1 {reason}"));
            v.winner = Some(TeamId(0));
            assert_eq!(
                game_report(&v, NO_INK).unwrap().story[0].text,
                format!("You won{how}")
            );
            v.players[1].team = TeamId(0);
            assert_eq!(
                game_report(&v, NO_INK).unwrap().story[0].text,
                format!("Your team won{how}")
            );
        }
    }

    #[test]
    fn no_vp_target_and_team_total_when_team_has_multiple_empires() {
        let mut v = finished_view(
            &[
                Faction::Switzerland,
                Faction::Mongols,
                Faction::Sparta,
                Faction::Rome,
            ],
            Some(GameHistory {
                first_turn: 1,
                empires: vec![
                    empire_history(&[0, 6]),
                    empire_history(&[0, 8]),
                    empire_history(&[0, 3]),
                    empire_history(&[0, 4]),
                ],
                ..Default::default()
            }),
        );
        for p in &mut v.players {
            p.team = TeamId(p.id.0 / 2);
        }
        v.standings.truncate(2);
        for (i, members) in [[PlayerId(0), PlayerId(1)], [PlayerId(2), PlayerId(3)]]
            .into_iter()
            .enumerate()
        {
            v.standings[i].team = TeamId(i as u8);
            v.standings[i].members = members.to_vec();
            v.standings[i].target = 20;
        }
        let r_won = game_report(&v, NO_INK).unwrap();
        assert!(r_won.target.is_none() && !r_won.measures[0].spoken.contains("target"));
        assert_eq!(
            r_won.team_total,
            Some(TeamTotal {
                name: "Your team".into(),
                value: "14 VP".into()
            })
        );

        v.winner = Some(TeamId(1));
        assert_eq!(
            game_report(&v, NO_INK).unwrap().team_total,
            Some(TeamTotal {
                name: "Sparta & Rome".into(),
                value: "7 VP".into()
            })
        );
        v.winner = None;
        assert_eq!(
            game_report(&v, NO_INK).unwrap().team_total,
            r_won.team_total
        );
        v.winner = Some(TeamId(0));
        for p in &mut v.players {
            p.score = vec![(ScorePart::Cities, 1, 600 + u32::from(p.id.0))];
        }
        assert_eq!(
            game_report(&v, NO_INK).unwrap().team_total,
            Some(TeamTotal {
                name: "Your team".into(),
                value: "Score 1,201".into()
            })
        );
    }

    #[test]
    fn teammate_vs_own_razed_city() {
        let mut h = base_history();
        h.chronicle = vec![
            razed(5, 1, 2, "Sparta", false, false),
            razed(5, 1, 2, "Beta", false, true),
            razed(5, 1, 0, "Bern", false, false),
            razed(5, 1, 0, "Delta", false, true),
        ];
        let mut v = sample_view(Some(h));
        v.players[2].team = TeamId(0);
        let report = game_report(&v, NO_INK).unwrap();
        let pairs: Vec<_> = report
            .timeline
            .iter()
            .map(|t| (t.text.as_str(), t.tone))
            .collect();
        assert_eq!(
            pairs,
            [
                ("The Mongols sacked Sparta, a city of Sparta", "against"),
                (
                    "The Mongols bombarded Beta to ruins (a city of Sparta)",
                    "against"
                ),
                ("The Mongols sacked Bern, one of your cities", "against"),
                (
                    "The Mongols bombarded Delta to ruins (one of your cities)",
                    "against"
                ),
            ]
        );
    }

    #[test]
    fn people_with_the_team_names_and_peace_or_undeclared_war() {
        let mut h = base_history();
        h.chronicle = vec![
            captured(4, 0, 1, "Karakorum"),
            peace(5, 0, 1),
            Chronicle::HoldStarted {
                turn: 5,
                team: TeamId(1),
            },
        ];
        let mut v = sample_view(Some(h));
        let texts: Vec<_> = game_report(&v, NO_INK)
            .unwrap()
            .timeline
            .into_iter()
            .map(|t| t.text)
            .collect();
        assert_eq!(
            texts,
            [
                "You captured Karakorum from the Mongols",
                "You made peace with the Mongols",
                "The Mongols reached the VP target and started holding it",
            ]
        );
        v.players[2].team = TeamId(1);
        assert_eq!(
            game_report(&v, NO_INK)
                .unwrap()
                .timeline
                .last()
                .unwrap()
                .text,
            "The Mongols and Sparta reached the VP target and started holding it"
        );

        let mut v2 = finished_view(
            &[
                Faction::Switzerland,
                Faction::Mongols,
                Faction::Sparta,
                Faction::Rome,
                Faction::Athens,
            ],
            Some(GameHistory {
                first_turn: 1,
                empires: (0..5).map(|_| empire_history(&[0, 1])).collect(),
                chronicle: vec![peace(5, 1, 4), war(6, 1, 4, None), war(6, 1, 0, None)],
                ..Default::default()
            }),
        );
        v2.players[2].team = TeamId(1);
        v2.players[3].team = TeamId(4);
        v2.players[4].team = TeamId(0);
        let t2: Vec<_> = game_report(&v2, NO_INK)
            .unwrap()
            .timeline
            .into_iter()
            .map(|t| t.text)
            .collect();
        assert_eq!(
            t2,
            [
                "The Mongols and Sparta made peace with Rome",
                "The Mongols and Sparta went to war with Rome",
                "The Mongols and Sparta went to war with your team",
            ]
        );
    }

    #[test]
    fn plural_people_take_a_plural_verb() {
        let mut h = base_history();
        h.chronicle = vec![elim(5, 1), elim(5, 2)];
        let v = finished_view(
            &[Faction::Switzerland, Faction::Inca, Faction::Athens],
            Some(h),
        );
        let texts: Vec<_> = game_report(&v, NO_INK)
            .unwrap()
            .story
            .into_iter()
            .map(|t| t.text)
            .collect();
        assert_eq!(texts[0], "The Inca were eliminated");
        assert_eq!(texts[1], "Athens was eliminated");
    }

    #[test]
    fn drawn_game_kept_in_timeline() {
        let mut h = base_history();
        h.chronicle = vec![Chronicle::Drawn { turn: 6 }];
        let mut v = sample_view(Some(h));
        v.winner = None;
        let report = game_report(&v, NO_INK).unwrap();
        assert_eq!(
            (&*report.timeline[0].text, report.timeline[0].tone),
            ("The game ended in a draw", "neutral")
        );
    }

    #[test]
    fn production_and_territory_only_when_recorded_and_stats_summed() {
        let report = game_report(&sample_view(Some(base_history())), NO_INK).unwrap();
        let labels: Vec<_> = report.measures.iter().map(|m| m.label).collect();
        assert!(!labels.contains(&"Production") && !labels.contains(&"Territory"));
        assert!(report.stats.iter().all(|r| r.production == 0));

        fn stat(r: &GameReport, id: u8) -> &StatRow {
            r.stats
                .iter()
                .find(|x| x.empire_id == PlayerId(id))
                .unwrap()
        }
        let you = stat(&report, 0);
        assert_eq!(
            (
                you.vp,
                you.peak_vp,
                you.cities,
                you.science,
                you.peak_army,
                you.founded,
                you.captured,
                you.wars
            ),
            (10, 10, 2, 18, 15, 1, 0, 1)
        );
        assert_eq!(
            (
                stat(&report, 1).captured,
                stat(&report, 1).wars,
                stat(&report, 2).lost
            ),
            (1, 2, 1)
        );

        let mut kept = base_history();
        for e in &mut kept.empires {
            e.production = vec![4; e.vp.len()];
            e.territory = vec![9; e.vp.len()];
        }
        let with_kept = game_report(&sample_view(Some(kept)), NO_INK).unwrap();
        let kept_labels: Vec<_> = with_kept.measures.iter().map(|m| m.label).collect();
        assert!(kept_labels.contains(&"Production") && kept_labels.contains(&"Territory"));
        assert_eq!(stat(&with_kept, 0).production, 24);
    }

    #[test]
    fn partial_record_starting_mid_game() {
        let mut h = base_history();
        h.first_turn = 40;
        let report = game_report(&sample_view(Some(h)), NO_INK).unwrap();
        assert_eq!(
            (report.partial, report.first_turn, report.last_turn),
            (true, 40, 45)
        );
    }

    #[test]
    fn story_picks_biggest_moments_with_kind_diversity_and_winning_hold() {
        let mut h = base_history();
        h.chronicle = vec![
            founded(1, 0, "Bern"),
            war(20, 0, 1, Some(1)),
            captured(25, 1, 0, "Bern"),
        ];
        h.chronicle
            .extend((30..=38).map(|t| captured(t, 0, 1, &format!("City {t}"))));
        h.chronicle.push(razed(40, 0, 1, "City 38", true, false));
        h.chronicle
            .extend((41..=48).map(|t| founded(t, 0, &format!("Town {t}"))));
        h.chronicle
            .push(won(202, 0, "Player 1 is the last team standing"));
        let report = game_report(&sample_view(Some(h)), NO_INK).unwrap();
        assert_eq!(
            report.story.iter().map(|t| t.turn).collect::<Vec<_>>(),
            [25, 30, 31, 32, 33, 34, 35, 202]
        );

        let mut h2 = base_history();
        h2.chronicle = vec![
            Chronicle::HoldStarted {
                turn: 100,
                team: TeamId(1),
            },
            Chronicle::HoldBroken {
                turn: 104,
                team: TeamId(1),
            },
        ];
        h2.chronicle
            .extend((110..=118).map(|t| captured(t, 0, 1, &format!("City {t}"))));
        h2.chronicle.push(Chronicle::HoldStarted {
            turn: 239,
            team: TeamId(1),
        });
        h2.chronicle
            .push(won(248, 1, "AI 2 held 10 of 10 VP for 10 turns"));
        let r2 = game_report(&sample_view(Some(h2)), NO_INK).unwrap();
        assert_eq!(
            r2.story.iter().map(|t| t.turn).collect::<Vec<_>>(),
            [110, 111, 112, 113, 114, 115, 239, 248]
        );
    }

    #[test]
    fn winning_hold_ignores_seat_name_containing_vp_for() {
        assert!(won_by_hold("Player 1 held 10 of 10 VP for 10 turns"));
        assert!(won_by_hold("Player 1 held 10 of 10 VP for 1 turn"));
        assert!(!won_by_hold("10 VP for me is the last team standing"));
        assert!(!won_by_hold("10 VP for me held 10 turns"));
        assert!(!won_by_hold("AI 2 held 10 of 10 VP for  turns"));

        // Regression from PR #3296 review: a rival's broken hold at T100 must NOT be promoted
        // when the win reason is last-team-standing for a seat named "10 VP for me".
        let mut h = base_history();
        h.chronicle = vec![
            Chronicle::HoldStarted {
                turn: 100,
                team: TeamId(1),
            },
            Chronicle::HoldBroken {
                turn: 104,
                team: TeamId(1),
            },
        ];
        h.chronicle
            .extend((110..=118).map(|t| captured(t, 0, 1, &format!("City {t}"))));
        h.chronicle
            .push(won(202, 1, "10 VP for me is the last team standing"));
        let mut v = sample_view(Some(h));
        v.winner = Some(TeamId(1));
        v.players[1].name = "10 VP for me".into();
        let report = game_report(&v, NO_INK).unwrap();
        assert_eq!(
            report.story.iter().map(|t| t.turn).collect::<Vec<_>>(),
            [110, 111, 112, 113, 114, 115, 116, 202]
        );
    }

    #[test]
    fn hold_broken_wording_for_elimination_vs_vp_drop() {
        let ended = |mut v: PlayerView, team: u8, fallen: &[u8]| {
            let mut chronicle: Vec<_> = fallen.iter().map(|&p| elim(90, p)).collect();
            chronicle.push(Chronicle::HoldBroken {
                turn: 90,
                team: TeamId(team),
            });
            v.history.as_mut().unwrap().chronicle = chronicle;
            game_report(&v, NO_INK)
                .unwrap()
                .story
                .last()
                .unwrap()
                .text
                .clone()
        };
        let v = sample_view(Some(base_history()));
        assert_eq!(
            ended(v.clone(), 2, &[]),
            "Sparta fell below the VP target, so the hold ended"
        );
        assert_eq!(
            ended(v.clone(), 2, &[2]),
            "Sparta was eliminated, so the hold ended"
        );
        assert_eq!(
            ended(v.clone(), 0, &[0]),
            "Your empire fell, so the hold ended"
        );
        let mut allied = v.clone();
        allied.players[1].team = TeamId(0);
        assert_eq!(
            ended(allied.clone(), 0, &[1]),
            "Your team fell below the VP target, so the hold ended"
        );
        assert_eq!(
            ended(allied, 0, &[1, 0]),
            "Your team was eliminated, so the hold ended"
        );
        let mut rival_team = v;
        rival_team.players[1].team = TeamId(2);
        assert_eq!(
            ended(rival_team, 2, &[1, 2]),
            "The Mongols and Sparta were eliminated, so the hold ended"
        );
    }

    #[test]
    fn entry_marks_gains_and_losses_but_not_declared_war() {
        let mut h = base_history();
        h.chronicle.push(war(5, 0, 2, Some(0)));
        let report = game_report(&sample_view(Some(h)), NO_INK).unwrap();
        for line in report.story.iter().chain(&report.battles) {
            let declared = line.text.starts_with("You declared war");
            let expected = if line.tone == "against" {
                "bad"
            } else if line.tone == "mine" && !declared {
                "good"
            } else {
                ""
            };
            assert_eq!(line.mark, expected, "{}", line.text);
        }
        assert!(
            report
                .battles
                .iter()
                .any(|b| b.text.starts_with("You declared war"))
        );
        assert!(report.battles.iter().any(|b| b.mark == "bad"));
    }

    #[test]
    fn neutral_observer_mode_avoids_you_and_mine() {
        let report = game_report_with(&sample_view(Some(base_history())), true, NO_INK).unwrap();
        assert!(report.neutral);
        assert_eq!(
            report
                .empires
                .iter()
                .map(|e| e.label.as_str())
                .collect::<Vec<_>>(),
            ["Switzerland", "Mongols", "Sparta"]
        );
        assert!(report.empires.iter().all(|e| !e.mine));
        let texts: Vec<_> = report.timeline.iter().map(|t| t.text.as_str()).collect();
        assert!(texts.contains(&"Switzerland founded Bern"));
        assert!(texts.contains(&"The Mongols declared war on Switzerland"));
        assert!(texts.contains(&"Switzerland entered the Classical era first"));
        assert_eq!(
            *texts.last().unwrap(),
            "Switzerland won by holding the 10 VP target for 10 turns"
        );
        assert!(
            report
                .timeline
                .iter()
                .all(|t| !t.yours && t.tone == "neutral")
        );
        assert!(report.markers.iter().all(|m| !m.mine));
    }
}
