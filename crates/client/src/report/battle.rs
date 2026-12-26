//! Battles as report lines: who hit what, where, from where and what it cost (the battle half of
//! `app/src/format.ts`, with `siege.ts::allocateCityDamage` and `cityHits`).

use super::names::{cap, count, list, lower, plural_unit, unit_item, with_article, with_the};
use super::{Category, Ctx, ReportLine, Tone, line};
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::events::{Attacker, Defender};
use legatum_core::{CityId, Event, Hex, PlayerId, UnitId, UnitKind};

/// One battle event, by its place in the turn's events.
#[derive(Clone, Copy)]
pub struct Battle<'a> {
    pub i: usize,
    pub attacker: Attacker,
    pub attacker_owner: PlayerId,
    pub defender: &'a Defender,
    pub at: Hex,
    pub attacker_at: Option<Hex>,
    pub damage_to_attacker: i32,
    pub damage_to_defender: i32,
    pub attacker_hp_after: i32,
    pub defender_hp_after: i32,
    pub ranged: bool,
    pub air_strike: bool,
    pub meeting: bool,
    pub defender_leaving: bool,
}

/// What a battle was fought over.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    City(CityId),
    Unit(UnitId),
}

impl Battle<'_> {
    pub fn target(&self) -> Target {
        match *self.defender {
            Defender::City { city, .. } => Target::City(city),
            Defender::Unit { unit, .. } => Target::Unit(unit),
        }
    }

    pub fn defender_owner(&self) -> PlayerId {
        match *self.defender {
            Defender::City { owner, .. } | Defender::Unit { owner, .. } => owner,
        }
    }

    pub fn defender_unit(&self) -> Option<(UnitId, UnitKind)> {
        match *self.defender {
            Defender::Unit {
                unit, unit_kind, ..
            } => Some((unit, unit_kind)),
            Defender::City { .. } => None,
        }
    }
}

pub fn battles(events: &[VisibleEvent]) -> Vec<Battle<'_>> {
    events
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            VisibleEvent::Complete(Event::Battle {
                attacker,
                attacker_owner,
                defender,
                at,
                attacker_at,
                damage_to_attacker,
                damage_to_defender,
                attacker_hp_after,
                defender_hp_after,
                ranged,
                air_strike,
                meeting,
                defender_leaving,
                ..
            }) => Some(Battle {
                i,
                attacker: *attacker,
                attacker_owner: *attacker_owner,
                defender,
                at: *at,
                attacker_at: *attacker_at,
                damage_to_attacker: *damage_to_attacker,
                damage_to_defender: *damage_to_defender,
                attacker_hp_after: *attacker_hp_after,
                defender_hp_after: *defender_hp_after,
                ranged: *ranged,
                air_strike: *air_strike,
                meeting: *meeting,
                defender_leaving: *defender_leaving,
            }),
            _ => None,
        })
        .collect()
}

type Groups<'a> = Vec<(Target, Vec<Battle<'a>>)>;

pub fn group<'g, 'a>(
    groups: &'g [(Target, Vec<Battle<'a>>)],
    t: Target,
) -> Option<&'g [Battle<'a>]> {
    groups
        .iter()
        .find(|(g, _)| *g == t)
        .map(|(_, b)| b.as_slice())
}

fn grouped<'a>(ctx: &Ctx<'a>, pick: impl Fn(&Battle) -> bool) -> Groups<'a> {
    let mut out: Groups = Vec::new();
    for b in ctx
        .battles
        .iter()
        .filter(|b| b.attacker.unit().is_some() && pick(b))
    {
        match out.iter_mut().find(|(t, _)| *t == b.target()) {
            Some((_, g)) => g.push(*b),
            None => out.push((b.target(), vec![*b])),
        }
    }
    out
}

/// Melee battles by defender, only where several attackers hit it (the counterattack is split).
pub fn combined_assaults<'a>(ctx: &Ctx<'a>) -> Groups<'a> {
    let mut out = grouped(ctx, |b| !b.ranged && !b.meeting);
    out.retain(|(_, g)| g.len() > 1);
    out
}

/// Ranged battles by defender, only volleys: several attackers at once, sharing the defender's final health.
pub fn ranged_volleys<'a>(ctx: &Ctx<'a>) -> Groups<'a> {
    let mut out = grouped(ctx, |b| b.ranged);
    out.retain(|(_, g)| {
        g.iter().any(|b| b.attacker != g[0].attacker)
            && g.iter()
                .all(|b| b.defender_hp_after == g[0].defender_hp_after)
    });
    out
}

/// One strike's part in a city's losses (TS `CityStrikeAllocation`).
#[derive(Clone, Copy)]
struct Strike {
    walls: i32,
    walls_after: Option<i32>,
    hp: i32,
}

/// TS `CityDamageAllocation`.
struct CityDamage {
    /// False when the city's bars before the turn are unknown and it is at 0 health.
    split_known: bool,
    hp_before: i32,
    hp_lost: i32,
    walls_before: Option<i32>,
    walls_after: Option<i32>,
    walls_lost: i32,
    strikes: Vec<Strike>,
}

/// TS `allocateCityDamage`: reported damage split between Walls and health.
fn allocate_city_damage(
    damages: &[i32],
    hp_after: i32,
    hp_before: Option<i32>,
    walls_before: Option<i32>,
) -> CityDamage {
    let total: i32 = damages.iter().sum();
    let known_hp = hp_before.filter(|hp| *hp >= hp_after);
    let observed = known_hp.map(|hp| hp - hp_after);
    if known_hp.is_none() && hp_after <= 0 && walls_before.is_none_or(|w| total > w) {
        return CityDamage {
            split_known: false,
            hp_before: hp_after,
            hp_lost: 0,
            walls_before,
            walls_after: walls_before,
            walls_lost: 0,
            strikes: vec![
                Strike {
                    walls: 0,
                    walls_after: None,
                    hp: 0
                };
                damages.len()
            ],
        };
    }
    let (walls_budget, bar) = match (walls_before, observed) {
        (Some(w), _) if w > 0 => {
            let budget = w.min((total - observed.unwrap_or(0)).max(0));
            (budget, (budget > 0).then_some(w))
        }
        // Walls are inferred only when the city kept health and lost less of it than the damage.
        (None, Some(lost)) if hp_after > 0 && lost < total => (total - lost, None),
        _ => (0, None),
    };
    let hp_budget = observed.unwrap_or((total - walls_budget).max(0));
    let (mut walls_rem, mut hp_rem, mut walls_now) = (walls_budget, hp_budget, bar);
    let strikes = damages
        .iter()
        .map(|damage| {
            let walls = walls_rem.min(*damage);
            walls_rem -= walls;
            walls_now = walls_now.map(|w| w - walls);
            let hp = hp_rem.min(damage - walls);
            hp_rem -= hp;
            Strike {
                walls,
                walls_after: walls_now,
                hp,
            }
        })
        .collect();
    let walls_lost = walls_budget - walls_rem;
    let hp_before = known_hp.unwrap_or(hp_after + hp_budget - hp_rem);
    CityDamage {
        split_known: true,
        hp_before,
        hp_lost: hp_before - hp_after,
        walls_before: bar,
        walls_after: bar.map(|w| w - walls_lost),
        walls_lost,
        strikes,
    }
}

/// TS `cityBattleAllocation`: this battle's part, among every hit the city took from units this turn.
fn city_strike(ctx: &Ctx, b: &Battle) -> Option<(bool, Strike)> {
    let Target::City(city) = b.target() else {
        return None;
    };
    if b.damage_to_defender <= 0 {
        return None;
    }
    let hits: Vec<&Battle> = ctx
        .battles
        .iter()
        .filter(|x| {
            x.target() == b.target() && x.attacker.unit().is_some() && x.damage_to_defender > 0
        })
        .collect();
    let at = hits.iter().position(|x| x.i == b.i)?;
    let damage: Vec<i32> = hits.iter().map(|x| x.damage_to_defender).collect();
    let after = hits.iter().map(|x| x.defender_hp_after).min()?;
    let all = allocate_city_damage(
        &damage,
        after,
        ctx.city_hp_before(city),
        ctx.city_walls_before(city),
    );
    Some((all.split_known, all.strikes[at]))
}

/// TS `battleFrom`: " from 2 tiles NE", " from out of sight".
pub fn from_where(ctx: &Ctx, b: &Battle) -> String {
    if b.attacker.unit().is_none() {
        return String::new();
    }
    let Some(from) = b.attacker_at else {
        return if ctx.mine(b.attacker_owner) {
            String::new()
        } else {
            " from out of sight".into()
        };
    };
    match b.at.distance(from) {
        0 => String::new(),
        n => format!(
            " from {} {}",
            count(n as usize, "tile", "tiles"),
            crate::city::bearing(b.at, from)
        ),
    }
}

/// TS `battleWhere`: a camp the player knows on the tile is named.
fn battle_where(ctx: &Ctx, h: Hex) -> String {
    if !ctx.camp_at(h) {
        return ctx.at(h);
    }
    match ctx.place(h) {
        Some(p) if p.contains(" of ") => format!("at the camp {p}"),
        Some(p) => format!("at the camp near {p}"),
        None => "at this camp".into(),
    }
}

/// Where a fight was, after its target's name, with a space before it. A city's name already says it: never "your
/// city Tara at Tara".
fn target_where(ctx: &Ctx, b: &Battle) -> String {
    let place = battle_where(ctx, b.at);
    match b.target() {
        Target::City(city) if place == format!("at {}", ctx.city(city)) => String::new(),
        _ => format!(" {place}"),
    }
}

/// The attacker's name; an aircraft whose hangar the player can't see is "air strike".
fn striker(ctx: &Ctx, unit: UnitId, b: &Battle) -> String {
    if b.air_strike && ctx.unit_kind(unit).is_none() {
        format!("{} air strike", ctx.possessive(b.attacker_owner))
    } else {
        ctx.unit(unit, b.attacker_owner, None)
    }
}

/// The target mid-sentence: "your Archer", "the Barbarian Archer", "Sparta's city Argos".
fn target_name(ctx: &Ctx, b: &Battle) -> String {
    let owner = b.defender_owner();
    match *b.defender {
        // Without its name when the player has never seen it: "Sparta's city".
        Defender::City { city, .. } => format!("{} city {}", ctx.whose(owner), ctx.city(city))
            .trim_end_matches(" a city")
            .into(),
        Defender::Unit {
            unit, unit_kind, ..
        } => {
            let name = lower(ctx.unit(unit, owner, Some(unit_kind)));
            if owner.is_barbarian() {
                format!("the {name}")
            } else {
                name
            }
        }
    }
}

/// TS `battleSides`: how the losses name the attacker and the target: "your Archer" and "the Scout", or a city by its
/// name. Two units with one name are told apart by their owners.
fn sides(ctx: &Ctx, b: &Battle, attacker: UnitId) -> (String, String) {
    let short = |owner: PlayerId, name: &str| {
        format!("{} {name}", if owner == ctx.me() { "your" } else { "the" })
    };
    let atk = ctx.unit_name(attacker, b.attacker_owner, None);
    let def = match *b.defender {
        Defender::City { city, .. } => {
            let name = match ctx.city(city) {
                unseen if unseen == "a city" => "the city".into(),
                name => name,
            };
            return (short(b.attacker_owner, &atk), name);
        }
        Defender::Unit {
            unit, unit_kind, ..
        } => ctx.unit_name(unit, b.defender_owner(), Some(unit_kind)),
    };
    if atk != def {
        return (
            short(b.attacker_owner, &atk),
            short(b.defender_owner(), &def),
        );
    }
    let full = |owner: PlayerId| {
        if owner.is_barbarian() {
            format!("the Barbarian {atk}")
        } else {
            format!("{} {atk}", ctx.whose(owner))
        }
    };
    (full(b.attacker_owner), full(b.defender_owner()))
}

/// TS `assaultForce`: "your 3 Spartan Hoplites", "Sparta's 2 Archers and Scout".
pub fn force(ctx: &Ctx, fights: &[Battle]) -> String {
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for b in fights {
        let Some(unit) = b.attacker.unit() else {
            continue;
        };
        let name = if b.air_strike && ctx.unit_kind(unit).is_none() {
            "air strike".into()
        } else {
            ctx.unit_name(unit, b.attacker_owner, None)
        };
        match kinds.iter_mut().find(|(k, _)| *k == name) {
            Some((_, n)) => *n += 1,
            None => kinds.push((name, 1)),
        }
    }
    let parts: Vec<String> = kinds
        .into_iter()
        .map(|(name, n)| match n {
            1 => name,
            _ => format!("{n} {}", plural_unit(&name)),
        })
        .collect();
    let owner = fights[0].attacker_owner;
    let whose = if fights.iter().any(|b| b.attacker_owner != owner) {
        String::new()
    } else if owner.is_barbarian() {
        "barbarian ".into()
    } else {
        format!("{} ", ctx.whose(owner))
    };
    format!("{whose}{}", list(&parts))
}

/// TS `counterSplit`: "−7 each", or "−8, −7, −7" when the strongest took the remainder.
pub fn counter_split(fights: &[Battle]) -> String {
    let mut taken: Vec<i32> = fights.iter().map(|b| b.damage_to_attacker).collect();
    taken.sort_by_key(|n| std::cmp::Reverse(*n));
    if taken.iter().all(|n| *n == taken[0]) {
        format!("−{} each", taken[0])
    } else {
        let each: Vec<String> = taken.iter().map(|n| format!("−{n}")).collect();
        each.join(", ")
    }
}

fn battle_tone(ctx: &Ctx, b: &Battle) -> Tone {
    let attacking = ctx.mine(b.attacker_owner);
    if attacking == ctx.mine(b.defender_owner()) {
        return Tone::Neutral;
    }
    let (my_hp, their_hp, lost, dealt) = if attacking {
        (
            b.attacker_hp_after,
            b.defender_hp_after,
            b.damage_to_attacker,
            b.damage_to_defender,
        )
    } else {
        (
            b.defender_hp_after,
            b.attacker_hp_after,
            b.damage_to_defender,
            b.damage_to_attacker,
        )
    };
    let good = if my_hp <= 0 {
        false
    } else if their_hp <= 0 {
        true
    } else if b.meeting {
        dealt >= lost
    } else {
        attacking
    };
    if good { Tone::Good } else { Tone::Bad }
}

/// TS `cityShotLine`: a city's automatic shot.
fn city_shot(ctx: &Ctx, b: &Battle, city: CityId) -> ReportLine {
    let name = ctx.city(city);
    let shooter = if b.attacker_owner == ctx.me() {
        name
    } else {
        format!("{} city {name}", ctx.whose(b.attacker_owner))
    };
    let owner = b.defender_owner();
    let target = match *b.defender {
        Defender::Unit {
            unit, unit_kind, ..
        } => lower(ctx.unit(unit, owner, Some(unit_kind))),
        Defender::City { city, .. } => format!("city {}", ctx.city(city)),
    };
    let place = if ctx.place(b.at).is_some() {
        format!(" {}", ctx.at(b.at))
    } else {
        String::new()
    };
    let left = if b.defender_hp_after <= 0 {
        ", destroyed".into()
    } else {
        format!(" ({} left)", b.defender_hp_after)
    };
    let damage = b.damage_to_defender;
    let text = format!("{shooter} fired on {target}{place}: −{damage} health{left}");
    line(Category::Combat, cap(&text))
        .at(b.at)
        .players([b.attacker_owner, owner])
        .weight(if ctx.mine(b.attacker_owner) || ctx.mine(owner) {
            2
        } else {
            1
        })
        .tone(battle_tone(ctx, b))
        .whole(true)
}

/// Mobile aircraft meet over the target. Only a battery defends from its home city.
fn interception(ctx: &Ctx, b: &Battle, attacker: UnitId, fighter: UnitKind) -> ReportLine {
    let (guard, raider) = (b.defender_owner(), b.attacker_owner);
    let dogfight = b.air_strike && b.meeting && b.damage_to_defender > 0;
    let home = ctx
        .place(b.at)
        .filter(|p| !p.contains(" of "))
        .map(|p| {
            if b.meeting {
                format!(" over {p}")
            } else {
                format!(" from {p}")
            }
        })
        .unwrap_or_default();
    let kind = ctx.unit_kind(attacker);
    if dogfight {
        let craft = |owner, kind, hp: i32, damage| {
            let name = legatum_core::data::unit_name(kind);
            let outcome = if hp <= 0 {
                "shot down".into()
            } else {
                format!("−{damage} health")
            };
            format!("{} {name} ({outcome})", ctx.whose(owner))
        };
        let first = craft(
            raider,
            kind.unwrap_or(UnitKind::Fighter),
            b.attacker_hp_after,
            b.damage_to_attacker,
        );
        let second = craft(guard, fighter, b.defender_hp_after, b.damage_to_defender);
        return line(
            Category::Combat,
            format!("Dogfight{home}: {first} and {second}."),
        )
        .at(b.at)
        .players([raider, guard])
        .weight(if ctx.mine(guard) || ctx.mine(raider) {
            2
        } else {
            1
        })
        .tone(battle_tone(ctx, b))
        .whole(true);
    }
    let strike = lower(match kind {
        Some(_) => ctx.unit(attacker, raider, kind),
        None => format!("{} air strike", ctx.possessive(raider)),
    });
    let fighter_name = legatum_core::data::unit_name(fighter);
    let fighter = format!("{} {fighter_name}{home}", ctx.whose(guard));
    let lost = if b.defender_hp_after <= 0 {
        format!(" The {fighter_name} was shot down.")
    } else if b.attacker_hp_after <= 0 {
        let name = kind.map_or("aircraft", legatum_core::data::unit_name);
        format!(" The {name} was shot down.")
    } else {
        String::new()
    };
    let text = if ctx.mine(guard) {
        let strike = strike.strip_prefix("your ").unwrap_or(&strike);
        format!(
            "{} intercepted {strike}: the strike did not land.{lost}",
            cap(&fighter)
        )
    } else if ctx.mine(raider) {
        format!(
            "{} was intercepted by {fighter}: the strike did not land.{lost}",
            cap(&strike)
        )
    } else {
        format!("{} was intercepted by {fighter}.{lost}", cap(&strike))
    };
    let tone = match (ctx.mine(guard), ctx.mine(raider)) {
        (true, false) => Tone::Good,
        (false, true) => Tone::Bad,
        _ => Tone::Neutral,
    };
    line(Category::Combat, text)
        .at(b.at)
        .players([raider, guard])
        .weight(if ctx.mine(guard) || ctx.mine(raider) {
            2
        } else {
            1
        })
        .tone(tone)
        .whole(true)
}

/// TS `unitHpBeforeBattle`: a unit's health as this battle began, when it is known.
fn unit_hp_before(ctx: &Ctx, b: &Battle, unit: UnitId) -> Option<i32> {
    if ctx
        .complete()
        .any(|e| matches!(e, Event::UnitUpgraded { unit: u, .. } if *u == unit))
    {
        return None;
    }
    for prev in ctx.battles.iter().rev().filter(|x| x.i < b.i) {
        if prev.target() == Target::Unit(unit) {
            return Some(prev.defender_hp_after);
        }
        if prev.attacker.unit() == Some(unit) {
            return Some(prev.attacker_hp_after);
        }
    }
    ctx.unit_hp_before(unit)
}

/// The health a blow took: no more than the unit had, or none to tell when it fell and that is unknown.
fn unit_loss(damage: i32, hp_after: i32, hp_before: Option<i32>) -> Option<i32> {
    if hp_after > 0 {
        Some(damage)
    } else {
        hp_before.map(|hp| damage.min(hp.max(0)))
    }
}

/// "80 Walls left", or that they are down: what a hit the Walls took leaves.
fn walls_left(walls_after: Option<i32>, walls: &str, hp_after: i32) -> String {
    match walls_after {
        None => "no health lost".into(),
        Some(n) if n > 0 => format!("{n} {walls} left"),
        Some(_) => format!("{walls} breached, {hp_after} health left"),
    }
}

/// "−10 Walls and −5 health".
fn city_loss(walls_lost: i32, hp_lost: i32, walls: &str) -> String {
    let mut parts = Vec::new();
    if walls_lost > 0 {
        parts.push(format!("−{walls_lost} {walls}"));
    }
    if hp_lost > 0 {
        parts.push(format!("−{hp_lost} health"));
    }
    parts.join(" and ")
}

/// TS `battleLine`.
pub fn battle_line(ctx: &Ctx, b: &Battle) -> ReportLine {
    use UnitKind::{Biplane, Fighter, JetFighter, StealthFighter};
    let attacker = match b.attacker {
        Attacker::City { city } => return city_shot(ctx, b, city),
        Attacker::Unit(u) => u,
    };
    if let Some((_, kind @ (Biplane | Fighter | JetFighter | StealthFighter))) = b.defender_unit() {
        return interception(ctx, b, attacker, kind);
    }
    let owner = b.defender_owner();
    let (attacking, defending) = (ctx.mine(b.attacker_owner), ctx.mine(owner));
    let involved = attacking || defending;
    let walls = ctx.walls(owner);
    let atk = striker(ctx, attacker, b);
    let def = target_name(ctx, b);
    let from = from_where(ctx, b);
    let place = target_where(ctx, b);
    let comma_from = if from.is_empty() {
        String::new()
    } else {
        format!(",{from}")
    };
    // The city's loss, when it can be told apart: Walls, then health.
    let strike = city_strike(ctx, b);
    let split = strike
        .filter(|(known, s)| *known && (s.walls > 0 || s.hp > 0))
        .map(|(_, s)| s);
    let walls_only = split.filter(|s| s.walls > 0 && s.hp == 0);
    let walls_hit = split.is_some_and(|s| s.walls > 0);
    // What the defender lost, in words; none for a unit that fell with its health before unknown.
    let def_loss = match (b.defender_unit(), strike) {
        (Some((unit, _)), _) => {
            let before = unit_hp_before(ctx, b, unit);
            unit_loss(b.damage_to_defender, b.defender_hp_after, before)
                .map(|n| format!("−{n} health"))
        }
        (None, Some(_)) => Some(match split {
            Some(s) => city_loss(s.walls, s.hp, &walls),
            None => format!("{} damage", b.damage_to_defender),
        }),
        (None, None) => Some(format!("−{} health", b.damage_to_defender)),
    };
    // A city's hit whose split is unknown is plain damage, with no health change to show.
    let def_marked = match b.defender_unit() {
        Some(_) => def_loss.is_some(),
        None => strike.is_none() || split.is_some(),
    };
    let base = |category: Category, text: String| {
        line(category, text)
            .at(b.at)
            .players([b.attacker_owner, owner])
            .weight(if involved { 2 } else { 1 })
            .tone(battle_tone(ctx, b))
    };
    // The player's unit destroyed by a rival is a loss, whoever attacked.
    let lost_defender =
        b.defender_unit().is_some() && b.defender_hp_after <= 0 && defending && !attacking;
    let lost_attacker = !b.ranged && b.attacker_hp_after <= 0 && attacking && !defending;
    let category = if lost_defender || lost_attacker {
        Category::Losses
    } else {
        Category::Combat
    };

    if b.ranged {
        if lost_defender {
            let from = if from.is_empty() {
                from
            } else {
                format!(" ({})", from.trim())
            };
            return base(category, format!("{atk} destroyed {def}{place}{from}."));
        }
        let hp = b.defender_hp_after;
        let outcome = match (&def_loss, strike) {
            (None, _) => "destroyed".into(),
            (Some(loss), Some((true, s))) if s.walls == 0 && s.hp == 0 => {
                format!("{loss} (already at 0 health)")
            }
            (Some(loss), _) if hp <= 0 => match b.target() {
                Target::City(_) => format!("{loss}, the city fell to 0 health"),
                Target::Unit(_) => format!("{loss}, destroyed"),
            },
            (Some(loss), _) => match walls_only {
                Some(s) => format!("{loss} ({})", walls_left(s.walls_after, &walls, hp)),
                None if walls_hit => format!("{loss} ({hp} health left)"),
                None => format!("{loss} ({hp} left)"),
            },
        };
        return base(
            Category::Combat,
            format!("{atk} bombarded {def}{place}{comma_from}: {outcome}"),
        )
        .whole(def_marked);
    }

    let both = b.attacker_hp_after > 0 && b.defender_hp_after > 0;
    if let Some((unit, kind)) = b
        .defender_unit()
        .filter(|_| both && b.defender_leaving && involved)
    {
        return retreat(ctx, b, (attacker, &atk), (unit, kind), &from, base).whole(true);
    }

    let verb = if b.meeting {
        "clashed with"
    } else {
        "attacked"
    };
    let atk_before = unit_hp_before(ctx, b, attacker);
    let atk_loss = Some(b.damage_to_attacker)
        .filter(|n| *n > 0)
        .and_then(|n| unit_loss(n, b.attacker_hp_after, atk_before));
    let marked = def_marked || atk_loss.is_some();
    let (atk_side, def_side) = sides(ctx, b, attacker);
    let mut losses: Vec<String> = atk_loss
        .map(|n| format!("{atk_side} −{n} health"))
        .into_iter()
        .chain(def_loss.map(|l| {
            if def_marked {
                format!("{def_side} {l}")
            } else {
                format!("{l} to {def_side}")
            }
        }))
        .collect();
    // The player's own loss comes last, next to the health left.
    if attacking {
        losses.reverse();
    }
    let losses = losses.join(", ");
    let fight = format!("{atk} {verb} {def}{place}{comma_from}");
    if both {
        let next = if attacking || (b.meeting && defending) {
            " Needs orders."
        } else {
            ""
        };
        let (a, d) = (b.attacker_hp_after, b.defender_hp_after);
        let left = match walls_only {
            Some(s) if involved && !attacking => walls_left(s.walls_after, &walls, d),
            Some(Strike {
                walls_after: Some(n),
                ..
            }) if !involved && n > 0 => format!("{a} health vs {n} {walls} left"),
            _ if involved => format!("{} health left", if attacking { a } else { d }),
            _ => format!("{a} vs {d} health left"),
        };
        return base(category, format!("{fight}: {losses} ({left}).{next}")).whole(marked);
    }
    // A destroyed line of its own, for a named veteran or a rival's unit, says who fell.
    let dying = if b.defender_hp_after <= 0 {
        b.defender_unit().map(|(u, _)| u)
    } else {
        Some(attacker)
    };
    let told = ctx.complete().any(|e| {
        matches!(e, Event::UnitDestroyed { unit, owner, unit_name, .. }
            if Some(*unit) == dying && (!ctx.mine(*owner) || unit_name.is_some()))
    });
    let outcome = if told {
        String::new()
    } else if b.defender_hp_after > 0 {
        format!(" {} was destroyed.", cap(&atk_side))
    } else if b.defender_unit().is_some() {
        format!(" {} was destroyed.", cap(&def_side))
    } else {
        " The city fell to 0 health.".into()
    };
    let losses = if losses.is_empty() {
        losses
    } else {
        format!(": {losses}")
    };
    base(category, format!("{fight}{losses}.{outcome}")).whole(marked)
}

/// A melee hit on a unit pulling back: it got away, or its way was blocked.
fn retreat(
    ctx: &Ctx,
    b: &Battle,
    (attacker, atk): (UnitId, &str),
    (unit, kind): (UnitId, UnitKind),
    from: &str,
    base: impl Fn(Category, String) -> ReportLine,
) -> ReportLine {
    let steps = || ctx.events[b.i + 1..].iter().filter_map(super::step);
    let reached = steps()
        .filter(|s| s.unit == unit)
        .filter_map(|s| s.to)
        .next_back();
    let owner = b.defender_owner();
    let loss = b.damage_to_defender;
    if ctx.mine(owner) {
        let end = match reached {
            Some(h) => format!("reached {}", ctx.location(h)),
            None => "was stopped".into(),
        };
        let def = lower(ctx.unit(unit, owner, Some(kind)));
        let text = format!(
            "{} was hit by {}{from} while pulling back (−{loss} health) and {end}",
            cap(&def),
            lower(atk.into())
        );
        return base(Category::Combat, text).at(reached.unwrap_or(b.at));
    }
    let name = ctx.unit_name(unit, owner, Some(kind));
    let advanced = if steps().any(|s| s.unit == attacker && s.to == Some(b.at)) {
        " and took its tile"
    } else {
        ""
    };
    let hp = b.defender_hp_after;
    let end = if reached.is_some() {
        format!("got away with {hp} health")
    } else {
        format!("was stopped and has {hp} health left")
    };
    base(
        Category::Combat,
        format!(
            "{atk} hit the retreating {name}{from} (−{loss} health){advanced}. The {name} {end}."
        ),
    )
}

/// Good when only the player's side struck, bad when only its side was hit.
fn group_tone(ctx: &Ctx, ours: bool, theirs: bool, owner: PlayerId) -> Tone {
    match ctx.mine(owner) {
        false if ours => Tone::Good,
        true if theirs => Tone::Bad,
        _ => Tone::Neutral,
    }
}

/// The name of the veteran this defender was, if it fell this turn with a name.
fn fallen_name<'a>(ctx: &Ctx<'a>, unit: UnitId) -> Option<&'a str> {
    ctx.complete().find_map(|e| match e {
        Event::UnitDestroyed {
            unit: u, unit_name, ..
        } if *u == unit => Some(unit_name.as_deref()),
        _ => None,
    })?
}

/// Several ranged attackers on one target, as one line.
pub fn volley_line(ctx: &Ctx, group: &[Battle]) -> ReportLine {
    let b = &group[0];
    let owner = b.defender_owner();
    let hp_after = group.iter().map(|b| b.defender_hp_after).min().unwrap_or(0);
    let total: i32 = group.iter().map(|b| b.damage_to_defender).sum();
    let verb = if group.iter().all(|b| b.air_strike) {
        "struck"
    } else {
        "bombarded"
    };
    let mut target = target_name(ctx, b);
    let mut marked = false;
    let result = match b.target() {
        Target::City(city) => {
            let damages: Vec<i32> = group.iter().map(|b| b.damage_to_defender).collect();
            let before = ctx.city_hp_before(city);
            let all = allocate_city_damage(&damages, hp_after, before, ctx.city_walls_before(city));
            let walls = ctx.walls(owner);
            if all.split_known && all.walls_lost > 0 {
                marked = true;
                let loss = city_loss(all.walls_lost, all.hp_lost, &walls);
                if hp_after <= 0 {
                    format!("{loss}, the city fell to 0 health")
                } else if all.hp_lost == 0 {
                    format!("{loss} ({})", walls_left(all.walls_after, &walls, hp_after))
                } else {
                    format!("{loss} ({hp_after} health left)")
                }
            } else if hp_after > 0 {
                format!("{total} total damage ({hp_after} health left)")
            } else if before.is_some_and(|hp| hp > 0) {
                format!("{total} total damage, the city fell to 0 health")
            } else {
                format!("{total} total damage (0 health left)")
            }
        }
        Target::Unit(unit) => {
            let upgraded = ctx
                .complete()
                .any(|e| matches!(e, Event::UnitUpgraded { unit: u, .. } if *u == unit));
            let before = ctx.unit_hp_before(unit).filter(|_| !upgraded);
            let loss = match before {
                Some(hp) => Some(total.min((hp - hp_after).max(0))),
                None => (hp_after > 0).then_some(total),
            };
            if hp_after <= 0
                && let Some(name) = fallen_name(ctx, unit)
            {
                target = format!("{name} ({target})");
            }
            marked = loss.is_some();
            match loss {
                Some(n) if hp_after <= 0 => format!("−{n} health, destroyed"),
                Some(n) => format!("−{n} health ({hp_after} left)"),
                None => "destroyed".into(),
            }
        }
    };
    let ours = group.iter().any(|b| ctx.mine(b.attacker_owner));
    let theirs = group.iter().any(|b| !ctx.mine(b.attacker_owner));
    let loss = b.defender_unit().is_some() && hp_after <= 0 && ctx.mine(owner) && theirs;
    let mut players: Vec<PlayerId> = Vec::new();
    for p in group.iter().map(|b| b.attacker_owner).chain([owner]) {
        if !players.contains(&p) {
            players.push(p);
        }
    }
    line(
        if loss {
            Category::Losses
        } else {
            Category::Combat
        },
        format!(
            "{} {verb} {target}{}: {result}",
            cap(&force(ctx, group)),
            target_where(ctx, b)
        ),
    )
    .at(b.at)
    .players(players)
    .weight(if ours || ctx.mine(owner) { 2 } else { 1 })
    .tone(group_tone(ctx, ours, theirs, owner))
    .whole(marked)
}

/// Several melee attackers on one target, as one line.
pub fn assault_line(ctx: &Ctx, group: &[Battle]) -> ReportLine {
    let b = &group[0];
    let owner = b.defender_owner();
    let hp_after = group.iter().map(|b| b.defender_hp_after).min().unwrap_or(0);
    let force = force(ctx, group);
    let split = format!(
        "the attackers shared its counterattack: {}",
        counter_split(group)
    );
    let text = match *b.defender {
        Defender::City { city, .. } => {
            let strikes: Vec<_> = group.iter().map(|b| city_strike(ctx, b)).collect();
            let walls_only = strikes
                .iter()
                .all(|s| s.is_some_and(|(known, s)| known && s.walls > 0 && s.hp == 0));
            let left = if hp_after <= 0 {
                String::new()
            } else if walls_only {
                let after = strikes
                    .last()
                    .copied()
                    .flatten()
                    .and_then(|(_, s)| s.walls_after);
                format!(" ({})", walls_left(after, &ctx.walls(owner), hp_after))
            } else {
                format!(" ({hp_after} health left)")
            };
            format!(
                "{}{} {} a combined assault by {force}; {split}",
                if owner == ctx.me() { "Your city " } else { "" },
                ctx.city(city),
                if hp_after <= 0 {
                    "fell to 0 health under".into()
                } else {
                    format!("held{left} against")
                }
            )
        }
        Defender::Unit {
            unit, unit_kind, ..
        } => {
            let name = ctx.unit(unit, owner, Some(unit_kind));
            let place = ctx.at(b.at);
            match fallen_name(ctx, unit).filter(|_| hp_after <= 0) {
                Some(veteran) => format!(
                    "{veteran} ({}) was destroyed {place} in a combined assault by {force}; {split}",
                    lower(name)
                ),
                None if hp_after <= 0 => format!(
                    "{} was destroyed {place} in a combined assault by {force}; {split}",
                    cap(&name)
                ),
                None => format!(
                    "{} held {place} ({hp_after} health left) against a combined assault by {force}; {split}",
                    cap(&name)
                ),
            }
        }
    };
    let theirs = group.iter().any(|b| !ctx.mine(b.attacker_owner));
    let loss = b.defender_unit().is_some() && hp_after <= 0 && ctx.mine(owner) && theirs;
    let ours = ctx.mine(b.attacker_owner);
    line(
        if loss {
            Category::Losses
        } else {
            Category::Combat
        },
        text,
    )
    .at(b.at)
    .players([b.attacker_owner, owner])
    .weight(2)
    .icon(match b.defender_unit() {
        None if hp_after <= 0 => "emblem-captured",
        None => "fortify",
        Some(_) => "unit-spearman",
    })
    .tone(group_tone(ctx, ours, !ours, owner))
    .whole(
        b.defender_unit()
            .is_some_and(|(u, _)| hp_after <= 0 && fallen_name(ctx, u).is_some()),
    )
}

/// TS `siegeLines`: "Bern was attacked: 200 → 120 health by 3 Spearmen from Sparta", one line per own city hurt.
pub fn siege_lines(ctx: &Ctx) -> Vec<ReportLine> {
    let mut cities: Vec<(CityId, PlayerId, Vec<&Battle>)> = Vec::new();
    for b in &ctx.battles {
        let (Target::City(city), owner) = (b.target(), b.defender_owner()) else {
            continue;
        };
        if !ctx.mine(owner)
            || ctx.mine(b.attacker_owner)
            || b.damage_to_defender <= 0
            || b.attacker.unit().is_none()
        {
            continue;
        }
        match cities.iter_mut().find(|(c, ..)| *c == city) {
            Some((.., hits)) => hits.push(b),
            None => cities.push((city, owner, vec![b])),
        }
    }
    cities
        .into_iter()
        .map(|(city, owner, hits)| siege_line(ctx, city, owner, &hits))
        .collect()
}

fn siege_line(ctx: &Ctx, city: CityId, owner: PlayerId, hits: &[&Battle]) -> ReportLine {
    let damages: Vec<i32> = hits.iter().map(|b| b.damage_to_defender).collect();
    let after = hits.iter().map(|b| b.defender_hp_after).min().unwrap_or(0);
    let all = allocate_city_damage(
        &damages,
        after,
        ctx.city_hp_before(city),
        ctx.city_walls_before(city),
    );
    let mut parts = Vec::new();
    if all.walls_lost > 0 {
        let walls = ctx.walls(owner);
        parts.push(match (all.walls_before, all.walls_after) {
            (Some(before), Some(after)) => format!("{walls} {before} → {after}"),
            _ => format!("−{} {walls}", all.walls_lost),
        });
    }
    if all.hp_lost > 0 {
        parts.push(format!("{} → {after} health", all.hp_before));
    }
    let marked = all.split_known && !parts.is_empty();
    let damage = if !marked {
        format!("{} damage", damages.iter().sum::<i32>())
    } else {
        parts.join(", ")
    };
    // Each attacker once, in order of its first strike.
    let mut attackers: Vec<(UnitId, PlayerId)> = Vec::new();
    for b in hits {
        if let Some(u) = b.attacker.unit()
            && !attackers.iter().any(|(x, _)| *x == u)
        {
            attackers.push((u, b.attacker_owner));
        }
    }
    let mut kinds: Vec<(String, usize)> = Vec::new();
    let mut players = vec![ctx.me()];
    let mut owners: Vec<PlayerId> = Vec::new();
    for (unit, p) in attackers {
        let name = ctx
            .unit_kind(unit)
            .map_or_else(|| "unseen unit".into(), |k| unit_item(k, ctx.faction(p)));
        match kinds.iter_mut().find(|(k, _)| *k == name) {
            Some((_, n)) => *n += 1,
            None => kinds.push((name, 1)),
        }
        if !owners.contains(&p) {
            owners.push(p);
            players.push(p);
        }
    }
    let force: Vec<String> = kinds
        .into_iter()
        .map(|(name, n)| match n {
            1 => with_article(&name),
            _ => format!("{n} {}", plural_unit(&name)),
        })
        .collect();
    let owners: Vec<String> = owners
        .into_iter()
        .map(|p| {
            if p.is_barbarian() {
                "the barbarians".into()
            } else {
                with_the(&ctx.empire_of(p))
            }
        })
        .collect();
    let fell = if ctx.captured(city) {
        ", and it fell"
    } else if after <= 0 {
        ", and it is at 0 health"
    } else {
        ""
    };
    line(
        Category::Attack,
        format!(
            "{} was attacked: {damage} by {} from {}{fell}",
            ctx.city(city),
            list(&force),
            list(&owners)
        ),
    )
    .at(ctx.city_pos(city))
    .players(players)
    .weight(2)
    .tone(Tone::Bad)
    .whole(marked)
}

/// The killer of a unit destroyed this turn, named with where it struck from (" by Sparta's Archer from 2 tiles NE").
pub fn killer(ctx: &Ctx, b: &Battle) -> String {
    match b.attacker {
        Attacker::Unit(u) => format!(
            " by {}{}",
            lower(ctx.unit(u, b.attacker_owner, None)),
            from_where(ctx, b)
        ),
        Attacker::City { city } => {
            let whose = if b.attacker_owner == ctx.me() {
                String::new()
            } else {
                format!("{} city ", ctx.whose(b.attacker_owner))
            };
            format!(" by {whose}{}", ctx.city(city))
        }
    }
}
