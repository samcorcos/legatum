//! The native screens' game moments (`plans/native-client.md` Phase 2b): the big events the web game shows as
//! held plates or films (`app/src/mobile/moments/`, `app/src/celebrate/moments.ts`), found here from a resolved
//! turn's events so they are testable on Linux. A war declared on you and a broken treaty (`alarms.rs`), a city you
//! lost, your own new era, a new Age's score check, an empire met (`meetings.rs`), a world wonder you finished or lost
//! (built first elsewhere, or taken with its city), a technology you finished (`unlocks.rs`), any team reaching its
//! victory target, your empire's fall, and the end of the game; your team's every VP (`points.rs`), and what is shown
//! once: your first unit of a kind, a natural wonder, the first barbarian raid (`reveals.rs`). The session queues them; the screens show the first,
//! and its filled button puts it away.
//!
//! Each plate is a kicker, a title and a few lines or icon rows, in the web plates' words, with the era painting and a
//! film when the web has one. Smaller events (a city founded) stay in the turn report.

mod alarms;
mod meetings;
mod points;
mod reveals;
mod strips;
mod unlocks;

pub use reveals::Seen;
pub use strips::strips;

use legatum_client::age_cards::price_words;
use legatum_client::deals::thousands;
use legatum_client::diplomacy::{
    RaceTeam, empire_name, final_race, is_score_game, plural_name, verb_for,
};
use legatum_client::ledger::hold_when;
use legatum_client::pickers::item_name;
use legatum_client::report::{cap, with_the};
use legatum_core::history::Chronicle;
use legatum_core::view::PlayerView;
use legatum_core::{
    BuildingKind, CityId, Event, Faction, Hex, PlayerId, ProductionItem, TeamId,
    data::VP_HOLD_TURNS,
};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// One moment, as the screens draw it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Moment {
    /// Its place in the session's queue (set when queued): a new id is a new moment.
    pub id: u32,
    /// "vp", "unit", "natural" (a natural wonder), "raid" (a film with no plate),
    /// "war", "ally_war", "breach", "alliance_ended", "era", "age", "meeting", "tech", "wonder", "wonder_lost",
    /// "city_lost", "hold", "fallen", "victory", "defeat" or "draw".
    pub kind: &'static str,
    pub kicker: String,
    pub title: String,
    /// At most three short lines.
    pub lines: Vec<String>,
    /// "good", "bad" or "neutral": a loss is told in the bad colour and its painting greyed.
    pub tone: &'static str,
    /// The era painting under the title, a path inside the app's web folder (`tools/release/app-dist.sh`).
    pub art: Option<String>,
    /// The film that plays first, a path inside the app's web folder (`bundle-films.mjs`).
    pub film: Option<String>,
    /// Where it happened: the quiet Show on map.
    pub at: Option<Hex>,
    /// The score check's VP: your team's, the target, and the new Age card's VP while it is unpaid.
    pub vp: Option<MomentVp>,
    /// The new Age's card, as one row.
    pub card: Option<MomentCard>,
    /// A point scored: the next one within reach.
    pub next: Option<MomentNext>,
    /// The end of the game: the first three, the winner first.
    pub standings: Vec<MomentStanding>,
    /// The people it is about ("Rome"): their leader's portrait, drawn on the era's painting; an alarm shows their
    /// painting across the top.
    pub people: Option<String>,
    pub figure: Option<MomentFigure>,
    /// The empire the quiet button's "diplomacy" opens.
    pub team: Option<TeamId>,
    /// First contact: how its people greet you, in their language.
    pub greeting: Option<MomentGreeting>,
    /// Icon rows under the lines: an alarm's facts, a people's strength and price.
    pub facts: Vec<MomentFact>,
    /// A technology's first unlocks, a row each.
    pub unlocks: Vec<MomentUnlock>,
    /// A war's armies, yours first.
    pub army: Vec<MomentArmy>,
    /// The filled button's words.
    pub primary: String,
    /// What the filled button does after putting the moment away: "research" opens the Research page,
    /// "production" the city's Production page, "race" the victory race, "pay" pays the Age's card this turn,
    /// "choose_veterans" opens a Triumph's Pay page, "show" takes the map to `at`, "title" leaves the game.
    /// None: just put it away.
    pub action: Option<&'static str>,
    /// The city `action` "production" is for.
    pub city: Option<CityId>,
    /// The Age whose card `action` "pay" pays (1-based).
    pub era: Option<u8>,
    /// The quiet button beside the filled one ("Later", "Not now", "Back to title").
    pub later: Option<&'static str>,
    /// What the quiet button does after putting the moment away: "title" leaves the game, "diplomacy" opens `team`'s
    /// page. None: nothing more.
    pub later_action: Option<&'static str>,
    /// Shown again from the dock's Final standings button: no arrival haptic and no film.
    pub replay: bool,
    /// A wonder taken with its city: an alarm, as the city's own loss is; a wonder race lost is only news.
    #[serde(skip)]
    pub captured: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MomentVp {
    pub have: u32,
    pub target: u32,
    /// The new Age card's VP, outlined after the filled boxes until it is paid.
    pub fresh: u32,
    /// The VP this plate is about, already counted in `have`.
    pub gained: u32,
    /// A score game: the points those add.
    pub score: Option<u32>,
    /// Who holds them, as the plate says it: "You" or "Your team".
    pub who: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MomentCard {
    /// "Tribute".
    pub name: String,
    /// "Pay 600 Gold. Ready to pay." or "Paid. Yours for good."
    pub text: String,
    pub vp: u32,
    pub paid: bool,
    /// What paying it now leaves you with ("Your research stops until the Science is paid. Rivals will see this.").
    pub risk: Option<String>,
    /// Another Age's payment already queued, which Pay would replace: "Replaces your payment for the Tribute."
    /// (set from this turn's orders as the snapshot is made).
    pub replaces: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MomentNext {
    /// "Tribute".
    pub title: String,
    /// "Medieval Age card · You have 120 of 450 Gold".
    pub text: String,
    /// "1 VP".
    pub worth: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MomentStanding {
    pub name: String,
    /// Its place, 1-based, ties sharing one (from the ranking, never the row's index).
    pub rank: usize,
    pub vp: u32,
    /// A score game's score (Blitz), which decides it: shown in place of the VP.
    pub score: Option<u32>,
    pub mine: bool,
    pub alive: bool,
    /// The people that lead it ("Rome"), for their portrait; none while unmet.
    pub people: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MomentGreeting {
    /// "Salvete."
    pub native: String,
    /// "Greetings."
    pub meaning: String,
}

/// One icon row (`Row` in `WarPeacePlate.tsx`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MomentFact {
    /// The icon's web name ("unit-spearman").
    pub icon: String,
    /// "good", "bad" or "neutral".
    pub tone: &'static str,
    pub text: String,
    /// "Strength" or "Weakness", for a met people's: spoken before the line, and the line takes the tone's color.
    pub label: Option<&'static str>,
}

impl MomentFact {
    fn new(icon: &str, tone: &'static str, text: String) -> MomentFact {
        MomentFact {
            icon: icon.into(),
            tone,
            text,
            label: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MomentUnlock {
    pub picture: crate::art::Picture,
    /// "Workshop", "+1 Food in every city".
    pub name: String,
    /// "80 Production · 4 turns in Memphis", or why this empire cannot build it. None for a rule: its name says it.
    pub text: Option<String>,
}

/// What stands on the era's painting: a wonder, or a technology's first unit or building.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MomentFigure {
    /// Its file under the app's `public/terrain`, 256 px.
    pub art: String,
    pub unit: bool,
}

impl MomentFigure {
    /// Every people builds the same wonder.
    fn wonder(building: BuildingKind) -> Option<MomentFigure> {
        MomentFigure::of(&ProductionItem::Building { building }, Faction::Rome)
    }

    /// None for what stands nowhere: a tile improvement, a project.
    fn of(item: &ProductionItem, faction: Faction) -> Option<MomentFigure> {
        let unit = match item {
            ProductionItem::Unit { .. } => true,
            ProductionItem::Building { .. } | ProductionItem::Wonder { .. } => false,
            _ => return None,
        };
        let art = crate::art::item_picture(item, faction).art?;
        Some(MomentFigure {
            art: art.replace("-128.png", "-256.png"),
            unit,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MomentArmy {
    pub name: String,
    pub points: i32,
    pub mine: bool,
}

impl Moment {
    /// What was done to you, or is about to be: it goes ahead of plates left from an earlier turn, and is never put
    /// away unread.
    pub fn alarm(&self) -> bool {
        self.captured
            || matches!(
                self.kind,
                "war" | "hold" | "ally_war" | "city_lost" | "breach" | "alliance_ended"
            )
    }

    /// Kept when the rest are put away at once: an alarm, or the end.
    pub fn must_be_read(&self) -> bool {
        self.alarm() || matches!(self.kind, "fallen" | "victory" | "defeat" | "draw")
    }

    /// The plate while another waits behind it: a button that would open something under that one reads Continue, and
    /// goes on. A war's, or a lost city's, still leaves the map on the danger.
    pub fn with_more_behind(mut self) -> Moment {
        let opens = [
            "research",
            "production",
            "race",
            "show",
            "choose_veterans",
            "game_report",
        ];
        if self.alarm() && self.at.is_some() {
            self.primary = "Continue".into();
            self.action = Some("show");
        } else if self.action.is_some_and(|a| opens.contains(&a)) {
            self.primary = "Continue".into();
            self.action = self.action.filter(|a| *a == "show");
        }
        // How to Play opens over the plate, not under the next.
        if self.action != Some("pay") && !matches!(self.later_action, Some("title" | "guide")) {
            self.later = None;
            self.later_action = None;
        }
        // Nor does a quiet Show on map: the next plate would cover it.
        if self.action != Some("show") {
            self.at = None;
        }
        self
    }

    pub(crate) fn new(
        kind: &'static str,
        kicker: String,
        title: String,
        tone: &'static str,
    ) -> Moment {
        Moment {
            id: 0,
            kind,
            kicker,
            title,
            lines: Vec::new(),
            tone,
            art: None,
            film: None,
            at: None,
            vp: None,
            card: None,
            next: None,
            standings: Vec::new(),
            people: None,
            figure: None,
            team: None,
            greeting: None,
            facts: Vec::new(),
            unlocks: Vec::new(),
            army: Vec::new(),
            primary: "Continue".into(),
            action: None,
            city: None,
            era: None,
            later: None,
            later_action: None,
            replay: false,
            captured: false,
        }
    }
}

/// The cinematics manifest the app's films come from (`app/src/assets/cinematics/manifest.json`).
fn films() -> &'static HashMap<String, String> {
    static FILMS: OnceLock<HashMap<String, String>> = OnceLock::new();
    FILMS.get_or_init(|| {
        let manifest: serde_json::Value = serde_json::from_str(include_str!(
            "../../../app/src/assets/cinematics/manifest.json"
        ))
        .unwrap_or_default();
        let mut out = HashMap::new();
        if let Some(all) = manifest["films"].as_object() {
            for (id, film) in all {
                // The app keeps each film at cinematics/<the URL's path> (`bundle-films.mjs` `bundledPath`).
                let path = film["url"]
                    .as_str()
                    .and_then(|u| u.split_once("://"))
                    .and_then(|(_, rest)| rest.split_once('/'))
                    .map(|(_, path)| format!("cinematics/{path}"));
                if let Some(path) = path {
                    out.insert(id.clone(), path);
                }
            }
        }
        out
    })
}

/// The film `id` (`wonders/GreatLibrary`, `victory`) as the app carries it, if there is one.
pub fn film(id: &str) -> Option<String> {
    films().get(id).cloned()
}

/// The eras as the city art and the films name them (`app/src/map/cityArt.ts` `CITY_ERAS`), 0-based.
const ERA_SLUGS: [&str; 9] = [
    "ancient",
    "classical",
    "medieval",
    "renaissance",
    "industrial",
    "machine",
    "modern",
    "contemporary",
    "future",
];

/// The era painting for a 0-based era (`celebrate/eraArt.ts`), as `app-dist.sh` copies it.
fn era_art(era: usize) -> String {
    format!(
        "terrain/eras/{}-1920.jpg",
        ERA_SLUGS[era.min(ERA_SLUGS.len() - 1)]
    )
}

/// The era every plate paints (`worldEra`, 0-based): your own era, or the latest Age when the world is further on.
fn world_era(view: &PlayerView) -> usize {
    let own = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .map_or(1, |p| p.era.max(1));
    let age = view.eras.last().map_or(1, |e| e.era);
    usize::from(own.max(age)).saturating_sub(1)
}

/// "II", "IX": an Age's numeral.
fn roman(n: u8) -> &'static str {
    const R: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    R.get(usize::from(n)).copied().unwrap_or("")
}

/// "The Medieval Era", but "The Machine Age" for an era whose name is already an Age (`plateText.ts` `eraTitle`).
fn era_title(name: &str) -> String {
    if name.ends_with(" Age") {
        format!("The {name}")
    } else {
        format!("The {name} Era")
    }
}

/// "Medieval Age"; "Machine Age" stays as it is (`data.ts` `ageName`).
fn age_name(name: &str) -> String {
    if name.ends_with(" Age") {
        name.to_string()
    } else {
        format!("{name} Age")
    }
}

fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

fn and(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// "the Library of Alexandria": a wonder's name in a sentence.
fn the(name: &str) -> String {
    if name.starts_with("The ") {
        format!("t{}", &name[1..])
    } else {
        format!("the {name}")
    }
}

/// This seat has not met `team` (`empires.ts` `unmetTeam`): it is never named.
fn unmet(view: &PlayerView, team: TeamId) -> bool {
    use legatum_core::diplomacy::RelationState;
    if team == view.team || view.diplomacy.met.contains(&team) {
        return false;
    }
    !view.diplomacy.relations.iter().any(|r| {
        (r.state == RelationState::War
            || r.state == RelationState::Alliance
            || r.guarantee_until > 0)
            && (r.a == team || r.b == team)
            && (r.a == view.team || r.b == view.team)
    })
}

/// A team's name: its peoples, a player's name added where two share a people; "an unknown empire" unmet.
fn team_label(view: &PlayerView, team: TeamId) -> String {
    if unmet(view, team) {
        return "an unknown empire".into();
    }
    let names: Vec<String> = view
        .players
        .iter()
        .filter(|p| p.team == team)
        .map(|p| {
            let people = legatum_core::data::faction_name(p.faction);
            if view
                .players
                .iter()
                .filter(|q| q.faction == p.faction)
                .count()
                > 1
            {
                format!("{people} · {}", p.name)
            } else {
                people.to_string()
            }
        })
        .collect();
    if names.is_empty() {
        "another empire".into()
    } else {
        names.join(" & ")
    }
}

/// Teams by name in one list, the unknown ones counted rather than repeated: "Athens, Egypt and 3 unknown
/// empires".
pub(crate) fn teams_named(view: &PlayerView, teams: &[TeamId]) -> String {
    teams_listed(view, teams, |name| name)
}

/// `teams_named` inside a sentence: "the Celts and Rome".
pub(crate) fn the_teams_named(view: &PlayerView, teams: &[TeamId]) -> String {
    teams_listed(view, teams, |name| with_the(&name))
}

fn teams_listed(view: &PlayerView, teams: &[TeamId], called: fn(String) -> String) -> String {
    let mut names: Vec<String> = teams
        .iter()
        .filter(|t| !unmet(view, **t))
        .map(|t| called(empire_name(view, *t)))
        .collect();
    match teams.iter().filter(|t| unmet(view, **t)).count() {
        0 => {}
        1 => names.push("an unknown empire".into()),
        n => names.push(format!("{n} unknown empires")),
    }
    and(&names)
}

/// The score check's filled button, with the price on it: "Pay 600 Gold", "Give up Iron".
pub fn pay_label(price: &legatum_core::objectives::Price) -> String {
    use legatum_core::objectives::Price;
    match price {
        Price::Gold { .. } | Price::Food { .. } | Price::Science { .. } => {
            format!("Pay {}", price_words(price))
        }
        Price::Veterans { units, .. } => {
            format!(
                "Retire {units} {}",
                if *units == 1 { "veteran" } else { "veterans" }
            )
        }
        Price::Supply { resources, .. } => match resources.as_slice() {
            [one] => format!("Give up {}", legatum_core::resources::name(*one)),
            _ => "Give up resources".into(),
        },
        Price::People { cities: 1 } => "Halve 1 city".into(),
        Price::People { cities } => format!("Halve {cities} cities"),
        Price::Captures { .. } => "Pay the price".into(),
    }
}

/// An Age card queued for payment, as its row in This turn (`economy::queued_traces`): "Paying Tribute at
/// turn end" and what it does meanwhile ("−600 Gold", "Research paused until it's paid").
pub fn pay_trace(view: &PlayerView, era: u8) -> (String, Option<String>) {
    let card = view
        .eras
        .iter()
        .find(|e| e.era == era)
        .and_then(|e| e.objectives.first());
    pay_trace_for(
        card.map(|c| c.name.as_str()),
        card.and_then(|c| c.price.as_ref()),
    )
}

/// `pay_trace` for a card's name and price (none when the card is not known).
fn pay_trace_for(
    card: Option<&str>,
    price: Option<&legatum_core::objectives::Price>,
) -> (String, Option<String>) {
    use legatum_core::objectives::Price;
    // The engine: Gold is taken when the order resolves; a Treatise takes all Science until paid
    // (research waits); the Inca's Food Tribute takes each city's surplus Food, so cities don't grow (rules 136).
    let line = match price {
        Some(gold @ Price::Gold { .. }) => Some(format!("\u{2212}{}", price_words(gold))),
        Some(Price::Science { .. }) => Some("Research paused until it's paid".to_string()),
        Some(Price::Food { .. }) => Some("Cities don't grow until it's paid".to_string()),
        _ => None,
    };
    (
        format!("Paying {} at turn end", card.unwrap_or("the Age card")),
        line,
    )
}

/// An empire as a sentence names it: "the Mongols", "Rome", or "an unknown empire" when this seat has not met it.
fn empire(view: &PlayerView, p: PlayerId) -> String {
    with_the(&empire_label(view, p))
}

/// An empire by name alone, or "an unknown empire" when this seat has not met it; "Barbarians" for barbarians.
fn empire_label(view: &PlayerView, p: PlayerId) -> String {
    if p.is_barbarian() {
        return "Barbarians".into();
    }
    match view.players.iter().find(|q| q.id == p) {
        Some(q) if unmet(view, q.team) => "an unknown empire".into(),
        Some(q) => legatum_core::data::faction_name(q.faction).into(),
        None => "an empire".into(),
    }
}

/// The people that lead a team, for their portrait; none for a team this seat has not met.
fn lead_people(view: &PlayerView, team: TeamId) -> Option<String> {
    let players = view.players.iter().filter(|p| p.team == team);
    let lead = players.min_by_key(|p| (!p.alive, p.id))?;
    (!unmet(view, team)).then(|| format!("{:?}", lead.faction))
}

/// A team's public army points.
fn empire_army(view: &PlayerView, team: TeamId) -> i32 {
    view.players
        .iter()
        .filter(|p| p.team == team && p.alive)
        .map(|p| p.army)
        .sum()
}

fn you(view: &PlayerView) -> &'static str {
    if view.players.iter().filter(|p| p.team == view.team).count() > 1 {
        "Your team"
    } else {
        "You"
    }
}

/// How full a turn's story may get (`planOthers`), one fewer with a new Age: every wonder won or lost shows, and the
/// one plate of the turn's technologies gives way when they fill it; its lines stay in the turn report.
const STORY: usize = 3;

/// When a moment plays (`alarms.ts` `RANK`, then `planMoments`): a War on you, a team at its victory target, what else
/// was done to you, every point your team scored, your new era and the Age, what you met or found, the rest of the
/// turn's story, then your fall. The end comes last.
fn place(kind: &str) -> u8 {
    match kind {
        "war" => 0,
        "hold" => 1,
        "ally_war" => 2,
        "raid" => 3,
        "city_lost" => 4,
        "breach" => 5,
        "alliance_ended" => 6,
        "vp" | "wonder" => 7,
        "era" | "age" => 8,
        "meeting" | "unit" | "natural" => 9,
        "wonder_lost" => 10,
        "tech" => 11,
        "fallen" => 12,
        _ => 13,
    }
}

/// Everything one resolved turn brings to the screen, in the order the web's moment lane shows it, the end last.
/// `before` is the view the turn was planned from (the names of cities that are gone), `after` the new one.
/// `seen` is what this game has shown once already; what is shown now joins it.
pub fn moments(
    before: &PlayerView,
    after: &PlayerView,
    events: &[Event],
    seen: &mut Seen,
) -> Vec<Moment> {
    let me = after.me;
    let city_name = |id: CityId| -> String {
        after
            .cities
            .iter()
            .chain(before.cities.iter())
            .find(|x| x.id == id)
            .map_or_else(|| "A city".to_string(), |x| x.name.clone())
    };
    let city_pos = |id: CityId| -> Option<Hex> {
        after
            .cities
            .iter()
            .chain(before.cities.iter())
            .find(|x| x.id == id)
            .map(|x| x.pos)
    };
    // The world wonder standing in a city, by its tile's landmark.
    let wonders_in = |city: CityId| -> Vec<BuildingKind> {
        after
            .tiles
            .iter()
            .chain(before.tiles.iter())
            .filter_map(|t| t.landmark.as_ref())
            .filter(|l| l.city == city && legatum_core::data::is_great_work(l.building))
            .map(|l| l.building)
            .collect()
    };
    let faction = after.faction_of(me);
    let alive = after.players.iter().any(|p| p.id == me && p.alive);
    let mut out = alarms::alarms(before, after, events);
    if alive && !after.finished {
        out.append(&mut points::points(before, after, events));
        out.append(&mut meetings::meetings(before, after));
        out.append(&mut reveals::first_units(before, after, events, seen));
        out.append(&mut reveals::natural_wonders(before, after, events));
    }
    if !after.finished {
        out.extend(reveals::raid(after, events, seen));
    }
    let mut techs = Vec::new();
    for (i, e) in events.iter().enumerate() {
        match e {
            Event::EraEntered { player, era, first } if *player == me => {
                out.push(era_moment(after, *era, *first));
            }
            Event::AgeBegan { era, .. } => out.push(age_moment(after, *era)),
            Event::TechResearched { player, tech } if *player == me && alive && !after.finished => {
                techs.push(*tech);
            }
            Event::ProductionCompleted {
                city,
                owner,
                item: ProductionItem::Wonder { building, tile },
            } if *owner == me && legatum_core::data::is_great_work(*building) => {
                let name = item_name(
                    &ProductionItem::Wonder {
                        building: *building,
                        tile: *tile,
                    },
                    Some(faction),
                );
                let vp = events.iter().find_map(|x| match x {
                    Event::GreatWorkCompleted {
                        player,
                        building: b,
                        vp,
                        again: false,
                        ..
                    } if *player == me && b == building => Some(*vp),
                    _ => None,
                });
                let place = city_name(*city);
                let mut kicker = format!("World wonder · {place}");
                if let Some(vp) = vp {
                    kicker.push_str(&format!(" · +{vp} VP while you hold it"));
                }
                let mut m = Moment::new("wonder", kicker, name, "good");
                m.lines = vec![format!(
                    "Hold {place} to keep the VP. If it falls, you lose it and the taker gains nothing."
                )];
                m.art = Some(era_art(world_era(after)));
                m.figure = MomentFigure::wonder(*building);
                m.film = film(&format!("wonders/{building:?}"));
                m.at = Some(*tile);
                out.push(m);
            }
            Event::WonderRaceLost {
                city,
                owner,
                winner,
                building,
                production,
                gold,
                active,
            } if *owner == me => {
                // One plate per lost wonder: the city that was building it, else the first that had it queued.
                let same: Vec<(usize, bool)> = events
                    .iter()
                    .enumerate()
                    .filter_map(|(j, x)| match x {
                        Event::WonderRaceLost {
                            owner: o,
                            building: b,
                            active: a,
                            ..
                        } if *o == me && b == building => Some((j, *a)),
                        _ => None,
                    })
                    .collect();
                let chosen = same.iter().find(|(_, a)| *a).or(same.first()).map(|x| x.0);
                if chosen != Some(i) {
                    continue;
                }
                let rival = cap(&empire(after, *winner));
                let name = legatum_core::data::building_name_for(faction, *building).to_string();
                let place = city_name(*city);
                let mut m = Moment::new(
                    "wonder_lost",
                    format!("Wonder race lost · {place}"),
                    name.clone(),
                    "bad",
                );
                m.lines.push(if *active {
                    format!(
                        "{rival} completed {} first: {place} stopped building it.",
                        the(&name)
                    )
                } else {
                    format!(
                        "{rival} completed {} first, so it was taken out of {place}'s queue.",
                        the(&name)
                    )
                });
                m.lines.extend(legatum_client::report::wonder_lost_refund(
                    *production,
                    *gold,
                    &place,
                    Some(faction),
                ));
                let idle = after
                    .cities
                    .iter()
                    .find(|x| x.id == *city && x.owner == me)
                    .and_then(|x| x.detail.as_ref())
                    .is_some_and(|d| d.wonder_lost.is_some());
                if idle {
                    m.primary = "Choose production".into();
                    m.action = Some("production");
                    m.city = Some(*city);
                    m.later = Some("Later");
                }
                m.art = Some(era_art(world_era(after)));
                m.figure = MomentFigure::wonder(*building);
                m.at = city_pos(*city);
                out.push(m);
            }
            // A capture of your city: one plate, naming the world wonders that went with it.
            Event::CityCaptured { city, from, to, .. } if *from == me && *to != me => {
                if events.iter().any(|x| matches!(x, Event::CapitalFell { capital, cities, .. } if capital == city || cities.contains(city)))
                {
                    continue;
                }
                let lost: Vec<(BuildingKind, u32)> = events
                    .iter()
                    .filter_map(|x| match x {
                        Event::GreatWorkLost {
                            player,
                            building,
                            vp,
                            ..
                        } if *player == me => Some((*building, *vp)),
                        _ => None,
                    })
                    .filter(|(b, _)| wonders_in(*city).contains(b))
                    .collect();
                let taker = empire(after, *to);
                let place = city_name(*city);
                let point = events.iter().any(|x| {
                    matches!(x, Event::CapitalLost { capital, player, .. } if capital == city && *player == me)
                });
                let mut m = if lost.is_empty() {
                    let mut m = Moment::new(
                        "city_lost",
                        if point {
                            "A capital is lost"
                        } else {
                            "A city is lost"
                        }
                        .into(),
                        place.clone(),
                        "bad",
                    );
                    m.lines.push(format!(
                        "{}Taken by {taker}.",
                        if point { "−1 VP · " } else { "" }
                    ));
                    m.lines.push(if point {
                        "It was a rival's capital. Retake it to win the VP back.".into()
                    } else {
                        "Retake it to win back its territory and yields.".into()
                    });
                    m
                } else {
                    let names: Vec<String> = lost
                        .iter()
                        .map(|(b, _)| legatum_core::data::building_name(*b).to_string())
                        .collect();
                    let vp: u32 = lost.iter().map(|(_, v)| v).sum();
                    let mut m = Moment::new(
                        "wonder_lost",
                        format!("World wonder lost · {place}"),
                        and(&names),
                        "bad",
                    );
                    m.lines.push(format!("−{vp} VP · taken by {taker}."));
                    m.lines.push(format!("Retake {place} to win the VP back."));
                    m.captured = true;
                    m.figure = lost.first().and_then(|(b, _)| MomentFigure::wonder(*b));
                    m
                };
                m.art = Some(era_art(world_era(after)));
                m.at = city_pos(*city);
                out.push(m);
            }
            // A world wonder lost with no capture of its city this turn (a raze, a sack).
            Event::GreatWorkLost {
                player,
                building,
                vp,
                ..
            } if *player == me => {
                let captured = events.iter().any(|x| {
                    matches!(x, Event::CityCaptured { city, from, .. } if *from == me && wonders_in(*city).contains(building))
                });
                if captured {
                    continue;
                }
                let razed = events.iter().find_map(|x| match x {
                    Event::CityRazed { city, from, .. } if *from == me => Some(*city),
                    _ => None,
                });
                let name = legatum_core::data::building_name(*building).to_string();
                let mut m = Moment::new(
                    "wonder_lost",
                    match razed {
                        Some(city) => format!("World wonder destroyed · {}", city_name(city)),
                        None => "World wonder lost".into(),
                    },
                    name,
                    "bad",
                );
                m.lines.push(format!(
                    "−{vp} VP{}.",
                    if razed.is_some() {
                        " · destroyed with its city"
                    } else {
                        ""
                    }
                ));
                if razed.is_some() {
                    m.lines.push("It can never be built again.".into());
                }
                m.art = Some(era_art(world_era(after)));
                m.figure = MomentFigure::wonder(*building);
                m.at = razed.and_then(city_pos);
                out.push(m);
            }
            Event::CityRazed {
                city,
                from,
                by,
                at,
                ordered,
                bombed,
                ..
            } if *from == me && *by != me && !*ordered => {
                let who = empire(after, *by);
                let how = if *bombed {
                    format!("Bombarded to ruins by {who}.")
                } else if by.is_barbarian() {
                    format!("Burned by {who}.")
                } else {
                    format!("Sacked by {who}.")
                };
                let mut m = Moment::new(
                    "city_lost",
                    "A city is lost".into(),
                    city_name(*city),
                    "bad",
                );
                m.lines = vec![how, "The city is destroyed and cannot be retaken.".into()];
                m.art = Some(era_art(world_era(after)));
                m.at = Some(*at);
                out.push(m);
            }
            // The fall of Constantinople: your capital, and every other city with it.
            Event::CapitalFell {
                player,
                captor,
                capital,
                cities,
            } if *player == me && *captor != me => {
                let mut m = Moment::new(
                    "city_lost",
                    "Constantinople has fallen".into(),
                    city_name(*capital),
                    "bad",
                );
                m.lines
                    .push(format!("Taken by {}.", empire(after, *captor)));
                if !cities.is_empty() {
                    m.lines
                        .push("Every other city of yours fell with it.".into());
                }
                m.art = Some(era_art(world_era(after)));
                m.at = city_pos(*capital);
                out.push(m);
            }
            // Public: every living player is told that a team can now win (`alarms.ts` `victoryHold`).
            Event::VictoryHoldStarted {
                team,
                target,
                turns_needed,
                ..
            } if !after.finished && alive => {
                out.push(hold_moment(before, after, *team, *target, *turns_needed));
            }
            Event::PlayerEliminated { player, .. } if *player == me && !after.finished => {
                let mut m = fallen_moment(after);
                m.kicker = format!("Eliminated on turn {}", before.turn);
                let rows = final_race(after, false);
                if let Some(mine) = rows.iter().find(|r| r.you) {
                    let tied = rows.iter().any(|r| !r.you && r.rank == mine.rank);
                    m.lines.push(format!(
                        "{} {} {}{} when you fell.",
                        you(after),
                        if you(after) == "You" { "were" } else { "was" },
                        if tied { "tied for " } else { "" },
                        ordinal(mine.rank as usize)
                    ));
                }
                out.push(m);
            }
            _ => {}
        }
    }
    out.extend(unlocks::techs_moment(after, &techs));
    // What fell leads to the map, as a War does.
    for m in &mut out {
        if (m.kind == "city_lost" || m.captured) && m.at.is_some() {
            m.primary = "Show on map".into();
            m.action = Some("show");
            m.later = Some("Continue");
        }
    }
    out.sort_by_key(|m| place(if m.captured { "city_lost" } else { m.kind }));
    // A technology gives way when the turn's story is full: its line stays in the report.
    let story = |m: &Moment| matches!(m.kind, "wonder_lost" | "tech");
    let room = STORY - usize::from(out.iter().any(|m| m.kind == "age"));
    let mut told = 0;
    out.retain(|m| {
        told += usize::from(story(m));
        m.kind != "tech" || told <= room
    });
    if after.finished && !before.finished {
        let won = events.iter().find_map(|e| match e {
            Event::GameWon { reason, .. } => Some(reason.as_str()),
            _ => None,
        });
        out.push(end_moment(after, won));
    }
    out
}

/// A team reached its victory target and must now hold it (`alarms.ts` `holdAlarm`): the web phone alarm's words, from
/// the viewer's side.
fn hold_moment(
    before: &PlayerView,
    after: &PlayerView,
    team: TeamId,
    target: u32,
    needed: u32,
) -> Moment {
    use legatum_core::diplomacy::RelationState;
    let turns = if needed == 1 {
        "1 turn".to_string()
    } else {
        format!("{needed} turns")
    };
    let allied = |view: &PlayerView| {
        view.diplomacy.relations.iter().any(|r| {
            r.state == RelationState::Alliance
                && ((r.a == view.team && r.b == team) || (r.b == view.team && r.a == team))
        })
    };
    // By the race's label, one name per empire (`alarms.ts` `RACE_LABELS`): "Rome has", but "The Mongols have".
    let many = after.players.iter().filter(|p| p.team == team).count() > 1 && !unmet(after, team);
    let name = team_label(after, team);
    let plural = many || plural_name(&name);
    let have = if plural { "have" } else { "has" };
    let (kicker, title, tone, lines) = if team == after.team {
        let you = you(after);
        (
            "You reached the VP target",
            format!(
                "{you} {} {target} VP",
                if you == "You" { "have" } else { "has" }
            ),
            "good",
            [
                format!("Hold it for {turns} to win. Your rivals will try to stop you."),
                format!("Stay at {target} VP or more: below it, the count restarts."),
            ],
        )
    } else if allied(before) || allied(after) {
        (
            "An ally reached the VP target",
            format!(
                "{}, your {}, {have} {target} VP",
                cap(&with_the(&name)),
                if plural { "allies" } else { "ally" }
            ),
            "neutral",
            [
                format!(
                    "They must hold it for {turns}. If they do, they win alone: an Alliance does not share victory."
                ),
                format!("If they drop below {target} VP, the count restarts."),
            ],
        )
    } else {
        (
            "A rival reached the VP target",
            format!("{} {have} {target} VP", cap(&with_the(&name))),
            "bad",
            [
                format!("They must hold it for {turns} unless someone stops them."),
                format!("Push their VP below {target} and the count restarts."),
            ],
        )
    };
    let mut m = Moment::new("hold", kicker.into(), title, tone);
    m.lines = lines.into();
    m.art = Some(era_art(world_era(after)));
    m.primary = "See the race".into();
    m.action = Some("race");
    m.later = Some("Continue");
    m
}

/// Your own entry into a new era (`EraPlate`): what it brings, and how far the next era is. `era` is 1-based.
fn era_moment(view: &PlayerView, era: u8, first: bool) -> Moment {
    let name = view.eras.iter().find(|x| x.era == era).map_or_else(
        || legatum_core::data::era_name(era).to_string(),
        |x| x.name.clone(),
    );
    let kicker = if first {
        format!("Era {} · you got there first", roman(era))
    } else {
        format!("Era {}", roman(era))
    };
    let mut m = Moment::new("era", kicker, era_title(&name), "good");
    let zero = era.saturating_sub(1);
    let r = &view.research;
    let skipped: Vec<_> = r.skipped.clone();
    let techs: Vec<_> = r
        .catalog
        .iter()
        .filter(|t| t.era == zero && !skipped.contains(&t.tech))
        .map(|t| t.tech)
        .collect();
    // The era's new pieces: units first, then buildings, then the rest (`eraUp.ts` `BRING_ORDER`).
    let mut brings: Vec<(u8, String)> = Vec::new();
    for u in r.unlocks.iter().filter(|u| techs.contains(&u.tech)) {
        if brings.iter().any(|(_, n)| *n == u.name) {
            continue;
        }
        let order = match u.item {
            ProductionItem::Unit { .. } => 0,
            ProductionItem::Building { .. } | ProductionItem::Wonder { .. } => 1,
            ProductionItem::Improvement { .. } => 2,
            _ => 3,
        };
        brings.push((order, u.name.clone()));
    }
    brings.sort_by_key(|(o, _)| *o);
    let names: Vec<String> = brings.iter().map(|(_, n)| n.clone()).collect();
    if !names.is_empty() {
        let shown: Vec<String> = names.iter().take(3).cloned().collect();
        let more = names.len() - shown.len();
        m.lines.push(if more > 0 {
            format!("New: {} and {more} more.", shown.join(", "))
        } else {
            format!("New: {}.", and(&shown))
        });
    }
    m.lines
        .push("Your cities are rebuilt in the new style.".into());
    let known: Vec<_> = techs.iter().filter(|t| r.known.contains(t)).collect();
    let remaining = techs.len() - known.len();
    m.lines.push(if remaining == 0 {
        "Every technology of this era is already known.".into()
    } else if techs.len() == 1 {
        "1 technology in this era is still to research.".into()
    } else {
        format!(
            "{remaining} of this era's {} technologies are still to research.",
            techs.len()
        )
    });
    m.art = Some(era_art(usize::from(zero)));
    m.film = ERA_SLUGS.get(usize::from(zero)).and_then(|slug| film(slug));
    if !legatum_client::plan::research_chosen(view, &[]) {
        m.primary = "Choose research".into();
        m.action = Some("research");
        m.later = Some("Later");
    }
    m
}

/// `age_moment` for the session's tests.
#[cfg(test)]
pub(crate) fn age_moment_for_tests(view: &PlayerView, era: u8) -> Moment {
    age_moment(view, era)
}

/// The painting of the Age `era` (1-based), as its score check shows it: the Pay page's art (`team.rs`).
pub(crate) fn age_art(era: u8) -> String {
    era_art(usize::from(era.saturating_sub(1)))
}

/// A new Age's score check (`AgePlate`): your VP as the target's boxes, where you stand, the Age's card. `era` is
/// 1-based.
fn age_moment(view: &PlayerView, era: u8) -> Moment {
    let era_view = view.eras.iter().find(|x| x.era == era);
    let name = era_view.map_or_else(
        || legatum_core::data::era_name(era).to_string(),
        |x| x.name.clone(),
    );
    let mut m = Moment::new(
        "age",
        format!("Age {} · turn {}", roman(era), view.turn),
        format!("The {}", age_name(&name)),
        "neutral",
    );
    let you = you(view);
    let rows = legatum_client::diplomacy::vp_race(view);
    let mine = rows.iter().find(|r| r.you);
    let (have, target) = mine.map_or((0, 10), |r| (r.vp, r.target));
    if let Some(mine) = mine {
        let (vp, rank) = (mine.vp, mine.rank as usize);
        let tied: Vec<TeamId> = rows
            .iter()
            .filter(|r| !r.you && r.rank == mine.rank)
            .map(|r| r.team)
            .collect();
        let mut standing = if tied.is_empty() {
            format!("{you}: {vp} VP, {} of {}.", ordinal(rank), rows.len())
        } else {
            format!(
                "{you}: {vp} VP, tied {} with {}.",
                ordinal(rank),
                the_teams_named(view, &tied)
            )
        };
        let top: Vec<TeamId> = rows
            .iter()
            .filter(|r| r.rank == 1)
            .map(|r| r.team)
            .collect();
        if rank == 1 {
            // Tied at the top says it already; a sole leader is told the gap.
            if top.len() == 1
                && let Some(next) = rows.iter().find(|r| r.rank > 1)
            {
                standing.push_str(if you == "You" {
                    " You lead"
                } else {
                    " Your team leads"
                });
                // A team with a higher target can be behind with as many VP or more: no gap to tell.
                if vp > next.vp {
                    standing.push_str(&format!(" by {} VP", vp - next.vp));
                }
                standing.push('.');
            }
        } else if let Some(first) = rows.first() {
            // A target that isn't yours is named, or fewer VP than yours would seem to lead.
            let of = if first.target == target {
                String::new()
            } else {
                format!(" of {}", first.target)
            };
            standing.push_str(&format!(
                " {}: {}, {}{of} VP{}.",
                if top.len() > 1 { "Leaders" } else { "Leader" },
                the_teams_named(view, &top),
                first.vp,
                if top.len() > 1 { " each" } else { "" }
            ));
        }
        m.lines.push(standing);
    }
    // The team holding its target that wins soonest, yours first when level, as on the web.
    if let Some((hold, left)) = rows
        .iter()
        .filter_map(|r| {
            r.hold
                .map(|(held, needed)| (r, needed.saturating_sub(held)))
        })
        .min_by_key(|(r, left)| (*left, !r.you))
    {
        let when = hold_when(left);
        m.lines.push(if hold.you {
            format!(
                "{you} {} {} VP and {} {when} if {}.",
                if you == "You" { "hold" } else { "holds" },
                hold.vp,
                if you == "You" { "win" } else { "wins" },
                if you == "You" {
                    "you keep them"
                } else {
                    "it keeps them"
                }
            )
        } else {
            let name = team_label(view, hold.team);
            format!(
                "{} {} {} VP and {} {when} unless someone stops them.",
                cap(&with_the(&name)),
                verb_for(&name, "hold"),
                hold.vp,
                verb_for(&name, "win")
            )
        });
    }
    let score_game = is_score_game(view);
    m.lines.push(if score_game {
        "Each VP adds to your score: the highest score wins.".into()
    } else {
        format!("Hold {target} VP for {VP_HOLD_TURNS} turns to win.")
    });
    // The Age's card: its rule at today's price, and whether you can pay it now.
    if let Some(card) = era_view.and_then(|x| x.objectives.first()) {
        let paid = era_view.is_some_and(|x| x.scored_by.iter().any(|s| s.player == view.me));
        let progress = view
            .objective_progress
            .iter()
            .find(|p| p.era == era && p.slot == card.slot);
        let scores_itself = matches!(
            card.price,
            Some(legatum_core::objectives::Price::Captures { .. })
        );
        let ready = progress.and_then(|p| p.ready) == Some(true);
        // As the web's card says it (`ageCardText.ts` `cardStatus`).
        let status = if paid {
            "Paid. Yours for good.".to_string()
        } else if scores_itself {
            match progress {
                _ if ready => "Done: it scores when you end the turn.".to_string(),
                Some(p) if p.target > 1 => {
                    format!("{} of {} captured.", p.current.min(p.target), p.target)
                }
                _ => "Not captured yet.".to_string(),
            }
        } else if ready {
            "Ready to pay.".to_string()
        } else if let Some(price @ legatum_core::objectives::Price::Gold { .. }) = &card.price {
            format!(
                "You have {} of {}.",
                thousands(view.economy.gold.max(0)),
                price_words(price)
            )
        } else if let Some(blocker) = progress.and_then(|p| p.blocker.clone()) {
            let b = blocker.trim_end_matches('.');
            format!("{b}.")
        } else {
            "You can't pay it yet.".to_string()
        };
        // The card's rule, without its name in front ("Treatise: spend 130 Science." under "Age card: Treatise").
        let rule = card
            .text
            .strip_prefix(&format!("{}: ", card.name))
            .unwrap_or(&card.text)
            .trim_end_matches('.');
        let rule = cap(rule);
        // Pay the price only for a card that can be paid now and needs no choice (a Triumph chooses its veterans).
        let choose = matches!(
            card.price,
            Some(legatum_core::objectives::Price::Veterans { .. })
        );
        if !paid && ready && !choose && !scores_itself {
            m.primary = card
                .price
                .as_ref()
                .map_or_else(|| "Pay the price".into(), pay_label);
            m.action = Some("pay");
            m.era = Some(era);
            m.later = Some("Not now");
        } else if !paid && ready && choose {
            // A Triumph's veterans are chosen on the card's Pay page, most promoted first.
            m.primary = "Choose veterans".into();
            m.action = Some("choose_veterans");
            m.era = Some(era);
            m.later = Some("Not now");
        }
        m.card = Some(MomentCard {
            name: card.name.clone(),
            text: if paid {
                status
            } else {
                format!("{rule}. {status}")
            },
            vp: card.vp,
            paid,
            risk: (!paid && ready && !scores_itself)
                .then(|| {
                    let cards = legatum_client::age_cards::age_cards(view, &[]);
                    let card = cards.iter().find(|c| c.era == era);
                    card.map(legatum_client::age_cards::risk_line)
                })
                .flatten(),
            replaces: None,
        });
        m.vp = Some(MomentVp {
            have,
            target,
            fresh: if paid { 0 } else { card.vp },
            gained: 0,
            score: None,
            who: you,
        });
    } else {
        m.vp = Some(MomentVp {
            have,
            target,
            fresh: 0,
            gained: 0,
            score: None,
            who: you,
        });
    }
    m.art = Some(era_art(usize::from(era.saturating_sub(1))));
    m
}

/// Your empire's fall while the game goes on. The turn, and your place when you fell, are known only when that turn's
/// events arrive: a phone that was away when it happened has neither.
pub fn fallen_moment(view: &PlayerView) -> Moment {
    let mut m = Moment::new("fallen", "Eliminated".into(), "Defeat".into(), "bad");
    m.lines
        .push("Your empire has no city left. The game goes on without you.".into());
    m.art = Some(era_art(world_era(view)));
    m.film = film("defeat");
    // Leaving is never the filled button: the map first, the title beside it.
    m.primary = "View the map".into();
    m.later = Some("Back to title");
    m.later_action = Some("title");
    m
}

/// The turn to show (`gameOutcome.ts::endTurn`): a finished game's is the one its win or draw is recorded on (the view
/// has already moved to the next), on the end plate, the report and the map alike.
pub fn end_turn(view: &PlayerView) -> u32 {
    if !view.finished || view.continued_after_victory {
        return view.turn;
    }
    view.history
        .iter()
        .flat_map(|h| &h.chronicle)
        .find_map(|c| match c {
            Chronicle::Won { turn, .. } | Chronicle::Drawn { turn } => Some(*turn),
            _ => None,
        })
        .unwrap_or_else(|| view.turn_limit.map_or(view.turn, |l| view.turn.min(l)))
}

/// The end of the game (`EndGamePlate`, `gameOutcome.ts`): Victory, the winner's name on a loss, or Draw, the
/// reason in one sentence, where you finished, and the first three. `won` is the core's reason (this turn's
/// `GameWon`; else the chronicle's).
pub fn end_moment(view: &PlayerView, won: Option<&str>) -> Moment {
    let chronicle = view
        .history
        .iter()
        .flat_map(|h| &h.chronicle)
        .find_map(|c| match c {
            Chronicle::Won { reason, .. } => Some(reason.clone()),
            _ => None,
        });
    let reason_text = won.map(str::to_string).or(chronicle);
    // A score game is decided by score: its ranking, its gap and its podium are in points.
    let score_game = is_score_game(view);
    let winner = view.winner;
    // The winner is 1st whatever its count; the others shift down behind it.
    let race = final_race(view, score_game);
    let mut rows: Vec<(TeamId, u32, usize, bool)> = race
        .iter()
        .map(|r| {
            let ahead = |o: &&RaceTeam| Some(o.team) == winner || o.rank < r.rank;
            let rank = if Some(r.team) == winner {
                1
            } else {
                1 + race.iter().filter(ahead).count()
            };
            let alive = view.players.iter().any(|p| p.team == r.team && p.alive);
            (r.team, r.score.unwrap_or(r.vp), rank, alive)
        })
        .collect();
    // The winner first, then yours first among equals.
    rows.sort_by_key(|r| (Some(r.0) != winner, r.2, r.0 != view.team));
    let mine_won = winner == Some(view.team);
    let turn = end_turn(view);
    let kind = match winner {
        _ if view.ended_early => "draw",
        Some(_) if mine_won => "victory",
        Some(_) => "defeat",
        None => "draw",
    };
    let you = you(view);
    let title = match winner {
        _ if view.ended_early => "Game ended".to_string(),
        Some(_) if mine_won => "Victory".to_string(),
        Some(team) => {
            let name = team_label(view, team);
            format!("{} {}", cap(&with_the(&name)), verb_for(&name, "win"))
        }
        None => "Draw".to_string(),
    };
    let mut m = Moment::new(
        kind,
        format!("Turn {turn}"),
        title,
        match kind {
            "victory" => "good",
            "draw" => "neutral",
            _ => "bad",
        },
    );
    if view.ended_early {
        m.lines.push(match winner {
            None => "The game was ended before anyone won.".into(),
            Some(_) if mine_won => format!("{you} won this game, then played on."),
            Some(team) => format!(
                "{} won this game, then play went on.",
                cap(&with_the(&team_label(view, team)))
            ),
        });
    } else if let Some(team) = winner {
        let label = team_label(view, team);
        let (name, plural) = if mine_won {
            (you.to_string(), you == "You")
        } else {
            (cap(&with_the(&label)), plural_name(&label))
        };
        let target = view
            .standings
            .iter()
            .find(|s| s.team == team)
            .map_or(10, |s| s.target);
        // Without the core's words (an old save), a score game is taken to have gone to the highest score, as on the web.
        let by_score = reason_text
            .as_deref()
            .map_or(score_game, |r| r.contains("has the highest score ("));
        let reason = reason_text.unwrap_or_default();
        let last_standing = rows.iter().all(|r| r.0 == team || !r.3);
        let by_capital = !last_standing && reason.contains("holds the last capital");
        m.lines.push(if last_standing {
            format!(
                "{name} {} the last empire standing.",
                if plural { "are" } else { "is" }
            )
        } else if reason.contains("holds the last capital") {
            format!("{name} won. Every rival's original capital has been taken or destroyed.")
        } else if by_score {
            format!("{name} had the highest score after turn {turn}.")
        } else if reason.contains(" VP for ") && reason.contains(" held ") {
            format!("{name} held the {target} VP target for {VP_HOLD_TURNS} turns.")
        } else {
            format!("{name} had the most VP at the turn limit.")
        });
        if !mine_won {
            let winner_vp = rows.iter().find(|r| r.0 == team).map_or(0, |r| r.1);
            if let Some(&(_, vp, rank, _)) = rows.iter().find(|r| r.0 == view.team) {
                let tied = rows
                    .iter()
                    .any(|r| r.0 != view.team && Some(r.0) != winner && r.2 == rank);
                // The gap only means something when the count decided it: points when the highest score won,
                // VP only toward the same target.
                let my_target = view
                    .standings
                    .iter()
                    .find(|s| s.team == view.team)
                    .map_or(10, |s| s.target);
                let decided = if score_game {
                    by_score
                } else {
                    my_target == target
                };
                let counted = !last_standing && !by_capital && decided;
                let short = if winner_vp > vp && counted {
                    let gap = winner_vp - vp;
                    if score_game {
                        format!(
                            ", {} {} short",
                            thousands(gap as i32),
                            if gap == 1 { "point" } else { "points" }
                        )
                    } else {
                        format!(", {gap} VP short")
                    }
                } else {
                    String::new()
                };
                m.lines.push(format!(
                    "{you} finished {}{}{short}.",
                    if tied { "tied for " } else { "" },
                    ordinal(rank)
                ));
            }
        }
    } else {
        m.lines.push("No team prevailed.".into());
    }
    // The first three.
    m.standings = rows
        .into_iter()
        .filter(|r| r.3 || r.0 == view.team || Some(r.0) == winner)
        .take(3)
        .map(|(team, value, rank, alive)| MomentStanding {
            name: if team == view.team {
                you.to_string()
            } else {
                team_label(view, team)
            },
            rank,
            vp: if score_game {
                view.standings
                    .iter()
                    .find(|s| s.team == team)
                    .map_or(0, |s| s.vp)
            } else {
                value
            },
            score: score_game.then_some(value),
            mine: team == view.team,
            alive,
            people: lead_people(view, team),
        })
        .collect();
    // A rival's win: its leader takes the plate, as in the web's podium.
    m.people = winner
        .filter(|_| !mine_won)
        .and_then(|t| lead_people(view, t));
    m.art = Some(era_art(world_era(view)));
    m.film = match kind {
        "victory" => film("victory"),
        "defeat" => film("defeat"),
        _ => None,
    };
    if view.history.as_ref().is_some_and(|h| !h.empires.is_empty()) {
        // Back to title is on the report only (the web's end plate also keeps its own link).
        m.primary = "Game report".into();
        m.action = Some("game_report");
        m.later = Some("View the map");
    } else {
        m.primary = "View the map".into();
        m.later = Some("Back to title");
        m.later_action = Some("title");
    }
    m
}

#[cfg(test)]
mod plate_tests;
#[cfg(test)]
mod reveal_tests;
#[cfg(test)]
mod strip_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::{Faction, GameSetup, PlayerId};

    /// The turn's moments in a game that has introduced nothing yet.
    pub(super) fn moments(
        before: &PlayerView,
        after: &PlayerView,
        events: &[Event],
    ) -> Vec<Moment> {
        super::moments(before, after, events, &mut Seen::default())
    }

    /// A real view of a new two-empire game, the player first, both met.
    pub(super) fn views() -> (PlayerView, PlayerId, PlayerId) {
        let mut setup = GameSetup::standard(11, [Faction::Egypt, Faction::Rome]);
        setup.players[1].team = legatum_core::TeamId(1);
        setup.players[1].is_human = false;
        let game =
            legatum_wasm::Game::from_setup_json(&serde_json::to_string(&setup).unwrap()).unwrap();
        let mut view = game.player_view(0).unwrap();
        let rival = view.players.iter().find(|p| p.id != view.me).unwrap();
        let (me, rival_id, rival_team) = (view.me, rival.id, rival.team);
        view.diplomacy.met.push(rival_team);
        (view, me, rival_id)
    }

    fn with_people(view: &PlayerView, player: PlayerId, faction: Faction) -> PlayerView {
        let mut view = view.clone();
        let p = view.players.iter_mut().find(|p| p.id == player).unwrap();
        p.faction = faction;
        view
    }

    fn capital(view: &PlayerView, owner: PlayerId) -> (CityId, Hex, String) {
        let c = view.cities.iter().find(|c| c.owner == owner).unwrap();
        (c.id, c.pos, c.name.clone())
    }

    /// Your world wonder: its name, the city and the VP it scores, its film.
    #[test]
    fn a_wonder_you_built_is_told_with_its_city_points_and_film() {
        let (view, me, _) = views();
        let (city, pos, name) = capital(&view, me);
        let events = vec![
            Event::ProductionCompleted {
                city,
                owner: me,
                item: ProductionItem::Wonder {
                    building: BuildingKind::GreatLibrary,
                    tile: pos,
                },
            },
            Event::GreatWorkCompleted {
                player: me,
                of: me,
                building: BuildingKind::GreatLibrary,
                vp: 1,
                again: false,
            },
        ];
        let out = moments(&view, &view, &events);
        assert_eq!(out.len(), 1, "{out:?}");
        let m = &out[0];
        assert_eq!(m.kind, "wonder");
        assert_eq!(
            m.kicker,
            format!("World wonder · {name} · +1 VP while you hold it")
        );
        assert_eq!(
            m.lines,
            vec![format!(
                "Hold {name} to keep the VP. If it falls, you lose it and the taker gains nothing."
            )]
        );
        assert!(
            m.film
                .as_deref()
                .is_some_and(|f| f.starts_with("cinematics/wonders/GreatLibrary/")),
            "{m:?}"
        );
        // A rival's wonder is not your moment.
        let theirs: Vec<Event> = events
            .iter()
            .cloned()
            .map(|e| match e {
                Event::ProductionCompleted { city, item, .. } => Event::ProductionCompleted {
                    city,
                    owner: PlayerId(9),
                    item,
                },
                e => e,
            })
            .collect();
        assert!(
            moments(&view, &view, &theirs)
                .iter()
                .all(|m| m.kind != "wonder")
        );
    }

    /// A wonder race lost: one plate per wonder (the city that was building it), the refund, and Choose production
    /// only when the city was left with nothing to build.
    #[test]
    fn a_wonder_race_lost_is_one_plate_with_the_refund() {
        let (view, me, rival) = views();
        let (city, _, name) = capital(&view, me);
        let lost = |active: bool| Event::WonderRaceLost {
            city,
            owner: me,
            winner: rival,
            building: BuildingKind::GreatLibrary,
            production: 120,
            gold: 60,
            active,
        };
        let out = moments(&view, &view, &[lost(false), lost(true)]);
        assert_eq!(out.len(), 1, "{out:?}");
        let m = &out[0];
        assert_eq!((m.kind, m.tone), ("wonder_lost", "bad"));
        assert_eq!(
            m.lines[0],
            format!(
                "Rome completed the {} first: {name} stopped building it.",
                legatum_core::data::building_name_for(Faction::Egypt, BuildingKind::GreatLibrary)
            )
        );
        assert_eq!(
            m.lines[1],
            format!("You got 60 Gold back, half the 120 Food {name} had put into it.")
        );
        let mongols = with_people(&view, rival, Faction::Mongols);
        let theirs = moments(&mongols, &mongols, &[lost(true)]);
        assert!(theirs[0].lines[0].starts_with("The Mongols completed "));
        assert_eq!((m.primary.as_str(), m.action), ("Continue", None));
        assert_eq!(m.lines.len(), 2, "no Choose what it builds next: {m:?}");
    }

    /// The end plate's verb agrees with the winner's name: "The Inca win", "Rome wins".
    #[test]
    fn a_plural_people_wins_with_a_plural_verb() {
        let (mut view, _, rival) = views();
        let team = view.players.iter().find(|p| p.id == rival).unwrap().team;
        for p in &mut view.players {
            if p.team == team && p.id != rival {
                p.team = legatum_core::TeamId(99);
            }
        }
        view.winner = Some(team);
        for (faction, title) in [
            (Faction::Inca, "The Inca win"),
            (Faction::Rome, "Rome wins"),
        ] {
            let p = view.players.iter_mut().find(|p| p.id == rival).unwrap();
            p.faction = faction;
            assert_eq!(end_moment(&view, None).title, title);
        }
    }

    /// A winning team of two peoples nobody here has met reads as one empire, so the plate never tells there are two.
    #[test]
    fn an_unmet_winning_team_reads_as_one_empire() {
        let (mut view, _, rival) = views();
        let team = view.players.iter().find(|p| p.id == rival).unwrap().team;
        assert!(view.players.iter().filter(|p| p.team == team).count() > 1);
        view.winner = Some(team);
        view.diplomacy.met.retain(|t| *t != team);
        assert_eq!(end_moment(&view, None).title, "An unknown empire wins");
    }

    /// A people takes "the" on the end plate and in the score check's standing, as on the web.
    #[test]
    fn the_end_and_the_score_check_name_a_people_with_the() {
        let (mut view, _, rival) = views();
        for p in &mut view.players {
            if p.id == rival {
                p.faction = Faction::Mongols;
                p.team = legatum_core::TeamId(98);
            } else if p.team != view.team {
                p.faction = Faction::Rome;
            }
        }
        let team = legatum_core::TeamId(98);
        view.diplomacy.met.push(team);
        let mut theirs = view.standings[0].clone();
        theirs.team = team;
        theirs.vp = theirs.target;
        view.standings.retain(|s| s.team == view.team);
        view.standings.push(theirs);
        let leader = &age_moment(&view, 3).lines[0];
        assert!(leader.contains("Leader: the Mongols, "), "{leader}");
        view.standings[0].vp = view.standings[1].vp;
        let tied = &age_moment(&view, 3).lines[0];
        assert!(tied.contains("tied 1st with the Mongols."), "{tied}");
        view.finished = true;
        view.winner = Some(team);
        let m = end_moment(&view, Some("Bo held 10 of 10 VP for 10 turns"));
        assert_eq!(m.title, "The Mongols win");
        assert!(m.lines[0].starts_with("The Mongols held the "), "{m:?}");
    }

    /// The score check's verb agrees with the holder's name, and an unmet holder's never tells what it is.
    #[test]
    fn the_score_check_says_a_plural_people_hold_and_win() {
        let (mut view, _, rival) = views();
        let team = view.players.iter().find(|p| p.id == rival).unwrap().team;
        let s = view.standings.iter_mut().find(|s| s.team == team).unwrap();
        s.vp = s.target;
        s.victory_hold = Some(legatum_core::view::VictoryHold {
            turns_held: 6,
            turns_needed: 10,
        });
        let line = |view: &PlayerView| {
            let m = age_moment(view, 3);
            m.lines
                .iter()
                .find(|l| l.contains("unless someone stops them"))
                .unwrap_or_else(|| panic!("no hold line: {m:?}"))
                .clone()
        };
        let says = |view: &PlayerView, verbs: [&str; 2]| {
            let l = line(view);
            assert!(l.contains(verbs[0]) && l.contains(verbs[1]), "{l}");
        };
        const MANY: [&str; 2] = [" hold ", " and win in 4 turns"];
        const ONE: [&str; 2] = [" holds ", " and wins in 4 turns"];
        // Two peoples, met and then not: unmet, nothing says there are two.
        assert!(view.players.iter().filter(|p| p.team == team).count() > 1);
        says(&view, MANY);
        let mut hidden = view.clone();
        hidden.diplomacy.met.retain(|t| *t != team);
        says(&hidden, ONE);
        for p in &mut view.players {
            if p.team == team && p.id != rival {
                p.team = legatum_core::TeamId(99);
            }
        }
        for (faction, verbs) in [(Faction::Inca, MANY), (Faction::Rome, ONE)] {
            let p = view.players.iter_mut().find(|p| p.id == rival).unwrap();
            p.faction = faction;
            says(&view, verbs);
            assert_eq!(line(&view).starts_with("The "), faction == Faction::Inca);
        }
    }

    /// The score check ranks as the web does: living teams only, by progress toward each team's own target.
    #[test]
    fn the_score_check_ranks_living_teams_by_progress_to_their_own_target() {
        let (mut view, _, rival) = views();
        let theirs = view.players.iter().find(|p| p.id == rival).unwrap().team;
        view.standings
            .retain(|s| s.team == view.team || s.team == theirs);
        view.standings.sort_by_key(|s| s.team != view.team);
        let score = |view: &mut PlayerView, mine: (u32, u32), rival: (u32, u32)| {
            for (s, (vp, target)) in view.standings.iter_mut().zip([mine, rival]) {
                (s.vp, s.target) = (vp, target);
            }
            age_moment(view, 3).lines[0].clone()
        };
        // Fewer VP, but more of the way to a solo target than a pair is to theirs; and the other way round.
        let line = score(&mut view, (6, 10), (11, 20));
        assert!(line.ends_with(": 6 VP, 1st of 2. You lead."), "{line}");
        let line = score(&mut view, (11, 20), (6, 10));
        assert!(line.contains(": 11 VP, 2nd of 2. Leader: "), "{line}");
        assert!(line.ends_with(", 6 of 10 VP."), "{line}");
        // As many VP toward another target is not a tie.
        let line = score(&mut view, (5, 10), (5, 20));
        assert!(line.ends_with(": 5 VP, 1st of 2. You lead."), "{line}");
        let line = score(&mut view, (5, 10), (3, 10));
        assert!(
            line.ends_with(": 5 VP, 1st of 2. You lead by 2 VP."),
            "{line}"
        );
        // The win is your own team's target: a solo rival's is lower than a pair's.
        score(&mut view, (11, 20), (6, 10));
        let m = age_moment(&view, 3);
        let win = "Hold 20 VP for 10 turns to win.";
        assert!(m.lines.iter().any(|l| l == win), "{m:?}");
        // Two leaders: the VP are each one's, not their sum.
        let mut third = view.clone();
        let other = third
            .players
            .iter()
            .find(|p| p.team != view.team && p.team != theirs)
            .unwrap()
            .team;
        let mut row = third.standings[1].clone();
        row.team = other;
        third.standings.push(row);
        let line = score(&mut third, (3, 10), (6, 10));
        assert!(line.ends_with(", 6 VP each."), "{line}");
        // An eliminated team is out of the count, whatever it scored.
        for p in view.players.iter_mut().filter(|p| p.team == theirs) {
            p.alive = false;
        }
        let line = score(&mut view, (3, 10), (5, 10));
        assert!(line.ends_with(": 3 VP, 1st of 1."), "{line}");
    }

    /// With two holds the score check names the one that wins soonest, whatever the order of the standings; a hold
    /// with no turns left wins "this turn".
    #[test]
    fn the_score_check_names_the_hold_that_wins_soonest() {
        let (mut view, _, _) = views();
        let hold = |held| {
            Some(legatum_core::view::VictoryHold {
                turns_held: held,
                turns_needed: 10,
            })
        };
        let mut theirs = view.standings[0].clone();
        theirs.team = view
            .players
            .iter()
            .find(|p| p.team != view.team)
            .unwrap()
            .team;
        theirs.vp = theirs.target;
        theirs.victory_hold = hold(3);
        let mut mine = view.standings[0].clone();
        mine.team = view.team;
        mine.vp = mine.target;
        mine.victory_hold = hold(10);
        *view.standings = vec![theirs, mine];
        let said = |view: &PlayerView, words: &str| {
            let m = age_moment(view, 3);
            assert!(m.lines.iter().any(|l| l.contains(words)), "{words}: {m:?}");
        };
        said(&view, "this turn if ");
        view.standings[1].victory_hold = hold(1);
        said(&view, "in 7 turns unless someone stops them.");
        view.standings[0].victory_hold = hold(1);
        said(&view, "in 9 turns if ");
    }

    /// Any team reaching its victory target is told to every player, from their own side, and leads to the race; not
    /// once the game is over.
    #[test]
    fn a_team_at_its_victory_target_is_a_moment() {
        use legatum_core::diplomacy::RelationState;
        let (mut view, _, rival) = views();
        let rival_team = view.players.iter().find(|p| p.id == rival).unwrap().team;
        let start = |team| Event::VictoryHoldStarted {
            team,
            vp: 11,
            target: 10,
            turns_needed: 10,
        };
        let one = |view: &PlayerView, team| {
            let mut out = moments(view, view, &[start(team)]);
            assert_eq!(out.len(), 1);
            out.remove(0)
        };

        assert_eq!(
            one(&view, rival_team).title,
            "Rome and Byzantium have 10 VP"
        );
        // Rome alone from here on.
        for p in &mut view.players {
            if p.team == rival_team && p.id != rival {
                p.team = legatum_core::TeamId(99);
            }
        }
        let m = one(&view, rival_team);
        assert_eq!((m.kind, m.tone, m.action), ("hold", "bad", Some("race")));
        assert_eq!(m.kicker, "A rival reached the VP target");
        assert_eq!(m.title, "Rome has 10 VP");
        let inca = one(&with_people(&view, rival, Faction::Inca), rival_team);
        assert_eq!(inca.title, "The Inca have 10 VP");
        assert_eq!(
            m.lines,
            [
                "They must hold it for 10 turns unless someone stops them.",
                "Push their VP below 10 and the count restarts."
            ]
        );

        let m = one(&view, view.team);
        assert_eq!((m.tone, m.title.as_str()), ("good", "You have 10 VP"));

        let mut hidden = view.clone();
        hidden.diplomacy.met.clear();
        hidden.diplomacy.relations.clear();
        assert_eq!(
            one(&hidden, rival_team).title,
            "An unknown empire has 10 VP"
        );

        let mut ally = view.clone();
        for r in &mut ally.diplomacy.relations {
            r.state = RelationState::Alliance;
        }
        assert!(!ally.diplomacy.relations.is_empty());
        let m = one(&ally, rival_team);
        assert_eq!(
            (m.tone, m.title.as_str()),
            ("neutral", "Rome, your ally, has 10 VP")
        );

        // Shown before the turn's own news; never to a player whose empire has fallen.
        let age = Event::AgeBegan {
            era: 2,
            first: rival,
        };
        let out = moments(&view, &view, &[start(rival_team), age]);
        assert_eq!(
            out.iter().map(|m| m.kind).collect::<Vec<_>>(),
            ["hold", "age"]
        );
        let mut fallen = view.clone();
        for p in &mut fallen.players {
            p.alive = p.id != fallen.me;
        }
        assert!(moments(&view, &fallen, &[start(rival_team)]).is_empty());

        view.finished = true;
        assert!(moments(&view, &view, &[start(rival_team)]).is_empty());
    }

    /// A city taken from you is a sober plate; a capital point you held goes with it; your rival's capture of
    /// someone else's city is not your moment.
    #[test]
    fn a_city_taken_from_you_is_a_loss() {
        let (view, me, rival) = views();
        let (city, pos, name) = capital(&view, me);
        let taken = Event::CityCaptured {
            city,
            from: me,
            to: rival,
            bounty: None,
            walled: false,
        };
        let out = moments(&view, &view, std::slice::from_ref(&taken));
        assert_eq!(out.len(), 1);
        assert_eq!(
            (out[0].kind, out[0].title.as_str()),
            ("city_lost", name.as_str())
        );
        assert_eq!(out[0].lines[0], "Taken by Rome.");
        assert_eq!(out[0].at, Some(pos));
        let mongols = with_people(&view, rival, Faction::Mongols);
        let theirs = moments(&mongols, &mongols, std::slice::from_ref(&taken));
        assert_eq!(theirs[0].lines[0], "Taken by the Mongols.");
        assert_eq!(
            (out[0].primary.as_str(), out[0].action, out[0].later),
            ("Show on map", Some("show"), Some("Continue"))
        );
        let razed = Event::CityRazed {
            city,
            from: me,
            by: PlayerId::BARBARIAN,
            at: pos,
            original_capital: false,
            sack_gold: None,
            camp: None,
            ordered: false,
            bombed: false,
            prize: false,
            walled: false,
        };
        let out = moments(&view, &view, &[razed]);
        // The first raid's film, then what it cost.
        assert_eq!((out[0].kind, out[1].kind), ("raid", "city_lost"));
        assert_eq!(out[1].lines[0], "Burned by Barbarians.");
        let mine = Event::CityCaptured {
            city,
            from: rival,
            to: me,
            bounty: None,
            walled: false,
        };
        assert!(moments(&view, &view, &[mine]).is_empty());
    }

    /// A world wonder taken with its city is an alarm, as the city would be; a wonder race lost is only news.
    #[test]
    fn a_captured_wonder_is_an_alarm() {
        let (mut view, me, rival) = views();
        let (city, pos, _) = capital(&view, me);
        let building = BuildingKind::GreatLibrary;
        let tile = &mut view.tiles[0];
        tile.landmark = Some(legatum_core::landmarks::Landmark {
            building,
            city,
            of: me,
        });
        let taken = Event::CityCaptured {
            city,
            from: me,
            to: rival,
            bounty: None,
            walled: false,
        };
        let gone = Event::GreatWorkLost {
            player: me,
            of: me,
            building,
            vp: 1,
        };
        let out = moments(&view, &view, &[taken, gone]);
        assert_eq!((out.len(), out[0].kind), (1, "wonder_lost"), "{out:?}");
        assert!(out[0].alarm() && out[0].must_be_read());
        assert_eq!(out[0].figure, MomentFigure::wonder(building));
        let art = &out[0].figure.as_ref().unwrap().art;
        assert_eq!(art, "unlocks/building-greatlibrary-256.png");
        assert_eq!(
            (out[0].primary.as_str(), out[0].action),
            ("Show on map", Some("show"))
        );
        let behind = out[0].clone().with_more_behind();
        assert_eq!((behind.action, behind.at), (Some("show"), Some(pos)));
        let race = Event::WonderRaceLost {
            city,
            owner: me,
            winner: rival,
            building,
            production: 120,
            gold: 60,
            active: false,
        };
        let out = moments(&view, &view, &[race]);
        assert_eq!(out[0].kind, "wonder_lost");
        assert!(!out[0].alarm());
    }

    /// A point won with a captured city says what its resistance costs: this plate is all the player sees of the capture.
    #[test]
    fn a_point_won_with_a_captured_city_says_it_makes_nothing() {
        let (mut view, me, rival) = views();
        let (city, _, name) = capital(&view, me);
        let building = BuildingKind::GreatLibrary;
        view.tiles[0].landmark = Some(legatum_core::landmarks::Landmark {
            building,
            city,
            of: me,
        });
        let captured = Event::CityCaptured {
            city,
            from: rival,
            to: me,
            bounty: None,
            walled: false,
        };
        let regained = Event::GreatWorkCompleted {
            player: me,
            of: me,
            building,
            vp: 1,
            again: true,
        };
        let taken = Event::CapitalTaken {
            captor: me,
            capital: city,
            name: name.clone(),
        };
        let how = |view: &PlayerView, scored: &Event| {
            let out = moments(view, view, &[captured.clone(), scored.clone()]);
            out[0].lines.join(" ")
        };
        assert!(!how(&view, &regained).contains("makes nothing"));
        let of = |c: &&mut legatum_core::view::CityView| c.id == city;
        let seen = view.cities.iter_mut().find(of).unwrap();
        seen.detail.as_mut().unwrap().resistance = 6;
        for scored in [&regained, &taken] {
            let how = how(&view, scored);
            assert!(
                how.contains("The city makes nothing for 6\u{a0}turns."),
                "{how}"
            );
        }
        // What losing the city costs, not what its captor gains: the founder scores nothing for taking it back.
        let one = how(&view, &taken);
        let lose = format!("Held, not kept. Lose {name} and you lose");
        assert!(one.contains(&format!("{lose} the point.")), "{one}");
        let out = moments(&view, &view, &[captured, taken, regained]);
        let two = out[0].lines.join(" ");
        assert_eq!(out[0].vp.as_ref().unwrap().gained, 2);
        assert!(two.contains(&format!("{lose} both points.")), "{two}");
    }

    /// An empire you have not met is never named: "an unknown empire".
    #[test]
    fn an_unmet_empire_is_never_named() {
        let (mut view, me, rival) = views();
        view.diplomacy.met.clear();
        // Not at War, nor allied, nor guaranteed: nothing tells this seat who they are.
        view.diplomacy.relations.clear();
        let (city, _, _) = capital(&view, me);
        let out = moments(
            &view,
            &view,
            &[Event::CityCaptured {
                city,
                from: me,
                to: rival,
                bounty: None,
                walled: false,
            }],
        );
        assert_eq!(out[0].lines[0], "Taken by an unknown empire.");
    }

    /// Every film the moments name is in the manifest the app's films come from.
    #[test]
    fn the_moments_films_are_in_the_manifest() {
        for id in
            ERA_SLUGS
                .iter()
                .skip(1)
                .copied()
                .chain(["victory", "defeat", "wonders/GreatLibrary"])
        {
            assert!(film(id).is_some(), "{id}");
        }
        assert!(film("ancient").is_none(), "the first era has no film");
    }

    /// Pay's button names the price, in the resource's own words.
    #[test]
    fn the_pay_button_names_the_price() {
        use legatum_core::objectives::Price;
        assert_eq!(pay_label(&Price::Gold { amount: 60 }), "Pay 60 Gold");
        assert_eq!(pay_label(&Price::Gold { amount: 1400 }), "Pay 1,400 Gold");
        assert_eq!(pay_label(&Price::Science { amount: 90 }), "Pay 90 Science");
        // Short enough to sit beside Not now at 320 pt.
        assert_eq!(pay_label(&Price::People { cities: 3 }), "Halve 3 cities");
    }

    /// The winner is 1st even with fewer VP (it won another way); the rest shift down behind it.
    #[test]
    fn the_winner_is_first_and_the_rest_shift_down() {
        let (mut view, me, rival) = views();
        let rival_team = view.players.iter().find(|p| p.id == rival).unwrap().team;
        let my_team = view.players.iter().find(|p| p.id == me).unwrap().team;
        for s in view.standings.iter_mut() {
            s.vp = if s.team == rival_team {
                3
            } else if s.team == my_team {
                8
            } else {
                0
            };
        }
        view.winner = Some(rival_team);
        view.finished = true;
        let end = end_moment(&view, None);
        let places: Vec<_> = end.standings.iter().map(|r| (r.rank, r.mine)).collect();
        assert_eq!(places[..2], [(1, false), (2, true)], "{end:?}");
        assert!(
            end.lines.iter().any(|l| l == "You finished 2nd."),
            "{end:?}"
        );
    }

    /// The end and your fall rank as the web does: by progress toward each team's own target, then by VP.
    #[test]
    fn the_end_and_your_fall_rank_by_progress_to_each_target() {
        let (mut view, me, _) = views();
        let mut others: Vec<TeamId> = view.players.iter().map(|p| p.team).collect();
        others.retain(|t| *t != view.team);
        others.sort();
        others.dedup();
        let (winner, solo) = (others[0], others[1]);
        let row = view.standings[0].clone();
        let standings = |mine: (u32, u32), theirs: (u32, u32)| {
            let of = |team, (vp, target)| {
                let mut s = row.clone();
                (s.team, s.vp, s.target) = (team, vp, target);
                s.members = view
                    .players
                    .iter()
                    .filter(|p| p.team == team)
                    .map(|p| p.id)
                    .collect();
                s
            };
            vec![of(winner, (12, 10)), of(solo, theirs), of(view.team, mine)]
        };
        let cases = [
            // More VP than a solo rival, but less of the way to a pair's target; and the other way round.
            ((11, 20), (6, 10), "finished 3rd.", "3rd when"),
            ((6, 10), (11, 20), "finished 2nd, 6 VP short.", "2nd when"),
            // As many VP toward another target is not a tie; toward the same one it is.
            ((5, 10), (5, 20), "finished 2nd, 7 VP short.", "2nd when"),
            (
                (5, 10),
                (5, 10),
                "finished tied for 2nd, 7 VP short.",
                "tied for 2nd when",
            ),
        ]
        .map(|(mine, theirs, end, fall)| (standings(mine, theirs), end, fall));
        for (rows, finish, fall) in cases {
            *view.standings = rows;
            (view.finished, view.winner) = (true, Some(winner));
            let end = end_moment(&view, None);
            assert!(
                end.lines.iter().any(|l| l.ends_with(finish)),
                "{finish}: {end:?}"
            );
            assert_eq!(end.standings[0].rank, 1);
            assert!(end.standings.is_sorted_by_key(|r| r.rank), "{end:?}");
            (view.finished, view.winner) = (false, None);
            let fell = Event::PlayerEliminated {
                player: me,
                rebels: 0,
            };
            let out = moments(&view, &view, &[fell]);
            let said = |l: &String| l.ends_with(&format!(" {fall} you fell."));
            assert!(out[0].lines.iter().any(said), "{fall}: {out:?}");
        }
    }

    /// A score game's end ranks as its score table does: a tie on score goes to more VP.
    #[test]
    fn a_score_games_end_breaks_ties_by_vp() {
        use legatum_core::scoring::ScorePart;
        let (mut view, _, _) = views();
        let mine = view.team;
        let mut teams: Vec<TeamId> = view.standings.iter().map(|s| s.team).collect();
        teams.retain(|t| *t != mine);
        let (winner, rival) = (teams[0], teams[1]);
        for p in &mut view.players {
            p.score = vec![(ScorePart::Cities, 1, if p.team == winner { 900 } else { 0 })];
        }
        for team in [mine, rival] {
            let p = view.players.iter_mut().find(|p| p.team == team).unwrap();
            p.score = vec![(ScorePart::Cities, 5, 500)];
        }
        for s in view.standings.iter_mut() {
            s.vp = u32::from(s.team == rival);
        }
        (view.finished, view.winner) = (true, Some(winner));
        let end = end_moment(&view, None);
        assert!(
            end.lines.iter().any(|l| l.contains(" finished 3rd, ")),
            "{end:?}"
        );
        assert!(
            end.lines
                .iter()
                .any(|l| l.ends_with(", 1,300 points short.")),
            "{end:?}"
        );
        // One point is singular.
        let winners = view.players.iter_mut().filter(|p| p.team == winner);
        for (i, p) in winners.enumerate() {
            p.score = vec![(ScorePart::Cities, 1, if i == 0 { 501 } else { 0 })];
        }
        let end = end_moment(&view, None);
        assert!(
            end.lines.iter().any(|l| l.ends_with(", 1 point short.")),
            "{end:?}"
        );
        view.standings.iter_mut().for_each(|s| s.vp = 0);
        let end = end_moment(&view, None);
        assert!(
            end.lines
                .iter()
                .any(|l| l.contains(" finished tied for 2nd, ")),
            "{end:?}"
        );
        // Won early on a VP hold, the score decided nothing, so no gap in points.
        let end = end_moment(&view, Some("P1 held 10 of 10 VP for 10 turns"));
        assert!(
            end.lines
                .iter()
                .any(|l| l.ends_with(" finished tied for 2nd.")),
            "{end:?}"
        );
    }

    /// A queued payment's strip row: its card, and what it does until paid.
    #[test]
    fn a_queued_payment_says_what_it_does() {
        use legatum_core::objectives::Price;
        let row = |price| pay_trace_for(Some("Tribute"), Some(&price));
        assert_eq!(
            row(Price::Gold { amount: 600 }),
            (
                "Paying Tribute at turn end".to_string(),
                Some("\u{2212}600 Gold".to_string())
            )
        );
        assert_eq!(
            row(Price::Science { amount: 900 }).1.as_deref(),
            Some("Research paused until it's paid")
        );
        assert_eq!(
            row(Price::Food { amount: 600 }).1.as_deref(),
            Some("Cities don't grow until it's paid")
        );
        assert_eq!(row(Price::People { cities: 3 }).1, None);
        let (view, _, _) = views();
        assert_eq!(pay_trace(&view, 99).0, "Paying the Age card at turn end");
    }
}
