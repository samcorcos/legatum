use super::*;
use crate::Knobs;
use crate::fixture::{ME, ViewBuilder};
use legatum_core::{Faction, Hex, PlayerView};

fn planner(v: &PlayerView) -> Planner<'_> {
    Planner::new(v, Knobs::for_faction(v.faction_of(ME)), v.faction_of(ME), 7)
}

#[test]
fn factions_without_a_gated_goal_item_ask_for_no_extra_research() {
    // The audit: these goals wait on nothing the research planner could still deliver.
    for faction in [
        Faction::Switzerland,
        Faction::Athens,
        Faction::Byzantium,
        Faction::Celts,
        Faction::Germany,
        Faction::Sparta,
        Faction::Mongols,
    ] {
        let mut v = ViewBuilder::new(24, 18)
            .faction(faction)
            .city(1, ME, Hex::new(4, 4), 4)
            .build();
        v.players[0].faction_goal_done = false;
        assert!(planner(&v).goal_techs().is_empty(), "{faction:?}");
    }
}
