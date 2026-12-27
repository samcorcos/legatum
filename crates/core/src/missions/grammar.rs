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
/// from the board (a building, a road, Walls, a population) may already be true; the rest counts
/// from the turn the mission begins. Every mission has at least one of the second kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// The city grows by this much above its population when the mission began.
    Grow(i32),
    /// The city has this building. An upgrade of it counts.
    Build(BuildingKind),
    /// The city stands behind Walls with at least this many Walls upgrades (0: Walls alone).
    Fortify(u8),
    /// A road joins the city to the capital, with no enemy on it.
    Road,
    /// At least `units` military units in or next to the city at the end of `turns` turns running.
    Garrison { units: i32, turns: u32 },
    /// Units of the class raised after the mission began, standing in or next to the city.
    Muster { class: UnitClass, units: i32 },
    /// Military units of at least this level, in or next to the city.
    Veterans { level: u8, units: i32 },
    /// At War with no empire for this many turns running.
    Peace(u32),
    /// Open Borders or an Alliance with this many other teams at once.
    Friends(i32),
    /// Rival cities captured.
    Conquer(u32),
    /// Barbarian camps cleared.
    Camps(u32),
    /// New cities founded.
    Found(u32),
    /// This much more Gold in the treasury than at the start, gifts received left out.
    Treasury(i32),
    /// This many of the improvement on the city's own land, unpillaged.
    Improve(ImprovementKind, i32),
    /// The city runs this project for this many turns in all, instead of building.
    Work(IndustryProject, u32),
    /// Roads join the city to this many of your other cities, with no enemy on them.
    Link(i32),
    /// Enemy units (barbarians too) destroyed within `REPEL_RANGE` tiles of the city.
    Repel(u32),
    /// Rival tile improvements pillaged.
    Raid(u32),
    /// Gold sent to other teams as gifts. Gold paid in a deal buys something, so it is no gift.
    Gift(i32),
    /// At least `units` military units on land of a team you have Open Borders or an Alliance
    /// with, at the end of `turns` turns running.
    Abroad { units: i32, turns: u32 },
    /// The people's own great deed (`goals`): the Royal Tomb, the Diwan, the Colonia and so on.
    GreatDeed,
}

#[derive(Clone, Copy, Debug)]
pub struct Mission {
    /// Sentence case, at most 24 characters.
    pub name: &'static str,
    /// What really happened, in one to three plain sentences (at most 45 words).
    pub history: &'static str,
    pub site: &'static [Site],
    pub deeds: &'static [Deed],
}

/// A line of ambition through all four chapters. Each mission opens the one below it.
#[derive(Clone, Copy, Debug)]
pub struct Branch {
    /// Sentence case, at most 22 characters.
    pub name: &'static str,
    pub missions: [Mission; CHAPTERS as usize],
}

/// What finishing a mission hands over, once, in its city. Each should be of use to a mission
/// that this one opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Prize {
    Gold { amount: i32 },
    Units { unit: UnitKind, count: u8 },
    Building { building: BuildingKind },
}

/// The missions, as (chapter, branch), that must have been done before this one can begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// All of them; an empty list is a mission the tree starts with.
    All(&'static [(u8, u8)]),
    /// Any one of them: a choice of two ways in.
    Any(&'static [(u8, u8)]),
}

/// A mission as something to want: why, what opens it, and what it hands over.
#[derive(Clone, Copy, Debug)]
pub struct Goal {
    /// (chapter, branch).
    pub at: (u8, u8),
    /// One sentence to the player, at most 90 characters.
    pub why: &'static str,
    pub needs: Needs,
    pub prize: Prize,
}

#[derive(Clone, Copy, Debug)]
pub struct Tree {
    /// The name of the whole tree, for example "The gathering of the lands".
    pub title: &'static str,
    /// One sentence: the question this people's game asks.
    pub ambition: &'static str,
    pub branches: [Branch; BRANCHES as usize],
    /// One for each mission, or empty: three straight branches with no prizes.
    pub goals: &'static [Goal],
}

/// How near the city an enemy must fall for `Deed::Repel`.
pub const REPEL_RANGE: i32 = 3;
pub const CHAPTERS: u8 = 4;
pub const BRANCHES: u8 = 3;
/// The World Age that opens each chapter: Classical, Renaissance, Machine Age, World War.
pub const CHAPTER_AGE: [u8; CHAPTERS as usize] = [2, 4, 6, 7];
/// VP for a mission of each chapter.
pub const CHAPTER_VP: [u32; CHAPTERS as usize] = [1, 1, 2, 3];
/// From this chapter on, a finished mission scores only while you hold its city.
pub const HELD_FROM: u8 = 3;
