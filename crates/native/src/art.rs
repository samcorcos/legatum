//! What the native screens draw beside a name: the painting of a production item (the web's `itemPicture.ts`,
//! `unlockArt.ts`) and of a technology, with the line its card says (`techCardUnlocks.ts`, `ResearchPage.tsx`). The
//! paintings are the files `tools/release/app-dist.sh` puts under `terrain/`; Swift draws them (`NativeArt.swift`).
//! `tests/fixtures/native-art.json` holds every answer: this file's tests keep it equal to these tables, and
//! `app/src/nativeArt.test.ts` keeps it equal to the web's.

use legatum_core::data::{
    building_name_for, is_great_work, tech_card_effects_in, unit_name, unit_name_for,
};
use legatum_core::experiments::{EGYPT_NILE_BUILD_PERCENT, RuleExperiments};
use legatum_core::research::TechUnlock;
use legatum_core::resources::{self, Resource};
use legatum_core::rules::barbarians::{MELEE_LINE, RANGED_LINE};
use legatum_core::types::ImprovementKind;
use legatum_core::view::PlayerView;
use legatum_core::{BuildingKind, Faction, IndustryProject, ProductionItem, TechId, UnitKind};
use legatum_render::pieces::art::{unit_art, unit_art_slug, unit_icon};
use serde::Serialize;

/// What a picture is drawn from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Picture {
    /// The painting, under the app's `terrain/`: "unlocks/building-granary-128.png".
    pub art: Option<String>,
    /// The engraved icon (`icons/<icon>.svg`) that stands in for a missing painting.
    pub icon: String,
}

/// A cost and the yield it is paid in ("food", as its icon `yield-food` ends).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Price {
    pub amount: i32,
    pub unit: &'static str,
}

/// What a build draws beside its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RowArt {
    pub picture: Picture,
    /// None for a project, which runs until changed.
    pub price: Option<Price>,
}

fn lower(kind: impl std::fmt::Debug) -> String {
    format!("{kind:?}").to_lowercase()
}

fn unlock(slug: impl std::fmt::Display) -> Option<String> {
    Some(format!("unlocks/{slug}-128.png"))
}

/// A unit's painted miniature as `faction` fields it, and the glyph behind it. With no faction (an empire not met) it
/// is the plain unit's, never a people's own. A barbarian's is `barbarian_picture`.
pub fn unit_picture(kind: UnitKind, faction: impl Into<Option<Faction>>) -> Picture {
    let faction = faction.into();
    Picture {
        art: unit_art_slug(kind, faction).map(|slug| format!("units/{slug}-256.png")),
        icon: unit_icon(kind, faction),
    }
}

/// `barbarianArtSlug`: a barbarian's own raider painting, which every kind a camp fields has. Any other kind (a
/// defeated empire's rebel Horsemen, say) keeps the plain unit's.
pub fn barbarian_picture(kind: UnitKind) -> Picture {
    let camps_field = matches!(
        kind,
        UnitKind::Scout | UnitKind::Spearman | UnitKind::Archer
    ) || MELEE_LINE.contains(&kind)
        || RANGED_LINE.contains(&kind);
    let plain = unit_picture(kind, None);
    match unit_art(kind) {
        Some(slug) if camps_field => Picture {
            art: Some(format!("units/barbarian-{slug}-256.png")),
            ..plain
        },
        _ => plain,
    }
}

/// `buildingArtSlug`: a faction's own building has its own painting.
fn building_slug(building: BuildingKind, faction: Faction) -> String {
    use BuildingKind as B;
    use Faction as F;
    let building = match building {
        B::FertilizerWorks => return improvement_slug(ImprovementKind::Farm, true).into(),
        B::HaberBoschPlant => B::Factory,
        B::ChipFab => B::Fab18,
        B::UpgradeWalls => B::Walls,
        other => other,
    };
    let own = matches!(
        (faction, building),
        (F::Switzerland | F::Rome, B::Walls)
            | (F::Germany, B::Forge)
            | (F::Athens, B::Library)
            | (F::India, B::Market)
            | (F::Egypt, B::Granary)
            | (F::Russia, B::Mill)
            | (F::Inca, B::Roadworks)
    );
    if own {
        format!("building-{}-{}", lower(building), lower(faction))
    } else {
        format!("building-{}", lower(building))
    }
}

/// `buildingIconName`.
fn building_icon(building: BuildingKind, faction: Faction) -> String {
    use BuildingKind as B;
    use Faction as F;
    match (faction, building) {
        (F::Switzerland, B::Walls | B::UpgradeWalls) => "building-alpineredoubt".into(),
        (F::Rome, B::Walls | B::UpgradeWalls) => "building-castrum".into(),
        (F::Germany, B::Forge) => "building-foundry".into(),
        (F::Athens, B::Library) => "building-lyceum".into(),
        (F::India, B::Market) => "building-market-india".into(),
        (F::Egypt, B::Granary) => "building-royalgranary".into(),
        (_, B::UpgradeWalls) => "building-walls".into(),
        _ => format!("building-{}", lower(building)),
    }
}

/// `improvementArtSlug`.
fn improvement_slug(improvement: ImprovementKind, upgraded: bool) -> &'static str {
    use ImprovementKind as I;
    match (improvement, upgraded) {
        (I::Farm, false) => "improvement-farm",
        (I::Farm, true) => "improvement-irrigated-farm",
        (I::Pasture, false) => "improvement-pasture",
        (I::Pasture, true) => "improvement-ranch",
        (I::Quarry, false) => "improvement-quarry",
        (I::Quarry, true) => "improvement-deep-quarry",
        (I::Mine, false) => "improvement-mine",
        (I::Mine, true) => "improvement-deep-mine",
        (I::FishingBoats, false) => "improvement-fishing-boats",
        (I::FishingBoats, true) | (I::Aquaculture, _) => "improvement-aquaculture",
        (I::LumberMill, _) => "improvement-lumber-mill",
        (I::SaltpetreWorks, _) => "improvement-saltpetre-works",
        (I::OilWell, _) => "improvement-oil-well",
        (I::QuartzMine, _) => "improvement-quartz-mine",
    }
}

/// `itemPicture.ts`: a production item's painting as `faction` builds it, and the icon behind it.
pub fn item_picture(item: &ProductionItem, faction: Faction) -> Picture {
    let (art, icon) = match *item {
        ProductionItem::Unit { unit } => return unit_picture(unit, faction),
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => (
            unlock(building_slug(building, faction)),
            building_icon(building, faction),
        ),
        ProductionItem::Improvement { improvement, .. } => (
            unlock(improvement_slug(improvement, false)),
            format!("improvement-{}", lower(improvement)),
        ),
        ProductionItem::Project { project } => (
            unlock(format_args!("project-{}", lower(project))),
            match project {
                IndustryProject::Grow => "yield-food".into(),
                other => format!("yield-{}", lower(other)),
            },
        ),
    };
    Picture { art, icon }
}

/// Production's worth in the yield its people build with: Egypt pays in surplus Food (`costInFactionYield`).
pub fn build_price(production: i32, faction: Faction) -> Price {
    if faction != Faction::Egypt {
        return Price {
            amount: production,
            unit: "production",
        };
    }
    let percent = i32::from(EGYPT_NILE_BUILD_PERCENT).max(1);
    Price {
        amount: (production * 100 + percent - 1) / percent,
        unit: "food",
    }
}

/// A production row's picture and cost.
pub fn production_art(item: &ProductionItem, cost: i32, faction: Faction) -> RowArt {
    RowArt {
        picture: item_picture(item, faction),
        price: (!matches!(item, ProductionItem::Project { .. }))
            .then(|| build_price(cost, faction)),
    }
}

/// The unit a rule line names, one or many of them ("Musketmen", "Main Battle Tank"), by its common name or its
/// people's own ("Keshigs", the Mongols' Cataphracts).
fn unit_by_word(word: &str, faction: Faction) -> Option<UnitKind> {
    UnitKind::ALL.into_iter().find(|k| {
        [unit_name(*k), unit_name_for(faction, *k)]
            .into_iter()
            .any(|name| word == name || word == legatum_client::report::plural_unit(name))
    })
}

/// The unit an upgrade line leads to ("Howitzers can upgrade to Artillery").
fn upgrade_target(label: &str, faction: Faction) -> Option<UnitKind> {
    let (_, to) = label.split_once(" can upgrade to ")?;
    let to = to.strip_suffix(" and lose the bow").unwrap_or(to);
    unit_by_word(to.split_once(": ").map_or(to, |(unit, _)| unit), faction)
}

/// `effectArtUrl`: the painting of one rule on a technology's card; None while it is unpainted.
fn effect_painting(tech: TechId, label: &str, faction: Faction) -> Option<String> {
    use BuildingKind as B;
    use ImprovementKind as I;
    use TechId as T;
    if let Some(unit) = upgrade_target(label, faction) {
        return unit_picture(unit, faction).art;
    }
    let improvement = |i, upgraded| unlock(improvement_slug(i, upgraded));
    // The rule's own building, never a faction's replacement of it, as on the web.
    let building = |b: BuildingKind| unlock(format_args!("building-{}", lower(b)));
    let starts = |s: &str| label.starts_with(s);
    if starts("Shared Food bonus") {
        return unlock("project-food");
    }
    match tech {
        T::RecursiveAi if starts("Reveal the whole map") => {
            return unlock("effect-recursiveai-map");
        }
        T::StealthTechnology => return unlock("effect-quantumcomputing"),
        T::NuclearFission => return unlock("effect-fusionpower"),
        // Its Biplane line names no unit: it shows the Fighter, the default line.
        T::AirPower if starts("Each Biplane can upgrade") => {
            return unit_picture(UnitKind::Fighter, faction).art;
        }
        _ => {}
    }
    let by_words = [
        ("Wheat Farms and Pastures upgrade", I::Farm, true),
        ("Can build Farms", I::Farm, false),
        ("Can build Mines", I::Mine, false),
        ("Can build Lumber Mills", I::LumberMill, false),
        ("Can build Aquaculture", I::Aquaculture, false),
        ("Fishing Boats upgrade", I::FishingBoats, true),
        ("Mines upgrade", I::Mine, true),
        ("Quarries upgrade", I::Quarry, true),
        ("Improved Iron deposits", I::Mine, false),
        ("Pastures +1", I::Pasture, false),
    ];
    if let Some((_, i, upgraded)) = by_words.iter().find(|(words, ..)| starts(words)) {
        return improvement(*i, *upgraded);
    }
    if label.ends_with("free of upkeep") {
        return unlock("project-gold");
    }
    if starts("Upgrade Gold") {
        return unlock("effect-militaryengineering");
    }
    match tech {
        T::Education => return unlock("project-science"),
        T::Banking => return unlock("project-gold"),
        T::Cannonry => return unlock("effect-metallurgy"),
        _ => {}
    }
    let named = [
        ("University", B::University),
        ("Granary", B::Granary),
        ("Workshop", B::Workshop),
        ("Library", B::Library),
        ("Market", B::Market),
        ("Bank", B::Bank),
    ];
    let names = |name: &str| {
        label
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word == name)
    };
    // The first of this list the line names, not the first in the line, as on the web.
    if let Some((_, b)) = named.iter().find(|(name, _)| names(name)) {
        return building(*b);
    }
    if starts("Roadworks link") {
        return building(B::Roadworks);
    }
    if starts("Mines on a resource +1") || starts("Mines +1") {
        return improvement(I::Mine, true);
    }
    if starts("Factories") {
        return building(B::Factory);
    }
    match tech {
        T::CropRotation => building(B::Granary),
        T::Combustion => improvement(I::OilWell, false),
        T::MilitaryScience => unlock("effect-militaryengineering"),
        T::Philosophy => building(B::GreatLibrary),
        T::CodeOfLaws => unlock("effect-codeoflaws-claim"),
        // Owed a painting (`OWED` in `app/src/unlockArt.test.ts`).
        T::ReplaceableParts | T::Flight | T::MassMobilisation | T::Penicillin => None,
        other => unlock(format_args!("effect-{}", lower(other))),
    }
}

/// One benefit on a technology's card: its rank there, its words and its painting.
pub(crate) struct Benefit<'a> {
    rank: u8,
    /// Its short headline: "Unlocks Library", "Reveals Iron".
    pub(crate) line: String,
    pub(crate) art: Option<String>,
    /// Its full wording, where there is room (`moments/unlocks.rs`): "Library", "Reveals Iron on the map".
    pub(crate) label: String,
    /// The building or unit behind it; none for a rule.
    pub(crate) unlock: Option<&'a TechUnlock>,
    /// What its line leaves out. A unit's own notes: "From Jet Fighter", "strikes 7 tiles, guards 7". A shortened
    /// rule's full wording: "Quarries upgrade: Deep Quarry (+1 Production)".
    pub(crate) notes: Vec<String>,
}

/// An upgrade line that tells of the unit it leads to: that unit, and what its own line adds (`parseUpgradeEffect`,
/// `parseUpgradeDetail` and `unitNote`).
fn upgrade_notes(label: &str, faction: Faction) -> Option<(UnitKind, Vec<String>)> {
    let to = upgrade_target(label, faction)?;
    let (from, rest) = label.split_once(" can upgrade to ")?;
    let from = unit_name_for(faction, unit_by_word(from, faction)?);
    let loses = if rest.ends_with(" and lose the bow") {
        " (loses the bow)"
    } else {
        ""
    };
    let mut notes = vec![format!("From {from}{loses}")];
    if let Some((_, rules)) = rest.split_once(": ") {
        let rules: Vec<String> = rules
            .split("; ")
            .map(|rule| {
                let between = |start, end| rule.strip_prefix(start)?.strip_suffix(end);
                if let Some(n) = between("strike up to ", " tiles away") {
                    format!("strikes {n} tiles")
                } else if let Some(n) = between("guard ", " tiles around their city") {
                    format!("guards {n}")
                } else if let Some(who) = between("only ", " intercept them") {
                    format!("only {who} stop it")
                } else if rule == "strike and scout anywhere on the map" {
                    "strikes and scouts anywhere on the map".into()
                } else {
                    rule.into()
                }
            })
            .collect();
        notes.push(rules.join("; ").replace("; guards ", ", guards "));
    }
    Some((to, notes))
}

/// `factionEffectLabel`: a rule of core's in the words the game shows this people.
fn card_words(label: &str, faction: Faction) -> String {
    let forge = building_name_for(faction, BuildingKind::Forge);
    match label {
        "+1 Production per Workshop family" => {
            return format!("+1 Production for each Workshop, {forge} and Factory");
        }
        "Horsemen can upgrade to Cataphracts" if faction == Faction::Mongols => {
            return "Horsemen can upgrade to Keshigs".into();
        }
        _ => {}
    }
    if faction == Faction::Mongols
        && let Some(to) = label.strip_prefix("Cataphracts can upgrade to ")
    {
        return format!("Keshigs can upgrade to {to} and lose the bow");
    }
    match label {
        "+1 Science per Library family" => {
            "+1 Science for each Library, University and Research Lab"
        }
        "+1 Science per University family" => "+1 Science for each University and Research Lab",
        "+1 Food per Granary family" => "+1 Food for each Granary and Mill",
        "+1 Gold per Bank family" => "+1 Gold for each Bank and Stock Exchange",
        "+1 Gold per Market family" => "+1 Gold for each Market and Bank",
        "Every city claims its best available ring-2 tile" => {
            "Each city claims its best tile 2 tiles out"
        }
        "Stealth aircraft use 1 Silicon each; earlier aircraft keep Oil" => {
            "Stealth aircraft use Silicon instead of Oil"
        }
        other => other,
    }
    .into()
}

/// `techCardLine`: the shortest wording of a rule already in `card_words`.
fn short_line(label: &str) -> String {
    if label.starts_with("+1 Production for each Workshop, ") {
        return "Workshops and upgrades +1 Production".into();
    }
    if label.starts_with("+1 Science for each Library, ") {
        return "Libraries and upgrades +1 Science".into();
    }
    if let Some((what, gain)) = label
        .strip_prefix("Can build ")
        .and_then(|l| l.strip_suffix(')')?.split_once(" ("))
    {
        return format!("{what} {gain}");
    }
    match label {
        "Mines upgrade: Deep Mine (+1 Gold on Copper, +1 Production on Iron and Coal)" => {
            "Mines +1 Production, Copper +1 Gold"
        }
        "Mines upgrade: Deep Mine (+1 Production on Iron and Coal)" => {
            "Iron and Coal Mines +1 Production"
        }
        "Mines upgrade: Deep Mine (+1 Gold on Copper)" => "Copper Mines +1 Gold",
        "Quarries upgrade: Deep Quarry (+1 Production)" => "Quarries +1 Production",
        "Wheat Farms and Pastures upgrade: Irrigated Farm, Ranch (+1 Food)" => {
            "Wheat Farm/Pasture +1 Food"
        }
        "Fishing Boats upgrade: Aquaculture (+1 Food)" => "Aquaculture +1 Food",
        "Units can equip Siege: full damage to Walls level I" => "Equip Siege: Walls I",
        "Siege: full damage to Walls up to level II" => "Siege: Walls II",
        "Siege: full damage to Walls up to level III" => "Siege: Walls III",
        "Units that start a turn on a road get +2 moves" => "Road start: +2 moves",
        "Land units cost 10% less Production" => "Land units 10% cheaper",
        "Factories, Stock Exchanges and Research Labs no longer need Coal or Oil" => {
            "Factories, Stock Exchanges and Labs need no Coal or Oil"
        }
        "Reveal the whole map to your team; units still need sight" => {
            "Reveal the whole map to your team"
        }
        "Upgrade Gold costs −50%" => "Upgrade Gold −50%",
        "Each Biplane can upgrade to either one, your choice" => "Biplanes upgrade to either one",
        other => other,
    }
    .to_string()
}

/// `techCardUnlocks`: what `tech` gives `faction`, the most worth wanting first. An upgrade to a unit the same card
/// unlocks is part of that unit's line.
pub(crate) fn benefits(
    rules: RuleExperiments,
    unlocks: &[TechUnlock],
    tech: TechId,
    faction: Faction,
) -> Vec<Benefit<'_>> {
    let items: Vec<&TechUnlock> = unlocks.iter().filter(|u| u.tech == tech).collect();
    let mut out: Vec<Benefit> = items
        .iter()
        .map(|u| Benefit {
            rank: match u.item {
                ProductionItem::Building { building } => {
                    u8::from(!is_great_work(building) || u.locked_note.is_some())
                }
                ProductionItem::Unit { .. } => 2,
                ProductionItem::Improvement { .. } => 3,
                _ => 4,
            },
            line: format!("Unlocks {}", u.name),
            art: item_picture(&u.item, faction).art,
            label: u.name.clone(),
            unlock: Some(u),
            notes: Vec::new(),
        })
        .collect();
    for label in tech_card_effects_in(rules, faction, tech) {
        let label = &card_words(label, faction);
        if let Some((unit, notes)) = upgrade_notes(label, faction)
            && let Some(row) = out.iter_mut().find(|b| {
                b.unlock
                    .is_some_and(|u| u.item == ProductionItem::Unit { unit })
            })
        {
            row.notes = notes;
            continue;
        }
        // The Stealth aircraft's supply is on their own lines.
        if label.starts_with("Stealth aircraft use ") {
            let mut users = out
                .iter_mut()
                .filter(|b| b.label.starts_with("Stealth "))
                .peekable();
            if users.peek().is_some() {
                users.for_each(|b| b.notes.push("uses Silicon".into()));
                continue;
            }
        }
        let line = short_line(label);
        out.push(Benefit {
            rank: if label.contains("can upgrade to") {
                5
            } else {
                4
            },
            notes: (line != *label)
                .then(|| label.clone())
                .into_iter()
                .collect(),
            line,
            art: effect_painting(tech, label, faction),
            label: label.clone(),
            unlock: None,
        });
    }
    for r in Resource::ALL {
        if resources::is_strategic(r) && resources::revealed_by(rules, r) == Some(tech) {
            let twice = (faction == Faction::Germany && r == Resource::Iron)
                .then_some("your deposits supply twice as much");
            let label = format!("Reveals {} on the map", resources::name(r));
            out.push(Benefit {
                rank: 3,
                line: format!("Reveals {}", resources::name(r)),
                art: Some(format!("resources/{}-256.png", lower(r))),
                label: match twice {
                    Some(twice) => format!("{label} · {twice}"),
                    None => label,
                },
                unlock: None,
                // "on the map" is no news under "Reveals Iron".
                notes: twice
                    .map(|_| "Your deposits supply twice as much".to_string())
                    .into_iter()
                    .collect(),
            });
        }
    }
    out.sort_by_key(|b| b.rank);
    out
}

/// A painting for a slot over 42 points: its 256 px file.
pub fn large(picture: Picture) -> Picture {
    Picture {
        art: picture.art.map(|a| a.replace("-128.png", "-256.png")),
        ..picture
    }
}

/// A technology's picture (its first benefit with a painting, `lead` in `ResearchPage.tsx`) and its headline (its
/// first benefit), from the view's unlocks.
pub fn tech_art(view: &PlayerView, tech: TechId) -> (Picture, Option<String>) {
    let list = benefits(
        view.rule_experiments,
        &view.research.unlocks,
        tech,
        view.faction_of(view.me),
    );
    let picture = Picture {
        art: list.iter().find_map(|b| b.art.clone()),
        // The web's mark for a technology with nothing painted.
        icon: "milestone-six-techs".into(),
    };
    (picture, list.into_iter().next().map(|b| b.line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::production_page::ProductionPage;
    use crate::session::{ClientSession, solo_setup};
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn session(faction: Faction) -> ClientSession {
        let setup = solo_setup(7, faction);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        s
    }

    #[test]
    fn a_barbarian_picture_is_its_raider_wherever_one_is_painted() {
        let units = repo().join("app/src/assets/units");
        let mut raiders = 0;
        for kind in UnitKind::ALL {
            let art = barbarian_picture(kind).art;
            let raider = unit_art(kind).map(|slug| format!("barbarian-{slug}-256.png"));
            match raider.filter(|file| units.join(file).exists()) {
                Some(file) => {
                    raiders += 1;
                    assert_eq!(art, Some(format!("units/{file}")), "{kind:?}");
                }
                None => assert_eq!(art, unit_picture(kind, None).art, "{kind:?}"),
            }
        }
        let painted = std::fs::read_dir(&units)
            .unwrap()
            .filter_map(|f| f.unwrap().file_name().into_string().ok())
            .filter(|f| f.starts_with("barbarian-") && f.ends_with("-256.png"))
            .count();
        assert_eq!(raiders, painted, "a raider painting no unit shows");
    }

    /// The same answer for several peoples is one row that names them all.
    fn add(rows: &mut Vec<Value>, faction: Faction, row: Value) {
        for r in rows.iter_mut() {
            if r["is"] == row {
                r["factions"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(format!("{faction:?}")));
                return;
            }
        }
        rows.push(json!({ "factions": [format!("{faction:?}")], "is": row }));
    }

    /// Every production item and technology, for every people.
    fn answers() -> Value {
        let tile = legatum_core::Hex { q: 0, r: 0 };
        let mut items: Vec<ProductionItem> = legatum_core::data::production_items()
            .filter(|i| {
                !matches!(
                    i,
                    ProductionItem::Unit {
                        unit: UnitKind::HeirToTheThrone
                    }
                )
            })
            .collect();
        use ImprovementKind as I;
        items.extend(
            [
                I::Farm,
                I::Pasture,
                I::Quarry,
                I::Mine,
                I::FishingBoats,
                I::LumberMill,
                I::Aquaculture,
                I::OilWell,
                I::SaltpetreWorks,
                I::QuartzMine,
            ]
            .map(|improvement| ProductionItem::Improvement { improvement, tile }),
        );
        use IndustryProject as P;
        items.extend(
            [P::Gold, P::Science, P::Grow, P::Food]
                .map(|project| ProductionItem::Project { project }),
        );
        let (mut item_rows, mut tech_rows) = (Vec::new(), Vec::new());
        for item in &items {
            for faction in Faction::ALL {
                let p = item_picture(item, faction);
                add(
                    &mut item_rows,
                    faction,
                    json!({ "item": item, "art": p.art, "icon": p.icon }),
                );
            }
        }
        for faction in Faction::ALL {
            let s = session(faction);
            let view = s.player_view();
            for tech in TechId::ALL {
                let (picture, line) = tech_art(view, tech);
                let unlocks: Vec<Value> = view
                    .research
                    .unlocks
                    .iter()
                    .filter(|u| u.tech == tech)
                    .map(|u| json!({ "item": u.item, "name": u.name }))
                    .collect();
                let rows: Vec<Value> =
                    benefits(view.rule_experiments, &view.research.unlocks, tech, faction)
                        .into_iter()
                        .map(|b| json!([b.line, b.art, b.notes]))
                        .collect();
                add(
                    &mut tech_rows,
                    faction,
                    json!({ "tech": tech, "unlocks": unlocks, "art": picture.art, "icon": picture.icon, "line": line, "rows": rows }),
                );
            }
        }
        json!({ "items": item_rows, "techs": tech_rows })
    }

    /// The answers the web's test reads (`app/src/nativeArt.test.ts`), one row a line. After a change to the art or
    /// the cards, write them anew with `UPDATE_NATIVE_ART=1 cargo test -p legatum-native --lib art::`.
    #[test]
    fn the_fixture_holds_every_answer() {
        let answers = answers();
        let file = repo().join("crates/native/tests/fixtures/native-art.json");
        if std::env::var_os("UPDATE_NATIVE_ART").is_some() {
            let list = |key: &str| {
                let rows: Vec<String> = answers[key]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(Value::to_string)
                    .collect();
                format!("\"{key}\": [\n{}\n]", rows.join(",\n"))
            };
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(
                &file,
                format!("{{{},\n{}}}\n", list("items"), list("techs")),
            )
            .unwrap();
        }
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert!(kept == answers, "native-art.json is out of date");
    }

    /// Every painting named here is in the repository, and `app-dist.sh` copies its kind to the app.
    #[test]
    fn the_app_carries_every_painting() {
        let script = std::fs::read_to_string(repo().join("tools/release/app-dist.sh")).unwrap();
        let answers = answers();
        let mut seen = 0;
        for key in ["items", "techs"] {
            for row in answers[key].as_array().unwrap() {
                // Every item is painted; a technology with no benefit has nothing to show.
                let Some(art) = row["is"]["art"].as_str() else {
                    assert_eq!(key, "techs", "{row}");
                    assert_eq!(row["is"]["line"], Value::Null, "{row}");
                    continue;
                };
                seen += 1;
                let file = repo().join("app/src/assets").join(art);
                assert!(file.is_file(), "{art} is not painted");
                let (folder, name) = art.split_once('/').unwrap();
                let glob = match folder {
                    "units" => "units/*-256.png",
                    "resources" => "resources/*-256.png",
                    _ if name.starts_with("building-") => "unlocks/building-*.png",
                    _ if name.starts_with("improvement-") => "unlocks/improvement-*-128.png",
                    _ if name.starts_with("project-") => "unlocks/project-*-128.png",
                    _ => "unlocks/effect-*-128.png",
                };
                assert!(
                    script.contains(&format!("app/src/assets/{glob}")),
                    "app-dist.sh leaves out {glob}"
                );
            }
        }
        assert!(seen > 100);
        // So is every line of every technology's card, less the three rules still owed a painting.
        for row in answers["techs"].as_array().unwrap() {
            for line in row["is"]["rows"].as_array().unwrap() {
                if let Some(art) = line[1].as_str() {
                    let file = repo().join("app/src/assets").join(art);
                    assert!(file.is_file(), "{art} is not painted: {row}");
                } else {
                    let owed = ["ReplaceableParts", "Flight", "MassMobilisation"];
                    assert!(owed.contains(&row["is"]["tech"].as_str().unwrap()), "{row}");
                }
            }
        }
    }

    /// `app-dist.sh` leaves out the improvement, project and effect paintings that no item and no line of any
    /// technology's card shows, for any people, and the 256 px ones that lead no details page; only those.
    #[test]
    fn the_app_carries_no_painting_nothing_draws() {
        let mut drawn: std::collections::BTreeSet<String> = answers()["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|row| row["is"]["art"].as_str())
            // Small in the list, large in a build's details.
            .flat_map(|art| [art.to_string(), art.replace("-128.png", "-256.png")])
            .collect();
        for faction in Faction::ALL {
            let s = session(faction);
            for tech in TechId::ALL {
                let view = s.player_view();
                drawn.extend(
                    benefits(view.rule_experiments, &view.research.unlocks, tech, faction)
                        .into_iter()
                        .filter_map(|b| b.art),
                );
                // A technology's own picture is large in its details.
                drawn.extend(large(tech_art(view, tech).0).art);
            }
        }
        let script = std::fs::read_to_string(repo().join("tools/release/app-dist.sh")).unwrap();
        let mut unused = Vec::new();
        for file in std::fs::read_dir(repo().join("app/src/assets/unlocks")).unwrap() {
            let name = file.unwrap().file_name().into_string().unwrap();
            let kind = ["improvement-", "project-", "effect-"]
                .iter()
                .any(|k| name.starts_with(k));
            let size = name.ends_with("-128.png") || name.ends_with("-256.png");
            if kind && size && !drawn.contains(&format!("unlocks/{name}")) {
                unused.push(name);
            }
        }
        unused.sort();
        let left_out: Vec<&str> = script
            .lines()
            .filter_map(|l| l.trim().strip_prefix("rm app/dist/terrain/unlocks/"))
            .collect();
        assert_eq!(left_out, unused);
    }

    /// The pickers send one picture and price a row, in the rows' order; the city page pictures its builds.
    #[test]
    fn the_pickers_and_the_city_page_carry_their_paintings() {
        for faction in [Faction::Switzerland, Faction::Egypt] {
            let mut s = session(faction);
            let snap = s.call(r#"{"m":"open_research"}"#).unwrap();
            for tech in snap.research_page.expect("the page is open").choices() {
                assert!(tech.gives.is_some(), "{}", tech.name);
            }
            let city = snap.cities[0].id;
            s.call(&json!({ "m": "open_city", "city": city }).to_string())
                .unwrap();
            let snap = s
                .call(&json!({ "m": "open_production", "city": city }).to_string())
                .unwrap();
            let Some(ProductionPage { rows, cards, .. }) = snap.production_page else {
                panic!("the production picker is open");
            };
            assert_eq!(rows.len(), cards.len());
            let unit = rows
                .iter()
                .position(|r| r.blocked.is_none() && matches!(r.item, ProductionItem::Unit { .. }))
                .expect("a unit it can build");
            let price = cards[unit].art.price.as_ref().unwrap();
            if faction == Faction::Egypt {
                assert_eq!(price.unit, "food");
                assert!(price.amount >= rows[unit].cost);
            } else {
                assert_eq!((price.unit, price.amount), ("production", rows[unit].cost));
            }
            let snap = s
                .call(&json!({ "m": "build", "city": city, "item": rows[unit].item }).to_string())
                .unwrap();
            let making = snap.city_page.unwrap().making.unwrap();
            assert_eq!(making.picture, cards[unit].art.picture);
            // "12 of 60 Food" on Egypt's city page: the picker's price, in the picker's yield.
            assert_eq!((making.unit, making.cost), (price.unit, Some(price.amount)));
            let snap = s.call(r#"{"m":"open_research_goal"}"#).unwrap();
            for t in snap.economy.goal_techs.unwrap() {
                let art = &snap.economy.tech_art[&format!("{:?}", t.tech)];
                assert!(art.picture.art.is_some() && art.line.is_some());
            }
        }
    }
}
