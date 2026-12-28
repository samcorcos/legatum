//! Siege (user decision 2026-10-22; Iron-only rules 75 / #639, 2026-11-30): an upgrade,
//! equipped in the owner's own territory like a unit upgrade (`Order::UpgradeSiege`), that makes
//! one land military unit ignore enemy Walls when it attacks a city.
//!
//! - **Who.** Any land military unit except a Scout (`data::can_have_siege`), once its owner knows
//!   Mathematics (`data::siege_tier` > 0).
//! - **What.** `battle::siege_cover`: the unit's attacks on a city fight as if the city had no
//!   Walls up to the tier of its owner's technology (Mathematics level I, Machinery II,
//!   Metallurgy III). The tier follows the technology, so nothing is equipped twice.
//! - **Price.** 0 Gold (`data::SIEGE_BASE_GOLD = 0`); Iron supply is the sole resource limit.
//! - **Iron.** Each Siege unit uses 1 Iron supply while it exists (`data::SIEGE_USES_IRON`): the
//!   upgrade needs 1 spare, and short of supply the newest users go idle and fight 25% weaker
//!   (`resources::SupplyUser::Siege`).
//! - **Kept** through unit upgrades; the unit cannot act on the turn it equips Siege.
//! - **Removable** (user, 2026-12-28, #3692; `Order::RemoveSiege`): in the owner's own territory,
//!   for the unit's turn and no Gold. The Iron is free for later orders in the same list.
//! - **Built in from the Industrial era** (designer, 2026-10-28; `data::built_in_siege`): an
//!   Industrial or later land unit ignores every Walls tier without equipping anything, so it is not
//!   offered Siege, and a Siege unit that upgrades into one drops the bought flag (and its Iron).

use crate::data;
use crate::state::GameState;
use crate::types::*;

/// The Gold price of Siege for a unit of `kind`, with its breakdown (0 Gold since rules 75 / #639).
pub fn price(_state: &GameState, _player: PlayerId, kind: UnitKind) -> Breakdown {
    let mut b = Breakdown::default();
    let base = data::siege_gold(kind);
    if base > 0 {
        b.add("Siege, by the unit's era", base);
    }
    b
}

/// Why `unit` cannot be given Siege now, or its price. `gold` is the treasury left;
/// `earlier_iron` the Siege upgrades and Iron-using upgrades ahead of this order in the same
/// list (`rules::validate_orders`).
pub fn check(
    state: &GameState,
    player: PlayerId,
    unit: UnitId,
    gold: i32,
    earlier_iron: i32,
) -> Result<Breakdown, String> {
    check_with_supply(state, player, unit, gold, earlier_iron, None)
}

/// [`check`], reading Iron from one view's counts (`resources::ViewSupply`) when given.
pub(crate) fn check_with_supply(
    state: &GameState,
    player: PlayerId,
    unit: UnitId,
    gold: i32,
    earlier_iron: i32,
    supply: Option<&crate::resources::ViewSupply>,
) -> Result<Breakdown, String> {
    check_with_supply_reason(state, player, unit, gold, earlier_iron, supply)
}

/// [`check_with_supply`], worded or not (`economy::Reason`) so decision views skip formatting
/// and the uncached shortage-text map scan.
pub(crate) fn check_with_supply_reason<R: crate::economy::Reason>(
    state: &GameState,
    player: PlayerId,
    unit: UnitId,
    gold: i32,
    earlier_iron: i32,
    supply: Option<&crate::resources::ViewSupply>,
) -> Result<Breakdown, R> {
    let Some(u) = state.units.get(&unit) else {
        return Err(R::word(|| "no such unit".into()));
    };
    let name = || data::unit_name_for(state.player(player).faction, u.kind);
    if data::built_in_siege(u.kind) {
        return Err(R::word(|| {
            format!(
                "{} needs no Siege: it already does full damage to Walls up to level {}.",
                name(),
                data::wall_level_label(data::siege_cover(u.kind, None))
            )
        }));
    }
    if !data::can_have_siege(u.kind) {
        return Err(R::word(|| format!("{} cannot have Siege", name())));
    }
    if u.siege {
        return Err(R::word(|| format!("{} already has Siege", name())));
    }
    if data::siege_tier(&state.player(player).techs) == 0 {
        return Err(R::word(|| {
            format!("Siege needs {}", data::tech_name(TechId::Mathematics))
        }));
    }
    if crate::provinces::in_unannexed_outpost_territory(state, player, u.pos) {
        return Err(R::word(|| {
            "Siege cannot be equipped in an occupied outpost".into()
        }));
    }
    if state.map.get(u.pos).and_then(|t| t.owner) != Some(player) {
        return Err(R::word(|| {
            "Siege is equipped only in your own territory".into()
        }));
    }
    let price = price(state, player, u.kind);
    if price.total > 0 && gold < price.total {
        return Err(R::word(|| {
            format!("Siege costs {} Gold, you have {gold}", price.total)
        }));
    }
    if iron_blocker_reason::<crate::economy::Blocked>(state, player, earlier_iron, supply).is_some()
    {
        return Err(R::word(|| {
            let text = iron_blocker(state, player, earlier_iron, supply).unwrap_or_default();
            format!("Siege: {}", crate::rules::units::lowercase_first(&text))
        }));
    }
    Ok(price)
}

/// Why `u` cannot have its Siege removed now.
pub(crate) fn check_remove(
    state: &GameState,
    player: PlayerId,
    u: &crate::state::Unit,
) -> Result<(), String> {
    if !u.siege {
        return Err(format!(
            "{} has no Siege to remove",
            data::unit_name_for(state.player(player).faction, u.kind)
        ));
    }
    if crate::provinces::in_unannexed_outpost_territory(state, player, u.pos) {
        return Err("Siege cannot be removed in an occupied outpost".into());
    }
    if state.map.get(u.pos).and_then(|t| t.owner) != Some(player) {
        return Err("Siege is removed only in your own territory".into());
    }
    Ok(())
}

/// Why no Iron can be spared for one more Siege unit (`None` when Siege uses none, or one is
/// spare after `earlier` others in the same order list).
pub(crate) fn iron_blocker(
    state: &GameState,
    player: PlayerId,
    earlier: i32,
    supply: Option<&crate::resources::ViewSupply>,
) -> Option<String> {
    iron_blocker_reason(state, player, earlier, supply)
}

fn iron_blocker_reason<R: crate::economy::Reason>(
    state: &GameState,
    player: PlayerId,
    earlier: i32,
    supply: Option<&crate::resources::ViewSupply>,
) -> Option<R> {
    if state.setup.rule_experiments.industry {
        if !crate::data::SIEGE_USES_IRON {
            return None;
        }
        return crate::industry::steel_shortage::<R>(state, player, None, earlier, supply);
    }
    let need = crate::resources::siege_need()?;
    crate::resources::shortage_after_with_supply(state, player, need, None, earlier, supply)
}
