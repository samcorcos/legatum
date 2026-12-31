//! The icon beside each line (TS `reportIcons.ts::eventIcon` and `CATEGORY_ICON`, with the icons `format.ts` gives a line
//! itself). Beside the plain icons there are the reward emblems (`emblem-*`), the treaty star (`treaty-*`), an era's
//! numeral (`era-numeral:III`), a resource's medallion (`resource-iron`) and a natural wonder's painting
//! (`wonder:MountFuji`), as in the web's `Glyph`.

use super::{Category, Ctx};
use crate::icons::{building_icon, item_icon, unit_icon};
use legatum_core::Event;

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

/// The icon of one event's own line; None to use its category's.
pub fn event_icon(ctx: &Ctx, e: &Event) -> Option<String> {
    use Event as E;
    let name = match e {
        E::CityCaptured { .. }
        | E::CityLiberated { .. }
        | E::CityBought { .. }
        | E::CapitalFell { .. }
        | E::WarSettled {
            fallen: Some(_), ..
        } => "emblem-captured",
        E::CityRazed { by, .. } if ctx.mine(*by) => "emblem-captured",
        E::CityRazed { .. } => "ui-alert",
        E::CityRazeTick { .. } => "goal-new-fire",
        E::Battle { ranged: true, .. } => "unit-archer",
        E::Battle { .. } => "unit-spearman",
        E::UnitDestroyed {
            unit_kind, owner, ..
        }
        | E::GuardLeft {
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
        E::CityStarved { .. } => "yield-food",
        E::ProductionCompleted { item, owner, .. } => {
            return Some(item_icon(item, ctx.faction(*owner)));
        }
        E::ItemBought { .. }
        | E::TileBought { .. }
        | E::TreatyPayment { .. }
        | E::GoldGiven { .. } => "yield-gold",
        E::ConcessionDelivered { resource: None, .. }
        | E::ConcessionCancelled { resource: None, .. } => "yield-gold",
        E::ConcessionDelivered {
            resource: Some(resource),
            ..
        }
        | E::ConcessionCancelled {
            resource: Some(resource),
            ..
        } => {
            return Some(format!("resource-{resource:?}").to_lowercase());
        }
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
        E::GreatWorkCompleted { building, .. } | E::GreatWorkLost { building, .. } => {
            return Some(building_icon(*building, None));
        }
        E::MegaprojectStarted { .. } => "emblem-greatwork",
        E::TechResearched { .. } | E::RecursiveAiAgain { .. } | E::FreeTechsChosen { .. } => {
            "emblem-tech"
        }
        E::EraEntered { era, .. } | E::AgeBegan { era, .. } => {
            const NUMERALS: [&str; 9] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
            let at = (*era as usize).saturating_sub(1);
            let numeral = NUMERALS
                .get(at)
                .map_or_else(|| (at + 1).to_string(), |n| (*n).into());
            return Some(format!("era-numeral:{numeral}"));
        }
        E::CapitalTaken { .. } | E::CapitalLost { .. } => "vp",
        E::TombStarted { .. } | E::TombPaused { .. } | E::TombRaised { .. } => "goal-royal-tomb",
        E::SignalBroadcast { .. } => "building-lyceum",
        E::RoadsLaid { .. } => "building-yamrelaystation",
        E::VeteranRetired { .. } => "building-agoge",
        E::WildCalled { .. } => "ui-camp",
        E::RuinExplored { .. } => "emblem-ruin",
        E::WonderDiscovered { wonder, .. } => return Some(format!("wonder:{wonder:?}")),
        E::BarbarianCampCleared { .. } => "emblem-camp",
        E::MarketBought { kind, .. } | E::MarketSold { kind, .. } => {
            return Some(format!("resource-{}", kind.name()).to_lowercase());
        }
        E::ResourcesRevealed { resource, .. } => {
            return Some(format!("resource-{resource:?}").to_lowercase());
        }
        E::WarDeclared { .. }
        | E::WarJoined { .. }
        | E::CallToArms { .. }
        | E::CallAnswered { .. }
        | E::CallLapsed { .. } => "unit-spearman",
        E::PeaceEstablished { .. }
        | E::TreatyActivated { .. }
        | E::ConquestsCounted { .. }
        | E::WarSettled { fallen: None, .. } => "treaty-peace",
        E::TreatyEnded { .. }
        | E::TreatyBreached { .. }
        | E::AllianceBetrayed { .. }
        | E::WarWearied { .. }
        | E::Coalition { .. }
        | E::VictoryHoldBroken { .. } => "ui-alert",
        E::ProposalCreated { .. }
        | E::ProposalAccepted { .. }
        | E::ProposalRejected { .. }
        | E::ProposalWithdrawn { .. }
        | E::ProposalExpired { .. }
        | E::ProposalInvalidated { .. } => "treaty-offer",
        E::PlayerEliminated { .. } => "ui-cross",
        E::MissionLost { .. } | E::MissionCancelled { .. } | E::MissionCutOff { .. } => {
            "ui-trend-down"
        }
        E::MissionTarget { .. } => "emblem-captured",
        E::MissionBegun { .. }
        | E::MissionCompleted { .. }
        | E::GameWon { .. }
        | E::GameDrawn { .. }
        | E::VictoryHoldStarted { .. } => "emblem-milestone",
        _ => return None,
    };
    Some(name.into())
}
