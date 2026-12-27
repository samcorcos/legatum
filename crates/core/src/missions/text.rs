//! The words a player reads for a mission, written from its data (`grammar`), and the static
//! catalog of every tree for the app.

use super::*;
use crate::data::building_name_for;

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

/// "2 Reisläufer", "1 Field Cannon", "2 Riflemen".
fn units(faction: Faction, unit: UnitKind, n: i32) -> String {
    let name = crate::data::unit_name_for(faction, unit);
    let many = match name.strip_suffix("man") {
        Some(stem) => format!("{stem}men"),
        None if name == "Reisläufer" || name.ends_with("ry") => name.into(),
        None => format!("{name}s"),
    };
    count(n, name, &many)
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
            Prize::Gold { .. } => "Paid once, when you finish.".into(),
            Prize::Units { .. } => "They appear in the mission’s city when you finish.".into(),
            Prize::Building { .. } => format!(
                "Built in the mission’s city when you finish. If the city has one, you get {price} Gold instead."
            ),
        },
    }
}

/// A mission by its place in the tree.
#[derive(Clone, Debug, Serialize)]
pub struct NeedText {
    pub chapter: u8,
    pub route: u8,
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
        Site::Highland => "next to Hills or Mountains".into(),
        Site::Conquered => "founded by a rival".into(),
    }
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
                "{} {} and have {} in or next to the city",
                // The Inca use no Gold, so they buy nothing.
                if faction == Faction::Inca {
                    "Train"
                } else {
                    "Train or buy"
                },
                count(
                    units,
                    &format!("new {class} unit"),
                    &format!("new {class} units")
                ),
                if units == 1 { "it" } else { "them" }
            )
        }
        Deed::Veterans { level, units } => format!(
            "Station {} of level {level} or higher in or next to the city",
            count(units, "unit", "units")
        ),
        Deed::Peace(n) => format!("Stay out of War for {n} turns in a row"),
        Deed::Friends(n) => format!(
            "Have Open Borders or an Alliance with {}",
            count(n, "rival team", "rival teams")
        ),
        Deed::Conquer(n) => format!(
            "{} {}",
            if faction == Faction::Celts {
                "Sack or capture"
            } else {
                "Capture"
            },
            count(n as i32, "rival city", "rival cities")
        ),
        Deed::Camps(n) => format!(
            "Clear {}",
            count(n as i32, "barbarian camp", "barbarian camps")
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
        Deed::Repel(n) => format!(
            "Destroy {} within {REPEL_RANGE} tiles of the city",
            count(n as i32, "enemy unit", "enemy units")
        ),
        Deed::Raid(n) => format!(
            "Pillage {}",
            count(n as i32, "rival improvement", "rival improvements")
        ),
        Deed::Gift(n) => format!("Give other empires {n} Gold in gifts"),
        Deed::Abroad { units, turns } => format!(
            "Keep {} on Open Borders or allied land for {turns} turns in a row",
            count(units, "military unit", "military units")
        ),
        Deed::Treasury(n) => {
            format!(
                "Have {} more Gold than when the mission began, not counting gifts to {}",
                goals::thousands(n),
                whose.pick("you", "them")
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
    }
}

/// The faction goal (`goals`) as a deed.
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
            "Have a Ruhr Foundry in every city, in at least {} cities",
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
            "Make {} more Food a turn than {own} cities eat",
            goals::INCA_GRANARIES_NET_FOOD
        ),
        goals::GoalRule::Swarm
        | goals::GoalRule::ScorchedEarth
        | goals::GoalRule::Sakoku
        | goals::GoalRule::None => String::new(),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct MissionText {
    pub chapter: u8,
    pub route: u8,
    pub name: &'static str,
    pub history: &'static str,
    /// Why you want it, in one sentence. Absent in a tree without goals.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prize: Option<PrizeText>,
    /// The missions that open it; with `either`, any one of them.
    pub needs: Vec<NeedText>,
    pub either: bool,
    /// Each rule about its city, in lower case: "at least 5 tiles from your capital".
    pub site: Vec<String>,
    /// Each deed as a full instruction, in the order of `MissionView::deeds`.
    pub deeds: Vec<String>,
    /// The same two lists for a rival reading this tree: "their capital" for "your capital".
    pub rival_site: Vec<String>,
    pub rival_deeds: Vec<String>,
    /// Which of `deeds` is the people's great deed (its old faction goal), if one is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub great_deed: Option<usize>,
    pub vp: u32,
    /// The World Age (1-based) that opens it.
    pub age: u8,
    pub age_name: &'static str,
    /// It scores only while its city is held.
    pub held: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct BranchText {
    pub name: &'static str,
    /// Chapter 1 to 4.
    pub missions: Vec<MissionText>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TreeText {
    pub faction: Faction,
    pub title: &'static str,
    pub ambition: &'static str,
    pub branches: Vec<BranchText>,
}

pub fn tree(faction: Faction) -> TreeText {
    let t = trees::tree(faction);
    let sites = |whose, m: &Mission| m.site.iter().map(|s| site(whose, *s)).collect();
    let deeds = |whose, m: &Mission| m.deeds.iter().map(|d| deed(whose, faction, *d)).collect();
    TreeText {
        faction,
        title: t.title,
        ambition: t.ambition,
        branches: (1..=BRANCHES)
            .map(|route| BranchText {
                name: t.branches[usize::from(route - 1)].name,
                missions: (1..=CHAPTERS)
                    .map(|chapter| {
                        let slot = Slot { chapter, route };
                        let m = slot.mission(faction);
                        let goal = slot.goal(faction);
                        let (needs, either) = slot.needs(faction);
                        MissionText {
                            chapter,
                            route,
                            name: m.name,
                            history: m.history,
                            why: goal.map(|g| g.why),
                            prize: goal.map(|g| prize_text(faction, g.prize)),
                            needs: needs
                                .iter()
                                .map(|s| NeedText {
                                    chapter: s.chapter,
                                    route: s.route,
                                })
                                .collect(),
                            either,
                            site: sites(Whose::Yours, m),
                            deeds: deeds(Whose::Yours, m),
                            rival_site: sites(Whose::Theirs, m),
                            rival_deeds: deeds(Whose::Theirs, m),
                            great_deed: m.deeds.iter().position(|d| *d == Deed::GreatDeed),
                            vp: slot.vp(),
                            age: slot.age(),
                            age_name: age_name(slot.age()),
                            held: slot.held(),
                        }
                    })
                    .collect(),
            })
            .collect(),
    }
}
