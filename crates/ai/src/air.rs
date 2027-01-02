//! The AI's air arm (era overhaul phase A2): when to base aircraft and where to strike.
//!
//! Aircraft are a hangar mechanic (`legatum_core::rules::air`): a Bomber strikes the best target
//! within eight hexes of its city every turn (no retaliation, so it always shoots when it can), and
//! the AI bases a Bomber where a war is within reach, plus a Fighter to cover its Bombers once it
//! has some. A Fighter either strikes (five hexes, units and cities) or stays ready to escort or intercept (one
//! order per aircraft): it guards while a rival at war that has reached the Flight era has a city
//! near enough for its Bombers to strike around this one, unless a strike is worth more than the
//! guard. Targets are scored by value: damage dealt in Production-equivalent HP (cost-weighted),
//! with a bonus for a kill and for chipping a city whose capture is in play; the forecast supplies
//! the numbers, so a Bomber prefers soft or dear targets over a wall of armour.

#[cfg(test)]
use legatum_core::forecast_attack_mode;
use legatum_core::{
    AttackMode, Order, PlayerView, TechId, UnitKind, VeteranPerk, data, forecast_attack_mode_quiet,
};
use std::collections::{BTreeMap, BTreeSet};

mod coverage;
pub(crate) mod front;

/// One ordered strike: the aircraft, its base, its target, its health when it flew.
type Strike = (
    legatum_core::UnitId,
    legatum_core::CityId,
    legatum_core::Hex,
    i32,
);

/// What this empire remembers of its own air strikes (issue 2205). An air strike takes no
/// return fire, so an aircraft that struck and came back damaged, or did not come back, met
/// a Fighter on guard near its target.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct AirMemory {
    /// The strikes ordered on `turn`: aircraft, its base, its target, its health then.
    strikes: Option<(u32, Vec<Strike>)>,
    /// Targets where a strike was intercepted, with the turn it was learned.
    covered: Vec<(legatum_core::Hex, u32)>,
    /// The turn the last strikes were checked on, so replanning a turn learns nothing twice.
    checked: u32,
}

/// Interceptions older than this are forgotten.
const AIR_MEMORY_TURNS: u32 = 40;

impl AirMemory {
    /// Learn from last turn's strikes what was intercepted.
    pub(crate) fn observe(&mut self, view: &PlayerView) {
        if self.checked == view.turn {
            return;
        }
        self.checked = view.turn;
        self.covered
            .retain(|(_, t)| t + AIR_MEMORY_TURNS >= view.turn);
        let Some((turn, strikes)) = &self.strikes else {
            return;
        };
        if turn + 1 != view.turn {
            return;
        }
        for (plane, base, target, hp) in strikes {
            // An aircraft lost with its city was not shot down.
            if !view
                .cities
                .iter()
                .any(|c| c.id == *base && c.owner == view.me)
            {
                continue;
            }
            let now = view.aircraft.iter().find(|a| a.id == *plane);
            if now.is_none_or(|a| a.hp < *hp) {
                self.covered.push((*target, view.turn));
            }
        }
    }

    /// Remember this turn's final strike orders, except those a known Air Defence stops: their
    /// damage says nothing about a Fighter on guard.
    pub(crate) fn record(&mut self, view: &PlayerView, orders: &[Order]) {
        // An Air Defence meets one strike a turn, the lowest aircraft id's.
        let mut met: BTreeMap<legatum_core::Hex, legatum_core::UnitId> = BTreeMap::new();
        for order in orders {
            if let Order::AirStrike { plane, target } = order
                // Not the forecast: `view` is still at Peace with a War declared this turn.
                && view
                    .aircraft
                    .iter()
                    .any(|a| a.id == *plane && a.kind != UnitKind::StealthBomber)
                && view
                    .cities
                    .iter()
                    .any(|c| c.pos == *target && c.has_air_defence)
            {
                let first = met.entry(*target).or_insert(*plane);
                *first = (*first).min(*plane);
            }
        }
        let strikes = orders
            .iter()
            .filter_map(|o| match o {
                Order::AirStrike { plane, target } if met.get(target) != Some(plane) => {
                    let a = view.aircraft.iter().find(|a| a.id == *plane)?;
                    Some((a.id, a.city, *target, a.hp))
                }
                _ => None,
            })
            .collect();
        self.strikes = Some((view.turn, strikes));
    }

    /// Where a strike was intercepted in the last `turns` turns.
    pub(crate) fn covered(&self, now: u32, turns: u32) -> Vec<legatum_core::Hex> {
        self.covered
            .iter()
            .filter(|(_, t)| t + turns >= now)
            .map(|(h, _)| *h)
            .collect()
    }
}

/// The air genes of issue 2205, each off by default.
#[derive(Clone, Default)]
pub(crate) struct FrontPolicy {
    /// `bomber_avoid_cover`: targets where a strike was intercepted lately. Only escorted
    /// Bombers fly into remembered cover.
    pub avoid: Vec<legatum_core::Hex>,
    /// `air_front_era`: 1 counts a rival in Air Power's era, 2 (default) one in Flight's era,
    /// as basing aircraft unseen.
    pub by_era: u8,
    /// `air_front_rebase`: Fighters stand in the bases nearest the known air threat.
    pub rebase: bool,
    /// `air_front_hold`: Fighters stay on guard while that threat exists (1), or strike only
    /// enemy units beside our own cities (2).
    pub hold: u8,
    /// `air_guard_upgrade`: a Biplane becomes a Fighter at once while that threat exists.
    pub upgrade: bool,
    /// `air_offense_v2` bit 1 (#2237): split Biplane upgrades into Bombers once minimum Fighters exist.
    pub bomber_split: bool,
}

/// What a Fighter on guard is worth while an enemy Bomber could strike near its city, in the same
/// units as a strike's value (damage times the target's cost, per hundred).
const GUARD_VALUE: i32 = 120;

/// Whether an enemy Bomber could strike a tile an interceptor based at `city` covers: a rival at
/// war (not barbarians) in the Flight era or later with a city within its strike range plus this
/// city's interception radius. Rival hangars are hidden, so the era stands in for "has Bombers".
fn bombers_likely(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
    fighter: UnitKind,
) -> bool {
    // `PlayerView::era_of` is zero-based; `data::era_index` is one-based.
    let flight = data::era_index(TechId::Flight) - 1;
    let air_power = data::era_index(TechId::AirPower) - 1;
    let jet_engines = data::era_index(TechId::JetEngines) - 1;
    view.cities.iter().any(|c| {
        let era = view.era_of(c.owner);
        // Before Air Power a rival's only aircraft is the short-ranged Biplane.
        let unlimited = era >= legatum_core::eras::LAST_ERA
            && data::has_unlimited_air_range(UnitKind::StealthBomber);
        let bomber_range = if era >= legatum_core::eras::LAST_ERA {
            data::unit_stats(UnitKind::StealthBomber).range
        } else if era >= jet_engines {
            data::JET_BOMBER_RANGE
        } else if era >= air_power {
            data::BOMBER_RANGE
        } else {
            data::BIPLANE_STRIKE_RANGE
        };
        c.owner != view.me
            && !c.owner.is_barbarian()
            && view.at_war(view.me, c.owner)
            && era >= flight
            && (unlimited
                || c.pos.distance(city.pos) <= bomber_range + data::fighter_guard_radius(fighter))
    })
}

/// Below this health an aircraft skips any strike that is not a sure kill and heals instead:
/// its strike does less (strength falls with health) and an interception could destroy it.
pub(crate) const REST_BELOW_HP: i32 = 50;

/// Whether a unit at `pos` stands within two tiles of one of our cities.
fn besieges(view: &PlayerView, pos: legatum_core::Hex) -> bool {
    view.cities
        .iter()
        .any(|c| c.owner == view.me && c.pos.distance(pos) <= 2)
}

/// Whether `pos` lies within a Fighter's guard radius of a target where a strike of ours was
/// intercepted (`bomber_avoid_cover`).
pub(crate) fn covered(avoid: &[legatum_core::Hex], pos: legatum_core::Hex) -> bool {
    avoid
        .iter()
        .any(|x| x.distance(pos) <= data::fighter_guard_radius(UnitKind::Fighter))
}

/// A strike that kills one population of a fallen, empty enemy city (rules 141): below a typical
/// strike on a unit, so planes hit armies first.
const BOMBARD_VALUE: i32 = 40;

/// The population strikes can still kill in the fallen enemy city at `pos` (never its last) when
/// this strike carries past its garrison (rules 147): the forecast says the strike alone outlasts
/// it, or `outlasts` (the strikes already planned kill it first, or leave damage to spare together
/// with this strike).
fn spill_population(
    view: &PlayerView,
    f: &legatum_core::forecast::BattleForecast,
    pos: legatum_core::Hex,
    outlasts: bool,
) -> Option<i32> {
    if let Some(s) = &f.spill {
        return Some(s.population - 1);
    }
    if !outlasts || f.garrison.as_ref().is_none_or(|g| g.shielded) {
        return None;
    }
    view.cities
        .iter()
        .find(|c| c.pos == pos && c.hp <= 0 && c.walls_hp <= 0 && view.at_war(view.me, c.owner))
        .map(|c| c.population - 1)
}

/// One of our melee units can walk into the city at `pos` this turn (a bombarding strike would
/// only shrink the city it takes).
fn captor_near(view: &PlayerView, pos: legatum_core::Hex) -> bool {
    view.units.iter().any(|m| {
        m.owner == view.me
            && m.military
            && m.kind != UnitKind::Scout
            && crate::composition::charges(m.kind)
            && m.pos.distance(pos) <= m.max_moves.max(1)
    })
}

/// The best strike found for one aircraft.
struct Pick {
    value: i32,
    target: legatum_core::Hex,
    damage: i32,
    /// It kills population past the garrison (rules 147).
    spills: bool,
    /// The target's Air Defence stops it.
    stopped: bool,
}

/// Whether `plane` is a Bomber fit to strike a city at `pos` once an earlier strike has drawn its
/// Air Defence. A Stealth Bomber passes the defence anyway, so it needs nobody to draw it.
fn follows(
    view: &PlayerView,
    plane: &legatum_core::view::AircraftView,
    pos: legatum_core::Hex,
) -> bool {
    matches!(plane.kind, UnitKind::Bomber | UnitKind::JetBomber)
        && plane.hp >= REST_BELOW_HP
        && view.cities.iter().any(|c| {
            c.id == plane.city && c.pos.distance(pos) <= data::unit_stats(plane.kind).range
        })
}

/// The air promotion an aircraft takes from `choices`: a Fighter climbs the duel line (Dogfighter,
/// Ground Crew so it is back on guard sooner, Ace); a Bomber climbs the strike line (Dive Bomber,
/// Precision Bombing, Pathfinder).
pub fn choose_air_perk(kind: UnitKind, choices: [VeteranPerk; 2]) -> VeteranPerk {
    use VeteranPerk::*;
    let fighter = data::is_fighter(kind);
    match choices {
        [Dogfighter, DiveBomber] => {
            if fighter {
                Dogfighter
            } else {
                DiveBomber
            }
        }
        [PrecisionBombing, GroundCrew] => {
            if fighter {
                GroundCrew
            } else {
                PrecisionBombing
            }
        }
        [Ace, Pathfinder] => {
            if fighter {
                Ace
            } else {
                Pathfinder
            }
        }
        [a, _] => a,
    }
}

/// A `PromoteUnit` for every own aircraft with an air promotion ready (`choose_air_perk`).
pub fn promotion_orders(view: &PlayerView) -> Vec<Order> {
    view.aircraft
        .iter()
        .filter(|a| a.owner == view.me)
        .filter_map(|a| {
            let choices = a.promotion_choices?;
            Some(Order::PromoteUnit {
                unit: a.id,
                perk: choose_air_perk(a.kind, choices),
            })
        })
        .collect()
}

/// Bomber and Fighter orders for this turn: one strike per Bomber at its best target in range,
/// and per Fighter a strike or none (on guard).
#[cfg(test)]
pub fn air_orders(view: &PlayerView, fighters_strike: bool) -> Vec<Order> {
    air_orders_with_commitments(view, fighters_strike, true, &[])
}

/// Plan air fire against HP still standing after the submitted ground volley and earlier planes.
#[cfg(test)]
pub fn air_orders_with_commitments(
    view: &PlayerView,
    fighters_strike: bool,
    marginal_strikes: bool,
    ground_orders: &[Order],
) -> Vec<Order> {
    air_orders_with_policy(
        view,
        fighters_strike,
        marginal_strikes,
        ground_orders,
        0,
        false,
    )
}

#[cfg(test)]
pub(crate) fn air_orders_with_policy(
    view: &PlayerView,
    fighters_strike: bool,
    marginal_strikes: bool,
    ground_orders: &[Order],
    defense: i32,
    rebase: bool,
) -> Vec<Order> {
    air_orders_with_prizes(
        view,
        fighters_strike,
        marginal_strikes,
        ground_orders,
        defense,
        rebase,
        false,
    )
}

#[cfg(test)]
pub(crate) fn air_orders_with_prizes(
    view: &PlayerView,
    fighters_strike: bool,
    marginal_strikes: bool,
    ground_orders: &[Order],
    defense: i32,
    rebase: bool,
    prize_guard: bool,
) -> Vec<Order> {
    air_orders_with_offense(
        view,
        fighters_strike,
        marginal_strikes,
        ground_orders,
        defense,
        rebase,
        prize_guard,
        false,
        FrontPolicy::default(),
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn air_orders_with_offense(
    view: &PlayerView,
    fighters_strike: bool,
    marginal_strikes: bool,
    ground_orders: &[Order],
    defense: i32,
    rebase: bool,
    prize_guard: bool,
    forward_rebase: bool,
    policy: FrontPolicy,
) -> Vec<Order> {
    air_orders_with_offense_and_floor(
        view,
        fighters_strike,
        marginal_strikes,
        ground_orders,
        defense,
        rebase,
        prize_guard,
        forward_rebase,
        policy,
        0,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn air_orders_with_offense_and_floor(
    view: &PlayerView,
    fighters_strike: bool,
    marginal_strikes: bool,
    ground_orders: &[Order],
    defense: i32,
    rebase: bool,
    prize_guard: bool,
    forward_rebase: bool,
    policy: FrontPolicy,
    gold_floor: i32,
) -> Vec<Order> {
    air_orders_with_offense_floor_and_held(
        view,
        fighters_strike,
        marginal_strikes,
        ground_orders,
        defense,
        rebase,
        prize_guard,
        forward_rebase,
        policy,
        gold_floor,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn air_orders_with_offense_floor_and_held(
    view: &PlayerView,
    fighters_strike: bool,
    marginal_strikes: bool,
    ground_orders: &[Order],
    defense: i32,
    rebase: bool,
    prize_guard: bool,
    forward_rebase: bool,
    policy: FrontPolicy,
    gold_floor: i32,
    held_planes: Option<&BTreeSet<legatum_core::UnitId>>,
) -> Vec<Order> {
    let front = (policy.rebase || policy.hold != 0 || policy.upgrade)
        .then(|| front::front(view, policy.by_era))
        .flatten();
    // Air promotions are free actions (they never use the aircraft's one order): take each one
    // as soon as it is ready, so this turn's strike or interception already has it.
    let mut orders = promotion_orders(view);
    let mut excluded_planes: BTreeSet<legatum_core::UnitId> = ground_orders
        .iter()
        .filter_map(|o| match *o {
            Order::AirStrike { plane, .. }
            | Order::Rebase { plane, .. }
            | Order::AirHeal { plane }
            | Order::AirRecon { plane, .. }
            | Order::UpgradeAircraft { plane, .. } => Some(plane),
            _ => None,
        })
        .collect();
    if let Some(held) = held_planes {
        excluded_planes.extend(held.iter().copied());
    }
    let mut committed: BTreeMap<legatum_core::Hex, i32> = BTreeMap::new();
    // Rules 147: strikes planned to carry past a fallen city's garrison, one population each.
    let mut spilled: BTreeMap<legatum_core::Hex, i32> = BTreeMap::new();
    // Cities whose Air Defence an earlier strike of ours already meets this turn, keyed by the
    // lowest aircraft ID that meets it: strikes resolve in aircraft id order, so a pre-ordered
    // strike only marks Air Defence drawn for planes with a strictly higher ID. When a pre-ordered
    // strike is initially marked as the Air Defence drawer, remember its unopposed landing damage
    // and spill in `pending_intercepted` so that if a lower-ID free plane later draws that defence
    // in the main loop, the displaced pre-ordered strike's landed damage/spill is credited once.
    let mut drawn_by: BTreeMap<legatum_core::Hex, legatum_core::UnitId> = BTreeMap::new();
    let mut pending_intercepted: BTreeMap<legatum_core::Hex, (legatum_core::UnitId, i32, bool)> =
        BTreeMap::new();
    let mut pre_air_strikes: Vec<(legatum_core::UnitId, legatum_core::Hex)> = ground_orders
        .iter()
        .filter_map(|o| match *o {
            Order::AirStrike { plane, target } => Some((plane, target)),
            _ => None,
        })
        .collect();
    pre_air_strikes.sort_by_key(|&(plane, _)| plane);
    for (plane, target) in pre_air_strikes {
        if let Some(f) = legatum_core::forecast::forecast_air_strike(view, plane, target) {
            let already_drawn = drawn_by.get(&target).is_some_and(|&drawer| drawer < plane);
            let strike_damage = f
                .bombard
                .as_ref()
                .map_or(f.expected_damage_to_defender, |b| b.population_lost);
            let strike_spills = f.spill.is_some();
            if f.air_defence.is_some() && !already_drawn {
                drawn_by
                    .entry(target)
                    .and_modify(|d| *d = (*d).min(plane))
                    .or_insert(plane);
                if marginal_strikes {
                    pending_intercepted.insert(target, (plane, strike_damage, strike_spills));
                }
            } else if marginal_strikes {
                *committed.entry(target).or_default() += strike_damage;
                if strike_spills {
                    *spilled.entry(target).or_default() += 1;
                }
            }
        }
    }
    if marginal_strikes {
        for order in ground_orders {
            if let Order::RangedAttack { unit, target } = order
                && let Some(f) =
                    forecast_attack_mode_quiet(view, *unit, *target, AttackMode::Ranged)
            {
                // On an empty fallen city commitments count population, as for the strikes above.
                *committed.entry(*target).or_default() += f
                    .bombard
                    .as_ref()
                    .map_or(f.expected_damage_to_defender, |b| b.population_lost);
            }
        }
    }
    let mut gold_left = view.economy.gold - planned_gold_spent(view, ground_orders);
    let net_gold = crate::funding::projected_net_gold(view, ground_orders, 0);
    // Materials left after the ground and city orders; each upgrade below pays its share.
    let mut stock = crate::supply::Stock::after(view, ground_orders);
    let mut own_bombers = view
        .aircraft
        .iter()
        .filter(|a| {
            a.owner == view.me
                && matches!(
                    a.kind,
                    UnitKind::Bomber | UnitKind::JetBomber | UnitKind::StealthBomber
                )
        })
        .count();
    let mut own_fighters = view
        .aircraft
        .iter()
        .filter(|a| {
            a.owner == view.me
                && matches!(
                    a.kind,
                    UnitKind::Fighter | UnitKind::JetFighter | UnitKind::StealthFighter
                )
        })
        .count();
    let rival_air_evidence = view.air_sightings.iter().any(|a| {
        !a.owner.is_barbarian()
            && !view.same_team(view.me, a.owner)
            && !view.allied(view.me, a.owner)
    }) || view.air_contacts.iter().any(|a| {
        !a.owner.is_barbarian()
            && !view.same_team(view.me, a.owner)
            && !view.allied(view.me, a.owner)
    });
    let no_gold = data::no_gold_rules(
        view.rule_experiments.faction_rules_off,
        view.faction_of(view.me),
    );
    let mut planes: Vec<_> = view
        .aircraft
        .iter()
        .filter(|a| a.owner == view.me)
        .collect();
    // Upgrades resolve in aircraft id order, so they pay for materials in that order.
    planes.sort_by_key(|a| a.id);
    let mut available = Vec::new();
    for &plane in &planes {
        if excluded_planes.contains(&plane.id) {
            continue;
        }
        // At half health another equal duel can destroy a Fighter. Without an explicit
        // rest order it could be called into that duel and miss its repairs.
        if data::is_fighter(plane.kind) && plane.hp <= REST_BELOW_HP {
            orders.push(Order::AirHeal { plane: plane.id });
            continue;
        }
        let base_city = view.cities.iter().find(|c| c.id == plane.city);
        let threatened_by_air = rival_air_evidence
            || base_city.is_some_and(|c| bombers_likely(view, c, UnitKind::Fighter));
        let to_guard = policy.upgrade && front.is_some() && plane.kind == UnitKind::Biplane;
        let split_bomber = policy.bomber_split && plane.kind == UnitKind::Biplane && {
            let min_fighters = if rival_air_evidence { 2 } else { 1 };
            own_fighters >= min_fighters && own_bombers < 4 && own_bombers <= own_fighters
        };
        let prefer_bomber = split_bomber
            || (forward_rebase
                && !to_guard
                && plane.kind == UnitKind::Biplane
                && if threatened_by_air {
                    no_gold && own_bombers < own_fighters
                } else {
                    own_bombers <= own_fighters
                });
        if let Some((order, cost, to_kind)) = hold_or_upgrade(
            view,
            plane,
            gold_left,
            if no_gold { 0 } else { gold_floor.max(0) },
            net_gold,
            &mut stock,
            prefer_bomber,
            to_guard,
        ) {
            gold_left -= cost;
            if plane.kind == UnitKind::Biplane {
                if matches!(
                    to_kind,
                    UnitKind::Bomber | UnitKind::JetBomber | UnitKind::StealthBomber
                ) {
                    own_bombers += 1;
                } else if matches!(
                    to_kind,
                    UnitKind::Fighter | UnitKind::JetFighter | UnitKind::StealthFighter
                ) {
                    own_fighters += 1;
                }
            }
            orders.push(order);
        } else {
            available.push(plane);
        }
    }
    // Plan raids before Fighter sorties when cover is remembered. Keep aircraft ID
    // order within each group. Only a raid that gets past the battery needs an escort.
    if !policy.avoid.is_empty() {
        available.sort_by_key(|a| data::is_fighter(a.kind));
    }
    let mut escorts = BTreeMap::new();
    let planes = available;
    for (i, plane) in planes.iter().copied().enumerate() {
        if escorts.contains_key(&plane.id) {
            continue;
        }
        let escort = |pos| {
            planes
                .iter()
                .find(|a| {
                    data::is_fighter(a.kind)
                        && escorts.get(&a.id).is_none_or(|&target| target == pos)
                        && coverage::covers(view, a.city, pos, a.kind)
                })
                .map(|a| a.id)
        };
        let stats = data::unit_stats(plane.kind);
        if stats.ranged <= 0 || (data::is_fighter(plane.kind) && !fighters_strike) {
            continue;
        }
        let on_guard = policy.hold != 0 && front.is_some() && front::is_guard(plane.kind);
        if on_guard && policy.hold == 1 {
            continue;
        }
        let Some(city) = view.cities.iter().find(|c| c.id == plane.city) else {
            continue;
        };
        // What a strike worth `value` is worth when the Air Defence at `pos` stops it. It does
        // nothing itself but opens the city to the Bombers after it, so it is worth its share of
        // the strikes that then land: nothing for a lone Bomber.
        let drawing = |pos: legatum_core::Hex, value: i32| {
            let after = planes[i + 1..]
                .iter()
                .filter(|p| follows(view, p, pos))
                .count() as i32;
            value * after / (after + 1)
        };
        let mut best: Option<Pick> = None;
        let mut consider = |pos: legatum_core::Hex, worth: i32, hp: i32| {
            if !data::has_unlimited_air_range(plane.kind) && pos.distance(city.pos) > stats.range {
                return;
            }
            if covered(&policy.avoid, pos)
                && (!data::is_bomber(plane.kind) || escort(pos).is_none())
            {
                return;
            }
            if let Some(f) = forecast_attack_mode_quiet(view, plane.id, pos, AttackMode::Ranged) {
                let already_drawn = drawn_by.get(&pos).is_some_and(|&drawer| drawer < plane.id);
                let duel = f.air_defence.as_ref().filter(|_| !already_drawn);
                // Never give an aircraft away to draw the defence.
                if duel.is_some_and(|d| d.loss_chance >= 100) {
                    return;
                }
                let stopped = duel.is_some();
                // A fallen enemy city with nobody in it (rules 141): the strike kills population
                // before the turn's movement, so it never hits a city our own melee can walk
                // into this turn; otherwise it is worth a little per population, down to the last
                // one, which no strike can kill. Commitments count hits, one population each.
                if let Some(b) = &f.bombard {
                    let planned = committed.get(&pos).copied().unwrap_or_default();
                    if b.camp || b.population - planned <= 1 || captor_near(view, pos) {
                        return;
                    }
                    let value = if stopped {
                        drawing(pos, BOMBARD_VALUE)
                    } else {
                        BOMBARD_VALUE
                    };
                    if best
                        .as_ref()
                        .is_none_or(|b| (value, b.target) > (b.value, pos))
                        && value > 0
                    {
                        best = Some(Pick {
                            value,
                            target: pos,
                            damage: b.population_lost,
                            spills: false,
                            stopped,
                        });
                    }
                    return;
                }
                // A badly damaged aircraft rests in its hangar to heal (an aircraft with no order
                // heals there): it considers only strikes that surely destroy their target.
                if plane.hp < REST_BELOW_HP && (f.win_chance < 100 || stopped) {
                    return;
                }
                let remaining = if marginal_strikes {
                    (hp - committed.get(&pos).copied().unwrap_or_default()).max(0)
                } else {
                    hp
                };
                let damage = f.expected_damage_to_defender.min(remaining);
                let mut value = damage * worth / 100;
                if f.win_chance > 0 && (!marginal_strikes || (damage >= remaining && remaining > 0))
                {
                    value += f.win_chance as i32 * worth / 100;
                }
                // Rules 147: with the Walls down, a strike that outlasts the garrison (alone, after the
                // strikes already planned have killed it, or together with them, with damage to
                // spare) kills one population too. An exact kill does not.
                let outlasts = marginal_strikes
                    && f.garrison.as_ref().is_some_and(|g| {
                        let planned = committed.get(&pos).copied().unwrap_or_default();
                        let full = legatum_core::combat::damage(
                            f.attacker_strength.total,
                            f.defender_strength.total,
                            legatum_core::combat::ROLL_MIN,
                        );
                        !g.shielded && (planned >= g.hp || planned + full > g.hp)
                    });
                let spill = spill_population(view, &f, pos, outlasts);
                let mut spills = false;
                if let Some(killable) = spill {
                    let planned = spilled.get(&pos).copied().unwrap_or_default();
                    if killable > planned {
                        spills = true;
                        // Shrinking a city our melee can walk into this turn is worth nothing.
                        if !captor_near(view, pos) {
                            value += BOMBARD_VALUE;
                        }
                    }
                }
                if stopped {
                    value = drawing(pos, value);
                }
                if best
                    .as_ref()
                    .is_none_or(|b| (value, b.target) > (b.value, pos))
                    && value > 0
                {
                    best = Some(Pick {
                        value,
                        target: pos,
                        damage,
                        spills,
                        stopped,
                    });
                }
            }
        };
        for u in view
            .units
            .iter()
            .filter(|u| u.military && view.at_war(view.me, u.owner) && !u.owner.is_barbarian())
            // A unit seen only as next turn's attacker stands on a tile this team cannot see,
            // and a strike needs a visible target.
            .filter(|u| view.tile(u.pos).is_some_and(|t| t.visible))
            .filter(|u| {
                !marginal_strikes || !view.cities.iter().any(|c| c.pos == u.pos && c.hp > 0)
            })
            // A Fighter on guard leaves its watch only for an enemy at our own gates.
            .filter(|u| !on_guard || besieges(view, u.pos))
        {
            consider(u.pos, crate::tuned(data::unit_stats(u.kind).cost), u.hp);
        }
        // A city is worth its HP in attacking it again: the assault that follows captures it.
        for c in view
            .cities
            .iter()
            .filter(|c| view.at_war(view.me, c.owner) && c.visible && !on_guard)
        {
            consider(c.pos, 120, c.hp);
        }
        if let Some(Pick {
            value,
            target,
            damage,
            spills,
            stopped,
        }) = best
        {
            let combined_orders: Vec<Order> =
                ground_orders.iter().chain(orders.iter()).cloned().collect();
            let guard = if defense > 0 {
                coverage::guard_value(view, city, Some(plane.id), &combined_orders) * defense / 100
            } else if bombers_likely(view, city, plane.kind) {
                GUARD_VALUE
            } else {
                0
            };
            let guard = guard.max(if prize_guard && data::is_fighter(plane.kind) {
                coverage::prize_guard_value(view, city, Some(plane.id), &combined_orders)
            } else {
                0
            });
            let guarding = data::is_fighter(plane.kind) && value <= guard;
            if !guarding {
                if !stopped
                    && covered(&policy.avoid, target)
                    && let Some(id) = escort(target)
                {
                    escorts.insert(id, target);
                }
                orders.push(Order::AirStrike {
                    plane: plane.id,
                    target,
                });
                // A stopped strike does no damage; the next one there lands.
                if stopped {
                    drawn_by
                        .entry(target)
                        .and_modify(|d| *d = (*d).min(plane.id))
                        .or_insert(plane.id);
                    // If a higher-ID pre-ordered strike was previously marked as the Air Defence
                    // drawer on `target`, this lower-ID free plane now absorbs the defence instead
                    // (ascending aircraft-ID resolution in core), so credit that displaced
                    // pre-ordered strike's unopposed landing damage/spill at most once.
                    if pending_intercepted
                        .get(&target)
                        .is_some_and(|&(prev_plane, _, _)| prev_plane > plane.id)
                        && let Some((_, prev_dmg, prev_spills)) =
                            pending_intercepted.remove(&target)
                        && marginal_strikes
                    {
                        *committed.entry(target).or_default() += prev_dmg;
                        if prev_spills {
                            *spilled.entry(target).or_default() += 1;
                        }
                    }
                    continue;
                }
                *committed.entry(target).or_default() += damage;
                if spills {
                    *spilled.entry(target).or_default() += 1;
                }
            }
        }
    }
    if rebase {
        coverage::rebase(
            view,
            &mut orders,
            ground_orders,
            defense,
            fighters_strike,
            prize_guard,
            forward_rebase,
            front.as_ref().filter(|_| policy.rebase),
            &policy.avoid,
            &excluded_planes,
        );
    }
    orders
}

/// Cumulative Gold already committed by `orders` this turn, from the prices in `view`.
pub(crate) fn planned_gold_spent(view: &PlayerView, orders: &[Order]) -> i32 {
    orders
        .iter()
        .map(|order| match order {
            Order::BuyItem { city, item } => view
                .cities
                .iter()
                .find(|c| c.id == *city && c.owner == view.me)
                .and_then(|c| c.detail.as_ref())
                .and_then(|d| d.options.iter().find(|o| o.item == *item))
                .and_then(|o| o.buy_cost)
                .unwrap_or(0),
            Order::MarketBuy { kind, amount } => crate::market::row(view, *kind)
                .and_then(|m| legatum_core::market::buy_total(*kind, m.q, *amount))
                .unwrap_or(0),
            Order::BuyTile { city, tile } => view
                .cities
                .iter()
                .find(|c| c.id == *city && c.owner == view.me)
                .and_then(|c| crate::production::tile_buy_quote(view, c, *tile))
                .unwrap_or(0),
            Order::UpgradeUnit { unit } => view
                .units
                .iter()
                .find(|u| u.id == *unit && u.owner == view.me)
                .and_then(|u| u.upgrade_cost)
                .unwrap_or(0),
            Order::UpgradeSiege { unit } => view
                .units
                .iter()
                .find(|u| u.id == *unit && u.owner == view.me)
                .and_then(|u| u.siege_offer.as_ref())
                .map_or(0, |s| s.price.total),
            Order::UpgradeAircraft { plane, .. } => view
                .aircraft
                .iter()
                .find(|a| a.id == *plane && a.owner == view.me)
                .and_then(|a| a.upgrade_cost)
                .unwrap_or(0),
            Order::BuyCity { city } => view
                .city_buys
                .iter()
                .find(|b| b.city == *city && b.buyer == view.me)
                .map_or(0, |b| b.price),
            Order::HireUnit { kind: unit, .. } => {
                crate::hire::option(view, *unit).map_or(0, |o| o.gold)
            }
            Order::GiveGold { amount, .. } => (*amount).max(0),
            Order::ProposeTreaty { gold, .. } => (*gold).max(0),
            Order::ProposeSettlement {
                concession: Some(c),
                ..
            } if c.payer == view.me => c.gold,
            Order::RespondToProposal {
                proposal,
                accept: true,
                ..
            } => view
                .diplomacy
                .proposals
                .iter()
                .find(|p| p.id == *proposal)
                .map_or(0, |p| {
                    let pay = crate::payment::ours(p.settlement.as_ref(), view.me);
                    (-p.gold).max(0) + pay.map_or(0, |c| c.gold)
                }),
            _ => 0,
        })
        .sum()
}

/// Upgrade a based aircraft when the stronger range and Stealth interception are worth the
/// Gold this turn. This is the hangar counterpart of the ground planner's hold_or_upgrade.
/// Only materials the old aircraft did not use are paid for.
#[allow(clippy::too_many_arguments)]
fn hold_or_upgrade(
    view: &PlayerView,
    plane: &legatum_core::view::AircraftView,
    gold_left: i32,
    gold_floor: i32,
    net_gold: i32,
    stock: &mut crate::supply::Stock,
    prefer_bomber: bool,
    to_guard: bool,
) -> Option<(Order, i32, UnitKind)> {
    // The engine upgrades along the default line to its newest researched form (a Biplane with
    // Stealth Technology becomes a Stealth Fighter). When
    // `prefer_bomber` is set for a Biplane, choose the Bomber branch if available.
    let default_option = plane.upgrade_options.first()?;
    let option = if prefer_bomber {
        plane
            .upgrade_options
            .iter()
            .find(|o| o.via == UnitKind::Bomber)
            .unwrap_or(default_option)
    } else {
        default_option
    };
    let explicit_via = (option.via != default_option.via).then_some(option.via);
    let (to, cost) = (option.to, option.cost);
    // `to_guard`: a Biplane cannot stop a Bomber and a Fighter can, so against known enemy
    // aircraft the upgrade is taken as soon as the Gold is there.
    if gold_left >= cost
        && (gold_floor <= 0 || gold_left - cost >= gold_floor)
        && (to_guard
            || crate::funding::runway_of(gold_left - cost, net_gold)
                .is_none_or(|r| r >= crate::funding::RUNWAY_FLOOR))
        && (to_guard
            || data::has_unlimited_air_range(to)
            || data::unit_stats(to).range > data::unit_stats(plane.kind).range
            || (to == UnitKind::StealthFighter
                && view.cities.iter().any(|c| view.at_war(view.me, c.owner))))
        && stock.pay(&legatum_core::industry::upgrade_costs(
            view.rule_experiments,
            plane.kind,
            to,
        ))
    {
        Some((
            Order::UpgradeAircraft {
                plane: plane.id,
                to: explicit_via,
            },
            cost,
            to,
        ))
    } else {
        None
    }
}

/// How much a city wants to base `unit` (an aircraft) now, in the production scorer's units.
/// Zero when the hangar is full or no war is within reach.
#[cfg(test)]
pub fn production_value(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
    unit: UnitKind,
) -> i32 {
    production_value_with_policy(view, city, unit, 0, &[])
}

pub(crate) fn production_value_with_policy(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
    unit: UnitKind,
    defense: i32,
    orders: &[Order],
) -> i32 {
    production_value_with_prizes(view, city, unit, defense, orders, false)
}

/// Whether `city` can accept an incoming aircraft rebase (`rules::air::validate_rebase`):
/// own cities that are neither occupied nor finishing razing this turn.
pub(crate) fn can_base_incoming(view: &PlayerView, city: &legatum_core::view::CityView) -> bool {
    city.owner == view.me && city.occupied_from.is_none() && !(city.razing && city.population <= 1)
}

pub(crate) fn city_has_hangar_space(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
) -> bool {
    let me = view.me;
    let based = view
        .aircraft
        .iter()
        .filter(|a| a.owner == me && a.city == city.id)
        .count()
        + usize::from(city_builds_air(city));
    based
        < if view.research.known.contains(&TechId::StealthTechnology) {
            data::STEALTH_AIR_BASE_CAP
        } else {
            data::AIR_BASE_CAP
        }
}

pub(crate) fn production_value_with_prizes(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
    unit: UnitKind,
    defense: i32,
    orders: &[Order],
    prize_guard: bool,
) -> i32 {
    production_value_with_offense(view, city, unit, defense, orders, prize_guard, false)
}

pub(crate) fn production_value_with_offense(
    view: &PlayerView,
    city: &legatum_core::view::CityView,
    unit: UnitKind,
    defense: i32,
    orders: &[Order],
    prize_guard: bool,
    bomber_offense: bool,
) -> i32 {
    let me = view.me;
    if !city_has_hangar_space(view, city) {
        return 0;
    }
    let own = |kind: UnitKind| {
        view.aircraft
            .iter()
            .filter(|a| a.owner == me && a.kind == kind)
            .count()
    };
    let own_bombers =
        own(UnitKind::Bomber) + own(UnitKind::JetBomber) + own(UnitKind::StealthBomber);
    let own_fighters =
        own(UnitKind::Fighter) + own(UnitKind::JetFighter) + own(UnitKind::StealthFighter);
    let total_air = own(UnitKind::Biplane) + own_bombers + own_fighters;
    // One aircraft per city by default, so a small empire is not all hangar. With `air_offense`
    // (bit 2), per-city Bomber scoring stays open while existing Bombers are below
    // `cities.clamp(1, 6)` at war and `cities.clamp(1, 2)` at peace (scoring thresholds, not a
    // cross-city lock, so multiple cities may start Bombers on the same turn).
    let cities = view.cities.iter().filter(|c| c.owner == me).count();
    let any_war = view.players.iter().any(|p| {
        p.alive && !p.id.is_barbarian() && !view.same_team(me, p.id) && view.at_war(me, p.id)
    });
    let bomber_cap_room = bomber_offense
        && data::is_bomber(unit)
        && if any_war {
            own_bombers < cities.clamp(1, 6)
        } else {
            own_bombers < cities.clamp(1, 2)
        };
    if total_air >= cities.max(1)
        && !bomber_cap_room
        && !(data::is_fighter(unit)
            && (defense > 0 && coverage::guard_value(view, city, None, orders) > 0
                || prize_guard && coverage::prize_guard_value(view, city, None, orders) > 0))
    {
        return 0;
    }
    if bomber_offense
        && data::is_bomber(unit)
        && own_bombers
            >= if any_war {
                cities.clamp(1, 6)
            } else {
                cities.clamp(1, 2)
            }
    {
        return 0;
    }
    let unlimited = data::has_unlimited_air_range(unit);
    let reach = data::unit_stats(unit).range + 1;
    let enemies: Vec<legatum_core::PlayerId> = view
        .players
        .iter()
        .map(|p| p.id)
        .filter(|&p| !p.is_barbarian() && view.at_war(me, p))
        .collect();
    let war_from = |pos: legatum_core::Hex| {
        let near = |at: legatum_core::Hex| unlimited || at.distance(pos) <= reach;
        view.units
            .iter()
            .any(|u| u.military && enemies.contains(&u.owner) && near(u.pos))
            || view
                .cities
                .iter()
                .any(|c| (enemies.contains(&c.owner) || c.owner.is_barbarian()) && near(c.pos))
    };
    let war_in_reach = war_from(city.pos);
    let any_own_war_in_reach = bomber_offense
        && data::is_bomber(unit)
        && any_war
        && view.cities.iter().any(|c| c.owner == me && war_from(c.pos));
    let peace_reserve = bomber_offense
        && data::is_bomber(unit)
        && !any_war
        && own_bombers < cities.clamp(1, 3)
        && view.cities.iter().any(|rival_c| {
            !rival_c.owner.is_barbarian()
                && !view.same_team(me, rival_c.owner)
                && !view.allied(me, rival_c.owner)
                && view.cities.iter().any(|own_c| {
                    own_c.owner == me && (unlimited || own_c.pos.distance(rival_c.pos) <= reach)
                })
        });
    let legacy = match unit {
        kind if data::is_bomber(kind) && war_in_reach => {
            if bomber_offense {
                2400
            } else {
                1800
            }
        }
        kind if data::is_bomber(kind) && any_own_war_in_reach => 2100,
        kind if data::is_bomber(kind) && peace_reserve => 1600,
        // The Machine Age's only aircraft both strikes and guards: worth basing for a war in its
        // short reach, below a Bomber. Under Normal (`bomber_offense`), pre-building Biplanes while
        // researching toward Air Power puts a Bomber/Fighter fleet on the board immediately once
        // Air Power lands (capped at 4 for no-Gold empires whose upgrade costs 0 Gold, 3 otherwise).
        UnitKind::Biplane
            if bomber_offense
                && !view
                    .research
                    .known
                    .contains(&legatum_core::TechId::AirPower)
                && own(UnitKind::Biplane)
                    < cities.clamp(
                        1,
                        if legatum_core::data::no_gold_rules(
                            view.rule_experiments.faction_rules_off,
                            view.faction_of(me),
                        ) {
                            4
                        } else {
                            3
                        },
                    ) =>
        {
            1800
        }
        UnitKind::Biplane if war_in_reach => 1200,
        kind if data::is_fighter(kind) && own_bombers > own_fighters => 900,
        _ => 0,
    };
    if data::is_fighter(unit) && (defense > 0 || prize_guard) {
        // Same production units as the existing 1800/900 air priorities. Defense buys
        // repeated interception of an exposed asset, independently of owning Bombers.
        let ordinary = coverage::guard_value(view, city, None, orders) * 10 * defense / 100;
        let prize = if prize_guard {
            coverage::prize_guard_value(view, city, None, orders) * 10
        } else {
            0
        };
        legacy.max(ordinary).max(prize)
    } else {
        legacy
    }
}

fn city_builds_air(city: &legatum_core::view::CityView) -> bool {
    city.detail.as_ref().is_some_and(|d| {
        matches!(d.producing, Some(legatum_core::ProductionItem::Unit { unit }) if data::is_aircraft(unit))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off};
    use legatum_core::diplomacy::{Relation, RelationState};
    use legatum_core::{Faction, PlayerId, Resource, SupplyKind, UnitId};

    /// What the view shows for an aircraft that can upgrade along its default line to `to`.
    fn upgradable(plane: &mut legatum_core::view::AircraftView, to: UnitKind, cost: i32) {
        plane.upgrade_cost = Some(cost);
        plane.upgrade_options = vec![legatum_core::view::AircraftUpgradeOption {
            via: data::unit_stats(plane.kind).upgrades_to.unwrap(),
            to,
            cost,
        }];
    }

    #[test]
    fn an_air_upgrade_needs_microchips_but_no_local_chip_fab() {
        let mut view = ViewBuilder::new(24, 16)
            .city(1, ME, off(5, 8), 3)
            .aircraft(30, UnitKind::Bomber, 1)
            .build();
        view.rule_experiments.industry = true;
        view.industry = Some(legatum_core::industry::IndustryView {
            chip_fab_cities: vec![legatum_core::CityId(2)],
            factory_cities: vec![legatum_core::CityId(2)],
            ..Default::default()
        });
        view.stockpiles = vec![crate::fixture::stockpile(SupplyKind::Microchips, 30, 0)].into();
        upgradable(&mut view.aircraft[0], UnitKind::JetBomber, 140);
        let upgrade = |view: &PlayerView| {
            let mut stock = crate::supply::Stock::of(view);
            hold_or_upgrade(view, &view.aircraft[0], 500, 0, 0, &mut stock, false, false)
        };
        assert!(upgrade(&view).is_some());
        view.stockpiles[0].held = 29;
        assert!(upgrade(&view).is_none());
    }

    const RIVAL: PlayerId = PlayerId(2);

    #[test]
    fn seen_flight_at_war_prices_a_guard_for_an_exposed_capital() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(12, 8), 3)
            .era_of(2, data::era_index(TechId::Flight))
            .build();
        let capital = view.cities.iter().find(|c| c.owner == ME).unwrap().clone();
        assert_eq!(coverage::prize_guard_value(&view, &capital, None, &[]), 0);
        view.players[2].era += 1;
        assert_eq!(
            coverage::prize_guard_value(&view, &capital, None, &[]),
            300,
            "a later public era proves Flight under the strict gate"
        );
        view.players[2].era -= 1;
        view.air_sightings.push(legatum_core::view::AirSighting {
            owner: RIVAL,
            kind: UnitKind::Bomber,
            city: legatum_core::CityId(2),
        });
        assert_eq!(coverage::prize_guard_value(&view, &capital, None, &[]), 300);
        assert!(
            production_value_with_prizes(&view, &capital, UnitKind::Fighter, 100, &[], true)
                > production_value_with_prizes(&view, &capital, UnitKind::Fighter, 100, &[], false)
        );
    }

    fn view_with_war() -> PlayerView {
        ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .unit(1, ME, UnitKind::Scout, off(8, 8))
            .unit(2, RIVAL, UnitKind::Spearman, off(9, 8))
            .aircraft(30, UnitKind::Bomber, 1)
            .build()
    }

    /// Rules 141: with nothing else in reach, a Bomber bombards a fallen enemy city with nobody
    /// in it, but never one our own melee can walk into this turn.
    #[test]
    fn a_bomber_bombards_an_empty_fallen_city_unless_our_melee_can_take_it() {
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(10, 8), 3)
            .unit(1, ME, UnitKind::Scout, off(8, 8))
            .aircraft(30, UnitKind::Bomber, 1)
            .build();
        v.cities.iter_mut().find(|c| c.owner == RIVAL).unwrap().hp = 0;
        let strike = |plane| Order::AirStrike {
            plane: UnitId(plane),
            target: off(10, 8),
        };
        assert_eq!(air_orders(&v, true), vec![strike(30)]);
        // One strike takes a city of 2 to its last population: the second Bomber stays home,
        // and nothing flies at a city of 1.
        let mut two = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(10, 8), 2)
            .unit(1, ME, UnitKind::Scout, off(8, 8))
            .aircraft(30, UnitKind::Bomber, 1)
            .aircraft(31, UnitKind::Bomber, 1)
            .build();
        two.cities.iter_mut().find(|c| c.owner == RIVAL).unwrap().hp = 0;
        assert_eq!(air_orders(&two, true), vec![strike(30)]);
        two.cities
            .iter_mut()
            .find(|c| c.owner == RIVAL)
            .unwrap()
            .population = 1;
        assert!(air_orders(&two, true).is_empty());
        // An Archer's shot already ordered takes a city of 2 to its last population: no Bomber follows.
        let mut mixed = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(10, 8), 2)
            .unit(1, ME, UnitKind::Archer, off(8, 8))
            .aircraft(30, UnitKind::Bomber, 1)
            .aircraft(31, UnitKind::Bomber, 1)
            .build();
        mixed
            .cities
            .iter_mut()
            .find(|c| c.owner == RIVAL)
            .unwrap()
            .hp = 0;
        let shot = [Order::RangedAttack {
            unit: UnitId(1),
            target: off(10, 8),
        }];
        let strikes = |v: &PlayerView| air_orders_with_commitments(v, true, true, &shot);
        assert!(strikes(&mixed).is_empty());
        mixed
            .cities
            .iter_mut()
            .find(|c| c.owner == RIVAL)
            .unwrap()
            .population = 3;
        assert_eq!(strikes(&mixed), vec![strike(30)]);
        let mut near = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(10, 8), 3)
            .unit(1, ME, UnitKind::Spearman, off(9, 8))
            .aircraft(30, UnitKind::Bomber, 1)
            .build();
        near.cities
            .iter_mut()
            .find(|c| c.owner == RIVAL)
            .unwrap()
            .hp = 0;
        assert!(air_orders(&near, true).is_empty());
    }

    fn recover_walls(view: &mut PlayerView) {
        view.cities
            .iter_mut()
            .find(|c| c.owner == RIVAL)
            .unwrap()
            .walls_hp = 1000;
    }

    /// Rules 147: with Walls down, a strike that outlasts the garrison kills population too, so the
    /// Bombers keep striking once the garrison is dead. With one population left they still kill
    /// the garrison for our melee, and stop there.
    #[test]
    fn bombers_carry_past_a_fallen_garrison_unless_our_melee_can_take_the_city() {
        let build = |pop: i32, melee: bool| {
            let mut b = ViewBuilder::new(24, 16)
                .faction(Faction::India)
                .city(1, ME, off(5, 8), 3)
                .city(2, RIVAL, off(10, 8), pop)
                .unit(2, RIVAL, UnitKind::Tank, off(10, 8))
                .aircraft(30, UnitKind::Bomber, 1)
                .aircraft(31, UnitKind::Bomber, 1);
            b = if melee {
                b.unit(1, ME, UnitKind::Infantry, off(9, 8))
            } else {
                b.unit(1, ME, UnitKind::Scout, off(8, 8))
            };
            let mut v = b.build();
            v.cities.iter_mut().find(|c| c.owner == RIVAL).unwrap().hp = 0;
            v.units.iter_mut().find(|u| u.id == UnitId(2)).unwrap().hp = 1;
            v
        };
        let mut v = build(3, false);
        let f = forecast_attack_mode(&v, UnitId(30), off(10, 8), AttackMode::Ranged).unwrap();
        assert!(f.spill.is_some(), "{f:?}");
        let strike = |plane| Order::AirStrike {
            plane: UnitId(plane),
            target: off(10, 8),
        };
        // The second Bomber strikes the garrison the first already kills: it carries over too.
        assert_eq!(air_orders(&v, true), vec![strike(30), strike(31)]);
        // A one-population city our Infantry can walk into: one strike clears the garrison.
        let mut near = build(1, true);
        assert_eq!(air_orders(&near, true), vec![strike(30)]);

        // Recovered Walls protect the population, so clear the guard and stop in both cases.
        for view in [&mut v, &mut near] {
            recover_walls(view);
            assert_eq!(air_orders(view, true), vec![strike(30)]);
        }
    }

    #[test]
    fn a_second_strike_finishes_the_garrison_of_a_city_we_can_take() {
        // Neither strike alone kills the garrison. Together they do, and damage to spare can't
        // hurt the one-population city our Infantry is about to walk into.
        let build = |garrison_hp: i32| {
            let mut v = ViewBuilder::new(24, 16)
                .faction(Faction::India)
                .city(1, ME, off(5, 8), 3)
                .city(2, RIVAL, off(10, 8), 1)
                .unit(2, RIVAL, UnitKind::Tank, off(10, 8))
                .unit(1, ME, UnitKind::Infantry, off(9, 8))
                .aircraft(30, UnitKind::Bomber, 1)
                .aircraft(31, UnitKind::Bomber, 1)
                .build();
            v.cities.iter_mut().find(|c| c.owner == RIVAL).unwrap().hp = 0;
            v.units.iter_mut().find(|u| u.id == UnitId(2)).unwrap().hp = garrison_hp;
            v
        };
        let probe = build(100);
        let f = forecast_attack_mode(&probe, UnitId(30), off(10, 8), AttackMode::Ranged).unwrap();
        let hit = legatum_core::combat::damage(
            f.attacker_strength.total,
            f.defender_strength.total,
            legatum_core::combat::ROLL_MIN,
        );
        assert!(hit < 100, "one strike must not kill a full Tank: {hit}");
        let strike = |plane| Order::AirStrike {
            plane: UnitId(plane),
            target: off(10, 8),
        };
        // Two strikes leave damage to spare: both fly.
        let mut v = build(hit + hit / 2);
        assert!(
            forecast_attack_mode(&v, UnitId(30), off(10, 8), AttackMode::Ranged)
                .unwrap()
                .spill
                .is_none()
        );
        assert_eq!(air_orders(&v, true), vec![strike(30), strike(31)]);
        // Behind recovered Walls too.
        recover_walls(&mut v);
        assert_eq!(air_orders(&v, true), vec![strike(30), strike(31)]);
        // Two strikes that kill it exactly carry nothing over: both fly. A wounded Tank is
        // weaker, so the exact health is found from the strike on the Tank at that health.
        let hit_at = |hp: i32| {
            let f = forecast_attack_mode(&build(hp), UnitId(30), off(10, 8), AttackMode::Ranged)
                .unwrap();
            legatum_core::combat::damage(
                f.attacker_strength.total,
                f.defender_strength.total,
                legatum_core::combat::ROLL_MIN,
            )
        };
        let exact = (2..100)
            .find(|hp| 2 * hit_at(*hp) == *hp)
            .expect("a Tank health two strikes kill exactly");
        assert_eq!(
            air_orders(&build(exact), true),
            vec![strike(30), strike(31)]
        );
    }

    #[test]
    fn a_bomber_strikes_the_best_target_in_range_every_turn() {
        let v = view_with_war();
        let orders = air_orders(&v, true);
        assert_eq!(
            orders,
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(9, 8)
            }]
        );
        // No strike with nothing in range.
        let mut quiet = v.clone();
        quiet.units = vec![].into();
        assert!(air_orders(&quiet, true).is_empty());
    }

    #[test]
    fn a_badly_damaged_bomber_rests_to_heal_unless_the_strike_surely_kills() {
        // A Tank survives a wounded Bomber's strike, so the strike is not a sure kill.
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .unit(1, ME, UnitKind::Scout, off(8, 8))
            .unit(2, RIVAL, UnitKind::Tank, off(9, 8))
            .aircraft(30, UnitKind::Bomber, 1)
            .build();
        v.aircraft[0].hp = REST_BELOW_HP - 1;
        let f = forecast_attack_mode(&v, UnitId(30), off(9, 8), AttackMode::Ranged).unwrap();
        assert!(f.win_chance < 100, "{f:?}");
        assert!(air_orders(&v, true).is_empty(), "it rests and heals");
        // At half health or more it strikes as before.
        v.aircraft[0].hp = REST_BELOW_HP;
        assert_eq!(air_orders(&v, true).len(), 1);
        // A sure kill is still taken.
        v.aircraft[0].hp = REST_BELOW_HP - 1;
        v.units.iter_mut().find(|u| u.id == UnitId(2)).unwrap().hp = 1;
        assert_eq!(
            air_orders(&v, true),
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(9, 8)
            }]
        );
        // The sure kill is taken even when a richer target it cannot finish is also in range.
        v.units.iter_mut().find(|u| u.id == UnitId(2)).unwrap().hp = 100;
        let mut weak = v.units.iter().find(|u| u.id == UnitId(2)).unwrap().clone();
        weak.id = UnitId(3);
        weak.kind = UnitKind::Spearman;
        weak.pos = off(9, 9);
        weak.hp = 1;
        v.units.push(weak);
        let mut full = v.clone();
        full.aircraft[0].hp = 100;
        assert_eq!(
            air_orders(&full, true),
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(9, 8)
            }],
            "at full health the Tank is the better target"
        );
        assert_eq!(
            air_orders(&v, true),
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(9, 9)
            }]
        );
    }

    /// Our city with `planes`, a rival city with an Air Defence in reach, and a rival Spearman in
    /// the open when `soft`.
    fn defended_city(planes: &[UnitKind], soft: bool) -> PlayerView {
        let mut b = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 6)
            .city(2, RIVAL, off(10, 8), 6)
            .unit(1, ME, UnitKind::Scout, off(8, 8));
        if soft {
            b = b.unit(2, RIVAL, UnitKind::Spearman, off(7, 6));
        }
        for (i, kind) in planes.iter().enumerate() {
            b = b.aircraft(30 + i as u32, *kind, 1);
        }
        let mut v = b.build();
        v.cities
            .iter_mut()
            .find(|c| c.owner == RIVAL)
            .unwrap()
            .has_air_defence = true;
        v
    }

    fn strikes(orders: &[Order]) -> Vec<(u32, legatum_core::Hex)> {
        orders
            .iter()
            .filter_map(|o| match o {
                Order::AirStrike { plane, target } => Some((plane.0, *target)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_lone_bomber_leaves_a_city_whose_air_defence_stops_it() {
        use UnitKind::{Bomber, StealthBomber};
        // Without the Air Defence the city is the better target.
        let mut open = defended_city(&[Bomber], true);
        for c in &mut open.cities {
            c.has_air_defence = false;
        }
        assert_eq!(strikes(&air_orders(&open, true)), [(30, off(10, 8))]);
        let v = defended_city(&[Bomber], true);
        assert_eq!(strikes(&air_orders(&v, true)), [(30, off(7, 6))]);
        assert!(strikes(&air_orders(&defended_city(&[Bomber], false), true)).is_empty());
        // A Stealth Bomber passes the defence.
        let v = defended_city(&[StealthBomber], false);
        assert_eq!(strikes(&air_orders(&v, true)), [(30, off(10, 8))]);
    }

    #[test]
    fn a_jet_bomber_that_survives_it_draws_the_air_defence_for_those_after_it() {
        use UnitKind::{Bomber, JetBomber, StealthBomber};
        let city = off(10, 8);
        // The defence destroys a new Bomber, so none is sent to draw it.
        let v = defended_city(&[Bomber, Bomber], false);
        assert!(strikes(&air_orders(&v, true)).is_empty());
        let veterans = |planes: &[UnitKind]| {
            let mut v = defended_city(planes, false);
            for a in &mut v.aircraft {
                a.level = 2;
            }
            v
        };
        let v = veterans(&[JetBomber, JetBomber]);
        let orders = air_orders(&v, true);
        assert_eq!(strikes(&orders), [(30, city), (31, city)]);
        // The drawn strike is not remembered as a Fighter's work; the one that landed is watched.
        let mut memory = AirMemory::default();
        memory.record(&v, &orders);
        let (_, kept) = memory.strikes.unwrap();
        assert_eq!(kept.iter().map(|s| s.0.0).collect::<Vec<_>>(), [31]);
        // The same on the turn War is declared, when the view is still at Peace.
        let mut peace = v.clone();
        peace.diplomacy.legacy = false;
        peace.diplomacy.relations = vec![Relation {
            a: peace.team,
            b: peace.team_of(RIVAL),
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 0,
            security: None,
            war_id: None,
            declarers: vec![],
        }];
        assert!(!peace.at_war(ME, RIVAL));
        let mut memory = AirMemory::default();
        memory.record(&peace, &orders);
        let (_, kept) = memory.strikes.unwrap();
        assert_eq!(kept.iter().map(|s| s.0.0).collect::<Vec<_>>(), [31]);
        // A Stealth Bomber gains nothing from it, and a badly hurt Bomber will not follow.
        let v = veterans(&[JetBomber, StealthBomber]);
        assert_eq!(strikes(&air_orders(&v, true)), [(31, city)]);
        let mut v = veterans(&[JetBomber, JetBomber]);
        v.aircraft[1].hp = REST_BELOW_HP - 1;
        assert!(strikes(&air_orders(&v, true)).is_empty());
    }

    #[test]
    fn a_bomber_strikes_with_a_surprise_declaration() {
        let mut view = view_with_war();
        view.diplomacy.legacy = false;
        let against = view.team_of(RIVAL);
        view.diplomacy.relations = vec![Relation {
            a: view.team,
            b: against,
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 0,
            security: None,
            war_id: None,
            declarers: vec![],
        }];
        let declaration = [Order::DeclareWar {
            against,
            breach: false,
        }];
        let current = crate::scripted::projected_attack_view(&view, &declaration);
        assert_eq!(
            air_orders(&current, true),
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(9, 8),
            }]
        );
        assert!(air_orders(&view, true).is_empty());
    }

    #[test]
    fn two_bombers_assign_only_one_strike_to_a_certain_kill() {
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .unit(2, RIVAL, UnitKind::Tank, off(9, 8))
            .unit(3, RIVAL, UnitKind::Spearman, off(9, 9))
            .aircraft(30, UnitKind::Bomber, 1)
            .aircraft(31, UnitKind::Bomber, 1)
            .build();
        v.units.iter_mut().find(|u| u.id == UnitId(2)).unwrap().hp = 1;
        let orders = air_orders(&v, true);
        let targets: Vec<_> = orders
            .iter()
            .filter_map(|o| match o {
                Order::AirStrike { target, .. } => Some(*target),
                _ => None,
            })
            .collect();
        assert_eq!(targets.len(), 2);
        assert_eq!(targets.iter().filter(|p| **p == off(9, 8)).count(), 1);
        assert!(targets.contains(&off(9, 9)));
    }

    #[test]
    fn bomber_uses_the_ground_volleys_remaining_target_hp() {
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .unit(1, ME, UnitKind::Archer, off(7, 8))
            .unit(2, RIVAL, UnitKind::Tank, off(9, 8))
            .unit(3, RIVAL, UnitKind::Spearman, off(9, 9))
            .aircraft(30, UnitKind::Bomber, 1)
            .build();
        v.units.iter_mut().find(|u| u.id == UnitId(2)).unwrap().hp = 1;
        let ground = [Order::RangedAttack {
            unit: UnitId(1),
            target: off(9, 8),
        }];
        let air = air_orders_with_commitments(&v, true, true, &ground);
        assert_eq!(
            air,
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(9, 9)
            }]
        );
    }

    #[test]
    fn a_fighter_strikes_a_near_target_unless_enemy_bombers_are_likely() {
        // The rival's Spearman stands `soldier_x - 5` hexes from the Fighter's city (a Fighter
        // strikes 3), its city `city_x - 5` (Bombers strike 5, a Fighter intercepts 4).
        let build = |spearman_x: i32, city_x: i32, rival_era: u8| {
            ViewBuilder::new(24, 16)
                .faction(Faction::India)
                .city(1, ME, off(5, 8), 3)
                .city(2, RIVAL, off(city_x, 8), 3)
                .unit(1, ME, UnitKind::Scout, off(7, 8))
                .unit(2, RIVAL, UnitKind::Spearman, off(spearman_x, 8))
                .aircraft(30, UnitKind::Fighter, 1)
                .era_of(2, rival_era)
                .build()
        };
        let flight = data::era_index(TechId::Flight);
        let strike = |x: i32| {
            vec![Order::AirStrike {
                plane: UnitId(30),
                target: off(x, 8),
            }]
        };
        assert_eq!(
            air_orders(&build(8, 16, 1), true),
            strike(8),
            "no Bombers likely: it strikes"
        );
        assert_eq!(
            air_orders(&build(8, 20, flight), true),
            strike(8),
            "a far rival does not keep it home"
        );
        assert!(
            air_orders(&build(8, 12, flight), true).is_empty(),
            "a Flight-era rival close enough for its Bombers: on guard"
        );
        assert_eq!(
            air_orders(&build(8, 12, 1), true),
            strike(8),
            "an earlier era has no Bombers"
        );
        assert!(
            air_orders(&build(11, 16, 1), true).is_empty(),
            "6 hexes is out of a Fighter's reach"
        );
        assert!(
            air_orders(&build(8, 16, 1), false).is_empty(),
            "with the gene off a Fighter never strikes"
        );
    }

    #[test]
    fn a_war_in_reach_makes_a_city_want_a_bomber_and_peace_does_not() {
        let v = view_with_war();
        let city = v
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(1))
            .unwrap();
        // The hangar already holds a plane and the empire has one city: one aircraft per city.
        assert_eq!(production_value(&v, city, UnitKind::Bomber), 0);
        let mut fresh = v.clone();
        fresh.aircraft.clear();
        let city = fresh
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(1))
            .unwrap();
        assert!(production_value(&fresh, city, UnitKind::Bomber) > 0);
        assert_eq!(
            production_value(&fresh, city, UnitKind::Fighter),
            0,
            "a Fighter covers Bombers"
        );
        // Without the legacy all-war rule and with no War relation, everyone is at peace.
        fresh.diplomacy.legacy = false;
        fresh.diplomacy.relations.clear();
        let city = fresh
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(1))
            .unwrap();
        assert_eq!(production_value(&fresh, city, UnitKind::Bomber), 0);
    }

    #[test]
    fn oil_demand_does_not_veto_a_valuable_bomber() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(3, ME, off(5, 12), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .unit(1, ME, UnitKind::Scout, off(8, 8))
            .unit(2, RIVAL, UnitKind::Spearman, off(9, 8))
            .known_techs(&[legatum_core::TechId::Flight])
            .build();
        // Oil for one plane, and two cities without one.
        view.stockpiles = vec![crate::fixture::stockpile(SupplyKind::Oil, 10, 0)].into();
        assert!(crate::supply_value::unmet_cached(&view, &Default::default(), Resource::Oil) > 0);
        let city = view
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(1))
            .unwrap();
        assert!(production_value(&view, city, UnitKind::Bomber) > 0);
    }

    #[test]
    fn stealth_bomber_targets_distant_enemy_without_rebasing_and_threatens_any_city() {
        let mut view = ViewBuilder::new(40, 16)
            .city(1, ME, off(2, 8), 3)
            .city(2, ME, off(18, 8), 3)
            .city(3, RIVAL, off(35, 8), 3)
            .era_of(2, legatum_core::eras::LAST_ERA + 1)
            .unit(10, RIVAL, UnitKind::Infantry, off(35, 7))
            .build();
        view.aircraft.push(legatum_core::view::AircraftView {
            id: UnitId(50),
            owner: ME,
            kind: UnitKind::StealthBomber,
            city: legatum_core::CityId(1),
            hp: 100,
            level: 0,
            xp: 0,
            xp_next: Some(15),
            promotions: Vec::new(),
            promotion_choices: None,
            name: None,
            record: Default::default(),
            upgrade_cost: None,
            upgrade_options: vec![],
            resting_heal: Default::default(),
        });
        assert!(off(2, 8).distance(off(35, 7)) > 25);
        // Strikes distant enemy directly from home base (no rebase).
        let orders = air_orders_with_policy(&view, true, true, &[], 100, true);
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::AirStrike { plane, target }
                    if *plane == UnitId(50) && (*target == off(35, 7) || *target == off(35, 8))
            )),
            "Stealth Bomber should strike distant enemy directly: {orders:?}"
        );
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::Rebase { plane, .. } if *plane == UnitId(50))),
            "Stealth Bomber should not rebase forward when not endangered: {orders:?}"
        );
        // Distant Future-era rival threatens our distant home capital.
        let home = view
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(1))
            .unwrap();
        assert!(bombers_likely(&view, home, UnitKind::StealthFighter));
        assert!(coverage::prize_guard_value(&view, home, None, &[]) > 0);
        // Even with no visible enemy, Stealth Bomber should not rebase forward when safe.
        view.units.clear();
        for c in &mut view.cities {
            if c.owner == RIVAL {
                c.visible = false;
            }
        }
        let idle_orders = air_orders_with_policy(&view, true, true, &[], 100, true);
        assert!(
            !idle_orders
                .iter()
                .any(|o| matches!(o, Order::Rebase { plane, .. } if *plane == UnitId(50))),
            "idle safe Stealth Bomber should not rebase: {idle_orders:?}"
        );
    }

    #[test]
    fn multi_aircraft_upgrades_share_cumulative_runway_budget() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .aircraft(30, UnitKind::Biplane, 1)
            .aircraft(31, UnitKind::Biplane, 1)
            .gold(220)
            .build();
        view.economy.gold_per_turn.total = -10;
        for plane in &mut view.aircraft {
            upgradable(plane, UnitKind::Fighter, 100);
        }

        let orders = air_orders(&view, true);
        let upgrades: Vec<_> = orders
            .iter()
            .filter_map(|o| match o {
                Order::UpgradeAircraft { plane, .. } => Some(*plane),
                _ => None,
            })
            .collect();
        assert_eq!(
            upgrades,
            vec![UnitId(30)],
            "second upgrade would leave 20 Gold (2 turns of runway < 4)"
        );

        view.economy.gold = 240;
        let orders = air_orders(&view, true);
        let upgrades: Vec<_> = orders
            .iter()
            .filter_map(|o| match o {
                Order::UpgradeAircraft { plane, .. } => Some(*plane),
                _ => None,
            })
            .collect();
        assert_eq!(
            upgrades,
            vec![UnitId(30), UnitId(31)],
            "at 240 Gold both upgrades leave 40 Gold (4 turns of runway)"
        );
    }

    #[test]
    fn aircraft_upgrade_respects_prior_ground_spending_runway() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .unit(1, ME, UnitKind::Spearman, off(5, 8))
            .aircraft(30, UnitKind::Biplane, 1)
            .gold(220)
            .build();
        view.economy.gold_per_turn.total = -10;
        upgradable(&mut view.aircraft[0], UnitKind::Fighter, 100);
        view.units[0].upgrade_cost = Some(100);

        let ground_upgrade = [Order::UpgradeUnit { unit: UnitId(1) }];
        let orders = air_orders_with_commitments(&view, true, true, &ground_upgrade);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
            "ground upgrade leaves 120 Gold, so air upgrade would leave 20 Gold (2 turns < 4)"
        );

        let bought_item = view.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .options
            .first_mut()
            .map(|o| {
                o.buy_cost = Some(100);
                o.item
            })
            .expect("city has a production option");
        let ground_buy = [Order::BuyItem {
            city: legatum_core::CityId(1),
            item: bought_item,
        }];
        let orders = air_orders_with_commitments(&view, true, true, &ground_buy);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
            "ground BuyItem leaves 120 Gold, so air upgrade would leave 20 Gold (2 turns < 4)"
        );

        view.economy.gold = 240;
        let orders = air_orders_with_commitments(&view, true, true, &ground_upgrade);
        assert_eq!(
            orders,
            vec![Order::UpgradeAircraft {
                plane: UnitId(30),
                to: None,
            }],
            "at 240 Gold, ground + air leaves 40 Gold (4 turns of runway)"
        );
    }

    #[test]
    fn aircraft_upgrade_respects_ground_purchase_crossing_into_deficit() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::Germany)
            .city(1, ME, off(5, 8), 3)
            .unit(1, ME, UnitKind::Spearman, off(5, 8))
            .unit(2, ME, UnitKind::Spearman, off(6, 8))
            .aircraft(30, UnitKind::Biplane, 1)
            .gold(200)
            .build();
        view.economy.gold_per_turn.total = 0;
        upgradable(&mut view.aircraft[0], UnitKind::Fighter, 100);
        let spearman = legatum_core::ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let city = view.cities[0].detail.as_mut().unwrap();
        let opt = city
            .options
            .iter_mut()
            .find(|o| o.item == spearman)
            .expect("city can buy Spearman");
        opt.buy_cost = Some(100);

        let ground_buy = [Order::BuyItem {
            city: legatum_core::CityId(1),
            item: spearman,
        }];
        assert_eq!(
            crate::funding::projected_net_gold(&view, &ground_buy, 0),
            -1,
            "buying a third military unit crosses the 2-free-unit boundary into -1 Gold/turn"
        );
        let orders = air_orders_with_commitments(&view, true, true, &ground_buy);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeAircraft { .. })),
            "aircraft upgrade must see the projected -1/turn deficit and preserve runway instead of spending treasury to 0"
        );

        view.economy.gold = 204;
        let orders = air_orders_with_commitments(&view, true, true, &ground_buy);
        assert_eq!(
            orders,
            vec![Order::UpgradeAircraft {
                plane: UnitId(30),
                to: None,
            }],
            "at 204 Gold, ground + air leaves 4 Gold (4 turns of runway at -1/turn)"
        );
    }

    /// The engine upgrades a Biplane to the newest researched form: with Stealth Technology a
    /// Stealth Fighter, which needs Silicon (a Fighter would need only the Oil it already holds).
    /// Each upgrade pays for one use.
    #[test]
    fn aircraft_upgrades_pay_the_materials_of_the_form_they_become_one_each() {
        assert_ne!(
            legatum_core::resources::unit_need(UnitKind::Biplane),
            legatum_core::resources::unit_need(UnitKind::StealthFighter)
        );
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .aircraft(30, UnitKind::Biplane, 1)
            .aircraft(31, UnitKind::Biplane, 1)
            .gold(1000)
            .build();
        view.economy.gold_per_turn.total = 10;
        for plane in &mut view.aircraft {
            upgradable(plane, UnitKind::StealthFighter, 100);
        }
        view.stockpiles = vec![crate::fixture::stockpile(SupplyKind::Silicon, 10, 0)].into();
        let upgrades = |view: &PlayerView| -> Vec<UnitId> {
            air_orders(view, true)
                .into_iter()
                .filter_map(|o| match o {
                    Order::UpgradeAircraft { plane, .. } => Some(plane),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(
            upgrades(&view),
            vec![UnitId(30)],
            "Silicon for one, one upgrade"
        );
        view.stockpiles[0].held = 0;
        assert!(upgrades(&view).is_empty(), "no Silicon, no upgrade");
    }

    /// One order per aircraft a turn: a plane leaving a base about to fall drops its upgrade.
    #[test]
    fn a_plane_leaving_an_endangered_base_gets_only_the_rebase() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 3)
            .city(3, ME, off(2, 8), 3)
            .city(2, RIVAL, off(14, 8), 3)
            .aircraft(30, UnitKind::Biplane, 1)
            .gold(1000)
            .build();
        view.economy.gold_per_turn.total = 10;
        upgradable(&mut view.aircraft[0], UnitKind::Fighter, 100);
        let plane_orders = |view: &PlayerView| -> Vec<Order> {
            air_orders_with_policy(view, true, true, &[], 100, true)
                .into_iter()
                .filter(|o| {
                    matches!(o, Order::UpgradeAircraft { plane, .. } | Order::Rebase { plane, .. }
                        | Order::AirStrike { plane, .. } if *plane == UnitId(30))
                })
                .collect()
        };
        assert!(
            matches!(plane_orders(&view)[..], [Order::UpgradeAircraft { .. }]),
            "a safe plane upgrades"
        );
        view.cities.iter_mut().find(|c| c.id.0 == 1).unwrap().hp = 40;
        view.units.push(
            ViewBuilder::new(24, 16)
                .unit(9, RIVAL, UnitKind::Spearman, off(6, 8))
                .build()
                .units[0]
                .clone(),
        );
        let orders = plane_orders(&view);
        assert!(
            matches!(orders[..], [Order::Rebase { .. }]),
            "only the evacuation: {orders:?}"
        );
    }

    /// A unit listed only as next turn's attacker stands on a tile out of sight; no strike.
    #[test]
    fn an_air_strike_needs_a_visible_target() {
        let mut view = view_with_war();
        let target = off(9, 8);
        let i = view.index(target).unwrap();
        view.tiles[i].visible = false;
        assert!(
            !air_orders(&view, true)
                .iter()
                .any(|o| matches!(o, Order::AirStrike { target: t, .. } if *t == target))
        );
    }

    #[test]
    fn air_offense_allows_rear_city_bomber_and_caps_peacetime_reserve() {
        // Rear city (0,8) is 12 hexes from enemy city (12,8) (outside Bomber range 8),
        // while front city (6,8) is 6 hexes away (inside Bomber range 8).
        let view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(0, 8), 6)
            .city(2, ME, off(6, 8), 6)
            .city(3, RIVAL, off(12, 8), 6)
            .build();
        let rear = view.cities[0].clone();
        // Legacy scorer (offense=false) refuses rear-city Bomber builds.
        assert_eq!(
            production_value_with_offense(&view, &rear, UnitKind::Bomber, 100, &[], false, false),
            0
        );
        // With air_offense enabled, the rear city builds Bombers to rebase to the front.
        assert!(
            production_value_with_offense(&view, &rear, UnitKind::Bomber, 100, &[], false, true)
                > 0
        );
    }

    #[test]
    fn air_offense_forward_rebases_idle_bomber_toward_front() {
        let view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(0, 8), 6)
            .city(2, ME, off(6, 8), 6)
            .city(3, RIVAL, off(14, 8), 6)
            .aircraft(30, UnitKind::Bomber, 1)
            .build();
        // Enemy city at (14,8) is 14 hexes from city 1 and 8 hexes from city 2 (and fogged or
        // out of strike range from city 1). Forward rebase moves the idle Bomber to city 2.
        let mut v_fog = view;
        for t in &mut v_fog.tiles {
            t.visible = false;
        }
        let orders = air_orders_with_offense(
            &v_fog,
            true,
            true,
            &[],
            100,
            true,
            false,
            true,
            FrontPolicy::default(),
        );
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::Rebase {
                    plane,
                    to
                } if *plane == UnitId(30) && *to == legatum_core::CityId(2)
            )),
            "expected idle Bomber to forward-rebase to city 2: {orders:?}"
        );
    }

    #[test]
    fn air_offense_upgrades_first_biplane_to_bomber_and_second_to_fighter() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 6)
            .aircraft(30, UnitKind::Biplane, 1)
            .aircraft(31, UnitKind::Biplane, 1)
            .gold(400)
            .build();
        view.economy.gold_per_turn.total = 50;
        for plane in &mut view.aircraft {
            plane.upgrade_cost = Some(120);
            plane.upgrade_options = vec![
                legatum_core::view::AircraftUpgradeOption {
                    via: UnitKind::Fighter,
                    to: UnitKind::Fighter,
                    cost: 120,
                },
                legatum_core::view::AircraftUpgradeOption {
                    via: UnitKind::Bomber,
                    to: UnitKind::Bomber,
                    cost: 120,
                },
            ];
        }

        // With air_offense (forward_rebase=true) and no enemy air threat, first Biplane upgrades
        // to Bomber and second upgrades to Fighter (default line) to escort it.
        let orders = air_orders_with_offense(
            &view,
            true,
            true,
            &[],
            100,
            true,
            false,
            true,
            FrontPolicy::default(),
        );
        assert_eq!(
            orders,
            vec![
                Order::UpgradeAircraft {
                    plane: UnitId(30),
                    to: Some(UnitKind::Bomber),
                },
                Order::UpgradeAircraft {
                    plane: UnitId(31),
                    to: None,
                },
            ]
        );

        // With air_offense off (forward_rebase=false), legacy default line (Fighter) is preserved.
        let legacy = air_orders_with_offense(
            &view,
            true,
            true,
            &[],
            100,
            true,
            false,
            false,
            FrontPolicy::default(),
        );
        assert_eq!(
            legacy,
            vec![
                Order::UpgradeAircraft {
                    plane: UnitId(30),
                    to: None,
                },
                Order::UpgradeAircraft {
                    plane: UnitId(31),
                    to: None,
                },
            ]
        );
    }

    #[test]
    fn mixed_fleet_bomber_upgrade_does_not_double_count_before_biplane_choice() {
        // Fleet starts tied at 1 Bomber (id 20) + 1 Fighter (id 25) + 1 Biplane (id 30).
        // When Bomber 20 upgrades in place to JetBomber before Biplane 30 acts, the fleet is
        // still tied (1 Bomber vs 1 Fighter), so Biplane 30 must still upgrade to Bomber.
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(5, 8), 6)
            .aircraft(20, UnitKind::Bomber, 1)
            .aircraft(25, UnitKind::Fighter, 1)
            .aircraft(30, UnitKind::Biplane, 1)
            .gold(600)
            .build();
        view.economy.gold_per_turn.total = 50;
        for plane in &mut view.aircraft {
            match plane.id {
                UnitId(20) => {
                    plane.upgrade_cost = Some(140);
                    plane.upgrade_options = vec![legatum_core::view::AircraftUpgradeOption {
                        via: UnitKind::JetBomber,
                        to: UnitKind::JetBomber,
                        cost: 140,
                    }];
                }
                UnitId(30) => {
                    plane.upgrade_cost = Some(180);
                    plane.upgrade_options = vec![
                        legatum_core::view::AircraftUpgradeOption {
                            via: UnitKind::Fighter,
                            to: UnitKind::JetFighter,
                            cost: 180,
                        },
                        legatum_core::view::AircraftUpgradeOption {
                            via: UnitKind::Bomber,
                            to: UnitKind::JetBomber,
                            cost: 180,
                        },
                    ];
                }
                _ => {}
            }
        }

        let orders = air_orders_with_offense(
            &view,
            true,
            true,
            &[],
            100,
            true,
            false,
            true,
            FrontPolicy::default(),
        );
        assert_eq!(
            orders,
            vec![
                Order::UpgradeAircraft {
                    plane: UnitId(20),
                    to: None,
                },
                Order::UpgradeAircraft {
                    plane: UnitId(30),
                    to: Some(UnitKind::Bomber),
                },
            ]
        );
    }

    #[test]
    fn air_offense_under_air_threat_alternates_for_no_gold_inca_and_stays_fighter_for_gold_factions()
     {
        let build_view = |faction: Faction| {
            let mut view = ViewBuilder::new(24, 16)
                .faction(faction)
                .city(1, ME, off(5, 8), 6)
                .city(2, RIVAL, off(14, 8), 5)
                .aircraft(30, UnitKind::Biplane, 1)
                .aircraft(31, UnitKind::Biplane, 1)
                .gold(400)
                .build();
            view.economy.gold_per_turn.total = 50;
            view.air_sightings.push(legatum_core::view::AirSighting {
                owner: RIVAL,
                kind: UnitKind::Biplane,
                city: legatum_core::CityId(2),
            });
            for plane in &mut view.aircraft {
                plane.upgrade_cost = Some(120);
                plane.upgrade_options = vec![
                    legatum_core::view::AircraftUpgradeOption {
                        via: UnitKind::Fighter,
                        to: UnitKind::Fighter,
                        cost: 120,
                    },
                    legatum_core::view::AircraftUpgradeOption {
                        via: UnitKind::Bomber,
                        to: UnitKind::Bomber,
                        cost: 120,
                    },
                ];
            }
            view
        };

        // For no_gold() factions (Inca under Mit'a, which cannot Gold-buy Bombers), under
        // threatened_by_air the 1st Biplane upgrades to Fighter (air defense) and the 2nd
        // upgrades to Bomber (counter-strike) since own_bombers (0) < own_fighters (1).
        let inca_view = build_view(Faction::Inca);
        let inca_orders = air_orders_with_offense(
            &inca_view,
            true,
            true,
            &[],
            100,
            true,
            false,
            true,
            FrontPolicy::default(),
        );
        assert_eq!(
            inca_orders,
            vec![
                Order::UpgradeAircraft {
                    plane: UnitId(30),
                    to: None,
                },
                Order::UpgradeAircraft {
                    plane: UnitId(31),
                    to: Some(UnitKind::Bomber),
                },
            ]
        );

        // Gold factions (e.g., Sparta) can still rush-buy Bombers with Gold, so under
        // threatened_by_air both Biplanes stay on the Fighter upgrade line.
        let sparta_view = build_view(Faction::Sparta);
        let sparta_orders = air_orders_with_offense(
            &sparta_view,
            true,
            true,
            &[],
            100,
            true,
            false,
            true,
            FrontPolicy::default(),
        );
        assert_eq!(
            sparta_orders,
            vec![
                Order::UpgradeAircraft {
                    plane: UnitId(30),
                    to: None,
                },
                Order::UpgradeAircraft {
                    plane: UnitId(31),
                    to: None,
                },
            ]
        );
    }

    #[test]
    fn normal_prebuilds_biplanes_before_air_power_with_higher_no_gold_cap() {
        let make = |faction| {
            ViewBuilder::new(24, 16)
                .faction(faction)
                .known_techs(&[legatum_core::TechId::Flight])
                .city(1, ME, off(5, 8), 6)
                .city(2, ME, off(5, 12), 6)
                .city(3, ME, off(8, 8), 6)
                .city(4, ME, off(8, 12), 6)
                .city(5, RIVAL, off(20, 8), 5)
                .build()
        };
        let inca = make(Faction::Inca);
        let sparta = make(Faction::Sparta);
        assert_eq!(
            production_value_with_offense(
                &inca,
                &inca.cities[0],
                UnitKind::Biplane,
                100,
                &[],
                true,
                true
            ),
            1800
        );
        assert_eq!(
            production_value_with_offense(
                &sparta,
                &sparta.cities[0],
                UnitKind::Biplane,
                100,
                &[],
                true,
                true
            ),
            1800
        );
        // Without `bomber_offense` (Very Easy/Easy), no peace Biplane pre-build occurs.
        assert_eq!(
            production_value_with_offense(
                &sparta,
                &sparta.cities[0],
                UnitKind::Biplane,
                100,
                &[],
                true,
                false
            ),
            0
        );
    }

    #[test]
    fn athens_prebuilds_biplanes_before_air_power_up_to_three_while_sparta_does_not() {
        let mut athens = ViewBuilder::new(24, 16)
            .faction(Faction::Athens)
            .known_techs(&[legatum_core::TechId::Flight])
            .city(1, ME, off(5, 8), 6)
            .city(2, ME, off(5, 12), 6)
            .city(3, ME, off(8, 8), 6)
            .city(4, ME, off(8, 12), 6)
            .city(5, RIVAL, off(20, 8), 5)
            .build();
        assert_eq!(
            production_value_with_offense(
                &athens,
                &athens.cities[0],
                UnitKind::Biplane,
                100,
                &[],
                true,
                true
            ),
            1800
        );
        athens = ViewBuilder::new(24, 16)
            .faction(Faction::Athens)
            .known_techs(&[legatum_core::TechId::Flight])
            .city(1, ME, off(5, 8), 6)
            .city(2, ME, off(5, 12), 6)
            .city(3, ME, off(8, 8), 6)
            .city(4, ME, off(8, 12), 6)
            .city(5, RIVAL, off(20, 8), 5)
            .aircraft(10, UnitKind::Biplane, 1)
            .aircraft(11, UnitKind::Biplane, 2)
            .aircraft(12, UnitKind::Biplane, 3)
            .build();
        assert_eq!(
            production_value_with_offense(
                &athens,
                &athens.cities[0],
                UnitKind::Biplane,
                100,
                &[],
                true,
                true
            ),
            0,
            "Athens peace Biplane pre-build caps at 3"
        );
    }

    #[test]
    fn bomber_split_upgrades_second_biplane_to_bomber_even_with_guard_upgrade_active() {
        let mut view = ViewBuilder::new(24, 16)
            .known_techs(&[
                legatum_core::TechId::Combustion,
                legatum_core::TechId::Flight,
                legatum_core::TechId::AirPower,
            ])
            .city(1, ME, off(5, 8), 6)
            .city(2, RIVAL, off(12, 8), 5)
            .era_of(RIVAL.0, data::era_index(legatum_core::TechId::AirPower))
            .aircraft(10, UnitKind::Biplane, 1)
            .aircraft(11, UnitKind::Biplane, 1)
            .build();
        view.economy.gold = 2_000;
        view.economy.gold_per_turn.total = 50;
        for plane in &mut view.aircraft {
            plane.upgrade_options = vec![
                legatum_core::view::AircraftUpgradeOption {
                    via: UnitKind::Fighter,
                    to: UnitKind::Fighter,
                    cost: 200,
                },
                legatum_core::view::AircraftUpgradeOption {
                    via: UnitKind::Bomber,
                    to: UnitKind::Bomber,
                    cost: 220,
                },
            ];
        }
        let policy = FrontPolicy {
            by_era: 2,
            upgrade: true,
            bomber_split: true,
            ..Default::default()
        };
        let orders =
            air_orders_with_offense(&view, true, false, &[], 100, true, true, true, policy);
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::UpgradeAircraft {
                    plane: UnitId(10),
                    to: None
                }
            )),
            "first Biplane becomes a Fighter for minimum guard: {orders:?}"
        );
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::UpgradeAircraft {
                    plane: UnitId(11),
                    to: Some(UnitKind::Bomber)
                }
            )),
            "second Biplane splits into a Bomber when bomber_split is active: {orders:?}"
        );
    }

    #[test]
    fn two_aircraft_do_not_rebase_into_occupied_front_city_until_kept_at_peace() {
        use legatum_core::diplomacy::RelationState;
        use legatum_core::game::{new_game, spawn_unit};
        use legatum_core::rules::air::base_new;
        use legatum_core::rules::cities::found_city;
        use legatum_core::{CityId, GameSetup, Hex, TeamId, Terrain, player_view, resolve_turn};

        let mut setup = GameSetup::all_ai(42);
        setup.legacy_all_war = false;
        setup.barbarians = false;
        setup.width = 30;
        setup.height = 16;
        setup.players.truncate(3);
        for (i, (player, faction)) in setup
            .players
            .iter_mut()
            .zip([Faction::India, Faction::Rome, Faction::Germany])
            .enumerate()
        {
            player.name = format!("P{i}");
            player.faction = faction;
            player.is_human = false;
            player.difficulty = legatum_core::AiDifficulty::Normal;
            player.team = TeamId(i as u8);
        }
        let mut state = new_game(&setup);
        state.cities.clear();
        state.units.clear();
        state.aircraft.clear();
        for tile in &mut state.map.tiles {
            tile.terrain = Terrain::Plains;
            tile.owner = None;
            tile.city = None;
            tile.ruin = false;
            tile.wonder = None;
            tile.landmark = None;
        }
        let (p0, p1, p2) = (PlayerId(0), PlayerId(1), PlayerId(2));
        for p in [p0, p1, p2] {
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                state.player_mut(p).techs.insert(t.id);
            }
            state.player_mut(p).gold = 2000;
            for i in 0..state.map.tiles.len() {
                state.player_mut(p).explored.set(i);
            }
        }
        let mut add_city = |owner: PlayerId, pos: Hex| -> CityId {
            let settler = spawn_unit(&mut state, owner, UnitKind::Settler, pos);
            found_city(&mut state, settler, &mut Vec::new()).expect("found city")
        };
        let home_pos = Hex::new(2, 8);
        let front_pos = Hex::new(11, 8);
        let p1_cap_pos = Hex::new(20, 4);
        let p2_city_pos = Hex::new(17, 8);
        let home = add_city(p0, home_pos);
        let front_city = add_city(p0, front_pos);
        let _p1_cap = add_city(p1, p1_cap_pos);
        let _p2_city = add_city(p2, p2_city_pos);
        // Mark `front_city` as captured from P1 (occupied) and garrisoned by P0.
        state.cities.get_mut(&front_city).unwrap().occupied_from = Some(p1);
        let _garrison = spawn_unit(&mut state, p0, UnitKind::Infantry, front_pos);
        // Spot P2's city and place an enemy garrison there so Bombers want to rebase to `front_city`.
        let _scout = spawn_unit(&mut state, p0, UnitKind::Scout, Hex::new(15, 8));
        let _enemy_unit = spawn_unit(&mut state, p2, UnitKind::Infantry, p2_city_pos);
        // Two aircraft in the rear hangar: one Bomber (value/forward rebase) and one Fighter (guard/front rebase).
        base_new(&mut state, home, UnitKind::Bomber);
        let bomber = state.aircraft.last().unwrap().id;
        base_new(&mut state, home, UnitKind::Fighter);
        let fighter = state.aircraft.last().unwrap().id;
        // Meet everyone and put P0 at War with both P1 and P2.
        if let Some(d) = state.diplomacy.as_mut() {
            d.meet_all(&[TeamId(0), TeamId(1), TeamId(2)]);
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(1)) || r.between(TeamId(0), TeamId(2)) {
                    r.state = RelationState::War;
                    r.effective_turn = 1;
                    r.war_id = Some(if r.between(TeamId(0), TeamId(1)) {
                        1
                    } else {
                        2
                    });
                    r.declarers = vec![TeamId(0)];
                }
            }
        }
        state.turn = 20;
        let policy = FrontPolicy {
            by_era: 2,
            rebase: true,
            ..Default::default()
        };

        // Turn 20: `front_city` is occupied, so core refuses rebasing into it and AI emits no rebase there.
        let view = player_view(&state, p0);
        let front_view = view.cities.iter().find(|c| c.id == front_city).unwrap();
        assert_eq!(front_view.occupied_from, Some(p1));
        assert_eq!(front_view.occupation_lock, Some(p1));
        assert!(
            !legatum_core::validate_orders(
                &state,
                p0,
                &[Order::Rebase {
                    plane: bomber,
                    to: front_city,
                }],
            )
            .is_empty(),
            "core must refuse rebasing into an occupied city"
        );
        let orders = air_orders_with_offense(
            &view,
            true,
            true,
            &[],
            100,
            true,
            true,
            true,
            policy.clone(),
        );
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::Rebase { to, .. } if *to == front_city)),
            "neither aircraft may rebase into occupied front city: {orders:?}"
        );
        assert!(
            legatum_core::validate_orders(&state, p0, &orders).is_empty(),
            "all emitted air orders must be valid while front city is occupied: {orders:?}"
        );

        // Settle Peace between P0 and P1 with P0 keeping `front_city`.
        let propose = Order::ProposeSettlement {
            to: TeamId(1),
            cities: vec![front_city],
            impose: false,
            concession: None,
        };
        assert!(
            legatum_core::validate_orders(&state, p0, std::slice::from_ref(&propose)).is_empty()
        );
        let (state_offered, _) = resolve_turn(&state, &BTreeMap::from([(p0, vec![propose])]));
        let proposal_id = state_offered
            .diplomacy
            .as_ref()
            .unwrap()
            .proposals
            .iter()
            .find(|p| p.from == TeamId(0) && p.to == TeamId(1))
            .expect("settlement proposal")
            .id;
        let accept = Order::RespondToProposal {
            proposal: proposal_id,
            accept: true,
            explanation: None,
        };
        assert!(
            legatum_core::validate_orders(&state_offered, p1, std::slice::from_ref(&accept))
                .is_empty()
        );
        let (state_peace, _) = resolve_turn(&state_offered, &BTreeMap::from([(p1, vec![accept])]));
        assert_eq!(state_peace.cities[&front_city].owner, p0);
        assert_eq!(state_peace.cities[&front_city].occupied_from, None);

        // Next turn: now kept at Peace, `front_city` becomes an eligible base for both aircraft.
        let peace_view = player_view(&state_peace, p0);
        let kept_view = peace_view
            .cities
            .iter()
            .find(|c| c.id == front_city)
            .unwrap();
        assert_eq!(kept_view.occupied_from, None);
        assert_eq!(kept_view.occupation_lock, None);
        let next_orders =
            air_orders_with_offense(&peace_view, true, true, &[], 100, true, true, true, policy);
        assert!(
            next_orders.contains(&Order::Rebase {
                plane: bomber,
                to: front_city,
            }),
            "Bomber should rebase into kept front city: {next_orders:?}"
        );
        assert!(
            next_orders.contains(&Order::Rebase {
                plane: fighter,
                to: front_city,
            }),
            "Fighter should rebase into kept front city: {next_orders:?}"
        );
        assert!(
            legatum_core::validate_orders(&state_peace, p0, &next_orders).is_empty(),
            "post-peace rebase orders must validate cleanly: {next_orders:?}"
        );
        let (after_rebase, _) = resolve_turn(&state_peace, &BTreeMap::from([(p0, next_orders)]));
        for plane in [bomber, fighter] {
            assert_eq!(
                after_rebase
                    .aircraft
                    .iter()
                    .find(|a| a.id == plane)
                    .map(|a| a.city),
                Some(front_city),
                "aircraft {plane:?} should arrive in kept city {front_city:?}"
            );
        }
    }

    #[test]
    fn forward_rebase_and_evacuation_skip_occupied_cities() {
        use legatum_core::CityId;
        let mut view = ViewBuilder::new(40, 16)
            .faction(Faction::India)
            .city(1, ME, off(2, 8), 3)
            .city(2, ME, off(12, 8), 3)
            .city(3, ME, off(8, 8), 3)
            .city(4, RIVAL, off(30, 8), 3)
            .aircraft(30, UnitKind::Bomber, 1)
            .aircraft(31, UnitKind::Bomber, 1)
            .build();
        assert!(view.at_war(ME, RIVAL));
        // City 2 is closer to RIVAL than city 3, but occupied.
        view.cities[1].occupied_from = Some(RIVAL);
        view.cities[1].occupation_lock = Some(RIVAL);
        let orders = air_orders_with_offense(
            &view,
            true,
            true,
            &[],
            100,
            true,
            true,
            true,
            FrontPolicy::default(),
        );
        assert_eq!(
            orders,
            vec![
                Order::Rebase {
                    plane: UnitId(30),
                    to: CityId(3),
                },
                Order::Rebase {
                    plane: UnitId(31),
                    to: CityId(3),
                },
            ],
            "idle forward-staging Bombers must skip occupied city 2 and use unoccupied city 3"
        );

        // Evacuation from an endangered base skips occupied city 2, then uses it once cleared.
        let mut evac = ViewBuilder::new(40, 16)
            .faction(Faction::India)
            .city(1, ME, off(2, 8), 3)
            .city(2, ME, off(12, 8), 3)
            .city(4, RIVAL, off(18, 8), 3)
            .unit(9, RIVAL, UnitKind::Spearman, off(3, 8))
            .aircraft(30, UnitKind::Bomber, 1)
            .build();
        assert!(evac.at_war(ME, RIVAL));
        evac.cities[0].hp = 40;
        evac.cities[1].occupied_from = Some(RIVAL);
        evac.cities[1].occupation_lock = Some(RIVAL);
        let evac_orders = air_orders_with_offense(
            &evac,
            true,
            true,
            &[],
            100,
            true,
            true,
            true,
            FrontPolicy::default(),
        );
        assert!(
            !evac_orders
                .iter()
                .any(|o| matches!(o, Order::Rebase { to: CityId(2), .. })),
            "evacuating aircraft must not rebase into occupied city 2: {evac_orders:?}"
        );

        // Once city 2 is no longer occupied, the endangered Bomber evacuates there.
        evac.cities[1].occupied_from = None;
        evac.cities[1].occupation_lock = None;
        let evac_after_peace = air_orders_with_offense(
            &evac,
            true,
            true,
            &[],
            100,
            true,
            true,
            true,
            FrontPolicy::default(),
        );
        assert!(
            evac_after_peace.contains(&Order::Rebase {
                plane: UnitId(30),
                to: CityId(2),
            }),
            "endangered Bomber must evacuate to city 2 once unoccupied: {evac_after_peace:?}"
        );

        // A city finishing razing this turn (population <= 1) is also refused as a rebase base.
        evac.cities[1].razing = true;
        evac.cities[1].population = 1;
        let evac_razing = air_orders_with_offense(
            &evac,
            true,
            true,
            &[],
            100,
            true,
            true,
            true,
            FrontPolicy::default(),
        );
        assert!(
            !evac_razing
                .iter()
                .any(|o| matches!(o, Order::Rebase { to: CityId(2), .. })),
            "evacuating aircraft must not rebase into a city finishing razing: {evac_razing:?}"
        );
    }
}

#[cfg(test)]
mod japan_regressions;
