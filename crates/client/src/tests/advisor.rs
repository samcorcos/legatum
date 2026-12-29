//! The native advisor (`crate::advisor`): which decision it teaches, in what words, and which
//! control each step rings.

use super::{city, game, game_with, hex, terrain, unit, view_of};
use crate::advisor::{
    AdvisorInput, AdvisorMemory, AdvisorTarget, Control, PRACTICE_TURNS, PracticeKind, Screen,
    Suggestion, advisor_suggestion, practised, production_why,
};
use crate::{Decision, pending_decisions};
use legatum_core::orders::Action;
use legatum_core::view::PlayerView;
use legatum_core::*;

/// Past the turn report and how-to-win lessons.
fn schooled() -> AdvisorMemory {
    AdvisorMemory {
        seen: vec!["report".into(), "howToWin".into(), "promotion".into()],
        ..Default::default()
    }
}

fn ask(
    view: &PlayerView,
    orders: &[Order],
    plan: Option<&[Order]>,
    screen: Screen,
    memory: &AdvisorMemory,
) -> Option<Suggestion> {
    advisor_suggestion(&AdvisorInput {
        view,
        orders,
        plan,
        screen,
        memory,
        skipped: &[],
        extra: &[],
    })
}

fn ring(s: &Suggestion, step: usize) -> Option<&AdvisorTarget> {
    s.steps[step].target.as_ref()
}

fn control_of(s: &Suggestion, step: usize) -> Option<Control> {
    match ring(s, step) {
        Some(AdvisorTarget::Control { name, .. }) => Some(*name),
        _ => None,
    }
}

fn spearman() -> ProductionItem {
    ProductionItem::Unit {
        unit: UnitKind::Spearman,
    }
}

#[test]
fn turn_one_teaches_the_capitals_build_through_the_turn_button() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    s.turn = 1;
    let view = view_of(s, 0);
    let plan = [Order::SetProduction {
        city: c,
        item: spearman(),
    }];
    let memory = AdvisorMemory::default();
    let card = ask(&view, &[], Some(&plan), Screen::default(), &memory).expect("a card");
    assert_eq!(card.id, format!("city:{}", c.0));
    assert_eq!(card.title, "Build Spearman in City 1");
    assert_eq!(card.current, 0);
    // The first decision: the turn button, bottom right, opens its picker.
    assert_eq!(card.steps[0].instruction, "Tap Choose production.");
    assert_eq!(control_of(&card, 0), Some(Control::Turn));
    assert_eq!(card.steps[1].instruction, "Tap Spearman.");
    assert_eq!(
        ring(&card, 1),
        Some(&AdvisorTarget::Control {
            name: Control::Build,
            value: serde_json::to_value(spearman()).ok(),
        })
    );
    // Turn 1, nothing in hand: how to look around.
    assert_eq!(
        card.detail.as_deref(),
        Some("Drag to move the map. Pinch to zoom.")
    );
    assert_eq!(card.why, "You have no military units guarding City 1.");

    // With its picker open, the step is the row.
    let open = Screen {
        production_picker: Some(c),
        ..Default::default()
    };
    let card = ask(&view, &[], Some(&plan), open, &memory).unwrap();
    assert_eq!(card.current, 1);
    assert_eq!(card.detail, None);

    // With the build's details open, the step is their Build button; another build's details have no step.
    let reading = |item| Screen {
        production_picker: Some(c),
        build_open: Some(item),
        ..Default::default()
    };
    let card = ask(&view, &[], Some(&plan), reading(spearman()), &memory).unwrap();
    assert_eq!(card.steps[card.current].instruction, "Tap Build.");
    assert_eq!(control_of(&card, card.current), Some(Control::StartBuild));
    let scout = ProductionItem::Unit {
        unit: UnitKind::Scout,
    };
    assert!(ask(&view, &[], Some(&plan), reading(scout), &memory).is_none());
    // The advised improvement on another tile is still the advised one.
    let farm = |tile| ProductionItem::Improvement {
        improvement: ImprovementKind::Farm,
        tile,
    };
    let farms = [Order::SetProduction {
        city: c,
        item: farm(hex(3, 4)),
    }];
    let card = ask(&view, &[], Some(&farms), reading(farm(hex(4, 3))), &memory).unwrap();
    assert_eq!(control_of(&card, card.current), Some(Control::StartBuild));

    // While the plan is being worked out, the card still asks for a build.
    let card = ask(&view, &[], None, Screen::default(), &memory).unwrap();
    assert_eq!(card.title, "Choose a build in City 1");
    assert_eq!(
        card.steps[1].instruction,
        "Choose a unit or building to build."
    );
}

#[test]
fn walls_work_under_attack_names_the_work_that_waits() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let view = view_of(s, 0);
    let mut besieged = view.cities.iter().find(|v| v.id == c).unwrap().clone();
    besieged.detail.as_mut().unwrap().walls_blocked = true;
    let why = |view: &PlayerView, building| {
        production_why(
            view,
            &besieged,
            Some(&ProductionItem::Building { building }),
        )
    };
    // Seat 0 is Swiss, whose Walls are the Alpine Redoubt.
    for building in [BuildingKind::Walls, BuildingKind::UpgradeWalls] {
        assert_eq!(
            why(&view, building),
            "No Alpine Redoubt work can finish while City 1 is under attack. The build waits."
        );
    }
    // The wonder is Walls work too, under its own name.
    assert_eq!(
        why(&view, BuildingKind::WallsOfConstantinople),
        "No Walls of Constantinople work can finish while City 1 is under attack. The build waits."
    );
    // Other work goes on, and so says nothing of the attack.
    assert!(!why(&view, BuildingKind::Granary).contains("under attack"));
    // Clear of the attack, the reason is the build's own.
    besieged.detail.as_mut().unwrap().walls_blocked = false;
    let wonder = ProductionItem::Building {
        building: BuildingKind::WallsOfConstantinople,
    };
    assert!(!production_why(&view, &besieged, Some(&wonder)).contains("under attack"));
}

#[test]
fn no_city_is_asked_for_a_build_during_the_royal_tomb() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let view = view_of(s, 0);
    let builds = |orders: &[Order]| {
        pending_decisions(&view, orders)
            .iter()
            .any(|d| matches!(d, Decision::City { .. }))
    };
    let tomb = [Order::Action {
        action: Action::Tomb { build: true },
    }];
    let plan = [Order::SetProduction {
        city: c,
        item: spearman(),
    }];
    let asked = |orders: &[Order]| {
        ask(&view, orders, Some(&plan), Screen::default(), &schooled())
            .is_some_and(|card| card.id.starts_with("city:"))
    };
    assert!(builds(&[]) && asked(&[]));
    assert!(!builds(&tomb) && !asked(&tomb));
}

#[test]
fn a_planned_wonder_is_not_taught_while_another_city_has_one() {
    let mut s = game(&[0, 1]);
    let first = city(&mut s, 0, hex(3, 3));
    let second = city(&mut s, 0, hex(9, 3));
    let view = view_of(s, 0);
    let wonder = |tile| ProductionItem::Wonder {
        building: BuildingKind::GreatLibrary,
        tile,
    };
    let plan = [Order::SetProduction {
        city: second,
        item: wonder(hex(9, 4)),
    }];
    let open = Screen {
        production_picker: Some(second),
        ..Default::default()
    };
    let title = |orders: &[Order]| {
        ask(&view, orders, Some(&plan), open, &schooled())
            .unwrap()
            .title
    };
    assert_ne!(title(&[]), "Choose a build in City 2");
    let queued = [Order::SetProductionQueue {
        city: first,
        queue: vec![wonder(hex(3, 4))],
    }];
    assert_eq!(title(&queued), "Choose a build in City 2");
}

/// A wonder's progress stays with its tile. The plan can pick another tile, but the advisor names the one with progress.
#[test]
fn a_planned_wonder_is_taught_on_the_tile_that_holds_its_progress() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(4, 4));
    let me = PlayerId(0);
    assert!(legatum_core::missions::fixture::begin_wonder(
        &mut s,
        c,
        BuildingKind::MaribDam
    ));
    s.player_mut(me).techs.insert(TechId::Masonry);
    for h in hex(4, 4).within(1) {
        let t = s.map.get_mut(h).unwrap();
        t.owner = Some(me);
        t.city = Some(c);
    }
    let sites: Vec<_> = view_of(s.clone(), 0).cities[0]
        .detail
        .as_ref()
        .unwrap()
        .options
        .iter()
        .filter(|o| matches!(o.item, ProductionItem::Wonder { building, .. } if building == BuildingKind::MaribDam))
        .map(|o| o.item)
        .collect();
    let (planned, held) = (sites[0], sites[1]);
    let plan = [Order::SetProduction {
        city: c,
        item: planned,
    }];
    let named = |s: &GameState| {
        let card = ask(
            &view_of(s.clone(), 0),
            &[],
            Some(&plan),
            Screen {
                production_picker: Some(c),
                ..Screen::default()
            },
            &schooled(),
        )
        .unwrap();
        ring(&card, 1).cloned()
    };
    let build = |item: ProductionItem| {
        Some(AdvisorTarget::Control {
            name: Control::Build,
            value: Some(serde_json::to_value(item).unwrap()),
        })
    };
    assert_eq!(named(&s), build(planned));
    let own = s.cities.get_mut(&c).unwrap();
    own.producing = Some(held);
    own.production_stored = 40;
    own.switch_production(None);
    assert_eq!(named(&s), build(held));
}

#[test]
fn a_city_after_the_first_decision_is_reached_through_its_page() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
    let view = view_of(s, 0);
    let plan = [
        Order::SetProduction {
            city: c,
            item: ProductionItem::Unit {
                unit: UnitKind::Settler,
            },
        },
        Order::SkipUnit { unit: u },
    ];
    // The unit comes first (turn 5): skip it for now.
    let card = advisor_suggestion(&AdvisorInput {
        view: &view,
        orders: &[],
        plan: Some(&plan),
        screen: Screen::default(),
        memory: &schooled(),
        skipped: &[format!("unit:{}", u.0)],
        extra: &[],
    })
    .unwrap();
    assert_eq!(card.title, "Build Settler in City 1");
    assert_eq!(
        card.why,
        "A Settler founds a new city, and more cities grow your empire."
    );
    assert_eq!(card.steps[0].instruction, "Tap City 1.");
    assert_eq!(
        ring(&card, 0),
        Some(&AdvisorTarget::Tile { hex: hex(3, 3) })
    );
    assert_eq!(card.steps[1].instruction, "Tap Choose production.");
    assert_eq!(control_of(&card, 1), Some(Control::ChangeProduction));

    // The city's page is the decision in hand, ahead of the unit.
    let page = Screen {
        city_page: Some(c),
        ..Default::default()
    };
    let card = ask(&view, &[], Some(&plan), page, &schooled()).unwrap();
    assert_eq!(card.id, format!("city:{}", c.0));
    assert_eq!(card.current, 1);
}

/// TS `advisorWhy`: the reason for walking into a camp seen empty, and not into one only remembered.
#[test]
fn a_soldier_walks_into_an_empty_camp_to_clear_it() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Archer, hex(5, 5));
    let mut view = view_of(s, 0);
    let to = hex(5, 6);
    let plan = [Order::MoveUnit { unit: u, to }];
    for (visible, why) in [
        (true, "Walking in clears the barbarian camp."),
        (false, "Keeps it near City 1."),
    ] {
        view.barbarian_camps = vec![legatum_core::view::BarbarianCampView { pos: to, visible }];
        let card = ask(&view, &[], Some(&plan), Screen::default(), &schooled()).unwrap();
        assert_eq!(card.why, why);
    }
}

#[test]
fn a_unit_is_moved_with_two_taps_then_its_button() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let view = view_of(s, 0);
    let to = hex(5, 6);
    let plan = [Order::MoveUnit { unit: u, to }];
    let card = ask(&view, &[], Some(&plan), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.id, format!("unit:{}", u.0));
    assert_eq!(card.title, "Move your Spearman");
    assert_eq!(card.why, "Keeps it near City 1.");
    assert_eq!(card.steps[0].instruction, "Tap your Spearman.");
    assert_eq!(
        card.steps[1].instruction,
        "Tap twice on the tile the advisor rings."
    );
    assert_eq!(ring(&card, 1), Some(&AdvisorTarget::Tile { hex: to }));

    let held = Screen {
        selected_unit: Some(u),
        ..Default::default()
    };
    assert_eq!(
        ask(&view, &[], Some(&plan), held, &schooled())
            .unwrap()
            .current,
        1
    );

    // Previewed: the strip's Move button, or the tile again.
    let previewed = Screen {
        selected_unit: Some(u),
        preview: Some((u, to)),
        ..Default::default()
    };
    let card = ask(&view, &[], Some(&plan), previewed, &schooled()).unwrap();
    assert_eq!(card.current, 2);
    assert_eq!(
        card.steps[2].instruction,
        "Tap Move, or tap that tile again."
    );
    assert_eq!(control_of(&card, 2), Some(Control::Confirm));
}

#[test]
fn an_attack_names_its_target() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    unit(&mut s, 1, UnitKind::Archer, hex(5, 6));
    let view = view_of(s, 0);
    let plan = [Order::MoveUnit {
        unit: u,
        to: hex(5, 6),
    }];
    let card = ask(&view, &[], Some(&plan), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.title, "Attack with your Spearman");
    assert_eq!(card.why, "This attacks an enemy unit.");
    assert_eq!(card.steps[1].instruction, "Tap the Archer twice.");
}

#[test]
fn found_sleep_and_orders_native_screens_cannot_give() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(8, 7));
    let view = view_of(s, 0);
    let found = [Order::FoundCity { unit: settler }];
    let card = ask(&view, &[], Some(&found), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.title, "Found a new city");
    assert_eq!(card.steps[1].instruction, "Tap Found city.");
    assert_eq!(control_of(&card, 1), Some(Control::Found));

    // No plan for a Settler: the city site step, with no ring.
    let card = ask(&view, &[], Some(&[]), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.title, "Move your Settler to a city site");
    assert_eq!(ring(&card, 1), None);

    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let w = unit(&mut s, 0, UnitKind::Spearman, hex(8, 7));
    let view = view_of(s, 0);
    let sleep = [Order::SleepUnit {
        unit: w,
        until_healed: false,
    }];
    let card = ask(&view, &[], Some(&sleep), Screen::default(), &schooled()).unwrap();
    // The tray names it Fortify for a unit that fortifies (`can_fortify`).
    assert_eq!(card.title, "Fortify your Spearman");
    assert_eq!(
        card.why,
        "Fortifying keeps it in place: it defends better and heals."
    );
    assert_eq!(card.steps[1].instruction, "Tap Fortify.");
    assert_eq!(control_of(&card, 1), Some(Control::Sleep));

    // A Hard skip teaches waiting for reasons the card cannot show: the plain step instead.
    let skip = [Order::SkipUnit { unit: w }];
    let card = ask(&view, &[], Some(&skip), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.title, "Give your Spearman an order");
    assert_eq!(
        card.steps[1].instruction,
        "Tap Fortify or Skip turn, or move it."
    );
}

#[test]
fn research_goes_through_the_turn_button_or_the_research_line() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let view = view_of(s, 0);
    let tech = view.research.available[0].tech;
    let orders = [Order::SetProduction {
        city: c,
        item: spearman(),
    }];
    let plan = [Order::SetResearch { tech }];
    let card = ask(&view, &orders, Some(&plan), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.id, "research");
    assert_eq!(card.title, format!("Research {}", data::tech_name(tech)));
    assert_eq!(card.steps[0].instruction, "Tap Choose research.");
    assert_eq!(control_of(&card, 0), Some(Control::Turn));
    assert_eq!(control_of(&card, 1), Some(Control::Tech));
    let open = Screen {
        research_picker: true,
        ..Default::default()
    };
    assert_eq!(
        ask(&view, &orders, Some(&plan), open, &schooled())
            .unwrap()
            .current,
        1
    );
    // Its details open, the ring moves to Research; another technology's details have no step.
    let reading = |tech| Screen {
        tech_open: Some(tech),
        ..open
    };
    let card = ask(&view, &orders, Some(&plan), reading(tech), &schooled()).unwrap();
    assert_eq!(card.current, 2);
    assert_eq!(control_of(&card, 2), Some(Control::StartResearch));
    let other = view.research.available[1].tech;
    assert_eq!(
        ask(&view, &orders, Some(&plan), reading(other), &schooled()),
        None
    );

    // Behind another decision, the research button at the top opens it.
    let card = ask(&view, &[], Some(&plan), open, &schooled()).unwrap();
    assert_eq!(card.id, "research", "the open picker is in hand");
    assert_eq!(
        card.steps[0].instruction,
        "Tap the round research button at the top."
    );
    assert_eq!(control_of(&card, 0), Some(Control::Research));
}

#[test]
fn an_open_page_silences_tips_for_what_it_covers() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
    let view = view_of(s, 0);
    let tech = view.research.available[0].tech;
    let build = Order::SetProduction {
        city: c,
        item: spearman(),
    };
    let research = Order::SetResearch { tech };
    let skip = Order::SkipUnit { unit: u };
    let plan = [build.clone(), research.clone()];
    let screen = Screen {
        selected_unit: Some(u),
        research_picker: true,
        ..Default::default()
    };
    let tip = |orders: &[Order], screen| ask(&view, orders, Some(&plan), screen, &schooled());

    // The list stands where the waiting unit's tray was: the tip is about the list.
    let card = tip(&[], screen).unwrap();
    assert_eq!((card.id.as_str(), card.current), ("research", 1));
    // Once it is settled, nothing on screen is left to name, neither the unit nor End turn.
    assert_eq!(tip(&[build.clone(), research.clone()], screen), None);
    let settled = [build.clone(), research.clone(), skip];
    assert_eq!(tip(&settled, screen), None);
    // A city's page has no turn button and no research button: only its own build is taught there, never the
    // research, the unit or End turn.
    let page = Screen {
        city_page: Some(c),
        ..Default::default()
    };
    assert_eq!(tip(&[], page).unwrap().id, format!("city:{}", c.0));
    assert_eq!(tip(std::slice::from_ref(&build), page), None);
    assert_eq!(tip(&[build.clone(), research.clone()], page), None);
    assert_eq!(tip(&settled, page), None);
    assert_eq!(tip(&settled, Screen::default()).unwrap().id, "endTurn");
    // A city's list is the same.
    let builds = Screen {
        selected_unit: Some(u),
        production_picker: Some(c),
        ..Default::default()
    };
    assert_eq!(tip(&[], builds).unwrap().id, format!("city:{}", c.0));
    assert_eq!(tip(std::slice::from_ref(&build), builds), None);
    // The list closed, the unit in hand is taught again.
    let closed = Screen {
        selected_unit: Some(u),
        ..Default::default()
    };
    assert_eq!(
        tip(&[build, research], closed).unwrap().id,
        format!("unit:{}", u.0)
    );
}

#[test]
fn lessons_come_first_and_end_turn_last() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    s.turn = 3;
    let view = view_of(s, 0);
    let mut memory = AdvisorMemory::default();
    let card = ask(&view, &[], None, Screen::default(), &memory).unwrap();
    assert_eq!(card.id, "report");
    assert!(card.acknowledge);
    assert_eq!(control_of(&card, 0), Some(Control::ThisTurn));
    // The report open: it teaches itself.
    let reading = Screen {
        report_open: true,
        ..Default::default()
    };
    assert_eq!(ask(&view, &[], None, reading, &memory), None);
    // So do the race and rival pages: none of its steps can be done there.
    let race = Screen {
        rivals_open: true,
        ..Default::default()
    };
    assert_eq!(ask(&view, &[], None, race, &memory), None);
    // And the Declare War page, which is answered first.
    let war = Screen {
        war_prompt: true,
        ..Default::default()
    };
    assert_eq!(ask(&view, &[], None, war, &memory), None);
    // A city's page has no turn number to tap.
    let in_city = Screen {
        city_page: Some(c),
        ..Default::default()
    };
    let card = ask(&view, &[], None, in_city, &memory);
    assert!(card.is_none_or(|card| card.id != "report"));

    memory.mark_seen("report");
    let card = ask(&view, &[], None, Screen::default(), &memory).unwrap();
    assert_eq!(card.id, "howToWin");
    assert!(card.why.starts_with("Get "), "{}", card.why);
    assert!(
        card.why.contains("and keep them for 10 turns"),
        "{}",
        card.why
    );

    memory.mark_seen("howToWin");
    let tech = view.research.available[0].tech;
    let done = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SetResearch { tech },
    ];
    let card = ask(&view, &done, None, Screen::default(), &memory).unwrap();
    assert_eq!(card.id, "endTurn");
    assert_eq!(card.steps[0].instruction, "Tap End turn.");
    assert_eq!(control_of(&card, 0), Some(Control::Turn));

    // Turned off: nothing.
    memory.enabled = false;
    assert_eq!(ask(&view, &done, None, Screen::default(), &memory), None);
}

#[test]
fn routines_stop_after_three_turns_of_practice() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let view = view_of(s, 0);
    let tech = view.research.available[0].tech;
    let orders = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SetResearch { tech },
    ];
    let plan = [Order::MoveUnit {
        unit: u,
        to: hex(5, 6),
    }];
    let mut memory = schooled();
    let moved = [Order::MoveUnit {
        unit: u,
        to: hex(5, 6),
    }];
    for turn in 0..PRACTICE_TURNS {
        assert_eq!(
            ask(&view, &orders, Some(&plan), Screen::default(), &memory)
                .unwrap()
                .id,
            format!("unit:{}", u.0),
            "turn {turn}"
        );
        // Two moves in one turn count once.
        let mut kinds = practised(&view, &moved);
        kinds.extend(practised(&view, &moved));
        memory.practise(&kinds);
    }
    assert_eq!(
        memory.practice.get(&PracticeKind::Move),
        Some(&PRACTICE_TURNS)
    );
    assert_eq!(
        memory.practice.get(&PracticeKind::EndTurn),
        Some(&PRACTICE_TURNS)
    );
    // The move is known, and so is End turn: quiet.
    assert_eq!(
        ask(&view, &orders, Some(&plan), Screen::default(), &memory),
        None
    );
    // Founding is advice, never a routine.
    let settler_plan = [Order::FoundCity { unit: u }];
    assert!(
        ask(
            &view,
            &orders,
            Some(&settler_plan),
            Screen::default(),
            &memory
        )
        .is_some()
    );
}

#[test]
fn memory_reads_old_and_partial_json() {
    let memory: AdvisorMemory = serde_json::from_str(r#"{"seen":["report"]}"#).unwrap();
    assert!(memory.enabled);
    assert!(memory.seen("report"));
    let memory: AdvisorMemory =
        serde_json::from_str(r#"{"enabled":false,"practice":{"move":2,"endTurn":3}}"#).unwrap();
    assert!(!memory.enabled);
    assert!(memory.learned(Some(PracticeKind::EndTurn)));
    assert!(!memory.learned(Some(PracticeKind::Move)));
}

#[test]
fn a_city_with_a_unit_in_it_counts_the_taps() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let guard = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
    let other = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
    let view = view_of(s, 0);
    let plan = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SkipUnit { unit: guard },
        Order::SkipUnit { unit: other },
    ];
    // Moves are practised, so the waiting unit elsewhere goes quiet and the city (not the
    // turn's first decision) is reached through the map.
    let mut memory = schooled();
    memory.practice.insert(PracticeKind::Move, PRACTICE_TURNS);
    let orders = [Order::SkipUnit { unit: guard }];
    let tap_city = |screen: Screen| {
        let card = ask(&view, &orders, Some(&plan), screen, &memory).expect("a card");
        assert_eq!(card.id, format!("city:{}", c.0));
        card.steps[card.current].instruction.clone()
    };
    // From nothing: the first tap selects the garrison, the second the city.
    assert_eq!(crate::cycle::taps_to_city(&view, hex(3, 3), None), 2);
    assert_eq!(tap_city(Screen::default()), "Tap City 1 twice.");
    // With the garrison in hand, one more tap.
    let held = Screen {
        selected_unit: Some(guard),
        ..Default::default()
    };
    assert_eq!(tap_city(held), "Tap City 1 again.");
    // With a unit elsewhere in hand, the count starts over.
    let away = Screen {
        selected_unit: Some(other),
        ..Default::default()
    };
    assert_eq!(tap_city(away), "Tap City 1 twice.");
}

#[test]
fn the_tile_cycle_goes_round_and_keeps_a_lone_unit() {
    use crate::cycle::{CycleEntry, next_in_cycle};
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(3, 3));
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
    let lone = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
    let view = view_of(s, 0);
    let at = hex(3, 3);
    // Military first, then the civilian, then the city, then round again.
    let mut seen = Vec::new();
    let mut cur = None;
    for _ in 0..4 {
        cur = next_in_cycle(&view, at, cur);
        seen.push(cur.unwrap());
    }
    assert_eq!(
        seen,
        vec![
            CycleEntry::Unit(spear),
            CycleEntry::Unit(settler),
            CycleEntry::City(c),
            CycleEntry::Unit(spear),
        ]
    );
    // A repeat tap on a lone unit keeps it.
    let lone_entry = Some(CycleEntry::Unit(lone));
    assert_eq!(next_in_cycle(&view, hex(8, 8), lone_entry), lone_entry);
}

#[test]
fn exploring_is_taught_through_its_button() {
    // The tray's Explore orb is rung until the player has explored on 3 different turns;
    // moving by hand is Move practice, not exploring.
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let scout = unit(&mut s, 0, UnitKind::Scout, hex(5, 5));
    let view = view_of(s, 0);
    let tech = view.research.available[0].tech;
    let orders = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SetResearch { tech },
    ];
    let plan = [Order::SetAutomation {
        unit: scout,
        automation: Some(Automation::Explore),
        path: Vec::new(),
        stop_reason: None,
    }];
    let moved = [Order::MoveUnit {
        unit: scout,
        to: hex(5, 6),
    }];
    let mut memory = schooled();
    memory.practise(&practised(&view, &moved));
    memory.practise(&practised(&view, &moved));
    memory.practise(&practised(&view, &moved));
    for turn in 0..PRACTICE_TURNS {
        let card = ask(&view, &orders, Some(&plan), Screen::default(), &memory).expect("a card");
        assert_eq!(card.id, format!("unit:{}", scout.0), "turn {turn}");
        assert_eq!(card.steps[1].instruction, "Tap Explore.");
        assert_eq!(control_of(&card, 1), Some(Control::Explore));
        memory.practise(&practised(&view, &plan));
    }
    assert_eq!(
        ask(&view, &orders, Some(&plan), Screen::default(), &memory),
        None
    );
}

#[test]
fn a_unit_on_a_shared_tile_counts_the_taps() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(5, 5));
    let view = view_of(s, 0);
    let tech = view.research.available[0].tech;
    let orders = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SetResearch { tech },
        Order::SkipUnit { unit: spear },
    ];
    let plan = [Order::SkipUnit { unit: spear }];
    let first = |screen: Screen| {
        let card = ask(&view, &orders, Some(&plan), screen, &schooled()).expect("a card");
        assert_eq!(card.id, format!("unit:{}", settler.0));
        card.steps[0].instruction.clone()
    };
    // The Spearman stands first on the tile: two taps reach the Settler, one with it in hand.
    assert_eq!(first(Screen::default()), "Tap your Settler twice.");
    let held = Screen {
        selected_unit: Some(spear),
        ..Default::default()
    };
    assert_eq!(first(held), "Tap your Settler again.");
    // With the Settler itself in hand, nothing is left to tap: the plain wording, never "0 more times".
    let settled = Screen {
        selected_unit: Some(settler),
        ..Default::default()
    };
    let card = ask(&view, &orders, Some(&plan), settled, &schooled()).expect("a card");
    assert_eq!(card.steps[0].instruction, "Tap your Settler.");
}

#[test]
fn heal_upgrade_and_a_shot_use_the_trays_names() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let w = unit(&mut s, 0, UnitKind::Spearman, hex(8, 7));
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(4, 7));
    let archer = unit(&mut s, 0, UnitKind::Archer, hex(6, 5));
    let foe = unit(&mut s, 1, UnitKind::Spearman, hex(6, 6));
    let view = view_of(s, 0);
    // The other units have their orders: the card is about the planned one.
    let first = |plan: &[Order], screen: Screen| {
        let planned = crate::plan::unit_action(&plan[0]);
        let orders: Vec<Order> = [w, settler, archer]
            .into_iter()
            .filter(|u| Some(*u) != planned)
            .map(|unit| Order::SkipUnit { unit })
            .collect();
        ask(&view, &orders, Some(plan), screen, &schooled()).expect("a card")
    };
    let heal = [Order::SleepUnit {
        unit: w,
        until_healed: true,
    }];
    let card = first(&heal, Screen::default());
    assert_eq!(card.steps[1].instruction, "Tap Heal.");
    assert_eq!(control_of(&card, 1), Some(Control::Heal));
    let upgrade = [Order::UpgradeUnit { unit: w }];
    let card = first(&upgrade, Screen::default());
    assert_eq!(card.steps[1].instruction, "Tap Upgrade.");
    assert_eq!(control_of(&card, 1), Some(Control::Upgrade));
    // A civilian sleeps.
    let sleep = [Order::SleepUnit {
        unit: settler,
        until_healed: false,
    }];
    let card = first(&sleep, Screen::default());
    assert_eq!(card.steps[1].instruction, "Tap Sleep.");
    // A shot: the tray's Ranged Attack previews it, then the strip's button fires.
    let at = view
        .units
        .iter()
        .find(|u| u.id == foe)
        .expect("the foe")
        .pos;
    let shot = [Order::RangedAttack {
        unit: archer,
        target: at,
    }];
    let card = first(&shot, Screen::default());
    assert_eq!(card.steps[1].instruction, "Tap Ranged Attack.");
    assert_eq!(control_of(&card, 1), Some(Control::Aim));
    let aimed = Screen {
        selected_unit: Some(archer),
        preview: Some((archer, at)),
        ..Default::default()
    };
    let card = first(&shot, aimed);
    assert_eq!(
        card.steps[card.current].instruction,
        "Tap Ranged Attack, or tap the Spearman again."
    );
    assert_eq!(control_of(&card, card.current), Some(Control::Confirm));
}

#[test]
fn pillage_disband_and_auto_fire_get_the_plain_step() {
    // The advisor does not teach these: the plain step for a waiting unit.
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let w = unit(&mut s, 0, UnitKind::Spearman, hex(8, 7));
    let view = view_of(s, 0);
    for order in [
        Order::Pillage { unit: w },
        Order::DisbandUnit { unit: w },
        Order::SetAutoFire {
            unit: w,
            enabled: true,
            target: None,
        },
    ] {
        let card = ask(
            &view,
            &[],
            Some(std::slice::from_ref(&order)),
            Screen::default(),
            &schooled(),
        )
        .unwrap();
        assert_eq!(card.title, "Give your Spearman an order", "{order:?}");
        assert_eq!(
            card.steps[1].instruction,
            "Tap Fortify or Skip turn, or move it."
        );
    }
}

#[test]
fn a_city_behind_two_units_counts_down_the_taps() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
    let b = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
    // A unit waiting elsewhere: the city is not the turn's first decision, so it is reached on the map.
    let _other = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
    let view = view_of(s, 0);
    let plan = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SkipUnit { unit: a },
        Order::SkipUnit { unit: b },
    ];
    let mut memory = schooled();
    memory.practice.insert(PracticeKind::Move, PRACTICE_TURNS);
    let orders = [Order::SkipUnit { unit: a }, Order::SkipUnit { unit: b }];
    let tap_city = |held: UnitId| {
        let screen = Screen {
            selected_unit: Some(held),
            ..Default::default()
        };
        let card = ask(&view, &orders, Some(&plan), screen, &memory).expect("a card");
        assert_eq!(card.id, format!("city:{}", c.0));
        card.steps[card.current].instruction.clone()
    };
    assert_eq!(tap_city(a), "Tap City 1 twice more.");
    assert_eq!(tap_city(b), "Tap City 1 again.");
}

#[test]
fn free_technologies_are_left_to_their_own_page() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    s.players[0].free_techs_pending = 2;
    let view = view_of(s, 0);
    assert!(view.actions.free_techs.is_some());
    // With an idle city and research to choose, the card is about those, never the free technologies.
    let card = ask(&view, &[], None, Screen::default(), &schooled()).expect("a card");
    assert_eq!(card.id, format!("city:{}", c.0));
    assert!(!format!("{card:?}").to_lowercase().contains("free tech"));
    // Research waits for them, from the map and on its own page.
    let tech = view.research.available[0].tech;
    let build = [Order::SetProduction {
        city: c,
        item: spearman(),
    }];
    let plan = [Order::SetResearch { tech }];
    let page = Screen {
        research_picker: true,
        ..Default::default()
    };
    for screen in [Screen::default(), page] {
        assert_eq!(ask(&view, &build, Some(&plan), screen, &schooled()), None);
    }
    // Once chosen, research is taught again, but never the technology that comes free.
    let with_free = |free: TechId| {
        let orders = [
            build[0].clone(),
            Order::Action {
                action: Action::ChooseFreeTechs { techs: vec![free] },
            },
        ];
        ask(&view, &orders, Some(&plan), Screen::default(), &schooled()).unwrap()
    };
    assert_eq!(with_free(tech).title, "Choose research");
    let other = view.research.available[1].tech;
    assert_eq!(
        with_free(other).title,
        format!("Research {}", data::tech_name(tech))
    );
    // With only the free technologies left, the advisor is quiet.
    let orders = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SetResearch { tech },
    ];
    let mut memory = schooled();
    memory
        .practice
        .insert(PracticeKind::EndTurn, PRACTICE_TURNS);
    assert_eq!(
        ask(&view, &orders, Some(&[]), Screen::default(), &memory),
        None
    );
}

#[test]
fn aircraft_are_left_to_their_own_page() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let view = view_of(s, 0);
    let air = [crate::plan::Decision::Air {
        id: UnitId(99),
        label: "Aircraft ready".into(),
    }];
    let ask_with = |orders: &[Order], memory: &AdvisorMemory| {
        advisor_suggestion(&AdvisorInput {
            view: &view,
            orders,
            plan: Some(&[]),
            screen: Screen::default(),
            memory,
            skipped: &[],
            extra: &air,
        })
    };
    // With an idle city as well, the card is about the city.
    let card = ask_with(&[], &schooled()).expect("a card");
    assert_eq!(card.id, format!("city:{}", c.0));
    // With only the aircraft left, the advisor is quiet: never "Tap End turn." while the turn button says
    // "Aircraft ready", even for a player who has not ended a turn yet.
    let orders = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SetResearch {
            tech: view.research.available[0].tech,
        },
    ];
    let memory = schooled();
    assert!(!memory.learned(Some(PracticeKind::EndTurn)));
    assert_eq!(ask_with(&orders, &memory), None);
    // Without the aircraft, the same moment teaches End turn.
    let end = ask(&view, &orders, Some(&[]), Screen::default(), &memory).expect("End turn");
    assert_eq!(end.steps[0].instruction, "Tap End turn.");
}

#[test]
fn a_scout_and_a_unit_at_sea_sleep_as_their_tray_says() {
    // The web's `canUnitFortify`: a Scout or a unit at sea sleeps, so the native tray says Sleep.
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let scout = unit(&mut s, 0, UnitKind::Scout, hex(8, 7));
    terrain(&mut s, hex(5, 8), Terrain::Coast);
    let afloat = unit(&mut s, 0, UnitKind::Spearman, hex(5, 8));
    let view = view_of(s, 0);
    for (who, other, name) in [(scout, afloat, "Scout"), (afloat, scout, "Spearman")] {
        let orders = [Order::SkipUnit { unit: other }];
        let sleep = [Order::SleepUnit {
            unit: who,
            until_healed: false,
        }];
        let card = ask(&view, &orders, Some(&sleep), Screen::default(), &schooled()).unwrap();
        assert_eq!(card.title, format!("Put your {name} to sleep"));
        assert_eq!(card.steps[1].instruction, "Tap Sleep.");
        assert_eq!(control_of(&card, 1), Some(Control::Sleep));
        let skip = [Order::SkipUnit { unit: who }];
        let card = ask(&view, &orders, Some(&skip), Screen::default(), &schooled()).unwrap();
        assert_eq!(
            card.steps[1].instruction,
            "Tap Sleep or Skip turn, or move it."
        );
    }
}

#[test]
fn a_roman_soldier_fortifies_and_founds_from_its_tray() {
    // Any Roman melee unit can found a city and is still a soldier: its tray has Fortify and Found city.
    let mut s = game_with(
        &[0, 1],
        &[Faction::Rome, Faction::Switzerland],
        legatum_core::diplomacy::RelationState::War,
    );
    city(&mut s, 0, hex(3, 3));
    legatum_core::missions::fixture::begin_great_deed(&mut s, PlayerId(0));
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(8, 7));
    let view = view_of(s.clone(), 0);
    let sleep = [Order::SleepUnit {
        unit: spear,
        until_healed: false,
    }];
    let card = ask(&view, &[], Some(&sleep), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.title, "Fortify your Spearman");
    assert_eq!(card.steps[1].instruction, "Tap Fortify.");
    assert_eq!(control_of(&card, 1), Some(Control::Sleep));
    let skip = [Order::SkipUnit { unit: spear }];
    let card = ask(&view, &[], Some(&skip), Screen::default(), &schooled()).unwrap();
    assert_eq!(
        card.steps[1].instruction,
        "Tap Fortify or Skip turn, or move it."
    );
    let found = [Order::FoundCity { unit: spear }];
    let card = ask(&view, &[], Some(&found), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.steps[1].instruction, "Tap Found city.");
    assert_eq!(control_of(&card, 1), Some(Control::Found));
    // A veteran that founds the Colonia Victrix brings the Settle lens's gold Colonia rings: the move step names the
    // advisor's own ring by what it is, never by its colour.
    let to = hex(10, 7);
    let walk = [Order::MoveUnit { unit: spear, to }];
    s.units.get_mut(&spear).unwrap().xp = legatum_core::data::PROMOTION_XP[2] as u32;
    let view = view_of(s, 0);
    assert!(
        view.actions
            .colonia
            .as_ref()
            .is_some_and(|c| c.founders.contains(&spear))
    );
    let card = ask(&view, &[], Some(&walk), Screen::default(), &schooled()).unwrap();
    let words = format!("{card:?}");
    assert!(words.contains("the tile the advisor rings"), "{words}");
    assert!(
        !words.contains("gold") && !words.contains("gilt"),
        "{words}"
    );
}

#[test]
fn a_wonder_reads_what_its_builder_pays_with() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let mut view = view_of(s, 0);
    let own = view.cities.iter().find(|v| v.id == c).unwrap().clone();
    let wonder = ProductionItem::Wonder {
        building: BuildingKind::MaribDam,
        tile: hex(3, 4),
    };
    assert_eq!(
        production_why(&view, &own, Some(&wonder)),
        "City 1 can put its Production to work."
    );
    let me = view.me;
    let mine = view.players.iter_mut().find(|p| p.id == me).unwrap();
    mine.faction = Faction::Egypt;
    assert_eq!(
        production_why(&view, &own, Some(&wonder)),
        "City 1 can put its Food to work."
    );
}

/// The promotion lesson shows while the turn button asks for a promotion, until it is learned; the tray of the unit in
/// hand is the choice.
#[test]
fn a_promotion_is_taught_once_at_the_turn_button() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
    s.units.get_mut(&spear).unwrap().xp = 20;
    s.turn = 3;
    let view = view_of(s, 0);
    let mut memory = AdvisorMemory::default();
    memory.mark_seen("report");
    memory.mark_seen("howToWin");
    let card = ask(&view, &[], None, Screen::default(), &memory).unwrap();
    assert_eq!(card.id, "promotion");
    assert_eq!(card.steps[0].instruction, "Tap Promote Spearman.");
    assert_eq!(control_of(&card, 0), Some(Control::Turn));
    assert_eq!(card.current, 0);
    let in_hand = Screen {
        selected_unit: Some(spear),
        ..Default::default()
    };
    let card = ask(&view, &[], None, in_hand, &memory);
    assert!(card.is_none_or(|card| card.id != "promotion"));
    memory.mark_seen("promotion");
    let card = ask(&view, &[], None, Screen::default(), &memory);
    assert!(card.is_none_or(|card| card.id != "promotion"));
}
