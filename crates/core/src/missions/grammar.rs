//! What a mission is made of. Trees (`trees/`) are data in these words; `mod.rs` checks them,
//! and `text` writes the rule the player reads, so the words can never disagree with the check.

use crate::types::*;
use serde::{Deserialize, Serialize};

/// Which of your cities can host a mission. Every listed site must fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// Any city but the capital.
    Provincial,
    /// Your capital only.
    Capital,
    /// Within this many tiles of land a rival team owns.
    Frontier(i32),
    /// At least this many tiles from your capital.
    Distant(i32),
    /// Population at most this.
    Small(i32),
    /// On or next to the Coast.
    Coastal,
    /// A river runs along the city's own tile.
    River,
    /// Hills or Mountains next to the city.
    Highland,
    /// Founded by another empire.
    Conquered,
}

/// One thing the chosen city (or the empire, from that city's mission) must do. What is read
/// from the board (a building, a road, Walls, improvements) may already be true; the rest counts
/// from the turn the mission begins. Every mission has at least one of the second kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// The city grows by this much above its population when the mission began. Stays done once reached.
    Grow(i32),
    /// The city has this building. An upgrade of it counts.
    Build(BuildingKind),
    /// The city stands behind Walls with at least this many Walls upgrades (0: Walls alone).
    Fortify(u8),
    /// A road joins the city to the capital, with no enemy on it.
    Road,
    /// At least `units` military units in or next to the city at the end of `turns` turns running.
    Garrison { units: i32, turns: u32 },
    /// Current-era or newer units of the class the city trains or buys after the mission began, wherever they go next.
    Muster { class: UnitClass, units: i32 },
    /// Military units of at least this level, in or next to the city. Stays done once reached.
    Veterans { level: u8, units: i32 },
    /// At War with no empire for this many turns running.
    Peace(u32),
    /// Open Borders or an Alliance with this many other teams at once.
    Friends(i32),
    /// Your army takes rival cities the game names when the mission begins (`targets`), and does
    /// with them what the terms say. At most one in a mission.
    Take { aim: Aim, cities: u8, terms: Terms },
    /// Your army fights one rival the game names when the mission begins (`demand`) and takes a city
    /// from it. In the Peace you give that city back, and the rival pays. At most one in a tree.
    Concession(Want),
    /// At the end of one turn, military units on this many of the land tiles beside a city `Take`
    /// names, or on all of them if there are fewer. A city taken without it is not counted.
    Ring(i32),
    /// Rival empires' military units destroyed, never barbarians.
    Rout {
        units: u32,
        by: Option<UnitClass>,
        place: Place,
    },
    /// At least `units` military units on land of empires you are at War with, at the end of
    /// `turns` turns running.
    Encamp { units: i32, turns: u32 },
    /// Gold rivals pay you at once in the treaties that end Wars.
    Tribute(i32),
    /// Gold given to empires that are at War with somebody while you are at War with neither.
    Subsidy(i32),
    /// Rival cities bought (Byzantium only).
    Buy(u32),
    /// One unit leaves the city, gets at least this many tiles from it, and comes back.
    Voyage(i32),
    /// One unit leaves the city, visits this many of your other cities, and comes back.
    Tour(i32),
    /// New cities founded.
    Found(u32),
    /// This much more Gold in the treasury than at the start. Gifts, deals and prizes are left out.
    Treasury(i32),
    /// This many of the improvement on the city's own land, unpillaged.
    Improve(ImprovementKind, i32),
    /// The city runs this project for this many turns in all, instead of building.
    Work(IndustryProject, u32),
    /// Roads join the city to this many of your other cities, with no enemy on them.
    Link(i32),
    /// Rival tile improvements pillaged.
    Raid(u32),
    /// Population lost to our own fires in occupied rival cities we finish razing.
    Raze(u32),
    /// Gold sent to other teams as gifts. Gold paid in a deal buys something, so it is no gift.
    Gift(i32),
    /// At least `units` military units on land of a team you have Open Borders or an Alliance
    /// with, at the end of `turns` turns running.
    Abroad { units: i32, turns: u32 },
    /// The people's own great deed (`goals`): the Royal Tomb, the Diwan, the Colonia and so on.
    GreatDeed,
    /// The city builds this world wonder, or any it can when None. Only the mission's city can,
    /// and only while the mission is under way (`missions::wonder_blocker`).
    Wonder(Option<BuildingKind>),
}

impl Deed {
    /// Whether Byzantium's Buy a city can satisfy this deed (`targets::judge`, `text::take`).
    pub fn buyable_by(self, faction: Faction) -> bool {
        faction == Faction::Byzantium
            && matches!(
                self,
                Deed::Take { aim, terms, .. } if aim != Aim::Capital && terms.buyable()
            )
    }

    /// Whether this deed can only be done by fighting a rival empire (taking a city in War or
    /// destroying an army). For Byzantium, a `Take` that can be bought does not require a fight.
    /// Pillage, a camp in enemy land and training do not count.
    pub fn fights_for(self, faction: Faction) -> bool {
        self.fights() && !self.buyable_by(faction)
    }

    /// Whether this deed is a combat or conquest deed in the mission grammar (used for unit-prize
    /// eligibility and generic tree structure). For faction-accurate "requires combat", use
    /// `fights_for(faction)`.
    pub fn fights(self) -> bool {
        matches!(
            self,
            Deed::Take { .. } | Deed::Raze(_) | Deed::Concession(_) | Deed::Rout { .. }
        )
    }
}

/// What a `Concession` asks for, and of whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Want {
    /// The resource you are shortest of, each turn, from the nearest rival that can supply it. If
    /// none can, Gold each turn.
    Resource,
    /// `demand::GOLD` at once or `demand::GOLD_RATE` each turn, from the nearest rival.
    Gold,
    /// `demand::GOLD_RATE` each turn, from the nearest rival.
    Tribute,
    /// The same, from the rival with the most Gold, however far.
    Richest,
}

/// Which rival city a `Take` names: always the nearest to the mission's city that fits, or the
/// nearest of any kind when none does (`targets::choose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Aim {
    Nearest,
    /// Choose a single city where a Forge was seen. No substitute.
    Forge,
    /// On or next to the Coast.
    Port,
    /// A river runs along its tile.
    River,
    /// Hills or Mountains next to it.
    Heights,
    /// Of the rival with the most cities you know.
    Largest,
    /// A capital.
    Capital,
    /// One you founded and a rival holds.
    Lost,
}

/// What has to happen to a city `Take` names. An army only occupies a city until a Peace says
/// whose it is (`limited_wars`), so most terms never ask for the land.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "turns", rename_all = "lowercase")]
pub enum Terms {
    /// Your army takes it.
    Taken,
    /// Your army holds it at the end of this many turns running.
    Hold(u32),
    /// It is yours once you are at Peace.
    Keep,
    /// It is its owner's again once you are at Peace.
    Return,
    /// Peace, and then the unit that held it comes home to your capital.
    Triumph,
}

impl Terms {
    /// Whether Byzantium buying a named rival city satisfies these terms.
    pub const fn buyable(self) -> bool {
        matches!(self, Terms::Taken | Terms::Hold(_) | Terms::Keep)
    }
}

/// Where a `Rout` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Anywhere,
    /// Within `HOME_RANGE` tiles of the mission's city.
    Home,
    /// On land of an empire you are at War with.
    TheirLand,
}

/// What finishing a mission hands over, once, in its city. Each should be of use to a mission
/// that this one opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Prize {
    Gold {
        amount: i32,
    },
    /// What an empire without Gold (the Inca) gets where another gets Gold.
    Food {
        amount: i32,
    },
    Units {
        unit: UnitKind,
        count: u8,
    },
    Building {
        building: BuildingKind,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Mission {
    /// Something to do, as an order: "Tunnel the Alps". Sentence case, at most 24 characters.
    pub name: &'static str,
    /// Why you want it: one sentence to the player, at most 90 characters.
    pub why: &'static str,
    /// What really happened, in one to three plain sentences (at most 45 words).
    pub history: &'static str,
    pub site: &'static [Site],
    pub deeds: &'static [Deed],
    pub prize: Prize,
}

#[derive(Clone, Copy, Debug)]
pub struct Tree {
    /// The name of the whole tree, for example "The gathering of the lands".
    pub title: &'static str,
    /// One sentence: the question this people's game asks.
    pub ambition: &'static str,
    /// Two missions for each Age, Classical to Future. Either one opens the next Age's pair.
    pub missions: [[Mission; ROUTES as usize]; CHAPTERS as usize],
}

/// How near the city an enemy must fall for `Place::Home`.
pub const HOME_RANGE: i32 = 4;
/// One chapter for each World Age from the Classical (Age 2) to the Future (Age 9).
pub const CHAPTERS: u8 = 8;
/// Missions in a chapter.
pub const ROUTES: u8 = 2;
/// Every mission is worth the same.
pub const MISSION_VP: u32 = 1;
/// Most missions an empire can have under way at once.
pub const MAX_UNDER_WAY: usize = 2;
/// From this chapter on (the Industrial Age), a finished mission scores only while you hold its
/// city.
pub const HELD_FROM: u8 = 4;
