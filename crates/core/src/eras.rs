//! Eras and the technology table (era overhaul, phase A1; prerequisite branches, #441).
//!
//! The rules in one place:
//! - Nine eras: Ancient, Classical, Medieval, Renaissance, Industrial, Machine Age, Electronic Age,
//!   Modern, Future (the Machine Age added 2026-11-14 between Industrial and the era then called
//!   Modern, which became Electronic Age when the new Modern, 1950 to 2010, was added after it). Each
//!   empire is in the first era that still has a technology it does not know (`current_era`), and
//!   enters the next era the turn it finishes the previous era's last technology (`learn` emits
//!   `Event::EraEntered`).
//! - Prerequisite branches and rolling two-era foundation (user, 2026-11-29, #441): researching
//!   an era-`E` technology requires every direct prerequisite in `TechDef::prerequisites` plus
//!   every technology from era `E - 2` and earlier (`foundation_era`); era `E - 1` may remain
//!   incomplete (so Classical can begin while Ancient is unfinished, while Medieval requires all
//!   Ancient technologies). Faction-skipped technologies start known and count as fulfilled.
//! - Reveal before use (rules 140): a technology whose unit, supply building tier or Siege tier
//!   uses a strategic resource lists the technology that reveals that resource among its
//!   prerequisites (directly or through them), so it can never be researched first
//!   (`eras_tests::no_unlock_needs_a_resource_before_its_reveal_tech`).
//! - No boosts (user, 2026-10-17): a technology's cost depends only on the table, tech diffusion
//!   and the game's rule experiments (`economy::tech_cost`), never on what the empire has done.
//!
//! Stable API for other systems (victory points, AI, UI): `ERA_COUNT`, `era_name`, `current_era`,
//! `era_of` (a player in a game), `GameState::era_of`, `prerequisites`, `foundation_era`,
//! `missing_prerequisites`, `missing_foundations`, `researchable`, `researchable_with`,
//! `research_blocker`, `queue_blocker`, and `research_path`.
//!
//! ## Updating the Future era (a living data set)
//! The Future era mirrors technology that is still unfolding, so it is meant to change. To add
//! or replace a Future technology: (1) add a variant at the end of `TechId` in `types.rs` and to
//! `TechId::ALL` and `TechId::from_name`; (2) add a row with `era: LAST_ERA` at the bottom of `TECHS`
//! below, in the same order; (3) add its card effects in `data::tech_card_effect_list` and, if
//! it unlocks an item, set that item's `requires`. The Future era may hold more than five
//! technologies; nothing assumes five. Nothing else needs to change: the gate, costs,
//! the AI and the research screen read this table.

use crate::experiments::RuleExperiments;
use crate::kind_set::KindSet;
use crate::state::{GameState, Player};
use crate::types::*;

pub const ERA_COUNT: usize = 9;
/// The era an empire starts in.
pub const FIRST_ERA: u8 = 0;
/// The last era; it is never "finished" into a further one.
pub const LAST_ERA: u8 = (ERA_COUNT - 1) as u8;
pub const ERA_NAMES: [&str; ERA_COUNT] = [
    "Ancient",
    "Classical",
    "Medieval",
    "Renaissance",
    "Industrial",
    "Machine Age",
    "Electronic Age",
    "Modern",
    "Future",
];

pub fn era_name(era: u8) -> &'static str {
    ERA_NAMES[usize::from(era).min(ERA_COUNT - 1)]
}

/// An era in a sentence: "the Industrial era", but "the Machine Age", whose name is already an Age.
fn era_words(era: u8) -> String {
    let name = era_name(era);
    if name.ends_with(" Age") {
        name.into()
    } else {
        format!("{name} era")
    }
}

/// One technology. Costs are Science (`economy::tech_cost` applies diffusion).
#[derive(Clone, Copy)]
pub struct TechDef {
    pub id: TechId,
    pub name: &'static str,
    pub era: u8,
    pub cost: i32,
    /// Direct prerequisite technologies required before researching this technology.
    pub prerequisites: &'static [TechId],
}

const fn t(
    id: TechId,
    name: &'static str,
    era: u8,
    cost: i32,
    prerequisites: &'static [TechId],
) -> TechDef {
    TechDef {
        id,
        name,
        era,
        cost,
        prerequisites,
    }
}

/// A row only the Industry tree plays (`INDUSTRY_ONLY`). New games use that tree, so the README's
/// count includes it: `tools/gates/public-claims.py` counts the `t` and `industry` rows, without
/// the technologies in `STANDARD_ONLY`.
const fn industry(
    id: TechId,
    name: &'static str,
    era: u8,
    cost: i32,
    prerequisites: &'static [TechId],
) -> TechDef {
    t(id, name, era, cost, prerequisites)
}

/// Every technology in `TechId` order (`TECHS[tech as usize]`), as Standard plays them; the Future
/// rows at the bottom are the living part (see the module note on updating them). The `industry`
/// rows give nothing in Standard, so every Standard empire starts knowing them
/// (`data::skipped_techs`). Industry (Beta) changes some rows: `INDUSTRY_TECHS`.
#[rustfmt::skip]
pub static TECHS: [TechDef; TechId::ALL.len()] = {
    use TechId::*;
    [
        // Ancient
        t(Irrigation, "Irrigation", 0, 24, &[]),
        t(BronzeWorking, "Bronze Working", 0, 26, &[]),
        industry(Mining, "Mining", 0, 28, &[BronzeWorking]),
        t(Masonry, "Masonry", 0, 30, &[]),
        t(Sailing, "Sailing", 0, 30, &[Irrigation]),
        t(Currency, "Currency", 0, 32, &[]),
        t(Writing, "Writing", 0, 38, &[]),
        // Classical
        t(Mathematics, "Mathematics", 1, 48, &[Writing, IronWorking]),
        t(Engineering, "Engineering", 1, 48, &[Masonry, Mathematics]),
        t(IronWorking, "Iron Working", 1, 56, &[BronzeWorking]),
        t(Horsemanship, "Horsemanship", 1, 58, &[BronzeWorking, IronWorking]),
        t(CodeOfLaws, "Code of Laws", 1, 62, &[Writing, Currency]),
        t(Philosophy, "Philosophy", 1, 68, &[Writing]),
        // Medieval
        t(Feudalism, "Feudalism", 2, 120, &[CodeOfLaws, Mathematics]),
        t(Machinery, "Machinery", 2, 126, &[Engineering, IronWorking]),
        t(Guilds, "Guilds", 2, 130, &[Currency, Feudalism]),
        t(Chivalry, "Chivalry", 2, 132, &[Horsemanship, Feudalism]),
        t(Education, "Education", 2, 136, &[Philosophy, Mathematics]),
        t(CropRotation, "Crop Rotation", 2, 140, &[Irrigation, Feudalism]),
        // Renaissance
        // Upgrade lines run in order (user, 2026-12-16, #1996): Pikeman -> Musketman, pike and shot before massed muskets.
        t(Gunpowder, "Gunpowder", 3, 216, &[Machinery, IronWorking, Feudalism]),
        industry(PikeAndShot, "Pike and Shot", 3, 204, &[Gunpowder]),
        // Knight -> Cuirassier: armoured horse before the cuirassier.
        t(Metallurgy, "Metallurgy", 3, 224, &[IronWorking, Machinery, Gunpowder, Chivalry]),
        t(MilitaryEngineering, "Military Engineering", 3, 230, &[Engineering, Gunpowder]),
        t(Banking, "Banking", 3, 238, &[Currency, CodeOfLaws, Gunpowder]),
        t(PrintingPress, "Printing Press", 3, 248, &[Writing, Machinery, Education]),
        industry(ScientificMethod, "Scientific Method", 3, 220, &[PrintingPress]),
        // Industrial
        t(Rifling, "Rifling", 4, 344, &[Gunpowder, Metallurgy, Industrialization]),
        t(MilitaryScience, "Military Science", 4, 352, &[Gunpowder, Chivalry, Industrialization]),
        t(Cannonry, "Ballistics", 4, 356, &[Gunpowder, Mathematics, MilitaryEngineering, Industrialization]),
        t(Industrialization, "Industrialization", 4, 368, &[Machinery, Metallurgy, Banking]),
        t(SteamPower, "Steam Power", 4, 372, &[Industrialization]),
        t(Railways, "Railways", 4, 376, &[SteamPower, MilitaryEngineering]),
        // Machine Age (6 techs; ~1.40x per-tech step from Industrial, rules 116, #1061).
        t(ReplaceableParts, "Replaceable Parts", 5, 480, &[Industrialization, Rifling, Combustion]),
        // Cavalry -> Early Tank: the tank replaced the cavalry charge.
        t(Combustion, "Combustion", 5, 490, &[Industrialization, MilitaryScience]),
        industry(Automobile, "Automobile", 5, 468, &[Combustion, MilitaryScience]),
        // Field Cannon -> Howitzer: steel barrels refined the field gun.
        t(Steel, "Steel", 5, 500, &[Metallurgy, Industrialization, Combustion, Cannonry]),
        t(AssemblyLine, "Assembly Line", 5, 510, &[ReplaceableParts]),
        t(Flight, "Flight", 5, 520, &[Combustion, Engineering]),
        t(Electricity, "Electricity", 5, 530, &[Industrialization, Education, Combustion]),
        // Electronic Age (6 techs; ~1.42x per-tech step from Machine Age, rules 116, #1061).
        t(MassMobilisation, "Mass Mobilisation", 6, 680, &[ReplaceableParts, MilitaryScience]),
        // Howitzer -> Artillery: heavy ordnance is cast in steel.
        t(Rocketry, "Heavy Ordnance", 6, 700, &[Combustion, Cannonry, Steel]),
        t(ArmouredWarfare, "Armoured Warfare", 6, 720, &[Combustion, Steel]),
        t(AirPower, "Air Power", 6, 740, &[Flight]),
        t(Electronics, "Electronics", 6, 760, &[Electricity]),
        industry(Penicillin, "Penicillin", 6, 700, &[ScientificMethod, Electricity]),
        t(Refrigeration, "Refrigeration", 6, 720, &[Electricity, Railways]),
        // Modern (5 techs; ~1.40x per-tech step from Electronic Age, rules 116, #1061).
        t(MechanisedWarfare, "Mechanised Warfare", 7, 960, &[ArmouredWarfare, MassMobilisation]),
        t(CompositeArmour, "Composite Armour", 7, 985, &[Steel, ArmouredWarfare]),
        t(GuidedMissiles, "Guided Missiles", 7, 1010, &[Rocketry, Electronics]),
        t(JetEngines, "Jet Engines", 7, 1035, &[Flight, AirPower]),
        t(GreenRevolution, "Green Revolution", 7, 1060, &[CropRotation, Combustion, Education]),
        industry(Semiconductors, "Semiconductors", 7, 860, &[Electronics]),
        // Future: the living era. Update here (see the module note). (~1.42x per-tech step from
        // Modern, rules 116, #1061).
        // Main Battle Tank -> Autonomous Armour: the crewless tank follows the composite-armoured one.
        t(AutonomousSystems, "Autonomous Systems", 8, 1350, &[MechanisedWarfare, GuidedMissiles, CompositeArmour]),
        t(Robotics, "Robotics", 8, 1390, &[Electronics, AutonomousSystems]),
        t(FusionPower, "Fusion Power", 8, 1430, &[Electricity, Electronics]),
        t(StealthTechnology, "Stealth Technology", 8, 1470, &[JetEngines, CompositeArmour, AutonomousSystems]),
        t(RecursiveAi, "Recursive AI", 8, 1510, &[Robotics, Electronics]),
    ]
};

/// The rows Industry (Beta) plays differently (#3784): `(technology, cost, prerequisites)`. The
/// Standard technologies that Industry leaves out (Military Engineering, Heavy Ordnance,
/// Composite Armour) give nothing there, so every Industry empire starts knowing them.
#[rustfmt::skip]
const INDUSTRY_CHANGES: &[(TechId, i32, &[TechId])] = {
    use TechId::*;
    &[
        (Currency, 28, &[]),
        (IronWorking, 56, &[BronzeWorking, Mining]),
        (CodeOfLaws, 50, &[Writing, Currency]),
        (Gunpowder, 200, &[Machinery, IronWorking, Feudalism]),
        (Metallurgy, 208, &[IronWorking, Machinery, Gunpowder, Chivalry]),
        (Banking, 212, &[Currency, CodeOfLaws, Gunpowder]),
        (PrintingPress, 216, &[Writing, Machinery, Education]),
        (Rifling, 344, &[PikeAndShot, Metallurgy, Industrialization]),
        (Cannonry, 356, &[PikeAndShot, Mathematics, Industrialization]),
        // Steam came first, and the combustion engine after it.
        (SteamPower, 340, &[Industrialization]),
        (Railways, 376, &[SteamPower]),
        (ReplaceableParts, 455, &[Industrialization, Rifling, Combustion]),
        (Combustion, 460, &[Industrialization, MilitaryScience, SteamPower]),
        (Steel, 474, &[Metallurgy, Industrialization, Combustion, Cannonry]),
        (AssemblyLine, 480, &[ReplaceableParts]),
        // Stands for progress with light petrol engines. The Wrights built their own.
        (Flight, 488, &[Automobile, Engineering]),
        (Electricity, 495, &[Industrialization, Education, Combustion]),
        // Howitzer (Indirect Fire) -> Artillery.
        (MassMobilisation, 680, &[ReplaceableParts, MilitaryScience, Steel]),
        (ArmouredWarfare, 660, &[Automobile, Steel]),
        (MechanisedWarfare, 940, &[ArmouredWarfare, MassMobilisation]),
        // Artillery -> Rocket Artillery.
        (GuidedMissiles, 880, &[MassMobilisation, Semiconductors]),
        (JetEngines, 900, &[Flight, AirPower, Semiconductors]),
        (GreenRevolution, 920, &[CropRotation, Combustion, Education]),
        (AutonomousSystems, 1350, &[MechanisedWarfare, GuidedMissiles, Semiconductors]),
        (StealthTechnology, 1470, &[JetEngines, AutonomousSystems]),
    ]
};

/// Every technology as Industry (Beta) plays it: `TECHS` with `INDUSTRY_CHANGES`.
static INDUSTRY_TECHS: [TechDef; TechId::ALL.len()] = {
    let mut techs = TECHS;
    let mut i = 0;
    while i < INDUSTRY_CHANGES.len() {
        let (tech, cost, prerequisites) = INDUSTRY_CHANGES[i];
        techs[tech as usize].cost = cost;
        techs[tech as usize].prerequisites = prerequisites;
        i += 1;
    }
    techs
};

/// Rules 104 split four crowded technologies: each new one took unlocks from the older one beside
/// Technologies split out of an earlier parent technology whose unlocks they inherited:
/// `(introduced_in_rules, old, new)` (rules 104 four-way card splits, plus rules 111
/// `Currency -> Sailing` Coast embarkation). Used only by tooling reads of recorded historical
/// positions (`grant_split_techs_for_version` / `grant_split_techs`).
pub const SPLIT_TECHS: [(u32, TechId, TechId); 11] = [
    (104, TechId::IronWorking, TechId::Horsemanship),
    (104, TechId::Machinery, TechId::Guilds),
    (104, TechId::Railways, TechId::SteamPower),
    (104, TechId::ReplaceableParts, TechId::AssemblyLine),
    (111, TechId::Currency, TechId::Sailing),
    // Rules 184 (#3784), Industry (Beta) only; Standard empires start knowing all five.
    (184, TechId::Gunpowder, TechId::PikeAndShot),
    (184, TechId::PrintingPress, TechId::ScientificMethod),
    (184, TechId::Combustion, TechId::Automobile),
    (184, TechId::MassMobilisation, TechId::Penicillin),
    (184, TechId::AutonomousSystems, TechId::Semiconductors),
    // Combined materials (#4768), Industry only. Since then Iron Working needs Mining, so a newer
    // position has both already.
    (u32::MAX, TechId::IronWorking, TechId::Mining),
];

/// For a position recorded before a split's introducing rules version: an empire that knew the
/// old technology also knows the new one, so it keeps every unlock and bonus it had without
/// contaminating newer positions that chose not to research an earlier split. Never used on a
/// live game. When `save_version` is `None` (bare unversioned audit states), all splits apply.
///
/// Every empire then also knows the technologies its game's tree leaves out (`in_tree`). One its
/// faction merely skips (`data::skipped_techs`) stays as the position recorded it.
pub fn grant_split_techs_for_version(state: &mut GameState, save_version: Option<u64>) {
    let rules = state.setup.rule_experiments;
    for player in &mut state.players {
        let mut granted = false;
        for tech in TechId::ALL.into_iter().filter(|t| !in_tree(rules, *t)) {
            granted |= player.techs.insert(tech);
        }
        for (introduced_in, old, new) in SPLIT_TECHS {
            if save_version.is_none_or(|n| n < u64::from(introduced_in))
                && player.techs.contains(&old)
                && player.techs.insert(new)
            {
                granted = true;
            }
        }
        if granted {
            let known = player.techs.clone();
            player.research_queue.retain(|tech| !known.contains(tech));
        }
    }
}

/// For a position recorded before rules 104 (or with no version tag): applies every historical
/// technology split. Never used on a live game.
pub fn grant_split_techs(state: &mut GameState) {
    grant_split_techs_for_version(state, None);
}

/// The technology as this game's rules play it (name and era never differ).
pub fn tech_def(rules: RuleExperiments, tech: TechId) -> &'static TechDef {
    let table = if rules.industry {
        &INDUSTRY_TECHS
    } else {
        &TECHS
    };
    let def = &table[tech as usize];
    debug_assert_eq!(def.id, tech, "TECHS must follow TechId order");
    def
}

/// Technologies only Industry (Beta) plays, and technologies only Standard plays (#3784). They give
/// nothing in the other mode, so every empire there starts knowing them (`data::skipped_techs`).
const INDUSTRY_ONLY: [TechId; 6] = [
    TechId::Mining,
    TechId::PikeAndShot,
    TechId::ScientificMethod,
    TechId::Automobile,
    TechId::Penicillin,
    TechId::Semiconductors,
];
const STANDARD_ONLY: [TechId; 3] = [
    TechId::MilitaryEngineering,
    TechId::Rocketry,
    TechId::CompositeArmour,
];

/// Whether this game's technology tree has `tech` at all.
pub fn in_tree(rules: RuleExperiments, tech: TechId) -> bool {
    if rules.industry {
        !STANDARD_ONLY.contains(&tech)
    } else {
        !INDUSTRY_ONLY.contains(&tech)
    }
}

/// Standard's technologies in `TechId` order: the fixed order the learning tools index
/// (`legatum_rl`), so a technology only Industry (Beta) plays never moves them.
pub fn standard_techs() -> impl Iterator<Item = TechId> {
    TechId::ALL
        .into_iter()
        .filter(|tech| !INDUSTRY_ONLY.contains(tech))
}

/// How many technologies of this game's tree are known: what scores, graphs and reports count, so
/// the ones the tree leaves out (known from the start) never show up in a number.
pub fn known_count(rules: RuleExperiments, known: &KindSet<TechId>) -> usize {
    known.iter().filter(|tech| in_tree(rules, **tech)).count()
}

/// The era (0-based) a technology belongs to.
pub fn era_of_tech(tech: TechId) -> u8 {
    TECHS[tech as usize].era
}

/// The technologies of one era, in table order.
pub fn era_techs(era: u8) -> impl Iterator<Item = TechId> {
    TECHS.iter().filter(move |d| d.era == era).map(|d| d.id)
}

/// The era an empire knowing exactly `techs` is in: the first with a technology still unknown;
/// the last era once everything is known.
#[inline]
pub fn current_era(techs: &KindSet<TechId>) -> u8 {
    // TechId order matches TECHS, and the eras are contiguous in that order. The first gap
    // in the known prefix is therefore the first era with an unknown technology.
    let next = techs.trailing_ones();
    TECHS.get(next).map_or(LAST_ERA, |def| def.era)
}

/// Whether the empire has researched every technology of every era.
pub fn all_researched(techs: &KindSet<TechId>) -> bool {
    TechId::ALL.iter().all(|t| techs.contains(t))
}

/// A player's current era in a game. Barbarians are in the first era.
pub fn era_of(state: &GameState, player: PlayerId) -> u8 {
    if player.is_barbarian() {
        return FIRST_ERA;
    }
    current_era(&state.player(player).techs)
}

/// The World Age `player` is in, 1-based (1 Ancient .. 9 Future): `era_of` + 1. It rises the turn
/// the previous era's last technology lands (`Event::EraEntered`). Only ever rises.
pub fn age_of(state: &GameState, player: PlayerId) -> u8 {
    era_of(state, player) + 1
}

/// End of turn: open the World Ages the most advanced living empire has reached, for everyone
/// (`GameState::world_age`).
pub fn open_ages(state: &mut GameState, events: &mut Vec<crate::events::Event>) {
    let newest = state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| age_of(state, p.id))
        .max()
        .unwrap_or(1);
    for era in state.world_age + 1..=newest {
        if let Some(first) = state.era_firsts.get(&(era - 1)) {
            events.push(crate::events::Event::AgeBegan { era, first: *first });
        }
    }
    state.world_age = state.world_age.max(newest);
}

impl GameState {
    /// This player's current era, 0 (Ancient) to `ERA_COUNT - 1` (Future).
    pub fn era_of(&self, player: PlayerId) -> u8 {
        era_of(self, player)
    }
}

/// Settle "first into an era" between empires that entered it on the same turn. `learn` runs one
/// empire at a time, so the lower id would always be first; after the turn's research this picks
/// the first among every empire that entered an era this turn, when that era had no first
/// before the turn, by a seeded draw (`purpose::ERA_FIRST`), and rewrites `era_firsts` and the
/// `first` flags of this turn's `EraEntered` events to match.
pub fn draw_same_turn_firsts(state: &mut GameState, events: &mut [crate::events::Event]) {
    use crate::events::Event;
    // 1-based eras first claimed this turn.
    let claimed: Vec<u8> = events
        .iter()
        .filter_map(|e| match e {
            Event::EraEntered {
                era, first: true, ..
            } => Some(*era),
            _ => None,
        })
        .collect();
    for era in claimed {
        let mut entrants: Vec<PlayerId> = events
            .iter()
            .filter_map(|e| match e {
                Event::EraEntered { player, era: e, .. } if *e == era => Some(*player),
                _ => None,
            })
            .collect();
        entrants.sort();
        entrants.dedup();
        if entrants.len() < 2 {
            continue;
        }
        let first = crate::rng::seeded_order(
            state.dice_seed(),
            &[
                u64::from(state.turn),
                crate::rng::purpose::ERA_FIRST,
                u64::from(era),
            ],
            &entrants,
        )[0];
        state.era_firsts.insert(era - 1, first);
        for e in events.iter_mut() {
            if let Event::EraEntered {
                player,
                era: e_era,
                first: f,
            } = e
                && *e_era == era
            {
                *f = *player == first;
            }
        }
    }
}

/// Direct prerequisite technologies for `tech` under this game's rules.
pub fn prerequisites(rules: RuleExperiments, tech: TechId) -> &'static [TechId] {
    tech_def(rules, tech).prerequisites
}

/// Zero-based era `E - 2` whose technologies (along with all earlier eras) must be complete
/// before researching `tech`. `None` for Ancient (0) and Classical (1).
pub fn foundation_era(tech: TechId) -> Option<u8> {
    era_of_tech(tech).checked_sub(2)
}

/// Direct prerequisites of `tech` that are not yet in `known`, in declaration order.
pub fn missing_prerequisites(
    rules: RuleExperiments,
    known: &KindSet<TechId>,
    tech: TechId,
) -> Vec<TechId> {
    prerequisites(rules, tech)
        .iter()
        .copied()
        .filter(|p| !known.contains(p))
        .collect()
}

/// Unknown technologies at or below `foundation_era(tech)` (rolling two-era foundation), in
/// `TECHS` table order. Faction-skipped technologies start in `known` and are therefore excluded.
pub fn missing_foundations(known: &KindSet<TechId>, tech: TechId) -> Vec<TechId> {
    let Some(max_era) = foundation_era(tech) else {
        return Vec::new();
    };
    TECHS
        .iter()
        .take_while(|d| d.era <= max_era)
        .filter(|d| !known.contains(&d.id))
        .map(|d| d.id)
        .collect()
}

/// Whether the rolling two-era foundation (`E - 2` and earlier) is satisfied for `tech`.
pub fn foundation_met(known: &KindSet<TechId>, tech: TechId) -> bool {
    let Some(max_era) = foundation_era(tech) else {
        return true;
    };
    TECHS
        .iter()
        .take_while(|d| d.era <= max_era)
        .all(|d| known.contains(&d.id))
}

/// Why an unknown `tech` cannot be researched given `known`, or `None` when it is legal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResearchBlocker {
    /// One or more direct prerequisites are not yet researched (or queued ahead of it).
    MissingPrerequisites(Vec<TechId>),
    /// All technologies of `foundation_era` and earlier must be complete first; `missing_era` is
    /// the earliest era at or below `foundation_era` that still has an unknown technology.
    MissingFoundation { foundation_era: u8, missing_era: u8 },
}

/// Reason an unknown `tech` cannot be researched given `known`, or `None` when all direct
/// prerequisites and the rolling two-era foundation are met.
pub fn research_blocker(
    rules: RuleExperiments,
    known: &KindSet<TechId>,
    tech: TechId,
) -> Option<ResearchBlocker> {
    let missing_prereqs = missing_prerequisites(rules, known, tech);
    if !missing_prereqs.is_empty() {
        return Some(ResearchBlocker::MissingPrerequisites(missing_prereqs));
    }
    if let Some(foundation_era) = foundation_era(tech)
        && let Some(first_missing) = TECHS
            .iter()
            .take_while(|d| d.era <= foundation_era)
            .find(|d| !known.contains(&d.id))
    {
        return Some(ResearchBlocker::MissingFoundation {
            foundation_era,
            missing_era: first_missing.era,
        });
    }
    None
}

/// Whether an empire knowing `known` may research `tech` now: unknown, all direct prerequisites
/// known, and the rolling two-era foundation (`E - 2` and earlier) complete.
pub fn researchable_with(rules: RuleExperiments, known: &KindSet<TechId>, tech: TechId) -> bool {
    !known.contains(&tech)
        && prerequisites(rules, tech).iter().all(|p| known.contains(p))
        && foundation_met(known, tech)
}

/// Whether the empire may research `tech` now under the common prerequisite + rolling-foundation
/// rule.
pub fn researchable(rules: RuleExperiments, p: &Player, tech: TechId) -> bool {
    researchable_with(rules, &p.techs, tech)
}

/// Reason `queue[index]` is illegal at its place in `queue` (given `known` plus provisionally
/// learning `queue[..index]`), or `None` when it is legal.
pub fn queue_blocker(
    rules: RuleExperiments,
    known: &KindSet<TechId>,
    queue: &[TechId],
    index: usize,
) -> Option<ResearchBlocker> {
    let tech = queue[index];
    let mut ahead = known.clone();
    ahead.extend(queue[..index].iter().copied());
    research_blocker(rules, &ahead, tech)
}

/// Deterministic topological path of unknown technologies required to research `target`
/// (including `target` itself at the end): visits missing older-era foundations in table order,
/// then direct prerequisites in declaration order, never repeating a technology. Empty when
/// `target` is already known.
pub fn research_path(
    rules: RuleExperiments,
    known: &KindSet<TechId>,
    target: TechId,
) -> Vec<TechId> {
    let mut have = known.clone();
    let mut path = Vec::new();
    let mut done_era: i32 = -1;
    fn visit(
        rules: RuleExperiments,
        tech: TechId,
        have: &mut KindSet<TechId>,
        done_era: &mut i32,
        path: &mut Vec<TechId>,
    ) {
        if have.contains(&tech) {
            return;
        }
        if let Some(max_era) = foundation_era(tech)
            && i32::from(max_era) > *done_era
        {
            for def in TECHS.iter().take_while(|d| d.era <= max_era) {
                visit(rules, def.id, have, done_era, path);
            }
            *done_era = (*done_era).max(i32::from(max_era));
        }
        for &prereq in prerequisites(rules, tech) {
            visit(rules, prereq, have, done_era, path);
        }
        have.insert(tech);
        path.push(tech);
    }
    visit(rules, target, &mut have, &mut done_era, &mut path);
    path
}

/// Human-readable error explaining why `tech` cannot be researched (or queued at its position).
pub fn blocker_message(tech: TechId, blocker: &ResearchBlocker, queued: bool) -> String {
    blocker_message_in(
        crate::experiments::RuleExperiments::default(),
        tech,
        blocker,
        queued,
    )
}

/// Rule-aware research blocker message (displays Machine Age `Steel` as `"Indirect Fire"` in
/// Industry mode).
pub fn blocker_message_in(
    rules: crate::experiments::RuleExperiments,
    tech: TechId,
    blocker: &ResearchBlocker,
    queued: bool,
) -> String {
    let name = crate::data::tech_name_in(rules, tech);
    match blocker {
        ResearchBlocker::MissingPrerequisites(missing) => {
            let names: Vec<&str> = missing
                .iter()
                .map(|t| crate::data::tech_name_in(rules, *t))
                .collect();
            if queued {
                format!("{name} requires {} queued before it", names.join(", "))
            } else {
                format!("{name} requires {}", names.join(", "))
            }
        }
        ResearchBlocker::MissingFoundation { missing_era, .. } => {
            let tech_era = era_words(era_of_tech(tech));
            let need_era = era_words(*missing_era);
            if queued {
                format!("{name} is in the {tech_era}: queue the rest of the {need_era} before it")
            } else {
                format!("{name} is in the {tech_era}: finish the {need_era} first")
            }
        }
    }
}

/// Gives `player` a technology: records it, emits `TechResearched`, and emits `EraEntered` for
/// each era the empire enters because of it. The one way a technology is learned.
pub fn learn(
    state: &mut GameState,
    player: PlayerId,
    tech: TechId,
    events: &mut Vec<crate::events::Event>,
) {
    use crate::events::Event;
    let before = current_era(&state.player(player).techs);
    let first_time = state.player_mut(player).techs.insert(tech);
    events.push(Event::TechResearched { player, tech });
    if first_time && tech == TechId::CodeOfLaws {
        let cities: Vec<_> = state
            .cities
            .values()
            .filter(|city| city.owner == player)
            .map(|city| city.id)
            .collect();
        for city in cities {
            crate::rules::cities::claim_code_of_laws_tile(state, city, events);
        }
    }
    if first_time && tech == TechId::RecursiveAi {
        crate::visibility::reveal_all_to_team(state, player);
    }
    if first_time {
        crate::resources::replenish_on_tech(state, player, tech, events);
    }
    let after = current_era(&state.player(player).techs);
    for era in before + 1..=after {
        let first = !state.era_firsts.contains_key(&era);
        state.era_firsts.entry(era).or_insert(player);
        events.push(Event::EraEntered {
            player,
            era: era + 1,
            first,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn naive_research_path(
        rules: RuleExperiments,
        known: &KindSet<TechId>,
        target: TechId,
    ) -> Vec<TechId> {
        let mut have = known.clone();
        let mut path = Vec::new();
        fn visit(
            rules: RuleExperiments,
            tech: TechId,
            have: &mut KindSet<TechId>,
            path: &mut Vec<TechId>,
        ) {
            if have.contains(&tech) {
                return;
            }
            if let Some(max_era) = foundation_era(tech) {
                for def in TECHS.iter().take_while(|d| d.era <= max_era) {
                    visit(rules, def.id, have, path);
                }
            }
            for &prereq in prerequisites(rules, tech) {
                visit(rules, prereq, have, path);
            }
            have.insert(tech);
            path.push(tech);
        }
        visit(rules, target, &mut have, &mut path);
        path
    }

    #[test]
    fn research_path_matches_naive_foundation_walk_for_every_tech() {
        let empty = KindSet::new();
        let mut partial = KindSet::new();
        for (i, def) in TECHS.iter().enumerate() {
            if i % 3 == 0 {
                partial.insert(def.id);
            }
        }
        let standard = RuleExperiments::default();
        let industry = RuleExperiments {
            industry: true,
            ..standard
        };
        for (rules, known) in [standard, industry]
            .into_iter()
            .flat_map(|rules| [(rules, &empty), (rules, &partial)])
        {
            for def in TECHS.iter() {
                assert_eq!(
                    research_path(rules, known, def.id),
                    naive_research_path(rules, known, def.id),
                    "mismatch for {:?}",
                    def.id
                );
            }
        }
    }
}
