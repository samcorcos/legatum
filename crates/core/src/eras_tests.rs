//! The era overhaul's rules (`crate::eras`): the tech table, the strict gate, era entry,
//! diffusion, legacy saves, Railways, Walls levels and the research forecast.
use crate::eras;
use crate::events::Event;
use crate::experiments::RuleExperiments;
use crate::kind_set::KindSet;
use crate::rules::cities::{apply_city_orders, validate_city_order, validate_city_orders};
use crate::rules::test_support::{
    city, game, hex, join_by_road, know_eras_before, process_research, unit,
};
use crate::{combat, data, economy, player_view, rules, *};
use std::collections::{BTreeMap, BTreeSet};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

/// Standard and Industry (Beta), whose technology trees differ (#3784).
fn both_trees() -> [RuleExperiments; 2] {
    let standard = RuleExperiments::default();
    [
        standard,
        RuleExperiments {
            industry: true,
            ..standard
        },
    ]
}

/// What `tech` needs first: its prerequisites and foundation, and theirs.
fn all_needed(rules: RuleExperiments, tech: TechId) -> KindSet<TechId> {
    let mut path: KindSet<TechId> = eras::research_path(rules, &KindSet::new(), tech)
        .into_iter()
        .collect();
    path.remove(&tech);
    path
}

fn set_research(tech: TechId) -> Order {
    Order::SetResearch { tech }
}

fn queue(techs: &[TechId]) -> Order {
    Order::SetResearchQueue {
        techs: techs.to_vec(),
    }
}

/// Gives `player` every technology except `left_out` (a tech they are about to learn).
fn know_all_but(s: &mut GameState, player: PlayerId, left_out: &[TechId]) {
    s.player_mut(player)
        .techs
        .extend(TechId::ALL.into_iter().filter(|t| !left_out.contains(t)));
}

/// Makes `player` research `tech` and puts its whole cost in the bank, so the next
/// `process_research` completes it with `science` income this turn.
fn about_to_finish(s: &mut GameState, player: PlayerId, tech: TechId) {
    let cost = economy::tech_cost(s, player, tech).total;
    let p = s.player_mut(player);
    p.researching = Some(tech);
    p.research_queue = vec![tech];
    p.science_stored = cost;
    p.science_history = vec![0];
}

// ---------- the table ----------

#[test]
fn the_table_has_nine_named_eras_and_every_era_has_at_least_five_techs() {
    assert_eq!(eras::ERA_COUNT, 9);
    assert_eq!(eras::ERA_NAMES.len(), 9);
    assert_eq!(
        eras::ERA_NAMES,
        [
            "Ancient",
            "Classical",
            "Medieval",
            "Renaissance",
            "Industrial",
            "Machine Age",
            "Electronic Age",
            "Modern",
            "Future"
        ]
    );
    assert_eq!(
        eras::ERA_NAMES.iter().collect::<BTreeSet<_>>().len(),
        9,
        "era names are unique"
    );
    assert_eq!(eras::LAST_ERA, 8);
    let mut total = 0;
    for era in 0..eras::ERA_COUNT as u8 {
        let n = eras::era_techs(era).count();
        assert!(n >= 5, "era {era} has {n} techs");
        total += n;
        assert_eq!(eras::era_name(era), eras::ERA_NAMES[usize::from(era)]);
    }
    assert_eq!(total, TechId::ALL.len());
    assert_eq!(eras::TECHS.len(), TechId::ALL.len());
    // An out-of-range era reads as the last one rather than panicking.
    assert_eq!(eras::era_name(200), "Future");
}

#[test]
fn techs_follow_tech_id_order_with_unique_names() {
    let mut names = BTreeSet::new();
    let mut previous_era = 0;
    for (i, def) in eras::TECHS.iter().enumerate() {
        assert_eq!(def.id, TechId::ALL[i], "TECHS[{i}] must follow TechId::ALL");
        assert_eq!(def.id as usize, i);
        assert!(std::ptr::eq(
            eras::tech_def(Default::default(), def.id),
            def
        ));
        assert!(names.insert(def.name), "duplicate name {}", def.name);
        assert_eq!(data::tech_name(def.id), def.name);
        assert!(def.era >= previous_era, "eras run in order in the table");
        previous_era = def.era;
        assert_eq!(eras::era_of_tech(def.id), def.era);
        assert_eq!(data::tech_era(def.id), eras::era_name(def.era));
        assert_eq!(data::tech_stats(Default::default(), def.id).cost, def.cost);
        assert!(def.cost > 0);
    }
    assert!(
        TechId::ALL.windows(2).all(|w| w[0] < w[1]),
        "TechId derives its order from the declaration order"
    );
    // The era listing is the table filtered, in table order.
    for era in 0..eras::ERA_COUNT as u8 {
        let listed: Vec<_> = eras::era_techs(era).collect();
        let filtered: Vec<_> = TechId::ALL
            .into_iter()
            .filter(|t| eras::era_of_tech(*t) == era)
            .collect();
        assert_eq!(listed, filtered);
    }
}

#[test]
fn costs_rise_from_each_era_to_the_next() {
    for rules in both_trees() {
        let costs = |era| {
            eras::era_techs(era)
                .filter(move |t| eras::in_tree(rules, *t))
                .map(move |t| eras::tech_def(rules, t).cost)
        };
        for era in 1..eras::ERA_COUNT as u8 {
            assert!(
                costs(era).min() > costs(era - 1).max(),
                "industry {}: era {era} must cost more than era {}",
                rules.industry,
                era - 1
            );
        }
    }
}

#[test]
fn each_tree_leaves_out_exactly_the_techs_that_help_no_one_there() {
    for rules in both_trees() {
        for tech in TechId::ALL {
            let helps = Faction::ALL
                .into_iter()
                .any(|f| data::tech_has_benefit(rules, f, tech));
            assert_eq!(
                helps,
                eras::in_tree(rules, tech),
                "industry {}: {tech:?}",
                rules.industry
            );
            // A card never asks for a technology its own tree does not have.
            if eras::in_tree(rules, tech) {
                for p in eras::prerequisites(rules, tech) {
                    assert!(
                        eras::in_tree(rules, *p),
                        "industry {}: {tech:?} asks for {p:?}",
                        rules.industry
                    );
                }
            }
        }
    }
    let techs = |rules, era| {
        eras::era_techs(era)
            .filter(|t| eras::in_tree(rules, *t))
            .count()
    };
    let [standard, industry] = both_trees();
    let count = |rules| {
        (0..eras::ERA_COUNT as u8)
            .map(|e| techs(rules, e))
            .collect::<Vec<_>>()
    };
    assert_eq!(count(standard), [6, 6, 6, 5, 6, 6, 6, 5, 5]);
    assert_eq!(count(industry), [7, 6, 6, 6, 6, 7, 6, 5, 5]);
}

#[test]
fn chip_fab_is_a_standalone_industry_unlock_at_population_eight() {
    let item = ProductionItem::Building {
        building: BuildingKind::ChipFab,
    };
    let mut s = game(&[0]);
    let id = city(&mut s, 0, hex(2, 2), 8);
    s.player_mut(P0).techs.insert(TechId::Semiconductors);
    assert!(!economy::can_produce(&s, &s.cities[&id], item));
    assert!(
        crate::research::tech_unlocks(&s, P0)
            .iter()
            .all(|u| u.item != item)
    );

    s.setup.industry = true;
    s.setup.rule_experiments.industry = true;
    s.player_mut(P0).techs.remove(&TechId::Semiconductors);
    assert_eq!(
        economy::production_blocker(&s, &s.cities[&id], item, true).as_deref(),
        Some("Requires Semiconductors")
    );
    let unlock = crate::research::tech_unlocks(&s, P0)
        .into_iter()
        .find(|u| u.item == item)
        .unwrap();
    assert_eq!(unlock.tech, TechId::Semiconductors);
    assert_eq!(unlock.min_population, 8);
    assert_eq!(unlock.predecessor, None);
    assert_eq!(unlock.yields, Yields::ZERO);
    assert_eq!(data::item_cost(item), 400);

    s.player_mut(P0).techs.insert(TechId::Semiconductors);
    s.cities.get_mut(&id).unwrap().population = 7;
    assert!(!economy::can_produce(&s, &s.cities[&id], item));
    s.cities.get_mut(&id).unwrap().population = 8;
    assert!(economy::can_produce(&s, &s.cities[&id], item));
    economy::install_building(s.cities.get_mut(&id).unwrap(), BuildingKind::ChipFab);
    assert!(!economy::can_produce(&s, &s.cities[&id], item));
}

/// Industry (Beta) (user, 2026-12-28, #3784): a strategic resource, or the building that makes a
/// material, never shares a technology with a unit that uses it.
#[test]
fn industry_never_unlocks_a_unit_with_its_own_material() {
    use crate::industry::unit_costs;
    let [_, rules] = both_trees();
    for unit in UnitKind::ALL {
        let Some(tech) = data::unit_requires(rules, unit) else {
            continue;
        };
        for supply in unit_costs(rules, unit).into_iter().map(|c| c.kind) {
            let (makers, raws) = supply_chain(supply);
            for r in raws {
                assert_ne!(
                    crate::resources::revealed_by(rules, r),
                    Some(tech),
                    "{unit:?} shares {tech:?} with {r:?}"
                );
            }
            for b in makers {
                assert_ne!(
                    data::building_requires(rules, b),
                    Some(tech),
                    "{unit:?} shares {tech:?} with {b:?}"
                );
            }
        }
    }
}

/// The buildings that make an Industry (Beta) supply and the raw resources behind it, by the recipes.
fn supply_chain(supply: crate::industry::SupplyKind) -> (Vec<BuildingKind>, Vec<Resource>) {
    if let Some(raw) = supply.as_resource() {
        return (Vec::new(), vec![raw]);
    }
    let mut chain = (
        vec![crate::stockpile::works_that_make(supply)],
        Vec::<Resource>::new(),
    );
    for cost in crate::industry::recipe(supply).uses {
        let (makers, raws) = supply_chain(cost.kind);
        chain.0.extend(makers);
        chain.1.extend(raws);
    }
    chain
}

// ---------- the current era ----------

#[test]
fn current_era_matches_table_scan_for_tech_subsets() {
    let old_definition = |known: &KindSet<TechId>| {
        (0..=eras::LAST_ERA)
            .find(|era| eras::era_techs(*era).any(|tech| !known.contains(&tech)))
            .unwrap_or(eras::LAST_ERA)
    };
    for (index, tech) in TechId::ALL.into_iter().enumerate() {
        assert_eq!(
            eras::TECHS[index].id,
            tech,
            "table must follow TechId order"
        );
        if index > 0 {
            assert!(eras::TECHS[index - 1].era <= eras::TECHS[index].era);
        }
    }
    let mut subsets = vec![KindSet::new(), TechId::ALL.into_iter().collect()];
    let mut seed = 0x5eed_1234_9876_abcd_u64;
    for _ in 0..2_048 {
        let mut known = KindSet::new();
        for tech in TechId::ALL {
            // Fixed integer RNG: reproducible subsets, including gaps before later known techs.
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            if seed & 1 != 0 {
                known.insert(tech);
            }
        }
        subsets.push(known);
    }
    for known in subsets {
        assert_eq!(
            eras::current_era(&known),
            old_definition(&known),
            "{known:?}"
        );
    }
}

#[test]
fn current_era_is_the_first_era_with_an_unknown_tech() {
    let mut known = KindSet::new();
    assert_eq!(eras::current_era(&known), 0);
    // Later-era techs do not move an empire out of an era it has not finished.
    known.extend(eras::era_techs(3));
    assert_eq!(eras::current_era(&known), 0);
    known.clear();
    for era in 0..eras::ERA_COUNT as u8 {
        let last = eras::era_techs(era).last().unwrap();
        // One short of finishing the era: still in it.
        known.extend(eras::era_techs(era).filter(|t| *t != last));
        assert_eq!(eras::current_era(&known), era);
        known.insert(last);
    }
    // Everything known: the last era, never past it.
    assert_eq!(eras::current_era(&known), eras::LAST_ERA);
    assert!(eras::all_researched(&known));
    known.remove(&TechId::RecursiveAi);
    assert_eq!(eras::current_era(&known), eras::LAST_ERA);
    assert!(!eras::all_researched(&known));
    // A gap in an early era pulls the empire back to it.
    known.insert(TechId::RecursiveAi);
    known.remove(&TechId::Masonry);
    assert_eq!(eras::current_era(&known), 0);
}

#[test]
fn era_of_reads_the_players_techs_and_barbarians_are_ancient() {
    let mut s = game(&[0, 1]);
    assert_eq!((s.era_of(P0), eras::era_of(&s, P0)), (0, 0));
    know_eras_before(&mut s, P0, 3);
    assert_eq!(s.era_of(P0), 3);
    assert_eq!(s.era_of(P1), 0, "per empire");
    know_all_but(&mut s, P1, &[]);
    assert_eq!(s.era_of(P1), eras::LAST_ERA);
    assert_eq!(s.era_of(PlayerId::BARBARIAN), 0);
}

#[test]
fn researchable_means_unknown_and_in_the_current_era() {
    let mut s = game(&[0]);
    know_eras_before(&mut s, P0, 2);
    s.player_mut(P0).techs.insert(TechId::Feudalism);
    let p = s.player(P0);
    assert!(
        !eras::researchable(s.setup.rule_experiments, p, TechId::Feudalism),
        "known"
    );
    assert!(
        !eras::researchable(s.setup.rule_experiments, p, TechId::Masonry),
        "known and earlier"
    );
    assert!(eras::researchable(
        s.setup.rule_experiments,
        p,
        TechId::Machinery
    ));
    assert!(
        !eras::researchable(s.setup.rule_experiments, p, TechId::Gunpowder),
        "next era"
    );
    for tech in TechId::ALL {
        assert_eq!(
            economy::tech_available(&s, P0, tech),
            eras::researchable(s.setup.rule_experiments, p, tech)
        );
    }
}

// ---------- prerequisite branches and rolling two-era foundation ----------

#[test]
fn the_gate_offers_exactly_the_unknown_techs_of_the_current_era() {
    for era in 0..eras::ERA_COUNT as u8 {
        let mut s = game(&[0]);
        know_eras_before(&mut s, P0, era);
        let available: Vec<TechId> = TechId::ALL
            .into_iter()
            .filter(|t| economy::tech_available(&s, P0, *t))
            .collect();
        let expected: Vec<TechId> = TechId::ALL
            .into_iter()
            .filter(|t| {
                !s.player(P0).techs.contains(t)
                    && eras::prerequisites(s.setup.rule_experiments, *t)
                        .iter()
                        .all(|p| s.player(P0).techs.contains(p))
                    && eras::foundation_met(&s.player(P0).techs, *t)
            })
            .collect();
        assert_eq!(available, expected, "era {era}");
        assert!(!available.is_empty(), "era {era} must have open choices");
        for tech in &available {
            assert!(validate_city_order(&s, P0, &set_research(*tech)).is_ok());
            assert!(validate_city_order(&s, P0, &queue(&[*tech])).is_ok());
        }
        // Any permutation of currently-available techs is a legal queue.
        let mut reversed = available.clone();
        reversed.reverse();
        assert!(validate_city_order(&s, P0, &queue(&reversed)).is_ok());
    }
}

#[test]
fn set_research_and_queue_reject_other_eras_known_techs_and_duplicates() {
    let mut s = game(&[0, 1]);
    know_eras_before(&mut s, P0, 1);
    s.player_mut(P0).techs.insert(TechId::Mathematics);
    // Missing direct prereq, missing foundation era (Renaissance requires all Classical),
    // known tech, duplicates, and out-of-order queues.
    let bad: Vec<(Order, &str)> = vec![
        (set_research(TechId::Feudalism), "requires Code of Laws"),
        (set_research(TechId::Banking), "requires Code of Laws"),
        (set_research(TechId::Masonry), "already researched"),
        (set_research(TechId::Mathematics), "already researched"),
        (
            queue(&[TechId::Feudalism]),
            "requires Code of Laws queued before it",
        ),
        (queue(&[TechId::Masonry]), "already researched"),
        (
            queue(&[TechId::Engineering, TechId::Engineering]),
            "more than once",
        ),
        (
            queue(&[TechId::Engineering, TechId::Feudalism]),
            "requires Code of Laws queued before it",
        ),
        (
            queue(&[TechId::Mathematics, TechId::Engineering]),
            "already researched",
        ),
    ];
    for (order, expect) in bad {
        let message = validate_city_order(&s, P0, &order).unwrap_err();
        assert!(message.contains(expect), "{order:?}: {message}");
        // An invalid order changes nothing and reports one failure.
        let before = s.clone();
        let mut events = Vec::new();
        apply_city_orders(&mut s, P0, std::slice::from_ref(&order), &mut events);
        assert_eq!(s, before);
        assert!(matches!(
            events.as_slice(),
            [Event::OrderFailed { player: P0, .. }]
        ));
    }
    // Valid: CodeOfLaws unlocks Feudalism immediately under rolling two-era foundation
    // (all Ancient techs are known, so Classical need not be complete before Feudalism).
    let ok = queue(&[
        TechId::CodeOfLaws,
        TechId::Feudalism,
        TechId::Engineering,
        TechId::Philosophy,
        TechId::IronWorking,
    ]);
    assert!(validate_city_order(&s, P0, &ok).is_ok());
    apply_city_orders(&mut s, P0, &[ok], &mut Vec::new());
    assert_eq!(s.player(P0).researching, Some(TechId::CodeOfLaws));
    assert_eq!(
        s.player(P0).research_queue,
        [
            TechId::CodeOfLaws,
            TechId::Feudalism,
            TechId::Engineering,
            TechId::Philosophy,
            TechId::IronWorking,
        ]
    );
    // A batch with one bad order fails only that order.
    let orders = [
        set_research(TechId::Gunpowder),
        set_research(TechId::Engineering),
    ];
    assert_eq!(validate_city_orders(&s, P0, &orders).len(), 1);
    // The same tech is fine for an empire that is further along.
    know_eras_before(&mut s, P1, 3);
    assert!(validate_city_order(&s, P1, &set_research(TechId::Gunpowder)).is_ok());
    assert!(validate_city_order(&s, P1, &set_research(TechId::Engineering)).is_err());
}

#[test]
fn prerequisite_graph_is_acyclic_and_every_path_is_legal() {
    let empty = KindSet::new();
    for (rules, target) in both_trees()
        .into_iter()
        .flat_map(|rules| TechId::ALL.map(|t| (rules, t)))
    {
        let path = eras::research_path(rules, &empty, target);
        assert_eq!(path.last(), Some(&target), "{target:?} must end path");
        let unique: KindSet<TechId> = path.iter().copied().collect();
        assert_eq!(unique.len(), path.len(), "{target:?} path has duplicates");
        for i in 0..path.len() {
            assert_eq!(
                eras::queue_blocker(rules, &empty, &path, i),
                None,
                "{target:?} path illegal at index {i} ({:?})",
                path[i]
            );
        }
    }
}

#[test]
fn rolling_two_era_foundation_allows_early_classical_rush_and_gates_medieval() {
    use TechId::*;
    let mut s = game(&[0]);
    // Early Classical rush: Writing -> Philosophy is legal with other Ancient techs unknown.
    assert!(validate_city_order(&s, P0, &queue(&[Writing, Philosophy])).is_ok());
    assert!(validate_city_order(&s, P0, &set_research(Philosophy)).is_err());

    s.player_mut(P0).techs.insert(Writing);
    assert!(eras::researchable(
        s.setup.rule_experiments,
        s.player(P0),
        Philosophy
    ));
    assert_eq!(eras::current_era(&s.player(P0).techs), 0);

    // Know Writing, Irrigation, Philosophy, Mathematics, but NOT BronzeWorking/Masonry/Currency:
    // Education's direct prereqs are met, but its Ancient foundation (era 0) is NOT!
    s.player_mut(P0)
        .techs
        .extend([Irrigation, Philosophy, Mathematics]);
    assert!(!eras::researchable(
        s.setup.rule_experiments,
        s.player(P0),
        Education
    ));
    assert_eq!(
        eras::research_blocker(s.setup.rule_experiments, &s.player(P0).techs, Education),
        Some(eras::ResearchBlocker::MissingFoundation {
            foundation_era: 0,
            missing_era: 0,
        })
    );
    let err = validate_city_order(&s, P0, &set_research(Education)).unwrap_err();
    assert!(err.contains("finish the Ancient era first"), "{err}");

    // Education's research_path from scratch includes all Ancient techs + Philosophy + Mathematics
    // (and Iron Working, which Mathematics needs), without requiring Engineering or CodeOfLaws.
    let edu_path = eras::research_path(s.setup.rule_experiments, &KindSet::new(), Education);
    for ancient in eras::era_techs(0) {
        assert!(edu_path.contains(&ancient), "missing ancient {ancient:?}");
    }
    assert!(edu_path.contains(&Philosophy));
    assert!(edu_path.contains(&Mathematics));
    assert!(!edu_path.contains(&Engineering));
    assert!(edu_path.contains(&IronWorking));
    assert!(!edu_path.contains(&CodeOfLaws));
    assert_eq!(edu_path.last(), Some(&Education));

    // Completing the remaining Ancient techs opens Education immediately (Classical still unfinished).
    s.player_mut(P0)
        .techs
        .extend([BronzeWorking, Masonry, Sailing, Currency]);
    assert!(eras::researchable(
        s.setup.rule_experiments,
        s.player(P0),
        Education
    ));
}

#[test]
fn rolling_two_era_foundation_boundaries_across_all_eras() {
    // For every era E >= 2, check that foundation_era is Some(E - 2), and missing even one
    // technology from era E - 2 blocks a target in era E whose direct prerequisites are met.
    for era in 2..eras::ERA_COUNT as u8 {
        let target = eras::era_techs(era).next().unwrap();
        assert_eq!(eras::foundation_era(target), Some(era - 2));
        let mut known: KindSet<TechId> = TechId::ALL
            .into_iter()
            .filter(|t| eras::era_of_tech(*t) <= era - 2)
            .collect();
        // Add direct prereqs of target (and nothing else from E - 1).
        for &p in eras::prerequisites(Default::default(), target) {
            known.insert(p);
        }
        assert!(
            eras::researchable_with(Default::default(), &known, target),
            "era {era} target {target:?} should be researchable with E-2 complete and direct prereqs"
        );
        // Remove one tech from era E - 2 that isn't a direct prerequisite of target.
        if let Some(removed) = eras::era_techs(era - 2)
            .find(|t| !eras::prerequisites(Default::default(), target).contains(t))
        {
            known.remove(&removed);
            assert!(
                !eras::researchable_with(Default::default(), &known, target),
                "era {era} target {target:?} must be blocked when {removed:?} from era {} is missing",
                era - 2
            );
            assert_eq!(
                eras::research_blocker(Default::default(), &known, target),
                Some(eras::ResearchBlocker::MissingFoundation {
                    foundation_era: era - 2,
                    missing_era: era - 2,
                })
            );
        }
    }
}

#[test]
fn tech_option_exports_prerequisite_and_foundation_metadata_matching_contract() {
    use TechId::*;
    let mut setup = GameSetup::all_ai(2);
    setup.players[0].faction = Faction::Egypt; // Egypt skips BronzeWorking at turn 0.
    let s = new_game(&setup);
    let view = crate::view::player_view(&s, P0);

    // Egypt starts knowing BronzeWorking (skipped), so IronWorking is immediately researchable!
    let iron = view
        .research
        .catalog
        .iter()
        .find(|o| o.tech == IronWorking)
        .unwrap();
    assert_eq!(iron.prerequisites, vec![BronzeWorking]);
    assert!(iron.missing_prerequisites.is_empty());
    assert_eq!(iron.foundation_era, None);
    assert!(iron.missing_foundations.is_empty());
    assert!(iron.researchable);
    // Displayed era stays Ancient (0) despite skipped BronzeWorking.
    assert_eq!(view.research.era, 0);

    // Education (Medieval, era 2): foundation_era = Some(0), missing_foundations omits BronzeWorking.
    let edu = view
        .research
        .catalog
        .iter()
        .find(|o| o.tech == Education)
        .unwrap();
    assert_eq!(edu.prerequisites, vec![Philosophy, Mathematics]);
    assert_eq!(edu.missing_prerequisites, vec![Philosophy, Mathematics]);
    assert_eq!(edu.foundation_era, Some(0));
    assert!(!edu.missing_foundations.contains(&BronzeWorking));
    assert_eq!(
        edu.missing_foundations,
        vec![Irrigation, Masonry, Sailing, Currency, Writing]
    );
    assert!(!edu.researchable);

    // JSON round-trip preserves all four metadata fields.
    let json = serde_json::to_value(edu).unwrap();
    assert_eq!(json["foundation_era"], serde_json::json!(0));
    assert_eq!(
        json["prerequisites"],
        serde_json::json!(["Philosophy", "Mathematics"])
    );
    let roundtrip: crate::view::TechOption = serde_json::from_value(json).unwrap();
    assert_eq!(&roundtrip, edu);
}

// ---------- entering an era ----------

#[test]
fn finishing_the_last_tech_of_an_era_enters_the_next_that_turn() {
    let mut s = game(&[0, 1]);
    // P0 knows the Ancient era except Writing.
    s.player_mut(P0).techs.extend([
        TechId::Irrigation,
        TechId::BronzeWorking,
        TechId::Masonry,
        TechId::Sailing,
        TechId::Currency,
    ]);
    assert_eq!(s.era_of(P0), 0);
    about_to_finish(&mut s, P0, TechId::Writing);
    let mut events = Vec::new();
    process_research(&mut s, &mut events);
    // Writing was the last Ancient tech: P0 is in the Classical era this very turn.
    assert_eq!(s.era_of(P0), 1);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::EraEntered { .. }))
            .collect::<Vec<_>>(),
        [&Event::EraEntered {
            player: P0,
            era: 2,
            first: true
        }]
    );
    let finished = events
        .iter()
        .position(|e| {
            matches!(
                e,
                Event::TechResearched {
                    tech: TechId::Writing,
                    ..
                }
            )
        })
        .unwrap();
    let entered = events
        .iter()
        .position(|e| matches!(e, Event::EraEntered { .. }))
        .unwrap();
    assert!(finished < entered, "the era starts after its last tech");
    assert_eq!(s.era_firsts.get(&1), Some(&P0));
    assert_eq!(s.player(P0).researching, None, "a new plan is needed");
    assert!(s.player(P0).research_queue.is_empty());
    // And only the new era's unknown techs are researchable now.
    assert!(economy::tech_available(&s, P0, TechId::IronWorking));
    assert!(!economy::tech_available(&s, P0, TechId::Feudalism));
}

#[test]
fn only_the_first_empire_into_an_era_is_first() {
    let mut s = game(&[0, 1]);
    for p in [P0, P1] {
        know_eras_before(&mut s, p, 1);
        s.player_mut(p).techs.remove(&TechId::Writing);
        s.player_mut(p).techs.remove(&TechId::Masonry);
    }
    // P1 gets there first, on an earlier turn.
    s.player_mut(P1).techs.insert(TechId::Masonry);
    about_to_finish(&mut s, P1, TechId::Writing);
    let mut events = Vec::new();
    process_research(&mut s, &mut events);
    assert!(events.contains(&Event::EraEntered {
        player: P1,
        era: 2,
        first: true
    }));
    assert_eq!(s.era_firsts.get(&1), Some(&P1));
    // P0 follows later and is not first, and the record does not change.
    s.player_mut(P0).techs.insert(TechId::Masonry);
    about_to_finish(&mut s, P0, TechId::Writing);
    s.turn += 5;
    let mut events = Vec::new();
    process_research(&mut s, &mut events);
    assert!(events.contains(&Event::EraEntered {
        player: P0,
        era: 2,
        first: false
    }));
    assert_eq!(s.era_firsts.get(&1), Some(&P1));
    assert_eq!(s.era_firsts.len(), 1);
}

#[test]
fn two_empires_finishing_the_same_turn_resolve_in_id_order() {
    let mut s = game(&[0, 1, 2]);
    for p in [P0, P1, P2] {
        know_eras_before(&mut s, p, 1);
        s.player_mut(p).techs.remove(&TechId::Writing);
    }
    // P2 and P1 finish together; P0 does not finish.
    about_to_finish(&mut s, P2, TechId::Writing);
    about_to_finish(&mut s, P1, TechId::Writing);
    let mut events = Vec::new();
    process_research(&mut s, &mut events);
    let entered: Vec<(PlayerId, bool)> = events
        .iter()
        .filter_map(|e| match e {
            Event::EraEntered {
                player,
                era: 2,
                first,
            } => Some((*player, *first)),
            _ => None,
        })
        .collect();
    assert_eq!(
        entered,
        [(P1, true), (P2, false)],
        "research runs in id order"
    );
    assert_eq!(s.era_firsts.get(&1), Some(&P1));
    assert_eq!(s.era_of(P0), 0);
}

#[test]
fn finishing_a_tech_that_does_not_end_the_era_enters_nothing() {
    let mut s = game(&[0, 1]);
    about_to_finish(&mut s, P0, TechId::Irrigation);
    let mut events = Vec::new();
    process_research(&mut s, &mut events);
    assert!(s.player(P0).techs.contains(&TechId::Irrigation));
    assert!(!events.iter().any(|e| matches!(e, Event::EraEntered { .. })));
    assert!(s.era_firsts.is_empty());
    assert_eq!(s.era_of(P0), 0);
}

#[test]
fn learning_the_last_future_tech_stays_in_the_last_era() {
    let mut s = game(&[0, 1]);
    know_all_but(&mut s, P0, &[TechId::RecursiveAi]);
    s.era_firsts.insert(6, P1);
    let mut events = Vec::new();
    eras::learn(&mut s, P0, TechId::RecursiveAi, &mut events);
    assert_eq!(
        events,
        [Event::TechResearched {
            player: P0,
            tech: TechId::RecursiveAi
        }]
    );
    assert_eq!(s.era_of(P0), eras::LAST_ERA);
    assert!(eras::all_researched(&s.player(P0).techs));
}

#[test]
fn one_tech_can_open_several_eras_at_once() {
    // An empire holding every later tech (a free pick, a legacy save) and then learning the one
    // missing Ancient tech passes through every era in turn.
    let mut s = game(&[0, 1]);
    know_all_but(&mut s, P0, &[TechId::Writing]);
    s.era_firsts.insert(2, P1);
    let mut events = Vec::new();
    eras::learn(&mut s, P0, TechId::Writing, &mut events);
    let entered: Vec<(u8, bool)> = events
        .iter()
        .filter_map(|e| match e {
            Event::EraEntered {
                player: P0,
                era,
                first,
            } => Some((*era, *first)),
            _ => None,
        })
        .collect();
    assert_eq!(
        entered,
        [
            (2, true),
            (3, false),
            (4, true),
            (5, true),
            (6, true),
            (7, true),
            (8, true),
            (9, true)
        ]
    );
    assert_eq!(s.era_firsts.get(&2), Some(&P1), "an earlier first stands");
    assert_eq!(s.era_firsts.get(&7), Some(&P0));
}

#[test]
fn every_seats_view_shows_each_empires_era_and_the_research_view_the_firsts() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(2, 2), 3);
    city(&mut s, 1, hex(8, 6), 3);
    let eras_in = |s: &GameState, seat| {
        player_view(s, seat)
            .players
            .iter()
            .map(|p| p.era)
            .collect::<Vec<_>>()
    };
    assert_eq!(eras_in(&s, P0), [1, 1]);
    know_eras_before(&mut s, P1, 4);
    s.era_firsts.insert(4, P1);
    // Public: both seats see both empires' eras (`PlayerPublic.era` is 1-based, the research
    // view's `era` and `era_firsts` keys are 0-based).
    assert_eq!(eras_in(&s, P0), [1, 5]);
    assert_eq!(eras_in(&s, P1), [1, 5]);
    let v0 = player_view(&s, P0);
    assert_eq!(v0.research.era, 0);
    assert_eq!(v0.research.era_name, "Ancient");
    assert_eq!(v0.research.era_firsts, [(4, P1)]);
    let v1 = player_view(&s, P1);
    assert_eq!(
        (v1.research.era, v1.research.era_name.as_str()),
        (4, "Industrial")
    );
    assert_eq!((v1.research.era_total, v1.research.era_known), (6, 0));
    // The era survives the wire format.
    let json = serde_json::to_string(&v0.players[1]).unwrap();
    assert!(json.contains("\"era\":5"), "{json}");
}

#[test]
fn era_state_round_trips_through_a_save() {
    let mut s = game(&[0, 1]);
    know_eras_before(&mut s, P0, 2);
    s.era_firsts.insert(1, P0);
    s.era_firsts.insert(2, P0);
    let json = serde_json::to_string(&s).unwrap();
    let loaded: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded, s);
    assert_eq!(loaded.hash(), s.hash());
}

// ---------- diffusion ----------

#[test]
fn diffusion_is_twenty_percent_per_other_empire_up_to_half() {
    assert_eq!(data::TECH_DIFFUSION_PER_EMPIRE, 20);
    assert_eq!(data::TECH_DIFFUSION_MAX, 50);
    let mut s = game(&[0, 1, 2, 3, 4, 5, 6, 7]);
    join_by_road(&mut s);
    let tech = TechId::Writing;
    let base = data::tech_stats(s.setup.rule_experiments, tech).cost;
    // Knowing it oneself discounts nothing; each other empire takes 20% off.
    s.player_mut(P0).techs.insert(tech);
    assert_eq!(economy::tech_cost(&s, P0, tech).total, base);
    for n in 1..=7u8 {
        s.player_mut(PlayerId(n)).techs.insert(tech);
        let percent = (20 * i32::from(n)).min(50);
        let quote = economy::tech_cost(&s, P0, tech);
        assert_eq!(quote.total, base * (100 - percent) / 100, "{n} others");
        assert_eq!(quote.parts[0], ("Listed cost".into(), base));
        let label = match n {
            1 => "Tech diffusion (1 empire joined by road knows it)".into(),
            n => format!("Tech diffusion ({n} empires joined by road know it)"),
        };
        assert_eq!(quote.parts[1].0, label);
    }
    assert_eq!(economy::tech_known_by(&s, P0, tech), 7);
}

#[test]
fn diffusion_ignores_eliminated_empires() {
    let mut s = game(&[0, 1, 2]);
    join_by_road(&mut s);
    let tech = TechId::Currency;
    let base = data::tech_stats(s.setup.rule_experiments, tech).cost;
    s.player_mut(P1).techs.insert(tech);
    s.player_mut(P2).techs.insert(tech);
    assert_eq!(economy::tech_cost(&s, P0, tech).total, base * 60 / 100);
    s.player_mut(P2).alive = false;
    assert_eq!(economy::tech_cost(&s, P0, tech).total, base * 80 / 100);
}

#[test]
fn byzantium_library_keeps_ordinary_diffusion() {
    let mut s = game(&[0, 1]);
    s.player_mut(P0).faction = Faction::Byzantium;
    let home = city(&mut s, 0, hex(2, 2), 3);
    join_by_road(&mut s);
    let tech = TechId::Writing;
    s.player_mut(P1).techs.insert(tech);
    let before = economy::tech_cost(&s, P0, tech);
    s.cities.get_mut(&home).unwrap().buildings = [BuildingKind::Library].into();
    let after = economy::tech_cost(&s, P0, tech);
    assert_eq!(before, after);
    assert_eq!(after.parts.len(), 2);
    assert_eq!(
        data::building_name_for(Faction::Byzantium, BuildingKind::Library),
        "Library"
    );
}

#[test]
fn every_legacy_tech_name_loads_as_its_nearest_new_tech() {
    // (old name, the technology it loads as)
    let legacy: [(&str, TechId); 32] = [
        ("SoilReclamation", TechId::Irrigation),
        ("Fabrication", TechId::BronzeWorking),
        ("Fortification", TechId::Masonry),
        ("Exchange", TechId::Currency),
        ("SignalTheory", TechId::Writing),
        ("Ballistics", TechId::Feudalism),
        ("DeepSurvey", TechId::Philosophy),
        ("CivicNetworks", TechId::CodeOfLaws),
        ("RelayRestoration", TechId::Philosophy),
        ("SalvageProtocols", TechId::Irrigation),
        ("IntensiveCultivation", TechId::CropRotation),
        ("MachineTools", TechId::IronWorking),
        ("PublicAdministration", TechId::CodeOfLaws),
        ("DiplomaticProtocols", TechId::CodeOfLaws),
        ("FieldLogistics", TechId::Engineering),
        ("Academies", TechId::Education),
        ("CommercialLaw", TechId::Banking),
        ("ClosedHabitats", TechId::CropRotation),
        ("IndustrialAutomation", TechId::Industrialization),
        ("FederatedMarkets", TechId::Banking),
        ("ResearchNetworks", TechId::PrintingPress),
        ("MutualDefense", TechId::Feudalism),
        ("CombinedArms", TechId::Machinery),
        ("SiegeEngineering", TechId::Mathematics),
        ("RecoveredPower", TechId::Electricity),
        ("NutrientSynthesis", TechId::CropRotation),
        ("PrecisionIndustry", TechId::Industrialization),
        ("PredictiveComputation", TechId::Electricity),
        ("StrategicLogistics", TechId::MilitaryEngineering),
        ("PoweredArmor", TechId::Gunpowder),
        ("PlanetaryAccord", TechId::Banking),
        ("LegacyIntegration", TechId::PrintingPress),
    ];
    for (old, new) in legacy {
        assert_eq!(TechId::from_name(old), Some(new), "{old}");
        let parsed: TechId = serde_json::from_str(&format!("\"{old}\"")).unwrap();
        assert_eq!(parsed, new, "{old} through serde");
        // A mapped technology remains legal in recorded tapes.
        assert!(TechId::ALL.contains(&new));
    }
    assert_eq!(
        legacy
            .iter()
            .map(|(old, _)| *old)
            .collect::<BTreeSet<_>>()
            .len(),
        32,
        "the 32 retired names are all distinct"
    );
}

#[test]
fn current_tech_names_round_trip_and_unknown_names_are_rejected() {
    for tech in TechId::ALL {
        let json = serde_json::to_string(&tech).unwrap();
        let name = json.trim_matches('"');
        assert_eq!(TechId::from_name(name), Some(tech), "{name}");
        assert_eq!(serde_json::from_str::<TechId>(&json).unwrap(), tech);
    }
    // Cannonry is displayed "Ballistics", but the wire name "Ballistics" is the old Pikeman tech.
    assert_eq!(data::tech_name(TechId::Cannonry), "Ballistics");
    assert_eq!(
        serde_json::to_string(&TechId::Cannonry).unwrap(),
        "\"Cannonry\""
    );
    assert_eq!(TechId::from_name("Ballistics"), Some(TechId::Feudalism));
    for bad in [
        "",
        "Nonexistent",
        "irrigation",
        "Irrigation ",
        "DELETED_SalvageProtocols",
    ] {
        assert_eq!(TechId::from_name(bad), None, "{bad:?}");
        let err = serde_json::from_str::<TechId>(&format!("\"{bad}\"")).unwrap_err();
        assert!(err.to_string().contains("unknown technology"), "{err}");
    }
    assert!(serde_json::from_str::<TechId>("7").is_err());
    // A whole save naming an unknown tech does not load.
    let s = game(&[0, 1]);
    let mut saved = serde_json::to_value(&s).unwrap();
    saved["players"][0]["techs"] = serde_json::json!(["Teleportation"]);
    assert!(serde_json::from_value::<GameState>(saved).is_err());
}

#[test]
fn legacy_building_names_load_as_their_replacements() {
    assert_eq!(
        serde_json::from_str::<BuildingKind>("\"Citadel\"").unwrap(),
        BuildingKind::Castle
    );
    assert_eq!(
        serde_json::from_str::<BuildingKind>("\"Arcology\"").unwrap(),
        BuildingKind::Mill
    );
    assert_eq!(
        serde_json::from_str::<BuildingKind>("\"Monument\"").unwrap(),
        BuildingKind::RiceStorehouse
    );
    assert!(serde_json::from_str::<BuildingKind>("\"Ziggurat\"").is_err());
    // New saves write the new names.
    assert_eq!(
        serde_json::to_string(&BuildingKind::Castle).unwrap(),
        "\"Castle\""
    );
    assert_eq!(
        serde_json::to_string(&BuildingKind::StarFort).unwrap(),
        "\"StarFort\""
    );
    for kind in BuildingKind::ALL {
        let json = serde_json::to_string(&kind).unwrap();
        assert_eq!(serde_json::from_str::<BuildingKind>(&json).unwrap(), kind);
    }
    // Inside a city of an old save.
    let mut s = game(&[0, 1]);
    let id = city(&mut s, 0, hex(3, 3), 4);
    let mut saved = serde_json::to_value(&s).unwrap();
    saved["cities"][id.0.to_string()]["buildings"] = serde_json::json!(["Citadel", "Arcology"]);
    let loaded: GameState = serde_json::from_value(saved).unwrap();
    assert_eq!(
        loaded.cities[&id].buildings,
        KindSet::from([BuildingKind::Castle, BuildingKind::Mill])
    );
    assert_eq!(data::fort_tier(&loaded.cities[&id].buildings), 1);
}

/// The 2026-11-22 rename (rules 52): every identifier became the PascalCase of its display name.
/// Records written before it (tapes, archived games, fixtures, rules-49 states read by
/// `upgrade_from_49`) name the old identifiers, which load through `#[serde(alias)]`.
#[test]
fn identifiers_renamed_in_rules_52_load_from_their_old_names() {
    let units = [
        ("Soldier", UnitKind::Spearman),
        ("Ranger", UnitKind::Archer),
        ("Trooper", UnitKind::Pikeman),
        ("Marksman", UnitKind::Crossbowman),
        ("AssaultTrooper", UnitKind::Musketman),
        ("Heir", UnitKind::HeirToTheThrone),
        ("Drone", UnitKind::CombatDrone),
        ("Landship", UnitKind::EarlyTank),
    ];
    let buildings = [
        ("BroodHall", BuildingKind::RiceStorehouse),
        ("Laboratory", BuildingKind::Library),
        ("RelayUplink", BuildingKind::GreatLibrary),
        ("IterReactor", BuildingKind::Fab18),
        ("Hydroponics", BuildingKind::Mill),
        ("MachineShop", BuildingKind::Forge),
        ("WarShrine", BuildingKind::Agoge),
        ("College", BuildingKind::University),
        ("Clearinghouse", BuildingKind::Bank),
        ("Autoworks", BuildingKind::Factory),
        ("PlanetaryFoundry", BuildingKind::SuezCanal),
        ("WorldExchange", BuildingKind::VenetianArsenal),
        ("InferenceCore", BuildingKind::ResearchLab),
        ("CourierHall", BuildingKind::YamRelayStation),
    ];
    let pascal = |name: &str| -> String {
        name.split([' ', '-', '–'])
            .map(|word| {
                let mut letters = word.chars();
                let first = letters.next().map(|c| c.to_ascii_uppercase());
                first
                    .into_iter()
                    .chain(letters.map(|c| c.to_ascii_lowercase()))
                    .collect::<String>()
            })
            .collect()
    };
    for (old, kind) in units {
        let quoted = format!("\"{old}\"");
        assert_eq!(serde_json::from_str::<UnitKind>(&quoted).unwrap(), kind);
        // The old name also loads as a map key and inside an order's production item.
        let map: BTreeMap<UnitKind, u8> =
            serde_json::from_str(&format!("{{\"{old}\":1}}")).unwrap();
        assert_eq!(map, BTreeMap::from([(kind, 1)]));
        let item: ProductionItem =
            serde_json::from_str(&format!("{{\"kind\":\"Unit\",\"unit\":\"{old}\"}}")).unwrap();
        assert_eq!(item, ProductionItem::Unit { unit: kind });
        // The engine writes only the new name, which is the display name in PascalCase.
        let written = serde_json::to_string(&kind).unwrap();
        assert_ne!(written, quoted);
        assert_eq!(written, format!("\"{}\"", pascal(data::unit_name(kind))));
    }
    for (old, kind) in buildings {
        let quoted = format!("\"{old}\"");
        assert_eq!(serde_json::from_str::<BuildingKind>(&quoted).unwrap(), kind);
        let set: KindSet<BuildingKind> = serde_json::from_str(&format!("[{quoted}]")).unwrap();
        assert_eq!(set, KindSet::from([kind]));
        let written = serde_json::to_string(&kind).unwrap();
        assert_ne!(written, quoted);
        // The Library of Alexandria keeps the identifier `GreatLibrary` (rules 83): its painting and
        // film are keyed by it.
        let expected = if kind == BuildingKind::GreatLibrary {
            "GreatLibrary".to_string()
        } else {
            pascal(data::building_name(kind))
        };
        assert_eq!(written, format!("\"{expected}\""));
    }
    assert_eq!(
        serde_json::from_str::<ImprovementKind>("\"SaltpeterWorks\"").unwrap(),
        ImprovementKind::SaltpetreWorks
    );
    assert_eq!(
        serde_json::to_string(&ImprovementKind::SaltpetreWorks).unwrap(),
        "\"SaltpetreWorks\""
    );
    // Every unit and building identifier is its display name in PascalCase, so a new kind
    // cannot bring back a second vocabulary.
    for kind in UnitKind::ALL {
        assert_eq!(format!("{kind:?}"), pascal(data::unit_name(kind)));
    }
    for kind in BuildingKind::ALL {
        if kind == BuildingKind::GreatLibrary {
            continue; // the Library of Alexandria keeps `GreatLibrary` (see above)
        }
        assert_eq!(format!("{kind:?}"), pascal(data::building_name(kind)));
    }
    // The order of the variants did not move: derived `Ord` and every `ALL` index follow it.
    assert_eq!(UnitKind::ALL[2], UnitKind::Spearman);
    assert_eq!(UnitKind::ALL[30], UnitKind::EarlyTank);
    assert_eq!(BuildingKind::ALL[0], BuildingKind::RiceStorehouse);
    assert_eq!(BuildingKind::ALL[21], BuildingKind::YamRelayStation);
    assert!(UnitKind::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(BuildingKind::ALL.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn buildings_have_historical_display_names() {
    for (kind, name) in [
        (BuildingKind::Library, "Library"),
        (BuildingKind::University, "University"),
        (BuildingKind::Bank, "Bank"),
        (BuildingKind::Mill, "Mill"),
        (BuildingKind::Forge, "Forge"),
        (BuildingKind::Factory, "Factory"),
        (BuildingKind::ResearchLab, "Research Lab"),
        (BuildingKind::MaribDam, "Marib Dam"),
        (BuildingKind::GreatLibrary, "Library of Alexandria"),
        (BuildingKind::GrandCanal, "Grand Canal"),
        (BuildingKind::VenetianArsenal, "Venetian Arsenal"),
        (BuildingKind::SuezCanal, "Suez Canal"),
        (
            BuildingKind::HighlandParkFordPlant,
            "Highland Park Ford Plant",
        ),
        (BuildingKind::BletchleyPark, "Bletchley Park"),
        (BuildingKind::KennedySpaceCenter, "Kennedy Space Center"),
        (BuildingKind::Fab18, "Fab 18"),
        (BuildingKind::UpgradeWalls, "Upgrade Walls"),
    ] {
        assert_eq!(data::building_name(kind), name);
    }
    let names: BTreeSet<_> = BuildingKind::ALL
        .iter()
        .map(|k| data::building_name(*k))
        .collect();
    assert_eq!(
        names.len(),
        BuildingKind::ALL.len(),
        "display names are unique"
    );
}

// ---------- what techs unlock ----------

#[test]
fn the_buildings_and_their_unlock_techs_follow_the_new_tree() {
    use BuildingKind as B;
    for (building, tech) in [
        (B::Workshop, TechId::BronzeWorking),
        (B::Market, TechId::Currency),
        (B::Library, TechId::Writing),
        (B::Walls, TechId::Masonry),
        (B::Roadworks, TechId::Engineering),
        (B::Forge, TechId::IronWorking),
        (B::GreatLibrary, TechId::Philosophy),
        (B::MaribDam, TechId::Masonry),
        (B::GrandCanal, TechId::Guilds),
        (B::VenetianArsenal, TechId::MilitaryEngineering),
        (B::SuezCanal, TechId::SteamPower),
        (B::HighlandParkFordPlant, TechId::AssemblyLine),
        (B::BletchleyPark, TechId::Electronics),
        (B::KennedySpaceCenter, TechId::GuidedMissiles),
        (B::Fab18, TechId::Robotics),
        (B::Agoge, TechId::Chivalry),
        (B::University, TechId::Education),
        (B::Mill, TechId::Feudalism),
        (B::Bank, TechId::Banking),
        (B::Factory, TechId::Industrialization),
        (B::StockExchange, TechId::Electricity),
        (B::ResearchLab, TechId::Electronics),
    ] {
        assert_eq!(
            data::building_stats(building).requires,
            Some(tech),
            "{building:?}"
        );
    }
    assert_eq!(data::building_stats(B::Granary).requires, None);
    assert_eq!(data::building_stats(B::UpgradeWalls).requires, None);
    for (unit, tech) in [
        (UnitKind::Pikeman, TechId::Feudalism),
        (UnitKind::Crossbowman, TechId::Machinery),
        (UnitKind::Musketman, TechId::Gunpowder),
        (UnitKind::TrenchInfantry, TechId::ReplaceableParts),
        (UnitKind::EarlyTank, TechId::Combustion),
        (UnitKind::Howitzer, TechId::Steel),
        (UnitKind::Biplane, TechId::Flight),
        (UnitKind::Infantry, TechId::MassMobilisation),
        (UnitKind::Artillery, TechId::Rocketry),
        (UnitKind::Tank, TechId::ArmouredWarfare),
        (UnitKind::Fighter, TechId::AirPower),
        (UnitKind::Bomber, TechId::AirPower),
    ] {
        assert_eq!(data::unit_stats(unit).requires, Some(tech), "{unit:?}");
    }
}

#[test]
fn printing_press_and_the_future_techs_add_their_city_effects() {
    let mut s = game(&[0, 1]);
    s.player_mut(P0).faction = Faction::Switzerland;
    let id = city(&mut s, 0, hex(3, 3), 4);
    let science = |s: &GameState| economy::city_yields(s, &s.cities[&id]).total.science;
    let production = |s: &GameState| economy::city_yields(s, &s.cities[&id]).total.production;
    s.cities.get_mut(&id).unwrap().buildings = [BuildingKind::Library].into();
    let base = science(&s);
    // Printing Press adds Science to the Library family; Recursive AI boosts Production.
    s.player_mut(P0).techs.insert(TechId::PrintingPress);
    assert_eq!(science(&s), base + 1);
    s.player_mut(P0).techs.insert(TechId::RecursiveAi);
    assert_eq!(science(&s), base + 1);
    // The Printing Press bonus rides with the Library family through a University.
    s.cities.get_mut(&id).unwrap().buildings = [BuildingKind::University].into();
    let with_university = science(&s);
    s.player_mut(P0).techs.remove(&TechId::PrintingPress);
    s.player_mut(P0).techs.remove(&TechId::RecursiveAi);
    assert_eq!(with_university, science(&s) + 1);
    // Stealth Technology unlocks aircraft, with no Science bonus.
    s.cities.get_mut(&id).unwrap().buildings = [BuildingKind::ResearchLab].into();
    let lab = science(&s);
    s.player_mut(P0).techs.insert(TechId::StealthTechnology);
    assert_eq!(science(&s), lab);
    // Fusion Power helps every city; Recursive AI adds its percentage after that flat bonus.
    s.cities.get_mut(&id).unwrap().buildings.clear();
    let bare = (science(&s), production(&s));
    s.player_mut(P0).techs.extend([
        TechId::FusionPower,
        TechId::StealthTechnology,
        TechId::RecursiveAi,
    ]);
    assert_eq!(
        (science(&s), production(&s)),
        (
            bare.0,
            bare.1
                + 5
                + (bare.1 + 5) * crate::recursive_ai::percent(s.setup.rule_experiments, true, 0)
                    / 100
        )
    );
}

#[test]
fn future_names_load_from_old_saves() {
    assert_eq!(
        TechId::from_name("QuantumComputing"),
        Some(TechId::StealthTechnology)
    );
    assert_eq!(
        serde_json::from_str::<UnitKind>("\"HumanoidRobot\"").unwrap(),
        UnitKind::HunterKiller
    );
}

#[test]
fn recursive_ai_reveals_public_map_but_not_enemy_units() {
    let mut s = game(&[0, 1]);
    let enemy = city(&mut s, 1, hex(8, 6), 3);
    let i = s.map.index(s.cities[&enemy].pos).unwrap();
    assert!(!s.player(P0).explored.get(i));
    eras::learn(&mut s, P0, TechId::RecursiveAi, &mut Vec::new());
    assert!(s.player(P0).explored.get(i));
    assert_eq!(
        s.player(P0).tile_memory[i]
            .as_ref()
            .unwrap()
            .city
            .as_ref()
            .unwrap()
            .id,
        enemy
    );
    assert!(!crate::visibility::visible_tiles(&s, s.team_of(P0)).get(i));
}

#[test]
fn earlier_tech_effects_change_city_yields_and_unit_costs() {
    let mut s = game(&[0, 1]);
    let id = city(&mut s, 0, hex(3, 3), 3);
    let yields = |s: &GameState| economy::city_yields(s, &s.cities[&id]).total;
    let before = yields(&s);
    s.player_mut(P0).techs.insert(TechId::Philosophy);
    assert_eq!(yields(&s).science, before.science + 1);
    s.cities.get_mut(&id).unwrap().buildings = [
        BuildingKind::Granary,
        BuildingKind::Workshop,
        BuildingKind::Market,
    ]
    .into();
    let before = yields(&s);
    s.player_mut(P0)
        .techs
        .extend([TechId::CropRotation, TechId::Guilds, TechId::PrintingPress]);
    let after = yields(&s);
    assert_eq!(after.food, before.food + 1);
    assert_eq!(after.production, before.production + 1);
    assert_eq!(after.gold, before.gold + 1);
    s.player_mut(P0).techs.insert(TechId::FusionPower);
    s.cities
        .get_mut(&id)
        .unwrap()
        .buildings
        .insert(BuildingKind::Factory);
    let factory = yields(&s).production;
    s.player_mut(P0).techs.insert(TechId::AssemblyLine);
    assert_eq!(yields(&s).production, factory + 2);
    let spearman = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let cost = economy::production_cost(&s, P0, spearman);
    let settler = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    let civilian_cost = economy::production_cost(&s, P0, settler);
    s.player_mut(P0).techs.insert(TechId::MilitaryScience);
    assert_eq!(economy::production_cost(&s, P0, spearman), cost * 90 / 100);
    assert_eq!(
        economy::production_cost(&s, P0, settler),
        civilian_cost * 90 / 100
    );
    let fighter = ProductionItem::Unit {
        unit: UnitKind::Fighter,
    };
    let air_cost = economy::production_cost(&s, P0, fighter);
    s.player_mut(P0).techs.remove(&TechId::MilitaryScience);
    assert_eq!(economy::production_cost(&s, P0, fighter), air_cost);
}

#[test]
fn improvement_steps_follow_their_techs() {
    let knows = |known: &[TechId], resource: Resource| {
        crate::improvements::resource_yields(Default::default(), resource, |tech| {
            known.contains(&tech)
        })
    };
    assert_eq!(knows(&[], Resource::Stone).production, 2);
    assert_eq!(knows(&[TechId::Masonry], Resource::Stone).production, 3);
    assert_eq!(knows(&[TechId::IronWorking], Resource::Stone).production, 2);
    let iron = [TechId::IronWorking];
    assert_eq!(
        knows(&iron, Resource::Iron).production + 1,
        knows(&[TechId::IronWorking, TechId::SteamPower], Resource::Iron).production
    );
    // Combustion reveals Oil and upgrades its well in one step: hidden, then the +1 Gold step.
    assert_eq!(knows(&[], Resource::Oil), crate::Yields::ZERO);
    assert_eq!(
        knows(&[TechId::Combustion], Resource::Oil).gold,
        crate::resources::stats(Resource::Oil).bonus.gold + 1
    );
}

#[test]
fn retired_wonders_load_as_their_eras_new_wonder() {
    // Rules 83 (the roster approved in #499): archived states and tapes still decode.
    for (old, kind) in [
        ("Pyramids", BuildingKind::MaribDam),
        ("HagiaSophia", BuildingKind::GrandCanal),
        ("GrandBazaar", BuildingKind::VenetianArsenal),
        ("RoyalArsenal", BuildingKind::SuezCanal),
        ("EiffelTower", BuildingKind::HighlandParkFordPlant),
        ("IterFusionReactor", BuildingKind::Fab18),
    ] {
        assert_eq!(
            serde_json::from_str::<BuildingKind>(&format!("\"{old}\"")).unwrap(),
            kind
        );
    }
}

#[test]
fn one_world_wonder_per_era_in_era_order() {
    for (era, wonder) in data::GREAT_WORKS.into_iter().enumerate() {
        let tech = data::building_stats(wonder).requires.unwrap();
        assert_eq!(
            usize::from(crate::eras::era_of_tech(tech)),
            era,
            "{wonder:?}"
        );
    }
    assert_eq!(data::GREAT_WORKS.len(), crate::eras::ERA_COUNT);
}

#[test]
fn no_world_wonder_shares_a_resource_reveal() {
    for rules in both_trees() {
        for wonder in data::GREAT_WORKS {
            let tech = data::building_requires(rules, wonder).unwrap();
            assert!(
                Resource::ALL
                    .into_iter()
                    .all(|r| crate::resources::revealed_by(rules, r) != Some(tech)),
                "{wonder:?} shares {tech:?} with a resource reveal"
            );
        }
    }
}

#[test]
fn completed_research_converts_science_at_each_chosen_destination() {
    let mut s = game(&[0, 1]);
    let id = city(&mut s, 0, hex(3, 3), 3);
    s.player_mut(P0).techs.extend(TechId::ALL);
    let base = economy::city_yields(&s, &s.cities[&id]).total;
    let gold = economy::player_income(&s, P0).gold;
    assert!(gold.parts.iter().any(|(label, amount)| {
        label.starts_with("Research after the last technology") && *amount == base.science / 2
    }));
    s.player_mut(P0).science_conversion = ScienceConversion::Food;
    assert_eq!(
        economy::city_yields(&s, &s.cities[&id]).total.food,
        base.food + base.science / 2
    );
    assert!(
        !economy::player_income(&s, P0)
            .gold
            .parts
            .iter()
            .any(|(label, _)| label.starts_with("Research after the last technology"))
    );
    s.player_mut(P0).science_conversion = ScienceConversion::Production;
    assert_eq!(
        economy::city_yields(&s, &s.cities[&id]).total.production,
        base.production + base.science / 2
    );
    let order = Order::SetScienceConversion {
        to: ScienceConversion::Gold,
    };
    assert!(validate_city_order(&s, P0, &order).is_ok());
}

#[test]
fn cached_city_view_changes_when_science_conversion_changes() {
    let mut s = game(&[0, 1]);
    let id = city(&mut s, 0, hex(3, 3), 3);
    s.player_mut(P0).techs.extend(TechId::ALL);
    let mut cache = crate::yields_cache::ViewCache::default();
    let city_yields = |s: &GameState, cache: &mut crate::yields_cache::ViewCache| {
        let public = crate::view::public_view(s);
        crate::view::player_view_cached(s, P0, &public, crate::view::ViewDetail::Full, cache)
            .cities
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .detail
            .as_ref()
            .unwrap()
            .yields
            .total
    };
    let gold = city_yields(&s, &mut cache);
    s.player_mut(P0).science_conversion = ScienceConversion::Production;
    let production = city_yields(&s, &mut cache);
    assert_eq!(
        production,
        city_yields(&s, &mut crate::yields_cache::ViewCache::default())
    );
    assert!(production.production > gold.production);
    s.player_mut(P0).science_conversion = ScienceConversion::Food;
    let food = city_yields(&s, &mut cache);
    assert_eq!(
        food,
        city_yields(&s, &mut crate::yields_cache::ViewCache::default())
    );
    assert!(food.food > gold.food);
    s.player_mut(P0).science_conversion = ScienceConversion::Gold;
    assert_eq!(city_yields(&s, &mut cache), gold);
}

#[test]
fn irrigation_gives_a_food() {
    let mut s = game(&[0, 1]);
    let id = city(&mut s, 0, hex(3, 3), 3);
    let food = |s: &GameState| economy::city_yields(s, &s.cities[&id]).total.food;
    let before = food(&s);
    s.player_mut(P0).techs.insert(TechId::Irrigation);
    assert_eq!(food(&s), before + data::IRRIGATION_FOOD);
}

// ---------- Railways ----------

#[test]
fn a_unit_starting_on_a_road_gets_one_extra_move_and_two_with_railways() {
    let mut s = game(&[0, 1]);
    let on_road = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
    let off_road = unit(&mut s, 0, UnitKind::Spearman, hex(5, 3));
    let rival = unit(&mut s, 1, UnitKind::Spearman, hex(3, 3));
    s.map.get_mut(hex(3, 3)).unwrap().road = crate::roads::NODE;
    let moves = data::unit_stats_for(Faction::Switzerland, UnitKind::Spearman).moves;
    let reset = |s: &GameState| {
        let mut s = s.clone();
        rules::units::reset_turn(&mut s);
        (
            s.units[&on_road].moves_left,
            s.units[&off_road].moves_left,
            s.units[&rival].moves_left,
        )
    };
    assert_eq!(data::ROAD_MOVES, 1);
    assert_eq!(data::RAILWAY_MOVES, 2);
    assert_eq!(reset(&s), (moves + 1, moves, moves + 1));
    // Railways is per empire: P0 gets +2 on a road, the rival still +1.
    s.player_mut(P0).techs.insert(TechId::Railways);
    assert_eq!(reset(&s), (moves + 2, moves, moves + 1));
    // Off the road, Railways add nothing.
    s.units.get_mut(&off_road).unwrap().pos = hex(3, 3);
    assert_eq!(reset(&s).1, moves + 2);
    s.units.get_mut(&off_road).unwrap().pos = hex(6, 6);
    assert_eq!(reset(&s).1, moves);
}

// ---------- Castle and Star Fort ----------

#[test]
fn steel_guns_fire_over_terrain_only_at_seen_targets() {
    let mut s = game(&[0, 1]);
    let from = hex(3, 3);
    let target = hex(5, 3);
    s.map.get_mut(hex(4, 3)).unwrap().terrain = Terrain::Forest;
    let gun = unit(&mut s, 0, UnitKind::Artillery, from);
    unit(&mut s, 1, UnitKind::Spearman, target);
    let spotter = unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
    let shot = |s: &GameState| rules::battle::ranged_target(s, P0, gun, target, &mut None);
    assert!(shot(&s).unwrap_err().contains("can't shoot past the"));
    s.player_mut(P0).techs.insert(TechId::Steel);
    assert!(shot(&s).is_ok());
    assert!(
        crate::forecast_attack_mode(&player_view(&s, P0), gun, target, AttackMode::Ranged)
            .is_some()
    );
    s.units.remove(&spotter);
    assert!(shot(&s).unwrap_err().contains("not visible"));
}

#[test]
fn walled_garrison_shoots_through_forest_but_unwalled_garrison_and_field_unit_do_not() {
    let mut s = game(&[0, 1]);
    let from = hex(3, 3);
    let target = hex(5, 3);
    s.map.get_mut(hex(4, 3)).unwrap().terrain = Terrain::Forest;
    let home = city(&mut s, 0, from, 3);
    let archer = unit(&mut s, 0, UnitKind::Archer, from);
    unit(&mut s, 0, UnitKind::Scout, hex(5, 4));
    unit(&mut s, 1, UnitKind::Spearman, target);
    let shot = |s: &GameState| rules::battle::ranged_target(s, P0, archer, target, &mut None);
    let forecast = |s: &GameState| {
        crate::forecast_attack_mode(&player_view(s, P0), archer, target, AttackMode::Ranged)
    };
    let error = shot(&s).unwrap_err();
    assert!(error.contains("can't shoot past the"), "{error}");
    let name = s.cities[&home].name.clone();
    assert!(
        error.contains(&format!(
            "Fire from a hill, move next to the target, or build Walls in {name}."
        )),
        "{error}"
    );
    assert!(forecast(&s).is_none());
    for tier in [
        BuildingKind::Walls,
        BuildingKind::Castle,
        BuildingKind::StarFort,
    ] {
        s.cities.get_mut(&home).unwrap().buildings = [tier].into();
        assert!(shot(&s).is_ok(), "{tier:?}");
        assert!(forecast(&s).is_some(), "{tier:?}");
    }
    s.units.get_mut(&archer).unwrap().pos = hex(4, 4);
    s.units
        .values_mut()
        .find(|u| u.kind == UnitKind::Scout)
        .unwrap()
        .pos = hex(6, 3);
    s.map.get_mut(hex(4, 4)).unwrap().terrain = Terrain::Hills;
    s.map.get_mut(hex(4, 3)).unwrap().terrain = Terrain::Mountains;
    s.map.get_mut(hex(5, 4)).unwrap().terrain = Terrain::Mountains;
    let error = shot(&s).unwrap_err();
    assert!(error.contains("can't shoot past the"), "{error}");
    assert!(forecast(&s).is_none());
}

#[test]
fn artillery_and_drones_cover_their_own_era_with_builtin_siege() {
    let mut s = game(&[0, 1]);
    let target = hex(5, 3);
    let c = city(&mut s, 1, target, 4);
    s.cities
        .get_mut(&c)
        .unwrap()
        .buildings
        .insert(BuildingKind::Walls);
    s.cities.get_mut(&c).unwrap().walls_level = 3;
    s.player_mut(P0).techs.insert(TechId::Steel);
    for kind in [UnitKind::Artillery, UnitKind::CombatDrone] {
        let id = unit(&mut s, 0, kind, hex(3, 3));
        let f = crate::forecast_attack_mode(&player_view(&s, P0), id, target, AttackMode::Ranged)
            .unwrap();
        let walls = f.walls.as_ref().unwrap();
        assert_eq!(
            (walls.covered, walls.percent),
            (data::unit_era_tier(kind), 100)
        );
        assert_eq!(
            rules::battle::siege_cover(&s, &s.units[&id]),
            data::unit_era_tier(kind)
        );
        assert!(f.city_strike.is_some());
        s.units.remove(&id);
    }
}

#[test]
fn walls_levels_add_to_the_walls_bar_and_siege_removes_the_walls_strength() {
    let faction = Faction::Switzerland;
    let at = |level, covered, era| {
        combat::city_defense_covered_rules(
            Default::default(),
            faction,
            3,
            level,
            covered,
            data::CITY_HP,
            era,
        )
    };
    for era in [0, 4, 8] {
        // Levels above I add no strength: they add to the Walls bar (breakable Walls).
        assert_eq!(at(3, 0, era).total, at(1, 0, era).total);
        assert!(at(1, 0, era).total > at(0, 0, era).total);
        // Siege that covers level I leaves out the Walls' strength.
        assert_eq!(at(3, 2, era).total, at(0, 0, era).total);
    }
    assert_eq!(combat::walls_max_hp(0), 0);
    assert_eq!(combat::walls_max_hp(1), 100);
    assert_eq!(combat::walls_max_hp(3), 200);
    assert_eq!(combat::walls_max_hp(9), 500);
    assert_eq!(data::siege_cover(UnitKind::CombatDrone, None), 8);
    assert_eq!(combat::wall_damage_percent(9, 8, false), 75);
}

#[test]
fn mongols_raise_no_walls_tier_in_any_era() {
    // The Mongols never raise Walls (rules 57).
    use BuildingKind::{Castle, StarFort, UpgradeWalls, Walls};
    let mut s = game(&[0, 1]);
    s.player_mut(P0).faction = Faction::Mongols;
    let id = city(&mut s, 0, hex(3, 3), 3);
    let other = city(&mut s, 1, hex(8, 6), 3);
    s.player_mut(P1).techs.extend(TechId::ALL);
    for building in [Walls, UpgradeWalls, Castle, StarFort] {
        let item = ProductionItem::Building { building };
        assert!(
            !data::available_to_faction(Faction::Mongols, item),
            "{building:?}"
        );
        assert!(
            !data::available_to_player(Faction::Mongols, 1, item),
            "{building:?}"
        );
        assert!(!data::available_to_player(Faction::Mongols, 8, item));
        assert_eq!(
            data::faction_excluded_building_at(Faction::Mongols, building, 1),
            Some(data::MONGOL_WALLS_REASON)
        );
        assert_eq!(
            data::faction_excluded_building_at(Faction::Mongols, building, 8),
            Some(data::MONGOL_WALLS_REASON)
        );
        assert_eq!(
            data::player_unavailable_reason(item, Faction::Mongols, 8).as_deref(),
            Some(data::MONGOL_WALLS_REASON)
        );
    }
    // In a game: shut before the Medieval era and after it, with every technology known.
    s.player_mut(P0).techs.extend(TechId::ALL);
    assert!(s.era_of(P0) >= 2);
    for building in [Walls, UpgradeWalls, Castle, StarFort] {
        let item = ProductionItem::Building { building };
        assert!(
            !economy::can_produce(&s, &s.cities[&id], item),
            "{building:?}"
        );
        assert!(validate_city_order(&s, P0, &Order::SetProduction { city: id, item }).is_err());
    }
    assert!(economy::can_produce(
        &s,
        &s.cities[&other],
        ProductionItem::Building { building: Walls }
    ));
}

// ---------- the research forecast ----------

#[test]
fn the_schedule_forecasts_cumulative_arrival_in_queue_order() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(2, 2), 4);
    city(&mut s, 1, hex(8, 6), 3);
    join_by_road(&mut s);
    let science = player_view(&s, P0).economy.science_per_turn.total;
    assert!(science > 0);
    let order = [TechId::Writing, TechId::Irrigation, TechId::Currency];
    {
        let p = s.player_mut(P0);
        p.researching = Some(order[0]);
        p.research_queue = order.to_vec();
        p.science_stored = 7;
    }
    s.player_mut(P1).techs.insert(TechId::Irrigation); // diffusion shows in the slot's cost
    let v = player_view(&s, P0);
    let slots = &v.research.schedule;
    assert_eq!(
        slots.iter().map(|slot| slot.tech).collect::<Vec<_>>(),
        order,
        "queue order, not cost order"
    );
    let mut cumulative = 0;
    for slot in slots {
        let cost = economy::tech_cost(&s, P0, slot.tech).total;
        assert_eq!(slot.cost, cost);
        cumulative += cost;
        let turns = ((cumulative - 7 + science - 1) / science).max(1);
        assert_eq!(slot.turns, Some(turns), "{:?}", slot.tech);
        assert_eq!(slot.arrival_turn, Some(s.turn + turns as u32));
    }
    assert!(
        slots.windows(2).all(|w| w[0].turns <= w[1].turns),
        "later in the queue never arrives sooner"
    );
    assert!(slots[1].cost < data::tech_stats(s.setup.rule_experiments, TechId::Irrigation).cost);
    // The headline numbers describe the head of the queue.
    assert_eq!(v.research.current, Some(order[0]));
    assert_eq!(v.research.turns_left, slots[0].turns);
    assert_eq!(v.research.queue, order);
    // An empty plan has an empty schedule.
    s.player_mut(P0).researching = None;
    s.player_mut(P0).research_queue.clear();
    assert!(player_view(&s, P0).research.schedule.is_empty());
}

#[test]
fn the_schedule_has_no_dates_without_science() {
    let mut s = game(&[0, 1]);
    city(&mut s, 1, hex(8, 6), 3);
    // P0 has no city, so no Science.
    {
        let p = s.player_mut(P0);
        p.researching = Some(TechId::Masonry);
        p.research_queue = vec![TechId::Masonry, TechId::Writing];
    }
    let v = player_view(&s, P0);
    assert_eq!(v.economy.science_per_turn.total, 0);
    assert!(
        v.research
            .schedule
            .iter()
            .all(|slot| slot.turns.is_none() && slot.arrival_turn.is_none())
    );
    assert_eq!(v.research.schedule.len(), 2);
    // Science already banked covers a slot even without income: it resolves next turn.
    s.player_mut(P0).science_stored = 1000;
    let v = player_view(&s, P0);
    assert_eq!(v.research.schedule[0].turns, Some(1));
}

// ---------- unit hooks ----------

#[test]
fn units_have_a_class_and_an_era_tier_for_the_coming_lineage() {
    use UnitKind::*;
    for (kind, class) in [
        (Spearman, Some(UnitClass::Melee)),
        (Pikeman, Some(UnitClass::Melee)),
        (Musketman, Some(UnitClass::Melee)),
        (Archer, Some(UnitClass::Ranged)),
        (Crossbowman, Some(UnitClass::Ranged)),
        (Scout, None),
        (Settler, None),
        (HeirToTheThrone, None),
    ] {
        assert_eq!(data::unit_class(kind), class, "{kind:?}");
    }
    // The tier is the era of the unlocking tech, Ancient when nothing is needed.
    for kind in UnitKind::ALL {
        let expected = data::unit_stats(kind).requires.map_or(0, eras::era_of_tech);
        assert_eq!(data::unit_era_tier(kind), expected, "{kind:?}");
    }
    assert_eq!(data::unit_era_tier(Spearman), 0);
    assert_eq!(data::unit_era_tier(Pikeman), 2);
    assert_eq!(data::unit_era_tier(Crossbowman), 2);
    assert_eq!(data::unit_era_tier(Musketman), 3);
    assert!(
        UnitKind::ALL
            .into_iter()
            .all(|k| data::unit_era_tier(k) < eras::ERA_COUNT as u8)
    );
}

// ---------- the order of research with a real turn ----------

#[test]
fn industry_tree_fits_five_lanes() {
    use TechId::*;
    let [_, rules] = both_trees();
    // One possible placement, independent of how the app chooses its rows (#5289).
    let columns: &[&[TechId]] = &[
        &[Irrigation, BronzeWorking, Masonry, Currency, Writing],
        &[Mining, Sailing],
        &[IronWorking, CodeOfLaws, Philosophy],
        &[Mathematics, Horsemanship],
        &[Engineering],
        &[Feudalism, Machinery, Education],
        &[Guilds, Chivalry],
        &[CropRotation],
        &[Gunpowder, PrintingPress],
        &[PikeAndShot, Metallurgy, Banking],
        &[ScientificMethod],
        &[Industrialization],
        &[Rifling, MilitaryScience, Cannonry, SteamPower],
        &[Railways],
        &[Combustion],
        &[ReplaceableParts, Automobile, Steel, Electricity],
        &[AssemblyLine],
        &[Flight],
        &[MassMobilisation, ArmouredWarfare, AirPower, Penicillin],
        &[Electronics, Refrigeration],
        &[MechanisedWarfare, Semiconductors],
        &[GuidedMissiles, JetEngines],
        &[GreenRevolution],
        &[AutonomousSystems, FusionPower],
        &[Robotics],
        &[StealthTechnology],
        &[RecursiveAi],
    ];
    let mut at = BTreeMap::new();
    for (i, column) in columns.iter().enumerate() {
        let era = eras::era_of_tech(column[0]);
        if i > 0 {
            assert!(era >= eras::era_of_tech(columns[i - 1][0]));
        }
        for &tech in *column {
            assert_eq!(eras::era_of_tech(tech), era);
            assert!(eras::in_tree(rules, tech) && at.insert(tech, i).is_none());
        }
    }

    // One lane per source in each intervening column, however many lines it sends.
    let mut lanes: Vec<BTreeSet<_>> = columns
        .iter()
        .map(|c| c.iter().copied().collect())
        .collect();
    for tech in TechId::ALL.into_iter().filter(|&t| eras::in_tree(rules, t)) {
        let end = at[&tech];
        let parents = eras::prerequisites(rules, tech);
        if eras::era_of_tech(tech) == 0 && parents.is_empty() {
            assert_eq!(end, 0, "{tech:?} must start in the first column");
        }
        for &p in parents {
            let start = at[&p];
            assert!(start < end, "{p:?} must precede {tech:?}");
            if eras::foundation_era(tech).is_some_and(|e| eras::era_of_tech(p) <= e)
                || parents.iter().any(|&q| all_needed(rules, q).contains(&p))
            {
                continue;
            }
            for column in &mut lanes[start + 1..end] {
                column.insert(p);
            }
        }
    }
    for (i, sources) in lanes.iter().enumerate() {
        assert!(sources.len() <= 5, "column {i} needs lanes for {sources:?}");
    }
}

#[test]
fn ancient_openings_and_classical_mathematics() {
    use TechId::*;
    let [_, industry] = both_trees();
    assert_eq!(eras::prerequisites(industry, Mining), &[BronzeWorking]);
    for rules in both_trees() {
        assert_eq!(eras::prerequisites(rules, Sailing), &[Irrigation]);
        assert_eq!(
            eras::prerequisites(rules, Mathematics),
            &[Writing, IronWorking]
        );
        let openings: Vec<_> = eras::era_techs(0)
            .filter(|&t| eras::in_tree(rules, t) && eras::prerequisites(rules, t).is_empty())
            .collect();
        assert_eq!(
            openings,
            [Irrigation, BronzeWorking, Masonry, Currency, Writing]
        );
    }
}

#[test]
fn ancient_sailing_invariants_and_faction_skips() {
    let def = eras::tech_def(Default::default(), TechId::Sailing);
    assert_eq!(def.name, "Sailing");
    assert_eq!(def.era, 0);
    assert_eq!(def.cost, 30);
    assert_eq!(data::EMBARK_TECH, TechId::Sailing);
    assert!(data::tech_card_effects(TechId::Currency).is_empty());
    assert_eq!(
        data::tech_card_effects(TechId::Sailing),
        vec!["Units can embark onto Coast"]
    );
    // No Classical technology requires Sailing directly.
    for t in eras::era_techs(1) {
        assert!(
            !eras::prerequisites(Default::default(), t).contains(&TechId::Sailing),
            "Classical tech {t:?} must not require Sailing"
        );
    }
    // Every playable faction gets benefit from Sailing (none skip it); Egypt skips only Bronze Working without Industry.
    for faction in Faction::ALL {
        let skipped: KindSet<TechId> =
            data::skipped_techs(crate::experiments::RuleExperiments::default(), faction).collect();
        assert!(
            !skipped.contains(&TechId::Sailing),
            "{faction:?} must not skip Sailing"
        );
    }
    let standard = RuleExperiments::default();
    let egypt_skips: KindSet<TechId> = data::skipped_techs(standard, Faction::Egypt)
        .filter(|t| eras::in_tree(standard, *t))
        .collect();
    assert_eq!(egypt_skips, KindSet::from([TechId::BronzeWorking]));
    // Knowing all Ancient techs except Sailing keeps current_era at Ancient (0) and blocks Medieval foundation.
    let almost_ancient: KindSet<TechId> = eras::era_techs(0)
        .filter(|&t| t != TechId::Sailing)
        .collect();
    assert_eq!(eras::current_era(&almost_ancient), 0);
    let mut with_classical = almost_ancient.clone();
    with_classical.extend(eras::era_techs(1));
    assert_eq!(eras::current_era(&with_classical), 0);
    assert!(!eras::researchable_with(
        Default::default(),
        &with_classical,
        TechId::Feudalism
    ));
    with_classical.insert(TechId::Sailing);
    assert_eq!(eras::current_era(&with_classical), 2);
    assert!(eras::researchable_with(
        Default::default(),
        &with_classical,
        TechId::Feudalism
    ));
}

#[test]
fn a_full_turn_learns_the_tech_enters_the_era_and_keeps_the_event_order() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(2, 2), 3);
    city(&mut s, 1, hex(8, 6), 3);
    s.player_mut(P0).techs.extend([
        TechId::Irrigation,
        TechId::BronzeWorking,
        TechId::Masonry,
        TechId::Sailing,
        TechId::Currency,
    ]);
    about_to_finish(&mut s, P0, TechId::Writing);
    s.player_mut(P0).science_stored = 1000;
    let orders = BTreeMap::from([(P0, vec![set_research(TechId::Writing)])]);
    let (next, events) = rules::resolve_turn(&s, &orders);
    assert!(next.player(P0).techs.contains(&TechId::Writing));
    assert_eq!(next.era_of(P0), 1);
    let ours: Vec<&Event> = events
        .iter()
        .filter(|e| {
            matches!(
                e,
                Event::TechResearched { player: P0, .. }
                    | Event::EraEntered { player: P0, .. }
                    | Event::ResearchQueueAdvanced { player: P0, .. }
            )
        })
        .collect();
    assert_eq!(
        ours,
        [
            &Event::TechResearched {
                player: P0,
                tech: TechId::Writing
            },
            &Event::EraEntered {
                player: P0,
                era: 2,
                first: true
            },
            &Event::ResearchQueueAdvanced {
                player: P0,
                next: None
            },
        ]
    );
    // Everyone's view carries it.
    assert_eq!(player_view(&next, P1).players[0].era, 2);
    assert_eq!(player_view(&next, P1).research.era_firsts, [(1, P0)]);
}

#[test]
fn two_empires_entering_an_era_the_same_turn_have_the_first_drawn_by_seed() {
    let setup = |seed: u64, earlier: Option<PlayerId>| {
        let mut s = game(&[0, 1, 2]);
        s.dice_seed = Some(seed);
        for p in [P0, P1, P2] {
            know_eras_before(&mut s, p, 1);
            s.player_mut(p).techs.remove(&TechId::Writing);
        }
        if let Some(p) = earlier {
            s.era_firsts.insert(1, p);
        }
        about_to_finish(&mut s, P2, TechId::Writing);
        about_to_finish(&mut s, P1, TechId::Writing);
        let mut events = Vec::new();
        process_research(&mut s, &mut events);
        crate::eras::draw_same_turn_firsts(&mut s, &mut events);
        (s, events)
    };
    let mut firsts = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let (s, events) = setup(seed, None);
        let first = *s.era_firsts.get(&1).unwrap();
        assert!(first == P1 || first == P2);
        firsts.insert(first);
        // Exactly one entrant is flagged first, and it is the recorded one.
        let flagged: Vec<PlayerId> = events
            .iter()
            .filter_map(|e| match e {
                Event::EraEntered {
                    player,
                    era: 2,
                    first: true,
                } => Some(*player),
                _ => None,
            })
            .collect();
        assert_eq!(flagged, [first]);
    }
    assert_eq!(firsts.len(), 2, "either seat can be first");
    // An era with a first from an earlier turn is never redrawn.
    let (s, _) = setup(5, Some(P0));
    assert_eq!(s.era_firsts.get(&1), Some(&P0));
}

#[test]
fn heavy_ordnance_preserves_rocketry_id_cost_unlocks_and_edges() {
    let def = eras::tech_def(Default::default(), TechId::Rocketry);
    assert_eq!(def.name, "Heavy Ordnance");
    assert_eq!(data::tech_name(TechId::Rocketry), "Heavy Ordnance");
    assert_eq!(def.era, 6);
    assert_eq!(def.cost, 700);
    assert_eq!(
        def.prerequisites,
        &[TechId::Combustion, TechId::Cannonry, TechId::Steel]
    );
    assert_eq!(
        data::unit_stats(UnitKind::Artillery).requires,
        Some(TechId::Rocketry)
    );
    assert_eq!(
        eras::prerequisites(Default::default(), TechId::GuidedMissiles),
        &[TechId::Rocketry, TechId::Electronics]
    );
}

#[test]
fn jet_engines_requires_flight_and_air_power_not_heavy_ordnance() {
    assert_eq!(
        eras::prerequisites(Default::default(), TechId::JetEngines),
        &[TechId::Flight, TechId::AirPower]
    );
    let mut known: KindSet<TechId> = eras::TECHS
        .iter()
        .filter(|d| d.era <= 5)
        .map(|d| d.id)
        .collect();
    // Knowing Machine Age (including Flight) + Heavy Ordnance is not enough without Air Power.
    known.insert(TechId::Rocketry);
    assert_eq!(
        eras::research_blocker(Default::default(), &known, TechId::JetEngines),
        Some(eras::ResearchBlocker::MissingPrerequisites(vec![
            TechId::AirPower
        ]))
    );
    assert_eq!(
        eras::research_path(Default::default(), &known, TechId::JetEngines),
        vec![TechId::AirPower, TechId::JetEngines]
    );
    // Knowing Air Power (and Machine Age foundation) unlocks Jet Engines without Heavy Ordnance.
    known.remove(&TechId::Rocketry);
    known.insert(TechId::AirPower);
    assert_eq!(
        eras::research_blocker(Default::default(), &known, TechId::JetEngines),
        None
    );
}

/// A technology whose unlock uses a strategic resource (a unit, a supply building tier, or a
/// better Siege tier) can never be researched before the technology that reveals that resource:
/// the reveal is among its prerequisites, directly or through them and the era foundation.
#[test]
fn no_unlock_needs_a_resource_before_its_reveal_tech() {
    use crate::resources::{building_need, revealed_by, siege_need, unit_need};
    let mut late = Vec::new();
    for rules in both_trees() {
        let mut check = |what: String, tech: Option<TechId>, need: Option<Resource>| {
            let (Some(tech), Some(need)) = (tech, need) else {
                return;
            };
            let Some(reveal) = revealed_by(rules, need).filter(|r| *r != tech) else {
                return;
            };
            if !all_needed(rules, tech).contains(&reveal) {
                late.push(format!(
                    "industry {}: {what} ({tech:?}) uses {need:?}, revealed by {reveal:?}",
                    rules.industry
                ));
            }
        };
        for unit in UnitKind::ALL {
            let tech = data::unit_requires(rules, unit);
            check(format!("{unit:?}"), tech, unit_need(unit));
        }
        for building in BuildingKind::ALL {
            let tech = data::building_requires(rules, building);
            check(format!("{building:?}"), tech, building_need(building));
        }
        for tech in [TechId::Mathematics, TechId::Machinery, TechId::Metallurgy] {
            check("Siege tier".into(), Some(tech), siege_need());
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}

/// Upgrade lines run in order (user, 2026-12-16, #1996): a unit's technology always requires the
/// technology of the unit it upgrades from (directly, through other prerequisites or the era
/// foundation), and a building's always requires its predecessor building's. So no upgrade line
/// has a gap, and a newer unit can never be built before the one it replaces.
#[test]
fn upgrade_lines_follow_the_tech_tree() {
    let mut gaps = Vec::new();
    for rules in both_trees() {
        let mut check = |what: String, from: Option<TechId>, to: Option<TechId>| {
            let (Some(from), Some(to)) = (from, to) else {
                return;
            };
            if from != to && !all_needed(rules, to).contains(&from) {
                gaps.push(format!(
                    "industry {}: {what}: {to:?} does not require {from:?}",
                    rules.industry
                ));
            }
        };
        for unit in UnitKind::ALL {
            for next in data::upgrade_choices(unit) {
                check(
                    format!("{unit:?} -> {next:?}"),
                    data::unit_requires(rules, unit),
                    data::unit_requires(rules, next),
                );
            }
        }
        for building in BuildingKind::ALL {
            if let Some(prev) = data::building_predecessor(building) {
                check(
                    format!("{prev:?} -> {building:?}"),
                    data::building_requires(rules, prev),
                    data::building_requires(rules, building),
                );
            }
        }
    }
    assert!(gaps.is_empty(), "{gaps:#?}");
}

/// Industry (Beta) (#3691): every unit, building, and Siege tier must require the converter
/// technology and every transitive raw-resource reveal technology for its manufactured and raw
/// supplies.
#[test]
fn industry_unlocks_require_converter_and_raw_reveal_techs() {
    use crate::industry::{SupplyKind, item_costs, unit_costs};

    let rules = RuleExperiments {
        industry: true,
        ..RuleExperiments::default()
    };
    let mut late = Vec::new();
    let mut check_supply = |what: &str, tech: Option<TechId>, supply: SupplyKind| {
        let Some(tech) = tech else { return };
        let mut needed = all_needed(rules, tech);
        needed.insert(tech);

        let (converters, raws) = supply_chain(supply);
        for b in converters {
            if let Some(b_tech) = data::building_requires(rules, b)
                && !needed.contains(&b_tech)
            {
                late.push(format!(
                    "{what} ({tech:?}) needs {supply:?} via {b:?} ({b_tech:?})"
                ));
            }
        }
        for r in raws {
            if let Some(rev) = crate::resources::revealed_by(rules, r)
                && !needed.contains(&rev)
            {
                late.push(format!(
                    "{what} ({tech:?}) needs {supply:?} -> {r:?}, revealed by {rev:?}"
                ));
            }
        }
    };

    let no_techs = KindSet::new();
    for faction in Faction::ALL {
        for unit in UnitKind::ALL {
            let tech = data::unit_requires(rules, unit);
            for supply in unit_costs(rules, unit).into_iter().map(|c| c.kind) {
                check_supply(&format!("{faction:?} {unit:?}"), tech, supply);
            }
        }
        for building in BuildingKind::ALL {
            let tech = data::building_requires(rules, building);
            let item = ProductionItem::Building { building };
            for supply in (item_costs(rules, faction, &no_techs, item).into_iter()).map(|c| c.kind)
            {
                check_supply(&format!("{faction:?} {building:?}"), tech, supply);
            }
        }
    }
    for tech in [TechId::Mathematics, TechId::Machinery, TechId::Metallurgy] {
        check_supply("Industry Siege tier", Some(tech), SupplyKind::Steel);
    }
    late.sort();
    late.dedup();
    assert!(late.is_empty(), "{late:#?}");
}

/// Pin which shortages leave an empire without contemporary land units and the
/// newest era it can still field.
#[test]
fn industry_land_unit_gaps_when_one_resource_is_missing() {
    use crate::industry::unit_costs;
    use crate::types::{Faction, ProductionItem, UnitClass, UnitKind};

    let rules = RuleExperiments {
        industry: true,
        ..RuleExperiments::default()
    };
    let needs_raw = |unit, missing| {
        unit_costs(rules, unit)
            .into_iter()
            .any(|cost| supply_chain(cost.kind).1.contains(&missing))
    };

    for faction in Faction::ALL {
        let land_units: Vec<(u8, UnitKind)> = UnitKind::ALL
            .into_iter()
            .filter(|&u| {
                let s = crate::data::unit_stats_for(faction, u);
                s.military
                    && crate::data::unit_class(u) != Some(UnitClass::Air)
                    && u != UnitKind::Scout
                    && crate::data::available_to_faction_for(
                        rules,
                        faction,
                        ProductionItem::Unit { unit: u },
                    )
            })
            .map(|u| {
                (
                    data::unit_requires(rules, u).map_or(0, eras::era_of_tech),
                    u,
                )
            })
            .collect();

        for era in 1u8..=8 {
            for missing in Resource::STRATEGIC {
                let newest = land_units
                    .iter()
                    .filter(|&&(e, u)| e <= era && !needs_raw(u, missing))
                    .map(|&(e, _)| e)
                    .max()
                    .unwrap();
                let expected = match (faction, era, missing) {
                    // Every works needs Iron, or a good made from it, so Classical units are the last
                    // without it.
                    (_, 3.., Resource::Iron) => 2,
                    // The Aztecs have no mounted alternative to gunpowder.
                    (Faction::Aztecs, 3 | 4, Resource::Niter) => 2,
                    // Machines need Coal. Electronic Age Infantry and Artillery can still use Munitions.
                    (_, 7 | 8, Resource::Coal) => 6,
                    _ => era.min(7),
                };
                assert!(
                    if expected < era.min(7) {
                        newest == expected
                    } else {
                        newest >= expected
                    },
                    "{faction:?} era {era} without {missing:?} falls back to {newest}"
                );
            }
        }
    }
}
