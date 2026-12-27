//! The words a player reads for a mission, written from its data (`grammar`), and the static
//! catalog of every tree for the app.

use super::*;
use crate::data::building_name_for;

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

/// Where the mission's city must be.
pub fn site(site: Site) -> String {
    match site {
        Site::Provincial => "not your capital".into(),
        Site::Capital => "your capital".into(),
        Site::Frontier(n) => format!("within {n} tiles of a rival’s land"),
        Site::Distant(n) => format!("at least {n} tiles from your capital"),
        Site::Small(n) => format!("population {n} or less"),
        Site::Coastal => "on the coast".into(),
        Site::River => "on a river".into(),
        Site::Highland => "next to Hills or Mountains".into(),
        Site::Desert => "next to Desert".into(),
        Site::Conquered => "founded by a rival".into(),
    }
}

/// What must be done.
pub fn deed(faction: Faction, deed: Deed) -> String {
    match deed {
        Deed::Grow(n) => format!("Grow the city by {n} population"),
        Deed::Reach(n) => format!("Grow the city to population {n}"),
        Deed::Build(b) => format!("Build {}", a_building(faction, b)),
        Deed::Fortify(0) => format!("Have {} here", a_building(faction, BuildingKind::Walls)),
        Deed::Fortify(n) => format!(
            "Have {} here with {}",
            a_building(faction, BuildingKind::Walls),
            count(i32::from(n), "upgrade", "upgrades")
        ),
        Deed::Road => "Join the city to your capital by road".into(),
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
                "Raise {} and station {} in or next to the city",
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
        Deed::Peace(n) => format!("Be at War with no empire for {n} turns in a row"),
        Deed::Friends(n) => format!(
            "Have Open Borders or an Alliance with {}{}",
            count(n, "other team", "other teams"),
            if n > 1 {
                ", or all of them if fewer remain"
            } else {
                ""
            }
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
            count(n, "other city of yours", "other cities of yours")
        ),
        Deed::Repel(n) => format!(
            "Destroy {} within {REPEL_RANGE} tiles of the city",
            count(n as i32, "enemy unit", "enemy units")
        ),
        Deed::Raid(n) => format!(
            "Pillage {}",
            count(n as i32, "rival improvement", "rival improvements")
        ),
        Deed::Gift(n) => format!("Give {n} Gold to other empires"),
        Deed::Abroad { units, turns } => format!(
            "Keep {} for {turns} turns in a row on the land of an ally or an empire with Open Borders",
            count(units, "military unit", "military units")
        ),
        Deed::Treasury(n) => format!("Add {n} Gold to your treasury"),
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
        Deed::GreatDeed => great_deed(faction).into(),
    }
}

/// The faction goal (`goals`) as a deed.
fn great_deed(faction: Faction) -> &'static str {
    match goals::default_rule(faction) {
        goals::GoalRule::Hoard => "Hold 5,000 Gold",
        goals::GoalRule::Diwan => "Build and hold the Imperial Diwan",
        goals::GoalRule::Walls => "Raise the Walls of Constantinople in your first capital",
        goals::GoalRule::Factories => "Have a Ruhr Foundry in every city, in at least 4 cities",
        goals::GoalRule::Wild => "Raise a warband camp on the land of every city you own",
        goals::GoalRule::Retire => "Retire 3 veterans in a city with an Agoge",
        goals::GoalRule::Hall => "Build and hold the Yam Relay Station",
        goals::GoalRule::Broadcast => "Share your learning: every rival gains free technologies",
        goals::GoalRule::Colonia => {
            "Found a Colonia Victrix: a level 3 veteran founds a city within 2 tiles of a rival’s land"
        }
        goals::GoalRule::Tomb => "Raise the Royal Tomb: 15 turns in which no city builds or grows",
        goals::GoalRule::ImperialGranaries => "Make 100 more Food a turn than your cities eat",
        goals::GoalRule::Swarm
        | goals::GoalRule::ScorchedEarth
        | goals::GoalRule::Sakoku
        | goals::GoalRule::None => "",
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct MissionText {
    pub chapter: u8,
    pub route: u8,
    pub name: &'static str,
    pub history: &'static str,
    /// Each rule about its city, in lower case: "at least 5 tiles from your capital".
    pub site: Vec<String>,
    /// Each deed as a full instruction, in the order of `MissionView::deeds`.
    pub deeds: Vec<String>,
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
                        MissionText {
                            chapter,
                            route,
                            name: m.name,
                            history: m.history,
                            site: m.site.iter().map(|s| site(*s)).collect(),
                            deeds: m.deeds.iter().map(|d| deed(faction, *d)).collect(),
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
