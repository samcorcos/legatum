//! The words a player reads for a mission, written from its data (`grammar`), and the static
//! catalog of every tree for the app.

use super::*;
use crate::concessions;
use crate::data::building_name_for;

/// One use for a newly awarded building. Locked chapters have no city picker, so test just
/// this city as it stands now. An upgrade might replace a building the city already had.
pub(super) fn prize_use(
    state: &GameState,
    p: PlayerId,
    source: Slot,
    city: CityId,
    visible: &BitSet,
) -> Option<String> {
    let faction = state.player(p).faction;
    let Prize::Building { building } = source.mission(faction).prize else {
        return None;
    };
    let city = state
        .cities
        .get(&city)
        .filter(|c| crate::limited_wars::owns(state, p, c))?;
    let (mission, other) = Slot::all()
        .filter(|s| s.chapter > source.chapter)
        .filter_map(|s| {
            let m = s.mission(faction);
            if !m.deeds.contains(&Deed::Build(building))
                || !matches!(status(state, p, s), Status::Available | Status::Locked)
                || unfit(state, p, s, city).is_some()
            {
                return None;
            }
            let fresh = fresh_record(state, p, city, m);
            let other = m.deeds.iter().enumerate().find_map(|(i, &d)| {
                let name = match d {
                    Deed::Road => "road".into(),
                    Deed::Link(n) => count(n, "road link", "road links"),
                    Deed::Fortify(_) => "Walls".into(),
                    Deed::Improve(kind, n) => improvements(kind, n),
                    Deed::Build(b) if b != building => building_name_for(faction, b).into(),
                    _ => return None,
                };
                progress(state, p, &fresh, i, d, Some(visible))
                    .done
                    .then_some(name)
            });
            Some((s, m, other))
        })
        .min_by_key(|(s, _, other)| (s.chapter, other.is_none(), s.route))
        .map(|(_, m, other)| (m, other))?;
    let built = building_name_for(faction, building);
    let extra = other.map_or_else(String::new, |name| format!(" and {name}"));
    let mut line = format!("You have the {built}{extra} for “{}”.", mission.name);
    for site in mission.site {
        if let Site::Small(n) = site {
            line.push_str(&format!(" Start at population {n} or less."));
        }
    }
    Some(line)
}

/// An Age in a sentence: "Classical Age", and "Machine Age" once.
pub fn age_title(age: u8) -> String {
    let name = age_name(age);
    if name.ends_with(" Age") {
        name.into()
    } else {
        format!("{name} Age")
    }
}

/// "Classical", "Renaissance" and so on, for a 1-based World Age.
pub fn age_name(age: u8) -> &'static str {
    data::era_name(age)
}

fn count(n: i32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// "a Factory", "an Alpine Redoubt", and "Walls" or "Roadworks" with no article.
pub fn a_building(faction: Faction, building: BuildingKind) -> String {
    let name = building_name_for(faction, building);
    if name.ends_with('s') {
        return name.to_string();
    }
    let vowel = name.starts_with(['A', 'E', 'I', 'O']);
    format!("{} {name}", if vowel { "an" } else { "a" })
}

/// "1 Farm", "4 Farms", "2 Quarries".
pub fn improvements(kind: ImprovementKind, n: i32) -> String {
    let name = crate::improvements::name(kind, false);
    let many = match name {
        s if s.ends_with("ry") => format!("{}ies", &s[..s.len() - 1]),
        s if s.ends_with('s') || s == "Aquaculture" => s.to_string(),
        s => format!("{s}s"),
    };
    count(n, name, &many)
}

/// "2 Reisläufer", "1 Field Cannon", "2 Riflemen", "3 Legionaries".
fn units(faction: Faction, unit: UnitKind, n: i32) -> String {
    let name = data::unit_name_for(faction, unit);
    count(n, name, &data::plural_unit(name))
}

/// Digits with commas: "1,000".
fn grouped(n: i32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// A prize by name: "Roadworks", "2 Reisläufer", "1,000 Gold".
pub fn prize(faction: Faction, prize: Prize) -> String {
    match prize {
        Prize::Gold { amount } => format!("{} Gold", grouped(amount)),
        Prize::Food { amount } => format!("{} Food", grouped(amount)),
        Prize::Units { unit, count } => units(faction, unit, i32::from(count)),
        Prize::Building { building } => building_name_for(faction, building).into(),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PrizeText {
    #[serde(flatten)]
    pub prize: Prize,
    pub name: String,
    /// The rule in a few words: where it goes, and what happens if it can't.
    pub rule: String,
}

fn prize_text(faction: Faction, p: Prize) -> PrizeText {
    let price = prize_price(faction, p);
    PrizeText {
        prize: p,
        name: prize(faction, p),
        rule: match p {
            Prize::Gold { .. } | Prize::Food { .. } => "Paid when the mission is done.".into(),
            Prize::Units { count: 1, .. } => "Appears in or near the mission’s city.".into(),
            Prize::Units { .. } => "They appear in or near the mission’s city.".into(),
            Prize::Building { .. } => {
                format!("Built in the mission’s city, or {price} Gold if the city already has one.")
            }
        },
    }
}

/// Whose tree the words describe: the reader's own, or a rival's.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    Yours,
    Theirs,
}

impl Whose {
    /// "your" or "their".
    fn own(self) -> &'static str {
        self.pick("your", "their")
    }
    /// "you" or "they".
    fn subject(self) -> &'static str {
        self.pick("you", "they")
    }
    fn pick(self, yours: &'static str, theirs: &'static str) -> &'static str {
        if self == Whose::Yours { yours } else { theirs }
    }
}

/// Where the mission's city must be.
pub fn site(whose: Whose, site: Site) -> String {
    let own = whose.own();
    match site {
        Site::Provincial => format!("not {own} capital"),
        Site::Capital => format!("{own} capital"),
        Site::Frontier(n) => format!("within {n} tiles of a rival’s land"),
        Site::Distant(n) => format!("at least {n} tiles from {own} capital"),
        Site::Small(n) => format!("population {n} or less when {} begin", whose.subject()),
        Site::Coastal => "on the coast".into(),
        Site::River => "on a river".into(),
        Site::Highland => "on or next to Hills or Mountains".into(),
        Site::Conquered => "founded by a rival".into(),
    }
}

/// Show an example that qualifies, including the unlock and direct supplies.
/// Use only the owner's research, never the state of a trade route through fog.
pub(super) fn muster(state: &GameState, p: PlayerId, mission: &Mission) -> Option<(usize, String)> {
    let (index, class) = mission
        .deeds
        .iter()
        .enumerate()
        .find_map(|(i, d)| match d {
            Deed::Muster { class, .. } => Some((i, *class)),
            _ => None,
        })?;
    let rules = state.setup.rule_experiments;
    let player = state.player(p);
    let era = state.era_of(p);
    let unit = UnitKind::ALL
        .into_iter()
        .filter(|&unit| qualifies_for_muster(unit, class, era))
        .min_by_key(|&unit| data::unit_era_tier(unit))?;
    let name = rules.unit_name(player.faction, unit);
    let mut needs = Vec::new();
    if let Some(tech) = data::unit_requires(rules, unit)
        && !player.techs.contains(&tech)
    {
        needs.push(data::tech_name_in(rules, tech));
    }
    needs.extend(
        crate::industry::unit_costs(rules, unit)
            .into_iter()
            .map(|cost| cost.kind.name()),
    );
    let hint = if needs.is_empty() {
        name.to_owned()
    } else {
        format!("{name} needs {}", needs.join(" and "))
    };
    Some((index, hint))
}

/// What must be done.
pub fn deed(whose: Whose, faction: Faction, deed: Deed) -> String {
    let own = whose.own();
    match deed {
        Deed::Grow(n) => format!("Grow the city by {n} population"),
        Deed::Build(b) => format!("Build {}", a_building(faction, b)),
        Deed::Fortify(0) => format!("Have {} here", a_building(faction, BuildingKind::Walls)),
        Deed::Fortify(n) => format!(
            "Have {} here with {}",
            a_building(faction, BuildingKind::Walls),
            count(i32::from(n), "upgrade", "upgrades")
        ),
        Deed::Road => format!("Join the city to {own} capital by road"),
        Deed::Garrison { units, turns } => format!(
            "Keep {} in or next to the city for {turns} turns in a row",
            count(units, "military unit", "military units")
        ),
        Deed::Muster { class, units } => {
            let class = match class {
                UnitClass::Melee => "melee",
                UnitClass::Ranged => "ranged",
                UnitClass::Mounted => "mounted",
                UnitClass::Air => "air",
            };
            format!(
                "{} {} from {own} current era or later in the city{}",
                // The Inca use no Gold, so they buy nothing.
                if faction == Faction::Inca {
                    "Train"
                } else {
                    "Train or buy"
                },
                count(units, &format!("{class} unit"), &format!("{class} units")),
                // Mass Conscription (`data::is_conscript_unit`).
                if faction == Faction::Russia {
                    " (1 population each)"
                } else {
                    ""
                }
            )
        }
        Deed::Veterans { level, units } => format!(
            "Station {} of promotion level {level} or higher in or next to the city",
            count(units, "military unit", "military units")
        ),
        Deed::Peace(n) => format!("Stay out of War for {n} turns in a row"),
        Deed::Friends(n) => format!(
            "Have Open Borders or an Alliance with {}",
            count(n, "rival team", "rival teams")
        ),
        Deed::Take { aim, cities, terms } => take(whose, faction, aim, cities, terms),
        Deed::Concession(want) => concession(whose, want),
        Deed::Ring(n) => {
            format!(
                "Before the rival city falls, put military units on {n} adjacent land tiles (all if fewer)"
            )
        }
        Deed::Rout { units, by, place } => {
            let n = count(units as i32, "rival military unit", "rival military units");
            let with = match by {
                None => "",
                Some(UnitClass::Melee) => " with melee units",
                Some(UnitClass::Ranged) => " with ranged units",
                Some(UnitClass::Mounted) => " with mounted units",
                Some(UnitClass::Air) => " from the air",
            };
            let at = match place {
                Place::Anywhere => String::new(),
                Place::Home => format!(" within {HOME_RANGE} tiles of the city"),
                Place::TheirLand => " on an enemy’s land".into(),
            };
            format!("Destroy {n}{with}{at}")
        }
        Deed::Encamp { units, turns } => format!(
            "Keep {} on enemies’ land for {turns} turns in a row",
            count(units, "military unit", "military units")
        ),
        Deed::Tribute(n) => format!(
            "Make rivals pay {} {n} Gold in all when they make Peace",
            whose.pick("you", "them")
        ),
        Deed::Subsidy(n) => format!(
            "Give {n} Gold to an empire at War with another empire, while {} at Peace with both sides",
            whose.pick("you are", "they are")
        ),
        Deed::Buy(n) => format!("Buy {}", count(n as i32, "rival city", "rival cities")),
        Deed::Voyage(n) => {
            format!("Send one unit from the city to at least {n} tiles away, then bring it back")
        }
        Deed::Tour(n) => format!(
            "Send one unit from the city to {}, then bring it back",
            count(
                n,
                whose.pick("other city of yours", "other city of theirs"),
                whose.pick("other cities of yours", "other cities of theirs")
            )
        ),
        Deed::Found(n) => format!("Found {}", count(n as i32, "new city", "new cities")),
        Deed::Link(n) => format!(
            "Join the city by road to {}",
            count(
                n,
                whose.pick("other city of yours", "other city of theirs"),
                whose.pick("other cities of yours", "other cities of theirs")
            )
        ),
        Deed::Raze(n) => {
            format!("Finish razing occupied rival cities. Remove {n} population in all with Raze")
        }
        Deed::Raid(n) => format!(
            "Pillage {}",
            count(n as i32, "rival improvement", "rival improvements")
        ),
        Deed::Gift(n) => format!("Use Give Gold to send {n} Gold to other teams"),
        Deed::Abroad { units, turns } => format!(
            "Keep {} on Open Borders or Alliance partners’ land for {turns} turns in a row",
            count(units, "military unit", "military units")
        ),
        Deed::Treasury(n) => {
            format!(
                "Raise {} treasury by {} Gold",
                whose.pick("your", "their"),
                goals::thousands(n)
            )
        }
        Deed::Improve(kind, n) => {
            format!("Have {} on the city’s land", improvements(kind, n))
        }
        Deed::Work(project, n) => format!(
            "Run the {} project in the city for {n} turns",
            match project {
                IndustryProject::Gold => "Gold",
                IndustryProject::Science => "Science",
                IndustryProject::Food if faction == Faction::Egypt => "Grow",
                IndustryProject::Food => "Food",
                IndustryProject::Grow => "Grow",
            }
        ),
        Deed::GreatDeed => great_deed(own, whose.subject(), faction),
        Deed::Wonder(Some(b)) => format!("Build the {} here", building_name_for(faction, b)),
        Deed::Wonder(None) => "Build any world wonder here".into(),
    }
}

/// What `Take` asks for. The names stand in the view: this is the rule that chose them.
fn take(whose: Whose, faction: Faction, aim: Aim, cities: u8, terms: Terms) -> String {
    let own = whose.own();
    let sacks = faction == Faction::Celts && !matches!(aim, Aim::Capital | Aim::Lost);
    let buys = faction == Faction::Byzantium
        && aim != Aim::Capital
        && matches!(terms, Terms::Taken | Terms::Hold(_) | Terms::Keep);
    let verb = if sacks {
        "Sack"
    } else if buys {
        "Take or buy"
    } else {
        "Take"
    };
    let which = target_rule(whose, aim, cities);
    let them = if cities == 1 { "it" } else { "them" };
    let end = match terms {
        Terms::Taken => String::new(),
        Terms::Hold(n) => format!(" and hold {them} for {n} turns in a row"),
        Terms::Keep if buys => format!(" and keep {them} once at Peace"),
        Terms::Keep => format!(" and keep {them} when {own} War ends"),
        Terms::Return => format!(" and give {them} back when {own} War ends"),
        Terms::Triumph => {
            format!(", make Peace, then bring a unit that held {them} home to {own} capital")
        }
    };
    format!("{verb} {which}{end}")
}

/// What a `Concession` asks for. The rival and the amount stand in the view (`demand`).
fn concession(whose: Whose, want: Want) -> String {
    let you = whose.pick("you", "them");
    let each = format!("{} Gold a turn", demand::GOLD_RATE);
    let they = whose.subject();
    let (rival, pays) = match want {
        Want::Resource => (
            format!("a rival with supplies {they} lack"),
            format!("in them each turn, or {each} if nobody has any"),
        ),
        Want::Gold => (
            "the nearest rival".into(),
            format!("{} Gold, or {each}", demand::GOLD),
        ),
        Want::Tribute => (
            "the nearest rival".into(),
            format!("{each} for {} turns", concessions::TURNS),
        ),
        Want::Richest => (
            format!("the richest rival {they} can reach"),
            format!("{each} for {} turns", concessions::TURNS),
        ),
    };
    let back = format!("then give it back in a Peace that pays {you}");
    format!("Take a city from {rival}, {back} {pays}")
}

/// "one of the nearest rival cities on the coast (up to 3 named)". Fewer may be known, and a mission
/// loses names that can't be done any more. Nearest is by the army's route from any city at home,
/// and only cities it can get to are named (`reach`).
pub fn target_rule(whose: Whose, aim: Aim, cities: u8) -> String {
    let named = usize::from(cities) + super::targets::SPARE;
    let n = match cities {
        1 => "one".into(),
        2 => "two".into(),
        n => n.to_string(),
    };
    let nearest = format!("{n} of the nearest");
    let which = match aim {
        Aim::Forge => return "the rival Forge city chosen at the start".into(),
        Aim::Nearest => format!("{nearest} rival cities"),
        Aim::Port => format!("{nearest} rival cities on the coast"),
        Aim::River => format!("{nearest} rival cities on a river"),
        Aim::Heights => format!("{nearest} rival cities next to Hills or Mountains"),
        Aim::Largest => format!(
            "{nearest} cities of the largest rival {} can reach",
            whose.subject()
        ),
        Aim::Capital => format!("{nearest} rival capitals"),
        Aim::Lost => {
            return format!(
                "back a city {} lost, or if none {nearest} rival cities (up to {named} named)",
                whose.subject()
            );
        }
    };
    format!("{which} (up to {named} named)")
}

/// The people's great deed (`goals`) as a deed.
fn great_deed(own: &str, subject: &str, faction: Faction) -> String {
    match goals::default_rule(faction) {
        goals::GoalRule::Hoard => format!(
            "Have {} Gold in {own} treasury",
            goals::thousands(goals::SWISS_HOARD_GOLD)
        ),
        goals::GoalRule::Diwan => {
            "Put a Revenue Office in every city, then build the Imperial Diwan".into()
        }
        goals::GoalRule::Walls => {
            format!("Raise the Walls of Constantinople in {own} first capital")
        }
        goals::GoalRule::Factories => format!(
            "Own at least {} cities and have a Ruhr Foundry in every city {subject} own",
            data::GERMANY_GOAL_CITIES
        ),
        goals::GoalRule::Wild => {
            format!("Raise the Warbands: a warband camp on the land of every city {subject} own")
        }
        goals::GoalRule::Retire => format!(
            "Retire {} veterans (level {} or higher) in a city with an Agoge",
            goals::SPARTA_RETIRE_COUNT,
            goals::SPARTA_RETIRE_LEVEL
        ),
        goals::GoalRule::Hall => "Build the Yam Relay Station and keep it".into(),
        goals::GoalRule::Broadcast => {
            format!(
                "Share the Learning: every rival gains {} free technologies",
                goals::SIGNAL_FREE_TECHS
            )
        }
        goals::GoalRule::Colonia => {
            format!(
                "Found a Colonia Victrix with a level {} melee veteran within {} tiles of rival land",
                goals::COLONIA_LEVEL,
                goals::COLONIA_BORDER_REACH
            )
        }
        goals::GoalRule::Tomb => format!(
            "Build the Royal Tomb: {} turns in which no city builds or grows",
            goals::TOMB_TURNS
        ),
        goals::GoalRule::ImperialGranaries => format!(
            "Make {} more Food a turn than {own} cities and army eat",
            goals::INCA_GRANARIES_NET_FOOD
        ),
        goals::GoalRule::None => String::new(),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct MissionText {
    pub chapter: u8,
    pub route: u8,
    pub name: &'static str,
    pub history: &'static str,
    /// Why you want it, in one sentence.
    pub why: &'static str,
    pub prize: PrizeText,
    /// Each rule about its city, in lower case: "at least 5 tiles from your capital".
    pub site: Vec<String>,
    /// Each deed as a full instruction, in the order of `MissionView::deeds`.
    pub deeds: Vec<String>,
    /// The same two lists for a rival reading this tree: "their capital" for "your capital".
    pub rival_site: Vec<String>,
    pub rival_deeds: Vec<String>,
    /// Which of `deeds` is the people's great deed, if one is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub great_deed: Option<usize>,
    /// Which of `deeds` is a saving of Gold, if one is: the screens warn where Gold is spent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub treasury: Option<usize>,
    /// Which deed counts Gold given to other teams.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gift: Option<usize>,
    /// Only Gold for an empire at War with another empire counts for it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub subsidy: bool,
    /// Which of `deeds` is the city's growth, if one is: its count is the city's population.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grow: Option<usize>,
    /// Which deed names rival cities, if one does (`MissionView::targets`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub take: Option<usize>,
    pub choose_target: bool,
    pub raze: bool,
    /// Which deed asks a rival for a payment, if one does (`MissionView::demand`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concession: Option<usize>,
    /// What must happen to them once taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms: Option<Terms>,
    /// It can't be done without fighting a rival empire.
    pub fights: bool,
    /// Which deed is the world wonder, which the player chooses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wonder: Option<usize>,
    pub vp: u32,
    /// The World Age (1-based) that opens it.
    pub age: u8,
    pub age_name: &'static str,
    /// It scores only while its city is held.
    pub held: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct TreeText {
    pub faction: Faction,
    pub title: &'static str,
    pub ambition: &'static str,
    /// In order: the two of the Classical Age, then the next Age's.
    pub missions: Vec<MissionText>,
}

pub fn tree(faction: Faction) -> TreeText {
    let t = trees::tree(faction);
    let sites = |whose, m: &Mission| m.site.iter().map(|s| site(whose, *s)).collect();
    let deeds = |whose, m: &Mission| m.deeds.iter().map(|d| deed(whose, faction, *d)).collect();
    TreeText {
        faction,
        title: t.title,
        ambition: t.ambition,
        missions: Slot::all()
            .map(|slot| {
                let m = slot.mission(faction);
                MissionText {
                    chapter: slot.chapter,
                    route: slot.route,
                    name: m.name,
                    history: m.history,
                    why: m.why,
                    prize: prize_text(faction, m.prize),
                    site: sites(Whose::Yours, m),
                    deeds: deeds(Whose::Yours, m),
                    rival_site: sites(Whose::Theirs, m),
                    rival_deeds: deeds(Whose::Theirs, m),
                    great_deed: m.deeds.iter().position(|d| *d == Deed::GreatDeed),
                    treasury: m.deeds.iter().position(|d| matches!(d, Deed::Treasury(_))),
                    gift: m
                        .deeds
                        .iter()
                        .position(|d| matches!(d, Deed::Gift(_) | Deed::Subsidy(_))),
                    subsidy: m.deeds.iter().any(|d| matches!(d, Deed::Subsidy(_))),
                    grow: m.deeds.iter().position(|d| matches!(d, Deed::Grow(_))),
                    choose_target: m.deeds.iter().any(|d| {
                        matches!(
                            d,
                            Deed::Take {
                                aim: Aim::Forge,
                                ..
                            }
                        )
                    }),
                    raze: m.deeds.iter().any(|d| matches!(d, Deed::Raze(_))),
                    take: m.deeds.iter().position(|d| matches!(d, Deed::Take { .. })),
                    concession: demand::want(m).map(|(i, _)| i),
                    terms: m.deeds.iter().find_map(|d| match d {
                        Deed::Take { terms, .. } => Some(*terms),
                        _ => None,
                    }),
                    fights: m.deeds.iter().any(|d| d.fights()),
                    wonder: m.deeds.iter().position(|d| matches!(d, Deed::Wonder(_))),
                    vp: slot.vp(),
                    age: slot.age(),
                    age_name: age_name(slot.age()),
                    held: slot.held(),
                }
            })
            .collect(),
    }
}
