//! What the unit page says about a unit: its stats as tiles, its class, its rank, its battle record, its rules text
//! and what its upgrade gains. Mirrors `app/src/mobile/pages/unitFacts.ts` (`statTiles`, `classWords`, `rankLine`),
//! `app/src/unitNotes.ts` (`classRule`, `siegeNote`), `app/src/battleRecord.ts::recordLine`,
//! `app/src/ui/UnitImprovements.tsx` (`upgradeGain`, `upgradeStepBreakdown`) and the standing notes of
//! `app/src/mobile/pages/UnitPage.tsx`. Parity: `app/src/client.wasm.test.ts`.

use crate::city::YieldPart;
use crate::path::TurnStart;
use crate::pickers::unit_name;
use crate::rel::can_enter;
use legatum_core::combat::{
    CLASS_BONUS_PERCENT, MOUNTED_CITY_PENALTY_PERCENT, TRIANGLE_END_ERA_TIER,
};
use legatum_core::data;
use legatum_core::experiments::FactionRule;
use legatum_core::kind_set::KindSet;
use legatum_core::rules::promotion::{SPARTA_MAX_LEVEL, strength_bonus};
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{BuildingKind, Faction, Terrain, UnitClass, UnitKind};
use serde::Serialize;

/// One stat: the figure, one word, its one-line rule, and what adds up to it when more than one thing does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StatTile {
    /// "strength", "ranged", "moves", "health" or "sight".
    pub key: &'static str,
    /// The web's icon beside the figure ("mark-heal").
    pub icon: &'static str,
    pub value: String,
    pub word: String,
    pub tip: String,
    /// Shown in red: strength short of supply, a badly hurt unit.
    pub bad: bool,
    /// Empty when the figure has one source.
    pub parts: Vec<YieldPart>,
}

/// A unit's class and what it does in the triangle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ClassRule {
    pub name: &'static str,
    pub rule: String,
}

/// Everything the page says that needs only the view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnitFacts {
    pub tiles: Vec<StatTile>,
    /// "Ranged · Industrial era"; "Civilian" for a unit that does not fight.
    pub class_words: String,
    /// None for a unit with no class (Scouts, civilians).
    pub class_rule: Option<ClassRule>,
    /// "Level 2 · +20% strength"; None before the first level.
    pub rank: Option<String>,
    /// What the next level needs; None for another empire's unit and a civilian.
    pub next: Option<String>,
    /// "4 battles · 2 enemies destroyed"; None for a unit that has not fought.
    pub record: Option<String>,
    /// Its rules text: what is true of its kind, then of where it stands.
    pub notes: Vec<String>,
}

fn part(label: impl Into<String>, amount: i32) -> YieldPart {
    YieldPart {
        label: label.into(),
        amount,
    }
}

fn plural(n: i32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn unit_facts(view: &PlayerView, unit: &UnitView) -> UnitFacts {
    let faction = view.faction_of(unit.owner);
    let (rank, next) = rank_line(unit, faction);
    UnitFacts {
        tiles: stat_tiles(view, unit),
        class_words: class_words(unit.kind, unit.military),
        class_rule: class_rule(unit.kind).filter(|_| unit.military),
        rank,
        next,
        record: record_line(unit),
        notes: notes(view, unit),
    }
}

/// TS `statTiles`, with the parts of each figure beside its tip.
fn stat_tiles(view: &PlayerView, unit: &UnitView) -> Vec<StatTile> {
    let mine = unit.owner == view.me;
    let level = unit.level;
    let name = unit_name(view, unit.owner, unit.kind);
    let sourced = |base: i32, more: &[(String, i32)]| -> Vec<YieldPart> {
        let more: Vec<YieldPart> = more
            .iter()
            .filter(|(_, n)| *n != 0)
            .map(|(label, n)| part(label.as_str(), *n))
            .collect();
        if more.is_empty() {
            return more;
        }
        std::iter::once(part(name, base)).chain(more).collect()
    };
    let mut tiles = Vec::new();
    let bonus = strength_bonus(unit.strength, level);
    let full = unit.strength + bonus;
    let short = match (
        unit.unsupplied.map(legatum_core::resources::name),
        unit.unsupplied_steel,
    ) {
        (Some(r), true) => Some(format!("{r} and Steel")),
        (Some(r), false) => Some(r.to_string()),
        (None, true) => Some("Steel".to_string()),
        (None, false) => None,
    };
    let lost = short.as_ref().and(unit.unsupplied_loss).unwrap_or(0);
    if unit.military && full > 0 {
        let strength = full - lost;
        let mut tip = format!("Strength {strength} in attack and defence");
        if level > 0 {
            tip += &format!(": +{bonus} from level {level}");
        }
        tip.push('.');
        let mut more = vec![(format!("Level {level}"), bonus)];
        if let Some(short) = short.as_deref().filter(|_| lost > 0) {
            tip += &format!(" Short of {short}: {full} once supplied.");
            more.push((format!("Short of {short}"), -lost));
        }
        tiles.push(StatTile {
            key: "strength",
            icon: "fortify",
            value: strength.to_string(),
            word: "strength".into(),
            tip,
            bad: lost > 0,
            parts: sourced(unit.strength, &more),
        });
    }
    if unit.ranged > 0 {
        let bonus = strength_bonus(unit.ranged, level);
        let ranged = unit.ranged + bonus;
        let reach = if unit.range == 1 {
            "at the next tile".into()
        } else {
            format!("up to {} tiles away", unit.range)
        };
        tiles.push(StatTile {
            key: "ranged",
            icon: "unit-archer",
            value: ranged.to_string(),
            word: format!("range {}", unit.range),
            tip: format!("Ranged strength {ranged}, {reach}. The target can't hit back."),
            bad: false,
            parts: sourced(unit.ranged, &[(format!("Level {level}"), bonus)]),
        });
    }
    let start = TurnStart::new(view, unit.owner);
    let extra = start.bonus(unit.pos);
    let moves = unit.max_moves + extra;
    // TS `moveBonusSource`.
    let from = if !start.road(unit.pos) {
        "on the Coast"
    } else if start.railways == Some(true) {
        "on a railway"
    } else {
        "on a road"
    };
    tiles.push(StatTile {
        key: "moves",
        icon: "mark-move",
        value: moves.to_string(),
        word: "moves".into(),
        // TS `movesSentence`.
        tip: if start.road(unit.pos) && start.railways.is_none() {
            let railways = unit.max_moves + data::RAILWAY_MOVES;
            format!("Moves this turn: {moves}, or {railways} if its empire knows Railways.")
        } else if extra > 0 {
            format!("Moves this turn: {moves}, including {extra} from starting {from}.")
        } else {
            format!("Moves this turn: {moves}.")
        },
        bad: false,
        parts: sourced(unit.max_moves, &[(format!("Starts {from}"), extra)]),
    });
    let unhurt = data::ignores_wounds_rules(
        view.rule_experiments.faction_rules_off,
        view.faction_of(unit.owner),
        unit.kind,
    );
    tiles.push(StatTile {
        key: "health",
        icon: "mark-heal",
        value: unit.hp.to_string(),
        word: "health".into(),
        tip: format!(
            "Health {} of 100. {}",
            unit.hp,
            if unhurt {
                "Its wounds cost it no strength."
            } else {
                "Strength drops by 1 for every 10 health lost."
            }
        ),
        bad: unit.hp < 35,
        parts: Vec::new(),
    });
    if let Some(sight) = unit.sight.filter(|_| mine) {
        let ground = view.index(unit.pos).and_then(|i| view.tiles[i].terrain);
        tiles.push(StatTile {
            key: "sight",
            icon: "effect-insight",
            value: sight.to_string(),
            word: "sight".into(),
            tip: match ground {
                Some(Terrain::Hills) => format!("Sees {sight} tiles, counting 1 for Hills."),
                Some(Terrain::Mountains) => {
                    format!("Sees {sight} tiles, counting 2 for the Mountain.")
                }
                _ => format!("Sees {sight} tiles. Hills add 1."),
            },
            bad: false,
            parts: Vec::new(),
        });
    }
    tiles
}

fn class_name(class: UnitClass) -> &'static str {
    match class {
        UnitClass::Melee => "Melee line",
        UnitClass::Ranged => "Ranged",
        UnitClass::Mounted => "Mounted",
        UnitClass::Air => "Air",
    }
}

/// TS `classWords`.
fn class_words(kind: UnitKind, military: bool) -> String {
    if !military {
        return "Civilian".into();
    }
    let era = format!(
        "{} era",
        legatum_core::eras::era_name(data::unit_era_tier(kind))
    );
    match data::unit_class(kind) {
        Some(class) => format!("{} · {era}", class_name(class)),
        None => era,
    }
}

/// TS `classRule`.
fn class_rule(kind: UnitKind) -> Option<ClassRule> {
    let class = data::unit_class(kind)?;
    let rule = if data::unit_era_tier(kind) >= TRIANGLE_END_ERA_TIER {
        "No class bonuses for or against it.".into()
    } else {
        match class {
            UnitClass::Melee => format!(
                "Beats mounted: +{CLASS_BONUS_PERCENT}% strength against mounted units, attacking or defending."
            ),
            UnitClass::Ranged => {
                "Beats the melee line: strikes from range, and the target can't hit back.".into()
            }
            UnitClass::Mounted => format!(
                "Beats ranged: +{CLASS_BONUS_PERCENT}% strength charging ranged units. Horses have −{MOUNTED_CITY_PENALTY_PERCENT}% strength charging a city."
            ),
            UnitClass::Air => "Based in a city; strikes from the air.".into(),
        }
    };
    Some(ClassRule {
        name: class_name(class),
        rule,
    })
}

/// TS `rankLine`: the rank, and what the next level needs.
fn rank_line(unit: &UnitView, faction: Faction) -> (Option<String>, Option<String>) {
    let level = unit.level;
    let sparta = faction == Faction::Sparta;
    let top = level == if sparta { SPARTA_MAX_LEVEL } else { 5 };
    let rank = (level > 0).then(|| {
        let name = match (top, sparta) {
            (true, true) => "Spartan veteran".into(),
            (true, false) => "Veteran".into(),
            _ => format!("Level {level}"),
        };
        format!(
            "{name} · +{}% strength",
            i32::from(level) * data::PROMOTION_STRENGTH_PERCENT
        )
    });
    let next = unit.xp.and_then(|xp| match unit.xp_next {
        Some(at) => Some(format!(
            "{} more experience to level {}",
            at.saturating_sub(xp),
            level + 1
        )),
        None => (level > 0).then(|| "Highest level".into()),
    });
    (rank, next)
}

/// TS `recordLine`.
fn record_line(unit: &UnitView) -> Option<String> {
    let r = unit
        .record
        .as_ref()
        .filter(|r| r.battles > 0 || r.cities > 0)?;
    let counts = [
        (r.battles, "battle", "battles", ""),
        (r.kills, "enemy", "enemies", " destroyed"),
        (r.cities, "city", "cities", " taken"),
    ];
    let said: Vec<String> = counts
        .iter()
        .filter(|(n, ..)| *n > 0)
        .map(|(n, one, many, did)| format!("{}{did}", plural(i32::from(*n), one, many)))
        .collect();
    Some(said.join(" · "))
}

/// TS `siegeNote`.
pub fn siege_note(view: &PlayerView, unit: &UnitView) -> String {
    if data::built_in_siege(unit.kind) {
        return format!(
            "Siege built in: full damage to Walls up to level {}.",
            data::wall_level_label(data::unit_era_tier(unit.kind))
        );
    }
    let tier = if unit.owner == view.me {
        data::siege_tier(&view.research.known.iter().copied().collect::<KindSet<_>>())
    } else {
        0
    };
    format!(
        "Siege: full damage to Walls up to level {}.",
        data::wall_level_label(tier.max(1))
    )
}

/// The page's rules text, in the web page's order: Harrying, Siege and indirect fire by kind, then what holds where the
/// unit stands.
fn notes(view: &PlayerView, unit: &UnitView) -> Vec<String> {
    let mut notes: Vec<String> = Vec::new();
    if data::is_horse_mounted(unit.kind) {
        notes.push("Harrying: a charge on a reachable enemy overtakes it if it flees.".into());
    }
    if unit.siege || data::built_in_siege(unit.kind) {
        notes.push(siege_note(view, unit));
    }
    if data::indirect_fire(unit.kind, true) {
        notes.push("Fires over terrain at targets your team can see, with built-in Siege.".into());
    }
    if unit.owner != view.me {
        return notes;
    }
    let tile = view.tile(unit.pos);
    if tile.is_some_and(|t| matches!(t.terrain, Some(Terrain::Coast | Terrain::Ocean))) {
        let water = if tile.is_some_and(|t| t.terrain == Some(Terrain::Ocean)) {
            "Ocean"
        } else {
            "Coast"
        };
        notes.push(format!(
            "Embarked on {water}: no terrain defence or fortification bonus."
        ));
    }
    if !can_enter(view, unit.kind, tile.and_then(|t| t.owner), false) {
        notes.push(
            "Closed foreign territory: no attacks, healing or fortification. Every move must bring it closer to an exit."
                .into(),
        );
    }
    if unit.military && unit.fortify > 0 {
        notes.push(format!("Resting defence +{}.", unit.fortify));
    }
    notes
}

/// TS `upgradeGain`: what `unit` gains as a `to`, its level counted ("+10 Strength · +12 ranged").
pub fn upgrade_gain(view: &PlayerView, unit: &UnitView, to: UnitKind) -> String {
    let next = data::unit_stats_for_rules(
        view.rule_experiments.faction_rules_off,
        view.faction_of(unit.owner),
        to,
    );
    let total = |n: i32| n + strength_bonus(n, unit.level);
    let mut gain = format!("{:+} Strength", total(next.strength) - total(unit.strength));
    if next.ranged > 0 {
        gain += &format!(" · {:+} ranged", total(next.ranged) - total(unit.ranged));
    } else if unit.ranged > 0 {
        gain += " · Loses its bow";
    }
    gain
}

/// What an upgrade keeps, and when the unit acts again. A wounded Roman melee unit in its own city with a Castrum gains
/// health too (core `rules::units`, `UpgradeUnit`; the web's `castrumHeal`).
pub fn upgrade_after(view: &PlayerView, unit: &UnitView) -> String {
    let castrum = view.faction_of(unit.owner) == Faction::Rome
        && data::unit_class(unit.kind) == Some(UnitClass::Melee)
        && !view.rule_experiments.rule_off(FactionRule::RomeCastrum)
        && view.cities.iter().any(|c| {
            c.pos == unit.pos
                && c.owner == unit.owner
                && c.detail
                    .as_ref()
                    .is_some_and(|d| d.buildings.contains(&BuildingKind::Walls))
        });
    let healed = if castrum { (100 - unit.hp).min(50) } else { 0 };
    if healed > 0 {
        format!(
            "Castrum restores {healed} health. It keeps its promotions and can act again next turn."
        )
    } else {
        "Keeps its health and promotions. It can act again next turn.".into()
    }
}

/// TS `upgradeStepBreakdown`: the upgrade's price, one part per form on the way ("Spearman → Phalangite 80"), each
/// step's faction and technology parts folded in. Empty when the upgrade is free or has no price yet.
pub fn upgrade_steps(view: &PlayerView, unit: &UnitView) -> Vec<YieldPart> {
    let (Some(price), Some(to)) = (&unit.upgrade_breakdown, unit.upgrade_to) else {
        return Vec::new();
    };
    if price.total <= 0 {
        return Vec::new();
    }
    const BASE: &str = "Base upgrade Gold";
    let mut groups: Vec<i32> = Vec::new();
    for (i, (label, n)) in price.parts.iter().enumerate() {
        match groups.last_mut() {
            Some(last) if i > 0 && label != BASE => *last += n,
            _ => groups.push(*n),
        }
    }
    let name = |kind| unit_name(view, unit.owner, kind);
    let steps = &unit.upgrade_steps;
    if groups.len() != steps.len() || price.parts.first().is_none_or(|p| p.0 != BASE) {
        return vec![part(
            format!("{} → {}", name(unit.kind), name(to)),
            price.total,
        )];
    }
    let from = std::iter::once(&unit.kind).chain(steps);
    from.zip(steps)
        .zip(groups)
        .map(|((from, to), n)| part(format!("{} → {}", name(*from), name(*to)), n))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::state::Map;
    use legatum_core::{GameSetup, Hex, PlayerId, TechId};

    /// A Spearman of the viewer's, as its view shows it.
    fn spearman() -> (PlayerView, UnitView) {
        let setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
        let at = Hex::from_offset(4, 4);
        let id = spawn_unit(&mut state, PlayerId(0), UnitKind::Spearman, at);
        let view = legatum_core::view::player_view(&state, PlayerId(0));
        let unit = view.units.iter().find(|u| u.id == id).unwrap().clone();
        (view, unit)
    }

    fn tile(facts: &UnitFacts, key: &str) -> StatTile {
        facts.tiles.iter().find(|t| t.key == key).unwrap().clone()
    }

    #[test]
    fn strength_names_its_level_and_its_missing_supply() {
        let (view, mut u) = spearman();
        assert!(tile(&unit_facts(&view, &u), "strength").parts.is_empty());
        u.level = 1;
        u.unsupplied = Some(legatum_core::Resource::Iron);
        u.unsupplied_loss = Some(5);
        let bonus = strength_bonus(u.strength, 1);
        let t = tile(&unit_facts(&view, &u), "strength");
        assert!(t.bad);
        assert_eq!(t.value, (u.strength + bonus - 5).to_string());
        assert_eq!(
            t.parts,
            [
                part("Spearman", u.strength),
                part("Level 1", bonus),
                part("Short of Iron", -5)
            ]
        );
    }

    #[test]
    fn moves_count_the_road_it_starts_on() {
        let (mut view, u) = spearman();
        assert_eq!(
            tile(&unit_facts(&view, &u), "moves").value,
            u.max_moves.to_string()
        );
        let i = view.index(u.pos).unwrap();
        view.tiles[i].road = 1;
        let t = tile(&unit_facts(&view, &u), "moves");
        assert_eq!(t.value, (u.max_moves + 1).to_string());
        assert_eq!(
            t.parts,
            [part("Spearman", u.max_moves), part("Starts on a road", 1)]
        );
        view.research.known.push(TechId::Railways);
        let t = tile(&unit_facts(&view, &u), "moves");
        let moves = u.max_moves + 2;
        assert_eq!(
            t.tip,
            format!("Moves this turn: {moves}, including 2 from starting on a railway.")
        );
    }

    #[test]
    fn a_rivals_moves_never_use_the_viewers_railways() {
        let (mut view, mut u) = spearman();
        let i = view.index(u.pos).unwrap();
        view.tiles[i].road = 1;
        view.research.known.push(TechId::Railways);
        u.owner = PlayerId(1);
        let rivals = view.players.iter().filter(|p| p.alive).count() as i32 - 1;
        assert!(rivals > 1);
        let mut tip = |known_by: i32| {
            for t in &mut view.research.catalog {
                if t.tech == TechId::Railways {
                    t.known_by = known_by;
                }
            }
            tile(&unit_facts(&view, &u), "moves").tip
        };
        assert_eq!(
            tip(0),
            "Moves this turn: 3, including 1 from starting on a road."
        );
        assert_eq!(
            tip(1),
            "Moves this turn: 3, or 4 if its empire knows Railways."
        );
        assert_eq!(
            tip(rivals),
            "Moves this turn: 4, including 2 from starting on a railway."
        );
    }

    #[test]
    fn a_rival_on_the_coast_gets_its_extra_move() {
        let (mut view, mut u) = spearman();
        u.owner = PlayerId(1);
        let i = view.index(u.pos).unwrap();
        view.tiles[i].terrain = Some(Terrain::Coast);
        assert_eq!(
            tile(&unit_facts(&view, &u), "moves").tip,
            "Moves this turn: 3, including 1 from starting on the Coast."
        );
    }

    #[test]
    fn the_sight_tip_counts_the_hills_under_the_unit() {
        let (mut view, mut u) = spearman();
        assert_eq!(
            tile(&unit_facts(&view, &u), "sight").tip,
            "Sees 2 tiles. Hills add 1."
        );
        let i = view.index(u.pos).unwrap();
        view.tiles[i].terrain = Some(Terrain::Hills);
        u.sight = Some(3);
        assert_eq!(
            tile(&unit_facts(&view, &u), "sight").tip,
            "Sees 3 tiles, counting 1 for Hills."
        );
        view.tiles[i].terrain = Some(Terrain::Mountains);
        u.sight = Some(4);
        assert_eq!(
            tile(&unit_facts(&view, &u), "sight").tip,
            "Sees 4 tiles, counting 2 for the Mountain."
        );
    }

    #[test]
    fn steel_only_and_combined_shortage_apply_one_penalty_and_name_steel() {
        let (view, mut u) = spearman();
        u.kind = UnitKind::EarlyTank;
        u.strength = 52;
        u.unsupplied = None;
        u.unsupplied_steel = true;
        u.unsupplied_loss = Some(13);

        let steel_only = unit_facts(&view, &u);
        let st = tile(&steel_only, "strength");
        assert_eq!(st.value, "39");
        assert!(st.bad);
        assert_eq!(
            st.tip,
            "Strength 39 in attack and defence. Short of Steel: 52 once supplied."
        );
        assert!(
            st.parts
                .iter()
                .any(|p| p.label == "Short of Steel" && p.amount == -13)
        );

        u.unsupplied = Some(legatum_core::resources::Resource::Oil);
        let combined = unit_facts(&view, &u);
        let ct = tile(&combined, "strength");
        assert_eq!(ct.value, "39");
        assert!(ct.bad);
        assert_eq!(
            ct.tip,
            "Strength 39 in attack and defence. Short of Oil and Steel: 52 once supplied."
        );
        assert!(
            ct.parts
                .iter()
                .any(|p| p.label == "Short of Oil and Steel" && p.amount == -13)
        );
    }

    #[test]
    fn a_castrum_restores_health_on_a_roman_melee_upgrade() {
        let setup = GameSetup::standard(1, [Faction::Rome, Faction::Byzantium]);
        let mut state = blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
        let (me, at) = (PlayerId(0), Hex::from_offset(4, 4));
        let settler = spawn_unit(&mut state, me, UnitKind::Settler, at);
        let city = legatum_core::rules::cities::found_city(&mut state, settler, &mut Vec::new())
            .expect("a city");
        let id = spawn_unit(&mut state, me, UnitKind::Spearman, at);
        let mut after = |hp, walls| {
            state.units.get_mut(&id).unwrap().hp = hp;
            let buildings = &mut state.cities.get_mut(&city).unwrap().buildings;
            buildings.retain(|b| *b != BuildingKind::Walls);
            buildings.extend(walls);
            let view = legatum_core::view::player_view(&state, me);
            let unit = view.units.iter().find(|u| u.id == id).unwrap();
            upgrade_after(&view, unit)
        };
        let walls = Some(BuildingKind::Walls);
        assert!(
            after(30, walls).starts_with("Castrum restores 50 health. It keeps its promotions")
        );
        assert!(after(80, walls).starts_with("Castrum restores 20 health."));
        assert!(after(100, walls).starts_with("Keeps its health and promotions."));
        assert!(after(30, None).starts_with("Keeps its health and promotions."));
    }

    #[test]
    fn an_upgrade_price_folds_each_step() {
        let (view, mut u) = spearman();
        u.upgrade_to = Some(UnitKind::Pikeman);
        u.upgrade_steps = vec![UnitKind::Phalangite, UnitKind::Pikeman];
        let mut price = legatum_core::Breakdown::default();
        price.add("Base upgrade Gold", 80);
        price.add("Faction", -10);
        price.add("Base upgrade Gold", 100);
        u.upgrade_breakdown = Some(price.into());
        let name = |kind| unit_name(&view, u.owner, kind);
        let (a, b, c) = (
            name(UnitKind::Spearman),
            name(UnitKind::Phalangite),
            name(UnitKind::Pikeman),
        );
        assert_eq!(
            upgrade_steps(&view, &u),
            [
                part(format!("{a} → {b}"), 70),
                part(format!("{b} → {c}"), 100)
            ]
        );
    }
}
