use super::*;
use crate::orders::Order;
use crate::rules::cities::tests::{P0, P1, at, found, test_game};
use crate::{resolve_turn, scoring, validate_orders};
use std::collections::{BTreeMap, BTreeSet};

/// The payment a mission asks for in a Peace.
mod demand;
/// The rival cities a mission names.
mod named;
/// Limited wars: what an army holds before a Peace gives it the city.
mod occupied;
/// What the design review of 2026-12-27 found could go wrong in play.
mod play;
/// Which rival cities an army can get to.
mod reach;
/// Prizes and the supply they use.
/// What an independent review reproduced on 2026-12-28.
mod review;
/// What a second one did, the same day.
mod second_review;

#[test]
fn hunting_ring_rewards_two_ordinary_cataphracts_before_chivalry() {
    let mission = Slot {
        chapter: 1,
        route: 1,
    }
    .mission(Faction::Mongols);
    let Prize::Units { unit, count: 2 } = mission.prize else {
        panic!("expected two riders")
    };
    assert_eq!(unit, UnitKind::Cataphract);
    let rider = data::unit_stats_for(Faction::Mongols, unit);
    assert_eq!(rider.ranged, 0);
    assert_eq!(rider.upgrades_to, Some(data::KESHIG_KIND));
}

fn deeds(f: Faction) -> impl Iterator<Item = (Slot, &'static Mission)> {
    Slot::all().map(move |s| (s, s.mission(f)))
}

/// Whether any empire can begin and finish it, whatever its map and its rivals.
fn always_open(m: &Mission) -> bool {
    m.site
        .iter()
        .all(|s| matches!(s, Site::Provincial | Site::Capital))
        && m.deeds.iter().all(|d| {
            matches!(
                d,
                Deed::Grow(_)
                    | Deed::Build(_)
                    | Deed::Fortify(_)
                    | Deed::Road
                    | Deed::Garrison { .. }
                    | Deed::Treasury(_)
                    | Deed::Work(..)
                    | Deed::Link(1..=3)
                    | Deed::Improve(ImprovementKind::Farm, _)
                    | Deed::Voyage(_)
                    | Deed::Tour(1..=3)
                    | Deed::Wonder(_)
            )
        })
}

/// Each tree has 16 VP and a win needs 10: with this many that need a War, an empire that never
/// fights stops at nine. Byzantium is the explicit exception (4 fighting missions, because its
/// three `Take` missions can be satisfied by Buy a city; `docs/design/decisions/2027-01/02-byzantium-buys-count-for-take.md`),
/// while #4191's battle requirement still blocks any peaceful victory.
const FIGHTS: usize = 7;
const BYZANTIUM_FIGHTS: usize = 4;

#[test]
fn no_empire_wins_without_a_fight() {
    let (s, ..) = game();
    let target = scoring::team_target(&s, s.team_of(P0));
    for f in Faction::ALL {
        let peace: u32 = deeds(f)
            .filter(|(_, m)| !m.deeds.iter().any(|d| d.fights_for(f)))
            .map(|(slot, _)| slot.vp())
            .sum();
        if f == Faction::Byzantium {
            assert_eq!(
                peace,
                16 - BYZANTIUM_FIGHTS as u32,
                "Byzantium: expected {BYZANTIUM_FIGHTS} combat-only missions (3 Take missions are buyable)"
            );
        } else {
            assert!(peace < target, "{f:?}: {peace} VP in peace");
        }
    }
}

/// What a deed asks for, without its numbers.
fn kind_of(d: &Deed) -> String {
    match *d {
        Deed::Take { aim, cities, terms } => {
            let terms = format!("{terms:?}");
            let terms = terms.split('(').next().unwrap().to_string();
            format!("Take {aim:?} {terms} {}", cities > 1)
        }
        Deed::Rout { by, place, .. } => format!("Rout {by:?} {place:?}"),
        Deed::Improve(kind, _) => format!("Improve {kind:?}"),
        Deed::Muster { class, .. } => format!("Muster {class:?}"),
        Deed::Build(b) => format!("Build {b:?}"),
        Deed::Work(project, _) => format!("Work {project:?}"),
        Deed::Wonder(which) => format!("Wonder {which:?}"),
        _ => {
            let words = format!("{d:?}");
            words.split([' ', '(']).next().unwrap().to_string()
        }
    }
}

/// A people can be named from its deeds alone.
#[test]
fn no_two_peoples_share_a_set_of_deeds() {
    let mut seen: BTreeMap<Vec<String>, (Faction, &str)> = BTreeMap::new();
    let mut bad = Vec::new();
    for f in Faction::ALL {
        for (_, m) in deeds(f) {
            let mut kinds: Vec<String> = m.deeds.iter().map(kind_of).collect();
            kinds.sort();
            if let Some((other, twin)) = seen.insert(kinds, (f, m.name)) {
                bad.push(format!("{f:?} {} and {other:?} {twin}", m.name));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Flat land, no coast, no river: ten missions still have to be possible.
#[test]
fn ten_missions_need_no_special_land() {
    for f in Faction::ALL {
        let open = deeds(f).filter(|(_, m)| {
            !m.site
                .iter()
                .any(|s| matches!(s, Site::Highland | Site::Coastal | Site::River))
                && !m
                    .deeds
                    .iter()
                    .any(|d| matches!(d, Deed::Improve(ImprovementKind::Mine, _)))
        });
        let n = open.count();
        assert!(n >= 10, "{f:?}: {n}");
    }
}

/// Everything wrong with one tree, so a writer sees it all at once.
fn problems(f: Faction) -> Vec<String> {
    let t = trees::tree(f);
    let bad = std::cell::RefCell::new(Vec::new());
    let note = |name: &str, what: String| bad.borrow_mut().push(format!("{f:?} {name}: {what}"));
    if t.title.chars().count() > 40 || t.ambition.chars().count() > 130 {
        note("", "title over 40 or ambition over 130 characters".into());
    }
    let (mut work, mut garrison, mut great, mut peace, mut wonder, mut fights) = (0, 0, 0, 0, 0, 0);
    let mut concessions = 0;
    let mut keeps: Vec<u8> = Vec::new();
    let mut fights_in = [0; CHAPTERS as usize];
    let mut sets: BTreeMap<String, &str> = BTreeMap::new();
    let mut names = BTreeSet::new();
    for (slot, m) in deeds(f) {
        let say = |what: String| note(m.name, what);
        let ch = slot.chapter;
        if m.name.chars().count() > 24 || !names.insert(m.name) {
            say("name over 24 characters, or used twice".into());
        }
        if m.why.chars().count() > 90 || m.why.contains("VP") {
            say("why is over 90 characters or mentions VP".into());
        }
        if m.history.split_whitespace().count() > 45 {
            say(format!("{} words", m.history.split_whitespace().count()));
        }
        if [m.name, m.why, m.history]
            .iter()
            .any(|w| w.contains(['—', '–', '\'']) || w.contains("DRAFT"))
        {
            say("a dash, a straight apostrophe or a draft".into());
        }
        if m.deeds.is_empty() || m.deeds.len() > 3 || m.site.is_empty() {
            say("needs one to three deeds and a site".into());
        }
        // Something must happen after it begins. Rome founds its Colonia only while this mission is
        // under way; other great deeds may be done already.
        let colonia = goals::default_rule(f) == goals::GoalRule::Colonia;
        if m.deeds.iter().all(|d| {
            !(colonia && *d == Deed::GreatDeed)
                && matches!(
                    d,
                    Deed::Fortify(_)
                        | Deed::Road
                        | Deed::Link(_)
                        | Deed::Veterans { .. }
                        | Deed::Friends(_)
                        | Deed::GreatDeed
                        | Deed::Build(_)
                        | Deed::Improve(..)
                )
        }) {
            say("could be finished the turn it begins".into());
        }
        let waits = |d: &Deed| matches!(d, Deed::Work(..) | Deed::Peace(_) | Deed::Garrison { .. });
        if m.deeds.iter().all(waits) {
            say("nothing but waiting".into());
        }
        let works = m.deeds.iter().filter(|d| matches!(d, Deed::Work(..)));
        if works.count() > 1 {
            say("two projects".into());
        }
        let mut kinds: Vec<String> = m.deeds.iter().map(|d| format!("{d:?}")).collect();
        kinds.sort();
        if let Some(twin) = sets.insert(kinds.join(","), m.name) {
            say(format!("same deeds as {twin}"));
        }
        let capital = m.site.contains(&Site::Capital);
        if capital
            && (m.site.len() > 1
                || m.deeds
                    .iter()
                    .any(|d| matches!(d, Deed::Road | Deed::Build(_) | Deed::Improve(..))))
        {
            say("the capital with another site, a road to itself or what it already has".into());
        }
        // Towns grow, so a late mission that wants a tiny one has nowhere to begin.
        let smallest = [3, 4, 6, 7, 8, 9, 10, 10][usize::from(ch - 1)];
        let far = if ch < 4 { 6 } else { 7 };
        for site in m.site {
            match *site {
                Site::Small(n) if n < smallest => {
                    say(format!("no town is under {smallest} by then"));
                }
                Site::Distant(n) if n > far => {
                    say("farther than a small empire can reach".into());
                }
                Site::Distant(_) if m.site.contains(&Site::Provincial) => {
                    say("Distant already means it is not the capital".into());
                }
                _ => {}
            }
        }
        let fight = m.deeds.iter().any(|d| d.fights_for(f));
        let combat_or_take = m.deeds.iter().any(|d| d.fights());
        fights += usize::from(fight);
        fights_in[usize::from(ch - 1)] += usize::from(fight);
        keeps.extend(m.deeds.iter().filter_map(|d| match d {
            Deed::Take {
                terms: Terms::Keep, ..
            } => Some(ch),
            _ => None,
        }));
        if m.deeds
            .iter()
            .filter(|d| matches!(d, Deed::Take { .. }))
            .count()
            > 1
        {
            say("one mission names one set of cities".into());
        }
        if m.deeds
            .iter()
            .any(|d| matches!(d, Deed::Take { cities, .. } if *cities != 1))
        {
            // `targetRule` and the Guide (`app/src`) tell the player to take any one of them.
            say("the cards say one named city is enough".into());
        }
        if let Some((_, want)) = super::demand::want(m) {
            concessions += 1;
            if m.deeds.iter().any(|d| matches!(d, Deed::Take { .. })) {
                say("one War for two sets of cities".into());
            }
            if want != Want::Resource && f == Faction::Inca {
                say("the Inca have no Gold".into());
            }
        }
        // Byzantium's three buyable `Take` missions keep their unit prizes
        // (`docs/design/decisions/2027-01/02-byzantium-buys-count-for-take.md`).
        if matches!(m.prize, Prize::Units { .. }) && !combat_or_take {
            say("units for a mission without a fight".into());
        }
        let opens = |b: BuildingKind| {
            data::building_stats_for(f, b)
                .requires
                .map_or(1, data::era_index)
        };
        for d in m.deeds {
            match *d {
                Deed::Work(p, turns) => {
                    work += 1;
                    if turns > 8 || (p == IndustryProject::Gold && f == Faction::Inca) {
                        say(format!("a {p:?} project for {turns} turns"));
                    }
                }
                Deed::Garrison { units, turns } => {
                    garrison += 1;
                    if turns > 10 || units > 4 {
                        say(format!("garrison of {units} for {turns}"));
                    }
                }
                Deed::Peace(turns) => {
                    peace += 1;
                    if turns > 14 {
                        say(format!("{turns} turns of Peace"));
                    }
                }
                Deed::Friends(n) if n > 2 => {
                    say("few games leave that many friends to make".into())
                }
                Deed::Found(n) if ch > 2 || n > 2 => say("the map is full by then".into()),
                Deed::Ring(_) if !m.deeds.iter().any(|d| matches!(d, Deed::Take { .. })) => {
                    say("a ring around no city".into())
                }
                Deed::Buy(_) if f != Faction::Byzantium => say("only Byzantium buys cities".into()),
                Deed::Rout {
                    by: Some(UnitClass::Mounted),
                    ..
                } if f == Faction::Aztecs => say("the Aztecs have no riders".into()),
                Deed::Build(b) => {
                    let item = ProductionItem::Building { building: b };
                    if let Some(why) = data::faction_unavailable_reason(item, f) {
                        say(format!("{b:?}: {why}"));
                    }
                    if matches!(b, BuildingKind::Walls | BuildingKind::UpgradeWalls)
                        || data::is_great_work(b)
                    {
                        say("use Fortify for Walls and Wonder for a wonder".into());
                    }
                    if opens(b) > slot.age() {
                        say(format!(
                            "{b:?} opens in Age {}, after Age {}",
                            opens(b),
                            slot.age()
                        ));
                    }
                }
                Deed::Wonder(which) => {
                    wonder += 1;
                    if ch == 1 || which.is_some_and(|b| opens(b) > slot.age()) {
                        say("a wonder nobody can build by then".into());
                    }
                    if m.site.contains(&Site::Conquered) {
                        say("a wonder on a site few empires have".into());
                    }
                }
                Deed::Fortify(n) => {
                    if f == Faction::Mongols {
                        say("the Mongols have no Walls".into());
                    }
                    if n > data::MAX_WALL_UPGRADES || n > ch - 1 {
                        say(format!("{n} Walls upgrades"));
                    }
                }
                Deed::Road | Deed::Link(_) if ch == 1 => say("a road in the first chapter".into()),
                Deed::Muster { class, .. }
                    if class == UnitClass::Air
                        || (f == Faction::Aztecs && class == UnitClass::Mounted) =>
                {
                    say(format!("cannot muster {class:?}"));
                }
                Deed::Treasury(_) | Deed::Gift(_) | Deed::Subsidy(_) | Deed::Tribute(_)
                    if f == Faction::Inca =>
                {
                    say("the Inca have no Gold".into())
                }
                Deed::GreatDeed => {
                    great += 1;
                    if matches!(f, Faction::Russia | Faction::Aztecs) {
                        say("this great deed destroys what the player built".into());
                    }
                }
                _ => {}
            }
        }
        // A prize the people can use, and never what its own mission asks for.
        let (item, tech) = match m.prize {
            Prize::Gold { amount } => {
                if amount <= 0 || f == Faction::Inca {
                    say("a prize of Gold".into());
                }
                if m.deeds
                    .iter()
                    .any(|d| matches!(d, Deed::Gift(_) | Deed::Treasury(_)))
                {
                    say("a prize of Gold for giving or saving Gold".into());
                }
                continue;
            }
            Prize::Food { amount } => {
                if amount <= 0 || f != Faction::Inca {
                    say("a prize of Food is what the Inca get for Gold".into());
                }
                continue;
            }
            Prize::Units { unit, count } => {
                if count == 0 || !data::unit_stats(unit).military || data::is_aircraft(unit) {
                    say("a prize of units that cannot stand there".into());
                }
                (
                    ProductionItem::Unit { unit },
                    data::unit_stats_for(f, unit).requires,
                )
            }
            Prize::Building { building } => {
                if m.deeds.contains(&Deed::Build(building)) {
                    say("a building the mission asks for".into());
                }
                (
                    ProductionItem::Building { building },
                    data::building_stats_for(f, building).requires,
                )
            }
        };
        if let Some(why) = data::faction_unavailable_reason(item, f) {
            say(format!("prize: {why}"));
        }
        let from = tech.map_or(1, data::era_index);
        if from > slot.age() + 1 {
            say("a prize from a later Age".into());
        }
        if matches!(m.prize, Prize::Building { .. }) && from + 2 < slot.age() {
            say("a building every city has by then".into());
        }
    }
    // One mission of nearly every pair can be done by an empire that is losing its Wars.
    if fights_in.iter().filter(|n| **n > 1).count() > 1 {
        note(
            "",
            format!("needs two fights in too many Ages: {fights_in:?}"),
        );
    }
    let min_fights = if f == Faction::Byzantium {
        BYZANTIUM_FIGHTS
    } else {
        FIGHTS
    };
    if work > 4 || garrison > 4 || great > 1 || peace > 2 || wonder != 1 || fights < min_fights {
        note(
            "",
            format!(
                "{work} projects, {garrison} garrisons, {great} great deeds, {peace} of Peace, {wonder} wonders, {fights} that need a fight"
            ),
        );
    }
    // One Peace never pays for two missions, and Gold paid in it counts as tribute too.
    let tribute = deeds(f).any(|(_, m)| m.deeds.iter().any(|d| matches!(d, Deed::Tribute(_))));
    if concessions > 1 || (concessions > 0 && tribute) {
        note("", format!("{concessions} concessions, tribute: {tribute}"));
    }
    keeps.sort_unstable();
    if keeps.len() > 2 || keeps.windows(2).any(|w| w[1] - w[0] < 2) {
        note("", format!("cities to keep in chapters {keeps:?}"));
    }
    for chapter in 1..=CHAPTERS {
        let pair = || deeds(f).filter(move |(s, _)| s.chapter == chapter);
        // One hoard, gift or treaty must not pay for two missions that open together.
        let mut shared: BTreeSet<&str> = BTreeSet::new();
        for d in pair().flat_map(|(_, m)| m.deeds) {
            let kind = match d {
                Deed::Treasury(_) => "Treasury",
                Deed::Gift(_) => "Gift",
                Deed::Friends(_) => "Friends",
                Deed::Abroad { .. } => "Abroad",
                Deed::Peace(_) => "Peace",
                Deed::Subsidy(_) => "Subsidy",
                Deed::Tribute(_) => "Tribute",
                Deed::Raid(_) => "Raid",
                Deed::Found(_) => "Found",
                _ => continue,
            };
            if !shared.insert(kind) {
                note("", format!("{kind} twice in chapter {chapter}"));
            }
        }
        // Only the last pair stays shut until a mission before it is done, so one of that pair
        // must be open to every empire: any land, any size, no partner and no War.
        if chapter == CHAPTERS - 1 && !pair().any(|(_, m)| always_open(m)) {
            note("", "chapter 7 could be shut to an unlucky empire".into());
        }
    }
    bad.into_inner()
}

macro_rules! tree_tests {
    ($($name:ident $people:ident)*) => {$(
        #[test]
        fn $name() {
            let bad = problems(Faction::$people);
            assert!(bad.is_empty(), "{}\n{} problems", bad.join("\n"), bad.len());
        }
    )*};
}
tree_tests! {
    tree_athens Athens
    tree_aztecs Aztecs
    tree_byzantium Byzantium
    tree_celts Celts
    tree_egypt Egypt
    tree_germany Germany
    tree_inca Inca
    tree_india India
    tree_mongols Mongols
    tree_rome Rome
    tree_russia Russia
    tree_sparta Sparta
    tree_switzerland Switzerland
}

#[test]
fn every_rule_has_words() {
    for f in Faction::ALL {
        for m in text::tree(f).missions {
            let slot = Slot::new(m.chapter, m.route).unwrap();
            assert_eq!(m.deeds.len(), slot.mission(f).deeds.len());
            assert!(m.deeds.iter().all(|d| !d.is_empty()), "{f:?} {}", m.name);
        }
    }
}

/// The plural of every unit a mission gives. The app's `data.test.ts` checks `pluralUnit` on the
/// same list, so a new prize unit needs a line in both.
const PRIZE_PLURALS: &[(&str, &str)] = &[
    ("Archer", "Archers"),
    ("Arquebusier", "Arquebusiers"),
    ("Artillery", "Artillery"),
    ("Autonomous Armour", "Autonomous Armour"),
    ("Cataphract", "Cataphracts"),
    ("Cavalry", "Cavalry"),
    ("Chariot Archer", "Chariot Archers"),
    ("Combat Drone", "Combat Drones"),
    ("Conscript", "Conscripts"),
    ("Crossbowman", "Crossbowmen"),
    ("Cuirassier", "Cuirassiers"),
    ("Eagle Warrior", "Eagle Warriors"),
    ("Early Tank", "Early Tanks"),
    ("Field Cannon", "Field Cannons"),
    ("Gaesatae", "Gaesatae"),
    ("Howitzer", "Howitzers"),
    ("Hunter-Killer", "Hunter-Killers"),
    ("Infantry", "Infantry"),
    ("Keshig", "Keshigs"),
    ("Knight", "Knights"),
    ("Legionary", "Legionaries"),
    ("Main Battle Tank", "Main Battle Tanks"),
    ("Mechanised Infantry", "Mechanised Infantry"),
    ("Panzer", "Panzers"),
    ("Phalangite", "Phalangites"),
    ("Pikeman", "Pikemen"),
    ("Reisläufer", "Reisläufer"),
    ("Rifleman", "Riflemen"),
    ("Rocket Artillery", "Rocket Artillery"),
    ("Spartan Hoplite", "Spartan Hoplites"),
    ("Spearman", "Spearmen"),
    ("Tagmatic Soldier", "Tagmatic Soldiers"),
    ("Tank", "Tanks"),
    ("Trench Infantry", "Trench Infantry"),
    ("War Elephant", "War Elephants"),
    ("Warak'aq", "Warak'aqs"),
];

#[test]
fn every_unit_prize_has_a_correct_plural() {
    for f in Faction::ALL {
        for (_, m) in deeds(f) {
            let Prize::Units { unit, .. } = m.prize else {
                continue;
            };
            let one = data::unit_name_for(f, unit);
            let many = PRIZE_PLURALS.iter().find(|(name, _)| *name == one);
            let (_, many) = many.unwrap_or_else(|| panic!("add {one} to PRIZE_PLURALS"));
            let prize = |count| text::prize(f, Prize::Units { unit, count });
            assert_eq!(prize(1), format!("1 {one}"));
            assert_eq!(prize(2), format!("2 {many}"));
        }
    }
}

/// Roughly what a mission costs in Production at list prices: its building, its Walls, new units
/// of its own Age, and 2 Gold saved for 1. Russia pays a quarter for soldiers. Growth, roads and turns of a project are left out.
fn cost(f: Faction, slot: Slot, m: &Mission) -> i32 {
    let price = |d: &Deed| match *d {
        Deed::Build(b) => data::building_stats_for(f, b).cost,
        Deed::Fortify(n) => {
            let upgrades: i32 = (0..n).map(data::upgrade_walls_cost).sum();
            data::building_stats_for(f, BuildingKind::Walls).cost + upgrades
        }
        Deed::Treasury(gold) => gold / 2,
        Deed::Muster { class, units } => {
            let one = UnitKind::ALL
                .into_iter()
                .filter(|u| data::unit_class(*u) == Some(class))
                .map(|u| data::unit_stats_for(f, u))
                .filter(|u| u.requires.map_or(1, data::era_index) <= slot.age())
                .map(|u| u.cost)
                .max();
            let div = if f == Faction::Russia { 4 } else { 1 };
            one.unwrap_or(0) * units / div
        }
        _ => 0,
    };
    m.deeds.iter().map(price).sum()
}

/// An empire that cannot use the other mission of a pair must do this one, so it may not cost
/// far more than its Age can pay.
#[test]
fn a_mission_everyone_may_need_has_a_fair_cost() {
    let most = [650, 650, 1_100, 1_250, 1_250, 2_000, 2_000, 2_000];
    let mut bad = Vec::new();
    for f in Faction::ALL {
        for (slot, m) in deeds(f).filter(|(_, m)| always_open(m)) {
            let (cost, most) = (cost(f, slot, m), most[usize::from(slot.chapter - 1)]);
            if cost > most {
                bad.push(format!(
                    "{} {f:?} {}: {cost}, over {most}",
                    slot.chapter, m.name
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// In the Classical Age few empires own a town five tiles out.
#[test]
fn the_first_age_asks_for_no_town_too_far_away() {
    for f in Faction::ALL {
        for (_, m) in deeds(f).filter(|(slot, _)| slot.chapter == 1) {
            let far = m.site.iter().any(|s| matches!(s, Site::Distant(5..)));
            assert!(!far, "{f:?} {}", m.name);
        }
    }
}

/// A Muster can require scarce materials, so it never qualifies as the
/// guaranteed route in `always_open`. Every class requested must still have
/// a trainable kind for that people in each era, even in a late start.
#[test]
fn muster_has_a_current_unit_in_every_era() {
    for f in Faction::ALL {
        for (_, m) in deeds(f) {
            for d in m.deeds {
                let Deed::Muster { class, .. } = *d else {
                    continue;
                };
                for era in crate::eras::FIRST_ERA..=crate::eras::LAST_ERA {
                    assert!(
                        UnitKind::ALL.into_iter().any(|unit| {
                            qualifies_for_muster(unit, class, era)
                                && data::unit_era_tier(unit) == era
                                && data::faction_unavailable_reason(
                                    ProductionItem::Unit { unit },
                                    f,
                                )
                                .is_none()
                        }),
                        "{f:?} {}: no {class:?} in era {era}",
                        m.name
                    );
                }
            }
        }
    }
}

/// The last mission of a tree is drawn largest, so it gives the most.
#[test]
fn the_finish_gives_the_best_prize() {
    for f in Faction::ALL {
        let worth = |m: &Mission| prize_price(f, m.prize);
        let finish = slot(CHAPTERS, 2);
        let last = worth(finish.mission(f));
        for (_, m) in deeds(f).filter(|(slot, _)| *slot != finish) {
            assert!(worth(m) < last, "{f:?} {}: {} >= {last}", m.name, worth(m));
        }
        // Gold buys less than it is worth in Production, so a finish without a fight pays more.
        let range = match finish.mission(f).prize {
            Prize::Gold { .. } => 3_000..=3_000,
            _ => 1_400..=1_700,
        };
        assert!(range.contains(&last), "{f:?}: {last}");
    }
}

#[test]
fn a_tree_offers_more_than_a_win_needs() {
    assert_eq!(Slot::all().map(Slot::vp).sum::<u32>(), 16);
}

/// A game with Classical begun, P0's capital at (4,4) and a far town.
fn game() -> (GameState, CityId, CityId) {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Rome, 1)]);
    let capital = found(&mut s, P0, at(4, 4));
    let town = found(&mut s, P0, at(12, 4));
    found(&mut s, P1, at(4, 14));
    open_age(&mut s, 2);
    (s, capital, town)
}

fn open_age(s: &mut GameState, age: u8) {
    s.world_age = s.world_age.max(age);
}

/// Put a hand-made mission record in place, as if begun last turn.
fn begin(s: &mut GameState, slot: Slot, city: CityId) {
    let m = slot.mission(s.player(P0).faction);
    let mut r = fresh_record(s, P0, &s.cities[&city], m);
    r.started = r.started.saturating_sub(1);
    s.player_mut(P0).missions.insert(slot.key(), r);
}

/// Mark a mission complete by hand.
fn finish(s: &mut GameState, slot: Slot, city: CityId) {
    begin(s, slot, city);
    let r = s.player_mut(P0).missions.get_mut(&slot.key()).unwrap();
    r.active = false;
    r.scoring = true;
    r.done = Some(1);
}

fn slot(chapter: u8, route: u8) -> Slot {
    Slot::new(chapter, route).unwrap()
}

#[test]
fn an_age_opens_after_either_mission_of_the_age_before() {
    let (mut s, _, town) = game();
    assert_eq!(status(&s, P0, slot(1, 1)), Status::Available);
    assert_eq!(
        locked(&s, P0, slot(2, 1)).unwrap(),
        "Opens when the Medieval Age begins"
    );
    open_age(&mut s, 3);
    let f = s.player(P0).faction;
    let [a, b] = [1, 2].map(|route| slot(1, route).mission(f).name);
    assert_eq!(
        locked(&s, P0, slot(2, 1)).unwrap(),
        format!("Finish “{a}” or “{b}”, or wait for the Renaissance Age")
    );
    finish(&mut s, slot(1, 2), town);
    for route in 1..=ROUTES {
        assert_eq!(status(&s, P0, slot(2, route)), Status::Available);
    }
    assert_eq!(
        status(&s, P0, slot(1, 1)),
        Status::Available,
        "the other one stays open"
    );
    open_age(&mut s, 4);
    assert!(locked(&s, P0, slot(3, 1)).unwrap().starts_with("Finish "));
    // An Age later the pair opens to everyone, but the last one never does.
    open_age(&mut s, 5);
    assert_eq!(status(&s, P0, slot(3, 1)), Status::Available);
    open_age(&mut s, 9);
    assert!(locked(&s, P0, slot(8, 1)).unwrap().ends_with(" first"));
    finish(&mut s, slot(7, 2), town);
    assert_eq!(status(&s, P0, slot(8, 1)), Status::Available);
}

#[test]
fn one_mission_at_a_time_in_a_city() {
    let (mut s, _, town) = game();
    begin(&mut s, slot(1, 1), town);
    let why = city_blocker(&s, P0, slot(1, 2), town).unwrap();
    assert!(why.starts_with("Already has a mission"), "{why}");
    assert!(city_blocker(&s, P0, slot(1, 1), town).is_some());
}

/// The order goes through a real turn.
#[test]
fn the_order_begins_moves_and_stops_a_mission() {
    let (mut s, _, town) = game();
    s.player_mut(P0).is_human = true;
    let choice = |s: &GameState| crate::view::player_view(s, P0).mission_choice;
    assert_eq!(choice(&s), Some(1));
    let legal = Slot::all()
        .filter(|x| x.chapter == 1)
        .find(|x| city_blocker(&s, P0, *x, town).is_none())
        .expect("a mission for the town");
    let order = |city| Order::PursueMission {
        target: None,
        chapter: legal.chapter,
        route: legal.route,
        city,
    };
    assert!(validate_orders(&s, P0, &[order(Some(town))]).is_empty());
    assert_eq!(validate_orders(&s, P0, &[order(None)]).len(), 1);
    let (next, _) = resolve_turn(&s, &BTreeMap::from([(P0, vec![order(Some(town))])]));
    assert_eq!(status(&next, P0, legal), Status::Active);
    assert_eq!(choice(&next), None);
    let (next, _) = resolve_turn(&next, &BTreeMap::from([(P0, vec![order(None)])]));
    assert_eq!(status(&next, P0, legal), Status::Available);
    assert_eq!(choice(&next), None);
    let mut loaded: GameState =
        serde_json::from_slice(&serde_json::to_vec(&next).unwrap()).unwrap();
    assert_eq!(choice(&loaded), None);
    open_age(&mut loaded, 4);
    assert_eq!(choice(&loaded), Some(2));
}

#[test]
fn the_turn_asks_only_for_the_newest_pair_that_has_opened_for_this_player() {
    let (mut s, capital, town) = game();
    s.player_mut(P0).is_human = true;
    s.player_mut(P1).is_human = false;
    let choice = |s: &GameState| crate::view::player_view(s, P0).mission_choice;
    assert_eq!(crate::view::player_view(&s, P1).mission_choice, None);
    open_age(&mut s, 3);
    assert_eq!(choice(&s), Some(1));
    begin(&mut s, slot(1, 2), town);
    assert_eq!(choice(&s), None);
    finish(&mut s, slot(1, 2), town);
    assert_eq!(choice(&s), Some(2));
    finish(&mut s, slot(2, 1), capital);
    assert_eq!(choice(&s), None);
    open_age(&mut s, 9);
    assert_eq!(choice(&s), Some(7));
    finish(&mut s, slot(7, 1), town);
    assert_eq!(choice(&s), Some(8));
}

#[test]
fn completing_needs_every_deed_and_scores_once() {
    let (mut s, _, town) = game();
    let x = slot(1, 1);
    begin(&mut s, x, town);
    let mut ev = Vec::new();
    update(&mut s, &mut ev);
    assert!(ev.is_empty() && scoring::vp_total(&s, P0) == 0);
    // Whatever the tree asks for, a record whose deeds are all met completes: force the counts
    // and the board for a mission of Grow and Garrison only.
    let c = s.cities.get_mut(&town).unwrap();
    c.population += 20;
    c.buildings.insert(BuildingKind::Walls);
    c.walls_level = 1;
    c.walls_upgrades = 5;
    let r = s.player_mut(P0).missions.get_mut(&x.key()).unwrap();
    r.counts.iter_mut().for_each(|n| *n = 1000);
    let m = x.mission(Faction::Russia);
    let all = |s: &GameState| {
        let r = record(s, P0, x).unwrap();
        m.deeds
            .iter()
            .enumerate()
            .all(|(i, d)| progress(s, P0, r, i, *d, None).done)
    };
    if all(&s) {
        update(&mut s, &mut ev);
        assert_eq!(scoring::vp_total(&s, P0), x.vp());
        assert!(matches!(
            ev[..],
            [Event::MissionCompleted { again: false, .. }]
        ));
        ev.clear();
        update(&mut s, &mut ev);
        assert!(ev.is_empty());
    }
}

#[test]
fn a_run_that_breaks_starts_again_and_a_finished_run_stays() {
    let (mut s, _, town) = game();
    let m = Mission {
        name: "Test",
        why: "",
        prize: Prize::Gold { amount: 1 },
        history: "",
        site: &[Site::Provincial],
        deeds: &[Deed::Peace(2)],
    };
    let mut r = fresh_record(&s, P0, &s.cities[&town], &m);
    let war = |s: &GameState| at_war_with_anyone(s, P0);
    if war(&s) {
        count(&s, P0, &mut r, &m, &[]);
        assert_eq!(r.counts, [0]);
    }
    s.diplomacy = Some(crate::diplomacy::DiplomacyState::new(
        [s.team_of(P0), s.team_of(P1)].into_iter(),
    ));
    if !war(&s) {
        count(&s, P0, &mut r, &m, &[]);
        count(&s, P0, &mut r, &m, &[]);
        assert_eq!(r.counts, [2]);
    }
    s.diplomacy = None;
    if war(&s) {
        count(&s, P0, &mut r, &m, &[]);
        assert_eq!(r.counts, [2], "a finished run stays finished");
    }
}

#[test]
fn a_late_mission_scores_only_while_its_city_is_held() {
    let (mut s, _, town) = game();
    finish(&mut s, slot(1, 2), town);
    finish(&mut s, slot(4, 1), town);
    assert_eq!(scoring::vp_total(&s, P0), 2);
    s.cities.get_mut(&town).unwrap().owner = P1;
    let mut ev = Vec::new();
    update(&mut s, &mut ev);
    assert_eq!(
        scoring::vp_total(&s, P0),
        1,
        "the early mission scores for good"
    );
    assert!(matches!(ev[..], [Event::MissionLost { vp: 1, .. }]));
    assert_eq!(status(&s, P0, slot(4, 1)), Status::Lost);
    s.cities.get_mut(&town).unwrap().owner = P0;
    ev.clear();
    update(&mut s, &mut ev);
    assert_eq!(scoring::vp_total(&s, P0), 2);
    assert!(matches!(
        ev[..],
        [Event::MissionCompleted { again: true, .. }]
    ));
}

/// Beginning it again somewhere else and giving up must not move the finished mission there.
#[test]
fn giving_up_a_second_go_does_not_score_the_new_city() {
    let (mut s, _, town) = game();
    let third = found(&mut s, P0, at(12, 10));
    let x = slot(4, 1);
    finish(&mut s, x, town);
    s.cities.get_mut(&town).unwrap().owner = P1;
    update(&mut s, &mut Vec::new());
    for city in [Some(third), None] {
        let seen = s.clone();
        apply_order(&mut s, &seen, P0, 4, 1, city, None, None, &mut Vec::new());
        update(&mut s, &mut Vec::new());
    }
    assert_eq!(status(&s, P0, x), Status::Lost);
    assert_eq!(scoring::vp_total(&s, P0), 0);
    s.cities.get_mut(&town).unwrap().owner = P0;
    update(&mut s, &mut Vec::new());
    assert_eq!(status(&s, P0, x), Status::Scored);
}

#[test]
fn only_an_enemy_you_fought_counts_as_destroyed() {
    let (mut s, _, town) = game();
    s.diplomacy = None;
    assert!(s.at_war(P0, P1));
    let m = Mission {
        name: "Test",
        why: "",
        prize: Prize::Gold { amount: 1 },
        history: "",
        site: &[Site::Provincial],
        deeds: &[Deed::Rout {
            units: 2,
            by: None,
            place: Place::Home,
        }],
    };
    let mut r = fresh_record(&s, P0, &s.cities[&town], &m);
    let at = s.cities[&town].pos;
    let fallen = Event::UnitDestroyed {
        unit: UnitId(900),
        owner: P1,
        unit_kind: UnitKind::Spearman,
        at,
        unit_name: None,
    };
    let fight = Event::Battle {
        attacker: UnitId(900).into(),
        attacker_owner: P1,
        defender: Defender::City {
            city: town,
            owner: P0,
        },
        at,
        attacker_at: None,
        attacker_strength: Default::default(),
        defender_strength: Default::default(),
        damage_to_attacker: 0,
        damage_to_defender: 0,
        attacker_roll: 0,
        defender_roll: 0,
        attacker_hp_after: 0,
        defender_hp_after: 0,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
        support_shared: 0,
        support_reply: 0,
        garrison_loss: 0,
    };
    count(&s, P0, &mut r, &m, std::slice::from_ref(&fallen));
    assert_eq!(r.counts, [0], "somebody else's kill");
    count(&s, P0, &mut r, &m, &[fight.clone(), fallen.clone()]);
    assert_eq!(r.counts, [1]);
    // Struck by one of our aircraft, which are not among the units on the map.
    let mut strike = fight;
    if let Event::Battle {
        attacker,
        attacker_owner,
        defender,
        air_strike,
        ..
    } = &mut strike
    {
        *attacker = UnitId(901).into();
        *attacker_owner = P0;
        *defender = Defender::Unit {
            unit: UnitId(900),
            owner: P1,
            unit_kind: UnitKind::Spearman,
        };
        *air_strike = true;
    }
    for (by, counted) in [
        (None, true),
        (Some(UnitClass::Air), true),
        (Some(UnitClass::Melee), false),
    ] {
        let hit = [strike.clone(), fallen.clone()];
        let owner = &s.cities[&town];
        let got = routed(&s, &hit, P0, owner, &hit[1], by, Place::Home);
        assert_eq!(got.is_some(), counted, "{by:?}");
    }
}

#[test]
fn losing_the_city_ends_an_unfinished_mission() {
    let (mut s, _, town) = game();
    s.player_mut(P0).is_human = true;
    begin(&mut s, slot(1, 1), town);
    s.cities.get_mut(&town).unwrap().owner = P1;
    let mut ev = Vec::new();
    update(&mut s, &mut ev);
    assert!(matches!(ev[..], [Event::MissionLost { vp: 0, .. }]));
    assert!(record(&s, P0, slot(1, 1)).is_none());
    assert_eq!(crate::view::player_view(&s, P0).mission_choice, None);
}

#[test]
fn rivals_see_a_mission_but_not_its_progress() {
    let (mut s, _, town) = game();
    begin(&mut s, slot(1, 1), town);
    let seen = |s: &GameState, p| views(s, p, &BitSet::new(s.map.len()));
    let mine = seen(&s, P0);
    assert_eq!(mine.iter().filter(|m| m.player == P0).count(), 16);
    let active = mine.iter().find(|m| m.status == Status::Active).unwrap();
    assert!(!active.deeds.is_empty() && !active.cities.is_empty());
    let theirs = seen(&s, P1);
    let m = theirs.iter().find(|m| m.player == P0).unwrap();
    assert!(m.deeds.is_empty() && m.cities.is_empty());
    let i = s.map.index(s.cities[&town].pos).unwrap();
    assert_eq!(m.city.is_some(), s.player(P1).explored.get(i));
}

/// A town full of buildings must never close a branch: they count as done, the rest is still owed.
#[test]
fn a_building_already_there_counts_and_never_refuses_the_city() {
    let (mut s, _, town) = game();
    let mut seen = 0;
    for x in Slot::all() {
        let m = x.mission(Faction::Russia);
        for (i, d) in m.deeds.iter().enumerate() {
            let Deed::Build(b) = d else { continue };
            seen += 1;
            s.cities.get_mut(&town).unwrap().buildings.insert(*b);
            let fresh = fresh_record(&s, P0, &s.cities[&town], m);
            assert!(progress(&s, P0, &fresh, i, *d, None).done, "{}", m.name);
            let why = city_blocker(&s, P0, x, town);
            assert_ne!(
                why.as_deref(),
                Some("Nothing left to do here"),
                "{}",
                m.name
            );
        }
    }
    assert!(seen > 0);
}

#[test]
fn a_rivals_tree_never_says_your_and_the_inca_buy_nothing() {
    for f in Faction::ALL {
        for m in text::tree(f).missions {
            for line in m.rival_site.iter().chain(&m.rival_deeds) {
                let own = line
                    .split(|c: char| !c.is_alphabetic())
                    .any(|w| ["you", "your", "yours"].contains(&w));
                assert!(!own, "{f:?} {}: {line}", m.name);
            }
            if f == Faction::Inca {
                assert!(m.deeds.iter().all(|d| !d.contains("buy")), "{}", m.name);
            }
        }
    }
}

#[test]
fn a_city_that_holds_a_missions_vp_costs_double_to_buy() {
    let (mut s, _, town) = game();
    let held = |s: &GameState| crate::buy_city::holds_goal_vp(s, &s.cities[&town]);
    finish(&mut s, slot(3, 1), town);
    assert!(
        !held(&s),
        "a Renaissance mission is kept for good, wherever the city goes"
    );
    // A goal's city holds no VP by itself here, even while a mission asks for the goal.
    let mut colonia = s.clone();
    colonia.player_mut(P1).colonia_city = Some(town);
    let deed = Slot::all()
        .find(|x| x.mission(Faction::Rome).deeds.contains(&Deed::GreatDeed))
        .unwrap();
    let rome = colonia.capital_of(P1).unwrap();
    let r = fresh_record(&colonia, P1, rome, deed.mission(Faction::Rome));
    colonia.player_mut(P1).missions.insert(deed.key(), r);
    assert!(great_deed_open(&colonia, P1));
    assert!(!held(&colonia));
    finish(&mut s, slot(4, 1), town);
    assert!(held(&s));
}

#[test]
fn a_far_site_names_the_capital_instead_of_no_distance() {
    let (s, ..) = game();
    let c = s.capital_of(P0).unwrap();
    assert_eq!(
        site_blocker(&s, P0, c, Site::Distant(6)).unwrap(),
        "This is your capital"
    );
}

#[test]
fn the_words_mark_the_great_deed_and_leave_it_out_elsewhere() {
    for f in Faction::ALL {
        for m in text::tree(f).missions {
            let slot = Slot::new(m.chapter, m.route).unwrap();
            let marked = m.great_deed.map(|i| slot.mission(f).deeds[i]);
            let has = slot.mission(f).deeds.contains(&Deed::GreatDeed);
            assert_eq!(marked, has.then_some(Deed::GreatDeed), "{f:?} {}", m.name);
            let json = serde_json::to_value(&m).unwrap();
            assert_eq!(json.get("great_deed").is_some(), has);
        }
    }
}

#[test]
fn two_missions_at_a_time_and_no_more() {
    let (mut s, capital, town) = game();
    let third = found(&mut s, P0, at(12, 10));
    open_age(&mut s, 4);
    for chapter in 1..=2 {
        finish(&mut s, slot(chapter, 1), town);
    }
    begin(&mut s, slot(3, 1), capital);
    assert_ne!(
        city_blocker(&s, P0, slot(1, 2), third).as_deref(),
        Some("2 missions are under way: finish or stop one first")
    );
    begin(&mut s, slot(3, 2), town);
    assert_eq!(
        check_order(&s, &s, P0, 1, 2, Some(third), None).unwrap_err(),
        "2 missions are under way: finish or stop one first"
    );
}

#[test]
fn a_gift_received_is_not_a_hoard_and_a_deal_is_not_a_gift() {
    let (mut s, _, town) = game();
    let m = Mission {
        name: "Test",
        why: "",
        prize: Prize::Gold { amount: 1 },
        history: "",
        site: &[Site::Provincial],
        deeds: &[Deed::Treasury(100), Deed::Gift(50)],
    };
    let mut r = fresh_record(&s, P0, &s.cities[&town], &m);
    // A short record from a damaged save must not stop the turn.
    r.counts.clear();
    s.player_mut(P0).gold += 150;
    let gift = |from, to, amount| Event::GoldGiven { from, to, amount };
    count(&s, P0, &mut r, &m, &[gift(P1, P0, 120), gift(P0, P1, 180)]);
    let hoard = progress(&s, P0, &r, 0, m.deeds[0], None);
    assert_eq!((hoard.have, hoard.done), (30, false));
    assert!(progress(&s, P0, &r, 1, m.deeds[1], None).done);
}

#[test]
fn a_colonia_is_the_city_that_keeps_the_points() {
    let mut s = test_game(&[(Faction::Rome, 0), (Faction::Russia, 1)]);
    found(&mut s, P0, at(4, 4));
    let host = found(&mut s, P0, at(12, 4));
    let colonia = found(&mut s, P0, at(12, 10));
    let x = Slot::all()
        .find(|x| x.mission(Faction::Rome).deeds.contains(&Deed::GreatDeed))
        .unwrap();
    begin(&mut s, x, host);
    s.player_mut(P0).colonia_city = Some(colonia);
    let c = s.cities.get_mut(&host).unwrap();
    c.buildings.insert(BuildingKind::Walls);
    c.walls_level = 1;
    c.walls_upgrades = 5;
    update(&mut s, &mut Vec::new());
    assert_eq!(status(&s, P0, x), Status::Scored);
    assert_eq!(record(&s, P0, x).unwrap().city, colonia);
    s.cities.get_mut(&colonia).unwrap().owner = P1;
    update(&mut s, &mut Vec::new());
    // The Medieval Age comes before missions are held: a lost Colonia keeps Rome's VP.
    assert!(!x.held());
    assert_eq!(status(&s, P0, x), Status::Scored);
    assert_eq!(scoring::vp_total(&s, P0), x.vp());
}

/// Gold that comes back was not given, whichever teammate sends or receives it.
#[test]
fn rivals_who_swap_gifts_have_given_nothing() {
    let (p2, p3, p4) = (PlayerId(2), PlayerId(3), PlayerId(4));
    let mut s = test_game(&[
        (Faction::Russia, 0),
        (Faction::Rome, 1),
        (Faction::Athens, 0),
        (Faction::India, 1),
        (Faction::Egypt, 2),
    ]);
    let town = found(&mut s, P0, at(4, 4));
    let (fresh, m) = hand_made(&s, town, &[Deed::Gift(100)]);
    let gift = |from, to, amount| Event::GoldGiven { from, to, amount };
    let given = |turns: &[&[Event]]| {
        let mut r = fresh.clone();
        for turn in turns {
            count(&s, P0, &mut r, &m, turn);
        }
        progress(&s, P0, &r, 0, m.deeds[0], None).have
    };
    let out = gift(P0, P1, 100);
    assert_eq!(given(&[std::slice::from_ref(&out)]), 100);
    for back in [
        gift(P1, P0, 100),
        // Their teammate sends it, ours receives it, or both.
        gift(p3, P0, 100),
        gift(P1, p2, 100),
        gift(p3, p2, 100),
    ] {
        assert_eq!(given(&[&[out.clone(), back.clone()]]), 0, "{back:?}");
        let (ours, theirs) = (std::slice::from_ref(&out), std::slice::from_ref(&back));
        assert_eq!(given(&[ours, theirs]), 0, "{back:?}");
        assert_eq!(given(&[theirs, ours]), 0, "{back:?}");
    }
    // Part of it back, Gold from a third team, and Gold inside either team.
    assert_eq!(given(&[&[out.clone(), gift(P1, P0, 30)]]), 70);
    assert_eq!(given(&[&[out.clone(), gift(p4, P0, 500)]]), 100);
    assert_eq!(
        given(&[&[out.clone(), gift(P1, p3, 100), gift(p2, P0, 50)]]),
        100
    );
    assert_eq!(given(&[&[out, gift(P0, p4, 40)]]), 140);
    // A teammate's own gift is not this empire's.
    assert_eq!(given(&[&[gift(p2, P1, 100)]]), 0);
}

/// Two of Rome's missions changed places in the Beta. A game begun before that has no edition, and
/// is refused rather than read with one mission's counts on the other's deeds.
#[test]
fn a_save_from_before_rome_s_missions_moved_is_refused() {
    let mut s = test_game(&[(Faction::Rome, 0), (Faction::Russia, 1)]);
    let home = found(&mut s, P0, at(4, 4));
    let colonia = Slot::all()
        .find(|x| x.mission(Faction::Rome).name == "Settle among enemies")
        .unwrap();
    begin(&mut s, colonia, home);
    let r = s.player_mut(P0).missions.get_mut(&colonia.key()).unwrap();
    r.counts = vec![0, 90, 1];
    s.mission_edition = 0;
    assert_eq!(check_edition(&s), Err(WRONG_EDITION.into()));
    s.mission_edition = EDITION;
    assert_eq!(check_edition(&s), Ok(()));

    // Gold given so far is saved with the game.
    let gifts = BTreeMap::from([(s.team_of(P1), 70)]);
    let r = s.player_mut(P0).missions.get_mut(&colonia.key()).unwrap();
    r.gifts = gifts.clone();
    let s: GameState = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(s.player(P0).missions[&colonia.key()].gifts, gifts);
}

#[test]
fn stopping_a_great_deed_drops_the_work_on_it() {
    let mut s = test_game(&[(Faction::Egypt, 0), (Faction::Russia, 1)]);
    let capital = found(&mut s, P0, at(4, 4));
    let x = Slot::all()
        .find(|x| x.mission(Faction::Egypt).deeds.contains(&Deed::GreatDeed))
        .unwrap();
    begin(&mut s, x, capital);
    let p = s.player_mut(P0);
    (p.tomb_work, p.tomb_turns) = (true, 14);
    let seen = s.clone();
    apply_order(
        &mut s,
        &seen,
        P0,
        x.chapter,
        x.route,
        None,
        None,
        None,
        &mut Vec::new(),
    );
    let p = s.player(P0);
    assert_eq!((p.tomb_work, p.tomb_turns), (false, 0));
}

#[test]
fn projected_missions_matches_core_start_move_and_stop_transitions() {
    let mut s = test_game(&[(Faction::Sparta, 0), (Faction::Russia, 1)]);
    open_age(&mut s, 6);
    let capital = found(&mut s, P0, at(4, 4));
    let town_a = found(&mut s, P0, at(10, 4));
    let town_b = found(&mut s, P0, at(10, 10));
    let x = Slot::all()
        .find(|x| x.has_great_deed(Faction::Sparta))
        .unwrap();
    for ch in 1..x.chapter {
        finish(&mut s, slot(ch, x.route), capital);
    }
    begin(&mut s, x, town_a);
    s.player_mut(P0).veterans_retired = 2;

    let view = crate::view::player_view(&s, P0);
    let mut proj = ProjectedMissions::from_view(&view, Faction::Sparta);
    assert!(proj.great_deed_open());
    assert_eq!(proj.work.veterans_retired, 2);

    // Invalid same-city re-start does nothing.
    assert!(!proj.apply_order(x.chapter, x.route, Some(town_a), |_, _| true));
    assert_eq!(proj.work.veterans_retired, 2);

    // Move to town_b keeps great_deed_allowed true and resets retired veterans.
    assert!(proj.apply_order(x.chapter, x.route, Some(town_b), |_, _| true));
    assert!(proj.great_deed_open());
    assert_eq!(proj.work.veterans_retired, 0);

    // Stop closes great_deed_allowed; a second stop is a no-op.
    assert!(proj.apply_order(x.chapter, x.route, None, |_, _| true));
    assert!(!proj.great_deed_open());
    assert!(!proj.apply_order(x.chapter, x.route, None, |_, _| true));

    // Restart in town_a re-opens great_deed_allowed.
    assert!(proj.apply_order(x.chapter, x.route, Some(town_a), |_, _| true));
    assert!(proj.great_deed_open());
}

/// A rival learns that a mission scored, but not the name of a city it has never seen.
#[test]
fn an_unknown_city_is_not_named_to_a_rival() {
    let (mut s, _, town) = game();
    let i = s.map.index(s.cities[&town].pos).unwrap();
    assert!(!s.player(P1).explored.get(i));
    begin(&mut s, slot(1, 1), town);
    let done = Event::MissionCompleted {
        player: P0,
        chapter: 1,
        route: 1,
        city: town,
        name: s.cities[&town].name.clone(),
        vp: 1,
        again: false,
        prize: Some(Prize::Gold { amount: 300 }),
    };
    let told = |p| {
        let view = crate::view::player_view(&s, p);
        serde_json::to_string(&crate::event_visibility::visible_events(
            std::slice::from_ref(&done),
            &view,
            &view,
        ))
        .unwrap()
    };
    let name = &s.cities[&town].name;
    assert!(told(P0).contains(name.as_str()) && told(P0).contains("prize"));
    let rival = told(P1);
    assert!(!rival.contains("prize"), "{rival}");
    assert!(rival.contains("MissionCompleted") && !rival.contains(name.as_str()));
}

fn swiss() -> (GameState, CityId) {
    let (mut s, _, town) = game();
    s.player_mut(P0).faction = Faction::Switzerland;
    open_age(&mut s, 7);
    (s, town)
}

#[test]
fn a_roadworks_prize_bypasses_a_foreign_road() {
    let (mut s, capital, town) = game();
    s.player_mut(P0).faction = Faction::Rome;
    let (from, to) = (s.cities[&town].pos, s.cities[&capital].pos);
    s.map.get_mut(at(8, 4)).unwrap().owner = Some(P1);
    roads::connect(&mut s.map, from, &[to]);
    let connected = |s: &GameState| {
        let paths = roads::CommercialSight::default().components(s, P0, P0);
        paths[s.map.index(from).unwrap()] == paths[s.map.index(to).unwrap()]
    };
    assert!(!connected(&s));
    let x = slot(1, 2);
    begin(&mut s, x, town);
    let r = s.player_mut(P0).missions.get_mut(&x.key()).unwrap();
    r.counts = vec![2; x.mission(Faction::Rome).deeds.len()];
    update(&mut s, &mut Vec::new());
    assert!(s.cities[&town].buildings.contains(&BuildingKind::Roadworks));
    assert!(connected(&s));
}

#[test]
fn a_prize_is_handed_over_or_paid_in_gold() {
    let (mut s, town) = swiss();
    let works = Prize::Building {
        building: BuildingKind::Roadworks,
    };
    let gold = s.player(P0).gold;
    assert_eq!(award(&mut s, P0, town, works), works);
    assert!(data::has_building(
        &s.cities[&town].buildings,
        BuildingKind::Roadworks
    ));
    assert_eq!(s.player(P0).gold, gold);
    let paid = data::ROADWORKS_COST;
    assert_eq!(award(&mut s, P0, town, works), Prize::Gold { amount: paid });
    assert_eq!(s.player(P0).gold, gold + paid);
    let men = Prize::Units {
        unit: UnitKind::Pikeman,
        count: 2,
    };
    let before = s.units_of(P0).count();
    assert_eq!(award(&mut s, P0, town, men), men);
    assert_eq!(s.units_of(P0).count(), before + 2);
}

/// The prize comes with the first completion; doing the mission again elsewhere gives only VP.
#[test]
fn a_prize_is_given_once() {
    let (mut s, town) = swiss();
    let x = slot(1, 1);
    let mission = x.mission(Faction::Switzerland);
    let mut complete = |done| {
        begin(&mut s, x, town);
        let r = s.player_mut(P0).missions.get_mut(&x.key()).unwrap();
        r.done = done;
        r.base_population = -100;
        r.base_gold = -100_000;
        r.counts = vec![100_000; mission.deeds.len()];
        for d in mission.deeds {
            if let Deed::Build(b) = d {
                s.cities.get_mut(&town).unwrap().buildings.insert(*b);
            }
        }
        let mut ev = Vec::new();
        update(&mut s, &mut ev);
        match ev[..] {
            [Event::MissionCompleted { again, prize, .. }] => (again, prize.is_some()),
            _ => panic!("{ev:?}"),
        }
    };
    assert_eq!(complete(None), (false, true));
    assert_eq!(complete(Some(1)), (true, false));
}

/// The view says whether the prize is still to win: through the loss, the second go and the second
/// score. The event, the ledger and the total agree on the VP each time.
#[test]
fn the_view_says_a_lost_missions_prize_is_already_given() {
    let (mut s, _, town) = game();
    let third = found(&mut s, P0, at(12, 10));
    finish(&mut s, slot(1, 2), town);
    let x = slot(4, 1);
    let shown = |s: &GameState, p| {
        let v = crate::view::player_view(s, p);
        let m = v
            .missions
            .iter()
            .find(|m| m.player == P0 && (m.chapter, m.route) == (4, 1));
        m.map(|m| (m.status, m.prize_given))
    };
    let ledger = |s: &GameState| {
        let mut vp = 0;
        each_vp(s, P0, |source, n| {
            if matches!(
                source,
                VpSource::Mission {
                    chapter: 4,
                    route: 1
                }
            ) {
                vp += n;
            }
        });
        vp
    };
    begin(&mut s, x, town);
    assert_eq!(shown(&s, P0), Some((Status::Active, false)));
    finish(&mut s, x, town);
    assert_eq!(shown(&s, P0), Some((Status::Scored, true)));
    s.cities.get_mut(&town).unwrap().owner = P1;
    let mut ev = Vec::new();
    update(&mut s, &mut ev);
    assert!(matches!(ev[..], [Event::MissionLost { vp: 1, .. }]));
    assert_eq!((shown(&s, P0), ledger(&s)), (Some((Status::Lost, true)), 0));
    let seen = s.clone();
    apply_order(
        &mut s,
        &seen,
        P0,
        4,
        1,
        Some(third),
        None,
        None,
        &mut Vec::new(),
    );
    assert_eq!(shown(&s, P0), Some((Status::Active, true)));
    let rival = shown(&s, P1);
    assert_eq!(
        rival,
        Some((Status::Active, false)),
        "a rival's does not say"
    );
    let gold = s.player(P0).gold;
    s.cities.get_mut(&town).unwrap().owner = P0;
    ev.clear();
    update(&mut s, &mut ev);
    let [
        Event::MissionCompleted {
            vp,
            again: true,
            prize: None,
            ..
        },
    ] = ev[..]
    else {
        panic!("{ev:?}")
    };
    assert_eq!((vp, s.player(P0).gold), (ledger(&s), gold), "VP only");
    assert_eq!(scoring::vp_total(&s, P0), 2);
}

/// A mission made for a test, begun in `city` by a human or an AI empire.
fn hand_made(s: &GameState, city: CityId, deeds: &[Deed]) -> (MissionRecord, Mission) {
    let m = Mission {
        name: "Test",
        why: "",
        prize: Prize::Gold { amount: 1 },
        history: "",
        site: &[Site::Provincial],
        deeds: deeds.to_vec().leak(),
    };
    (fresh_record(s, P0, &s.cities[&city], &m), m)
}

/// The words of a tree say which deed is a saving of Gold, to warn before it is spent, and which
/// is a world wonder, for the player to choose.
#[test]
fn the_text_names_the_treasury_and_wonder_deeds() {
    for f in Faction::ALL {
        let tree = text::tree(f);
        for (m, (_, rule)) in tree.missions.iter().zip(deeds(f)) {
            let at = |is: fn(&Deed) -> bool| rule.deeds.iter().position(is);
            assert_eq!(
                m.treasury,
                at(|d| matches!(d, Deed::Treasury(_))),
                "{}",
                m.name
            );
            assert_eq!(m.wonder, at(|d| matches!(d, Deed::Wonder(_))), "{}", m.name);
        }
    }
}

#[test]
fn a_city_works_out_what_its_mission_needs_next() {
    let (mut s, _, town) = game();
    s.cities.get_mut(&town).unwrap().population = 5;
    let deeds: &'static [Deed] = &[
        Deed::Work(IndustryProject::Science, 10),
        Deed::Build(BuildingKind::Market),
        Deed::Muster {
            class: UnitClass::Melee,
            units: 2,
        },
    ];
    let (mut r, m) = hand_made(&s, town, deeds);
    // Only what the Market needs: with every technology, new infantry asks for Oil.
    let tech = data::building_stats_for(Faction::Russia, BuildingKind::Market).requires;
    s.player_mut(P0).techs.extend(tech);
    let next = |s: &GameState, r: &MissionRecord| auto::next_item(s, P0, r, &m, None, &[]);
    let market = ProductionItem::Building {
        building: BuildingKind::Market,
    };
    assert_eq!(next(&s, &r), Some(market), "the project waits its turn");
    s.cities
        .get_mut(&town)
        .unwrap()
        .buildings
        .insert(BuildingKind::Market);
    assert!(matches!(
        next(&s, &r),
        Some(ProductionItem::Unit { unit }) if data::unit_class(unit) == Some(UnitClass::Melee)
    ));
    r.counts[2] = 2;
    assert!(matches!(next(&s, &r), Some(ProductionItem::Project { .. })));
    r.counts[0] = 10;
    assert_eq!(next(&s, &r), None);
}

/// Beginning a mission puts the city to work at once, keeps what it was making, and gives way to
/// a build the player picks.
#[test]
fn a_humans_city_starts_at_once_and_an_ais_does_not() {
    let (mut s, _, town) = game();
    s.player_mut(P0).techs.extend(TechId::ALL);
    let f = Faction::Russia;
    let (x, building) = Slot::all()
        .find_map(|x| {
            x.mission(f).deeds.iter().find_map(|d| match d {
                Deed::Build(b) => Some((x, *b)),
                _ => None,
            })
        })
        .expect("a Russian mission with a building");
    let old = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    s.cities.get_mut(&town).unwrap().producing = Some(old);
    for human in [false, true] {
        let mut s = s.clone();
        s.player_mut(P0).is_human = human;
        let seen = s.clone();
        apply_order(
            &mut s,
            &seen,
            P0,
            x.chapter,
            x.route,
            Some(town),
            None,
            None,
            &mut Vec::new(),
        );
        let c = &s.cities[&town];
        if human {
            let ProductionItem::Building { building: first } = c.producing.unwrap() else {
                panic!("{:?}", c.producing)
            };
            assert_eq!(
                data::building_family(first),
                data::building_family(building)
            );
            assert_eq!(c.production_queue, [old]);
        } else {
            assert_eq!(c.producing, Some(old));
        }
    }
}

#[test]
fn a_wonder_belongs_to_its_mission_and_nobody_races_for_it() {
    let (mut s, _, town) = game();
    let (f, x, which) = Faction::ALL
        .into_iter()
        .flat_map(|f| Slot::all().map(move |x| (f, x)))
        .find_map(|(f, x)| {
            x.mission(f).deeds.iter().find_map(|d| match d {
                Deed::Wonder(w) => Some((f, x, *w)),
                _ => None,
            })
        })
        .expect("a wonder mission");
    let b = which.unwrap_or(BuildingKind::GreatLibrary);
    s.player_mut(P0).faction = f;
    let why = wonder_blocker(&s, P0, town, b).unwrap();
    assert_eq!(
        why,
        format!(
            "Begin the mission “{}” in this city first",
            x.mission(f).name
        )
    );
    begin(&mut s, x, town);
    assert_eq!(wonder_blocker(&s, P0, town, b), None);
}

/// Through real turns, with no production order after the first: the building, the project for
/// its turns, then what the city was making before.
#[test]
fn a_city_builds_then_runs_the_project_then_goes_back_to_its_own_work() {
    let (mut s, _, town) = game();
    // With Industry a Research Lab needs no deposit.
    s.setup.industry = true;
    s.setup = crate::industry::apply(&s.setup);
    s.player_mut(P0).is_human = true;
    let (f, x, building, turns) = Faction::ALL
        .into_iter()
        .filter(|f| !matches!(f, Faction::Egypt | Faction::Inca))
        .flat_map(|f| Slot::all().map(move |x| (f, x)))
        .find_map(|(f, x)| {
            let deeds = x.mission(f).deeds;
            let building = deeds.iter().find_map(|d| match d {
                Deed::Build(b) => Some(*b),
                _ => None,
            })?;
            let turns = deeds.iter().find_map(|d| match d {
                Deed::Work(_, n) => Some(*n),
                _ => None,
            })?;
            let rest = deeds
                .iter()
                .all(|d| matches!(d, Deed::Build(_) | Deed::Work(..) | Deed::Grow(_)));
            rest.then_some((f, x, building, turns))
        })
        .expect("a mission of a building and a project");
    s.player_mut(P0).faction = f;
    // The building and the project both need technologies of the first Ages.
    let known = TechId::ALL
        .into_iter()
        .filter(|t| data::era_index(*t) <= x.age());
    s.player_mut(P0).techs.extend(known);
    let old = ProductionItem::Building {
        building: BuildingKind::Granary,
    };
    let c = s.cities.get_mut(&town).unwrap();
    let mut below = data::building_predecessor(building);
    while let Some(b) = below {
        c.buildings.insert(b);
        below = data::building_predecessor(b);
    }
    c.population = 10;
    c.food_stored = 50;
    c.producing = Some(old);
    let seen = s.clone();
    apply_order(
        &mut s,
        &seen,
        P0,
        x.chapter,
        x.route,
        Some(town),
        None,
        None,
        &mut Vec::new(),
    );
    assert_eq!(
        s.cities[&town].producing,
        Some(ProductionItem::Building { building })
    );
    let mut projects = 0;
    for _ in 0..400 {
        (s, _) = resolve_turn(&s, &BTreeMap::new());
        match s.cities[&town].producing {
            Some(ProductionItem::Project { .. }) => projects += 1,
            Some(item) if item == old && projects > 0 => break,
            _ => {}
        }
    }
    let c = &s.cities[&town];
    assert!(c.buildings.contains(&building), "{f:?} {building:?}");
    assert_eq!(c.producing, Some(old), "{:?}", c.production_queue);
    // Picked at the end of a turn, it first runs on the next, and stops at the end of its last.
    assert_eq!(projects, turns);
}

#[test]
fn growth_and_a_great_deed_show_the_figures_the_player_can_count() {
    let (mut s, _, town) = game();
    let r = MissionRecord {
        fires: Default::default(),
        base_population: 6,
        ..fresh_record(
            &s,
            P0,
            &s.cities[&town],
            Slot::all().next().unwrap().mission(Faction::Russia),
        )
    };
    let mut grow = |population| {
        s.cities.get_mut(&town).unwrap().population = population;
        progress(&s, P0, &r, 0, Deed::Grow(3), None)
    };
    let d = grow(7);
    assert_eq!((d.have, d.need, d.total), (1, 3, Some((7, 9))));
    // Smaller than it began: the target stays where it was.
    assert_eq!(grow(5).total, Some((5, 9)));
    let d = grow(9);
    assert_eq!((d.done, d.total), (true, None));

    for faction in [Faction::Egypt, Faction::Sparta] {
        let mut s = test_game(&[(faction, 0), (Faction::Russia, 1)]);
        let capital = found(&mut s, P0, at(4, 4));
        found(&mut s, P0, at(10, 4));
        let x = Slot::all().find(|x| x.has_great_deed(faction)).unwrap();
        let i = x
            .mission(faction)
            .deeds
            .iter()
            .position(|d| *d == Deed::GreatDeed)
            .unwrap();
        begin(&mut s, x, capital);
        s.player_mut(P0).tomb_turns = 2;
        s.player_mut(P0).veterans_retired = 2;
        let view = crate::view::player_view(&s, P0);
        let m = view
            .missions
            .iter()
            .find(|m| m.player == P0 && (m.chapter, m.route) == (x.chapter, x.route))
            .unwrap();
        let (have, need) = m.deeds[i].total.unwrap();
        assert!(have == 2 && need > 2 && !m.deeds[i].done, "{faction:?}");
        // Moving starts that work over.
        let mut elsewhere = 0;
        for c in m
            .cities
            .iter()
            .filter(|c| c.city != capital && !c.deeds.is_empty())
        {
            assert_eq!(c.deeds[i].total, Some((0, need)));
            elsewhere += 1;
        }
        // Egypt's tomb is built in the capital or nowhere.
        let only_home = x.mission(faction).site.contains(&Site::Capital);
        assert_eq!(elsewhere == 0, only_home, "{faction:?}");
    }
}

#[test]
fn a_tomb_in_lost_hands_counts_no_building_turns() {
    let mut s = test_game(&[(Faction::Egypt, 0), (Faction::Russia, 1)]);
    let capital = found(&mut s, P0, at(4, 4));
    let town = found(&mut s, P0, at(10, 4));
    let x = Slot::all()
        .find(|x| x.has_great_deed(Faction::Egypt))
        .unwrap();
    begin(&mut s, x, town);
    let tomb = |s: &GameState| {
        let r = record(s, P0, x).unwrap();
        let d = progress(s, P0, r, 0, Deed::GreatDeed, None);
        (d.done, d.total)
    };
    let unbuilt = (false, Some((0, goals::TOMB_TURNS as i32)));
    assert_eq!(tomb(&s), unbuilt);
    s.player_mut(P0).tomb_city = Some(capital);
    assert_eq!(tomb(&s), (true, None));
    s.cities.get_mut(&capital).unwrap().owner = P1;
    assert_eq!(tomb(&s), (false, None), "retaken, not built again");
    let view = crate::view::player_view(&s, P0);
    let stands = &view.royal_tombs[0];
    assert_eq!((stands.of, stands.city, stands.holder), (P0, capital, P1));
    s.cities.get_mut(&capital).unwrap().owner = P0;
    assert_eq!(tomb(&s), (true, None));
    s.cities.remove(&capital);
    assert_eq!(tomb(&s), unbuilt, "gone, so Egypt may build another");
}

#[test]
fn a_deed_for_veterans_names_the_promotion_level() {
    let words = |level| {
        text::deed(
            text::Whose::Yours,
            Faction::Egypt,
            Deed::Veterans { level, units: 3 },
        )
    };
    assert_eq!(
        words(1),
        "Station 3 military units of promotion level 1 or higher in or next to the city"
    );
    assert!(words(2).contains("of promotion level 2 or higher"));
}

#[test]
fn a_subsidy_deed_says_an_empire_at_war_with_another_empire() {
    assert_eq!(
        text::deed(text::Whose::Yours, Faction::Byzantium, Deed::Subsidy(100)),
        "Give 100 Gold to an empire at War with another empire, while you are at Peace with both sides"
    );
    assert_eq!(
        text::deed(text::Whose::Theirs, Faction::Byzantium, Deed::Subsidy(100)),
        "Give 100 Gold to an empire at War with another empire, while they are at Peace with both sides"
    );
}

#[test]
fn constantinople_walls_satisfy_fortify_deeds_while_standing() {
    let mut s = test_game(&[(Faction::Byzantium, 0), (Faction::Russia, 1)]);
    let cap = found(&mut s, P0, at(4, 4));
    let _rival = found(&mut s, P1, at(8, 4));
    // Place Constantinople on a river within 6 tiles of rival land so Hold the Danube fort fits.
    let cap_idx = s.map.index(at(4, 4)).unwrap();
    s.map.tiles[cap_idx].river = 1;
    let rival_idx = s.map.index(at(8, 4)).unwrap();
    s.player_mut(P0).explored.set(rival_idx);
    s.player_mut(P0).techs.insert(TechId::Masonry);
    s.player_mut(P0).techs.insert(TechId::Engineering);
    s.player_mut(P0).is_human = true;
    open_age(&mut s, 6);

    let danube = slot(4, 1);
    let mission = danube.mission(Faction::Byzantium);
    assert_eq!(mission.name, "Hold the Danube fort");
    assert_eq!(mission.deeds[0], Deed::Fortify(2));

    // With standing Walls of Constantinople (and 0 ordinary upgrades), Fortify(2) is already done.
    {
        let c = s.cities.get_mut(&cap).unwrap();
        c.buildings.insert(BuildingKind::WallsOfConstantinople);
        c.buildings.insert(BuildingKind::Walls);
        c.walls_level = 4;
        c.walls_upgrades = 0;
    }

    // Preview before beginning shows Fortify(2) done and auto-production skips UpgradeWalls.
    let view = crate::view::player_view(&s, P0);
    let mv = view
        .missions
        .iter()
        .find(|m| m.player == P0 && (m.chapter, m.route) == (danube.chapter, danube.route))
        .unwrap();
    let cap_choice = mv.cities.iter().find(|c| c.city == cap).unwrap();
    assert_eq!(cap_choice.blocker, None);
    assert_eq!(
        (
            cap_choice.deeds[0].have,
            cap_choice.deeds[0].need,
            cap_choice.deeds[0].done
        ),
        (3, 3, true)
    );
    assert_eq!(cap_choice.next, None);

    // Begin Hold the Danube fort in Constantinople and verify progress & completion.
    begin(&mut s, danube, cap);
    let r = record(&s, P0, danube).unwrap();
    let d = progress(&s, P0, r, 0, Deed::Fortify(2), None);
    assert_eq!((d.have, d.need, d.done), (3, 3, true));
    assert_eq!(auto::next_item(&s, P0, r, mission, None, &[]), None);

    // If the Walls of Constantinople are breached, Fortify(2) is not done until they rise again.
    crate::rules::battle::destroy_walls(s.cities.get_mut(&cap).unwrap());
    assert!(s.cities[&cap].has_constantinople_walls());
    assert!(!s.cities[&cap].walls_complete());
    let r = record(&s, P0, danube).unwrap();
    let d = progress(&s, P0, r, 0, Deed::Fortify(2), None);
    assert_eq!((d.have, d.need, d.done), (0, 3, false));
    assert_eq!(auto::next_item(&s, P0, r, mission, None, &[]), None);

    // Once the Walls of Constantinople rise again, Fortify(2) is satisfied and the mission completes
    // when the remaining deeds are met.
    {
        let c = s.cities.get_mut(&cap).unwrap();
        c.buildings.insert(BuildingKind::Walls);
        c.walls_level = 4;
    }
    let prev_turn = s.turn.saturating_sub(1);
    let r = s.player_mut(P0).missions.get_mut(&danube.key()).unwrap();
    r.started = prev_turn;
    r.counts[1] = 2; // Rout 2 rival military units with ranged units
    r.counts[2] = 4; // Garrison 3 units for 4 turns
    let mut ev = Vec::new();
    update(&mut s, &mut ev);
    assert_eq!(status(&s, P0, danube), Status::Scored);
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::MissionCompleted {
            player: P0,
            chapter: 4,
            route: 1,
            ..
        }
    )));
}

#[test]
fn veterans_deed_stays_done_after_veteran_leaves_and_completes_hire_out_the_pikes() {
    let mut s = test_game(&[(Faction::Switzerland, 0), (Faction::Russia, 1)]);
    let _cap = found(&mut s, P0, at(1, 1));
    let lausanne = found(&mut s, P0, at(7, 1));
    let _rival = found(&mut s, P1, at(12, 5));
    // Open borders with Russia so the veteran can march onto Russian land for Abroad(1, 3).
    let (a, b) = (s.team_of(P0), s.team_of(P1));
    s.diplomacy.as_mut().unwrap().open_borders.insert((a, b));
    let partner_tile = at(11, 5);
    let partner_idx = s.map.index(partner_tile).unwrap();
    s.map.tiles[partner_idx].owner = Some(P1);
    open_age(&mut s, 5);

    let pikes = slot(3, 2);
    let mission = pikes.mission(Faction::Switzerland);
    assert_eq!(mission.name, "Hire out the pikes");
    assert_eq!(
        mission.deeds,
        &[
            Deed::Veterans { level: 1, units: 1 },
            Deed::Abroad { units: 1, turns: 3 },
        ]
    );

    // Begin on the current turn with a level-1 veteran standing next to Lausanne.
    s.turn = 10;
    let seen = s.clone();
    let mut ev = Vec::new();
    apply_order(&mut s, &seen, P0, 3, 2, Some(lausanne), None, None, &mut ev);
    let vet = crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, at(6, 1));
    s.units.get_mut(&vet).unwrap().xp = data::PROMOTION_XP[0] as u32;

    // End of starting turn: Veterans is latched in counts[0], while mission waits for Abroad.
    update(&mut s, &mut ev);
    assert_eq!(status(&s, P0, pikes), Status::Active);
    let r = record(&s, P0, pikes).unwrap();
    assert_eq!(r.counts[0], 1);
    let d = progress(&s, P0, r, 0, mission.deeds[0], None);
    assert_eq!((d.have, d.need, d.done), (1, 1, true));

    // March the veteran far away onto partner land; Veterans stays done while Abroad counts up.
    s.units.get_mut(&vet).unwrap().pos = partner_tile;
    assert!(partner_tile.distance(at(7, 1)) > 1);
    for turn in 11..=12 {
        s.turn = turn;
        update(&mut s, &mut ev);
        assert_eq!(status(&s, P0, pikes), Status::Active);
        let r = record(&s, P0, pikes).unwrap();
        assert_eq!(r.counts[0], 1);
        let d = progress(&s, P0, r, 0, mission.deeds[0], None);
        assert_eq!((d.have, d.need, d.done), (1, 1, true));
    }

    // On the 3rd abroad turn, Abroad finishes and Hire out the pikes completes with no veterans
    // left near Lausanne.
    s.turn = 13;
    ev.clear();
    update(&mut s, &mut ev);
    assert_eq!(status(&s, P0, pikes), Status::Scored);
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::MissionCompleted {
            player: P0,
            chapter: 3,
            route: 2,
            ..
        }
    )));
}

#[test]
fn veterans_deed_resets_when_mission_moves_or_restarts() {
    let mut s = test_game(&[(Faction::Switzerland, 0), (Faction::Russia, 1)]);
    let _cap = found(&mut s, P0, at(1, 1));
    let city_a = found(&mut s, P0, at(7, 1));
    let city_b = found(&mut s, P0, at(7, 5));
    open_age(&mut s, 5);

    let pikes = slot(3, 2);
    let deed = pikes.mission(Faction::Switzerland).deeds[0];
    s.turn = 10;
    let seen = s.clone();
    let mut ev = Vec::new();
    apply_order(&mut s, &seen, P0, 3, 2, Some(city_a), None, None, &mut ev);
    let vet = crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, at(6, 1));
    s.units.get_mut(&vet).unwrap().xp = data::PROMOTION_XP[0] as u32;

    // Latch Veterans at city A, then move the veteran away.
    update(&mut s, &mut ev);
    s.units.get_mut(&vet).unwrap().pos = at(1, 1);
    let r = record(&s, P0, pikes).unwrap();
    assert!(progress(&s, P0, r, 0, deed, None).done);

    // Moving the mission to city B resets counts[0].
    s.turn = 11;
    let seen = s.clone();
    apply_order(&mut s, &seen, P0, 3, 2, Some(city_b), None, None, &mut ev);
    let r = record(&s, P0, pikes).unwrap();
    assert_eq!(r.counts[0], 0);
    let d = progress(&s, P0, r, 0, deed, None);
    assert_eq!((d.have, d.need, d.done), (0, 1, false));

    // Latch again at city B, move the veteran away, then stop and restart in city B.
    s.units.get_mut(&vet).unwrap().pos = at(6, 5);
    update(&mut s, &mut ev);
    s.units.get_mut(&vet).unwrap().pos = at(1, 1);
    assert!(progress(&s, P0, record(&s, P0, pikes).unwrap(), 0, deed, None).done);

    s.turn = 12;
    let seen = s.clone();
    apply_order(&mut s, &seen, P0, 3, 2, None, None, None, &mut ev);
    assert_eq!(status(&s, P0, pikes), Status::Available);
    let seen = s.clone();
    apply_order(&mut s, &seen, P0, 3, 2, Some(city_b), None, None, &mut ev);
    let r = record(&s, P0, pikes).unwrap();
    assert_eq!(r.counts[0], 0);
    let d = progress(&s, P0, r, 0, deed, None);
    assert_eq!((d.have, d.need, d.done), (0, 1, false));
}

#[test]
fn veterans_deed_for_two_units_sticks_only_once_both_stand_together() {
    let mut s = test_game(&[(Faction::Switzerland, 0), (Faction::Russia, 1)]);
    let _cap = found(&mut s, P0, at(1, 1));
    let city = found(&mut s, P0, at(6, 3));
    open_age(&mut s, 6);

    let civil_war = slot(4, 1);
    let deed = civil_war.mission(Faction::Switzerland).deeds[1];
    assert_eq!(deed, Deed::Veterans { level: 1, units: 2 });
    begin(&mut s, civil_war, city);
    // Exercise count/progress directly so Take does not need a rival target.
    let v1 = crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, at(5, 3));
    let v2 = crate::game::spawn_unit(&mut s, P0, UnitKind::Spearman, at(1, 1));
    s.units.get_mut(&v1).unwrap().xp = data::PROMOTION_XP[0] as u32;
    s.units.get_mut(&v2).unwrap().xp = data::PROMOTION_XP[0] as u32;

    let mission = civil_war.mission(Faction::Switzerland);
    let mut r = record(&s, P0, civil_war).unwrap().clone();

    // Only 1 of 2 veterans present: live progress is 1/2, not latched in counts.
    count(&s, P0, &mut r, mission, &[]);
    assert_eq!(r.counts[1], 0);
    assert_eq!(
        (
            progress(&s, P0, &r, 1, deed, None).have,
            progress(&s, P0, &r, 1, deed, None).done
        ),
        (1, false)
    );

    // When that veteran leaves, progress drops back to 0/2.
    s.units.get_mut(&v1).unwrap().pos = at(2, 1);
    count(&s, P0, &mut r, mission, &[]);
    assert_eq!(r.counts[1], 0);
    assert_eq!(
        (
            progress(&s, P0, &r, 1, deed, None).have,
            progress(&s, P0, &r, 1, deed, None).done
        ),
        (0, false)
    );

    // When 2 veterans stand in or next to the city together, counts latches at 2.
    s.units.get_mut(&v1).unwrap().pos = at(5, 3);
    s.units.get_mut(&v2).unwrap().pos = at(6, 3);
    count(&s, P0, &mut r, mission, &[]);
    assert_eq!(r.counts[1], 2);
    assert_eq!(
        (
            progress(&s, P0, &r, 1, deed, None).have,
            progress(&s, P0, &r, 1, deed, None).done
        ),
        (2, true)
    );

    // After both leave, the deed stays done.
    s.units.get_mut(&v1).unwrap().pos = at(1, 1);
    s.units.get_mut(&v2).unwrap().pos = at(2, 1);
    count(&s, P0, &mut r, mission, &[]);
    assert_eq!(r.counts[1], 2);
    let d = progress(&s, P0, &r, 1, deed, None);
    assert_eq!((d.have, d.need, d.done), (2, 2, true));
}

#[test]
fn mission_view_reports_negative_gift_balances_only_to_owner() {
    let (p2, p3) = (PlayerId(2), PlayerId(3));
    let mut s = test_game(&[
        (Faction::Switzerland, 0),
        (Faction::India, 1),
        (Faction::Athens, 0),
        (Faction::Egypt, 2),
    ]);
    let cap = found(&mut s, P0, at(4, 4));
    let gift_slot = Slot::all()
        .find(|x| {
            x.mission(Faction::Switzerland)
                .deeds
                .iter()
                .any(|d| matches!(d, Deed::Gift(_)))
        })
        .unwrap();
    let subsidy_slot = Slot::all()
        .find(|x| {
            x.mission(Faction::Switzerland)
                .deeds
                .iter()
                .any(|d| matches!(d, Deed::Subsidy(_)))
        })
        .unwrap();
    open_age(&mut s, gift_slot.age().max(subsidy_slot.age()));
    begin(&mut s, gift_slot, cap);

    let view_of = |state: &GameState, viewer: PlayerId, target: Slot| {
        crate::view::player_view(state, viewer)
            .missions
            .into_iter()
            .find(|m| m.player == P0 && (m.chapter, m.route) == (target.chapter, target.route))
            .unwrap()
    };

    // No negative balance yet: omitted from the serialized view.
    let mv = view_of(&s, P0, gift_slot);
    assert!(mv.gifts_back.is_empty());
    assert!(!serde_json::to_string(&mv).unwrap().contains("gifts_back"));

    // Positive balance for Egypt stays omitted; negative balance for India is exposed to the owner.
    let gift_mission = gift_slot.mission(Faction::Switzerland);
    let mut r = s.player(P0).missions[&gift_slot.key()].clone();
    count(
        &s,
        P0,
        &mut r,
        gift_mission,
        &[
            Event::GoldGiven {
                from: P0,
                to: p3,
                amount: 30,
            },
            Event::GoldGiven {
                from: P1,
                to: P0,
                amount: 19,
            },
        ],
    );
    s.player_mut(P0).missions.insert(gift_slot.key(), r);

    let owner_view = view_of(&s, P0, gift_slot);
    assert_eq!(owner_view.gifts_back, vec![(s.team_of(P1), 19)]);
    assert!(
        serde_json::to_string(&owner_view)
            .unwrap()
            .contains("gifts_back")
    );

    // Neither a rival nor a co-op teammate sees the owner's gift balances.
    for other in [P1, p2] {
        let other_view = view_of(&s, other, gift_slot);
        assert!(other_view.gifts_back.is_empty(), "viewer {other:?}");
        assert!(
            !serde_json::to_string(&other_view)
                .unwrap()
                .contains("gifts_back"),
            "viewer {other:?}"
        );
    }

    // Repaying the 19 Gold brings India's balance to 0 and omits the field again.
    let mut r = s.player(P0).missions[&gift_slot.key()].clone();
    count(
        &s,
        P0,
        &mut r,
        gift_mission,
        &[Event::GoldGiven {
            from: P0,
            to: P1,
            amount: 19,
        }],
    );
    s.player_mut(P0).missions.insert(gift_slot.key(), r);
    let cleared = view_of(&s, P0, gift_slot);
    assert!(cleared.gifts_back.is_empty());
    assert!(
        !serde_json::to_string(&cleared)
            .unwrap()
            .contains("gifts_back")
    );

    // A subsidy mission also tracks Gold received from rivals and reports negative balances to its owner.
    let cap2 = found(&mut s, P0, at(10, 10));
    begin(&mut s, subsidy_slot, cap2);
    let subsidy_mission = subsidy_slot.mission(Faction::Switzerland);
    let mut r = s.player(P0).missions[&subsidy_slot.key()].clone();
    count(
        &s,
        P0,
        &mut r,
        subsidy_mission,
        &[Event::GoldGiven {
            from: P1,
            to: P0,
            amount: 25,
        }],
    );
    s.player_mut(P0).missions.insert(subsidy_slot.key(), r);
    assert_eq!(
        view_of(&s, P0, subsidy_slot).gifts_back,
        vec![(s.team_of(P1), 25)]
    );
    assert!(view_of(&s, P1, subsidy_slot).gifts_back.is_empty());
}
