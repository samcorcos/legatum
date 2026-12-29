//! The icon beside each line (TS `reportIcons.ts::eventIcon` and `CATEGORY_ICON`, with the icons `format.ts` gives a line
//! itself). Beside the plain icons there are the reward emblems (`emblem-*`), the treaty star (`treaty-*`), an era's
//! numeral (`era-numeral:III`), a resource's medallion (`resource-iron`) and a natural wonder's painting
//! (`wonder:MountFuji`), as in the web's `Glyph`.

use super::{Category, Ctx};
use crate::icons::{building_icon, item_icon, unit_icon};
use legatum_core::{Event, Faction};

/// TS `CATEGORY_ICON`: for a line with no icon of its own.
pub fn category_icon(category: Category) -> &'static str {
    match category {
        Category::Losses => "ui-alert",
        Category::Attack => "ui-siege",
        Category::Diplomacy => "treaty-offer",
        Category::Victory => "vp",
        Category::Discoveries => "ruin",
        Category::Combat => "unit-spearman",
        Category::Cities => "city",
        Category::Science => "yield-science",
        Category::Economy => "yield-gold",
        Category::Movement => "mark-move",
        Category::Orders => "mark-skip",
    }
}

/// TS `FACTION_GOAL[faction].icon`.
fn goal_icon(faction: Faction) -> &'static str {
    use Faction as F;
    match faction {
        F::Egypt => "goal-royal-tomb",
        F::Aztecs | F::Russia => "goal-new-fire",
        F::Switzerland => "yield-gold",
        F::India => "building-imperialdiwan",
        F::Byzantium => "building-wallsofconstantinople",
        F::Germany => "building-foundry",
        F::Celts => "ui-camp",
        F::Mongols => "building-yamrelaystation",
        F::Sparta => "building-agoge",
        F::Athens => "building-lyceum",
        F::Rome => "goal-colonia",
        F::Inca => "yield-food",
    }
}

/// The icon of one event's own line; None to use its category's.
pub fn event_icon(ctx: &Ctx, e: &Event) -> Option<String> {
    use Event as E;
    let name = match e {
        E::CityCaptured { .. } | E::CityBought { .. } | E::CapitalFell { .. } => "emblem-captured",
        E::CityRazed { by, .. } if ctx.mine(*by) => "emblem-captured",
        E::CityRazed { .. } => "ui-alert",
        E::CityRazeTick { .. } | E::SwarmUnleashed { .. } | E::ScorchedEarth { .. } => {
            "goal-new-fire"
        }
        E::Battle { ranged: true, .. } => "unit-archer",
        E::Battle { .. } => "unit-spearman",
        E::UnitDestroyed {
            unit_kind, owner, ..
        }
        | E::UnitPromoted {
            unit_kind, owner, ..
        }
        | E::UnitSpecialized {
            unit_kind, owner, ..
        } => return Some(unit_icon(*unit_kind, ctx.faction(*owner))),
        E::AircraftRebased { kind, owner, .. } => {
            return Some(unit_icon(*kind, ctx.faction(*owner)));
        }
        E::UnitUpgraded { to, owner, .. } => return Some(unit_icon(*to, ctx.faction(*owner))),
        E::SiegeBought { unit, owner, .. } | E::SiegeRemoved { unit, owner } => {
            return Some(unit_icon(ctx.unit_kind(*unit)?, ctx.faction(*owner)));
        }
        E::UnitHealed { .. } => "mark-heal",
        E::CityFounded { .. } => "emblem-founded",
        E::FlowerWars { .. } | E::CityGrew { .. } => "emblem-growth",
        E::CityStarved { .. } | E::TributeBegun { .. } => "yield-food",
        E::ProductionCompleted { item, owner, .. } => {
            return Some(item_icon(item, ctx.faction(*owner)));
        }
        E::ItemBought { .. }
        | E::TileBought { .. }
        | E::TreatyPayment { .. }
        | E::GoldGiven { .. } => "yield-gold",
        E::TileBuyLost { .. } | E::CityLooted { .. } | E::CityBombarded { .. } => "ui-alert",
        E::TilePillaged {
            raider,
            healed,
            food,
            ..
        } => match (ctx.mine(*raider), *healed > 0, food.is_some()) {
            (false, ..) => "ui-alert",
            (_, true, _) => "mark-heal",
            (_, _, true) => "yield-food",
            _ => "yield-gold",
        },
        E::WonderRaceLost { building, .. }
        | E::GreatWorkCompleted { building, .. }
        | E::GreatWorkLost { building, .. } => return Some(building_icon(*building, None)),
        E::MegaprojectStarted { .. } => "emblem-greatwork",
        E::TechResearched { .. } | E::FreeTechsChosen { .. } => "emblem-tech",
        E::EraEntered { era, .. } | E::AgeBegan { era, .. } => {
            const NUMERALS: [&str; 9] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
            let at = (*era as usize).saturating_sub(1);
            let numeral = NUMERALS
                .get(at)
                .map_or_else(|| (at + 1).to_string(), |n| (*n).into());
            return Some(format!("era-numeral:{numeral}"));
        }
        E::TreatiseBegun { .. } => "yield-science",
        E::CapitalTaken { .. } | E::CapitalLost { .. } => "vp",
        E::FactionGoalCompleted { player, .. } | E::FactionGoalLost { player, .. }
            if ctx.faction(*player).is_none() =>
        {
            "vp"
        }
        // The tomb standing wears its own emblem; one taken with its city keeps the goal's mark.
        E::FactionGoalCompleted {
            faction: Faction::Egypt,
            player,
            ..
        } if !ctx
            .complete()
            .any(|x| matches!(x, E::CityCaptured { to, .. } if to == player)) =>
        {
            "emblem-tomb"
        }
        E::FactionGoalCompleted { faction, .. } => goal_icon(*faction),
        E::FactionGoalLost { faction, .. } => match faction {
            Faction::Byzantium
            | Faction::Mongols
            | Faction::Rome
            | Faction::Egypt
            | Faction::India => goal_icon(*faction),
            _ => "ui-trend-down",
        },
        E::SakokuClosed { .. } | E::SakokuReopened { .. } => "ui-sakoku",
        E::TombStarted { .. } | E::TombPaused { .. } | E::TombRaised { .. } => "goal-royal-tomb",
        E::SignalBroadcast { .. } => "building-lyceum",
        E::RoadsLaid { .. } => "building-yamrelaystation",
        E::VeteranRetired { .. } => "building-agoge",
        E::WildCalled { .. } => "ui-camp",
        E::RuinExplored { .. } => "emblem-ruin",
        E::WonderDiscovered { wonder, .. } => return Some(format!("wonder:{wonder:?}")),
        E::BarbarianCampCleared { .. } => "emblem-camp",
        E::ResourcesRevealed { resource, .. }
        | E::SupplyShortage { resource, .. }
        | E::ResourceLeaseExpiring { resource, .. } => {
            return Some(format!("resource-{resource:?}").to_lowercase());
        }
        E::SteelShortage { .. } => "resource-steel",
        E::MunitionsShortage { .. } => "resource-munitions",
        E::MachinesShortage { .. } => "resource-machines",
        E::WarDeclared { .. }
        | E::WarJoined { .. }
        | E::CallToArms { .. }
        | E::CallAnswered { .. }
        | E::CallLapsed { .. } => "unit-spearman",
        E::PeaceEstablished { .. } | E::TreatyActivated { .. } => "treaty-peace",
        E::TreatyEnded { .. }
        | E::TreatyBreached { .. }
        | E::AllianceBetrayed { .. }
        | E::Coalition { .. }
        | E::VictoryHoldBroken { .. } => "ui-alert",
        E::ProposalCreated { .. }
        | E::ProposalAccepted { .. }
        | E::ProposalRejected { .. }
        | E::ProposalWithdrawn { .. }
        | E::ProposalExpired { .. }
        | E::ProposalInvalidated { .. } => "treaty-offer",
        E::PlayerEliminated { .. } => "ui-cross",
        E::MissionLost { .. } => "ui-trend-down",
        E::MissionBegun { .. }
        | E::MissionCompleted { .. }
        | E::EraObjectiveScored { .. }
        | E::LevyEnded { .. }
        | E::GameWon { .. }
        | E::GameDrawn { .. }
        | E::VictoryHoldStarted { .. } => "emblem-milestone",
        _ => return None,
    };
    Some(name.into())
}
