//! One file per people. Each mission's sources are in `docs/design/missions/`.

use super::grammar::Tree;
use crate::types::Faction;

mod prelude {
    pub(super) use super::super::grammar::{
        Aim, Deed::*, Mission, Place, Prize, Site::*, Terms, Tree, Want,
    };
    pub(super) use crate::types::BuildingKind::*;
    pub(super) use crate::types::ImprovementKind::*;
    pub(super) use crate::types::IndustryProject::{Food, Gold, Science};
    pub(super) use crate::types::UnitClass::{Melee, Mounted, Ranged};
}

mod athens;
mod aztecs;
mod byzantium;
mod celts;
mod egypt;
mod germany;
mod inca;
mod india;
mod mali;
mod mongols;
mod rome;
mod russia;
mod sparta;
mod switzerland;

pub fn tree(faction: Faction) -> &'static Tree {
    match faction {
        Faction::Athens => &athens::TREE,
        Faction::Aztecs => &aztecs::TREE,
        Faction::Byzantium => &byzantium::TREE,
        Faction::Celts => &celts::TREE,
        Faction::Egypt => &egypt::TREE,
        Faction::Germany => &germany::TREE,
        Faction::Inca => &inca::TREE,
        Faction::India => &india::TREE,
        Faction::Mali => &mali::TREE,
        Faction::Mongols => &mongols::TREE,
        Faction::Rome => &rome::TREE,
        Faction::Russia => &russia::TREE,
        Faction::Sparta => &sparta::TREE,
        Faction::Switzerland => &switzerland::TREE,
    }
}
