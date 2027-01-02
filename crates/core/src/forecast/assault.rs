//! The whole fight at an enemy city: the city and its garrison together, with every attack the
//! viewer has queued on the tile this turn (user, 2026-10-19, 8.9.6 T187 at Lugano: the forecast
//! "was only showing me taking down the city/walls not the unit under it"). The same stage rules
//! as resolution (`rules::battle::carried_damage`, `rules::movement`): ranged fire is one stage and
//! each melee round is another; inside a stage the hits go one by one: the city's HP absorbs first,
//! and only the garrison is there for the ranged stage. In movement, incoming defenders
//! share held shots and melee hits with the garrison, each share
//! judged against the unit that takes it (`combat::carried_share`). Every defender adds its own
//! counterattack to the melee stage's pooled reply (supported defence, designer 2026-11-15).

use super::{AttackMode, fighter, known_terrain, siege_cover};
use crate::combat::{self, ROLL_MIN};
use crate::los;
use crate::types::*;
use crate::view::{CityView, PlayerView, UnitView};
use serde::{Deserialize, Serialize};

/// An attack queued on the tile. The selected shot may appear here to mark its queue position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlongsideAttack {
    pub unit: UnitId,
    pub mode: AttackMode,
}

/// The viewer's planned approaches, including any replacement for a blocked ordinary route.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssaultMovement {
    pub routes: Vec<AssaultRoute>,
    pub departing: Vec<UnitId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssaultRoute {
    pub unit: UnitId,
    pub path: Vec<crate::Hex>,
}

/// The garrison's share of the combined assault.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssaultGarrison {
    pub unit: UnitId,
    pub owner: PlayerId,
    pub kind: UnitKind,
    pub hp: i32,
    /// HP left after this turn's attacks.
    pub hp_after: i32,
    /// Chance (0-100) the garrison is destroyed.
    pub destroyed_chance: u32,
    /// Expected HP the garrison loses to the carried part of the hit that empties the city's HP
    /// (`combat::carried_share`); later hits are not in it.
    #[serde(default)]
    pub carried: i32,
}

/// A unit of the city's owner ordered into the city this turn: it shares what gets past the
/// city's HP and adds its own counterattack (supported defence, designer 2026-11-15). The
/// attacker never sees the defender's orders, so these are the supporters the caller assumes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssaultSupporter {
    pub unit: UnitId,
    pub kind: UnitKind,
    pub hp: i32,
    /// HP left after this turn's attacks.
    pub hp_after: i32,
    /// Chance (0-100) the supporter is destroyed.
    pub destroyed_chance: u32,
}

/// One attack's part in the combined assault (#2106): what it takes off the Walls bar, the city's
/// health and the defenders behind them. Shares stay in display order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssaultShare {
    /// The unit, or the aircraft striking from its hangar.
    pub unit: UnitId,
    pub kind: UnitKind,
    /// An air strike (`Order::AirStrike`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub air: bool,
    /// A ranged attack or air strike: it fires in the ranged stage and takes no counterattack.
    pub ranged: bool,
    /// Expected damage to the Walls bar.
    pub walls: i32,
    /// Expected damage to the city's health.
    pub city_hp: i32,
    /// Expected damage that gets past the city to the garrison and supporters.
    #[serde(default)]
    pub defenders: i32,
    /// This hit counts toward the death of the visible garrison.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub garrison_kill: bool,
    /// Population lost to this hit: ranged fire always leaves the last one.
    #[serde(default, skip_serializing_if = "crate::state::is_zero_u32")]
    pub population: u32,
    /// The city's Air Defence meets this strike, so it does not land (`rules::air`: once a turn,
    /// the first strike in aircraft-id order; a Stealth Bomber passes it).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub intercepted: bool,
}

impl AssaultShare {
    fn empty(unit: UnitId, kind: UnitKind, ranged: bool, air: bool) -> Self {
        Self {
            unit,
            kind,
            ranged,
            air,
            walls: 0,
            city_hp: 0,
            defenders: 0,
            garrison_kill: false,
            population: 0,
            intercepted: false,
        }
    }

    /// False when the hit found only the last population, so it did nothing at all.
    fn bombard(&mut self, population: &mut i32) -> bool {
        let lost = crate::rules::bombard::population_lost(*population, 1);
        *population -= lost;
        self.population = lost as u32;
        lost > 0
    }
}

/// What this attack and the other queued attacks on the city do together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityAssaultForecast {
    /// See [`super::BattleForecast::liberated_to`]; `capture_chance` tells the two cases apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub liberated_to: Option<PlayerId>,
    /// Visible enemy shooters can kill the conquering unit on the fallen city.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub garrison_at_risk: bool,
    /// Attacks pooled, this one included.
    pub attacks: u32,
    pub city_hp: i32,
    /// City HP left after this turn's attacks.
    pub city_hp_after: i32,
    /// The Walls bar before and (expected) after, and the chance (0-100) the attacks break it.
    #[serde(default)]
    pub walls_hp: i32,
    #[serde(default)]
    pub walls_hp_after: i32,
    #[serde(default)]
    pub walls_break_chance: u32,
    pub garrison: Option<AssaultGarrison>,
    /// The supporters assumed (empty unless the caller names them).
    #[serde(default)]
    pub supporters: Vec<AssaultSupporter>,
    /// Expected damage this attacker takes from the melee stage's pooled counterattack (the
    /// city's or garrison's reply plus one per supporter, split among the melee attackers);
    /// 0 for a ranged attack.
    #[serde(default)]
    pub reply: i32,
    /// Number sharing the selected attacker's counterattack, zero for later arrivals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_attackers: Option<u32>,
    /// Chance (0-100) the city is captured this turn. 0 when no melee attack is queued.
    pub capture_chance: u32,
    /// A melee attack is among the pooled ones, so a fallen city can be taken.
    pub can_capture: bool,
    /// Gold if melee takes the city after ranged fire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sack_gold: Option<i32>,
    /// Each pooled attack's part, this one first, then the others as queued; a strike the Air
    /// Defence stops is listed with `intercepted` and no damage.
    #[serde(default)]
    pub shares: Vec<AssaultShare>,
}

#[derive(Clone)]
struct Hit {
    round: usize,
    origin: crate::Hex,
    unit: UnitId,
    kind: UnitKind,
    hp: i32,
    ranged: bool,
    /// An aircraft's strike: full damage to the Walls bar (`combat::wall_damage_percent`).
    air: bool,
    /// Percent of its normal damage the attack deals to a city (`combat::city_damage_percent`:
    /// half for a Biplane).
    city_percent: i32,
    /// Attack strength against the city's HP (a ranged strike adds its siege bonus).
    to_city: i32,
    /// Attack strength against the garrison once the city has fallen.
    to_garrison: i32,
    /// The garrison's defence against this particular attack.
    garrison_defense: i32,
    /// The city's defence against this attacker (the attacker's Siege changes it).
    city_defense: i32,
    /// Percent of the damage the city's Walls bar takes (`combat::wall_damage_percent`).
    percent: i32,
    /// Per supporter (in `Defenders::supporters` order): this attack's strength against it and
    /// its defence against this attack, class bonuses included.
    vs_supporters: Vec<(i32, i32)>,
}

impl Hit {
    fn supporter_damage(&self, index: usize) -> i32 {
        let (attack, defense) = self.vs_supporters[index];
        combat::damage(attack, defense, ROLL_MIN)
    }

    fn city_damage(&self) -> i32 {
        combat::damage_to_city_hp(
            self.city_percent,
            combat::damage(self.to_city, self.city_defense, ROLL_MIN),
        )
    }
}

struct Defenders<'a> {
    garrison: Option<&'a UnitView>,
    supporters: &'a [&'a UnitView],
}

fn hit_for(
    view: &PlayerView,
    city: &CityView,
    u: &UnitView,
    ranged: bool,
    garrison: Option<&UnitView>,
    supporters: &[&UnitView],
) -> Hit {
    let us = fighter(view, u, u.pos);
    let city_terrain = known_terrain(view, city.pos);
    let attack = |foe: Option<&combat::Fighter>, city_itself: bool| {
        us.attack::<false>(combat::Attack {
            ranged,
            from: known_terrain(view, u.pos),
            target_ground: (!ranged).then_some((city_terrain, true)),
            across_river: !ranged && view.has_river_between(u.pos, city.pos),
            city: city_itself,
            foe,
        })
        .total
    };
    // This attack's strength against `d` and `d`'s defence on the city's tile against it.
    let versus = |d: &UnitView, fortify: i32| {
        let foe = fighter(view, d, city.pos);
        let terrain = known_terrain(view, city.pos);
        let defense = foe.defend::<false>(terrain, true, fortify, Some((&us, ranged)));
        (attack(Some(&foe), false), defense.total)
    };
    let (to_garrison, garrison_defense) =
        garrison.map_or_else(|| (attack(None, false), 0), |g| versus(g, g.fortify));
    let tier = city.wall_defense().tier;
    let covered = siege_cover(view, u);
    let air = crate::data::is_aircraft(u.kind);
    Hit {
        round: usize::from(!ranged),
        origin: u.pos,
        unit: u.id,
        kind: u.kind,
        hp: u.hp,
        ranged,
        air,
        city_percent: combat::city_damage_percent(u.kind),
        to_city: attack(None, true),
        to_garrison,
        garrison_defense,
        city_defense: combat::city_defense_vs(
            view.rule_experiments,
            view.faction_of(city.owner),
            city.population,
            city.wall_defense(),
            covered,
            city.hp,
            view.era_of(city.owner),
        )
        .total,
        percent: combat::wall_damage_percent(tier, covered, air),
        vs_supporters: supporters.iter().map(|s| versus(s, 0)).collect(),
    }
}

/// A queued attack that can really be made: an own, ready military unit with the mode's weapon.
fn alongside_hit(
    view: &PlayerView,
    city: &CityView,
    primary: UnitId,
    a: &AlongsideAttack,
    garrison: Option<&UnitView>,
    supporters: &[&UnitView],
) -> Option<Hit> {
    // An air strike ordered on the city: the plane strikes from its hangar city like a shot.
    if a.mode == AttackMode::Ranged
        && !view.units.iter().any(|u| u.id == a.unit)
        && let Some(plane) = super::aircraft_strike_unit(view, a.unit, city.pos)
    {
        return (plane.hp > 0 && plane.id != primary)
            .then(|| hit_for(view, city, &plane, true, garrison, supporters));
    }
    let u = view
        .units
        .iter()
        .find(|u| u.id == a.unit && u.owner == view.me && u.military && u.hp > 0)?;
    if u.id == primary || u.pos == city.pos {
        return None;
    }
    match a.mode {
        AttackMode::Ranged => {
            let clear = u.ranged > 0
                && view
                    .tile(u.pos)
                    .and_then(|t| t.terrain)
                    .is_none_or(|t| !view.rule_experiments.embarked_on(t))
                && u.pos.distance(city.pos) <= u.range
                && los::ranged_clear_with_tech(
                    u.kind,
                    view.research.known.contains(&crate::TechId::Steel),
                    view.cities
                        .iter()
                        .any(|c| c.owner == u.owner && c.pos == u.pos && c.walls),
                    u.pos,
                    city.pos,
                    |h| view.tile(h).and_then(|t| t.terrain),
                );
            clear.then(|| hit_for(view, city, u, true, garrison, supporters))
        }
        AttackMode::Melee => crate::data::attacks_in_melee(u.kind)
            .then(|| hit_for(view, city, u, false, garrison, supporters)),
    }
}

/// One simulated turn: what is left of each defender and what the primary attacker suffers.
struct Outcome {
    population: i32,
    city: i32,
    walls: i32,
    garrison: Option<i32>,
    supporters: Vec<i32>,
    /// Whether a melee attacker survives to take the emptied city.
    captured: bool,
    /// Garrison HP lost to the carried part of the hit that empties the city.
    carried: i32,
    /// The primary attacker's share of the pooled reply.
    reply: i32,
    reply_attackers: u32,
    shares: Vec<AssaultShare>,
}

/// Movement admits the relief unit that survives the most hits from its worst matchup
/// (battle::soak), breaking ties by lowest unit id. Keep the card in id order.
fn entering_guard(
    view: &PlayerView,
    city: &CityView,
    stage: &[(usize, &Hit)],
    supporters: &[&UnitView],
    hp: &[i32],
) -> Option<usize> {
    (0..hp.len()).filter(|&s| hp[s] > 0).max_by_key(|&s| {
        let hp = i64::from(hp[s]);
        let soak = match stage.iter().map(|(_, h)| h.supporter_damage(s)).max() {
            Some(worst) => hp * 1000 / i64::from(worst),
            None => {
                // A held shot alone also calls in relief. With no melee matchup,
                // battle::soak ranks guards by HP times their unopposed defence.
                let guard = fighter(view, supporters[s], city.pos);
                let terrain = known_terrain(view, city.pos);
                hp * i64::from(guard.defend::<false>(terrain, true, 0, None).total)
            }
        };
        (soak, std::cmp::Reverse(s))
    })
}

/// Simulate the ranged and melee stages; `primary` is the primary attacker's index in `hits`.
fn run(
    view: &PlayerView,
    hits: &mut [Hit],
    primary: usize,
    target: &CityView,
    queue: &[AlongsideAttack],
    defenders: &Defenders<'_>,
) -> Outcome {
    let mut city = target.hp;
    let mut walls = target.walls_hp;
    let mut population = target.population;
    let mut held = Vec::new();
    let mut g = defenders.garrison.map(|u| u.hp);
    let mut sup: Vec<i32> = defenders.supporters.iter().map(|u| u.hp).collect();
    let (mut captured, mut carried_total, mut reply) = (false, 0, 0);
    let mut shares: Vec<_> = hits
        .iter()
        .map(|h| AssaultShare::empty(h.unit, h.kind, h.ranged, h.air))
        .collect();
    let mut resnapshot = false;
    let mut replied = false;
    let mut reply_attackers = 0;
    let last = hits.iter().map(|h| h.round).max().unwrap_or(0).max(1);
    for round in 0..=last {
        let ranged = round == 0;
        // Each movement round uses the city and surviving defenders left by earlier hits.
        if resnapshot {
            let mut projected = target.clone();
            projected.hp = city;
            projected.population = population;
            projected.walls_hp = walls;
            if walls == 0 {
                projected.walls = false;
                projected.walls_level = 0;
                projected.citadel = false;
                projected.star_fort = false;
            }
            let wounded = |u: &UnitView, hp| UnitView { hp, ..u.clone() };
            let guard = defenders
                .garrison
                .zip(g)
                .filter(|(_, hp)| *hp > 0)
                .map(|(u, hp)| wounded(u, hp));
            let units: Vec<_> = defenders
                .supporters
                .iter()
                .zip(&sup)
                .map(|(u, hp)| wounded(u, *hp))
                .collect();
            let backers: Vec<_> = units.iter().collect();
            for (i, h) in hits.iter_mut().enumerate() {
                if h.round != round && !held.contains(&i) {
                    continue;
                }
                let u = view
                    .units
                    .iter()
                    .find(|u| u.id == h.unit)
                    .expect("visible ground attacker");
                let origin = UnitView {
                    pos: h.origin,
                    ..wounded(u, h.hp)
                };
                let stage = h.round;
                *h = hit_for(
                    view,
                    &projected,
                    &origin,
                    h.ranged,
                    guard.as_ref(),
                    &backers,
                );
                h.round = stage;
            }
        }

        let mut stage: Vec<(usize, &Hit)> = hits
            .iter()
            .enumerate()
            .filter(|(_, h)| h.round == round)
            .collect();
        if stage.is_empty() && (held.is_empty() || sup.is_empty()) {
            continue;
        }
        if ranged {
            // Resolution fires queued shots, then aircraft by id. A new shot joins the end
            // of the ground queue. Keep share indices in display order (selected first).
            stage.sort_by_key(|(_, h)| {
                if h.air {
                    (true, h.unit.0 as usize)
                } else {
                    (
                        false,
                        queue
                            .iter()
                            .position(|a| a.unit == h.unit)
                            .unwrap_or(queue.len()),
                    )
                }
            });
        } else {
            // Movement plans melee in unit-id order. Only sort the indexed hits, not the card.
            stage.sort_by_key(|(_, h)| h.unit);
        }
        let city_before = city;
        let garrison_alive_before = g.is_some_and(|hp| hp > 0);
        // A fallen city's garrison takes the whole stage directly, even if the
        // Walls of Constantinople have recovered while the city stayed at zero.
        // Movement fills an empty garrison slot before melee, even in a standing city.
        let entering = if !ranged && !garrison_alive_before {
            entering_guard(view, target, &stage, defenders.supporters, &sup)
        } else {
            None
        };
        let defended = garrison_alive_before || entering.is_some();
        let city_at_front =
            combat::city_tile_defender(city_before, defended) == combat::CityTileDefender::City;
        let supporters_before: Vec<bool> = sup.iter().map(|hp| *hp > 0).collect();
        // Hit by hit, in order: the city's HP absorbs first; what gets past it (all of a hit on
        // the garrison or on an emptied city) is shared evenly among the living defenders, the
        // remainder to the garrison, each share judged against the unit that takes it.
        // Held shots lead the movement round on the same snapshot as melee.
        // Keep them out of the melee list that chooses the guard and splits the reply.
        let fired = if entering.is_some() {
            std::mem::take(&mut held)
        } else {
            Vec::new()
        };
        for (i, h) in fired
            .iter()
            .map(|&i| (i, &hits[i]))
            .chain(stage.iter().copied())
        {
            // A garrison shields for the whole volley. Only ground shots at a city
            // already empty before the stage wait for movement.
            if ranged && city == 0 && !garrison_alive_before {
                if city_before > 0 || h.air {
                    if !shares[i].bombard(&mut population) {
                        continue;
                    }
                } else {
                    held.push(i);
                    continue;
                }
            }
            // Movement occupies empty ruins without striking the Walls.
            if !ranged && city_before == 0 && !defended {
                continue;
            }
            let direct_g = garrison_alive_before
                .then(|| combat::damage(h.to_garrison, h.garrison_defense, ROLL_MIN))
                .or_else(|| entering.map(|s| h.supporter_damage(s)));
            // Every hit planned against the city keeps its city damage as the split
            // denominator, even after an earlier hit in this stage emptied the city.
            let (base, past, empties) = if city_at_front {
                let absorbs = city > 0 || walls > 0;
                let d = h.city_damage();
                // The Walls bar first, then the city's HP (`combat::city_hit`).
                let hit = combat::city_hit(walls, city, d, h.percent);
                walls -= hit.walls;
                city -= hit.hp;
                shares[i].walls += hit.walls;
                shares[i].city_hp += hit.hp;
                (d, hit.past, absorbs)
            } else {
                let d = direct_g.expect("a hit on a fallen city's guard");
                (d, d, false)
            };
            // The battle event credits the full hit, even when another simultaneous
            // attack used up the last health. The displayed shares stay capped.
            if garrison_alive_before {
                shares[i].garrison_kill = shares[i].walls + shares[i].city_hp + past > 0;
            }
            if past <= 0 || base <= 0 {
                continue;
            }
            let mut dealt_past = 0;
            let mut living: Vec<Option<usize>> = Vec::new();
            if g.is_some_and(|hp| hp > 0) {
                living.push(None);
            }
            // The guard takes the remainder while alive. Remaining supporters stay in id order.
            if !ranged {
                living.extend(entering.filter(|&s| sup[s] > 0).map(Some));
                living.extend(
                    (0..sup.len())
                        .filter(|&s| sup[s] > 0 && Some(s) != entering)
                        .map(Some),
                );
            }
            let n = living.len() as i32;
            let mut overkill = living.is_empty();
            for (k, who) in living.into_iter().enumerate() {
                let part = past / n + if k == 0 { past % n } else { 0 };
                match who {
                    None => {
                        let hp = g.unwrap_or(0);
                        let share = combat::carried_share(direct_g.unwrap_or(0), part, base);
                        if empties {
                            carried_total += share.min(hp.max(0));
                        }
                        dealt_past += share.min(hp.max(0));
                        overkill |= share > hp;
                        g = Some(hp - share);
                    }
                    Some(s) => {
                        let direct = h.supporter_damage(s);
                        let share = combat::carried_share(direct, part, base);
                        dealt_past += share.min(sup[s].max(0));
                        overkill |= share > sup[s];
                        sup[s] -= share;
                    }
                }
            }
            // Rule 147: only aircraft spill past a fallen city's last defender.
            if h.air
                && city_before == 0
                && garrison_alive_before
                && walls <= 0
                && overkill
                && g.is_some_and(|hp| hp <= 0)
            {
                shares[i].bombard(&mut population);
            }
            shares[i].defenders += dealt_past;
        }
        if garrison_alive_before {
            let lethal = g.is_some_and(|hp| hp <= 0);
            for &(i, _) in &stage {
                let share = &mut shares[i];
                share.garrison_kill = crate::rules::battle::counts_for_kill(
                    share.garrison_kill,
                    city_at_front,
                    lethal,
                );
            }
        }
        if ranged {
            resnapshot = stage.len() > held.len();
            continue;
        }
        let strongest = stage.iter().copied().max_by_key(|(_, h)| {
            (
                if city_before > 0 {
                    h.to_city
                } else if let Some(s) = entering {
                    h.vs_supporters[s].0
                } else {
                    h.to_garrison
                },
                std::cmp::Reverse(h.unit),
            )
        });
        let Some((strongest_index, strongest_hit)) = strongest else {
            continue;
        };
        let defense = if city_before > 0 {
            strongest_hit.city_defense
        } else {
            strongest_hit.garrison_defense
        };
        let attack = if city_before > 0 {
            strongest_hit.to_city
        } else {
            strongest_hit.to_garrison
        };
        let n = stage.len() as i32;
        let falls = city == 0 && g.is_none_or(|hp| hp <= 0) && sup.iter().all(|hp| *hp <= 0);
        let mut retaliation = if city_before == 0 && !garrison_alive_before {
            0
        } else {
            combat::damage(defense, attack, ROLL_MIN)
        };
        for (s, alive) in supporters_before.iter().enumerate() {
            // The city replies in place of its guard. In ruins the guard replies itself.
            if *alive && !(city_before > 0 && Some(s) == entering) {
                let (attack, defense) = strongest_hit.vs_supporters[s];
                retaliation += combat::damage(defense, attack, ROLL_MIN);
            }
        }
        // The city and its guard have one reply between them for the whole turn.
        if replied {
            retaliation = 0;
        } else if stage.iter().any(|(i, _)| *i == primary) {
            reply_attackers = n as u32;
        }
        replied = true;
        resnapshot = true;
        let share_of = |i: usize| {
            retaliation / n
                + if i == strongest_index {
                    retaliation % n
                } else {
                    0
                }
        };
        if stage.iter().any(|(i, _)| *i == primary) {
            reply = share_of(primary);
        }
        captured = falls && stage.iter().any(|(i, h)| h.hp > share_of(*i));
        if captured {
            break;
        }
    }
    if !captured {
        for i in held {
            if !shares[i].bombard(&mut population) {
                continue;
            }
            let h = &hits[i];
            let hit = combat::city_hit(walls, 0, h.city_damage(), h.percent);
            walls -= hit.walls;
            shares[i].walls = hit.walls;
        }
    }
    if g.is_some_and(|hp| hp > 0) {
        for share in &mut shares {
            share.garrison_kill = false;
        }
    }
    Outcome {
        population,
        city,
        walls,
        garrison: g.map(|hp| hp.max(0)),
        supporters: sup.into_iter().map(|hp| hp.max(0)).collect(),
        captured,
        carried: carried_total,
        reply,
        reply_attackers,
        shares,
    }
}

/// The combined assault on the enemy city at `target` by `attacker` and the `alongside` attacks
/// the viewer has queued on the same tile. None when the single attack has no forecast or the
/// target is not a known enemy city (a garrison alone is not a city).
pub fn forecast_city_assault(
    view: &PlayerView,
    attacker: UnitId,
    target: crate::hex::Hex,
    mode: AttackMode,
    alongside: &[AlongsideAttack],
) -> Option<CityAssaultForecast> {
    forecast_city_assault_supported(view, attacker, target, mode, alongside, &[])
}

/// [`forecast_city_assault`] assuming the city's owner orders `supporters` (its visible
/// military units next to the city) into it this turn. They arrive after
/// the opening volley and share held shots and melee damage. Others are ignored.
pub fn forecast_city_assault_supported(
    view: &PlayerView,
    attacker: UnitId,
    target: crate::hex::Hex,
    mode: AttackMode,
    alongside: &[AlongsideAttack],
    supporters: &[UnitId],
) -> Option<CityAssaultForecast> {
    let forecast = super::forecast_attack_mode_quiet(view, attacker, target, mode)?;
    project(
        view, attacker, target, &forecast, alongside, supporters, None,
    )
}

/// Resolve the viewer's approaches before pooling attacks by contact round.
pub fn forecast_city_assault_with_movement(
    view: &PlayerView,
    attacker: UnitId,
    target: crate::Hex,
    mode: AttackMode,
    alongside: &[AlongsideAttack],
    movement: Option<&AssaultMovement>,
) -> Option<CityAssaultForecast> {
    let forecast = super::forecast_attack_mode_quiet(view, attacker, target, mode)?;
    project(view, attacker, target, &forecast, alongside, &[], movement)
}

/// Price exposed garrisons with the same staged damage as a real volley. Only the
/// viewer's visible ground shooters are known. Enemy hangars and orders stay private.
pub fn visible_volley_kills(view: &PlayerView, city: &CityView, guard: &UnitView) -> bool {
    let mut hits: Vec<_> = view
        .units
        .iter()
        .filter(|u| {
            u.ranged > 0
                && u.hp > 0
                && u.occupation_lock.is_none()
                && !crate::data::is_aircraft(u.kind)
                && view.at_war(guard.owner, u.owner)
                && super::ranged_shot_clear(view, u, city.pos)
        })
        .map(|u| hit_for(view, city, u, true, Some(guard), &[]))
        .collect();
    if hits.is_empty() {
        return false;
    }
    hits.sort_by_key(|h| h.unit);
    run(
        view,
        &mut hits,
        usize::MAX,
        city,
        &[],
        &Defenders {
            garrison: Some(guard),
            supporters: &[],
        },
    )
    .garrison
        == Some(0)
}

fn exposed_after_capture(view: &PlayerView, city: &CityView, att: &UnitView, hp: i32) -> bool {
    if hp <= 0 || city.occupation_lock.is_none() || super::sacks_city(view, city) {
        return false;
    }
    let mut guard = att.clone();
    guard.pos = city.pos;
    guard.fortify = 0;
    guard.hp = if view.faction_of(att.owner) == Faction::Sparta
        && !view
            .rule_experiments
            .rule_off(crate::experiments::FactionRule::SpartaCaptureHeal)
        && crate::data::unit_class(att.kind) == Some(UnitClass::Melee)
    {
        crate::data::UNIT_HP
    } else {
        hp
    };
    let mut taken = city.clone();
    taken.owner = att.owner;
    taken.hp = 0;
    visible_volley_kills(view, &taken, &guard)
}

pub(super) fn project(
    view: &PlayerView,
    attacker: UnitId,
    target: crate::Hex,
    forecast: &super::BattleForecast,
    alongside: &[AlongsideAttack],
    supporters: &[UnitId],
    movement: Option<&AssaultMovement>,
) -> Option<CityAssaultForecast> {
    let city = view
        .cities
        .iter()
        .find(|c| c.pos == target && view.at_war(view.me, c.owner))?;
    let plane;
    let att = if let Some(u) = view.units.iter().find(|u| u.id == attacker) {
        u
    } else {
        plane = super::aircraft_strike_unit(view, attacker, target)?;
        &plane
    };
    let air = crate::data::is_aircraft(att.kind);
    let garrison = forecast
        .garrison
        .as_ref()
        .and_then(|g| view.units.iter().find(|u| u.id == g.unit));
    let mut backers: Vec<&UnitView> = view
        .units
        .iter()
        .filter(|u| {
            supporters.contains(&u.id)
                && u.owner == city.owner
                && u.military
                && u.hp > 0
                && u.pos.distance(city.pos) == 1
        })
        .collect();
    backers.sort_by_key(|u| u.id);
    let ranged = forecast.ranged;
    // The primary attacker's hit at a given HP: the city's shot, fired before movement, wounds a
    // melee attacker and so weakens its charge (a ranged strike is planned from the same snapshot).
    let primary_at = |hp: i32| -> Hit {
        let mut u = att.clone();
        u.hp = hp;
        hit_for(view, city, &u, ranged, garrison, &backers)
    };
    let mut others = Vec::new();
    let mut seen = vec![att.id];
    for a in alongside {
        if seen.contains(&a.unit) {
            continue;
        }
        if let Some(h) = alongside_hit(view, city, att.id, a, garrison, &backers) {
            seen.push(a.unit);
            others.push(h);
        }
    }
    // The city's Air Defence meets the first strike in aircraft-id order, once a turn; a Stealth
    // Bomber passes it (`rules::air::air_defence_at`). That strike does not land.
    let intercepted = city
        .has_air_defence
        .then(|| {
            others
                .iter()
                .filter(|h| h.air)
                .map(|h| (h.unit, h.kind))
                .chain(air.then_some((att.id, att.kind)))
                .filter(|(_, kind)| *kind != UnitKind::StealthBomber)
                .min_by_key(|(unit, _)| *unit)
        })
        .flatten();
    others.retain(|h| Some(h.unit) != intercepted.map(|(unit, _)| unit));
    let shot: Option<(UnitId, i32)> = super::city_strike_target(view, city).and_then(|id| {
        let target = view.units.iter().find(|u| u.id == id)?;
        if id != att.id && !others.iter().any(|h| h.unit == id) {
            return None;
        }
        let strike = super::forecast_city_strike(view, city, target, target.pos)?;
        Some((id, strike.expected_damage(target.hp)))
    });
    let shot_at = |unit: UnitId| shot.filter(|(id, _)| *id == unit).map_or(0, |(_, d)| d);
    let defenders = Defenders {
        garrison,
        supporters: &backers,
    };
    // A melee attacker the shot destroys never attacks; a ranged strike still lands.
    let left = forecast.attacker_hp - shot_at(att.id);
    let mut hits: Vec<Hit> = Vec::new();
    let stopped = intercepted.is_some_and(|(id, _)| id == att.id);
    let primary = if !stopped && (left > 0 || ranged) {
        hits.push(primary_at(if ranged { forecast.attacker_hp } else { left }));
        0
    } else {
        usize::MAX
    };
    for h in &others {
        let damage = shot_at(h.unit);
        if !h.ranged && h.hp <= damage {
            continue;
        }
        if damage > 0 && !h.ranged {
            let Some(mut u) = view.units.iter().find(|u| u.id == h.unit).cloned() else {
                continue;
            };
            u.hp -= damage;
            hits.push(hit_for(view, city, &u, false, garrison, &backers));
        } else {
            hits.push(h.clone());
        }
    }
    let mut blocked = Vec::new();
    if let Some(moves) = movement {
        let departing = moves
            .departing
            .iter()
            .copied()
            .filter(|id| view.units.iter().any(|u| u.id == *id && u.owner == view.me))
            .collect();
        let mut reserved = Vec::new();
        // Movement assigns the first landing in unit-id order. Keep the display order intact.
        let mut charges: Vec<_> = hits.iter_mut().filter(|h| !h.ranged).collect();
        charges.sort_by_key(|h| h.unit);
        for h in charges {
            let Some(route) = moves.routes.iter().find(|r| r.unit == h.unit) else {
                continue;
            };
            let u = view
                .units
                .iter()
                .find(|u| u.id == h.unit && u.owner == view.me)?;
            let Some((round, positions)) = super::combined::melee_arrival_round_for_path(
                view,
                u,
                target,
                &route.path,
                &Default::default(),
                &departing,
            ) else {
                blocked.push(h.unit);
                continue;
            };
            if let Some(first) = positions.get(1) {
                if reserved.contains(first) {
                    blocked.push(h.unit);
                    continue;
                }
                reserved.push(*first);
            }
            h.round = round;
            h.origin = positions[round - 1];
            if h.origin != u.pos {
                let moved = UnitView {
                    pos: h.origin,
                    hp: h.hp,
                    ..u.clone()
                };
                *h = hit_for(view, city, &moved, false, garrison, &backers);
                h.round = round;
            }
        }
        hits.retain(|h| !blocked.contains(&h.unit));
        others.retain(|h| !blocked.contains(&h.unit));
    }
    let arrived = !blocked.contains(&att.id);
    let primary = if arrived { primary } else { usize::MAX };
    let out = run(view, &mut hits, primary, city, alongside, &defenders);
    let percent = |yes: bool| if yes { 100 } else { 0 };
    let attacks = u32::from(arrived) + others.len() as u32;
    let can_capture = (arrived && !ranged) || others.iter().any(|h| !h.ranged);
    let liberated_to = garrison
        .filter(|u| {
            u.owner == city.owner
                && out.garrison == Some(0)
                && out.supporters.iter().all(|hp| *hp == 0)
                && !out.captured
        })
        .and_then(|u| u.occupation_lock)
        .or_else(|| city.freed_for.filter(|_| out.captured));
    Some(CityAssaultForecast {
        liberated_to,
        garrison_at_risk: arrived
            && out.captured
            && !ranged
            && exposed_after_capture(view, city, att, left - out.reply),
        attacks,
        city_hp: city.hp,
        city_hp_after: out.city,
        walls_hp: city.walls_hp,
        walls_hp_after: out.walls,
        walls_break_chance: percent(city.walls_hp > 0 && out.walls <= 0),
        garrison: garrison.map(|u| AssaultGarrison {
            unit: u.id,
            owner: u.owner,
            kind: u.kind,
            hp: u.hp,
            hp_after: out.garrison.unwrap_or(0),
            destroyed_chance: percent(out.garrison.is_some_and(|hp| hp <= 0)),
            carried: out.carried,
        }),
        supporters: backers
            .iter()
            .enumerate()
            .map(|(k, u)| AssaultSupporter {
                unit: u.id,
                kind: u.kind,
                hp: u.hp,
                hp_after: out.supporters[k],
                destroyed_chance: percent(out.supporters[k] <= 0),
            })
            .collect(),
        reply: out.reply,
        reply_attackers: movement.map(|_| out.reply_attackers),
        capture_chance: percent(out.captured),
        can_capture,
        sack_gold: if can_capture {
            super::sack_gold(view, city, out.population)
        } else {
            None
        },
        shares: (arrived && !stopped)
            .then_some((att.id, att.kind, ranged, air))
            .into_iter()
            .chain(others.iter().map(|h| (h.unit, h.kind, h.ranged, h.air)))
            .map(|(unit, kind, ranged, air)| {
                // A melee attacker killed by city fire never landed its attack.
                out.shares
                    .iter()
                    .find(|share| share.unit == unit)
                    .cloned()
                    .unwrap_or_else(|| AssaultShare::empty(unit, kind, ranged, air))
            })
            .chain(intercepted.map(|(unit, kind)| AssaultShare {
                intercepted: true,
                ..AssaultShare::empty(unit, kind, true, true)
            }))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::spawn_unit;
    use crate::types::VeteranPerk;
    use crate::view::player_view;
    use crate::view::tests::{P0, P2, add_city, at, test_state};
    use crate::{Order, UnitKind, resolve_turn, visibility};
    use std::collections::BTreeMap;

    /// #2106: a Tank's assault on a walled city counts the two Bombers ordered on it this turn,
    /// matches resolution, and gives each attack its share.
    #[test]
    fn assault_forecast_counts_air_strikes_on_the_city_and_splits_the_shares() {
        let mut s = test_state(16, 12);
        let city_pos = at(8, 5);
        let cid = add_city(&mut s, P2, city_pos, 4);
        s.cities
            .get_mut(&cid)
            .unwrap()
            .buildings
            .insert(crate::BuildingKind::Walls);
        let home = add_city(&mut s, P0, at(3, 5), 3);
        crate::rules::air::base_new(&mut s, home, UnitKind::Bomber);
        crate::rules::air::base_new(&mut s, home, UnitKind::Bomber);
        let planes: Vec<UnitId> = s.aircraft.iter().map(|a| a.id).collect();
        let tank = spawn_unit(&mut s, P0, UnitKind::Tank, at(7, 5));
        visibility::update_explored(&mut s);
        let view = player_view(&s, P0);
        let walls_before = view.cities.iter().find(|c| c.id == cid).unwrap().walls_hp;
        assert!(walls_before > 0, "the city has a Walls bar");

        let alone =
            forecast_city_assault(&view, tank, city_pos, AttackMode::Melee, &[]).expect("alone");
        let alongside: Vec<AlongsideAttack> = planes
            .iter()
            .map(|&unit| AlongsideAttack {
                unit,
                mode: AttackMode::Ranged,
            })
            .collect();
        let pooled = forecast_city_assault(&view, tank, city_pos, AttackMode::Melee, &alongside)
            .expect("pooled");
        assert_eq!(pooled.attacks, 3, "both strikes are pooled with the Tank");
        assert!(
            pooled.walls_hp_after + pooled.city_hp_after
                < alone.walls_hp_after + alone.city_hp_after,
            "the strikes add damage: {pooled:?} vs {alone:?}"
        );
        assert_eq!(pooled.shares.len(), 3);
        assert_eq!(pooled.shares[0].unit, tank);
        assert!(
            pooled.shares[1..]
                .iter()
                .all(|x| x.air && x.ranged && !x.intercepted)
        );
        let walls_dealt: i32 = pooled.shares.iter().map(|x| x.walls).sum();
        let hp_dealt: i32 = pooled.shares.iter().map(|x| x.city_hp).sum();
        assert_eq!(walls_dealt, pooled.walls_hp - pooled.walls_hp_after);
        assert_eq!(hp_dealt, pooled.city_hp - pooled.city_hp_after);

        let mut orders = vec![Order::MoveUnit {
            unit: tank,
            to: city_pos,
        }];
        orders.extend(planes.iter().map(|&plane| Order::AirStrike {
            plane,
            target: city_pos,
        }));
        let (next, _) = resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
        let after = player_view(&next, P0);
        let city = after.cities.iter().find(|c| c.id == cid).expect("city");
        assert_eq!(
            (city.walls_hp, city.hp),
            (pooled.walls_hp_after, pooled.city_hp_after),
            "the pooled forecast matches resolution"
        );
    }

    /// #2106: the city's Air Defence stops the first strike (lowest aircraft id); the pooled
    /// forecast leaves it out, lists it as stopped, and still matches resolution.
    #[test]
    fn assault_forecast_leaves_out_the_strike_an_air_defence_stops() {
        let mut s = test_state(16, 12);
        let city_pos = at(8, 5);
        let cid = add_city(&mut s, P2, city_pos, 4);
        let c = s.cities.get_mut(&cid).unwrap();
        c.buildings.insert(crate::BuildingKind::Walls);
        c.buildings.insert(crate::BuildingKind::AirDefence);
        let home = add_city(&mut s, P0, at(3, 5), 3);
        crate::rules::air::base_new(&mut s, home, UnitKind::Bomber);
        crate::rules::air::base_new(&mut s, home, UnitKind::Bomber);
        let planes: Vec<UnitId> = s.aircraft.iter().map(|a| a.id).collect();
        let tank = spawn_unit(&mut s, P0, UnitKind::Tank, at(7, 5));
        visibility::update_explored(&mut s);
        let view = player_view(&s, P0);
        let alongside: Vec<AlongsideAttack> = planes
            .iter()
            .map(|&unit| AlongsideAttack {
                unit,
                mode: AttackMode::Ranged,
            })
            .collect();
        let pooled = forecast_city_assault(&view, tank, city_pos, AttackMode::Melee, &alongside)
            .expect("pooled");
        assert_eq!(pooled.attacks, 2, "one strike is stopped");
        let stopped: Vec<_> = pooled.shares.iter().filter(|x| x.intercepted).collect();
        assert_eq!(stopped.len(), 1);
        assert_eq!(stopped[0].unit, *planes.iter().min().unwrap());

        let mut orders = vec![Order::MoveUnit {
            unit: tank,
            to: city_pos,
        }];
        orders.extend(planes.iter().map(|&plane| Order::AirStrike {
            plane,
            target: city_pos,
        }));
        let (next, _) = resolve_turn(&s, &BTreeMap::from([(P0, orders)]));
        let after = player_view(&next, P0);
        let city = after.cities.iter().find(|c| c.id == cid).expect("city");
        assert_eq!(
            (city.walls_hp, city.hp),
            (pooled.walls_hp_after, pooled.city_hp_after)
        );
    }

    #[test]
    fn assault_forecast_matches_resolution_for_deadeye_vs_wounded_garrison() {
        let mut s = test_state(16, 12);
        let city_pos = at(6, 5);
        let cid = add_city(&mut s, P2, city_pos, 1);
        s.cities.get_mut(&cid).unwrap().hp = 10;

        let gid = spawn_unit(&mut s, P2, UnitKind::Spearman, city_pos);
        s.units.get_mut(&gid).unwrap().hp = 60;

        let aid = spawn_unit(&mut s, P0, UnitKind::Archer, at(4, 5));
        {
            let atk = s.units.get_mut(&aid).unwrap();
            atk.xp = 30;
            atk.promotions = vec![VeteranPerk::Volley, VeteranPerk::Deadeye];
        }

        visibility::update_explored(&mut s);
        let view = player_view(&s, P0);
        let forecast = forecast_city_assault(&view, aid, city_pos, AttackMode::Ranged, &[])
            .expect("assault forecast");
        let forecast_gar_hp = forecast.garrison.expect("garrison forecast").hp_after;
        assert!(
            forecast_gar_hp < 60,
            "overflow should hit the wounded garrison"
        );

        let orders = BTreeMap::from([(
            P0,
            vec![Order::RangedAttack {
                unit: aid,
                target: city_pos,
            }],
        )]);
        let (next, _) = resolve_turn(&s, &orders);
        let resolved_gar_hp = next.units.get(&gid).map_or(0, |u| u.hp);
        assert_eq!(
            forecast_gar_hp, resolved_gar_hp,
            "Deadeye assault forecast must match resolution against wounded garrison"
        );
    }

    #[test]
    fn assault_forecast_matches_resolution_for_incoming_hold_the_line_supporter() {
        let run_case = |promoted: bool| {
            let mut s = test_state(16, 12);
            let city_pos = at(6, 5);
            let cid = add_city(&mut s, P2, city_pos, 1);
            // Low city HP so the Pikeman's melee hit overflows into the incoming supporter.
            s.cities.get_mut(&cid).unwrap().hp = 10;

            // Supporter starts on non-city Plains adjacent to city and marches into the city.
            let sid = spawn_unit(&mut s, P2, UnitKind::Spearman, at(7, 5));
            {
                let sup = s.units.get_mut(&sid).unwrap();
                sup.xp = 30;
                if promoted {
                    sup.promotions = vec![VeteranPerk::Bulwark, VeteranPerk::HoldTheLine];
                }
            }

            let aid = spawn_unit(&mut s, P0, UnitKind::Pikeman, at(5, 5));

            visibility::update_explored(&mut s);
            let view = player_view(&s, P0);
            let forecast = forecast_city_assault_supported(
                &view,
                aid,
                city_pos,
                AttackMode::Melee,
                &[],
                &[sid],
            )
            .expect("assault forecast");
            let forecast_sup_hp = forecast
                .supporters
                .iter()
                .find(|x| x.unit == sid)
                .expect("supporter in forecast")
                .hp_after;

            let orders = BTreeMap::from([
                (
                    P0,
                    vec![Order::MoveUnit {
                        unit: aid,
                        to: city_pos,
                    }],
                ),
                (
                    P2,
                    vec![Order::MoveUnit {
                        unit: sid,
                        to: city_pos,
                    }],
                ),
            ]);
            let (next, _) = resolve_turn(&s, &orders);
            let resolved_sup_hp = next.units.get(&sid).map_or(0, |u| u.hp);
            (forecast_sup_hp, resolved_sup_hp)
        };

        let (promoted_forecast_hp, promoted_resolved_hp) = run_case(true);
        let (unpromoted_forecast_hp, unpromoted_resolved_hp) = run_case(false);

        assert!(
            promoted_resolved_hp < 100 && unpromoted_resolved_hp < 100,
            "overflow damage must reach the incoming supporter (promoted={promoted_resolved_hp}, unpromoted={unpromoted_resolved_hp})"
        );
        assert!(
            promoted_resolved_hp > unpromoted_resolved_hp,
            "Hold the Line must reduce overflow damage on the city tile (promoted={promoted_resolved_hp}, unpromoted={unpromoted_resolved_hp})"
        );
        assert_eq!(
            promoted_forecast_hp, promoted_resolved_hp,
            "Hold the Line supporter defending on city tile must match between forecast and resolution"
        );
        assert_eq!(
            unpromoted_forecast_hp, unpromoted_resolved_hp,
            "unpromoted supporter defending on city tile must match between forecast and resolution"
        );
    }
}

#[cfg(test)]
mod relief_tests;
