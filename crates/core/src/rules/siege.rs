//! Siege (user decision 2026-10-22; Iron-only rules 75 / #639, 2026-11-30): an upgrade,
//! equipped in the owner's own territory like a unit upgrade (`Order::UpgradeSiege`), that makes
//! one land military unit ignore enemy Walls when it attacks a city.
//!
//! - **Who.** Pre-Industrial melee and ranged units (`data::can_have_siege`), once their owner
//!   knows Mathematics (`data::siege_tier` > 0). Horse-mounted units (`data::is_horse_mounted`),
//!   Scouts, and aircraft cannot equip Siege (#5384).
//! - **What.** `battle::siege_cover`: the unit's attacks on a city fight as if the city had no
//!   Walls up to the tier of its owner's technology (Mathematics level I, Machinery II,
//!   Metallurgy III). The tier follows the technology, so nothing is equipped twice.
//! - **Price.** 0 Gold (`data::SIEGE_BASE_GOLD = 0`) and `stockpile::COST` Steel (Iron without
//!   Industry), paid once.
//! - **Kept** through unit upgrades; the unit cannot act on the turn it equips Siege.
//! - **Removable** (user, 2026-12-28, #3692; `Order::RemoveSiege`): in the owner's own territory,
//!   for the unit's turn and no Gold. Its materials go back to the stockpile.
//! - **Built in from the Industrial era** (designer, 2026-10-28; horse-mounted units excluded,
//!   #5384; `data::built_in_siege`): Industrial+ melee and ranged units and mechanised armour from
//!   Early Tank onward ignore Walls up to their own era tier without equipping anything, so they
//!   are not offered Siege, and a Siege unit that upgrades into one drops the bought flag.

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

/// Why `unit` cannot be given Siege now, or its price. `gold` is the treasury left.
pub fn check(
    state: &GameState,
    player: PlayerId,
    unit: UnitId,
    gold: i32,
) -> Result<Breakdown, String> {
    check_reason(state, player, unit, gold, None)
}

/// [`check`], worded or not (`economy::Reason`), so decision views skip formatting.
pub(crate) fn check_reason<R: crate::economy::Reason>(
    state: &GameState,
    player: PlayerId,
    unit: UnitId,
    gold: i32,
    stockpiles: Option<&[crate::stockpile::StockpileView]>,
) -> Result<Breakdown, R> {
    let Some(u) = state.units.get(&unit) else {
        return Err(R::word(|| "no such unit".into()));
    };
    let name = || {
        state
            .setup
            .rule_experiments
            .unit_name(state.player(player).faction, u.kind)
    };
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
    if crate::limited_wars::in_occupied_territory(state, player, u.pos) {
        return Err(R::word(|| {
            "Siege cannot be equipped in an occupied city".into()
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
    if crate::stockpile::siege_shortage::<crate::economy::Blocked>(state, player, None).is_some() {
        return Err(R::word(|| {
            let text = crate::stockpile::siege_shortage::<String>(state, player, stockpiles)
                .unwrap_or_default();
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
            state
                .setup
                .rule_experiments
                .unit_name(state.player(player).faction, u.kind)
        ));
    }
    if crate::limited_wars::in_occupied_territory(state, player, u.pos) {
        return Err("Siege cannot be removed in an occupied city".into());
    }
    if state.map.get(u.pos).and_then(|t| t.owner) != Some(player) {
        return Err("Siege is removed only in your own territory".into());
    }
    Ok(())
}
