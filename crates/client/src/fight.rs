//! One aimed attack in the player's words: the forecast strip's two sides and headline, and what "Why?" opens under
//! it (each side's health and what took it, both strengths term by term, the whole fight at a city, the lines that
//! change the decision, the rules it rests on). Every number is the core's: its `BattleForecast`, the city's shot
//! folded in by its `city_fire_outcome`, and its pooled `CityAssaultForecast`. Nothing here fights a battle.
//!
//! Mirrors `app/src/forecastModel.ts` (`forecastModel`, `forecastHeadline`, `forecastStrip`), `app/src/forecastWhy.ts`
//! and `app/src/ui/forecastWarnings.ts` for a land unit; `app/src/fight.wasm.test.ts` compares them on real saves.
//! Not here yet: a fight your other units share with this one against a unit in the field (`CombinedUnitForecast`;
//! a line says how many are left out), what waits on the tile after a win (`aftermath.ts`), and what a capture does to a
//! victory hold (`holdSources.ts`).

use crate::diplomacy::verb_for;
use crate::founding::empire_if_met;
use crate::look::{capital_fall_of, kind_name, met_faction, towns_turn};
use crate::marks::own_unit;
use crate::path::PathStep;
use crate::pickers::unit_name;
use crate::rel::team_of;
use crate::report::with_the;
use crate::route::preview_route;
use crate::unit_orders::route_steps;
use legatum_core::combat::{self, CityTileDefender, city_tile_defender};
use legatum_core::data;
use legatum_core::forecast::{
    AlongsideAttack, AttackMode, BattleForecast, CityAssaultForecast, CityFireOutcome,
    city_fire_outcome, primitive_odds,
};
use legatum_core::view::{CityView, PlayerView, UnitView};
use legatum_core::{Breakdown, BuildingKind, Faction, Hex, Order, PlayerId, UnitId, UnitKind};
use serde::Serialize;

/// What a line or a headline claims, which colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Good,
    Bad,
    /// A headline that is neither.
    Even,
    /// A line that is neither.
    Plain,
    /// A point the capture scores.
    Vp,
}

/// How the fight ends, for the headline's mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Win,
    Loss,
    Survive,
    /// Nothing defends the target (rules 141): no fight.
    Bombard,
    /// A melee route that arrives on a later turn: no fight this turn, so no numbers.
    Later,
}

/// A bar's health before and after the attack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Bar {
    /// Whose bar it is ("Walls", "Alpine Redoubt").
    pub name: String,
    pub hp: i32,
    pub after: i32,
    pub max: i32,
}

/// One side of the strip (TS `StripSide`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Side {
    pub name: String,
    pub hp: i32,
    pub after: i32,
    pub max: i32,
    /// The attack destroys it (a city keeps its tile at 0 health).
    pub lost: bool,
    /// A city's Walls, which take the hit first.
    pub walls: Option<Bar>,
    /// The unit that fights, and as whose, for its picture; none for a city.
    #[serde(skip)]
    pub unit: Option<(UnitKind, Option<Faction>)>,
    /// The unit is a barbarian's, drawn as a raider.
    #[serde(skip)]
    pub barbarian: bool,
}

/// One strength term (TS `WhyTerm`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Term {
    /// The web's icon for it. Empty for a unit's base strength: its own glyph, which the shell names.
    pub icon: &'static str,
    pub label: String,
    pub value: i32,
    /// The strength the rest is added to.
    pub base: bool,
}

/// One side's strength: the total and what adds up to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Strength {
    pub total: i32,
    pub terms: Vec<Term>,
}

/// A part of a loss: "City fire", 27.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Part {
    pub label: &'static str,
    pub value: i32,
}

/// A row of health (TS `WhyHealth`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Health {
    pub icon: &'static str,
    pub label: String,
    pub hp: i32,
    /// None: lost.
    pub after: Option<i32>,
    /// What took it, when more than one thing did; adds up to the loss.
    pub split: Vec<Part>,
}

/// A line that changes the decision (TS `WhyNote`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Note {
    pub key: &'static str,
    pub text: String,
    pub tone: Tone,
    pub icon: &'static str,
}

/// A line of words with its tone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Said {
    pub text: String,
    pub tone: Tone,
}

/// A row of the whole fight: "Spearman garrison", "80 → 12", "destroyed".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BlockRow {
    pub label: String,
    pub value: String,
    pub note: Option<String>,
}

/// The whole fight at a city, when your other attacks share it (TS `WhyBlock`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Block {
    pub title: String,
    pub rows: Vec<BlockRow>,
    pub result: Said,
}

/// What "Why?" opens (TS `ForecastWhy`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Why {
    /// Who takes more damage, with both numbers and its ▲ or ▼.
    pub detail: Said,
    pub health: Vec<Health>,
    /// Whether the city is captured this turn, under Health.
    pub result: Option<Said>,
    /// Yours, then theirs; none when there is no fight.
    pub you: Option<Strength>,
    pub them: Option<Strength>,
    pub block: Option<Block>,
    pub notes: Vec<Note>,
    /// The rules the forecast rests on, quiet, last.
    pub rules: Vec<String>,
}

/// The whole card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FightCard {
    pub mark: Mark,
    pub title: String,
    pub tone: Tone,
    /// One line under the title when the numbers cannot say it.
    pub line: Option<String>,
    /// The one warning the strip carries.
    pub warn: Option<String>,
    /// The order's words: "Attack", "Ranged Attack", "Bombard".
    pub verb: &'static str,
    pub you: Option<Side>,
    pub them: Option<Side>,
    pub why: Why,
    /// The figures the map's target tag reads.
    #[serde(skip)]
    pub numbers: Numbers,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Numbers {
    pub win: u32,
    pub loss: u32,
    /// Damage to the target, its Walls' share counted.
    pub dealt: i32,
    /// The Walls' share.
    pub walls: i32,
}

/// The faction a player plays; none for barbarians, whose units go by their plain names.
fn faction_of(view: &PlayerView, owner: PlayerId) -> Option<Faction> {
    view.players
        .iter()
        .find(|p| p.id == owner)
        .map(|p| p.faction)
}

/// The city owner's name for its Walls ("Alpine Redoubt").
pub fn walls_name(view: &PlayerView, city: &CityView) -> &'static str {
    match met_faction(view, city.owner) {
        Some(f) => data::building_name_for(f, BuildingKind::Walls),
        None => data::building_name(BuildingKind::Walls),
    }
}

fn plural(walls: &str) -> bool {
    walls == "Walls"
}

/// TS `wallLevelLabel`.
fn level(n: u8) -> String {
    const ROMAN: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    ROMAN
        .get(usize::from(n))
        .map_or_else(|| n.to_string(), |s| (*s).to_string())
}

fn capital_first(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// TS `termIcon`, less the base term's.
fn term_icon(label: &str, value: i32) -> &'static str {
    let l = label.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| l.contains(w));
    if has(&["wounded"]) {
        "mark-heal"
    } else if has(&["fortif"]) {
        "fortify"
    } else if has(&["wall", "siege", "masonry"]) {
        "ui-siege"
    } else if has(&["population"]) {
        "title-most-populous"
    } else if has(&["city", "capital"]) {
        "city"
    } else if has(&["terrain", "river", "hills", "forest"]) {
        "mark-move"
    } else if has(&["level", "rank", "veteran", "promot", "elite"]) {
        "effect-insight"
    } else if has(&["supply", "unsupplied"]) {
        "ui-alert"
    } else if value < 0 {
        "ui-trend-down"
    } else {
        "ui-trend-up"
    }
}

fn strength(b: &Breakdown, city: bool) -> Strength {
    Strength {
        total: b.total,
        terms: b
            .parts
            .iter()
            .enumerate()
            .map(|(i, (label, value))| Term {
                icon: match i {
                    0 if city => "city",
                    0 => "",
                    _ => term_icon(label, *value),
                },
                label: label.clone(),
                value: *value,
                base: i == 0,
            })
            .collect(),
    }
}

/// TS `reachesThisTurn`: a queued charge counts in the whole fight only if it reaches the target on the coming turn.
fn reaches_this_turn(view: &PlayerView, orders: &[Order], unit: &UnitView, order: &Order) -> bool {
    if unit.max_moves <= 0 {
        return false;
    }
    let now = |steps: &[PathStep]| !steps.is_empty() && steps.iter().all(|s| s.turn == 1);
    match order {
        Order::MoveUnitPath { path, .. } => now(&route_steps(view, unit, path)),
        Order::MoveUnit { to, .. } if unit.pos.distance(*to) == 1 => true,
        Order::MoveUnit { to, .. } => {
            let others = crate::marks::others(orders, unit.id);
            now(&preview_route(view, &others, unit.id, *to).steps)
        }
        _ => false,
    }
}

/// TS `assaultAlongside`: attacks on `target` this turn, including the selected shot for queue order.
pub fn alongside(
    view: &PlayerView,
    orders: &[Order],
    unit: UnitId,
    target: Hex,
) -> Vec<AlongsideAttack> {
    let ranged = |unit| {
        Some(AlongsideAttack {
            unit,
            mode: AttackMode::Ranged,
        })
    };
    orders
        .iter()
        .filter_map(|o| match o {
            Order::AirStrike { plane, target: at } if *at == target => ranged(*plane),
            Order::RangedAttack {
                unit: u,
                target: at,
            } if *at == target => ranged(*u),
            Order::MoveUnit { unit: u, to } | Order::MoveUnitPath { unit: u, to, .. }
                if *u != unit
                    && *to == target
                    && own_unit(view, *u)
                        .is_some_and(|v| v.military && reaches_this_turn(view, orders, v, o)) =>
            {
                Some(AlongsideAttack {
                    unit: *u,
                    mode: AttackMode::Melee,
                })
            }
            _ => None,
        })
        .collect()
}

/// TS `cityShotTarget`: your team's military unit with the least health within two tiles, which the city shoots.
fn city_shot_target<'v>(view: &'v PlayerView, city: &CityView) -> Option<&'v UnitView> {
    view.units
        .iter()
        .filter(|u| {
            u.military
                && u.hp > 0
                && team_of(view, u.owner) == Some(view.team)
                && (1..=2).contains(&u.pos.distance(city.pos))
        })
        .min_by_key(|u| (u.hp, u.id))
}

/// TS `outclasses`: a newer unit that is stronger by its own kit, not only by promotion or wounds.
fn outclasses(
    them: (UnitKind, Option<Faction>),
    me: (UnitKind, Option<Faction>),
    theirs: i32,
    mine: i32,
) -> bool {
    let base = |(kind, f): (UnitKind, Option<Faction>)| {
        data::unit_stats_for(f.unwrap_or(Faction::India), kind).strength
    };
    data::unit_era_tier(them.0) > data::unit_era_tier(me.0)
        && theirs > mine
        && base(them) > base(me)
}

/// TS `eraDeltaWords`, for a newer unit.
fn eras_newer(them: UnitKind, me: UnitKind) -> String {
    const N: [&str; 7] = ["", "one", "two", "three", "four", "five", "six"];
    let d = usize::from(data::unit_era_tier(them).saturating_sub(data::unit_era_tier(me)));
    let n = N.get(d).map_or_else(|| d.to_string(), |s| (*s).to_string());
    format!("{n} era{} newer", if d == 1 { "" } else { "s" })
}

/// TS `captureUpkeepForecast`.
fn upkeep_line(view: &PlayerView) -> Option<String> {
    let added = view.added_city_upkeep;
    if added <= 0 {
        return None;
    }
    let owned = |c: &&CityView| c.owner == view.me && c.occupied_from.is_none();
    let n = view.cities.iter().filter(owned).count() + 1;
    // Limited wars: a city costs nothing until a Peace lets you keep it.
    let limited = view.rule_experiments.limited_wars;
    let verb = if limited { "keep" } else { "take" };
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    Some(format!(
        "If you {verb} it, upkeep rises {added} Gold a turn (your {n}{suffix} city)."
    ))
}

/// TS `capturePointFor`: capturing this city gives you the point for an original capital.
fn capture_scores(view: &PlayerView, city: &CityView) -> bool {
    let founder = city.original_capital_of.unwrap_or(city.owner);
    city.original_capital
        && founder != view.me
        && city.owner != view.me
        && team_of(view, founder) != Some(view.team)
}

/// TS `lastCityWarning`: taking an empire's last city eliminates it, and its army turns barbarian.
fn last_city_line(view: &PlayerView, city: &CityView, sacked: bool) -> Option<String> {
    // Byzantium's capital ends the empire whatever else it holds.
    if let Some(fall) = capital_fall_of(view, city.id).filter(|_| city.owner != view.me) {
        let held = |c: &&CityView| c.occupied_from == Some(city.owner) && c.owner != city.owner;
        let mine = |c: &&CityView| held(c) && c.owner == view.me;
        let occupied = view.cities.iter().filter(mine).count();
        let empire = with_the(&empire_if_met(view, city.owner));
        // Limited wars: the city goes back if its new garrison falls this turn, and then nothing
        // else happens.
        let falls = if view.rule_experiments.limited_wars {
            let verb = verb_for(&empire, "fall");
            format!(
                "Hold {} to the end of this turn and {empire} {verb}.",
                city.name
            )
        } else {
            format!("Taking {} eliminates {empire}.", city.name)
        };
        let keep = match occupied {
            _ if sacked => String::new(),
            0 => "You keep it".into(),
            1 => "You keep it and the city you occupy".into(),
            n => format!("You keep it and the {n} cities you occupy"),
        };
        let rest = towns_turn(view, fall);
        let mut text = falls;
        match (keep.is_empty(), rest.is_empty()) {
            (true, true) => {}
            (true, false) => text += &format!(" {rest}."),
            (false, true) => text += &format!(" {keep}."),
            (false, false) => text += &format!(" {keep}, but {rest}."),
        }
        if view.cities.iter().filter(held).count() > occupied {
            text += " Other armies keep the cities they hold.";
        }
        return Some(text);
    }
    // Limited wars: a captured city is still its owner's, so only a sack takes a last one.
    let legally_theirs =
        |c: &CityView| c.id != city.id && c.occupied_from.unwrap_or(c.owner) == city.owner;
    if view.rule_experiments.limited_wars
        && (!sacked || city.occupied_from.is_some() || view.cities.iter().any(legally_theirs))
    {
        return None;
    }
    let owner = view.players.iter().find(|p| p.id == city.owner)?;
    if owner.id == view.me || owner.cities != 1 {
        return None;
    }
    let fate = if view.faction_of(view.me) == Faction::Celts {
        "turns barbarian, but leaves the Celts alone"
    } else {
        "turns barbarian and raids the cities taken from them"
    };
    Some(format!(
        "Taking {} eliminates {}. Their army {fate}.",
        city.name,
        with_the(&empire_if_met(view, owner.id))
    ))
}

/// TS `wallsLine`: what the city's Walls do to this attack.
fn walls_line(
    f: &BattleForecast,
    city: &str,
    siege_tier: u8,
    dealt: i32,
    walls: &str,
) -> Option<(String, Tone)> {
    let w = f.walls.as_ref()?;
    let many = plural(walls);
    let them = if many { "them" } else { "it" };
    let at = level(w.tier);
    let bar = if w.max_hp > 0 && w.break_chance >= 100 {
        format!(" This hit breaks {them}.")
    } else {
        String::new()
    };
    if w.covered > 0 {
        let siege = if w.built_in {
            "built-in Siege"
        } else {
            "Siege"
        };
        if w.percent >= 100 {
            return Some((
                format!("Level {at} {walls}: {siege} does full damage to {them}.{bar}"),
                Tone::Good,
            ));
        }
        // Bought Siege still short of these Walls: the technology that covers the next level.
        let next = match w.covered {
            _ if w.built_in || w.covered >= w.tier || !bar.is_empty() => None,
            1 => Some("Machinery"),
            2 => Some("Metallurgy"),
            _ => None,
        }
        .map(|tech| format!(" {tech} reaches level {}.", level(w.covered + 1)))
        .unwrap_or_default();
        return Some((
            format!(
                "Level {at} {walls}: {siege} does full damage only up to level {}, so {}% damage to {them}.{bar}{next}",
                level(w.covered),
                w.percent
            ),
            Tone::Plain,
        ));
    }
    if w.percent >= 100 {
        let not = if many { "don't" } else { "doesn't" };
        return Some((
            format!("{city}'s {walls} {not} halve air strikes.{bar}"),
            Tone::Plain,
        ));
    }
    let with_siege = if w.percent > 0 && dealt > 0 {
        (dealt * 200 + w.percent) / (2 * w.percent)
    } else {
        0
    };
    let damage = if siege_tier > 0 && with_siege > 0 {
        format!(": {dealt} damage, or {with_siege} with Siege")
    } else {
        String::new()
    };
    Some((
        format!(
            "Level {at} {walls} {} this hit{damage}.{bar}",
            if many { "halve" } else { "halves" }
        ),
        Tone::Plain,
    ))
}

/// The headline (TS `ForecastHeadline`).
struct Headline {
    mark: Mark,
    title: String,
    tone: Tone,
    detail: String,
    trade: Tone,
}

/// What the headline is made from (the arguments of TS `forecastHeadline`).
struct Ends<'a> {
    win: bool,
    loss: bool,
    win_label: &'static str,
    unit: &'a str,
    them: &'a str,
    city: Option<&'a str>,
    you_lose: i32,
    they_lose: i32,
    walls_lose: i32,
    sacked: bool,
    /// The figures are the whole assault's, not this attack's alone.
    pooled: bool,
    walls: &'a str,
    /// The city is at 0 health: the hit lands on the garrison in it.
    garrison_hit: bool,
}

/// TS `forecastHeadline`, for an attack no Air Defence meets.
fn headline(p: &Ends) -> Headline {
    let (unit, them) = (p.unit, p.them);
    let captures = p.win_label.contains("capture");
    let action = if captures {
        format!(
            "{} {}",
            if p.sacked { "sack" } else { "capture" },
            p.city.unwrap_or(them)
        )
    } else if p.win_label == "drop it to 0 health" {
        format!("drop {} to 0 health", p.city.unwrap_or(them))
    } else if p.win_label == "destroy it" {
        format!("destroy the {them}")
    } else {
        p.win_label.to_string()
    };
    let target = match p.city {
        Some(city) if p.garrison_hit => format!("{city}'s {them} garrison"),
        Some(city) => city.to_string(),
        None => format!("the {them}"),
    };
    let (you, they, walls) = (p.you_lose, p.they_lose, p.walls_lose);
    let total = they + walls;
    let trade = match you.cmp(&total) {
        std::cmp::Ordering::Greater => Tone::Bad,
        std::cmp::Ordering::Less => Tone::Good,
        std::cmp::Ordering::Equal => Tone::Even,
    };
    let theirs = format!(
        "{}'s {} {} {walls} health{}",
        p.city.unwrap_or(&target),
        p.walls,
        if plural(p.walls) { "lose" } else { "loses" },
        if they > 0 {
            format!(" and the city loses {they} health")
        } else {
            String::new()
        }
    );
    let pooled = if !p.pooled {
        None
    } else if walls > 0 {
        let past = if they > 0 {
            format!(" and {they} from the city")
        } else {
            String::new()
        };
        Some(format!(
            "Your attacks take {walls} health from the {}{past}.",
            p.walls
        ))
    } else if they > 0 {
        Some(format!("Your attacks take {they} health from {target}."))
    } else {
        None
    };
    let detail = if let Some(pooled) = &pooled {
        pooled.clone()
    } else if walls > 0 {
        if you > total {
            format!("You take more damage: you lose {you} health; {theirs}.")
        } else {
            let mine = if you > 0 {
                you.to_string()
            } else {
                "no".into()
            };
            format!("You deal more damage: {theirs}; you lose {mine} health.")
        }
    } else if you <= 0 {
        format!("You deal more damage: {target} loses {they} health; you lose no health.")
    } else if you > they {
        format!("You take more damage: you lose {you} health; {target} loses {they} health.")
    } else if they > you {
        format!("You deal more damage: {target} loses {they} health; you lose {you} health.")
    } else {
        format!("An even trade: you each lose {you} health.")
    };
    let make = |mark, title: String, tone, detail, trade| Headline {
        mark,
        title,
        tone,
        detail,
        trade,
    };
    if p.win && p.loss && p.city.is_none() {
        return make(
            Mark::Loss,
            "Both units will be destroyed".into(),
            Tone::Bad,
            format!("Your {unit} destroys {target}, and its counterattack destroys your {unit}."),
            Tone::Even,
        );
    }
    if p.loss {
        let detail = if let Some(pooled) = pooled {
            pooled
        } else if walls > 0 {
            format!("{}.", capital_first(&theirs))
        } else {
            format!(
                "{} loses {}{they} health.",
                capital_first(&target),
                if you > they { "only " } else { "" }
            )
        };
        let title = format!("Your {unit} will be destroyed");
        return make(Mark::Loss, title, Tone::Bad, detail, Tone::Bad);
    }
    if p.win && p.city.is_some() && captures {
        let (detail, trade) = if pooled.is_some() {
            (detail, Tone::Good)
        } else if you > 0 {
            let trade = if p.pooled { Tone::Good } else { Tone::Even };
            (format!("Your {unit} loses {you} health."), trade)
        } else {
            (format!("Your {unit} takes no damage."), Tone::Good)
        };
        return make(
            Mark::Win,
            format!("You will {action}"),
            Tone::Good,
            detail,
            trade,
        );
    }
    if p.win {
        return make(
            Mark::Win,
            format!("You will {action}"),
            Tone::Good,
            detail,
            trade,
        );
    }
    let title = match p.city {
        Some(city) if !p.garrison_hit || captures || p.win_label.contains("0 health") => {
            format!("{city} holds this turn")
        }
        _ => "Both units survive".into(),
    };
    make(Mark::Survive, title, Tone::Even, detail, trade)
}

/// Rules 141: nothing left to defend it, so no strengths to compare (TS `bombardText`, a ground shot).
fn bombard_card(
    f: &BattleForecast,
    b: &legatum_core::forecast::BombardForecast,
    city: Option<&CityView>,
) -> FightCard {
    let name = city.map_or("the city", |c| c.name.as_str());
    let (title, detail, note) = if b.camp {
        (
            "Destroys the camp".into(),
            "Nobody guards it. No Gold: walk in instead to take the reward.".to_string(),
            None,
        )
    } else {
        let (title, detail) = if b.destroys {
            (
                format!("Destroys {name}"),
                "Kills its last population. Nothing is captured.".into(),
            )
        } else {
            (
                format!("Kills {} population", b.population_lost),
                format!(
                    "{name} has {} population; it will have {}.",
                    b.population,
                    b.population - b.population_lost
                ),
            )
        };
        (
            title,
            detail,
            Some("A unit that moves in first takes the shot."),
        )
    };
    let mut card = quiet_card(Mark::Bombard, title, Tone::Good, detail, "Bombard");
    card.why.notes = note
        .map(|text| Note {
            key: "bombard",
            text: text.into(),
            tone: Tone::Plain,
            icon: "ui-alert",
        })
        .into_iter()
        .collect();
    card.numbers = Numbers {
        win: f.win_chance,
        loss: f.loss_chance,
        dealt: f.expected_damage_to_defender,
        walls: 0,
    };
    card
}

/// A card with no fight on it, so no sides, no strengths and nothing to add up.
fn quiet_card(
    mark: Mark,
    title: String,
    tone: Tone,
    line: String,
    verb: &'static str,
) -> FightCard {
    FightCard {
        mark,
        title,
        tone,
        line: Some(line.clone()),
        warn: None,
        verb,
        you: None,
        them: None,
        why: Why {
            detail: Said {
                text: line,
                tone: Tone::Even,
            },
            health: Vec::new(),
            result: None,
            you: None,
            them: None,
            block: None,
            notes: Vec::new(),
            rules: Vec::new(),
        },
        numbers: Numbers::default(),
    }
}

/// The card for a melee attack whose route reaches `target` only on the `turns`th turn (TS `laterAttackText`, issue
/// 1551): this turn the unit only moves, so the card claims no fight.
pub fn later_card(view: &PlayerView, unit: &UnitView, target: Hex, turns: i32) -> FightCard {
    quiet_card(
        Mark::Later,
        "No attack this turn".into(),
        Tone::Even,
        later_line(view, unit, target, turns),
        "Move",
    )
}

/// "Your Spearman reaches Bern next turn and attacks then. This turn it only moves."
pub fn later_line(view: &PlayerView, unit: &UnitView, target: Hex, turns: i32) -> String {
    let who = match (
        view.cities.iter().find(|c| c.pos == target),
        view.units
            .iter()
            .filter(|u| u.pos == target)
            .max_by_key(|u| u.military),
    ) {
        (Some(c), _) => c.name.clone(),
        (None, Some(u)) => format!("the enemy {}", kind_name(view, u.owner, u.kind)),
        (None, None) => "the target".into(),
    };
    let when = match turns {
        2 => "next turn".to_string(),
        n => format!("in {n} turns"),
    };
    format!(
        "Your {} reaches {who} {when} and attacks then. This turn it only moves.",
        unit_name(view, unit.owner, unit.kind)
    )
}

/// The card for `unit`'s attack on `target`. `f` is the core's forecast of it; `assault` its pooled fight at a city,
/// this attack's and the others `alongside` found. `f` counts a War declared this turn as made; `view` only one already
/// queued: War is contact, so counting the one you are asked about would name an empire you have not met (#2805). `others`: your attacks on the same target that `f` and
/// `assault` leave out.
pub fn fight_card(
    view: &PlayerView,
    unit: &UnitView,
    target: Hex,
    f: &BattleForecast,
    assault: Option<&CityAssaultForecast>,
    others: usize,
) -> FightCard {
    let ranged = f.ranged;
    let city = view.cities.iter().find(|c| c.pos == target);
    if let Some(b) = &f.bombard
        && assault.and_then(|a| a.sack_gold).is_none()
    {
        return bombard_card(f, b, city);
    }
    let my_faction = faction_of(view, unit.owner);
    let label = unit_name(view, unit.owner, unit.kind);
    let charges = data::attacks_in_melee(unit.kind);

    // Who takes the hit (TS `defenderAt`): a city with health, else the unit in it.
    let guard = view.units.iter().find(|u| u.pos == target && u.military);
    let defender = match city {
        Some(c) => guard.filter(|_| city_tile_defender(c.hp, true) == CityTileDefender::Garrison),
        None => guard.or_else(|| view.units.iter().find(|u| u.pos == target)),
    };
    let held = city.filter(|_| defender.is_none());
    let def_name = match (defender, city) {
        (Some(u), _) => kind_name(view, u.owner, u.kind).to_string(),
        (None, Some(c)) => c.name.clone(),
        (None, None) => "Target".into(),
    };
    // The core's table starts with the unit's name as its people call it: a stranger's says the plain kind (#2805).
    let mut their_strength = strength(&f.defender_strength, held.is_some());
    if let Some(c) = held {
        let peoples =
            faction_of(view, c.owner).map(|f| data::building_name_for(f, BuildingKind::Walls));
        for t in &mut their_strength.terms {
            if peoples == Some(t.label.as_str()) {
                t.label = walls_name(view, c).into();
            }
        }
    }
    if let Some(u) = defender {
        let peoples = unit_name(view, u.owner, u.kind);
        if let Some(base) = their_strength
            .terms
            .first_mut()
            .filter(|_| peoples != def_name)
        {
            base.label = base.label.replace(peoples, &def_name);
        }
    }
    let def_kind = defender.map(|u| (u.kind, faction_of(view, u.owner)));

    // The city's shot falls on your unit with the least health: it is in this fight only when that is this one.
    let elsewhere = city
        .filter(|_| f.city_strike.is_some())
        .and_then(|c| city_shot_target(view, c))
        .filter(|u| u.id != unit.id);
    let fire: Option<CityFireOutcome> = match elsewhere {
        Some(_) => None,
        None => city_fire_outcome(f, my_faction.unwrap_or(Faction::India), unit.kind),
    };

    let assault = assault.filter(|_| city.is_some());
    let destroyed = assault.is_some_and(|a| a.city_destroyed);
    let mates = match assault {
        Some(a) if !ranged => a
            .shares
            .iter()
            .filter(|s| !s.ranged && s.unit != unit.id)
            .count(),
        _ => 0,
    };
    let pooled_reply = destroyed || (!ranged && assault.is_some_and(|a| a.attacks > 1));
    let full_counter = fire.map_or(f.expected_damage_to_attacker, |x| x.attack);
    let counter = match assault {
        Some(a) if pooled_reply => a.reply,
        _ => full_counter,
    };
    let win = match assault {
        Some(a) if a.can_capture => a.capture_chance,
        Some(CityAssaultForecast {
            garrison: Some(g), ..
        }) => g.destroyed_chance,
        _ => fire.map_or(f.win_chance, |x| x.win.max(0) as u32),
    };
    let captures = !ranged && charges;
    let win_label = match (assault, &f.garrison) {
        (Some(a), _) if a.can_capture => "capture the city",
        (Some(a), _) if a.garrison.is_some() => "destroy the garrison",
        (Some(_), _) => "drop it to 0 health",
        (None, Some(g)) if !g.shielded && captures => "kill the garrison, capture",
        (None, Some(g)) if !g.shielded => "destroy the garrison",
        (None, garrison) if city.is_some() => {
            if captures && garrison.is_none() {
                "capture it"
            } else {
                "drop it to 0 health"
            }
        }
        _ => "destroy it",
    };
    let taken = fire.map_or(0, |x| x.fire) + counter;
    let loss = if pooled_reply {
        if taken >= f.attacker_hp { 100 } else { 0 }
    } else {
        fire.map_or(f.loss_chance, |x| x.loss.max(0) as u32)
    };
    let own_walls = match held {
        Some(_) => fire.map_or(f.walls.map_or(0, |w| w.expected_damage), |x| x.walls),
        None => 0,
    };
    let dealt = fire.map_or(f.expected_damage_to_defender, |x| x.dealt + x.walls);
    let hp_after = match &fire {
        Some(x) if !pooled_reply => x.hp_after,
        _ => (f.attacker_hp - taken).max(0),
    };
    let garrison_after = assault.and_then(|a| {
        let g = a.garrison.as_ref()?;
        (Some(g.unit) == defender.map(|u| u.id)).then_some(g.hp_after)
    });
    let def_after = match (assault, held) {
        (Some(a), Some(_)) => a.city_hp_after,
        _ => garrison_after.unwrap_or((f.defender_hp - (dealt - own_walls).max(0)).max(0)),
    };
    let walls_hp = f.walls.map_or(0, |w| w.hp);
    let walls_loss = match (assault, held) {
        (Some(a), Some(_)) if (a.attacks > 1 || f.walls.is_none()) && a.walls_hp > 0 => {
            (a.walls_hp - a.walls_hp_after).max(0)
        }
        (_, Some(_)) => walls_hp.min(own_walls),
        _ => 0,
    };
    let pooled =
        assault.is_some_and(|a| a.attacks > 1) && (held.is_some() || garrison_after.is_some());
    let walls_word = city.map_or("Walls", |c| walls_name(view, c));
    // A missing pooled amount must never fall back to the pre-volley population.
    let sack_gold = match assault {
        Some(a) => a.sack_gold,
        None if !ranged && others == 0 => f.sack_gold,
        None => None,
    };
    let sacked = sack_gold.is_some()
        || city
            .is_some_and(|c| my_faction.is_some() && legatum_core::forecast::sacks_city(view, c));
    let mut head = headline(&Ends {
        win: win >= 100,
        loss: loss >= 100,
        win_label,
        unit: label,
        them: &def_name,
        city: city.map(|c| c.name.as_str()),
        you_lose: f.attacker_hp - hp_after,
        they_lose: f.defender_hp - def_after,
        walls_lose: walls_loss,
        sacked,
        pooled,
        walls: walls_word,
        garrison_hit: city.is_some() && defender.is_some(),
    });
    if let Some(c) = city.filter(|_| destroyed) {
        head.mark = Mark::Survive;
        head.title = format!("Destroys {}", c.name);
        head.tone = Tone::Even;
    }
    let lost = loss >= 100;

    // What the strip warns of: an empire's end, the occupation lock, then losing the unit (which the title may say).
    let taking = assault.is_some_and(|a| a.can_capture && a.capture_chance > 0);
    let last_city = city
        .filter(|_| taking)
        .and_then(|c| last_city_line(view, c, sacked));
    let lock = city
        .filter(|c| taking && last_city.is_none() && !sacked && unit.military && c.pos != unit.pos)
        .and_then(|c| c.occupation_lock.map(|by| (c, by)));
    let risk = match &fire {
        _ if head.mark == Mark::Loss => None,
        Some(x) if (pooled_reply && loss > 0) || (!pooled_reply && x.can_die) => Some(format!(
            "Your {label} will be destroyed (city fire included)."
        )),
        None if pooled_reply && loss > 0 => Some(format!(
            "Your {label} will be destroyed: it loses {counter} health to the counterattack."
        )),
        None if mates == 0 && !ranged && loss > 0 => {
            Some(format!("Your {label} will be destroyed."))
        }
        _ => None,
    };
    let exposed = assault.map_or(f.garrison_at_risk, |a| a.garrison_at_risk);
    let danger =
        "Visible ranged units can kill your new garrison next turn. Send relief or lose the city.";
    let warn = last_city
        .clone()
        .or_else(|| exposed.then(|| danger.to_string()))
        .or_else(|| {
            lock.map(|(c, by)| {
                format!(
                    "Your unit stays in {} as its garrison until Peace with {}.",
                    c.name,
                    with_the(&empire_if_met(view, by))
                )
            })
        })
        .or_else(|| risk.clone())
        .or_else(|| (others > 0).then(|| "These numbers are for this attack alone.".into()));

    let homecoming = !destroyed
        && !ranged
        && charges
        && city.is_some_and(|c| c.owner != unit.owner && c.founder == Some(unit.owner));
    let home_line = city.filter(|_| homecoming).map(|c| {
        format!(
            "If you take it, {} keeps its full population (you founded it).",
            c.name
        )
    });
    let taken_now = match assault {
        Some(a) => a.can_capture && a.capture_chance >= 100,
        None => !ranged && win >= 100 && win_label.contains("capture"),
    };
    let peak = (!ranged && view.can_attack_peak(unit.owner, unit.kind, target))
        .then_some("Your unit stays beside the Mountain even if it wins.");
    const DESTROYED: &str = "Kills its last population. Nothing is captured.";
    let line = match (city, sack_gold) {
        _ if destroyed => Some(DESTROYED.into()),
        _ if peak.is_some() => peak.map(String::from),
        (Some(_), Some(gold)) if taken_now => Some(if gold > 0 {
            format!("The city burns: +{gold} Gold.")
        } else {
            "The city burns.".into()
        }),
        _ if homecoming && taken_now => {
            Some("It keeps its full population (you founded it).".into())
        }
        _ => home_line.clone(),
    };

    // Health: the parts of your loss sum to it (TS `healthSplit`).
    let split = fire.map_or_else(Vec::new, |x| {
        let shot = x.fire.min(f.attacker_hp);
        [
            ("City fire", shot),
            ("Counterattack", f.attacker_hp - hp_after - shot),
        ]
        .into_iter()
        .filter(|(_, value)| *value > 0)
        .map(|(label, value)| Part { label, value })
        .collect()
    });
    let mut health = vec![Health {
        icon: "mark-heal",
        label: format!("Your {label}"),
        hp: f.attacker_hp,
        after: (!lost).then_some(hp_after),
        split,
    }];
    let walls_bar = held
        .and(f.walls.as_ref())
        .filter(|w| w.max_hp > 0)
        .map(|w| Bar {
            name: walls_word.into(),
            hp: w.hp,
            after: w.hp - walls_loss,
            max: w.max_hp,
        });
    if let (Some(bar), Some(c), true) = (&walls_bar, city, walls_loss > 0) {
        health.push(Health {
            icon: "ui-siege",
            label: format!("{}'s {walls_word}", c.name),
            hp: bar.hp,
            after: Some(bar.after),
            split: Vec::new(),
        });
    }
    let them_lost = destroyed || (held.is_none() && win >= 100);
    // Walls that take the whole hit leave the city's own health as it was: that row says nothing.
    if !(walls_bar.is_some() && walls_loss > 0 && def_after == f.defender_hp) {
        health.push(Health {
            icon: "mark-heal",
            label: if city.is_some() && held.is_none() {
                format!("{def_name} garrison")
            } else {
                def_name.clone()
            },
            hp: f.defender_hp,
            after: (!them_lost).then_some(def_after),
            split: Vec::new(),
        });
    }

    // The whole fight at the city: its garrison, and whether the city falls (TS `assaultSummary`). A lone attack on
    // an empty city says nothing more than the rows above.
    let (mut result, mut block) = (None, None);
    let whole = assault.filter(|a| a.garrison.is_some() || a.attacks > 1);
    let captured_now = whole.is_some_and(|a| a.can_capture && a.capture_chance >= 100);
    if let (Some(a), Some(c)) = (whole, city) {
        let g = a.garrison.as_ref();
        let garrison = g.map(|g| format!("{} garrison", kind_name(view, g.owner, g.kind)));
        let mut rows: Vec<(String, i32, i32, Option<String>)> = Vec::new();
        if a.city_hp > 0 && def_after != a.city_hp_after {
            rows.push((c.name.clone(), a.city_hp, a.city_hp_after, None));
        }
        // A fallen city's garrison is the defender's own row already.
        if let (Some(g), Some(name)) = (g, &garrison)
            && garrison_after != Some(def_after)
        {
            let gone = g.hp - g.hp_after;
            let mut said = Vec::new();
            if g.carried > 0 {
                said.push(if g.carried < gone {
                    format!(
                        "−{gone} health, {} of it from the hit that emptied the city",
                        g.carried
                    )
                } else {
                    format!("−{} health, from the hit that emptied the city", g.carried)
                });
            }
            if g.destroyed_chance >= 100 {
                said.push("destroyed".into());
            }
            let note = (!said.is_empty()).then(|| said.join("; "));
            rows.push((name.clone(), g.hp, g.hp_after, note));
        }
        let untouched = g.is_some_and(|g| g.hp_after > 0 && g.hp_after == g.hp);
        let left = match (g, &garrison) {
            // "Survives with 100 health" reads as if something had hit it.
            (Some(_), Some(name)) if untouched => Some(format!("its {name} takes no damage")),
            (Some(g), Some(name)) if g.hp_after > 0 => {
                Some(format!("its {name} survives with {} health", g.hp_after))
            }
            _ if a.city_hp_after > 0 => {
                Some(format!("{} keeps {} health", c.name, a.city_hp_after))
            }
            _ => None,
        };
        let falls = if sacked { "sacked" } else { "captured" };
        let ends = if destroyed {
            Said {
                text: DESTROYED.into(),
                tone: Tone::Plain,
            }
        } else if let Some(to) = a.liberated_to {
            let who = if to == view.me {
                "you".to_string()
            } else {
                with_the(&empire_if_met(view, to))
            };
            Said {
                text: format!("{} returns to {who} unless a replacement arrives.", c.name),
                tone: if to == view.me {
                    Tone::Good
                } else {
                    Tone::Plain
                },
            }
        } else if !a.can_capture {
            // That a shot takes no city is among the rules below.
            Said {
                text: match (left, &garrison) {
                    (Some(_), Some(name)) if untouched => {
                        format!("{}'s {name} takes no damage.", c.name)
                    }
                    (Some(l), _) => format!("After this turn {l}."),
                    (None, _) => String::new(),
                },
                tone: Tone::Plain,
            }
        } else if a.capture_chance >= 100 {
            Said {
                text: if homecoming {
                    format!(
                        "{} is captured this turn, with its full population.",
                        c.name
                    )
                } else {
                    format!("{} is {falls} this turn.", c.name)
                },
                tone: Tone::Good,
            }
        } else {
            let left = left.map(|l| format!(": {l}")).unwrap_or_default();
            Said {
                text: format!("{} is not {falls} this turn{left}.", c.name),
                tone: Tone::Bad,
            }
        };
        if a.attacks > 1 {
            block = Some(Block {
                title: format!(
                    "The whole fight at {}: {} attacks this turn",
                    c.name, a.attacks
                ),
                rows: rows
                    .into_iter()
                    .filter(|(_, hp, after, note)| hp != after || note.is_some())
                    .map(|(label, hp, after, note)| BlockRow {
                        label,
                        value: if hp == after {
                            hp.to_string()
                        } else {
                            format!("{hp} → {after}")
                        },
                        note,
                    })
                    .collect(),
                result: ends,
            });
        } else {
            health.extend(
                rows.into_iter()
                    .skip_while(|(label, ..)| *label == c.name)
                    .filter(|(_, hp, after, _)| hp != after)
                    .map(|(label, hp, after, _)| Health {
                        icon: "mark-heal",
                        label,
                        hp,
                        after: (after > 0).then_some(after),
                        split: Vec::new(),
                    }),
            );
            result = Some(ends).filter(|r| !r.text.is_empty());
        }
    }

    let mut notes: Vec<Note> = Vec::new();
    let mut note = |key, text: String, tone, icon| {
        notes.push(Note {
            key,
            text,
            tone,
            icon,
        })
    };
    if let Some(c) = city.filter(|_| !destroyed) {
        if !ranged && capture_scores(view, c) {
            let text =
                if view.rule_experiments.limited_wars && capital_fall_of(view, c.id).is_none() {
                    format!("+1 VP if you keep {} at Peace", c.name)
                } else {
                    format!("+1 VP while you hold {}", c.name)
                };
            note("capital-vp", text, Tone::Vp, "vp");
        }
        if let Some(text) = home_line.clone().filter(|_| !captured_now) {
            note("homecoming", text, Tone::Good, "city");
        }
        if captures
            && c.owner != unit.owner
            && !sacked
            && let Some(text) = upkeep_line(view)
        {
            note("upkeep", text, Tone::Bad, "yield-gold");
        }
        if let Some(gold) = sack_gold.filter(|g| *g > 0) {
            let each = legatum_core::economy::celts_sack_gold(1);
            note(
                "sack",
                if taken_now {
                    format!("The city burns for +{gold} Gold ({each} per population).")
                } else {
                    format!(
                        "If you take the city, it burns for +{gold} Gold ({each} per population)."
                    )
                },
                if taken_now { Tone::Good } else { Tone::Plain },
                "yield-gold",
            );
        }
    }
    if let Some(text) = peak {
        note("peak", text.into(), Tone::Plain, "mark-move");
    }
    let rides_off = !ranged
        && defender
            .is_some_and(|u| combat::outrider_blocks(unit.kind, u.kind, unit.pos.distance(target)));
    if rides_off {
        note(
            "outrider",
            format!("If the {def_name} moves this turn, it gets away."),
            Tone::Bad,
            "mark-move",
        );
    }
    let (mine, theirs) = (f.attacker_strength.total, f.defender_strength.total);
    if let (Some(them), true) = (def_kind, defender.is_some_and(|u| u.military))
        && outclasses(them, (unit.kind, my_faction), theirs, mine)
    {
        note(
            "era",
            format!(
                "{def_name} is {}: strength {theirs} against your {mine}.",
                eras_newer(them.0, unit.kind)
            ),
            Tone::Bad,
            "ui-alert",
        );
    }
    if let Some((c, _)) = lock {
        note(
            "lock",
            if exposed {
                danger.to_string()
            } else {
                format!("Your {label} stays as {}'s garrison until Peace.", c.name)
            },
            Tone::Bad,
            "mark-lock",
        );
    }
    if let Some(text) = last_city {
        note("last-city", text, Tone::Bad, "ui-alert");
    }
    if let (Some(c), Some(g), None) = (city, &f.garrison, whole) {
        let name = kind_name(view, g.owner, g.kind);
        let text = match (g.shielded, ranged) {
            (true, _) => format!(
                "{} takes damage first, then its {name} garrison.{}",
                c.name,
                if ranged {
                    ""
                } else if sacked {
                    " A melee attacker sacks the city if the garrison falls."
                } else {
                    " A melee attacker captures if the garrison falls."
                }
            ),
            (false, true) => format!(
                "{} has fallen: this shot hits its {name} garrison ({} health).",
                c.name, g.hp
            ),
            (false, false) => format!(
                "{} has fallen: you fight its {name} garrison ({} health), and destroying it {} the city.",
                c.name,
                g.hp,
                if sacked { "sacks" } else { "captures" }
            ),
        };
        note("garrison", text, Tone::Plain, "fortify");
    }
    if let Some(c) = city {
        let tier = data::siege_tier(&view.research.known.iter().copied().collect());
        // Your attacks break the Walls together: "halve this hit" beside "100 → 0" reads as a contradiction.
        let together = pooled
            && walls_loss > 0
            && walls_loss >= walls_hp
            && f.walls.is_none_or(|w| w.break_chance < 100);
        if let Some((text, tone)) = walls_line(f, &c.name, tier, dealt, walls_word)
            && !(together && tone == Tone::Plain)
        {
            note("walls", text, tone, "ui-siege");
        }
        if c.hp > 0 && c.hp < c.max_hp && dealt > 0 && !captured_now && !destroyed {
            note(
                "city-heal",
                format!(
                    "Damaging {} stops its +{} health end-of-turn heal this turn.",
                    c.name,
                    data::CITY_HEAL
                ),
                Tone::Good,
                "mark-heal",
            );
        }
    }
    if mates > 0 && counter != 0 {
        let s = if mates == 1 { ("", "s") } else { ("s", "") };
        let full = if counter >= full_counter {
            String::new()
        } else {
            format!(", not {full_counter}")
        };
        note(
            "counter",
            format!(
                "{mates} other unit{} also attack{}, so you share the counterattack: {} health{full}.",
                s.0,
                s.1,
                counter.min(f.attacker_hp)
            ),
            Tone::Plain,
            "fortify",
        );
    }
    if others > 0 {
        note(
            "alone",
            if others == 1 {
                "You ordered another attack on this target. These numbers are for this attack alone."
                    .into()
            } else {
                format!(
                    "You ordered {others} other attacks on this target. These numbers are for this attack alone."
                )
            },
            Tone::Plain,
            "ui-alert",
        );
    }
    let mut rules = Vec::new();
    if let Some(c) = city {
        match (&f.city_strike, &fire) {
            (Some(shot), Some(x)) => {
                let deadly = combat::damage(
                    shot.city_strength.total,
                    shot.attacker_defense.total,
                    combat::ROLL_MAX,
                ) >= f.attacker_hp;
                let still = if f.walls.is_some_and(|w| w.covered > 0) {
                    "still "
                } else {
                    ""
                };
                note(
                    "city-fire",
                    format!(
                        "City fire: {} {still}fires first, −{} health to your {label}{}.",
                        c.name,
                        x.fire,
                        if deadly { ", which destroys it" } else { "" }
                    ),
                    Tone::Bad,
                    "city",
                );
                // The shot has the totals of the tables above: say the rule, not the same terms again; at other
                // strengths, name the two.
                let reduced = if ranged {
                    ""
                } else {
                    " Your unit then attacks with the health it has left."
                };
                rules.push(
                    if shot.city_strength.total == theirs && shot.attacker_defense.total == mine {
                        format!(
                            "A city fires at the unit with the least health in range, before anyone moves.{reduced}"
                        )
                    } else {
                        format!(
                            "{} fires at the unit with the least health in range, before anyone moves. Its strength is {} against your {label}'s {}.{reduced}",
                            c.name, shot.city_strength.total, shot.attacker_defense.total
                        )
                    },
                );
            }
            (Some(_), None) => {
                if let Some(u) = elsewhere {
                    note(
                        "city-fire-elsewhere",
                        format!(
                            "{} fires at the unit with the least health in range: likely your {} ({} health), not this {label}.",
                            c.name,
                            unit_name(view, u.owner, u.kind),
                            u.hp
                        ),
                        Tone::Plain,
                        "city",
                    );
                }
                rules.push(
                    "A city fires at the unit with the least health in range, before anyone moves."
                        .into(),
                );
            }
            (None, _) if !c.walls => note(
                "no-city-fire",
                format!(
                    "{} cannot fire back: it has no standing {walls_word}.",
                    c.name
                ),
                Tone::Good,
                "city",
            ),
            _ => {}
        }
        if !destroyed {
            rules.push(match (ranged, charges) {
                (_, false) if sacked => "Only a melee unit can sack this city.".into(),
                (_, true) if sacked => {
                    "To sack this city, your unit must survive and clear every enemy unit in it."
                        .into()
                }
                (true, true) => "A shot can't take a city. Charge it to capture it.".into(),
                (_, false) => {
                    "Ranged units can't capture cities; move a melee unit in to take it.".into()
                }
                _ => {
                    "To capture the city, your unit must survive and clear every enemy unit in it."
                        .to_string()
                }
            });
        }
    }
    if let Some(text) = risk {
        note("risk", text, Tone::Bad, "ui-alert");
    }
    if let Some(text) = fortify_line(f, defender, &def_name, win, &fire) {
        note("fortify", text, Tone::Plain, "fortify");
    }
    if !ranged && !destroyed {
        rules.push(if rides_off {
            format!(
                "If it rides away, your {label} stops where it is and needs orders. If it stays, your {label} attacks once."
            )
        } else {
            let follows = if city.is_none() && defender.is_some() {
                format!(
                    " If the {def_name} moves, your {label} follows if it can."
                )
            } else {
                String::new()
            };
            format!("Your {label} attacks once, then needs orders.{follows}")
        });
        rules.push(
            "A unit that moves in may defend instead. It gets no terrain or Fortify bonus.".into(),
        );
    }

    let sign = match head.trade {
        Tone::Good => "▲ ",
        Tone::Bad => "▼ ",
        _ => "",
    };
    FightCard {
        mark: head.mark,
        title: head.title,
        tone: head.tone,
        line,
        warn,
        verb: if ranged { "Ranged Attack" } else { "Attack" },
        you: Some(Side {
            name: label.into(),
            hp: f.attacker_hp,
            after: if lost { 0 } else { hp_after },
            max: data::UNIT_HP,
            lost,
            walls: None,
            unit: Some((unit.kind, my_faction)),
            barbarian: false,
        }),
        them: Some(Side {
            name: def_name,
            hp: f.defender_hp,
            after: def_after,
            max: held.map_or(data::UNIT_HP, |c| c.max_hp),
            lost: them_lost,
            walls: walls_bar,
            unit: defender.map(|u| (u.kind, met_faction(view, u.owner))),
            barbarian: defender.is_some_and(|u| u.owner.is_barbarian()),
        }),
        why: Why {
            detail: Said {
                text: format!("{sign}{}", head.detail),
                tone: head.trade,
            },
            health,
            result,
            you: Some(strength(&f.attacker_strength, false)),
            them: Some(their_strength),
            block,
            notes,
            rules,
        },
        numbers: Numbers {
            win,
            loss,
            dealt: if pooled {
                walls_loss + f.defender_hp - def_after
            } else {
                dealt
            },
            walls: walls_loss,
        },
    }
}

/// TS `fortifyText`: the forecast counts the defender as still fortified; one that fires first is not.
fn fortify_line(
    f: &BattleForecast,
    defender: Option<&UnitView>,
    name: &str,
    win: u32,
    fire: &Option<CityFireOutcome>,
) -> Option<String> {
    let defender = defender.filter(|_| !f.ranged)?;
    let bonus = f
        .defender_strength
        .parts
        .iter()
        .find(|(label, v)| label == "Fortified" && *v > 0)?
        .1;
    let bare = primitive_odds(
        f.attacker_strength.total,
        f.defender_strength.total - bonus,
        (f.attacker_hp - fire.map_or(0, |x| x.fire)).max(1),
        f.defender_hp,
        true,
        100,
    )
    .win;
    let first = match (defender.ranged > 0 && bare != win, bare >= 100) {
        (false, _) => "",
        (true, true) => " If it fires first, it loses that bonus, and then you destroy it.",
        (true, false) => " If it fires first, it loses that bonus.",
    };
    Some(format!(
        "This assumes the {name} stays fortified (+{bonus} strength).{first}"
    ))
}
