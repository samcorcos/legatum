//! Player campaigns (#1431): the player hands a group of land military units the objective
//! "take this city". Membership is a free action (`Order::SetCampaign`): it never uses a unit's
//! one order a turn, so a client can plan the members' moves and attacks in the same turn. The
//! orders themselves are ordinary orders; the core only keeps the record, ends a campaign when
//! its city falls, is lost or is at peace, says when one stalls, and grants the Prepared assault
//! bonus to an army that gathered before it struck.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::events::{CampaignEnd, Event};
use crate::hex::Hex;
use crate::state::{City, GameState};
use crate::types::{
    Breakdown, CityId, Faction, PlayerId, ProductionItem, TechId, UnitClass, UnitId, UnitKind,
};
use crate::{data, experiments::FactionRuleSet};

/// A member counts as in place within this many tiles of the target city.
pub const GATHER_RADIUS: i32 = 3;
/// Turns without damage to the city, with a member near it, before the campaign asks the player.
pub const STALL_TURNS: u8 = 2;
/// Prepared assault: a gathered army's attacks gain this share of the unit's base strength
/// (or ranged strength when shooting), for its first `PREPARED_TURNS` turns of attacking.
pub const PREPARED_PERCENT: i32 = 25;
pub const PREPARED_TURNS: u8 = 2;
/// The breakdown line of the Prepared assault bonus (states the percentage).
pub const PREPARED_LABEL: &str = "Prepared assault (+25%)";
/// Refusal when `Order::SetCampaignMaintain` is submitted in a game without opt-in mobilization.
pub const MOBILIZATION_DISABLED_REASON: &str = "Campaign mobilization is not enabled in this game";

/// One campaign: the player's record of a target city and the units sent against it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Campaign {
    /// The turn it started.
    pub started: u32,
    /// Its members and the members that died in it (a member no longer alive counts as lost); a
    /// unit that leaves or switches campaigns is removed.
    pub joined: BTreeSet<UnitId>,
    /// Every member stood within `GATHER_RADIUS` of the city at the end of a turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gathered: bool,
    /// Turns, since gathering, in which a member attacked.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub assault_turns: u8,
    /// Consecutive turns with a member near the city and no damage to it (its HP, Walls or, once
    /// those are gone, its garrison).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stalled_turns: u8,
    /// City HP plus Walls HP at the end of the last turn.
    #[serde(default)]
    pub defence: i32,
    /// Automatic replacement feeding (`Order::SetCampaignMaintain`, #3333).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub maintain: bool,
    /// Snapshot of living land military units when `maintain` was enabled (raised when the player
    /// explicitly adds more units while `maintain` is on).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub target_composition: BTreeMap<UnitKind, u8>,
    /// Optional explicit supplier cities; empty means any eligible friendly city near the front
    /// unless `explicit_suppliers` is true (all listed suppliers were lost).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub reinforcing_cities: BTreeSet<CityId>,
    /// True when the player explicitly restricted replacement supply to specific cities (even if
    /// all listed cities were later lost); false means automatic near-front supplier selection.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub explicit_suppliers: bool,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

impl Campaign {
    /// Turns of the Prepared assault bonus still to come.
    pub fn prepared_left(&self) -> u8 {
        if self.gathered {
            PREPARED_TURNS.saturating_sub(self.assault_turns)
        } else {
            0
        }
    }
}

/// Units that can join a campaign: land military units other than Scouts.
pub fn can_join(kind: UnitKind) -> bool {
    let stats = data::unit_stats(kind);
    stats.military && kind != UnitKind::Scout && !data::is_aircraft(kind)
}

/// Validate one `SetCampaign` order. `declared`: teams the order list declares War on.
pub fn check(
    state: &GameState,
    player: PlayerId,
    unit: UnitId,
    city: Option<CityId>,
    declared: &BTreeSet<crate::types::TeamId>,
) -> Result<(), String> {
    let u = state
        .units
        .get(&unit)
        .filter(|u| u.owner == player)
        .ok_or_else(|| "no such unit".to_string())?;
    let Some(city) = city else {
        return Ok(());
    };
    if !can_join(u.kind) {
        return Err("only land military units can join a campaign".into());
    }
    // Only a city on land the player has explored counts, and the refusals name nothing, so an
    // order cannot probe the fog.
    let target = state
        .cities
        .get(&city)
        .filter(|c| {
            state
                .map
                .index(c.pos)
                .is_some_and(|i| state.player(player).explored.get(i))
        })
        .ok_or_else(|| "no such city".to_string())?;
    let team = state.team_of(target.owner);
    if !(state.at_war(player, target.owner) || declared.contains(&team)) {
        return Err("a campaign needs a city you are at War with".into());
    }
    Ok(())
}

/// Apply the valid `SetCampaign` orders: join or leave.
pub fn apply(state: &mut GameState, player: PlayerId, unit: UnitId, city: Option<CityId>) {
    let turn = state.turn;
    let Some(u) = state.units.get_mut(&unit) else {
        return;
    };
    let kind = u.kind;
    let was_in_target = u.campaign == city;
    // A unit's Prepared assault belongs to its campaign: joining another (or leaving) drops it.
    let left = u.campaign.filter(|old| Some(*old) != city);
    if !was_in_target {
        u.prepared = false;
    }
    u.campaign = city;
    // A unit that leaves is no longer on its old campaign's roster, so its later attacks and
    // death count only where it fights now.
    if let Some(old) = left
        && let Some(record) = state.player_mut(player).campaigns.get_mut(&old)
    {
        record.joined.remove(&unit);
    }
    if let Some(city) = city {
        let record = state
            .player_mut(player)
            .campaigns
            .entry(city)
            .or_insert_with(|| Campaign {
                started: turn,
                joined: BTreeSet::new(),
                gathered: false,
                assault_turns: 0,
                stalled_turns: 0,
                defence: i32::MAX,
                maintain: false,
                target_composition: BTreeMap::new(),
                reinforcing_cities: BTreeSet::new(),
                explicit_suppliers: false,
            });
        record.joined.insert(unit);
        // Explicitly reinforcing a maintained campaign raises its target composition.
        if !was_in_target && record.maintain {
            let count = record.target_composition.entry(kind).or_insert(0);
            *count = count.saturating_add(1);
        }
    }
}

/// Why `player` cannot currently enable `maintain` on the campaign targeting `city`, or `None`
/// when legal. Never names any city so refusals cannot probe the fog.
pub fn maintain_blocker(state: &GameState, player: PlayerId, city: CityId) -> Option<String> {
    if !state.setup.rule_experiments.mobilization {
        return Some(MOBILIZATION_DISABLED_REASON.into());
    }
    if !state
        .player(player)
        .techs
        .contains(&TechId::MassMobilisation)
    {
        return Some("Requires Mass Mobilisation".into());
    }
    if !state.player(player).campaigns.contains_key(&city) {
        return Some("no active campaign against that city".into());
    }
    if !state
        .units
        .values()
        .any(|u| u.owner == player && u.campaign == Some(city))
    {
        return Some("campaign has no living members".into());
    }
    None
}

/// Validate one `Order::SetCampaignMaintain` order.
pub fn check_maintain(
    state: &GameState,
    player: PlayerId,
    city: CityId,
    maintain: bool,
    suppliers: &[CityId],
) -> Result<(), String> {
    if !state.setup.rule_experiments.mobilization {
        return Err(MOBILIZATION_DISABLED_REASON.into());
    }
    if maintain {
        if let Some(reason) = maintain_blocker(state, player, city) {
            return Err(reason);
        }
    } else if !state.player(player).campaigns.contains_key(&city) {
        return Err("no active campaign against that city".into());
    }
    for &sup in suppliers {
        if !state.cities.get(&sup).is_some_and(|c| c.owner == player) {
            return Err("supplier must be one of your cities".into());
        }
    }
    Ok(())
}

/// Clear `campaign_reinforcement` tags on all cities of `player` reinforcing `target`, stopping
/// those automatic builds and banking their accumulated Production as usual.
pub fn clear_reinforcements(state: &mut GameState, player: PlayerId, target: CityId) {
    let cids: Vec<CityId> = state
        .cities_of(player)
        .filter(|c| c.campaign_reinforcement == Some(target))
        .map(|c| c.id)
        .collect();
    for cid in cids {
        let c = state.cities.get_mut(&cid).expect("city exists");
        c.campaign_reinforcement = None;
        c.switch_production(None);
    }
}

/// Cancel tagged replacement builds (banking their Production) for any campaign that now has no
/// living members or whose target city is gone / no longer at War. Called right after membership
/// orders and again immediately before city production so a finishing replacement can never
/// resurrect a called-off or wiped-out campaign.
pub(crate) fn cancel_empty_campaign_reinforcements(state: &mut GameState) {
    let mut to_clear: Vec<(PlayerId, CityId)> = Vec::new();
    for p in state.players.iter().filter(|p| !p.campaigns.is_empty()) {
        for &target in p.campaigns.keys() {
            let has_member = state
                .units
                .values()
                .any(|u| u.owner == p.id && u.campaign == Some(target));
            let hostile_target = state
                .cities
                .get(&target)
                .is_some_and(|t| state.at_war(p.id, t.owner));
            if !has_member || !hostile_target {
                to_clear.push((p.id, target));
            }
        }
    }
    for (player, target) in to_clear {
        clear_reinforcements(state, player, target);
    }
}

/// Apply one validated `Order::SetCampaignMaintain` order.
pub fn apply_maintain(
    state: &mut GameState,
    player: PlayerId,
    city: CityId,
    maintain: bool,
    suppliers: &[CityId],
) {
    if !state.setup.rule_experiments.mobilization {
        return;
    }
    if maintain {
        let mut snapshot: BTreeMap<UnitKind, u8> = BTreeMap::new();
        for u in state
            .units
            .values()
            .filter(|u| u.owner == player && u.campaign == Some(city))
        {
            let count = snapshot.entry(u.kind).or_insert(0);
            *count = count.saturating_add(1);
        }
        let Some(record) = state.player_mut(player).campaigns.get_mut(&city) else {
            return;
        };
        if !record.maintain {
            record.target_composition = snapshot;
        }
        record.maintain = true;
        let allowed: BTreeSet<CityId> = suppliers.iter().copied().collect();
        record.explicit_suppliers = !allowed.is_empty();
        record.reinforcing_cities = allowed.clone();
        if !allowed.is_empty() {
            let drop_cids: Vec<CityId> = state
                .cities_of(player)
                .filter(|c| c.campaign_reinforcement == Some(city) && !allowed.contains(&c.id))
                .map(|c| c.id)
                .collect();
            for cid in drop_cids {
                let c = state.cities.get_mut(&cid).expect("city exists");
                c.campaign_reinforcement = None;
                c.switch_production(None);
            }
        }
    } else {
        if let Some(record) = state.player_mut(player).campaigns.get_mut(&city) {
            record.maintain = false;
            record.target_composition.clear();
            record.reinforcing_cities.clear();
            record.explicit_suppliers = false;
        }
        clear_reinforcements(state, player, city);
    }
}

/// Newest form along `kind`'s linear upgrade chain that `player` has unlocked (tech and faction
/// rules satisfied). Never downgrades below `kind`.
pub fn latest_form_for(state: &GameState, player: PlayerId, kind: UnitKind) -> UnitKind {
    let off = state.setup.rule_experiments.faction_rules_off;
    let p = state.player(player);
    let faction = p.faction;
    let era = state.era_of(player);
    let mut best = kind;
    let mut cur = kind;
    while let Some(next) = data::unit_stats(cur).upgrades_to {
        let item = ProductionItem::Unit { unit: next };
        let ok_faction = data::available_to_player_rules(off, faction, era, item);
        let ok_tech = data::item_requires_for_rules(state.setup.rule_experiments, item)
            .is_none_or(|t| p.techs.contains(&t));
        if ok_faction && ok_tech {
            best = next;
        }
        cur = next;
    }
    best
}

/// Newest form along `floor_kind`'s upgrade chain (never below `floor_kind`) that `city` can
/// legally start building right now (`economy::production_blocker` + `resources::start_blocker`).
fn best_buildable_form(state: &GameState, city: &City, floor_kind: UnitKind) -> Option<UnitKind> {
    let mut chain = vec![floor_kind];
    let mut cur = floor_kind;
    while let Some(next) = data::unit_stats(cur).upgrades_to {
        chain.push(next);
        cur = next;
    }
    for candidate in chain.into_iter().rev() {
        let item = ProductionItem::Unit { unit: candidate };
        if crate::economy::production_blocker(state, city, item, true).is_none()
            && crate::resources::start_blocker(state, city, item).is_none()
        {
            return Some(candidate);
        }
    }
    None
}

/// Per-tier deficit entry: `(class, effective_kind, floor_kind, missing_count)`.
/// Living campaign members and active tagged replacement builds are matched against the highest
/// snapshot tier they cover first (descending tier order per class), leaving the exact uncovered
/// snapshot slots so a lost lower-tier unit (e.g. a Rifleman in a mixed Infantry+Rifleman army)
/// keeps its own floor while a lost higher-tier unit is never downgraded below its own tier.
fn class_deficits(
    state: &GameState,
    player: PlayerId,
    target_city: CityId,
) -> Vec<(UnitClass, UnitKind, UnitKind, u8)> {
    if !state.setup.rule_experiments.mobilization {
        return Vec::new();
    }
    let Some(record) = state
        .player(player)
        .campaigns
        .get(&target_city)
        .filter(|r| r.maintain)
    else {
        return Vec::new();
    };
    let mut wanted_by_class: BTreeMap<UnitClass, Vec<(UnitKind, u8)>> = BTreeMap::new();
    for (&kind, &wanted) in &record.target_composition {
        if wanted == 0 {
            continue;
        }
        let Some(class) = data::unit_class(kind) else {
            continue;
        };
        wanted_by_class
            .entry(class)
            .or_default()
            .push((kind, wanted));
    }
    let mut existing_by_class: BTreeMap<UnitClass, Vec<UnitKind>> = BTreeMap::new();
    for u in state
        .units
        .values()
        .filter(|u| u.owner == player && u.campaign == Some(target_city))
    {
        if let Some(class) = data::unit_class(u.kind) {
            existing_by_class.entry(class).or_default().push(u.kind);
        }
    }
    for city in state.cities_of(player) {
        if city.campaign_reinforcement == Some(target_city)
            && let Some(ProductionItem::Unit { unit }) = city.producing
            && let Some(class) = data::unit_class(unit)
        {
            existing_by_class.entry(class).or_default().push(unit);
        }
    }
    let mut out = Vec::new();
    for (class, mut slots) in wanted_by_class {
        // Sort snapshot slots by descending era tier (highest tier matched first).
        slots.sort_by_key(|&(kind, _)| (std::cmp::Reverse(data::unit_era_tier(kind)), kind));
        let mut have = existing_by_class.remove(&class).unwrap_or_default();
        have.sort_by_key(|&kind| (std::cmp::Reverse(data::unit_era_tier(kind)), kind));
        for kind in have {
            let have_tier = data::unit_era_tier(kind);
            if let Some((_, remaining)) = slots
                .iter_mut()
                .find(|(slot_kind, rem)| *rem > 0 && data::unit_era_tier(*slot_kind) <= have_tier)
            {
                *remaining -= 1;
            }
        }
        for (floor_kind, missing) in slots {
            if missing > 0 {
                let effective = latest_form_for(state, player, floor_kind);
                out.push((class, effective, floor_kind, missing));
            }
        }
    }
    out
}

/// Missing replacements for a maintained campaign targeting `target_city`: target composition
/// minus living campaign members of each upgrade line and units currently being built as
/// replacements for this campaign, expressed in each line's newest unlocked unit kind.
pub fn deficit(state: &GameState, player: PlayerId, target_city: CityId) -> BTreeMap<UnitKind, u8> {
    let mut out: BTreeMap<UnitKind, u8> = BTreeMap::new();
    for (_, effective, _, missing) in class_deficits(state, player, target_city) {
        let entry = out.entry(effective).or_insert(0);
        *entry = entry.saturating_add(missing);
    }
    out
}

fn class_priority(class: UnitClass) -> u8 {
    match class {
        UnitClass::Melee => 0,
        UnitClass::Mounted => 1,
        UnitClass::Ranged => 2,
        UnitClass::Air => 3,
    }
}

/// Automatically enroll a newly completed campaign-replacement unit into its campaign and emit
/// `Event::CampaignReinforcement` if the campaign is still active with at least one other living
/// member.
pub(crate) fn enroll_reinforcement(
    state: &mut GameState,
    from_city: CityId,
    unit: UnitId,
    kind: UnitKind,
    events: &mut Vec<Event>,
) {
    if !state.setup.rule_experiments.mobilization {
        return;
    }
    let Some((owner, Some(target))) = state
        .cities
        .get(&from_city)
        .map(|c| (c.owner, c.campaign_reinforcement))
    else {
        return;
    };
    if !can_join(kind) {
        return;
    }
    let has_other_member = state
        .units
        .values()
        .any(|u| u.owner == owner && u.campaign == Some(target) && u.id != unit);
    let still_active = has_other_member
        && state.player(owner).campaigns.contains_key(&target)
        && state
            .cities
            .get(&target)
            .is_some_and(|t| state.at_war(owner, t.owner));
    if !still_active {
        return;
    }
    if let Some(u) = state.units.get_mut(&unit) {
        u.campaign = Some(target);
        u.prepared = false;
    }
    if let Some(record) = state.player_mut(owner).campaigns.get_mut(&target) {
        record.joined.insert(unit);
    }
    events.push(Event::CampaignReinforcement {
        player: owner,
        target,
        unit,
        kind,
        from_city,
    });
}

/// Queue automatic replacements in eligible friendly cities for every active maintained campaign
/// with a non-empty deficit, and prune stale `campaign_reinforcement` tags. `skip_cities` holds
/// cities that received an accepted manual `SetProduction` or `SetProductionQueue` order this
/// turn so an explicit idle/cancel choice is respected for the turn.
pub(crate) fn queue_replacements(state: &mut GameState, skip_cities: &BTreeSet<CityId>) {
    let enabled = state.setup.rule_experiments.mobilization;
    // First clear any stale or orphaned reinforcement tags.
    let stale: Vec<(CityId, bool)> = state
        .cities
        .values()
        .filter_map(|c| {
            let target = c.campaign_reinforcement?;
            let live = enabled
                && state
                    .player(c.owner)
                    .campaigns
                    .get(&target)
                    .is_some_and(|r| r.maintain);
            if !live {
                Some((c.id, true))
            } else if c.producing.is_none() {
                Some((c.id, false))
            } else {
                None
            }
        })
        .collect();
    for (cid, stop_build) in stale {
        let c = state.cities.get_mut(&cid).expect("city exists");
        c.campaign_reinforcement = None;
        if stop_build {
            c.switch_production(None);
        }
    }
    if !enabled {
        return;
    }

    let players: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| p.alive && p.campaigns.values().any(|c| c.maintain))
        .map(|p| p.id)
        .collect();
    for player in players {
        let targets: Vec<CityId> = state
            .player(player)
            .campaigns
            .iter()
            .filter(|(_, c)| c.maintain)
            .map(|(&city, _)| city)
            .collect();
        for target_city in targets {
            let Some(target_pos) = state.cities.get(&target_city).map(|c| c.pos) else {
                continue;
            };
            // Prune suppliers no longer owned by `player`; `explicit_suppliers` keeps explicit
            // mode active even when all listed suppliers have been lost (pausing supply instead
            // of silently expanding to other cities).
            let owned_suppliers: BTreeSet<CityId> = state.player(player).campaigns[&target_city]
                .reinforcing_cities
                .iter()
                .copied()
                .filter(|cid| state.cities.get(cid).is_some_and(|c| c.owner == player))
                .collect();
            let explicit_suppliers = {
                let rec = state
                    .player_mut(player)
                    .campaigns
                    .get_mut(&target_city)
                    .expect("campaign exists");
                rec.reinforcing_cities = owned_suppliers.clone();
                rec.explicit_suppliers
            };

            // Upgrade in-progress campaign replacements smoothly when a newer form unlocks
            // (preserving accumulated Production via `City::switch_production`).
            let active_builds: Vec<(CityId, UnitKind)> = state
                .cities_of(player)
                .filter_map(|c| {
                    if c.campaign_reinforcement != Some(target_city)
                        || c.resistance > 0
                        || crate::rules::occupation::city_freeze(state, c).is_some()
                    {
                        return None;
                    }
                    match c.producing {
                        Some(ProductionItem::Unit { unit }) => Some((c.id, unit)),
                        _ => None,
                    }
                })
                .collect();
            for (cid, old) in active_builds {
                if let Some(newer) = best_buildable_form(state, &state.cities[&cid], old)
                    && data::is_newer_form(old, newer)
                {
                    state
                        .cities
                        .get_mut(&cid)
                        .expect("city exists")
                        .switch_production(Some(ProductionItem::Unit { unit: newer }));
                }
            }

            if explicit_suppliers && owned_suppliers.is_empty() {
                continue;
            }
            let mut deficits = class_deficits(state, player, target_city);
            if deficits.is_empty() {
                continue;
            }
            let has_melee_living = state.units.values().any(|u| {
                u.owner == player
                    && u.campaign == Some(target_city)
                    && data::attacks_in_melee(u.kind)
            });
            let has_melee_building = state.cities_of(player).any(|c| {
                c.campaign_reinforcement == Some(target_city)
                    && matches!(c.producing, Some(ProductionItem::Unit { unit }) if data::attacks_in_melee(unit))
            });
            let mut needs_melee = !(has_melee_living || has_melee_building);

            let mut eligible: Vec<(i32, std::cmp::Reverse<i32>, CityId)> = state
                .cities_of(player)
                .filter(|c| {
                    c.resistance == 0
                        && !c.razing
                        && !skip_cities.contains(&c.id)
                        && crate::rules::occupation::city_freeze(state, c).is_none()
                        && c.producing.is_none()
                        && c.production_queue.is_empty()
                        && c.wonder_lost.is_none()
                        && (!explicit_suppliers || owned_suppliers.contains(&c.id))
                })
                .map(|c| {
                    let prod = crate::economy::city_yields(state, c).total.production;
                    (c.pos.distance(target_pos), std::cmp::Reverse(prod), c.id)
                })
                .collect();
            eligible.sort();

            for (_, _, cid) in eligible {
                let mut class_totals: BTreeMap<UnitClass, u8> = BTreeMap::new();
                for &(class, _, _, missing) in &deficits {
                    let entry = class_totals.entry(class).or_insert(0);
                    *entry = entry.saturating_add(missing);
                }
                deficits.sort_by_key(|(class, effective, floor, _)| {
                    let total = class_totals.get(class).copied().unwrap_or(0);
                    (
                        !(needs_melee && matches!(class, UnitClass::Melee | UnitClass::Mounted)),
                        std::cmp::Reverse(total),
                        class_priority(*class),
                        std::cmp::Reverse(data::unit_era_tier(*floor)),
                        *effective,
                    )
                });
                let picked =
                    deficits
                        .iter()
                        .enumerate()
                        .find_map(|(idx, &(_, _, floor, missing))| {
                            (missing > 0)
                                .then(|| {
                                    best_buildable_form(state, &state.cities[&cid], floor)
                                        .map(|kind| (idx, kind))
                                })
                                .flatten()
                        });
                if let Some((idx, build_kind)) = picked {
                    let item = ProductionItem::Unit { unit: build_kind };
                    let c = state.cities.get_mut(&cid).expect("eligible city");
                    c.switch_production(Some(item));
                    c.campaign_reinforcement = Some(target_city);
                    deficits[idx].3 -= 1;
                    if data::attacks_in_melee(build_kind) {
                        needs_melee = false;
                    }
                    if deficits.iter().all(|(_, _, _, m)| *m == 0) {
                        break;
                    }
                }
            }
        }
    }
}

fn defence(state: &GameState, city: CityId) -> i32 {
    state.cities.get(&city).map_or(0, |c| c.hp + c.walls_hp())
}

/// End of turn: end campaigns whose city fell, was lost or is at peace (or whose army is gone),
/// count stalls and the Prepared assault, and mark each member's bonus for the next turn.
pub fn end_of_turn(state: &mut GameState, events: &mut Vec<Event>) {
    end_of_turn_with_manual(state, &BTreeSet::new(), events);
}

/// [`end_of_turn`], excluding `skip_cities` (cities given an accepted manual `SetProduction` or
/// `SetProductionQueue` order this turn) from automatic replacement queuing on this turn.
pub(crate) fn end_of_turn_with_manual(
    state: &mut GameState,
    skip_cities: &BTreeSet<CityId>,
    events: &mut Vec<Event>,
) {
    let attackers: BTreeSet<UnitId> = events
        .iter()
        .filter_map(|e| match e {
            Event::Battle { attacker, .. } => attacker.unit(),
            _ => None,
        })
        .collect();
    // Units that hurt something on a tile this turn: the city itself, or, once its HP and Walls
    // are gone, the garrison that holds it (the city's defence total no longer moves then).
    let hits: Vec<(UnitId, Hex)> = events
        .iter()
        .filter_map(|e| match e {
            Event::Battle {
                attacker,
                at,
                damage_to_defender,
                ..
            } if *damage_to_defender > 0 => attacker.unit().map(|u| (u, *at)),
            _ => None,
        })
        .collect();
    let players: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| !p.campaigns.is_empty())
        .map(|p| p.id)
        .collect();
    for player in players {
        let cities: Vec<CityId> = state.player(player).campaigns.keys().copied().collect();
        for city in cities {
            let members: Vec<UnitId> = state
                .units
                .values()
                .filter(|u| u.owner == player && u.campaign == Some(city))
                .map(|u| u.id)
                .collect();
            let record = state.player(player).campaigns[&city].clone();
            let lost = record
                .joined
                .iter()
                .filter(|id| !state.units.contains_key(id))
                .count() as u32;
            let target = state
                .cities
                .get(&city)
                .map(|c| (c.owner, c.pos, c.name.clone()));
            let end = match target {
                None => Some(CampaignEnd::Lost),
                Some((owner, _, _)) if owner == player || state.allied(owner, player) => {
                    Some(CampaignEnd::Taken)
                }
                Some((owner, _, _)) if !state.at_war(player, owner) => Some(CampaignEnd::Peace),
                Some(_) if members.is_empty() && lost > 0 => Some(CampaignEnd::Defeated),
                Some(_) if members.is_empty() => Some(CampaignEnd::CalledOff),
                Some(_) => None,
            };
            if let Some(reason) = end {
                for id in &members {
                    let u = state.units.get_mut(id).expect("member");
                    u.campaign = None;
                    u.prepared = false;
                }
                state.player_mut(player).campaigns.remove(&city);
                clear_reinforcements(state, player, city);
                if reason != CampaignEnd::CalledOff {
                    events.push(Event::CampaignEnded {
                        owner: player,
                        city,
                        city_name: target.map(|t| t.2).unwrap_or_default(),
                        reason,
                        turns: state.turn.saturating_sub(record.started) + 1,
                        lost,
                        army: members.clone(),
                    });
                }
                continue;
            }
            let (_, pos, name) = target.expect("open campaign has a city");
            let near = |r: i32| {
                members
                    .iter()
                    .all(|id| state.units[id].pos.distance(pos) <= r)
            };
            let gathered = near(GATHER_RADIUS);
            let any_close = members
                .iter()
                .any(|id| state.units[id].pos.distance(pos) <= 2);
            // A member that attacked and died this turn still counts as fighting.
            let attacked = record.joined.iter().any(|id| {
                attackers.contains(id)
                    && state.units.get(id).is_none_or(|u| u.campaign == Some(city))
            });
            let now = defence(state, city);
            let hurt_here = hits
                .iter()
                .any(|(u, at)| *at == pos && record.joined.contains(u));
            let record = state
                .player_mut(player)
                .campaigns
                .get_mut(&city)
                .expect("record");
            if record.gathered && attacked {
                record.assault_turns = record.assault_turns.saturating_add(1);
            }
            if !record.gathered && gathered {
                record.gathered = true;
            }
            record.stalled_turns = if any_close && now >= record.defence && !hurt_here {
                record.stalled_turns + 1
            } else {
                0
            };
            record.defence = now;
            let stalled = record.stalled_turns >= STALL_TURNS;
            if stalled {
                record.stalled_turns = 0;
            }
            let prepared = record.prepared_left() > 0;
            for id in &members {
                state.units.get_mut(id).expect("member").prepared = prepared;
            }
            if stalled {
                events.push(Event::CampaignStalled {
                    owner: player,
                    city,
                    city_name: name,
                });
            }
        }
    }
    queue_replacements(state, skip_cities);
}

/// Strength a prepared campaign member gains on an attack (`PREPARED_PERCENT` of its base
/// strength, or ranged strength when `ranged`, rounded down); 0 when not prepared.
pub fn prepared_bonus(
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    ranged: bool,
    prepared: bool,
) -> i32 {
    if !prepared {
        return 0;
    }
    let stats = data::unit_stats_made_by_rules(off, faction, made_by, kind);
    let base = if ranged { stats.ranged } else { stats.strength };
    base * PREPARED_PERCENT / 100
}

/// Add the Prepared assault bonus to an attack's strength breakdown (nothing when not prepared).
pub fn add_prepared_bonus(
    b: &mut Breakdown,
    off: FactionRuleSet,
    faction: Faction,
    made_by: Faction,
    kind: UnitKind,
    ranged: bool,
    prepared: bool,
) {
    let bonus = prepared_bonus(off, faction, made_by, kind, ranged, prepared);
    if bonus > 0 {
        b.add(PREPARED_LABEL, bonus);
    }
}

/// The owner's campaigns as the planning view shows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignView {
    pub city: CityId,
    pub started: u32,
    /// Members that joined and are no longer alive.
    pub lost: u32,
    pub gathered: bool,
    /// Turns of Prepared assault still to come.
    pub prepared_left: u8,
    /// Whether automatic replacement feeding is enabled (`Order::SetCampaignMaintain`, #3333).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub maintain: bool,
    /// Whether the player can currently enable Maintain on this campaign.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_maintain: bool,
    /// Why Maintain cannot be enabled now; `None` when `can_maintain` is true or already active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maintain_blocker: Option<String>,
    /// Target force composition snapshotted when Maintain is enabled.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub target_composition: Vec<(UnitKind, u8)>,
    /// Units still missing from `target_composition` (after living members and active replacement
    /// builds).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_units: Vec<(UnitKind, u8)>,
    /// Explicit owned supplier cities configured for replacements (empty = automatic near-front
    /// unless `explicit_suppliers` / `suppliers_paused` is true).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reinforcing_cities: Vec<CityId>,
    /// True when the player explicitly restricted replacement supply to named cities (as opposed
    /// to automatic near-front selection).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub explicit_suppliers: bool,
    /// True when explicit suppliers were configured and none of them remain owned by the player
    /// (captured, sold, or razed): replacement queuing is paused rather than silently expanding
    /// to other cities.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suppliers_paused: bool,
}

pub fn views(state: &GameState, player: PlayerId) -> Vec<CampaignView> {
    let p = state.player(player);
    let enabled = state.setup.rule_experiments.mobilization;
    p.campaigns
        .iter()
        .map(|(city, c)| {
            let lost = c
                .joined
                .iter()
                .filter(|id| !state.units.contains_key(id))
                .count() as u32;
            if !enabled {
                return CampaignView {
                    city: *city,
                    started: c.started,
                    lost,
                    gathered: c.gathered,
                    prepared_left: c.prepared_left(),
                    maintain: false,
                    can_maintain: false,
                    maintain_blocker: None,
                    target_composition: Vec::new(),
                    missing_units: Vec::new(),
                    reinforcing_cities: Vec::new(),
                    explicit_suppliers: false,
                    suppliers_paused: false,
                };
            }
            let blocker = maintain_blocker(state, player, *city);
            let can_maintain = blocker.is_none();
            let maintain_blocker = if c.maintain { None } else { blocker };
            let owned_suppliers: Vec<CityId> = c
                .reinforcing_cities
                .iter()
                .copied()
                .filter(|cid| {
                    state
                        .cities
                        .get(cid)
                        .is_some_and(|city| city.owner == player)
                })
                .collect();
            let suppliers_paused = c.maintain && c.explicit_suppliers && owned_suppliers.is_empty();
            CampaignView {
                city: *city,
                started: c.started,
                lost,
                gathered: c.gathered,
                prepared_left: c.prepared_left(),
                maintain: c.maintain,
                can_maintain,
                maintain_blocker,
                target_composition: c.target_composition.iter().map(|(&k, &n)| (k, n)).collect(),
                missing_units: deficit(state, player, *city).into_iter().collect(),
                reinforcing_cities: owned_suppliers,
                explicit_suppliers: c.explicit_suppliers,
                suppliers_paused,
            }
        })
        .collect()
}
