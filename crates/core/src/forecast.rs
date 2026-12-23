//! Battle forecasts from a PlayerView, using the same combat math as resolution.

mod assault;
mod cities;
mod combined;

pub use assault::{
    AlongsideAttack, AssaultGarrison, AssaultShare, AssaultSupporter, CityAssaultForecast,
    forecast_city_assault, forecast_city_assault_supported,
};
pub(crate) use cities::forecast_cities;
pub use cities::{BankruptcyForecast, DisbandForecast, ProductionStall};
pub use combined::{
    CombinedAttackInput, CombinedAttackKind, CombinedAttacker, CombinedCityFire,
    CombinedUnitForecast, forecast_combined_attack, forecast_combined_attack_with_departing,
};

use crate::combat;
use crate::data;
use crate::experiments::FactionRule;
use crate::hex::Hex;
use crate::kind_set::KindSet;
use crate::los;
use crate::types::*;
use crate::view::PlayerView;
use serde::{Deserialize, Serialize};

/// A queued free-action veteran promotion to project onto a player's `PlayerView` before running
/// combat forecasts, matching turn resolution where `Order::PromoteUnit` applies first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingPromotion {
    pub unit: UnitId,
    pub perk: VeteranPerk,
}

/// Apply valid queued `Order::PromoteUnit` choices onto `view.me`'s own units and aircraft in `view`
/// (adding the perk and any movement bonus; promotion healing already applies on level-up).
pub fn project_promotions_on_view(view: &mut PlayerView, pending: &[PendingPromotion]) {
    let mut seen = std::collections::BTreeSet::new();
    for p in pending {
        if !seen.insert(p.unit) {
            continue;
        }
        let me = view.me;
        if let Some(a) = view
            .aircraft
            .iter_mut()
            .find(|a| a.id == p.unit && a.owner == me)
        {
            if a.promotion_choices.is_some_and(|c| c.contains(&p.perk)) {
                a.promotions.push(p.perk);
                a.promotion_choices = None;
            }
            continue;
        }
        let Some(u) = view
            .units
            .iter_mut()
            .find(|u| u.id == p.unit && u.owner == view.me)
        else {
            continue;
        };
        let Some(choices) = u.promotion_choices else {
            continue;
        };
        if !choices.contains(&p.perk) {
            continue;
        }
        u.promotions.push(p.perk);
        let move_delta = crate::rules::promotion::movement_bonus(&[p.perk]);
        u.max_moves += move_delta;
        u.moves_left += move_delta;
        u.promotion_choices = None;
    }
}

/// Project the viewer's War declarations queued this turn onto `view` before running combat
/// forecasts (#2099): a declaration on a team at plain Peace is a surprise war that opens before
/// the ranged phase (`diplomacy::surprise_war`), so this turn's attacks on that team are real.
/// `declared` lists the teams the queued declarations put at War with the viewer at once (the
/// target and the allies who defend it). A relation that is not a surprise war (a guaranteed
/// Peace, an Alliance, or already at War) is left as it is.
pub fn project_wars_on_view(view: &mut PlayerView, declared: &[TeamId]) {
    let (me, turn) = (view.team, view.turn);
    for r in &mut view.diplomacy.relations {
        if declared.iter().any(|t| *t != me && r.between(me, *t))
            && crate::diplomacy::surprise_war(r, turn)
        {
            r.state = crate::diplomacy::RelationState::War;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleForecast {
    pub attacker_strength: Breakdown,
    pub defender_strength: Breakdown,
    /// Chance (0-100) the defender is destroyed (or a city drops to 0 HP) in this attack.
    pub win_chance: u32,
    /// Chance (0-100) the attacker is destroyed.
    pub loss_chance: u32,
    pub expected_damage_to_attacker: i32,
    pub expected_damage_to_defender: i32,
    pub attacker_hp: i32,
    pub defender_hp: i32,
    /// A ranged attack: the attacker takes no damage.
    pub ranged: bool,
    /// Cities fire back: the city being attacked will shoot this turn if it has Walls and the
    /// attacker starts within two tiles of it. Omitted when it can't (no Walls, out of range, the
    /// city is at 0 HP, or city strike is off).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city_strike: Option<CityStrikeForecast>,
    /// The known garrison of the attacked enemy city (`combat::city_tile_defender`). While the
    /// city has HP it absorbs the attack and the garrison is safe (`shielded`); at 0 HP the
    /// garrison is the defender above, and a melee win against it captures the city. Omitted
    /// when the target is not a city or no garrison is visible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garrison: Option<GarrisonForecast>,
    /// Gold a Celtic attacker takes by capturing this city: 60 per population, nothing else
    /// (`economy::celts_sack_gold`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sack_gold: Option<i32>,
    /// What the city's Walls do to this attack. Omitted when the target is not a walled city.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walls: Option<WallsForecast>,
    /// The attacker's own share of its normal damage to the city's HP, before Walls, when it is
    /// not all of it (`data::city_hp_damage_percent`: a Biplane deals half). Omitted otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city_hp_percent: Option<i32>,
    /// An air strike on a city with an Air Defence: the strike will be met and will not land
    /// (`rules::air`). Omitted for every other attack, and for a Stealth Bomber, which passes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air_defence: Option<AirDefenceForecast>,
    /// What a shot or strike does to what has no defence left (rules 141, `rules::bombard`): a
    /// hostile city seen at 0 HP with no garrison loses population, or an empty barbarian camp
    /// is destroyed. Omitted for every other attack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bombard: Option<BombardForecast>,
    /// Overkill carried over (rules 147, `rules::bombard`): this air strike kills the visible
    /// garrison of a city at 0 HP with damage to spare, so it also kills population as if the
    /// city stood empty (the city is destroyed by the strike that kills its last). Counted alone:
    /// another strike that kills the garrison first leaves this one the same result. Omitted for
    /// every other attack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spill: Option<BombardForecast>,
}

/// A bombarding hit (rules 141): one population killed per hit, the city destroyed by the hit
/// that kills its last; an empty camp destroyed outright. No XP, no Gold. A ground shot at an
/// empty city still waits for a defender who slips in that turn (`rules::battle::HeldShot`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BombardForecast {
    /// The city's population before the hit (0 for a camp).
    pub population: i32,
    /// Population the hit kills.
    pub population_lost: i32,
    /// The hit destroys the city (its last population) or the camp.
    pub destroys: bool,
    /// The target is an empty barbarian camp.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub camp: bool,
}

impl BombardForecast {
    fn city(population: i32) -> Self {
        let lost = crate::rules::bombard::POPULATION_PER_HIT.min(population.max(0));
        BombardForecast {
            population,
            population_lost: lost,
            destroys: population - lost <= 0,
            camp: false,
        }
    }
}

/// What an Air Defence does to one air strike on its city: it takes a Fighter's place in the duel
/// (`rules::air::AIR_DEFENCE_INTERCEPTOR`), so the strike does not land and the aircraft takes
/// the duel's damage. The Air Defence itself takes none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AirDefenceForecast {
    /// The interceptor's strength (a Jet Fighter's, standing in the city).
    pub interceptor_strength: i32,
    /// The striking aircraft's strength in the duel.
    pub striker_strength: i32,
    /// What each strength is made of. Left out by an online host on an older build.
    #[serde(default)]
    pub interceptor_parts: Vec<(String, i32)>,
    #[serde(default)]
    pub striker_parts: Vec<(String, i32)>,
    /// Average damage the duel does to the striking aircraft.
    pub expected_damage_to_attacker: i32,
    /// Chance (0-100) the duel destroys the striking aircraft.
    pub loss_chance: u32,
}

/// What Walls do to one attack on a city (`combat::wall_damage_percent`, `combat::city_hit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallsForecast {
    /// The city's Walls level, I through IX.
    pub tier: u8,
    /// The siege tier of the attacker (`data::siege_cover`), 0 when it has no Siege.
    pub covered: u8,
    /// The attacker has Siege built in (an Industrial or later land unit, `data::built_in_siege`):
    /// it covers levels through its own era tier.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub built_in: bool,
    /// Percent of its normal damage the attack deals to the Walls bar.
    pub percent: i32,
    /// The Walls bar before the attack, and its full size at this level.
    #[serde(default)]
    pub hp: i32,
    #[serde(default)]
    pub max_hp: i32,
    /// Average damage the attack does to the bar (included in `expected_damage_to_defender`).
    #[serde(default)]
    pub expected_damage: i32,
    /// Chance (0-100) this attack breaks the Walls (the bar reaches 0 and they are destroyed).
    #[serde(default)]
    pub break_chance: u32,
}

/// A visible garrison in the attacked city.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GarrisonForecast {
    pub unit: UnitId,
    pub owner: PlayerId,
    pub kind: UnitKind,
    pub hp: i32,
    /// The city has HP left: it takes this attack and the garrison takes no damage.
    pub shielded: bool,
}

/// The city's automatic shot in the ranged phase (`rules::battle::resolve_ranged`), at a neutral
/// roll. Each city fires once, at the visible hostile military unit within two tiles with the
/// lowest HP, so the shot may go to a weaker unit instead of the attacker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityStrikeForecast {
    pub city: CityId,
    /// The city's strength (its defense breakdown).
    pub city_strength: Breakdown,
    /// The attacker's defense where it stands now (terrain, fortification, promotion, wounds).
    pub attacker_defense: Breakdown,
    /// The shot's damage (combat has no roll since rules 103).
    pub damage: i32,
}

impl CityStrikeForecast {
    /// Exact integer mean of capped damage over the engine's rolls, not the neutral roll.
    pub fn expected_damage(&self, hp: i32) -> i32 {
        (combat::ROLL_MIN..=combat::ROLL_MAX)
            .map(|roll| self.damage_at_roll(roll).min(hp.max(0)))
            .sum::<i32>()
            / (combat::ROLL_MAX - combat::ROLL_MIN + 1)
    }

    pub fn damage_at_roll(&self, roll: i32) -> i32 {
        combat::damage(self.city_strength.total, self.attacker_defense.total, roll)
    }
}

/// Potential city fire at a military unit's proposed tile, from public information only.
/// Moving loses fortification. This does not claim the unit will be selected: each city
/// shoots once at the lowest (HP, ID), before movement. Callers evaluating arrivals are
/// budgeting the following ranged phase, not inventing a shot during movement.
pub fn forecast_city_strike(
    view: &PlayerView,
    city: &crate::view::CityView,
    unit: &crate::view::UnitView,
    pos: Hex,
) -> Option<CityStrikeForecast> {
    forecast_city_strike_inner::<true>(view, city, unit, pos)
}

/// Like [`forecast_city_strike`], leaving `Breakdown::parts` empty to avoid String/Vec
/// allocations in AI scoring while computing identical `total` and `damage`.
pub fn forecast_city_strike_quiet(
    view: &PlayerView,
    city: &crate::view::CityView,
    unit: &crate::view::UnitView,
    pos: Hex,
) -> Option<CityStrikeForecast> {
    forecast_city_strike_inner::<false>(view, city, unit, pos)
}

fn forecast_city_strike_inner<const PARTS: bool>(
    view: &PlayerView,
    city: &crate::view::CityView,
    unit: &crate::view::UnitView,
    pos: Hex,
) -> Option<CityStrikeForecast> {
    if !unit.military
        || !(1..=2).contains(&city.pos.distance(pos))
        || !city_fires(city)
        || !view.is_threat(city.owner, unit.owner)
    {
        return None;
    }
    let terrain = view.tile(pos)?.terrain.unwrap_or(Terrain::Plains);
    let off = view.rule_experiments.faction_rules_off;
    let unit_faction = view.faction_of(unit.owner);
    let unit_made_by = view.made_by(unit);
    let fortify = if pos == unit.pos { unit.fortify } else { 0 };
    let is_cossack = crate::data::is_cossack_rules(off, unit_made_by, unit.kind);
    let homeland = is_cossack && view_in_or_adjacent_own_territory(view, unit.owner, pos);

    let (city_strength, attacker_defense) = if PARTS {
        let city_strength = combat::city_defense_for_rules(
            view.rule_experiments,
            view.faction_of(city.owner),
            city.population,
            city.walls,
            city.fort_tier(),
            city.hp,
            view.era_of(city.owner),
        );
        let mut attacker_defense = combat::unit_defense_strength_for_rules(
            off,
            unit_faction,
            unit_made_by,
            unit.kind,
            unit.hp,
            terrain,
            fortify,
            unit.level,
        );
        if !unit.promotions.is_empty() {
            combat::add_defense_perk_bonuses(
                &mut attacker_defense,
                off,
                unit_faction,
                unit_made_by,
                unit.kind,
                &unit.promotions,
                terrain,
                view.cities.iter().any(|c| c.pos == pos),
            );
        }
        if pos == unit.pos {
            combat::add_phalanx_rules(
                &mut attacker_defense,
                off,
                unit_made_by,
                unit.kind,
                phalanx_neighbour(view, unit),
            );
        }
        if homeland {
            combat::add_cossack_homeland_bonus_rules(
                &mut attacker_defense,
                off,
                unit_faction,
                unit_made_by,
                unit.kind,
                true,
            );
        }
        crate::resources::add_unsupplied(
            &mut attacker_defense,
            unit_made_by,
            unit.kind,
            false,
            unit.unsupplied,
        );
        (city_strength, attacker_defense)
    } else {
        let city_total = combat::city_defense_vs_total(
            view.rule_experiments,
            view.faction_of(city.owner),
            city.population,
            u8::from(city.walls) + city.fort_tier(),
            0,
            city.hp,
            view.era_of(city.owner),
        );
        let mut def_total = combat::unit_defense_total_rules(
            off,
            unit_faction,
            unit_made_by,
            unit.kind,
            unit.hp,
            terrain,
            fortify,
            unit.level,
        );
        if !unit.promotions.is_empty() {
            let base =
                crate::data::unit_stats_made_by_rules(off, unit_faction, unit_made_by, unit.kind)
                    .strength;
            let in_city = view.cities.iter().any(|c| c.pos == pos);
            for (_, bonus) in crate::rules::promotion::defense_perk_bonuses(
                base,
                &unit.promotions,
                terrain,
                in_city,
            ) {
                def_total = def_total.saturating_add(bonus);
            }
        }
        if pos == unit.pos
            && phalanx_neighbour(view, unit)
            && crate::data::is_hoplite_rules(off, unit_made_by, unit.kind)
        {
            def_total = def_total.saturating_add(crate::data::HOPLITE_PHALANX_STRENGTH);
        }
        if homeland {
            def_total = def_total.saturating_add(combat::cossack_homeland_bonus_rules(
                off,
                unit_faction,
                unit_made_by,
                unit.kind,
                true,
            ));
        }
        if unit.unsupplied.is_some() {
            let base = crate::data::unit_stats_for(unit_made_by, unit.kind).strength;
            def_total = def_total.saturating_sub(crate::resources::unsupplied_penalty(base));
        }
        (
            Breakdown {
                total: city_total,
                parts: Vec::new(),
            },
            Breakdown {
                total: def_total,
                parts: Vec::new(),
            },
        )
    };
    Some(CityStrikeForecast {
        city: city.id,
        damage: combat::damage(city_strength.total, attacker_defense.total, 100),
        city_strength,
        attacker_defense,
    })
}

/// Whether another Spartan Hoplite of `u`'s empire stands next to it among the units the viewer
/// can see (`rules::battle::has_phalanx_neighbour` on the view). A hidden neighbour is not counted.
fn phalanx_neighbour(view: &PlayerView, u: &crate::view::UnitView) -> bool {
    let off = view.rule_experiments.faction_rules_off;
    crate::data::is_hoplite_rules(off, view.made_by(u), u.kind)
        && u.pos.neighbors().into_iter().any(|h| {
            view.units.iter().any(|o| {
                o.pos == h
                    && o.id != u.id
                    && o.owner == u.owner
                    && crate::data::is_hoplite_rules(off, view.made_by(o), o.kind)
            })
        })
}

/// Whether `pos` is in `owner`'s territory or adjacent to a tile owned by `owner` in the view.
pub(crate) fn view_in_or_adjacent_own_territory(
    view: &PlayerView,
    owner: PlayerId,
    pos: Hex,
) -> bool {
    view.tile(pos).is_some_and(|t| t.owner == Some(owner))
        || pos
            .neighbors()
            .into_iter()
            .any(|h| view.tile(h).is_some_and(|t| t.owner == Some(owner)))
}

/// Whether a known city fires in the ranged phase: it has Walls (any tier) and HP left
/// (`combat::city_can_fire`). Walls are public, so every viewer knows which cities shoot.
pub fn city_fires(city: &crate::view::CityView) -> bool {
    combat::city_can_fire(city.walls, city.hp)
}

/// The city's target among known units. Unknown enemies cannot be relied on to absorb fire.
/// City vision covers its two-tile firing radius; ties match resolution's unit ID order.
pub fn city_strike_target(view: &PlayerView, city: &crate::view::CityView) -> Option<UnitId> {
    if !city_fires(city) {
        return None;
    }
    view.units
        .iter()
        .filter(|u| {
            u.military
                && u.hp > 0
                && (1..=2).contains(&city.pos.distance(u.pos))
                && view.is_threat(city.owner, u.owner)
        })
        .min_by_key(|u| (u.hp, u.id))
        .map(|u| u.id)
}

/// What an attack by the viewer on `target` damages when an enemy city stands there, as the
/// viewer knows it (`combat::city_tile_defender` on the city's HP and its visible garrison):
/// `City` while the city has HP (its garrison is safe) or has no visible garrison, `Garrison`
/// once it is at 0 HP. None when no known enemy city is on the tile. AI scoring that values a
/// shot or a melee attack on a city tile should ask this rather than look for a unit there.
pub fn city_attack_target(view: &PlayerView, target: Hex) -> Option<combat::CityTileDefender> {
    let city = view
        .cities
        .iter()
        .find(|c| c.pos == target && is_enemy(view, c.owner))?;
    let garrisoned = view
        .units
        .iter()
        .any(|u| u.pos == target && u.military && is_enemy(view, u.owner));
    Some(combat::city_tile_defender(city.hp, garrisoned))
}

/// Who defends the target hex, as the viewer knows it.
enum Defender {
    Unit {
        owner: PlayerId,
        faction: Faction,
        made_by: Faction,
        kind: UnitKind,
        hp: i32,
        fortify: i32,
        level: u8,
    },
    City {
        faction: Faction,
        population: i32,
        walls: bool,
        fort: u8,
        hp: i32,
        /// What is left of its Walls bar (`CityView::walls_hp`).
        walls_hp: i32,
        era: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackMode {
    /// Combat after a MoveUnit order reaches the target.
    Melee,
    /// Combat from a RangedAttack order, requiring a target within range.
    Ranged,
}

fn is_enemy(view: &PlayerView, owner: PlayerId) -> bool {
    view.at_war(view.me, owner)
}

/// Forecast `attacker` attacking whatever is at `target`. None if there is nothing to attack.
///
/// The attacker must be one of the viewer's own military units. On an enemy city's tile the
/// defender is the city while it has HP (its garrison is safe, reported in `garrison`), else its
/// visible garrison (`combat::city_tile_defender`); elsewhere the visible enemy military unit. A unit with a ranged attack and the target within range attacks at range and takes no
/// damage; otherwise the attack is melee and both sides take damage.
/// Use [`forecast_attack_mode`] to match a specific order instead of this ranged-first default.
///
/// Combat has no roll (rules 103), so the forecast is exact: each chance is 0 or 100, and the
/// expected damage is the damage actually dealt (capped at the side's current HP).
pub fn forecast_attack(view: &PlayerView, attacker: UnitId, target: Hex) -> Option<BattleForecast> {
    let att = view.units.iter().find(|u| u.id == attacker)?;
    let mode = if att.ranged > 0
        && view.tile(att.pos).and_then(|t| t.terrain) != Some(Terrain::Coast)
        && (crate::data::has_unlimited_air_range(att.kind) || att.pos.distance(target) <= att.range)
        && los::ranged_clear_with_tech(
            att.kind,
            view.research.known.contains(&TechId::Steel),
            view.cities
                .iter()
                .any(|c| c.owner == att.owner && c.pos == att.pos && c.walls),
            att.pos,
            target,
            |h| view.tile(h).and_then(|t| t.terrain),
        ) {
        AttackMode::Ranged
    } else {
        AttackMode::Melee
    };
    forecast_attack_mode(view, attacker, target, mode)
}

/// Forecast an aircraft's strike (`Order::AirStrike`): the same combat math as a ranged shot, from
/// its city's tile, with the aircraft's own strike strength and range (a Bomber's, or a Fighter's
/// shorter one with no city bonus). `None` when the aircraft is not the viewer's or the target is
/// out of its range or has nothing to hit. A Fighter's interception is not predicted: rival hangars
/// are hidden.
pub fn forecast_air_strike(
    view: &PlayerView,
    plane: UnitId,
    target: Hex,
) -> Option<BattleForecast> {
    let temporary = aircraft_strike_unit(view, plane, target)?;
    let mut with_plane = view.clone();
    let mut units = view.units.to_vec();
    units.push(temporary.clone());
    with_plane.units = units.into();
    let mut forecast = forecast_attack_mode(&with_plane, plane, target, AttackMode::Ranged)?;
    forecast.air_defence = air_defence_forecast(view, &temporary, target);
    forecast.spill = spill_forecast(view, &forecast, target);
    Some(forecast)
}

/// The viewer's aircraft `plane` as the temporary unit that strikes `target` from its city, as
/// resolution stands it in (`rules::air::ghost`). `None` when it is not the viewer's, has no
/// strike, or `target` is out of its range.
pub(crate) fn aircraft_strike_unit(
    view: &PlayerView,
    plane: UnitId,
    target: Hex,
) -> Option<crate::view::UnitView> {
    let a = view
        .aircraft
        .iter()
        .find(|a| a.id == plane && a.owner == view.me)?;
    let city = view
        .cities
        .iter()
        .find(|c| c.id == a.city && c.owner == view.me)?;
    let faction = view.faction_of(view.me);
    let stats = crate::data::unit_stats_for(faction, a.kind);
    let dist = city.pos.distance(target);
    if stats.ranged <= 0
        || dist < 1
        || (!crate::data::has_unlimited_air_range(a.kind) && dist > stats.range)
    {
        return None;
    }
    // The plane as a temporary unit standing in its city, as resolution does.
    Some(crate::view::UnitView {
        id: a.id,
        owner: a.owner,
        kind: a.kind,
        pos: city.pos,
        hp: a.hp,
        moves_left: 1,
        max_moves: 1,
        goto: None,
        path: Vec::new(),
        automation: None,
        campaign: None,
        prepared: false,
        standing_order: None,
        needs_orders: false,
        attack_target: None,
        fortify: 0,
        created_turn: None,
        strength: stats.strength,
        ranged: stats.ranged,
        range: stats.range,
        military: true,
        level: a.level,
        xp: None,
        xp_next: None,
        promotions: a.promotions.clone(),
        name: None,
        record: Default::default(),
        promotion_choices: None,
        occupation_lock: None,
        upgrade_cost: None,
        upgrade_to: None,
        upgrade_steps: Vec::new(),
        upgrade_breakdown: None,
        upgrade_need: None,
        unsupplied: a.unsupplied,
        unsupplied_loss: a
            .unsupplied
            .map(|_| crate::resources::unsupplied_penalty(stats.ranged)),
        upgrade_supply_blocker: None,
        upgrade_held_back: None,
        siege: false,
        siege_offer: None,
        sight: None,
        resting_heal: None,
        disband_saves: None,
        pillage: None,
    })
}

/// Rules 147: an air strike whose damage outlasts the visible garrison of a fallen city kills
/// population too (`rules::battle::Carry::spill`). Combat has no roll, so this is exact for the
/// strike alone.
fn spill_forecast(view: &PlayerView, f: &BattleForecast, target: Hex) -> Option<BombardForecast> {
    let g = f.garrison.as_ref().filter(|g| !g.shielded)?;
    let city = view
        .cities
        .iter()
        .find(|c| c.pos == target && c.hp <= 0 && is_enemy(view, c.owner))?;
    let damage = combat::damage(
        f.attacker_strength.total,
        f.defender_strength.total,
        combat::ROLL_MIN,
    );
    (damage > g.hp).then(|| BombardForecast::city(city.population))
}

/// The Air Defence duel an aircraft's strike on `target` would meet, if a visible enemy city
/// there has one and the aircraft is not a Stealth Bomber (`rules::air::air_defence_at`).
fn air_defence_forecast(
    view: &PlayerView,
    plane: &crate::view::UnitView,
    target: Hex,
) -> Option<AirDefenceForecast> {
    if plane.kind == UnitKind::StealthBomber {
        return None;
    }
    let city = view
        .cities
        .iter()
        .find(|c| c.pos == target && c.has_air_defence && is_enemy(view, c.owner))?;
    let off = view.rule_experiments.faction_rules_off;
    let interceptor = crate::rules::air::AIR_DEFENCE_INTERCEPTOR;
    let faction = view.faction_of(city.owner);
    let mut striker = combat::attack_strength_rules(
        off,
        view.faction_of(plane.owner),
        view.made_by(plane),
        plane.kind,
        plane.hp,
        plane.level,
        false,
        false,
        false,
        plane.unsupplied,
        false,
    );
    combat::add_attack_perk_bonuses(
        &mut striker,
        off,
        view.faction_of(plane.owner),
        view.made_by(plane),
        plane.kind,
        &plane.promotions,
        false,
        false,
        false,
    );
    combat::add_fight_class_bonus_rules(
        &mut striker,
        off,
        view.made_by(plane),
        plane.kind,
        interceptor,
        true,
        false,
    );
    let terrain = view
        .tile(target)
        .and_then(|t| t.terrain)
        .unwrap_or(Terrain::Grassland);
    let mut defender = combat::unit_defense_strength_for_rules(
        off,
        faction,
        faction,
        interceptor,
        crate::data::UNIT_HP,
        terrain,
        0,
        0,
    );
    combat::add_fight_class_bonus_rules(
        &mut defender,
        off,
        faction,
        interceptor,
        plane.kind,
        false,
        false,
    );
    let odds = primitive_odds(
        striker.total,
        defender.total,
        plane.hp,
        crate::data::UNIT_HP,
        true,
        100,
    );
    Some(AirDefenceForecast {
        interceptor_strength: defender.total,
        striker_strength: striker.total,
        interceptor_parts: defender.parts,
        striker_parts: striker.parts,
        expected_damage_to_attacker: odds.exp_to_atk,
        loss_chance: odds.loss,
    })
}

/// Whether the viewer's own unit `att` can fire at `target` from where it stands, by the
/// shooter-side checks resolution makes (`rules::battle::ranged_reach`): not in closed foreign
/// territory, not embarked, a ranged attack, in range and a clear line of sight. It ignores what
/// stands on `target`, so a shot at a rival declared on this same turn still counts.
pub fn ranged_shot_clear(view: &PlayerView, att: &crate::view::UnitView, target: Hex) -> bool {
    let Some(tile) = view.tile(att.pos) else {
        return false;
    };
    view.passage_allowed(att.owner, att.kind, tile.owner)
        && att.pos != target
        && att.ranged > 0
        && (crate::data::unit_class(att.kind) == Some(crate::UnitClass::Air)
            || tile.terrain != Some(Terrain::Coast))
        && (crate::data::has_unlimited_air_range(att.kind) || att.pos.distance(target) <= att.range)
        && los::ranged_clear_with_tech(
            att.kind,
            view.research.known.contains(&TechId::Steel),
            view.cities
                .iter()
                .any(|c| c.owner == att.owner && c.pos == att.pos && c.walls),
            att.pos,
            target,
            |h| view.tile(h).and_then(|t| t.terrain),
        )
}

/// Forecast the specified attack mode using only the player's view and the same combat math
/// as resolution. Melee assumes the unit reaches the target; it does not predict pathfinding or
/// simultaneous moves. Ranged returns None if the unit cannot shoot the target at this distance.
/// Both modes return None when the attacker is in closed foreign territory.
/// Defender selection and exact roll averages are the same as [`forecast_attack`].
pub fn forecast_attack_mode(
    view: &PlayerView,
    attacker: UnitId,
    target: Hex,
    mode: AttackMode,
) -> Option<BattleForecast> {
    forecast_attack_mode_inner::<true>(view, attacker, target, mode)
}

/// Like [`forecast_attack_mode`], leaving `Breakdown::parts` empty to avoid String/Vec
/// allocations in AI scoring while computing identical strengths, odds, and expected damage.
pub fn forecast_attack_mode_quiet(
    view: &PlayerView,
    attacker: UnitId,
    target: Hex,
    mode: AttackMode,
) -> Option<BattleForecast> {
    forecast_attack_mode_inner::<false>(view, attacker, target, mode)
}

fn forecast_attack_mode_inner<const PARTS: bool>(
    view: &PlayerView,
    attacker: UnitId,
    target: Hex,
    mode: AttackMode,
) -> Option<BattleForecast> {
    let att = match view.units.iter().find(|u| u.id == attacker) {
        Some(u) if u.owner == view.me && u.military => u,
        Some(_) => return None,
        None => {
            // An aircraft in a hangar: its strike is forecast like a shot from its city.
            if view.aircraft.iter().any(|a| a.id == attacker) {
                return (mode == AttackMode::Ranged)
                    .then(|| forecast_air_strike(view, attacker, target))
                    .flatten();
            }
            return None;
        }
    };
    if !view.passage_allowed(att.owner, att.kind, view.tile(att.pos)?.owner) {
        return None;
    }
    if att.pos == target {
        return None;
    }
    let ranged = mode == AttackMode::Ranged;
    if ranged && !ranged_shot_clear(view, att, target) {
        return None;
    }

    let city = view
        .cities
        .iter()
        .find(|c| c.pos == target && is_enemy(view, c.owner));
    let off = view.rule_experiments.faction_rules_off;
    let att_faction = view.faction_of(att.owner);
    let att_made_by = view.made_by(att);
    let sack_gold = if !ranged
        && att_faction == Faction::Celts
        && !view.rule_experiments.rule_off(FactionRule::CeltsNoKeep)
    {
        let takes = !view.rule_experiments.rule_off(FactionRule::CeltsSack);
        city.filter(|c| c.founder != Some(att.owner) && !c.original_capital)
            .map(|c| {
                if takes {
                    crate::economy::celts_sack_gold(c.population)
                } else {
                    0
                }
            })
    } else {
        None
    };
    let city_strike = city.and_then(|c| forecast_city_strike_inner::<PARTS>(view, c, att, att.pos));
    // One military unit per tile; lowest id if the view somehow holds more.
    let enemy_unit = view
        .units
        .iter()
        .filter(|u| u.pos == target && u.military && is_enemy(view, u.owner))
        .min_by_key(|u| u.id);
    // Civ 6 (`combat::city_tile_defender`): a city with HP absorbs the attack and shields its
    // garrison; at 0 HP the garrison defends.
    let garrison = city.and_then(|c| {
        let u = enemy_unit?;
        Some(GarrisonForecast {
            unit: u.id,
            owner: u.owner,
            kind: u.kind,
            hp: u.hp,
            shielded: combat::city_tile_defender(c.hp, true) == combat::CityTileDefender::City,
        })
    });
    let unit_defends = match city {
        Some(c) => {
            combat::city_tile_defender(c.hp, enemy_unit.is_some())
                == combat::CityTileDefender::Garrison
        }
        None => true,
    };
    let defender = match (enemy_unit.filter(|_| unit_defends), city) {
        (Some(u), _) => Defender::Unit {
            owner: u.owner,
            faction: view.faction_of(u.owner),
            made_by: view.made_by(u),
            kind: u.kind,
            hp: u.hp,
            fortify: u.fortify,
            level: u.level,
        },
        (None, Some(c)) => Defender::City {
            faction: view.faction_of(c.owner),
            population: c.population,
            walls: c.walls,
            fort: c.fort_tier(),
            hp: c.hp,
            walls_hp: c.walls_hp,
            era: view.era_of(c.owner),
        },
        (None, None) => {
            // Rules 141: an empty barbarian camp in sight can be shot to pieces.
            let camp = ranged
                && view
                    .barbarian_camps
                    .iter()
                    .any(|c| c.pos == target && c.visible)
                && !att.owner.is_barbarian()
                && !view.units.iter().any(|u| u.pos == target);
            return camp.then(|| BattleForecast {
                attacker_strength: Breakdown::default(),
                defender_strength: Breakdown::default(),
                win_chance: 100,
                loss_chance: 0,
                expected_damage_to_attacker: 0,
                expected_damage_to_defender: 0,
                attacker_hp: att.hp,
                defender_hp: 0,
                ranged: true,
                city_strike: None,
                garrison: None,
                sack_gold: None,
                walls: None,
                city_hp_percent: None,
                air_defence: None,
                spill: None,
                bombard: Some(BombardForecast {
                    population: 0,
                    population_lost: 0,
                    destroys: true,
                    camp: true,
                }),
            });
        }
    };

    let defeated_city = matches!(defender, Defender::City { hp: 0, .. });
    let vs_city = matches!(defender, Defender::City { .. });
    let target_wounded = match defender {
        Defender::Unit { hp, .. } => hp < crate::data::UNIT_HP,
        Defender::City { .. } => false,
    };
    let attacker_terrain = view
        .tile(att.pos)
        .and_then(|t| t.terrain)
        .unwrap_or(Terrain::Grassland);
    let wall_tier = match defender {
        Defender::City { walls, fort, .. } => u8::from(walls) + fort,
        Defender::Unit { .. } => 0,
    };
    let covered = siege_cover(view, att);
    let (walls_hp, walls_max_hp) = match (&defender, city) {
        (Defender::City { walls_hp, .. }, Some(c)) => (*walls_hp, c.walls_max_hp),
        _ => (0, 0),
    };
    let mut walls = (wall_tier > 0).then(|| WallsForecast {
        tier: wall_tier,
        covered,
        built_in: crate::data::built_in_siege(att.kind),
        percent: combat::wall_damage_percent(
            wall_tier,
            covered,
            crate::data::is_aircraft(att.kind),
        ),
        hp: walls_hp,
        max_hp: walls_max_hp,
        expected_damage: 0,
        break_chance: 0,
    });
    let att_homeland = crate::data::is_cossack_rules(off, att_made_by, att.kind)
        && view_in_or_adjacent_own_territory(view, att.owner, att.pos);
    let across_river = !ranged && view.has_river_between(att.pos, target);

    let (attacker_strength, defender_strength, defender_hp) = if PARTS {
        let mut attacker_strength = combat::attack_strength_rules(
            off,
            att_faction,
            att_made_by,
            att.kind,
            att.hp,
            att.level,
            ranged,
            false,
            phalanx_neighbour(view, att),
            att.unsupplied,
            vs_city,
        );
        combat::add_attack_perk_bonuses(
            &mut attacker_strength,
            off,
            att_faction,
            att_made_by,
            att.kind,
            &att.promotions,
            ranged,
            vs_city,
            target_wounded,
        );
        combat::add_warakaq_hills_bonus_rules(
            &mut attacker_strength,
            off,
            att_made_by,
            att.kind,
            ranged,
            attacker_terrain,
        );
        if across_river {
            combat::add_river_crossing_penalty_rules(
                &mut attacker_strength,
                off,
                att_made_by,
                att.kind,
                false,
                true,
            );
        }
        if att_homeland {
            combat::add_cossack_homeland_bonus_rules(
                &mut attacker_strength,
                off,
                att_faction,
                att_made_by,
                att.kind,
                true,
            );
        }
        if let Defender::Unit { owner, kind, .. } = defender {
            combat::add_fight_class_bonus_rules(
                &mut attacker_strength,
                off,
                att_made_by,
                att.kind,
                kind,
                true,
                ranged,
            );
            combat::add_rome_barbarian_bonus_rules(
                &mut attacker_strength,
                off,
                att_faction,
                att_made_by,
                att.kind,
                ranged,
                owner.is_barbarian(),
            );
        }
        crate::campaigns::add_prepared_bonus(
            &mut attacker_strength,
            off,
            att_faction,
            att_made_by,
            att.kind,
            ranged,
            att.prepared,
        );
        let (mut defender_strength, defender_hp) = match defender {
            Defender::Unit {
                faction,
                made_by,
                kind,
                hp,
                fortify,
                level,
                ..
            } => {
                // A visible unit stands on an explored tile; unknown terrain gives no bonus.
                let terrain = view
                    .tile(target)
                    .and_then(|t| t.terrain)
                    .unwrap_or(Terrain::Grassland);
                let mut strength = combat::unit_defense_strength_for_rules(
                    off, faction, made_by, kind, hp, terrain, fortify, level,
                );
                if let Some(u) = enemy_unit {
                    combat::add_defense_perk_bonuses(
                        &mut strength,
                        off,
                        faction,
                        made_by,
                        kind,
                        &u.promotions,
                        terrain,
                        city.is_some(),
                    );
                    combat::add_phalanx_rules(
                        &mut strength,
                        off,
                        made_by,
                        kind,
                        phalanx_neighbour(view, u),
                    );
                    if crate::data::is_cossack_rules(off, made_by, kind)
                        && view_in_or_adjacent_own_territory(view, u.owner, target)
                    {
                        combat::add_cossack_homeland_bonus_rules(
                            &mut strength,
                            off,
                            faction,
                            made_by,
                            kind,
                            true,
                        );
                    }
                    crate::resources::add_unsupplied(
                        &mut strength,
                        made_by,
                        kind,
                        false,
                        u.unsupplied,
                    );
                }
                (strength, hp)
            }
            Defender::City {
                faction,
                population,
                walls,
                fort,
                hp,
                era,
                ..
            } => (
                combat::city_defense_vs(
                    view.rule_experiments,
                    faction,
                    population,
                    u8::from(walls) + fort,
                    covered,
                    hp,
                    era,
                ),
                hp,
            ),
        };
        if let Defender::Unit {
            faction,
            made_by,
            kind,
            ..
        } = defender
        {
            combat::add_fight_class_bonus_rules(
                &mut defender_strength,
                off,
                made_by,
                kind,
                att.kind,
                false,
                ranged,
            );
            combat::add_rome_barbarian_bonus_rules(
                &mut defender_strength,
                off,
                faction,
                made_by,
                kind,
                false,
                att.owner.is_barbarian(),
            );
        }
        (attacker_strength, defender_strength, defender_hp)
    } else {
        let mut att_total = combat::attack_strength_total_rules(
            off,
            att_faction,
            att_made_by,
            att.kind,
            att.hp,
            att.level,
            ranged,
            false,
            phalanx_neighbour(view, att),
            att.unsupplied,
            vs_city,
        );
        if !att.promotions.is_empty() {
            let stats =
                crate::data::unit_stats_made_by_rules(off, att_faction, att_made_by, att.kind);
            let base = if ranged { stats.ranged } else { stats.strength };
            for (_, bonus) in crate::rules::promotion::attack_perk_bonuses(
                base,
                &att.promotions,
                ranged,
                vs_city,
                target_wounded,
            ) {
                att_total = att_total.saturating_add(bonus);
            }
        }
        if ranged
            && attacker_terrain == Terrain::Hills
            && crate::data::is_warakaq_rules(off, att_made_by, att.kind)
        {
            let base = crate::data::unit_stats_for_rules(off, att_made_by, att.kind).ranged;
            att_total =
                att_total.saturating_add(base * crate::data::WARAKAQ_HILLS_BONUS_PERCENT / 100);
        }
        if across_river {
            att_total = att_total.saturating_sub(combat::river_crossing_penalty_rules(
                off,
                att_made_by,
                att.kind,
                false,
            ));
        }
        if att_homeland {
            att_total = att_total.saturating_add(combat::cossack_homeland_bonus_rules(
                off,
                att_faction,
                att_made_by,
                att.kind,
                true,
            ));
        }
        if let Defender::Unit { owner, kind, .. } = defender {
            att_total = att_total.saturating_add(
                combat::fight_class_bonus_for_rules(off, att_made_by, att.kind, kind, true, ranged)
                    .1,
            );
            att_total = att_total.saturating_add(
                combat::fight_reislaufer_bonus_for_rules(
                    off,
                    att_made_by,
                    att.kind,
                    kind,
                    true,
                    ranged,
                )
                .1,
            );
            att_total = att_total.saturating_add(
                combat::fight_chariot_volley_for_rules(
                    off,
                    att_made_by,
                    att.kind,
                    kind,
                    true,
                    ranged,
                )
                .1,
            );
            att_total = att_total.saturating_add(combat::rome_barbarian_bonus_rules(
                off,
                att_faction,
                att_made_by,
                att.kind,
                ranged,
                owner.is_barbarian(),
            ));
        }
        if att.prepared {
            att_total = att_total.saturating_add(crate::campaigns::prepared_bonus(
                off,
                att_faction,
                att_made_by,
                att.kind,
                ranged,
                true,
            ));
        }
        let (mut def_total, defender_hp) = match defender {
            Defender::Unit {
                faction,
                made_by,
                kind,
                hp,
                fortify,
                level,
                ..
            } => {
                let terrain = view
                    .tile(target)
                    .and_then(|t| t.terrain)
                    .unwrap_or(Terrain::Grassland);
                let mut total = combat::unit_defense_total_rules(
                    off, faction, made_by, kind, hp, terrain, fortify, level,
                );
                if let Some(u) = enemy_unit {
                    if !u.promotions.is_empty() {
                        let base =
                            crate::data::unit_stats_made_by_rules(off, faction, made_by, kind)
                                .strength;
                        for (_, bonus) in crate::rules::promotion::defense_perk_bonuses(
                            base,
                            &u.promotions,
                            terrain,
                            city.is_some(),
                        ) {
                            total = total.saturating_add(bonus);
                        }
                    }
                    if phalanx_neighbour(view, u)
                        && crate::data::is_hoplite_rules(off, made_by, kind)
                    {
                        total = total.saturating_add(crate::data::HOPLITE_PHALANX_STRENGTH);
                    }
                    if crate::data::is_cossack_rules(off, made_by, kind)
                        && view_in_or_adjacent_own_territory(view, u.owner, target)
                    {
                        total = total.saturating_add(combat::cossack_homeland_bonus_rules(
                            off, faction, made_by, kind, true,
                        ));
                    }
                    if u.unsupplied.is_some() {
                        let base = crate::data::unit_stats_for(made_by, kind).strength;
                        total = total.saturating_sub(crate::resources::unsupplied_penalty(base));
                    }
                }
                (total, hp)
            }
            Defender::City {
                faction,
                population,
                walls,
                fort,
                hp,
                era,
                ..
            } => (
                combat::city_defense_vs_total(
                    view.rule_experiments,
                    faction,
                    population,
                    u8::from(walls) + fort,
                    covered,
                    hp,
                    era,
                ),
                hp,
            ),
        };
        if let Defender::Unit {
            faction,
            made_by,
            kind,
            ..
        } = defender
        {
            def_total = def_total.saturating_add(
                combat::fight_class_bonus_for_rules(off, made_by, kind, att.kind, false, ranged).1,
            );
            def_total = def_total.saturating_add(
                combat::fight_reislaufer_bonus_for_rules(
                    off, made_by, kind, att.kind, false, ranged,
                )
                .1,
            );
            def_total = def_total.saturating_add(
                combat::fight_chariot_volley_for_rules(off, made_by, kind, att.kind, false, ranged)
                    .1,
            );
            def_total = def_total.saturating_add(combat::rome_barbarian_bonus_rules(
                off,
                faction,
                made_by,
                kind,
                false,
                att.owner.is_barbarian(),
            ));
        }
        (
            Breakdown {
                total: att_total,
                parts: Vec::new(),
            },
            Breakdown {
                total: def_total,
                parts: Vec::new(),
            },
            defender_hp,
        )
    };
    let city_hp_percent = (matches!(defender, Defender::City { .. })
        && crate::data::city_hp_damage_percent(att.kind) != 100)
        .then(|| crate::data::city_hp_damage_percent(att.kind));
    let odds = if matches!(defender, Defender::City { .. }) {
        let city_odds = primitive_odds_city(
            attacker_strength.total,
            defender_strength.total,
            att.hp,
            walls_hp,
            defender_hp,
            !ranged && !defeated_city,
            city_hp_percent.unwrap_or(100),
            walls.map_or(100, |w| w.percent),
        );
        if let Some(w) = walls.as_mut() {
            w.expected_damage = city_odds.exp_to_walls;
            w.break_chance = city_odds.break_chance;
        }
        city_odds.odds
    } else {
        primitive_odds(
            attacker_strength.total,
            defender_strength.total,
            att.hp,
            defender_hp,
            !ranged && !defeated_city,
            100,
        )
    };

    Some(BattleForecast {
        attacker_strength,
        defender_strength,
        win_chance: odds.win,
        loss_chance: odds.loss,
        expected_damage_to_attacker: odds.exp_to_atk,
        expected_damage_to_defender: odds.exp_to_def,
        attacker_hp: att.hp,
        defender_hp,
        ranged,
        city_strike,
        garrison,
        sack_gold,
        walls,
        city_hp_percent,
        air_defence: None,
        spill: None,
        bombard: match defender {
            Defender::City { hp, population, .. } if ranged && hp <= 0 => {
                Some(BombardForecast::city(population))
            }
            _ => None,
        },
    })
}

/// Exact uniform-roll forecast for an already computed strength pair. Used by full battle
/// forecasts and by UI what-if explanations (for example, if fortification is lost first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrimitiveOdds {
    pub win: u32,
    pub loss: u32,
    pub exp_to_atk: i32,
    pub exp_to_def: i32,
}

/// The attacked city's shot and the following attack share a turn but not a snapshot: the
/// shot can wound or destroy a melee attacker before its attack. Keep the combined roll
/// calculation in core so the card does not run a second combat engine in TypeScript.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CityFireOutcome {
    pub fire: i32,
    pub attack: i32,
    pub hp_after: i32,
    pub win: i32,
    pub loss: i32,
    /// Damage to the city's health (or the defender's), after its Walls bar took its share.
    pub dealt: i32,
    /// Damage to the city's Walls bar (0 without Walls).
    pub walls: i32,
    pub can_die: bool,
}

pub fn city_fire_outcome(
    f: &BattleForecast,
    faction: Faction,
    kind: UnitKind,
) -> Option<CityFireOutcome> {
    let cs = f.city_strike.as_ref()?;
    let hp = f.attacker_hp;
    let defender = f.defender_strength.total;
    let wounds = |remaining: i32| {
        if data::ignores_wounds(faction, kind) {
            0
        } else {
            (data::UNIT_HP - remaining) / 10
        }
    };
    let rolls = i64::from(combat::ROLL_MAX - combat::ROLL_MIN + 1);
    // A walled city's bar takes its share of each hit before the health (`combat::city_hit`).
    let (walls_hp, wall_percent) = f.walls.as_ref().map_or((0, 100), |w| (w.hp, w.percent));
    let (mut fire, mut attack, mut win, mut loss, mut dealt) = (0i64, 0i64, 0i64, 0i64, 0i64);
    let mut to_walls = 0i64;
    for city_roll in combat::ROLL_MIN..=combat::ROLL_MAX {
        let shot =
            combat::damage(cs.city_strength.total, cs.attacker_defense.total, city_roll).min(hp);
        let left = hp - shot;
        fire += i64::from(shot) * rolls * rolls;
        if left <= 0 {
            loss += rolls * rolls;
        }
        if left <= 0 && !f.ranged {
            continue;
        }
        let attacker = if f.ranged {
            f.attacker_strength.total
        } else {
            f.attacker_strength.total - (wounds(left) - wounds(hp))
        };
        for attack_roll in combat::ROLL_MIN..=combat::ROLL_MAX {
            for defense_roll in combat::ROLL_MIN..=combat::ROLL_MAX {
                let hit = combat::city_hit(
                    walls_hp,
                    f.defender_hp,
                    combat::damage_to_city_hp(
                        f.city_hp_percent.unwrap_or(100),
                        combat::damage(attacker, defender, attack_roll),
                    ),
                    wall_percent,
                );
                let to_defender = hit.hp;
                let to_attacker = if f.ranged {
                    0
                } else {
                    combat::damage(defender, attacker, defense_roll)
                };
                if to_defender >= f.defender_hp && walls_hp - hit.walls <= 0 {
                    win += 1;
                }
                if !f.ranged && to_attacker >= left {
                    loss += 1;
                }
                dealt += i64::from(to_defender.min(f.defender_hp));
                to_walls += i64::from(hit.walls);
                attack += i64::from(to_attacker.min(left));
            }
        }
    }
    let outcomes = rolls * rolls * rolls;
    let fire = (fire / outcomes) as i32;
    let attack = (attack / outcomes) as i32;
    Some(CityFireOutcome {
        fire,
        attack,
        hp_after: (hp - fire - attack).max(0),
        can_die: loss > 0,
        win: (win * 100 / outcomes) as i32,
        loss: (loss * 100 / outcomes) as i32,
        dealt: (dealt / outcomes) as i32,
        walls: (to_walls / outcomes) as i32,
    })
}

pub fn primitive_odds(
    a: i32,
    d: i32,
    attacker_hp: i32,
    defender_hp: i32,
    counterattack: bool,
    city_percent: i32,
) -> PrimitiveOdds {
    // Both rolls are independent, so their 41x41 pairs factor into one sum per side.
    let rolls = i64::from(combat::ROLL_MAX - combat::ROLL_MIN + 1);
    let (mut win_rolls, mut loss_rolls, mut dealt_sum, mut taken_sum) = (0i64, 0i64, 0i64, 0i64);
    for roll in combat::ROLL_MIN..=combat::ROLL_MAX {
        let normal_damage = combat::damage(a, d, roll);
        let to_defender = combat::damage_to_city_hp(city_percent, normal_damage);
        let to_attacker = if counterattack {
            combat::damage(d, a, roll)
        } else {
            0
        };
        if to_defender >= defender_hp {
            win_rolls += 1;
        }
        if to_attacker >= attacker_hp {
            loss_rolls += 1;
        }
        dealt_sum += i64::from(to_defender.min(defender_hp));
        taken_sum += i64::from(to_attacker.min(attacker_hp));
    }
    let pairs = rolls * rolls;
    let wins = win_rolls * rolls;
    let losses = loss_rolls * rolls;
    let dealt = dealt_sum * rolls;
    let taken = taken_sum * rolls;

    PrimitiveOdds {
        win: (wins * 100 / pairs) as u32,
        loss: (losses * 100 / pairs) as u32,
        exp_to_atk: (taken / pairs) as i32,
        exp_to_def: (dealt / pairs) as i32,
    }
}

/// [`primitive_odds`] against a city: each roll's hit goes through `combat::city_hit` (its Walls
/// bar first at `wall_percent`, then its HP at `hp_percent`). `exp_to_def` counts both layers and
/// `win` is the chance the city's HP reaches 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CityOdds {
    pub odds: PrimitiveOdds,
    pub exp_to_walls: i32,
    pub break_chance: u32,
}

#[allow(clippy::too_many_arguments)]
pub fn primitive_odds_city(
    a: i32,
    d: i32,
    attacker_hp: i32,
    walls_hp: i32,
    city_hp: i32,
    counterattack: bool,
    hp_percent: i32,
    wall_percent: i32,
) -> CityOdds {
    let rolls = i64::from(combat::ROLL_MAX - combat::ROLL_MIN + 1);
    let (mut win, mut loss, mut broke) = (0i64, 0i64, 0i64);
    let (mut dealt, mut taken, mut to_walls) = (0i64, 0i64, 0i64);
    for roll in combat::ROLL_MIN..=combat::ROLL_MAX {
        let hit = combat::city_hit(
            walls_hp,
            city_hp,
            combat::damage_to_city_hp(hp_percent, combat::damage(a, d, roll)),
            wall_percent,
        );
        let to_attacker = if counterattack {
            combat::damage(d, a, roll)
        } else {
            0
        };
        if hit.hp >= city_hp && walls_hp - hit.walls <= 0 {
            win += 1;
        }
        if walls_hp > 0 && hit.walls >= walls_hp {
            broke += 1;
        }
        if to_attacker >= attacker_hp {
            loss += 1;
        }
        dealt += i64::from(hit.walls + hit.hp);
        to_walls += i64::from(hit.walls);
        taken += i64::from(to_attacker.min(attacker_hp));
    }
    CityOdds {
        odds: PrimitiveOdds {
            win: (win * 100 / rolls) as u32,
            loss: (loss * 100 / rolls) as u32,
            exp_to_atk: (taken / rolls) as i32,
            exp_to_def: (dealt / rolls) as i32,
        },
        exp_to_walls: (to_walls / rolls) as i32,
        break_chance: (broke * 100 / rolls) as u32,
    }
}

/// Chance that a split counterattack destroys this attacker, at uniform defender rolls.
pub fn split_counterattack_loss(
    defender: i32,
    attacker: i32,
    attacker_hp: i32,
    attackers: i32,
) -> i32 {
    if attackers <= 0 {
        return 0;
    }
    let lethal = (combat::ROLL_MIN..=combat::ROLL_MAX)
        .filter(|roll| {
            (combat::damage(defender, attacker, *roll) + attackers - 1) / attackers >= attacker_hp
        })
        .count() as i32;
    lethal * 100 / (combat::ROLL_MAX - combat::ROLL_MIN + 1)
}

/// The siege tier of the viewer's unit `u` (0 when it has no Siege): the view-side twin of
/// `rules::battle::siege_cover` (`data::siege_cover`), from the viewer's own technologies.
pub fn siege_cover(view: &PlayerView, u: &crate::view::UnitView) -> u8 {
    let techs: KindSet<TechId> = view.research.known.iter().copied().collect();
    crate::data::siege_cover(u.kind, u.siege.then_some(&techs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::spawn_unit;
    use crate::state::GameState;
    use crate::view::player_view;
    use crate::view::tests::{P0, P1, P2, add_city, at, test_state};
    use crate::visibility;

    fn view0(s: &mut GameState) -> PlayerView {
        visibility::update_explored(s);
        player_view(s, P0)
    }

    #[test]
    fn experimental_city_strength_is_public_and_matches_forecast() {
        for walls in [false, true] {
            let mut s = test_state(24, 16);
            s.setup.rule_experiments.frontier_cities = true;
            s.setup.rule_experiments.wall_masonry = true;
            let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
            let c = add_city(&mut s, P2, at(6, 5), 1);
            s.cities.get_mut(&c).unwrap().population = 1;
            if walls {
                s.cities
                    .get_mut(&c)
                    .unwrap()
                    .buildings
                    .insert(BuildingKind::Walls);
            }
            let v = view0(&mut s);
            let f = forecast_attack(&v, a, at(6, 5)).unwrap();
            let city = v.cities.iter().find(|city| city.id == c).unwrap();
            assert_eq!(f.defender_strength.total, city.strength);
            let default = combat::city_defense_with_fort(
                s.player(P2).faction,
                1,
                walls,
                0,
                crate::data::CITY_HP,
                0,
            );
            assert_eq!(city.strength, default.total + if walls { 8 } else { -12 });
        }
    }

    #[test]
    fn celtic_melee_forecast_shows_the_exact_gold_of_a_sack() {
        let mut s = test_state(24, 16);
        s.player_mut(P0).faction = Faction::Celts;
        s.player_mut(P2).gold = 103;
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        let c = add_city(&mut s, P2, at(6, 5), 4);
        let city = s.cities.get_mut(&c).unwrap();
        city.population = 4;
        city.original_capital = false;
        let v = view0(&mut s);
        let melee = forecast_attack_mode(&v, a, at(6, 5), AttackMode::Melee).unwrap();
        assert_eq!(melee.sack_gold, Some(240));
        let r = spawn_unit(&mut s, P0, UnitKind::Archer, at(5, 6));
        let v = view0(&mut s);
        let ranged = forecast_attack_mode(&v, r, at(6, 5), AttackMode::Ranged).unwrap();
        assert_eq!(ranged.sack_gold, None);
    }

    #[test]
    fn celtic_forecast_shows_no_sack_for_a_city_the_attacker_founded() {
        let mut s = test_state(24, 16);
        s.player_mut(P0).faction = Faction::Celts;
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        let c = add_city(&mut s, P2, at(6, 5), 4);
        let city = s.cities.get_mut(&c).unwrap();
        city.founder = P0;
        city.original_capital = false;
        let v = view0(&mut s);
        let melee = forecast_attack_mode(&v, a, at(6, 5), AttackMode::Melee).unwrap();
        assert_eq!(
            melee.sack_gold, None,
            "a retaken home city is kept, not sacked"
        );
    }

    #[test]
    fn city_strike_forecast_matches_the_shot_resolution_fires() {
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        let c = add_city(&mut s, P2, at(7, 5), 3);
        s.units.get_mut(&a).unwrap().hp = 70;
        s.units.get_mut(&a).unwrap().fortify = 3;
        let unwalled = forecast_attack(&view0(&mut s), a, at(7, 5)).unwrap();
        assert!(
            unwalled.city_strike.is_none(),
            "an unwalled city cannot fire"
        );
        s.cities
            .get_mut(&c)
            .unwrap()
            .buildings
            .insert(BuildingKind::Walls);
        let v = view0(&mut s);
        let strike = forecast_attack(&v, a, at(7, 5))
            .unwrap()
            .city_strike
            .expect("the city is two tiles away");
        assert_eq!(strike.city, c);
        let mut events = Vec::new();
        crate::rules::battle::resolve_ranged(&mut s, &[], &mut events);
        let Some(crate::events::Event::Battle {
            attacker_strength,
            defender_strength,
            ..
        }) = events.first()
        else {
            panic!("the city fires: {events:?}")
        };
        assert_eq!(*attacker_strength, strike.city_strength);
        assert_eq!(*defender_strength, strike.attacker_defense);
        assert_eq!(
            strike.damage,
            combat::damage(
                strike.city_strength.total,
                strike.attacker_defense.total,
                100
            )
        );
        // Three tiles away the city cannot reach it.
        s.units.get_mut(&a).unwrap().pos = at(4, 5);
        assert!(
            forecast_attack(&view0(&mut s), a, at(7, 5))
                .unwrap()
                .city_strike
                .is_none()
        );
        s.units.get_mut(&a).unwrap().pos = at(6, 5);
        s.cities.get_mut(&c).unwrap().hp = 0;
        assert!(
            forecast_attack(&view0(&mut s), a, at(7, 5))
                .unwrap()
                .city_strike
                .is_none(),
            "a city at 0 health doesn't fire"
        );
        s.cities.get_mut(&c).unwrap().hp = 1;
        assert!(
            forecast_attack(&view0(&mut s), a, at(7, 5))
                .unwrap()
                .city_strike
                .is_some()
        );
    }

    #[test]
    fn city_fire_forecast_applies_walls_to_the_return_shot() {
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Archer, at(5, 5));
        let c = add_city(&mut s, P2, at(6, 5), 1);
        s.cities.get_mut(&c).unwrap().population = 1;
        s.cities
            .get_mut(&c)
            .unwrap()
            .buildings
            .insert(BuildingKind::Walls);
        let f = forecast_attack_mode(&view0(&mut s), a, at(6, 5), AttackMode::Ranged)
            .expect("Archer can shoot the walled city");
        let fire =
            city_fire_outcome(&f, s.player(P0).faction, UnitKind::Archer).expect("the city fires");
        assert_eq!(f.walls.as_ref().unwrap().percent, 50);
        assert_eq!(f.expected_damage_to_defender, 11);
        assert_eq!(
            fire.dealt + fire.walls,
            11,
            "the card uses these numbers when city fire is shown"
        );
        assert_eq!(fire.walls, f.walls.as_ref().unwrap().expected_damage);
        assert_eq!(fire.win, 0);
    }

    #[test]
    fn mounted_city_penalty_is_shared_by_single_and_combined_forecasts() {
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Horseman, at(5, 5));
        let c = add_city(&mut s, P2, at(6, 5), 1);
        s.cities.get_mut(&c).unwrap().population = 1;
        let v = view0(&mut s);
        let single = forecast_attack_mode(&v, a, at(6, 5), AttackMode::Melee).unwrap();
        let combined = forecast_city_assault(&v, a, at(6, 5), AttackMode::Melee, &[]).unwrap();
        assert_eq!(single.expected_damage_to_defender, 38);
        assert_eq!(
            combined.city_hp_after, 162,
            "the integer mean of the remaining health"
        );
        assert_eq!(single.attacker_strength.total, 18);
    }

    #[test]
    fn dying_melee_attacker_cannot_capture_a_fallen_city() {
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        s.units.get_mut(&a).unwrap().hp = 1;
        let c = add_city(&mut s, P2, at(6, 5), 1);
        s.cities.get_mut(&c).unwrap().population = 1;
        s.cities.get_mut(&c).unwrap().hp = 1;
        let forecast =
            forecast_city_assault(&view0(&mut s), a, at(6, 5), AttackMode::Melee, &[]).unwrap();
        assert!(forecast.can_capture);
        assert_eq!(forecast.city_hp_after, 0);
        assert_eq!(forecast.capture_chance, 0);
        s.units.get_mut(&a).unwrap().goto = Some(at(6, 5));
        crate::rules::movement::resolve_movement(&mut s, &mut Vec::new());
        assert_eq!(s.cities[&c].owner, P2);
        assert!(!s.units.contains_key(&a));
    }

    #[test]
    fn city_fire_arrival_forecast_and_target_match_resolution_without_hidden_state() {
        let mut s = test_state(24, 16);
        let c = add_city(&mut s, P2, at(7, 5), 3);
        s.cities
            .get_mut(&c)
            .unwrap()
            .buildings
            .insert(BuildingKind::Walls);
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        let b = spawn_unit(&mut s, P0, UnitKind::Spearman, at(6, 5));
        let civilian = spawn_unit(&mut s, P0, UnitKind::Settler, at(6, 6));
        s.units.get_mut(&a).unwrap().hp = 65;
        s.units.get_mut(&b).unwrap().hp = 65;
        s.units.get_mut(&a).unwrap().fortify = 6;
        let mut v = view0(&mut s);
        let city = v.cities.iter().find(|x| x.id == c).unwrap();
        let u = v.units.iter().find(|u| u.id == a).unwrap();
        assert_eq!(city_strike_target(&v, city), Some(a));
        let here = forecast_city_strike(&v, city, u, u.pos).unwrap();
        let arrival = forecast_city_strike(&v, city, u, at(6, 5)).unwrap();
        assert_eq!(
            here.attacker_defense.total - arrival.attacker_defense.total,
            6
        );
        assert_eq!(here.expected_damage(1), 1, "cap damage at remaining health");
        let exact = combat::damage(
            here.city_strength.total,
            here.attacker_defense.total,
            combat::ROLL_MIN,
        )
        .min(u.hp);
        assert_eq!(here.expected_damage(u.hp), exact);
        assert!(forecast_city_strike(&v, city, u, at(4, 5)).is_none());
        assert!(
            forecast_city_strike(
                &v,
                city,
                v.units.iter().find(|u| u.id == civilian).unwrap(),
                at(6, 5)
            )
            .is_none()
        );
        let mut events = Vec::new();
        crate::rules::battle::resolve_ranged(&mut s, &[], &mut events);
        assert!(events.iter().any(|e| matches!(e, crate::Event::Battle {
            attacker: crate::events::Attacker::City { city },
            defender: crate::events::Defender::Unit { unit, .. }, ..
        } if *city == c && *unit == a)));
        v.units.reverse();
        let city = v.cities.iter().find(|x| x.id == c).unwrap();
        assert_eq!(
            city_strike_target(&v, city),
            Some(a),
            "iteration order cannot break health ties"
        );
    }

    #[test]
    fn city_strike_forecast_and_target_ignore_forest_and_hill_blockers() {
        for blocker in [Terrain::Forest, Terrain::Hills] {
            let mut s = test_state(24, 16);
            let city_id = add_city(&mut s, P2, at(7, 5), 3);
            s.cities
                .get_mut(&city_id)
                .unwrap()
                .buildings
                .insert(BuildingKind::Walls);
            let unit_id = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
            s.map.get_mut(at(6, 5)).unwrap().terrain = blocker;
            spawn_unit(&mut s, P2, UnitKind::Settler, at(5, 4));
            spawn_unit(&mut s, P0, UnitKind::Settler, at(7, 4));
            let approaching_id = spawn_unit(&mut s, P0, UnitKind::Spearman, at(4, 5));
            let v = view0(&mut s);
            let city = v.cities.iter().find(|c| c.id == city_id).unwrap();
            let unit = v.units.iter().find(|u| u.id == unit_id).unwrap();
            assert_eq!(city_strike_target(&v, city), Some(unit_id));
            assert!(forecast_city_strike(&v, city, unit, unit.pos).is_some());
            let approaching = v.units.iter().find(|u| u.id == approaching_id).unwrap();
            assert!(forecast_city_strike(&v, city, approaching, approaching.pos).is_none());
            assert!(forecast_city_strike(&v, city, approaching, unit.pos).is_some());
            assert!(
                forecast_attack(&v, unit_id, city.pos)
                    .unwrap()
                    .city_strike
                    .is_some()
            );
        }
    }

    #[test]
    fn promotions_are_their_own_forecast_lines_and_match_resolution() {
        use crate::rules::promotion;
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        let d = spawn_unit(&mut s, P2, UnitKind::Spearman, at(6, 5));
        let r = spawn_unit(&mut s, P0, UnitKind::Archer, at(4, 5));
        s.units.get_mut(&a).unwrap().xp = promotion::threshold(2).unwrap();
        s.units.get_mut(&d).unwrap().xp = promotion::threshold(1).unwrap();
        s.units.get_mut(&r).unwrap().xp = promotion::threshold(3).unwrap();
        let v = view0(&mut s);
        let f = forecast_attack(&v, a, at(6, 5)).unwrap();
        assert_eq!(
            f.attacker_strength.parts[1],
            ("Level 2: +20%".to_string(), 4)
        );
        assert_eq!(
            f.defender_strength.parts[1],
            ("Level 1: +10%".to_string(), 2)
        );
        assert_eq!(
            (f.attacker_strength.total, f.defender_strength.total),
            (24, 22)
        );
        let shot = forecast_attack(&v, r, at(6, 5)).unwrap();
        assert!(shot.ranged);
        assert_eq!(
            shot.attacker_strength.parts[1],
            ("Level 3: +30%".to_string(), 4)
        );
        // The same lines resolution uses.
        let fight = crate::rules::battle::plan_fight(
            &s,
            1,
            a,
            crate::rules::battle::Target::Unit(d),
            crate::rules::battle::FightKind::Melee,
        );
        assert_eq!(fight.attacker_strength, f.attacker_strength);
        assert_eq!(fight.defender_strength, f.defender_strength);
        // Level is public; XP is the owner's.
        let enemy = v.units.iter().find(|u| u.id == d).unwrap();
        assert_eq!((enemy.level, enemy.xp, enemy.xp_next), (1, None, None));
        let own = v.units.iter().find(|u| u.id == a).unwrap();
        assert_eq!(own.level, 2);
        assert_eq!(own.xp, promotion::threshold(2));
        assert_eq!(own.xp_next, promotion::threshold(3));
    }

    #[test]
    fn melee_matches_hand_checked_numbers() {
        // Spearman (20) vs Spearman (20) on grassland: 30 damage each way, no roll.
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(6, 5));
        let f = forecast_attack(&view0(&mut s), a, at(6, 5)).unwrap();
        assert_eq!(
            (f.attacker_strength.total, f.defender_strength.total),
            (20, 20)
        );
        assert_eq!((f.win_chance, f.loss_chance), (0, 0));
        assert_eq!(f.expected_damage_to_defender, 30);
        assert_eq!(f.expected_damage_to_attacker, 30);
        assert!(!f.ranged);
        assert_eq!(
            f.expected_damage_to_defender,
            combat::damage(20, 20, combat::ROLL_MIN)
        );

        // Pikeman (29 on the era curve) vs Spearman at 40 HP on hills, fortified +6: 20 + 5 + 6 - 6 = 25.
        // Difference 4 -> 35 damage, 5 short of the 40 health left: no kill.
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Pikeman, at(5, 5));
        let d = spawn_unit(&mut s, P2, UnitKind::Spearman, at(6, 5));
        s.map.get_mut(at(6, 5)).unwrap().terrain = Terrain::Hills;
        let du = s.units.get_mut(&d).unwrap();
        du.hp = 40;
        du.fortify = 6;
        let f = forecast_attack(&view0(&mut s), a, at(6, 5)).unwrap();
        assert_eq!(f.defender_strength.total, 25);
        assert_eq!(
            f.defender_strength.parts,
            vec![
                ("Spearman".to_string(), 20),
                ("Hills terrain".to_string(), 5),
                ("Fortified".to_string(), 6),
                ("Wounded".to_string(), -6),
            ]
        );
        assert_eq!((f.win_chance, f.loss_chance), (0, 0));
        assert_eq!(
            f.expected_damage_to_defender, 35,
            "35 of the 40 health left"
        );
        assert_eq!(f.expected_damage_to_attacker, 26);
        assert_eq!((f.attacker_hp, f.defender_hp), (100, 40));

        // Wounded Scout (70 HP: 5 - 3 = 2) into a Spearman: takes 62 and survives on 8.
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Scout, at(5, 5));
        s.units.get_mut(&a).unwrap().hp = 70;
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(6, 5));
        let f = forecast_attack(&view0(&mut s), a, at(6, 5)).unwrap();
        assert_eq!((f.win_chance, f.loss_chance), (0, 0));
        assert_eq!(f.expected_damage_to_attacker, 62);
        assert_eq!(f.expected_damage_to_defender, 15);
    }

    #[test]
    fn adjacent_archer_melee_forecast_matches_its_movement_attack() {
        use crate::{AttackMode, forecast_attack_mode};
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Archer, at(5, 5));
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(6, 5));
        let v = view0(&mut s);
        let melee = forecast_attack_mode(&v, a, at(6, 5), AttackMode::Melee).unwrap();
        assert!(!melee.ranged);
        assert_eq!(melee.attacker_strength.total, 8);
        assert_eq!(melee.expected_damage_to_defender, 19);
        assert_eq!(melee.expected_damage_to_attacker, 48);
        let ranged = forecast_attack_mode(&v, a, at(6, 5), AttackMode::Ranged).unwrap();
        assert!(ranged.ranged);
        assert_eq!(ranged.attacker_strength.total, 15);
        assert_eq!(ranged.expected_damage_to_defender, 25);
        assert_eq!(ranged.expected_damage_to_attacker, 0);
        assert_eq!(forecast_attack(&v, a, at(6, 5)), Some(ranged));

        s.units.get_mut(&a).unwrap().goto = Some(at(6, 5));
        let mut events = Vec::new();
        crate::rules::movement::resolve_movement(&mut s, &mut events);
        let battle = events
            .iter()
            .find(|e| matches!(e, crate::Event::Battle { .. }))
            .unwrap();
        let crate::Event::Battle {
            attacker_strength,
            defender_strength,
            attacker_roll,
            defender_roll,
            damage_to_attacker,
            damage_to_defender,
            ranged,
            ..
        } = battle
        else {
            unreachable!()
        };
        assert!(!ranged);
        assert_eq!(attacker_strength, &melee.attacker_strength);
        assert_eq!(defender_strength, &melee.defender_strength);
        assert_eq!(
            *damage_to_defender,
            combat::damage(
                attacker_strength.total,
                defender_strength.total,
                *attacker_roll
            )
        );
        assert_eq!(
            *damage_to_attacker,
            combat::damage(
                defender_strength.total,
                attacker_strength.total,
                *defender_roll
            )
        );
    }

    #[test]
    fn explicit_ranged_forecast_requires_a_ranged_unit_and_target_in_range() {
        use crate::{AttackMode, forecast_attack_mode};
        let mut s = test_state(24, 16);
        let ranger = spawn_unit(&mut s, P0, UnitKind::Archer, at(5, 5));
        let spearman = spawn_unit(&mut s, P0, UnitKind::Spearman, at(6, 5));
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(7, 5));
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(8, 5));
        let v = view0(&mut s);
        assert!(forecast_attack_mode(&v, spearman, at(7, 5), AttackMode::Ranged).is_none());
        assert!(forecast_attack_mode(&v, ranger, at(8, 5), AttackMode::Ranged).is_none());
        assert!(!forecast_attack(&v, ranger, at(8, 5)).unwrap().ranged);
    }

    /// #2099: on the turn War is declared there is a battle preview. A surprise declaration
    /// opens before the attacks resolve, so the projected view forecasts them; a guaranteed Peace
    /// is not a surprise war and stays closed.
    #[test]
    fn a_war_declared_this_turn_opens_the_forecast() {
        use crate::diplomacy::{Relation, RelationState};
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(6, 5));
        let mut v = view0(&mut s);
        let (me, them) = (v.team, v.team_of(P2));
        let peace = |guarantee_until| Relation {
            a: me.min(them),
            b: me.max(them),
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until,
            version: 0,
            security: None,
            war_id: None,
            declarers: vec![],
        };
        v.diplomacy.legacy = false;
        v.diplomacy.relations = vec![peace(0)];
        assert!(
            forecast_attack(&v, a, at(6, 5)).is_none(),
            "at Peace: no attack"
        );
        let mut projected = v.clone();
        project_wars_on_view(&mut projected, &[them]);
        let f = forecast_attack(&projected, a, at(6, 5)).expect("the declaration opens the war");
        assert!(!f.ranged && f.expected_damage_to_defender > 0);
        // A Peace guaranteed past this turn cannot be broken by a surprise declaration.
        v.diplomacy.relations = vec![peace(v.turn + 5)];
        let mut guarded = v.clone();
        project_wars_on_view(&mut guarded, &[them]);
        assert!(forecast_attack(&guarded, a, at(6, 5)).is_none());
    }

    #[test]
    fn ranged_attack_deals_no_damage_to_attacker() {
        let mut s = test_state(24, 16);
        let r = spawn_unit(&mut s, P0, UnitKind::Archer, at(5, 5));
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(7, 5));
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(8, 5));
        // A spotter so the farther target is in sight.
        spawn_unit(&mut s, P0, UnitKind::Scout, at(10, 5));
        let v = view0(&mut s);
        let f = forecast_attack(&v, r, at(7, 5)).unwrap();
        assert!(f.ranged);
        assert_eq!(f.attacker_strength.total, 15);
        assert_eq!(f.expected_damage_to_attacker, 0);
        assert_eq!(f.loss_chance, 0);
        assert_eq!((f.win_chance, f.expected_damage_to_defender), (0, 25));

        // Out of range (3 hexes): the Archer would have to walk in and fight in melee.
        let f = forecast_attack(&v, r, at(8, 5)).unwrap();
        assert!(!f.ranged);
        assert_eq!(f.attacker_strength.total, 8);
        assert!(f.expected_damage_to_attacker > 0);
    }

    #[test]
    fn a_city_with_hp_shields_its_garrison_and_a_fallen_one_does_not() {
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        add_city(&mut s, P2, at(7, 5), 3);
        let target = at(7, 5);

        // Ungarrisoned: the city defends with 10 + 2 x 3 = 16 and 200 HP.
        let f = forecast_attack(&view0(&mut s), a, target).unwrap();
        assert_eq!(f.defender_strength.total, 16);
        assert_eq!(f.defender_hp, 200);
        assert_eq!((f.win_chance, f.loss_chance), (0, 0));
        assert_eq!(f.expected_damage_to_defender, 35);
        assert_eq!(f.expected_damage_to_attacker, 26);

        assert!(f.garrison.is_none());
        assert!(!serde_json::to_string(&f).unwrap().contains("garrison"));

        // Garrisoned by a Spearman fortified +3: the city still takes the attack (Civ 6) with
        // the same numbers, and the forecast says the garrison is safe.
        let g = spawn_unit(&mut s, P2, UnitKind::Spearman, target);
        s.units.get_mut(&g).unwrap().fortify = 3;
        let shielded = forecast_attack(&view0(&mut s), a, target).unwrap();
        assert_eq!(
            (
                shielded.defender_strength.total,
                shielded.defender_hp,
                shielded.expected_damage_to_defender,
                shielded.expected_damage_to_attacker
            ),
            (16, 200, 35, 26)
        );
        assert_eq!(
            shielded.garrison,
            Some(GarrisonForecast {
                unit: g,
                owner: P2,
                kind: UnitKind::Spearman,
                hp: 100,
                shielded: true,
            })
        );

        // At 0 HP the Spearman (23) defends; beating it captures the city.
        s.cities.values_mut().for_each(|c| c.hp = 0);
        let f = forecast_attack(&view0(&mut s), a, target).unwrap();
        assert_eq!(f.defender_strength.total, 23);
        assert_eq!(f.defender_hp, 100);
        assert_eq!(f.expected_damage_to_defender, 27);
        assert_eq!(f.expected_damage_to_attacker, 34);
        assert!(f.garrison.is_some_and(|g| !g.shielded));

        // The forecast's defender is the one resolution fights.
        s.cities.values_mut().for_each(|c| c.hp = 200);
        s.units.get_mut(&a).unwrap().pos = at(6, 5);
        s.units.get_mut(&a).unwrap().goto = Some(target);
        let mut events = Vec::new();
        crate::rules::movement::resolve_movement(&mut s, &mut events);
        assert!(events.iter().any(|e| matches!(e, crate::Event::Battle {
            defender: crate::events::Defender::City { .. }, defender_strength, ..
        } if defender_strength.total == 16)));
        assert_eq!(s.units[&g].hp, 100);
    }

    #[test]
    fn a_supported_assault_shares_the_damage_and_pools_the_reply_as_resolution_does() {
        // Supported defence (designer, 2026-11-15): two Spearmen on a fallen city's fortified
        // garrison, with two of its owner's Spearmen beside it ordered in.
        let mut s = test_state(24, 16);
        let target = at(7, 5);
        let around = target.neighbors();
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, around[3]);
        let b = spawn_unit(&mut s, P0, UnitKind::Spearman, around[4]);
        let c = add_city(&mut s, P2, target, 3);
        s.cities.get_mut(&c).unwrap().hp = 0;
        let g = spawn_unit(&mut s, P2, UnitKind::Spearman, target);
        s.units.get_mut(&g).unwrap().fortify = 3;
        let s1 = spawn_unit(&mut s, P2, UnitKind::Spearman, around[0]);
        let s2 = spawn_unit(&mut s, P2, UnitKind::Spearman, around[1]);
        let v = view0(&mut s);
        let with_b = [AlongsideAttack {
            unit: b,
            mode: AttackMode::Melee,
        }];
        let alone = forecast_city_assault(&v, a, target, AttackMode::Melee, &with_b).unwrap();
        let supported = super::forecast_city_assault_supported(
            &v,
            a,
            target,
            AttackMode::Melee,
            &with_b,
            &[s1, s2],
        )
        .unwrap();
        assert!(alone.supporters.is_empty());
        assert_eq!(supported.supporters.len(), 2);
        let (alone_g, sup_g) = (alone.garrison.unwrap(), supported.garrison.clone().unwrap());
        assert!(
            sup_g.hp_after > alone_g.hp_after,
            "{alone_g:?} vs {sup_g:?}"
        );
        assert!(supported.supporters.iter().all(|x| x.hp_after < x.hp));
        assert!(
            supported.reply > 2 * alone.reply,
            "three replies, not one: {} vs {}",
            supported.reply,
            alone.reply
        );
        assert!(supported.capture_chance <= alone.capture_chance);

        // Resolution at average rolls lands close to the forecast's means.
        for (u, to) in [(a, target), (b, target), (s1, target), (s2, target)] {
            s.units.get_mut(&u).unwrap().goto = Some(to);
        }
        let mut events = Vec::new();
        crate::rules::movement::resolve_movement(&mut s, &mut events);
        let near = |x: i32, y: i32| (x - y).abs() <= 3;
        assert!(
            near(s.units[&g].hp, sup_g.hp_after),
            "{} vs {sup_g:?}",
            s.units[&g].hp
        );
        for (u, f) in [s1, s2].iter().zip(&supported.supporters) {
            assert!(
                near(s.units[u].hp, f.hp_after),
                "{} vs {f:?}",
                s.units[u].hp
            );
        }
        assert!(
            near(100 - s.units[&a].hp, supported.reply),
            "{}",
            s.units[&a].hp
        );
    }

    #[test]
    fn the_assault_pools_every_queued_attack_and_matches_resolution() {
        let mut s = test_state(24, 16);
        let target = at(7, 5);
        let around = target.neighbors();
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, around[0]);
        let b = spawn_unit(&mut s, P0, UnitKind::Spearman, around[1]);
        let c = add_city(&mut s, P2, target, 3);
        s.cities.get_mut(&c).unwrap().hp = 30;
        let g = spawn_unit(&mut s, P2, UnitKind::Spearman, target);
        s.units.get_mut(&g).unwrap().fortify = 3;
        let v = view0(&mut s);

        let alone = forecast_city_assault(&v, a, target, AttackMode::Melee, &[]).unwrap();
        assert_eq!((alone.attacks, alone.city_hp), (1, 30));
        assert!(alone.can_capture, "a melee attack can take the city");
        let both = forecast_city_assault(
            &v,
            a,
            target,
            AttackMode::Melee,
            &[AlongsideAttack {
                unit: b,
                mode: AttackMode::Melee,
            }],
        )
        .unwrap();
        assert_eq!(both.attacks, 2);
        let (alone_g, both_g) = (alone.garrison.unwrap(), both.garrison.unwrap());
        assert!(
            both_g.hp_after < alone_g.hp_after,
            "the second attack's excess reaches the garrison: {alone_g:?} then {both_g:?}"
        );
        assert_eq!(both.city_hp_after, 0);
        // The carried part of the hit that empties the city is reported on its own: with one attack
        // it is the whole of what the garrison loses (to the integer mean).
        assert!(alone_g.carried > 0, "{alone_g:?}");
        assert!(
            (alone_g.hp - alone_g.hp_after - alone_g.carried).abs() <= 1,
            "{alone_g:?}"
        );
        assert!(
            both_g.carried >= alone_g.carried,
            "{alone_g:?} then {both_g:?}"
        );

        // The forecast's garrison HP is the mean of what resolution leaves over many seeds.
        let (mut sum, n) = (0i64, 300u64);
        for seed in 0..n {
            let mut t = s.clone();
            t.setup.seed = seed;
            for u in [a, b] {
                t.units.get_mut(&u).unwrap().goto = Some(target);
            }
            crate::rules::movement::resolve_movement(&mut t, &mut Vec::new());
            sum += i64::from(t.units.get(&g).map_or(0, |u| u.hp));
        }
        let mean = (sum / n as i64) as i32;
        assert!(
            (mean - both_g.hp_after).abs() <= 6,
            "resolution leaves about {mean} health, the forecast says {}",
            both_g.hp_after
        );
    }

    #[test]
    fn the_assault_names_capture_only_with_a_melee_attack_and_a_fallen_garrison() {
        let mut s = test_state(24, 16);
        let target = at(7, 5);
        let around = target.neighbors();
        let archer = spawn_unit(&mut s, P0, UnitKind::Archer, around[0]);
        let spearman = spawn_unit(&mut s, P0, UnitKind::Spearman, around[1]);
        let c = add_city(&mut s, P2, target, 3);
        s.cities.get_mut(&c).unwrap().hp = 0;
        let g = spawn_unit(&mut s, P2, UnitKind::Spearman, target);
        s.units.get_mut(&g).unwrap().hp = 1;
        let v = view0(&mut s);

        // A shot alone never captures, however weak the garrison.
        let shot = forecast_city_assault(&v, archer, target, AttackMode::Ranged, &[]).unwrap();
        assert!(!shot.can_capture);
        assert_eq!(shot.capture_chance, 0);
        // The shot kills the 1 HP garrison; the Spearman's charge then walks into the city.
        let both = forecast_city_assault(
            &v,
            archer,
            target,
            AttackMode::Ranged,
            &[AlongsideAttack {
                unit: spearman,
                mode: AttackMode::Melee,
            }],
        )
        .unwrap();
        assert!(both.can_capture);
        assert_eq!(both.capture_chance, 100);
        assert_eq!(both.garrison.unwrap().destroyed_chance, 100);
    }

    #[test]
    fn nothing_attackable_is_none() {
        let mut s = test_state(24, 16);
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        let settler = spawn_unit(&mut s, P0, UnitKind::Settler, at(5, 6));
        let mate = spawn_unit(&mut s, P1, UnitKind::Spearman, at(6, 5));
        let enemy = spawn_unit(&mut s, P2, UnitKind::Spearman, at(4, 5));
        spawn_unit(&mut s, P2, UnitKind::Settler, at(6, 6));
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(20, 12));
        add_city(&mut s, P1, at(10, 10), 2);
        let v = view0(&mut s);

        assert!(forecast_attack(&v, a, at(5, 4)).is_none(), "empty tile");
        assert!(forecast_attack(&v, a, at(5, 5)).is_none(), "own tile");
        assert!(forecast_attack(&v, a, at(6, 5)).is_none(), "teammate unit");
        assert!(
            forecast_attack(&v, a, at(10, 10)).is_none(),
            "teammate city"
        );
        assert!(forecast_attack(&v, a, at(6, 6)).is_none(), "civilian only");
        assert!(
            forecast_attack(&v, a, at(20, 12)).is_none(),
            "hidden by fog"
        );
        assert!(
            forecast_attack(&v, settler, at(4, 5)).is_none(),
            "civilian attacker"
        );
        assert!(
            forecast_attack(&v, enemy, at(5, 5)).is_none(),
            "not our unit"
        );
        assert!(
            forecast_attack(&v, mate, at(4, 5)).is_none(),
            "teammate's unit"
        );
        assert!(
            forecast_attack(&v, UnitId(999), at(4, 5)).is_none(),
            "no such unit"
        );
        assert!(forecast_attack(&v, a, at(4, 5)).is_some());
    }

    #[test]
    fn celts_melee_attack_on_rival_original_capital_forecasts_no_sack_gold() {
        let mut s = test_state(24, 16);
        s.player_mut(P0).faction = Faction::Celts;
        let a = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        let cap = add_city(&mut s, P2, at(6, 5), 4);
        s.cities.get_mut(&cap).unwrap().original_capital = true;
        let non_cap = add_city(&mut s, P2, at(4, 5), 4);
        s.cities.get_mut(&non_cap).unwrap().original_capital = false;
        let v = view0(&mut s);

        let cap_f = forecast_attack(&v, a, at(6, 5)).expect("forecast on original capital");
        assert_eq!(
            cap_f.sack_gold, None,
            "original capitals are kept, not sacked"
        );
        let non_cap_f = forecast_attack(&v, a, at(4, 5)).expect("forecast on non-capital");
        assert_eq!(non_cap_f.sack_gold, Some(240));
    }

    #[test]
    fn quiet_forecasts_match_full_totals_odds_and_damage() {
        let mut s = test_state(24, 16);
        let melee = spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 5));
        let archer = spawn_unit(&mut s, P0, UnitKind::Archer, at(4, 5));
        spawn_unit(&mut s, P2, UnitKind::Spearman, at(6, 5));
        let city = add_city(&mut s, P2, at(6, 6), 4);
        s.cities
            .get_mut(&city)
            .unwrap()
            .buildings
            .insert(crate::BuildingKind::Walls);
        s.map.get_mut(at(6, 5)).unwrap().terrain = Terrain::Hills;
        let v = view0(&mut s);

        for (unit, target, mode) in [
            (melee, at(6, 5), AttackMode::Melee),
            (melee, at(6, 6), AttackMode::Melee),
            (archer, at(6, 5), AttackMode::Ranged),
            (archer, at(6, 6), AttackMode::Ranged),
        ] {
            let full = forecast_attack_mode(&v, unit, target, mode).expect("full forecast");
            let quiet = forecast_attack_mode_quiet(&v, unit, target, mode).expect("quiet forecast");
            assert!(quiet.attacker_strength.parts.is_empty());
            assert!(quiet.defender_strength.parts.is_empty());
            assert_eq!(quiet.attacker_strength.total, full.attacker_strength.total);
            assert_eq!(quiet.defender_strength.total, full.defender_strength.total);
            assert_eq!(quiet.win_chance, full.win_chance);
            assert_eq!(quiet.loss_chance, full.loss_chance);
            assert_eq!(
                quiet.expected_damage_to_defender,
                full.expected_damage_to_defender
            );
            assert_eq!(
                quiet.expected_damage_to_attacker,
                full.expected_damage_to_attacker
            );
            assert_eq!(quiet.city_strike.is_some(), full.city_strike.is_some());
            if let (Some(qs), Some(fs)) = (&quiet.city_strike, &full.city_strike) {
                assert!(qs.city_strength.parts.is_empty());
                assert!(qs.attacker_defense.parts.is_empty());
                assert_eq!(qs.city_strength.total, fs.city_strength.total);
                assert_eq!(qs.attacker_defense.total, fs.attacker_defense.total);
                assert_eq!(qs.expected_damage(100), fs.expected_damage(100));
            }
        }
        let city_v = v.cities.iter().find(|c| c.id == city).unwrap();
        let unit_v = v.units.iter().find(|u| u.id == melee).unwrap();
        let full_s = forecast_city_strike(&v, city_v, unit_v, unit_v.pos).expect("full strike");
        let quiet_s =
            forecast_city_strike_quiet(&v, city_v, unit_v, unit_v.pos).expect("quiet strike");
        assert!(quiet_s.city_strength.parts.is_empty());
        assert!(quiet_s.attacker_defense.parts.is_empty());
        assert_eq!(quiet_s.city_strength.total, full_s.city_strength.total);
        assert_eq!(
            quiet_s.attacker_defense.total,
            full_s.attacker_defense.total
        );
        assert_eq!(
            quiet_s.expected_damage(unit_v.hp),
            full_s.expected_damage(unit_v.hp)
        );
    }
}
