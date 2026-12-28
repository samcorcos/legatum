//! The unit orders beyond moving: shooting, healing, pillaging, exploring, routes with stops, a
//! captured city's raze toggle and veteran promotions. Mirrors `app/src/rangedTargets.ts`
//! (`rangedEnemyAt`, `shootsOnTap` in normal mode), `app/src/commands.ts` (`healBlocker`,
//! `turnsToHeal`, `healForecast`, `waypointRoute`), `app/src/mobile/trays/unitOrbs.ts`
//! (`shortBlocker`, `pillageGain`), `app/src/automation.ts::isExploring`, `app/src/path.ts::joinRoute`,
//! `app/src/razeOrders.ts`, `app/src/orders.ts` (`setPromoteOrder`, `pendingPromoteOrder`) and
//! `app/src/promotionChoices.ts` (`promotionNote`, `cleanUnitName`, `unitNameFits`), `setRenameOrder` and the unit
//! card's `canRename`.

use crate::doomed::{can_shoot, shot_clear};
use crate::path::{PathStep, TurnStart, ViewCost, path_turns};
use crate::plan::pending_unit_order;
use crate::rel::at_war;
use crate::route::{RouteOptions, preview_route_with};
use legatum_core::view::{AircraftView, CityView, PlayerView, UnitView};
use legatum_core::{Automation, CityId, Hex, Order, UnitId, VeteranPerk};
use serde::Serialize;

/// TS `emptyCampAt`: a barbarian camp in sight with no unit on it (a shot destroys it).
pub fn empty_camp_at(view: &PlayerView, h: Hex) -> bool {
    view.barbarian_camps.iter().any(|c| c.visible && c.pos == h)
        && !view.units.iter().any(|u| u.pos == h)
}

/// TS `rangedEnemyAt`: a target a ranged attack can hit now: a military unit or city at War, or
/// an empty barbarian camp in sight.
pub fn ranged_enemy_at(view: &PlayerView, h: Hex) -> bool {
    view.cities
        .iter()
        .any(|c| c.pos == h && at_war(view, c.owner))
        || view
            .units
            .iter()
            .any(|u| u.pos == h && u.military && at_war(view, u.owner))
        || empty_camp_at(view, h)
}

/// TS `shootsOnTap` (normal mode): a tap on `h` shoots instead of charging. The unit is one of
/// the viewer's that fights only at range (an Archer, not a Keshig), and a target at War there
/// is in sight, in range, with a clear line. Otherwise the tap stays a move, as it does on an empty
/// barbarian camp: walking in earns its Gold, and only the Ranged Attack order shoots it.
pub fn shoots_on_tap(view: &PlayerView, unit: &UnitView, h: Hex) -> bool {
    !legatum_core::data::attacks_in_melee(unit.kind)
        && !empty_camp_at(view, h)
        && shot_at(view, unit, h)
}

/// TS `hasRangedShot`'s test for one tile: the viewer's unit with a ranged strength, an Archer or a Keshig, can
/// fire at `h`: a target at War is there, in sight, in range, with a clear line. A Keshig fires only when told
/// to (its Ranged Attack), since a tap on an enemy charges it.
pub fn shot_at(view: &PlayerView, unit: &UnitView, h: Hex) -> bool {
    if unit.owner != view.me || unit.ranged <= 0 {
        return false;
    }
    let d = unit.pos.distance(h);
    if d < 1 || d > unit.range || !view.tile(h).is_some_and(|t| t.visible) {
        return false;
    }
    ranged_enemy_at(view, h) && shot_clear(view, unit, h)
}

/// The unit may shoot this turn at all (TS `canShoot`): moves left, not holding a city down,
/// not embarked, not in closed foreign land.
pub fn may_shoot(view: &PlayerView, unit: &UnitView) -> bool {
    can_shoot(view, unit)
}

/// TS `healBlocker`: why the unit cannot take the Heal order now, or None when it can.
pub fn heal_blocker(unit: &UnitView) -> Option<&'static str> {
    if unit.hp >= 100 {
        return Some("Already at full health: nothing to heal.");
    }
    if unit.resting_heal.as_ref().is_some_and(|h| h.total <= 0) {
        return Some("Closed foreign territory: nothing heals here. Leave it first.");
    }
    None
}

/// TS `turnsToHeal`: turns a resting unit needs to reach full health here (None: it heals nothing).
pub fn turns_to_heal(unit: &UnitView) -> Option<i32> {
    let rate = unit.resting_heal.as_ref().map_or(0, |h| h.total);
    if unit.hp >= 100 || rate <= 0 {
        return None;
    }
    Some((100 - unit.hp + rate - 1) / rate)
}

/// TS `healForecast`: what Heal does where the unit stands, in one sentence.
pub fn heal_forecast(unit: &UnitView) -> Option<String> {
    let turns = turns_to_heal(unit)?;
    let heal = unit.resting_heal.as_ref()?;
    let parts: Vec<&(String, i32)> = heal.parts.iter().filter(|(_, n)| *n != 0).collect();
    let home = parts.len() == 1 && parts[0].0 == "Home territory";
    let sources = parts
        .iter()
        .map(|(label, n)| format!("{label} {}{n}", if *n > 0 { "+" } else { "" }))
        .collect::<Vec<_>>()
        .join(", ");
    let place = if home {
        "in your territory".to_string()
    } else if sources.is_empty() {
        "here".to_string()
    } else {
        format!("here ({sources})")
    };
    Some(format!(
        "Heals {} health a turn {place}: full in {turns} {}.",
        heal.total,
        if turns == 1 { "turn" } else { "turns" }
    ))
}

/// TS `pillageGain`: what pillaging pays, in the fewest words (`+30 Gold`, `+8 Food`, `+20 health`).
pub fn pillage_gain(unit: &UnitView) -> Option<String> {
    let p = unit.pillage.as_ref()?;
    if p.gold != 0 {
        return Some(format!("+{} Gold", p.gold));
    }
    if let Some(food) = &p.food {
        return Some(format!("+{} Food", food.food));
    }
    let heal = if p.heal != 0 {
        p.heal.min((100 - unit.hp).max(0))
    } else {
        0
    };
    (heal > 0).then(|| format!("+{heal} health"))
}

/// TS `shortBlocker`: a refusal cut to the few words that fit under a button.
pub fn short_blocker(why: &str) -> String {
    if let Some(rest) = why.strip_prefix("Needs ") {
        let end = rest.find(['(', '.']).unwrap_or(rest.len());
        let what = rest[..end].trim_end();
        if !what.is_empty() {
            return format!("Needs {what}");
        }
    }
    if let Some(rest) = why.strip_prefix("No ")
        && let Some(word) = rest.split_whitespace().next()
        && rest[word.len()..].starts_with(" to spare")
    {
        return format!("No spare {word}");
    }
    // The core's upgrade refusals: "Upgrading to Pikeman: needs Iron: ...".
    if let Some(k) = why.find(": needs ") {
        let rest = &why[k + ": needs ".len()..];
        let end = rest.find([':', '.', '(', ',']).unwrap_or(rest.len());
        let what = rest[..end].trim_end();
        if !what.is_empty() && what.split_whitespace().count() <= 3 {
            return format!("Needs {what}");
        }
    }
    let lower = why.to_lowercase();
    if lower.contains("territory") {
        return "Not in your territory".into();
    }
    if lower.contains("own cities") {
        return "Not in a city".into();
    }
    "Not now".into()
}

/// A core refusal as a sentence: capital first, a full stop last.
pub fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let mut out: String = match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => return String::new(),
    };
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

/// The core's refusal of an upgrade or Siege as the unit page says it, under that order's own name: "Needs Mathematics.",
/// "Units upgrade only in your territory."
pub fn plain_reason(why: &str) -> String {
    let mut text = why.trim();
    if let Some(rest) = text
        .strip_prefix("Upgrading to ")
        .or_else(|| text.strip_prefix("upgrading to "))
    {
        // "Upgrading to Pikeman: needs Iron: ..." or "Upgrading to Pikeman needs Mathematics".
        if let Some((_, reason)) = rest.split_once(": ") {
            text = reason;
        } else if let Some(at) = rest.find(" needs ") {
            text = &rest[at + 1..];
        }
    } else if let Some(reason) = text.strip_prefix("Siege: ") {
        text = reason;
    }
    let text = sentence(text);
    match text.as_str() {
        "Units upgrade only in own territory." => {
            return "Units upgrade only in your territory.".into();
        }
        "Siege is equipped only in your own territory." => {
            return "Siege can be added only in your territory.".into();
        }
        _ => {}
    }
    // All in use: how many, and which builds hold some, are on the supply's own table.
    if let Some((none, rest)) = text.split_once(": all ")
        && none.ends_with(" to spare")
        && let Some(at) = rest.find("Bring another ")
    {
        let fix = rest[at..].split(" for +").next().unwrap_or_default();
        return format!("{none}. {}", sentence(fix));
    }
    match text.split_once(": you have none yet. ") {
        Some((needs, fix)) => format!("{needs}, and you have none. {}", sentence(fix)),
        None => text,
    }
}

/// A Found city blocker in the 2 to 4 words that fit under its orb; the full sentence is the tray's status line
/// (`founding::found_blocker_text`).
pub fn found_short(blocker: &crate::founding::FoundBlocker) -> &'static str {
    use crate::founding::FoundBlocker;
    use legatum_core::settlement::SiteBlocker;
    match blocker {
        FoundBlocker::NotAFounder => "Can't found",
        FoundBlocker::NeedsPromotion => "Needs promotion",
        FoundBlocker::NeedsFullHealth { .. } => "Needs full health",
        FoundBlocker::Site { blocker } => match blocker {
            SiteBlocker::TooClose { .. } | SiteBlocker::CityTooClose => "Too close",
            SiteBlocker::Unexplored => "Not explored",
            SiteBlocker::Water(_) => "On water",
            SiteBlocker::Impassable(_) => "No city here",
            SiteBlocker::Wonder(_) => "On a wonder",
            SiteBlocker::Foreign(_) => "Foreign land",
            SiteBlocker::FailedBefore => "Not now",
        },
    }
}

/// TS `isExploring`: this turn's order wins over the unit's saved automation.
pub fn is_exploring(unit: &UnitView, orders: &[Order]) -> bool {
    match pending_unit_order(orders, unit.id) {
        Some(Order::SetAutomation { automation, .. }) => *automation == Some(Automation::Explore),
        Some(_) => false,
        None => unit.automation == Some(Automation::Explore),
    }
}

/// TS `automatedUnits`: the viewer's exploring units, by id.
pub fn exploring_units(view: &PlayerView, orders: &[Order]) -> Vec<UnitId> {
    let mut out: Vec<UnitId> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && is_exploring(u, orders))
        .map(|u| u.id)
        .collect();
    out.sort();
    out
}

/// TS `waypointRoute`: the route a stop is added to. The unit's queued exact route, or a queued move to a tile next to
/// `unit` (a one-tile move is queued as `MoveUnit`) as a route of that one tile, so adding a stop keeps the move the
/// player gave.
pub fn waypoint_route(orders: &[Order], unit: &UnitView) -> Option<Vec<Hex>> {
    orders.iter().find_map(|o| match o {
        Order::MoveUnitPath { unit: u, path, .. } if *u == unit.id => Some(path.clone()),
        Order::MoveUnit { unit: u, to } if *u == unit.id && unit.pos.distance(*to) == 1 => {
            Some(vec![*to])
        }
        _ => None,
    })
}

/// A route of stops ending on `end` ends in an attack, so no stop is added to it (TS `addWaypointSelected`): an enemy
/// there, counting a War declared this turn, which is only queued while the view still says Peace (TS `enemyAt` on
/// `withQueuedWars`). A teammate's, an ally's or a team at Peace's tile is no attack.
pub fn route_ends_in_attack(view: &PlayerView, orders: &[Order], end: Hex) -> bool {
    match crate::diplomacy::with_queued_wars(view, orders) {
        Some(v) => crate::intent::enemy_at(&v, end),
        None => crate::intent::enemy_at(view, end),
    }
}

/// TS `queuedAttack`: where the unit's queued move attacks (a War declared this turn counts), if it does. A stop is
/// refused on it, whether it is a route or a move to a tile further off (a move onto a team at Peace is queued as a
/// plain `MoveUnit` once War on them is declared), so Shift+right-click never replaces the attack.
pub fn queued_attack(view: &PlayerView, orders: &[Order], unit: UnitId) -> Option<Hex> {
    match crate::plan::pending_unit_order(orders, unit)? {
        Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => {
            route_ends_in_attack(view, orders, *to).then_some(*to)
        }
        _ => None,
    }
}

/// TS `joinRoute`: `route` then `leg`, cut back wherever it comes back to a tile it already
/// passed (or to `from`), so the joined route never loops.
pub fn join_route(from: Hex, route: &[Hex], leg: &[Hex]) -> Vec<Hex> {
    let mut out: Vec<Hex> = Vec::new();
    for &h in route.iter().chain(leg) {
        if h == from {
            out.clear();
            continue;
        }
        match out.iter().position(|&x| x == h) {
            Some(k) => out.truncate(k + 1),
            None => out.push(h),
        }
    }
    out
}

/// The next leg of a route with stops, without its start tile: from the end of `base` (the route so far) to `to`,
/// planned round units like any route (TS `commands.ts::addWaypointSelected`: `previewPath(view, end, to, others,
/// unit, { clears })`). With no route so far it is the first stop, planned as a move is (TS `moveSelected(to, true)`:
/// round known enemy reach too). `orders` are this turn's; the unit's own is left out, as the leg replaces it.
pub fn route_leg(
    view: &PlayerView,
    orders: &[Order],
    unit: &UnitView,
    base: &[Hex],
    to: Hex,
) -> Option<Vec<Hex>> {
    let others = crate::marks::others(orders, unit.id);
    let options = match base.last() {
        Some(&end) => RouteOptions::leg(end),
        None => RouteOptions::player(),
    };
    preview_route_with(view, &others, unit.id, to, &options)
        .path
        .filter(|p| !p.is_empty())
}

/// The turns along an exact route the unit follows as given, with no friends crossed (TS `planTurns` without
/// `crossable`): for a route of stops the planner refuses to preview (it ends on an ally or a closed city), which
/// `MapCards.tsx` still draws.
pub fn route_steps(view: &PlayerView, unit: &UnitView, path: &[Hex]) -> Vec<PathStep> {
    let cost = ViewCost::new(view, unit);
    let terrain = |h: Hex, prev: Option<Hex>| cost.route_cost(h, prev, path.last().copied());
    let start = TurnStart::new(view, unit.owner);
    let first_moves = unit.max_moves + start.bonus(unit.pos);
    path_turns(
        path,
        &terrain,
        (unit.max_moves, first_moves, unit.pos),
        &start,
        None,
    )
}

/// Where a captured city's raze toggle stands once this turn's orders apply (TS `RazeStep`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RazeStep {
    /// Not razing and nothing queued.
    Off,
    /// Raze ordered this turn.
    Starting,
    /// Razing.
    On,
    /// Stop ordered this turn.
    Stopping,
}

/// TS `queuedRaze`: this turn's raze order for `city`: whether it turns razing on.
pub fn queued_raze(orders: &[Order], city: CityId) -> Option<bool> {
    orders.iter().find_map(|o| match o {
        Order::Raze { city: c, razing } if *c == city => Some(*razing),
        _ => None,
    })
}

/// TS `razeStep`.
pub fn raze_step(city: &CityView, orders: &[Order]) -> RazeStep {
    let queued = queued_raze(orders, city.id);
    match (city.razing, queued) {
        (true, Some(false)) => RazeStep::Stopping,
        (true, _) => RazeStep::On,
        (false, Some(true)) => RazeStep::Starting,
        (false, _) => RazeStep::Off,
    }
}

/// TS `razeOffered`: Raze is for a city you captured, never an original capital (rules 160).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RazeOffer {
    Yes,
    Capital,
    No,
}

/// TS `razeOffered`.
pub fn raze_offered(city: &CityView) -> RazeOffer {
    match city.detail.as_ref() {
        Some(d) if d.captured => {
            if city.original_capital {
                RazeOffer::Capital
            } else {
                RazeOffer::Yes
            }
        }
        _ => RazeOffer::No,
    }
}

/// TS `withoutRaze`: take back this turn's raze order for `city`.
pub fn without_raze(orders: &mut Vec<Order>, city: CityId) {
    orders.retain(|o| !matches!(o, Order::Raze { city: c, .. } if *c == city));
}

/// TS `withRaze`: turn razing on or off at the turn's end, replacing an earlier raze order for
/// the city. Asking for what the city already does takes the order back instead (Undo).
pub fn set_raze(orders: &mut Vec<Order>, city: &CityView, razing: bool) {
    without_raze(orders, city.id);
    if razing != city.razing {
        orders.push(Order::Raze {
            city: city.id,
            razing,
        });
    }
}

/// TS `pendingPromoteOrder`: the perk queued for `unit` this turn.
pub fn pending_promotion(orders: &[Order], unit: UnitId) -> Option<VeteranPerk> {
    orders.iter().find_map(|o| match o {
        Order::PromoteUnit { unit: u, perk } if *u == unit => Some(*perk),
        _ => None,
    })
}

/// TS `setPromoteOrder`: set or replace the unit's free promotion (its turn's action is kept).
pub fn set_promotion(orders: &mut Vec<Order>, unit: UnitId, perk: VeteranPerk) {
    orders.retain(|o| !matches!(o, Order::PromoteUnit { unit: u, .. } if *u == unit));
    orders.push(Order::PromoteUnit { unit, perk });
}

/// TS `promotionNote` for a land unit, one line at 320 px: it costs nothing and the unit still acts; the last tier
/// names an unnamed unit, and the others are kept when it upgrades. A unit held in a captured city can't
/// move or shoot, so its line doesn't say it still acts.
pub fn promotion_note(unit: &UnitView) -> String {
    let still = unit.occupation_lock.is_none().then_some("acts");
    perk_note(&unit.promotions, unit.name.is_some(), still)
}

/// TS `promotionNote` for a based aircraft: it still flies.
pub fn air_promotion_note(plane: &AircraftView) -> String {
    perk_note(&plane.promotions, plane.name.is_some(), Some("flies"))
}

fn perk_note(held: &[VeteranPerk], named: bool, still: Option<&str>) -> String {
    let free = still.map_or("Free".to_string(), |does| format!("Free: it still {does}"));
    let tier = held.len() + 1;
    if !named && tier == legatum_core::rules::promotion::MAX_VETERAN_TIERS as usize {
        format!("{free}, and earns a name.")
    } else {
        format!("{free}. Kept when it upgrades.")
    }
}

/// TS `pendingRenameOrder`: the name this turn's rename gives the unit or aircraft.
pub fn pending_rename(orders: &[Order], unit: UnitId) -> Option<&str> {
    orders.iter().find_map(|o| match o {
        Order::RenameUnit { unit: u, name } if *u == unit => Some(name.as_str()),
        _ => None,
    })
}

/// TS `setRenameOrder`: set or replace the unit's rename (a free action: its turn's order is kept).
pub fn set_rename(orders: &mut Vec<Order>, unit: UnitId, name: String) {
    clear_rename(orders, unit);
    orders.push(Order::RenameUnit { unit, name });
}

/// Take back this turn's rename of the unit.
pub fn clear_rename(orders: &mut Vec<Order>, unit: UnitId) {
    orders.retain(|o| !matches!(o, Order::RenameUnit { unit: u, .. } if *u == unit));
}

/// Take back this turn's promotion of the unit.
pub fn clear_promotion(orders: &mut Vec<Order>, unit: UnitId) {
    orders.retain(|o| !matches!(o, Order::PromoteUnit { unit: u, .. } if *u == unit));
}

/// TS `canRename` (unit card) and the air page's: a veteran of yours at level 3, a land or sea soldier or an
/// aircraft, may take a name of your choosing while the game goes on.
pub fn may_rename(
    view: &PlayerView,
    owner: legatum_core::PlayerId,
    level: u8,
    military: bool,
) -> bool {
    owner == view.me
        && !view.finished
        && military
        && level >= legatum_core::rules::promotion::MAX_VETERAN_TIERS
}

/// TS `cleanUnitName` and `unitNameFits` over the core's own check (`sanitize_unit_name`): the name as the order
/// sends it, or why it can't be used, in a sentence.
pub fn clean_unit_name(raw: &str) -> Result<String, String> {
    use legatum_core::rules::promotion::{MAX_UNIT_NAME_CHARS, sanitize_unit_name};
    sanitize_unit_name(raw).map_err(|_| {
        if raw.trim().is_empty() {
            "Type a name first.".to_string()
        } else if raw
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .count()
            > MAX_UNIT_NAME_CHARS
        {
            format!("A name has at most {MAX_UNIT_NAME_CHARS} letters.")
        } else {
            "That name has a character that can't be used.".to_string()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::state::Map;
    use legatum_core::view::PillagePreview;
    use legatum_core::{
        Breakdown, Faction, GameSetup, ImprovementKind, PlayerId, Terrain, UnitKind,
    };

    /// A Spearman of the viewer's, as its view shows it.
    fn spearman() -> (PlayerView, UnitView) {
        let setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
        let id = spawn_unit(
            &mut state,
            PlayerId(0),
            UnitKind::Spearman,
            Hex::from_offset(4, 4),
        );
        let view = legatum_core::view::player_view(&state, PlayerId(0));
        let unit = view.units.iter().find(|u| u.id == id).unwrap().clone();
        (view, unit)
    }

    #[test]
    fn short_blockers_match_the_web() {
        // app/src/mobile/trays/unitOrbs.test.ts `shortBlocker`.
        assert_eq!(short_blocker("Needs Gunpowder"), "Needs Gunpowder");
        assert_eq!(short_blocker("Needs 80 Gold (20 on hand)"), "Needs 80 Gold");
        assert_eq!(
            short_blocker("No Iron to spare after your queued orders."),
            "No spare Iron"
        );
        assert_eq!(
            short_blocker("Units upgrade only in your territory"),
            "Not in your territory"
        );
        assert_eq!(
            short_blocker("Units upgrade only in your own cities."),
            "Not in a city"
        );
        assert_eq!(short_blocker("Something else entirely."), "Not now");
        // The core's upgrade refusal names what is missing.
        assert_eq!(
            short_blocker(
                "Upgrading to Phalangite: needs Iron: Iron Working reveals Iron on the map."
            ),
            "Needs Iron"
        );
    }

    #[test]
    fn a_refusal_is_said_under_its_orders_own_name() {
        for (core, said) in [
            (
                "Upgrading to Phalangite needs Mathematics.",
                "Needs Mathematics.",
            ),
            (
                "units upgrade only in own territory",
                "Units upgrade only in your territory.",
            ),
            (
                "Siege is equipped only in your own territory",
                "Siege can be added only in your territory.",
            ),
            (
                "Upgrading to Phalangite: needs 1 Iron: you have none yet. Bring an Iron deposit inside your borders.",
                "Needs 1 Iron, and you have none. Bring an Iron deposit inside your borders.",
            ),
            (
                "Upgrading to Phalangite: needs Iron: Iron Working reveals Iron on the map",
                "Needs Iron: Iron Working reveals Iron on the map.",
            ),
            (
                "Upgrade costs 60 Gold, you have 10.",
                "Upgrade costs 60 Gold, you have 10.",
            ),
        ] {
            assert_eq!(plain_reason(core), said);
        }
    }

    #[test]
    fn pillage_gain_matches_the_web() {
        // app/src/mobile/trays/unitOrbs.test.ts `pillageGain`.
        let (_, mut u) = spearman();
        let preview = |heal, gold, food| PillagePreview {
            improvement: ImprovementKind::Farm,
            heal,
            gold,
            food,
        };
        u.pillage = Some(preview(0, 30, None));
        assert_eq!(pillage_gain(&u).as_deref(), Some("+30 Gold"));
        u.pillage = Some(preview(
            0,
            0,
            Some(legatum_core::events::FoodReward {
                city: Some(CityId(1)),
                food: 8,
            }),
        ));
        assert_eq!(pillage_gain(&u).as_deref(), Some("+8 Food"));
        u.hp = 70;
        u.pillage = Some(preview(50, 0, None));
        assert_eq!(pillage_gain(&u).as_deref(), Some("+30 health"));
        u.hp = 100;
        assert_eq!(pillage_gain(&u), None);
        u.pillage = None;
        assert_eq!(pillage_gain(&u), None);
    }

    #[test]
    fn heal_says_when_it_is_full_and_where_it_heals() {
        let (_, mut u) = spearman();
        u.hp = 100;
        assert_eq!(
            heal_blocker(&u),
            Some("Already at full health: nothing to heal.")
        );
        u.hp = 55;
        u.resting_heal = Some(
            Breakdown {
                total: 0,
                parts: vec![("Closed foreign territory".into(), 0)],
            }
            .into(),
        );
        assert!(
            heal_blocker(&u)
                .unwrap()
                .starts_with("Closed foreign territory")
        );
        assert_eq!(turns_to_heal(&u), None);
        u.resting_heal = Some(
            Breakdown {
                total: 15,
                parts: vec![("Home territory".into(), 15)],
            }
            .into(),
        );
        assert_eq!(heal_blocker(&u), None);
        assert_eq!(turns_to_heal(&u), Some(3));
        assert_eq!(
            heal_forecast(&u).as_deref(),
            Some("Heals 15 health a turn in your territory: full in 3 turns.")
        );
        u.resting_heal = Some(
            Breakdown {
                total: 25,
                parts: vec![("Neutral land".into(), 10), ("Castrum".into(), 15)],
            }
            .into(),
        );
        assert_eq!(
            heal_forecast(&u).as_deref(),
            Some("Heals 25 health a turn here (Neutral land +10, Castrum +15): full in 2 turns.")
        );
    }

    #[test]
    fn joined_routes_never_loop() {
        // app/src/path.ts `joinRoute`.
        let h = |q, r| Hex::new(q, r);
        let from = h(0, 0);
        assert_eq!(
            join_route(from, &[h(1, 0), h(2, 0)], &[h(3, 0), h(4, 0)]),
            [h(1, 0), h(2, 0), h(3, 0), h(4, 0)]
        );
        // Back over its own track: cut at the tile it returns to.
        assert_eq!(
            join_route(from, &[h(1, 0), h(2, 0), h(3, 0)], &[h(2, 0), h(2, 1)]),
            [h(1, 0), h(2, 0), h(2, 1)]
        );
        // Back through the start: the route starts again from there.
        assert_eq!(join_route(from, &[h(1, 0)], &[from, h(-1, 0)]), [h(-1, 0)]);
    }

    #[test]
    fn exploring_follows_this_turns_order_first() {
        let (_, mut u) = spearman();
        assert!(!is_exploring(&u, &[]));
        u.automation = Some(Automation::Explore);
        assert!(is_exploring(&u, &[]));
        let stop = Order::SetAutomation {
            unit: u.id,
            automation: None,
            path: Vec::new(),
            stop_reason: None,
        };
        assert!(!is_exploring(&u, &[stop]));
        assert!(!is_exploring(&u, &[Order::SkipUnit { unit: u.id }]));
    }

    #[test]
    fn promotions_replace_the_units_earlier_choice_only() {
        let (_, mut u) = spearman();
        let mut orders = vec![Order::SkipUnit { unit: u.id }];
        set_promotion(&mut orders, u.id, VeteranPerk::Bulwark);
        set_promotion(&mut orders, u.id, VeteranPerk::Shock);
        assert_eq!(pending_promotion(&orders, u.id), Some(VeteranPerk::Shock));
        assert_eq!(orders.len(), 2, "its turn's action is kept");
        assert_eq!(
            promotion_note(&u),
            "Free: it still acts. Kept when it upgrades."
        );
        u.occupation_lock = Some(legatum_core::PlayerId(1));
        assert_eq!(promotion_note(&u), "Free. Kept when it upgrades.");
        clear_promotion(&mut orders, u.id);
        assert_eq!(orders, vec![Order::SkipUnit { unit: u.id }]);
    }

    #[test]
    fn a_rename_replaces_the_last_and_keeps_the_units_order() {
        let (view, mut u) = spearman();
        let mut orders = vec![Order::SkipUnit { unit: u.id }];
        set_rename(&mut orders, u.id, "Old Guard".into());
        set_rename(&mut orders, u.id, "The Iron Wall".into());
        assert_eq!(pending_rename(&orders, u.id), Some("The Iron Wall"));
        assert_eq!(orders.len(), 2);
        clear_rename(&mut orders, u.id);
        assert_eq!(pending_rename(&orders, u.id), None);
        assert_eq!(orders.len(), 1);
        // TS `canRename`: a soldier of yours at level 3.
        assert!(!may_rename(&view, u.owner, u.level, u.military));
        u.level = 3;
        assert!(may_rename(&view, u.owner, u.level, u.military));
        assert!(!may_rename(&view, u.owner, u.level, false));
        assert!(!may_rename(
            &view,
            legatum_core::PlayerId(1),
            u.level,
            u.military
        ));
    }

    /// TS `cleanUnitName` and `unitNameFits`, with the core's refusal of hidden characters.
    #[test]
    fn a_typed_name_is_cleaned_or_refused_in_a_sentence() {
        assert_eq!(
            clean_unit_name("  The   Iron  Wall ").unwrap(),
            "The Iron Wall"
        );
        assert_eq!(clean_unit_name("   ").unwrap_err(), "Type a name first.");
        assert_eq!(
            clean_unit_name(&"é".repeat(33)).unwrap_err(),
            "A name has at most 32 letters."
        );
        assert_eq!(clean_unit_name(&"é".repeat(32)).unwrap(), "é".repeat(32));
        assert_eq!(
            clean_unit_name("Ace\u{200B}").unwrap_err(),
            "That name has a character that can't be used."
        );
    }
}
